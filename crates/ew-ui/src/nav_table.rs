// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A navigator's table mode in the window on egui_table: the shell's table rows (the
//! navigator's `visible` rows while it is in table mode) drawn as a virtualised table whose key column is frozen at the
//! left (egui_table's sticky column), with one header row of sort buttons, the column chooser, the cell editor and the
//! pattern fill dialog.
//!
//! **Input.** A click on a cell moves the cell cursor there (`table.cell`) and marks its row as a click on a tree row
//! does (`navigator.select`, Ctrl `navigator.mark`, Shift `navigator.row` with `extend`); a double click edits it
//! (`table.edit`). A header click sorts by that column (`navigator.sort`), a second click on the sorted column
//! reverses it. While the table has the focus: the arrows move the cell cursor (`table.cell` with `step` or
//! `across`), Tab and Shift+Tab move it across, Home and End go to the first and last column, Ctrl+Home and Ctrl+End
//! to the first and last row, Shift+Up and Shift+Down extend the marked range, Enter opens the row, Ctrl+Enter applies
//! the table card, and a printable character starts editing the cursor cell with it (`table.input`). F2, Delete,
//! Ctrl+D, Ctrl+Shift+D, Space and the clipboard's events are the window's (the registry and `App::route_keys`). In the
//! cell editor Enter commits the cursor row and goes down (`table.commit {down}`), Ctrl+Enter every marked row
//! (`all`), Escape reverts
//! (`ui.dismiss`, the Escape chain), and leaving it commits.
//!
//! **Accessibility.** The table is the focusable node with the role `Table` named `<navigator> table`; a header cell is
//! a button named `Sort by <column label>` (the sorted one adds ", sorted ascending" or ", sorted
//! descending"); a cell is a node with the role `Cell` named `<column label> <cell text>,
//! row <i> of <n>`, with `, read-only` for a read-only cell.
//!
//! **The strip editor.** An accessory row is a row of the grid like a terminal row; its texts are
//! `color.text.secondary` (a fitting between the terminals, not a terminal), except its editable Part cell. While
//! `strip.add_accessory` finds several parts, the chooser list of doc 16a §6.22 (its first use) opens under the cursor
//! row: a `ListBox` named by its question, its rows `ListBoxOption`s with position and set size; Up and Down (wrapping),
//! Home and End move the active row, Enter or a click picks (`strip.add_accessory` again with `kind` and `part`), Escape
//! closes it (`ui.dismiss`).

use std::collections::BTreeSet;

use std::sync::Arc;

use egui::{FontId, Key, Modifiers, Rect, RichText, Sense, StrokeKind, Ui, pos2, vec2};
use egui_table::{CellInfo, Column, HeaderCellInfo, HeaderRow, Table, TableDelegate};
use ew_viewmodel::ew_api::output::NavTable;
use ew_viewmodel::key;
use ew_viewmodel::navigators::table::cell_reason;
use ew_viewmodel::navigators::{NavKind, NavRole, Navigator, SortBy, VisRow};
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::strings;
use serde_json::{Value, json};

use crate::app::Event;
use crate::components::Tip as _;
use crate::fields::{TypedField, field_id, kept_field};
use crate::icons::{self, IconId};
use crate::theme::{self, Rgba, Tokens, TypeToken};

/// A navigator's table between frames.
#[derive(Default)]
pub(crate) struct TableUi {
    /// The pattern fill dialog's text.
    pattern: String,
    /// Whether the pattern dialog was on show last frame.
    pattern_open: bool,
    /// The cursor cell last scrolled to (row key, column on show) and the row's position among the rows on show.
    scrolled_to: Option<((String, usize), Option<usize>)>,
    /// The cell whose edit was open last frame.
    edited: Option<(usize, usize)>,
    /// How many cells the last frame painted (tests: the virtualisation).
    pub(crate) painted: usize,
    /// The row the chooser list was opened at, while it is open.
    chooser_for: Option<String>,
    /// The chooser list's active row.
    chooser_active: usize,
    /// The grid's width last frame (a resize re-fills the capped columns).
    pane_width: Option<f32>,
    /// The headings on show last frame: a column shown or hidden, and another language, share the room out again, as a
    /// resize does.
    headings: Vec<String>,
    /// The key of the column the rows were sorted by last frame: a new sort column re-sizes it and the old one, so that
    /// a header keeps its whole word beside its sort icon.
    sorted_by: Option<String>,
    /// How the cursor's column is aligned again in the next frame, when the scroll that brought it into
    /// view left it cut by the frozen key column (or, while it fits, by the grid's right edge).
    realign: Option<egui::Align>,
    /// After a scroll to the cursor's column, its cell as laid out in the last frame and how many frames
    /// more the grid waits for it to come to rest before it checks the column's place.
    settling: Option<(Rect, u8)>,
    /// The columns that grow to their content in the next frame (a cell cut a text not cut before).
    grow: Vec<String>,
    /// The (column key, text) pairs a column has grown for once.
    cut_seen: std::collections::BTreeSet<(String, String)>,
}

/// How far the grid's focus ring is inset into the pane (doc 16a §6.21: 1 px).
const RING_INSET: f32 = 1.0;

/// The most frames the grid waits for a scroll to its cursor's column to come to rest.
const SETTLE_FRAMES: u8 = 30;

/// The egui_table ID of the column with key `key` (its width survives hiding and reordering).
fn column_id(key: &str) -> egui::Id {
    egui::Id::unique(("nav-table-column", key))
}

/// The key of a column on show.
fn column_key(table: &NavTable, shown: &[usize], i: usize) -> Option<String> {
    shown.get(i).map(|c| table.columns[*c].key.clone())
}

