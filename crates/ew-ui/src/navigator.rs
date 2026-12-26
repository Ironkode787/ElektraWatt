// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The navigator panes (doc 16a §6.6): one generic tree widget for every
//! navigator, the shell's rows on show (`Frame::shown_rows`) drawn as a filter field and a tree of rows with
//! egui's row virtualisation (only the rows in view are painted).
//!
//! **Input.** A click marks one row and moves the cursor (`navigator.select`), Ctrl+click toggles its mark
//! (`navigator.mark`), Shift+click marks the range (`navigator.row` with `extend`), a double click opens it, a middle
//! click opens it in a new tab; the `+`/`-` glyph of a node toggles it. While the navigator has the shell's focus: Up
//! and Down move the cursor, Shift+Up and Shift+Down extend the marked range, Left collapses a node (or moves to the
//! parent), Right expands it, Home and End go to the first and last row, Enter opens (a node toggles), Ctrl+Enter
//! applies the reorder card when it is shown and otherwise opens in a new tab. Space (`navigator.mark`) and Alt+Up,
//! Alt+Down (`pages.move_up`, `pages.move_down`) are registry shortcuts of the navigator context. Typing a printable
//! character other than Space without Ctrl or Alt appends it to a type-ahead buffer, reset after one second of no
//! typing on the window's clock, and moves the cursor with `navigator.jump`. The Pages navigator keeps its as-built
//! actions (`pages.row`, `pages.toggle`, `pages.open`, `pages.filter`) for the moves it had.
//!
//! **Drag and drop.** A page record row (flat and section views) drags its folio, or every marked page when it is
//! marked; a drop on a page row of the Pages navigator dispatches `pages.reorder` before it, a drop on a section node
//! to the end of that section (named). A section header drags its section (every marked one when it is marked); a drop
//! on another section's header dispatches `sections.reorder` before it. An unplaced function row of the Devices navigator drags its function; the canvas area takes
//! the drop (`place.pick {function}`). A channel row of the PLC navigator drags its channel; the canvas under the drop
//! point takes it (`navigator.bind {channel, x_mm, y_mm}`).
//!
//! **Accessibility.** The list is a node with the role `Tree`; a row is a `TreeItem` named `<label>, <role>[,
//! <badges>]` (the Pages rows as built, `PageNavigator::accessible_name`), with AccessKit's own `level`,
//! `position_in_set`, `size_of_set`, `expanded` and `selected` (marked) properties.
//!
//! **Table mode**. Every pane has a Table toggle beside its filter (`navigator.table`); a navigator
//! in table mode is drawn by `nav_table` as an egui_table on the same focusable node, then with the role `Table`.

use std::rc::Rc;

use egui::{Key, Modifiers, PointerButton, Sense, Ui};
use ew_viewmodel::key;
use ew_viewmodel::navigators::table::GestureCellText;
use ew_viewmodel::navigators::{NavKind, NavStamp};
use ew_viewmodel::shell::CardOrigin;
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::shell::{DragSource, Focus, ShellModel, ShownRow};
use ew_viewmodel::strings;
use serde_json::{Value, json};

use crate::app::Event;
use crate::components::Tip as _;
use crate::fields::TypedField;

mod structure;

/// The height of one row in points: `size.row` of the theme on show (doc 16a §6.6; 28, Compact 24).
pub fn row_height(ctx: &egui::Context) -> f32 {
    crate::theme::current(ctx).size_row
}

/// How long the type-ahead buffer lives without typing, in seconds.
const TYPE_AHEAD_RESET: f64 = 1.0;

/// The pages a drag of a page row carries (their folios).
#[derive(Clone, Debug)]
pub struct PagesDrag(pub Vec<String>);

/// The function a drag of an unplaced function row carries (its ID text).
#[derive(Clone, Debug)]
pub struct FunctionDrag(pub String);

/// The channel a drag of a PLC channel row carries (its ID text); a canvas takes the drop at its point
/// (`navigator.bind`).
#[derive(Clone, Debug)]
pub struct ChannelDrag(pub String);

/// The macro a drag of a Macros navigator row carries (its row key); a canvas takes the drop at its
/// point (`macros.place`).
#[derive(Clone, Debug)]
pub struct MacroDrag(pub String);

/// The device a drag of an Unplaced devices row carries (its ID text); a panel page's canvas floats it while
/// the drag is over it (`tool.place_layout`) and drops it on release.
#[derive(Clone, Debug)]
pub struct DeviceDrag(pub String);

/// The cables a drag of an Unplaced devices gland row carries (their ID texts, separated by commas); a panel page's
/// canvas places their glands at the drop point (`layout.glands_place`).
#[derive(Clone, Debug)]
pub struct GlandDrag(pub String);

/// The station or bus device a drag of its row carries (its ID text); a canvas puts it on its bus page at the drop
/// point (`bus.put_station`), or says why not.
#[derive(Clone, Debug)]
pub struct StationDrag(pub String);

/// What the rows on show were built for, with the language generation they were translated in (View ▸ Language
/// rebuilds them).
#[derive(Clone, PartialEq, Debug)]
struct Stamped(u64, Stamp);

/// What the rows on show were built for, besides the language.
#[derive(Clone, PartialEq, Debug)]
enum Stamp {
    /// The Pages navigator: the page-row fetches, the revision, its state and the current page.
    Pages(
        u64,
        Option<u64>,
        Box<ew_viewmodel::navigator::PageNavigator>,
        Option<ew_viewmodel::canvas::PageId>,
    ),
    /// Another navigator: its state, and for Messages the editing page's folio, which marks the pending rows
    /// (a row kept its `pending` badge after the tab left the page while the counts no longer had it).
    Other(Box<NavStamp>, Option<String>),
}

/// Arguments for [`NavigatorPane::show_list`].
struct ListView<'a> {
    pages: bool,
    in_table: bool,
    table_nav: Option<&'a ew_viewmodel::navigators::Navigator>,
    visible: &'a [ShownRow],
    cursor: Option<&'a str>,
}

/// A navigator pane's state between frames.
pub struct NavigatorPane {
    /// Which navigator.
    kind: NavKind,
    /// The filter field's text (the shell's filter is set from it).
    filter: String,
    /// The row cursor last scrolled to.
    scrolled_to: Option<String>,
    /// The row whose name was a field last frame.
    renamed: Option<String>,
    /// The rows on show and what they were built for.
    cache: Option<(Stamped, Rc<Vec<ShownRow>>)>,
    /// How many times the rows were built (tests: a frame without a change builds none).
    rebuilds: u64,
    /// The type-ahead buffer and the time of its last character.
    typed: (String, f64),
    /// How many rows the last frame painted (tests: the virtualisation).
    painted: usize,
    /// The row the pointer pressed last, until the cursor moves: a click on a row never moves the list, although the row
    /// is cut at its edge (the second click of a double click would hit another row).
    pressed: Option<String>,
    /// The list's height on the last frame (a shorter list scrolls its cursor back into view).
    list_height: f32,
    /// Table mode's widget state.
    table: crate::nav_table::TableUi,
}

impl Default for NavigatorPane {
    fn default() -> NavigatorPane {
        NavigatorPane::new()
    }
}

impl NavigatorPane {
    /// The Pages navigator's pane with an empty filter.
    pub fn new() -> NavigatorPane {
        NavigatorPane::of(NavKind::Pages)
    }

    /// The pane of navigator `kind`.
    pub fn of(kind: NavKind) -> NavigatorPane {
        NavigatorPane {
            kind,
            filter: String::new(),
            scrolled_to: None,
            renamed: None,
            cache: None,
            rebuilds: 0,
            typed: (String::new(), f64::NEG_INFINITY),
            painted: 0,
            pressed: None,
            list_height: 0.0,
            table: crate::nav_table::TableUi::default(),
        }
    }

    /// How many times the navigator's rows were built (tests).
    pub fn rebuilds(&self) -> u64 {
        self.rebuilds
    }

    /// How many rows the last frame painted (tests); in table mode, how many cells.
    pub fn painted(&self) -> usize {
        self.painted
    }

    fn stamp(&self, shell: &ShellModel) -> Option<Stamped> {
        let stamp = match self.kind {
            NavKind::Pages if shell.nav(NavKind::Pages).is_none() => Some(Stamp::Pages(
                shell.session_calls().page_rows,
                shell.revision(),
                Box::new(shell.navigator().clone()),
                shell.page_on_show(),
            )),
            k => shell.nav(k).map(|n| {
                let editing = (k == NavKind::Messages).then(|| shell.editing_folio()).flatten();
                Stamp::Other(Box::new(n.stamp()), editing)
            }),
        };
        stamp.map(|s| Stamped(strings::generation(), s))
    }

