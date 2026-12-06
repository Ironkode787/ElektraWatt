// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Properties pane's Hero Identity Card: bounded header with kind glyph, title, severity chips,
//! quick-glance metadata strip, function text + clickable Part pill (inline `part_card`), and contextual footer.

use super::*;

#[derive(Default)]
pub(super) struct HeaderContext<'a> {
    pub editing: Option<&'a str>,
    pub link: Option<ew_viewmodel::actions::ActionItem>,
    pub style: Option<ew_viewmodel::actions::ActionItem>,
    pub part_card: Option<(
        ew_viewmodel::ew_api::output::Uuid,
        &'a ew_viewmodel::part_card::PartCardView,
    )>,
    pub part_actions: Option<(ew_viewmodel::ew_api::output::Uuid, bool, bool)>,
    pub project_sections: &'a [(u16, String)],
}

fn kind_icon(sheet: &PropertySheet) -> crate::icons::IconId {
    use crate::icons::IconId;
    let kind = sheet
        .header
        .kinds
        .first()
        .map(|(k, _)| k.as_str())
        .or_else(|| sheet.sections.first().map(|s| s.kind.as_str()))
        .unwrap_or_default();
    match kind {
        "device" => IconId::circuit_switch_open,
        "function" => IconId::cpu,
        "representation" => IconId::circles,
        "connection" => IconId::ew_cable,
        "potential_def" => IconId::ew_potential,
        "page" => IconId::file,
        "project" => IconId::file_settings,
        "report_block" => IconId::clipboard_list,
        "placement" | "carrier" | "mounting_surface" | "enclosure" | "layout_space" => {
            IconId::ew_mounting_plate
        }
        "surface_feature" => IconId::crosshair,
        "structure_box" | "structure_node" => IconId::ew_structure_box,
        _ => IconId::category,
    }
}

fn sheet_row_text(sheet: &PropertySheet, key: &str) -> Option<String> {
    let (_, row) = ew_viewmodel::properties::find_row(sheet, key)?;
    let s = value_text(row);
    (!s.is_empty()).then_some(s)
}

fn meta_strip(sheet: &PropertySheet) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some(what) = &sheet.header.what {
        parts.push(ew_viewmodel::properties::what_words(what));
        if let Some(loc) = sheet.header.location.as_deref().filter(|s| !s.is_empty()) {
            parts.push(loc.to_owned());
        }
        if let Some(st) = sheet
            .header
            .structure_summary
            .as_deref()
            .filter(|s| !s.is_empty())
        {
            parts.push(st.to_owned());
        }
    } else if sheet.header.kinds.as_slice() == [("connection".to_owned(), 1)]
        || (sheet.header.items == 1 && sheet.sections.first().is_some_and(|s| s.kind == "connection"))
    {
        if let Some(pot) = sheet_row_text(sheet, "connection/derived.potential") {
            parts.push(pot);
        } else if let Some(k) =
            sheet_row_text(sheet, "connection/line_kind").or_else(|| sheet_row_text(sheet, "connection/kind"))
        {
            parts.push(ew_viewmodel::strings::choice_text(&k));
        }
        if let (Some(a), Some(b)) = (
            sheet_row_text(sheet, "connection/a"),
            sheet_row_text(sheet, "connection/b"),
        ) {
            parts.push(format!("{a} \u{2192} {b}"));
        }
    } else if sheet.header.kinds.as_slice() == [("page".to_owned(), 1)] {
        if let Some(k) = sheet_row_text(sheet, "page/kind").or_else(|| sheet_row_text(sheet, "page/type")) {
            parts.push(ew_viewmodel::strings::choice_text(&k));
        }
        if let Some(st) = sheet
            .header
            .structure_summary
            .as_deref()
            .filter(|s| !s.is_empty())
        {
            parts.push(st.to_owned());
        }
    } else if sheet.header.kinds.as_slice() == [("project".to_owned(), 1)] {
        if let Some(r) = sheet_row_text(sheet, "project/master.project_ref") {
            parts.push(r);
        }
        if let Some(d) = sheet_row_text(sheet, "project/master.drawing_id") {
            parts.push(d);
        }
    } else if let Some(s) = &sheet.header.subtitle {
        parts.push(s.clone());
    }
    parts
}

