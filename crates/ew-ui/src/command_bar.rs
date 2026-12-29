// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command bar (doc 16a §5.2, ADR-0031 decision 3): the tab row (the app button that opens the
//! app menu, quick access, the tabs, the workspace switch, the command search) on `color.surface.chrome` and the command row (the
//! active tab's groups of large, small, split and menu buttons, and the tab's next step) on `color.surface.panel`,
//! generated from `ew_viewmodel::command_bar`. Ctrl+F1 or a double-click on a tab collapses the bar to its tab row;
//! a tab click then shows the command row as a popover until a command runs or Escape.
//!
//! The layout is computed from the labels and the tokens only, never from a command's state, so the bar never
//! reflows when a command is enabled, disabled or toggled. Groups that do not fit collapse from the right, each into
//! one button that opens the group as a menu (Select and Place never collapse, and Annotate, then Connect only after
//! every other group has); what still does not fit goes into one "More" button.
//!
//! AccessKit: the bar is a `Toolbar` node, the tabs a `TabList` of `Tab` nodes, every group a `Group` node named by
//! the group, every button named by its bar label and carrying its shortcut.

use egui::{Align2, Id, Popup, Rect, Response, Sense, Ui, UiBuilder, Vec2, pos2, vec2};
use ew_viewmodel::actions::{ActionItem, MenuEntry};
use ew_viewmodel::command_bar::{
    ButtonKind, CommandBarModel, CommandButton, CommandSize, GroupModel, Tab, shown_command_bar,
};
use ew_viewmodel::key;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::strings;
use serde_json::{Value, json};

use crate::app::Event;
use crate::components::{Kind, Tip as _};
use crate::icons::{self, IconId};
use crate::theme::shares::SEARCH_SHARE;
use crate::theme::{self, Density, Tokens};

/// The id of the app button; the app menu's popup id derives from it ([`app_menu_id`]).
const APP_BUTTON: &str = "command-bar-app";

/// The id of the app menu's popup (Alt and F10 open it).
pub(crate) fn app_menu_id() -> Id {
    // `Popup::default_response_id` of the app button's response.
    Id::unique(APP_BUTTON).with("popup")
}

/// The id of a tab's button.
pub(crate) fn tab_id(tab: Tab) -> Id {
    Id::unique(("command-tab", tab.word()))
}

/// The tab of the bar that takes the keyboard when F6 reaches it: the active command tab, and over Parts, whose bar has
/// the place's two tabs instead, the active one of those (Part, or Drawing while the drawing is in hand).
pub(crate) fn focus_tab_id(shell: &ShellModel) -> Id {
    if shell.screen() == ew_viewmodel::shell::Screen::Parts {
        Id::unique(("place-tab", usize::from(shell.symbol_editor().is_some())))
    } else {
        tab_id(shell.command_tab())
    }
}

/// The opacity of the HUD's prompt and of a tab's hover overlay text (doc 16a §5.5: the prompt at 80 %).
pub(crate) const PROMPT_OPACITY: f32 = 0.8;

/// The command bar's window state.
#[derive(Default)]
pub(crate) struct CommandBarHost {
    /// While the bar is collapsed: the command row shows as a popover (a tab was clicked).
    popover: bool,
    /// The command search field's rectangle in the last frame: the palette opens under it.
    search: Option<Rect>,
    /// The bar's rectangle in the last frame.
    bar: Option<Rect>,
}

/// One button of the command row, laid out.
struct Placed {
    /// The group's index and the button's index in it; `None` for a collapsed group's or the More button.
    button: Option<(usize, usize)>,
    rect: Rect,
}

/// The command row of a tab, laid out in a row rectangle.
struct RowLayout {
    /// Per shown group: its rectangle and its placed buttons, or a collapsed group's menu button.
    groups: Vec<(usize, Rect, Vec<Placed>, bool)>,
    /// The groups in the More menu.
    more: Vec<usize>,
    /// The More button.
    more_rect: Option<Rect>,
    /// The rectangles of the steps at the right end ([`CommandBarModel::steps`]), in their order.
    steps: Vec<Rect>,
    /// Whether the steps show their labels (they show their icons alone where that keeps every group whole).
    steps_labelled: bool,
}

/// The height of the bar for `t`: the tab row, the command row unless collapsed, the bottom line.
pub(crate) fn bar_height(t: &Tokens, collapsed: bool) -> f32 {
    t.size_tab_row + if collapsed { 0.0 } else { t.size_command_row } + t.border_width
}

/// The command search's width in a tab row `row` wide: [`SEARCH_SHARE`] of the row, never under `size.search.width`
/// (doc 16a §2: no cap beside the tab row's empty middle at 2560): 384 at 1920, 512 at 2560.
pub(crate) fn search_width(t: &Tokens, row: f32) -> f32 {
    crate::dialog::grown(t.size_search_width, SEARCH_SHARE, row)
}

fn compact(t: &Tokens) -> bool {
    t.density == Density::Compact
}

/// Whether a button shows a chevron (a split or menu button).
fn has_chevron(b: &CommandButton) -> bool {
    !matches!(b.kind, ButtonKind::Plain)
}

/// The size of button `b`: a large button is `icon.md` over its label (Comfortable) or beside it (Compact); a small
/// one `icon.sm` beside its label.
fn button_size(ui: &Ui, t: &Tokens, b: &CommandButton) -> Vec2 {
    let label = crate::components::text_width(ui, &b.bar_label, theme::font(&t.type_small));
    let chevron = if has_chevron(b) {
        t.space_1 + t.icon_sm
    } else {
        0.0
    };
    match (b.size, compact(t)) {
        (CommandSize::Large, false) => vec2(
            (label + 2.0 * t.space_icon + chevron).max(t.size_command_large_min_width),
            t.size_command_large_height,
        ),
        (CommandSize::Large, true) => vec2(
            (2.0 * t.space_icon + t.icon_md + t.space_icon + label + chevron)
                .max(t.size_command_large_min_width),
            t.size_command_large_height,
        ),
        (CommandSize::Small, _) => vec2(
            2.0 * t.space_icon + t.icon_sm + t.space_icon + label + chevron,
            t.size_command_small,
        ),
    }
}

/// The size of a menu button named `label` with an icon and a chevron (a collapsed group, More): it stands alone in
/// its place, so it answers over the height of a large button, as a small one without a partner does.
fn menu_button_size(ui: &Ui, t: &Tokens, label: &str) -> Vec2 {
    let w = crate::components::text_width(ui, label, theme::font(&t.type_small));
    vec2(
        2.0 * t.space_icon + t.icon_sm + t.space_icon + w + t.space_1 + t.icon_sm,
        t.size_command_large_height,
    )
}

