// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal of one's own made in Parts (doc 11 §3.2, "What Kind makes of the part"), a person's way: the card
//! Valve terminal, its Kind, Positions and Solenoids per position, Save, then the part placed and valves put on its
//! positions. Not here: the count of a terminal's positions after placing (`ew-api`'s `valve_count.rs`).

use crate::common::{Tmp, cursor, done, grid_point, make_project, tables, toast};
use ew_viewmodel::ew_api::PartSheet;
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::ew_api::output::{RackView, Uuid};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::{Value, json};

const POSITIONS: &str = "sections.fluid.positions";
const MOST: &str = "sections.fluid.position_range.max";
/// The clamp of the third pin.
const CLAMP: &str = "cp_pattern[2].csa_max";

/// A new project with the fluid page 201 beside its first page.
fn project(tmp: &Tmp) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    make_project(&mut s, &tmp.0.join("p.ew"), &[("201", "fluid", "Pneumatics")]);
    s
}

fn set(s: &mut ShellModel, field: &str, value: &str) {
    done(s, "parts.field", json!({"field": field, "value": value}));
}

/// The card Valve terminal in Parts, for a part numbered `number`.
fn card(s: &mut ShellModel, number: &str) {
    done(s, "parts.new", json!({"start": "valve_terminal"}));
    set(s, "manufacturer", "Example");
    set(s, "part_number", number);
}

fn draft(s: &ShellModel) -> &PartSheet {
    let open = s.parts_place().and_then(|p| p.sheet.as_ref());
    &open.expect("the part is open").sheet
}

/// The names of the pins of the part on show.
fn pins(s: &ShellModel) -> Vec<String> {
    draft(s).pins.iter().map(|p| p.name.clone()).collect()
}

/// The plug pins 1 to `n`, then `more`.
fn plug(n: u32, more: &[&str]) -> Vec<String> {
    let numbers = (1..=n).map(|k| k.to_string());
    numbers.chain(more.iter().map(|m| (*m).to_owned())).collect()
}

fn save(s: &mut ShellModel) {
    done(s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "saved: {:?}", s.dialog());
}

/// The part `number` as the project holds it.
fn held(s: &ShellModel, number: &str) -> Value {
    let world = s.world_for_tests().expect("a project");
    let lines = ew_commands::rows::model_lines(&world.model).expect("every record has a JSON form");
    (lines.into_iter())
        .filter_map(|(_, line)| serde_json::from_str::<Value>(&line).ok())
        .find(|v| v["part_number"] == number)
        .expect("the project holds the part")
}

/// The part `number` placed on page 201 by one click: the terminal of that box of positions.
fn place(s: &mut ShellModel, number: &str) -> Uuid {
    place_on(s, number, "201")
}

/// As [`place`], on page `folio`.
fn place_on(s: &mut ShellModel, number: &str, folio: &str) -> Uuid {
    done(s, "page.goto", json!({"folio": folio}));
    done(s, "place.pick", json!({"part": number, "template": 0}));
    let at = grid_point(s, (10, 10));
    cursor(s, at);
    done(s, "canvas.activate", json!({}));
    done(s, "page.goto", json!({"folio": folio}));
    let drawn = tables(s);
    (drawn.reps.iter())
        .find(|r| r.black_box.as_ref().is_some_and(|b| !b.cells.is_empty()))
        .and_then(|r| r.device)
        .unwrap_or_else(|| panic!("a box of positions: {}", toast(s)))
}

fn view(s: &ShellModel, terminal: Uuid) -> RackView {
    s.rack_view(terminal).expect("its view")
}

fn add_valve(s: &mut ShellModel, terminal: Uuid, position: u32) {
    let at = json!({"module": terminal.to_string(), "position": position});
    done(s, "fluid.valve_add", at);
}

/// The valves Check project finds no output for (EW-FL-002).
fn undriven(s: &mut ShellModel) -> Vec<String> {
    done(s, "messages.show", json!({"on": true}));
    done(s, "messages.check", json!({}));
    let table = s.nav(NavKind::Messages).and_then(|n| n.table());
    let rows = table.expect("the messages").nodes.iter();
    rows.filter(|n| n.cells.get(1).is_some_and(|c| c == "EW-FL-002"))
        .map(|n| n.label.clone())
        .collect()
}