impl PropertiesPane {
    /// Bounded Hero Identity Card at the top of the Properties pane.
    pub(super) fn header(
        ui: &mut Ui,
        sheet: &PropertySheet,
        ctx: HeaderContext<'_>,
        events: &mut Vec<Event>,
    ) {
        let t = crate::theme::current(ui.ctx());
        let findings = &sheet.header.findings;
        let groups = severity_groups(findings, ctx.editing);
        let fill = if t.border_raised_width > 0.0 {
            t.surface_panel
        } else {
            t.surface_sunken
        };
        let border = if t.border_raised_width > 0.0 {
            t.border_default
        } else {
            t.border_subtle
        };
        egui::Frame::new()
            .outer_margin(egui::Margin::symmetric(
                crate::theme::margin_px(t.space_3),
                crate::theme::margin_px(t.space_2),
            ))
            .inner_margin(egui::Margin::same(crate::theme::margin_px(t.space_3)))
            .fill(fill.color32())
            .stroke(crate::theme::stroke(t.border_width, border))
            .corner_radius(crate::theme::radius(t.radius_md))
            .show(ui, |ui| {
                let compact = {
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
                    !findings.is_empty()
                        && t.icon_sm + t.space_icon + title + t.space_2 + chips + gaps > ui.available_width()
                };
                Self::header_lines(ui, sheet, &groups, compact, &ctx, events);
            });
    }