/// Lays out one button or a pair of small buttons at `(x, cy)`: in Comfortable mode (`!compact(t)`), a pair of
/// small buttons stacks vertically with zero gap, matched to the wider button's width and centred on `cy`; in Compact
/// mode, a pair sits on one row centred on `cy`, `space.1` apart horizontally. A button without a partner spans at
/// least `size.command.large.height` centred on `cy`, so its click target, hover fill and focus ring fill its place
/// in the row while its icon and label stay centred. Returns `(first_rect, second_rect, next_x)`.
fn layout_pair(
    t: &Tokens,
    x: f32,
    cy: f32,
    top_size: Vec2,
    bottom_size: Option<Vec2>,
) -> (Rect, Option<Rect>, f32) {
    if !compact(t)
        && let Some(below) = bottom_size
    {
        let w = top_size.x.max(below.x);
        let top = cy - top_size.y;
        return (
            Rect::from_min_size(pos2(x, top), vec2(w, top_size.y)),
            Some(Rect::from_min_size(pos2(x, cy), vec2(w, below.y))),
            x + w,
        );
    }
    let top_h = if bottom_size.is_none() {
        top_size.y.max(t.size_command_large_height)
    } else {
        top_size.y
    };
    let top_rect = Rect::from_min_size(pos2(x, cy - top_h / 2.0), vec2(top_size.x, top_h));
    let mut next_x = x + top_size.x;
    let bottom_rect = bottom_size.map(|below| {
        next_x += t.space_1;
        let r = Rect::from_min_size(pos2(next_x, cy - below.y / 2.0), below);
        next_x += below.x;
        r
    });
    (top_rect, bottom_rect, next_x)
}

/// The buttons of `g` laid out from `x` on the row's centre line `cy`: large buttons side by side, consecutive small
/// ones stacked two to a column (Comfortable) or in one row (Compact), `space.1` apart. Returns the placed buttons and
/// the right edge.
fn layout_group(ui: &Ui, t: &Tokens, gi: usize, g: &GroupModel, x: f32, cy: f32) -> (Vec<Placed>, f32) {
    let mut out = Vec::new();
    let mut x = x;
    let mut i = 0;
    while i < g.buttons.len() {
        let b = &g.buttons[i];
        let size = button_size(ui, t, b);
        let below = (!compact(t) && b.size == CommandSize::Small)
            .then(|| g.buttons.get(i + 1).filter(|n| n.size == CommandSize::Small))
            .flatten()
            .map(|n| button_size(ui, t, n));
        if i > 0 {
            x += t.space_1;
        }
        let (r_top, r_bottom, next_x) = layout_pair(t, x, cy, size, below);
        out.push(Placed {
            button: Some((gi, i)),
            rect: r_top,
        });
        if let Some(r) = r_bottom {
            out.push(Placed {
                button: Some((gi, i + 1)),
                rect: r,
            });
            i += 2;
        } else {
            i += 1;
        }
        x = next_x;
    }
    (out, x)
}

/// The width of group `g` with its `space.2` padding on both sides.
fn group_width(ui: &Ui, t: &Tokens, g: &GroupModel) -> f32 {
    let (_, right) = layout_group(ui, t, 0, g, 0.0, 0.0);
    right + 2.0 * t.space_2
}

/// The size of a step's button at the right end, with its label or (`labelled` false) its icon alone.
fn next_size(ui: &Ui, t: &Tokens, b: &CommandButton, labelled: bool) -> Vec2 {
    let label = if labelled {
        t.space_icon + crate::components::text_width(ui, &b.bar_label, theme::font(&t.type_body_strong))
    } else {
        0.0
    };
    vec2(2.0 * t.space_4 + t.icon_sm + label, t.size_control)
}

/// Lays out the command row of `model` in `row` (doc 16a §5.2): `space.3` gutters, the groups left to right with a
/// 1-px divider between them, the steps at the right end; where the groups do not fit beside the steps' labels,
/// they show their icons alone first (so that no group folds at 1920 in a language of long words), and
/// groups that still do not fit collapse from the right, a group that collapses last after the others.
fn layout_row(ui: &Ui, t: &Tokens, model: &CommandBarModel, row: Rect) -> RowLayout {
    let cy = row.center().y;
    let natural: Vec<f32> = model.groups.iter().map(|g| group_width(ui, t, g)).collect();
    let divider = t.border_width;
    let whole = natural.iter().sum::<f32>() + divider * model.groups.len().saturating_sub(1) as f32;
    let sizes = |labelled: bool| -> Vec<Vec2> {
        model
            .steps
            .iter()
            .map(|b| next_size(ui, t, b, labelled))
            .collect()
    };
    let available_beside = |steps: &[Vec2]| {
        let width: f32 =
            steps.iter().map(|s| s.x).sum::<f32>() + t.space_2 * steps.len().saturating_sub(1) as f32;
        let right = row.right() - t.space_3 - if steps.is_empty() { 0.0 } else { width + t.space_4 };
        right - (row.left() + t.space_3)
    };
    let labelled = whole <= available_beside(&sizes(true));
    let step_sizes = sizes(labelled);
    let available = available_beside(&step_sizes);
    let collapsed_w: Vec<f32> = model
        .groups
        .iter()
        .map(|g| menu_button_size(ui, t, &g.label).x + 2.0 * t.space_2)
        .collect();
    let total = |collapsed: &[bool]| -> f32 {
        let widths: f32 = (0..model.groups.len())
            .map(|i| if collapsed[i] { collapsed_w[i] } else { natural[i] })
            .sum();
        widths + divider * model.groups.len().saturating_sub(1) as f32
    };
    let mut collapsed = vec![false; model.groups.len()];
    let mut order: Vec<usize> = (0..model.groups.len()).rev().collect();
    // A stable sort: from the right, the groups that collapse last after the others.
    order.sort_by_key(|&i| model.groups[i].group.collapses_last());
    for i in order {
        if total(&collapsed) <= available {
            break;
        }
        if !model.groups[i].group.never_collapses() {
            collapsed[i] = true;
        }
    }
    // Still too wide: the collapsed groups go into one More button, from the right.
    let mut more = Vec::new();
    let more_w = menu_button_size(ui, t, strings::text(key!("commandbar-more"))).x + 2.0 * t.space_2;
    let shown_total = |collapsed: &[bool], more: &[usize]| -> f32 {
        let widths: f32 = (0..model.groups.len())
            .filter(|i| !more.contains(i))
            .map(|i| if collapsed[i] { collapsed_w[i] } else { natural[i] })
            .sum();
        widths + if more.is_empty() { 0.0 } else { more_w }
    };
    if total(&collapsed) > available {
        for i in (0..model.groups.len()).rev() {
            if collapsed[i] {
                more.insert(0, i);
                if shown_total(&collapsed, &more) <= available {
                    break;
                }
            }
        }
    }
    let mut groups = Vec::new();
    let mut x = row.left() + t.space_3;
    for (gi, g) in model.groups.iter().enumerate() {
        if more.contains(&gi) {
            continue;
        }
        if !groups.is_empty() {
            x += divider;
        }
        let start = x;
        x += t.space_2;
        let placed = if collapsed[gi] {
            let size = menu_button_size(ui, t, &g.label);
            let r = Rect::from_min_size(pos2(x, cy - size.y / 2.0), size);
            x += size.x;
            vec![Placed {
                button: None,
                rect: r,
            }]
        } else {
            let (placed, right) = layout_group(ui, t, gi, g, x, cy);
            x = right;
            placed
        };
        x += t.space_2;
        let rect = Rect::from_min_max(pos2(start, row.top()), pos2(x, row.bottom()));
        groups.push((gi, rect, placed, collapsed[gi]));
    }
    let more_rect = (!more.is_empty()).then(|| {
        let size = menu_button_size(ui, t, strings::text(key!("commandbar-more")));
        Rect::from_min_size(pos2(x + divider + t.space_2, cy - size.y / 2.0), size)
    });
    // From the right: the last step at the row's end, the others beside it.
    let mut right = row.right() - t.space_3;
    let mut steps: Vec<Rect> = step_sizes
        .iter()
        .rev()
        .map(|s| {
            let r = Rect::from_min_size(pos2(right - s.x, cy - s.y / 2.0), *s);
            right = r.left() - t.space_2;
            r
        })
        .collect();
    steps.reverse();
    RowLayout {
        groups,
        more,
        more_rect,
        steps,
        steps_labelled: labelled,
    }
}

