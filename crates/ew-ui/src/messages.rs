// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The message panel's own parts of the navigator pane (restyled to
//! doc 16a §6.24): the compact single-row toolbar with scheme/migration toggle, interactive severity and state filter
//! pills, inline filter, view toggle and check button; the side-by-side right inspector with target jump bar, quick-fix
//! options, rule guidance and waiver footer; and the severity icon and word of the finding rows (FR-UI-025).
//!
//! **Icons.** Error `circle-x` in `color.error`, warning `alert-triangle` in `color.warning.icon`, info `info-circle`
//! in `color.accent` (doc 16a §6.24), at `size.severity_icon`: three distinct shapes. A pending row draws its icon,
//! word and title in `color.text.tertiary` and carries the "Pending" status badge, so no state rests on colour alone.
//!
//! **Accessibility.** The toolbar carries one `Label` node named by the as-built sentence (`<scheme> · E 1 · W 2 · I 0 ·
//! waived 0 · pending 1`), a polite live region; each interactive filter pill is a toggled `Button`; the inspector is a
//! `Group` named "Message details".

use crate::components::{self, Badge, Kind};
use crate::icons::{self, IconId};
use crate::theme::{self, Rgba, Tokens};
use egui::{Color32, RichText, Sense, Ui, Vec2};
use ew_viewmodel::ew_api::checks::Severity as ApiSeverity;
use ew_viewmodel::key;
use ew_viewmodel::navigators::{NavKind, NavView};
use ew_viewmodel::shell::CardOrigin;
use ew_viewmodel::shell::{FindingLook, ShellModel};
use ew_viewmodel::strings;
use serde_json::{Value, json};

use crate::app::Event;
use crate::components::Tip as _;

/// A severity as the window draws it (doc 16a §6.24): a finding's, or `pending` (the Properties header's pending
/// chip).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Severity {
    Error,
    Warning,
    Info,
    Pending,
}

impl Severity {
    /// How a finding of severity `s` is drawn.
    pub(crate) fn of(s: ew_viewmodel::ew_api::checks::Severity) -> Severity {
        use ew_viewmodel::ew_api::checks::Severity as S;
        match s {
            S::Error => Severity::Error,
            S::Warning => Severity::Warning,
            S::Info => Severity::Info,
        }
    }

    /// The colour of its icon: error, the warning icon colour, info (the accent).
    pub(crate) fn icon_colour(self, t: &Tokens) -> Rgba {
        match self {
            Severity::Error => t.error,
            Severity::Warning => t.warning_icon,
            Severity::Info | Severity::Pending => t.info,
        }
    }

    /// The colour of its word: `color.error`, `color.warning` (the text tone), `color.accent`.
    fn word_colour(self, t: &Tokens) -> Rgba {
        match self {
            Severity::Error => t.error,
            Severity::Warning => t.warning,
            Severity::Info | Severity::Pending => t.info,
        }
    }

    /// Its icon (doc 16a §6.24): `circle-x`, `alert-triangle`, `info-circle`; the Properties header's pending chip
    /// `pencil`, as the pending badge.
    pub(crate) fn icon(self) -> IconId {
        match self {
            Severity::Error => IconId::circle_x,
            Severity::Warning => IconId::alert_triangle,
            Severity::Pending => IconId::pencil,
            Severity::Info => IconId::info_circle,
        }
    }

    /// The word of a finding row ("Error", "Warning", "Info").
    pub(crate) fn word(self) -> &'static str {
        strings::text(match self {
            Severity::Error => key!("severity-error"),
            Severity::Warning => key!("severity-warning"),
            Severity::Info | Severity::Pending => key!("severity-info"),
        })
    }

    /// The fill and the text colour of its count badge: its subtle fill and its text tone.
    pub(crate) fn count_colours(self, t: &Tokens) -> (Rgba, Rgba) {
        match self {
            Severity::Error => (t.error_subtle, t.error),
            Severity::Warning => (t.warning_subtle, t.warning),
            Severity::Pending => (t.surface_sunken, t.text_secondary),
            Severity::Info => (t.info_subtle, t.info),
        }
    }
}

/// The colour of a finding row's icon: the severity's token, the tertiary text while it is pending (doc 16a §6.24).
pub(crate) fn icon_colour(ui: &Ui, look: FindingLook) -> Color32 {
    colour_of(&theme::current(ui.ctx()), look)
}

/// The colour rule of [`icon_colour`] over a theme's tokens: the severity's icon colour, the tertiary text while
/// pending.
fn colour_of(t: &Tokens, look: FindingLook) -> Color32 {
    if look.pending {
        return t.text_tertiary.color32();
    }
    Severity::of(look.severity).icon_colour(t).color32()
}

/// The colour of a severity word: the severity's word colour; the tertiary text while pending.
fn word_colour(t: &Tokens, look: FindingLook) -> Rgba {
    if look.pending {
        return t.text_tertiary;
    }
    Severity::of(look.severity).word_colour(t)
}

/// Paints a severity icon of `size.severity_icon` in its colour (doc 16a §6.24).
pub(crate) fn severity_icon(ui: &mut Ui, look: FindingLook) {
    let t = theme::current(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(t.size_severity_icon), Sense::hover());
    let colour = icon_colour(ui, look);
    icons::paint(
        ui.painter(),
        Severity::of(look.severity).icon(),
        rect,
        colour,
        t.icon_stroke,
    );
}

/// A finding row's severity: the icon, then the word in `type.small` SemiBold in the severity's text colour (doc 16a
/// §5.7's severity cell). The row's accessible name already carries the word, so this paints no node.
pub(crate) fn severity_cell(ui: &mut Ui, look: FindingLook) {
    let t = theme::current(ui.ctx());
    severity_icon(ui, look);
    let font = theme::font(&theme::TypeToken {
        semibold: true,
        ..t.type_small
    });
    let colour = word_colour(&t, look).color32();
    let galley = ui
        .painter()
        .layout_no_wrap(Severity::of(look.severity).word().to_owned(), font, colour);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x, t.size_severity_icon), Sense::hover());
    ui.painter().galley(
        egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        colour,
    );
}

