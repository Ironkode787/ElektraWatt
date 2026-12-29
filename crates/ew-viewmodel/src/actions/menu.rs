// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The menu model built from the action table (doc 16a §9.2): [`menu_model`], the app menu's submenus with their items
//! ([`ActionItem`], [`MenuEntry`]), each item enabled or greyed with its reason; the submenus whose items the
//! project gives (recent projects, workspaces, the station view's module commands); the shortcut text a menu shows.
//! The egui frame and the `ui.describe` text both read it, so they cannot disagree.
//!
//! Not here: the table itself is `actions/table/`; the enable checks in `actions/enabled.rs`; the command palette's
//! rows in `actions.rs`.

use serde_json::{Value, json};

use super::enabled::{enabled_with, on_valve_position};
use super::{ACTIONS, ActionMeta, Menu, Submenu, find, guides, tutorials};
use crate::command_bar::Group;
use crate::key;
use crate::settings::{DENSITIES, MIN_FONT_CHOICES, THEMES, UI_SCALES, scale_label};
use crate::shell::Whole;
use crate::shell::cabinet;
use crate::shell::parts;
use crate::shell::plc;
use crate::shell::properties;
use crate::shell::schematic;
use crate::shell::start;
use crate::strings;
use crate::strings::Key;
use crate::tools::{Ghost, GraphicShape};

/// The commands of a station view's bar: while a range of a valve terminal's positions is marked the range's (Fill,
/// Blanking plate, Empty, State: doc 10 §3.7), else [`module_tools`]. One position is filled from the catalogue and its
/// cells.
pub fn station_tools(model: &Whole) -> Vec<(String, MenuEntry)> {
    if marked_range(model) {
        return range_tools(model);
    }
    module_tools(model, false)
}

/// The commands on the module under a station view's cursor, in registry order (the view's own actions
/// `plc.module_*`): each
/// with its short label for the view's own bar (`bar-plc-module-…`, else its registry label) and as a menu entry.
/// A command that takes a part (Replace) is a submenu of the parts that fit, one that takes a folio (Draw on a page)
/// of the schematic pages. The view's bar and a right click on a card show them; `greyed`, each greyed with "Choose one
/// position" (a range is marked).
fn module_tools(model: &Whole, greyed: bool) -> Vec<(String, MenuEntry)> {
    // On a valve terminal's position the entries speak of the valve (`valve-plc-module-…`).
    let on_valve = on_valve_position(model);
    ACTIONS
        .iter()
        // The view's own controls; a module's settings (Safety data…) are its row's menu.
        .filter(|a| a.hidden && a.id.starts_with("plc.module_"))
        .map(|meta| {
            let mut item = item_of(meta, model);
            let words = meta.id.replace(['.', '_'], "-");
            let short =
                strings::lookup(&format!("bar-{words}")).map_or_else(|| item.label.clone(), str::to_owned);
            if let Some(valve) = strings::lookup(&format!("valve-{words}")).filter(|_| on_valve) {
                valve.clone_into(&mut item.label);
            }
            let choices = match meta.params.split(':').next() {
                Some("part") => Some(Submenu::ModuleParts),
                Some("folio") => Some(Submenu::ModulePages),
                _ => None,
            };
            // A list of choices opens beside its entry, which says so by its arrow, not by an ellipsis; one that cannot
            // run is a greyed entry with its reason, not a list of greyed choices.
            if choices.is_some() {
                item.label = item.label.trim_end_matches('…').to_owned();
            }
            if greyed {
                item.enabled = false;
                item.reason = Some(strings::text(key!("rack-choose-one")).to_owned());
            }
            let entry = match choices {
                Some(submenu) if item.enabled => MenuEntry::Submenu {
                    submenu,
                    label: item.label.clone(),
                    items: submenu_items(submenu, &[meta], model),
                },
                _ => MenuEntry::Item(item),
            };
            (short, entry)
        })
        .collect()
}

/// The commands on a marked range of a valve terminal's positions (doc 10 §3.7): Fill and State, each a list beside
/// its entry, Blanking plate and Empty.
fn range_tools(model: &Whole) -> Vec<(String, MenuEntry)> {
    let Some(meta) = find("plc.rack_positions") else {
        return Vec::new();
    };
    let op = |label: Key<'static>, op: &str| {
        let mut item = item_of(meta, model);
        label_item(&mut item, label, json!({ "op": op }));
        MenuEntry::Item(item)
    };
    let list = |submenu: Submenu| {
        let item = item_of(meta, model);
        let label = strings::text(submenu.label_key()).to_owned();
        if item.enabled {
            MenuEntry::Submenu {
                submenu,
                label,
                items: submenu_items(submenu, &[meta], model),
            }
        } else {
            MenuEntry::Item(ActionItem { label, ..item })
        }
    };
    // Drive a cylinder… on each position of the range in turn (doc 11 §7.1 rule 14).
    let drive = find("fluid.drive").map(|meta| {
        let mut item = item_of(meta, model);
        let params = json!({ "range": true });
        let state = params
            .as_object()
            .map_or(Ok(()), |p| enabled_with(meta, model, p));
        (item.enabled, item.reason) = (state.is_ok(), state.err().map(|k| strings::render(&k)));
        label_item(&mut item, key!("action-fluid-drive"), params);
        MenuEntry::Item(item)
    });
    [
        list(Submenu::PositionFill),
        op(key!("rack-blank-plate"), "blank"),
        op(key!("rack-empty-range"), "empty"),
        list(Submenu::PositionState),
    ]
    .into_iter()
    .chain(drive)
    .map(|entry| {
        let short = match &entry {
            MenuEntry::Item(item) => item.label.clone(),
            MenuEntry::Submenu { label, .. } => label.clone(),
            _ => String::new(),
        };
        (short, entry)
    })
    .collect()
}