    /// The rows on show: the cached ones while what they depend on is unchanged, else built again.
    fn visible_rows(&mut self, shell: &ShellModel) -> Rc<Vec<ShownRow>> {
        let stamp = self.stamp(shell);
        if let (Some(s), Some((c, rows))) = (&stamp, &self.cache)
            && s == c
        {
            return Rc::clone(rows);
        }
        let rows = Rc::new(shell.shown_rows(self.kind));
        self.rebuilds += 1;
        if let Some(s) = stamp {
            self.cache = Some((s, Rc::clone(&rows)));
        }
        rows
    }

    /// The `kind` member of a `navigator.*` action's parameters.
    fn kind_word(&self) -> &'static str {
        self.kind.word()
    }

    /// Paints the navigator of `shell` into `ui`.
    pub(crate) fn show(&mut self, ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
        // Where the pane ends, under the Messages list's detail block and footer.
        let pane_bottom = ui.max_rect().bottom();
        // The Pages navigator as built; in table mode it is a generic navigator.
        let pages = self.kind == NavKind::Pages && shell.nav(NavKind::Pages).is_none();
        let table_nav = shell.nav(self.kind).filter(|n| n.table_mode().is_some());
        let in_table = table_nav.is_some();
        let scope = table_nav.and_then(|n| n.scope_label());
        let shell_filter = match self.kind {
            NavKind::Pages if pages => shell.navigator().filter.clone(),
            k => shell.nav(k).map(|n| n.filter.clone()).unwrap_or_default(),
        };
        if self.filter != shell_filter && !ui.ctx().text_edit_focused() {
            self.filter = shell_filter;
        }
        // The tool line (doc 16a §5.4, §6.2, §6.5, §6.21) under the panel header, inset `space.4` from the pane's
        // sides and `size.control` high: New page and the Table toggle as 24-px icon buttons (one button kind), the
        // filter field taking what is left, then in table mode the Columns menu as a Subtle button with a chevron. One
        // row at any width: the filter shrinks first.
        let t = crate::theme::current(ui.ctx());
        if self.kind == NavKind::Messages {
            crate::messages::toolbar(ui, shell, &mut self.filter, events);
        } else {
            let line = {
                let free = ui.available_rect_before_wrap();
                egui::Rect::from_min_size(free.min, egui::vec2(free.width(), t.size_control))
                    .shrink2(egui::vec2(t.space_4, 0.0))
            };
            let field = ui
                .scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(line)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        ui.set_min_size(line.size());
                        ui.spacing_mut().item_spacing.x = t.space_2;
                        if pages {
                            // The New page entry beside the filter: the same action as Page, New page, disabled
                            // with its reason.
                            crate::components::action_button(ui, shell, "page.new", None, events);
                            // New section beside it: the same action as Page, New section.
                            crate::components::action_button(ui, shell, "section.new", None, events);
                        }
                        // The Fluid panel's Fluid settings… and New medium… (so they are not found only through
                        // the command search): the same actions as the Project tab's, disabled with their reasons.
                        // The PLC panel's New station… (the rack comes first).
                        let own: &[&str] = match self.kind {
                            NavKind::Plc => &["plc.new_station"],
                            NavKind::Fluid => &["fluid.settings", "fluid.medium_new"],
                            NavKind::Unplaced => &["layout.surface_page", "layout.glands_place"],
                            NavKind::Blocks => &["report_block.new"],
                            _ => &[],
                        };
                        for id in own {
                            crate::components::action_button(ui, shell, id, None, events);
                        }
                        // The Table toggle (`navigator.table`).
                        let toggle = crate::components::icon_toggle(
                            ui,
                            crate::icons::IconId::table,
                            strings::text(key!("table-toggle")),
                            None,
                            Some(in_table),
                        );
                        if toggle.clicked() {
                            events.push(Event::Action(
                                "navigator.table",
                                json!({"kind": self.kind_word(), "on": !in_table}),
                            ));
                        }
                        // The strips table's + Terminal: Insert's `strip.insert` before the cursor row, greyed with
                        // its reason (doc 16 §5.2).
                        if in_table
                            && self.kind == NavKind::Strips
                            && let Some(b) = ew_viewmodel::command_bar::action_button(shell, "strip.insert")
                        {
                            let reason = b.reason.as_deref().filter(|_| !b.enabled);
                            let mut add = crate::components::button(
                                ui,
                                crate::components::Kind::Subtle,
                                strings::text(key!("table-add-terminal")),
                                reason,
                                0.0,
                            );
                            if reason.is_none() {
                                add = add.on_hover_text(strings::text(key!("table-add-terminal-tip")));
                            }
                            if add.clicked() {
                                events.push(Event::Action("strip.insert", serde_json::Value::Null));
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = t.space_2;
                            if let Some(nav) = table_nav {
                                crate::nav_table::chooser(ui, nav, events);
                            }
                            // The tube table's Propose fittings… between the filter and Columns (doc 11 §7): a Subtle
                            // button with its icon and words, greyed with its reason.
                            if self.kind == NavKind::Tubes
                                && let Some(b) =
                                    ew_viewmodel::command_bar::action_button(shell, "fluid.propose_fittings")
                            {
                                let reason = b.reason.as_deref().filter(|_| !b.enabled);
                                if crate::components::button_with_icon(
                                    ui,
                                    crate::components::Kind::Subtle,
                                    crate::icons::IconId::from_key(b.icon),
                                    b.name(),
                                    reason,
                                    0.0,
                                )
                                .clicked()
                                {
                                    events.push(Event::Action(b.id, serde_json::Value::Null));
                                }
                            }
                            // The PLC panel's and grid's Addresses menu: Re-address…, Make manual addresses automatic…
                            // and Freeze addresses… where a person looks for them, not only on a row's right-click.
                            if matches!(self.kind, NavKind::Plc | NavKind::PlcGrid) {
                                addresses_menu(ui, shell, events);
                            }
                            // The strip editor's scope (one strip, by its ID) stands in the filter's place in
                            // words, with its Clear; Clear, or Escape on the empty filter, ends it.
                            if let Some(words) = scope.as_deref() {
                                let clear = crate::components::icon_button(
                                    ui,
                                    crate::icons::IconId::x,
                                    strings::text(key!("nav-scope-clear")),
                                );
                                if clear.clicked() {
                                    events.push(Event::Action(
                                        "navigator.filter",
                                        json!({ "kind": self.kind_word(), "text": "" }),
                                    ));
                                }
                                let text = strings::format(key!("nav-scope-strip"), &[words]);
                                return ui
                                    .with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        // The scope takes the width it has; cut there with "…", its whole
                                        // text is its tooltip.
                                        ui.add(egui::Label::new(text).truncate())
                                    })
                                    .inner;
                            }
                            crate::components::filter_field(
                                ui,
                                &mut self.filter,
                                strings::text(key!("nav-filter-hint")),
                            )
                        })
                        .inner
                    },
                )
                .inner;
            ui.add_space(t.space_2);
            if field.changed() {
                if pages {
                    events.push(Event::Action("pages.filter", json!({ "text": self.filter })));
                } else {
                    events.push(Event::Action(
                        "navigator.filter",
                        json!({ "kind": self.kind_word(), "text": self.filter }),
                    ));
                }
            }
        }
        if pages {
            structure::pages_mode_toggle(ui, shell, events);
            reorder_card(ui, shell, events);
        } else if self.kind == NavKind::Structure {
            structure::structure_toolbar(ui, shell, events);
        }
        // Where Delete page / Structure merge or delete starts, the strip of its waiting card.
        if matches!(self.kind, NavKind::Pages | NavKind::Structure) {
            crate::components::bulk_strip(ui, shell, events);
        }
        // The Libraries navigator's Update… and the Macros navigator's detail block.
        crate::library_panes::show(ui, shell, self.kind, events);
        // Under Update…, the strip of its waiting card.
        if self.kind == NavKind::Libraries {
            crate::components::bulk_strip(ui, shell, events);
        }
        // On the page of a side, the top or the bottom where no cable gland waits: why, with the way to its cure.
        if self.kind == NavKind::Unplaced {
            gland_note(ui, shell, events);
        }
        // The table card of this navigator's gesture.
        table_card(ui, shell, self.kind, events);
        // Under the Air consumption's and the Tube table's grid, the first of its notes, all of them in its tooltip.
        table_notes(ui, shell, self.kind);
        let visible = self.visible_rows(shell);
        let cursor = shell.nav_cursor(self.kind);
        if self.kind == NavKind::Messages {
            let split_rect = ui
                .available_rect_before_wrap()
                .intersect(ui.cursor())
                .with_max_y(pane_bottom.max(ui.cursor().top()));
            let row = row_height(ui.ctx());
            let list_needed = if visible.is_empty() {
                4.0 * row
            } else {
                visible.len() as f32 * row
            };
            if split_rect.width() >= crate::theme::shares::MESSAGES_SPLIT_MIN_WIDTH {
                let (left_rect, right_rect) = crate::messages::split_layout(ui, split_rect);
                let detail_needed = crate::messages::inspector(ui, right_rect, shell, events);
                ui.scope_builder(egui::UiBuilder::new().max_rect(left_rect), |ui| {
                    self.show_list(
                        ui,
                        shell,
                        ListView {
                            pages,
                            in_table,
                            table_nav,
                            visible: &visible,
                            cursor: cursor.as_deref(),
                        },
                        events,
                    );
                });
                crate::dock::report_content(
                    ui,
                    ew_viewmodel::layout::PaneKind::Navigator(self.kind),
                    split_rect,
                    list_needed.max(detail_needed),
                );
            } else {
                crate::messages::inspector_bottom(ui, shell, events);
                let list_rect = self.show_list(
                    ui,
                    shell,
                    ListView {
                        pages,
                        in_table,
                        table_nav,
                        visible: &visible,
                        cursor: cursor.as_deref(),
                    },
                    events,
                );
                let below = (pane_bottom - list_rect.bottom()).max(0.0);
                crate::dock::report_content(
                    ui,
                    ew_viewmodel::layout::PaneKind::Navigator(self.kind),
                    list_rect.with_max_y(pane_bottom),
                    list_needed + below,
                );
            }
            return;
        }
        self.show_list(
            ui,
            shell,
            ListView {
                pages,
                in_table,
                table_nav,
                visible: &visible,
                cursor: cursor.as_deref(),
            },
            events,
        );
    }

    /// Renders the navigator's tree/table list (and empty state) into `ui`, returning the list's rectangle.
    fn show_list(
        &mut self,
        ui: &mut Ui,
        shell: &ShellModel,
        view: ListView<'_>,
        events: &mut Vec<Event>,
    ) -> egui::Rect {
        let ListView {
            pages,
            in_table,
            table_nav,
            visible,
            cursor,
        } = view;
        // The list itself: one focusable node with the role `Tree` (`Table` in table mode).
        let list_rect = ui.available_rect_before_wrap().intersect(ui.cursor());
        let list_id = ui.scope_id().with(("navigator", self.kind_word()));
        let list = ui.interact(list_rect, list_id, Sense::focusable_noninteractive());
        let tree_name = if in_table {
            strings::format(
                key!("table-name"),
                &[strings::text(ew_viewmodel::layout::nav_title_key(self.kind))],
            )
        } else if pages {
            strings::text(key!("submenu-page-navigator")).to_owned()
        } else {
            strings::format(
                key!("nav-tree-name"),
                &[strings::text(ew_viewmodel::layout::nav_title_key(self.kind))],
            )
        };
        let role = if in_table {
            egui::Role::Table
        } else {
            egui::Role::Tree
        };
        list.widget_info(|| egui::WidgetInfo::labeled(role, true, &tree_name));
        let ours = shell.focus() == Some(Focus::Navigator(self.kind));
        crate::focus::claim(ui, shell, Focus::Navigator(self.kind), &list, true);
        if list.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    list_id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        // In table mode Tab moves the cell cursor.
                        tab: in_table,
                        escape: false,
                    },
                );
            });
            match table_nav {
                Some(nav) => {
                    let card = shell.table_gesture().is_some();
                    crate::nav_table::keys(ui, nav, card, events);
                }
                None => self.keys(ui, shell, visible, cursor, events),
            }
        }
        // A navigator in table mode draws the ring of its focused grid itself (doc 16a §6.7).
        if in_table {
            crate::focus::note_pane(ui.ctx(), Focus::Navigator(self.kind), list_rect, Some(list_id));
        } else {
            crate::focus::pane(ui, shell, Focus::Navigator(self.kind), &list);
        }
        // A navigator in table mode is drawn as its table.
        if let Some(nav) = table_nav {
            let preview = shell.pattern_preview(self.kind).map(|(_, v)| v);
            let has_rows = self.table.show(ui, nav, shell, preview, (list_id, ours), events);
            self.painted = self.table.painted;
            // Table mode without rows says why, as the tree does (doc 16a §6.17, CP5).
            if !has_rows {
                self.empty_state(ui, shell, false, events);
                // No grid drew the ring: the list's own node shows where the keyboard is.
                crate::focus::pane(ui, shell, Focus::Navigator(self.kind), &list);
            }
            return list_rect;
        }
        // Doc 16a §6.17: an empty list says why and what to do, once its rows are built.
        if visible.is_empty() {
            let built = if pages {
                shell.has_project()
            } else {
                shell.nav(self.kind).and_then(|n| n.table()).is_some()
            };
            if built {
                self.painted = 0;
                self.empty_state(ui, shell, pages, events);
            }
            return list_rect;
        }
        // A list that got shorter (a dock or the window made smaller) scrolls its cursor back into view, in every navigator.
        let shrunk = list_rect.height() + 0.5 < self.list_height;
        self.list_height = list_rect.height();
        let moved = self.scrolled_to.as_deref() != cursor;
        self.scrolled_to = cursor.map(str::to_owned);
        let pressed = moved.then(|| self.pressed.take()).flatten();
        // The row whose label F2 is renaming.
        let kind = self.kind;
        let renaming = shell.nav_rename().filter(|r| r.kind == kind).cloned();
        let renamed = renaming.as_ref().map(|r| r.key.clone());
        let opens = renamed.is_some() && renamed != self.renamed;
        self.renamed = renamed;
        // The cursor is scrolled into view by the least way when it moved or its name becomes a field, with the row below
        // it where the list has room for both, never where the pointer moved it (the row pressed last in view would go up under it).
        let scroll_to = cursor
            .filter(|c| shrunk || opens || (moved && pressed.as_deref() != Some(*c)))
            .and_then(|c| visible.iter().position(|r| r.key == c));
        let row = row_height(ui.ctx());
        let room_below = if list_rect.height() >= 3.0 * row { 2.0 } else { 1.0 };
        // A list with more rows than room ends on a whole row, so its last row is never cut mid-glyph.
        let room = list_rect.height().max(0.0);
        let list_height = if visible.len() as f32 * row > room {
            (room / row).floor() * row
        } else {
            room
        };
        let mut area = egui::ScrollArea::vertical()
            .id_salt(("navigator-scroll", self.kind_word()))
            .auto_shrink([false, false])
            .max_height(list_height)
            .min_scrolled_height(list_height);
        if scroll_to.is_some() {
            area = area.animated(false);
        }
        let mut painted = 0;
        let press = ui.input(|i| {
            let at = i.pointer.interact_pos()?;
            (i.pointer.any_pressed() && list_rect.contains(at)).then_some(at.y)
        });
        let mut under_press = None;
        // The rows are made in a scope whose AccessKit parent is the list, so they are the Tree's items.
        ui.scope_builder(egui::UiBuilder::new().accessibility_parent(list_id), |ui| {
            // Rows of `size.row`, edge to edge (doc 16a §6.6): the row's widgets take the row's height, no gap.
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = row;
            area.show_rows(ui, row, visible.len(), |ui, range| {
                if let Some(i) = scroll_to {
                    let first = ui.max_rect().top() - range.start as f32 * row;
                    let target = egui::Rect::from_min_size(
                        egui::pos2(ui.max_rect().left(), first + i as f32 * row),
                        egui::vec2(1.0, room_below * row),
                    );
                    ui.scroll_to_rect_animation(target, None, egui::style::ScrollAnimation::none());
                }
                let tree = Tree {
                    cursor,
                    visible,
                    shell,
                };
                for row in &visible[range] {
                    painted += 1;
                    let top = ui.cursor().top();
                    if press.is_some_and(|y| (top..top + ui.spacing().interact_size.y).contains(&y)) {
                        under_press = Some(row.key.clone());
                    }
                    let field = Field::RowName {
                        kind,
                        row: row.key.clone(),
                    };
                    let renamed = renaming.as_ref().filter(|r| r.key == row.key);
                    // A name refused after its field was left is shown in it too, though the list closed it.
                    if renamed.is_some() || shell.typed_in(&field).is_some() {
                        // Under it stands why its text was refused, for a device's tag with the proposal of Properties.
                        let refused = shell.refused_in(&field).map(str::to_owned);
                        let grid = renamed.and_then(|_| shell.nav_rename_error());
                        let (tag, proposal) = grid.map_or((None, None), |(m, p)| (Some(m), p));
                        let error = refused.or(tag);
                        let value = renamed.map_or(row.label.as_str(), |r| &r.text);
                        let id = crate::fields::field_id(&field).with("error-shown");
                        let shown = ui.scope(|ui| {
                            rename_ui(ui, shell, (row, field), (value, error.is_some()), events);
                            if let Some(message) = &error {
                                rename_error_ui(ui, row, message, proposal, events);
                            }
                        });
                        // A new refusal brings its line and its button into view, as Properties does.
                        if error.is_some()
                            && ui.data(|d| d.get_temp::<Option<String>>(id)) != Some(error.clone())
                        {
                            ui.scroll_to_rect(shown.response.rect, None);
                        }
                        ui.data_mut(|d| d.insert_temp(id, error));
                        continue;
                    }
                    row_ui(ui, kind, pages, row, &tree, events);
                }
            });
        });
        self.painted = painted;
        // A click beside the page rows chooses none of them and gives the pane the keyboard.
        if pages {
            let below = list_rect.with_min_y(list_rect.top() + visible.len() as f32 * row);
            let room = ui.interact(below, list_id.with("below"), Sense::CLICK);
            // A pointer's convenience only, as a row's gap is.
            ui.ctx().accesskit_node_builder(room.id, |n| n.set_hidden());
            if room.clicked() {
                let kind = self.kind_word();
                events.push(Event::Action(
                    "ui.focus",
                    json!({"area": "navigator", "kind": kind}),
                ));
                events.push(Event::Action(
                    "navigator.select",
                    json!({"kind": kind, "keys": []}),
                ));
            }
        }
        if press.is_some() {
            self.pressed = under_press;
        }
        list_rect
    }

    /// The empty state of a list without rows (doc 16a §6.17): with a filter, "Nothing matches "abc"" and Clear filter;
    /// without, the navigator's own line ("No devices yet", Messages "No findings") and what fills it.
    fn empty_state(&mut self, ui: &mut Ui, shell: &ShellModel, pages: bool, events: &mut Vec<Event>) {
        use crate::icons::IconId;
        let pill_filter = self.kind == NavKind::Messages && shell.messages_has_pill_filter();
        if !self.filter.is_empty() || pill_filter {
            let line = if !self.filter.is_empty() {
                strings::format(key!("empty-nav-filter"), &[&self.filter])
            } else {
                strings::text(key!("messages-empty-filtered")).to_owned()
            };
            let clear_label = if pill_filter {
                strings::text(key!("messages-filter-clear"))
            } else {
                strings::text(key!("empty-nav-clear"))
            };
            let clear = crate::components::empty_state(
                ui,
                IconId::filter,
                &line,
                strings::text(key!("empty-nav-filter-text")),
                Some(clear_label),
            );
            if clear.is_some_and(|r| r.clicked()) {
                if !self.filter.is_empty() {
                    self.filter.clear();
                    if pages {
                        events.push(Event::Action("pages.filter", json!({ "text": "" })));
                    } else {
                        events.push(Event::Action(
                            "navigator.filter",
                            json!({ "kind": self.kind_word(), "text": "" }),
                        ));
                    }
                }
                if pill_filter {
                    events.push(Event::Action("messages.filter", json!({ "severity": "all" })));
                }
            }
            return;
        }
        // The Unplaced devices navigator says whether the project has no layout space yet or every
        // device of its locations is placed ("Every device of +J-E-2416 is placed.").
        if self.kind == NavKind::Unplaced {
            let (line, sentence) = shell.unplaced_empty();
            crate::components::empty_state(ui, IconId::layout_dashboard, &line, &sentence, None);
            return;
        }
        // The Terminal strips table of a project with strips but no terminal says so.
        if let Some((line, sentence)) = shell.strips_empty().filter(|_| self.kind == NavKind::Strips) {
            crate::components::empty_state(ui, IconId::ew_terminal_strip, &line, &sentence, None);
            return;
        }
        // The PLC navigator with modules drawn but no station says that a module waits for one; empty or not, it
        // offers New station….
        if self.kind.source() == NavKind::Plc {
            let (line, sentence) = shell.plc_empty().unwrap_or_else(|| {
                let (_, line, sentence) = empty_texts(self.kind);
                (line.to_owned(), sentence.to_owned())
            });
            let new = crate::components::empty_state(
                ui,
                IconId::cpu,
                &line,
                &sentence,
                Some(strings::text(key!("action-plc-new-station"))),
            );
            if new.is_some_and(|r| r.clicked()) {
                events.push(Event::Action("plc.new_station", json!({})));
            }
            return;
        }
        let (icon, line, sentence) = empty_texts(self.kind);
        crate::components::empty_state(ui, icon, line, sentence, None);
    }

    /// The navigator's keys while it has the focus.
    fn keys(
        &mut self,
        ui: &Ui,
        shell: &ShellModel,
        visible: &[ShownRow],
        cursor: Option<&str>,
        events: &mut Vec<Event>,
    ) {
        let pages = self.kind == NavKind::Pages && shell.nav(NavKind::Pages).is_none();
        let kind = self.kind_word();
        let row = cursor.and_then(|c| visible.iter().find(|r| r.key == c));
        let pressed = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        let step = |events: &mut Vec<Event>, s: i64| {
            if pages {
                events.push(Event::Action("pages.row", json!({"step": s})));
            } else {
                events.push(Event::Action("navigator.row", json!({"kind": kind, "step": s})));
            }
        };
        let to = |events: &mut Vec<Event>, k: &str| {
            if pages {
                events.push(Event::Action("pages.row", json!({ "key": k })));
            } else {
                events.push(Event::Action("navigator.row", json!({"kind": kind, "key": k})));
            }
        };
        let toggle = |events: &mut Vec<Event>, k: &str| {
            if pages {
                events.push(Event::Action("pages.toggle", json!({ "key": k })));
            } else {
                events.push(Event::Action("navigator.toggle", json!({"kind": kind, "key": k})));
            }
        };
        let card = shell.property_grid().card().is_some_and(|c| match c.origin {
            CardOrigin::Reorder { .. } => pages,
            CardOrigin::QuickFix { .. } => self.kind == NavKind::Messages,
            // A table card.
            CardOrigin::Table { .. } => true,
            _ => false,
        });
        if pressed(Modifiers::SHIFT, Key::ArrowDown) {
            events.push(Event::Action(
                "navigator.row",
                json!({"kind": kind, "step": 1, "extend": true}),
            ));
        } else if pressed(Modifiers::SHIFT, Key::ArrowUp) {
            events.push(Event::Action(
                "navigator.row",
                json!({"kind": kind, "step": -1, "extend": true}),
            ));
        } else if pressed(Modifiers::NONE, Key::ArrowDown) {
            step(events, 1);
        } else if pressed(Modifiers::NONE, Key::ArrowUp) {
            step(events, -1);
        } else if pressed(Modifiers::NONE, Key::Home) {
            if pages {
                events.push(Event::Action("pages.row", json!({"to": "first"})));
            } else {
                events.push(Event::Action(
                    "navigator.row",
                    json!({"kind": kind, "to": "first"}),
                ));
            }
        } else if pressed(Modifiers::NONE, Key::End) {
            if pages {
                events.push(Event::Action("pages.row", json!({"to": "last"})));
            } else {
                events.push(Event::Action(
                    "navigator.row",
                    json!({"kind": kind, "to": "last"}),
                ));
            }
        } else if pressed(Modifiers::NONE, Key::ArrowLeft) {
            if let Some(r) = row {
                match (r.expanded, &r.parent) {
                    (Some(true), _) => toggle(events, &r.key),
                    (_, Some(parent)) => to(events, parent),
                    _ => {}
                }
            }
        } else if pressed(Modifiers::NONE, Key::ArrowRight) {
            if let Some(r) = row
                && r.expanded == Some(false)
            {
                toggle(events, &r.key);
            }
        } else if pressed(Modifiers::COMMAND, Key::Enter) {
            if card {
                events.push(Event::Action("navigator.apply", Value::Null));
            } else if let Some(r) = row
                && r.openable
            {
                open(events, self.kind, pages, &r.key, true);
            }
        } else if pressed(Modifiers::NONE, Key::Enter) {
            if let Some(r) = row {
                if r.openable {
                    open(events, self.kind, pages, &r.key, false);
                } else if r.expanded.is_some() {
                    toggle(events, &r.key);
                }
            }
        } else {
            self.type_ahead(ui, events);
        }
    }

    /// Type-ahead: printable characters other than Space, without Ctrl or Alt, extend the buffer.
    fn type_ahead(&mut self, ui: &Ui, events: &mut Vec<Event>) {
        let (typed, now) = ui.ctx().input_mut(|i| {
            let mut typed = String::new();
            if !(i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt) {
                i.events.retain(|e| match e {
                    egui::Event::Text(t) if !t.trim().is_empty() && !t.contains(' ') => {
                        typed.push_str(t);
                        false
                    }
                    _ => true,
                });
            }
            (typed, i.time)
        });
        if typed.is_empty() {
            return;
        }
        if now - self.typed.1 > TYPE_AHEAD_RESET {
            self.typed.0.clear();
        }
        self.typed.0.push_str(&typed);
        self.typed.1 = now;
        events.push(Event::Action(
            "navigator.jump",
            json!({"kind": self.kind_word(), "prefix": self.typed.0}),
        ));
    }
}

