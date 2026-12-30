// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sections a kind of part brings to the sheet of Parts (doc 07 §5.5, §5.6): the pins with the potential each
//! carries, a PLC part's role and channels, a cable's cores, a plug, and the bus interfaces.

use super::*;
use crate::fields::TypedField;
use ew_viewmodel::ew_api::part_box::gives_field;
use ew_viewmodel::shell::parts_place_state::{Says, declared_path};
use ew_viewmodel::shell::typed::Field;

/// The part's pins: each with its name and the potential it carries, added and removed here, and Arrange…, which
/// opens its box as the drawing of the place to say where they stand (doc 07 §5.6). A part whose pins come from its
/// channels, its ports or its symbol lists them, with the sentence that says where they come from.
pub(super) fn pins_section(
    ui: &mut Ui,
    shell: &ShellModel,
    d: &ew_viewmodel::ew_api::PartSheet,
    events: &mut Vec<Event>,
) {
    use ew_viewmodel::ew_api::part_box::PinsFrom;
    let t = theme::current(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(RichText::new(strings::text(key!("part-pins"))).font(theme::font(&t.type_body_strong)));
        ui.add_space(t.space_4);
        if crate::components::button(
            ui,
            crate::components::Kind::Secondary,
            strings::text(key!("parts-arrange")),
            None,
            0.0,
        )
        .tip(strings::text(key!("part-pins-and-box-how")))
        .clicked()
        {
            events.push(Event::Action("parts.draw", json!({ "what": "box" })));
        }
    });
    // A card's or a station's pins: those of its channels and its supply listed with where they come from, then the
    // person's own (PE beside them) as a box's pins, added, named and removed here. What a digital output gives is typed
    // at its pin.
    let channels = d.pins_from() == Some(PinsFrom::Channels);
    if let Some(from) = d.pins_from() {
        let names: Vec<&str> = (d.pins.iter())
            .filter(|p| !channels || (d.given_by_form(&p.name) && !d.is_channel_output(&p.name)))
            .map(|p| p.name.as_str())
            .collect();
        ui.add(
            egui::Label::new(crate::components::small_secondary(
                &t,
                strings::text(match from {
                    PinsFrom::Channels => key!("box-pins-from-channels"),
                    PinsFrom::Symbol => key!("box-pins-from-symbol"),
                }),
            ))
            .wrap(),
        );
        if !names.is_empty() {
            ui.add(
                egui::Label::new(RichText::new(names.join(", ")).color(t.text_secondary.color32())).wrap(),
            );
        }
        if !channels {
            return;
        }
    }
    let own =
        (d.pins.iter()).filter(|p| !channels || !d.given_by_form(&p.name) || d.is_channel_output(&p.name));
    pins_table(ui, shell, d, &own.collect::<Vec<_>>(), (true, true), events);
    ui.horizontal(|ui| {
        if crate::components::button(
            ui,
            crate::components::Kind::Secondary,
            strings::text(key!("part-pin-add")),
            None,
            0.0,
        )
        .clicked()
        {
            add_pin(ui, d, events);
        }
    });
}

/// Add pin was pressed: the pin it adds takes the keys in its name's field, the name it comes with selected.
pub(crate) fn add_pin(ui: &Ui, d: &ew_viewmodel::ew_api::PartSheet, events: &mut Vec<Event>) {
    let (idx, name) = d.next_pin();
    crate::tool_view::focus_selected(
        ui.ctx(),
        crate::fields::field_id(&Field::PinName { pin: idx.into() }),
        &name,
    );
    events.push(Event::Action("part.pin", json!({ "add": true })));
}

/// Enter left a pin's field `r`: the same field of the next pin, `next` with its text, takes the keys. The Enter is spent,
/// so that it does not leave that field too.
pub(crate) fn enter_next(r: &egui::Response, next: Option<(Field, &str)>) {
    if r.lost_focus()
        && let Some((field, text)) = next
        && r.ctx
            .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
    {
        crate::tool_view::focus_selected(&r.ctx, crate::fields::field_id(&field), text);
    }
}

