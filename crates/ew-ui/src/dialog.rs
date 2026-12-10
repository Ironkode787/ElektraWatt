// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one dialog frame of the shell (doc 16a §6.12): every modal dialog is drawn from
//! its [`DialogSpec`]. `color.surface.raised`, `elevation.2`, `radius.lg`, 440 px wide (small) or 640 px (forms, growing with the window;
//! the print pre-dialog 1040 px, growing too),
//! `space.5` padding, over a backdrop of `color.backdrop` (slate-900 at 24 %); the title in `type.title`, left-aligned;
//! the body in `type.body`; the dialog's own content (fields, lists); the footer with the buttons right-aligned in the
//! platform's order (Windows: Primary then the others; Linux: the others then the Primary), the destructive
//! action left-aligned and apart. No close cross: Cancel is the way out; Escape cancels through `ui.dismiss`
//! (`App::route_keys`); the first focus is the Primary when the dialog has no field.

use egui::{Align, Id, Layout, Ui};
use ew_viewmodel::dialogs::{DialogAnswer, DialogButton, DialogSpec};

use crate::components::{self, Kind};
use crate::theme;
use crate::theme::shares::{FORM_SHARE, PREVIEW_SHARE, SMALL_SHARE};

/// The width of the main resolution, 1920 × 1080 points (doc 16a §2): the window every default layout is designed
/// for.
pub(crate) const MAIN_WIDTH: f32 = 1920.0;

/// A form dialog's width in a window `window` wide: `size.dialog.form`, growing with the window ([`FORM_SHARE`]).
pub(crate) fn form_width(t: &crate::theme::Tokens, window: f32) -> f32 {
    grown(t.size_dialog_form, FORM_SHARE, window)
}

/// The width of a creation form of a few fields (New page…, Terminal…): [`form_width`] up to its width at the main
/// resolution (864), since its short values gain nothing from wider fields; the forms that hold a list grow on.
pub(crate) fn fields_form_width(t: &crate::theme::Tokens, window: f32) -> f32 {
    form_width(t, window.min(MAIN_WIDTH))
}

/// The width of a small dialog that holds a list in a window `window` wide: `size.dialog.small`, growing with the
/// window ([`SMALL_SHARE`]).
pub(crate) fn small_width(t: &crate::theme::Tokens, window: f32) -> f32 {
    grown(t.size_dialog_small, SMALL_SHARE, window)
}

/// The print pre-dialog's width in a window `window` wide: `size.dialog.preview`, growing with the window
/// ([`PREVIEW_SHARE`]).
pub(crate) fn preview_width(t: &crate::theme::Tokens, window: f32) -> f32 {
    grown(t.size_dialog_preview, PREVIEW_SHARE, window)
}

/// A width that grows with the window: `share` of `window`, never under `base` (its token) and never wider than the
/// window.
pub(crate) fn grown(base: f32, share: f32, window: f32) -> f32 {
    (window * share).max(base).min(window)
}

/// The answer of a click on one of the dialog's buttons.
pub(crate) type Clicked = Option<DialogAnswer>;

/// The key under which the frame keeps whether a popup (a menu, a choice list) was open as the frame began.
fn popup_was_open_id() -> Id {
    Id::unique("ew-popup-was-open")
}

/// Notes at the start of a frame whether any popup is open, before anything painted this frame closes one: a
/// click or Enter that closed a choice list is the list's, never a dialog's (doc 16a §6.29).
pub(crate) fn note_popups(ctx: &egui::Context) {
    let open = egui::Popup::is_any_open(ctx);
    ctx.data_mut(|d| d.insert_temp(popup_was_open_id(), open));
}

/// Whether a popup was open as this frame began ([`note_popups`]).
pub(crate) fn popup_was_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(popup_was_open_id()).unwrap_or(false))
}

/// Whether Enter may submit a form or press a Primary this frame: no popup was open as the frame began and none is
/// open now (doc 16a §6.29 item 5). Enter that picks a row in a choice list stays with the list.
pub(crate) fn enter_may_submit(ctx: &egui::Context) -> bool {
    popup_allows(popup_was_open(ctx), egui::Popup::is_any_open(ctx))
}

/// Whether a key goes past the popups: none was open as the frame began nor is open now.
pub(crate) fn popup_allows(was_open: bool, open: bool) -> bool {
    !was_open && !open
}