/// The right click's menu in a station's view: [`station_tools`], and on a valve terminal's position Paste of part
/// numbers, on a range Fill down before it (doc 10 §3.7), which the view's keys give too (Ctrl+V, Ctrl+D); on a range
/// then the module's commands, greyed with "Choose one position".
pub fn station_menu(model: &Whole) -> Vec<MenuEntry> {
    let mut entries: Vec<MenuEntry> = station_tools(model).into_iter().map(|(_, e)| e).collect();
    if !on_valve_position(model) {
        entries.extend(join_entry(model));
        return entries;
    }
    let range = marked_range(model);
    if range && let Some(meta) = find("plc.rack_positions") {
        let mut item = item_of(meta, model);
        label_item(&mut item, key!("rack-fill-down"), json!({ "op": "fill_down" }));
        entries.push(MenuEntry::Item(item));
    }
    // Paste asks the window for the system clipboard, whose text comes back as Ctrl+V's.
    if let Some(meta) = find("edit.paste_clip") {
        let mut item = item_of(meta, model);
        label_item(&mut item, key!("rack-paste"), Value::Null);
        entries.push(MenuEntry::Item(item));
    }
    if range {
        entries.push(MenuEntry::Separator);
        entries.extend(module_tools(model, true).into_iter().map(|(_, e)| e));
    }
    let parts = parts_entries(model);
    if !parts.is_empty() {
        entries.push(MenuEntry::Separator);
        entries.extend(parts);
    }
    entries
}

/// The valve terminal of the station view on show, with its view, where it is drawn as its positions (doc 11 §3.2).
fn drawn_terminal(model: &Whole) -> Option<(ew_api::output::Uuid, ew_api::output::RackView)> {
    let plc = model.lens::<plc::State>();
    let terminal = plc.station_tab()?.station?;
    let shown = plc.station_shown()?;
    (!shown.rack.parts.is_empty()).then(|| (terminal, shown.rack.clone()))
}

/// Join the drawing on the head of a valve terminal drawn in parts (doc 11 §3.2, *A terminal over several pages*, rule
/// 12), greyed where its positions do not fit the first part's page.
fn join_entry(model: &Whole) -> Option<MenuEntry> {
    let tab = model.lens::<plc::State>().station_tab()?;
    if tab.cursor != Some(crate::area::StationCursor::Head) {
        return None;
    }
    let (terminal, view) = drawn_terminal(model)?;
    if view.parts.len() < 2 {
        return None;
    }
    let label = strings::text(key!("rack-parts-join")).to_owned();
    let item = model.parts_entry(terminal, ew_api::output::PartsChange::Join, label)?;
    Some(MenuEntry::Item(item))
}

/// Rule 12's entries on the station view's position or marked range of a valve terminal drawn as its positions
/// ([`Whole::part_entries`]): a terminal in one box is one part.
fn parts_entries(model: &Whole) -> Vec<MenuEntry> {
    let Some((terminal, view)) = drawn_terminal(model) else {
        return Vec::new();
    };
    let Some(tab) = model.lens::<plc::State>().station_tab() else {
        return Vec::new();
    };
    let range = crate::area::rack_range(&view, tab.cursor, tab.to);
    let index =
        |at: &(ew_api::output::Uuid, u32)| view.cells.iter().position(|c| (c.module, c.position) == *at);
    let found: Vec<usize> = range.iter().filter_map(index).collect();
    let (Some(lo), Some(hi)) = (found.iter().min(), found.iter().max()) else {
        return Vec::new();
    };
    model.part_entries(terminal, &view.parts, &(*lo..*hi + 1))
}

/// Whether a station's view marks a range of positions, more than its cursor's.
fn marked_range(model: &Whole) -> bool {
    model
        .lens::<plc::State>()
        .station_tab()
        .is_some_and(|t| t.to.is_some() && t.to != t.cursor)
}

/// `item` under the words of `label` with `params`, its shortcut kept.
fn label_item(item: &mut ActionItem, label: Key<'static>, params: Value) {
    item.label = strings::text(label).to_owned();
    if !params.is_null() {
        item.params = params;
    }
}

/// Fill's list on a valve terminal's positions: a blanking plate, then the valve parts of the view's catalogue that fit
/// where the cursor stands.
fn position_fill_items(meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    let shown = model.lens::<plc::State>().station_shown();
    let parts = shown
        .iter()
        .flat_map(|s| &s.catalogue)
        .filter(|p| p.unfit.is_none())
        .map(|p| (p.words(), json!({ "op": "fill", "part": p.copy.to_string() })));
    let blank = (
        strings::text(key!("rack-blank-plate")).to_owned(),
        json!({ "op": "blank" }),
    );
    target_items(
        meta,
        model,
        std::iter::once(blank).chain(parts).collect(),
        key!("rack-no-part-fits"),
    )
}

/// State's list on a valve terminal's positions: the four states of a valve.
fn position_state_items(meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    [
        ("used", key!("rack-state-used")),
        ("spare", key!("rack-state-spare")),
        ("reserved", key!("rack-state-reserved")),
        ("not_fitted", key!("rack-state-not-fitted")),
    ]
    .into_iter()
    .map(|(word, label)| {
        let mut item = item_of(meta, model);
        label_item(&mut item, label, json!({ "op": "state", "state": word }));
        item
    })
    .collect()
}

/// The shortcut text of an action as a menu shows it: its first binding, or an empty string.
pub fn shortcut_text(meta: &ActionMeta) -> String {
    meta.shortcut.first().copied().unwrap_or("").to_owned()
}