/// The status badge of a finding row's badge word (doc 16a §6.24): `pending`, `waived` and `fix`; `None` for the
/// others (the severity word, which the severity cell paints).
pub(crate) fn finding_badge(word: &str) -> Option<Badge> {
    match word {
        "pending" => Some(Badge::Pending),
        "waived" => Some(Badge::Waived),
        "fix" => Some(Badge::Fix),
        _ => None,
    }
}

/// An interactive severity filter pill in the Messages toolbar: at rest (when no severity filter is active) it shows
/// its subtle semantic fill; when active in the filter set it shows a 1-px semantic stroke and SemiBold count; when
/// other severities are active it dims to `surface.panel` with `border.subtle` and `text.tertiary`.
fn filter_severity_pill(
    ui: &mut Ui,
    t: &Tokens,
    shell: &ShellModel,
    (ui_sev, api_sev, count, tip_key): (Severity, ApiSeverity, usize, strings::Key<'_>),
    events: &mut Vec<Event>,
) {
    let sevs = shell.messages_severity_filter();
    let any_sev_active = !sevs.is_empty();
    let active = sevs.contains(&api_sev);
    let (subtle_fill, sem_text) = ui_sev.count_colours(t);
    let dimmed = any_sev_active && !active;
    let fill = if dimmed { t.surface_panel } else { subtle_fill };
    let text_col = if dimmed { t.text_tertiary } else { sem_text };
    let icon_col = if dimmed {
        t.text_tertiary
    } else {
        ui_sev.icon_colour(t)
    };
    let font = theme::font(&theme::TypeToken {
        semibold: active,
        ..t.type_caption
    });
    let galley = ui
        .painter()
        .layout_no_wrap(count.to_string(), font, text_col.color32());
    let icon = t.type_caption.size + t.space_1;
    let size = Vec2::new(
        t.space_2 + icon + t.space_1 + galley.size().x + t.space_2,
        t.size_badge,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let pill_name = count_words(ui_sev, count);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &pill_name));
    ui.ctx().accesskit_node_builder(response.id, |n| {
        n.set_toggled(egui::accesskit::Toggled::from(active));
    });
    let painter = ui.painter();
    painter.rect_filled(rect, theme::radius(t.radius_pill), fill.color32());
    if active {
        painter.rect_stroke(
            rect,
            theme::radius(t.radius_pill),
            theme::stroke(t.border_width, sem_text),
            egui::StrokeKind::Inside,
        );
    } else if dimmed {
        painter.rect_stroke(
            rect,
            theme::radius(t.radius_pill),
            theme::stroke(t.border_width, t.border_subtle),
            egui::StrokeKind::Inside,
        );
    }
    crate::command_bar::state_overlay(ui, t, &response, true, t.radius_pill);
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + t.space_2 + icon / 2.0, rect.center().y),
        Vec2::splat(icon),
    );
    icons::paint(
        painter,
        ui_sev.icon(),
        icon_rect,
        icon_col.color32(),
        t.icon_stroke,
    );
    painter.galley(
        egui::pos2(
            icon_rect.right() + t.space_1,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        text_col.color32(),
    );
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .tip(strings::text(tip_key));
    if response.clicked() {
        events.push(Event::Action(
            "messages.filter",
            json!({ "severity": api_sev.name() }),
        ));
    }
}

