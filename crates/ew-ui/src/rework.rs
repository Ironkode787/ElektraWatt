// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Rework list… dialog's own content (doc 13 §3.5, §12; doc 16a §6.12, §6.21): Compare with (the releases whose
//! archive is found, newest first, and Archive file…), the work at a glance, a line for every step in the order of work,
//! the rows under the headings of a table, and the line of what is not listed; or why there is no list.
//! Export… and Close are the dialog's buttons.

use egui::Ui;
use ew_viewmodel::key;
use ew_viewmodel::shell::outputs::rework::{Against, ReworkDialog};
use ew_viewmodel::strings;
use serde_json::json;

use crate::app::Event;
use crate::components;

/// The share of the window's height the rows take before they scroll.
const ROWS_HEIGHT_SHARE: f32 = 0.5;

/// A heading across a row of the grid: its words in the headings' style, painted from the row's first cell over the
/// cells beside it, which the row leaves empty, so that the first column keeps the width of the actions.
fn row_heading(ui: &mut Ui, t: &crate::theme::Tokens, words: &str) {
    let text: egui::WidgetText = components::small_secondary(t, words).strong().into();
    let galley = text.into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let (rect, response) = ui.allocate_exact_size(egui::vec2(0.0, galley.size().y), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    ui.painter().galley(rect.min, galley, ui.visuals().text_color());
}

/// A cell of one line that hangs from its row's top; a lone label the grid centres.
fn from_the_top(ui: &mut Ui, words: egui::RichText) {
    ui.vertical(|ui| ui.add(egui::Label::new(words).extend()));
}

/// The dialog's content.
pub(crate) fn body(ui: &mut Ui, d: &ReworkDialog, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    ui.horizontal(|ui| {
        ui.label(components::body_secondary(
            &t,
            strings::text(key!("rework-compare-with")),
        ));
        let chosen = match &d.against {
            Against::Release(i) => d.releases.get(*i).map(|(_, w)| w.clone()).unwrap_or_default(),
            Against::File(path) => path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            Against::Nothing => String::new(),
        };
        if !d.releases.is_empty() {
            let combo = egui::ComboBox::from_id_salt("rework-compare-with").selected_text(&chosen);
            components::choice(ui, combo, |ui| {
                for (i, (release, words)) in d.releases.iter().enumerate() {
                    let on = d.against == Against::Release(i);
                    if components::choice_row(ui, on, words).clicked() && !on {
                        events.push(Event::Action("rework.show", json!({ "revision": release.label })));
                    }
                }
            });
        }
        if ui.button(strings::text(key!("rework-archive-file"))).clicked() {
            events.push(Event::Action("rework.archive", json!({})));
        }
        // What it compares with by its name alone: the release's label, the archive file's name.
        let name = match &d.against {
            Against::Release(i) => d.releases.get(*i).map(|(r, _)| r.label.clone()),
            Against::File(_) => Some(chosen.clone()),
            Against::Nothing => None,
        };
        if let (Some(name), true) = (name, d.list.is_ok()) {
            ui.label(components::small_secondary(
                &t,
                strings::format(key!("rework-against"), &[&name]),
            ));
        }
    });
    ui.add_space(t.space_3);
    let list = match &d.list {
        Ok(list) => list,
        Err(why) => {
            ui.add(egui::Label::new(components::body(&t, why)).wrap());
            return;
        }
    };
    // What the list does not compare: a list without work says it too, so that nobody reads it as "nothing changed".
    let not_listed = |ui: &mut Ui| {
        ui.add_space(t.space_2);
        ui.add(egui::Label::new(components::body(&t, &list.not_listed)).wrap());
    };
    if list.rows.is_empty() {
        ui.add(egui::Label::new(components::body(&t, &list.nothing)).wrap());
        not_listed(ui);
        return;
    }
    // A step without work says so: its missing heading below is no missing page.
    egui::Grid::new("rework-work")
        .num_columns(2)
        .spacing(egui::vec2(t.space_4, t.space_1))
        .min_row_height(0.0)
        .show(ui, |ui| {
            for (step, counts) in &list.work {
                from_the_top(ui, components::body_secondary(&t, step));
                ui.add(egui::Label::new(components::body(&t, counts)).wrap());
                ui.end_row();
            }
        });
    ui.add_space(t.space_2);
    let room = ui.ctx().content_rect().height() * ROWS_HEIGHT_SHARE;
    egui::ScrollArea::both()
        .max_height(room)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new("rework-rows")
                .num_columns(list.header.len())
                .spacing(egui::vec2(t.space_4, t.space_4))
                .min_row_height(0.0)
                .show(ui, |ui| {
                    for heading in &list.header {
                        ui.label(components::small_secondary(&t, heading).strong());
                    }
                    ui.end_row();
                    for row in &list.rows {
                        // A step of the work with its count heads its rows.
                        if row.heading {
                            row_heading(ui, &t, &row.cells.join(""));
                            ui.end_row();
                            continue;
                        }
                        for (i, cell) in row.cells.iter().enumerate() {
                            // The action leads the row; the change takes the rest of the width, and why the row is
                            // there stands under it, read as the change is (doc 16a §4: primary text for what must be
                            // read).
                            if i == 0 {
                                from_the_top(ui, components::body_strong(&t, cell));
                            } else if i + 1 == row.cells.len() {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = t.space_1;
                                    // A row whose only words are why it is there (Check length) starts with them.
                                    if !cell.is_empty() || row.because.is_empty() {
                                        ui.add(egui::Label::new(components::body(&t, cell)).wrap());
                                    }
                                    if !row.because.is_empty() {
                                        let line =
                                            strings::format(key!("rework-because-line"), &[&row.because]);
                                        ui.add(egui::Label::new(components::body(&t, line)).wrap());
                                    }
                                });
                            } else {
                                from_the_top(ui, components::body(&t, cell));
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    not_listed(ui);
    // The label files of these changes (doc 13 §5.4): Labels… on what the list compares with.
    let against = match &d.against {
        Against::Release(i) => d.releases.get(*i).map(|(r, _)| json!({ "since": r.label })),
        Against::File(path) => Some(json!({ "archive": path.to_string_lossy() })),
        Against::Nothing => None,
    };
    if let Some(params) = against
        && ui.button(strings::text(key!("rework-labels"))).clicked()
    {
        events.push(Event::Action("labels.show", params));
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;
    use ew_viewmodel::shell::outputs::rework::{ReworkList, ReworkRow};

    use super::*;

    /// A row of the list: a heading's words alone, or the action, the number and the change.
    fn row(cells: &[&str], heading: bool) -> ReworkRow {
        ReworkRow {
            cells: cells.iter().map(|c| (*c).to_owned()).collect(),
            because: String::new(),
            heading,
        }
    }

    /// The dialog's content, drawn at rest.
    fn shown(d: ReworkDialog) -> Harness<'static> {
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        let mut ready = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1200.0, 600.0))
            .build_ui(move |ui| {
                // The fonts apply from the next pass: the first draws nothing.
                if !ready {
                    crate::fonts::install(ui.ctx());
                    crate::theme::install(ui.ctx(), &t);
                    ready = true;
                    return;
                }
                body(ui, &d, &mut Vec::new());
            });
        h.run();
        h
    }

    /// A row of several lines hangs from its top, its action beside the first line of its change, and stands further
    /// from the next row than its own lines stand from each other.
    #[test]
    fn a_row_of_several_lines_is_one_block() {
        let two = |action: &str, change: &str| ReworkRow {
            because: "its cable gives its colour".to_owned(),
            ..row(&[action, "", change], false)
        };
        let h = shown(ReworkDialog {
            releases: Vec::new(),
            against: Against::Nothing,
            list: Ok(ReworkList {
                work: Vec::new(),
                nothing: String::new(),
                header: vec!["Action".to_owned(), "No.".to_owned(), "Change".to_owned()],
                rows: vec![
                    two("Change core", "core 1 → 2"),
                    two("Move end", "moved"),
                    two("Check length", ""),
                ],
                not_listed: "…".to_owned(),
            }),
        });
        let action = h.get_by_label("Change core").rect();
        let change = h.get_by_label("core 1 → 2").rect();
        assert!((action.top() - change.top()).abs() < 1.0, "{action} {change}");
        let because = strings::format(key!("rework-because-line"), &["its cable gives its colour"]);
        let alone = (h.get_all_by_label(&because).last()).expect("the reason").rect();
        let because = (h.get_all_by_label(&because).next()).expect("the reason").rect();
        let next = h.get_by_label("Move end").rect();
        assert!(
            next.top() - because.bottom() > 2.0 * (because.top() - change.bottom()),
            "{change} {because} {next}"
        );
        // Without a change of its own the reason stands beside the action.
        let check = h.get_by_label("Check length").rect();
        assert!((check.top() - alone.top()).abs() < 1.0, "{check} {alone}");
    }

    /// The dialog shows the work at a glance, every step numbered with what it counts, so that a step without rows
    /// ("1, 4") reads as an empty step; each step that has rows heads them.
    #[test]
    fn the_dialog_shows_the_order_of_work() {
        let step = |name: &str, counts: &str| (name.to_owned(), counts.to_owned());
        let d = ReworkDialog {
            releases: Vec::new(),
            against: Against::Nothing,
            list: Ok(ReworkList {
                work: vec![
                    step("1. Drill and mount", "1 device to mount"),
                    step("2. Pull, take out and exchange", "nothing"),
                    step("4. Add and replace", "1 wire to add"),
                ],
                nothing: String::new(),
                header: vec!["Action".to_owned(), "No.".to_owned(), "Change".to_owned()],
                rows: vec![
                    row(&["1. Drill and mount (1)"], true),
                    row(&["Mount device", "-102S3", "place missing"], false),
                    row(&["4. Add and replace (1)"], true),
                    row(&["Add", "102.10", ""], false),
                ],
                not_listed: "Not on this list, so see the drawings: …".to_owned(),
            }),
        };
        let h = shown(d);
        let empty = h.get_by_label("2. Pull, take out and exchange").rect();
        let nothing = h.get_by_label("nothing").rect();
        assert!((empty.top() - nothing.top()).abs() < 2.0, "{empty} {nothing}");
        let _ = h.get_by_label("4. Add and replace (1)");
        let _ = h.get_by_label("Not on this list, so see the drawings: …");
    }
}
