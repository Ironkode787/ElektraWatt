// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the window paints of the tool framework besides the shared marks: the tool
//! overlay's marks in the renderer's form and the tool strip. The overlay's text labels, the kept preview's semantic
//! ghost and the link preview's frame are canvas chips ([`crate::canvas_chips`]).

use crate::app::Event;
use crate::components::Tip as _;
use crate::fields::{TypedField, field_id, kept_field};
use egui::Ui;
use ew_render2d::overlay::{Dash, MarkerKind, ToolMark, ToolToken};
use ew_viewmodel::key;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::strings;
use ew_viewmodel::tools::{self, BINDABLE, Overlay, OverlayItem};

/// The renderer's token of a tool token.
fn token(t: tools::Token) -> ToolToken {
    match t {
        tools::Token::Ghost => ToolToken::Ghost,
        tools::Token::Snap => ToolToken::Snap,
        tools::Token::Measure => ToolToken::Measure,
        tools::Token::RubberBand => ToolToken::RubberBand,
        tools::Token::Selection => ToolToken::Selection,
    }
}

fn dash(d: tools::Dash) -> Dash {
    match d {
        tools::Dash::Solid => Dash::Solid,
        tools::Dash::Dashed => Dash::Dashed,
        tools::Dash::Dotted => Dash::Dotted,
    }
}

/// The overlay's marks for `ew-render2d` (labels left out: the window draws them as chips); `snapper` is the page's,
/// which maps a floating outline (`Paths`, page nm) to the sheet.
pub fn marks(overlay: &Overlay, snapper: &tools::Snapper) -> Vec<ToolMark> {
    overlay
        .items
        .iter()
        .filter_map(|item| {
            Some(match item {
                OverlayItem::Line { a, b, style } => ToolMark::Line {
                    a: *a,
                    b: *b,
                    dash: dash(style.dash),
                    token: token(style.token),
                },
                OverlayItem::Polyline { points, style } => ToolMark::Polyline {
                    points: points.clone(),
                    dash: dash(style.dash),
                    token: token(style.token),
                },
                OverlayItem::Rect { r, style } => ToolMark::Rect {
                    r: *r,
                    dash: dash(style.dash),
                    token: token(style.token),
                },
                OverlayItem::Chosen { r } => ToolMark::Chosen { r: *r },
                OverlayItem::Ghost { rects, offset } => ToolMark::Ghost {
                    rects: rects.clone(),
                    offset: *offset,
                },
                OverlayItem::Marker { at, kind } => ToolMark::Marker {
                    at: *at,
                    kind: match kind {
                        tools::MarkerKind::Grid => MarkerKind::Grid,
                        tools::MarkerKind::Cp => MarkerKind::Cp,
                        tools::MarkerKind::Junction => MarkerKind::Junction,
                    },
                },
                OverlayItem::Grip { at, hot } => ToolMark::Grip { at: *at, hot: *hot },
                OverlayItem::Fade { r } => ToolMark::Fade { r: *r },
                OverlayItem::Paths { paths, transform } => ToolMark::Paths {
                    paths: tools::paths_on_sheet(paths, *transform, snapper),
                },
                // The window's highlights are painted by the canvas, the labels as chips.
                OverlayItem::Label { .. } | OverlayItem::Highlight { .. } => return None,
            })
        })
        .collect()
}

