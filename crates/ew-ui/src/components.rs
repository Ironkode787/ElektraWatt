// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The design language's small components (doc 16a §6), drawn from the tokens of the theme on show:
//! the four button kinds (§6.2), status and count badges and key chips (§6.16), the empty state (§6.17), the inline
//! card with its header, status badge and Apply as the Primary (§6.9, §6.23), the "Preview open" strip (§6.23) and a
//! collapsible section header with a count badge (§6.23). Every other widget of part 4 (dialogs, toasts, menus, the
//! palette, the picker, the Preview tab) is built from these.
//!
//! **Accessibility.** Buttons are named by their label; a badge is a label named by its word (the word, never the
//! colour alone, carries the state); an empty state is a `Group` named by its line; a card's summary is a polite live
//! region, as built.

use egui::{Align, Atom, Button, Layout, Response, RichText, Sense, Ui, Vec2};
use ew_viewmodel::key;
use ew_viewmodel::shell::CardOrigin;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::strings;
use ew_viewmodel::tools::PreviewStatus;
use serde_json::{Value, json};

use crate::app::Event;
use crate::icons::{self, IconId};
use crate::theme::{self, Rgba, Tokens};

/// The kind of a button (doc 16a §6.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// The one recommended action: `color.accent` fill, `color.text.on_accent`, `type.body.strong`.
    Primary,
    /// Every other dialog action: the panel fill, a 1-px `color.border.default`.
    Secondary,
    /// No fill, no border; the hover overlay (toolbar-like actions inside panels, toasts, rows).
    Subtle,
    /// Secondary with `color.error` text (Discard…, Purge).
    Danger,
    /// Primary with the `color.error` fill: the destructive step of a confirmation.
    DangerPrimary,
}

/// The tokens of the theme `ui` shows.
pub(crate) fn tokens(ui: &Ui) -> std::sync::Arc<Tokens> {
    theme::current(ui.ctx())
}

/// `text` in the type token `font` and the colour token `colour`: the window's one way to style a run of text.
pub(crate) fn styled(text: impl Into<String>, font: &theme::TypeToken, colour: Rgba) -> RichText {
    RichText::new(text)
        .font(theme::font(font))
        .color(colour.color32())
}

/// The text role of a secondary line: `type.small` in `color.text.secondary`.
pub(crate) fn small_secondary(t: &Tokens, text: impl Into<String>) -> RichText {
    styled(text, &t.type_small, t.text_secondary)
}

/// The text role of a tertiary line (a date, a count beside a word): `type.small` in `color.text.tertiary`.
pub(crate) fn small_tertiary(t: &Tokens, text: impl Into<String>) -> RichText {
    styled(text, &t.type_small, t.text_tertiary)
}

/// The text role of a card's or a section's title: `type.body.strong` in `color.text.primary`.
pub(crate) fn body_strong(t: &Tokens, text: impl Into<String>) -> RichText {
    styled(text, &t.type_body_strong, t.text_primary)
}

/// The text role of a surface's title: `type.title` in `color.text.primary`.
pub(crate) fn title(t: &Tokens, text: impl Into<String>) -> RichText {
    styled(text, &t.type_title, t.text_primary)
}

/// The text role of running text: `type.body` in `color.text.primary`.
pub(crate) fn body(t: &Tokens, text: impl Into<String>) -> RichText {
    styled(text, &t.type_body, t.text_primary)
}

/// The text role of secondary running text: `type.body` in `color.text.secondary`.
pub(crate) fn body_secondary(t: &Tokens, text: impl Into<String>) -> RichText {
    styled(text, &t.type_body, t.text_secondary)
}

/// The text role of a group's heading: `type.label` in `color.text.secondary`, in capitals where the token says so.
pub(crate) fn group_label(t: &Tokens, text: &str) -> RichText {
    let text = if t.type_label.upper {
        text.to_uppercase()
    } else {
        text.to_owned()
    };
    styled(text, &t.type_label, t.text_secondary)
}

/// The most lines a tooltip shows; a longer text ends its last line in "…" (a finding's tooltip covered
/// half the canvas). The whole text stays the widget's accessible description ([`Tip::tip`]).
pub(crate) const TIP_MAX_LINES: usize = 8;

/// The laid-out text of a tooltip: `type.small` in `color.text.on_inverse`, wrapped at `size.tooltip.max`, at most
/// [`TIP_MAX_LINES`] lines, the last ending in "…" when the text is longer.
pub(crate) fn tip_galley(ui: &Ui, t: &Tokens, text: &str) -> std::sync::Arc<egui::Galley> {
    // Laid out as a label of that RichText is (style, vertical alignment), only with the line cap.
    let rich = crate::components::styled(text, &t.type_small, t.text_on_inverse);
    let mut job = std::sync::Arc::unwrap_or_clone(egui::WidgetText::from(rich).into_layout_job(
        ui.style(),
        egui::FontSelection::Default,
        ui.text_valign(),
    ));
    job.wrap.max_width = t.size_tooltip_max;
    job.wrap.max_rows = TIP_MAX_LINES;
    job.wrap.overflow_character = Some('…');
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Shows `tooltip` in doc 16a §6.18's style: `color.surface.inverse` with `color.text.on_inverse` in `type.small`,
/// `radius.md`, `elevation.1`, at most `size.tooltip.max` wide and [`TIP_MAX_LINES`] lines ([`tip_galley`]). egui's
/// own tooltip (`on_hover_text`) draws on the popup frame, `color.surface.raised` (the window fill), which hardly
/// stands off the chrome.
pub(crate) fn show_tip(ctx: &egui::Context, tooltip: egui::containers::Tooltip<'_>, text: &str) {
    let t = theme::current(ctx);
    let mut tooltip = tooltip;
    let frame = egui::Frame::new()
        .fill(t.surface_inverse.color32())
        .corner_radius(theme::radius(t.radius_md))
        .inner_margin(egui::Margin::symmetric(
            crate::theme::margin_px(t.space_3),
            crate::theme::margin_px(t.space_2),
        ))
        .shadow(theme::shadow(&t.elevation_1));
    tooltip.popup = tooltip.popup.frame(frame);
    tooltip.show(|ui| {
        ui.set_max_width(t.size_tooltip_max);
        ui.add(egui::Label::new(tip_galley(ui, &t, text)));
    });
}

/// The tooltips of the window in doc 16a §6.18's style ([`show_tip`]), in place of egui's `on_hover_text` and
/// `on_disabled_hover_text`.
pub(crate) trait Tip: Sized {
    /// The tooltip `text` while the widget is enabled and hovered; like `on_hover_text`, the text is also the
    /// widget's accessible description, and its name when it has none (an icon-only button).
    fn tip(self, text: impl Into<String>) -> Self;
    /// The tooltip `text` while the widget is disabled and hovered (its reason); nothing on one that takes a click.
    fn disabled_tip(self, text: impl Into<String>) -> Self;
    /// As [`Tip::disabled_tip`], beside the widget (right of it, else left) rather than under it, so that the reason
    /// of a menu entry never covers the next entry.
    fn disabled_tip_beside(self, text: impl Into<String>) -> Self;
}

impl Tip for Response {
    fn tip(self, text: impl Into<String>) -> Response {
        let text = text.into();
        // As egui's `on_hover_text` describes the widget (its `describe_for_accessibility` is private).
        if self.ctx.has_accesskit_node(self.id) {
            self.ctx.accesskit_node_builder(self.id, |node| {
                if node.description().is_none() {
                    node.set_description(text.as_str());
                }
                if node.role() != egui::accesskit::Role::Label
                    && node.labelled_by().is_empty()
                    && node.label().is_none_or(str::is_empty)
                {
                    node.set_label(text.as_str());
                }
            });
        }
        if under_backdrop(&self) {
            return self;
        }
        show_tip(&self.ctx, egui::containers::Tooltip::for_enabled(&self), &text);
        self
    }

    fn disabled_tip(self, text: impl Into<String>) -> Response {
        if under_backdrop(&self) || takes_clicks(&self) {
            return self;
        }
        show_tip(&self.ctx, greyed_tooltip(&self), &text.into());
        self
    }

    fn disabled_tip_beside(self, text: impl Into<String>) -> Response {
        if under_backdrop(&self) || takes_clicks(&self) {
            return self;
        }
        let mut tooltip = greyed_tooltip(&self);
        tooltip.popup = tooltip
            .popup
            .align(egui::RectAlign::RIGHT_START)
            .align_alternatives(&[egui::RectAlign::LEFT_START]);
        show_tip(&self.ctx, tooltip, &text.into());
        self
    }
}

/// The tooltip of a greyed widget's reason: egui's disabled tooltip for a widget of a disabled `Ui`, and the hovered one
/// for a row greyed by hand (one that senses hover alone in an enabled `Ui`, whose response egui calls enabled), whose
/// reason egui's disabled tooltip never showed.
fn greyed_tooltip(r: &Response) -> egui::containers::Tooltip<'_> {
    if r.enabled() {
        egui::containers::Tooltip::for_enabled(r)
    } else {
        egui::containers::Tooltip::for_disabled(r)
    }
}

/// Whether the widget is enabled: it senses clicks in an enabled `Ui`, where a row greyed by hand senses hover alone.
fn takes_clicks(r: &Response) -> bool {
    r.enabled() && r.sense.senses_click()
}

/// Whether a dialog's backdrop covers the widget (a grid cell's tooltip stood above the backdrop of a dialog
/// that opened while the pointer rested on the cell): its tooltip does not show then.
pub(crate) fn under_backdrop(r: &Response) -> bool {
    !r.ctx.memory(|m| m.allows_interaction(r.layer_id))
}

/// An icon atom of `size` in `colour` (the text colour of its widget when `None`).
pub(crate) fn icon_atom(id: IconId, size: f32, colour: Option<Rgba>, stroke: f32) -> Atom<'static> {
    Atom::paint(Vec2::splat(size), move |ui, args| {
        let c = colour.map_or(args.fallback_text_color, Rgba::color32);
        icons::paint(ui.painter(), id, args.rect, c, stroke);
    })
}

/// A choice list (doc 16a §6.13): `combo` shown with the `chevron-down` as its icon, `list` its rows, and its node
/// says whether the list shows (egui 0.37 does not). Closed with the keys, Arrow Down (or Alt+Arrow Down) opens its
/// list, as a person expects of a closed list, and the up and down arrows stay with it rather than moving the keys to
/// the field below. Its list is as high as the window's room above or below it, whichever is more, so that every
/// choice shows where there is room (egui's 200 px hid the choices after the sixth, a door cut-out among them).
/// Opened by a click or a key it takes the keys, at its row of the value ([`choice_row`]), so that Arrow Down moves to
/// the next choice and Enter takes it; the letters typed then go to the first choice that starts with them. The caller
/// names it (`labelled_by`) and rings its focus where its form does.
pub(crate) fn choice<R>(
    ui: &mut Ui,
    combo: egui::ComboBox,
    list: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let t = tokens(ui);
    let window = ui.ctx().content_rect();
    let top = ui.cursor().top();
    let room = (top - window.top()).max(window.bottom() - top - t.size_control) - t.space_4;
    let shown = combo
        .icon(combo_chevron)
        .height(room.max(t.size_control * 4.0))
        .show_ui(ui, |ui| {
            take_typed(ui);
            let out = list(ui);
            // Typed letters that start no choice go nowhere.
            ui.ctx()
                .data_mut(|d| d.remove_temp::<String>(egui::Id::unique(FIND)));
            out
        });
    let id = shown.response.id;
    // The keyboard focus ring of a button (doc 16a §6.1), wherever the choice list stands.
    focus_ring(ui, &shown.response, t.radius_md);
    let open = egui::ComboBox::is_open(ui.ctx(), id);
    let was = ui
        .ctx()
        .data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(id.with(OPEN)), open));
    if open && !was {
        // Just opened: the keys go into its list, at its row of the value.
        shown.response.request_focus();
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::unique(JUST_OPENED), ()));
    }
    if shown.response.has_focus() {
        // Open, the arrows go on into its rows as egui moves the keys.
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    vertical_arrows: !open,
                    ..Default::default()
                },
            );
        });
        if !open
            && ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                    || i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown)
            })
        {
            // `egui::ComboBox`'s own popup ID for its button.
            egui::Popup::open_id(ui.ctx(), id.with("popup"));
        }
    }
    ui.ctx().accesskit_node_builder(id, |n| n.set_expanded(open));
    shown
}

/// The memory key of whether a choice list showed its list in the last frame (under its ID).
const OPEN: &str = "choice-open";

/// The memory key of a choice list whose list has just opened: its row of the value takes the keys.
const JUST_OPENED: &str = "choice-just-opened";

/// The memory key of the letters typed in an open choice list, with when the last came.
const TYPED: &str = "choice-typed";

/// The memory key of the letters the rows of this frame are to be found by, in lower case.
const FIND: &str = "choice-find";