impl TableUi {
    /// Paints the table of navigator `nav` (in table mode) into `ui`; `focus` is the focusable table node and whether
    /// the shell's focus is on this navigator. Returns `false` when the table has no row to show, so that the caller
    /// paints its empty state (doc 16a §6.17) where the grid would be.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        nav: &Navigator,
        shell: &ew_viewmodel::shell::ShellModel,
        preview: Option<Result<Vec<String>, String>>,
        focus: (egui::Id, bool),
        events: &mut Vec<Event>,
    ) -> bool {
        let writable =
            ew_viewmodel::actions::find("table.edit").is_some_and(|a| a.enabled_now(shell).is_ok());
        let (table_id, ours) = focus;
        let kind = nav.kind;
        let (Some(table), Some(mode)) = (nav.table(), nav.table_mode()) else {
            return true;
        };
        let shown = mode.shown_columns(table);
        let rows = nav.visible();
        let cursor_key = nav.cursor_key();
        let cursor_row = cursor_key
            .as_ref()
            .and_then(|k| rows.iter().position(|r| table.nodes[r.node as usize].key == *k));
        let cursor_col = mode
            .cursor_column(table)
            .and_then(|c| shown.iter().position(|s| *s == c));
        // Doc 16a §6.21: rows of `size.row`, the header `size.table_header`, columns start at `size.table_column`
        // (egui_table sizes them to their content on the first frame) within its range.
        let tokens = crate::theme::current(ui.ctx());
        // The edit's error (the column chooser is on the pane's tool line).
        if let Some(e) = mode.error() {
            ui.horizontal(|ui| {
                ui.add_space(tokens.space_4);
                ui.colored_label(tokens.error.color32(), e);
            });
        }
        // The pattern fill dialog.
        self.pattern_dialog(ui, nav, preview, events);
        // No row (an empty navigator, or a filter without hits): the caller's empty state, not a bare header.
        if rows.is_empty() {
            self.painted = 0;
            self.scrolled_to = None;
            return false;
        }
        // The cell being edited, and one whose text was refused after its edit was closed.
        let place = |row: &str, column: &str| {
            let row = rows
                .iter()
                .position(|x| table.nodes[x.node as usize].key == row)?;
            let col = shown.iter().position(|s| table.columns[*s].key == column)?;
            Some((row, col))
        };
        let edit = mode.edit();
        let edit_cell = edit.and_then(|e| place(&e.row, &e.column));
        let held_cells = (shell.texts_refused().chain(shell.being_typed()))
            .filter_map(|t| match &t.field {
                Field::TableCell { kind: k, row, column } if *k == kind => place(row, column),
                _ => None,
            })
            .collect();
        // The cursor cell is scrolled into view when it moved, also when its row moved under it (an edit that re-sorts
        // the rows keeps the edited row in view), and when its edit opens: what is typed goes to a field on screen.
        let cursor_cell = cursor_key.clone().zip(cursor_col).map(|c| (c, cursor_row));
        let opens = edit_cell.is_some() && self.edited.is_none();
        self.edited = edit_cell;
        let scroll = (opens || cursor_cell != self.scrolled_to)
            .then(|| cursor_row.zip(cursor_col))
            .flatten();
        self.scrolled_to = cursor_cell;
        let sort = match &nav.sort {
            SortBy::Column(k) => shown
                .iter()
                .position(|s| table.columns[*s].key == *k)
                .map(|i| (i, nav.descending)),
            SortBy::Label | SortBy::Order => None,
        };
        let area = ui.available_rect_before_wrap();
        // A resize of the grid re-sizes the capped columns (the Pages Title, the Libraries Name) to the
        // new room, and a column's range scales with the grid: `size.table_column.max` or the grid's width.
        let headings: Vec<String> = shown.iter().map(|c| table.columns[*c].label.clone()).collect();
        let reheaded = !self.headings.is_empty() && self.headings != headings;
        self.headings = headings;
        let resized = self.pane_width.is_some_and(|w| (w - area.width()).abs() > 0.5) || reheaded;
        // A table without a filling column shares the room its columns leave among them, so a resize
        // sizes every column again.
        let shares = !shown.iter().any(|c| capped(kind, &table.columns[*c].key));
        self.pane_width = Some(area.width());
        let max = column_max(&tokens, area.width());
        let sorted_by = match &nav.sort {
            SortBy::Column(k) => Some(k.clone()),
            SortBy::Label | SortBy::Order => None,
        };
        let resorted = std::mem::replace(&mut self.sorted_by, sorted_by.clone());
        let resorted = (resorted != sorted_by).then_some((resorted, sorted_by));
        let columns: Vec<Column> = shown
            .iter()
            .map(|c| {
                let key = &table.columns[*c].key;
                let sort_changed = resorted
                    .as_ref()
                    .is_some_and(|(old, new)| old.as_ref() == Some(key) || new.as_ref() == Some(key));
                // A text typed or changed that its column cut widens the column once, up to its range's end (a PLC
                // grid's Symbol "CLAMP_RETRACTED" would read "CLAMP_RETR…").
                let grows = self.grow.iter().any(|g| g == key);
                Column::new(tokens.size_table_column)
                    .range(tokens.size_table_column_min..=max)
                    .id(column_id(key))
                    .auto_size_this_frame((resized && (shares || capped(kind, key))) || sort_changed || grows)
            })
            .collect();
        let mut t = Table::new()
            .id_salt(("nav-table", kind.word()))
            .num_rows(rows.len() as u64)
            .columns(columns)
            .num_sticky_cols(1)
            .headers([HeaderRow::new(tokens.size_table_header)]);
        if let Some((r, c)) = scroll {
            t = t.scroll_to_row(r as u64, None).scroll_to_column(c, None);
            // The key column itself is never cut.
            self.settling = (c > 0).then_some((Rect::NOTHING, SETTLE_FRAMES));
        } else if let (Some(align), Some(c)) = (self.realign.take(), cursor_col) {
            t = t.scroll_to_columns(c..=c, Some(align));
            self.settling = Some((Rect::NOTHING, SETTLE_FRAMES));
        }
        self.realign = None;
        // The grid has the keyboard: the cursor cell's ring is 2 px, 1 px otherwise (doc 16a §6.21).
        // The shell's focus decides in the frame it moves (egui's follows a frame later).
        let focused = ours && ui.memory(|m| m.has_focus(table_id));
        let mut delegate = Delegate {
            tokens: tokens.clone(),
            focused,
            area,
            kind,
            table,
            rows: &rows,
            shown: &shown,
            cursor: cursor_row.zip(cursor_col),
            marked: nav.marked(),
            sort,
            edit: edit_cell,
            held: held_cells,
            edited: edit.map_or("", |e| &e.buffer),
            error: mode.error().is_some(),
            commit_hint: shell.table_edit_hint(kind),
            shell,
            writable,
            events,
            painted: 0,
            cursor_rect: None,
            cursor_cell: None,
            key_right: None,
            others: None,
            cut: Vec::new(),
        };
        let column_ids: Vec<(egui::Id, String)> = shown
            .iter()
            .map(|c| (column_id(&table.columns[*c].key), table.columns[*c].label.clone()))
            .collect();
        ui.scope_builder(egui::UiBuilder::new().accessibility_parent(table_id), |ui| {
            // The rows are clipped to the grid's rect, so the top of the row past the
            // last one in view does not show as a ghost row under the grid's border.
            ui.set_clip_rect(ui.clip_rect().intersect(area));
            // Doc 16a §6.21: the header band in `color.surface.sunken` across the grid with a 1-px
            // `color.border.subtle` line under it; the resize handles are invisible at rest and a 1-px `color.accent`
            // line on hover and while dragging (egui_table paints them with the widget strokes).
            let band = Rect::from_min_size(area.min, vec2(area.width(), tokens.size_table_header));
            ui.painter()
                .rect_filled(band, theme::SQUARE, tokens.surface_sunken.color32());
            ui.painter().hline(
                band.x_range(),
                band.bottom() - tokens.border_width / 2.0,
                theme::stroke(tokens.border_width, tokens.border_subtle),
            );
            // The scroll bars stay on show while columns or rows overflow (egui's thin bars, visible when
            // dormant, the handle in the widgets' foreground colour since the theme's widget fill is the panel's), so
            // a grid wider than its pane shows that it scrolls sideways. That foreground is the text colour, a
            // near-white bar on the dark panel; the handle is a component boundary, so at rest it takes
            // `color.border.control` (3:1 on the panel in both themes) and `color.text.secondary` under the pointer
            // and while dragged. The grid's own texts are painted with explicit colours, so nothing else changes.
            // The bars sit inside the focus ring (inset `RING_INSET`, `focus_width` wide), not on it.
            crate::components::visible_scroll_bars(ui, &tokens, RING_INSET + tokens.focus_width);
            let w = &mut ui.visuals_mut().widgets;
            w.noninteractive.bg_stroke = egui::Stroke::NONE;
            w.hovered.bg_stroke = theme::stroke(tokens.border_width, tokens.accent);
            w.active.bg_stroke = theme::stroke(tokens.border_width, tokens.accent);
            let id = t.get_id(ui);
            t.show(ui, &mut delegate);
            // The strip editor's side columns in a wide window: the width its columns lack is reported, and
            // the dock widens the left column by it (as far as its default share may grow). The
            // Libraries table likewise, so that its State column (an unreadable library's reason) is in reach, the
            // Connections table, so that the lengths are typed where the ends are read (doc 13 §12), and the Fluid
            // table, so that a tube's columns show without a drag (doc 11 §7).
            if matches!(
                kind,
                NavKind::Strips | NavKind::Libraries | NavKind::Connections | NavKind::Fluid
            ) {
                let widths = egui_table::TableState::load(ui.ctx(), id).map(|s| s.col_widths);
                let need: f32 = column_ids
                    .iter()
                    .filter_map(|(c, _)| widths.as_ref().and_then(|w| w.get(c).copied()))
                    .sum();
                crate::dock::report_left_lack(ui, need - area.width());
            }
            // egui_table's column resize handles are `interact` areas without a role or a name: they are named here
            // ("Resize <label> column", a splitter) so that every focusable node has a name (ADR-0014 amendment 2).
            for (column, label) in &column_ids {
                let handle = id.with(*column).with("resize");
                if ui.ctx().has_accesskit_node(handle) {
                    let name = strings::format(key!("table-resize"), &[label]);
                    ui.ctx().accesskit_node_builder(handle, |n| {
                        n.set_role(egui::accesskit::Role::Splitter);
                        n.set_label(name);
                    });
                }
            }
        });
        self.painted = delegate.painted;
        // The columns that cut a text not cut before grow in the next frame; a text cut again after that (the column
        // at its range's end, or narrowed by hand) keeps its ellipsis and its tooltip.
        self.grow.clear();
        for (column, text) in delegate.cut {
            if self.cut_seen.insert((column.clone(), text)) && !self.grow.contains(&column) {
                self.grow.push(column);
            }
        }
        if !self.grow.is_empty() {
            ui.ctx().request_repaint();
        }
        // A column the grid scrolls into view lands whole to the right of the frozen key column, and one
        // wider than the room with its left edge there. egui scrolls as little as it can and left the column cut under
        // the key column at the floor; such a column is aligned again in the next frame: at its left edge when the key
        // column cuts it, at its right edge when the grid's edge cuts one that fits.
        // The check waits until the scroll (animated or not) has come to rest, so a column the user scrolls away
        // from afterwards stays where the user put it.
        if let Some((last, left)) = self.settling.take() {
            match (delegate.cursor_cell, delegate.key_right) {
                (Some(cell), Some(key)) if cell == last => {
                    let room = area.right() - key;
                    self.realign = if cell.left() < key - 0.5 {
                        Some(egui::Align::Min)
                    } else if cell.right() > area.right() + 0.5 && cell.width() <= room {
                        Some(egui::Align::Max)
                    } else {
                        None
                    };
                }
                (Some(cell), Some(_)) if left > 0 => self.settling = Some((cell, left - 1)),
                _ if left > 0 => self.settling = Some((last, left - 1)),
                _ => {}
            }
            if self.realign.is_some() || self.settling.is_some() {
                ui.ctx().request_repaint();
            }
        }
        let anchor = delegate.cursor_rect;
        // Doc 16a §6.21: the grid is the focusable node, so while it has the keyboard the focus ring of §6.1
        // (2-px `color.focus`, `radius.sm`) is drawn around the whole grid, inset 1 px into the pane.
        if focused {
            ui.painter().rect_stroke(
                area.shrink(RING_INSET),
                theme::radius(tokens.radius_sm),
                theme::stroke(tokens.focus_width, tokens.focus),
                StrokeKind::Inside,
            );
        }
        self.chooser_list(ui, nav, anchor, events);
        true
    }

    /// The chooser list of `strip.add_accessory` (doc 16a §6.22): a popup under the cursor row in
    /// `color.surface.raised`, `elevation.1`, `radius.md`, `space.2` padding, `size.chooser` wide; rows of `size.row`
    /// with the 16-px kind icon in `color.text.secondary`, the part in `type.body` and the accessory's kind word
    /// right-aligned in `type.small` `color.text.tertiary`; the active row has the hover overlay; a last line of key
    /// chips.
    fn chooser_list(&mut self, ui: &mut Ui, nav: &Navigator, anchor: Option<Rect>, events: &mut Vec<Event>) {
        let Some(ch) = nav.table_mode().and_then(|m| m.chooser()) else {
            self.chooser_for = None;
            return;
        };
        if self.chooser_for.as_deref() != Some(ch.row.as_str()) {
            self.chooser_for = Some(ch.row.clone());
            self.chooser_active = 0;
        }
        let n = ch.items.len();
        if n == 0 {
            return;
        }
        let pick = |events: &mut Vec<Event>, i: usize| {
            events.push(Event::Action(
                "strip.add_accessory",
                json!({"kind": ch.kind, "part": ch.items[i].1}),
            ));
        };
        // The keys (doc 16a §6.22): Up and Down wrap, Home, End, Enter picks, Escape closes.
        let pressed = |k: Key| ui.ctx().input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if pressed(Key::ArrowDown) {
            self.chooser_active = (self.chooser_active + 1) % n;
        } else if pressed(Key::ArrowUp) {
            self.chooser_active = (self.chooser_active + n - 1) % n;
        } else if pressed(Key::Home) {
            self.chooser_active = 0;
        } else if pressed(Key::End) {
            self.chooser_active = n - 1;
        } else if pressed(Key::Enter) {
            pick(events, self.chooser_active.min(n - 1));
            return;
        } else if pressed(Key::Escape) {
            events.push(Event::Action("ui.dismiss", Value::Null));
            return;
        }
        let active = self.chooser_active.min(n - 1);
        let t = crate::theme::current(ui.ctx());
        let bound = ui.ctx().content_rect();
        let width = t.size_chooser_max_width.min(bound.width());
        let rows = n.min(t.size_chooser_rows as usize);
        let max_height = t.size_row * rows as f32;
        let at = anchor.map_or(bound.center(), |r| r.left_bottom() + vec2(0.0, t.space_2));
        let list_id = ui.scope_id().with(("strip-chooser", nav.kind.word()));
        let word = strings::render(&ew_viewmodel::ew_api::output::accessory_kind_word(&ch.kind));
        let question = strings::text(key!("chooser-accessory-part"));
        egui::Area::new(list_id.with("area"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .constrain_to(bound)
            .show(ui.ctx(), |ui| {
                crate::components::popover_frame(&t).show(ui, |ui| {
                    let inner = width - 2.0 * (t.space_2 + t.border_width);
                    ui.set_width(inner);
                    let sizes = (inner, max_height, t.size_row);
                    let paint = |ui: &Ui, i: usize, r: Rect| {
                        crate::components::chooser_row(ui, &t, r, IconId::package, &ch.items[i].0, &word);
                    };
                    let name = |i: usize| ch.items[i].0.clone();
                    if let Some(i) = crate::components::chooser_list(
                        ui,
                        &t,
                        list_id,
                        question,
                        sizes,
                        (n, Some(active)),
                        name,
                        paint,
                    ) {
                        pick(events, i);
                    }
                    crate::components::chooser_keys(ui, &t);
                });
            });
    }
}

/// The column chooser (`table.columns`) of navigator `nav` in table mode, on the pane's tool line: the Columns
/// menu button, a Subtle button with a chevron (doc 16a §6.21), whose menu has a check box per column (the key column
/// cannot be hidden) and Move left and Move right for the columns on show.
pub(crate) fn chooser(ui: &mut Ui, nav: &Navigator, events: &mut Vec<Event>) {
    let (Some(table), Some(mode)) = (nav.table(), nav.table_mode()) else {
        return;
    };
    let shown = mode.shown_columns(table);
    let shown = shown.as_slice();
    let word = nav.kind.word();
    let t = crate::theme::current(ui.ctx());
    let label = crate::components::body(&t, strings::text(key!("table-columns")));
    let chevron = crate::components::icon_atom(
        IconId::chevron_down,
        t.icon_sm,
        Some(t.text_secondary),
        t.icon_stroke,
    );
    let button = egui::Button::new((label, chevron))
        .frame(false)
        .min_size(vec2(0.0, t.size_control_inline));
    let (response, _) = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
        let movable: Vec<String> = shown
            .iter()
            .filter(|c| !table.columns[**c].key_column)
            .map(|c| table.columns[*c].key.clone())
            .collect();
        for (i, c) in table.columns.iter().enumerate() {
            ui.horizontal(|ui| {
                let mut on = shown.contains(&i);
                let reason = ew_viewmodel::navigators::table::hide_reason(c);
                let check = ui
                    .add_enabled(reason.is_none(), egui::Checkbox::new(&mut on, c.label.as_str()))
                    .disabled_tip(reason);
                if check.changed() {
                    let member = if on { "show" } else { "hide" };
                    events.push(Event::Action(
                        "table.columns",
                        json!({"kind": word, member: [c.key]}),
                    ));
                }
                if let Some(at) = movable.iter().position(|k| *k == c.key) {
                    let mut order = movable.clone();
                    // Doc 16a §6.21: two 24-px icon buttons, `arrow-left` and `arrow-right`.
                    let name = strings::format(key!("table-move-left-name"), &[&c.label]);
                    let first = (at == 0).then(|| strings::text(key!("table-column-first")));
                    let left = crate::components::icon_toggle(ui, IconId::arrow_left, &name, first, None);
                    if left.clicked() {
                        order.swap(at, at - 1);
                        events.push(Event::Action(
                            "table.columns",
                            json!({"kind": word, "order": order}),
                        ));
                    }
                    let last = (at + 1 == movable.len()).then(|| strings::text(key!("table-column-last")));
                    let name = strings::format(key!("table-move-right-name"), &[&c.label]);
                    let right = crate::components::icon_toggle(ui, IconId::arrow_right, &name, last, None);
                    if right.clicked() {
                        let mut order = movable.clone();
                        order.swap(at, at + 1);
                        events.push(Event::Action(
                            "table.columns",
                            json!({"kind": word, "order": order}),
                        ));
                    }
                }
            });
        }
        // The table to a file and back, a separated block after the columns;
        // each runs on this navigator, which takes the focus first.
        ui.separator();
        for action in ["navigator.export_table", "navigator.import_table"] {
            let Some(meta) = ew_viewmodel::actions::find(action) else {
                continue;
            };
            // Always pressable: the click gives this table the focus, which its action reads, and a refusal is then
            // said in words; the predicate judged by the focus of the moment would grey them for another table's sake.
            let response =
                crate::components::button(ui, crate::components::Kind::Secondary, meta.label(), None, 0.0);
            if response.clicked() {
                events.push(Event::Action(
                    "ui.focus",
                    json!({"area": "navigator", "kind": word}),
                ));
                events.push(Event::Action(action, json!({})));
                ui.close();
            }
        }
    });
    crate::command_bar::state_overlay(ui, &t, &response, true, t.radius_sm);
}

