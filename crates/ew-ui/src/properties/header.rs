// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Properties pane's header (doc 16a §6.8): flat, at most three lines. The face's icon, the title, the finding
//! chips and the filter icon; the face's fact line, or the filter field in its place; the read-only banner; the
//! action line, its buttons and "⋯", only where the face or the selection has actions.

use super::*;
use ew_viewmodel::actions::ActionItem;
use ew_viewmodel::properties::{Face, FactPart};

/// One action of the header: its words, the window's action and its parameters.
struct HeaderAction {
    label: String,
    action: &'static str,
    params: serde_json::Value,
}

impl PropertiesPane {
    /// The header of `sheet` by its `face`: the title line, the fact line or the filter field, the read-only banner and
    /// the action line with the face's actions and `links` (the selection's: Supply comes in here…, its text's
    /// style), at most two buttons and the rest in "⋯"; with no button, "⋯" stands on the title line and there is no
    /// action line.
    pub(super) fn header(
        &mut self,
        ui: &mut Ui,
        shell: &ShellModel,
        sheet: &PropertySheet,
        face: &Face,
        links: &[ActionItem],
        events: &mut Vec<Event>,
    ) {
        let t = crate::theme::current(ui.ctx());
        let groups = severity_groups(&sheet.header.findings, shell.editing_folio().as_deref());
        let inset = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
            let free = ui.available_rect_before_wrap();
            // A pane narrower than the two insets (a column a drop made) gets a line of no width, not a negative one.
            let line = egui::Rect::from_min_size(
                free.min + Vec2::new(t.space_4, 0.0),
                Vec2::new((free.width() - 2.0 * t.space_4).max(0.0), t.size_control),
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(line)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.set_min_size(line.size());
                    add(ui);
                },
            );
        };
        let actions = Self::actions(sheet, face, links);
        let buttons = actions.iter().any(|(_, menu)| !menu);
        let menu: Vec<&HeaderAction> = actions.iter().filter(|(_, m)| *m).map(|(a, _)| a).collect();
        ui.add_space(t.space_2);
        let mut filter_clicked = false;
        inset(ui, &mut |ui| {
            let on_title = if buttons { &[][..] } else { &menu[..] };
            let compact = Self::compact(ui, sheet, &groups, !on_title.is_empty());
            filter_clicked = Self::title_line(ui, sheet, face, &groups, compact, on_title, events);
        });
        if filter_clicked {
            self.filter_open = !self.filter_open || !shell.properties_filter().is_empty();
            self.filter_focus = self.filter_open;
            if !self.filter_open {
                self.filter.clear();
                events.push(Event::Action("props.filter", json!({ "text": "" })));
            }
        }
        // The filter field stands in place of the fact line, so it costs no height.
        if self.filter_open || !shell.property_grid().filter().is_empty() {
            inset(ui, &mut |ui| self.filter_field(ui, shell, events));
        } else {
            let facts = ew_viewmodel::properties::fact_line(sheet, face);
            if !facts.is_empty() {
                inset(ui, &mut |ui| fact_line(ui, &t, &facts, events));
            }
        }
        if let Some(r) = &sheet.read_only {
            ui.horizontal(|ui| {
                ui.add_space(t.space_4);
                egui::Frame::new()
                    .fill(t.warning_subtle.color32())
                    .corner_radius(crate::theme::radius(t.radius_sm))
                    .inner_margin(egui::Margin::symmetric(
                        crate::theme::margin_px(t.space_2),
                        crate::theme::margin_px(t.space_1),
                    ))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width() - t.space_4);
                        ui.add(
                            egui::Label::new(crate::components::styled(r, &t.type_small, t.warning)).wrap(),
                        );
                    });
            });
            ui.add_space(t.space_1);
        }
        if buttons {
            ui.add_space(t.space_1);
            inset(ui, &mut |ui| action_line(ui, &t, &actions, &menu, events));
        }
        ui.add_space(t.space_2);
        let y = ui.cursor().top();
        ui.painter().hline(
            ui.available_rect_before_wrap().x_range(),
            y,
            crate::theme::stroke(t.border_width, t.border_subtle),
        );
    }

    /// The header's actions: the face's, then the selection's `links`; none while the sheet is read-only.
    fn actions(sheet: &PropertySheet, face: &Face, links: &[ActionItem]) -> Vec<(HeaderAction, bool)> {
        if sheet.read_only.is_some() {
            return Vec::new();
        }
        let mut out: Vec<(HeaderAction, bool)> = face
            .actions
            .iter()
            .map(|a| {
                (
                    HeaderAction {
                        label: strings::text(a.label).to_owned(),
                        action: a.action,
                        params: json!({}),
                    },
                    a.menu,
                )
            })
            .collect();
        out.extend(links.iter().filter(|i| i.enabled).map(|i| {
            (
                HeaderAction {
                    label: i.label.clone(),
                    action: i.id,
                    params: i.params.clone(),
                },
                false,
            )
        }));
        // At most two buttons: the rest goes into "⋯".
        let mut buttons = 0;
        for (_, menu) in &mut out {
            if !*menu {
                buttons += 1;
                *menu = buttons > 2;
            }
        }
        out
    }

    /// Whether the title line shows the finding chips as their glyphs: the title's shortest form and the worded chips
    /// (with the chip that says where every value is from, the filter icon and, with `menu`, "⋯") do not fit.
    fn compact(
        ui: &Ui,
        sheet: &PropertySheet,
        groups: &[(crate::messages::Severity, Vec<(&str, &str)>)],
        menu: bool,
    ) -> bool {
        let t = crate::theme::current(ui.ctx());
        if groups.is_empty() {
            return false;
        }
        let measure = |text: String, font: &crate::theme::TypeToken| {
            ui.painter()
                .layout_no_wrap(text, crate::theme::font(font), t.text_primary.color32())
                .size()
                .x
        };
        let chip = |word: String| {
            t.space_2
                + t.type_caption.size
                + t.space_1
                + t.space_1
                + measure(word, &t.type_caption)
                + t.space_2
        };
        let chips: f32 = groups
            .iter()
            .map(|(severity, of)| chip(crate::messages::count_words(*severity, of.len())))
            .sum();
        let shared = ew_viewmodel::properties::shared_provenance(sheet).map_or(0.0, |p| {
            crate::components::caption_chip_layout(ui, &t, chip_word(p)).1.x + t.space_1
        });
        let gaps = t.space_1 * groups.len().saturating_sub(1) as f32 + shared;
        let shortest: String = sheet
            .header
            .title
            .chars()
            .take(3)
            .chain(std::iter::once('\u{2026}'))
            .collect();
        let title = measure(shortest, &t.type_title);
        let filter = (t.space_1 + t.size_control_inline) * if menu { 2.0 } else { 1.0 };
        t.icon_sm + t.space_icon + title + t.space_2 + chips + gaps + filter > ui.available_width()
    }

    /// The title line: the face's icon, the title (cut, whole in its tooltip), the chip that says where every value is
    /// from, the finding chips (a click opens Messages at them), the filter icon and, given `menu`, "⋯" with it; whether
    /// the filter icon was clicked.
    fn title_line(
        ui: &mut Ui,
        sheet: &PropertySheet,
        face: &Face,
        groups: &[(crate::messages::Severity, Vec<(&str, &str)>)],
        compact: bool,
        menu: &[&HeaderAction],
        events: &mut Vec<Event>,
    ) -> bool {
        let t = crate::theme::current(ui.ctx());
        let mut filter = false;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = t.space_1;
            menu_button(ui, &t, menu, events);
            let name = strings::text(key!("props-filter-show"));
            filter = crate::components::icon_button(ui, crate::icons::IconId::filter, name).clicked();
            for (severity, of) in groups.iter().rev() {
                let chip = if compact {
                    glyph_chip(ui, *severity, of)
                } else {
                    crate::messages::severity_count_chip(ui, *severity, of)
                };
                if chip.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    events.extend(findings_events(&sheet.header));
                }
            }
            if let Some(p) = ew_viewmodel::properties::shared_provenance(sheet) {
                crate::components::caption_chip(ui, chip_word(p)).tip(chip_text(p));
            }
            ui.add_space(t.space_2);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = t.space_icon;
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(t.icon_sm), Sense::hover());
                crate::icons::paint(
                    ui.painter(),
                    crate::icons::IconId::from_key(face.icon).unwrap_or(crate::icons::IconId::category),
                    icon_rect,
                    t.text_secondary.color32(),
                    t.icon_stroke,
                );
                let title = ui.add(
                    egui::Label::new(
                        RichText::new(&sheet.header.title)
                            .font(crate::theme::font(&t.type_title))
                            .color(t.text_primary.color32()),
                    )
                    .truncate(),
                );
                title.on_hover_text(&sheet.header.title);
            });
        });
        filter
    }

    /// The filter field (doc 16a §6.5, §6.8): "Filter properties" in place of the fact line, as the navigator's
    /// filter; a change is `props.filter`, Escape clears and closes it.
    fn filter_field(&mut self, ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
        let wanted = shell.property_grid().filter();
        if wanted != self.filter_seen || (self.filter != wanted && !ui.ctx().text_edit_focused()) {
            self.filter = wanted.to_owned();
            self.filter_seen = wanted.to_owned();
        }
        let hint = strings::text(key!("props-filter-hint"));
        let field = crate::components::filter_field(ui, &mut self.filter, hint);
        field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, hint));
        // Asked for (its icon, Ctrl+F): the field takes the focus, which the pane then leaves it.
        let asked = std::mem::take(&mut self.filter_focus);
        if asked {
            field.request_focus();
        }
        self.filter_now = asked || field.has_focus() || field.lost_focus();
        // egui drops a field's focus on Escape before the frame's widgets run: a lost focus with Escape is it.
        if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.filter.clear();
            self.filter_open = false;
            self.filter_seen.clear();
            events.push(Event::Action("props.filter", json!({ "text": "" })));
            events.push(Event::Action("ui.focus", json!({"area": "properties"})));
            return;
        }
        if field.changed() {
            self.filter_seen = self.filter.clone();
            events.push(Event::Action("props.filter", json!({ "text": self.filter })));
        }
    }
}