/// The marks the canvas of `group` shows: the active tool's overlay on the focused group only, and the routes an open
/// Route card plans, solid in the ghost token over the dashed lines they replace; a cabinet's card's ways, the row
/// `hovered` in the Preview tab alone.
pub fn marks_of(
    shell: &ShellModel,
    group: usize,
    hovered: Option<ew_viewmodel::ew_api::output::Uuid>,
) -> Vec<ToolMark> {
    let mut out = if shell.area().map(|a| a.focused) == Some(group)
        && let Some(c) = shell.canvas_of(group)
    {
        marks(shell.tool_overlay(), &c.page().snapper)
    } else {
        Vec::new()
    };
    out.extend(
        shell
            .route_preview(group)
            .into_iter()
            .map(|points| ToolMark::Polyline {
                points,
                dash: Dash::Solid,
                token: ToolToken::Ghost,
            }),
    );
    // What a cut holds, outlined until its paste moves it (doc 06 §3.6).
    out.extend(
        (shell.cut_rects(group).into_iter()).map(|r| ToolMark::Waiting { r }),
    );
    out.extend(cabinet_marks(shell, group, hovered));
    // The Drive card's column in the ghost token, its frame dashed without an actuator, its part outside the drawing
    // area hatched (doc 11 §7.1 rule 15); what it would cross is the conflict overlay's.
    let drive = shell.drive_marks(group);
    let lines = drive.lines.into_iter().map(|points| (points, Dash::Solid));
    out.extend(
        lines
            .chain((!drive.frame.is_empty()).then_some((drive.frame, Dash::Dashed)))
            .map(|(points, dash)| ToolMark::Polyline {
                points,
                dash,
                token: ToolToken::Ghost,
            }),
    );
    out.extend(drive.outside.into_iter().map(|(a, b)| ToolMark::Hatch {
        r: ew_units::Rect::from_points(
            ew_units::Pt2::new(ew_units::Nm(a.0), ew_units::Nm(a.1)),
            ew_units::Pt2::new(ew_units::Nm(b.0), ew_units::Nm(b.1)),
        ),
        token: ToolToken::Stale,
    }));
    // A selected duct's fullest piece, hatched (doc 12-3d §12.5).
    if let Some(c) = shell.canvas_of(group) {
        let snapper = &c.page().snapper;
        out.extend(shell.selected_duct_marks(group).into_iter().map(|m| {
            let [a, b] = m.piece.map(|p| snapper.page_to_sheet(p));
            ToolMark::Hatch {
                r: ew_units::Rect::from_points(
                    ew_units::Pt2::new(ew_units::Nm(a.0), ew_units::Nm(a.1)),
                    ew_units::Pt2::new(ew_units::Nm(b.0), ew_units::Nm(b.1)),
                ),
                token: ToolToken::Stale,
            }
        }));
    }
    // The ways of the wires at the selected placements, in the selection's accent; one that no longer holds dashed.
    if let Some(c) = shell.canvas_of(group) {
        let snapper = &c.page().snapper;
        out.extend(
            shell
                .selected_ways(group)
                .into_iter()
                .map(|(points, stale)| ToolMark::Polyline {
                    points: points.iter().map(|p| snapper.page_to_sheet(*p)).collect(),
                    dash: if stale { Dash::Dashed } else { Dash::Solid },
                    token: ToolToken::Selection,
                }),
        );
    }
    out
}

/// The ways an open cabinet Route card plans, in the ghost token, each in its duct's lane; the row picked or hovered
/// (`hovered`) shows its way alone, in the selection's accent (doc 12 §12.5).
fn cabinet_marks(
    shell: &ShellModel,
    group: usize,
    hovered: Option<ew_viewmodel::ew_api::output::Uuid>,
) -> Vec<ToolMark> {
    let marks = shell.cabinet_marks(group);
    let Some(c) = shell.canvas_of(group) else {
        return Vec::new();
    };
    let snapper = &c.page().snapper;
    let picked: Vec<usize> = marks
        .ways
        .iter()
        .enumerate()
        .filter(|(i, (_, picked))| {
            *picked || hovered.is_some_and(|h| shell.cabinet_way_wire(group, *i) == Some(h))
        })
        .map(|(i, _)| i)
        .collect();
    marks
        .ways
        .iter()
        .enumerate()
        .filter(|(i, _)| picked.is_empty() || picked.contains(i))
        .map(|(i, (points, _))| ToolMark::Polyline {
            points: points.iter().map(|p| snapper.page_to_sheet(*p)).collect(),
            dash: Dash::Solid,
            token: if picked.contains(&i) {
                ToolToken::Selection
            } else {
                ToolToken::Ghost
            },
        })
        .collect()
}

/// The Text tool's binding in the tool options (the tool strip): one choice per [`BINDABLE`] name and "-" for none.
pub(crate) fn text_fields(ui: &mut Ui, current_bind: Option<&str>, events: &mut Vec<Event>) {
    crate::components::choice(
        ui,
        egui::ComboBox::from_label(strings::text(key!("action-text-bind")))
            .selected_text(current_bind.unwrap_or("-")),
        |ui| {
            if crate::components::choice_row(ui, current_bind.is_none(), "-").clicked() {
                events.push(Event::Action("text.bind", serde_json::json!({ "bind": "" })));
            }
            for name in BINDABLE {
                if crate::components::choice_row(ui, current_bind == Some(name), name).clicked() {
                    events.push(Event::Action("text.bind", serde_json::json!({ "bind": name })));
                }
            }
        },
    );
}