/// An interactive or informational state pill (`Waived n` or `Pending n`) in the Messages toolbar.
fn state_pill(
    ui: &mut Ui,
    t: &Tokens,
    icon: IconId,
    label: &str,
    active: bool,
    interactive: bool,
    tip: &str,
) -> egui::Response {
    let fill = if active { t.accent_subtle } else { t.surface_sunken };
    let text_col = if active {
        t.accent
    } else if interactive {
        t.text_secondary
    } else {
        t.text_tertiary
    };
    let font = theme::font(&theme::TypeToken {
        semibold: active,
        ..t.type_caption
    });
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, text_col.color32());
    let icon_size = t.type_caption.size + t.space_1;
    let size = Vec2::new(
        t.space_2 + icon_size + t.space_1 + galley.size().x + t.space_2,
        t.size_badge,
    );
    let sense = if interactive {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let name = label.to_owned();
    response.widget_info(|| {
        if interactive {
            egui::WidgetInfo::labeled(egui::Role::Button, true, &name)
        } else {
            egui::WidgetInfo::labeled(egui::Role::Label, true, &name)
        }
    });
    if interactive {
        ui.ctx().accesskit_node_builder(response.id, |n| {
            n.set_toggled(egui::accesskit::Toggled::from(active));
        });
    }
    let painter = ui.painter();
    painter.rect_filled(rect, theme::radius(t.radius_pill), fill.color32());
    let stroke_col = if active { t.accent } else { t.border_subtle };
    painter.rect_stroke(
        rect,
        theme::radius(t.radius_pill),
        theme::stroke(t.border_width, stroke_col),
        egui::StrokeKind::Inside,
    );
    if interactive {
        crate::command_bar::state_overlay(ui, t, &response, true, t.radius_pill);
    }
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + t.space_2 + icon_size / 2.0, rect.center().y),
        Vec2::splat(icon_size),
    );
    icons::paint(painter, icon, icon_rect, text_col.color32(), t.icon_stroke);
    painter.galley(
        egui::pos2(
            icon_rect.right() + t.space_1,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        text_col.color32(),
    );
    let response = if interactive {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    response.tip(tip)
}

/// The single-row Messages toolbar (`size.panel_header` = 32 px): scheme or migration toggle, interactive severity and
/// waived filter pills, pending tooltip pill, and right-aligned filter field, Flat|Tree toggle and Check project button.
/// Preserves the `Live::Polite` `Label` node named by `key!("messages-header")`.
pub(crate) fn toolbar(ui: &mut Ui, shell: &ShellModel, filter: &mut String, events: &mut Vec<Event>) {
    let t = theme::current(ui.ctx());
    let (toolbar_rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(1.0), t.size_panel_header),
        Sense::hover(),
    );
    ui.painter().line_segment(
        [
            egui::pos2(toolbar_rect.left(), toolbar_rect.bottom() - t.border_width * 0.5),
            egui::pos2(toolbar_rect.right(), toolbar_rect.bottom() - t.border_width * 0.5),
        ],
        theme::stroke(t.border_width, t.border_subtle),
    );
    let counts = shell.messages_counts();
    if let Some(c) = counts {
        let scheme = shell.messages_scheme().unwrap_or_default();
        let line = strings::format(
            key!("messages-header"),
            &[
                scheme,
                &c.errors.to_string(),
                &c.warnings.to_string(),
                &c.infos.to_string(),
                &c.waived.to_string(),
                &c.pending.to_string(),
            ],
        );
        // Registered before the interactive pills so hover/clicks on pills are never shadowed.
        let id = ui.scope_id().with("messages-header");
        let node = ui.interact(toolbar_rect, id, Sense::hover());
        let name = line.clone();
        node.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
        ui.ctx().accesskit_node_builder(id, |n| {
            n.set_live(egui::accesskit::Live::Polite);
            n.set_value(line);
        });
    }
    let inner = toolbar_rect.shrink2(Vec2::new(t.space_4, 0.0));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.set_min_size(inner.size());
            ui.spacing_mut().item_spacing.x = t.space_2;
            let scheme = shell.messages_scheme().unwrap_or_default();
            if shell.messages_offers_migration() {
                let migration = shell.messages_shows_migration();
                let choices = [
                    (
                        shell.messages_project_scheme().unwrap_or_default(),
                        !migration,
                        false,
                    ),
                    (strings::text(key!("messages-scheme-migration")), migration, true),
                ];
                for (label, chosen, on) in choices {
                    let text = RichText::new(label).font(theme::font(&t.type_small));
                    if ui.selectable_label(chosen, text).clicked() && !chosen {
                        events.push(Event::Action("messages.migration", json!({ "on": on })));
                    }
                }
            } else {
                let galley = ui.painter().layout_no_wrap(
                    scheme.to_owned(),
                    theme::font(&t.type_small),
                    t.text_secondary.color32(),
                );
                let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(rect.min, galley, t.text_secondary.color32());
            }
            // 1 x 16 px vertical divider.
            let (sep, _) = ui.allocate_exact_size(Vec2::new(t.border_width, t.icon_sm), Sense::hover());
            ui.painter().rect_filled(sep, 0.0, t.border_subtle.color32());
            if let Some(c) = counts {
                filter_severity_pill(
                    ui,
                    &t,
                    shell,
                    (
                        Severity::Error,
                        ApiSeverity::Error,
                        c.errors,
                        key!("messages-filter-errors-tip"),
                    ),
                    events,
                );
                filter_severity_pill(
                    ui,
                    &t,
                    shell,
                    (
                        Severity::Warning,
                        ApiSeverity::Warning,
                        c.warnings,
                        key!("messages-filter-warnings-tip"),
                    ),
                    events,
                );
                filter_severity_pill(
                    ui,
                    &t,
                    shell,
                    (
                        Severity::Info,
                        ApiSeverity::Info,
                        c.infos,
                        key!("messages-filter-infos-tip"),
                    ),
                    events,
                );
                if c.waived > 0 {
                    let waived = strings::format(key!("messages-header-waived"), &[&c.waived.to_string()]);
                    let waived_on = shell.messages_waived_only();
                    if state_pill(
                        ui,
                        &t,
                        IconId::check,
                        &waived,
                        waived_on,
                        true,
                        strings::text(key!("messages-filter-waived-tip")),
                    )
                    .clicked()
                    {
                        events.push(Event::Action("messages.filter", json!({ "severity": "waived" })));
                    }
                }
                if shell.messages_has_pill_filter()
                    && components::button(
                        ui,
                        Kind::Subtle,
                        strings::text(key!("messages-filter-all")),
                        None,
                        0.0,
                    )
                    .clicked()
                {
                    events.push(Event::Action("messages.filter", json!({ "severity": "all" })));
                }
                if c.pending > 0 {
                    let pending = strings::format(key!("messages-header-pending"), &[&c.pending.to_string()]);
                    state_pill(
                        ui,
                        &t,
                        IconId::pencil,
                        &pending,
                        false,
                        false,
                        strings::text(key!("tip-pending")),
                    );
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = t.space_2;
                if let Some(b) = ew_viewmodel::command_bar::action_button(shell, "messages.check") {
                    let reason = b.reason.as_deref().filter(|_| !b.enabled);
                    if components::button_with_icon(
                        ui,
                        Kind::Subtle,
                        Some(IconId::refresh),
                        b.name(),
                        reason,
                        0.0,
                    )
                    .clicked()
                    {
                        events.push(Event::Action(b.id, Value::Null));
                    }
                }
                let is_flat = shell
                    .nav(NavKind::Messages)
                    .is_some_and(|n| n.view == NavView::Flat);
                let (view_icon, view_tip, next_view) = if is_flat {
                    (IconId::list, strings::text(key!("messages-view-tree")), "tree")
                } else {
                    (
                        IconId::list_details,
                        strings::text(key!("messages-view-flat")),
                        "flat",
                    )
                };
                if components::icon_toggle_tip(ui, view_icon, view_tip, view_tip, None, Some(is_flat))
                    .clicked()
                {
                    events.push(Event::Action(
                        "navigator.view",
                        json!({ "kind": "messages", "view": next_view }),
                    ));
                }
                const WIDE_WINDOW_MIN: f32 = 2400.0;
                let window_w = ui.ctx().content_rect().width();
                let max_w = if window_w >= WIDE_WINDOW_MIN {
                    t.size_chooser_max_width
                } else {
                    t.size_tooltip_max
                };
                let avail = ui.available_width().max(0.0);
                let field_w = if avail >= t.size_dialog_label {
                    avail.min(max_w)
                } else {
                    avail
                };
                if field_w >= 2.0 * t.size_control_inline {
                    let resp = ui
                        .allocate_ui_with_layout(
                            Vec2::new(field_w, t.size_control),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                components::filter_field(
                                    ui,
                                    filter,
                                    strings::text(key!("messages-filter-hint")),
                                )
                            },
                        )
                        .inner;
                    if resp.changed() {
                        events.push(Event::Action(
                            "navigator.filter",
                            json!({ "kind": "messages", "text": filter.as_str() }),
                        ));
                    }
                }
            });
        },
    );
}