/// A bus node of 4, 6 and 12 positions has the pins L+ and M and two outputs a position, is placed as its positions,
/// on as many pages as they need, and each valve put on it is driven by an output.
#[test]
fn a_bus_node_of_ones_own_is_placed_as_its_positions_and_drives_its_valves() {
    for n in [4_u32, 6, 12] {
        let tmp = Tmp::new("own-terminal-node");
        let mut s = project(&tmp);
        let number = format!("OWN-VTM-{n}");
        card(&mut s, &number);
        set(&mut s, POSITIONS, &n.to_string());
        save(&mut s);
        let t = place(&mut s, &number);
        assert_eq!(view(&s, t).cells.len(), n as usize);
        for p in [1, n] {
            add_valve(&mut s, t, p);
        }
        let cells = view(&s, t).cells;
        for p in [1, n] {
            let at = &cells[p as usize - 1].at;
            assert!(at.valve.is_some(), "a valve on {p}: {}", toast(&s));
            assert!(at.outputs.starts_with("14 "), "driven by {:?}", at.outputs);
        }
        assert_eq!(undriven(&mut s), Vec::<String>::new());
        let part = held(&s, &number);
        let plc = &part["sections"]["plc"];
        assert_eq!(plc["pin_of"], Value::Null, "an output has no pin");
        assert_eq!(plc["channels"]["count"], 2 * n);
        assert_eq!(plc["unbound"], "deactivated");
        assert_eq!(part["category"][0], "ValveTerminalNode");
        let names: Vec<&Value> = (part["cp_pattern"].as_array().expect("pins").iter())
            .map(|c| &c["designation"])
            .collect();
        assert_eq!(names, ["L+", "M"]);
        s.shutdown();
    }
}

/// A multipin of 4, 6 and 12 positions has the plug pins its solenoids take, two or one a position, and one common; the
/// valve on its last position names its last plug pin.
#[test]
fn a_multipin_of_ones_own_has_its_plug_pins_and_a_common() {
    for (n, per) in [(4_u32, 2), (6, 2), (12, 2), (4, 1), (6, 1), (12, 1)] {
        let tmp = Tmp::new("own-terminal-plug");
        let mut s = project(&tmp);
        card(&mut s, "OWN-VTP");
        set(&mut s, "terminal.kind", "multipin");
        set(&mut s, "terminal.solenoids", &per.to_string());
        set(&mut s, POSITIONS, &n.to_string());
        assert_eq!(pins(&s), plug(n * per, &["COM"]));
        assert_eq!(draft(&s).bus, [], "no bus node, no network port");
        save(&mut s);
        assert_eq!(held(&s, "OWN-VTP")["sections"]["plc"], Value::Null);
        let t = place(&mut s, "OWN-VTP");
        add_valve(&mut s, t, n);
        let cells = view(&s, t).cells;
        assert_eq!(cells.len(), n as usize);
        let first = (n * per - per + 1).to_string();
        let taken: Vec<(&str, &str)> = (cells[n as usize - 1].at.pins.iter())
            .map(|(solenoid, pin, _)| (solenoid.as_str(), pin.as_str()))
            .collect();
        assert_eq!(taken.first(), Some(&("14", first.as_str())));
        s.shutdown();
    }
}

/// The count of positions adds the plug pins it needs, up to the most the part is made in, and leaves what the person
/// typed: the common under his name, a clamp at pin 3, also on the part saved and opened again.
#[test]
fn a_plug_grows_with_the_positions_and_keeps_what_was_typed() {
    let tmp = Tmp::new("own-terminal-grows");
    let mut s = project(&tmp);
    card(&mut s, "OWN-VTP");
    set(&mut s, "terminal.kind", "multipin");
    let common = draft(&s).pins.iter().find(|p| p.name == "COM").map(|p| p.idx);
    done(&mut s, "part.pin", json!({"pin": common, "name": "25"}));
    set(&mut s, CLAMP, "1.5");
    set(&mut s, POSITIONS, "6");
    assert_eq!(pins(&s), plug(12, &["25"]));
    assert_eq!(draft(&s).text(CLAMP), "1.5");
    save(&mut s);
    done(&mut s, "parts.open", json!({"part": "OWN-VTP"}));
    set(&mut s, MOST, "8");
    assert_eq!(pins(&s), plug(16, &["25"]));
    set(&mut s, MOST, "");
    set(&mut s, POSITIONS, "4");
    assert_eq!(pins(&s), plug(8, &["25"]));
    assert_eq!(draft(&s).text(CLAMP), "1.5");
    s.shutdown();
}