    /// The Hero Identity Card's inner lines: title + findings, metadata strip, function text + Part pill, and footer.
    pub(super) fn header_lines(
        ui: &mut Ui,
        sheet: &PropertySheet,
        groups: &[(crate::messages::Severity, Vec<(&str, &str)>)],
        compact: bool,
        ctx: &HeaderContext<'_>,
        events: &mut Vec<Event>,
    ) {
        let t = crate::theme::current(ui.ctx());
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = t.space_1;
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
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(t.icon_sm), Sense::hover());
                    crate::icons::paint(
                        ui.painter(),
                        kind_icon(sheet),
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
        });

        let meta = meta_strip(sheet);
        if !meta.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (idx, part) in meta.iter().enumerate() {
                    if idx > 0 {
                        ui.label(crate::components::styled(
                            " \u{00b7} ",
                            &t.type_small,
                            t.text_secondary,
                        ));
                    }
                    ui.label(crate::components::styled(part, &t.type_small, t.text_secondary));
                }
            });
        }

        // Line 3: Function text + clickable Part pill (single device/symbol only).
        if sheet.header.what.is_some() {
            if let Some(sub) = &sheet.header.subtitle {
                ui.add_space(t.space_1);
                let mut job = egui::text::LayoutJob::single_section(
                    sub.clone(),
                    egui::TextFormat::simple(crate::theme::font(&t.type_body), t.text_primary.color32()),
                );
                job.wrap = egui::text::TextWrapping {
                    max_width: ui.available_width().max(0.0),
                    max_rows: 2,
                    break_anywhere: false,
                    overflow_character: Some('\u{2026}'),
                };
                let galley = ui.painter().layout_job(job);
                let elided = galley.elided;
                let resp = ui.add(egui::Label::new(galley).selectable(false));
                if elided {
                    resp.on_hover_text(sub);
                }
            }
            if let Some(part_num) = &sheet.header.part_summary {
                ui.add_space(t.space_1);
                let mut open_id_opt = None;
                let mut open = false;
                if let Some((dev_id, _)) = &ctx.part_card {
                    let id = egui::Id::unique(("part-details-open", *dev_id));
                    open = ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false));
                    open_id_opt = Some(id);
                }
                let galley = ui.painter().layout_no_wrap(
                    part_num.clone(),
                    crate::theme::font(&t.type_small),
                    t.text_primary.color32(),
                );
                let pill_size = Vec2::new(
                    (galley.size().x + 2.0 * t.space_2).min(ui.available_width().max(t.space_4)),
                    t.size_control_inline,
                );
                let (pill_rect, pill) = ui.allocate_exact_size(pill_size, Sense::click());
                let tip_label = strings::text(key!("action-part-details"));
                pill.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, part_num));
                let fill = if pill.hovered() || open {
                    t.surface_chrome
                } else {
                    t.surface_panel
                };
                ui.painter()
                    .rect_filled(pill_rect, crate::theme::radius(t.radius_sm), fill.color32());
                ui.painter().rect_stroke(
                    pill_rect,
                    crate::theme::radius(t.radius_sm),
                    crate::theme::stroke(t.border_width, t.border_subtle),
                    egui::StrokeKind::Inside,
                );
                ui.painter().galley(
                    egui::pos2(
                        pill_rect.left() + t.space_2,
                        pill_rect.center().y - galley.size().y / 2.0,
                    ),
                    galley,
                    t.text_primary.color32(),
                );
                let pill = pill.on_hover_cursor(egui::CursorIcon::PointingHand);
                if let (Some(open_id), Some((_, view))) = (open_id_opt, &ctx.part_card) {
                    if pill.clicked() {
                        open = !open;
                        ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
                    }
                    if !open {
                        crate::part_card::hover(pill, || (None, Some((*view).clone())));
                    }
                } else {
                    pill.on_hover_text(tip_label);
                }
            } else if sheet.read_only.is_none() && ctx.part_actions.is_some() {
                ui.add_space(t.space_1);
                let link = egui::Link::new(crate::components::styled(
                    strings::text(key!("props-hero-assign-part")),
                    &t.type_small,
                    t.accent,
                ));
                if ui.add(link).clicked() {
                    events.push(Event::Action("part.choose", json!({})));
                }
            }
        }

        // Card Footer: contextual links and/or read-only reason.
        let is_page = sheet.read_only.is_none() && sheet.header.kinds.as_slice() == [("page".to_owned(), 1)];
        let is_project =
            sheet.read_only.is_none() && sheet.header.kinds.as_slice() == [("project".to_owned(), 1)];
        let active_links: Vec<&ew_viewmodel::actions::ActionItem> = [ctx.link.as_ref(), ctx.style.as_ref()]
            .into_iter()
            .flatten()
            .filter(|i| sheet.read_only.is_none() && i.enabled)
            .collect();
        let part_links = sheet
            .read_only
            .is_none()
            .then_some(ctx.part_actions)
            .flatten()
            .filter(|(_, has_part, _)| *has_part);
        let has_footer = is_page
            || is_project
            || !active_links.is_empty()
            || part_links.is_some()
            || sheet.read_only.is_some();
        if has_footer {
            ui.add_space(t.space_2);
            let y = ui.cursor().top();
            let x_range = ui.available_rect_before_wrap().x_range();
            ui.painter()
                .hline(x_range, y, crate::theme::stroke(t.border_width, t.border_subtle));
            ui.add_space(t.space_2);

            if is_page || is_project || !active_links.is_empty() || part_links.is_some() {
                let small_link = |s: &str, colour: crate::theme::Rgba| {
                    RichText::new(s)
                        .font(crate::theme::font(&t.type_small))
                        .color(colour.color32())
                };
                ui.horizontal_wrapped(|ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    if is_page {
                        let link = egui::Link::new(small_link(
                            strings::text(key!("action-page-title-block")),
                            t.accent,
                        ));
                        if ui.add(link).clicked() {
                            events.push(Event::Action("page.title_block", json!({})));
                        }
                    }
                    for item in &active_links {
                        let link = egui::Link::new(small_link(&item.label, t.accent));
                        if ui.add(link).clicked() {
                            events.push(Event::Action(item.id, item.params.clone()));
                        }
                    }
                    if let Some((dev_id, _, hosts_aux)) = part_links {
                        if ui
                            .add(egui::Link::new(small_link(
                                strings::text(key!("action-part-replace")),
                                t.accent,
                            )))
                            .clicked()
                        {
                            events.push(Event::Action("part.choose", json!({ "use": 0 })));
                        }
                        if hosts_aux
                            && ui
                                .add(egui::Link::new(small_link(
                                    strings::text(key!("action-part-attach-aux")),
                                    t.accent,
                                )))
                                .clicked()
                        {
                            events.push(Event::Action(
                                "part.attach_aux",
                                json!({ "device": dev_id.to_string() }),
                            ));
                        }
                    }
                    if is_project {
                        ui.label(small_link(
                            strings::text(key!("props-sections")),
                            t.text_secondary,
                        ));
                        for (number, title) in ctx.project_sections {
                            let label = format!("{number} {title}");
                            if ui.add(egui::Link::new(small_link(&label, t.accent))).clicked() {
                                events.push(Event::Action("section.edit", json!({ "number": number })));
                            }
                        }
                        if ui
                            .add(egui::Link::new(small_link(
                                strings::text(key!("action-section-new")),
                                t.accent,
                            )))
                            .clicked()
                        {
                            events.push(Event::Action("section.new", serde_json::Value::Null));
                        }
                    }
                });
            }
            if let Some(r) = &sheet.read_only {
                egui::Frame::new()
                    .fill(t.warning_subtle.color32())
                    .corner_radius(crate::theme::radius(t.radius_sm))
                    .inner_margin(egui::Margin::symmetric(
                        crate::theme::margin_px(t.space_2),
                        crate::theme::margin_px(t.space_1),
                    ))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(crate::components::styled(r, &t.type_small, t.warning)).wrap(),
                        );
                    });
            }
        }
    }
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
                block: "Wire list".to_owned(),
            },
            actions: Vec::new(),
            route: EditRoute::ReadOnly(FieldReadOnly::Identity),
            identifier: false,
            source: None,
            named_reference: false,
            label: None,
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

    /// The header drawn `width` wide: its warning chip's width and its word's, the source chip's width and the title's
    /// shortest form's.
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
                    PropertiesPane::header(ui, &sheet, HeaderContext::default(), &mut Vec::new());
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
        // Wider than the title and the worded chip need, narrower than that with the source chip beside them.
        let width = 4.0 * t.space_3 + t.icon_sm + t.space_icon + title + t.space_2 + chip + source / 2.0;
        let (chip, word, _, _) = header_at(width);
        assert!(
            chip < word,
            "at {width} the warning chip keeps its word and the title is cut"
        );
    }
}
