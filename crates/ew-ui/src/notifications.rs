// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The toasts and the notifications log of the window (FR-UI-042, NFR-A11Y-04), restyled
//! to doc 16a §6.10.
//!
//! **Toasts.** At most three, stacked at the canvas's top right, `space.4` from its edges (under the canvas tabs), the
//! newest at the top: 300 px wide (`size.toast`; [`TOAST_SHARE`] of a wider window), `color.surface.raised`, `elevation.2`, `radius.lg`, `space.4` padding; three
//! columns with `space.3` gaps: the 20-px semantic icon ([`tone_icon`]: a result's worst severity with the icons of
//! doc 16a §6.24, else a check in `color.success` for a toast with an action, the info icon otherwise), the title in
//! `type.body.strong` with a result's line under it in `type.small` and `color.text.secondary` (the check's
//! "4 errors, 25 warnings, 12 infos" on one line; a refusal's reason wrapped up to [`LINE_ROWS`] rows), and the action as a text link in `type.small` SemiBold
//! `color.accent` (Undo, Open; disabled once it is no longer valid), and a 24-px Dismiss icon button. Each is a polite
//! live region. Without a canvas (the start page) they stand at the window's top right under the command bar. Each
//! goes 8 seconds after the frame that first showed it, on the window's clock ([`ToastHost`] keeps the times); the
//! log keeps it.
//!
//! **The log.** A popover above the status bar's notifications field, newest first, with each one's action while it is
//! valid; Escape, Close or a click beside it closes it (`notifications.show`, `ui.dismiss`). It never takes the focus
//! by itself. Its empty state says so.

use std::time::Duration;

use egui::{Align, Align2, Context, Layout, Rect, RichText, Ui, Vec2};
use ew_viewmodel::key;
use ew_viewmodel::notifications::{NoteTone, Notification};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::strings;
use serde_json::json;

use crate::app::Event;
use crate::components::{self, Tip as _};
use crate::icons::{self, IconId};
use crate::theme::shares::TOAST_SHARE;
use crate::theme::{self, Tokens};

/// The actions of `n` as text links in `type.small` SemiBold `color.accent`, each disabled while it is not valid (an
/// external change offers Undo and Show changes).
fn action_link(ui: &mut Ui, t: &Tokens, shell: &ShellModel, n: &Notification, events: &mut Vec<Event>) {
    let actions = n.actions();
    if actions.len() < 2 {
        for action in actions {
            one_link(ui, t, shell, n, action, events);
        }
        return;
    }
    // Doc 16a §6.10: two actions share one row while they fit, else the second wraps under the first.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = t.space_4;
        // Stacked, the links keep the text's row spacing, not a control's height.
        ui.spacing_mut().item_spacing.y = t.space_1;
        ui.spacing_mut().interact_size.y = 0.0;
        for action in actions {
            one_link(ui, t, shell, n, action, events);
        }
    });
}

/// One action link of `n`.
fn one_link(
    ui: &mut Ui,
    t: &Tokens,
    shell: &ShellModel,
    n: &Notification,
    action: &str,
    events: &mut Vec<Event>,
) {
    let why = shell.note_action_reason(n, action).err();
    let valid = why.is_none();
    let colour = if valid { t.accent } else { t.text_disabled };
    let font = theme::font(&theme::TypeToken {
        semibold: true,
        ..t.type_small
    });
    let link = egui::Button::new(RichText::new(n.label(action)).font(font).color(colour.color32()))
        .frame(false)
        .min_size(Vec2::ZERO);
    let response = ui.add_enabled(valid, link);
    let response = match why {
        Some(why) => response.disabled_tip(strings::text(why)),
        None => response,
    };
    if response.clicked() {
        events.push(Event::Action(
            "notifications.run",
            json!({ "entry": n.serial, "action": action }),
        ));
    }
}

/// The title and the line of the toast of `n` as it draws them ([`Notification::lines`]), the title as it stands alone
/// ([`Notification::alone`]).
fn toast_lines(n: &Notification) -> (std::borrow::Cow<'_, str>, Option<std::borrow::Cow<'_, str>>) {
    let (title, line) = n.lines();
    (n.alone(title), line)
}

/// The text of `n` as a polite live region in `font`.
fn live_text(ui: &mut Ui, n: &Notification, font: egui::FontId, colour: egui::Color32) {
    let response = ui.add(egui::Label::new(RichText::new(n.line()).font(font).color(colour)).wrap());
    let live = n.text.clone();
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
        node.set_value(live);
    });
}

/// The icon of a toast's tone and its colour (doc 16a §6.10, the severity icons of §6.24): error `circle-x` in
/// `color.error`, warning `alert-triangle` in the warning icon colour, info `info-circle` in `color.info`, success a
/// check in `color.success`.
pub(crate) fn tone_icon(t: &Tokens, tone: NoteTone) -> (IconId, theme::Rgba) {
    match tone {
        NoteTone::Error => (IconId::circle_x, t.error),
        NoteTone::Warning => (IconId::alert_triangle, t.warning_icon),
        NoteTone::Info => (IconId::info_circle, t.info),
        NoteTone::Success => (IconId::circle_check, t.success),
    }
}