/// The kind changed there and back takes its own pins and its network port along, the port as it was typed, and leaves
/// the pin a person added.
#[test]
fn a_change_of_kind_takes_its_own_pins_and_leaves_the_added_one() {
    let tmp = Tmp::new("own-terminal-kind");
    let mut s = project(&tmp);
    card(&mut s, "OWN-VT");
    done(&mut s, "part.pin", json!({"add": true, "name": "FE"}));
    let fe = draft(&s).pins.iter().find(|p| p.name == "FE").map(|p| p.idx);
    done(&mut s, "part.pin", json!({"pin": fe, "role": "fe"}));
    set(&mut s, "bus.0.interface", "P1");
    let port = draft(&s).bus.clone();
    assert_eq!(port.len(), 1);
    set(&mut s, "terminal.kind", "multipin");
    assert_eq!(pins(&s), plug(8, &["COM", "FE"]));
    assert_eq!(draft(&s).bus, []);
    set(&mut s, "terminal.kind", "node");
    assert_eq!(pins(&s), ["L+", "M", "FE"]);
    assert_eq!(draft(&s).bus, port);
    assert_eq!(draft(&s).plc.count, "8");
    s.shutdown();
}

/// Placed on an electrical page a bus node of one's own is a box with its supply L+ and M to wire, and no output's pin.
#[test]
fn a_bus_node_of_ones_own_shows_its_supply_on_an_electrical_page() {
    let tmp = Tmp::new("own-terminal-electrical");
    let mut s = project(&tmp);
    card(&mut s, "OWN-VTM");
    save(&mut s);
    done(&mut s, "page.goto", json!({"folio": "1"}));
    done(&mut s, "place.pick", json!({"part": "OWN-VTM", "template": 0}));
    let at = grid_point(&s, (10, 10));
    cursor(&mut s, at);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "page.goto", json!({"folio": "1"}));
    let drawn = tables(&s);
    let mut pins: Vec<&str> = (drawn.cps.iter())
        .filter_map(|c| c.label.rsplit(':').next())
        .collect();
    pins.sort_unstable();
    assert_eq!(pins, ["L+", "M"], "{}", toast(&s));
    s.shutdown();
}

/// A copy of each of the starter's terminals, opened and saved with none of its fields changed but its number, has the
/// pins, the sections and the place in the lists of its origin.
#[test]
fn a_copy_of_the_starters_terminals_is_saved_as_it_was() {
    for starter in ["EW-GEN-VTM-1", "EW-GEN-VTM-2", "EW-GEN-VTP-1"] {
        let tmp = Tmp::new("own-terminal-copy");
        let mut s = project(&tmp);
        place(&mut s, starter);
        done(&mut s, "tool.select", json!({}));
        done(&mut s, "parts.open", json!({ "part": starter }));
        done(&mut s, "parts.own", json!({}));
        set(&mut s, "manufacturer", "Example");
        set(&mut s, "part_number", "OWN-COPY");
        save(&mut s);
        let (origin, copy) = (held(&s, starter), held(&s, "OWN-COPY"));
        for member in ["cp_pattern", "sections", "category"] {
            assert_eq!(copy[member], origin[member], "{starter}: {member}");
        }
        s.shutdown();
    }
}

/// R2-9: in the device picker, a valve terminal (starter or user-made) names its valve positions and inputs (and
/// module capacity) from `part_terminal`'s own data and does not offer `Arrange…`, while a plain box part (such as
/// an input module) still offers `Arrange…`.
#[test]
fn the_picker_names_a_valve_terminals_positions_and_inputs_without_arrange() {
    let tmp = Tmp::new("own-terminal-picker");
    let mut s = project(&tmp);
    card(&mut s, "OWN-VTM-6");
    set(&mut s, POSITIONS, "6");
    save(&mut s);

    done(&mut s, "page.goto", json!({"folio": "201"}));
    done(&mut s, "tool.place_part", json!({}));
    let row_of = |s: &ShellModel, number: &str| {
        let picker = s.picker().expect("the picker");
        let p = picker
            .catalogue
            .parts
            .iter()
            .position(|part| part.part_number == number)
            .unwrap_or_else(|| panic!("{number} in catalogue"));
        (
            picker.terminal_words(p),
            picker.shows_arrange(ew_viewmodel::tools::PickerRow::Part(p)),
        )
    };
    assert_eq!(
        row_of(&s, "EW-GEN-VTM-1"),
        (Some("4 positions · 0 inputs (up to 2 modules)".to_owned()), false)
    );
    assert_eq!(
        row_of(&s, "EW-GEN-VTM-2"),
        (
            Some("4–24 positions · 0 inputs (up to 2 modules)".to_owned()),
            false
        )
    );
    assert_eq!(
        row_of(&s, "EW-GEN-VTP-1"),
        (Some("8 positions · 0 inputs".to_owned()), false)
    );
    assert_eq!(
        row_of(&s, "OWN-VTM-6"),
        (Some("6 positions · 0 inputs".to_owned()), false)
    );
    // An input module is not a valve terminal: Arrange… stays offered for it.
    assert_eq!(row_of(&s, "EW-GEN-VTI-1"), (None, true));

    // Dutch wording too.
    done(&mut s, "view.language", json!({ "value": "nl" }));
    assert_eq!(
        row_of(&s, "EW-GEN-VTM-2"),
        (
            Some("4–24 posities · 0 ingangen (tot 2 modules)".to_owned()),
            false
        )
    );
    s.shutdown();
}