/// The tallest a dialog's frame stands in a window whose content is `content_height` tall: the window less
/// `space.5` above and below (doc 16a §6.29 item 1), never under 0.
pub(crate) fn max_dialog_height(content_height: f32, space_5: f32) -> f32 {
    (content_height - 2.0 * space_5).max(0.0)
}

/// The height the dialog's scrolled body may take: the frame's inner height (`max_height` less its `space.5`
/// padding) less what the fixed title and footer took, never under one row so a tiny window still shows a line.
pub(crate) fn body_height(max_height: f32, space_5: f32, fixed: f32, row: f32) -> f32 {
    (max_height - 2.0 * space_5 - fixed).max(row)
}

/// Paints the dialog of `spec` with `content` between the body and the footer, at `width` when given (the print
/// pre-dialog's [`preview_width`]), else at the width of the spec's kind. `focus_primary` gives the Primary the
/// keyboard focus (the frame the dialog opens, when it has no field). `refusal`: why the button pressed last did
/// nothing, in `color.error` over the buttons, as a form's refusal stands. `foot`: what is wrong in a form whose
/// fields are scrolled (the New part form's), in `color.error` in the footer's row left of its buttons, where it costs
/// no height and moves nothing. Returns the answer of a clicked button.
pub(crate) fn show_sized(
    ctx: &egui::Context,
    spec: &DialogSpec,
    width: Option<f32>,
    focus_primary: bool,
    refusal: Option<&str>,
    foot: Option<&str>,
    content: impl FnOnce(&mut Ui),
) -> Clicked {
    let t = theme::current(ctx);
    // A form grows with the window (doc 16a §2), its fields and lists take the gain.
    let width = match width {
        Some(w) => w,
        None if spec.form => form_width(&t, ctx.content_rect().width()),
        // A small dialog is as wide as its buttons need (four buttons ran out past its left edge, so the
        // title stood indented past them), never under `size.dialog.small` nor wider than the window.
        None => (footer_width(ctx, &t, spec) + 2.0 * t.space_5)
            .max(t.size_dialog_small)
            .min(ctx.content_rect().width()),
    };
    let frame = crate::components::raised_frame(&t, t.space_5);
    let mut clicked = None;
    // The frame never stands taller than the window less `space.5` above and below; the body scrolls between the
    // fixed title and footer (doc 16a §6.29 item 1).
    let max_height = max_dialog_height(ctx.content_rect().height(), t.space_5);
    // The footer's row: a button with the gap over it.
    let footer_height = t.size_row.max(ctx.global_style().spacing.interact_size.y) + t.space_2 + t.space_3;
    // The backdrop takes the pointer and answers nothing: a dialog that asks keeps asking, Cancel is the way out
    // (doc 16a §6.12); what was typed into a form is never lost to a click beside it.
    egui::Modal::new(Id::unique("ew-dialog"))
        .backdrop_color(t.backdrop.color32())
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(width - 2.0 * t.space_5);
            ui.set_max_height((max_height - 2.0 * t.space_5).max(t.size_row));
            ui.spacing_mut().item_spacing.y = t.space_3;
            let top = ui.cursor().top();
            let title = ui.label(crate::components::title(&t, &spec.title));
            let name = spec.title.clone();
            title.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
            let refusal_height = if refusal.is_some() {
                t.size_row + t.space_3
            } else {
                0.0
            };
            let fixed = ui.cursor().top() - top + footer_height + refusal_height;
            egui::ScrollArea::vertical()
                .id_salt("ew-dialog-body")
                .max_height(body_height(max_height, t.space_5, fixed, t.size_row))
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = t.space_3;
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(0, 3))
                        .show(ui, |ui| {
                            for paragraph in &spec.body {
                                ui.add(egui::Label::new(crate::components::body(&t, paragraph)).wrap());
                            }
                            content(ui);
                        });
                });
            if let Some(text) = refusal {
                // A refusal alone over the buttons starts as a sentence (a command's words are lower-case).
                components::live_line(ui, &ew_viewmodel::strings::sentence_start(text), true);
            }
            ui.add_space(t.space_2);
            // The footer's own scope, so its buttons keep their ids (and the focus) when the body above
            // gains a line (a form's refusal).
            clicked = ui
                .scope_builder(
                    egui::UiBuilder::new().scope_id(Id::unique("ew-dialog-footer")),
                    |ui| footer(ui, spec, focus_primary, foot),
                )
                .inner;
        });
    clicked
}