/// The table of the pins `pins`: Name, Carries and Gives (doc 08 §14.6 rule 1), a row each. The names are typed and the
/// pins removed here where they are `named` here (a card's outputs are named by its PLC form); a sheet that is not
/// `editable` shows texts. Where the part says nothing of what a pin carries, what its definition says stands muted.
pub(super) fn pins_table(
    ui: &mut Ui,
    shell: &ShellModel,
    d: &ew_viewmodel::ew_api::PartSheet,
    pins: &[&ew_viewmodel::ew_api::part_box::PinRow],
    (named, editable): (bool, bool),
    events: &mut Vec<Event>,
) {
    use ew_viewmodel::shell::symbol_document::role_words;
    if pins.is_empty() {
        return;
    }
    let t = theme::current(ui.ctx());
    let mut roles = vec![String::new()];
    roles.extend(ew_viewmodel::ew_api::part_box::pin_roles());
    // A field in a grid is no wider than its column was: the heads hold the columns of the fields open.
    let (name_width, gives_width) = (t.size_dialog_label - t.space_3, t.size_control * 4.0);
    egui::Grid::new(("part-pins", named))
        .num_columns(4)
        .spacing(vec2(t.space_3, t.space_2))
        .show(ui, |ui| {
            for (head, width, field) in [
                (key!("box-pin-name"), name_width, named && editable),
                (key!("box-pin-carries"), 0.0, false),
                (key!("box-pin-gives"), gives_width, editable),
            ] {
                ui.horizontal(|ui| {
                    if field {
                        ui.set_min_width(width);
                    }
                    super::table_header(ui, strings::text(head));
                });
            }
            ui.end_row();
            for (i, pin) in pins.iter().enumerate() {
                let next = pins.get(i + 1);
                let named = named && !d.is_channel_output(&pin.name);
                let of_definition = d.carries_unsaid(pin);
                let carries = match &of_definition {
                    Some(word) => RichText::new(role_words(word)).color(t.text_secondary.color32()),
                    None => RichText::new(role_words(&pin.role)),
                };
                if named && editable {
                    let label = strings::format(key!("part-pin-name"), &[&pin.name]);
                    let field = Field::PinName { pin: pin.idx.into() };
                    let r = TypedField::new(field, &label, &pin.name)
                        .show(ui, shell, events, |ui, e| ui.add(e.desired_width(name_width)));
                    enter_next(
                        &r,
                        (next.filter(|n| !d.is_channel_output(&n.name)))
                            .map(|n| (Field::PinName { pin: n.idx.into() }, n.name.as_str())),
                    );
                } else {
                    ui.label(&pin.name);
                }
                if !editable {
                    ui.label(carries);
                    ui.label(&pin.gives);
                    ui.end_row();
                    continue;
                }
                let mut picked = None;
                let combo = crate::components::choice(
                    ui,
                    egui::ComboBox::from_id_salt(("role", pin.idx))
                        .selected_text(carries)
                        .width(t.size_control * 5.0),
                    |ui| {
                        for r in &roles {
                            if crate::components::choice_row(ui, *r == pin.role, role_words(r)).clicked() {
                                picked = Some(r.clone());
                            }
                        }
                    },
                )
                .response;
                let label = strings::format(key!("part-pin-role"), &[&pin.name]);
                combo.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
                if let Some(role) = picked.filter(|r| *r != pin.role) {
                    let role = if role.is_empty() { "none".to_owned() } else { role };
                    events.push(Event::Action("part.pin", json!({ "pin": pin.idx, "role": role })));
                }
                let label = strings::format(key!("part-pin-gives"), &[&pin.name]);
                let field = TypedField::new(Field::PinGives { pin: pin.idx.into() }, &label, &pin.gives)
                    .show(ui, shell, events, |ui, e| ui.add(e.desired_width(gives_width)));
                enter_next(
                    &field,
                    next.map(|n| (Field::PinGives { pin: n.idx.into() }, n.gives.as_str())),
                );
                // A voltage the pin cannot give carries the mark of a refused cell.
                crate::parts_sheet::cell(ui, &gives_field(pin.idx), &field);
                if named {
                    let remove = strings::format(key!("part-pin-remove"), &[&pin.name]);
                    if crate::components::icon_button(ui, crate::icons::IconId::x, &remove).clicked() {
                        events.push(Event::Action("part.pin", json!({ "remove": pin.idx })));
                    }
                }
                ui.end_row();
            }
        });
    ui.add(
        egui::Label::new(crate::components::small_secondary(
            &t,
            strings::text(key!("part-pins-gives-help")),
        ))
        .wrap(),
    );
}