/// How long typed letters stay one word, in seconds.
const TYPED_S: f64 = 1.0;

/// Takes the letters typed in an open choice list, for its rows to be found by ([`choice_row`]). A space inside a word
/// is one of them, not a click on the row that has the keys.
fn take_typed(ui: &Ui) {
    let id = egui::Id::unique(TYPED);
    let now = ui.input(|i| i.time);
    let mut typed = ui
        .ctx()
        .data(|d| d.get_temp::<(String, f64)>(id))
        .filter(|(_, at)| now - at <= TYPED_S)
        .map(|(text, _)| text)
        .unwrap_or_default();
    let before = typed.len();
    ui.input_mut(|i| {
        i.events.retain(|e| match e {
            egui::Event::Text(t) if !(typed.is_empty() && t.trim().is_empty()) => {
                typed.push_str(&t.to_lowercase());
                false
            }
            _ => true,
        });
        if !typed.is_empty() {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
        }
    });
    if typed.len() > before {
        ui.ctx().data_mut(|d| {
            d.insert_temp(id, (typed.clone(), now));
            d.insert_temp(egui::Id::unique(FIND), typed);
        });
    }
}

/// A row of a choice list's list ([`choice`]): `text`, marked when `selected`. The first row that starts with the letters
/// typed takes the keys. When the list has just opened, the row
/// of the value takes the keys and is scrolled to, so that Arrow Down moves to the next choice and Enter takes the one
/// that has the keys, as in a closed list of a desktop program (doc 16a §6.13); a list without the value's row leaves
/// the keys with its field, whose Arrow Down goes to the first row.
pub(crate) fn choice_row(ui: &mut Ui, selected: bool, text: impl Into<egui::WidgetText>) -> Response {
    let text = text.into();
    let words = text.text().to_lowercase();
    let r = ui.selectable_label(selected, text);
    take_keys_when_opened(ui, selected, &r);
    let find = egui::Id::unique(FIND);
    if ui
        .ctx()
        .data(|d| d.get_temp::<String>(find))
        .is_some_and(|typed| words.starts_with(&typed))
    {
        ui.ctx().data_mut(|d| d.remove_temp::<String>(find));
        r.request_focus();
        r.scroll_to_me(Some(egui::Align::Center));
    }
    r
}

/// The row `r` of a choice list's list, marked when `selected`, takes the keys and is scrolled to when the list has just
/// opened and it is the value's ([`choice_row`]); for a row drawn otherwise (a row with a picture).
pub(crate) fn take_keys_when_opened(ui: &Ui, selected: bool, r: &Response) {
    if selected
        && ui
            .ctx()
            .data_mut(|d| d.remove_temp::<()>(egui::Id::unique(JUST_OPENED)))
            .is_some()
    {
        r.request_focus();
        r.scroll_to_me(Some(egui::Align::Center));
    }
}

/// Paints doc 16a §6.13's `chevron-down` (16 px, `color.text.secondary`) as a combo box's icon, in place of egui's
/// filled triangle. The signature is `egui::ComboBox::icon`'s.
fn combo_chevron(ui: &Ui, rect: egui::Rect, _visuals: &egui::style::WidgetVisuals, _open: bool) {
    let t = tokens(ui);
    icons::paint(
        ui.painter(),
        IconId::chevron_down,
        egui::Rect::from_center_size(rect.center(), Vec2::splat(t.icon_sm)),
        t.text_secondary.color32(),
        t.icon_stroke,
    );
}

/// A submenu row of a menu (doc 16a §6.13): the row's atoms and, at its right end, the 16-px `chevron-right` in
/// `color.text.secondary`, in place of egui's filled triangle. Returns the row's response.
pub(crate) fn submenu<'a, R>(
    ui: &mut Ui,
    atoms: impl egui::IntoAtoms<'a>,
    content: impl FnOnce(&mut Ui) -> R,
) -> Response {
    let t = tokens(ui);
    let chevron = icon_atom(
        IconId::chevron_right,
        t.icon_sm,
        Some(t.text_secondary),
        t.icon_stroke,
    );
    let button = Button::new(atoms).right_text(chevron);
    egui::containers::menu::SubMenuButton::from_button(button)
        .ui(ui, content)
        .0
}

/// The fill, text colour, border and font of a button of `kind` (doc 16a §6.2). Disabled, every kind takes
/// `color.text.disabled`; a disabled Primary (or red Primary) loses its fill and draws as a Secondary (the
/// `color.surface.panel` fill and the 1-px `color.border.default`), so its label stays legible.
pub(crate) fn button_look(
    t: &Tokens,
    kind: Kind,
    enabled: bool,
) -> (Rgba, Rgba, Option<Rgba>, &theme::TypeToken) {
    let (fill, text, border, font) = match kind {
        Kind::Primary => (t.accent, t.text_on_accent, None, &t.type_body_strong),
        Kind::DangerPrimary => (t.error, t.text_on_accent, None, &t.type_body_strong),
        Kind::Secondary => (
            t.surface_panel,
            t.text_primary,
            Some(t.border_default),
            &t.type_body,
        ),
        Kind::Danger => (t.surface_panel, t.error, Some(t.border_default), &t.type_body),
        Kind::Subtle => (
            Rgba {
                a: 0,
                ..t.surface_panel
            },
            t.text_primary,
            None,
            &t.type_body,
        ),
    };
    if !enabled && matches!(kind, Kind::Primary | Kind::DangerPrimary) {
        return (t.surface_panel, t.text_disabled, Some(t.border_default), font);
    }
    let text = if enabled { text } else { t.text_disabled };
    (fill, text, border, font)
}

/// The keyboard focus ring of `response`'s widget while it has the focus (doc 16a §6.1): 2-px `color.focus`, 1 px
/// outside the element, at the element's `radius` + 1; inside the element where it fills its clip (a step row of the
/// wizard, a tab of the bar), which would cut the ring outside it to two lines.
pub(crate) fn focus_ring(ui: &Ui, response: &Response, radius: f32) {
    if !response.has_focus() {
        return;
    }
    crate::focus::note_ring(ui.ctx(), response.id);
    let t = tokens(ui);
    let outside = response.rect.expand(1.0);
    let (rect, radius, kind) = if ui.clip_rect().contains_rect(outside.expand(t.focus_width)) {
        (outside, radius + 1.0, egui::StrokeKind::Outside)
    } else {
        (response.rect, radius, egui::StrokeKind::Inside)
    };
    ui.painter().rect_stroke(
        rect,
        theme::radius(radius),
        theme::stroke(t.focus_width, t.focus),
        kind,
    );
}

/// A link (doc 16a §6.8: text in `color.accent`, underlined on hover): `link` added, with the focus ring a button
/// shows while it has the keyboard.
pub(crate) fn link(ui: &mut Ui, link: egui::Link) -> Response {
    let response = ui.add(link);
    let radius = tokens(ui).radius_sm;
    focus_ring(ui, &response, radius);
    response
}

/// Makes the scroll bars of `ui` show on the panel: egui's thin bars, on show while dormant, their handle in the
/// control border colour at rest (3:1 on the panel in both themes) and in the secondary text colour under the pointer
/// and while dragged, `bar_outer_margin` from the edge. The theme's widget fill is the panel's, so a bar in it is
/// invisible, and a text cut at the foot of a scroll area then says nothing of what is below it.
pub(crate) fn visible_scroll_bars(ui: &mut Ui, t: &Tokens, bar_outer_margin: f32) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle {
        foreground_color: true,
        dormant_background_opacity: 0.0,
        bar_outer_margin,
        ..egui::style::ScrollStyle::thin()
    };
    let w = &mut ui.visuals_mut().widgets;
    w.inactive.fg_stroke.color = t.border_control.color32();
    w.hovered.fg_stroke.color = t.text_secondary.color32();
    w.active.fg_stroke.color = t.text_secondary.color32();
}

/// A button of `kind` labelled `label`, `size.control` high, `radius.md`; `min_width` is 72 px in dialogs (0
/// elsewhere). A button with a `refusal` is greyed with it as its tooltip (doc 16a §6.1), so none is greyed without
/// saying why; disabled buttons keep their place.
pub(crate) fn button(
    ui: &mut Ui,
    kind: Kind,
    label: &str,
    refusal: Option<&str>,
    min_width: f32,
) -> Response {
    button_with_icon(ui, kind, None, label, refusal, min_width)
}

/// [`button`] with an `icon.sm` icon at the left, `space.icon` before the label.
pub(crate) fn button_with_icon(
    ui: &mut Ui,
    kind: Kind,
    icon: Option<IconId>,
    label: &str,
    refusal: Option<&str>,
    min_width: f32,
) -> Response {
    let enabled = refusal.is_none();
    let t = tokens(ui);
    let (fill, text, border, font) = button_look(&t, kind, enabled);
    let label = RichText::new(label).font(theme::font(font)).color(text.color32());
    let mut b = match icon {
        Some(id) => Button::new((icon_atom(id, t.icon_sm, Some(text), t.icon_stroke), label)),
        None => Button::new(label),
    };
    b = b
        .fill(fill.color32())
        .corner_radius(theme::radius(t.radius_md))
        .min_size(Vec2::new(min_width, t.size_control));
    b = match border {
        Some(c) => b.stroke(theme::stroke(t.border_width, c)),
        None => b.stroke(theme::stroke(0.0, t.border_default)),
    };
    // The disabled look is the colours above (doc 16a §6.1: `color.text.disabled`), not egui's extra fade.
    // (Set and restored in place: a scope would give the button another id.)
    let alpha = ui.visuals().disabled_alpha;
    ui.visuals_mut().disabled_alpha = 1.0;
    let response = ui.add_enabled(enabled, b);
    ui.visuals_mut().disabled_alpha = alpha;
    // The state overlay (doc 16a §6.1): an explicit fill hides egui's own hover fill; so the keyboard's focus shows as
    // its ring, on every surface (a focused button looked as any other, so Tab moved an unseen focus).
    crate::command_bar::state_overlay(ui, &t, &response, enabled, t.radius_md);
    match refusal {
        Some(why) => response.disabled_tip(why),
        None => response,
    }
}

/// The shared filter field (doc 16a §6.5) of the navigators and Properties: a one-line field filling the width, a
/// leading 16-px filter icon in `color.text.tertiary` and, when not empty, a trailing clear button ("Clear the filter")
/// that empties the text and keeps the focus in the field. The response is the field's; it reports a change for typing
/// and for the clear button alike.
pub(crate) fn filter_field(ui: &mut Ui, text: &mut String, hint: &str) -> Response {
    let t = tokens(ui);
    let lead = t.space_2 + t.icon_sm + t.space_2;
    let trail = if text.is_empty() {
        t.space_3
    } else {
        t.size_control_inline + t.space_1
    };
    let mut field = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .margin(egui::Margin {
                left: crate::theme::margin_px(lead),
                right: crate::theme::margin_px(trail),
                top: crate::theme::margin_px(t.space_1),
                bottom: crate::theme::margin_px(t.space_1),
            })
            .align(egui::Align2::LEFT_CENTER)
            .min_size(Vec2::new(0.0, t.size_control))
            .desired_width(f32::INFINITY),
    );
    let rect = field.rect;
    let icon = egui::Rect::from_center_size(
        egui::pos2(rect.left() + t.space_2 + t.icon_sm / 2.0, rect.center().y),
        Vec2::splat(t.icon_sm),
    );
    icons::paint(
        ui.painter(),
        IconId::filter,
        icon,
        t.text_tertiary.color32(),
        t.icon_stroke,
    );
    if !text.is_empty() {
        let at = egui::Rect::from_center_size(
            egui::pos2(
                rect.right() - t.space_1 - t.size_control_inline / 2.0,
                rect.center().y,
            ),
            Vec2::splat(t.size_control_inline),
        );
        // A child that does not move the parent's cursor: the button lies over the field's right margin.
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at));
        let clear = icon_button(&mut child, IconId::x, strings::text(key!("filter-clear")));
        if clear.clicked() {
            text.clear();
            field.mark_changed();
            field.request_focus();
        }
    }
    field
}

/// A 24-px Subtle icon button with `icon.sm` in `color.text.secondary` (doc 16a §6.3), named `name`, with `name` as
/// its tooltip.
pub(crate) fn icon_button(ui: &mut Ui, id: IconId, name: &str) -> Response {
    icon_toggle(ui, id, name, None, None)
}

/// [`icon_button`] that may be greyed with its `refusal` as the tooltip (`color.text.disabled`, no hover) and may be
/// a toggle: `Some(on)` draws the Selected state while on (`color.accent.subtle` fill, the icon in `color.accent`; doc
/// 16a §6.1) and gives the node its selected state, as the navigators' Table toggle (doc 16a §6.21).
pub(crate) fn icon_toggle(
    ui: &mut Ui,
    id: IconId,
    name: &str,
    refusal: Option<&str>,
    on: Option<bool>,
) -> Response {
    icon_toggle_tip(ui, id, name, name, refusal, on)
}