/// One item of a menu.
#[derive(Clone, PartialEq, Debug)]
pub struct ActionItem {
    /// The action it dispatches.
    pub id: &'static str,
    /// The parameters it dispatches with (`{"index": 0}` for a recent project).
    pub params: Value,
    /// The label.
    pub label: String,
    /// The accelerator text, empty when there is none.
    pub shortcut: String,
    /// Whether the item can be used now.
    pub enabled: bool,
    /// The reason text of a disabled item.
    pub reason: Option<String>,
    /// Whether the item shows a check mark (the current UI scale or workspace).
    pub checked: bool,
    /// The icon key; `None` leaves the icon column empty (a heading).
    pub icon: Option<&'static str>,
    /// The documentation topic of the action ([`crate::help`]): its tooltip ends with "F1: help".
    pub topic: Option<&'static str>,
}

/// An entry of a menu: an item, a submenu or a command-bar group shown as a submenu.
#[derive(Clone, PartialEq, Debug)]
pub enum MenuEntry {
    /// A separator line.
    Separator,
    /// An item.
    Item(ActionItem),
    /// A submenu with its items.
    Submenu {
        /// The submenu.
        submenu: Submenu,
        /// Its label.
        label: String,
        /// Its items.
        items: Vec<ActionItem>,
    },
    /// A command-bar group of more than three commands, as a submenu of its tab's menu (doc 16a
    /// §9.2): its entries are items and submenus.
    Group {
        /// The group.
        group: Group,
        /// Its label (the group's name).
        label: String,
        /// Its icon key: the group's own in the app menu, the button's where a menu button of the command bar stands
        /// in a collapsed group.
        icon: &'static str,
        /// Its entries.
        entries: Vec<MenuEntry>,
    },
}

impl MenuEntry {
    /// Every item of the entry, depth first (a separator has none).
    pub fn items(&self) -> Vec<&ActionItem> {
        match self {
            MenuEntry::Separator => Vec::new(),
            MenuEntry::Item(i) => vec![i],
            MenuEntry::Submenu { items, .. } => items.iter().collect(),
            MenuEntry::Group { entries, .. } => entries.iter().flat_map(MenuEntry::items).collect(),
        }
    }
}

impl MenuEntry {
    /// The items of `submenu` if this entry is it or holds it.
    pub fn submenu(&self, submenu: Submenu) -> Option<&[ActionItem]> {
        match self {
            MenuEntry::Submenu {
                submenu: s, items, ..
            } if *s == submenu => Some(items),
            MenuEntry::Group { entries, .. } => entries.iter().find_map(|e| e.submenu(submenu)),
            _ => None,
        }
    }
}

impl MenuModel {
    /// Every item of the menu, depth first.
    pub fn items(&self) -> Vec<&ActionItem> {
        self.entries.iter().flat_map(MenuEntry::items).collect()
    }

    /// The items of `submenu`, wherever in the menu it sits (a command-bar group may hold it).
    pub fn submenu(&self, submenu: Submenu) -> Option<&[ActionItem]> {
        self.entries.iter().find_map(|e| e.submenu(submenu))
    }
}

/// One menu of the menu bar.
#[derive(Clone, PartialEq, Debug)]
pub struct MenuModel {
    /// The menu.
    pub menu: Menu,
    /// Its label.
    pub label: String,
    /// Its entries, in order.
    pub entries: Vec<MenuEntry>,
}

/// The menu item of `meta` in the state of `model`.
pub(crate) fn item_of(meta: &ActionMeta, model: &Whole) -> ActionItem {
    let state = meta.enabled_now(model);
    ActionItem {
        id: meta.id,
        params: Value::Object(serde_json::Map::new()),
        // Save names what it saves (Save symbol, Save part), in the menu, the quick-access button's tooltip and the
        // palette alike.
        label: match (meta.id, crate::actions::save_front(model).label()) {
            ("file.save", Some(key)) => strings::text(key).to_owned(),
            _ => meta.label().to_owned(),
        },
        shortcut: model.shortcut_text(meta),
        enabled: state.is_ok(),
        reason: state.err().map(|k| strings::render(&k)),
        // A tool's action `tool.<name>` lights while the tool `<name>` is active (Place lights Symbol in the bar).
        checked: switch_on(model, meta.id)
            .unwrap_or_else(|| meta.id.strip_prefix("tool.") == Some(model.tool().name())),
        icon: meta.icon,
        topic: crate::help::action_topic(meta.id),
    }
}

/// Whether `id` is a switch (a view toggle or pane shown or hidden).
pub fn is_switch(model: &Whole, id: &str) -> bool {
    switch_on(model, id).is_some()
}

/// The icon key of a top-level menu row in the app menu.
pub fn menu_icon(menu: Menu) -> &'static str {
    match menu {
        Menu::File => "file",
        Menu::Edit => "pencil",
        Menu::Project => "folder",
        Menu::Page => "files",
        Menu::Draw => "ruler-measure",
        Menu::Plc => "cpu",
        Menu::Fluid => "droplet",
        Menu::Check => "list-check",
        Menu::Output => "printer",
        Menu::View => "eye",
        Menu::Window => "app-window",
        Menu::Help => "help-circle",
    }
}

/// The icon key of a submenu row.
pub fn submenu_icon(submenu: Submenu) -> &'static str {
    match submenu {
        Submenu::OpenRecent => "history",
        Submenu::UiScale => "text-size",
        Submenu::Theme => "sun-moon",
        Submenu::Density => "baseline-density-medium",
        Submenu::Workspace => "layout-board",
        Submenu::Pan => "arrows-move",
        Submenu::PageNavigator => "list-tree",
        Submenu::Navigators => "layout-sidebar",
        Submenu::Graphic => "shape",
        Submenu::WireMarkers => "tags",
        Submenu::WireNumbers => "ew-wire-number",
        Submenu::CommandTab => "layout-navbar",
        Submenu::Bond => "circuit-ground",
        Submenu::Language => "language",
        Submenu::MinFont => "typography",
        Submenu::Tutorials => "school",
        Submenu::Guides => "books",
        Submenu::RackEditor => "server",
        Submenu::AttachCards => "cards",
        Submenu::ModuleParts => "package",
        Submenu::ModulePages => "files",
        Submenu::PositionFill => "droplet-half-2",
        Submenu::PositionState => "circle-dot",
        Submenu::PartPages => "file-arrow-right",
        Submenu::PlcAddressing => "hash",
        Submenu::SymbolPolicy => "code",
        Submenu::InstrumentList => "file-spreadsheet",
        Submenu::BusPorts => "plug",
    }
}