/// The valve OWN-VLV with a symbol of one's own, drawn on the 4 mm grid, saved: that symbol's key.
fn own_valve(s: &mut ShellModel) -> String {
    done(s, "parts.new", json!({"start": "terminal_valve"}));
    set(s, "manufacturer", "Example");
    set(s, "part_number", "OWN-VLV");
    done(s, "parts.draw", json!({"piece": 0, "from": "change"}));
    let his = s.symbol_editor().expect("its drawing").draft.key.clone();
    save(s);
    save(s);
    done(s, "parts.back", json!({}));
    his
}

/// Puts the valve `number` on position `position` of `terminal` as its cell's Fill does.
fn fill(s: &mut ShellModel, terminal: Uuid, position: u32, number: &str) {
    let cell =
        json!({"terminal": terminal.to_string(), "module": terminal.to_string(), "position": position});
    done(s, "fluid.cell_fill", cell);
    done(s, "picker.filter", json!({"text": number}));
    done(s, "picker.choose", json!({}));
}

/// A valve of one's own with a symbol of one's own beside the starter's valve of the same function: each is drawn in its
/// cell with its own part's symbol, whichever symbols the project holds. On a page of another grid than his symbol's
/// the valve stands on its position undrawn, and the outcome says why.
#[test]
fn a_valve_is_drawn_in_its_cell_with_its_own_parts_symbol() {
    let tmp = Tmp::new("own-valve-symbol");
    let mut s = project(&tmp);
    let grid = json!({"num": 4_000_000, "den": 1});
    let page = json!({"number": 202, "title": "Valves", "kind": "fluid", "grid": grid});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "page.create", "params": page}),
    );
    let his = own_valve(&mut s);
    let valves = |s: &ShellModel| -> Vec<String> {
        (tables(s).reps.iter())
            .map(|r| r.symbol_key.clone())
            .filter(|k| *k == his || k.starts_with("ew.iso.valve-5-2"))
            .collect()
    };
    let terminal = place_on(&mut s, "EW-GEN-VTM-1", "202");
    // Starter first so the starter valve symbol is already embedded before OWN-VLV is filled.
    fill(&mut s, terminal, 1, "EW-GEN-VLV-3");
    fill(&mut s, terminal, 2, "OWN-VLV");
    let mut drawn = valves(&s);
    drawn.sort();
    assert_eq!(drawn, ["ew.iso.valve-5-2-sol-spring", his.as_str()]);
    let terminal = place_on(&mut s, "EW-GEN-VTM-1", "201");
    fill(&mut s, terminal, 1, "OWN-VLV");
    assert_eq!(valves(&s), Vec::<String>::new(), "{}", toast(&s));
    assert!(
        toast(&s).contains(
            "its own symbol is drawn on another connection grid than the page. Place it on the page from Devices. Position 1:"
        ),
        "{}",
        toast(&s)
    );
    s.shutdown();
}

