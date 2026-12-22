// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drive a cylinder… in the window (doc 11 §7.1 rules 14 to 17) on a writable copy of the sample's valve terminal
//! -201K1, whose valves -201K1-Q1 and -Q2 drive the cylinders -201M1 and -M2 and whose -Q3 and -Q4 are spare: the
//! entries and their reasons, the Drive card with its ghost, Next position and several valves one column after another.
//! Not here: the column's records and the command's refusals (`ew-api`'s `drive_cylinder.rs`).

use crate::common::{Tmp, done, failed, refused, sheet, tables, toast};

use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::ew_api::commands::SpeedParam;
use ew_viewmodel::shell::fluid::dialogs::FluidCardOrigin;
use ew_viewmodel::shell::fluid::{DriveAt, DriveCard};
use ew_viewmodel::shell::{CardOrigin, Mode, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

/// What these tests need of the sample, in one place (a changed sample moves here): fluid page 201 with the valve
/// terminal -201K1, whose -Q1 drives -201M1 and whose -Q3 and -Q4 are spare.
const PAGE: &str = "201";
const TERMINAL: &str = "-201K1";
const DRIVING: &str = "-201K1-Q1";
const DRIVEN: &str = "-201M1";
const SPARE: &str = "-201K1-Q3";
const SPARE_2: &str = "-201K1-Q4";

/// The ID of the device tagged `tag`, selected as a navigator selects it.
fn select(s: &mut ShellModel, tag: &str) -> String {
    done(s, "select.set", json!({ "refs": [format!("tag:{tag}")] }));
    s.selection().items[0].0.to_string()
}

/// The open Drive card.
#[track_caller]
fn card(s: &ShellModel) -> DriveCard {
    match s.property_grid().card().map(|c| &c.origin) {
        Some(CardOrigin::Fluid(FluidCardOrigin::Drive(d))) => (**d).clone(),
        other => panic!("no Drive card: {other:?}"),
    }
}

/// The position the card's column stands on.
fn position(c: &DriveCard) -> Option<u32> {
    c.position().map(|p| p.position)
}

/// The position Next position goes to.
fn next(c: &DriveCard) -> Option<u32> {
    match c.next {
        Ok(DriveAt::Position { position, .. }) => Some(position),
        _ => None,
    }
}

/// Rules 14 to 16: Drive a cylinder… on the spare -201K1-Q3 opens the card on its position with the first actuator
/// chosen and its column drawn as a ghost on the page; Next position places the column, says so, and opens the card on
/// -Q4 with the choices kept and the Function counted on; with every position driving it is greyed in words, and the
/// column of -Q4 with flow controls stands beside that of -Q3 (rule 9).
#[test]
fn next_position_places_the_column_and_counts_the_function_on() {
    let tmp = Tmp::new("drive-next");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    let q3 = select(&mut s, SPARE);
    done(&mut s, "fluid.drive", json!({ "valve": q3 }));
    let c = card(&s);
    assert_eq!((position(&c), c.lead()), (Some(3), format!("of {TERMINAL}")));
    assert!(c.cmd.actuator.is_some(), "the first actuator is chosen");
    let marks = s.drive_marks(0);
    assert!(!marks.lines.is_empty() && marks.chip.is_some(), "{marks:?}");
    assert!(marks.crossed.is_empty() && marks.outside.is_empty(), "{marks:?}");
    assert_eq!(next(&c), Some(4));

    done(
        &mut s,
        "fluid.drive_set",
        json!({ "function": "Clamp 09", "speed": "flow_controls" }),
    );
    assert!(
        card(&s).cmd.speed_part.is_some(),
        "the first flow control is chosen"
    );
    done(&mut s, "fluid.drive_next", json!({}));
    assert!(toast(&s).contains(&format!("driven by {SPARE}")), "{}", toast(&s));
    let c = card(&s);
    assert_eq!(position(&c), Some(4));
    assert_eq!(c.cmd.function.as_deref(), Some("Clamp 10"));
    assert_eq!(c.cmd.speed, SpeedParam::FlowControls);
    let why = c.next.clone().expect_err("every other position drives");
    assert_eq!(
        strings::render(&why),
        format!("Every position of {TERMINAL} drives an actuator or holds a blanking plate.")
    );
    assert_eq!(refused(&mut s, "fluid.drive_next", json!({})), "drive-next-none");

    // Rule 9: the spare's column keeps its texts to its own span, so the neighbour's column with flow controls stands
    // beside it.
    done(&mut s, "preview.apply", json!({}));
    assert!(
        toast(&s).contains(&format!("driven by {SPARE_2}")),
        "{}",
        toast(&s)
    );
}

/// Rule 20: the card's Location is that of the cylinders drawn on the page, listed among the project's locations; the
/// column stands in it. Another one chosen there is the column's and stays through Next position; words that name no
/// location are refused and change nothing.
#[test]
fn the_location_chosen_on_the_card_is_the_columns() {
    let tmp = Tmp::new("drive-location");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    let q3 = select(&mut s, SPARE);
    done(&mut s, "fluid.drive", json!({ "valve": q3 }));
    let shown = |c: &DriveCard| {
        let now = c.cmd.location.map(|l| l.as_uuid());
        (c.locations.iter().find(|(id, _)| Some(*id) == now)).map(|(_, code)| code.clone())
    };
    let c = card(&s);
    assert_eq!(shown(&c).as_deref(), Some("+FLD"));
    assert!(
        c.locations.iter().any(|(_, code)| code == "+CAB"),
        "{:?}",
        c.locations
    );
    failed(&mut s, "fluid.drive_set", json!({ "location": "+NONE" }));
    assert_eq!(shown(&card(&s)).as_deref(), Some("+FLD"));
    // The Details say where the pieces stand while that is not the page's own location, +CAB.
    let stands = |s: &ShellModel| {
        s.preview_pane()
            .notices()
            .iter()
            .any(|n| n.words().contains(" stand in +FLD"))
    };
    done(&mut s, "fluid.drive_set", json!({ "speed": "flow_controls" }));
    assert!(stands(&s));
    done(&mut s, "fluid.drive_set", json!({ "location": "+CAB" }));
    assert!(!stands(&s));
    done(&mut s, "fluid.drive_next", json!({}));
    assert_eq!(
        shown(&card(&s)).as_deref(),
        Some("+CAB"),
        "kept for the next column"
    );
}

/// Rule 14: on the terminal's box each valve's cell offers Drive a cylinder…, greyed in words where the valve drives
/// already, as the valve's own menu is, and the body's menu of every position offers none; the command refuses it alike.
#[test]
fn drive_is_greyed_in_words_where_a_valve_drives_already() {
    let tmp = Tmp::new("drive-menus");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    let why = format!("{DRIVING} drives {DRIVEN} already: choose a position that drives nothing");
    // The symbol of `device` on the page selected alone: the terminal's box drawn as its positions, a valve's symbol.
    let symbol = |s: &mut ShellModel, device: &str| {
        let rep = tables(s)
            .reps
            .iter()
            .find(|r| {
                r.device.is_some_and(|d| d.to_string() == device)
                    && r.black_box.as_ref().is_none_or(|b| !b.cells.is_empty())
            })
            .map(|r| r.id.to_string())
            .expect("its symbol");
        done(s, "select.set", json!({ "ids": [rep] }));
    };
    let terminal = select(&mut s, TERMINAL);
    symbol(&mut s, &terminal);
    let drives = |menu: Vec<ew_viewmodel::actions::ActionItem>| -> Vec<(u64, bool)> {
        menu.into_iter()
            .filter(|i| i.id == "fluid.drive")
            .map(|i| (i.params["position"].as_u64().unwrap_or(0), i.enabled))
            .collect()
    };
    assert_eq!(drives(canvas_menu(&s, MenuSpot::Object, None)), []);
    let cells = tables(&s)
        .reps
        .iter()
        .filter(|r| r.device.is_some_and(|d| d.to_string() == terminal))
        .find_map(|r| r.black_box.as_ref().filter(|b| !b.cells.is_empty()))
        .map(|b| b.cells.clone())
        .expect("the terminal's cells");
    let drive: Vec<(u64, bool)> = cells
        .iter()
        .flat_map(|c| {
            let [x0, y0, x1, y1] = c.rect;
            drives(canvas_menu(
                &s,
                MenuSpot::Object,
                Some(sheet(&s, ((x0 + x1) / 2, (y0 + y1) / 2))),
            ))
        })
        .collect();
    assert_eq!(drive, [(1, false), (2, false), (3, true), (4, true)]);
    let q1 = select(&mut s, DRIVING);
    symbol(&mut s, &q1);
    let item = canvas_menu(&s, MenuSpot::Object, None)
        .into_iter()
        .find(|i| i.id == "fluid.drive")
        .expect("the valve's own entry");
    assert_eq!(
        (item.enabled, item.reason.as_deref()),
        (false, Some(why.as_str()))
    );
    assert_eq!(
        refused(&mut s, "fluid.drive", json!({ "valve": q1 })),
        "refusal-drive-drives"
    );
}

/// Rule 16: Next position wraps past the positions that drive to the first free one; a blanking plate is passed over
/// too, and says why in the Position list; a range of the station view opens one column after another (rule 17).
#[test]
fn next_position_wraps_past_driving_positions_and_blanking_plates() {
    let tmp = Tmp::new("drive-wrap");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    let q4 = select(&mut s, SPARE_2);
    done(&mut s, "fluid.drive", json!({ "valve": q4 }));
    assert_eq!(next(&card(&s)), Some(3));
    done(&mut s, "preview.cancel", json!({}));

    let terminal = select(&mut s, TERMINAL);
    done(&mut s, "plc.rack_editor", json!({ "station": terminal }));
    let at = |n: u32, to: bool| json!({ "module": terminal, "position": n, "to": to });
    done(&mut s, "plc.rack_select", at(3, false));
    done(&mut s, "plc.rack_positions", json!({ "op": "blank" }));
    done(&mut s, "preview.apply", json!({}));
    done(&mut s, "fluid.drive", json!({ "valve": q4 }));
    let c = card(&s);
    assert!(c.next.is_err(), "{:?}", c.next);
    let plate = c.positions.iter().find(|p| p.position == 3).expect("position 3");
    assert!(plate.blank && plate.reason.is_some(), "{plate:?}");
    done(&mut s, "preview.cancel", json!({}));

    // The range 1 to 4 drives from 4 alone: 1 and 2 drive, 3 holds the plate.
    done(&mut s, "plc.rack_editor", json!({ "station": terminal }));
    done(&mut s, "plc.rack_select", at(1, false));
    done(&mut s, "plc.rack_select", at(4, true));
    done(&mut s, "fluid.drive", json!({ "range": true }));
    let c = card(&s);
    assert_eq!((position(&c), c.queue.len()), (Some(4), 1));
}

/// Rule 19 on stand-alone valves, in the card's words: a valve under the drawing area's top edge has no room for its
/// column, one turned a quarter points its working ports aside, and a 3/2 valve has one working port for a
/// double-acting cylinder.
#[test]
fn a_stand_alone_valve_that_cannot_take_a_column_is_refused_in_words() {
    let tmp = Tmp::new("drive-stand-alone");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    // Places the starter part `part` at (200, `y`) mm on the page and drives it as the command search does.
    let drive = |s: &mut ShellModel, part: &str, y: f64| {
        let valve = place_valve(s, part, y);
        done(s, "fluid.drive", json!({ "valve": valve }));
    };
    drive(&mut s, "EW-GEN-VLV-1", 20.0);
    let words = failed(&mut s, "preview.apply", json!({}));
    assert!(
        words.starts_with("the column of -")
            && words
                .contains(" grid steps above the valve and the drawing area leaves 2: move the valve down"),
        "{words}"
    );
    done(&mut s, "preview.cancel", json!({}));
    done(&mut s, "tool.rotate_cw", json!({}));
    done(&mut s, "fluid.drive", json!({}));
    let words = failed(&mut s, "preview.apply", json!({}));
    assert!(
        words.ends_with(" point right: turn the valve so that they point up"),
        "{words}"
    );
    done(&mut s, "preview.cancel", json!({}));
    drive(&mut s, "EW-GEN-VLV-2", 120.0);
    let words = failed(&mut s, "preview.apply", json!({}));
    // The actuator the card offers first: the sample's own cylinder part where it has one.
    assert!(
        words.contains(" has one working port and EW-GEN-CYL-")
            && words.ends_with(" needs two: choose a single-acting actuator or a 5/2 or 5/3 valve"),
        "{words}"
    );
}

/// The sheet rectangle of the symbol of device `id` on the focused page.
fn body(s: &ShellModel, id: &str) -> ((i64, i64), (i64, i64)) {
    let t = tables(s);
    let r = t
        .reps
        .iter()
        .find(|r| r.device.is_some_and(|d| d.to_string() == id))
        .expect("its symbol");
    let [x0, y0, x1, y1] = r.body;
    (sheet(s, (x0, y0)), sheet(s, (x1, y1)))
}

/// Places the starter part `part` at (200, `y`) mm on the page and returns the ID of its device, as the Drive card
/// names it.
fn place_valve(s: &mut ShellModel, part: &str, y: f64) -> String {
    done(s, "tool.place_part", json!({}));
    done(s, "place.pick", json!({ "part": part }));
    done(s, "cursor.set", json!({ "x_mm": 200.0, "y_mm": y }));
    done(s, "canvas.activate", json!({}));
    done(s, "tool.select", json!({}));
    done(s, "fluid.drive", json!({}));
    let valve = card(s).cmd.valve.expect("a stand-alone valve").to_string();
    done(s, "preview.cancel", json!({}));
    valve
}

/// Rule 15 where the column is refused: the page view keeps the valve's symbol in view, clear of the HUD that floats
/// over the pane's lowest tenth, where the person's view had it.
#[test]
fn a_refused_valve_is_brought_clear_of_the_hud() {
    let tmp = Tmp::new("drive-hud");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    // A 3/2 valve, which the first actuator, double-acting, refuses.
    let valve = place_valve(&mut s, "EW-GEN-VLV-2", 120.0);
    done(&mut s, "view.zoom_in", json!({}));
    done(&mut s, "view.zoom_in", json!({}));
    let (_, foot) = body(&s, &valve);
    let c = s.canvas_of(0).expect("a page view");
    let [_, y0, _, y1] = c.view_nm();
    let down = (y1 - (y1 - y0) / 40 - foot.1) as f64 * c.points_per_nm();
    done(&mut s, "view.pan", json!({ "dx": 0.0, "dy": down }));
    let in_view = |s: &ShellModel| {
        let (lo, hi) = body(s, &valve);
        let [x0, y0, x1, y1] = s.canvas_of(0).expect("a page view").view_nm();
        let whole = lo.0 >= x0 && lo.1 >= y0 && hi.0 <= x1 && hi.1 <= y1;
        (whole, whole && hi.1 <= y1 - (y1 - y0) / 10)
    };
    assert_eq!(in_view(&s), (true, false), "the valve stands under the HUD");

    done(&mut s, "fluid.drive", json!({ "valve": valve }));
    assert!(card(&s).ghost.is_none(), "the column is refused");
    assert_eq!(in_view(&s), (true, true), "the valve clear of the HUD");
}

/// Rule 15: the page view the card moves to its column comes back as the person had it when the card closes, with
/// Cancel and with the Apply that ends it.
#[test]
fn the_view_the_card_moved_comes_back_when_it_closes() {
    let tmp = Tmp::new("drive-view-back");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    let q3 = select(&mut s, SPARE);
    // A view zoomed in on the page's top left, away from the terminal.
    for _ in 0..3 {
        done(&mut s, "view.zoom_in", json!({}));
    }
    done(&mut s, "view.pan", json!({ "dx": 2000.0, "dy": 2000.0 }));
    let view = |s: &ShellModel| s.canvas_of(0).expect("a page view").view_nm();
    let before = view(&s);
    for close in ["preview.cancel", "preview.apply"] {
        done(&mut s, "fluid.drive", json!({ "valve": q3 }));
        assert_ne!(view(&s), before, "the card shows its column");
        done(&mut s, close, json!({}));
        assert!(s.property_grid().card().is_none(), "{close} closes the card");
        assert_eq!(view(&s), before, "{close}");
    }
}

/// Rule 17: two valves selected are driven one column after another, top to bottom then left to right, the Position
/// list holding them alone; Apply places each column as its own undo step and goes on to the next with the Function
/// counted on, then closes.
#[test]
fn two_selected_valves_are_driven_one_after_another() {
    let tmp = Tmp::new("drive-several");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    done(
        &mut s,
        "select.set",
        json!({ "refs": [format!("tag:{SPARE_2}"), format!("tag:{SPARE}")] }),
    );
    done(&mut s, "fluid.drive", json!({}));
    let c = card(&s);
    assert_eq!(
        (position(&c), c.lead()),
        (Some(3), format!("of {TERMINAL} \u{b7} 1 of 2"))
    );
    let listed: Vec<u32> = c.positions.iter().map(|p| p.position).collect();
    assert_eq!(listed, [3, 4]);
    done(&mut s, "fluid.drive_set", json!({ "function": "Lift 1" }));
    done(&mut s, "preview.apply", json!({}));
    let c = card(&s);
    assert_eq!(
        (position(&c), c.lead()),
        (Some(4), format!("of {TERMINAL} \u{b7} 2 of 2"))
    );
    assert_eq!(c.cmd.function.as_deref(), Some("Lift 2"));
    done(&mut s, "preview.apply", json!({}));
    assert!(s.property_grid().card().is_none(), "the card closes");
    let q3 = select(&mut s, SPARE);
    let q4 = select(&mut s, SPARE_2);
    assert_eq!(
        refused(&mut s, "fluid.drive", json!({ "valve": q4 })),
        "refusal-drive-drives"
    );
    // One Undo takes the second column back, the first stays.
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "fluid.drive", json!({ "valve": q4 }));
    done(&mut s, "preview.cancel", json!({}));
    assert_eq!(
        refused(&mut s, "fluid.drive", json!({ "valve": q3 })),
        "refusal-drive-drives"
    );
}