/// The Tube tool's fields on the tool options card (doc 11 §7, §2.4 rules 1 to 3): its Line kind and its Tube, each
/// choice sent as `tool.fluid_line`. The Tube list holds Default (where the project or a medium names one), the tubes
/// In this project, then those of the Libraries with the library's name at the right, then New tube part…. In a
/// project that names no default tube the list opens by itself under its line, with Make this the project's default
/// (ticked); closed without a pick the field reads No size, and the list stays shut from then on.
pub(crate) fn tube_fields(ui: &mut Ui, card: &ew_viewmodel::shell::fluid::TubeCard, events: &mut Vec<Event>) {
    let t = crate::theme::current(ui.ctx());
    let fluid_line = |params: serde_json::Value| Event::Action("tool.fluid_line", params);
    let shown = card
        .line_kinds
        .iter()
        .find(|(w, _)| *w == card.line_kind)
        .map_or("", |(_, words)| words.as_str());
    let label = ui.label(strings::text(key!("tube-card-line-kind")));
    let kinds = crate::components::choice(
        ui,
        egui::ComboBox::from_id_salt("tube-line-kind").selected_text(shown),
        |ui| {
            for (word, words) in &card.line_kinds {
                let chosen = *word == card.line_kind;
                if crate::components::choice_row(ui, chosen, words).clicked() && !chosen {
                    events.push(fluid_line(serde_json::json!({ "line_kind": word })));
                }
            }
        },
    );
    kinds.response.labelled_by(label.id);
    let label = ui.label(strings::text(key!("tube-card-tube")));
    let tick_id = egui::Id::unique("tube-card-make-default");
    let mut tick = ui.data(|d| d.get_temp::<bool>(tick_id)).unwrap_or(true);
    let mut picked = false;
    let combo = crate::components::choice(
        ui,
        // Its tick is set before the pick, so a click in the list leaves it open; a pick closes it.
        egui::ComboBox::from_id_salt("tube-card-tube")
            .selected_text(&card.tube)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
        |ui| {
            // The first tube of a project with no default: what the list asks, over its rows.
            if card.first {
                ui.label(crate::components::small_secondary(
                    &t,
                    strings::text(key!("tube-card-first")),
                ));
                ui.separator();
            }
            // A row: the tube's words, and in a column of its own the library it comes from, so that the list is as
            // wide as its widest row.
            let mut pick = |ui: &mut Ui, chosen: bool, words: &str, value: &str, library: &str| {
                let row = crate::components::choice_row(ui, chosen, words);
                ui.label(crate::components::small_secondary(&t, library));
                ui.end_row();
                if row.clicked() {
                    picked = true;
                    ui.close();
                    let mut params = serde_json::json!({ "tube": value });
                    if card.first && tick && value != "default" {
                        params["make_default"] = serde_json::json!(true);
                    }
                    events.push(fluid_line(params));
                }
            };
            egui::Grid::new("tube-card-rows").num_columns(2).show(ui, |ui| {
                if let Some(default) = &card.default {
                    pick(ui, card.chosen == "default", default, "default", "");
                }
                for (heading, entries) in [
                    (key!("tube-card-held"), &card.held),
                    (key!("tube-card-libraries"), &card.libraries),
                ] {
                    if entries.is_empty() {
                        continue;
                    }
                    ui.label(crate::components::group_label(&t, strings::text(heading)));
                    ui.end_row();
                    for e in entries {
                        pick(ui, card.chosen == e.part, &e.words, &e.part, &e.library);
                    }
                }
            });
            ui.separator();
            let new = crate::components::button_with_icon(
                ui,
                crate::components::Kind::Subtle,
                Some(crate::icons::IconId::plus),
                strings::text(key!("tube-card-new")),
                None,
                0.0,
            );
            if new.clicked() {
                picked = true;
                ui.close();
                events.push(Event::Action("parts.new", serde_json::json!({ "start": "tube" })));
            }
            // Make this the project's default, ticked: the pick sets the project's default tube too.
            if card.first {
                ui.separator();
                if ui
                    .checkbox(&mut tick, strings::text(key!("tube-card-make-default")))
                    .changed()
                {
                    ui.data_mut(|d| d.insert_temp(tick_id, tick));
                }
            }
        },
    );
    let combo = combo.response.labelled_by(label.id);
    // The list opens by itself once for a project with no default tube; closed without a pick it says No size.
    let ctx = ui.ctx().clone();
    let popup = combo.id.with("popup");
    let open = egui::Popup::is_id_open(&ctx, popup);
    let asked_id = egui::Id::unique("tube-card-asked");
    let asked = ctx.data(|d| d.get_temp::<bool>(asked_id)).unwrap_or(false);
    if card.first && !asked {
        egui::Popup::open_id(&ctx, popup);
        ctx.data_mut(|d| d.insert_temp(asked_id, true));
        ctx.request_repaint();
    } else if card.first && asked && !open && !picked {
        events.push(fluid_line(serde_json::json!({ "tube": "none" })));
    }
}