/// The icon key of a command-bar group shown as a submenu row.
fn group_icon(group: Group) -> &'static str {
    match group {
        Group::Project => "folder-cog",
        Group::Parts => "packages",
        Group::Standards => "file-stack",
        Group::Import => "file-import",
        Group::Pages => "files",
        Group::Frame => "frame",
        Group::Order => "list-numbers",
        Group::Go => "compass",
        Group::Select => "pointer",
        Group::Place => "circle-plus",
        Group::Connect => "plug-connected",
        Group::PanelLayout => "layout-board",
        Group::Annotate => "typography",
        Group::Arrange => "transform",
        Group::Station => "server",
        Group::Addresses => "hash",
        Group::Bus => "topology-bus",
        Group::PlcLists => "layout-grid",
        Group::Exchange => "arrows-exchange",
        Group::PlcWorkspace => "app-window",
        Group::Tubes => "pipeline",
        Group::FluidPlace => "droplet-half-2",
        Group::Media => "flask",
        Group::FluidLists => "table",
        Group::FluidWorkspace => "app-window",
        Group::Run => "list-check",
        Group::Findings => "messages",
        Group::Numbering => "sort-ascending-numbers",
        Group::Trace => "highlight",
        Group::Revision => "versions",
        Group::Pdf => "file-type-pdf",
        Group::Reports => "report",
        Group::Lists => "list-details",
        Group::Workshop => "tool",
        Group::Jobs => "activity",
        Group::Zoom => "zoom-in",
        Group::Show => "eye",
        Group::Panels => "layout-sidebar",
        Group::Layout => "layout-dashboard",
        Group::Appearance => "sun-moon",
    }
}

/// The on or off state of a switch (a view toggle, a pane shown or hidden): the menu item's check, the command-bar
/// button's lit state and the palette entry's state; `None` for an action that is no switch.
pub(crate) fn switch_on(model: &Whole, id: &str) -> Option<bool> {
    Some(match id {
        "view.grid" => model.grid_on(),
        "view.frame_stats" => model.frame_stats_shown(),
        "view.cpu_canvas" => model.cpu_canvas_setting(),
        "view.reduce_motion" => model.reduce_motion(),
        "view.wheel_scrolls" => model.settings().wheel_scrolls,
        "view.tips" => model.tips_on(),
        "view.side_by_side" => model.area().is_some_and(crate::area::CanvasArea::side_by_side),
        "props.show" => model
            .layout()
            .panes()
            .contains(&crate::layout::PaneKind::Properties),
        "jobs.show" => model.jobs_shown(),
        "notifications.show" => model.notifications().popup_open(),
        "messages.show" => model.navigator_open(crate::navigators::NavKind::Messages),
        "messages.migration" => model.messages_shows_migration(),
        "history.show" => model.history_shown(),
        "preview.show" => model.preview_shown(),
        "view.bottom_dock" => model.bottom_dock_shown(),
        "help.glossary" => model.glossary_shown(),
        "view.wire_colours" => model.wire_colours_on(),
        "project.crossings" => model.crossings_hops(),
        "project.wire_numbers" => model.wire_numbers_on(),
        "project.wire_numbering" => model.wire_numbering_per_potential(),
        "project.plc_addresses_at_terminals" => model.plc_addresses_at_terminals_on(),
        "rep.keep_in_place" => model.lens::<cabinet::State>().selection_kept_in_place(),
        // The command bar's collapse.
        "view.command_bar" => model.lens::<start::State>().command_bar_collapsed(),
        "props.show_advanced" => model.lens::<properties::State>().properties_show_advanced(),
        // The PLC and Fluid tabs' workspaces and panels.
        "plc.workspace" => model.workspace() == "PLC",
        "fluid.workspace" => model.workspace() == "Fluid",
        "plc.grid" => model.navigator_open(crate::navigators::NavKind::PlcGrid),
        "bus.panel" => model.navigator_open(crate::navigators::NavKind::Bus),
        "fluid.tubes" => model.navigator_open(crate::navigators::NavKind::Tubes),
        "fluid.media" => model.navigator_open(crate::navigators::NavKind::Media),
        "fluid.air" => model.navigator_open(crate::navigators::NavKind::Air),
        "fluid.actuators" => model.navigator_open(crate::navigators::NavKind::Actuators),
        _ => return None,
    })
}

/// A workspace's label: a built-in workspace in the UI language's words, a saved one by its name.
pub fn workspace_label(name: &str) -> String {
    crate::settings::BUILT_IN_WORKSPACES
        .contains(&name)
        .then(|| strings::lookup(&format!("workspace-{}", name.to_lowercase())))
        .flatten()
        .map_or_else(|| name.to_owned(), str::to_owned)
}

/// The greyed first line of a submenu that says what its entries are ("How to do one job"): no action runs from it.
fn heading_item(meta: &ActionMeta, model: &Whole, what: Key<'static>) -> ActionItem {
    heading(meta, model, strings::text(what).to_owned())
}