impl TableUi {
    /// The pattern fill dialog: the pattern field and the first five values (or the pattern's error); Enter
    /// applies (`table.commit`), Escape closes it (`ui.dismiss`).
    fn pattern_dialog(
        &mut self,
        ui: &mut Ui,
        nav: &Navigator,
        preview: Option<Result<Vec<String>, String>>,
        events: &mut Vec<Event>,
    ) {
        let Some(pattern) = nav.table_mode().and_then(|m| m.pattern()) else {
            self.pattern_open = false;
            return;
        };
        let word = nav.kind.word();
        let fresh = !self.pattern_open;
        self.pattern_open = true;
        if fresh || (!ui.ctx().text_edit_focused() && self.pattern != pattern) {
            pattern.clone_into(&mut self.pattern);
        }
        // The card of doc 16a §6.9, with Apply (Enter) and Cancel (Escape) as its buttons.
        let t = crate::theme::current(ui.ctx());
        crate::components::card_frame(&t).show(ui, |ui| {
            ui.label(
                RichText::new(strings::text(key!("table-pattern-title")))
                    .font(crate::theme::font(&t.type_body_strong)),
            );
            let escape = ui.input(|i| i.key_pressed(Key::Escape));
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            let label = strings::text(key!("table-pattern-hint"));
            let response = kept_field(ui, &mut self.pattern, |ui, e| {
                ui.add(e.hint_text(label).desired_width(f32::INFINITY))
            });
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
            if fresh {
                response.request_focus();
            }
            if response.changed() {
                events.push(Event::Action(
                    "table.input",
                    json!({"kind": word, "text": self.pattern}),
                ));
            }
            match preview {
                Some(Ok(values)) => {
                    let line = strings::format(key!("table-pattern-values"), &[&values.join(", ")]);
                    let shown = ui.label(&line);
                    ui.ctx().accesskit_node_builder(shown.id, |n| {
                        n.set_live(egui::accesskit::Live::Polite);
                        n.set_value(line);
                    });
                }
                Some(Err(e)) => {
                    ui.colored_label(crate::theme::current(ui.ctx()).error.color32(), e);
                }
                None => {}
            }
            if response.lost_focus() {
                if escape {
                    events.push(Event::Action("ui.dismiss", Value::Null));
                } else if enter {
                    events.push(Event::Action("table.commit", json!({ "kind": word })));
                }
            }
            crate::components::apply_cancel_with(
                ui,
                ("table.commit", json!({ "kind": word })),
                ("ui.dismiss", Value::Null),
                events,
            );
        });
    }
}