/// The Wire marker tool's fields in the tool strip: the cross-section and the colours, typed
/// fields (`marker.fields` with the member, `""` clears it): what the fields show is what the marker prints.
pub(crate) fn marker_fields(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let Some((csa, colours)) = shell.marker_fields() else {
        return;
    };
    for (label, value, member) in [
        (key!("action-marker-csa"), csa, "csa"),
        (key!("action-marker-colours"), colours, "colours"),
    ] {
        let field = Field::MarkerField {
            name: member.to_owned(),
        };
        card_field(ui, shell, events, (field, strings::text(label)), &value, 120.0);
    }
}

/// A typed field of the tool options card with its label before it.
fn card_field(
    ui: &mut Ui,
    shell: &ShellModel,
    events: &mut Vec<Event>,
    (field, label): (Field, &str),
    value: &str,
    width: f32,
) {
    let caption = ui.label(label);
    TypedField::new(field, label, value).show(ui, shell, events, |ui, e| {
        ui.add(e.desired_width(width)).labelled_by(caption.id)
    });
}

/// The Structure box tool's fields in the tool strip: the style (`structure_box.fields` at once), the
/// caption and location (typed fields, as the Wire marker's) and the external reference by printed text (a choice sends
/// its ID, "none" clears it).
pub(crate) fn structure_box_fields(
    ui: &mut Ui,
    shell: &ShellModel,
    externals: &[(String, String)],
    events: &mut Vec<Event>,
) {
    let Some((caption, location)) = shell.structure_box_texts() else {
        return;
    };
    crate::components::choice(
        ui,
        egui::ComboBox::from_label(strings::text(key!("action-structure-box-style"))).selected_text("…"),
        |ui| {
            for (style, words) in [
                ("dotted", key!("box-style-dotted")),
                ("dash_dot", key!("box-style-dash_dot")),
            ] {
                if crate::components::choice_row(ui, false, strings::text(words)).clicked() {
                    events.push(Event::Action(
                        "structure_box.fields",
                        serde_json::json!({ "style": style }),
                    ));
                }
            }
        },
    );
    for (label, value, member, width) in [
        (key!("action-structure-box-caption"), caption, "caption", 120.0),
        (key!("action-structure-box-location"), location, "location", 140.0),
    ] {
        let field = Field::BoxField {
            name: member.to_owned(),
        };
        card_field(ui, shell, events, (field, strings::text(label)), &value, width);
    }
    if !externals.is_empty() {
        // The label before its field, as every other field of the card reads.
        let label = strings::text(key!("action-ip-external"));
        ui.label(label);
        let combo = crate::components::choice(
            ui,
            egui::ComboBox::from_id_salt("structure-box-external").selected_text("…"),
            |ui| {
                if crate::components::choice_row(ui, false, "-").clicked() {
                    events.push(Event::Action(
                        "structure_box.fields",
                        serde_json::json!({ "external": "" }),
                    ));
                }
                for (id, label) in externals {
                    if crate::components::choice_row(ui, false, label).clicked() {
                        events.push(Event::Action(
                            "structure_box.fields",
                            serde_json::json!({ "external": id }),
                        ));
                    }
                }
            },
        );
        combo
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, label));
    }
}

/// What [`ip_fields`] shows: the name typed that is still to be used, the ghost's proposal, the external reference
/// on the ghost and the references to choose from, and whether the name field takes the focus in this frame.
#[derive(Clone, Copy)]
pub(crate) struct IpFields<'a> {
    pub typed: Option<&'a str>,
    pub proposal: Option<&'a str>,
    pub external: Option<&'a str>,
    pub externals: &'a [(String, String)],
    pub focus: bool,
    /// The direction the next click places (`source`, `target`; a star source is `source`), the one the Source |
    /// Target choice selects.
    pub direction: Option<&'a str>,
}

/// The ID of a place card's measure field `field` (`x`, `y`, `position`).
pub(crate) fn place_field_id(field: &str) -> egui::Id {
    egui::Id::unique(("place-measure", field))
}