/// The fact line: each fact in `type.small` and `color.text.secondary`, " · " between them, on one line. The facts that
/// do not fit are left out whole from the end, the whole line in the tooltip of those shown; only a first fact wider
/// than the line is cut with an ellipsis. A place is a link in the accent that goes there (`nav.goto`).
fn fact_line(ui: &mut Ui, t: &crate::theme::Tokens, facts: &[FactPart], events: &mut Vec<Event>) {
    let font = crate::theme::font(&t.type_small);
    let whole = facts
        .iter()
        .map(|f| f.text.as_str())
        .collect::<Vec<_>>()
        .join(" \u{00b7} ");
    let colour_of = |fact: &FactPart| {
        if fact.go.is_some() {
            t.accent
        } else {
            t.text_secondary
        }
    };
    // The facts that fit whole, the first always.
    let width = |text: &str, colour: egui::Color32| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), colour)
            .size()
            .x
    };
    let separator = width(" \u{00b7} ", t.text_secondary.color32());
    let mut room = ui.available_width();
    let mut shown = 0;
    for fact in facts {
        let need = width(&fact.text, colour_of(fact).color32()) + if shown > 0 { separator } else { 0.0 };
        if shown > 0 && need > room {
            break;
        }
        room -= need;
        shown += 1;
    }
    let left_out = shown < facts.len();
    ui.spacing_mut().item_spacing.x = 0.0;
    for (i, fact) in facts[..shown].iter().enumerate() {
        if i > 0 {
            ui.label(crate::components::styled(
                " \u{00b7} ",
                &t.type_small,
                t.text_secondary,
            ));
        }
        let colour = colour_of(fact);
        let mut job = egui::text::LayoutJob::single_section(
            fact.text.clone(),
            egui::TextFormat::simple(font.clone(), colour.color32()),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(ui.available_width().max(0.0));
        let galley = ui.painter().layout_job(job);
        let cut = galley.elided;
        let sense = if fact.go.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(galley.size(), sense);
        let role = if fact.go.is_some() {
            egui::Role::Link
        } else {
            egui::Role::Label
        };
        response.widget_info(|| egui::WidgetInfo::labeled(role, true, &fact.text));
        ui.painter().galley(rect.min, galley, colour.color32());
        let response = if cut || left_out {
            response.on_hover_text(&whole)
        } else {
            response
        };
        if let Some(place) = &fact.go {
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                events.push(Event::Action("nav.goto", json!({ "text": place })));
            }
        }
        if cut {
            break;
        }
    }
}