/// The rows a toast's line wraps to before it is cut (a refusal's reason is never cut at one line; what does
/// not fit in four rows is in the HUD, the log and the tooltip).
pub(crate) const LINE_ROWS: usize = 4;

/// The rows a toast's title wraps to before it is cut (a disabled command's reason is never cut at one line;
/// the whole text is in the toast's tooltip).
pub(crate) const TITLE_ROWS: usize = 2;

/// A toast's width in a window `window` wide: `size.toast`, growing with the window ([`TOAST_SHARE`]).
pub(crate) fn toast_width(t: &Tokens, window: f32) -> f32 {
    crate::dialog::grown(t.size_toast, TOAST_SHARE, window)
}

/// The width of a toast's text column in a toast `width` wide: the card less its padding, the icon, the Dismiss
/// button and the two gaps.
pub(crate) fn text_width(t: &Tokens, width: f32) -> f32 {
    width - 2.0 * t.space_4 - t.icon_md - t.size_control_inline - 2.0 * t.space_3
}

/// The non-breaking hyphen (U+2011) a toast shows for each hyphen.
const NB_HYPHEN: char = '\u{2011}';

/// The layout of a toast's title or line: wrapped at word boundaries in the text column, up to `rows` rows
/// ([`TITLE_ROWS`], [`LINE_ROWS`]), then cut with an ellipsis. Never at a hyphen, so a tag
/// ("-X1031", "103-E9") is never broken: each hyphen is shown as U+2011, the non-breaking hyphen, which the UI's faces
/// carry ([`crate::fonts::carries`]); the labels are not selectable, and their accessible names keep "-".
fn line_job(line: &str, font: egui::FontId, colour: egui::Color32, rows: usize) -> egui::text::LayoutJob {
    static CARRIED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let shown = if *CARRIED.get_or_init(|| crate::fonts::carries(NB_HYPHEN)) {
        line.replace('-', &NB_HYPHEN.to_string())
    } else {
        line.to_owned()
    };
    let mut job = egui::text::LayoutJob::single_section(shown, egui::TextFormat::simple(font, colour));
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = false;
    job
}

/// Whether `text`, laid out as [`line_job`] in `width`, is cut.
fn is_cut(ui: &Ui, text: &str, font: egui::FontId, rows: usize, width: f32) -> bool {
    let mut job = line_job(text, font, theme::NONE, rows);
    job.wrap.max_width = width;
    ui.ctx().fonts_mut(|f| f.layout_job(job)).elided
}

/// The width of the vertical semantic tone bar inside a toast's left padding.
const TOAST_BAR_WIDTH: f32 = 3.0;

/// The frame of a notification toast (doc 16a §6.10): `color.toast.surface`, a 1-px `color.toast.border` line in
/// every theme, `radius.lg`, `elevation.toast`, and `space.4` padding.
pub(crate) fn toast_frame(t: &Tokens) -> egui::Frame {
    egui::Frame::new()
        .fill(t.toast_surface.color32())
        .stroke(theme::stroke(t.border_width, t.toast_border))
        .corner_radius(theme::radius(t.radius_lg))
        .shadow(theme::shadow(&t.elevation_toast))
        .inner_margin(egui::Margin::same(theme::margin_px(
            (t.space_4 - t.border_width).max(0.0),
        )))
}