/// A greyed line `label` of a menu that only says something (a heading): no action runs from it, it has no key and no
/// icon.
pub(crate) fn heading(meta: &ActionMeta, model: &Whole, label: String) -> ActionItem {
    let mut item = item_of(meta, model);
    item.label = label;
    item.params = Value::Null;
    item.shortcut = String::new();
    item.enabled = false;
    item.reason = None;
    item.icon = None;
    item
}

/// The one greyed item of a submenu that has nothing to offer now, its label and reason the text of `why` (a
/// command-bar menu button is greyed with it).
fn nothing_item(meta: &ActionMeta, model: &Whole, why: Key<'static>) -> Vec<ActionItem> {
    let mut item = item_of(meta, model);
    let text = strings::text(why).to_owned();
    item.label.clone_from(&text);
    if item.enabled {
        item.enabled = false;
        item.reason = Some(text);
    }
    vec![item]
}

/// One item of `meta` per target of the PLC and Fluid tabs' menu buttons: `targets` as (label, parameters), else
/// [`nothing_item`] with `why`.
fn target_items(
    meta: &ActionMeta,
    model: &Whole,
    targets: Vec<(String, Value)>,
    why: Key<'static>,
) -> Vec<ActionItem> {
    if targets.is_empty() {
        return nothing_item(meta, model, why);
    }
    targets
        .into_iter()
        .map(|(label, params)| {
            let mut item = item_of(meta, model);
            // Greyed where the dispatch with these parameters would refuse, with its reason.
            if let Some(p) = params.as_object().filter(|p| !p.is_empty()) {
                let state = enabled_with(meta, model, p);
                item.enabled = state.is_ok();
                item.reason = state.err().map(|k| strings::render(&k));
            }
            item.label = label;
            item.params = params;
            item
        })
        .collect()
}

/// The items of a submenu, from the registry actions that have a slot in it (in registry order).
fn submenu_items(submenu: Submenu, metas: &[&ActionMeta], model: &Whole) -> Vec<ActionItem> {
    let Some(&meta) = metas.first() else {
        return Vec::new();
    };
    match submenu {
        // One item per command-bar tab.
        Submenu::CommandTab => crate::command_bar::Tab::ALL
            .into_iter()
            .map(|tab| {
                let mut item = item_of(meta, model);
                item.label = strings::text(tab.label_key()).to_owned();
                item.params = json!({ "tab": tab.word() });
                item.shortcut = String::new();
                item.checked = model.lens::<start::State>().command_tab() == tab;
                item
            })
            .collect(),
        Submenu::PageNavigator => page_navigator_items(metas, model),
        // One checked item per navigator; the message panel has its own item, View ▸ Messages.
        Submenu::Navigators => navigator_items(meta, model),
        Submenu::Pan => metas.iter().map(|m| item_of(m, model)).collect(),
        // One item per UI language, under its own name.
        Submenu::Language => strings::languages()
            .into_iter()
            .map(|(value, name)| {
                let mut item = item_of(meta, model);
                item.label = name.to_owned();
                item.params = json!({ "value": value });
                item.checked = model.settings().language == value;
                item
            })
            .collect(),
        Submenu::Workspace => workspace_items(metas, model),
        Submenu::OpenRecent => recent_items(meta, model),
        Submenu::UiScale => ui_scale_items(meta, model),
        // One item per tutorial, each with its own start, under a line that says what a tutorial is.
        Submenu::Tutorials => std::iter::once(heading_item(meta, model, key!("submenu-tutorials-what")))
            .chain(tutorials().map(|(name, title)| {
                let mut item = item_of(meta, model);
                item.label = strings::lookup(&format!("tutorial-{name}"))
                    .unwrap_or(title)
                    .to_owned();
                item.params = json!({ "tutorial": name });
                item
            }))
            .collect(),
        // One item per how-to guide, opening its page, under a line that says what a guide is.
        Submenu::Guides => std::iter::once(heading_item(meta, model, key!("submenu-guides-what")))
            .chain(guides().map(|(name, title)| {
                let mut item = item_of(meta, model);
                item.label = strings::lookup(&format!("guide-{name}"))
                    .unwrap_or(title)
                    .to_owned();
                item.params = json!({ "guide": name });
                item
            }))
            .collect(),
        // The stations by tag: Rack and slots… of each; Attach cards to each that takes cards, while cards wait.
        Submenu::RackEditor | Submenu::AttachCards => station_items(submenu, meta, model),
        // The parts that fit where the station view's cursor stands, each by number, description and what it gives; the
        // part it has already is checked.
        Submenu::ModuleParts => module_part_items(meta, model),
        // The schematic pages by folio and title, then a new page; Move to page's read as moves ("To page 101 …") and
        // leave out the page the module is drawn on.
        Submenu::ModulePages => module_page_items(meta, model),
        Submenu::PositionFill => position_fill_items(meta, model),
        Submenu::PositionState => position_state_items(meta, model),
        // Built with its entry (`Whole::part_entries`), which knows the part.
        Submenu::PartPages => Vec::new(),
        Submenu::PlcAddressing => {
            let items = model.lens::<plc::State>().plc_addressing_items();
            if items.is_empty() {
                nothing_item(meta, model, key!("reason-no-config-project"))
            } else {
                items
            }
        }
        // The configuration projects, by name.
        Submenu::SymbolPolicy | Submenu::InstrumentList => {
            let configs = model
                .project_session()
                .map(ew_api::Session::plc_config_projects)
                .unwrap_or_default();
            target_items(
                meta,
                model,
                configs
                    .into_iter()
                    .map(|(id, name)| (name, json!({ "config": id.to_string() })))
                    .collect(),
                key!("reason-no-config-project"),
            )
        }
        // Put a station on this page: on a bus-topology page the stations and bus devices it does not draw yet, each put
        // there whole, else the entry greyed with its reason; then the ports the Bus panel lists as not drawn yet.
        Submenu::BusPorts => bus_port_items(metas, meta, model),
        Submenu::MinFont => min_font_items(meta, model),
        Submenu::Theme | Submenu::Density => look_items(submenu, meta, model),
        Submenu::Graphic => {
            let active = match model.lens::<schematic::State>().tool_ghost() {
                Some(Ghost::Graphic { shape, .. }) => Some(shape),
                _ => None,
            };
            GraphicShape::ALL
                .iter()
                .map(|shape| {
                    let mut item = item_of(meta, model);
                    item.label =
                        strings::text(Key::run_time(&format!("graphic-{}", shape.word()))).to_owned();
                    item.params = json!({ "shape": shape.word() });
                    item.icon = Some(match shape {
                        GraphicShape::Line => "ew-shape-line",
                        GraphicShape::Polyline => "ew-shape-polyline",
                        GraphicShape::Rect => "ew-shape-rectangle",
                        GraphicShape::Circle => "ew-shape-circle",
                        GraphicShape::Arc => "ew-shape-arc",
                        GraphicShape::Polygon => "ew-shape-polygon",
                    });
                    item.shortcut = String::new();
                    item.checked = active == Some(shape.word());
                    item
                })
                .collect()
        }
        Submenu::Bond => crate::shell::BOND_KINDS
            .iter()
            .map(|kind| {
                let mut item = item_of(meta, model);
                item.label = strings::text(Key::run_time(&format!("bond-kind-{kind}"))).to_owned();
                item.params = json!({ "kind": kind });
                item
            })
            .collect(),
        // The two switches under their words in this menu, then Renumber wires….
        Submenu::WireNumbers => metas
            .iter()
            .map(|m| {
                let mut item = item_of(m, model);
                match m.id {
                    "project.wire_numbers" => {
                        item.label = strings::text(key!("wire-numbers-show")).to_owned()
                    }
                    "project.wire_numbering" => {
                        item.label = strings::text(key!("wire-numbers-by-potential")).to_owned();
                    }
                    _ => {}
                }
                item
            })
            .collect(),
        Submenu::WireMarkers => {
            let current = model.marker_mode_word();
            ["per_wire", "all", "deviations", "explicit", "none"]
                .iter()
                .map(|mode| {
                    let mut item = item_of(meta, model);
                    item.label = strings::text(Key::run_time(&format!("marker-mode-{mode}"))).to_owned();
                    item.params = json!({ "mode": mode });
                    item.checked = *mode == current;
                    item
                })
                .collect()
        }
    }
}