/// What the pins of a part drawn with symbols carry and give, under its pieces: open where a pin says one of them or is
/// an output, else behind its title.
pub(super) fn pins_say_section(
    ui: &mut Ui,
    shell: &ShellModel,
    d: &ew_viewmodel::ew_api::PartSheet,
    editable: bool,
    events: &mut Vec<Event>,
) {
    let pins = d.electrical_pins();
    if pins.is_empty() {
        return;
    }
    let t = theme::current(ui.ctx());
    ui.add_space(t.space_3);
    egui::CollapsingHeader::new(
        RichText::new(strings::text(key!("part-pins-say"))).font(theme::font(&t.type_body_strong)),
    )
    .id_salt("part-pins-say")
    .default_open(d.pins_say())
    .show(ui, |ui| {
        pins_table(ui, shell, d, &pins, (false, editable), events)
    });
}

/// A labelled choice of the sheet's forms: `choices` by their words (`word`), the picked value sent as `parts.field`.
fn labelled_combo(
    ui: &mut Ui,
    field: &str,
    label_text: &str,
    value: &str,
    choices: &[String],
    word: impl Fn(&str) -> String,
    events: &mut Vec<Event>,
) {
    let v = crate::parts_sheet::Value {
        field,
        label: label_text,
        text: value,
        unit: None,
        help: None,
        says: None,
        hint: None,
        editable: true,
        focus: false,
    };
    if let Some(c) = crate::parts_sheet::choice(ui, &v, choices, word) {
        events.push(Event::Action(
            "parts.field",
            json!({ "field": field, "value": c }),
        ));
    }
}

/// A small secondary line under a field (a hint, a preview).
fn note(ui: &mut Ui, text: &str) {
    let t = theme::current(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_space(t.size_dialog_label + t.space_3);
        ui.add(egui::Label::new(crate::components::small_secondary(&t, text)).wrap());
    });
}