/// One toast (doc 16a §6.10); returns whether the pointer is over it and whether it holds the keyboard focus (either
/// pauses it).
fn toast(
    ui: &mut Ui,
    t: &Tokens,
    shell: &ShellModel,
    n: &Notification,
    events: &mut Vec<Event>,
) -> (bool, bool) {
    let width = toast_width(t, ui.ctx().content_rect().width());
    let frame = toast_frame(t).show(ui, |ui| {
        let inner = width - 2.0 * t.space_4;
        ui.set_width(inner);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = t.space_3;
            let (icon, colour) = tone_icon(t, n.tone());
            let (r, _) = ui.allocate_exact_size(Vec2::splat(t.icon_md), egui::Sense::hover());
            icons::paint(ui.painter(), icon, r, colour.color32(), t.icon_stroke);
            let text_w = text_width(t, width);
            ui.vertical(|ui| {
                ui.set_width(text_w);
                ui.spacing_mut().item_spacing.y = t.space_icon;
                match toast_lines(n) {
                    (title, Some(line)) => {
                        // The title carries the whole text as the live region. It wraps at word boundaries up to two
                        // rows (a disabled command's reason is never cut at one line), the line up to three
                        // each then cut with an ellipsis; the whole text is the toast's tooltip, so
                        // the labels show no tooltip of their own. A check's counts stay on one line (the
                        // waived and pending counts qualify the title, so the severities fit).
                        let response = ui.add(
                            egui::Label::new(line_job(
                                &title,
                                theme::font(&t.type_body_strong),
                                t.text_primary.color32(),
                                TITLE_ROWS,
                            ))
                            .wrap()
                            .selectable(false)
                            .show_tooltip_when_elided(false),
                        );
                        let (live, name) = (n.text.clone(), title.to_string());
                        ui.ctx().accesskit_node_builder(response.id, |node| {
                            node.set_live(egui::accesskit::Live::Polite);
                            node.set_value(live);
                            node.set_label(name);
                        });
                        let response = ui.add(
                            egui::Label::new(line_job(
                                &line,
                                theme::font(&t.type_small),
                                t.text_secondary.color32(),
                                LINE_ROWS,
                            ))
                            .wrap()
                            .selectable(false)
                            .show_tooltip_when_elided(false),
                        );
                        let name = line.to_string();
                        ui.ctx()
                            .accesskit_node_builder(response.id, |node| node.set_label(name));
                    }
                    (title, None) => {
                        // Doc 16a §6.10: a long text wraps up to four rows, then is cut with an
                        // ellipsis; the whole text is the toast's tooltip.
                        let response = ui.add(
                            egui::Label::new(line_job(
                                &title,
                                theme::font(&t.type_body_strong),
                                t.text_primary.color32(),
                                LINE_ROWS,
                            ))
                            .wrap()
                            .selectable(false)
                            .show_tooltip_when_elided(false),
                        );
                        let (live, name) = (n.line().into_owned(), n.line().into_owned());
                        ui.ctx().accesskit_node_builder(response.id, |node| {
                            node.set_live(egui::accesskit::Live::Polite);
                            node.set_value(live);
                            node.set_label(name);
                        });
                    }
                }
                action_link(ui, t, shell, n, events);
            });
            if components::icon_button(ui, IconId::x, strings::text(key!("toast-dismiss"))).clicked() {
                events.push(Event::DismissToast(n.serial));
            }
        });
    });
    let r = frame.response.rect;
    let bar = Rect::from_min_max(
        egui::pos2(r.left() + t.space_2, r.top() + t.space_3),
        egui::pos2(r.left() + t.space_2 + TOAST_BAR_WIDTH, r.bottom() - t.space_3),
    );
    ui.painter().rect_filled(
        bar,
        theme::radius(t.radius_mark),
        tone_icon(t, n.tone()).1.color32(),
    );
    // A `Group` node over the card, named "Notification" (its text is the live region inside).
    // Hovering it shows the whole text in doc 16a §6.18's tooltip only when the title or the line is cut, or the toast
    // shows a brief of it, unless a control inside shows its own tooltip.
    let text_w = text_width(t, width);
    let cut = n.shown() != n.text
        || match toast_lines(n) {
            (title, Some(line)) => {
                is_cut(ui, &title, theme::font(&t.type_body_strong), TITLE_ROWS, text_w)
                    || is_cut(ui, &line, theme::font(&t.type_small), LINE_ROWS, text_w)
            }
            (shown, None) => is_cut(ui, &shown, theme::font(&t.type_body_strong), LINE_ROWS, text_w),
        };
    let mut node = ui.interact(
        frame.response.rect,
        ui.scope_id().with(("toast", n.serial)),
        egui::Sense::hover(),
    );
    if cut {
        node = node.tip(n.text.clone());
    }
    node.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Group, true, strings::text(key!("toast-name")))
    });
    // A control of the toast (its action, Dismiss) that holds the keyboard focus.
    let focused = ui.memory(|m| m.focused()).is_some_and(|id| {
        ui.ctx()
            .read_response(id)
            .is_some_and(|r| r.layer_id == ui.layer_id() && frame.response.rect.contains_rect(r.rect))
    });
    (ui.rect_contains_pointer(frame.response.rect), focused)
}

/// Where the toasts stand: the canvas's top right under its tabs, else the window's under the command bar.
pub(crate) fn toast_anchor(t: &Tokens, ctx: &Context, canvas: Option<Rect>, bar_bottom: f32) -> egui::Pos2 {
    match canvas {
        Some(pane) => egui::pos2(
            pane.right() - t.space_4,
            pane.top() + t.size_dock_tab_bar + t.space_4,
        ),
        None => egui::pos2(ctx.content_rect().right() - t.space_4, bar_bottom + t.space_4),
    }
}

/// Whether the toasts stand at the canvas's bottom right rather than its top right (doc 16a §6.10),
/// from whether they did in the last frame (`low`): while a tool other than Select is active (`working`), a
/// press in the canvas's top-right quarter, where the toasts would stand over the next placing, sends them low; they
/// stay low until Select is back or a press elsewhere on the canvas. A pointer that only moves changes nothing, nor
/// does a press on the stack (`stack`, last frame's: the toast's own action) or outside the canvas, so a toast the user
/// reaches for never moves away.
pub(crate) fn toasts_low(
    low: bool,
    working: bool,
    canvas: Option<Rect>,
    press: Option<egui::Pos2>,
    stack: Option<Rect>,
) -> bool {
    let Some(pane) = canvas.filter(|_| working) else {
        return false;
    };
    let Some(p) = press.filter(|p| pane.contains(*p) && !stack.is_some_and(|s| s.contains(*p))) else {
        return low;
    };
    p.x >= pane.center().x && p.y < pane.center().y
}