/// The button of action `id` as the registry hands it out (doc 16a §3.5): with `kind` `None` its icon, its label the
/// name and the tooltip ([`icon_toggle`]; a button of its label for an action without an icon), with a kind a button
/// of that kind with its label. Greyed with the reason it cannot run, which the tooltip says; a click gives the action
/// without parameters. Nothing for an action this build does not know.
pub(crate) fn action_button(
    ui: &mut Ui,
    shell: &ShellModel,
    id: &str,
    kind: Option<Kind>,
    events: &mut Vec<Event>,
) {
    let Some(b) = ew_viewmodel::command_bar::action_button(shell, id) else {
        return;
    };
    let reason = b.reason.as_deref().filter(|_| !b.enabled);
    let response = match (kind, IconId::from_key(b.icon)) {
        (None, Some(icon)) => icon_toggle(ui, icon, b.name(), reason, None),
        (kind, _) => button(ui, kind.unwrap_or(Kind::Subtle), b.name(), reason, 0.0),
    };
    if response.clicked() {
        events.push(Event::Action(b.id, Value::Null));
    }
}

/// The width [`action_button`] takes for action `id` with `kind`; 0 for an action this build does not know.
pub(crate) fn action_button_width(ui: &Ui, shell: &ShellModel, id: &str, kind: Option<Kind>) -> f32 {
    let Some(b) = ew_viewmodel::command_bar::action_button(shell, id) else {
        return 0.0;
    };
    let t = tokens(ui);
    match (kind, IconId::from_key(b.icon)) {
        (None, Some(_)) => t.size_control_inline,
        _ => text_width(ui, b.name(), theme::font(&t.type_body)) + 2.0 * ui.spacing().button_padding.x,
    }
}

/// [`icon_toggle`] whose tooltip is `tip` rather than its name (Back names its key, "Back (Alt+Left)").
pub(crate) fn icon_toggle_tip(
    ui: &mut Ui,
    id: IconId,
    name: &str,
    tip: &str,
    refusal: Option<&str>,
    on: Option<bool>,
) -> Response {
    let enabled = refusal.is_none();
    let t = tokens(ui);
    let size = Vec2::splat(t.size_control_inline);
    // A disabled button is allocated in a disabled scope, so its reason shows as the tooltip of a greyed widget.
    let (rect, response) = ui
        .add_enabled_ui(enabled, |ui| ui.allocate_exact_size(size, Sense::click()))
        .inner;
    let response = match refusal {
        Some(why) => response.disabled_tip(why),
        None => response,
    };
    let n = name.to_owned();
    response.widget_info(|| match on {
        Some(on) => egui::WidgetInfo::selected(egui::Role::Button, enabled, on, &n),
        None => egui::WidgetInfo::labeled(egui::Role::Button, enabled, &n),
    });
    let selected = on == Some(true);
    if selected {
        ui.painter()
            .rect_filled(rect, theme::radius(t.radius_sm), t.accent_subtle.color32());
    }
    crate::command_bar::state_overlay(ui, &t, &response, enabled, t.radius_sm);
    if response.has_focus() {
        crate::focus::note_ring(ui.ctx(), response.id);
        ui.painter().rect_stroke(
            rect,
            theme::radius(t.radius_sm),
            theme::stroke(t.focus_width, t.focus),
            egui::StrokeKind::Inside,
        );
    }
    let colour = if !enabled {
        t.text_disabled
    } else if selected {
        t.accent
    } else if response.hovered() {
        t.text_primary
    } else {
        t.text_secondary
    };
    icons::paint(
        ui.painter(),
        id,
        egui::Rect::from_center_size(rect.center(), Vec2::splat(t.icon_sm)),
        colour.color32(),
        t.icon_stroke,
    );
    response.tip(tip)
}

/// The kind of a status badge (doc 16a §6.16, §6.19).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Badge {
    /// "Stale": the warning style.
    Stale,
    /// "Failed": the error style.
    Failed,
    /// "Done": the success style (a finished job).
    Done,
    /// "Cancelled": the neutral style.
    Cancelled,
    /// "Pending": a pending finding (doc 16a §6.24), the neutral style.
    Pending,
    /// "Waived": a waived finding, the neutral style.
    Waived,
    /// "Fix": a finding with a quick fix, the accent style with the `wand` icon.
    Fix,
    /// "Not undoable": a History entry that is no undo step (doc 16a §6.24), neutral with the `lock` icon.
    NotUndoable,
}

impl Badge {
    /// The badge's word.
    pub(crate) fn word(self) -> &'static str {
        strings::text(match self {
            Badge::Stale => key!("badge-stale"),
            Badge::Failed => key!("badge-failed"),
            Badge::Done => key!("badge-done"),
            Badge::Cancelled => key!("badge-cancelled"),
            Badge::Pending => key!("badge-pending"),
            Badge::Waived => key!("badge-waived"),
            Badge::Fix => key!("badge-fix"),
            Badge::NotUndoable => key!("badge-not-undoable"),
        })
    }

    fn look(self, t: &Tokens) -> (Rgba, Rgba, IconId) {
        match self {
            Badge::Stale => (t.warning_subtle, t.warning, IconId::alert_triangle),
            Badge::Failed => (t.error_subtle, t.error, IconId::circle_x),
            Badge::Done => (t.success_subtle, t.success, IconId::circle_check),
            Badge::Cancelled => (t.surface_sunken, t.text_secondary, IconId::x),
            Badge::Pending => (t.surface_sunken, t.text_secondary, IconId::pencil),
            Badge::Waived => (t.surface_sunken, t.text_secondary, IconId::check),
            Badge::Fix => (t.accent_subtle, t.accent, IconId::wand),
            Badge::NotUndoable => (t.surface_sunken, t.text_secondary, IconId::lock),
        }
    }
}

/// A status badge: `radius.sm`, the subtle semantic fill, an icon and the word in `type.caption`; a label node named
/// by the word.
pub(crate) fn status_badge(ui: &mut Ui, badge: Badge) -> Response {
    let t = tokens(ui);
    let (fill, text, icon) = badge.look(&t);
    let word = badge.word();
    let galley = ui
        .painter()
        .layout_no_wrap(word.to_owned(), theme::font(&t.type_caption), text.color32());
    let icon_size = t.type_caption.size + t.space_1;
    let size = Vec2::new(
        t.space_2 + icon_size + t.space_1 + galley.size().x + t.space_2,
        t.size_badge,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, word));
    let painter = ui.painter();
    painter.rect_filled(rect, theme::radius(t.radius_sm), fill.color32());
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + t.space_2 + icon_size / 2.0, rect.center().y),
        Vec2::splat(icon_size),
    );
    icons::paint(painter, icon, icon_rect, text.color32(), t.icon_stroke);
    painter.galley(
        egui::pos2(
            icon_rect.right() + t.space_1,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        text.color32(),
    );
    response
}

/// A count badge: `radius.pill`, `type.caption`, 18 px high, on `color.surface.sunken` in `color.text.secondary`.
pub(crate) fn count_badge(ui: &mut Ui, count: usize) -> Response {
    let t = tokens(ui);
    let (galley, size) = count_badge_layout(ui, &t, count);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let text = count.to_string();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    paint_count_badge(ui.painter(), &t, rect, galley);
    response
}

/// The count badge's text and size for `count` ([`count_badge`]).
pub(crate) fn count_badge_layout(ui: &Ui, t: &Tokens, count: usize) -> (std::sync::Arc<egui::Galley>, Vec2) {
    let galley = ui.painter().layout_no_wrap(
        count.to_string(),
        theme::font(&t.type_caption),
        t.text_secondary.color32(),
    );
    let size = Vec2::new(
        (galley.size().x + 2.0 * t.space_icon).max(t.size_badge),
        t.size_badge,
    );
    (galley, size)
}

/// Paints a count badge laid out by [`count_badge_layout`] in `rect` on a panel: `color.surface.sunken`,
/// `color.text.secondary` (doc 16a §6.16).
pub(crate) fn paint_count_badge(
    painter: &egui::Painter,
    t: &Tokens,
    rect: egui::Rect,
    galley: std::sync::Arc<egui::Galley>,
) {
    painter.rect_filled(rect, theme::radius(t.radius_pill), t.surface_sunken.color32());
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        t.text_secondary.color32(),
    );
}

/// [`paint_count_badge`] on the chrome (a dock tab's count chip, doc 16a §5.7): `color.badge.on_chrome`, since
/// `color.surface.sunken` is the chrome's own colour; in the high-contrast themes with a
/// `color.border.default` outline.
pub(crate) fn paint_count_badge_on_chrome(
    painter: &egui::Painter,
    t: &Tokens,
    rect: egui::Rect,
    galley: std::sync::Arc<egui::Galley>,
) {
    painter.rect_filled(rect, theme::radius(t.radius_pill), t.badge_on_chrome.color32());
    if t.border_raised_width > 0.0 {
        painter.rect_stroke(
            rect,
            theme::radius(t.radius_pill),
            theme::stroke(t.border_raised_width, t.border_default),
            egui::StrokeKind::Inside,
        );
    }
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        t.text_secondary.color32(),
    );
}

/// A count badge with a word ("merged 3", doc 16a §6.24): the count badge's look (`radius.pill`, `type.caption`, 18 px
/// high, `color.surface.sunken`, `color.text.secondary`) around `text`; a label node named by it.
pub(crate) fn caption_badge(ui: &mut Ui, text: &str) -> Response {
    let t = tokens(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        theme::font(&t.type_caption),
        t.text_secondary.color32(),
    );
    let size = Vec2::new(
        (galley.size().x + 2.0 * t.space_2).max(t.size_badge),
        t.size_badge,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let name = text.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
    ui.painter()
        .rect_filled(rect, theme::radius(t.radius_pill), t.surface_sunken.color32());
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        t.text_secondary.color32(),
    );
    response
}

/// The key chips of a shortcut (`Ctrl+Shift+P` → "Ctrl", "Shift", "P" as one chip "Ctrl Shift P"; doc 16a §6.16, §8
/// item 7): `radius.sm`, a 1-px `color.border.default`, `type.caption` in `color.text.tertiary`, `space.2` padding.
pub(crate) fn key_chip(ui: &mut Ui, shortcut: &str) -> Response {
    let t = tokens(ui);
    let text = ew_viewmodel::keymap::short_display(shortcut).replace('+', " ");
    let galley = ui
        .painter()
        .layout_no_wrap(text, theme::font(&t.type_caption), t.text_tertiary.color32());
    let size = Vec2::new(galley.size().x + 2.0 * t.space_2, t.size_badge);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_stroke(
        rect,
        theme::radius(t.radius_sm),
        theme::stroke(t.border_width, t.border_default),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        t.text_tertiary.color32(),
    );
    response
}

/// The size of [`caption_chip`] for `text`, and its laid-out text.
pub(crate) fn caption_chip_layout(ui: &Ui, t: &Tokens, text: &str) -> (std::sync::Arc<egui::Galley>, Vec2) {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        theme::font(&t.type_caption),
        t.text_secondary.color32(),
    );
    let size = galley.size() + Vec2::new(2.0 * t.space_2, t.space_1);
    (galley, size)
}

/// Paints a caption chip laid out by [`caption_chip_layout`] into `rect` (no node: a caller that paints the chip
/// inside another widget names it in that widget's accessible name).
pub(crate) fn paint_caption_chip(
    painter: &egui::Painter,
    t: &Tokens,
    rect: egui::Rect,
    galley: std::sync::Arc<egui::Galley>,
) {
    paint_tinted_chip(painter, t, rect, galley, (t.surface_sunken, t.text_secondary));
}

/// Paints a chip laid out by [`caption_chip_layout`] in a status badge's tint (doc 16a §6.16): the semantic subtle
/// `fill` with the semantic `text` (`color.accent.subtle` with `color.accent`, `color.warning.subtle` with
/// `color.warning`), `radius.sm`.
pub(crate) fn paint_tinted_chip(
    painter: &egui::Painter,
    t: &Tokens,
    rect: egui::Rect,
    galley: std::sync::Arc<egui::Galley>,
    (fill, text): (Rgba, Rgba),
) {
    painter.rect_filled(rect, theme::radius(t.radius_sm), fill.color32());
    painter.galley(rect.center() - galley.size() / 2.0, galley, text.color32());
}

/// A caption chip, the badge of a tree row and a canvas tab (doc 16a §6.6, §6.16; "QET grid", "generated"):
/// `type.caption` in `color.text.secondary` on `color.surface.sunken`, `radius.sm`; a `Label` node named by the text.
pub(crate) fn caption_chip(ui: &mut Ui, text: &str) -> Response {
    let t = tokens(ui);
    tinted_chip(ui, text, (t.surface_sunken, t.text_secondary))
}