/// The action line: the buttons, then "⋯" with the `menu`'s actions.
fn action_line(
    ui: &mut Ui,
    t: &crate::theme::Tokens,
    actions: &[(HeaderAction, bool)],
    menu: &[&HeaderAction],
    events: &mut Vec<Event>,
) {
    ui.spacing_mut().item_spacing.x = t.space_2;
    for (a, _) in actions.iter().filter(|(_, menu)| !menu) {
        if crate::components::button(ui, crate::components::Kind::Secondary, &a.label, None, 0.0).clicked() {
            events.push(Event::Action(a.action, a.params.clone()));
        }
    }
    menu_button(ui, t, menu, events);
}

/// "⋯" (doc 16a §6.13): a popup menu of `menu`'s actions; nothing without one.
fn menu_button(ui: &mut Ui, t: &crate::theme::Tokens, menu: &[&HeaderAction], events: &mut Vec<Event>) {
    if menu.is_empty() {
        return;
    }
    let name = strings::text(key!("props-header-menu"));
    let more = crate::components::icon_button(ui, crate::icons::IconId::dots, name);
    let config = crate::menu::menu_config(t);
    egui::Popup::menu(&more)
        .style(config.style.clone())
        .accessible_name(name)
        .width(t.size_chooser_min_width)
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for a in menu {
                let (r, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), t.size_row), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, &a.label));
                if response.hovered() {
                    ui.painter()
                        .rect_filled(r, crate::theme::radius(t.radius_sm), t.state_hover.color32());
                }
                ui.painter().text(
                    egui::pos2(r.left() + t.space_2 + t.icon_sm + t.space_2, r.center().y),
                    egui::Align2::LEFT_CENTER,
                    &a.label,
                    crate::theme::font(&t.type_body),
                    t.text_primary.color32(),
                );
                if response.clicked() {
                    events.push(Event::Action(a.action, a.params.clone()));
                    ui.close();
                }
            }
        });
}