/// The ID of Draw rail's and Draw duct's precision field `field` (`start_x`, `length`, `end_x` …).
pub(crate) fn draw_field_id(field: &str) -> egui::Id {
    egui::Id::unique(("draw-measure", field))
}

/// Gives the keys to the tool options card's text field `id` holding `text`, the text selected, so that what is typed
/// replaces what stood there ("24V" typed after "0V" stood in the IP tool's name).
pub(crate) fn focus_selected(ctx: &egui::Context, id: egui::Id, text: &str) {
    ctx.memory_mut(|m| m.request_focus(id));
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::select_all_str(text)));
    state.store(ctx, id);
}

/// The IP tool's fields in the tool strip: the name (a typed field, `ip.name`) and the external reference, offered by
/// printed text (a choice sends `ip.external` with its ID, "none" with `null`).
///
/// The field shows `typed`, the name typed that is still to be used (`Whole::ip_typed_name`), so it keeps the name after
/// a point placed without its partner (the partner takes it too), and empties once it is taken. Empty, it shows
/// `proposal` (the HUD's name of the ghost) as its hint; with no proposal, no hint. With `focus` the field takes the
/// keyboard focus in this frame.
pub(crate) fn ip_fields(ui: &mut Ui, shell: &ShellModel, shown: &IpFields<'_>, events: &mut Vec<Event>) {
    let IpFields {
        typed,
        proposal,
        external,
        externals,
        focus,
        direction,
    } = *shown;
    let label = strings::text(key!("action-ip-name"));
    ui.label(label);
    let typed = typed.unwrap_or_default();
    TypedField::new(Field::LinkName, label, typed).show(ui, shell, events, |ui, mut e| {
        if let Some(proposal) = proposal {
            e = e.hint_text(proposal);
        }
        // Tab, like Enter, ends the name and gives the keys back to the tool: `lock_focus` keeps it from moving the
        // keyboard to the next control, and taken here it does not reach the canvas (Tab there is the next proposal).
        let edit = ui
            .add(e.desired_width(120.0).lock_focus(true))
            .tip(strings::text(key!("action-ip-name-hint")));
        if edit.has_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
            edit.surrender_focus();
        }
        edit
    });
    // The tool was just chosen from the bar: the name takes the keys (`focus`, see the caller), asked for after the
    // field, as its card's first frame only measures it and egui takes the keys from a field that is not shown.
    if focus {
        focus_selected(ui.ctx(), field_id(&Field::LinkName), typed);
    }
    // Source | Target as two choices (D alone was learnt from a toast); D still toggles.
    if let Some(direction) = direction {
        let choices = [
            ("source", key!("ip-choice-source")),
            ("target", key!("ip-choice-target")),
        ];
        let labels: Vec<(&str, bool)> = choices
            .iter()
            .map(|(word, key)| (strings::text(*key), *word == direction))
            .collect();
        if let Some(i) = segmented(ui, strings::text(key!("action-tool-ip-direction")), &labels) {
            events.push(Event::Action(
                "tool.ip_direction",
                serde_json::json!({ "direction": choices[i].0 }),
            ));
        }
    }
    if !externals.is_empty() {
        // The label before its field, and the field shows the reference on the ghost ("-" for none).
        let label = strings::text(key!("action-ip-external"));
        ui.label(label);
        let combo = crate::components::choice(
            ui,
            egui::ComboBox::from_id_salt("ip-external").selected_text(external.unwrap_or("-")),
            |ui| {
                if crate::components::choice_row(ui, false, "-").clicked() {
                    events.push(Event::Action(
                        "ip.external",
                        serde_json::json!({ "external": null }),
                    ));
                }
                for (id, label) in externals {
                    if crate::components::choice_row(ui, false, label).clicked() {
                        events.push(Event::Action(
                            "ip.external",
                            serde_json::json!({ "external": id }),
                        ));
                    }
                }
            },
        );
        combo
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, label));
    }
}