/// Computes the left list and right inspector rectangles across `rect` and handles the draggable vertical splitter.
pub(crate) fn split_layout(ui: &mut Ui, rect: egui::Rect) -> (egui::Rect, egui::Rect) {
    use crate::theme::shares::{MESSAGES_DETAIL_MIN, MESSAGES_DETAIL_SHARE};
    let t = theme::current(ui.ctx());
    let splitter_w = t.space_2;
    let min_list_w = t.size_chooser_min_width;
    // Its share of the pane from its least width, as the window grows (doc 16a §2); only the list's least width bounds it.
    let min_w = MESSAGES_DETAIL_MIN.min((rect.width() - min_list_w - splitter_w).max(t.size_dialog_label));
    let max_w = (rect.width() - min_list_w - splitter_w).max(min_w);
    let default_w = (rect.width() * MESSAGES_DETAIL_SHARE).clamp(min_w, max_w);
    let width_id = egui::Id::unique("messages-detail-width");
    let mut detail_w = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(width_id))
        .unwrap_or(default_w)
        .clamp(min_w, max_w);
    let split_x = rect.right() - detail_w - splitter_w;
    let splitter_rect = egui::Rect::from_min_max(
        egui::pos2(split_x, rect.top()),
        egui::pos2(split_x + splitter_w, rect.bottom()),
    );
    let splitter = ui.interact(
        splitter_rect,
        ui.scope_id().with("messages-detail-splitter"),
        Sense::click_and_drag(),
    );
    let resize_name = strings::text(key!("messages-detail-resize"));
    splitter.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, resize_name));
    if splitter.hovered() || splitter.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if splitter.dragged() {
        detail_w = (detail_w - splitter.drag_delta().x).clamp(min_w, max_w);
        ui.ctx().data_mut(|d| d.insert_temp(width_id, detail_w));
    } else if splitter.double_clicked() {
        detail_w = default_w;
        ui.ctx().data_mut(|d| d.insert_temp(width_id, detail_w));
    }
    let split_x = rect.right() - detail_w - splitter_w;
    let line_x = split_x + splitter_w * 0.5;
    let line_colour = if splitter.hovered() || splitter.dragged() {
        t.accent
    } else {
        t.border_subtle
    };
    ui.painter().line_segment(
        [egui::pos2(line_x, rect.top()), egui::pos2(line_x, rect.bottom())],
        theme::stroke(t.border_width, line_colour),
    );
    let left = egui::Rect::from_min_max(rect.min, egui::pos2(split_x, rect.bottom()));
    let right = egui::Rect::from_min_max(egui::pos2(split_x + splitter_w, rect.top()), rect.max);
    (left, right)
}

/// "<n> <Word>" of a severity, singular for one ("1 Warning", "3 Warnings"): a count chip's word. Pending findings say
/// what they are ("2 pending findings"; the tooltip says when they count).
pub(crate) fn count_words(severity: Severity, n: usize) -> String {
    if severity == Severity::Pending {
        return strings::format_count(ew_viewmodel::count_key!("props-findings-pending"), n);
    }
    let words = if n == 1 {
        severity.word()
    } else {
        strings::text(match severity {
            Severity::Error => key!("severity-errors"),
            Severity::Warning => key!("severity-warnings"),
            Severity::Info | Severity::Pending => key!("severity-infos"),
        })
    };
    strings::format(key!("props-findings-count"), &[&n.to_string(), words])
}

/// One chip for `findings.len()` findings of one severity (always one chip per
/// severity): the icon and "<n> <Word(s)>" ("1 Warning", "3 Warnings"), a `Label` node named by that and each
/// "<rule>: <message>", the same lines as the tooltip.
pub(crate) fn severity_count_chip(
    ui: &mut Ui,
    severity: Severity,
    findings: &[(&str, &str)],
) -> egui::Response {
    let word = count_words(severity, findings.len());
    let lines: Vec<String> = findings
        .iter()
        .map(|(rule, message)| strings::format(key!("props-finding-tip"), &[rule, message]))
        .collect();
    let name = strings::format(key!("props-findings-chip"), &[&word, &lines.join("; ")]);
    paint_severity_chip(ui, severity, &word, &name, &chip_tip(severity, &lines))
}

/// A severity chip's tooltip: its findings, one "<rule>: <message>" line each; the Pending chip says first what it
/// counts and that a click opens them in Messages, then lists them.
pub(crate) fn chip_tip(severity: Severity, lines: &[String]) -> String {
    let list = lines.join("\n");
    if severity == Severity::Pending {
        format!(
            "{} {}\n{list}",
            strings::text(key!("tip-pending")),
            strings::text(key!("tip-pending-open"))
        )
    } else {
        list
    }
}

