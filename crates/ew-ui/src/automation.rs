// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The dialog contents of the automation workspaces, drawn inside the one dialog frame
//! ([`crate::dialog`]) from the shell's views. A station's rack is no dialog: it is a view in a canvas tab
//! ([`crate::station_view`]).

use egui::{RichText, ScrollArea, Ui};
use ew_viewmodel::key;
use ew_viewmodel::strings;
use serde_json::json;

use crate::app::Event;
use crate::theme;

/// The PLC import's preview (doc 10 §6): one tab per list with its count (Changed, Conflicts, Removed, Parking), then
/// the shown tab's rows: a change's object and field with the project's and the file's value and what the merge makes
/// of it; a conflict's choice between keeping the project's value and taking the file's; a removed object; a parked
/// object, with Create where it can be created unplaced.
pub(crate) fn plc_import(
    ui: &mut Ui,
    card: &ew_viewmodel::shell::plc::plc_exchange::PlcImportCard,
    events: &mut Vec<Event>,
) {
    use ew_viewmodel::shell::plc::plc_exchange::ImportTab;
    let t = theme::current(ui.ctx());
    let small = |text: String, colour: theme::Rgba| {
        RichText::new(text)
            .font(theme::font(&t.type_small))
            .color(colour.color32())
    };
    // "The file is complete" (doc 10 §4.4) makes the preview again: what the file lacks is then removed.
    let mut complete = card.complete;
    if ui
        .checkbox(&mut complete, strings::text(key!("plc-import-complete")))
        .changed()
    {
        events.push(Event::Action(
            "plc.import",
            json!({ "path": card.path, "complete": complete }),
        ));
    }
    if let Some(why) = card.refusal.as_ref().and_then(ew_viewmodel::strings::Kept::words) {
        ui.label(small(strings::sentence_start(&why).into_owned(), t.error));
    }
    ui.horizontal(|ui| {
        for tab in ImportTab::ALL {
            let label = strings::format(tab.label_key(), &[&card.count(tab).to_string()]);
            let on = card.tab == tab;
            let r = ui.selectable_label(on, label.clone());
            if r.clicked() {
                events.push(Event::Action("plc.import_tab", json!({ "tab": tab.word() })));
            }
        }
    });
    ScrollArea::vertical()
        .max_height(ui.ctx().content_rect().height() * crate::theme::shares::LIST_HEIGHT_SHARE)
        .auto_shrink([false, true])
        .show(ui, |ui| match card.tab {
            tab if card.count(tab) == 0 => {
                ui.label(small(
                    strings::text(key!("plc-import-empty")).to_owned(),
                    t.text_secondary,
                ));
            }
            ImportTab::Changed | ImportTab::Conflicts => {
                let rows = if card.tab == ImportTab::Changed {
                    &card.changes
                } else {
                    &card.conflicts
                };
                for c in rows {
                    ui.label(small(ew_viewmodel::shell::text_words(&c.text), t.text_primary));
                    ui.horizontal_wrapped(|ui| {
                        // Which value is the project's and which the file's, in words.
                        let none = || strings::text(key!("plc-import-no-value")).to_owned();
                        let side = |v: &str| if v.is_empty() { none() } else { v.to_owned() };
                        let sides =
                            strings::format(key!("plc-import-sides"), &[&side(&c.ours), &side(&c.theirs)]);
                        ui.label(small(sides, t.text_primary));
                        let state = strings::text(ew_viewmodel::strings::Key::run_time(c.state.key()));
                        ui.label(small(format!("· {state}"), t.text_tertiary));
                    });
                    if card.tab == ImportTab::Changed
                        && let Some(why) = c.refused_words()
                    {
                        ui.label(small(why, t.error));
                    }
                    if card.tab == ImportTab::Conflicts {
                        // The side Apply takes: the one chosen, else the merge's default (the file's value
                        // only where it can be taken, else the reason why not).
                        let chosen = card.choices.get(&c.id).map_or(c.default, String::as_str);
                        ui.horizontal_wrapped(|ui| {
                            for (word, key) in [
                                ("ours", key!("plc-import-keep-ours")),
                                ("theirs", key!("plc-import-take-theirs")),
                            ] {
                                if word == "theirs"
                                    && let Some(why) = c.refused_words()
                                {
                                    ui.label(small(why, t.text_secondary));
                                    continue;
                                }
                                if ui.radio(chosen == word, strings::text(key)).clicked() {
                                    events.push(Event::Action(
                                        "plc.import_choose",
                                        json!({ "id": c.id, "choice": word }),
                                    ));
                                }
                            }
                        });
                    }
                    ui.add_space(t.space_2);
                }
            }
            ImportTab::Removed => {
                for r in &card.removed {
                    ui.label(small(ew_viewmodel::shell::text_words(r), t.text_primary));
                }
            }
            ImportTab::Parking => {
                for p in &card.parking {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(small(ew_viewmodel::shell::text_words(&p.text), t.text_primary));
                        let why = if p.ambiguous {
                            key!("plc-import-ambiguous")
                        } else {
                            key!("plc-import-unmatched")
                        };
                        ui.label(small(format!("· {}", strings::text(why)), t.text_tertiary));
                        if p.creatable {
                            let mut create = card.choices.get(&p.id).is_some_and(|c| c == "create");
                            if ui
                                .checkbox(&mut create, strings::text(key!("plc-import-create")))
                                .changed()
                            {
                                let mut params = json!({ "id": p.id });
                                if create {
                                    params["choice"] = json!("create");
                                }
                                events.push(Event::Action("plc.import_choose", params));
                            }
                        }
                    });
                }
            }
        });
}