/// The Addresses menu of the PLC panel and the PLC grid: a Subtle button with a chevron, as Columns, whose entries
/// are the configuration projects' addressing commands (plc's `plc_addressing_items`); none without one.
fn addresses_menu(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let items = shell.plc_addressing_items();
    if items.is_empty() {
        return;
    }
    let t = crate::theme::current(ui.ctx());
    let label = crate::components::body(&t, strings::text(key!("nav-plc-addresses")));
    let chevron = crate::components::icon_atom(
        crate::icons::IconId::chevron_down,
        t.icon_sm,
        Some(t.text_secondary),
        t.icon_stroke,
    );
    let button = egui::Button::new((label, chevron))
        .frame(false)
        .min_size(egui::vec2(0.0, t.size_control_inline));
    let _ = egui::containers::menu::MenuButton::from_button(button)
        .ui(ui, |ui| crate::menu::items(ui, &items, events));
}

/// Opens a row: `pages.open` for a page row of the Pages navigator as built (`pages`), `navigator.open` otherwise.
fn open(events: &mut Vec<Event>, kind: NavKind, pages: bool, key: &str, new_tab: bool) {
    let mut p = json!({ "key": key });
    if new_tab {
        p["new_tab"] = Value::Bool(true);
    }
    if pages {
        events.push(Event::Action("pages.open", p));
    } else {
        p["kind"] = Value::from(kind.word());
        events.push(Event::Action("navigator.open", p));
    }
}