/// Paints a severity chip with `word`, its node named `name`, `tip` as the tooltip.
fn paint_severity_chip(ui: &mut Ui, severity: Severity, word: &str, name: &str, tip: &str) -> egui::Response {
    let t = theme::current(ui.ctx());
    let (fill, text) = severity.count_colours(&t);
    let galley = ui
        .painter()
        .layout_no_wrap(word.to_owned(), theme::font(&t.type_caption), text.color32());
    let icon = t.type_caption.size + t.space_1;
    let size = Vec2::new(
        t.space_2 + icon + t.space_1 + galley.size().x + t.space_2,
        t.size_badge,
    );
    // The Properties header's chip is a button that opens Messages filtered to the record.
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let painter = ui.painter();
    painter.rect_filled(rect, theme::radius(t.radius_sm), fill.color32());
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + t.space_2 + icon / 2.0, rect.center().y),
        Vec2::splat(icon),
    );
    icons::paint(
        painter,
        severity.icon(),
        icon_rect,
        severity.icon_colour(&t).color32(),
        t.icon_stroke,
    );
    painter.galley(
        egui::pos2(
            icon_rect.right() + t.space_1,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        text.color32(),
    );
    response.tip(tip)
}

/// The quick-fix card (doc 16a §6.23): "Quick fix `<rule>`" with its revision and status badge,
/// what the fix changes, Apply and Cancel.
fn fix_card(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let Some(card) = shell.property_grid().card() else {
        return;
    };
    let CardOrigin::QuickFix { rule } = &card.origin else {
        return;
    };
    let title = strings::format(key!("card-title-fix"), &[rule]);
    let summary = ew_viewmodel::properties::fix_line(card);
    let card = crate::components::InlineCard {
        title: &title,
        summary: &summary,
        apply: "navigator.apply",
        strip: true,
    };
    crate::components::inline_card(ui, shell, card, events, |_, _| {});
}

/// Why the action `id` called with `params` is refused now, the shell's answer; `None` while it can run.
fn action_refusal(shell: &ShellModel, id: &str, params: serde_json::Map<String, Value>) -> Option<String> {
    ew_viewmodel::actions::find(id)
        .and_then(|a| ew_viewmodel::actions::enabled_with(a, shell, &params).err())
        .map(|r| strings::render(&r))
}

/// Paints a small semantic severity badge (`Error`, `Warning`, `Info`) with its icon.
fn severity_pill(ui: &mut Ui, t: &Tokens, word: &str) {
    let sev = match word {
        "error" => Severity::Error,
        "warning" => Severity::Warning,
        _ => Severity::Info,
    };
    let (fill, text_col) = sev.count_colours(t);
    let label = sev.word();
    let font = theme::font(&theme::TypeToken {
        semibold: true,
        ..t.type_caption
    });
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, text_col.color32());
    let icon = t.type_caption.size + t.space_1;
    let size = Vec2::new(
        t.space_2 + icon + t.space_1 + galley.size().x + t.space_2,
        t.size_badge,
    );
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, theme::radius(t.radius_sm), fill.color32());
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + t.space_2 + icon / 2.0, rect.center().y),
        Vec2::splat(icon),
    );
    icons::paint(
        painter,
        sev.icon(),
        icon_rect,
        sev.icon_colour(t).color32(),
        t.icon_stroke,
    );
    painter.galley(
        egui::pos2(
            icon_rect.right() + t.space_1,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        text_col.color32(),
    );
}

/// Paints the "Rule page" link button.
fn rule_page_link(ui: &mut Ui, t: &Tokens, events: &mut Vec<Event>) {
    let link = components::link(
        ui,
        egui::Link::new(components::styled(
            strings::text(key!("messages-rule-page")),
            &t.type_small,
            t.accent,
        )),
    );
    if link.clicked() {
        events.push(Event::Action(
            "ui.focus",
            json!({"area": "navigator", "kind": NavKind::Messages.word()}),
        ));
        events.push(Event::Action("help.documentation", Value::Null));
    }
}

/// Paints a small accent text link enabled when `id` is allowed.
fn small_action_link(
    ui: &mut Ui,
    t: &Tokens,
    shell: &ShellModel,
    label_key: strings::Key<'_>,
    id: &str,
) -> egui::Response {
    let reason = action_refusal(shell, id, serde_json::Map::new());
    let colour = if reason.is_none() {
        t.accent
    } else {
        t.text_disabled
    };
    let link = ui.add_enabled(
        reason.is_none(),
        egui::Link::new(
            RichText::new(strings::text(label_key))
                .font(theme::font(&t.type_small))
                .color(colour.color32()),
        ),
    );
    components::focus_ring(ui, &link, t.radius_sm);
    match reason {
        Some(r) => link.disabled_tip(r),
        None => link,
    }
}

/// Returns whether a quick-fix preview card is currently staged.
fn has_quick_fix_card(shell: &ShellModel) -> bool {
    shell
        .property_grid()
        .card()
        .is_some_and(|c| matches!(c.origin, CardOrigin::QuickFix { .. }))
}

/// Renders the right-side Messages inspector into `rect`, returning its measured height (capped at 260 px for dock sizing).
pub(crate) fn inspector(ui: &mut Ui, rect: egui::Rect, shell: &ShellModel, events: &mut Vec<Event>) -> f32 {
    let t = theme::current(ui.ctx());
    let group_id = ui.scope_id().with("messages-detail-group");
    let group = ui.interact(rect, group_id, Sense::hover());
    let pane_name = strings::text(key!("messages-detail-pane"));
    group.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, pane_name));
    ui.painter()
        .rect_filled(rect, theme::radius(t.radius_none), t.surface_sunken.color32());
    let content_id = group_id.with("content-height");
    let mut measured = 0.0_f32;
    let inner_rect = rect.shrink2(Vec2::new(t.space_4, t.space_2));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
        let avail_h = ui.available_height().max(0.0);
        if ui
            .data(|d| d.get_temp::<f32>(content_id))
            .is_some_and(|h| h > avail_h + 1.0)
        {
            ui.spacing_mut().scroll.dormant_handle_opacity = 0.6;
        }
        let shown = egui::ScrollArea::vertical()
            .id_salt("messages-detail-scroll")
            .auto_shrink([false, false])
            .max_height(avail_h)
            .min_scrolled_height(avail_h)
            .show(ui, |ui| {
                let gutter = ui.spacing().scroll.bar_width + t.space_2;
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        right: crate::theme::margin_px(gutter),
                        ..egui::Margin::ZERO
                    })
                    .show(ui, |ui| inspector_contents(ui, &t, shell, events));
            });
        measured = shown.content_size.y;
        if ui.data(|d| d.get_temp::<f32>(content_id)) != Some(measured) {
            ui.data_mut(|d| d.insert_temp(content_id, measured));
            ui.ctx().request_repaint();
        }
    });
    let floor = if shell.messages_detail().is_some()
        || shell.messages_rule_detail().is_some()
        || has_quick_fix_card(shell)
    {
        t.size_messages_detail_min
    } else {
        5.0 * t.size_row
    };
    let cap = t.size_messages_detail_max;
    (measured + 2.0 * t.space_2).clamp(floor, cap)
}