/// Rule 13: before Apply the Details say what the column adds, each part's devices under its number with a sensor's
/// position, the tubes with the tube they take, and what the valve loses: the sample's spare valve its function text, a
/// valve set spare also its state; in Dutch alike. The toast's past tense ("Added …") is not among them.
#[test]
fn the_details_say_what_the_column_adds_and_what_the_spare_valve_loses() {
    let tmp = Tmp::new("drive-details");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    let q3 = select(&mut s, SPARE);
    done(&mut s, "fluid.drive", json!({ "valve": q3 }));
    done(
        &mut s,
        "fluid.drive_set",
        json!({ "speed": "flow_controls", "sensors": "both" }),
    );
    let details =
        |s: &ShellModel| -> Vec<String> { s.preview_pane().notices().iter().map(|n| n.words()).collect() };
    let en = details(&s);
    let adds = &en[0];
    assert!(
        adds.starts_with("Adds -")
            && adds.contains(" (retracted) and -")
            && adds.contains(" (extended) (")
            && adds.contains(" tubes ("),
        "{en:?}"
    );
    // Where the pieces stand (rule 20), the page's own location being another; a sensor stands where its cylinder does.
    assert!(
        en[1].ends_with(&format!(
            " stand in +FLD. The function text Spare of {SPARE} goes"
        )) && en[1].contains(" and -")
            && !en[1].contains("-201B"),
        "{en:?}"
    );
    assert!(!en.iter().any(|l| l.starts_with("Added")), "{en:?}");
    done(&mut s, "view.language", json!({ "value": "nl" }));
    let nl = details(&s);
    assert!(
        nl[0].starts_with("Voegt -") && nl[0].contains(" (ingetrokken) en -") && nl[0].ends_with(") toe"),
        "{nl:?}"
    );
    assert!(
        nl[1].ends_with(&format!(
            " staan in +FLD. De functietekst Spare van {SPARE} vervalt"
        )),
        "{nl:?}"
    );
    done(&mut s, "view.language", json!({ "value": "en" }));
    done(&mut s, "preview.cancel", json!({}));

    // A valve set spare becomes used as well.
    let terminal = select(&mut s, TERMINAL);
    let spare = json!({ "module": terminal, "position": 4, "occupancy": { "valve": { "state": "spare" } } });
    done(
        &mut s,
        "command.run",
        json!({ "cmd": "valve.set_occupancy", "params": spare }),
    );
    let q4 = select(&mut s, SPARE_2);
    done(&mut s, "fluid.drive", json!({ "valve": q4 }));
    assert!(
        details(&s)
            .iter()
            .any(|d| d.ends_with(&format!(". {SPARE_2} becomes used; its function text Spare goes"))),
        "{:?}",
        details(&s)
    );
}