/// A caption chip in a status badge's tint ([`paint_tinted_chip`]); a `Label` node named by the text.
pub(crate) fn tinted_chip(ui: &mut Ui, text: &str, tint: (Rgba, Rgba)) -> Response {
    let t = tokens(ui);
    let (galley, size) = caption_chip_layout(ui, &t, text);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let name = text.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
    paint_tinted_chip(ui.painter(), &t, rect, galley, tint);
    response
}

/// A property row's provenance pill: quiet tinted `radius.sm` pill `size.chip` high with semantic fill/text tint
/// (borderless in Light/Dark, 1-px `color.border.default` in High-Contrast), its right edge's middle at `right_centre`.
/// No node: the row's description carries the chip's whole text. Returns its rectangle.
pub(crate) fn paint_provenance_chip(
    ui: &Ui,
    t: &Tokens,
    word: &str,
    tone: ew_viewmodel::properties::ProvenanceTone,
    right_centre: egui::Pos2,
) -> egui::Rect {
    let (fill, text) = match tone {
        ew_viewmodel::properties::ProvenanceTone::Passive => (t.surface_sunken, t.text_secondary),
        ew_viewmodel::properties::ProvenanceTone::Active => (t.accent_subtle, t.accent),
        ew_viewmodel::properties::ProvenanceTone::Warning => (t.warning_subtle, t.warning),
    };
    let galley = ui
        .painter()
        .layout_no_wrap(word.to_owned(), theme::font(&t.type_caption), text.color32());
    let size = Vec2::new(galley.size().x + 2.0 * t.space_icon, t.size_chip);
    let rect = egui::Rect::from_min_size(
        egui::pos2(right_centre.x - size.x, right_centre.y - size.y / 2.0),
        size,
    );
    let painter = ui.painter();
    painter.rect_filled(rect, theme::radius(t.radius_sm), fill.color32());
    if t.border_raised_width > 0.0 {
        painter.rect_stroke(
            rect,
            theme::radius(t.radius_sm),
            theme::stroke(t.border_width, t.border_default),
            egui::StrokeKind::Inside,
        );
    }
    painter.galley(rect.center() - galley.size() / 2.0, galley, text.color32());
    rect
}

/// The height of a jump chip (doc 16a §6.24).
pub(crate) const JUMP_CHIP_HEIGHT: f32 = 20.0;
/// The size of a jump chip's `file` icon (doc 16a §6.24).
pub(crate) const JUMP_CHIP_ICON: f32 = 12.0;

/// A jump chip of the chip line (doc 16a §6.24): the provenance chip's pill (`radius.pill`, 1-px
/// `color.border.default`) 20 px high with `space.icon` padding, a 12-px `file` icon and `text` in `type.small`
/// `color.accent`, the hover overlay and the focus ring. A button node named `name`.
pub(crate) fn jump_chip(ui: &mut Ui, text: &str, name: &str) -> Response {
    let t = tokens(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::font(&t.type_small), t.accent.color32());
    let size = Vec2::new(
        t.space_icon + JUMP_CHIP_ICON + t.space_1 + galley.size().x + t.space_icon,
        JUMP_CHIP_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let n = name.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &n));
    crate::command_bar::state_overlay(ui, &t, &response, true, t.radius_pill);
    let painter = ui.painter();
    let (width, colour) = if response.has_focus() {
        crate::focus::note_ring(ui.ctx(), response.id);
        (t.focus_width, t.focus)
    } else {
        (t.border_width, t.border_default)
    };
    painter.rect_stroke(
        rect,
        theme::radius(t.radius_pill),
        theme::stroke(width, colour),
        egui::StrokeKind::Inside,
    );
    let icon = egui::Rect::from_center_size(
        egui::pos2(rect.left() + t.space_icon + JUMP_CHIP_ICON / 2.0, rect.center().y),
        Vec2::splat(JUMP_CHIP_ICON),
    );
    icons::paint(painter, IconId::file, icon, t.accent.color32(), t.icon_stroke);
    painter.galley(
        egui::pos2(icon.right() + t.space_1, rect.center().y - galley.size().y / 2.0),
        galley,
        t.accent.color32(),
    );
    response
}

/// An empty state (doc 16a §6.17), centred in the space left: a 32-px icon in `color.text.tertiary`, the line in
/// `type.body.strong`, the sentence in `color.text.secondary`, and at most one action (a Primary button). A `Group`
/// node named by the line. Returns the action's response.
pub(crate) fn empty_state(
    ui: &mut Ui,
    icon: IconId,
    line: &str,
    sentence: &str,
    action: Option<&str>,
) -> Option<Response> {
    let t = tokens(ui);
    let rect = ui.available_rect_before_wrap();
    let id = ui.scope_id().with(("empty-state", line));
    let node = ui.interact(rect, id, Sense::hover());
    node.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, line));
    let mut clicked = None;
    // In a pane too low for all of it (a bottom dock in a short window), the icon and the space above it give
    // way, so that the two lines show whole.
    let icon_size = 2.0 * t.icon_md - t.space_3;
    let text_height = ui.fonts_mut(|f| {
        f.layout(
            line.to_owned(),
            theme::font(&t.type_body_strong),
            theme::NONE,
            rect.width(),
        )
        .size()
        .y + f
            .layout(
                sentence.to_owned(),
                theme::font(&t.type_body),
                theme::NONE,
                rect.width(),
            )
            .size()
            .y
    });
    let action_height = action.map_or(0.0, |_| t.space_3 + t.size_control);
    let room =
        t.space_6 + icon_size + t.space_3 + text_height + action_height + 3.0 * ui.spacing().item_spacing.y;
    let roomy = rect.height() >= room;
    ui.scope_builder(egui::UiBuilder::new().accessibility_parent(id), |ui| {
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            if roomy {
                ui.add_space(t.space_6);
                let (r, _) = ui.allocate_exact_size(Vec2::splat(icon_size), Sense::hover());
                icons::paint(ui.painter(), icon, r, t.text_tertiary.color32(), t.icon_stroke_lg);
                ui.add_space(t.space_3);
            }
            ui.label(crate::components::body_strong(&t, line));
            ui.add(egui::Label::new(crate::components::body_secondary(&t, sentence)).wrap());
            if let Some(label) = action {
                ui.add_space(t.space_3);
                clicked = Some(button(ui, Kind::Primary, label, None, 0.0));
            }
        });
    });
    clicked
}

/// What stands at the left of an entry row (doc 16a §6.28): a 20-px kind icon, or a radio button, on or off, where
/// the list is a choice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EntryLead {
    Icon(IconId),
    Radio(bool),
}

/// One entry row of a list (doc 16a §6.28).
pub(crate) struct EntryRow<'a> {
    /// The row's id.
    pub(crate) id: egui::Id,
    pub(crate) lead: EntryLead,
    /// The name, in `type.body.strong`.
    pub(crate) name: &'a str,
    /// The one line under it, in `type.small`: where the thing is or what it holds.
    pub(crate) line: &'a str,
    /// Whether the line is a path, cut in its middle when it is too long (else at its end).
    pub(crate) path: bool,
    /// The meta at the right end, in `type.small` with tabular digits (a day).
    pub(crate) meta: Option<&'a str>,
    /// The meta column's fixed width, the same on every row of the list so the actions and the text cut stand in one
    /// column whatever each row's meta says; 0 fits the column to the row's own meta.
    pub(crate) meta_width: f32,
    /// Whether the row is the list's cursor (the Selected state).
    pub(crate) cursor: bool,
    /// Whether the list has the keyboard: the focus ring stands inside the cursor's row.
    pub(crate) focus: bool,
    /// Its place in the list, 1-based, and the list's length.
    pub(crate) place: (usize, usize),
    /// The row's tooltip: what it cuts, whole.
    pub(crate) tip: String,
    /// Why the row cannot be chosen; it is greyed with this as its tooltip.
    pub(crate) refusal: Option<&'a str>,
    /// The width of its row actions; 0 for none.
    pub(crate) actions_width: f32,
    /// Whether the actions show on every row (a list that is a choice), not only on the cursor's and the hovered one.
    pub(crate) actions_always: bool,
}

/// `text` cut to `width` in `font` with an ellipsis in its middle (a path: its start and its end stay).
pub(crate) fn middle_cut(ui: &Ui, text: &str, width: f32, font: &egui::FontId) -> String {
    if text_width(ui, text, font.clone()) <= width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut keep = chars.len();
    while keep > 0 {
        keep -= 1;
        let head: String = chars[..keep.div_ceil(2)].iter().collect();
        let tail: String = chars[chars.len() - keep / 2..].iter().collect();
        let cut = format!("{head}\u{2026}{tail}");
        if text_width(ui, &cut, font.clone()) <= width {
            return cut;
        }
    }
    "\u{2026}".to_owned()
}

/// An entry row (doc 16a §6.28), `size.row.entry` high across the list: the lead, the name over its line, the row
/// actions (drawn by `actions` into their room, on the cursor's and the hovered row, or on every row of a choice) and
/// the meta at the right, which keeps its place whether the actions show or not. The cursor's row takes the Selected
/// state (the fill, the 2-px bar, the icon in `color.accent`, the meta in `color.text.secondary`), a hovered row the
/// hover overlay; a row after the first has a `color.border.subtle` hairline over it. A `ListBoxOption` (a
/// `RadioButton` in a choice) named by the name, the line (or the tooltip, which holds it whole) its description, with
/// its place in the list.
pub(crate) fn entry_row(ui: &mut Ui, row: &EntryRow<'_>, actions: impl FnOnce(&mut Ui)) -> Response {
    let t = tokens(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), t.size_row_entry), Sense::hover());
    let enabled = row.refusal.is_none();
    let response = ui.interact(
        rect,
        row.id,
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let name = row.name.to_owned();
    match row.lead {
        EntryLead::Radio(on) => {
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, on, &name));
        }
        EntryLead::Icon(_) => {
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::ListBoxOption, enabled, row.cursor, &name)
            });
        }
    }
    // The description is the line, or the tooltip where the row has one (it holds what the row cuts, whole).
    let line = if row.tip.is_empty() {
        row.line.to_owned()
    } else {
        row.tip.clone()
    };
    ui.ctx().accesskit_node_builder(response.id, |node| {
        if matches!(row.lead, EntryLead::Icon(_)) {
            node.set_selected(row.cursor);
        }
        if !line.is_empty() {
            node.set_description(line);
        }
        node.set_position_in_set(row.place.0);
        node.set_size_of_set(row.place.1);
    });
    let painter = ui.painter().clone();
    if row.place.0 > 1 {
        painter.line_segment(
            [rect.left_top(), rect.right_top()],
            theme::stroke(t.border_width, t.border_subtle),
        );
    }
    if row.cursor {
        painter.rect_filled(rect, theme::SQUARE, t.accent_subtle.color32());
        let bar = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + t.space_2),
            egui::pos2(rect.left() + t.space_1, rect.bottom() - t.space_2),
        );
        painter.rect_filled(bar, theme::radius(t.radius_mark), t.accent.color32());
    }
    crate::command_bar::state_overlay(ui, &t, &response, enabled, 0.0);
    if row.focus && row.cursor {
        painter.rect_stroke(
            rect.shrink(t.border_width),
            theme::radius(t.radius_md - t.border_width),
            theme::stroke(t.focus_width, t.focus),
            egui::StrokeKind::Inside,
        );
    }
    // The lead.
    let lead = egui::Rect::from_center_size(
        egui::pos2(rect.left() + t.space_5 + t.icon_md / 2.0, rect.center().y),
        Vec2::splat(t.icon_md),
    );
    let lead_colour = if !enabled {
        t.text_disabled
    } else if row.cursor {
        t.accent
    } else {
        t.text_secondary
    };
    match row.lead {
        EntryLead::Icon(icon) => icons::paint(&painter, icon, lead, lead_colour.color32(), t.icon_stroke),
        EntryLead::Radio(on) => {
            let r = t.icon_sm / 2.0;
            let (ring, fill) = if !enabled {
                (t.border_default, t.text_disabled)
            } else if on {
                (t.accent, t.accent)
            } else {
                (t.border_control, t.accent)
            };
            painter.circle(
                lead.center(),
                r - t.border_width / 2.0,
                t.surface_panel.color32(),
                theme::stroke(t.border_width, ring),
            );
            if on {
                painter.circle_filled(lead.center(), r / 2.0, fill.color32());
            }
        }
    }
    // The meta at the right end, then the actions' room left of it.
    let small = theme::font(&t.type_small);
    let right = rect.right() - t.space_5;
    let own_width = row.meta.map_or(0.0, |m| text_width(ui, m, small.clone()));
    let meta_width = if row.meta.is_some() || row.meta_width > 0.0 {
        own_width.max(row.meta_width)
    } else {
        0.0
    };
    if let Some(meta) = row.meta {
        let colour = if !enabled {
            t.text_disabled
        } else if row.cursor {
            t.text_secondary
        } else {
            t.text_tertiary
        };
        let at = egui::Rect::from_min_max(
            egui::pos2(right - meta_width, rect.top()),
            egui::pos2(right, rect.bottom()),
        );
        paint_text(ui, at, meta, small.clone(), colour);
    }
    let actions_right = if meta_width > 0.0 {
        right - meta_width - t.space_4
    } else {
        right
    };
    let actions_rect = egui::Rect::from_min_max(
        egui::pos2(actions_right - row.actions_width, rect.top()),
        egui::pos2(actions_right, rect.bottom()),
    );
    // The name and its line, cut where the actions' room begins.
    let left = lead.right() + t.space_4;
    let text_right = if row.actions_width > 0.0 {
        actions_rect.left() - t.space_4
    } else {
        actions_right - t.space_4
    };
    let width = (text_right - left).max(0.0);
    let strong = theme::font(&t.type_body_strong);
    // Each text in its type token's line height (doc 16a §4.8).
    let name_height = t.type_body_strong.line;
    let line_height = t.type_small.line;
    let top = rect.center().y - (name_height + t.space_1 + line_height) / 2.0;
    let (name_colour, line_colour) = if enabled {
        (t.text_primary, t.text_secondary)
    } else {
        (t.text_disabled, t.text_disabled)
    };
    paint_text(
        ui,
        egui::Rect::from_min_size(egui::pos2(left, top), Vec2::new(width, name_height)),
        row.name,
        strong,
        name_colour,
    );
    let line_text = if row.path {
        middle_cut(ui, row.line, width, &small)
    } else {
        row.line.to_owned()
    };
    paint_text(
        ui,
        egui::Rect::from_min_size(
            egui::pos2(left, top + name_height + t.space_1),
            Vec2::new(width, line_height),
        ),
        &line_text,
        small,
        line_colour,
    );
    let shows =
        row.actions_width > 0.0 && (row.actions_always || row.cursor || ui.rect_contains_pointer(rect));
    if shows {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(actions_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        actions(&mut child);
    }
    // A click on the actions' room is the actions' (a row button), never the row's too: the row does not open when
    // its remove or show button is pressed.
    let mut response = response;
    if click_in_actions(shows, actions_rect, response.interact_pointer_pos()) {
        response.flags.remove(egui::response::Flags::CLICKED);
    }
    match row.refusal {
        Some(why) => response.disabled_tip(why),
        None if row.tip.is_empty() => response,
        None => response.tip(&row.tip),
    }
}

