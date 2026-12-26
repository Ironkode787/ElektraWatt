// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool HUD and the zoom control of the page view (doc 16a §5.5), from
//! `ew_viewmodel::command_bar::hud`. The HUD is a pill centred in the band at the foot of the page view
//! ([`strip_height`]): the active tool as an accent pill, the three quick tools (Wire, Symbol, Text), a divider and
//! the prompt (the selection and its keys, the pick stack under the pointer, or the tool's target and keys) with the
//! ways on it names as buttons at the pill's end (a layout page's Unplaced devices). It
//! never takes the keyboard focus and it stays where it is, so its buttons can be reached (moving away from the
//! pointer put them out of reach). It floats over the canvas: its own rounded shape with a shadow and
//! nothing behind it, the drawing visible to its edge (the strip of its own it has, so that it
//! did not cover the title block, cut the drawing off instead; the page pans under it). Its buttons show the
//! hover and the press in a light overlay on the dark surface, and a quick tool that is the active tool shows it is
//! on.
//! The zoom control is a column of three icon buttons at the bottom right. The HUD replaces the tool strip under the
//! menu bar; the fields of the IP, Text, Wire marker and Structure box tools moved into the "Tool options" card at the
//! page view's top left (`app.rs`).
//!
//! AccessKit: the HUD is one `Status` node named "Tool" whose value is the tool, its target and the prompt; its
//! buttons are named, not focusable (`Sense::CLICK`).

use egui::{Id, Pos2, Rect, Sense, Ui, UiBuilder, Vec2, pos2, vec2};
use ew_viewmodel::command_bar::{CommandButton, action_button, hud};
use ew_viewmodel::key;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::strings;
use serde_json::Value;

use crate::app::Event;
use crate::command_bar::{PROMPT_OPACITY, Spec, button_response, paint_icon, state_overlay};
use crate::icons::IconId;
use crate::theme::{self, Tokens, TypeToken};

/// The opacity of the HUD's divider (the mockup's `.hud .div`, a quarter of the text colour).
const DIVIDER_OPACITY: f32 = 0.25;

/// The zoom control's actions, top to bottom (doc 16a §5.5).
const ZOOM: [&str; 3] = ["view.zoom_in", "view.zoom_out", "view.fit_page"];

/// `type.small` in SemiBold: the active tool's name.
fn small_strong(t: &Tokens) -> TypeToken {
    TypeToken {
        semibold: true,
        ..t.type_small
    }
}

/// The height of the band at the foot of the page view that holds the HUD: the pill with `space.2` above and below
/// it.
pub(crate) fn strip_height(t: &Tokens) -> f32 {
    t.size_control + 4.0 * t.space_2
}

/// The HUD's rectangle of width `width` in its strip `strip` (doc 16a §5.5): centred both ways.
pub(crate) fn hud_rect(t: &Tokens, strip: Rect, width: f32) -> Rect {
    let height = t.size_control + 2.0 * t.space_2;
    Rect::from_center_size(strip.center(), vec2(width, height))
}