/// Rule 15: New part… of the Actuator list opens Parts at its Pneumatics cards and Back leaves the card as it was; a
/// cylinder made there comes back chosen on Save by its copy: two makers' cylinders of one number are both listed, and
/// each Save chooses its own. A flow control made from the speed part's list comes back chosen there.
#[test]
fn a_part_made_from_a_list_comes_back_chosen_by_its_copy() {
    let tmp = Tmp::new("drive-new-part");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    let q3 = select(&mut s, SPARE);
    done(&mut s, "fluid.drive", json!({ "valve": q3 }));
    let before = card(&s).cmd.clone();
    done(&mut s, "fluid.drive_part_new", json!({ "list": "actuator" }));
    assert!(s.parts_place().is_some(), "Parts opens");
    done(&mut s, "parts.back", json!({}));
    assert_eq!(card(&s).cmd, before, "Back leaves the card as it was");
    let save = |s: &mut ShellModel, list: &str, start: &str, maker: &str, number: &str| {
        done(s, "fluid.drive_part_new", json!({ "list": list }));
        done(s, "parts.new", json!({ "start": start }));
        for (field, value) in [("manufacturer", maker), ("part_number", number)] {
            done(s, "parts.field", json!({ "field": field, "value": value }));
        }
        done(s, "parts.save", json!({}));
        assert!(s.parts_place().is_none(), "Parts closes on Save");
    };
    let mut chosen = Vec::new();
    for maker in ["Example", "Other"] {
        save(&mut s, "actuator", "cylinder", maker, "CY-SAME");
        let c = card(&s);
        let actuator = c.actuator().expect("the cylinder chosen");
        assert!(actuator.words.ends_with("CY-SAME"), "{}", actuator.words);
        chosen.push(actuator.part);
    }
    assert_ne!(chosen[0], chosen[1], "each Save chooses its own maker's cylinder");
    let listed = (card(&s).offers.iter())
        .filter(|o| o.words.ends_with("CY-SAME"))
        .count();
    assert_eq!(listed, 2, "both makers' cylinders are listed");

    done(&mut s, "fluid.drive_set", json!({ "speed": "flow_controls" }));
    save(&mut s, "speed_part", "flow", "Example", "FC-OWN");
    let c = card(&s);
    let part = c.cmd.speed_part.map(|p| p.as_uuid());
    let words = (c.speed_parts().into_iter())
        .find(|o| Some(o.part) == part)
        .map(|o| o.words.clone());
    assert!(
        words.is_some_and(|w| w.ends_with("FC-OWN")),
        "the flow control chosen"
    );
}

