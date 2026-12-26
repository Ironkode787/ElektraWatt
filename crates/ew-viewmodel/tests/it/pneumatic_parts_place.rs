// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pneumatic parts in the window (doc 07 §5.14 rules 2, 10 and 12): New pneumatic part… asks What is it? at its
//! Pneumatics cards, What it is lists a card's pieces first, and the toast of a new part's Save offers Use it now where
//! a page places the part by itself. Made-up makers and numbers.

use crate::common::{Tmp, assert_failed, cursor, done, grid_point, tables};
use crate::parts_placed_as_made::{field, project};
use ew_viewmodel::ew_api::part_fields::PneuKind;
use ew_viewmodel::ew_api::part_pieces::piece_is_for;
use ew_viewmodel::ew_api::parts::StartGroup;
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::parts_place_state::Asking;
use serde_json::json;

/// What the place asks and at which group.
fn asked(s: &ShellModel) -> Option<(Option<Asking>, Option<StartGroup>)> {
    s.parts_place().map(|p| (p.asking, p.asked_at.0))
}

/// Rule 10: Fluid ▸ New pneumatic part… and `parts.new {group: "pneumatics"}` ask What is it? at its Pneumatics cards;
/// a group the question has not is refused.
#[test]
fn new_pneumatic_part_asks_what_is_it_at_its_pneumatics() {
    let tmp = Tmp::new("pneumatic-question");
    let mut s = project(&tmp);
    done(&mut s, "fluid.part_new", json!({}));
    assert_eq!(asked(&s), Some((Some(Asking::WhatIsIt), Some(StartGroup::Fluid))));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "parts.new", json!({"group": "pneumatics"}));
    assert_eq!(asked(&s), Some((Some(Asking::WhatIsIt), Some(StartGroup::Fluid))));
    assert_failed(&mut s, "parts.new", json!({"group": "nothing"}));
}

/// Rule 2: What it is lists the pieces of the card's categories first: on a cylinder's sheet a cylinder's function
/// comes before any electrical piece.
#[test]
fn what_it_is_lists_the_card_s_pieces_first() {
    let tmp = Tmp::new("pneumatic-pieces");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "cylinder"}));
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("a sheet open");
    let choices = open.piece_choices(0);
    let first = choices.first().expect("pieces to choose");
    assert!(
        piece_is_for(&first.key, PneuKind::Cylinder),
        "{:?}",
        choices.iter().take(3).map(|c| &c.key).collect::<Vec<_>>()
    );
}

/// A fitting's sheet asks no accessory kind, which is a terminal strip's accessory's; an accessory's does.
#[test]
fn a_fitting_is_not_asked_which_strip_accessory_it_is() {
    let tmp = Tmp::new("pneumatic-fitting-kind");
    let mut s = project(&tmp);
    for (start, asked) in [("fitting", false), ("accessory", true)] {
        done(&mut s, "parts.new", json!({"start": start}));
        let shows = (s.parts_place().and_then(|p| p.sheet.as_ref())).map(|o| o.sheet.shows("accessory_kind"));
        assert_eq!(shows, Some(asked), "{start}");
        done(&mut s, "parts.back", json!({}));
    }
}

/// A tube's sheet takes what its data sheet says: the colour by its name, in either language, and the order increment in
/// metres, a length with another unit as that length; what is stored is the code and the length, and the saved sheet
/// shows them so.
#[test]
fn a_tube_takes_its_colour_by_name_and_its_order_increment_in_metres() {
    let tmp = Tmp::new("pneumatic-tube-data");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "tube"}));
    field(&mut s, "manufacturer", "Example");
    field(&mut s, "part_number", "TU-6-BL");
    field(&mut s, "sections.fluid.tube.od", "6");
    let increment = "sections.fluid.tube.order_increment";
    for (colour, length, code, metres) in [
        ("Blue", "50", "BU", 50),
        ("zwart", "2500 mm", "BK", 0),
        ("Paars", "50", "VT", 50),
        ("violet", "50", "VT", 50),
        ("BU", "50 m", "BU", 50),
    ] {
        field(&mut s, "sections.fluid.tube.colour", colour);
        field(&mut s, increment, length);
        let open = (s.parts_place().and_then(|p| p.sheet.as_ref())).expect("the sheet");
        for f in ["sections.fluid.tube.colour", increment] {
            assert_eq!(
                open.sheet.message(f).map(|m| m.text.english()),
                None,
                "{colour}, {length}"
            );
        }
        let tube = (open.sheet.read().sections.fluid.as_ref())
            .and_then(|f| f.tube.as_ref())
            .expect("a tube");
        assert_eq!(json!(tube.colour), json!([code]));
        let want = if metres == 0 {
            2_500_000_000
        } else {
            metres * 1_000_000_000
        };
        assert_eq!(tube.order_increment.map(|n| n.0), Some(want), "{length}");
    }
    done(&mut s, "parts.save", json!({}));
    let shown = (s.parts_place().and_then(|p| p.sheet.as_ref())).expect("the saved part");
    assert_eq!(
        (
            shown.sheet.text(increment),
            shown.sheet.text("sections.fluid.tube.colour")
        ),
        ("50", "BU")
    );
    field(&mut s, increment, "0");
    let open = (s.parts_place().and_then(|p| p.sheet.as_ref())).expect("the sheet");
    assert_eq!(
        open.sheet.message(increment).map(|m| m.text.english()).as_deref(),
        Some(
            "The order increment must be a length greater than 0 m, such as 1 for tube sold by the metre or 50 for a coil."
        )
    );
}