/// The id of the toasts' area (tests: its layer).
pub const TOASTS_AREA: &str = "ew-toasts";

/// A toast's opacity `age` seconds (frame clock) after the frame that first painted it, for a toast that lives `life`
/// seconds and fades over `fade` seconds (`motion.base`): it fades in over the first `fade` seconds and out over the
/// last, linearly, and stands at 1 between (doc 16a §4.12, §6.10). No fade (`motion.none`): 1.
pub(crate) fn toast_opacity(age: f64, life: f64, fade: f64) -> f32 {
    if fade <= 0.0 {
        return 1.0;
    }
    ((age / fade).min((life - age) / fade)).clamp(0.0, 1.0) as f32
}

/// The visible toasts of `shell`, the newest at the top, anchored at `anchor` (the stack's corner `pivot` there: its
/// top right, or its bottom right while the toasts stand low), each painted at its opacity in `opacity` (1
/// when absent); `under_modal` puts them in the middle order, below a modal dialog's backdrop (doc 16a §6.12), so the
/// dialog is the only focus. Returns the serials of the toasts under the pointer, those of the toasts that hold the
/// keyboard focus, and the stack's rectangle.
pub(crate) fn show_toasts(
    ctx: &Context,
    shell: &ShellModel,
    (anchor, pivot): (egui::Pos2, Align2),
    under_modal: bool,
    opacity: &std::collections::BTreeMap<u64, f32>,
    events: &mut Vec<Event>,
) -> (Vec<u64>, Vec<u64>, Option<Rect>) {
    let visible = shell.notifications().visible();
    let (mut hovered, mut focused) = (Vec::new(), Vec::new());
    if visible.is_empty() {
        return (hovered, focused, None);
    }
    let t = theme::current(ctx);
    let order = if under_modal {
        egui::Order::Middle
    } else {
        egui::Order::Foreground
    };
    let shown = egui::Area::new(egui::Id::unique(TOASTS_AREA))
        .pivot(pivot)
        .fixed_pos(anchor)
        .order(order)
        .interactable(true)
        // The fade is the toasts' own, on the frame clock, not the area's.
        .fade_in(false)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = t.space_3;
            for n in visible.into_iter().rev() {
                let alpha = opacity.get(&n.serial).copied().unwrap_or(1.0);
                let (over, focus) = ui
                    .scope(|ui| {
                        ui.multiply_opacity(alpha);
                        toast(ui, &t, shell, n, events)
                    })
                    .inner;
                if over {
                    hovered.push(n.serial);
                }
                if focus {
                    focused.push(n.serial);
                }
            }
        });
    (hovered, focused, Some(shown.response.rect))
}

/// How long a toast stays on screen, measured by the window's frame clock.
const TOAST_SECONDS: f64 = 8.0;

/// A toast's `age` as its fade and its timeout read it: on a session record's replay its clock stops once it has
/// faded in, so it stays until its line closes it (doc 16 §3.11).
fn toast_age(ctx: &Context, age: f64, fade: f64) -> f64 {
    if crate::clock::Clock::of(ctx).by_lines() {
        age.min(fade)
    } else {
        age
    }
}

/// Where the toasts stand in a frame: the page pane and the station's pane on show, the command bar's bottom edge,
/// the banner's rectangle, the symbol editor's toast corner, and whether Parts shows its list and sheet.
pub(crate) struct ToastPlace {
    pub(crate) page_pane: Option<Rect>,
    pub(crate) station_pane: Option<Rect>,
    pub(crate) bar_bottom: f32,
    pub(crate) banner: Option<Rect>,
    pub(crate) corner: Option<egui::Pos2>,
    pub(crate) parts: bool,
}

/// The window's toasts over the frames (doc 16a §6.10): when each was first painted, its fade, whether a hover holds
/// it, and where the stack stands.
#[derive(Default)]
pub(crate) struct ToastHost {
    /// The visible toasts by serial and the frame time (egui's `input.time`, seconds) of the frame that first painted
    /// each: a toast goes after 8 seconds measured by the window, never by the model. The frame clock is
    /// the wall clock in the window and the harness's steps in a test, so no test depends on how fast a loaded machine
    /// runs.
    since: std::collections::BTreeMap<u64, f64>,
    /// The opacity each visible toast was painted with in the last frame (its fade in and out on the frame
    /// clock), and the frame time of that frame (a hovered toast's clock stands still between two frames).
    opacity: std::collections::BTreeMap<u64, f32>,
    clock: Option<f64>,
    /// The toasts the pointer was on in the last frame (their clocks stand still).
    hovered: Vec<u64>,
    /// The toasts stand at the canvas's bottom right, clear of where a tool works ([`toasts_low`]), and the stack's
    /// rectangle in the last frame.
    low: bool,
    stack: Option<Rect>,
}