/// The icon, line and sentence of the empty state of navigator `kind` without a filter (doc 16a §6.17).
pub(crate) fn empty_texts(kind: NavKind) -> (crate::icons::IconId, &'static str, &'static str) {
    use crate::icons::IconId;
    // The rail's icon of the navigator; Devices (under Project) and Messages have no entry of their own.
    let icon = ew_viewmodel::rail::nav_icon(kind)
        .and_then(IconId::from_key)
        .unwrap_or(match kind {
            NavKind::Messages => IconId::circle_check,
            _ => IconId::ew_black_box,
        });
    let (line, text) = match kind {
        NavKind::Messages => (key!("empty-messages"), key!("empty-messages-text")),
        NavKind::Pages => (key!("empty-nav-pages"), key!("empty-nav-pages-text")),
        NavKind::Macros => (key!("empty-nav-macros"), key!("empty-nav-macros-text")),
        // The pane draws the shell's texts (`Frame::unplaced_empty`); these are the first state's.
        NavKind::Unplaced => (key!("empty-nav-unplaced"), key!("empty-nav-unplaced-text")),
        NavKind::Devices => (key!("empty-nav-devices"), key!("empty-nav-text")),
        NavKind::Connections => (key!("empty-nav-connections"), key!("empty-nav-text")),
        NavKind::Strips => (key!("empty-nav-strips"), key!("empty-nav-text")),
        NavKind::Cables => (key!("empty-nav-cables"), key!("empty-nav-cables-text")),
        NavKind::Plc | NavKind::PlcGrid => (key!("empty-nav-plc"), key!("empty-nav-text")),
        NavKind::Bus => (key!("empty-nav-bus"), key!("empty-nav-text")),
        NavKind::Tubes => (key!("empty-nav-tubes"), key!("empty-nav-text")),
        NavKind::Media => (key!("empty-nav-media"), key!("empty-nav-text")),
        // Its figures wait for an air supply, which it says: the cylinders drawn count nothing without one.
        NavKind::Air => (key!("empty-nav-air"), key!("empty-nav-air-text")),
        NavKind::Actuators => (key!("empty-nav-actuators"), key!("empty-nav-text")),
        NavKind::Fluid => (key!("empty-nav-fluid"), key!("empty-nav-text")),
        NavKind::Potentials => (key!("empty-nav-potentials"), key!("empty-nav-text")),
        NavKind::Ips => (key!("empty-nav-ips"), key!("empty-nav-text")),
        NavKind::Structure => (key!("empty-nav-structure"), key!("empty-nav-text")),
        NavKind::Parts => (key!("empty-nav-parts"), key!("empty-nav-text")),
        NavKind::Blocks => (key!("empty-nav-blocks"), key!("empty-nav-text")),
        NavKind::Libraries => (key!("empty-nav-libraries"), key!("empty-nav-text")),
    };
    (icon, strings::text(line), strings::text(text))
}