/// The tooltip of a command: its full label and its shortcut, or the reason it cannot run. A label of more lines (a
/// name, then how the command works) takes the shortcut or the reason on its first line.
fn tooltip(b: &CommandButton) -> String {
    let tip = match (&b.reason, b.shortcut.is_empty()) {
        (Some(reason), _) if !b.enabled => {
            return match b.label.split_once('\n') {
                Some((name, rest)) => {
                    format!(
                        "{}\n{rest}",
                        strings::format(key!("name-refused"), &[name, reason])
                    )
                }
                None => strings::format(key!("name-refused"), &[&b.label, reason]),
            };
        }
        (_, true) => b.label.clone(),
        (_, false) => {
            let (name, rest) = b.label.split_once('\n').unwrap_or((&b.label, ""));
            let line = strings::format(
                key!("name-with-key"),
                &[name, &ew_viewmodel::keymap::short_display(&b.shortcut)],
            );
            if rest.is_empty() {
                line
            } else {
                format!("{line}\n{rest}")
            }
        }
    };
    // A command with a page in the guide ends its tooltip with how to open it, as a menu item does.
    if b.topic.is_some() {
        format!("{tip}\n{}", strings::text(key!("tooltip-learn-more")))
    } else {
        tip
    }
}

/// Offers the page of the command `b` for F1 while the pointer is on its button.
fn offer_help(response: &Response, b: &CommandButton) {
    if let Some(topic) = b.topic {
        crate::help::offer_for(response, || (topic.to_owned(), b.bar_label.clone()));
    }
}

/// A click on the disabled command `b` (doc 16a §5.2): the shell says why, as a toast, the sentence its tooltip ends
/// with; nothing for an enabled command.
fn say_why(b: &CommandButton, events: &mut Vec<Event>) {
    if !b.enabled {
        events.push(Event::DisabledClick(b.id, serde_json::Value::Null));
    }
}

/// What a button's node says and how it answers the pointer.
pub(crate) struct Spec<'a> {
    /// Its accessible name.
    pub name: &'a str,
    /// Its shortcut, empty when none.
    pub shortcut: &'a str,
    /// Whether it can run now.
    pub enabled: bool,
    /// Its toggled state, `None` for a plain button.
    pub checked: Option<bool>,
    /// `Sense::click()` (focusable) or `Sense::CLICK` (the HUD's buttons, never focused).
    pub sense: Sense,
}

/// The interaction and AccessKit node of a button at `rect`: named by its name, carrying its shortcut; a disabled
/// button keeps its node and tooltip (the caller ignores its clicks).
pub(crate) fn button_response(ui: &Ui, id: Id, rect: Rect, spec: Spec<'_>) -> Response {
    let Spec {
        name,
        shortcut,
        enabled,
        checked,
        sense,
    } = spec;
    let response = ui.interact(rect, id, sense);
    let name = name.to_owned();
    response.widget_info(|| match checked {
        Some(on) => egui::WidgetInfo::selected(egui::Role::Button, enabled, on, &name),
        None => egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name),
    });
    if !shortcut.is_empty() {
        let shortcut = ew_viewmodel::keymap::short_display(shortcut);
        ui.ctx().accesskit_node_builder(id, |n| {
            n.set_keyboard_shortcut(shortcut);
        });
    }
    response
}

/// The states of an interactive rectangle (doc 16a §6.1): hover or pressed on an enabled control, and the keyboard
/// focus ring on the focused one, enabled or not, so every control Tab reaches shows that it has the keyboard.
pub(crate) fn state_overlay(ui: &Ui, t: &Tokens, response: &Response, enabled: bool, radius: f32) {
    let colour = if !enabled {
        None
    } else if response.is_pointer_button_down_on() {
        Some(t.state_pressed)
    } else if response.hovered() {
        Some(t.state_hover)
    } else {
        None
    };
    if let Some(colour) = colour {
        ui.painter()
            .rect_filled(response.rect, theme::radius(radius), colour.color32());
    }
    crate::components::focus_ring(ui, response, radius);
}

/// Paints the icon named `key` (a registry key) in `rect`.
pub(crate) fn paint_icon(ui: &Ui, key: &str, rect: Rect, colour: egui::Color32, stroke: f32) {
    if let Some(id) = IconId::from_key(key) {
        icons::paint(ui.painter(), id, rect, colour, stroke);
    }
}