impl ToastHost {
    /// The opacity each visible toast was painted with in the last frame, by serial (tests).
    pub(crate) fn opacities(&self) -> Vec<(u64, f32)> {
        self.opacity.iter().map(|(s, a)| (*s, *a)).collect()
    }

    /// Paints the visible toasts of `shell` at `place`, each at its opacity on the frame clock.
    pub(crate) fn show(
        &mut self,
        ctx: &Context,
        shell: &ShellModel,
        tokens: &Tokens,
        place: &ToastPlace,
        events: &mut Vec<Event>,
    ) {
        let mut anchor = toast_anchor(tokens, ctx, place.page_pane, place.bar_bottom);
        // The banner is a band of its own under the command bar; where no pane stands under it the toasts start below it.
        if let Some(banner) = place.banner {
            anchor.y = anchor.y.max(banner.bottom() + tokens.space_4);
        }
        // In the symbol editor, the toasts stand on its canvas, under the header row with Close editor.
        if let Some(corner) = place.corner {
            anchor.y = anchor.y.max(corner.y + tokens.space_4);
            anchor.x = anchor.x.min(corner.x - tokens.space_4);
        }
        // Doc 16a §6.10: while a tool works where the toasts stand, they move to the canvas's bottom right.
        self.low = toasts_low(
            self.low,
            shell.tool().name() != "select",
            place.page_pane,
            // The tool's press decides, never a move of the pointer, nor a press on something drawn over the sheet
            // (the tool options card, the HUD), which the sheet does not get.
            ctx.input(|i| {
                i.pointer
                    .any_pressed()
                    .then(|| i.pointer.interact_pos())
                    .flatten()
            })
            .filter(|p| {
                ctx.layer_id_at(*p)
                    .is_none_or(|l| l.order == egui::Order::Background)
            }),
            self.stack,
        );
        // A list has its columns' heads and its first rows there: over a list's page they stand low too.
        let list = shell
            .page_on_show()
            .and_then(|p| shell.row_index(p))
            .is_some_and(|i| shell.page_rows()[i].generated);
        let pivot = match (place.page_pane, place.station_pane) {
            (Some(pane), _) if self.low || list => {
                // Above the zoom control (doc 16a §5.5).
                let zoom = crate::hud::zoom_rect(tokens, pane);
                anchor = egui::pos2(anchor.x, zoom.top() - tokens.space_4);
                egui::Align2::RIGHT_BOTTOM
            }
            // In a station's view the top right holds the catalogue and its filter: the toasts stand at the bottom
            // right of the rack's lists, where the view is empty longest.
            (None, Some(pane)) => {
                let lists = crate::station_view::lists_rect(pane);
                anchor = egui::pos2(lists.right() - tokens.space_4, lists.bottom() - tokens.space_4);
                egui::Align2::RIGHT_BOTTOM
            }
            // In Parts the top right holds the card of a Save with its Apply and the sheet's heading: the toasts stand
            // at the window's bottom right, above the status bar, where the pictures column ends.
            (None, None) if place.parts => {
                let window = ctx.content_rect();
                anchor = egui::pos2(
                    window.right() - tokens.space_4,
                    window.bottom() - tokens.size_status - tokens.space_4,
                );
                egui::Align2::RIGHT_BOTTOM
            }
            _ => egui::Align2::RIGHT_TOP,
        };
        let dialog_open = shell.dialog().is_some();
        // Doc 16a §6.12: under a modal the toasts go below its backdrop, which dims them with the rest. SM25b m4:
        // below the Insert symbol picker too, which stands in the foreground and keeps its field clear.
        let under_modal =
            dialog_open || shell.picker().is_some() || ctx.memory(|m| m.top_modal_layer().is_some());
        // Doc 16a §4.12, §6.10: each toast fades in and out over `motion.base` on the frame clock.
        let frame_time = ctx.input(|i| i.time);
        let fade = f64::from(tokens.motion_base) / 1000.0;
        // Hovering a toast pauses it (doc 16a §6.10): the clock of a toast the pointer was on in the last frame stands
        // still for the time since that frame.
        let step = self.clock.map_or(0.0, |last| (frame_time - last).max(0.0));
        self.clock = Some(frame_time);
        let was_paused = std::mem::take(&mut self.hovered);
        for serial in &was_paused {
            if let Some(since) = self.since.get_mut(serial) {
                *since += step;
            }
        }
        self.opacity = shell
            .notifications()
            .visible()
            .iter()
            .map(|n| {
                let age = self.since.get(&n.serial).map_or(0.0, |s| frame_time - s);
                let age = toast_age(ctx, age, fade);
                (n.serial, toast_opacity(age, TOAST_SECONDS, fade))
            })
            .collect();
        let (hovered, focused, stack) =
            show_toasts(ctx, shell, (anchor, pivot), under_modal, &self.opacity, events);
        // Doc 16a §6.10: a hover pauses a toast only once the pointer has moved onto it (a
        // pointer-moved event in this frame) and keeps it paused while the pointer stays; a toast that appears under a
        // pointer at rest is not paused, so it fades on time. A toast that holds the keyboard focus
        // is paused too.
        let pointer_moved = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_))));
        self.stack = stack;
        self.hovered = hovered
            .into_iter()
            .filter(|serial| pointer_moved || was_paused.contains(serial))
            .chain(focused)
            .collect();
    }

    /// The toasts' timeouts, which are the window's: 8 seconds each after the frame that first showed it, a Dismiss
    /// in `events` when it is up, whatever its tone or offer (the log keeps it and its offer). Asks for the frames that
    /// paint the fades.
    pub(crate) fn expire(
        &mut self,
        ctx: &Context,
        shell: &ShellModel,
        tokens: &Tokens,
        events: &mut Vec<Event>,
    ) {
        let frame_time = ctx.input(|i| i.time);
        let fade = f64::from(tokens.motion_base) / 1000.0;
        let visible: Vec<u64> = shell.notifications().visible().iter().map(|n| n.serial).collect();
        self.since.retain(|s, _| visible.contains(s));
        for serial in visible {
            let age = frame_time - *self.since.entry(serial).or_insert(frame_time);
            let age = toast_age(ctx, age, fade);
            if age >= TOAST_SECONDS {
                events.push(Event::DismissToast(serial));
            } else if age < fade || age >= TOAST_SECONDS - fade {
                // In a fade: every frame until it ends.
                ctx.request_repaint();
            } else {
                let to_fade = Duration::from_secs_f64((TOAST_SECONDS - fade - age).max(0.0));
                ctx.request_repaint_after(to_fade.min(Duration::from_millis(500)));
            }
        }
    }
}