/// A valve that its cell does not draw, his symbol standing on another grid than the page, is placed with that symbol,
/// as a copy on the page's grid: from Devices, as the outcome of filling the cell says, and on the pointer after Add
/// valve at position 2.
#[test]
fn a_valve_its_cell_does_not_draw_is_placed_with_its_own_symbol() {
    let tmp = Tmp::new("own-valve-placed");
    let mut s = project(&tmp);
    let his = own_valve(&mut s);
    let terminal = place(&mut s, "EW-GEN-VTM-1");
    let drawn = |s: &ShellModel| -> Vec<String> {
        (tables(s).reps.iter().map(|r| r.symbol_key.clone()))
            .filter(|k| k.contains("valve") && !k.contains("supply"))
            .collect()
    };
    let click = |s: &mut ShellModel, k: (i64, i64)| {
        let at = grid_point(s, k);
        cursor(s, at);
        done(s, "canvas.activate", json!({}));
        done(s, "ui.dismiss", json!({}));
    };
    fill(&mut s, terminal, 1, "OWN-VLV");
    let valve = s.world_for_tests().expect("a project").model.clone();
    let lines = ew_commands::rows::model_lines(&valve).expect("every record has a JSON form");
    let copy = held(&s, "OWN-VLV")["id"].clone();
    let valve = (lines.into_iter())
        .filter_map(|(_, line)| serde_json::from_str::<Value>(&line).ok())
        .find(|v| v["parts"][0]["part"]["copy"] == copy)
        .expect("the valve on position 1");
    done(&mut s, "place.pick", json!({"function": valve["id"]}));
    click(&mut s, (20, 40));
    assert!(
        matches!(&drawn(&s)[..], [k] if k.starts_with(&his)),
        "from Devices: {:?}",
        drawn(&s)
    );
    add_valve(&mut s, terminal, 2);
    click(&mut s, (50, 40));
    assert!(
        drawn(&s).len() == 2 && drawn(&s).iter().all(|k| k.starts_with(&his)),
        "Add valve: {:?}",
        drawn(&s)
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(drawn(&s).len(), 1, "one undo step");
    s.shutdown();
}

/// Drive a cylinder… draws an own valve and an own cylinder with their own symbols on a page of their grid, and draws
/// starter valves and cylinders with the starter's symbols even once those own symbols are held in the project.
#[test]
fn drive_a_cylinder_draws_an_own_valve_and_cylinder_with_their_own_symbols() {
    use ew_viewmodel::shell::CardOrigin;
    use ew_viewmodel::shell::fluid::dialogs::FluidCardOrigin;

    let tmp = Tmp::new("own-drive-cylinder");
    let mut s = project(&tmp);
    let grid = json!({"num": 4_000_000, "den": 1});
    let page = json!({"number": 202, "title": "Valves", "kind": "fluid", "grid": grid});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "page.create", "params": page}),
    );
    let his_valve = own_valve(&mut s);
    crate::common::own_open(&mut s, "EW-GEN-CYL-1", "OWN-CYL");
    done(&mut s, "parts.draw", json!({"piece": 0, "from": "change"}));
    let his_cyl = s.symbol_editor().expect("its drawing").draft.key.clone();
    save(&mut s);
    save(&mut s);
    done(&mut s, "parts.back", json!({}));

    done(&mut s, "page.goto", json!({"folio": "202"}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-VTM-1", "template": 0}),
    );
    let at = grid_point(&s, (10, 30));
    cursor(&mut s, at);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "page.goto", json!({"folio": "202"}));
    let terminal = (tables(&s).reps.iter())
        .find(|r| r.black_box.as_ref().is_some_and(|b| !b.cells.is_empty()))
        .and_then(|r| r.device)
        .unwrap_or_else(|| panic!("a box of positions: {}", toast(&s)));
    let drive_position = |s: &mut ShellModel, pos: u32, valve_part: &str, cyl_part: &str| {
        done(
            s,
            "fluid.drive",
            json!({ "terminal": terminal.to_string(), "module": terminal.to_string(), "position": pos }),
        );
        let Some(CardOrigin::Fluid(FluidCardOrigin::Drive(card))) =
            s.property_grid().card().map(|c| &c.origin)
        else {
            panic!("no Drive card on position {pos}");
        };
        let fill = card
            .valves
            .iter()
            .find(|(_, w)| w.contains(valve_part))
            .map(|(id, _)| id.to_string())
            .unwrap_or_else(|| panic!("{valve_part} not in {:?}", card.valves));
        let actuator = card
            .offers
            .iter()
            .find(|o| o.words.contains(cyl_part))
            .map(|o| o.part.to_string())
            .unwrap_or_else(|| panic!("{cyl_part} not in {:?}", card.offers));
        done(
            s,
            "fluid.drive_set",
            json!({ "fill": fill, "actuator": actuator }),
        );
        done(s, "preview.apply", json!({}));
    };
    drive_position(&mut s, 1, "OWN-VLV", "OWN-CYL");
    drive_position(&mut s, 2, "EW-GEN-VLV-3", "EW-GEN-CYL-1");

    let mut valves: Vec<String> = (tables(&s).reps.iter())
        .map(|r| r.symbol_key.clone())
        .filter(|k| *k == his_valve || k.starts_with("ew.iso.valve-5-2"))
        .collect();
    valves.sort();
    assert_eq!(valves, ["ew.iso.valve-5-2-sol-spring", his_valve.as_str()]);

    let mut cylinders: Vec<String> = (tables(&s).reps.iter())
        .map(|r| r.symbol_key.clone())
        .filter(|k| *k == his_cyl || k.starts_with("ew.iso.cylinder-double-acting"))
        .collect();
    cylinders.sort();
    assert_eq!(cylinders, ["ew.iso.cylinder-double-acting", his_cyl.as_str()]);
    s.shutdown();
}