/// Propose fittings…' preview (doc 11 §2.4 rule 8, §7) under its sentence: one row per group of open ends, its thread,
/// its tube size and how many ends, and the fitting it gets as a choice list (the fits in their order, each with the
/// library it comes from, then None); a group no part fits says so in its row. Under them the Not proposed part: a
/// heading, then a line per reason an end gets no fitting.
pub(crate) fn propose_fittings(
    ui: &mut Ui,
    card: &ew_viewmodel::shell::fluid::dialogs::ProposeCard,
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    if !card.rows.is_empty() {
        propose_rows(ui, card, events);
    }
    if !card.not_proposed.is_empty() {
        ui.add_space(t.space_4);
        ui.label(crate::components::group_label(
            &t,
            strings::text(key!("propose-fittings-not-proposed")),
        ));
        for line in &card.not_proposed {
            ui.label(line);
        }
    }
}

/// Propose fittings…' rows: one per group of open ends, its fitting a choice list.
fn propose_rows(
    ui: &mut Ui,
    card: &ew_viewmodel::shell::fluid::dialogs::ProposeCard,
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    ui.add_space(t.space_2);
    egui::Grid::new("propose-fittings")
        .num_columns(4)
        .spacing(egui::vec2(t.space_4, t.space_2))
        .show(ui, |ui| {
            for key in [
                key!("propose-fittings-thread"),
                key!("propose-fittings-tube"),
                key!("propose-fittings-ends"),
                key!("propose-fittings-fitting"),
            ] {
                ui.label(crate::components::group_label(&t, strings::text(key)));
            }
            ui.end_row();
            let none = strings::choice_text("none");
            for (i, ((row, chosen), group)) in card
                .rows
                .iter()
                .zip(&card.chosen)
                .zip(&card.proposal.groups)
                .enumerate()
            {
                ui.label(&row.thread);
                ui.label(&row.tube);
                ui.label(row.ends.to_string());
                if row.offers.is_empty() {
                    ui.label(
                        RichText::new(strings::text(key!("propose-fittings-no-fit")))
                            .color(t.text_secondary.color32()),
                    );
                } else {
                    let shown = chosen
                        .and_then(|c| row.offers.get(c))
                        .map_or(none.as_str(), |(words, _)| words.as_str());
                    // Named by its column and its group ("Fitting, G1/8 6 mm").
                    let name = strings::format(
                        key!("form-table-cell"),
                        &[
                            strings::text(key!("propose-fittings-fitting")),
                            &format!("{} {}", row.thread, row.tube),
                        ],
                    );
                    let combo = crate::components::choice(
                        ui,
                        egui::ComboBox::from_id_salt(("propose-fitting", i)).selected_text(shown),
                        |ui| {
                            for (at, (words, library)) in row.offers.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    let picked =
                                        crate::components::choice_row(ui, *chosen == Some(at), words);
                                    if !library.is_empty() {
                                        ui.label(crate::components::small_secondary(&t, library));
                                    }
                                    if picked.clicked()
                                        && *chosen != Some(at)
                                        && let Some(offer) = group.offers.get(at)
                                    {
                                        events.push(Event::Action(
                                            "fluid.propose_fittings",
                                            json!({ "group": i + 1, "part": offer.number }),
                                        ));
                                    }
                                });
                            }
                            if crate::components::choice_row(ui, chosen.is_none(), &none).clicked()
                                && chosen.is_some()
                            {
                                events.push(Event::Action(
                                    "fluid.propose_fittings",
                                    json!({ "group": i + 1, "part": "" }),
                                ));
                            }
                        },
                    );
                    combo
                        .response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
                }
                ui.end_row();
            }
        });
}