/// The keys of the table while it has the focus.
pub(crate) fn keys(ui: &Ui, nav: &Navigator, card: bool, events: &mut Vec<Event>) {
    let kind = nav.kind.word();
    let (Some(table), Some(mode)) = (nav.table(), nav.table_mode()) else {
        return;
    };
    // The chooser list has the keys while it is open (`TableUi::chooser_list`).
    // So has the cell editor once an edit is open, also in the frame it opens in, while the
    // grid still holds the focus: the characters typed after the first ("Reserve" lost its "e" when this replaced the
    // buffer with it) and Enter, the arrows, Home, End and Ctrl+A (a "Q" and Enter in the next frame lost the Enter).
    if mode.chooser().is_some() || mode.edit().is_some() {
        return;
    }
    let shown = mode.shown_columns(table);
    let rows = nav.visible();
    let pressed = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
    let cell = |events: &mut Vec<Event>, p: Value| {
        let mut p = p;
        p["kind"] = Value::from(kind);
        events.push(Event::Action("table.cell", p));
    };
    let row_key = |i: usize| rows.get(i).map(|r| table.nodes[r.node as usize].key.clone());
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
    } else if pressed(Modifiers::SHIFT, Key::Tab) {
        cell(events, json!({"across": -1}));
    } else if pressed(Modifiers::NONE, Key::Tab) || pressed(Modifiers::NONE, Key::ArrowRight) {
        cell(events, json!({"across": 1}));
    } else if pressed(Modifiers::NONE, Key::ArrowLeft) {
        cell(events, json!({"across": -1}));
    } else if pressed(Modifiers::NONE, Key::ArrowDown) {
        cell(events, json!({"step": 1}));
    } else if pressed(Modifiers::NONE, Key::ArrowUp) {
        cell(events, json!({"step": -1}));
    } else if pressed(Modifiers::COMMAND, Key::Home) {
        if let Some(k) = row_key(0) {
            cell(events, json!({ "row": k }));
        }
    } else if pressed(Modifiers::COMMAND, Key::End) {
        if let Some(k) = rows.len().checked_sub(1).and_then(row_key) {
            cell(events, json!({ "row": k }));
        }
    } else if pressed(Modifiers::NONE, Key::Home) {
        if let Some(k) = column_key(table, &shown, 0) {
            cell(events, json!({ "column": k }));
        }
    } else if pressed(Modifiers::NONE, Key::End) {
        if let Some(k) = shown
            .len()
            .checked_sub(1)
            .and_then(|i| column_key(table, &shown, i))
        {
            cell(events, json!({ "column": k }));
        }
    } else if pressed(Modifiers::COMMAND, Key::Enter) {
        if card {
            events.push(Event::Action("navigator.apply", Value::Null));
        }
    } else if pressed(Modifiers::NONE, Key::Enter) && crate::dialog::enter_may_submit(ui.ctx()) {
        if let Some(k) = nav.cursor_key()
            && nav.node_of(&k).is_some_and(|(_, n)| {
                n.open.is_some()
                    || (nav.kind == NavKind::Unplaced && matches!(n.role, NavRole::Device | NavRole::Cable))
            })
        {
            events.push(Event::Action("navigator.open", json!({"kind": kind, "key": k})));
        }
    } else if pressed(Modifiers::COMMAND, Key::A) {
        // Ctrl+A marks every row of the filtered table (doc 16 §4.6).
        let keys: Vec<String> = (0..rows.len()).filter_map(row_key).collect();
        events.push(Event::Action(
            "navigator.select",
            json!({"kind": kind, "keys": keys}),
        ));
    } else {
        // A printable character other than Space, without Ctrl or Alt, starts editing the cursor cell with it.
        let typed = ui.ctx().input_mut(|i| {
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
            typed
        });
        if !typed.is_empty() {
            events.push(Event::Action("table.input", json!({"kind": kind, "text": typed})));
        }
    }
}

/// A cell's rect: the whole cell, or in egui_table's sizing pass (the first frame) `size.table_column` wide or as
/// wide as `content` (the unwrapped content's width) plus `space.4` on either side when that is wider, so that a
/// column starts at `size.table_column` and fits its widest cell on show (doc 16a §6.21; as built every column
/// shrank to its 40-px minimum). A column with a cap ([`fill_cap`]) does not grow past it: its cells elide. `roomy` is
/// the column's width where the columns leave room ([`Delegate::roomy`]), else 0.
fn cell_rect(
    ui: &Ui,
    t: &Tokens,
    kind: NavKind,
    key: &str,
    cap: impl FnOnce() -> Option<f32>,
    roomy: f32,
    content: impl FnOnce() -> f32,
) -> Rect {
    let rect = ui.max_rect();
    if ui.is_sizing_pass() {
        let mut width = (content() + 2.0 * t.space_4)
            .max(start_width(t, kind, key))
            .max(roomy);
        if let Some(cap) = cap() {
            width = width.min(cap);
        }
        Rect::from_min_size(rect.min, vec2(width, rect.height()))
    } else {
        rect
    }
}