/// Rule 12: the toast of a new cylinder's Save offers Use it now, which closes Parts and puts the cylinder on the
/// pointer, on a fluid page: a click places it, its device of that part.
#[test]
fn use_it_now_puts_a_new_cylinder_on_the_pointer() {
    let tmp = Tmp::new("pneumatic-use-now");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "cylinder"}));
    field(&mut s, "manufacturer", "Example");
    field(&mut s, "part_number", "CY-32-100-X");
    done(&mut s, "parts.save", json!({}));
    let toast = s.toast().cloned().expect("the Save's toast");
    assert!(toast.actions().contains(&"use_now"), "{:?}", toast.actions());
    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "use_now"}),
    );
    assert!(s.parts_place().is_none(), "Parts closed");
    assert_eq!(s.tool().name(), "place");
    assert_eq!(
        ew_viewmodel::ew_api::output::page_kind_name(&s.page_rows()[s.page_index()].kind),
        "fluid"
    );
    // A click places what the pointer holds: the new cylinder.
    let before = tables(&s).reps.clone();
    let p = grid_point(&s, (20, 20));
    cursor(&mut s, p);
    done(&mut s, "canvas.activate", json!({"alt": true}));
    let placed = (tables(&s).reps.iter())
        .find(|r| before.iter().all(|b| b.id != r.id))
        .map(|r| r.id.to_string())
        .expect("the cylinder placed");
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "select.set", json!({"ids": [placed]}));
    let sheet = s.property_grid().sheet().expect("its Properties");
    let parts = match &find_row(sheet, "device/parts").expect("the Parts row").1.value {
        RowValue::One { text, .. } => text.clone(),
        other => format!("{other:?}"),
    };
    assert!(parts.starts_with("CY-32-100-X"), "{parts}");
}

/// Rule 12: Use it now places the part just saved, never another maker's part of the same number: a gripper and a
/// cylinder of two makers under one number, each kind and each maker saved second once, and the one saved is what is
/// placed.
#[test]
fn use_it_now_places_the_part_saved_not_another_of_its_number() {
    let tmp = Tmp::new("pneumatic-use-now-maker");
    let mut s = project(&tmp);
    let orders = [
        ("XX-32-100", ("gripper", "Other"), ("cylinder", "Example")),
        ("YY-40-200", ("cylinder", "Example"), ("gripper", "Other")),
    ];
    for (x, (number, (first, first_maker), (second, second_maker))) in (20..).step_by(40).zip(orders) {
        let save = |s: &mut ShellModel, start: &str, maker: &str| {
            done(s, "parts.new", json!({"start": start}));
            field(s, "manufacturer", maker);
            field(s, "part_number", number);
            done(s, "parts.save", json!({}));
            s.toast().cloned().expect("the Save's toast")
        };
        let _ = save(&mut s, first, first_maker);
        done(&mut s, "parts.back", json!({}));
        let toast = save(&mut s, second, second_maker);
        done(
            &mut s,
            "notifications.run",
            json!({"entry": toast.serial, "action": "use_now"}),
        );
        let before = tables(&s).reps.clone();
        let p = grid_point(&s, (x, 20));
        cursor(&mut s, p);
        done(&mut s, "canvas.activate", json!({"alt": true}));
        let placed = (tables(&s).reps.iter())
            .find(|r| before.iter().all(|b| b.id != r.id))
            .map(|r| r.symbol_key.clone())
            .expect("a part placed");
        assert!(placed.contains(second), "{number}: {placed}");
        done(&mut s, "ui.dismiss", json!({}));
        done(&mut s, "tool.select", json!({}));
    }
}

