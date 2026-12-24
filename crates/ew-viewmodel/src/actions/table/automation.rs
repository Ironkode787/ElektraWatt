// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The action table, section `automation`: the window's entries of the PLC, bus and fluid commands, each
//! building one declared command (`plc.*`, `bus.*`, `fluid.*`, `assembly.attach`) from the row or the selection it is
//! aimed at.

use super::super::enabled::*;
use super::super::*;
use crate::shell::fluid;
use crate::shell::plc;

pub(in crate::actions) const ACTIONS: &[ActionMeta] = &[
    // A CPU row's Attach cards without a station: the cards that wait for a CPU become children of the station.
    with_params(
        "station:ref, card?:ref",
        in_navigator(placed(
            place(
                Group::Station,
                20,
                CommandSize::Small,
                Some(key!("bar-attach-cards")),
            ),
            "cards",
            enabled_when_named(
                &["station"],
                cards_named,
                act(
                    "plc.attach_cards",
                    Command,
                    Menu::Plc,
                    &[],
                    writable,
                    sub(Menu::Plc, Submenu::AttachCards, false),
                    |s, p| s.lens_mut::<plc::State>().act_plc_attach_cards(p),
                ),
            ),
        )),
    ),
    // A station's Rack… (FR-PLC-028) opens its view as a tab, and the view's own controls.
    with_params(
        "station:ref",
        in_navigator(placed(
            place(Group::Station, 10, CommandSize::Small, Some(key!("bar-rack"))),
            "server",
            act(
                "plc.rack_editor",
                View,
                Menu::Plc,
                &[],
                project_open,
                sub(Menu::Plc, Submenu::RackEditor, false),
                |s, p| s.lens_mut::<plc::State>().act_plc_rack_editor(p),
            ),
        )),
    ),
    with_params(
        "head?:bool, slot?:uint, rack?:uint, module?:ref, position?:uint, card?:ref, step?:int, to?:bool",
        hidden(act(
            "plc.rack_select",
            View,
            Menu::Project,
            &[],
            project_open,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_select(p),
        )),
    ),
    // The commands on the module under a station view's cursor (`plc.module_*`): the view's own controls, in its bar
    // above the rack and on a right click on a card, as a module's settings stay on the module's own menu. They are
    // no buttons of the PLC tab, which is full at 1920 × 1080 in Dutch and in the long-text locale (doc 16a §5.3,
    // law 3).
    with_params(
        "part:text",
        hidden(with_icon(
            "refresh",
            act(
                "plc.module_replace",
                Command,
                Menu::Plc,
                &[],
                station_module,
                None,
                |s, p| s.lens_mut::<plc::State>().act_plc_module(p, "replace"),
            ),
        )),
    ),
    hidden(with_icon(
        "trash",
        act(
            "plc.module_remove",
            Command,
            Menu::Plc,
            &[],
            station_module,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_module(p, "empty"),
        ),
    )),
    with_params(
        "folio:page",
        hidden(with_icon(
            "pencil",
            act(
                "plc.module_draw",
                Command,
                Menu::Plc,
                &[],
                station_module_undrawn,
                None,
                |s, p| s.lens_mut::<plc::State>().act_plc_module(p, "draw"),
            ),
        )),
    ),
    // A drawn module's box put on another schematic page.
    with_params(
        "folio:page",
        hidden(with_icon(
            "file-arrow-right",
            act(
                "plc.module_move",
                Command,
                Menu::Plc,
                &[],
                station_module_movable,
                None,
                |s, p| s.lens_mut::<plc::State>().act_plc_module_move(p),
            ),
        )),
    ),
    // Place here: the part's box, bus ports or positions on the pointer on the page the view stands on; a
    // PLC navigator's row names its part, which the action words its refusal for.
    with_params(
        "device?:ref",
        hidden(with_icon(
            "plus",
            enabled_when_named(
                &["device"],
                |m, _| writable(m),
                act(
                    "plc.module_place",
                    Command,
                    Menu::Plc,
                    &[],
                    station_module_placeable,
                    None,
                    |s, p| s.lens_mut::<plc::State>().act_plc_module_place(p),
                ),
            ),
        )),
    ),
    // The channels of a card drawn in part on pages of their own after its last page; its PLC tree row and its line
    // under To do offer it.
    with_params(
        "card?:ref",
        hidden(with_icon(
            "file-plus",
            act(
                "plc.card_rest",
                Command,
                Menu::Plc,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<plc::State>().act_plc_card_rest(p),
            ),
        )),
    ),
    // A card of the older two-row form drawn again in one row in its place; the box's menu offers it.
    hidden(with_icon(
        "refresh",
        act(
            "plc.card_redraw",
            Command,
            Menu::Plc,
            &[],
            older_card,
            None,
            |s, _| s.lens_mut::<plc::State>().act_card_redraw(),
        ),
    )),
    // The terminals wired to a card take its wire on the pin that faces it; the box's menu offers it.
    hidden(with_icon(
        "plug-connected",
        act(
            "plc.card_terminals_face",
            Command,
            Menu::Plc,
            &[],
            card_box,
            None,
            |s, _| s.lens_mut::<plc::State>().act_card_terminals_face(),
        ),
    )),
    hidden(with_icon(
        "current-location",
        act(
            "plc.module_goto",
            View,
            Menu::Plc,
            &[],
            station_module_drawn,
            None,
            |s, _| s.lens_mut::<plc::State>().act_plc_module_goto(),
        ),
    )),
    hidden(with_icon(
        "arrow-left",
        act(
            "plc.module_left",
            Command,
            Menu::Plc,
            &[],
            station_module_slot,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_module(p, "up"),
        ),
    )),
    hidden(with_icon(
        "arrow-right",
        act(
            "plc.module_right",
            Command,
            Menu::Plc,
            &[],
            station_module_slot,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_module(p, "down"),
        ),
    )),
    with_params(
        "part:text, slot?:uint, rack?:uint, module?:ref, position?:uint",
        hidden(act(
            "plc.rack_add",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_add(p),
        )),
    ),
    // A configuration project's or a module's previewed addressing command (its row menu, FR-PLC-014/-015). A small
    // button since Select and Wire lead the tab, so that the tab keeps within 1920 in every language.
    with_params(
        "cmd:text, params?:json",
        in_navigator(placed(
            place(
                Group::Addresses,
                1,
                CommandSize::Small,
                Some(key!("bar-addresses")),
            ),
            "hash",
            act(
                "plc.preview",
                Command,
                Menu::Plc,
                &[],
                writable,
                sub(Menu::Plc, Submenu::PlcAddressing, false),
                |s, p| s.lens_mut::<plc::State>().act_plc_preview(p),
            ),
        )),
    ),
    // PLC exchange (doc 10 §4, §6): Export… and Import… on the PLC tab and in its menu, the import preview's own
    // controls.
    with_params(
        "format?:text, stations?:text, date?:text, path?:path, replace?:bool",
        placed(
            place(
                Group::Exchange,
                1,
                CommandSize::Small,
                Some(key!("bar-plc-export")),
            ),
            "transfer-out",
            act("plc.export", Command, Menu::Plc, &[], writable, None, |s, p| {
                s.lens_mut::<plc::State>().act_plc_export(p)
            }),
        ),
    ),
    with_params(
        "path?:path, complete?:bool",
        placed(
            place(
                Group::Exchange,
                2,
                CommandSize::Small,
                Some(key!("bar-plc-import")),
            ),
            "transfer-in",
            act("plc.import", View, Menu::Plc, &[], writable, None, |s, p| {
                s.lens_mut::<plc::State>().act_plc_import(p)
            }),
        ),
    ),
    with_params(
        "tab:enum(changed|conflicts|removed|parking)",
        hidden(act(
            "plc.import_tab",
            View,
            Menu::Output,
            &[],
            project_open,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_import_tab(p),
        )),
    ),
    with_params(
        "id:text, choice?:enum(ours|theirs|create)",
        hidden(act(
            "plc.import_choose",
            View,
            Menu::Output,
            &[],
            project_open,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_import_choose(p),
        )),
    ),
    hidden(act(
        "plc.import_apply",
        Command,
        Menu::Output,
        &[],
        writable,
        None,
        |s, _| s.lens_mut::<plc::State>().act_plc_import_apply(),
    )),
    // A configuration project row's Import instrument list… (FR-PLC-050), previewed.
    with_params(
        "config:ref, path?:path",
        in_navigator(placed(
            place(
                Group::PlcLists,
                3,
                CommandSize::Small,
                Some(key!("bar-instrument-list")),
            ),
            "file-spreadsheet",
            act(
                "plc.instrument_list",
                Command,
                Menu::Plc,
                &[],
                writable,
                sub(Menu::Plc, Submenu::InstrumentList, false),
                |s, p| s.lens_mut::<plc::State>().act_plc_instrument_list(p),
            ),
        )),
    ),
    // The PLC navigator rows' settings forms: Symbol policy…, Safety data…, Mode and safety….
    with_params(
        "config:ref, template?:text, tag_table?:text, strict_iec?:text",
        in_navigator(placed(
            place(Group::Addresses, 4, CommandSize::Small, None),
            "code",
            act(
                "plc.symbol_policy",
                Command,
                Menu::Plc,
                &[],
                writable,
                sub(Menu::Plc, Submenu::SymbolPolicy, false),
                |s, p| s.act_plc_symbol_policy(p),
            ),
        )),
    ),
    with_params(
        "module:ref, f_source?:text, f_dest?:text, f_wd_ms?:text",
        in_navigator(with_icon(
            "settings-2",
            act(
                "plc.module_safety",
                Command,
                Menu::Project,
                &[],
                writable,
                None,
                |s, p| s.act_plc_module_safety(p),
            ),
        )),
    ),
    with_params(
        "channel:ref, mode?:text, evaluation?:text, requirement?:text",
        in_navigator(with_icon(
            "adjustments",
            act(
                "plc.channel_settings",
                Command,
                Menu::Project,
                &[],
                writable,
                None,
                |s, p| s.act_plc_channel_settings(p),
            ),
        )),
    ),
    // PLC ▸ Addresses: Process-tag scheme… and Channel addresses at terminals; Fluid ▸ Media: Fluid settings….
    with_params(
        "scheme?:text",
        placed(
            place(Group::Addresses, 3, CommandSize::Small, None),
            "abc",
            act(
                "plc.process_tag_scheme",
                Command,
                Menu::Plc,
                &[],
                writable,
                None,
                |s, p| s.act_process_tag_scheme(p),
            ),
        ),
    ),
    with_params(
        "tube?:text, line_tags?:text, cut_allowance?:text, leakage?:text, load_warning?:text, estimates?:json",
        placed(
            place(Group::Media, 2, CommandSize::Small, None),
            "settings-2",
            act(
                "fluid.settings",
                Command,
                Menu::Fluid,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_settings(p),
            ),
        ),
    ),
    // The tube table's Propose fittings… (doc 11 §2.4 rule 8), in its tool line and on the Fluid tab: its preview, a
    // group's fitting changed, Apply.
    with_params(
        "group?:uint, part?:text, apply?:bool",
        placed(
            place(Group::FluidLists, 2, CommandSize::Small, None),
            "git-commit",
            act(
                "fluid.propose_fittings",
                Command,
                Menu::Fluid,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_propose_fittings(p),
            ),
        ),
    ),
    with_params(
        "on?:bool",
        placed(
            place(
                Group::Addresses,
                2,
                CommandSize::Small,
                Some(key!("bar-addresses-at-terminals")),
            ),
            "tags",
            act(
                "project.plc_addresses_at_terminals",
                Command,
                Menu::Plc,
                &[],
                writable,
                None,
                |s, p| s.act_plc_addresses_at_terminals(p),
            ),
        ),
    ),
    // A valve terminal row's Generate overview… (FR-FLU-033): the previewed overview pages; without a row, of the
    // selected valve terminal, greyed in words while none is selected.
    with_params(
        "station?:ref",
        in_navigator(placed(
            place(Group::FluidLists, 3, CommandSize::Small, None),
            "report-analytics",
            // A valve terminal's row names its terminal.
            enabled_when_named(
                &["station"],
                |m, _| writable(m),
                act(
                    "fluid.generate_overview",
                    Command,
                    Menu::Fluid,
                    &[],
                    valve_terminal_selected,
                    None,
                    |s, p| s.lens_mut::<fluid::State>().act_fluid_generate_overview(p),
                ),
            ),
        )),
    ),
    // A valve terminal's Add valve at position n (doc 11 §7): the valve child, then its symbol on the pointer.
    with_params(
        "module:ref, position:uint",
        hidden(with_icon(
            "plus",
            enabled_when_named(
                &["module"],
                valve_part_named,
                act(
                    "fluid.valve_add",
                    Command,
                    Menu::Project,
                    &[],
                    writable,
                    None,
                    |s, p| s.lens_mut::<fluid::State>().act_fluid_valve_add(p),
                ),
            ),
        )),
    ),
    // A position of a valve terminal drawn as its positions: Fill position n… and Replace… open the device
    // browser narrowed to valves for a terminal; the position takes the valve chosen (or `part`).
    with_params(
        "terminal:ref, module:ref, position:uint, part?:ref",
        hidden(with_icon(
            "droplet-plus",
            act(
                "fluid.cell_fill",
                Command,
                Menu::Project,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_cell_fill(p),
            ),
        )),
    ),
    // A terminal valve's Go to output: the channel that drives its solenoid, in the PLC list.
    with_params(
        "channel?:ref",
        hidden(with_icon(
            "current-location",
            act(
                "fluid.go_output",
                Command,
                Menu::Project,
                &[],
                project_open,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_go_output(p),
            ),
        )),
    ),
    // Drive a cylinder… (doc 11 §7.1 rule 14): the Drive card on a valve, a valve terminal's position (an empty one
    // filled), the station view's marked range or the selected valves, greyed with why a valve cannot drive.
    with_params(
        "valve?:ref, terminal?:ref, module?:ref, position?:uint, range?:bool",
        with_icon(
            "cylinder",
            enabled_when_named(
                &["valve", "terminal", "range"],
                drive_named,
                act(
                    "fluid.drive",
                    Command,
                    Menu::Fluid,
                    &[],
                    drive_selected,
                    None,
                    |s, p| s.lens_mut::<fluid::State>().act_fluid_drive(p),
                ),
            ),
        ),
    ),
    // A field of the Drive card: the card previewed again with the choice.
    with_params(
        "position?:uint, module?:ref, fill?:ref, actuator?:ref, extends?:text, \
         speed?:enum(none|flow_controls|exhaust_throttles), speed_part?:ref, \
         sensors?:enum(none|retracted|extended|both), sensor_part?:ref, location?:text, function?:text, \
         cycles?:text, load?:text",
        keeps_banner(hidden(act(
            "fluid.drive_set",
            Command,
            Menu::Fluid,
            &[],
            card_writable,
            None,
            |s, p| s.lens_mut::<fluid::State>().act_fluid_drive_set(p),
        ))),
    ),
    // New part… of a list of the Drive card: Parts on the cards that make one, its Save back to the card with it chosen.
    with_params(
        "list:enum(actuator|speed_part|sensor_part)",
        hidden(act(
            "fluid.drive_part_new",
            View,
            Menu::Fluid,
            &[],
            card_writable,
            None,
            |s, p| s.lens_mut::<fluid::State>().act_fluid_drive_part_new(p),
        )),
    ),
    // The Drive card's Next position: the column placed, the card on the next free position.
    keeps_banner(hidden(act(
        "fluid.drive_next",
        Command,
        Menu::Fluid,
        &[],
        card_writable,
        None,
        |s, _| s.lens_mut::<fluid::State>().act_fluid_drive_next(),
    ))),
    // A valve terminal drawn before as a free box: Draw as slots, previewed.
    with_params(
        "rep:ref",
        hidden(with_icon(
            "columns-3",
            act(
                "fluid.draw_slots",
                Command,
                Menu::Project,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_draw_slots(p),
            ),
        )),
    ),
    // Draw its valves in the terminal: valves put on its positions without a symbol stand in its cells.
    with_params(
        "terminal:ref",
        hidden(with_icon(
            "droplet-half-2",
            act(
                "fluid.draw_valves",
                Command,
                Menu::Project,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_draw_valves(p),
            ),
        )),
    ),
    // A stand-alone valve's Draw solenoid 14 on this page… or on an electrical page…: the coil's symbol on the
    // pointer on the electrical page in front, `page` (a folio or `new`), else the page the window asks for.
    with_params(
        "function:ref, page?:text",
        hidden(with_icon(
            "bolt",
            act(
                "fluid.draw_solenoid",
                Command,
                Menu::Project,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_draw_solenoid(p),
            ),
        )),
    ),
    // Cylinder sensors (doc 11 §3.4). Add sensors… on the Fluid tab (of the selected actuators, greyed in words while
    // none is selected), the cylinder's menu, its Properties' Sensors rows and the Actuator table, which name them.
    with_params(
        "actuators?:list(ref), at?:json, retracted?:bool, extended?:bool, intermediate?:bool, part?:text",
        placed(
            place(
                Group::FluidPlace,
                4,
                CommandSize::Small,
                Some(key!("bar-add-sensors")),
            ),
            "magnet",
            enabled_when_named(
                &["actuators"],
                |m, _| writable(m),
                act(
                    "fluid.add_sensors",
                    Command,
                    Menu::Fluid,
                    &[],
                    actuator_selected,
                    None,
                    |s, p| s.lens_mut::<fluid::State>().act_fluid_add_sensors(p),
                ),
            ),
        ),
    ),
    // A sensor's Draw on an electrical page… and Wire instead…: its electrical symbol on the pointer, several one
    // after another.
    with_params(
        "sensors:list(ref), page?:text",
        hidden(with_icon(
            "bolt",
            act(
                "fluid.draw_sensor",
                Command,
                Menu::Fluid,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_draw_sensor(p),
            ),
        )),
    ),
    // A sensor's Plug into an input…, Plug in instead… and the Actuator table's Plug into inputs of a station.
    with_params(
        "sensors:list(ref), input?:text, station?:ref",
        hidden(with_icon(
            "plug",
            act(
                "fluid.plug_sensor",
                Command,
                Menu::Fluid,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_plug_sensor(p),
            ),
        )),
    ),
    // A valve terminal's waiting sensors into its inputs, all in one step.
    with_params(
        "terminal:ref",
        hidden(with_icon(
            "plug",
            act(
                "fluid.plug_terminal_sensors",
                Command,
                Menu::Fluid,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_plug_terminal_sensors(p),
            ),
        )),
    ),
    with_params(
        "sensors:list(ref)",
        hidden(with_icon(
            "plug-connected",
            act(
                "fluid.unplug_sensor",
                Command,
                Menu::Fluid,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_unplug_sensor(p),
            ),
        )),
    ),
    // Delete sensor on an actuator's Sensors row.
    with_params(
        "sensors:list(ref)",
        hidden(with_icon(
            "trash",
            act(
                "fluid.delete_sensor",
                Command,
                Menu::Fluid,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_delete_sensor(p),
            ),
        )),
    ),
    // A multipin valve terminal's Draw the plug on an electrical page…: from any page, its menu, its Properties
    // row and the Fluid tab (of the selected terminal, greyed in words while none is selected).
    with_params(
        "terminal?:ref, page?:text",
        placed(
            place(
                Group::FluidLists,
                4,
                CommandSize::Small,
                Some(key!("bar-draw-plug")),
            ),
            "bolt",
            // A terminal's menu or Properties row names its terminal.
            enabled_when_named(
                &["terminal"],
                |m, _| writable(m),
                act(
                    "fluid.draw_plug",
                    Command,
                    Menu::Fluid,
                    &[],
                    multipin_terminal_selected,
                    None,
                    |s, p| s.lens_mut::<fluid::State>().act_fluid_draw_plug(p),
                ),
            ),
        ),
    ),
    // Plug ports beside the Tube: the open working ports of the selected valves plugged in one step, greyed in
    // words while no selected valve has one; EW-FL-001's fix does the same. A valve's menu names its valve.
    with_params(
        "valve?:text, port?:text, spare?:bool",
        placed(
            place(Group::Tubes, 3, CommandSize::Small, Some(key!("bar-plug-ports"))),
            "circle-dot",
            enabled_when_named(
                &["valve"],
                |m, _| writable(m),
                act(
                    "fluid.plug_ports",
                    Command,
                    Menu::Fluid,
                    &[],
                    open_ports_selected,
                    None,
                    |s, p| s.lens_mut::<fluid::State>().act_fluid_plug_ports(p),
                ),
            ),
        ),
    ),
    // An end that goes into another part's port (doc 11 §2.8 rules 13 and 15): Screw it in on a tube and Turn it round
    // on a device with two ports, in their menus and, the first, in the head of a tube's Properties.
    in_canvas(with_icon(
        "plug-connected",
        act(
            "fluid.screw_in",
            Command,
            Menu::Fluid,
            &[],
            screw_in_selected,
            None,
            |s, _| s.lens_mut::<fluid::State>().act_fluid_screw_in(),
        ),
    )),
    in_canvas(with_icon(
        "rotate-clockwise",
        act(
            "fluid.turn_round",
            Command,
            Menu::Fluid,
            &[],
            turn_round_selected,
            None,
            |s, _| s.lens_mut::<fluid::State>().act_fluid_turn_round(),
        ),
    )),
    // Go to a thing by its drawing: a valve's solenoid and the coil's valve, the symbol selected and named.
    with_params(
        "record:text, words?:text",
        hidden(with_icon(
            "current-location",
            enabled_when_named(
                &["record"],
                drawn_named,
                act("nav.show", View, Menu::Page, &[], has_pages, None, |s, p| {
                    s.act_nav_show(p)
                }),
            ),
        )),
    ),
    // A valve terminal made as a station, drawn on a fluid page as its positions: its PLC row, its rack dialog.
    with_params(
        "terminal:ref",
        hidden(with_icon(
            "columns-3",
            act(
                "fluid.draw_terminal",
                Command,
                Menu::Project,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_draw_terminal(p),
            ),
        )),
    ),
    // A fluid line's medium (its context menu) and New medium… (doc 11 §7, FR-FLU-008/-009).
    with_params(
        "line:ref, medium:ref",
        in_canvas(with_icon(
            "droplet",
            act(
                "fluid.set_medium",
                Command,
                Menu::Draw,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<fluid::State>().act_fluid_set_medium(p),
            ),
        )),
    ),
    with_params(
        "preset?:text, name?:text, p_nom?:text, discipline?:enum(@MEDIUM_KINDS), code?:text",
        placed(
            place(Group::Media, 1, CommandSize::Large, None),
            "bubble-plus",
            act(
                "fluid.medium_new",
                Command,
                Menu::Fluid,
                &[],
                writable,
                None,
                |s, p| s.act_fluid_medium_new(p),
            ),
        ),
    ),
    // New medium on the Pressure row of a supply whose medium another supply gives too, and on its toast (doc 11 §7).
    with_params(
        "device:ref",
        hidden(act(
            "fluid.medium_own",
            Command,
            Menu::Fluid,
            &[],
            writable,
            None,
            |s, p| s.act_fluid_medium_own(p),
        )),
    ),
    with_params(
        "module:ref, slot:text",
        hidden(act(
            "plc.rack_move",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_move(p),
        )),
    ),
    // A station is made as a rack and filled; a bus device is given to a PLC.
    with_params(
        "kind?:text",
        placed(
            place(
                Group::Station,
                1,
                CommandSize::Large,
                Some(key!("bar-new-station")),
            ),
            "cpu-2",
            act(
                "plc.new_station",
                Command,
                Menu::Plc,
                &[],
                writable,
                None,
                |s, p| s.lens_mut::<plc::State>().act_plc_new_station(p),
            ),
        ),
    ),
    with_params(
        "kind?:text, head?:text, config?:text, filter?:text",
        hidden(act(
            "plc.rack_set",
            View,
            Menu::Project,
            &[],
            project_open,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_set(p),
        )),
    ),
    with_params(
        "op:text, slot?:uint, rack?:uint, part?:text, folio?:text",
        hidden(act(
            "plc.rack_slot",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_slot(p),
        )),
    ),
    hidden(act(
        "plc.rack_create",
        Command,
        Menu::Project,
        &[],
        writable,
        None,
        |s, _| s.lens_mut::<plc::State>().act_plc_rack_create(),
    )),
    with_params(
        "step:text, folio?:text",
        hidden(act(
            "plc.rack_next",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_next(p),
        )),
    ),
    // A station's tag, or a card's, changed in its view; F2 in the view opens it (`shortcut_action`).
    with_params(
        "device?:ref, plc?:bool, text?:text, cancel?:bool",
        hidden(act(
            "plc.rack_rename",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_rename(p),
        )),
    ),
    // A valve terminal's positions in its view (doc 10 §3.7): the range commands of the view's bar and menu, the Part
    // and State cells of the positions table, and the header's Positions and Order code fields.
    with_params(
        "op:text, part?:ref, state?:text, column?:text, text?:text",
        hidden(act(
            "plc.rack_positions",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_positions(p),
        )),
    ),
    with_params(
        "module?:ref, position?:uint, column?:text, text?:text, state?:text, down?:bool, cancel?:bool",
        hidden(act(
            "plc.rack_cell",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_cell(p),
        )),
    ),
    with_params(
        "fact:text, text?:text, cancel?:bool",
        hidden(act(
            "plc.rack_fact",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_fact(p),
        )),
    ),
    // A valve terminal's parts (doc 11 §3.2, "A terminal over several pages", rule 12): the entries of a position's row
    // in its station view, of its head and of its box on a page.
    with_params(
        "terminal:ref, op:enum(start|next|before|page|join), first?:uint, last?:uint, page?:ref",
        hidden(act(
            "fluid.parts",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<plc::State>().act_fluid_parts(p),
        )),
    ),
    // The Positions field of the tool options card while a valve terminal's part made in a range hangs on the pointer
    // (doc 11 §3.2 rule 2).
    with_params(
        "text:text",
        hidden(act(
            "fluid.positions",
            Command,
            Menu::Project,
            &[],
            project_open,
            None,
            |s, p| {
                s.lens_mut::<crate::shell::schematic::State>()
                    .act_fluid_positions(p)
            },
        )),
    ),
    // A channel's symbol or function text typed in the view's channel table.
    with_params(
        "channel?:ref, column?:text, text?:text, next?:bool, cancel?:bool",
        hidden(act(
            "plc.rack_channel",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<plc::State>().act_plc_rack_channel(p),
        )),
    ),
    with_params(
        "device:ref, config?:ref",
        in_canvas(with_icon(
            "cpu",
            enabled_when_named(
                &["device"],
                plc_device_named,
                act(
                    "plc.add_to_plc",
                    Command,
                    Menu::Project,
                    &[],
                    writable,
                    None,
                    |s, p| s.lens_mut::<plc::State>().act_plc_add_to_plc(p),
                ),
            ),
        )),
    ),
];