/// Narrow-pane (< 680 px) vertical fallback: renders the inspector in a bottom panel so narrow side docks remain usable.
pub(crate) fn inspector_bottom(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    if shell.messages_detail().is_none()
        && shell.messages_rule_detail().is_none()
        && !has_quick_fix_card(shell)
    {
        return;
    }
    let t = theme::current(ui.ctx());
    let row = t.size_row;
    let pane = ui.available_height();
    let id = ui.scope_id().with("messages-detail");
    let content = id.with("content-height");
    let wanted = ui
        .data(|d| d.get_temp::<f32>(content))
        .map_or(pane / 2.0, |h| h + 2.0 * t.space_1);
    let size = wanted.min(pane - 2.0 * row).max(row);
    let frame = egui::Frame::new()
        .fill(t.surface_sunken.color32())
        .inner_margin(egui::Margin::symmetric(
            crate::theme::margin_px(t.space_4),
            crate::theme::margin_px(t.space_1),
        ));
    egui::Panel::bottom(id)
        .resizable(false)
        .exact_size(size)
        .frame(frame)
        .show(ui, |ui| {
            let group = ui.interact(ui.max_rect(), id.with("group"), Sense::hover());
            let pane_name = strings::text(key!("messages-detail-pane"));
            group.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, pane_name));
            let inner = ui.available_height().max(0.0);
            if ui
                .data(|d| d.get_temp::<f32>(content))
                .is_some_and(|h| h > inner + 1.0)
            {
                ui.spacing_mut().scroll.dormant_handle_opacity = 0.6;
            }
            let shown = egui::ScrollArea::vertical()
                .id_salt("messages-detail-scroll")
                .max_height(inner)
                .min_scrolled_height(inner)
                .show(ui, |ui| {
                    let gutter = ui.spacing().scroll.bar_width + t.space_2;
                    egui::Frame::new()
                        .inner_margin(egui::Margin {
                            right: crate::theme::margin_px(gutter),
                            ..egui::Margin::ZERO
                        })
                        .show(ui, |ui| inspector_contents(ui, &t, shell, events));
                });
            let measured = shown.content_size.y;
            if ui.data(|d| d.get_temp::<f32>(content)) != Some(measured) {
                ui.data_mut(|d| d.insert_temp(content, measured));
                ui.ctx().request_repaint();
            }
        });
}