/// The header's findings by severity, most severe first (`error`, `warning`, then every other severity as `info`),
/// then `pending`, each with its `(rule, message)` pairs; severities without a finding are left out. A finding
/// pending while `editing` (the editing page's folio) is the editing page counts as pending, not under its severity,
/// as the Messages header counts it.
pub(super) fn severity_groups<'a>(
    findings: &'a [ew_viewmodel::ew_api::output::FindingChip],
    editing: Option<&str>,
) -> Vec<(crate::messages::Severity, Vec<(&'a str, &'a str)>)> {
    let pending = |f: &ew_viewmodel::ew_api::output::FindingChip| {
        ew_viewmodel::navigators::messages::chip_pending(f, editing)
    };
    use crate::messages::Severity;
    [
        Severity::Error,
        Severity::Warning,
        Severity::Info,
        Severity::Pending,
    ]
    .into_iter()
    .map(|severity| {
        let of: Vec<(&str, &str)> = findings
            .iter()
            .filter(|f| match severity {
                Severity::Pending => pending(f),
                _ if pending(f) => false,
                Severity::Error | Severity::Warning => Severity::of(f.severity) == severity,
                Severity::Info => !matches!(Severity::of(f.severity), Severity::Error | Severity::Warning),
            })
            .map(|f| (f.rule.as_str(), f.message.as_str()))
            .collect();
        (severity, of)
    })
    .filter(|(_, of)| !of.is_empty())
    .collect()
}