/// Paints the HUD of `shell` in its band `pane` over the canvas's foot and returns its rectangle.
pub(crate) fn show(
    ctx: &egui::Context,
    shell: &ShellModel,
    pane: Rect,
    card_typing: bool,
    events: &mut Vec<Event>,
) -> Rect {
    let t = theme::current(ctx);
    let mut h = hud(shell);
    // While a field of the tool's card holds the keys (`card_typing`, the IP tool's name field among them) the prompt
    // says what the keys do there: D is a letter of the name, Tab goes to the next measure.
    if (card_typing || ctx.memory(|m| m.has_focus(crate::fields::field_id(&Field::LinkName))))
        && let Some(prompt) = h.field_prompt.take()
    {
        h.prompt = prompt;
    }
    let measure = |text: &str, font: egui::FontId| {
        ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, theme::NONE).size())
    };
    let tool_w = t.space_3
        + t.icon_sm
        + t.space_icon
        + measure(&h.tool_label, theme::font(&small_strong(&t))).x
        + t.space_3;
    let prompt_size = measure(&h.prompt, theme::font(&t.type_small));
    // The prompt's buttons, at the pill's end: each its words with `space.3` at either side, `space.1` apart.
    let button_widths: Vec<f32> = h
        .buttons
        .iter()
        .map(|b| measure(&b.label, theme::font(&small_strong(&t))).x + 2.0 * t.space_3)
        .collect();
    let buttons_width = if button_widths.is_empty() {
        0.0
    } else {
        button_widths.iter().sum::<f32>() + (button_widths.len() - 1) as f32 * t.space_1 + t.space_2
    };
    let natural = t.space_2
        + tool_w
        + h.quick.len() as f32 * (t.space_1 + t.size_control)
        + 2.0 * t.space_1
        + t.border_width
        + t.space_icon
        + prompt_size.x
        + t.space_4
        + buttons_width;
    // The HUD never runs under the zoom column; past its room the prompt wraps onto a second
    // line within the pill's height and only then elides, whole in the HUD's accessible value and in a tooltip on the
    // prompt. The room grows with the page view (no fixed cap).
    let width = natural.min(max_width(&t, pane)).max(natural - prompt_size.x);
    let prompt_room = prompt_size.x - (natural - width);
    let elided = width < natural;
    // A wrapped prompt takes the narrowest room that keeps its two rows, and the pill narrows with it:
    // egui's wrap is greedy, so at the widest room the second row can be a single word.
    let (width, prompt_room) = if elided {
        let room = balanced_room(ctx, &t, &h.prompt, prompt_room);
        (width - (prompt_room - room), room)
    } else {
        (width, prompt_room)
    };
    let rect = hud_rect(&t, pane, width);
    let mut value = h.tool_label.clone();
    if let Some(target) = &h.target {
        value.push(' ');
        value.push_str(target);
    }
    value.push_str(" \u{b7} ");
    value.push_str(&h.prompt);
    egui::Area::new(Id::unique("tool-hud"))
        .fixed_pos(rect.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            ui.set_min_size(rect.size());
            // The shadow stays on the page view: it must not spill onto the bottom dock's tab bar below it.
            ui.set_clip_rect(pane);
            let status_id = Id::unique("tool-hud-status");
            let status = ui.interact(rect, status_id, Sense::hover());
            let name = strings::text(key!("hud-name")).to_owned();
            status.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Status, true, &name));
            ui.ctx().accesskit_node_builder(status_id, |n| {
                n.set_value(value.clone());
                n.set_live(egui::accesskit::Live::Polite);
            });
            ui.painter()
                .add(theme::shadow(&t.elevation_2).as_shape(rect, theme::radius(t.radius_pill)));
            ui.painter()
                .rect_filled(rect, theme::radius(t.radius_pill), t.surface_inverse.color32());
            ui.scope_builder(
                UiBuilder::new().max_rect(rect).accessibility_parent(status_id),
                |ui| {
                    let cy = rect.center().y;
                    let mut x = rect.left() + t.space_2;
                    // The active tool.
                    let r =
                        Rect::from_min_size(pos2(x, cy - t.size_control / 2.0), vec2(tool_w, t.size_control));
                    let tool = action_button(shell, h.tool);
                    // The tool's action may be unavailable (a project without pages): the button says so.
                    let tool_enabled = tool.as_ref().is_none_or(|b| b.enabled);
                    let response = button_response(
                        ui,
                        Id::unique("hud-tool"),
                        r,
                        Spec {
                            name: &h.tool_label,
                            shortcut: tool.as_ref().map_or("", |b| b.shortcut.as_str()),
                            enabled: tool_enabled,
                            checked: Some(true),
                            sense: Sense::CLICK,
                        },
                    );
                    ui.painter()
                        .rect_filled(r, theme::radius(t.radius_pill), t.accent.color32());
                    inverse_overlay(ui, &t, &response, tool_enabled, t.text_on_accent);
                    let icon = Rect::from_min_size(
                        pos2(r.left() + t.space_3, cy - t.icon_sm / 2.0),
                        Vec2::splat(t.icon_sm),
                    );
                    paint_icon(ui, h.icon, icon, t.text_on_accent.color32(), t.icon_stroke);
                    let galley = ui.painter().layout_no_wrap(
                        h.tool_label.clone(),
                        theme::font(&small_strong(&t)),
                        t.text_on_accent.color32(),
                    );
                    let at = pos2(icon.right() + t.space_icon, cy - galley.size().y / 2.0);
                    ui.painter().galley(at, galley, t.text_on_accent.color32());
                    if response.clicked() && tool_enabled {
                        events.push(Event::Action(h.tool, Value::Null));
                    }
                    x = r.right();
                    // The quick tools.
                    for id in h.quick.iter().copied() {
                        x += t.space_1;
                        let r = Rect::from_min_size(
                            pos2(x, cy - t.size_control / 2.0),
                            Vec2::splat(t.size_control),
                        );
                        x = r.right();
                        let Some(b) = action_button(shell, id) else {
                            continue;
                        };
                        quick_button(ui, &t, &b, r, id == h.tool, events);
                    }
                    // The divider and the prompt.
                    x += t.space_1;
                    let divider = t.text_on_inverse.color32().gamma_multiply(DIVIDER_OPACITY);
                    ui.painter().line_segment(
                        [pos2(x, cy - t.icon_sm / 2.0), pos2(x, cy + t.icon_sm / 2.0)],
                        egui::Stroke {
                            width: t.border_width,
                            color: divider,
                        },
                    );
                    x += t.border_width + t.space_1 + t.space_icon;
                    let colour = t.text_on_inverse.color32().gamma_multiply(PROMPT_OPACITY);
                    let galley = prompt_galley(ui, &t, &h.prompt, prompt_room, elided, colour);
                    let at = pos2(x, cy - galley.size().y / 2.0);
                    let frame = Rect::from_min_size(at, galley.size());
                    let galley_cut = galley.elided;
                    ui.painter().galley(at, galley, colour);
                    if galley_cut {
                        let response = ui.interact(frame, Id::unique("hud-prompt"), Sense::hover());
                        crate::components::show_tip(
                            ui.ctx(),
                            egui::containers::Tooltip::for_enabled(&response),
                            &h.prompt,
                        );
                    }
                    // The prompt's buttons, right-aligned in the pill.
                    let mut x = rect.right() - buttons_width;
                    for (i, (b, w)) in h.buttons.iter().zip(&button_widths).enumerate() {
                        let r =
                            Rect::from_min_size(pos2(x, cy - t.size_control / 2.0), vec2(*w, t.size_control));
                        x = r.right() + t.space_1;
                        prompt_button(ui, &t, shell, b, r, i, events);
                    }
                },
            );
        });
    rect
}