/// One checked item per navigator.
fn navigator_items(meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    let mut items = Vec::new();
    for kind in crate::navigators::NavKind::ALL
        .into_iter()
        .filter(|k| *k != crate::navigators::NavKind::Messages)
    {
        let mut item = item_of(meta, model);
        item.label = strings::text(crate::layout::nav_title_key(kind)).to_owned();
        let open = model.navigator_open(kind);
        item.params = if open {
            json!({ "kind": kind.word(), "on": false })
        } else {
            json!({ "kind": kind.word() })
        };
        item.checked = open;
        items.push(item);
    }
    items
}

/// The workspaces, the active one checked.
fn workspace_items(metas: &[&ActionMeta], model: &Whole) -> Vec<ActionItem> {
    let active = model.workspace();
    let mut items = Vec::new();
    for meta in metas {
        if meta.id == "view.workspace_load" {
            for name in model.workspace_names() {
                let mut item = item_of(meta, model);
                item.checked = name == active;
                item.params = json!({ "name": name });
                item.label = workspace_label(&name);
                item.shortcut = String::new();
                items.push(item);
            }
        } else {
            items.push(item_of(meta, model));
        }
    }
    items
}

/// The recent projects the start page lists, most recent first.
fn recent_items(meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    let rows = model.lens::<start::State>().start_page().recent;
    if rows.is_empty() {
        let mut item = item_of(meta, model);
        item.label = strings::text(key!("menu-no-recent")).to_owned();
        item.enabled = false;
        return vec![item];
    }
    rows.into_iter()
        .map(|row| {
            let mut item = item_of(meta, model);
            item.label = row.name;
            item.params = json!({ "index": row.index });
            item
        })
        .collect()
}

/// The UI scales, the one in use checked.
fn ui_scale_items(meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    let current = model.settings().ui_scale;
    UI_SCALES
        .iter()
        .map(|&scale| {
            let mut item = item_of(meta, model);
            item.label = scale_label(scale).to_owned();
            item.params = json!({ "scale": scale });
            item.shortcut = String::new();
            item.checked = (current - scale).abs() < 1e-3;
            item
        })
        .collect()
}

/// The minimum text sizes, the one in use checked.
fn min_font_items(meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    let current = model.settings().min_font_pt;
    MIN_FONT_CHOICES
        .iter()
        .map(|&pt| {
            let mut item = item_of(meta, model);
            item.label = match pt {
                0 => strings::text(key!("min-font-off")).to_owned(),
                pt => strings::format(key!("min-font-pt"), &[&pt.to_string()]),
            };
            item.params = json!({ "pt": pt });
            item.shortcut = String::new();
            item.checked = pt == current;
            item
        })
        .collect()
}

/// The themes or the densities, the one in use checked.
fn look_items(submenu: Submenu, meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    let (prefix, choices, current): (&str, &[&str], &str) = if submenu == Submenu::Theme {
        ("theme", &THEMES, &model.settings().theme)
    } else {
        ("density", &DENSITIES, &model.settings().density)
    };
    choices
        .iter()
        .map(|value| {
            let mut item = item_of(meta, model);
            item.label = strings::text(Key::run_time(&format!("{prefix}-{value}"))).to_owned();
            item.params = json!({ "value": value });
            item.shortcut = String::new();
            item.checked = *value == current;
            item
        })
        .collect()
}