/// The inline editor of a row whose label is being renamed: the typed field `field` at the row's indent, on `value`;
/// `said`: its refusal stands under it ([`rename_error_ui`]).
fn rename_ui(
    ui: &mut Ui,
    shell: &ShellModel,
    (row, field): (&ShownRow, Field),
    (value, said): (&str, bool),
    events: &mut Vec<Event>,
) {
    let t = crate::theme::current(ui.ctx());
    let name = strings::format(key!("navigator-rename-row"), &[&row.label]);
    TypedField::new(field, &name, value)
        .said(said)
        .show(ui, shell, events, |ui, e| {
            ui.horizontal(|ui| {
                ui.add_space(t.space_4 + t.size_tree_indent * (row.level.saturating_sub(1)) as f32);
                ui.add(e.desired_width(f32::INFINITY))
            })
            .inner
        });
}

/// Under a device row's F2 field, the refusal of the typed tag as the Properties grid words it (the icon and
/// the message in `color.error`, `type.small`) and its proposal as the same button ("Use -102F3", "Join -K1"), which
/// runs `props.accept_tag_proposal`.
fn rename_error_ui(
    ui: &mut Ui,
    row: &ShownRow,
    message: &str,
    proposal: Option<&ew_viewmodel::properties::TagProposal>,
    events: &mut Vec<Event>,
) {
    let t = crate::theme::current(ui.ctx());
    let indent = t.space_4 + t.size_tree_indent * (row.level.saturating_sub(1)) as f32;
    ui.horizontal(|ui| {
        ui.add_space(indent);
        let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(t.icon_sm), egui::Sense::hover());
        crate::icons::paint(
            ui.painter(),
            crate::icons::IconId::circle_x,
            r,
            t.error.color32(),
            t.icon_stroke,
        );
        ui.add(egui::Label::new(crate::components::styled(message, &t.type_small, t.error)).wrap());
    });
    if let Some(p) = proposal {
        ui.horizontal(|ui| {
            ui.add_space(indent + t.icon_sm);
            let kind = crate::components::Kind::Secondary;
            if crate::components::button(ui, kind, &p.button_text(), None, 0.0).clicked() {
                events.push(Event::Action("props.accept_tag_proposal", json!({})));
            }
        });
    }
}

/// What every row of a tree is drawn against: the cursor's key, the rows on show (a drag of marked rows takes them
/// all) and the shell (a row's right-click menu).
struct Tree<'a> {
    cursor: Option<&'a str>,
    visible: &'a [ShownRow],
    shell: &'a ShellModel,
}

/// The right-click menu of `row` of navigator `kind` (empty: none): the Pages tree's (`pages_tree_menu`),
/// else the row's own (`navigator_row_menu`).
fn row_menu(
    shell: &ShellModel,
    kind: NavKind,
    pages: bool,
    row: &ShownRow,
) -> Vec<ew_viewmodel::actions::ActionItem> {
    if pages {
        return ew_viewmodel::command_bar::pages_tree_menu(shell, row);
    }
    shell
        .nav(kind)
        .and_then(|n| n.table())
        .and_then(|t| t.nodes.iter().find(|n| n.key == row.key))
        .map(|node| ew_viewmodel::command_bar::navigator_row_menu(shell, kind, node))
        .unwrap_or_default()
}