/// The layout findings of the project saved at `file` (EW-CORE: a tube through a text, a number on a symbol, …), each
/// its rule and message.
fn layout(s: &mut ShellModel, file: &std::path::Path) -> std::collections::BTreeSet<(String, String)> {
    use ew_viewmodel::ew_api::checks::{CheckMode, DRAFTING};
    done(s, "file.save", json!({}));
    let (session, _) =
        ew_viewmodel::ew_api::Session::open_read_only(file, "test").expect("the saved project");
    (session.check(&DRAFTING, CheckMode::Online).findings.into_iter())
        .filter(|f| f.rule.starts_with("EW-CORE-"))
        .map(|f| (f.rule.to_owned(), f.message()))
        .collect()
}

/// Rules 4, 7 and 11 where a column has room: a stand-alone 5/2 valve takes exhaust throttles on its exhaust ports and
/// both sensors, and an empty position of a new valve terminal takes a column, filled and driven; neither adds a layout
/// finding, compared by rule and message.
#[test]
fn a_column_with_room_adds_no_layout_finding() {
    use crate::common::{cursor, grid_point};
    let tmp = Tmp::new("drive-room");
    let file = tmp.0.join("new.ew");
    let mut s = tmp.empty_shell(Mode::Headless);
    crate::common::make_project(
        &mut s,
        &file,
        &[("2", "fluid", "Valve"), ("3", "fluid", "Terminal")],
    );
    let place = |s: &mut ShellModel, folio: &str, part: &str| {
        done(s, "page.goto", json!({ "folio": folio }));
        done(s, "tool.place_part", json!({}));
        done(s, "place.pick", json!({ "part": part }));
        let at = grid_point(s, (20, 50));
        cursor(s, at);
        done(s, "canvas.activate", json!({}));
        let _ = s.dispatch("ui.dismiss", &json!({}));
        done(s, "tool.select", json!({}));
    };
    place(&mut s, "2", "EW-GEN-VLV-1");
    let before = layout(&mut s, &file);
    done(&mut s, "fluid.drive", json!({}));
    done(
        &mut s,
        "fluid.drive_set",
        json!({ "speed": "exhaust_throttles", "sensors": "both", "function": "Lift 1" }),
    );
    assert!(card(&s).cmd.speed_part.is_some(), "a throttle chosen");
    done(&mut s, "preview.apply", json!({}));
    let added: Vec<_> = layout(&mut s, &file).difference(&before).cloned().collect();
    assert_eq!(added, [], "the stand-alone valve's column");

    place(&mut s, "3", "EW-GEN-VTM-2");
    let (terminal, cells) = (tables(&s).reps.iter())
        .find_map(|r| Some((r.device?, r.black_box.as_ref()?.cells.clone())))
        .expect("the terminal drawn as its positions");
    let cell = cells.last().expect("its last position");
    let before = layout(&mut s, &file);
    let at = json!({ "terminal": terminal.to_string(), "module": cell.module.to_string(), "position": cell.position });
    done(&mut s, "fluid.drive", at);
    done(&mut s, "preview.apply", json!({}));
    let added: Vec<_> = layout(&mut s, &file).difference(&before).cloned().collect();
    assert_eq!(added, [], "the column on the new terminal");
}