/// Paints command button `b` at `rect` and returns its response (the main part of a split button).
fn command_button(ui: &Ui, t: &Tokens, b: &CommandButton, rect: Rect) -> (Response, Option<Response>) {
    let id = Id::unique(("command", b.id));
    let chevron_w = if has_chevron(b) {
        t.space_1 + t.icon_sm
    } else {
        0.0
    };
    let split = matches!(b.kind, ButtonKind::Split(_));
    let main_rect = if split {
        Rect::from_min_max(rect.min, pos2(rect.right() - chevron_w, rect.bottom()))
    } else {
        rect
    };
    let checked = b.checked.then_some(true);
    let response = button_response(
        ui,
        id,
        main_rect,
        Spec {
            name: &b.bar_label,
            shortcut: &b.shortcut,
            enabled: b.enabled,
            checked,
            sense: Sense::click(),
        },
    )
    .tip(tooltip(b));
    offer_help(&response, b);
    let chevron = split.then(|| {
        let r = Rect::from_min_max(pos2(main_rect.right(), rect.top()), rect.max);
        let name = strings::format(key!("commandbar-variants-of"), &[&b.bar_label]);
        button_response(
            ui,
            id.with("variants"),
            r,
            Spec {
                name: &name,
                shortcut: "",
                enabled: b.enabled,
                checked: None,
                sense: Sense::click(),
            },
        )
    });
    if b.checked {
        ui.painter()
            .rect_filled(rect, theme::radius(t.radius_md), t.accent_subtle.color32());
    }
    state_overlay(ui, t, &response, b.enabled, t.radius_md);
    if let Some(c) = &chevron {
        state_overlay(ui, t, c, b.enabled, t.radius_md);
    }
    let (icon_colour, text_colour) = if !b.enabled {
        (t.text_disabled, t.text_disabled)
    } else if b.checked {
        (t.accent, t.accent)
    } else {
        (t.text_secondary, t.text_primary)
    };
    let galley = ui.painter().layout_no_wrap(
        b.bar_label.clone(),
        theme::font(&t.type_small),
        text_colour.color32(),
    );
    let inner = Rect::from_min_max(rect.min, pos2(rect.right() - chevron_w, rect.bottom()));
    if b.size == CommandSize::Large && !compact(t) {
        let h = t.icon_md + t.space_1 + galley.size().y;
        let top = inner.center().y - h / 2.0;
        let icon = Rect::from_center_size(
            pos2(inner.center().x, top + t.icon_md / 2.0),
            Vec2::splat(t.icon_md),
        );
        paint_icon(ui, b.icon, icon, icon_colour.color32(), t.icon_stroke);
        let at = pos2(
            inner.center().x - galley.size().x / 2.0,
            top + t.icon_md + t.space_1,
        );
        ui.painter().galley(at, galley, text_colour.color32());
    } else {
        let icon_size = if b.size == CommandSize::Large {
            t.icon_md
        } else {
            t.icon_sm
        };
        let icon = Rect::from_min_size(
            pos2(inner.left() + t.space_icon, inner.center().y - icon_size / 2.0),
            Vec2::splat(icon_size),
        );
        paint_icon(ui, b.icon, icon, icon_colour.color32(), t.icon_stroke);
        let at = pos2(
            icon.right() + t.space_icon,
            inner.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(at, galley, text_colour.color32());
    }
    if chevron_w > 0.0 {
        let r = Rect::from_min_size(
            pos2(rect.right() - t.icon_sm, rect.center().y - t.icon_sm / 2.0),
            Vec2::splat(t.icon_sm),
        );
        paint_icon(ui, "chevron-down", r, icon_colour.color32(), t.icon_stroke);
    }
    (response, chevron)
}

/// A command in a contextual toolbar, with the main ribbon's sizing, painting and accessible name.
pub(crate) fn inline_command(ui: &mut Ui, b: &CommandButton) -> Response {
    let t = theme::current(ui.ctx());
    let size = button_size(ui, &t, b);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    command_button(ui, &t, b, rect).0
}

/// One or two small commands of a contextual command bar laid out via [`layout_pair`], matching [`layout_group`]
/// (stacked vertically with matched width in Comfortable mode, or side by side on one row in Compact mode).
pub(crate) fn stacked_pair(
    ui: &mut Ui,
    top: &CommandButton,
    bottom: Option<&CommandButton>,
) -> (Response, Option<Response>) {
    let t = theme::current(ui.ctx());
    let top_size = button_size(ui, &t, top);
    let bottom_size = bottom.map(|b| button_size(ui, &t, b));
    let height = if !compact(&t)
        && let Some(below) = bottom_size
    {
        top_size.y + below.y
    } else if bottom_size.is_none() {
        top_size.y.max(t.size_command_large_height)
    } else {
        top_size.y.max(bottom_size.map_or(0.0, |b| b.y))
    };
    let (r_top_rel, r_bottom_rel, width) = layout_pair(&t, 0.0, height / 2.0, top_size, bottom_size);
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let offset = area.min.to_vec2();
    let (r_top, _) = command_button(ui, &t, top, r_top_rel.translate(offset));
    let r_bottom = bottom
        .zip(r_bottom_rel)
        .map(|(b, r)| command_button(ui, &t, b, r.translate(offset)).0);
    (r_top, r_bottom)
}

/// The vertical divider between two groups of a contextual command bar.
pub(crate) fn bar_divider(ui: &mut Ui) {
    let t = theme::current(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(2.0 * t.space_2 + t.border_width, t.size_command_large_height),
        Sense::hover(),
    );
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        theme::stroke(t.border_width, t.border_subtle),
    );
}

/// A menu of `items` ([`crate::menu::items`]).
fn items_menu(ui: &mut Ui, items: &[ActionItem], events: &mut Vec<Event>) {
    crate::menu::items(ui, items, events);
}

/// The menu of the buttons of `g` (a collapsed group): plain commands as items, menu buttons as submenus, fitted
/// ([`crate::menu::entries_fitted`]).
fn group_menu(ui: &mut Ui, g: &GroupModel, events: &mut Vec<Event>) {
    let mut entries = Vec::new();
    for b in &g.buttons {
        match &b.kind {
            // A menu button's list, a submenu beside its entry.
            ButtonKind::Menu(items) => entries.push(MenuEntry::Group {
                group: g.group,
                label: b.label.clone(),
                icon: b.icon,
                entries: items.iter().cloned().map(MenuEntry::Item).collect(),
            }),
            ButtonKind::Plain | ButtonKind::Split(_) => {
                entries.push(MenuEntry::Item(ActionItem {
                    id: b.id,
                    label: b.name().to_owned(),
                    shortcut: b.shortcut.clone(),
                    enabled: b.enabled,
                    reason: b.reason.clone(),
                    checked: b.checked,
                    icon: (!b.icon.is_empty()).then_some(b.icon),
                    topic: b.topic,
                    params: Value::Null,
                }));
                if let ButtonKind::Split(variants) = &b.kind {
                    entries.extend(
                        variants
                            .iter()
                            .filter(|v| v.id != b.id)
                            .map(|v| MenuEntry::Item(v.clone())),
                    );
                }
            }
        }
    }
    crate::menu::entries_fitted(ui, &entries, events);
}

/// A menu button named `label` with the icon `icon` at `rect` (a collapsed group, More).
fn menu_button(ui: &Ui, t: &Tokens, id: Id, rect: Rect, label: &str, icon: &str) -> Response {
    let response = button_response(
        ui,
        id,
        rect,
        Spec {
            name: label,
            shortcut: "",
            enabled: true,
            checked: None,
            sense: Sense::click(),
        },
    );
    state_overlay(ui, t, &response, true, t.radius_md);
    let colour = t.text_primary.color32();
    let icon_rect = Rect::from_min_size(
        pos2(rect.left() + t.space_icon, rect.center().y - t.icon_sm / 2.0),
        Vec2::splat(t.icon_sm),
    );
    paint_icon(ui, icon, icon_rect, t.text_secondary.color32(), t.icon_stroke);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), theme::font(&t.type_small), colour);
    let at = pos2(
        icon_rect.right() + t.space_icon,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, colour);
    let chevron = Rect::from_min_size(
        pos2(rect.right() - t.icon_sm, rect.center().y - t.icon_sm / 2.0),
        Vec2::splat(t.icon_sm),
    );
    paint_icon(
        ui,
        "chevron-down",
        chevron,
        t.text_secondary.color32(),
        t.icon_stroke,
    );
    response
}

/// One tab of the tab row at `r`: its label, bold and underlined while it is the active one, greyed with `reason`
/// while it cannot be chosen; a Tab node for a screen reader.
fn tab_button(
    ui: &mut Ui,
    t: &Tokens,
    r: Rect,
    id: Id,
    label: &str,
    active: bool,
    reason: Option<String>,
) -> Response {
    let enabled = reason.is_none();
    let response = ui.interact(r, id, Sense::click());
    let name = label.to_owned();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, enabled, active, &name));
    // A tab is selected, not toggled (egui maps `selected` to AccessKit's toggled state).
    ui.ctx()
        .accesskit_node_builder(response.id, |n| n.set_selected(active));
    state_overlay(ui, t, &response, enabled, t.radius_md);
    let (font, colour) = if active {
        (theme::font(&t.type_body_strong), t.text_primary)
    } else if enabled {
        (theme::font(&t.type_body), t.text_secondary)
    } else {
        (theme::font(&t.type_body), t.text_disabled)
    };
    let response = response.disabled_tip(reason);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, colour.color32());
    let at = Align2::CENTER_CENTER.align_size_within_rect(galley.size(), r).min;
    ui.painter().galley(at, galley, colour.color32());
    if active {
        let line = Rect::from_min_max(
            // The 2-px underline (`space.1` high), inset `space.4` from both ends.
            pos2(r.left() + t.space_4, r.bottom() - t.space_1),
            pos2(r.right() - t.space_4, r.bottom()),
        );
        ui.painter()
            .rect_filled(line, theme::radius(t.radius_mark), t.accent.color32());
    }
    response
}