/// What a plain click on row `key` of navigator `kind` selects, which a right-click does first too: the focus
/// to the navigator and the row selected; a page row (`page`) its page opened, with nothing selected on it.
pub(crate) fn select_row(kind: NavKind, key: &str, page: bool, events: &mut Vec<Event>) {
    let word = kind.word();
    events.push(Event::Action(
        "ui.focus",
        json!({"area": "navigator", "kind": word}),
    ));
    events.push(Event::Action(
        "navigator.select",
        json!({"kind": word, "keys": [key]}),
    ));
    if page {
        events.push(Event::Action("navigator.open", json!({"kind": word, "key": key})));
        events.push(Event::Action("select.set", json!({"ids": []})));
    }
}

/// One row: its glyph, its text, its input, drag and drop, and its AccessKit node.
fn row_ui(ui: &mut Ui, kind: NavKind, pages: bool, row: &ShownRow, tree: &Tree<'_>, events: &mut Vec<Event>) {
    let Tree {
        cursor,
        visible,
        shell,
    } = *tree;
    let is_cursor = cursor == Some(row.key.as_str());
    let mut fix_clicked = false;
    // The whole row takes a click and a drag, not only its text (a click, a right-click or a drag beside a short name
    // must not do nothing: a device dragged from its indent onto a panel page was not placed). It is registered before
    // the row's widgets, so the chevron, the name and a badge stay on top of it and it answers in the gaps between
    // them.
    let gap_rect = egui::Rect::from_min_size(
        egui::pos2(ui.max_rect().left(), ui.cursor().top()),
        egui::vec2(ui.max_rect().width(), ui.spacing().interact_size.y),
    );
    let gap = ui.interact(
        gap_rect,
        ui.scope_id().with(("row-gap", &row.key)),
        Sense::click_and_drag(),
    );
    if kind == NavKind::Messages && (row.marked || is_cursor) {
        let t = crate::theme::current(ui.ctx());
        ui.painter().rect_filled(gap_rect, 0.0, t.accent_subtle.color32());
        let bar = egui::Rect::from_min_max(
            egui::pos2(gap_rect.left() + 1.0, gap_rect.top() + 4.0),
            egui::pos2(gap_rect.left() + 3.0, gap_rect.bottom() - 4.0),
        );
        ui.painter()
            .rect_filled(bar, crate::theme::radius(t.radius_mark), t.accent.color32());
    }
    // A pointer's convenience only: the row's node for a screen reader and the keyboard is its name.
    ui.ctx().accesskit_node_builder(gap.id, |n| n.set_hidden());
    // F1 on the row: what its thing is, a finding's rule, else the list's section.
    crate::help::offer(ui, gap_rect, || {
        let under = ew_viewmodel::help::row_help(shell, kind, &row.key, &row.label);
        (under.topic, under.subject)
    });
    structure::paint_drop_highlight(ui, kind, shell, row, gap_rect);
    let (glyph_clicked, response) = ui
        .horizontal(|ui| {
            // The row's `space.4` padding (doc 16a §6.6), then 20 px of indent per level.
            let t = crate::theme::current(ui.ctx());
            ui.add_space(t.space_4 + t.size_tree_indent * (row.level.saturating_sub(1)) as f32);
            // The chevron column of a node (`chevron-right` closed, `chevron-down` open, `color.text.tertiary`), as
            // wide as the indent less the gap after it, so a child's title lines up under its parent's.
            let glyph = match row.expanded {
                Some(open) => {
                    let w = t.size_tree_indent - t.space_3;
                    let h = ui.spacing().interact_size.y;
                    let (rect, glyph) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
                    let name = strings::text(key!("action-navigator-toggle"));
                    glyph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                    ui.ctx()
                        .accesskit_node_builder(glyph.id, |n| n.set_expanded(open));
                    let icon = if open {
                        crate::icons::IconId::chevron_down
                    } else {
                        crate::icons::IconId::chevron_right
                    };
                    let colour = if glyph.hovered() {
                        t.text_primary
                    } else {
                        t.text_tertiary
                    };
                    crate::icons::paint(
                        ui.painter(),
                        icon,
                        egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(w)),
                        colour.color32(),
                        t.icon_stroke,
                    );
                    glyph.clicked()
                }
                None => false,
            };
            // A finding row's severity icon; a pending one is muted. Doc 16a §6.24:
            // the icon and the word; a severity group row has its icon in place of the folder.
            if let Some(look) = row.finding {
                crate::messages::severity_cell(ui, look);
            } else if kind == NavKind::Messages
                && let Some(severity) = ew_viewmodel::navigators::messages::group_severity(&row.key)
            {
                let look = ew_viewmodel::shell::FindingLook {
                    severity,
                    pending: false,
                };
                crate::messages::severity_icon(ui, look);
            }
            // Doc 16a §6.6: the current page in `type.body.strong`; the badges are chips after the
            // text, not bracketed words.
            let font = if row.current {
                crate::theme::font(&t.type_body_strong)
            } else {
                egui::TextStyle::Body.resolve(ui.style())
            };
            let rich = egui::RichText::new(&row.label).font(font.clone());
            let rich = match row.finding {
                Some(look) if look.pending => rich.color(t.text_tertiary.color32()),
                _ => rich,
            };
            // While a station's rack is on show no page is: the page it was opened from is marked again once the keys
            // are in the list.
            let away = pages
                && shell.page_on_show().is_none()
                && !matches!(shell.focus(), Some(Focus::Navigator(_)));
            let selected = !away && (row.marked || is_cursor);
            let button = egui::Button::selectable(selected, rich)
                .frame(false)
                .sense(Sense::click_and_drag())
                .truncate();
            // The badges right-aligned (doc 16a §6.6, §6.24) at the row's
            // `space.4` padding, the title cut with an ellipsis before them and whole in its tooltip. A finding's
            // `fix`, `waived` and `pending` are status badges (its severity word is the severity cell's); a Messages
            // rule row's finding count is a count badge; another navigator's badges are caption chips.
            // Doc 16a §6.24: a Messages group or rule row's count stands `space.2` after its name, not at the
            // row's far end.
            let counts: Vec<usize> = if kind == NavKind::Messages && row.finding.is_none() {
                row.badges
                    .iter()
                    .zip(&row.badge_codes)
                    .filter(|(_, code)| crate::messages::finding_badge(code).is_none())
                    .filter_map(|(b, _)| b.parse::<usize>().ok())
                    .collect()
            } else {
                Vec::new()
            };
            let counts_w: f32 = counts
                .iter()
                .map(|n| crate::components::count_badge_layout(ui, &t, *n).1.x + t.space_2)
                .sum();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(t.space_4);
                // The location tag of a Messages finding row sits at the row's far right (`103-B2`).
                if kind == NavKind::Messages
                    && let Some(loc) = &row.location
                {
                    let col = if selected {
                        t.text_secondary
                    } else {
                        t.text_tertiary
                    };
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(loc)
                                .font(crate::theme::font(&t.type_small))
                                .color(col.color32()),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend),
                    );
                }
                // The meta column at the row's end (doc 16a §6.6): a PLC module's slot and addresses.
                if let Some(meta) = &row.meta {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(meta)
                                .font(crate::theme::font(&t.type_small))
                                .color(t.text_tertiary.color32()),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend),
                    );
                }
                // A station's row carries its Station view button, always shown (doc 10-window, the PLC navigator), and so
                // does a valve terminal's row of the Fluid navigator that is a PLC station.
                if let Some(station) = &row.station {
                    let label = strings::text(key!("nav-station-view"));
                    let button = ui.add(egui::Button::new(
                        egui::RichText::new(label).font(crate::theme::font(&t.type_small)),
                    ));
                    if button.clicked() {
                        events.push(Event::Action("plc.rack_editor", json!({ "station": station })));
                    }
                }
                // A status badge from its code, a chip and a count from the words.
                for (b, code) in row.badges.iter().zip(&row.badge_codes).rev() {
                    if kind != NavKind::Messages {
                        let chip = crate::components::caption_chip(ui, b);
                        // A device no page draws: why its tag shows `?`.
                        if code == ew_viewmodel::ew_api::output::NOT_DRAWN
                            && matches!(kind, NavKind::Devices | NavKind::Plc)
                        {
                            chip.tip(strings::text(key!("nav-badge-not-drawn-tip")));
                        // A library copy's state says what it means.
                        } else if kind == NavKind::Libraries
                            && let Some(tip) = ew_viewmodel::navigators::library_state_tip(code)
                        {
                            chip.tip(&tip);
                        // A word a panel builder may read otherwise says what it means here (`spare`, and a
                        // channel no page draws).
                        } else if let Some(tip) = strings::lookup(&format!("nav-badge-{code}-tip")) {
                            chip.tip(tip);
                        }
                    } else if code == ew_viewmodel::ew_api::output::FIX_ALL {
                        // A group whose findings' fixes are of one kind: Fix all (n)… on its row.
                        if let Some((group, n)) = shell.fix_all_offer(&row.key) {
                            let label = strings::format(key!("messages-fix-all"), &[&n.to_string()]);
                            let button = ui.add(egui::Button::new(
                                egui::RichText::new(label).font(crate::theme::font(&t.type_small)),
                            ));
                            if button.clicked() {
                                events.push(Event::Action("messages.fix_all", json!({ "key": group })));
                            }
                        }
                    } else if let Some(status) = crate::messages::finding_badge(code) {
                        let badge = crate::components::status_badge(ui, status);
                        // The Fix badge opens the finding's quick fix, as the detail's Fix… does (a click
                        // on it did nothing, and the error stayed).
                        if status == crate::components::Badge::Fix {
                            let button = ui.interact(badge.rect, badge.id.with("fix"), Sense::click());
                            button.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, true, status.word())
                            });
                            crate::command_bar::state_overlay(ui, &t, &button, true, t.radius_sm);
                            let button = button.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let button = if let Some(tip) = &row.fix_tip {
                                button.tip(strings::format(key!("messages-row-fix-tip"), &[tip]))
                            } else {
                                button
                            };
                            fix_clicked |= button.clicked();
                        }
                    }
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let room = ui.available_width() - 2.0 * ui.spacing().button_padding.x - counts_w;
                    let full = ui
                        .painter()
                        .layout_no_wrap(row.label.clone(), font, t.text_primary.color32())
                        .size()
                        .x;
                    let response = if counts.is_empty() {
                        ui.add(button)
                    } else {
                        // The frameless name button ends at its text; the count follows `space.2` after it.
                        let width = full.min(room.max(0.0)) + 2.0 * ui.spacing().button_padding.x;
                        ui.spacing_mut().item_spacing.x = 0.0;
                        // Left-aligned in at most `width`: the button keeps its own size, so the name stays at its
                        // indent and the count follows the button.
                        let response = ui
                            .allocate_ui_with_layout(
                                egui::vec2(width, ui.spacing().interact_size.y),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| ui.add(button),
                            )
                            .inner;
                        for n in &counts {
                            ui.add_space(t.space_2);
                            crate::components::count_badge(ui, *n);
                        }
                        response
                    };
                    let response = if full > room {
                        response.tip(&row.label)
                    } else {
                        response
                    };
                    (glyph, response)
                })
                .inner
            })
            .inner
        })
        .inner;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::TreeItem, true, row.marked, &row.name));
    // A device's row shows its part's card on hover, read only when hovered; a valve terminal's says its kind
    // first.
    let response = if kind == NavKind::Devices {
        let device = tree
            .shell
            .nav(kind)
            .and_then(|n| n.node_of(&row.key))
            .and_then(|(_, n)| n.records.first().copied());
        match device {
            Some(device) => crate::part_card::hover(response, || {
                (
                    tree.shell.terminal_kind_words(device),
                    tree.shell.device_part_card(device),
                )
            }),
            None => response,
        }
    } else {
        response
    };
    // The gap's clicks and drags are the row's; the node and the menu stay the name's.
    let response = response.union(gap);
    let (level, position, size, expanded, marked) =
        (row.level, row.position, row.set_size, row.expanded, row.marked);
    ui.ctx().accesskit_node_builder(response.id, |n| {
        n.set_level(level);
        n.set_selected(marked);
        n.set_position_in_set(position);
        n.set_size_of_set(size);
        if let Some(e) = expanded {
            n.set_expanded(e);
        }
    });
    let word = kind.word();
    if glyph_clicked {
        let action = if pages {
            ("pages.toggle", json!({"key": row.key}))
        } else {
            ("navigator.toggle", json!({"kind": word, "key": row.key}))
        };
        events.push(Event::Action(action.0, action.1));
        return;
    }
    if fix_clicked {
        events.push(Event::Action(
            "navigator.row",
            json!({"kind": word, "key": row.key}),
        ));
        events.push(Event::Action("messages.fix", json!({"key": row.key})));
        return;
    }
    // The row's right-click menu, built only while it opens or is open; the right-click selects the row first, unless
    // it is marked already, so the entries act on it.
    if response.secondary_clicked() || response.context_menu_opened() {
        let menu = row_menu(shell, kind, pages, row);
        if !menu.is_empty() {
            if response.secondary_clicked() && !row.marked {
                select_row(kind, &row.key, pages && row.openable, events);
            }
            crate::menu::row_context_menu(&response, |ui| {
                crate::menu::items(ui, &menu, events);
            });
        }
    }
    // Drag sources.
    match &row.drag {
        Some(DragSource::Page(folio)) => {
            let folios: Vec<String> = if row.marked {
                visible
                    .iter()
                    .filter(|r| r.marked)
                    .filter_map(|r| match &r.drag {
                        Some(DragSource::Page(f)) => Some(f.clone()),
                        _ => None,
                    })
                    .collect()
            } else {
                vec![folio.clone()]
            };
            response.dnd_set_drag_payload(PagesDrag(folios));
        }
        Some(DragSource::Function(id)) => response.dnd_set_drag_payload(FunctionDrag(id.clone())),
        Some(DragSource::Channel(id)) => response.dnd_set_drag_payload(ChannelDrag(id.clone())),
        Some(DragSource::Macro(key)) => response.dnd_set_drag_payload(MacroDrag(key.clone())),
        Some(DragSource::Device(id)) => response.dnd_set_drag_payload(DeviceDrag(id.clone())),
        Some(DragSource::Gland(cables)) => response.dnd_set_drag_payload(GlandDrag(cables.clone())),
        Some(DragSource::Station(id)) => response.dnd_set_drag_payload(StationDrag(id.clone())),
        _ => structure::set_drag_payload(row, visible, &response),
    }
    if structure::handle_drop(kind, row, &response, events) {
        return;
    }
    // A card dropped on a station's row of the PLC navigator is attached to it; one that cannot be is refused in words.
    // Asked for by its type ([`structure::released`]), so a drag of anything else is not taken.
    if kind == NavKind::Plc
        && row.role == ew_viewmodel::navigators::NavRole::Station.word()
        && let Some(payload) = structure::released::<DeviceDrag>(&response)
        && let Some(station) = row
            .key
            .rsplit('/')
            .next()
            .and_then(|s| s.strip_prefix("station:"))
    {
        events.push(Event::Action(
            "plc.attach_cards",
            json!({"station": station, "card": payload.0}),
        ));
        return;
    }
    // A section header dropped on another section's header: the sections go before it (doc 03 §6); on the Front
    // matter's header it is refused in words. Asked for by its type ([`structure::released`]).
    if pages && let Some(payload) = structure::released::<structure::SectionDrag>(&response) {
        let before = match &row.drag {
            Some(DragSource::Section(target)) if !payload.0.contains(target) => Some(target.as_str()),
            _ if row.key == "s:front" => Some("front"),
            _ => None,
        };
        if let Some(before) = before {
            events.push(Event::Action(
                "sections.reorder",
                json!({"sections": payload.0, "before": before}),
            ));
        }
        return;
    }
    // A drop of pages on a row of the Pages navigator, asked for by its type ([`structure::released`]).
    if pages && let Some(payload) = structure::released::<PagesDrag>(&response) {
        let pages = payload.0.clone();
        match &row.drag {
            Some(DragSource::Page(target)) => {
                if !pages.contains(target) {
                    events.push(Event::Action(
                        "pages.reorder",
                        json!({"pages": pages, "before": target}),
                    ));
                }
            }
            // On a section header: at the end of that section (the front matter's: `s:front`).
            _ if row.expanded.is_some() => {
                let section = row.key.strip_prefix("s:").filter(|n| *n != "front").unwrap_or("");
                events.push(Event::Action(
                    "pages.reorder",
                    json!({"pages": pages, "section": section}),
                ));
            }
            _ => {}
        }
        return;
    }
    let modifiers = ui.input(|i| i.modifiers);
    if response.clicked_by(PointerButton::Middle) {
        if row.openable {
            open(events, kind, pages, &row.key, true);
        }
    } else if response.double_clicked() {
        // A double click toggles a non-openable section/group header, and otherwise acts like Enter (e.g. a
        // finding row in Messages whose `navigator.open` resolves or highlights its subject).
        if !row.openable && row.expanded.is_some() {
            if pages {
                events.push(Event::Action("pages.toggle", json!({ "key": row.key })));
            } else {
                events.push(Event::Action(
                    "navigator.toggle",
                    json!({ "kind": word, "key": row.key }),
                ));
            }
        } else {
            open(events, kind, pages, &row.key, false);
        }
    } else if response.clicked() {
        events.push(Event::Action(
            "ui.focus",
            json!({"area": "navigator", "kind": word}),
        ));
        if modifiers.command {
            events.push(Event::Action(
                "navigator.mark",
                json!({"kind": word, "key": row.key}),
            ));
        } else if modifiers.shift {
            events.push(Event::Action(
                "navigator.row",
                json!({"kind": word, "key": row.key, "extend": true}),
            ));
        } else {
            events.push(Event::Action(
                "navigator.select",
                json!({"kind": word, "keys": [row.key]}),
            ));
            // Doc 16a §6.6: a single click on a page row opens that page; Ctrl-click and Shift-click
            // only mark rows, and a double click still opens.
            if pages && row.openable {
                open(events, kind, pages, &row.key, false);
            }
        }
    }
}