/// The floating thing's place on the tool options card (doc 12-3d §12.7 item 4): "Place -102S1", its measures as
/// fields (Centre X and Y from the face's datum, on a rail its Position) with where they count from, and why a measure
/// typed cannot be. Each keystroke sends `layout.measure`, so the ghost follows; Enter places (`canvas.activate`), Tab
/// goes on to the next field, Escape gives the keys back to the page. `start`: what a digit typed on the page began,
/// which the first field takes in place of its value.
pub(crate) fn place_fields(
    ui: &mut Ui,
    card: &ew_viewmodel::shell::PlaceCard,
    start: Option<String>,
    events: &mut Vec<Event>,
) {
    ui.label(strings::format(key!("layout-card-place"), &[&card.label]));
    let measure = |field: &str, text: &str| {
        Event::Action(
            "layout.measure",
            serde_json::json!({ "field": field, "text": text }),
        )
    };
    for (i, (field, label_key, value)) in card.fields.iter().enumerate() {
        let label = strings::text(*label_key);
        ui.label(label);
        let mut text = value.clone();
        let started = start.as_ref().filter(|_| i == 0);
        if let Some(s) = started {
            text.clone_from(s);
        }
        let edit = kept_field(ui, &mut text, |ui, e| {
            ui.add(e.id(place_field_id(field)).desired_width(56.0))
        });
        edit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
        if started.is_some() {
            edit.request_focus();
            events.push(measure(field, &text));
        } else if edit.changed() {
            events.push(measure(field, &text));
        }
        if edit.lost_focus() && ui.input(|inp| inp.key_pressed(egui::Key::Enter)) {
            events.push(measure(field, &text));
            events.push(Event::Action("canvas.activate", serde_json::json!({})));
        }
    }
    ui.label(&card.from);
    if let Some(why) = &card.error {
        ui.label(egui::RichText::new(why).color(ui.visuals().error_fg_color));
    }
}

/// The Positions field of a valve terminal's part made in a range while it hangs on the pointer (doc 11 §3.2 rule 2):
/// "Positions [4] 4 to 24", and under it the sentence of a count it refused. A text it refused stays in it with the
/// keys, which the pointer on the sheet does not take (`App::tool_options`). `start`: what a digit typed on the page
/// began, which the field takes in place of its value.
pub(crate) fn positions_fields(
    ui: &mut Ui,
    shell: &ShellModel,
    card: &tools::PositionsCard,
    start: Option<String>,
    events: &mut Vec<Event>,
) {
    let refused = shell.refused_in(&Field::Positions);
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.label(strings::text(key!("tool-positions")));
            if refused.is_some() && !ui.ctx().text_edit_focused() {
                ui.memory_mut(|m| m.request_focus(field_id(&Field::Positions)));
            }
            let name = strings::text(key!("tool-positions-field"));
            TypedField::new(Field::Positions, name, &card.count.to_string())
                .started(start)
                .said(true)
                .show(ui, shell, events, |ui, e| ui.add(e.desired_width(40.0)));
            let (min, max) = card.range;
            ui.label(strings::format(
                key!("rack-fact-range"),
                &[&min.to_string(), &max.to_string()],
            ));
        });
        if let Some(why) = refused {
            ui.label(egui::RichText::new(why).color(ui.visuals().error_fg_color));
        }
    });
}

/// The layout place options on the tool options card (doc 16a §5.2, §6.20): the sticky mode Free | Push | Swap and the
/// grid step 5 mm | 1 mm, each a segmented control that sends `layout.options` with its member.
pub(crate) fn layout_fields(ui: &mut Ui, options: tools::LayoutOptions, events: &mut Vec<Event>) {
    use ew_viewmodel::ew_api::output::SnapMode;
    let modes = [
        (SnapMode::Free, key!("layout-mode-free"), "free"),
        (SnapMode::Push, key!("layout-mode-push"), "push"),
        (SnapMode::Swap, key!("layout-mode-swap"), "swap"),
    ];
    let labels: Vec<(&str, bool)> = modes
        .iter()
        .map(|(m, key, _)| (strings::text(*key), *m == options.mode))
        .collect();
    if let Some(i) = segmented(ui, strings::text(key!("layout-options-mode")), &labels) {
        events.push(Event::Action(
            "layout.options",
            serde_json::json!({ "mode": modes[i].2 }),
        ));
    }
    let grids = [(5_u8, key!("layout-grid-5")), (1, key!("layout-grid-1"))];
    let labels: Vec<(&str, bool)> = grids
        .iter()
        .map(|(g, key)| (strings::text(*key), *g == options.grid_mm))
        .collect();
    if let Some(i) = segmented(ui, strings::text(key!("layout-options-grid")), &labels) {
        events.push(Event::Action(
            "layout.options",
            serde_json::json!({ "grid": grids[i].0 }),
        ));
    }
}