/// The card's lists read in the reader's language, the project's own beside it: in a Dutch window on the sample, whose
/// texts are English, the actuators and the valves an empty position is filled with show their Dutch descriptions.
#[test]
fn the_card_s_lists_read_in_the_window_s_language() {
    let tmp = Tmp::new("drive-dutch");
    let mut s = tmp.sample_in(Mode::Headless, true, PAGE);
    done(&mut s, "view.language", json!({ "value": "nl" }));
    let terminal = select(&mut s, TERMINAL);
    done(&mut s, "plc.rack_editor", json!({ "station": terminal }));
    done(
        &mut s,
        "plc.rack_select",
        json!({ "module": terminal, "position": 3 }),
    );
    done(&mut s, "plc.rack_positions", json!({ "op": "empty" }));
    done(&mut s, "preview.apply", json!({}));
    done(&mut s, "fluid.drive", json!({ "range": true }));
    let c = card(&s);
    let actuators: Vec<&str> = (c.offers.iter())
        .filter(|o| o.kind.actuator())
        .map(|o| o.words.as_str())
        .collect();
    assert!(
        actuators.iter().any(|w| w.starts_with("Cilinder ")),
        "{actuators:?}"
    );
    assert!(
        !actuators.iter().any(|w| w.starts_with("Cylinder ")),
        "{actuators:?}"
    );
    assert!(
        c.valves.iter().any(|(_, w)| w.contains("ventieleiland")),
        "{:?}",
        c.valves
    );
}