/// Whether a row's click, pressed at `at`, fell on its actions' room while they show: the click is then a row
/// button's and not the row's.
fn click_in_actions(shows: bool, actions: egui::Rect, at: Option<egui::Pos2>) -> bool {
    shows && at.is_some_and(|p| actions.contains(p))
}

/// The card of a list of entry rows (doc 16a §6.28): `color.surface.panel`, a 1-px `color.border.default`, `radius.md`,
/// no padding (the rows have their own); a `ListBox` named `name`, or a `RadioGroup` where the list is a choice; a list
/// that takes the keyboard (`focusable`) holds its focus on this node, which is returned with the rows' result.
pub(crate) fn entry_list<R>(
    ui: &mut Ui,
    id: egui::Id,
    name: &str,
    choice: bool,
    focusable: bool,
    rows: impl FnOnce(&mut Ui) -> R,
) -> (R, Response) {
    let t = tokens(ui);
    let frame = card_frame(&t).inner_margin(egui::Margin::ZERO);
    frame
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let sense = if focusable {
                Sense::focusable_noninteractive()
            } else {
                Sense::hover()
            };
            let list = ui.interact(ui.max_rect(), id, sense);
            let role = if choice {
                egui::Role::RadioGroup
            } else {
                egui::Role::ListBox
            };
            list.widget_info(|| egui::WidgetInfo::labeled(role, true, name));
            let result = ui
                .scope_builder(egui::UiBuilder::new().accessibility_parent(id), |ui| {
                    ui.set_width(ui.available_width());
                    rows(ui)
                })
                .inner;
            (result, list)
        })
        .inner
}

/// The line of key chips that ends a list of entry rows that open something (doc 16a §6.28): each key's chip and
/// what it does, in `type.caption`, `color.text.tertiary`; `size.row` high with the rows' side padding, under a
/// hairline.
pub(crate) fn entry_keys(ui: &mut Ui, keys: &[(&[&str], &str)]) {
    let t = tokens(ui);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), t.size_row + t.space_2),
        Sense::hover(),
    );
    ui.painter().line_segment(
        [rect.left_top(), rect.right_top()],
        theme::stroke(t.border_width, t.border_subtle),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(t.space_5, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = t.space_icon;
    for (i, (chips, word)) in keys.iter().enumerate() {
        if i > 0 {
            child.add_space(t.space_4);
        }
        for chip in *chips {
            key_chip(&mut child, chip);
        }
        child.label(styled(*word, &t.type_caption, t.text_tertiary));
    }
}

/// A segmented control (doc 16a §6.20) in `track`: on `color.surface.sunken`, a segment per label of equal width,
/// the chosen one on `color.surface.panel` in semibold `type.small`, the others `color.text.secondary` with the hover
/// overlay; a `TabList` named `name` of `Tab` nodes. Returns the segment clicked that was not the chosen one.
pub(crate) fn segmented(
    ui: &mut Ui,
    track: egui::Rect,
    list_id: egui::Id,
    name: &str,
    labels: &[&str],
    chosen: usize,
) -> Option<usize> {
    let t = tokens(ui);
    let list = ui.interact(track, list_id, Sense::hover());
    list.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TabList, true, name));
    // The segments are the list's children.
    let tabs = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(track)
            .accessibility_parent(list_id),
    );
    ui.painter()
        .rect_filled(track, theme::radius(t.radius_md), t.surface_sunken.color32());
    let inner = track.shrink(t.space_1);
    let each = inner.width() / labels.len().max(1) as f32;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let rect = egui::Rect::from_min_size(
            egui::pos2(inner.left() + i as f32 * each, inner.top()),
            Vec2::new(each, inner.height()),
        );
        let on = i == chosen;
        let response = tabs.interact(rect, list_id.with(i), Sense::click());
        let text = (*label).to_owned();
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &text));
        // A segment says it is the chosen one.
        ui.ctx()
            .accesskit_node_builder(response.id, |n| n.set_selected(on));
        if on {
            ui.painter()
                .rect_filled(rect, theme::radius(t.radius_sm), t.surface_panel.color32());
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, theme::radius(t.radius_sm), t.state_hover.color32());
        }
        let (font, colour) = if on {
            (
                theme::font(&theme::TypeToken {
                    semibold: true,
                    ..t.type_small
                }),
                t.text_primary,
            )
        } else {
            (theme::font(&t.type_small), t.text_secondary)
        };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            font,
            colour.color32(),
        );
        if response.has_focus() {
            crate::focus::note_ring(ui.ctx(), response.id);
            ui.painter().rect_stroke(
                rect,
                theme::radius(t.radius_sm),
                theme::stroke(t.focus_width, t.focus),
                egui::StrokeKind::Inside,
            );
        }
        if response.clicked() && !on {
            clicked = Some(i);
        }
    }
    clicked
}

/// The frame of a card (doc 16a §6.9): `color.surface.panel`, a 1-px `color.border.default`, `radius.md`, `space.4`
/// padding.
pub(crate) fn card_frame(t: &Tokens) -> egui::Frame {
    egui::Frame::new()
        .fill(t.surface_panel.color32())
        .stroke(theme::stroke(t.border_width, t.border_default))
        .corner_radius(theme::radius(t.radius_md))
        .inner_margin(egui::Margin::same(crate::theme::margin_px(t.space_4)))
}

/// The popover of a chooser list (doc 16a §6.22): a card on `color.surface.raised` at `elevation.1`, with `space.2`
/// padding.
pub(crate) fn popover_frame(t: &Tokens) -> egui::Frame {
    card_frame(t)
        .fill(t.surface_raised.color32())
        .shadow(theme::shadow(&t.elevation_1))
        .inner_margin(egui::Margin::same(theme::margin_px(t.space_2)))
}

/// A card lifted over the window: `elevation.1`'s shadow at `radius.md` around the card's own frame.
pub(crate) fn lifted(t: &Tokens) -> egui::Frame {
    egui::Frame::new()
        .shadow(theme::shadow(&t.elevation_1))
        .corner_radius(theme::radius(t.radius_md))
}

/// Whether the active row of list `id` is to be scrolled into view: in the frame the list opens and in the one another
/// `row` becomes the active one. In every other frame the list stands where the wheel or its bar put it.
pub(crate) fn row_comes_into_view(
    ctx: &egui::Context,
    id: egui::Id,
    row: impl std::hash::Hash + std::fmt::Debug,
) -> bool {
    let (row, now) = (id.with(row), ctx.cumulative_frame_nr());
    ctx.data_mut(|d| {
        // The row, the frame it became the active one in, the frame the list was last drawn in.
        let seen = d.get_temp::<(egui::Id, u64, u64)>(id.with("active-row"));
        let since = seen
            .filter(|(was, _, drawn)| *was == row && drawn + 1 >= now)
            .map_or(now, |(_, since, _)| since);
        d.insert_temp(id.with("active-row"), (row, since, now));
        since == now
    })
}

/// The rows of a chooser list (doc 16a §6.22) inside its popover: a `ListBox` named `name` and `inner` wide, of `n`
/// rows `row_height` tall, which scrolls past `max_height`. The active row and a hovered one have the hover overlay,
/// as menus (doc 16a §6.13), never the accent; the active row scrolls into view
/// ([`row_comes_into_view`]). `label(i)` names row `i` for
/// AccessKit and `paint` paints its content in its rect. Returns the row clicked.
#[allow(clippy::too_many_arguments)]
pub(crate) fn chooser_list(
    ui: &mut Ui,
    t: &Tokens,
    id: egui::Id,
    name: &str,
    (inner, max_height, row_height): (f32, f32, f32),
    (n, active): (usize, Option<usize>),
    label: impl Fn(usize) -> String,
    mut paint: impl FnMut(&Ui, usize, egui::Rect),
) -> Option<usize> {
    let list_rect = egui::Rect::from_min_size(ui.max_rect().min, Vec2::new(inner, max_height));
    let list = ui.interact(list_rect, id, Sense::hover());
    list.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListBox, true, name));
    let mut clicked = None;
    ui.scope_builder(egui::UiBuilder::new().accessibility_parent(id), |ui| {
        egui::ScrollArea::vertical()
            .id_salt(id.with("scroll"))
            .max_height(max_height)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for i in 0..n {
                    let selected = active == Some(i);
                    let (r, response) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), row_height), Sense::click());
                    let name = label(i);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, &name)
                    });
                    // Egui maps `selected` to `toggled` only: AccessKit's selected state, and the row's place.
                    ui.ctx().accesskit_node_builder(response.id, |node| {
                        node.set_selected(selected);
                        node.set_position_in_set(i + 1);
                        node.set_size_of_set(n);
                    });
                    if selected || response.hovered() {
                        ui.painter()
                            .rect_filled(r, theme::radius(t.radius_sm), t.state_hover.color32());
                    }
                    paint(ui, i, r);
                    if selected && row_comes_into_view(ui.ctx(), id, (i, &name)) {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        clicked = Some(i);
                    }
                }
            });
    });
    clicked
}

/// A chooser row's content (doc 16a §6.22): a 16-px `icon` in `color.text.secondary`, `name` in `type.body`, and the
/// kind word `kind` right-aligned in `type.small` `color.text.tertiary`.
pub(crate) fn chooser_row(ui: &Ui, t: &Tokens, r: egui::Rect, icon: IconId, name: &str, kind: &str) {
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(r.left() + t.space_2 + t.icon_sm / 2.0, r.center().y),
        Vec2::splat(t.icon_sm),
    );
    icons::paint(
        ui.painter(),
        icon,
        icon_rect,
        t.text_secondary.color32(),
        t.icon_stroke,
    );
    let kind_font = theme::font(&t.type_small);
    let kind_width = text_width(ui, kind, kind_font.clone());
    let text_rect = egui::Rect::from_min_max(
        egui::pos2(icon_rect.right() + t.space_2, r.top()),
        egui::pos2(r.right() - kind_width - 2.0 * t.space_2, r.bottom()),
    );
    paint_text(ui, text_rect, name, theme::font(&t.type_body), t.text_primary);
    let kind_rect = egui::Rect::from_min_max(
        egui::pos2(r.right() - kind_width - t.space_2, r.top()),
        egui::pos2(r.right() - t.space_2, r.bottom()),
    );
    paint_text(ui, kind_rect, kind, kind_font, t.text_tertiary);
}