/// A 1-px vertical line from `top` to `bottom` at `x`.
fn vline(ui: &Ui, x: f32, top: f32, bottom: f32, colour: theme::Rgba, width: f32) {
    ui.painter()
        .line_segment([pos2(x, top), pos2(x, bottom)], theme::stroke(width, colour));
}

impl CommandBarHost {
    pub(crate) fn new() -> CommandBarHost {
        CommandBarHost::default()
    }

    /// The command search field's rectangle in the last frame (the palette's anchor).
    pub(crate) fn search_rect(&self) -> Option<Rect> {
        self.search
    }

    /// The bar's rectangle in the last frame.
    pub(crate) fn bar_rect(&self) -> Option<Rect> {
        self.bar
    }

    /// Whether the collapsed bar's command row shows as a popover.
    pub(crate) fn popover_open(&self) -> bool {
        self.popover
    }

    /// Closes the popover (Escape, a command ran, the bar was restored).
    pub(crate) fn close_popover(&mut self) {
        self.popover = false;
    }

    /// Paints the bar of `shell` into `ui` (a top panel exactly [`bar_height`] high) and collects what the user did.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        shell: &ShellModel,
        events: &mut Vec<Event>,
        editor_view: &mut crate::symbol_editor::EditorView,
    ) {
        let t = theme::current(ui.ctx());
        let model = shown_command_bar(shell);
        if !model.collapsed {
            self.popover = false;
        }
        let rect = ui.max_rect();
        self.bar = Some(rect);
        let bar_id = Id::unique("command-bar");
        let bar = ui.interact(rect, bar_id, Sense::hover());
        let bar_name = strings::text(key!("commandbar-name")).to_owned();
        bar.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Toolbar, true, &bar_name));
        let before = events.len();
        ui.scope_builder(
            UiBuilder::new().max_rect(rect).accessibility_parent(bar_id),
            |ui| {
                let tab_row = Rect::from_min_size(rect.min, vec2(rect.width(), t.size_tab_row));
                self.tab_row(ui, &t, shell, &model, tab_row, events);
                if !model.collapsed {
                    let row = Rect::from_min_size(
                        pos2(rect.left(), tab_row.bottom()),
                        vec2(rect.width(), t.size_command_row),
                    );
                    let parts = shell.screen() == ew_viewmodel::shell::Screen::Parts;
                    if parts && shell.symbol_editor().is_some() {
                        ui.painter()
                            .rect_filled(row, theme::SQUARE, t.surface_panel.color32());
                        ui.scope_builder(
                            UiBuilder::new().max_rect(row.shrink2(vec2(t.space_3, 0.0))),
                            |ui| editor_view.toolbar(ui, shell, events),
                        );
                    } else if parts {
                        ui.painter()
                            .rect_filled(row, theme::SQUARE, t.surface_panel.color32());
                        ui.scope_builder(
                            UiBuilder::new().max_rect(row.shrink2(vec2(t.space_3, 0.0))),
                            |ui| crate::parts_place::toolbar(ui, shell, events),
                        );
                    } else {
                        command_row(ui, &t, &model, row, events);
                    }
                }
                // The line under the bar.
                let y = rect.bottom() - t.border_width / 2.0;
                ui.painter().line_segment(
                    [pos2(rect.left(), y), pos2(rect.right(), y)],
                    theme::stroke(t.border_width, t.border_default),
                );
            },
        );
        if model.collapsed && self.popover {
            let row = Rect::from_min_size(
                pos2(rect.left(), rect.bottom()),
                vec2(rect.width(), t.size_command_row),
            );
            let mut ran = false;
            egui::Area::new(Id::unique("command-row-popover"))
                .fixed_pos(row.min)
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    ui.painter()
                        .add(theme::shadow(&t.elevation_2).as_shape(row, theme::SQUARE));
                    let n = events.len();
                    command_row(ui, &t, &model, row, events);
                    ran = events.len() > n;
                    ui.allocate_rect(row, Sense::hover());
                });
            if ran {
                self.popover = false;
            }
        }
        // A command ran from the bar: the popover closes.
        if events.len() > before && model.collapsed {
            self.popover = false;
        }
    }

    /// The tab row: the app button, quick access, the tabs and the command search.
    fn tab_row(
        &mut self,
        ui: &mut Ui,
        t: &Tokens,
        shell: &ShellModel,
        model: &CommandBarModel,
        row: Rect,
        events: &mut Vec<Event>,
    ) {
        let cy = row.center().y;
        let mut x = row.left() + t.space_3;
        // The app button (accessible name "Menu"): the product mark, the name, a chevron.
        let name = strings::text(key!("commandbar-app"));
        let name_galley = ui.painter().layout_no_wrap(
            name.to_owned(),
            theme::font(&t.type_body_strong),
            t.text_primary.color32(),
        );
        let w = t.space_3
            + t.icon_sm
            + t.space_icon
            + name_galley.size().x
            + t.space_icon
            + t.icon_sm
            + t.space_3;
        let app = Rect::from_min_size(
            pos2(x, cy - t.size_control_inline / 2.0),
            vec2(w, t.size_control_inline),
        );
        let menu_name = strings::text(key!("commandbar-menu"));
        // Its key is the keymap's binding of the app menu (Alt alone opens it too).
        let app_key = ew_viewmodel::actions::find("ui.app_menu")
            .map(|m| ew_viewmodel::keymap::short_display(&shell.shortcut_text(m)))
            .unwrap_or_default();
        let response = button_response(
            ui,
            Id::unique(APP_BUTTON),
            app,
            Spec {
                name: menu_name,
                shortcut: &app_key,
                enabled: true,
                checked: None,
                sense: Sense::click(),
            },
        )
        .tip(strings::format(key!("name-with-key"), &[menu_name, "Alt"]));
        // The pop-up's expanded state with it.
        let open = egui::Popup::is_id_open(ui.ctx(), app_menu_id());
        ui.ctx().accesskit_node_builder(response.id, |n| {
            n.set_description(name.to_owned());
            n.set_has_popup(egui::accesskit::HasPopup::Menu);
            n.set_expanded(open);
        });
        state_overlay(ui, t, &response, true, t.radius_md);
        let mark = Rect::from_min_size(
            pos2(app.left() + t.space_3, cy - t.icon_sm / 2.0),
            Vec2::splat(t.icon_sm),
        );
        ui.painter()
            .rect_filled(mark, theme::radius(t.radius_sm), t.accent.color32());
        paint_icon(
            ui,
            "bolt",
            mark.shrink(t.space_1),
            t.text_on_accent.color32(),
            t.icon_stroke_lg,
        );
        let at = pos2(mark.right() + t.space_icon, cy - name_galley.size().y / 2.0);
        let name_w = name_galley.size().x;
        ui.painter().galley(at, name_galley, t.text_primary.color32());
        let chevron = Rect::from_min_size(
            pos2(at.x + name_w + t.space_icon, cy - t.icon_sm / 2.0),
            Vec2::splat(t.icon_sm),
        );
        paint_icon(
            ui,
            "chevron-down",
            chevron,
            t.text_secondary.color32(),
            t.icon_stroke,
        );
        // Doc 16a §6.13: the menu container's border and the submenus' gap.
        let config = crate::menu::menu_config(t);
        Popup::menu(&response)
            .style(config.style.clone())
            .info(
                egui::UiStackInfo::new(egui::UiKind::Menu)
                    .with_tag_value(egui::containers::menu::MenuConfig::MENU_CONFIG_TAG, config),
            )
            .show(|ui| crate::menu::app_menu(ui, shell, events));
        x = app.right();
        // Quick access between two separators.
        let separator = |ui: &Ui, x: &mut f32| {
            *x += t.space_2;
            vline(
                ui,
                *x,
                cy - t.icon_sm / 2.0,
                cy + t.icon_sm / 2.0,
                t.border_default,
                t.border_width,
            );
            *x += t.border_width + t.space_2;
        };
        separator(ui, &mut x);
        for b in &model.quick {
            let r = Rect::from_min_size(
                pos2(x, cy - t.size_quick_access_height / 2.0),
                vec2(t.size_quick_access_width, t.size_quick_access_height),
            );
            let response = button_response(
                ui,
                Id::unique(("quick", b.id)),
                r,
                Spec {
                    name: &b.label,
                    shortcut: &b.shortcut,
                    enabled: b.enabled,
                    checked: None,
                    sense: Sense::click(),
                },
            )
            .tip(tooltip(b));
            offer_help(&response, b);
            state_overlay(ui, t, &response, b.enabled, t.radius_sm);
            let colour = if b.enabled {
                t.text_secondary
            } else {
                t.text_disabled
            };
            let icon = Rect::from_center_size(r.center(), Vec2::splat(t.icon_sm));
            paint_icon(ui, b.icon, icon, colour.color32(), t.icon_stroke);
            if response.clicked() && b.enabled {
                events.push(Event::Action(b.id, Value::Null));
            } else if response.clicked() {
                // A greyed command says why.
                say_why(b, events);
            }
            x = r.right();
        }
        separator(ui, &mut x);
        // The tabs: a TabList of Tab nodes; the label width is the SemiBold one, so the active tab does not move the
        // others. Over Parts, its two: Part and Drawing (doc 07 §5.1).
        let font = theme::font(&t.type_body_strong);
        let place: Vec<(String, bool, Option<String>, Value)> = model
            .place_tabs
            .as_ref()
            .map(|p| {
                vec![
                    (
                        strings::text(key!("parts-tab-part")).to_owned(),
                        !p.drawing,
                        None,
                        json!({ "done": true }),
                    ),
                    (
                        strings::text(key!("parts-tab-drawing")).to_owned(),
                        p.drawing,
                        p.drawing_reason.clone(),
                        json!({}),
                    ),
                ]
            })
            .unwrap_or_default();
        let widths: Vec<f32> = (model.tabs.iter().map(|(_, l)| l))
            .chain(place.iter().map(|(l, ..)| l))
            .map(|l| crate::components::text_width(ui, l, font.clone()) + 2.0 * t.space_4)
            .collect();
        let tabs_rect = Rect::from_min_size(pos2(x, row.top()), vec2(widths.iter().sum(), t.size_tab_row));
        let list_id = Id::unique("command-tabs");
        let list = ui.interact(tabs_rect, list_id, Sense::hover());
        let list_name = strings::text(key!("commandbar-tabs")).to_owned();
        list.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TabList, true, &list_name));
        ui.scope_builder(
            UiBuilder::new().max_rect(tabs_rect).accessibility_parent(list_id),
            |ui| {
                let mut widths = widths.iter();
                for (tab, label) in &model.tabs {
                    let w = widths.next().copied().unwrap_or_default();
                    let r = Rect::from_min_size(pos2(x, row.top()), vec2(w, t.size_tab_row));
                    x = r.right();
                    let active = *tab == model.tab;
                    // With no project the bar is its tab row and no tab is active: a tab is marked only while its
                    // command row shows as the popover (doc 16a §5.2).
                    let marked = active && (shell.has_project() || !model.collapsed || self.popover);
                    // Without a project a tab that needs one is greyed with its reason.
                    let reason = ew_viewmodel::command_bar::tab_reason(shell, *tab);
                    let response =
                        tab_button(ui, t, r, tab_id(*tab), label, marked, reason.map(str::to_owned));
                    if reason.is_some() {
                        // A greyed tab says why, as a greyed command does.
                        if response.clicked() {
                            events.push(Event::DisabledClick(
                                "view.command_tab",
                                json!({ "tab": tab.word() }),
                            ));
                        }
                    } else if model.collapsible && response.double_clicked() {
                        events.push(Event::Action("view.command_bar", json!({})));
                        self.popover = false;
                    } else if response.clicked() {
                        if model.collapsed {
                            // A tab of the collapsed bar shows its command row as a popover; the active tab toggles it.
                            self.popover = !(active && self.popover);
                        }
                        if !active {
                            events.push(Event::Action("view.command_tab", json!({ "tab": tab.word() })));
                        }
                    }
                }
                // Parts' Part and Drawing: the drawing in hand shown, or left for the part's sheet.
                for (i, (label, active, reason, params)) in place.into_iter().enumerate() {
                    let w = widths.next().copied().unwrap_or_default();
                    let r = Rect::from_min_size(pos2(x, row.top()), vec2(w, t.size_tab_row));
                    x = r.right();
                    let response = tab_button(
                        ui,
                        t,
                        r,
                        Id::unique(("place-tab", i)),
                        &label,
                        active,
                        reason.clone(),
                    );
                    if response.clicked() && reason.is_none() && !active {
                        events.push(Event::Action("parts.draw", params));
                    } else if response.clicked() && reason.is_some() {
                        events.push(Event::DisabledClick("parts.draw", params));
                    }
                }
            },
        );
        // The command search at the right end: a field that opens the palette anchored under it. it grows
        // with the window, a share of the tab row, never under `size.search.width`.
        let search_width = search_width(t, row.width());
        let search = Rect::from_min_size(
            pos2(
                row.right() - t.space_3 - search_width,
                cy - t.size_search_height / 2.0,
            ),
            vec2(search_width, t.size_search_height),
        );
        self.search = Some(search);
        workspace_switch(ui, t, model, x, search.left() - t.space_3, cy, events);
        let placeholder = strings::text(key!("commandbar-search")).to_owned();
        let response = ui.interact(search, Id::unique("command-search"), Sense::click());
        // The palette's key as the keymap binds it.
        let palette_key = ew_viewmodel::actions::find("tools.palette")
            .map(|a| shell.shortcut_text(a))
            .unwrap_or_default();
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SearchInput, true, &placeholder));
        ui.ctx().accesskit_node_builder(response.id, |n| {
            n.set_placeholder(placeholder.clone());
            n.set_keyboard_shortcut(ew_viewmodel::keymap::short_display(&palette_key));
            // The field holds no text of its own (it opens the palette).
            n.set_value("");
        });
        // A click, or Enter or Space on the field Tab reached, opens the palette; Tab alone passes on with the focus
        // ring on show (opened on the focus, the palette held Tab there and never let it reach the screen below).
        let open = shell.palette().is_some();
        if response.clicked() && !open {
            events.push(Event::Action("tools.palette", Value::Null));
        }
        ui.painter()
            .rect_filled(search, theme::radius(t.radius_md), t.surface_panel.color32());
        ui.painter().rect_stroke(
            search,
            theme::radius(t.radius_md),
            theme::stroke(t.border_width, t.border_default),
            egui::StrokeKind::Inside,
        );
        crate::components::focus_ring(ui, &response, t.radius_md);
        let icon = Rect::from_min_size(
            pos2(search.left() + t.space_3, cy - t.icon_sm / 2.0),
            Vec2::splat(t.icon_sm),
        );
        paint_icon(ui, "search", icon, t.text_tertiary.color32(), t.icon_stroke);
        // The key's chip is greyed while the first run or the wizard shows: every key is theirs, Ctrl+K among them.
        let modal = matches!(
            shell.screen(),
            ew_viewmodel::shell::Screen::FirstRun | ew_viewmodel::shell::Screen::Wizard
        );
        let (chip_text, chip_border) = if modal {
            (t.text_disabled, t.border_subtle)
        } else {
            (t.text_tertiary, t.border_default)
        };
        let chip = ui.painter().layout_no_wrap(
            strings::text(key!("commandbar-search-key")).to_owned(),
            theme::font(&t.type_caption),
            chip_text.color32(),
        );
        let chip_rect = Rect::from_min_size(
            pos2(
                search.right() - t.space_3 - chip.size().x - 2.0 * t.space_2,
                cy - chip.size().y / 2.0,
            ),
            vec2(chip.size().x + 2.0 * t.space_2, chip.size().y),
        );
        ui.painter().rect_stroke(
            chip_rect,
            theme::radius(t.radius_sm),
            theme::stroke(t.border_width, chip_border),
            egui::StrokeKind::Inside,
        );
        let chip_size = chip.size();
        ui.painter()
            .galley(chip_rect.center() - chip_size / 2.0, chip, chip_text.color32());
        // The placeholder between the icon and the chip, cut with an ellipsis where a language's text is longer.
        let left = icon.right() + t.space_3;
        let mut job = egui::text::LayoutJob::simple_singleline(
            placeholder,
            theme::font(&t.type_body),
            t.text_tertiary.color32(),
        );
        job.wrap =
            egui::text::TextWrapping::truncate_at_width((chip_rect.left() - t.space_3 - left).max(0.0));
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let at = pos2(left, cy - galley.size().y / 2.0);
        ui.painter().galley(at, galley, t.text_tertiary.color32());
    }
}