/// The PLC section of a new part: its role; for a station or a module the channels (kind, count, data
/// type, name), the pin pattern with its hint and a preview of the first and last channel's pins, the I/O it occupies,
/// the supply pins, the allowed slots and a station's max. modules; the fields' messages in the lines kept for them.
/// `true` when Enter was pressed in a field.
pub(super) fn plc_section(ui: &mut Ui, d: &ew_viewmodel::ew_api::PartSheet, events: &mut Vec<Event>) -> bool {
    use ew_viewmodel::ew_api::{channel_kind_words, plc_role_words};
    let t = theme::current(ui.ctx());
    let mut save = false;
    let label = |m: &str| ew_viewmodel::shell::parts_place_state::plc_label(m).to_owned();
    let message = |ui: &mut Ui, m: &str| {
        if let Some(text) = field_message(d, &format!("plc.{m}")) {
            ui.colored_label(t.error.color32(), text);
        }
    };
    let mut roles = vec![String::new()];
    roles.extend(plc_role_words());
    let role_word = |v: &str| {
        if v.is_empty() {
            strings::text(key!("part-plc-role-none")).to_owned()
        } else {
            strings::field_choice_text("part", "sections.plc.role", v)
        }
    };
    labelled_combo(
        ui,
        "plc.role",
        &label("role"),
        &d.plc.role,
        &roles,
        role_word,
        events,
    );
    message(ui, "role");
    if d.plc.role.trim().is_empty() {
        return false;
    }
    // While the section is shown nothing in it changes height because of what is typed into one of its fields:
    // the hints and messages that come and go while it is
    // typed stand in lines kept from the start, each one line high, a longer text cut with the whole of it on hover.
    // Under Channels its own and its kind's messages, else the bits the channels occupy; after the pin pattern's hint
    // the messages of data type, name and pattern, else the preview of the pins; under Supply M pin the supply's
    // messages, else the pins it gives; after Max. modules the messages of the slots and the limit.
    let line_height = ui
        .spacing()
        .interact_size
        .y
        .max(ui.text_style_height(&egui::TextStyle::Body));
    let words = |m: &str| {
        d.message(&format!("plc.{m}"))
            .map(|msg| strings::sentence_start(&strings::render(&msg.text)).into_owned())
    };
    let steady = |ui: &mut Ui, of: &[&str], note_text: &str| {
        let shown = of.iter().find_map(|m| words(m));
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), line_height),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(vec2(ui.available_width(), line_height));
                match &shown {
                    Some(text) => {
                        ui.add(egui::Label::new(RichText::new(text).color(t.error.color32())).truncate());
                    }
                    None => {
                        ui.add_space(t.size_dialog_label + t.space_3);
                        ui.add(
                            egui::Label::new(crate::components::small_secondary(&t, note_text)).truncate(),
                        );
                    }
                }
            },
        );
    };
    let mut kinds = vec![String::new()];
    kinds.extend(channel_kind_words());
    let kind_word = |v: &str| {
        if v.is_empty() {
            strings::text(key!("part-plc-kind-none")).to_owned()
        } else {
            strings::field_choice_text("channel", "kind", v)
        }
    };
    labelled_combo(
        ui,
        "plc.kind",
        &label("kind"),
        &d.plc.kind,
        &kinds,
        kind_word,
        events,
    );
    let field = |ui: &mut Ui, m: &str, events: &mut Vec<Event>| -> bool {
        let name = format!("plc.{m}");
        let says = Says::refused(d, &name);
        labelled_field(ui, &label(m), d.plc.text(m), false, says.as_ref(), |text| {
            events.push(Event::Action(
                "parts.field",
                json!({ "field": name, "value": text }),
            ));
        })
    };
    let io = d.plc.io();
    let bits = |way: usize| {
        io.get(way).map_or_else(
            || strings::text(key!("part-plc-io-none")).to_owned(),
            |(dir, bits)| {
                let k = if *dir == "in" {
                    key!("part-plc-io-in")
                } else {
                    key!("part-plc-io-out")
                };
                strings::format(k, &[&bits.to_string()])
            },
        )
    };
    save |= field(ui, "count", events);
    steady(ui, &["count", "kind"], &bits(0));
    // A card with inputs and outputs: its second kind of channels, the other way; its count and line come
    // with the kind chosen.
    labelled_combo(
        ui,
        "plc.kind2",
        &label("kind2"),
        &d.plc.kind2,
        &kinds,
        kind_word,
        events,
    );
    if d.plc.kind2.trim().is_empty() {
        message(ui, "kind2");
    } else {
        save |= field(ui, "count2", events);
        steady(ui, &["count2", "kind2"], &bits(1));
    }
    for m in ["data_type", "designation", "pin_of"] {
        save |= field(ui, m, events);
    }
    note(ui, strings::text(key!("part-plc-pin_of-hint")));
    let pins = d
        .plc
        .pins()
        .and_then(|pins| Some((pins.first()?.clone(), pins.last()?.clone())))
        .map_or_else(
            || strings::text(key!("part-plc-pins-none")).to_owned(),
            |(first, last)| {
                strings::format(
                    key!("part-plc-pins"),
                    &[&first.0.to_string(), &first.1, &last.0.to_string(), &last.1],
                )
            },
        );
    steady(ui, &["data_type", "designation", "pin_of"], &pins);
    // The supply pins are lists, said under L+.
    save |= field(ui, "l_plus", events);
    note(ui, strings::text(key!("part-plc-supply-hint")));
    save |= field(ui, "m", events);
    let supply = d.plc.supply_pins();
    let given = if supply.is_empty() {
        String::new()
    } else {
        strings::format(key!("part-plc-supply-pins"), &[&supply.join(", ")])
    };
    steady(ui, &["m", "l_plus"], &given);
    save |= field(ui, "slots", events);
    // What Allowed slots takes, with an example, so a list is not taken for a count.
    note(ui, strings::text(key!("part-plc-slots-hint")));
    save |= field(ui, "max_modules", events);
    steady(ui, &["slots", "max_modules"], "");
    save
}