/// The desktop platform whose footer order a dialog follows. Every footer reads it from its window
/// ([`FooterPlatform::of`]): the host's, unless a platform was installed ([`FooterPlatform::install`]), as the
/// picture tests install Windows so that one picture is right on both hosts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FooterPlatform {
    /// The Primary first, then the others.
    Windows,
    /// The others, then the Primary.
    Linux,
}

/// The key under which a window keeps its installed [`FooterPlatform`].
fn footer_platform_id() -> Id {
    Id::unique("ew-ui-footer-platform")
}

impl FooterPlatform {
    /// The platform the application runs on (anything but Windows follows the Linux order).
    fn host() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// Makes `ctx`'s window follow this platform's footer order instead of the host's.
    pub fn install(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(footer_platform_id(), self));
    }

    /// The order `ctx`'s window follows: the installed one, else the host's.
    pub(crate) fn of(ctx: &egui::Context) -> Self {
        ctx.data(|d| d.get_temp(footer_platform_id()))
            .unwrap_or_else(Self::host)
    }
}

/// One slot of the footer's right-hand group: the Primary, or the n-th other button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Primary,
    Other(usize),
}

/// The reading order (left to right) of the footer's right-hand group on `platform` with `others` other buttons:
/// Windows puts the Primary first, Linux puts it last.
pub(crate) fn footer_order(platform: FooterPlatform, others: usize) -> Vec<Slot> {
    let rest = (0..others).map(Slot::Other);
    match platform {
        FooterPlatform::Windows => std::iter::once(Slot::Primary).chain(rest).collect(),
        FooterPlatform::Linux => rest.chain(std::iter::once(Slot::Primary)).collect(),
    }
}

/// The width the footer's buttons take side by side: each its label in its font plus the button padding, at least
/// `size.button.min-width`, and `space.3` between them.
fn footer_width(ctx: &egui::Context, t: &crate::theme::Tokens, spec: &DialogSpec) -> f32 {
    let pad = 2.0 * ctx.global_style().spacing.button_padding.x;
    let width = |b: &DialogButton, font: &crate::theme::TypeToken| {
        let galley = ctx.fonts_mut(|f| f.layout_no_wrap(b.label.clone(), theme::font(font), theme::NONE));
        let icon = if b.icon.is_some() {
            t.icon_sm + t.space_icon
        } else {
            0.0
        };
        (galley.size().x + icon + pad).max(t.size_button_min_width)
    };
    let buttons: Vec<f32> = std::iter::once(width(&spec.primary, &t.type_body_strong))
        .chain(spec.secondary.iter().map(|b| width(b, &t.type_body)))
        .chain(spec.danger.iter().map(|b| width(b, &t.type_body)))
        .chain(spec.start.iter().map(|b| width(b, &t.type_body)))
        .collect();
    buttons.iter().sum::<f32>() + t.space_3 * buttons.len().saturating_sub(1) as f32
}