/// A button of the HUD's prompt at `r`: its words in `type.small` SemiBold on a light pill over the dark surface,
/// the hover and the press as the HUD's other buttons show them.
fn prompt_button(
    ui: &Ui,
    t: &Tokens,
    shell: &ShellModel,
    b: &ew_viewmodel::command_bar::HudButton,
    r: Rect,
    i: usize,
    events: &mut Vec<Event>,
) {
    let enabled = b.enabled && action_button(shell, b.action).is_none_or(|a| a.enabled);
    let response = button_response(
        ui,
        Id::unique(("hud-prompt-button", i)),
        r,
        Spec {
            name: &b.label,
            shortcut: "",
            enabled,
            checked: None,
            sense: Sense::CLICK,
        },
    );
    ui.painter().rect_filled(
        r,
        theme::radius(t.radius_pill),
        t.text_on_inverse.color32().gamma_multiply(INVERSE_HOVER),
    );
    inverse_overlay(ui, t, &response, enabled, t.text_on_inverse);
    let colour = if enabled {
        t.text_on_inverse.color32()
    } else {
        t.text_on_inverse.color32().gamma_multiply(PROMPT_OPACITY)
    };
    let galley = ui
        .painter()
        .layout_no_wrap(b.label.clone(), theme::font(&small_strong(t)), colour);
    let at = pos2(
        r.center().x - galley.size().x / 2.0,
        r.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, colour);
    if response.clicked() && enabled {
        events.push(Event::Action(b.action, b.params.clone()));
    }
}

/// The widest the HUD may be in its strip `pane`: `space.4` from each end.
pub(crate) fn max_width(t: &Tokens, pane: Rect) -> f32 {
    (pane.width() - 2.0 * t.space_4).max(0.0)
}

/// The most lines the HUD's prompt takes: two `type.small` lines stand within the pill's height.
const PROMPT_LINES: usize = 2;