/// The cable section of a cable part (New cable type…): the number of cores, the cross-section, with or without
/// a protective conductor, how the cores are marked (with the own marking a row of core and colour per core), shielded
/// or not and the outer diameter, each field with the mark of what it says, and the cable as it will read. `true` when
/// Enter was pressed in a field.
pub(super) fn cable_section(ui: &mut Ui, open: &OpenSheet, events: &mut Vec<Event>) -> bool {
    let d = &open.sheet;
    let t = theme::current(ui.ctx());
    let mut save = false;
    let label = |m: &str| ew_viewmodel::shell::parts_place_state::cable_label(m).to_owned();

    let send = |events: &mut Vec<Event>, field: &str, value: String| {
        events.push(Event::Action(
            "parts.field",
            json!({ "field": field, "value": value }),
        ));
    };
    // The bus the cable is made for: choosing one fills its cores as the bus has them.
    let buses: Vec<String> = std::iter::once(String::new())
        .chain(ew_viewmodel::ew_api::bus_words())
        .collect();
    labelled_combo(
        ui,
        "cable.bus",
        &label("bus"),
        d.text("cable.bus"),
        &buses,
        |w| {
            if w.is_empty() {
                strings::text(key!("part-cable-bus-none")).to_owned()
            } else {
                bus_choice("bus", w)
            }
        },
        events,
    );
    for m in ["cores", "csa"] {
        let field = format!("cable.{m}");
        // Where a core of the part has no cross-section the field is left empty, with the others' size greyed in it.
        let hint = (d.cable.others.as_deref().filter(|_| m == "csa"))
            .map(|size| strings::format(key!("part-cable-csa-gap"), &[&strings::decimal(size)]));
        let ring = ringed_at(open, &declared_path(&field));
        save |= crate::parts_sheet::ringed(ui, ring, |ui| {
            let value = crate::parts_sheet::Value {
                field: &field,
                label: &label(m),
                text: d.text(&field),
                unit: None,
                help: None,
                says: open.field_says(&field),
                hint: hint.as_deref(),
                editable: true,
                focus: false,
            };
            crate::parts_sheet::text_value(ui, value, events)
        });
    }
    let toggle = |ui: &mut Ui, m: &str, events: &mut Vec<Event>| {
        let field = format!("cable.{m}");
        let mut on = d.text(&field) == "true";
        ui.horizontal(|ui| {
            ui.add_space(t.size_dialog_label + t.space_3);
            // A long word wraps in the room the row has, and never widens the sheet past its card.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            if ui.checkbox(&mut on, label(m)).changed() {
                send(events, &field, on.to_string());
            }
        });
    };
    // A bus cable has no protective conductor.
    if d.text("cable.bus").is_empty() {
        toggle(ui, "pe", events);
    }
    let markings: Vec<String> = ew_viewmodel::ew_api::CABLE_MARKINGS
        .iter()
        .map(|m| (*m).to_owned())
        .collect();
    labelled_combo(
        ui,
        "cable.marking",
        &label("marking"),
        d.text("cable.marking"),
        &markings,
        |m| ew_viewmodel::shell::parts::part_dialog::marking_word(m).to_owned(),
        events,
    );
    // The own marking: one row per core, its designation and its colour.
    if d.text("cable.marking") == "own" {
        ui.horizontal(|ui| {
            ui.add_space(t.size_dialog_label + t.space_3);
            let width = (ui.available_width() - t.space_3) / 2.0;
            for m in ["core", "colour"] {
                ui.add_sized(
                    vec2(width, t.size_row),
                    egui::Label::new(crate::components::small_secondary(&t, label(m))),
                );
            }
        });
        for (i, row) in d.cable.table.iter().enumerate() {
            ui.push_id(("cable-core", i), |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(t.size_dialog_label + t.space_3);
                    let width = (ui.available_width() - t.space_3) / 2.0;
                    for (m, value) in [("core", &row.core), ("colour", &row.colour)] {
                        let field = format!("cable.{m}.{i}");
                        let name =
                            strings::format(key!("part-cable-row"), &[&label(m), &(i + 1).to_string()]);
                        let mut text = value.clone();
                        let edit = kept_field(ui, &mut text, |ui, e| {
                            ui.add(e.desired_width(width).hint_text(label(m)))
                        });
                        edit.widget_info(|| named_edit(value, &text, &name));
                        crate::parts_sheet::cell(ui, &field, &edit);
                        save |= edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        if text != *value {
                            send(events, &field, text);
                        }
                    }
                });
            });
        }
    }
    toggle(ui, "shield", events);
    let says = Says::refused(d, "cable.diameter");
    save |= labelled_field(
        ui,
        &label("diameter"),
        d.text("cable.diameter"),
        false,
        says.as_ref(),
        |text| {
            send(events, "cable.diameter", text);
        },
    );
    if let Some(reads) = d.cable.preview(strings::LengthOf::Library.comma(), d.name()) {
        ui.add_space(t.space_2);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                vec2(t.size_dialog_label, t.size_row),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_size(vec2(t.size_dialog_label, t.size_row));
                    ui.label(strings::text(key!("part-cable-reads")));
                },
            );
            ui.add_space(t.space_3);
            // What the cable reads as can be long (a core for each of 24): it wraps in the room the row has.
            ui.add(egui::Label::new(RichText::new(reads).font(theme::font(&t.type_body_strong))).wrap());
        });
    }
    save
}