/// The Page navigator's modes and orders, each checked when it is the navigator's.
fn page_navigator_items(metas: &[&ActionMeta], model: &Whole) -> Vec<ActionItem> {
    let nav = model.navigator();
    let mut items = Vec::new();
    for meta in metas {
        if meta.id == "pages.mode" {
            for mode in crate::navigator::NavMode::ALL {
                let mut item = item_of(meta, model);
                item.label = strings::text(mode.label_key()).to_owned();
                item.params = json!({ "mode": mode.word() });
                item.checked = nav.mode == mode;
                items.push(item);
            }
        } else if meta.id == "pages.sort" {
            for sort in crate::navigator::NavSort::ALL {
                let mut item = item_of(meta, model);
                item.label = strings::text(sort.label_key()).to_owned();
                item.params = json!({ "by": sort.word() });
                item.checked = nav.sort == sort;
                items.push(item);
            }
        }
    }
    items
}

/// The stations of the Rack editor… and Attach cards to a station… submenus.
fn station_items(submenu: Submenu, meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    let session = model.project_session();
    let stations = if submenu == Submenu::RackEditor {
        model.plc_stations()
    } else {
        session
            .map(ew_api::Session::plc_stations_for_cards)
            .unwrap_or_default()
    };
    target_items(
        meta,
        model,
        stations
            .into_iter()
            .map(|(id, tag)| (tag, json!({ "station": id.to_string() })))
            .collect(),
        key!("reason-no-station"),
    )
}

/// The parts a module of the station can be (the module of the station view first).
fn module_part_items(meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    let current = model
        .lens::<plc::State>()
        .station_device()
        .and_then(|d| model.lens::<parts::State>().device_part(d))
        .map(|c| json!(c.to_string()));
    // The view's catalogue as made for its state, read in place: the bar asks every frame.
    let shown = model.lens::<plc::State>().station_shown();
    let mut items = target_items(
        meta,
        model,
        shown
            .iter()
            .flat_map(|s| &s.catalogue)
            .filter(|p| p.unfit.is_none())
            .map(|p| (p.words(), json!({ "part": p.copy.to_string() })))
            .collect(),
        key!("rack-no-part-fits"),
    );
    for item in &mut items {
        item.checked = current.is_some() && item.params.get("part") == current.as_ref();
    }
    items
}

/// The pages a `page` parameter of `meta` offers (a form's choices): each its folio, or `new`, and its words ("To page
/// 102 Control 24 V DC", "To a new page"), as [`module_page_items`] lists them.
pub(crate) fn page_choices(meta: &ActionMeta, model: &Whole) -> Vec<(String, String)> {
    let name = page_param(meta);
    module_page_items(meta, model)
        .into_iter()
        .filter(|i| i.enabled)
        .filter_map(|i| Some((i.params.get(&name)?.as_str()?.to_owned(), i.label)))
        .collect()
}

/// The name of the `page` parameter of `meta`'s signature (Move to page…'s `page`, a card's `folio`).
fn page_param(meta: &ActionMeta) -> String {
    super::parse_signature(meta.params)
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.ty == "page")
        .map_or_else(|| "folio".to_owned(), |p| p.name)
}

/// The pages a module is drawn on or can be moved to (Draw on a page…, Move to page…): the schematic pages by folio
/// and title, then a new page; a move leaves out the page it moves from. The selection's Move to page… lists the pages
/// of the kind of the page shown ([`Whole::pages_to_move_to`]).
fn module_page_items(meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    let moving = matches!(meta.id, "plc.module_move" | "edit.move_to_page");
    let (to, to_new) = if moving {
        (key!("rack-move-to"), key!("rack-move-to-new-page"))
    } else {
        (key!("rack-next-draw-on"), key!("rack-draw-on-new-page"))
    };
    let name = page_param(meta);
    let on: Vec<String> = match (
        meta.id,
        model.lens::<plc::State>().station_device(),
        model.project_session(),
    ) {
        ("plc.module_move", Some(device), Some(session)) => {
            let pages: Vec<_> = session
                .electrical_drawings(device)
                .into_iter()
                .map(|(_, p)| p)
                .collect();
            model
                .page_rows()
                .iter()
                .filter(|r| pages.contains(&r.id))
                .map(|r| r.folio.clone())
                .collect()
        }
        _ => Vec::new(),
    };
    let pages = match meta.id {
        "edit.move_to_page" => (model.pages_to_move_to().into_iter())
            .map(|r| (r.folio.clone(), r.title.clone()))
            .collect(),
        _ => model.lens::<plc::State>().schematic_pages(),
    };
    target_items(
        meta,
        model,
        pages
            .into_iter()
            .filter(|(folio, _)| !on.contains(folio))
            .map(|(folio, title)| {
                let label = strings::format(to, &[&folio, &title]);
                (label.trim().to_owned(), json!({ name.as_str(): folio }))
            })
            .chain([(strings::text(to_new).to_owned(), json!({ name.as_str(): "new" }))])
            .collect(),
        key!("reason-rack-draw-page"),
    )
}