/// A severity's glyph chip: the severity's subtle fill, its icon, and the count in `type.caption` when more
/// than one; named like the count chip ("2 Warnings: <rule>: <message>; …"), every finding in its tooltip.
/// The actions of a click on a Properties finding chip: Messages opens, filtered to the record
/// ([`ew_viewmodel::properties::findings_filter`]), at its first row, so the most severe findings are in view (the list kept its
/// cursor on an info below them, and the error the chip counted stood above the pane's top).
pub(super) fn findings_events(header: &ew_viewmodel::ew_api::output::SheetHeader) -> [Event; 3] {
    [
        Event::Action("messages.show", json!({"on": true})),
        Event::Action(
            "navigator.filter",
            json!({"kind": "messages", "text": ew_viewmodel::properties::findings_filter(header)}),
        ),
        Event::Action("navigator.row", json!({"kind": "messages", "to": "first"})),
    ]
}

pub(super) fn glyph_chip(
    ui: &mut Ui,
    severity: crate::messages::Severity,
    findings: &[(&str, &str)],
) -> egui::Response {
    let t = crate::theme::current(ui.ctx());
    let (fill, text) = severity.count_colours(&t);
    // The glyph of a pending chip is in its text colour, not the info's.
    let icon_colour = match severity {
        crate::messages::Severity::Pending => t.text_secondary,
        s => s.icon_colour(&t),
    };
    let count = (findings.len() > 1).then(|| {
        ui.painter().layout_no_wrap(
            findings.len().to_string(),
            crate::theme::font(&t.type_caption),
            text.color32(),
        )
    });
    let icon = t.type_caption.size + t.space_1;
    let width = t.space_1 + icon + count.as_ref().map_or(0.0, |g| t.space_1 + g.size().x) + t.space_1;
    // A button that opens Messages filtered to the record.
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, t.size_badge), Sense::click());
    let lines: Vec<String> = findings
        .iter()
        .map(|(rule, message)| strings::format(key!("props-finding-tip"), &[rule, message]))
        .collect();
    let name = strings::format(
        key!("props-findings-chip"),
        &[
            &crate::messages::count_words(severity, findings.len()),
            &lines.join("; "),
        ],
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let painter = ui.painter();
    painter.rect_filled(rect, crate::theme::radius(t.radius_sm), fill.color32());
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + t.space_1 + icon / 2.0, rect.center().y),
        Vec2::splat(icon),
    );
    crate::icons::paint(
        painter,
        severity.icon(),
        icon_rect,
        icon_colour.color32(),
        t.icon_stroke,
    );
    if let Some(g) = count {
        painter.galley(
            egui::pos2(icon_rect.right() + t.space_1, rect.center().y - g.size().y / 2.0),
            g,
            text.color32(),
        );
    }
    response.tip(crate::messages::chip_tip(severity, &lines))
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;
    use ew_viewmodel::ew_api::output::{FindingChip, SheetHeader};
    use ew_viewmodel::properties::{Category, EditRoute, FieldReadOnly, FieldType};

    use super::*;

    /// A generated page's sheet: its one row's source is the header's chip "generated", and it has one warning.
    fn generated_sheet() -> PropertySheet {
        let row = PropRow {
            key: "page/title".to_owned(),
            path: "title".to_owned(),
            category: Category::Identity,
            depth: 0,
            ty: FieldType::Text,
            value: RowValue::One {
                json: serde_json::Value::String("Wire list".to_owned()),
                text: "Wire list".to_owned(),
            },
            provenance: Provenance::Generated {
                block: ew_viewmodel::ew_api::Text::bare("Wire list"),
            },
            actions: Vec::new(),
            route: EditRoute::ReadOnly(FieldReadOnly::Identity),
            identifier: false,
            source: None,
            named_reference: false,
            label: ew_viewmodel::properties::RowLabel::stored("Title"),
            link: None,
            note: None,
            words: Vec::new(),
        };
        PropertySheet {
            rev: 0,
            header: SheetHeader {
                title: "907 Wire list".to_owned(),
                items: 1,
                kinds: vec![("page".to_owned(), 1)],
                findings: vec![FindingChip {
                    rule: "EW-CORE-001".to_owned(),
                    severity: ew_viewmodel::ew_api::checks::Severity::Warning,
                    message: "a warning".to_owned(),
                    pending_on: None,
                }],
                ..Default::default()
            },
            sections: vec![SheetSection {
                kind: "page".to_owned(),
                targets: Vec::new(),
                rows: vec![row],
                port: None,
            }],
            missing: 0,
            read_only: None,
            languages: Vec::new(),
        }
    }

    /// The header's title line drawn `width` wide: its warning chip's width and its word's, the source chip's width and
    /// the title's shortest form's.
    fn header_at(width: f32) -> (f32, f32, f32, f32) {
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        let sheet = generated_sheet();
        let mut ready = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(width + 200.0, 200.0))
            .build_ui(move |ui| {
                // The fonts apply from the next pass: the first draws nothing.
                if !ready {
                    crate::fonts::install(ui.ctx());
                    crate::theme::install(ui.ctx(), &t);
                    ready = true;
                    return;
                }
                ui.allocate_ui(egui::vec2(width, 100.0), |ui| {
                    let groups = severity_groups(&sheet.header.findings, None);
                    let compact = PropertiesPane::compact(ui, &sheet, &groups, false);
                    let face = ew_viewmodel::properties::face_of(&sheet);
                    PropertiesPane::title_line(ui, &sheet, face, &groups, compact, &[], &mut Vec::new());
                });
            });
        h.run();
        let chip = h.get_by_label_contains("a warning").rect().width();
        let source = h.get_by_label("generated").rect().width();
        let t = crate::theme::current(&h.ctx);
        let measure = |text: String, font: &crate::theme::TypeToken| {
            h.ctx.fonts_mut(|f| {
                f.layout_no_wrap(text, crate::theme::font(font), egui::Color32::WHITE)
                    .size()
                    .x
            })
        };
        let word = measure(
            crate::messages::count_words(crate::messages::Severity::Warning, 1),
            &t.type_caption,
        );
        // The title's shortest form: its first three characters and the ellipsis.
        let title = measure("907\u{2026}".to_owned(), &t.type_title);
        (chip, word, source, title)
    }

    /// The width that decides whether the header goes compact counts the chip that says where every value is from: a
    /// pane where the title's shortest form and the worded chips fit without that chip, and not with it, shows the
    /// warning as its glyph rather than cutting the title.
    #[test]
    fn the_compact_header_counts_the_source_chip() {
        let (chip, word, source, title) = header_at(1200.0);
        assert!(chip > word, "wide, the chip keeps its word");
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        // Wider than the title, the worded chip and the filter icon need, narrower than that with the source chip
        // beside them.
        let filter = t.space_1 + t.size_control_inline;
        let width = t.icon_sm + t.space_icon + title + t.space_2 + chip + filter + source / 2.0;
        let (chip, word, _, _) = header_at(width);
        assert!(
            chip < word,
            "at {width} the warning chip keeps its word and the title is cut"
        );
    }

    /// Every face's icon key names an icon of the set: a typo would draw the fallback glyph.
    #[test]
    fn every_face_icon_is_an_icon() {
        use ew_viewmodel::properties::plan::{FACES, GENERIC};
        for face in FACES.iter().copied().chain([&GENERIC]) {
            assert!(
                crate::icons::IconId::from_key(face.icon).is_some(),
                "{}: {}",
                face.id,
                face.icon
            );
        }
    }
}