/// The rows of `prompt` in `type.small` wrapped at `room` points, with no bound on their number.
fn prompt_rows(ctx: &egui::Context, t: &Tokens, prompt: &str, room: f32) -> usize {
    let mut job =
        egui::text::LayoutJob::simple_singleline(prompt.to_owned(), theme::font(&t.type_small), theme::NONE);
    job.wrap.max_width = room.max(0.0);
    ctx.fonts_mut(|f| f.layout_job(job)).rows.len()
}

/// The narrowest room, at most `room`, at which `prompt` still takes no more rows than at `room`: the rows
/// balance instead of leaving a last row of one word. A prompt longer than [`PROMPT_LINES`] rows at `room` keeps
/// `room` (it elides there). A bisection of a bounded number of steps.
pub(crate) fn balanced_room(ctx: &egui::Context, t: &Tokens, prompt: &str, room: f32) -> f32 {
    let rows = prompt_rows(ctx, t, prompt, room);
    if rows > PROMPT_LINES || rows < 2 {
        return room;
    }
    // The rows cannot fit below half the room each.
    let (mut lo, mut hi) = (room / rows as f32, room);
    for _ in 0..16 {
        if hi - lo < 0.5 {
            break;
        }
        let mid = (lo + hi) / 2.0;
        if prompt_rows(ctx, t, prompt, mid) <= rows {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi.ceil().min(room)
}

/// The HUD's prompt: on one line when it fits, else wrapped at `room` points onto at most [`PROMPT_LINES`] lines,
/// the last ending in "…" when it is still longer.
fn prompt_galley(
    ui: &Ui,
    t: &Tokens,
    prompt: &str,
    room: f32,
    wrap: bool,
    colour: egui::Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple_singleline(prompt.to_owned(), theme::font(&t.type_small), colour);
    if !wrap {
        return ui.fonts_mut(|f| f.layout_job(job));
    }
    job.wrap.max_width = room.max(0.0);
    job.wrap.max_rows = PROMPT_LINES;
    job.wrap.overflow_character = Some('…');
    ui.fonts_mut(|f| f.layout_job(job))
}

/// The opacity of the hover overlay on the HUD's dark surface, and of the press and of an active quick tool.
const INVERSE_HOVER: f32 = 0.14;
const INVERSE_PRESSED: f32 = 0.26;

/// The hover and press overlay of a HUD button on its dark (or accent) surface: `ink`, the text colour there, at
/// [`INVERSE_HOVER`] or [`INVERSE_PRESSED`] (the command bar's overlay is a dark tint and does not show there).
fn inverse_overlay(ui: &Ui, t: &Tokens, response: &egui::Response, enabled: bool, ink: theme::Rgba) {
    if !enabled {
        return;
    }
    let opacity = if response.is_pointer_button_down_on() {
        INVERSE_PRESSED
    } else if response.hovered() {
        INVERSE_HOVER
    } else {
        return;
    };
    ui.painter().rect_filled(
        response.rect,
        theme::radius(t.radius_pill),
        ink.color32().gamma_multiply(opacity),
    );
}

/// A quick tool of the HUD: a 28-px icon pill named by its label; `on` while it is the active tool.
fn quick_button(ui: &Ui, t: &Tokens, b: &CommandButton, r: Rect, on: bool, events: &mut Vec<Event>) {
    let response = button_response(
        ui,
        Id::unique(("hud-quick", b.id)),
        r,
        Spec {
            name: &b.label,
            shortcut: &b.shortcut,
            enabled: b.enabled,
            checked: Some(on),
            sense: Sense::CLICK,
        },
    );
    if on {
        ui.painter().rect_filled(
            r,
            theme::radius(t.radius_pill),
            t.text_on_inverse.color32().gamma_multiply(INVERSE_PRESSED),
        );
    }
    inverse_overlay(ui, t, &response, b.enabled, t.text_on_inverse);
    let colour = if b.enabled {
        t.text_on_inverse.color32()
    } else {
        t.text_on_inverse.color32().gamma_multiply(PROMPT_OPACITY)
    };
    let icon = Rect::from_center_size(r.center(), Vec2::splat(t.icon_sm));
    paint_icon(ui, b.icon, icon, colour, t.icon_stroke);
    if response.clicked() && b.enabled {
        events.push(Event::Action(b.id, Value::Null));
    }
}

/// The zoom control's rectangle in `pane`: `space.4` from the right, `space.5` from the bottom (doc 16a §5.5).
pub(crate) fn zoom_rect(t: &Tokens, pane: Rect) -> Rect {
    let size = vec2(t.size_control, ZOOM.len() as f32 * t.size_control);
    Rect::from_min_size(
        Pos2::new(
            pane.right() - t.space_4 - size.x,
            pane.bottom() - t.space_5 - size.y,
        ),
        size,
    )
}

/// Paints the zoom control over the page view `pane`: Zoom in, Zoom out and Fit page.
pub(crate) fn show_zoom(ctx: &egui::Context, shell: &ShellModel, pane: Rect, events: &mut Vec<Event>) {
    let t = theme::current(ctx);
    let rect = zoom_rect(&t, pane);
    egui::Area::new(Id::unique("zoom-control"))
        .fixed_pos(rect.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            ui.set_min_size(rect.size());
            // The shadow stays on the page view: it must not spill onto the bottom dock's tab bar below it.
            ui.set_clip_rect(pane);
            ui.painter()
                .add(theme::shadow(&t.elevation_1).as_shape(rect, theme::radius(t.radius_md)));
            ui.painter()
                .rect_filled(rect, theme::radius(t.radius_md), t.surface_raised.color32());
            for (i, id) in ZOOM.iter().enumerate() {
                let Some(b) = action_button(shell, id) else {
                    continue;
                };
                let r = Rect::from_min_size(
                    pos2(rect.left(), rect.top() + i as f32 * t.size_control),
                    Vec2::splat(t.size_control),
                );
                let response = button_response(
                    ui,
                    Id::unique(("zoom-control", b.id)),
                    r,
                    Spec {
                        name: &b.label,
                        shortcut: &b.shortcut,
                        enabled: b.enabled,
                        checked: None,
                        sense: Sense::CLICK,
                    },
                );
                state_overlay(ui, &t, &response, b.enabled, t.radius_md);
                let colour = if b.enabled {
                    t.text_secondary
                } else {
                    t.text_disabled
                };
                let icon = Rect::from_center_size(r.center(), Vec2::splat(t.icon_sm));
                paint_icon(ui, b.icon, icon, colour.color32(), t.icon_stroke);
                if response.clicked() && b.enabled {
                    events.push(Event::Action(b.id, Value::Null));
                }
            }
        });
}

/// The area of the notice of a missing supply.
pub(crate) const SUPPLY_NOTICE: &str = "supply-notice";

/// The notice of a missing supply ([`ShellModel::supply_notice`], doc 08 §14.5 rule 2): one line over the canvas, above
/// the HUD `hud`, with Supply… and a cross. It never takes the focus. Its rectangle, while it stands.
pub(crate) fn show_supply_notice(
    ctx: &egui::Context,
    shell: &ShellModel,
    pane: Rect,
    hud: Rect,
    events: &mut Vec<Event>,
) -> Option<Rect> {
    let words = shell.supply_notice()?;
    let t = theme::current(ctx);
    let area = egui::Area::new(Id::unique(SUPPLY_NOTICE))
        .order(egui::Order::Middle)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(pane.center().x, hud.top() - t.space_3))
        .constrain_to(pane)
        .show(ctx, |ui| {
            // Clear of the zoom control at the right, which reaches this high.
            let side = pane.right() - zoom_rect(&t, pane).left() + t.space_4;
            ui.set_max_width(pane.width() - 2.0 * side);
            crate::components::card_frame(&t)
                .fill(t.surface_raised.color32())
                .shadow(theme::shadow(&t.elevation_1))
                .inner_margin(egui::Margin::symmetric(
                    theme::margin_px(t.space_4),
                    theme::margin_px(t.space_2),
                ))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = t.space_3;
                        let (icon, _) = ui.allocate_exact_size(Vec2::splat(t.icon_sm), Sense::hover());
                        paint_icon(
                            ui,
                            "alert-triangle",
                            icon,
                            t.warning_icon.color32(),
                            t.icon_stroke,
                        );
                        // The words wrap in what the buttons leave.
                        let buttons = 5.0 * t.size_control;
                        ui.scope(|ui| {
                            ui.set_max_width((ui.available_width() - buttons).max(t.size_dialog_label));
                            ui.label(&words);
                        });
                        if let Some(b) = action_button(shell, "supply.unfed") {
                            let kind = crate::components::Kind::Primary;
                            if crate::components::button(ui, kind, &b.label, None, 0.0).clicked() {
                                events.push(Event::Action(b.id, Value::Null));
                            }
                        }
                        let hide = strings::text(key!("supply-notice-hide"));
                        if crate::components::icon_button(ui, IconId::x, hide).clicked() {
                            events.push(Event::Action("supply.hide_notice", Value::Null));
                        }
                    });
                });
        });
    Some(area.response.rect)
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2};

    use super::{balanced_room, hud_rect, max_width, strip_height};
    use crate::theme::{self, Density, Tokens};

    /// The rows of `prompt` in `type.small` wrapped at `room`, as text.
    fn rows(ctx: &egui::Context, t: &Tokens, prompt: &str, room: f32) -> Vec<String> {
        let mut job = egui::text::LayoutJob::simple_singleline(
            prompt.to_owned(),
            theme::font(&t.type_small),
            theme::NONE,
        );
        job.wrap.max_width = room;
        let galley = ctx.fonts_mut(|f| f.layout_job(job));
        galley
            .rows
            .iter()
            .map(|r| {
                r.glyphs
                    .iter()
                    .map(|g| g.chr)
                    .collect::<String>()
                    .trim()
                    .to_owned()
            })
            .collect()
    }

    /// At the room where egui's greedy wrap leaves one word on the second row, the HUD's prompt takes
    /// a narrower room that keeps two rows, neither a single word; a prompt on one row keeps its room.
    #[test]
    fn a_wrapped_prompt_balances_its_two_rows() {
        let t = theme::tokens(theme::Theme::Light, Density::Comfortable);
        let ctx = egui::Context::default();
        let prompt = "Not placed: 0V already has a source on page 102. Press D for a target, or mark one source as the star.";
        let mut seen = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let ctx = ui.ctx();
            let width = |s: &str| {
                ctx.fonts_mut(|f| {
                    f.layout_no_wrap(s.to_owned(), theme::font(&t.type_small), theme::NONE)
                        .size()
                        .x
                })
            };
            // The widest room at which egui's greedy wrap takes two rows: the second is the last word alone.
            let mut room = width(prompt).ceil();
            while rows(ctx, &t, prompt, room).len() < 2 {
                room -= 1.0;
            }
            let greedy = rows(ctx, &t, prompt, room);
            let balanced = balanced_room(ctx, &t, prompt, room);
            let wide = width(prompt) + 10.0;
            seen = Some((
                greedy,
                room,
                balanced,
                rows(ctx, &t, prompt, balanced),
                balanced_room(ctx, &t, prompt, wide) == wide,
            ));
        });
        // The font atlas the pass built is never uploaded here.
        out.textures_delta.clear();
        let (greedy, room, balanced, after, one_row_kept) = seen.expect("a pass ran");
        assert_eq!(greedy.len(), 2, "{greedy:?}");
        assert_eq!(greedy[1], "star.", "egui's greedy wrap: {greedy:?}");
        assert!(balanced < room, "{balanced} < {room}");
        assert_eq!(after.len(), 2, "{after:?}");
        assert!(
            after.iter().all(|r| r.split_whitespace().count() > 1),
            "no row is a single word: {after:?}"
        );
        assert!(one_row_kept);
    }

    /// The HUD stands inside its strip, centred, at any width; its room grows with the strip.
    #[test]
    fn the_hud_stands_in_its_strip() {
        let t = theme::tokens(theme::Theme::Light, Density::Comfortable);
        for width in [600.0, 1000.0, 1600.0] {
            let strip = Rect::from_min_max(pos2(100.0, 700.0), pos2(100.0 + width, 700.0 + strip_height(&t)));
            let hud = hud_rect(&t, strip, max_width(&t, strip));
            assert!(strip.contains_rect(hud), "{width}: {hud:?} in {strip:?}");
            assert!((hud.center().x - strip.center().x).abs() < 0.01);
        }
    }
}