/// The Bus ports submenu: Put a station on this page and its stations, then the ports of the bus page.
fn bus_port_items(metas: &[&ActionMeta], meta: &ActionMeta, model: &Whole) -> Vec<ActionItem> {
    let mut items = Vec::new();
    if let Some(put) = metas.iter().find(|m| m.id == "bus.put_station") {
        let stations = model.stations_off_page(None);
        if stations.is_empty() {
            items.push(item_of(put, model));
        } else {
            items.push(heading_item(put, model, key!("submenu-bus-stations")));
            items.extend(stations.into_iter().map(|(id, tag)| {
                let mut item = item_of(put, model);
                item.label = tag;
                item.params = json!({ "station": id.to_string() });
                item
            }));
            items.push(heading_item(meta, model, key!("submenu-bus-one-port")));
        }
    }
    let bus_page =
        model.page_rows().get(model.page_index()).map(|r| &r.kind) == Some(&ew_api::PageType::BusTopology);
    if !bus_page {
        items.extend(nothing_item(meta, model, key!("reason-port-bus-page")));
        return items;
    }
    let table = model
        .project_session()
        .map(|s| s.navigator_table(crate::navigators::NavKind::Bus));
    let ports = table.iter().flat_map(|t| &t.nodes).filter_map(|n| {
        let (device, port) = crate::shell::undrawn_port(&n.key)?;
        Some((n.label.clone(), json!({ "device": device, "port": port })))
    });
    items.extend(target_items(
        meta,
        model,
        ports.collect(),
        key!("reason-no-undrawn-port"),
    ));
    items
}

/// The Window menu's list of open tabs: one checked item per tab of the focused group, dispatching `tab.activate`.
fn window_tabs(model: &Whole, entries: &mut Vec<MenuEntry>) {
    let Some(area) = model.area() else { return };
    let Some(meta) = find("tab.activate") else { return };
    entries.push(MenuEntry::Separator);
    let g = area.focused;
    for (i, tab) in area.focused_group().tabs.iter().enumerate() {
        let mut item = item_of(meta, model);
        item.label = model.tab_title(tab);
        item.params = json!({ "group": g, "index": i });
        item.checked = i == area.focused_group().active;
        entries.push(MenuEntry::Item(item));
    }
}

/// The registry actions in `submenu`, in registry order.
fn submenu_metas(submenu: Submenu) -> Vec<&'static ActionMeta> {
    ACTIONS
        .iter()
        .filter(|a| a.menu.is_some_and(|m| m.submenu == Some(submenu)))
        .collect()
}

/// The items of `submenu` in the state of `model` (the command bar's menu buttons open them).
pub(crate) fn submenu_entries(submenu: Submenu, model: &Whole) -> Vec<ActionItem> {
    submenu_items(submenu, &submenu_metas(submenu), model)
}

/// The entries of `metas` in order: an item each, a submenu once for the first action in it across the menu (`done`);
/// with separators where a slot asks for one (`separate`).
fn entries_of(
    metas: &[&'static ActionMeta],
    model: &Whole,
    separate: bool,
    done: &mut Vec<Submenu>,
) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    for meta in metas {
        let Some(s) = meta.menu else { continue };
        if s.submenu.is_some_and(|sub| done.contains(&sub)) {
            continue;
        }
        if separate && s.separator_before && !entries.is_empty() {
            entries.push(MenuEntry::Separator);
        }
        match s.submenu {
            // While Save saves the drawing or a part, it names what it saves and Save project follows it.
            None if meta.id == "file.save" && crate::actions::save_front(model).label().is_some() => {
                entries.push(MenuEntry::Item(item_of(meta, model)));
                if let Some(project) = find("file.save_project") {
                    entries.push(MenuEntry::Item(item_of(project, model)));
                }
            }
            None => entries.push(MenuEntry::Item(item_of(meta, model))),
            Some(submenu) => {
                done.push(submenu);
                entries.push(MenuEntry::Submenu {
                    submenu,
                    label: strings::text(submenu.label_key()).to_owned(),
                    items: submenu_entries(submenu, model),
                });
            }
        }
    }
    entries
}

/// The registry actions of `group` in the app menu: its placed commands by their order, then its menu-only actions in
/// registry order.
pub fn group_metas(group: Group) -> Vec<&'static ActionMeta> {
    let mut metas = crate::command_bar::placed_in(group);
    metas.extend(ACTIONS.iter().filter(|a| {
        a.menu.is_some_and(|m| m.group == Some(group)) && a.placement.is_none_or(|p| p.group != group)
    }));
    metas
}

/// The app menu generated from the registry, in the state of `model` (doc 16a §9.2): File, Edit, the tabs' menus
/// with their groups (a group of more than three entries is a submenu named by the group, a smaller one a separated
/// block), then Window and Help. Every action with a slot appears exactly once.
pub fn menu_model(model: &Whole) -> Vec<MenuModel> {
    Menu::ALL
        .iter()
        .map(|&menu| {
            let mut entries = Vec::new();
            let mut done = Vec::new();
            if let Some(tab) = menu.tab() {
                for group in tab.groups() {
                    let block = entries_of(&group_metas(group), model, false, &mut done);
                    if block.is_empty() {
                        continue;
                    }
                    if !entries.is_empty() {
                        entries.push(MenuEntry::Separator);
                    }
                    if block.len() > 3 {
                        entries.push(MenuEntry::Group {
                            group,
                            label: strings::text(Key::run_time(&group.label_key())).to_owned(),
                            icon: group_icon(group),
                            entries: block,
                        });
                    } else {
                        entries.extend(block);
                    }
                }
            }
            let rest: Vec<&'static ActionMeta> = ACTIONS
                .iter()
                .filter(|a| a.menu.is_some_and(|s| s.menu == menu && s.group.is_none()))
                .collect();
            let mut rest = entries_of(&rest, model, true, &mut done);
            if menu.tab().is_some() && !entries.is_empty() && !rest.is_empty() {
                if rest.first() != Some(&MenuEntry::Separator) {
                    entries.push(MenuEntry::Separator);
                }
            } else if rest.first() == Some(&MenuEntry::Separator) {
                rest.remove(0);
            }
            entries.extend(rest);
            if menu == Menu::Window {
                window_tabs(model, &mut entries);
            }
            MenuModel {
                menu,
                label: strings::text(menu.label_key()).to_owned(),
                entries,
            }
        })
        .collect()
}