/// The reorder card in the Pages pane (doc 16a §6.23): "Move pages" or "Move sections" with its revision and
/// status badge, "106 → 103, 103 → 106 · <n> tags, <m> cross-reference texts", Apply and Cancel.
fn reorder_card(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let Some(card) = shell.property_grid().card() else {
        return;
    };
    let CardOrigin::Reorder { notices } = &card.origin else {
        return;
    };
    let summary = ew_viewmodel::properties::reorder_line(card, notices);
    let card = crate::components::InlineCard {
        title: strings::text(ew_viewmodel::properties::reorder_title(card)),
        summary: &summary,
        apply: "navigator.apply",
        strip: true,
    };
    crate::components::inline_card(ui, shell, card, events, |_, _| {});
}

/// Why cable glands do not wait on the side, the top or the bottom on show (`Whole::gland_note`): each cable
/// with its reason, else the reason counted, above the rows of Unplaced devices in `type.small` `color.text.secondary`
/// with the `space.4` gutter, its cure a Secondary button after it.
fn gland_note(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let Some(note) = shell.gland_note() else {
        return;
    };
    let why = if note.each.is_empty() {
        note.summary
    } else {
        note.each.join("\n")
    };
    let cure = note.cure;
    let t = crate::components::tokens(ui);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(
            crate::theme::margin_px(t.space_4),
            crate::theme::margin_px(t.space_1),
        ))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::components::small_secondary(&t, &why));
                if let Some(cure) = cure
                    && crate::components::button(
                        ui,
                        crate::components::Kind::Secondary,
                        &cure.label,
                        None,
                        0.0,
                    )
                    .clicked()
                {
                    events.push(Event::Action(cure.action, cure.params));
                }
            });
        });
}

