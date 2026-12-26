// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Jobs pane: one entry per PDF export, oldest first, with the kind, the file's base name,
//! the revision it runs on, the progress (`page 12 of 36`, or the phase while it is indeterminate), the elapsed time
//! (the window's clock only) and Cancel while it runs; a finished entry keeps its result (the pages and size with Open,
//! "cancelled. No file was written.", or the failure's cause).
//!
//! **Accessibility.** The pane is a `Group` named "Jobs"; a running entry is a `ProgressIndicator` named `<kind>
//! <name>` with its value in per cent; the buttons are named by their text.

use std::collections::BTreeMap;

use egui::Ui;
use ew_viewmodel::jobs::{JobEntry, JobStatus};
use ew_viewmodel::key;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::{status, strings};
use serde_json::json;

use crate::app::Event;

/// Paints the Jobs pane of `shell`: `started` holds the frame time (seconds) the window first saw each running job,
/// `now` this frame's.
pub fn show(
    ui: &mut Ui,
    shell: &ShellModel,
    started: &BTreeMap<u64, f64>,
    now: f64,
    events: &mut Vec<Event>,
) {
    let rect = ui.available_rect_before_wrap();
    let pane = crate::focus::node_in(
        ui,
        shell,
        ew_viewmodel::shell::Focus::Stop(ew_viewmodel::shell::Stop::Jobs),
        rect,
        strings::text(key!("pane-jobs")),
    );
    let pane_id = pane.id;
    ui.scope_builder(egui::UiBuilder::new().accessibility_parent(pane_id), |ui| {
        let jobs = shell.jobs();
        if jobs.entries().next().is_none() {
            crate::components::empty_state(
                ui,
                crate::icons::IconId::file_type_pdf,
                strings::text(key!("empty-jobs")),
                strings::text(key!("empty-jobs-text")),
                None,
            );
            return;
        }
        let room = ui.available_rect_before_wrap();
        // An entry is inset from the pane's edges as the other panes' rows are (`space.4`).
        let inset = egui::Margin::symmetric(
            crate::theme::margin_px(crate::theme::current(ui.ctx()).space_4),
            0,
        );
        let list = egui::ScrollArea::vertical()
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for e in jobs.entries() {
                    egui::Frame::new().inner_margin(inset).show(ui, |ui| {
                        entry(
                            ui,
                            e,
                            started
                                .get(&e.number)
                                .map(|t| std::time::Duration::from_secs_f64((now - t).max(0.0))),
                            events,
                        );
                    });
                    ui.separator();
                }
            });
        // The dock follows the list's height.
        crate::dock::report_content(
            ui,
            ew_viewmodel::layout::PaneKind::Jobs,
            room,
            list.content_size.y,
        );
    });
}

/// One entry: its heading line, then the progress and Cancel, or the result.
fn entry(ui: &mut Ui, e: &JobEntry, elapsed: Option<std::time::Duration>, events: &mut Vec<Event>) {
    let kind = strings::text(e.kind.label_key());
    let name = strings::format(key!("job-name"), &[kind, &e.name]);
    ui.horizontal_wrapped(|ui| {
        ui.strong(&name);
        ui.label(strings::format(key!("job-as-of"), &[&e.rev.to_string()]));
    });
    match &e.status {
        JobStatus::Running => {
            let progress = e.progress().unwrap_or_default();
            let (fraction, text) = if progress.total > 0 {
                (
                    progress.done as f32 / progress.total as f32,
                    strings::format(
                        key!("job-progress"),
                        &[&progress.done.to_string(), &progress.total.to_string()],
                    ),
                )
            } else {
                (0.0, status::phase_text(progress.phase))
            };
            ui.horizontal(|ui| {
                ui.add(
                    egui::ProgressBar::new(fraction)
                        .desired_width(220.0)
                        .animate(progress.total == 0)
                        .text(name.clone()),
                );
                ui.label(text);
                if let Some(d) = elapsed {
                    ui.label(strings::format(key!("job-elapsed"), &[&d.as_secs().to_string()]));
                }
                if crate::components::button(
                    ui,
                    crate::components::Kind::Secondary,
                    strings::text(key!("job-cancel")),
                    None,
                    0.0,
                )
                .clicked()
                {
                    events.push(Event::Action("jobs.cancel", json!({ "job": e.number })));
                }
            });
        }
        // Doc 16a §6.19: a finished entry names its outcome as a status badge next to its
        // result.
        JobStatus::Done { pages, kib, now } => {
            ui.horizontal_wrapped(|ui| {
                crate::components::status_badge(ui, crate::components::Badge::Done);
                // A table's end names its size only; a package's the files it holds.
                ui.label(match pages {
                    Some(files) if matches!(e.kind, ew_viewmodel::jobs::JobKind::Package { .. }) => {
                        strings::format_counted(ew_viewmodel::count_key!("job-done-package"), *files, &[])
                    }
                    Some(pages) => strings::format_counted(
                        ew_viewmodel::count_key!("job-done"),
                        *pages,
                        &[&kib.to_string()],
                    ),
                    None => strings::format(key!("job-done-table"), &[&kib.to_string()]),
                });
                if let Some(m) = now {
                    ui.label(strings::format(
                        key!("job-now"),
                        &[&e.rev.to_string(), &m.to_string()],
                    ));
                }
                if crate::components::button(
                    ui,
                    crate::components::Kind::Secondary,
                    strings::text(key!("toast-open")),
                    None,
                    0.0,
                )
                .clicked()
                {
                    events.push(Event::Action("jobs.open_result", json!({ "job": e.number })));
                }
            });
        }
        JobStatus::Cancelled => {
            ui.horizontal_wrapped(|ui| {
                crate::components::status_badge(ui, crate::components::Badge::Cancelled);
                ui.label(strings::text(key!("job-cancelled")));
            });
        }
        JobStatus::Failed(cause) => {
            ui.horizontal_wrapped(|ui| {
                crate::components::status_badge(ui, crate::components::Badge::Failed);
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    strings::format(key!("job-failed"), &[cause]),
                );
            });
        }
    }
}