/// The width a column starts at before its content widens it: `size.table_column`, except the strip editor's
/// columns (so that empty columns do not push `Bridge` past the window's edge), the Pages table's Folio, every
/// column of the PLC tables (so short or empty columns such as Symbol, Kind, Data type and Safety size to their
/// header and content instead of pushing Comment off the grid), and every column of the Actuator table, whose
/// opening set shows whole at 1920 × 1080 only so (doc 11 §5.7): a number column the width of its heading and its
/// numbers, a text column what its texts need.
fn start_width(t: &Tokens, kind: NavKind, key: &str) -> f32 {
    // The Unplaced devices table's short texts fit their content, so that Part gives way first.
    let unplaced_short = kind == NavKind::Unplaced && matches!(key, "device" | "size" | "mount");
    // The Tube table's short columns, so that its opening set shows whole beside the Project panel (doc 11 §7).
    let tube_short = kind == NavKind::Tubes && matches!(key, "size" | "length" | "length_source");
    if key == "pos"
        || (kind == NavKind::Pages && key == "folio")
        || kind.source() == NavKind::Plc
        || unplaced_short
        || tube_short
        || kind == NavKind::Actuators
        || kind == NavKind::Strips
    {
        t.size_table_column_min
    } else {
        t.size_table_column
    }
}

/// Whether a column fills the room the others leave: the Pages table's Title ([`fill_cap`]) and the Unplaced devices
/// table's Part (it gives way first).
fn fills(kind: NavKind, key: &str) -> bool {
    (kind == NavKind::Pages && key == "title") || (kind == NavKind::Unplaced && key == "part")
}

/// Whether a column of a table that shares its room gives way where the columns do not fit: the Actuator table's
/// Function text shortens down to `size.table_column`, with the whole of it in its tooltip; beyond that the table
/// scrolls sideways rather than cutting it to one letter.
fn gives_way(kind: NavKind, key: &str) -> bool {
    kind == NavKind::Actuators && key == "function"
}

/// Whether a column has a cap that depends on the grid's width (the Pages Title, [`fill_cap`]; the Libraries Name,
/// [`libraries_name_cap`]): a resize re-sizes it.
fn capped(kind: NavKind, key: &str) -> bool {
    fills(kind, key) || (kind == NavKind::Libraries && key == "name")
}

/// The widest a column may be sized or dragged in a grid `pane` wide: `size.table_column.max`, or the grid's width
/// when that is wider (the cap scales with the pane, it is no width chosen for the floor).
pub(crate) fn column_max(t: &Tokens, pane: f32) -> f32 {
    t.size_table_column_max.max(pane)
}

/// The Libraries table's Name cap in a grid `pane` wide: half the grid, never under `size.table_column`. Its
/// other columns (Kind, Tier, Version) start wide and would leave the name too little room under [`fill_cap`].
pub(crate) fn libraries_name_cap(t: &Tokens, pane: f32) -> f32 {
    (pane / 2.0).max(t.size_table_column)
}

/// The width the Pages Title or the Libraries Name may not grow past in a grid `pane` wide whose other columns need
/// `others` (never a width chosen for the floor): the room the other columns leave, at least
/// `size.table_column`, so that nothing is cut while the pane has room and the next column ("Changed in";
/// Kind) still starts in view; past that the cell elides with its whole text in the tooltip and the grid
/// scrolls sideways.
pub(crate) fn fill_cap(t: &Tokens, pane: f32, others: f32) -> f32 {
    (pane - others).max(t.size_table_column)
}

/// Whether a row heads a group of the Air consumption tab: a supply's row, All supplies and No medium (doc 11 §5.7), in
/// SemiBold on the sunken surface.
fn heading_row(kind: NavKind, node: &ew_viewmodel::navigators::NavNode) -> bool {
    kind == NavKind::Air && node.badges.iter().any(|b| b == "supply" || b == "heading")
}

/// The SemiBold cut of `type.small` (a header label, doc 16a §6.21).
fn small_strong(t: &Tokens) -> FontId {
    theme::font(&TypeToken {
        semibold: true,
        ..t.type_small
    })
}

/// The table's delegate for one frame.
struct Delegate<'a> {
    /// The theme on show.
    tokens: Arc<Tokens>,
    /// Whether the grid has the keyboard.
    focused: bool,
    /// The grid's rect (a row is hovered when the pointer is in it at the row's height).
    area: Rect,
    kind: NavKind,
    table: &'a NavTable,
    rows: &'a [VisRow],
    /// The column indices on show.
    shown: &'a [usize],
    /// The cursor cell: (row position, column position).
    cursor: Option<(usize, usize)>,
    marked: &'a BTreeSet<String>,
    /// The sorted column's position and whether it is descending.
    sort: Option<(usize, bool)>,
    /// The edited cell: (row position, column position).
    edit: Option<(usize, usize)>,
    /// The cell of the text the shell holds, which is the edited one until its text was refused and the cursor moved on.
    held: Vec<(usize, usize)>,
    /// The edited cell's text as it opened.
    edited: &'a str,
    /// Whether the table says over its rows why the edited cell's text was refused.
    error: bool,
    /// What the editor says while more than one row is marked ("Ctrl+Enter sets all 12 marked rows.").
    commit_hint: Option<String>,
    /// The shell, for a row's context menu.
    shell: &'a ew_viewmodel::shell::ShellModel,
    /// Whether the project is writable (a double click edits).
    writable: bool,
    events: &'a mut Vec<Event>,
    painted: usize,
    /// The cursor row's key cell as painted this frame (the chooser list opens under it).
    cursor_rect: Option<Rect>,
    /// The cursor's cell (or the edited one) as laid out this frame, when it is not in the key column.
    cursor_cell: Option<Rect>,
    /// The right edge of the frozen key column this frame.
    key_right: Option<f32>,
    /// The widths the shown columns other than the filling one need ([`Self::others_widths`]), measured once in a sizing
    /// pass.
    others: Option<Vec<f32>>,
    /// The cells of a column without a cap cut with an ellipsis this frame: (column key, text).
    cut: Vec<(String, String)>,
}