/// A new plug's own section: the bus it is for, its cable outlet straight or angled, with or without a
/// programming socket, with or without a switchable terminating resistor. The description follows them.
pub(super) fn plug_section(
    ui: &mut Ui,
    d: &ew_viewmodel::ew_api::PartSheet,
    plug: ew_viewmodel::shell::parts_place_state::BusPart,
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    labelled_combo(
        ui,
        "bus.0.bus",
        strings::text(key!("part-cable-bus")),
        d.text("bus.0.bus"),
        &ew_viewmodel::ew_api::bus_words(),
        |w| bus_choice("bus", w),
        events,
    );
    let outlets = ["false".to_owned(), "true".to_owned()];
    labelled_combo(
        ui,
        "plug.angled",
        strings::text(key!("part-plug-outlet")),
        &plug.angled.to_string(),
        &outlets,
        |w| {
            strings::text(if w == "true" {
                key!("part-plug-outlet-angled")
            } else {
                key!("part-plug-outlet-straight")
            })
            .to_owned()
        },
        events,
    );
    let mut toggle = |ui: &mut Ui, field: &str, label: &str, on: bool, value: fn(bool) -> &'static str| {
        let mut now = on;
        ui.horizontal(|ui| {
            ui.add_space(t.size_dialog_label + t.space_3);
            if ui.checkbox(&mut now, label).changed() {
                events.push(Event::Action(
                    "parts.field",
                    json!({ "field": field, "value": value(now) }),
                ));
            }
        });
    };
    toggle(
        ui,
        "plug.socket",
        strings::text(key!("part-plug-socket")),
        plug.socket,
        |b| if b { "true" } else { "false" },
    );
    toggle(
        ui,
        "bus.0.termination",
        strings::text(key!("part-plug-resistor")),
        !d.text("bus.0.termination").is_empty(),
        |b| if b { "off" } else { "" },
    );
    let description = d.text("description");
    if !description.is_empty() {
        ui.add_space(t.space_2);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                vec2(t.size_dialog_label, t.size_row),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_size(vec2(t.size_dialog_label, t.size_row));
                    ui.label(strings::text(key!("part-cable-reads")));
                },
            );
            ui.add_space(t.space_3);
            ui.label(RichText::new(description).font(theme::font(&t.type_body_strong)));
        });
    }
}