/// The notes of the table `kind` under its grid (doc 11 §5.7, §8.4 rule 22): the information icon and the first note in
/// `type.small` `color.text.secondary`, cut at the pane, every note in its tooltip.
fn table_notes(ui: &mut Ui, shell: &ShellModel, kind: NavKind) {
    let notes = shell.table_notes(kind);
    let Some(first) = notes.first() else {
        return;
    };
    let t = crate::components::tokens(ui);
    let line = strings::format(key!("table-notes"), &[&notes.len().to_string(), first]);
    let frame =
        egui::Frame::new().inner_margin(egui::Margin::symmetric(crate::theme::margin_px(t.space_4), 0));
    egui::Panel::bottom(ui.scope_id().with("table-notes"))
        .resizable(false)
        .exact_size(t.size_row)
        .frame(frame)
        .show(ui, |ui| {
            let rect = ui.max_rect();
            let icon = egui::Rect::from_min_size(
                egui::pos2(rect.left(), rect.center().y - t.icon_sm / 2.0),
                egui::vec2(t.icon_sm, t.icon_sm),
            );
            crate::icons::paint(
                ui.painter(),
                crate::icons::IconId::info_circle,
                icon,
                t.text_secondary.color32(),
                t.icon_stroke,
            );
            let text = egui::Rect::from_min_max(egui::pos2(icon.right() + t.space_2, rect.top()), rect.max);
            crate::components::paint_text(
                ui,
                text,
                &line,
                crate::theme::font(&t.type_small),
                t.text_secondary,
            );
            ui.interact(rect, ui.scope_id().with("table-notes-tip"), Sense::hover())
                .tip(notes.join("\n").as_str());
        });
}

/// The table card in the pane of the navigator whose gesture it holds (doc 16a §6.23): the
/// title with the gesture and its counts, the pasted columns that were ignored, every invalid or ambiguous cell (row,
/// column, text, reason) with a button per reading (`table.resolve`) and Drop (`table.drop`), then Apply and Cancel.
fn table_card(ui: &mut Ui, shell: &ShellModel, kind: NavKind, events: &mut Vec<Event>) {
    let (Some(_), Some(gesture)) = (shell.property_grid().card(), shell.table_gesture()) else {
        return;
    };
    if gesture.nav != kind {
        return;
    }
    let title = gesture.title();
    let summary = gesture.ignored.join(", ");
    let card = crate::components::InlineCard {
        title: &title,
        summary: &summary,
        apply: "navigator.apply",
        strip: false,
    };
    crate::components::inline_card(ui, shell, card, events, |ui, events| {
        use crate::components::{Kind, button};
        for (i, c) in gesture.cells.iter().enumerate() {
            if !c.blocking() {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                let what = c.reason().unwrap_or_default();
                ui.label(format!(
                    "{} · {} · {} · {what}",
                    c.row_label,
                    c.column_words(),
                    c.text
                ));
                if let ew_viewmodel::navigators::table::CellValue::Ambiguous(readings) = &c.value {
                    for (k, (text, _)) in readings.iter().enumerate() {
                        if button(ui, Kind::Secondary, text, None, 0.0).clicked() {
                            events.push(Event::Action(
                                "table.resolve",
                                json!({"cell": i + 1, "choice": k + 1}),
                            ));
                        }
                    }
                }
                // Drop is a Secondary button beside the readings (doc 16a §6.21), not bare text.
                if button(
                    ui,
                    Kind::Secondary,
                    strings::text(key!("card-table-drop")),
                    None,
                    0.0,
                )
                .clicked()
                {
                    events.push(Event::Action("table.drop", json!({ "cell": i + 1 })));
                }
            });
        }
    });
}

/// The chip line "Not on this page" above the canvas (doc 16a §6.24): the label in `type.small` `color.text.secondary`, then
/// one jump chip (doc 16a §6.24) per chip, reading what it does ("Go to page 1, A0"), that opens the page and selects
/// the drawable there; on a bus page that does not draw the device yet, Put it here beside them.
pub(crate) fn chip_line(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let chips = shell.chips();
    if chips.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let t = crate::components::tokens(ui);
        ui.label(crate::components::small_secondary(
            &t,
            strings::text(key!("chips-label")),
        ));
        for c in chips {
            let text = c.words();
            let response = crate::components::jump_chip(ui, &text, &text);
            if response.clicked() {
                events.push(Event::Action("page.goto", json!({ "folio": c.folio })));
                events.push(Event::Action(
                    "select.set",
                    json!({ "ids": [c.record.to_string()] }),
                ));
            }
        }
        if let Some(device) = shell.chip_put_here() {
            let put = strings::text(key!("chip-put-here"));
            if crate::components::button(ui, crate::components::Kind::Secondary, put, None, 0.0).clicked() {
                events.push(Event::Action(
                    "bus.put_station",
                    json!({ "station": device.to_string() }),
                ));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty navigator shows the icon of the rail's entry that opens it: Macros its `template`, the PLC grid the
    /// PLC's; Messages, which has no entry, its own.
    #[test]
    fn an_empty_navigator_shows_its_rail_icon() {
        use crate::icons::IconId;
        assert_eq!(empty_texts(NavKind::Macros).0, IconId::template);
        assert_eq!(empty_texts(NavKind::PlcGrid).0, IconId::cpu);
        assert_eq!(empty_texts(NavKind::Messages).0, IconId::circle_check);
    }
}