impl Delegate<'_> {
    /// The cap of the column `key`: the Libraries Name ([`libraries_name_cap`]), the Pages Title ([`fill_cap`]), a column
    /// that gives way ([`gives_way`]) where the columns do not fit, `None` for any other column.
    fn cap(&mut self, ui: &Ui, key: &str) -> Option<f32> {
        if self.kind == NavKind::Libraries && key == "name" {
            return Some(libraries_name_cap(&self.tokens, self.area.width()));
        }
        if gives_way(self.kind, key) {
            let (room, least) = (self.area.width(), self.tokens.size_table_column);
            let at = self
                .shown
                .iter()
                .position(|c| self.table.columns[*c].key == key)?;
            let fitted = self.others(ui);
            let lack = fitted.iter().sum::<f32>() - room;
            return (lack > 0.0).then(|| (fitted[at] - lack).max(least));
        }
        if !fills(self.kind, key) {
            return None;
        }
        let others: f32 = self.others(ui).iter().sum();
        // The Unplaced devices table's Part gives way first, down to the column minimum.
        if self.kind == NavKind::Unplaced {
            return Some((self.area.width() - others).max(self.tokens.size_table_column_min));
        }
        Some(fill_cap(&self.tokens, self.area.width(), others))
    }

    /// The width of the column `c` of the table where its columns leave room in the grid (at 2560 × 1440 the Bus, Devices
    /// and Medium tables kept their columns at their start width and left the panel's right half empty): its fitted width
    /// ([`Self::others_widths`], of a row further down too, so that the columns fill the grid whatever rows are on show)
    /// and an even share of the grid's width less all of these and a scroll bar's room; 0 for a
    /// table with a filling or capped column (it takes that room itself) or one whose columns do not fit.
    fn roomy(&mut self, ui: &Ui, c: usize) -> f32 {
        if self
            .shown
            .iter()
            .any(|c| capped(self.kind, &self.table.columns[*c].key))
        {
            return 0.0;
        }
        let bar = ui.spacing().scroll.allocated_width();
        let at = self.shown.iter().position(|s| *s == c);
        let fitted = self.others(ui);
        let (sum, own) = (
            fitted.iter().sum::<f32>(),
            at.and_then(|i| fitted.get(i)).copied().unwrap_or_default(),
        );
        let room = self.area.width() - sum - bar - self.tokens.space_2;
        if room > 0.0 {
            own + room / self.shown.len().max(1) as f32
        } else {
            0.0
        }
    }

    /// [`Self::others_widths`], measured once.
    fn others(&mut self, ui: &Ui) -> &[f32] {
        if self.others.is_none() {
            self.others = Some(self.others_widths(ui));
        }
        self.others.as_deref().unwrap_or_default()
    }

    /// The widths the shown columns other than the filling one size to (as [`cell_rect`] sizes them: the widest of
    /// the header and the cells plus `space.4` on either side, at least the column's start width).
    fn others_widths(&self, ui: &Ui) -> Vec<f32> {
        let t = &self.tokens;
        let cell_font = theme::font(&t.type_small);
        let header_font = small_strong(t);
        self.shown
            .iter()
            .enumerate()
            .filter(|(_, c)| !fills(self.kind, &self.table.columns[**c].key))
            .map(|(at, &c)| {
                let column = &self.table.columns[c];
                let icons =
                    usize::from(self.sort.is_some_and(|(i, _)| i == at)) + usize::from(column.derived);
                let header = crate::components::text_width(ui, &column.label, header_font.clone())
                    + icons as f32 * (t.icon_sm + t.space_2);
                let cells = self
                    .rows
                    .iter()
                    .map(|r| {
                        ew_viewmodel::navigators::cell_text(self.table, &self.table.nodes[r.node as usize], c)
                    })
                    .map(|text| crate::components::text_width(ui, &text, cell_font.clone()))
                    .fold(0.0_f32, f32::max);
                (header.max(cells) + 2.0 * t.space_4).max(start_width(t, self.kind, &column.key))
            })
            .collect()
    }

    /// The cell editor in its cell (doc 16a §6.21 "Editing", the value cell of §6.8): inset `space.1`, the panel fill,
    /// a 1-px accent border and a 1-px accent ring outside it, `radius.sm`, the text where the cell's text was.
    fn editor(&mut self, ui: &mut Ui, name: &str, at: (usize, usize)) {
        let t = self.tokens.clone();
        let field = Field::TableCell {
            kind: self.kind,
            row: self.table.nodes[self.rows[at.0].node as usize].key.clone(),
            column: self.table.columns[self.shown[at.1]].key.clone(),
        };
        let edited = self.edit == Some(at);
        let id = field_id(&field);
        let refused = self.shell.typed_in(&field).is_some_and(|t| t.refused.is_some());
        // Ctrl+Enter commits every marked row (egui's single-line field ends on a plain Enter only).
        let all =
            ui.memory(|m| m.has_focus(id)) && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
        // The text where the cell's stands at rest, `space.4` in (the cell's content).
        let cell = ui.max_rect();
        let rect = crate::components::paint_cell_editor(ui.painter(), &t, cell, cell.left() + t.space_4);
        // The field is exactly `rect` high, so that its centred text sits on the cell text's baseline: egui would
        // grow it to `interact_size.y` (the row's height) downwards and the text would drop by the difference.
        ui.spacing_mut().interact_size.y = rect.height();
        // A tube end's Fitting cell lists the fittings that fit under it, then None (doc 11 §7); a press on one takes
        // it, before the field's lost focus could set what was typed.
        let picked = edited && self.fitting_list(ui, &field, rect);
        let response = TypedField::new(field, name, if edited { self.edited } else { "" })
            // An editor that opened on a row scrolled out of view takes the keys from the grid once it shows.
            .takes(edited && self.focused && !refused)
            .stays(picked || all)
            .said(edited && self.error)
            .show(ui, self.shell, self.events, |ui, e| {
                ui.put(
                    rect,
                    e.frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .font(theme::font(&t.type_small))
                        .text_color(t.text_primary.color32())
                        .align(egui::Align2::LEFT_CENTER)
                        .desired_width(f32::INFINITY),
                )
            });
        // The editor says, in a tooltip under it (doc 16a §6.18's style), the form of a bus port's address or
        // termination and, with more than one row marked, that Ctrl+Enter sets them all; Enter sets the cursor row.
        if let Some(hint) = &self.commit_hint
            && !picked
        {
            crate::components::show_tip(ui.ctx(), egui::containers::Tooltip::for_widget(&response), hint);
        }
        if all {
            let kind = self.kind.word();
            self.events.push(Event::Action(
                "table.commit",
                json!({ "kind": kind, "all": true }),
            ));
        }
    }

    /// The list under a tube table's Fitting cell being edited (`ShellModel::fitting_cell_offers`): its rows in a popup
    /// under the editor's `rect`; a press on a row sets the cell `field` to it. `true` when a row was taken; nothing for
    /// every other cell.
    fn fitting_list(&mut self, ui: &mut Ui, field: &Field, rect: Rect) -> bool {
        if self.kind != NavKind::Tubes {
            return false;
        }
        let offers = self.shell.fitting_cell_offers();
        if offers.is_empty() {
            return false;
        }
        let t = self.tokens.clone();
        let now = self.shell.typed_in(field).map_or(self.edited, |t| &t.text);
        let mut picked = None;
        egui::Area::new(egui::Id::unique("nav-table-fits"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.left_bottom() + vec2(0.0, t.space_1))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    for (number, words) in &offers {
                        let row = ui.selectable_label(*number == *now, words);
                        if row.hovered() && ui.input(|i| i.pointer.primary_pressed()) {
                            picked = Some(number.clone());
                        }
                    }
                });
            });
        let Some(number) = picked else {
            return false;
        };
        let (action, params) = field.take(&number, None);
        self.events.push(Event::Action(action, params));
        true
    }

    /// The frozen key column's right edge: a 1-px `color.table.frozen_edge` line down `rect` (doc 16a §6.21).
    fn frozen_edge(&self, ui: &Ui, rect: Rect) {
        let t = &self.tokens;
        ui.painter().vline(
            rect.right() - t.border_width / 2.0,
            rect.y_range(),
            theme::stroke(t.border_width, t.table_frozen_edge),
        );
    }
}