/// The tab row's workspace switch (doc 16a §5.2, §6.20): a segmented control of the workspaces, its right end at
/// `right`, the active one chosen; a click loads the other one. Drawn only where it fits right of the tabs (`left`).
fn workspace_switch(
    ui: &mut Ui,
    t: &Tokens,
    model: &CommandBarModel,
    left: f32,
    right: f32,
    cy: f32,
    events: &mut Vec<Event>,
) {
    let chosen_font = theme::font(&theme::TypeToken {
        semibold: true,
        ..t.type_small
    });
    let item_w = model
        .workspaces
        .iter()
        .map(|w| crate::components::text_width(ui, &w.label, chosen_font.clone()))
        .fold(0.0, f32::max)
        + 2.0 * t.space_3;
    let n = model.workspaces.len() as f32;
    let track = Rect::from_min_max(
        pos2(
            right - n * item_w - 2.0 * t.space_1,
            cy - t.size_control_inline / 2.0 - t.space_1,
        ),
        pos2(right, cy + t.size_control_inline / 2.0 + t.space_1),
    );
    if model.workspaces.is_empty() || track.left() < left + t.space_3 {
        return;
    }
    let list_id = Id::unique("workspace-switch");
    let list = ui.interact(track, list_id, Sense::hover());
    let list_name = strings::text(key!("commandbar-workspaces")).to_owned();
    // A choice of one, not a list of tabs: the command tabs hold a tab of the same name (PLC).
    list.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, &list_name));
    ui.painter()
        .rect_filled(track, theme::radius(t.radius_md), t.surface_sunken.color32());
    let inner = track.shrink(t.space_1);
    let items = ui.new_child(UiBuilder::new().max_rect(track).accessibility_parent(list_id));
    for (i, w) in model.workspaces.iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(inner.left() + i as f32 * item_w, inner.top()),
            vec2(item_w, inner.height()),
        );
        let response = items.interact(rect, list_id.with(&w.name), Sense::click());
        let label = w.label.clone();
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, w.active, &label));
        let (font, colour) = if w.active {
            ui.painter()
                .add(theme::shadow(&t.elevation_1).as_shape(rect, theme::radius(t.radius_sm)));
            ui.painter()
                .rect_filled(rect, theme::radius(t.radius_sm), t.surface_panel.color32());
            (chosen_font.clone(), t.text_primary)
        } else {
            state_overlay(ui, t, &response, true, t.radius_sm);
            (theme::font(&t.type_small), t.text_secondary)
        };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            &w.label,
            font,
            colour.color32(),
        );
        if response.clicked() && !w.active {
            events.push(Event::Action("view.workspace_load", json!({ "name": w.name })));
        }
    }
}