/// Renders the contents of the Messages inspector: finding details & fix options (State 1), rule group summary
/// (State 2), or overall summary & shortcut hints (State 3).
fn inspector_contents(ui: &mut Ui, t: &Tokens, shell: &ShellModel, events: &mut Vec<Event>) {
    ui.spacing_mut().item_spacing.y = t.space_2;
    let staged_fix = has_quick_fix_card(shell);
    if let Some(d) = shell.messages_detail() {
        let cursor_key = shell.nav_cursor(NavKind::Messages);
        // 1. Meta row: severity pill + rule kind + Pending/Waived chip on left, Waive… and Rule page on right.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t.space_2;
            severity_pill(ui, t, &d.severity);
            let kind_word = strings::lookup(&format!("finding-kind-{}", d.kind)).unwrap_or(&d.kind);
            ui.label(components::small_secondary(t, kind_word));
            if d.pending {
                components::status_badge(ui, Badge::Pending);
            } else if d.waived {
                components::status_badge(ui, Badge::Waived);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = t.space_3;
                rule_page_link(ui, t, events);
                if !d.waived
                    && !d.fingerprint.is_empty()
                    && small_action_link(ui, t, shell, key!("messages-waive-button"), "messages.waive")
                        .clicked()
                {
                    events.push(Event::Action(
                        "messages.waive",
                        json!({ "date": crate::clock::Clock::of(ui.ctx()).today() }),
                    ));
                }
            });
        });
        // 2. Title (never truncated) + accessible kind_line.
        let title = strings::format(key!("messages-detail-rule"), &[&d.rule, &d.title]);
        let title_resp = ui.add(egui::Label::new(components::body_strong(t, &title)).wrap());
        let kind_desc = d.kind_line();
        ui.ctx()
            .accesskit_node_builder(title_resp.id, |n| n.set_description(kind_desc));
        // 3. Full wrapped message.
        ui.add(egui::Label::new(components::body(t, &d.message)).wrap());
        // 4. Affected Target bar.
        if !d.subject.is_empty() || !d.page_cell.is_empty() || d.has_open {
            egui::Frame::new()
                .fill(t.surface_panel.color32())
                .stroke(theme::stroke(t.border_width, t.border_subtle))
                .corner_radius(theme::radius(t.radius_md))
                .inner_margin(egui::Margin::symmetric(
                    crate::theme::margin_px(t.space_3),
                    crate::theme::margin_px(t.space_2),
                ))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = t.space_2;
                        ui.label(components::small_tertiary(
                            t,
                            strings::text(key!("messages-detail-target")),
                        ));
                        if !d.subject.is_empty() {
                            ui.label(components::body_strong(t, &d.subject));
                        }
                        if !d.page_cell.is_empty() {
                            ui.label(components::small_secondary(t, &d.page_cell));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if d.has_open
                                && let Some(key) = &cursor_key
                                && components::button_with_icon(
                                    ui,
                                    Kind::Subtle,
                                    Some(IconId::arrow_right),
                                    strings::text(key!("messages-detail-goto")),
                                    None,
                                    0.0,
                                )
                                .clicked()
                            {
                                events.push(Event::Action(
                                    "navigator.open",
                                    json!({ "kind": "messages", "key": key }),
                                ));
                            }
                        });
                    });
                });
        }
        // 5. Fix Options Card.
        let offer = cursor_key
            .as_deref()
            .and_then(|k| shell.finding_offer(k))
            .filter(|_| !d.waived);
        let fix_all = cursor_key.as_deref().and_then(|k| shell.fix_all_offer(k));
        if staged_fix || !d.waived {
            egui::Frame::new()
                .fill(t.surface_panel.color32())
                .stroke(theme::stroke(t.border_width, t.border_default))
                .corner_radius(theme::radius(t.radius_md))
                .inner_margin(egui::Margin::same(crate::theme::margin_px(t.space_3)))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = t.space_2;
                    ui.label(components::styled(
                        strings::text(key!("messages-detail-fix-options")),
                        &t.type_label,
                        t.text_secondary,
                    ));
                    if staged_fix {
                        fix_card(ui, shell, events);
                    } else if d.fix.is_some() || offer.is_some() {
                        if let Some(fix) = &d.fix {
                            ui.add(egui::Label::new(components::small_secondary(t, fix)).wrap());
                            let note = if d.fix_opens {
                                key!("messages-detail-fix-opens-note")
                            } else {
                                key!("messages-detail-fix-preview-note")
                            };
                            ui.label(components::styled(
                                strings::text(note),
                                &t.type_caption,
                                t.text_tertiary,
                            ));
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = t.space_2;
                            if d.fix.is_some() {
                                components::action_button(
                                    ui,
                                    shell,
                                    "messages.fix",
                                    Some(Kind::Primary),
                                    events,
                                );
                            }
                            if let Some(offer) = offer {
                                let kind = if d.fix.is_none() {
                                    Kind::Primary
                                } else {
                                    Kind::Secondary
                                };
                                if components::button(ui, kind, &offer.label, offer.reason.as_deref(), 0.0)
                                    .clicked()
                                {
                                    events.push(Event::Action(offer.id, offer.params.clone()));
                                }
                            }
                            if let Some((group, n)) = fix_all {
                                let label = strings::format(key!("messages-fix-all-like"), &[&n.to_string()]);
                                let reason = action_refusal(
                                    shell,
                                    "messages.fix_all",
                                    serde_json::Map::from_iter([(
                                        "key".to_owned(),
                                        Value::from(group.as_str()),
                                    )]),
                                );
                                if components::button(ui, Kind::Secondary, &label, reason.as_deref(), 0.0)
                                    .clicked()
                                {
                                    events.push(Event::Action(
                                        "messages.fix_all",
                                        serde_json::json!({ "key": group }),
                                    ));
                                }
                            }
                        });
                    } else {
                        ui.label(components::styled(
                            strings::text(key!("messages-detail-no-fix")),
                            &t.type_small,
                            t.text_tertiary,
                        ));
                    }
                });
        }
        // 6. How to resolve guidance.
        if let Some(hint) = d.hint.as_deref().filter(|h| !h.is_empty()) {
            ui.label(components::styled(
                strings::text(key!("messages-detail-how-to-fix")),
                &t.type_label,
                t.text_secondary,
            ));
            ui.add(egui::Label::new(components::small_secondary(t, hint)).wrap());
        }
        // 7. Waiver footer (Unwaive bar when waived) & pending note when applicable.
        if d.waived {
            egui::Frame::new()
                .fill(t.surface_panel.color32())
                .stroke(theme::stroke(t.border_width, t.border_subtle))
                .corner_radius(theme::radius(t.radius_md))
                .inner_margin(egui::Margin::symmetric(
                    crate::theme::margin_px(t.space_3),
                    crate::theme::margin_px(t.space_2),
                ))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = t.space_2;
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(t.icon_sm), Sense::hover());
                        icons::paint(
                            ui.painter(),
                            IconId::check,
                            r,
                            t.text_secondary.color32(),
                            t.icon_stroke,
                        );
                        ui.label(components::small_secondary(
                            t,
                            strings::text(key!("messages-detail-waived")),
                        ));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if small_action_link(
                                ui,
                                t,
                                shell,
                                key!("messages-unwaive-button"),
                                "messages.unwaive",
                            )
                            .clicked()
                            {
                                events.push(Event::Action("messages.unwaive", Value::Null));
                            }
                        });
                    });
                });
        }
        if shell.messages_counts().is_some_and(|c| c.pending > 0) {
            ui.add(
                egui::Label::new(components::small_secondary(
                    t,
                    strings::text(key!("messages-pending-note")),
                ))
                .wrap(),
            );
        }
        return;
    }
    if staged_fix {
        fix_card(ui, shell, events);
    }
    if let Some(rd) = shell.messages_rule_detail() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t.space_2;
            if !rd.severity.is_empty() {
                severity_pill(ui, t, &rd.severity);
            }
            if rd.rule != "release" {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    rule_page_link(ui, t, events);
                });
            }
        });
        let title = if rd.rule == "release" {
            rd.title.clone()
        } else {
            strings::format(key!("messages-detail-rule"), &[&rd.rule, &rd.title])
        };
        ui.add(egui::Label::new(components::body_strong(t, &title)).wrap());
        let count_line =
            strings::format_count(ew_viewmodel::count_key!("messages-detail-rule-count"), rd.count);
        ui.label(components::small_secondary(t, count_line));
        if let Some((group, n)) = rd.fix_all {
            egui::Frame::new()
                .fill(t.surface_panel.color32())
                .stroke(theme::stroke(t.border_width, t.border_default))
                .corner_radius(theme::radius(t.radius_md))
                .inner_margin(egui::Margin::same(crate::theme::margin_px(t.space_3)))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = t.space_2;
                    ui.label(components::styled(
                        strings::text(key!("messages-detail-fix-options")),
                        &t.type_label,
                        t.text_secondary,
                    ));
                    let label = strings::format(key!("messages-fix-all"), &[&n.to_string()]);
                    let reason = action_refusal(
                        shell,
                        "messages.fix_all",
                        serde_json::Map::from_iter([("key".to_owned(), Value::from(group.as_str()))]),
                    );
                    if components::button(ui, Kind::Primary, &label, reason.as_deref(), 0.0).clicked() {
                        events.push(Event::Action("messages.fix_all", json!({ "key": group })));
                    }
                });
        }
        if let Some(hint) = rd.hint.as_deref().filter(|h| !h.is_empty()) {
            ui.label(components::styled(
                strings::text(key!("messages-detail-how-to-fix")),
                &t.type_label,
                t.text_secondary,
            ));
            ui.add(egui::Label::new(components::small_secondary(t, hint)).wrap());
        }
        ui.add(
            egui::Label::new(components::styled(
                strings::text(key!("messages-detail-select-hint")),
                &t.type_small,
                t.text_tertiary,
            ))
            .wrap(),
        );
        if shell.messages_counts().is_some_and(|c| c.pending > 0) {
            ui.add(
                egui::Label::new(components::small_secondary(
                    t,
                    strings::text(key!("messages-pending-note")),
                ))
                .wrap(),
            );
        }
        return;
    }
    // State 3 — Severity group or no selection (does not repeat the `messages-header` live-region string).
    ui.label(components::body_strong(
        t,
        strings::text(key!("messages-detail-pane")),
    ));
    if let Some(c) = shell.messages_counts() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = t.space_2;
            for (word, n) in [("error", c.errors), ("warning", c.warnings), ("info", c.infos)] {
                if n > 0 {
                    severity_pill(ui, t, word);
                    ui.label(components::small_secondary(t, n.to_string()));
                }
            }
        });
        if c.pending > 0 {
            ui.add(
                egui::Label::new(components::small_secondary(
                    t,
                    strings::text(key!("messages-pending-note")),
                ))
                .wrap(),
            );
        }
    }
    ui.add(
        egui::Label::new(components::small_secondary(
            t,
            strings::text(key!("messages-detail-select-hint")),
        ))
        .wrap(),
    );
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = t.space_2;
        components::key_chip(ui, "F8");
        ui.label(components::small_secondary(
            t,
            strings::text(key!("action-messages-next")),
        ));
        ui.add_space(t.space_2);
        components::key_chip(ui, "Enter");
        ui.label(components::small_secondary(
            t,
            strings::text(key!("messages-detail-goto-hint")),
        ));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_colour_is_the_severitys_token_and_tertiary_while_pending() {
        use crate::theme::{Density, Theme, tokens};
        use ew_viewmodel::ew_api::checks::Severity as S;
        for theme in Theme::ALL {
            let t = tokens(theme, Density::Comfortable);
            let look = |severity, pending| FindingLook { severity, pending };
            assert_eq!(colour_of(&t, look(S::Error, false)), t.error.color32());
            assert_eq!(colour_of(&t, look(S::Warning, false)), t.warning_icon.color32());
            assert_eq!(colour_of(&t, look(S::Info, false)), t.accent.color32());
            for s in [S::Error, S::Warning, S::Info] {
                assert_eq!(
                    colour_of(&t, look(s, true)),
                    t.text_tertiary.color32(),
                    "{s} pending"
                );
                assert_eq!(
                    word_colour(&t, look(s, true)),
                    t.text_tertiary,
                    "{s} word pending"
                );
            }
            assert_eq!(word_colour(&t, look(S::Error, false)), t.error);
            assert_eq!(word_colour(&t, look(S::Warning, false)), t.warning);
            assert_ne!(t.error, t.warning_icon, "error and warning differ");
        }
    }

    /// Three distinct icon shapes and the words of the three severities.
    #[test]
    fn three_distinct_shapes_words_and_group_keys() {
        use ew_viewmodel::ew_api::checks::Severity as S;
        let ids: Vec<IconId> = [S::Error, S::Warning, S::Info]
            .into_iter()
            .map(|s| Severity::of(s).icon())
            .collect();
        assert_eq!(
            ids,
            [IconId::circle_x, IconId::alert_triangle, IconId::info_circle]
        );
        assert_ne!(ids[0].segments(), ids[1].segments());
        assert_ne!(ids[1].segments(), ids[2].segments());
        assert_ne!(ids[0].segments(), ids[2].segments());
        assert_eq!(
            [S::Error, S::Warning, S::Info].map(|s| Severity::of(s).word()),
            ["Error", "Warning", "Info"]
        );
        assert_eq!(finding_badge("pending"), Some(Badge::Pending));
        assert_eq!(finding_badge("fix"), Some(Badge::Fix));
        assert_eq!(finding_badge("error"), None);
    }

    /// The Pending chip's tooltip says what it counts, then lists its findings; another
    /// chip's lists them only.
    #[test]
    fn the_pending_tip_defines_then_lists() {
        let lines = [
            "EW-CORE-041: -K1 has no part".to_owned(),
            "EW-CORE-033: -3W1 has no length".to_owned(),
        ];
        assert_eq!(
            chip_tip(Severity::Pending, &lines),
            "Found on the page you are editing, and counted once you leave the page or run Check project. \
             Click to open them in Messages.\n\
             EW-CORE-041: -K1 has no part\nEW-CORE-033: -3W1 has no length"
        );
        assert_eq!(
            chip_tip(Severity::Warning, &lines),
            "EW-CORE-041: -K1 has no part\nEW-CORE-033: -3W1 has no length"
        );
    }
}