/// A chooser list's last line: the key chips of its keys (doc 16a §6.22).
pub(crate) fn chooser_keys(ui: &mut Ui, t: &Tokens) {
    ui.add_space(t.space_2);
    ui.horizontal(|ui| {
        for chip in ["\u{2191} \u{2193}", "Enter", "Esc"] {
            key_chip(ui, chip);
        }
    });
}

/// Paints `text` in `font` and `colour` at the left of `rect`, centred vertically and cut with an ellipsis at its
/// width; returns the painted width.
pub(crate) fn paint_text(ui: &Ui, rect: egui::Rect, text: &str, font: egui::FontId, colour: Rgba) -> f32 {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, colour.color32()),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
    let galley = ui.painter().layout_job(job);
    let width = galley.size().x;
    let at = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, colour.color32());
    width
}

/// The unwrapped width of `text` in `font`.
pub(crate) fn text_width(ui: &Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, theme::NONE)
        .size()
        .x
}

/// `text` within `room` in `font` on one line: whole where it fits, else cut after a whole word with "…" (its caller
/// shows it whole in a tooltip).
pub(crate) fn cut_after_word(ui: &Ui, text: &str, font: &egui::FontId, room: f32) -> String {
    let fits = |s: &str| text_width(ui, s, font.clone()) <= room;
    if fits(text) {
        return text.to_owned();
    }
    let mut whole = String::new();
    for word in text.split_inclusive(char::is_whitespace) {
        if !fits(&format!("{}{}…", whole, word.trim_end())) {
            break;
        }
        whole.push_str(word);
    }
    format!("{}…", whole.trim_end())
}

/// Whether the surface `id` opened in this frame: `now` is what it shows (`None` while closed), and it opened when
/// that differs from what it showed when this was last asked (a dialog of a new opening, the palette's form of another
/// action). Asked once a frame for each surface that keeps its first focus (doc 16a §6.12).
pub(crate) fn opened<T: Clone + PartialEq + Send + Sync + 'static>(
    ctx: &egui::Context,
    id: egui::Id,
    now: Option<T>,
) -> bool {
    ctx.data_mut(|d| {
        let was: Option<T> = d.get_temp::<Option<T>>(id).flatten();
        let opened = now.is_some() && was != now;
        d.insert_temp(id, now);
        opened
    })
}

/// The frame of a raised surface (doc 16a §6.12, §6.10: a dialog, the palette, the picker, a toast):
/// `color.surface.raised`, a `border.raised` line in `color.border.default`, `radius.lg`, `elevation.2`, and `padding`
/// inside.
pub(crate) fn raised_frame(t: &Tokens, padding: f32) -> egui::Frame {
    egui::Frame::new()
        .fill(t.surface_raised.color32())
        .stroke(theme::stroke(t.border_raised_width, t.border_default))
        .corner_radius(theme::radius(t.radius_lg))
        .shadow(theme::shadow(&t.elevation_2))
        .inner_margin(egui::Margin::same(theme::margin_px(padding)))
}

/// A labelled row of a form: `label` in the label column (`size.dialog.label` wide, `size.control` high, cut with an
/// ellipsis when longer), `space.3`, then `field` in the rest of the row, given the label's id (the field's accessible
/// label).
pub(crate) fn form_row<R>(ui: &mut Ui, label: &str, field: impl FnOnce(&mut Ui, egui::Id) -> R) -> R {
    let t = tokens(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let label = ui
            .allocate_ui_with_layout(
                Vec2::new(t.size_dialog_label, t.size_control),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_size(Vec2::new(t.size_dialog_label, t.size_control));
                    ui.add(egui::Label::new(label).truncate())
                },
            )
            .inner;
        ui.add_space(t.space_3);
        field(ui, label.id)
    })
    .inner
}

/// The frame of a band across an area (doc 16a §6.11: the banner, the template band): `fill`, `space.4` by `space.2`
/// padding, no border.
pub(crate) fn band_frame(t: &Tokens, fill: Rgba) -> egui::Frame {
    egui::Frame::NONE
        .fill(fill.color32())
        .inner_margin(egui::Margin::symmetric(
            theme::margin_px(t.space_4),
            theme::margin_px(t.space_2),
        ))
}

/// The row of a band, one control high: `icon` in `icon_colour` at `icon.md`, `words`, then each of `buttons` (its
/// kind, its label and the event a click on it gives).
pub(crate) fn band_row(
    ui: &mut Ui,
    t: &Tokens,
    (icon, icon_colour): (IconId, Rgba),
    words: RichText,
    buttons: Vec<(Kind, &str, Event)>,
    events: &mut Vec<Event>,
) {
    ui.set_min_height(t.size_control);
    let (r, _) = ui.allocate_exact_size(Vec2::splat(t.icon_md), Sense::hover());
    icons::paint(ui.painter(), icon, r, icon_colour.color32(), t.icon_stroke);
    ui.label(words);
    for (kind, label, event) in buttons {
        if button(ui, kind, label, None, 0.0).clicked() {
            events.push(event);
        }
    }
}

/// The status of a card: as of its revision, stale, or failed with its sentence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum CardStatus {
    /// Its preview is of the current revision.
    Fresh,
    /// The model moved since the preview.
    Stale,
    /// The preview failed, with the failure's sentence.
    Failed(String),
}

/// The status of the open card in `shell`.
pub(crate) fn card_status(shell: &ShellModel) -> CardStatus {
    let (Some(card), Some(rev)) = (shell.property_grid().card(), shell.revision()) else {
        return CardStatus::Fresh;
    };
    match (card.preview.refusal_words(), card.preview.status(rev)) {
        // A table import with no cell to apply has not failed: its Apply keeps the project's values.
        (Some(_), PreviewStatus::Stale) if nothing_to_apply(card) => CardStatus::Stale,
        (Some(_), _) if nothing_to_apply(card) => CardStatus::Fresh,
        (Some(refusal), _) => CardStatus::Failed(refusal),
        (_, PreviewStatus::Stale) => CardStatus::Stale,
        _ => CardStatus::Fresh,
    }
}

/// A card's header row: the title in `type.body.strong`, "as of rev `<r>`" in `type.small` `color.text.tertiary`,
/// then the Stale or Failed status badge (doc 16a §6.23).
pub(crate) fn card_header(ui: &mut Ui, title: &str, rev: Option<u64>, status: &CardStatus) {
    let t = tokens(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = t.space_3;
        ui.label(crate::components::body_strong(&t, title));
        if let Some(rev) = rev {
            ui.label(crate::components::small_tertiary(
                &t,
                strings::format(key!("card-as-of"), &[&rev.to_string()]),
            ));
        }
        match status {
            CardStatus::Fresh => {}
            CardStatus::Stale => {
                status_badge(ui, Badge::Stale);
            }
            CardStatus::Failed(_) => {
                status_badge(ui, Badge::Failed);
            }
        }
    });
}

/// A polite live region in `type.small` `color.text.secondary` (a card's summary line), or the failure's sentence in
/// `color.error`.
pub(crate) fn live_line(ui: &mut Ui, text: &str, error: bool) {
    let t = tokens(ui);
    let colour = if error { t.error } else { t.text_secondary };
    let response = ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(theme::font(&t.type_small))
                .color(colour.color32()),
        )
        .wrap(),
    );
    let live = text.to_owned();
    ui.ctx().accesskit_node_builder(response.id, |n| {
        n.set_live(egui::accesskit::Live::Polite);
        n.set_value(live);
    });
}

/// Apply (Primary) and Cancel (Secondary), right-aligned (doc 16a §6.9); Apply dispatches `apply` and Cancel
/// `preview.cancel`.
pub(crate) fn apply_cancel(
    ui: &mut Ui,
    apply: &'static str,
    apply_params: Value,
    blocked: Option<&str>,
    events: &mut Vec<Event>,
) {
    apply_cancel_blocked(
        ui,
        (apply, apply_params),
        ("preview.cancel", json!({})),
        blocked,
        events,
    );
}

/// Why the open card's Apply cannot run: its preview was refused, so no change applies ("No cell can be applied."
/// for a table paste where every cell is invalid); `None` when Apply can run or no card is open. Apply is then
/// disabled with this reason as its tooltip (doc 16a §6.13: a disabled control shows its reason).
pub(crate) fn apply_blocked(shell: &ShellModel) -> Option<String> {
    let card = shell.property_grid().card()?;
    // A table import that changes nothing has no Apply, and says why.
    if nothing_to_apply(card) {
        return Some(strings::text(key!("reason-table-import-nothing")).to_owned());
    }
    card.preview.refusal_words()
}

/// Whether `card` is a table import whose file changes no cell it can apply:
/// it previews no command, and its Apply is disabled.
pub(crate) fn nothing_to_apply(card: &ew_viewmodel::properties::Card) -> bool {
    matches!(&card.origin, CardOrigin::TableImport(c) if c.import.command.is_none())
}

/// Apply (Primary) and Cancel (Secondary), right-aligned in the platform's order (doc 16a §6.12: Windows Apply then
/// Cancel, Linux Cancel then Apply), each dispatching its action with its parameters.
pub(crate) fn apply_cancel_with(
    ui: &mut Ui,
    apply: (&'static str, Value),
    cancel: (&'static str, Value),
    events: &mut Vec<Event>,
) {
    apply_cancel_blocked(ui, apply, cancel, None, events);
}

/// [`apply_cancel_with`] with Apply disabled, `blocked` as its tooltip, when `blocked` is given.
pub(crate) fn apply_cancel_blocked(
    ui: &mut Ui,
    apply: (&'static str, Value),
    cancel: (&'static str, Value),
    blocked: Option<&str>,
    events: &mut Vec<Event>,
) {
    let t = tokens(ui);
    // The row is one control high. A right-to-left layout over the rest of the parent would centre the buttons
    // in all of the room below, so a card in a tall pane stretched to the pane's height (doc 16a §6.9: content-sized).
    let size = Vec2::new(ui.available_width(), t.size_control);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = t.space_3;
        // Right to left: the last button of the reading order is added first.
        let order = crate::dialog::footer_order(crate::dialog::FooterPlatform::of(ui.ctx()), 1);
        for slot in order.into_iter().rev() {
            if slot == crate::dialog::Slot::Primary {
                let r = button(ui, Kind::Primary, strings::text(key!("card-apply")), blocked, 0.0);
                if r.clicked() {
                    events.push(Event::Action(apply.0, apply.1.clone()));
                }
            } else if button(ui, Kind::Secondary, strings::text(key!("card-cancel")), None, 0.0).clicked() {
                events.push(Event::Action(cancel.0, cancel.1.clone()));
            }
        }
    });
}

/// What an inline card shows: its title and its summary line.
pub(crate) struct InlineCard<'a> {
    /// The title ("Move pages").
    pub title: &'a str,
    /// The summary line (the polite live region).
    pub summary: &'a str,
    /// The action Apply dispatches (`preview.apply`, `navigator.apply`).
    pub apply: &'static str,
    /// Whether the "Preview open" strip stands in for the card while the Preview tab shows it (not the table card).
    pub strip: bool,
}

/// An inline card (doc 16a §6.9, §6.23) of the open card of `shell`: the header with the revision and the status badge,
/// the summary line (or the failure's sentence in `color.error`), `body`, then Apply (Primary) and Cancel. While the
/// Preview tab shows the card, the "Preview open" strip stands in for it ([`card_strip`]).
pub(crate) fn inline_card(
    ui: &mut Ui,
    shell: &ShellModel,
    card: InlineCard<'_>,
    events: &mut Vec<Event>,
    body: impl FnOnce(&mut Ui, &mut Vec<Event>),
) {
    let status = card_status(shell);
    let strip_line = match &status {
        CardStatus::Failed(m) => strings::format(key!("card-strip-failed"), &[card.title, m]),
        _ => strings::format(key!("card-strip"), &[card.title, card.summary]),
    };
    // While the Preview tab shows the card, the strip stands in for it.
    if card.strip && card_strip(ui, shell, &strip_line, events) {
        return;
    }
    let t = tokens(ui);
    let rev = shell.property_grid().card().map(|c| c.preview.base_rev);
    card_frame(&t).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = t.space_2;
        card_header(ui, card.title, rev, &status);
        match &status {
            CardStatus::Failed(m) => live_line(ui, m, true),
            _ => live_line(ui, card.summary, false),
        }
        body(ui, events);
        apply_cancel(
            ui,
            card.apply,
            Value::Null,
            apply_blocked(shell).as_deref(),
            events,
        );
    });
}

/// The action Apply dispatches for a card of `origin`: the navigator's own for a reorder, quick-fix or table card.
pub(crate) fn apply_action(origin: &CardOrigin) -> &'static str {
    match origin {
        // The quick-fix card is the Messages pane's, applied like the reorder card.
        CardOrigin::Reorder { .. } | CardOrigin::QuickFix { .. } => "navigator.apply",
        _ => "preview.apply",
    }
}