/// A bus member's choice in words (`profinet` is "PROFINET", an empty termination "None").
fn bus_choice(member: &str, value: &str) -> String {
    if member == "termination" && value.is_empty() {
        return strings::text(key!("part-bus-termination-none")).to_owned();
    }
    strings::field_choice_text("function", &format!("bus_port.{member}"), value)
}

/// The bus interfaces of a draft: a grid row per interface, editable on a new part, with each row's
/// messages under it; Add interface; the hint on roles and ports. `just_opened`: the form opens with these rows.
pub(super) fn bus_section(
    ui: &mut Ui,
    d: &ew_viewmodel::ew_api::PartSheet,
    just_opened: bool,
    events: &mut Vec<Event>,
) {
    use ew_viewmodel::ew_api::{bus_members, bus_words, role_words};
    let members: Vec<&str> = bus_members().collect();
    let t = theme::current(ui.ctx());
    if d.bus.is_empty() {
        ui.label(RichText::new(strings::text(key!("part-bus-none"))).color(t.text_secondary.color32()));
    }
    let label = |m: &str| ew_viewmodel::shell::parts_place_state::bus_label(m).to_owned();
    if !d.bus.is_empty() {
        // Each column starts at what its header and values need, then shares any spare room in the row.
        let gap = t.space_2;
        let editable = d.new || d.own;
        let remove_w = if editable { t.size_control } else { 0.0 };
        let gaps = gap * members.len().saturating_sub(usize::from(!editable)) as f32;
        let total = (ui.available_width() - remove_w - gaps).max(t.size_control * members.len() as f32);
        let small = theme::font(&t.type_small);
        let body = theme::font(&t.type_body);
        let combo_pad =
            ui.spacing().icon_width + ui.spacing().icon_spacing + 2.0 * ui.spacing().button_padding.x;
        let needs: Vec<f32> = members
            .iter()
            .map(|&m| {
                let head = crate::components::text_width(ui, &label(m), small.clone()) + t.space_2;
                let cells = d
                    .bus
                    .iter()
                    .map(|row| {
                        let raw = row.text(m);
                        let shown = match m {
                            "bus" | "role" | "termination" => bus_choice(m, raw),
                            _ => raw.to_owned(),
                        };
                        let w = crate::components::text_width(ui, &shown, body.clone());
                        if editable && matches!(m, "bus" | "role" | "termination") {
                            w + combo_pad
                        } else if editable {
                            w + 2.0 * ui.spacing().button_padding.x
                        } else {
                            w + t.space_2
                        }
                    })
                    .fold(0.0_f32, f32::max);
                head.max(cells).max(t.size_control * 1.5)
            })
            .collect();
        let sum: f32 = needs.iter().sum();
        let widths: Vec<f32> = if sum <= total {
            let extra = (total - sum) / members.len() as f32;
            needs.iter().map(|&w| w + extra).collect()
        } else {
            needs
                .iter()
                .map(|&w| (w * total / sum).max(t.size_control))
                .collect()
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (c, m) in members.iter().copied().enumerate() {
                ui.add_sized(
                    vec2(widths[c], t.size_row),
                    egui::Label::new(crate::components::small_secondary(&t, label(m))).truncate(),
                );
            }
        });
        for (i, row) in d.bus.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (c, m) in members.iter().copied().enumerate() {
                    let cell = widths[c];
                    let field = format!("bus.{i}.{m}");
                    let value = row.text(m);
                    let name = format!("{} {}", label(m), i + 1);
                    if !editable {
                        let shown = match m {
                            "bus" | "role" | "termination" => bus_choice(m, value),
                            _ => value.to_owned(),
                        };
                        ui.add_sized(vec2(cell, t.size_control), egui::Label::new(shown).truncate());
                        continue;
                    }
                    let choices: Option<Vec<String>> = match m {
                        "bus" => Some(bus_words()),
                        "role" => Some(role_words()),
                        "termination" => Some(vec![String::new(), "on".to_owned(), "off".to_owned()]),
                        _ => None,
                    };
                    match choices {
                        Some(choices) => {
                            let mut picked = None;
                            let combo = crate::components::choice(
                                ui,
                                egui::ComboBox::from_id_salt(&field)
                                    .selected_text(bus_choice(m, value))
                                    .width(cell),
                                |ui| {
                                    for c in &choices {
                                        if crate::components::choice_row(ui, c == value, bus_choice(m, c))
                                            .clicked()
                                        {
                                            picked = Some(c.clone());
                                        }
                                    }
                                },
                            )
                            .response;
                            combo
                                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
                            if c == 0 {
                                focus_added_row(&combo, "bus", i);
                            }
                            if let Some(c) = picked.filter(|c| c != value) {
                                events.push(Event::Action(
                                    "parts.field",
                                    json!({ "field": field, "value": c }),
                                ));
                            }
                        }
                        None => {
                            let mut text = value.to_owned();
                            let hint = match m {
                                "interface" => "X1",
                                "port_label" => "P1R",
                                // Empty means one port: an "8" here read as a value already set.
                                "ports" => "1",
                                _ => "",
                            };
                            let edit = kept_field(ui, &mut text, |ui, e| {
                                ui.add_sized(vec2(cell, t.size_control), e.hint_text(hint))
                            });
                            edit.widget_info(|| named_edit(value, &text, &name));
                            if c == 0 {
                                focus_added_row(&edit, "bus", i);
                            }
                            if text != value {
                                events.push(Event::Action(
                                    "parts.field",
                                    json!({ "field": field, "value": text }),
                                ));
                            }
                        }
                    }
                }
                if d.new || d.own {
                    let words = strings::format(key!("part-bus-remove"), &[row.interface.as_str()]);
                    let remove = crate::components::icon_button(ui, crate::icons::IconId::x, &words);
                    if remove.clicked() {
                        events.push(Event::Action(
                            "parts.row",
                            json!({ "table": "bus", "remove": i + 1 }),
                        ));
                    }
                }
            });
        }
    }
    if d.new || d.own {
        ui.add_space(t.space_2);
        if crate::components::button(
            ui,
            crate::components::Kind::Secondary,
            strings::text(key!("part-bus-add")),
            None,
            0.0,
        )
        .clicked()
        {
            events.push(Event::Action("parts.row", json!({ "table": "bus" })));
            ask_added_row(ui.ctx(), "bus", d.bus.len());
        }
    }
    // A row just added comes into sight whole, with Add interface under it, never half hidden at the form's bottom edge,
    // and moves no more than that.
    // The rows a form opens with were not added: a station's form, opened after a form left with no row, opened
    // scrolled down to its row, past the fields a person types first.
    let count = ui.scope_id().with("part-bus-rows");
    let before = ui.data(|m| m.get_temp::<usize>(count));
    if !just_opened && before.is_some_and(|n| d.bus.len() > n) {
        ui.scroll_to_cursor(None);
    }
    ui.data_mut(|m| m.insert_temp(count, d.bus.len()));
}

/// The message of the field `field` of `d` in words; `None` while the field has none.
fn field_message(d: &ew_viewmodel::ew_api::PartSheet, field: &str) -> Option<String> {
    d.message(field).map(|m| strings::render(&m.text))
}