/// The notifications log while its popover is open.
pub(crate) fn show_log(ctx: &Context, shell: &ShellModel, events: &mut Vec<Event>) {
    let log = shell.notifications();
    if !log.popup_open() {
        return;
    }
    let t = theme::current(ctx);
    let id = egui::Id::unique("notifications-log");
    // A click beside it closes it, as Escape and Close do.
    components::overlay_backdrop(ctx, id, false, events);
    egui::Area::new(id)
        .anchor(Align2::RIGHT_BOTTOM, [-t.space_4, -(t.size_status + t.space_2)])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(t.surface_raised.color32())
                .stroke(theme::stroke(t.border_width, t.toast_border))
                .corner_radius(theme::radius(t.radius_md))
                .shadow(theme::shadow(&t.elevation_1))
                .inner_margin(egui::Margin::same(crate::theme::margin_px(t.space_2)))
                .show(ui, |ui| {
                    let width = t.size_toast + t.size_dialog_small / 4.0;
                    ui.set_width(width);
                    ui.horizontal(|ui| {
                        ui.add_space(t.space_2);
                        ui.label(crate::components::body_strong(
                            &t,
                            strings::text(key!("notifications-title")),
                        ));
                    });
                    if log.is_empty() {
                        components::empty_state(
                            ui,
                            IconId::bell,
                            strings::text(key!("notifications-empty")),
                            strings::text(key!("empty-notifications-text")),
                            None,
                        );
                    }
                    egui::ScrollArea::vertical()
                        .max_height(t.size_row * 12.0)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for n in log.entries() {
                                ui.horizontal(|ui| {
                                    ui.set_min_height(t.size_row);
                                    ui.add_space(t.space_2);
                                    ui.vertical(|ui| {
                                        ui.set_width(width - 2.0 * t.space_4);
                                        live_text(ui, n, theme::font(&t.type_body), t.text_primary.color32());
                                        action_link(ui, &t, shell, n, events);
                                    });
                                });
                            }
                        });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if components::button(
                            ui,
                            components::Kind::Subtle,
                            strings::text(key!("dialog-close")),
                            None,
                            0.0,
                        )
                        .clicked()
                        {
                            events.push(Event::Action("notifications.show", json!({ "on": false })));
                        }
                    });
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Density, Theme};

    /// A tool's press in the canvas's top-right quarter sends the toasts low; they stay low without
    /// a press, for a press on their stack or outside the canvas, and come back up for a press elsewhere on the canvas,
    /// with Select, or without a canvas.
    #[test]
    fn the_toasts_keep_clear_of_a_working_tool() {
        let pane = Some(Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(800.0, 600.0)));
        let stack = Some(Rect::from_min_max(
            egui::pos2(480.0, 400.0),
            egui::pos2(780.0, 580.0),
        ));
        let at = |x: f32, y: f32| Some(egui::pos2(x, y));
        assert!(
            toasts_low(false, true, pane, at(700.0, 100.0), None),
            "a press in the top-right quarter"
        );
        assert!(!toasts_low(false, false, pane, at(700.0, 100.0), None), "Select");
        assert!(
            !toasts_low(true, true, None, at(700.0, 100.0), stack),
            "no canvas"
        );
        assert!(toasts_low(true, true, pane, None, stack), "no press");
        assert!(
            toasts_low(true, true, pane, at(600.0, 500.0), stack),
            "a press on the stack"
        );
        assert!(
            toasts_low(true, true, pane, at(900.0, 100.0), stack),
            "a press outside the canvas"
        );
        assert!(
            !toasts_low(true, true, pane, at(450.0, 500.0), stack),
            "a press elsewhere"
        );
        assert!(
            !toasts_low(true, true, pane, at(100.0, 100.0), stack),
            "a press in the left half"
        );
        assert!(
            !toasts_low(false, true, pane, None, None),
            "no press keeps them up"
        );
    }

    /// At 1920 × 1080 the interruption point tool's longest toast stands whole, in both languages: a renamed point
    /// dropped on a pin whose partner is not drawn yet says why it was renamed, the pin it stands on and what is
    /// missing, three sentences (a persona's was cut with an ellipsis at "its …").
    #[test]
    fn the_interruption_point_toasts_stand_whole_at_1920() {
        let t = theme::tokens(Theme::Light, Density::Comfortable);
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let width = text_width(&t, toast_width(&t, 1920.0));
        let (name, pin, key) = ("24VDC-1", "-102S3:14", "Ctrl+Enter");
        let mut texts = Vec::new();
        for locale in ["en", "nl"] {
            assert!(strings::set_locale(locale));
            let taken = strings::format(key!("hud-ip-taken"), &["24VDC", name]);
            let placed = strings::format(key!("toast-ip-connected"), &[name, pin, key]);
            // On a pin, which says where it stands, the partner's sentence leaves the cell out.
            for lone in [
                key!("toast-ip-placed-source-lone-no-cell"),
                key!("toast-ip-placed-target-lone-no-cell"),
            ] {
                let missing = strings::format(lone, &[name, "", ""]);
                texts.push(format!("{taken} {placed} {missing}"));
            }
        }
        assert!(strings::set_locale("en"));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            for text in &texts {
                let font = theme::font(&t.type_body_strong);
                assert!(!is_cut(ui, text, font, LINE_ROWS, width), "cut: {text}");
            }
        });
        // The font atlas the pass built is never uploaded here.
        out.textures_delta.clear();
    }

    #[test]
    fn the_toast_icon_follows_the_tone() {
        let t = theme::tokens(Theme::Light, Density::Comfortable);
        assert_eq!(tone_icon(&t, NoteTone::Error), (IconId::circle_x, t.error));
        assert_eq!(
            tone_icon(&t, NoteTone::Warning),
            (IconId::alert_triangle, t.warning_icon)
        );
        assert_eq!(tone_icon(&t, NoteTone::Info), (IconId::info_circle, t.info));
        assert_eq!(
            tone_icon(&t, NoteTone::Success),
            (IconId::circle_check, t.success)
        );
    }

    /// A toast keeps `size.toast` in a small window, is wider at 1920 and stays inside a narrow window.
    #[test]
    fn the_toast_grows_with_the_window() {
        let t = theme::tokens(Theme::Light, Density::Comfortable);
        assert_eq!(toast_width(&t, 1280.0), t.size_toast);
        let typical = toast_width(&t, 1920.0);
        assert!(typical > t.size_toast && typical < 1920.0, "{typical} at 1920");
        assert_eq!(toast_width(&t, 200.0), 200.0);
    }

    /// A refusal's reason wraps at word boundaries up to four rows, then is cut with an ellipsis.
    #[test]
    fn the_line_wraps_up_to_four_rows() {
        let ctx = egui::Context::default();
        let reason =
            "0V already has a source on page 101. Press D for a target, or mark one source as the star.";
        let mut rows = (0, 0);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let t = theme::tokens(Theme::Light, Density::Comfortable);
            let font = theme::font(&t.type_small);
            let mut job = line_job(reason, font.clone(), theme::NO_TINT, LINE_ROWS);
            job.wrap.max_width = 120.0;
            let short = ui.painter().layout_job(job);
            let mut job = line_job(reason, font, theme::NO_TINT, LINE_ROWS);
            job.wrap.max_width = 260.0;
            let wide = ui.painter().layout_job(job);
            assert!(
                short.elided && !wide.elided,
                "cut only when four rows do not hold it"
            );
            rows = (short.rows.len(), wide.rows.len());
        });
        output.textures_delta.clear();
        assert_eq!(rows.0, LINE_ROWS);
        assert!(rows.1 > 1 && rows.1 <= LINE_ROWS, "{} rows", rows.1);
    }

    /// In a 1280-point window, a disabled click's title lays out whole on two rows in the text column, and a longer one
    /// is cut with an ellipsis after two rows. The toast as `toast` draws it is asserted in the window's tests
    /// (`tests/it/dialogs_toasts_palette.rs`).
    #[test]
    fn the_title_wraps_up_to_two_rows() {
        let reason = strings::text(key!("reason-page-type-no-symbols-panel"));
        let (title, _) = reason.split_once(": ").expect("a title and a line");
        assert_eq!(title, "A panel layout page takes no symbols or wires");
        let longer = "A panel layout page takes no symbols, no wires, no terminals, no cables and no black boxes of any \
                      kind at all";
        // The window's fonts, as the toast lays out with them (they take effect with the next pass).
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let mut shown = (0, false, 0, false, String::new());
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let t = theme::tokens(Theme::Light, Density::Comfortable);
            let font = theme::font(&t.type_body_strong);
            let column = text_width(&t, toast_width(&t, 1280.0));
            let mut job = line_job(title, font.clone(), theme::NO_TINT, TITLE_ROWS);
            job.wrap.max_width = column;
            let whole = ui.painter().layout_job(job);
            let mut job = line_job(longer, font, theme::NO_TINT, TITLE_ROWS);
            job.wrap.max_width = column;
            let cut = ui.painter().layout_job(job);
            shown = (
                whole.rows.len(),
                whole.elided,
                cut.rows.len(),
                cut.elided,
                whole.text().to_owned(),
            );
        });
        output.textures_delta.clear();
        assert_eq!(shown, (2, false, TITLE_ROWS, true, title.to_owned()));
    }

    /// Arrange and route's toast for a strip that stays as it stands, the usual thing in the way, reads whole in a
    /// 1920-point window in English and in Dutch: a result's text split as `Notification::lines` splits it, its title
    /// within the title's rows and its line, with what to look at, within the line's rows.
    #[test]
    fn the_toast_of_a_strip_that_stays_reads_whole() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let mut cut = Vec::new();
        for locale in ["en", "nl"] {
            assert!(strings::set_locale(locale), "{locale}");
            let held = strings::format(key!("arrange-held-worse"), &["-X1011:1"]);
            let text = strings::format(key!("arrange-blocked"), &[&held]);
            let (title, line) = text.split_once(": ").expect("a title and a line");
            let line = strings::sentence_start(line).into_owned();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let t = theme::tokens(Theme::Light, Density::Comfortable);
                let column = text_width(&t, toast_width(&t, 1920.0));
                if is_cut(ui, title, theme::font(&t.type_body_strong), TITLE_ROWS, column)
                    || is_cut(ui, &line, theme::font(&t.type_small), LINE_ROWS, column)
                {
                    cut.push(text.clone());
                }
            });
            output.textures_delta.clear();
        }
        assert!(strings::set_locale("en"));
        assert_eq!(cut, Vec::<String>::new());
    }

    /// The UI's faces carry the non-breaking hyphen, and a toast in a 1280-point window never breaks
    /// a tag at its hyphen: at every width of a narrowing column each row ends at a space or with the text, so no "-"
    /// is left alone on a row.
    #[test]
    fn a_toast_never_breaks_a_tag() {
        assert!(crate::fonts::carries(NB_HYPHEN));
        let text = "Placed -X1031 terminal 71 at 103-E9, connected into the wire it was dropped on.";
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let mut broken = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let t = theme::tokens(Theme::Light, Density::Comfortable);
            for width in (140..=text_width(&t, toast_width(&t, 1280.0)) as u32).step_by(2) {
                let mut job = line_job(text, theme::font(&t.type_body_strong), theme::NO_TINT, 8);
                job.wrap.max_width = width as f32;
                let galley = ui.painter().layout_job(job);
                let rows: Vec<String> = galley
                    .rows
                    .iter()
                    .map(|r| r.glyphs.iter().map(|g| g.chr).collect())
                    .collect();
                for row in &rows[..rows.len() - 1] {
                    if !row.ends_with(' ') {
                        broken.push(format!("{width}: {rows:?}"));
                    }
                }
            }
        });
        output.textures_delta.clear();
        assert_eq!(broken, Vec::<String>::new());
    }

    #[test]
    fn toast_surface_and_border_separate_cleanly_in_every_theme() {
        for theme in Theme::ALL {
            let t = theme::tokens(theme, Density::Comfortable);
            assert_eq!(t.toast_border.a, 255, "{theme:?}: opaque border");
            assert_eq!(t.toast_surface.a, 255, "{theme:?}: opaque surface");
            let frame = toast_frame(&t);
            assert_eq!(frame.stroke.width, t.border_width, "{theme:?}: 1-px border");
            if !theme.is_high_contrast() {
                assert_ne!(t.toast_surface, t.canvas_sheet, "{theme:?}: distinct from sheet");
                assert_ne!(
                    t.toast_surface, t.canvas_surround,
                    "{theme:?}: distinct from surround"
                );
            }
        }
    }
}