impl TableDelegate for Delegate<'_> {
    fn header_cell_ui(&mut self, ui: &mut Ui, cell: &HeaderCellInfo) {
        let Some(&c) = self.shown.get(cell.col_range.start) else {
            return;
        };
        let t = self.tokens.clone();
        let (cap, roomy) = if ui.is_sizing_pass() {
            let table = self.table;
            (self.cap(ui, &table.columns[c].key), self.roomy(ui, c))
        } else {
            (None, 0.0)
        };
        let column = &self.table.columns[c];
        let sorted = self.sort.filter(|(i, _)| *i == cell.col_range.start);
        // Doc 16a §6.21: a Subtle button over the whole header cell; the label in `type.small` SemiBold, secondary
        // (primary when sorted) and followed by the 16-px sort icon; a derived column's label by `math-function` in
        // tertiary with the tooltip "Derived; read-only".
        let icon = match sorted {
            Some((_, false)) => Some((IconId::arrow_narrow_up, t.text_primary)),
            Some((_, true)) => Some((IconId::arrow_narrow_down, t.text_primary)),
            None => None,
        };
        let derived = column.derived.then_some((IconId::math_function, t.text_tertiary));
        let icons: Vec<(IconId, Rgba)> = icon.into_iter().chain(derived).collect();
        let icon_room = icons.len() as f32 * (t.icon_sm + t.space_2);
        let rect = cell_rect(
            ui,
            &t,
            self.kind,
            &column.key,
            || cap,
            roomy,
            || crate::components::text_width(ui, &column.label, small_strong(&t)) + icon_room,
        );
        let response = ui.allocate_rect(rect, Sense::click());
        crate::command_bar::state_overlay(ui, &t, &response, true, 0.0);
        let content = rect.shrink2(vec2(t.space_4, 0.0));
        let colour = if sorted.is_some() {
            t.text_primary
        } else {
            t.text_secondary
        };
        let text_rect = Rect::from_min_max(
            content.min,
            pos2(
                (content.right() - icon_room).max(content.left()),
                content.bottom(),
            ),
        );
        let cut =
            crate::components::text_width(ui, &column.label, small_strong(&t)) > text_rect.width() + 0.5;
        let width = crate::components::paint_text(ui, text_rect, &column.label, small_strong(&t), colour);
        let mut x = content.left() + width + t.space_2;
        for (id, colour) in icons {
            let at = Rect::from_min_size(
                pos2(x, rect.center().y - t.icon_sm / 2.0),
                vec2(t.icon_sm, t.icon_sm),
            );
            icons::paint(ui.painter(), id, at, colour.color32(), t.icon_stroke);
            x += t.icon_sm + t.space_2;
        }
        if cell.col_range.start == 0 {
            self.frozen_edge(ui, rect);
        }
        // The sorted header's name says the direction, not only its icon (NFR-A11Y-01).
        let name = strings::format(key!("table-sort-by"), &[&column.label]);
        let name = match sorted {
            Some((_, false)) => strings::format(key!("table-sorted-ascending"), &[&name]),
            Some((_, true)) => strings::format(key!("table-sorted-descending"), &[&name]),
            None => name,
        };
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        // The Air consumption keeps the report's order: a header click does not sort (doc 11 §5.7).
        let ordered = self.kind == NavKind::Air;
        let response = if column.derived {
            response.tip(strings::text(key!("table-derived")))
        } else if ordered {
            response.tip(strings::text(key!("table-air-order")))
        } else if cut {
            response.tip(column.label.as_str())
        } else {
            response
        };
        if response.clicked() && !ordered {
            let descending = matches!(sorted, Some((_, false)));
            self.events.push(Event::Action(
                "navigator.sort",
                json!({"kind": self.kind.word(), "by": column.key, "descending": descending}),
            ));
        }
    }

    fn row_ui(&mut self, ui: &mut Ui, row_nr: u64) {
        let Some(row) = usize::try_from(row_nr).ok().and_then(|at| self.rows.get(at)) else {
            return;
        };
        let t = &self.tokens;
        let rect = ui.max_rect();
        let painter = ui.painter();
        // Doc 16a §6.21: a marked row in `color.accent.subtle`, the hovered row in `color.state.hover`, one 1-px
        // `color.border.subtle` line under each row; no zebra.
        let key = &self.table.nodes[row.node as usize].key;
        // The Air consumption's supply and total rows stand on the sunken surface (doc 11 §5.7).
        if heading_row(self.kind, &self.table.nodes[row.node as usize]) {
            painter.rect_filled(rect, theme::SQUARE, t.surface_sunken.color32());
        }
        if self.marked.contains(key) {
            painter.rect_filled(rect, theme::SQUARE, t.accent_subtle.color32());
        }
        let body_top = self.area.top() + t.size_table_header;
        let hovered = ui
            .ctx()
            .pointer_hover_pos()
            .is_some_and(|p| self.area.contains(p) && p.y > body_top && rect.y_range().contains(p.y));
        if hovered {
            painter.rect_filled(rect, theme::SQUARE, t.state_hover.color32());
            // F1 on the row: what its thing is (a terminal of the strip editor, a cable), else the list's section.
            let (shell, kind, label) = (self.shell, self.kind, &self.table.nodes[row.node as usize].label);
            crate::help::offer(ui, rect, || {
                let under = ew_viewmodel::help::row_help(shell, kind, key, label);
                (under.topic, under.subject)
            });
        }
        painter.hline(
            rect.x_range(),
            rect.bottom() - t.border_width / 2.0,
            theme::stroke(t.border_width, t.border_subtle),
        );
    }

    fn cell_ui(&mut self, ui: &mut Ui, cell: &CellInfo) {
        let (Ok(at), Some(&c)) = (usize::try_from(cell.row_nr), self.shown.get(cell.col_nr)) else {
            return;
        };
        let Some(row) = self.rows.get(at) else {
            return;
        };
        self.painted += 1;
        let t = self.tokens.clone();
        let (cap, roomy) = if ui.is_sizing_pass() {
            let table = self.table;
            (self.cap(ui, &table.columns[c].key), self.roomy(ui, c))
        } else {
            (None, 0.0)
        };
        let node = &self.table.nodes[row.node as usize];
        let column = &self.table.columns[c];
        // A strip without a tag yet in words in its Strip cell.
        let text = ew_viewmodel::navigators::cell_text(self.table, node, c);
        let reason = cell_reason(self.table, node, c);
        // A PLC channel's manual address (typed, or frozen by Freeze addresses) carries a lock after its text.
        let manual = column.key == "address"
            && node.role == NavRole::Channel
            && node.badges.iter().any(|b| b == "manual");
        let mut name = if text.is_empty() {
            column.label.clone()
        } else {
            strings::format(key!("table-cell-name"), &[&column.label, &text])
        };
        if manual {
            name = strings::format(
                key!("table-cell-manual"),
                &[&name, strings::text(key!("nav-badge-manual"))],
            );
        }
        name.push_str(&strings::format(
            key!("table-cell-row"),
            &[&(at + 1).to_string(), &self.rows.len().to_string()],
        ));
        if reason.is_some() {
            name.push_str(strings::text(key!("table-cell-read-only")));
        }
        let rect = ui.max_rect();
        if cell.col_nr == 0 {
            self.frozen_edge(ui, rect);
            self.key_right = Some(rect.right());
        } else if self.edit.or(self.cursor) == Some((at, cell.col_nr)) {
            self.cursor_cell = Some(rect);
        }
        if self.edit == Some((at, cell.col_nr)) || self.held.contains(&(at, cell.col_nr)) {
            self.editor(ui, &name, (at, cell.col_nr));
            return;
        }
        let is_cursor = self.cursor == Some((at, cell.col_nr));
        let on_cursor_row = self.cursor.is_some_and(|(r, _)| r == at);
        // An actuator's load share above the project's share and a unit's share above its nominal flow in the warning
        // colour with the triangle, a valve flow below the need with the information icon (doc 11 §5.7).
        let has = |badge: &str| node.badges.iter().any(|b| b == badge);
        let mark = match column.key.as_str() {
            "load_share" if has("load_above") => Some((IconId::alert_triangle, t.warning_icon, t.warning)),
            "note" if has("over") => Some((IconId::alert_triangle, t.warning_icon, t.warning)),
            "valve_flow" if has("flow_short") => Some((IconId::info_circle, t.info, t.text_primary)),
            _ => None,
        };
        let mark_room = mark.map_or(0.0, |_| t.icon_sm + t.space_2);
        // The Air consumption's supply and total rows in SemiBold.
        let font = if heading_row(self.kind, node) {
            small_strong(&t)
        } else {
            theme::font(&t.type_small)
        };
        let rect = cell_rect(
            ui,
            &t,
            self.kind,
            &column.key,
            || cap,
            roomy,
            || crate::components::text_width(ui, &text, font.clone()) + mark_room,
        );
        // An unplaced terminal row is a drag source onto a canvas (its terminal device; the drop arms
        // Place with the terminal's main function).
        let unplaced = ew_viewmodel::navigators::undrawn_function(node);
        // A PLC channel row is a drag source onto a connection point (`navigator.bind`).
        let channel = (node.role == NavRole::Channel)
            .then(|| node.records.first())
            .flatten();
        // Unplaced devices table rows drag as tree mode's do: devices as DeviceDrag, the view model's payload of the
        // row's use (`unplaced_device_drag`), and cable glands as GlandDrag (marked cable IDs comma-separated).
        let unplaced_device = (self.kind == NavKind::Unplaced && node.role == NavRole::Device)
            .then(|| ew_viewmodel::navigators::unplaced_device_drag(node))
            .flatten();
        let unplaced_gland = (self.kind == NavKind::Unplaced && node.role == NavRole::Cable).then(|| {
            let marked = self.marked.contains(&node.key);
            let cables: Vec<String> = self
                .table
                .nodes
                .iter()
                .filter(|m| {
                    m.role == NavRole::Cable
                        && (m.key == node.key || (marked && self.marked.contains(&m.key)))
                })
                .filter_map(|m| m.records.first().map(|r| format!("id:{r}")))
                .collect();
            cables.join(",")
        });
        let sense = if unplaced.is_some()
            || channel.is_some()
            || unplaced_device.is_some()
            || unplaced_gland.is_some()
        {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let response = ui.allocate_rect(rect, sense);
        if let Some(record) = unplaced {
            response.dnd_set_drag_payload(crate::navigator::FunctionDrag(record.to_string()));
        }
        if let Some(record) = channel {
            response.dnd_set_drag_payload(crate::navigator::ChannelDrag(record.to_string()));
        }
        if let Some(id) = unplaced_device {
            response.dnd_set_drag_payload(crate::navigator::DeviceDrag(id));
        }
        if let Some(cables) = unplaced_gland
            && !cables.is_empty()
        {
            response.dnd_set_drag_payload(crate::navigator::GlandDrag(cables));
        }
        // Doc 16a §6.21: text in `type.small`, primary (a derived cell secondary), `space.4` padding, cut with an
        // ellipsis at the column.
        // An accessory row's texts are secondary, except its editable Part cell.
        let accessory = node.role == NavRole::Accessory && reason.is_some();
        // The row's first cell names its record, and a cell that names another thing (a channel's Target, its Module)
        // names that: a link, in the link colour (doc 16a §6.6, §6.21); every other cell is a value.
        let link = cell.col_nr == 0 || node.links.iter().any(|(k, _)| *k == column.key);
        // A tube's length that is an estimate reads in the derived cells' colour (doc 11 §7).
        let estimate = column.key == "length" && node.badges.iter().any(|b| b == "estimate");
        let colour = if let Some((_, _, colour)) = mark {
            colour
        } else if link {
            t.accent
        } else if column.derived || accessory || estimate {
            t.text_secondary
        } else {
            t.text_primary
        };
        let mut content = rect.shrink2(vec2(t.space_4, 0.0));
        if let Some((id, icon_colour, _)) = mark {
            let at = Rect::from_min_size(
                pos2(content.left(), content.center().y - t.icon_sm / 2.0),
                vec2(t.icon_sm, t.icon_sm),
            );
            icons::paint(ui.painter(), id, at, icon_colour.color32(), t.icon_stroke);
            content.min.x = at.right() + t.space_2;
        }
        if manual {
            let icon = Rect::from_min_size(
                pos2(content.right() - t.icon_sm, content.center().y - t.icon_sm / 2.0),
                vec2(t.icon_sm, t.icon_sm),
            );
            icons::paint(
                ui.painter(),
                IconId::lock,
                icon,
                t.text_secondary.color32(),
                t.icon_stroke,
            );
            content.max.x -= t.icon_sm + t.space_2;
        }
        crate::components::paint_text(ui, content, &text, font.clone(), colour);
        // A cell cut with an ellipsis shows its whole text in its tooltip (a read-only cell's reason first).
        let elided = crate::components::text_width(ui, &text, font) > content.width() + 0.5;
        if elided && !ui.is_sizing_pass() && !capped(self.kind, &column.key) {
            self.cut.push((column.key.clone(), text.clone()));
        }
        let painter = ui.painter();
        // The cursor row: a 2-px accent bar at the key cell's left, inset `space.2` top and bottom. It sits just inside
        // the grid's focus ring (inset `RING_INSET`, `focus_width` wide), in the same place whether or not the grid has
        // the keyboard, so the two never overlap and nothing moves when the focus does.
        if on_cursor_row && cell.col_nr == 0 {
            self.cursor_rect = Some(rect);
            let left = rect.left() + RING_INSET + t.focus_width;
            let bar = Rect::from_min_max(
                pos2(left, rect.top() + t.space_2),
                pos2(left + t.focus_width, rect.bottom() - t.space_2),
            );
            painter.rect_filled(bar, theme::radius(t.radius_mark), t.accent.color32());
        }
        if is_cursor {
            crate::components::paint_cursor_cell(painter, &t, rect, self.focused);
        }
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Cell, true, is_cursor, &name));
        // A library copy's State cell says what its state means.
        let state_tip =
            (self.kind == NavKind::Libraries && column.key == "state" && node.role == NavRole::LibCopy)
                .then(|| node.facets.iter().rev().find(|(f, _)| f == "state"))
                .flatten()
                .and_then(|(_, code)| ew_viewmodel::navigators::library_state_tip(code));
        let response = match (&reason, state_tip) {
            (Some(r), _) => response.tip(r.as_str()),
            (None, Some(tip)) => response.tip(tip),
            (None, None) if elided => response.tip(text.as_str()),
            (None, None) => response,
        };
        let word = self.kind.word();
        let key = column.key.clone();
        // The row's context menu, when the row offers an action (`navigator_row_menu`), built only while it opens or
        // is open. The right-click selects the row first, as a click does (a page row: opens its page), unless it is
        // marked already, so the entries act on it.
        if response.secondary_clicked() || response.context_menu_opened() {
            let menu = ew_viewmodel::command_bar::navigator_row_menu(self.shell, self.kind, node);
            if !menu.is_empty() {
                if response.secondary_clicked() && !self.marked.contains(&node.key) {
                    let page = node.role == NavRole::Page;
                    crate::navigator::select_row(self.kind, &node.key, page, self.events);
                }
                let events = &mut *self.events;
                crate::menu::row_context_menu(&response, |ui| {
                    crate::menu::items(ui, &menu, events);
                });
            }
        }
        if response.double_clicked() {
            // A link cell goes to what it names, as Enter does (`navigator.open` with its column); a value cell that is
            // typed into is edited, any other opens the row too. F2 edits every typed cell, a link cell's as well.
            if !link && self.writable && reason.is_none() {
                self.events.push(Event::Action(
                    "table.edit",
                    json!({"kind": word, "row": node.key, "column": key}),
                ));
            } else {
                self.events.push(Event::Action(
                    "navigator.open",
                    json!({"kind": word, "key": node.key, "column": key}),
                ));
            }
        } else if response.clicked() {
            let modifiers = ui.input(|i| i.modifiers);
            self.events.push(Event::Action(
                "ui.focus",
                json!({"area": "navigator", "kind": word}),
            ));
            if modifiers.command {
                self.events.push(Event::Action(
                    "navigator.mark",
                    json!({"kind": word, "key": node.key}),
                ));
            } else if modifiers.shift {
                self.events.push(Event::Action(
                    "navigator.row",
                    json!({"kind": word, "key": node.key, "extend": true}),
                ));
            } else {
                self.events.push(Event::Action(
                    "navigator.select",
                    json!({"kind": word, "keys": [node.key]}),
                ));
            }
            self.events.push(Event::Action(
                "table.cell",
                json!({"kind": word, "row": node.key, "column": key}),
            ));
        }
    }

    fn default_row_height(&self) -> f32 {
        self.tokens.size_row
    }
}