/// The sheet a Save shows again is the part saved, never another maker's part of the same number: cylinders of five
/// makers under one number, and after each Save the sheet is that maker's. Before, a Save showed whichever part of the
/// number came first by its copy's ID, a random ID: the five Saves each showed their own in one order of 120.
#[test]
fn the_sheet_after_save_is_the_part_saved_not_another_of_its_number() {
    let tmp = Tmp::new("pneumatic-saved-sheet");
    let mut s = project(&tmp);
    let makers = ["Other", "Example", "Third", "Fourth", "Fifth"];
    for (n, maker) in makers.into_iter().enumerate() {
        if n > 0 {
            done(&mut s, "parts.back", json!({}));
        }
        done(&mut s, "parts.new", json!({"start": "cylinder"}));
        field(&mut s, "manufacturer", maker);
        field(&mut s, "part_number", "ZZ-50-80");
        done(&mut s, "parts.save", json!({}));
        let shown =
            (s.parts_place().and_then(|p| p.sheet.as_ref())).map(|o| o.sheet.text("manufacturer").to_owned());
        assert_eq!(shown.as_deref(), Some(maker), "the sheet after the Save");
    }
}

/// Rule 12: a valve for a terminal is placed at a terminal's position, so its Save's toast offers nothing.
#[test]
fn a_valve_for_a_terminal_is_not_offered_use_it_now() {
    let tmp = Tmp::new("pneumatic-no-use-now");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "terminal_valve"}));
    field(&mut s, "manufacturer", "Example");
    field(&mut s, "part_number", "VX-1");
    done(&mut s, "parts.save", json!({}));
    let toast = s.toast().cloned().expect("the Save's toast");
    assert!(!toast.actions().contains(&"use_now"), "{:?}", toast.actions());
}

/// Rule 12 and doc 11 §2.4 rule 2: the Tube tool is armed with a tube by its ID, never by its number alone. Two makers'
/// tubes of one number, 4 and 10 mm: Use it now on the second's Save arms the tool with the 10 mm tube, and each entry
/// of the tool's list picked arms it with that entry's tube. Before, both went by the number and took the first.
#[test]
fn the_tube_tool_takes_the_tube_named_not_another_of_its_number() {
    let tmp = Tmp::new("pneumatic-tube-maker");
    let mut s = project(&tmp);
    let save = |s: &mut ShellModel, maker: &str, od: &str| {
        done(s, "parts.new", json!({"start": "tube"}));
        field(s, "manufacturer", maker);
        field(s, "part_number", "TU-SAME");
        field(s, "sections.fluid.tube.od", od);
        done(s, "parts.save", json!({}));
        s.toast().cloned().expect("the Save's toast")
    };
    let _ = save(&mut s, "Example", "4");
    done(&mut s, "parts.back", json!({}));
    let toast = save(&mut s, "Other", "10");
    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "use_now"}),
    );
    let card = s.tube_card().expect("the Tube tool runs");
    assert_eq!(card.tube, "10 mm \u{b7} TU-SAME", "the tube saved");
    let same: Vec<_> = (card.held.iter())
        .filter(|e| e.number == "TU-SAME")
        .cloned()
        .collect();
    assert_eq!(same.len(), 2, "both makers' tubes listed: {:?}", card.held);
    for e in same {
        done(&mut s, "tool.fluid_line", json!({"tube": e.part}));
        let card = s.tube_card().expect("the Tube tool runs");
        assert_eq!((&card.tube, &card.chosen), (&e.words, &e.part));
    }
}

/// Doc 11 §7: Fluid settings' Default tube lists a tube by its ID, never by its number alone. Two makers' tubes of one
/// number, 4 and 10 mm, are two choices of the form's list, and each chosen is the default tube its Apply's toast names.
/// Before, both choices were the number and either made the first the default.
#[test]
fn fluid_settings_take_the_tube_chosen_not_another_of_its_number() {
    let tmp = Tmp::new("pneumatic-default-tube-maker");
    let mut s = crate::parts_placed_as_made::project_in(&tmp, ew_viewmodel::shell::Mode::Gui);
    for (maker, od) in [("Example", "4"), ("Other", "10")] {
        done(&mut s, "parts.new", json!({"start": "tube"}));
        field(&mut s, "manufacturer", maker);
        field(&mut s, "part_number", "TU-SAME");
        field(&mut s, "sections.fluid.tube.od", od);
        done(&mut s, "parts.save", json!({}));
        done(&mut s, "parts.back", json!({}));
    }
    done(&mut s, "fluid.settings", json!({}));
    let list = (crate::common::form(&s).fields.into_iter())
        .find(|f| f.name == "tube")
        .map(|f| f.options)
        .expect("the Default tube's list");
    let same: Vec<(String, String)> = (list.iter())
        .filter(|(_, words)| words.ends_with("TU-SAME"))
        .cloned()
        .collect();
    assert_eq!(same.len(), 2, "both makers' tubes listed: {list:?}");
    assert_ne!(same[0].0, same[1].0, "two choices");
    done(&mut s, "ui.dismiss", json!({}));
    for (choice, words) in same {
        done(&mut s, "fluid.settings", json!({"tube": choice}));
        let size = words.split(" \u{b7} ").next().unwrap_or_default();
        let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
        assert!(toast.contains(&format!(" {size}.")), "{words}: {toast}");
    }
}