/// The "Preview open" strip of an origin pane while the Preview tab shows its card (doc 16a §6.23): one line
/// `size.card_strip` high on `color.card.strip`, `radius.md`, `space.3` padding: the `eye` icon, "Preview open:
/// `<line>`" in `type.small` with an ellipsis and a tooltip when cut, then Apply (Subtle, its label in `color.accent`
/// SemiBold), Cancel and Show (Subtle). When the whole line does not fit beside the buttons, the strip takes
/// two rows: the eye icon and the line without "Preview open:" in at most two lines, then the buttons right-aligned
/// under it. `false` (and nothing painted) while the tab is not open.
pub(crate) fn card_strip(ui: &mut Ui, shell: &ShellModel, line: &str, events: &mut Vec<Event>) -> bool {
    let Some(card) = shell.property_grid().card().filter(|_| shell.preview_shown()) else {
        return false;
    };
    let t = tokens(ui);
    let text = strings::format(key!("preview-open-chip"), &[line]);
    egui::Frame::new()
        .fill(t.card_strip.color32())
        .corner_radius(theme::radius(t.radius_md))
        .inner_margin(egui::Margin::symmetric(
            crate::theme::margin_px(t.space_3),
            crate::theme::margin_px(t.space_1),
        ))
        .show(ui, |ui| {
            ui.set_min_height(t.size_card_strip - 2.0 * t.space_1);
            let small_font = |accent: bool| {
                theme::font(&theme::TypeToken {
                    semibold: accent,
                    ..t.type_small
                })
            };
            let small = |ui: &mut Ui, key: strings::Key<'_>, accent: bool| {
                let colour = if accent { t.accent } else { t.text_primary };
                let b = Button::new(
                    RichText::new(strings::text(key))
                        .font(small_font(accent))
                        .color(colour.color32()),
                )
                .fill(theme::NONE)
                .stroke(theme::stroke(0.0, t.border_default))
                .corner_radius(theme::radius(t.radius_sm))
                .min_size(Vec2::new(0.0, t.size_control_inline));
                let r = ui.add(b);
                crate::command_bar::state_overlay(ui, &t, &r, true, t.radius_sm);
                r
            };
            // Apply, Cancel and Show from the right.
            let mut buttons = |ui: &mut Ui| {
                ui.spacing_mut().item_spacing.x = t.space_1;
                if small(ui, key!("preview-show"), false).clicked() {
                    events.push(Event::Action("preview.show", json!({ "on": true })));
                }
                if small(ui, key!("preview-cancel"), false).clicked() {
                    events.push(Event::Action("preview.cancel", json!({})));
                }
                let blocked = card.preview.refusal_words();
                let apply = ui.add_enabled_ui(blocked.is_none(), |ui| small(ui, key!("preview-apply"), true));
                let apply = match blocked {
                    Some(reason) => apply.inner.disabled_tip(&reason),
                    None => apply.inner,
                };
                if apply.clicked() {
                    events.push(Event::Action(apply_action(&card.origin), Value::Null));
                }
            };
            // The eye icon, then the text in `room`: whole, or without "Preview open:", for which the eye
            // stands, in at most two lines, cut with an ellipsis and whole in the tooltip.
            let label = |ui: &mut Ui, shown: &str| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(t.icon_sm), Sense::hover());
                icons::paint(
                    ui.painter(),
                    IconId::eye,
                    r,
                    t.text_secondary.color32(),
                    t.icon_stroke,
                );
                let room = ui.available_width().max(0.0);
                let mut job = egui::text::LayoutJob::single_section(
                    shown.to_owned(),
                    egui::TextFormat::simple(theme::font(&t.type_small), t.text_primary.color32()),
                );
                job.wrap = egui::text::TextWrapping {
                    max_width: room,
                    max_rows: 2,
                    break_anywhere: false,
                    overflow_character: Some('…'),
                };
                let galley = ui.painter().layout_job(job);
                let cut = galley.elided || shown != text.as_str();
                let response = ui.add(egui::Label::new(galley).selectable(false));
                let response = if cut { response.tip(&text) } else { response };
                let live = text.clone();
                ui.ctx().accesskit_node_builder(response.id, |n| {
                    n.set_live(egui::accesskit::Live::Polite);
                    n.set_value(live);
                });
            };
            // One line while the whole text fits beside the buttons; else (a 280-px Properties panel left
            // "Preview o…") the text takes the strip's width on its own line and the buttons go under it, right-aligned.
            let width = |s: &str, accent: bool| {
                ui.painter()
                    .layout_no_wrap(s.to_owned(), small_font(accent), t.text_primary.color32())
                    .size()
                    .x
            };
            let pad = 2.0 * ui.spacing().button_padding.x;
            let buttons_w = width(strings::text(key!("preview-apply")), true)
                + width(strings::text(key!("preview-cancel")), false)
                + width(strings::text(key!("preview-show")), false)
                + 3.0 * pad
                + 2.0 * t.space_1;
            let one_line =
                t.icon_sm + width(&text, false) + buttons_w + 2.0 * t.space_2 <= ui.available_width();
            if one_line {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = t.space_2;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        buttons(ui);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| label(ui, &text));
                    });
                });
            } else {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = t.space_2;
                    label(ui, line);
                });
                if buttons_w <= ui.available_width() {
                    let size = Vec2::new(ui.available_width(), t.size_control_inline);
                    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| buttons(ui));
                } else {
                    // Narrower than the three buttons (a large UI scale): they wrap rather than run out of the pane.
                    ui.horizontal_wrapped(|ui| buttons(ui));
                }
            }
        });
    true
}

/// The "Preview open" strip of a bulk command's card ([`card_strip`]: Update… of the Libraries pane, Delete of a page)
/// in the pane where such an action starts, inset `space.4` like the pane's tool line, so a person who never looks at
/// the Preview tab can apply or cancel there. Nothing for another card or none.
pub(crate) fn bulk_strip(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let Some(card) = shell
        .property_grid()
        .card()
        .filter(|c| matches!(c.origin, CardOrigin::Bulk { .. }))
    else {
        return;
    };
    let line = format!(
        "{} · {}",
        card.command(),
        shell.preview_summary().unwrap_or_default()
    );
    let t = tokens(ui);
    let pad = theme::margin_px(t.space_4);
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: pad,
            right: pad,
            top: 0,
            bottom: theme::margin_px(t.space_2),
        })
        .show(ui, |ui| card_strip(ui, shell, &line, events));
}

/// A collapsible section header in the style of the property categories (doc 16a §6.8, §6.23): `size.row` high, a
/// chevron, the title in `type.small` SemiBold `color.text.secondary`, and a count badge. A button node named by the
/// title with its expanded state. A section that lists no items has no count. Returns whether the section is open.
pub(crate) fn section_header(
    ui: &mut Ui,
    id: egui::Id,
    title: &str,
    count: Option<usize>,
    default_open: bool,
) -> bool {
    let t = tokens(ui);
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(default_open);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, t.size_row), Sense::click());
    if response.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    // The accessible name carries the count the badge paints ("Tags (11)").
    let name = count.map_or_else(
        || title.to_owned(),
        |count| strings::format(key!("name-with-count"), &[title, &count.to_string()]),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    ui.ctx()
        .accesskit_node_builder(response.id, |n| n.set_expanded(open));
    crate::command_bar::state_overlay(ui, &t, &response, true, t.radius_sm);
    let painter = ui.painter();
    let chevron = if open {
        IconId::chevron_down
    } else {
        IconId::chevron_right
    };
    let c = egui::Rect::from_min_size(
        egui::pos2(rect.left() + t.space_1, rect.center().y - t.icon_sm / 2.0),
        Vec2::splat(t.icon_sm),
    );
    icons::paint(painter, chevron, c, t.text_secondary.color32(), t.icon_stroke);
    let font = theme::font(&theme::TypeToken {
        semibold: true,
        ..t.type_small
    });
    let galley = painter.layout_no_wrap(title.to_owned(), font, t.text_secondary.color32());
    let tx = c.right() + t.space_icon;
    let text_w = galley.size().x;
    painter.galley(
        egui::pos2(tx, rect.center().y - galley.size().y / 2.0),
        galley,
        t.text_secondary.color32(),
    );
    // The count badge after the title.
    let badge_rect = egui::Rect::from_min_max(
        egui::pos2(tx + text_w + t.space_2, rect.top()),
        rect.right_bottom(),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(badge_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    // Within the panel's own clip too, so a header scrolled out of a panel paints no badge over the bar.
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    if let Some(count) = count {
        count_badge(&mut child, count);
    }
    open
}

/// The way out of a floating overlay, one behaviour for every overlay of the window: a backdrop over the
/// whole window under it catches a click beside the overlay, which is `ui.dismiss` as Escape is (but only closes a
/// list open in the overlay), so the click reaches nothing under it. `dim` paints it in `color.backdrop` (the
/// browser), else it is clear. Called in each frame the overlay is drawn; the overlay itself stands in
/// [`egui::Order::Foreground`], above the backdrop.
pub(crate) fn overlay_backdrop(ctx: &egui::Context, id: egui::Id, dim: bool, events: &mut Vec<Event>) {
    let t = theme::current(ctx);
    let rect = ctx.content_rect();
    let shown = egui::Area::new(id.with("backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            // A click target the keyboard never reaches (Escape is its key), so it is no node to name.
            let (_, response) = ui.allocate_exact_size(rect.size(), Sense::CLICK);
            if dim {
                ui.painter()
                    .rect_filled(rect, theme::SQUARE, t.backdrop.color32());
            }
            response
        });
    // Above every other middle-order area (the HUD, the zoom control), so a click beside the overlay closes it. A
    // click beside an open list of the overlay (a form's Type) closes the list only, which the list does itself.
    ctx.move_to_top(shown.response.layer_id);
    let list_open = egui::Popup::is_any_open(ctx);
    if (shown.inner.clicked() || shown.inner.secondary_clicked()) && !list_open {
        events.push(Event::Action("ui.dismiss", json!({})));
    }
}

/// The title row of a floating overlay: its title in `type.title` at the left, [`close_button`] at the right.
pub(crate) fn overlay_title(ui: &mut Ui, title: &str, shell: &ShellModel, events: &mut Vec<Event>) {
    let t = tokens(ui);
    ui.horizontal(|ui| {
        ui.label(crate::components::title(&t, title));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            close_button(ui, shell, events);
        });
    });
}

/// The close button of a floating overlay: the 24-px X icon button named "Close", its tooltip with the key
/// of `ui.dismiss` ("Close (Esc)"); a click is `ui.dismiss`.
pub(crate) fn close_button(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let name = strings::text(key!("dialog-close"));
    let key = ew_viewmodel::actions::find("ui.dismiss")
        .map(|m| ew_viewmodel::keymap::short_display(&shell.shortcut_text(m)))
        .unwrap_or_default();
    let tip = if key.is_empty() {
        name.to_owned()
    } else {
        strings::format(key!("name-with-key"), &[name, &key])
    };
    if icon_toggle_tip(ui, IconId::x, name, &tip, None, None).clicked() {
        events.push(Event::Action("ui.dismiss", json!({})));
    }
}

/// A text of the document that commits on Enter or focus loss, never per keystroke (M25-p3#4): the typing stays in
/// the field until then. `allow_empty` false keeps the previous text when the field is left empty, so a designation
/// can be cleared and retyped.
pub(crate) fn committed_text(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    name: &str,
    caption: Option<&str>,
    value: &mut String,
    width: f32,
    allow_empty: bool,
) -> bool {
    let id = ui.make_persistent_id(salt);
    let (source, mut buffer) = ui
        .data_mut(|d| d.get_temp::<(String, String)>(id))
        .filter(|(source, _)| source == value)
        .unwrap_or_else(|| (value.clone(), value.clone()));
    let caption = caption.map(|c| ui.label(c));
    let mut response = ui.add(
        egui::TextEdit::singleline(&mut buffer)
            .id(id.with("input"))
            .desired_width(width),
    );
    if let Some(caption) = caption {
        response = response.labelled_by(caption.id);
    }
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::TextInput, ui.is_enabled(), name);
        info.current_text_value = Some(buffer.clone());
        info
    });
    // M25-p5#2 (doc 16a §6.8): Escape cancels the entry; it is the field's, so the tool stays.
    let escape = response.lost_focus() && cancelled(ui);
    let commit =
        response.lost_focus() && !escape && buffer != *value && (allow_empty || !buffer.trim().is_empty());
    if response.lost_focus() && !commit {
        buffer.clone_from(value);
    }
    ui.data_mut(|d| d.insert_temp(id, (source, buffer.clone())));
    if commit {
        *value = buffer;
    }
    commit
}