/// The command row of `model` in `row`: its panel fill and top hairline, the groups and the next step.
fn command_row(ui: &mut Ui, t: &Tokens, model: &CommandBarModel, row: Rect, events: &mut Vec<Event>) {
    ui.painter()
        .rect_filled(row, theme::SQUARE, t.surface_panel.color32());
    let y = row.top() + t.border_width / 2.0;
    ui.painter().line_segment(
        [pos2(row.left(), y), pos2(row.right(), y)],
        theme::stroke(t.border_width, t.border_subtle),
    );
    // The content below the hairline.
    let content = Rect::from_min_max(pos2(row.left(), row.top() + t.border_width), row.max);
    let layout = layout_row(ui, t, model, content);
    let divider_h = if compact(t) {
        t.size_command_small
    } else {
        t.size_command_large_height
    };
    for (n, (gi, rect, placed, collapsed)) in layout.groups.iter().enumerate() {
        let g = &model.groups[*gi];
        if n > 0 {
            vline(
                ui,
                rect.left() - t.border_width / 2.0,
                content.center().y - divider_h / 2.0,
                content.center().y + divider_h / 2.0,
                t.border_subtle,
                t.border_width,
            );
        }
        let group_id = Id::unique(("command-group", g.group.word()));
        let node = ui.interact(*rect, group_id, Sense::hover());
        let name = g.label.clone();
        node.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, &name));
        ui.scope_builder(
            UiBuilder::new().max_rect(*rect).accessibility_parent(group_id),
            |ui| {
                if *collapsed {
                    let r = placed[0].rect;
                    let icon = g.buttons.first().map_or("dots", |b| b.icon);
                    let response = menu_button(ui, t, group_id.with("menu"), r, &g.label, icon);
                    Popup::menu(&response).show(|ui| group_menu(ui, g, events));
                    return;
                }
                for p in placed {
                    let Some((gi, bi)) = p.button else { continue };
                    let b = &model.groups[gi].buttons[bi];
                    let (response, chevron) = command_button(ui, t, b, p.rect);
                    // Doc 16a §5.2: a click on a greyed command says why, as its tooltip does.
                    if response.clicked() && !b.enabled {
                        say_why(b, events);
                    }
                    match &b.kind {
                        ButtonKind::Plain => {
                            if response.clicked() && b.enabled {
                                events.push(Event::Action(b.id, Value::Null));
                            }
                        }
                        ButtonKind::Split(variants) => {
                            if response.clicked() && b.enabled {
                                events.push(Event::Action(b.id, Value::Null));
                            }
                            if let Some(c) = chevron {
                                Popup::menu(&c).show(|ui| items_menu(ui, variants, events));
                            }
                        }
                        ButtonKind::Menu(items) => {
                            if b.enabled {
                                Popup::menu(&response).show(|ui| items_menu(ui, items, events));
                            }
                        }
                    }
                }
            },
        );
    }
    if let Some(r) = layout.more_rect {
        let name = strings::text(key!("commandbar-more"));
        let response = menu_button(ui, t, Id::unique("command-more"), r, name, "dots");
        Popup::menu(&response).show(|ui| {
            for gi in &layout.more {
                let g = &model.groups[*gi];
                crate::components::submenu(ui, g.label.as_str(), |ui| group_menu(ui, g, events));
            }
        });
    }
    for (i, (r, b)) in layout.steps.iter().zip(&model.steps).enumerate() {
        // The last stands at the row's end and is the Primary one: Check project, on every tab.
        let kind = if i + 1 == model.steps.len() {
            Kind::Primary
        } else {
            Kind::Secondary
        };
        next_step(ui, t, b, *r, (kind, layout.steps_labelled), events);
    }
}