/// The footer: the destructive button at the left, then the actions that are no answer (the last a Subtle, those
/// before it Secondary), the Primary and the others at the right in the platform's order, and `foot` (a form's message) left
/// of them, cut to the room there with the whole of it on hover.
fn footer(ui: &mut Ui, spec: &DialogSpec, focus_primary: bool, foot: Option<&str>) -> Clicked {
    let t = components::tokens(ui);
    let mut clicked = None;
    let mut press = |ui: &mut Ui, b: &DialogButton, kind: Kind, focus: bool| {
        // A disabled button says why on hover (Create enclosure's Create without a location or a part); a button the
        // design gives an icon draws it before its label.
        let icon = b.icon.and_then(crate::icons::IconId::from_key);
        let r = components::button_with_icon(
            ui,
            kind,
            icon,
            &b.label,
            b.disabled.as_deref(),
            t.size_button_min_width,
        );
        if focus && b.disabled.is_none() {
            r.request_focus();
        }
        // The focused button shows its focus ring (doc 16a §6.1).
        components::focus_ring(ui, &r, t.radius_md);
        if r.clicked() {
            clicked = Some(b.answer.clone());
        }
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = t.space_3;
        if let Some(d) = &spec.danger {
            let kind = if spec.confirms_destruction() {
                Kind::DangerPrimary
            } else {
                Kind::Danger
            };
            press(ui, d, kind, false);
        }
        for (i, b) in spec.start.iter().enumerate() {
            let last = i + 1 == spec.start.len();
            press(ui, b, if last { Kind::Subtle } else { Kind::Secondary }, false);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // In a confirmation of a destructive step the Primary (Cancel) is drawn as a Secondary beside the red step.
            let primary_kind = if spec.confirms_destruction() {
                Kind::Secondary
            } else {
                Kind::Primary
            };
            // Right to left: the last button of the reading order first.
            let primary = (&spec.primary, primary_kind, focus_primary);
            let others = spec.secondary.iter().map(|b| (b, Kind::Secondary, false));
            let mut order: Vec<(&DialogButton, Kind, bool)> = Vec::new();
            let mut others = others;
            for slot in footer_order(FooterPlatform::of(ui.ctx()), spec.secondary.len()) {
                match slot {
                    Slot::Primary => order.push(primary),
                    Slot::Other(_) => order.extend(others.next()),
                }
            }
            order.reverse();
            for (b, kind, focus) in order {
                press(ui, b, kind, focus);
            }
            if let Some(text) = foot {
                ui.add_space(t.space_3);
                ui.add(egui::Label::new(egui::RichText::new(text).color(t.error.color32())).truncate());
            }
        });
    });
    clicked
}

#[cfg(test)]
mod tests {
    use super::{FooterPlatform, Slot, footer_order};

    #[test]
    fn windows_puts_the_primary_first_linux_last_and_a_lone_primary_is_the_whole_group() {
        assert_eq!(
            footer_order(FooterPlatform::Windows, 2),
            [Slot::Primary, Slot::Other(0), Slot::Other(1)],
            "windows"
        );
        assert_eq!(
            footer_order(FooterPlatform::Linux, 2),
            [Slot::Other(0), Slot::Other(1), Slot::Primary],
            "linux"
        );
        for p in [FooterPlatform::Windows, FooterPlatform::Linux] {
            assert_eq!(footer_order(p, 0), [Slot::Primary], "{p:?} alone");
        }
    }

    /// An installed order is the one a footer reads, whichever host runs the test (one of the two differs from it).
    #[test]
    fn an_installed_footer_platform_is_the_one_read_back() {
        for p in [FooterPlatform::Windows, FooterPlatform::Linux] {
            let ctx = egui::Context::default();
            p.install(&ctx);
            assert_eq!(FooterPlatform::of(&ctx), p);
        }
    }

    /// A form, a small list dialog and the print pre-dialog keep their token width in a small window, are wider at
    /// 2560 than at 1920 and stay inside a window narrower than their token; a form of fields stops at its 1920 width.
    #[test]
    fn grown_dialogs_are_wider_at_2560_than_at_1920() {
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        for (name, f, base) in [
            (
                "form",
                super::form_width as fn(&crate::theme::Tokens, f32) -> f32,
                t.size_dialog_form,
            ),
            ("small", super::small_width, t.size_dialog_small),
            ("preview", super::preview_width, t.size_dialog_preview),
        ] {
            let (main, extension) = (f(&t, 1920.0), f(&t, 2560.0));
            assert_eq!(f(&t, 1024.0).max(base), base, "{name} in a small window");
            assert!(
                extension > main && main > base,
                "{name}: {main} at 1920, {extension} at 2560"
            );
            assert_eq!(f(&t, 400.0), 400.0, "{name} within a narrow window");
        }
        assert_eq!(
            super::fields_form_width(&t, 2560.0),
            super::form_width(&t, 1920.0)
        );
        assert_eq!(super::fields_form_width(&t, 400.0), 400.0);
    }

    #[test]
    fn modal_height_is_clamped_and_popup_guard_blocks_enter() {
        assert_eq!(super::max_dialog_height(800.0, 20.0), 760.0);
        assert_eq!(super::max_dialog_height(30.0, 20.0), 0.0);
        assert_eq!(super::body_height(760.0, 20.0, 120.0, 28.0), 600.0);
        assert_eq!(super::body_height(100.0, 20.0, 120.0, 28.0), 28.0);
        assert!(super::popup_allows(false, false));
        assert!(!super::popup_allows(true, false));
        assert!(!super::popup_allows(false, true));
        assert!(!super::popup_allows(true, true));
    }
}