/// Draw rail's and Draw duct's options on the tool options card: the part (the project's parts of the kind, then
/// the installed libraries'), the grid step 5 mm | 1 mm, a duct's width and height in millimetres when its part gives
/// none, and datum-relative Start X/Y, Length, Direction / End X/Y precision fields.
pub(crate) fn draw_fields(
    ui: &mut Ui,
    shell: &ShellModel,
    card: &tools::DrawCard,
    grid_mm: u8,
    start: Option<String>,
    events: &mut Vec<Event>,
) {
    let none = strings::text(key!("draw-options-no-part"));
    let label = ui.label(strings::text(key!("draw-options-part")));
    let combo = crate::components::choice(
        ui,
        egui::ComboBox::from_id_salt(("draw-part", card.kind))
            .selected_text(card.part.as_deref().unwrap_or(none)),
        |ui| {
            for number in &card.parts {
                let chosen = card.part.as_deref() == Some(number.as_str());
                if crate::components::choice_row(ui, chosen, number).clicked() && !chosen {
                    events.push(Event::Action(
                        "layout.draw_options",
                        serde_json::json!({ "part": number }),
                    ));
                }
            }
        },
    );
    combo.response.labelled_by(label.id);
    let grids = [(5_u8, key!("layout-grid-5")), (1, key!("layout-grid-1"))];
    let labels: Vec<(&str, bool)> = grids
        .iter()
        .map(|(g, key)| (strings::text(*key), *g == grid_mm))
        .collect();
    if let Some(i) = segmented(ui, strings::text(key!("layout-options-grid")), &labels) {
        events.push(Event::Action(
            "layout.options",
            serde_json::json!({ "grid": grids[i].0 }),
        ));
    }
    if let Some((width, height)) = &card.size {
        for (name, label, value) in [
            ("width", key!("draw-options-width"), width),
            ("height", key!("draw-options-height"), height),
        ] {
            let field = Field::DrawSize {
                name: name.to_owned(),
            };
            card_field(ui, shell, events, (field, strings::text(label)), value, 48.0);
        }
    }

    let enter = ui.input(|inp| inp.key_pressed(egui::Key::Enter));

    if !card.drawing {
        let (edit_x, text_x) = draw_coord_field(
            ui,
            "start_x",
            key!("draw-start-x"),
            &card.start_x,
            start.as_deref(),
            events,
        );
        if edit_x.lost_focus() && enter {
            if !card.length.trim().is_empty() {
                events.push(draw_measure_event("start_x", &text_x, true));
            } else {
                ui.memory_mut(|m| m.request_focus(draw_field_id("start_y")));
            }
        }
        let (edit_y, text_y) =
            draw_coord_field(ui, "start_y", key!("draw-start-y"), &card.start_y, None, events);
        if edit_y.lost_focus() && enter {
            events.push(draw_measure_event("start_y", &text_y, true));
            if card.length.trim().is_empty() {
                ui.memory_mut(|m| m.request_focus(draw_field_id("length")));
            }
        }
        let (edit_len, text_len) = draw_coord_field(
            ui,
            "length",
            key!("draw-length-field"),
            &card.length,
            None,
            events,
        );
        if edit_len.lost_focus() && enter {
            events.push(draw_measure_event("length", &text_len, true));
        }
        let dirs = [
            (
                tools::DrawDir::Horizontal,
                key!("draw-dir-horizontal"),
                "horizontal",
            ),
            (tools::DrawDir::Vertical, key!("draw-dir-vertical"), "vertical"),
        ];
        let dir_labels: Vec<(&str, bool)> = dirs
            .iter()
            .map(|(d, k, _)| (strings::text(*k), *d == card.direction))
            .collect();
        if let Some(i) = segmented(ui, strings::text(key!("draw-direction")), &dir_labels) {
            events.push(draw_measure_event("direction", dirs[i].2, false));
        }
        if ui.button(strings::text(key!("draw-place-exact"))).clicked() {
            events.push(draw_measure_event("place", "", true));
        }
    } else {
        let (edit_len, text_len) = draw_coord_field(
            ui,
            "length",
            key!("draw-length-field"),
            &card.length,
            start.as_deref(),
            events,
        );
        if edit_len.lost_focus() && enter {
            events.push(draw_measure_event("length", &text_len, true));
            if card.kind == "duct" {
                ui.memory_mut(|m| m.request_focus(draw_field_id("length")));
            }
        }
        let (edit_ex, text_ex) = draw_coord_field(ui, "end_x", key!("draw-end-x"), &card.end_x, None, events);
        if edit_ex.lost_focus() && enter {
            events.push(draw_measure_event("end_x", &text_ex, true));
        }
        let (edit_ey, text_ey) = draw_coord_field(ui, "end_y", key!("draw-end-y"), &card.end_y, None, events);
        if edit_ey.lost_focus() && enter {
            events.push(draw_measure_event("end_y", &text_ey, true));
        }
        if ui.button(strings::text(key!("draw-place-exact"))).clicked() {
            events.push(draw_measure_event("place", "", true));
        }
        if card.can_finish && ui.button(strings::text(key!("draw-finish-exact"))).clicked() {
            events.push(draw_measure_event("finish", "", true));
        }
    }
    if let Some(why) = &card.error {
        ui.label(egui::RichText::new(why).color(ui.visuals().error_fg_color));
    }
}