#[cfg(test)]
mod cap_tests {
    use crate::theme::{Density, Theme, tokens};

    /// The Libraries Name cap scales with the grid (half of it), never under `size.table_column`.
    #[test]
    fn the_libraries_name_cap_scales_with_the_pane() {
        let t = tokens(Theme::Light, Density::Comfortable);
        assert_eq!(super::libraries_name_cap(&t, 100.0), t.size_table_column);
        assert_eq!(super::libraries_name_cap(&t, 600.0), 300.0);
    }

    /// The Pages Title takes the room the other columns leave, never under `size.table_column`.
    #[test]
    fn the_filling_column_takes_the_room_the_others_leave() {
        let t = tokens(Theme::Light, Density::Comfortable);
        assert_eq!(super::fill_cap(&t, 300.0, 250.0), t.size_table_column);
        assert_eq!(super::fill_cap(&t, 600.0, 250.0), 350.0);
        assert!(super::fill_cap(&t, 900.0, 250.0) > super::fill_cap(&t, 600.0, 250.0));
    }

    /// A column's range keeps `size.table_column.max` in a narrow grid and scales with a wide one.
    #[test]
    fn the_column_range_scales_with_the_pane() {
        let t = tokens(Theme::Light, Density::Comfortable);
        assert_eq!(super::column_max(&t, 300.0), t.size_table_column_max);
        assert_eq!(super::column_max(&t, 1500.0), 1500.0);
    }

    /// Empty columns of the terminal strips table start at the column minimum instead of pushing Bridge off screen.
    #[test]
    fn terminal_strips_columns_start_at_minimum_width() {
        let t = tokens(Theme::Light, Density::Comfortable);
        assert_eq!(
            super::start_width(&t, ew_viewmodel::navigators::NavKind::Strips, "bridge"),
            t.size_table_column_min
        );
        assert_eq!(
            super::start_width(&t, ew_viewmodel::navigators::NavKind::Strips, "group"),
            t.size_table_column_min
        );
        for key in ["symbol", "kind", "data_type", "safety", "state", "comment"] {
            assert_eq!(
                super::start_width(&t, ew_viewmodel::navigators::NavKind::PlcGrid, key),
                t.size_table_column_min
            );
        }
    }
}