/// How the person left a field opened in place ([`field_in_place`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LeftBy {
    /// Enter.
    Enter,
    /// Tab.
    Tab,
    /// A click elsewhere.
    Click,
}

/// What a field opened in place gives when it closes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum InPlace {
    /// What was typed, to be taken.
    Take(String, LeftBy),
    /// Nothing: left with Escape, or by a click with the value as it was.
    Cancel,
}

/// A field opened in place on `value` (a name in a list, a cell of the rack): it takes the focus as it opens, keeps what
/// is typed, and gives it when it is left, by Enter, Tab or a click elsewhere; Escape cancels. `field` draws the text
/// field with the ID it is given, named `name`. While a refusal of `value` shows (`refused`), a click elsewhere with
/// the text as it was refused leaves the field open: the click may be on what the refusal proposes.
pub(crate) fn field_in_place(
    ui: &mut Ui,
    id: egui::Id,
    name: &str,
    value: &str,
    refused: bool,
    field: impl FnOnce(&mut Ui, &mut String, egui::Id) -> Response,
) -> Option<InPlace> {
    let (typed, started) = (id.with("typed"), id.with("started"));
    let mut text = ui
        .data(|d| d.get_temp::<String>(typed))
        .unwrap_or_else(|| value.to_owned());
    let response = field(ui, &mut text, id.with("edit"));
    // Every focusable node has a name (ADR-0014 amendment 2).
    ui.ctx()
        .accesskit_node_builder(response.id, |n| n.set_label(name));
    if !ui.data(|d| d.get_temp::<bool>(started)).unwrap_or(false) {
        response.request_focus();
        ui.data_mut(|d| d.insert_temp(started, true));
    }
    let key = |key| ui.input(|i| i.key_pressed(key));
    // Open without the focus (a refusal, then a click elsewhere) it still takes Escape.
    let left = if key(egui::Key::Escape) || (response.lost_focus() && cancelled(ui)) {
        Some(InPlace::Cancel)
    } else if !response.lost_focus() {
        None
    } else if key(egui::Key::Enter) {
        Some(InPlace::Take(text.clone(), LeftBy::Enter))
    } else if key(egui::Key::Tab) {
        Some(InPlace::Take(text.clone(), LeftBy::Tab))
    } else if text != value {
        Some(InPlace::Take(text.clone(), LeftBy::Click))
    } else {
        (!refused).then_some(InPlace::Cancel)
    };
    ui.data_mut(|d| {
        if left.is_some() {
            d.remove::<String>(typed);
            d.remove::<bool>(started);
        } else {
            d.insert_temp(typed, text);
        }
    });
    left
}

/// A text field that keeps what is typed and gives it once, trimmed, when the field is left with another text than
/// `value`: by Enter, Tab or a click anywhere. `edit` gives the field its width and its look. A click elsewhere has taken
/// the focus before the field is drawn, so what was typed is read whether the field still has the focus or not. Left with
/// Escape it gives nothing.
pub(crate) fn text_when_left(
    ui: &mut Ui,
    id: egui::Id,
    value: &str,
    edit: impl FnOnce(egui::TextEdit<'_>) -> egui::TextEdit<'_>,
) -> (Response, Option<String>) {
    let mut text = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| value.to_owned());
    let response = ui.add(edit(egui::TextEdit::singleline(&mut text).id(id)));
    if response.changed() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    // The press of a click elsewhere leaves it: egui gives the keys up at the release, after a press on the page has
    // placed what floats there.
    let pressed_off = response.has_focus()
        && ui.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !response.rect.contains(p))
        });
    if pressed_off {
        response.surrender_focus();
    } else if response.has_focus() {
        return (response, None);
    }
    ui.data_mut(|d| d.remove::<String>(id));
    let left = pressed_off || (response.lost_focus() && !cancelled(ui));
    let text = text.trim();
    let sent = (left && text != value).then(|| text.to_owned());
    (response, sent)
}

/// Whether the field that lost the focus this frame lost it to Escape, which then is the field's and goes no further
/// (doc 16a §6.8: Escape cancels).
pub(crate) fn cancelled(ui: &Ui) -> bool {
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        || crate::focus::escape_pressed(ui.ctx())
}

/// A grid's cursor cell (doc 16a §6.21): a `focus_width` `color.table.cursor` ring inside `cell` while the grid has the
/// keyboard, a `border_width` `color.table.cursor_idle` ring otherwise; square, so that it never reads as the cell's
/// editor ([`paint_cell_editor`]). Every grid of the window draws its cursor cell with it.
pub(crate) fn paint_cursor_cell(painter: &egui::Painter, t: &Tokens, cell: egui::Rect, focused: bool) {
    let ring = if focused {
        theme::stroke(t.focus_width, t.table_cursor)
    } else {
        theme::stroke(t.border_width, t.table_cursor_idle)
    };
    painter.rect_stroke(cell, theme::SQUARE, ring, egui::StrokeKind::Inside);
}

/// A grid's cell editor in `cell` (doc 16a §6.21 "Editing"): inset `space.1`, the panel fill, a 1-px accent border and a
/// 1-px accent ring outside it, `radius.sm`. Returns the room of its text: from `text_left`, the x where the cell's text
/// stands at rest (each grid's own margin), so that the text does not move when the cell goes into edit, to `space.4`
/// before the cell's right edge. Every grid of the window draws its cell editor with it: the data grids, the station
/// view's channel table and Properties.
pub(crate) fn paint_cell_editor(
    painter: &egui::Painter,
    t: &Tokens,
    cell: egui::Rect,
    text_left: f32,
) -> egui::Rect {
    let frame = cell.shrink(t.space_1);
    let r = theme::radius(t.radius_sm);
    painter.rect_filled(frame, r, t.surface_panel.color32());
    let edge = theme::stroke(t.border_width, t.accent);
    painter.rect_stroke(frame, r, edge, egui::StrokeKind::Inside);
    painter.rect_stroke(frame, r, edge, egui::StrokeKind::Outside);
    let room = frame.shrink2(egui::vec2(t.space_4 - t.space_1, 0.0));
    egui::Rect::from_min_max(
        egui::pos2(text_left.clamp(frame.left(), room.right()), room.top()),
        room.max,
    )
}

#[cfg(test)]
mod tests {
    use super::{Kind, TIP_MAX_LINES, button_look, tip_galley};
    use crate::theme::{Density, Theme, contrast, tokens};

    /// An entry row with row actions `actions_width` wide and a meta column `meta_width` wide.
    fn entry<'a>(meta: Option<&'a str>, meta_width: f32) -> super::EntryRow<'a> {
        super::EntryRow {
            id: egui::Id::unique("entry"),
            lead: super::EntryLead::Icon(crate::icons::IconId::file),
            name: "Plant",
            line: "C:/projects/plant",
            path: true,
            meta,
            meta_width,
            cursor: true,
            focus: false,
            place: (1, 1),
            tip: String::new(),
            refusal: None,
            actions_width: 60.0,
            actions_always: false,
        }
    }

    /// Paints the entry row once with `events`, giving back whether the row was clicked and its actions' room.
    fn entry_pass(
        ctx: &egui::Context,
        row: &super::EntryRow<'_>,
        events: Vec<egui::Event>,
    ) -> (bool, egui::Rect) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 400.0),
            )),
            events,
            ..Default::default()
        };
        let mut seen = (false, egui::Rect::NOTHING);
        let mut out = ctx.run_ui(input, |ui| {
            let mut room = egui::Rect::NOTHING;
            let r = super::entry_row(ui, row, |ui| room = ui.max_rect());
            seen = (r.clicked(), room);
        });
        out.textures_delta.clear();
        seen
    }

    /// A click on the row actions' room (beside or between its buttons) is not the row's: pressing a recent project's
    /// remove button on the start page took it out of the list and opened it as well.
    #[test]
    fn a_click_on_an_entry_rows_actions_does_not_open_the_row() {
        let ctx = egui::Context::default();
        let row = entry(Some("Today"), 0.0);
        let (_, room) = entry_pass(&ctx, &row, Vec::new());
        assert!(room.is_positive());
        let at = egui::pos2(room.center().x, room.top() + 2.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = entry_pass(&ctx, &row, vec![egui::Event::PointerMoved(at)]);
        let _ = entry_pass(&ctx, &row, vec![button(true)]);
        let (clicked, _) = entry_pass(&ctx, &row, vec![button(false)]);
        assert!(!clicked, "a click on the actions opened the row");
        // A click on the name still opens it.
        let name = egui::pos2(room.left() - 100.0, room.center().y);
        let at_name = |pressed| egui::Event::PointerButton {
            pos: name,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = entry_pass(&ctx, &row, vec![egui::Event::PointerMoved(name)]);
        let _ = entry_pass(&ctx, &row, vec![at_name(true)]);
        let (clicked, _) = entry_pass(&ctx, &row, vec![at_name(false)]);
        assert!(clicked, "a click on the name did not open the row");
    }

    /// With a fixed meta column the actions stand in one column whatever the day each row shows.
    #[test]
    fn entry_rows_with_a_fixed_meta_column_keep_their_actions_in_one_column() {
        let ctx = egui::Context::default();
        let (_, short) = entry_pass(&ctx, &entry(Some("Today"), 160.0), Vec::new());
        let (_, long) = entry_pass(&ctx, &entry(Some("12 September 2026"), 160.0), Vec::new());
        let (_, none) = entry_pass(&ctx, &entry(None, 160.0), Vec::new());
        assert_eq!(short, long);
        assert_eq!(short, none);
        let (_, fitted) = entry_pass(&ctx, &entry(Some("Today"), 0.0), Vec::new());
        assert!(fitted.right() > short.right());
    }

    /// A section header scrolled above its panel paints nothing outside the panel, its count badge
    /// included, which painted over the editor's command bar.
    #[test]
    fn a_section_headers_count_badge_stays_inside_its_panel() {
        let ctx = egui::Context::default();
        let panel = egui::Rect::from_min_size(egui::pos2(0.0, 100.0), egui::vec2(300.0, 200.0));
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 400.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            ui.set_clip_rect(panel);
            let above = egui::Rect::from_min_size(egui::pos2(0.0, 20.0), egui::vec2(300.0, 40.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(above));
            super::section_header(
                &mut child,
                egui::Id::unique("graphics"),
                "Graphics",
                Some(11),
                true,
            );
        });
        out.textures_delta.clear();
        assert!(!out.shapes.is_empty());
        for s in &out.shapes {
            assert!(
                s.clip_rect.is_negative() || panel.contains_rect(s.clip_rect),
                "{:?} paints outside {panel:?}",
                s.clip_rect
            );
        }
    }

    /// A tooltip is at most `size.tooltip.max` wide and [`TIP_MAX_LINES`] lines; a longer
    /// text ends in "…", a short one is shown whole.
    #[test]
    fn a_long_tooltip_is_cut_to_eight_lines_ending_in_an_ellipsis() {
        let t = tokens(Theme::Light, Density::Comfortable);
        let ctx = egui::Context::default();
        let long = "member CP -X1032:1:a has role Pe; the defined type M applies; ".repeat(40);
        let mut seen = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let g = tip_galley(ui, &t, &long);
            let short = tip_galley(ui, &t, "Wire");
            seen = Some((
                g.rows.len(),
                g.elided,
                g.rows.last().and_then(|r| r.glyphs.last()).map(|c| c.chr) == Some('…'),
                g.size().x,
                short.text().to_owned(),
                short.elided,
            ));
        });
        // The font atlas the pass built is never uploaded here.
        out.textures_delta.clear();
        let (rows, elided, ellipsis, width, short, short_elided) = seen.expect("a pass ran");
        assert_eq!(rows, TIP_MAX_LINES);
        assert!(elided && ellipsis, "the cut text ends in …");
        assert!(width <= t.size_tooltip_max + 0.5, "{width}");
        assert_eq!((short.as_str(), short_elided), ("Wire", false));
    }

    /// A disabled Primary draws as a Secondary (panel fill, default border) with the disabled text
    /// colour, in light and dark; enabled it keeps the accent fill.
    #[test]
    fn a_disabled_primary_draws_as_a_secondary_with_the_disabled_text() {
        for theme in [Theme::Light, Theme::Dark] {
            let t = tokens(theme, Density::Comfortable);
            let (fill, text, border, _) = button_look(&t, Kind::Primary, false);
            assert_eq!(fill, t.surface_panel, "{theme:?}");
            assert_eq!(text, t.text_disabled, "{theme:?}");
            assert_eq!(border, Some(t.border_default), "{theme:?}");
            let (fill, text, border, _) = button_look(&t, Kind::Primary, true);
            assert_eq!(
                (fill, text, border),
                (t.accent, t.text_on_accent, None),
                "{theme:?}"
            );
            // Disabled controls are exempt from WCAG; the label still stands apart from its fill.
            assert!(contrast(t.text_disabled, t.surface_panel) >= 2.0, "{theme:?}");
        }
    }
}