fn draw_measure_event(field: &str, text: &str, commit: bool) -> Event {
    Event::Action(
        "layout.draw_measure",
        serde_json::json!({ "field": field, "text": text, "commit": commit }),
    )
}

fn draw_coord_field(
    ui: &mut Ui,
    field: &'static str,
    label_key: ew_viewmodel::strings::Key<'static>,
    value: &str,
    started: Option<&str>,
    events: &mut Vec<Event>,
) -> (egui::Response, String) {
    let label = strings::text(label_key);
    ui.label(label);
    let mut text = value.to_owned();
    if let Some(s) = started {
        s.clone_into(&mut text);
    }
    let edit = kept_field(ui, &mut text, |ui, e| {
        ui.add(e.id(draw_field_id(field)).desired_width(52.0))
    });
    edit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
    if started.is_some() {
        edit.request_focus();
        events.push(draw_measure_event(field, &text, false));
    } else if edit.changed() {
        events.push(draw_measure_event(field, &text, false));
    }
    (edit, text)
}

/// A segmented control (doc 16a §6.20, the Project entry's look): a sunken track with one segment per choice, the
/// chosen one raised in the panel fill with semibold text; a tab list named `name` whose tabs are the choices. Returns
/// the choice clicked when it was not the chosen one.
pub(crate) fn segmented(ui: &mut Ui, name: &str, choices: &[(&str, bool)]) -> Option<usize> {
    let t = crate::theme::current(ui.ctx());
    let font = crate::theme::font(&t.type_small);
    let bold = crate::theme::font(&crate::theme::TypeToken {
        semibold: true,
        ..t.type_small
    });
    let widths: Vec<f32> = choices
        .iter()
        .map(|(label, _)| {
            let w = ui.fonts_mut(|f| {
                f.layout_no_wrap((*label).to_owned(), bold.clone(), crate::theme::NO_TINT)
                    .size()
                    .x
            });
            w + 2.0 * t.space_3
        })
        .collect();
    let height = t.size_control_inline + 2.0 * t.space_1;
    let width = widths.iter().sum::<f32>() + 2.0 * t.space_1;
    let (track, list) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let name = name.to_owned();
    list.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TabList, true, &name));
    ui.painter().rect_filled(
        track,
        crate::theme::radius(t.radius_md),
        t.surface_sunken.color32(),
    );
    let inner = track.shrink(t.space_1);
    let mut left = inner.left();
    let mut clicked = None;
    for (i, ((label, chosen), w)) in choices.iter().zip(&widths).enumerate() {
        let rect = egui::Rect::from_min_size(egui::pos2(left, inner.top()), egui::vec2(*w, inner.height()));
        left += w;
        let response = ui.interact(rect, list.id.with(i), egui::Sense::click());
        let text = (*label).to_owned();
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, *chosen, &text));
        // A tab of the list says it is the chosen one.
        let selected = *chosen;
        ui.ctx()
            .accesskit_node_builder(response.id, |n| n.set_selected(selected));
        if *chosen {
            ui.painter()
                .rect_filled(rect, crate::theme::radius(t.radius_sm), t.surface_panel.color32());
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, crate::theme::radius(t.radius_sm), t.state_hover.color32());
        }
        let (f, colour) = if *chosen {
            (bold.clone(), t.text_primary)
        } else {
            (font.clone(), t.text_secondary)
        };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            f,
            colour.color32(),
        );
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                crate::theme::radius(t.radius_sm),
                crate::theme::stroke(t.focus_width, t.focus),
                egui::StrokeKind::Inside,
            );
        }
        // A click on the shown choice says it too: it is never ignored.
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}