/// A step at the row's end (doc 16a §5.2, §6.2): the one Primary button of the chrome or a Secondary one beside it,
/// with its label or (`labelled` false) its icon alone, named by its label and with it in its tooltip either way.
fn next_step(
    ui: &Ui,
    t: &Tokens,
    b: &CommandButton,
    rect: Rect,
    (kind, labelled): (Kind, bool),
    events: &mut Vec<Event>,
) {
    let response = button_response(
        ui,
        Id::unique(("command-next", b.id)),
        rect,
        Spec {
            name: &b.bar_label,
            shortcut: &b.shortcut,
            enabled: b.enabled,
            checked: None,
            sense: Sense::click(),
        },
    )
    .tip(tooltip(b));
    offer_help(&response, b);
    crate::components::focus_ring(ui, &response, t.radius_md);
    let (fill, text) = match (kind, b.enabled) {
        (Kind::Primary, false) => (t.border_subtle, t.text_disabled),
        (Kind::Primary, true) if response.hovered() => (t.accent_hover, t.text_on_accent),
        (Kind::Primary, true) => (t.accent, t.text_on_accent),
        (_, enabled) => {
            let (fill, text, ..) = crate::components::button_look(t, kind, enabled);
            (fill, text)
        }
    };
    ui.painter()
        .rect_filled(rect, theme::radius(t.radius_md), fill.color32());
    if kind != Kind::Primary {
        ui.painter().rect_stroke(
            rect,
            theme::radius(t.radius_md),
            theme::stroke(t.border_width, t.border_default),
            egui::StrokeKind::Inside,
        );
        state_overlay(ui, t, &response, b.enabled, t.radius_md);
    }
    let galley = ui.painter().layout_no_wrap(
        b.bar_label.clone(),
        theme::font(&t.type_body_strong),
        text.color32(),
    );
    let icon = Rect::from_min_size(
        pos2(rect.left() + t.space_4, rect.center().y - t.icon_sm / 2.0),
        Vec2::splat(t.icon_sm),
    );
    paint_icon(ui, b.icon, icon, text.color32(), t.icon_stroke);
    if labelled {
        let at = pos2(
            icon.right() + t.space_icon,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(at, galley, text.color32());
    }
    if response.clicked() && b.enabled {
        events.push(Event::Action(b.id, Value::Null));
    } else if response.clicked() {
        // A greyed command says why.
        say_why(b, events);
    }
}

/// The tab before (`step` −1) or after (`step` 1) `tab`, cyclic (Left and Right on the tab row).
pub(crate) fn step_tab(tab: Tab, step: isize) -> Tab {
    let i = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0) as isize;
    Tab::ALL[(i + step).rem_euclid(Tab::ALL.len() as isize) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_and_right_wrap_around_the_tabs() {
        assert_eq!(step_tab(Tab::Project, -1), Tab::View);
        assert_eq!(step_tab(Tab::View, 1), Tab::Project);
        assert_eq!(step_tab(Tab::Draw, 1), Tab::Plc);
        assert_eq!(step_tab(Tab::Draw, -1), Tab::Page);
    }

    #[test]
    fn the_bar_is_85_px_comfortable_and_69_compact_and_32_collapsed() {
        let c = theme::tokens(theme::Theme::Light, Density::Comfortable);
        let k = theme::tokens(theme::Theme::Light, Density::Compact);
        assert_eq!(bar_height(&c, false), 85.0);
        assert_eq!(bar_height(&k, false), 69.0);
        assert_eq!(bar_height(&c, true), 33.0);
    }

    /// The search keeps `size.search.width` in a small window and grows with the row, at 2560 too.
    #[test]
    fn the_search_grows_with_the_row_from_its_token() {
        let t = theme::tokens(theme::Theme::Light, Density::Comfortable);
        assert_eq!(search_width(&t, 1280.0), t.size_search_width);
        let (main, extension) = (search_width(&t, 1920.0), search_width(&t, 2560.0));
        assert!(
            main > t.size_search_width && extension > main,
            "{main} {extension}"
        );
    }

    /// FT-3100: a lone small button spans the full command-button height in the row (centred on `cy`), while a pair
    /// of small buttons stays at `size.command.small` each.
    #[test]
    fn a_lone_small_button_fills_the_row_height_while_a_pair_stays_small() {
        for density in [Density::Comfortable, Density::Compact] {
            let t = theme::tokens(theme::Theme::Light, density);
            let small = vec2(80.0, t.size_command_small);
            let partner = vec2(90.0, t.size_command_small);
            let cy = 100.0;

            let (lone, second, next_x) = layout_pair(&t, 10.0, cy, small, None);
            assert!(second.is_none());
            assert_eq!(lone.width(), small.x, "{density:?}");
            assert_eq!(lone.height(), t.size_command_large_height, "{density:?}");
            assert_eq!(lone.center().y, cy, "{density:?}");
            assert_eq!(next_x, 10.0 + small.x, "{density:?}");

            let (first, second, _) = layout_pair(&t, 10.0, cy, small, Some(partner));
            let second = second.expect("pair has two rectangles");
            assert_eq!(first.height(), t.size_command_small, "{density:?}");
            assert_eq!(second.height(), t.size_command_small, "{density:?}");
        }
    }
}
