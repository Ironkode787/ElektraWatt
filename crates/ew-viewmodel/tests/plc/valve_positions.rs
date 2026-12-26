// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal's positions in the window (doc 10 §3.7, doc 10 "the station's view", doc 11 §3.2): the count asked
//! while a part made in a range hangs on the pointer and typed in a new station's header, a range of positions filled
//! in one previewed step, a paste of part numbers with a line it leaves out, the header's Positions and Order code
//! fields, the Part and State cells, and a multipin terminal's view. Each terminal is one a person makes here, of the
//! starter part made in 4 to 24 positions.

use crate::common::{Tmp, click_at, done, failed, grid_point, make_project, refused};
use ew_viewmodel::area::{RackFact, StationCursor, StationKind};
use ew_viewmodel::ew_api::commands::ValveStateParam;
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::shell::{CardOrigin, Dialog, Mode, ShellModel};
use ew_viewmodel::tools::Ghost;
use serde_json::json;

/// The valve part a terminal of the starter parts takes.
const VALVE: &str = "EW-GEN-VLV-3";

/// A new project with a terminal of EW-GEN-VTM-2 made in New station… with `count` positions typed in its header; its
/// view stays open.
fn terminal(tmp: &Tmp, count: u16) -> (ShellModel, Uuid) {
    let mut s = tmp.empty_shell(Mode::Headless);
    make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-VTM-2"}));
    done(
        &mut s,
        "plc.rack_fact",
        json!({"fact": "positions", "text": count.to_string()}),
    );
    done(&mut s, "plc.rack_create", json!({}));
    let station = s
        .station_tab()
        .and_then(|t| t.station)
        .expect("the terminal is made");
    (s, station)
}

/// Doc 10, the station's view: the head chosen in New station… says what the station is; a valve terminal's head
/// makes the draft a valve terminal, not the PLC (CPU) it opened as.
#[test]
fn a_valve_terminals_head_makes_the_new_station_a_valve_terminal() {
    let tmp = Tmp::new("draft-kind");
    let mut s = tmp.empty_shell(Mode::Headless);
    make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-VTM-2"}));
    let kind = s.station_tab().and_then(|t| t.draft.as_ref()).map(|d| d.kind);
    assert_eq!(kind, Some(StationKind::ValveTerminal));
    s.shutdown();
}

/// What the positions of `terminal` hold, left to right: the part number of a valve, `plate` for a blanking plate,
/// `-` for an empty position.
fn holds(s: &ShellModel, terminal: Uuid) -> Vec<String> {
    let view = s.rack_view(terminal).expect("its rack");
    view.cells
        .iter()
        .map(|c| match (c.at.valve.is_some(), c.at.blank) {
            (true, _) => c.at.part_number.clone(),
            (false, true) => "plate".to_owned(),
            (false, false) => "-".to_owned(),
        })
        .collect()
}

/// The cursor of the view to position `n` of `terminal`, with `to` the far end of a range.
fn select(s: &mut ShellModel, terminal: Uuid, n: u32, to: bool) {
    done(
        s,
        "plc.rack_select",
        json!({"module": terminal.to_string(), "position": n, "to": to}),
    );
}

/// The first device of the project, saved and read back, of which `is` holds.
fn saved_device(
    s: &mut ShellModel,
    tmp: &Tmp,
    is: impl Fn(&ew_viewmodel::ew_api::Session, Uuid) -> bool,
) -> Option<Uuid> {
    done(s, "file.save", json!({}));
    let (session, _) =
        ew_viewmodel::ew_api::Session::open_read_only(&tmp.0.join("new.ew"), "test").expect("the project");
    let ids: Vec<Uuid> = session
        .query()
        .devices()
        .iter()
        .map(|(id, _)| id.as_uuid())
        .collect();
    ids.into_iter().find(|d| is(&session, *d))
}

/// The copy of valve part `number` as the view's catalogue lists it.
fn catalogue_part(s: &ShellModel, number: &str) -> Uuid {
    let shown = s.station_shown().expect("the view");
    shown
        .catalogue
        .iter()
        .find(|p| p.number == number)
        .map(|p| p.copy)
        .expect("the catalogue lists the valve")
}

/// Doc 11 §3.2 rule 2: New station… with a head made in a range takes the count typed in its header, which Create
/// writes; a count outside the range stays in the field with the sentence that says the range.
#[test]
fn a_new_station_takes_the_count_typed_in_its_header() {
    let tmp = Tmp::new("positions-new-station");
    let mut s = tmp.empty_shell(Mode::Headless);
    make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-VTM-2"}));
    let shown = s.station_shown().expect("the draft's view");
    let count = shown
        .rack
        .count
        .clone()
        .expect("a head made in a range has a count");
    assert_eq!((count.count, count.range), (4, Some((4, 24))));
    let words = failed(
        &mut s,
        "plc.rack_fact",
        json!({"fact": "positions", "text": "30"}),
    );
    assert_eq!(
        words,
        "EW-GEN-VTM-2 can have 4 to 24 positions. Type a whole number in that range."
    );
    // Typed by a person it stays in the field with that sentence.
    let field = Field::RackFact {
        fact: "positions".to_owned(),
    };
    s.type_text(field.clone(), "30", "Positions");
    s.give_typed();
    let held = s.typed_in(&field).expect("the refused count stays in the field");
    assert_eq!((held.text.as_str(), held.refused.as_ref()), ("30", Some(&words)));
    done(&mut s, "plc.rack_fact", json!({"fact": "positions", "text": "6"}));
    done(&mut s, "plc.rack_create", json!({}));
    let terminal = s.station_tab().and_then(|t| t.station).expect("made");
    assert_eq!(holds(&s, terminal), vec!["-"; 6]);
    assert!(
        s.tab_title(s.area().unwrap().groups[0].active_tab())
            .ends_with("· positions"),
        "a valve terminal's tab names its positions"
    );
}

/// The short labels of the view's bar.
fn bar(s: &ShellModel) -> Vec<String> {
    ew_viewmodel::actions::station_tools(s)
        .into_iter()
        .map(|(short, _)| short)
        .collect()
}

/// Doc 10 "A range of positions" and §3.7: Shift and a position extend the cursor to a range, the view's bar then
/// holds the range's commands, its right click greys the module's, Fill puts one valve part on each of its positions in one previewed step, Apply's toast
/// says what went where, and one Undo takes it back.
#[test]
fn a_range_is_filled_in_one_previewed_step() {
    let tmp = Tmp::new("positions-fill");
    let (mut s, terminal) = terminal(&tmp, 6);
    select(&mut s, terminal, 1, false);
    // Doc 11 rule 14: Drive a cylinder… is among the range's commands.
    let range = ["Fill", "Blanking plate", "Empty", "State", "Drive a cylinder…"].map(str::to_owned);
    assert!(
        !bar(&s).iter().any(|l| range.contains(l)),
        "one position has no range's commands: {:?}",
        bar(&s)
    );
    select(&mut s, terminal, 3, true);
    assert_eq!(bar(&s), range, "the bar holds the range's commands alone");
    let tab = s.station_tab().expect("the view");
    assert_eq!(
        (tab.cursor, tab.to),
        (
            Some(StationCursor::Position {
                module: terminal,
                position: 1
            }),
            Some(StationCursor::Position {
                module: terminal,
                position: 3
            })
        )
    );
    let valve = catalogue_part(&s, VALVE);
    // A refusal stands under the rack until a command of the range is shown.
    let said = |s: &ShellModel| s.station_tab().is_some_and(|t| t.error.is_some());
    failed(&mut s, "plc.rack_positions", json!({"op": "fill_down"}));
    assert!(said(&s), "nothing to fill down");
    done(
        &mut s,
        "plc.rack_positions",
        json!({"op": "fill", "part": valve.to_string()}),
    );
    assert!(!said(&s), "the refusal went with the preview");
    assert_eq!(holds(&s, terminal), vec!["-"; 6], "a preview changes nothing");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(
        holds(&s, terminal),
        [VALVE, VALVE, VALVE, "-", "-", "-"].map(str::to_owned)
    );
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(toast.starts_with("Filled positions 1 to 3 of "), "{toast}");
    // The right click greys the module's commands on a range.
    let greyed = ew_viewmodel::actions::station_menu(&s)
        .into_iter()
        .filter_map(|e| match e {
            ew_viewmodel::actions::MenuEntry::Item(i) if i.id.starts_with("plc.module_") => i.reason,
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(
        greyed.iter().all(|r| r == "Choose one position") && !greyed.is_empty(),
        "{greyed:?}"
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(holds(&s, terminal), vec!["-"; 6], "one undo step");
}

/// Doc 10 §3.7 paste rules 1 to 5: a paste onto the head is refused in words; the clipboard's lines go one a position
/// from the cursor's, a blanking plate's word in Dutch makes a plate, a number nothing has is left out with its reason
/// on the card (its line's position stays as it was), and a line past the last position is left out with the count it
/// would need.
#[test]
fn a_paste_leaves_out_the_lines_it_cannot_place() {
    let tmp = Tmp::new("positions-paste");
    let (mut s, terminal) = terminal(&tmp, 4);
    done(&mut s, "plc.rack_select", json!({"head": true}));
    assert_eq!(
        failed(&mut s, "edit.paste_clip", json!({"text": VALVE})),
        "Paste part numbers onto a valve position. Put the cursor on the first position to fill."
    );
    select(&mut s, terminal, 2, false);
    done(
        &mut s,
        "edit.paste_clip",
        json!({"text": format!("{VALVE}\nNO-SUCH-1\nBlindplaat\n{VALVE}\n")}),
    );
    let (left, lead) = {
        let grid = s.property_grid();
        let card = grid.card().expect("the paste's card");
        let CardOrigin::Bulk { rows, lead, .. } = &card.origin else {
            panic!("a bulk card");
        };
        (rows.iter().map(|r| r.text()).collect::<Vec<_>>(), lead.is_some())
    };
    assert_eq!(
        left,
        [
            "NO-SUCH-1 is not a part in the project or its libraries.",
            "Line 4 would go to position 5, but -?U1 has only 4. Increase the number of positions in the header first."
        ]
        .map(str::to_owned)
        .iter()
        .map(|w| w.replace("-?U1", &s.rack_view(terminal).unwrap().tag))
        .collect::<Vec<_>>()
    );
    assert!(lead, "the card says how many lines are left out");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(holds(&s, terminal), ["-", VALVE, "-", "plate"].map(str::to_owned));
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(toast.ends_with("2 lines were left out."), "{toast}");
}

/// Doc 10 §3.7: the paste's card counts the positions that change, not its lines: a line naming what its position
/// holds already changes nothing.
#[test]
fn a_paste_counts_the_positions_that_change() {
    let tmp = Tmp::new("positions-paste-count");
    let (mut s, terminal) = terminal(&tmp, 4);
    select(&mut s, terminal, 1, false);
    let valve = catalogue_part(&s, VALVE);
    done(
        &mut s,
        "plc.rack_positions",
        json!({"op": "fill", "part": valve.to_string()}),
    );
    done(&mut s, "preview.apply", json!({}));
    done(
        &mut s,
        "edit.paste_clip",
        json!({"text": format!("{VALVE}\n{VALVE}\nNO-SUCH-1\n")}),
    );
    let lead = {
        let grid = s.property_grid();
        let card = grid.card().expect("the paste's card");
        let CardOrigin::Bulk { lead, .. } = &card.origin else {
            panic!("a bulk card");
        };
        lead.as_ref().map(ew_viewmodel::shell::text_words)
    };
    assert_eq!(lead.as_deref(), Some("1 position changes, 1 line is skipped"));
}

/// The plate of a terminal's position 2 carries part `part`, as a plate of the project does.
fn plate_with_part(s: &mut ShellModel, terminal: Uuid, part: Uuid) {
    let occupancy = json!({"module": terminal.to_string(), "position": 2,
        "occupancy": {"blank": {"part": part.to_string()}}});
    done(
        s,
        "command.run",
        json!({"cmd": "valve.set_occupancy", "params": occupancy}),
    );
}

/// Doc 10 §3.7, Fill down: the first row's blanking plate goes down with its part; the bar's Blanking plate keeps the
/// part of a plate it finds.
#[test]
fn a_plate_keeps_its_part_down_the_range() {
    let tmp = Tmp::new("positions-plate-part");
    let (mut s, terminal) = terminal(&tmp, 4);
    select(&mut s, terminal, 1, false);
    let valve = catalogue_part(&s, VALVE);
    done(
        &mut s,
        "plc.rack_positions",
        json!({"op": "fill", "part": valve.to_string()}),
    );
    done(&mut s, "preview.apply", json!({}));
    plate_with_part(&mut s, terminal, valve);
    select(&mut s, terminal, 2, false);
    select(&mut s, terminal, 4, true);
    done(&mut s, "plc.rack_positions", json!({"op": "fill_down"}));
    done(&mut s, "preview.apply", json!({}));
    select(&mut s, terminal, 1, false);
    select(&mut s, terminal, 4, true);
    done(&mut s, "plc.rack_positions", json!({"op": "blank"}));
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(holds(&s, terminal), vec!["plate"; 4]);
    done(&mut s, "file.save", json!({}));
    let (session, _) =
        ew_viewmodel::ew_api::Session::open_read_only(&tmp.0.join("new.ew"), "test").expect("the project");
    let view = session.rack_view(terminal).expect("its rack");
    let parts: Vec<Option<Uuid>> = view
        .cells
        .iter()
        .map(|c| c.at.holder.and_then(|h| session.device_part(h)))
        .collect();
    assert_eq!(parts, [None, Some(valve), Some(valve), Some(valve)]);
}

/// Choose part… on a blanking plate, which has no function: the list holds what can be a plate, and the line under a
/// part says so. It said the plate "has no function to fit yet: any part can stand there."
#[test]
fn a_blanking_plates_part_says_it_can_be_one() {
    let tmp = Tmp::new("positions-plate-choose");
    let (mut s, terminal) = terminal(&tmp, 4);
    select(&mut s, terminal, 1, false);
    done(&mut s, "plc.rack_positions", json!({"op": "blank"}));
    done(&mut s, "preview.apply", json!({}));
    let plate = s.rack_view(terminal).expect("its rack").cells[0]
        .at
        .holder
        .expect("the plate's device");
    done(&mut s, "select.set", json!({ "ids": [plate] }));
    done(&mut s, "part.choose", json!({}));
    let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
        panic!("the part dialog: {:?}", s.dialog());
    };
    let tag = c.tag.clone().expect("the plate's tag");
    let at = (c.offers.iter())
        .position(|o| o.stands)
        .unwrap_or_else(|| panic!("a part that can be a plate"));
    done(&mut s, "part.search", json!({"row": at + 1}));
    assert_eq!(
        s.part_replace_words(at).expect("its words").stands,
        (
            true,
            format!("It can stand there. {tag} is a blanking plate, and this part can be one.")
        )
    );
    s.shutdown();
}

/// Doc 10 "the station's view", the header: Positions typed in place is `valve_terminal.set_count`, previewed; Order
/// code 1 and 2 are typed in place, and an emptied code goes.
#[test]
fn the_header_types_the_count_and_the_order_codes() {
    let tmp = Tmp::new("positions-header");
    let (mut s, terminal) = terminal(&tmp, 6);
    done(&mut s, "plc.rack_fact", json!({"fact": "positions"}));
    assert_eq!(
        s.station_tab().and_then(|t| t.fact.clone()),
        Some((RackFact::Positions, "6".to_owned())),
        "the field opens on the count"
    );
    done(&mut s, "plc.rack_fact", json!({"fact": "positions", "text": "8"}));
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(holds(&s, terminal).len(), 8);
    // A lowering refused stands under the rack as a sentence of its own.
    select(&mut s, terminal, 8, false);
    done(&mut s, "plc.rack_positions", json!({"op": "blank"}));
    done(&mut s, "preview.apply", json!({}));
    let words = failed(&mut s, "plc.rack_fact", json!({"fact": "positions", "text": "6"}));
    assert!(words.starts_with("Positions above 6 are not empty"), "{words}");
    let shown = s
        .station_tab()
        .and_then(|t| t.error.as_ref().and_then(|(_, e)| e.words()));
    assert_eq!(shown, Some(words));
    for (fact, code) in [("order_code_1", "OC-TEST-1"), ("order_code_2", "X-2")] {
        done(&mut s, "plc.rack_fact", json!({"fact": fact, "text": code}));
    }
    let codes = |s: &ShellModel| -> Vec<String> {
        let view = s.rack_view(terminal).unwrap();
        view.order_codes.iter().map(|(_, c)| c.clone()).collect()
    };
    assert_eq!(codes(&s), ["OC-TEST-1", "X-2"]);
    done(
        &mut s,
        "plc.rack_fact",
        json!({"fact": "order_code_1", "text": ""}),
    );
    assert_eq!(codes(&s), ["X-2"]);
}

/// Doc 10 "the station's view", the positions table: the Part cell under the cursor opens on F2's action, refuses a
/// number it does not know in the paste's words and keeps it, takes a valve's number and goes down on Enter; the
/// State cell sets the valve's state at once.
#[test]
fn the_part_and_state_cells_are_typed_in_place() {
    let tmp = Tmp::new("positions-cells");
    let (mut s, terminal) = terminal(&tmp, 4);
    select(&mut s, terminal, 1, false);
    done(&mut s, "plc.rack_cell", json!({}));
    assert_eq!(
        s.station_tab().and_then(|t| t.part_cell.clone()),
        Some(String::new())
    );
    let words = failed(&mut s, "plc.rack_cell", json!({"text": "NOPE-7"}));
    assert_eq!(words, "NOPE-7 is not a part in the project or its libraries.");
    let field = Field::RackPart {
        module: terminal,
        position: 1,
    };
    s.type_text(field.clone(), "NOPE-7", "Part");
    s.give_typed();
    assert_eq!(s.refused_in(&field), Some(words.as_str()));
    done(&mut s, "plc.rack_cell", json!({"text": VALVE, "down": true}));
    assert_eq!(holds(&s, terminal), [VALVE, "-", "-", "-"].map(str::to_owned));
    assert_eq!(
        s.station_tab().and_then(|t| t.cursor),
        Some(StationCursor::Position {
            module: terminal,
            position: 2
        }),
        "Enter goes down"
    );
    select(&mut s, terminal, 1, false);
    done(
        &mut s,
        "plc.rack_cell",
        json!({"column": "state", "state": "spare"}),
    );
    let view = s.rack_view(terminal).unwrap();
    assert_eq!(view.cells[0].at.state, Some(ValveStateParam::Spare));
}

/// Doc 10 "the station's view", the positions table: the Part cell reads back what it prints. A variant's number gives
/// that variant, the number shown entered unchanged writes nothing, the part's own number takes the variant off, and
/// Fill down takes the first row's variant with its part.
#[test]
fn the_part_cell_reads_back_a_variants_number() {
    let tmp = Tmp::new("positions-variant");
    let (mut s, terminal) = terminal(&tmp, 4);
    done(&mut s, "parts.open", json!({"part": VALVE}));
    done(&mut s, "parts.own", json!({}));
    done(&mut s, "parts.row", json!({"table": "variants"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "MY-VLV"),
        ("variants[0].key", "bu"),
        ("variants[0].name", "Blue"),
        ("variants[0].part_number", "MY-VLV-BU"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    let enter = |s: &mut ShellModel, text: &str| {
        select(s, terminal, 1, false);
        done(s, "plc.rack_cell", json!({"text": text, "down": true}));
    };
    enter(&mut s, "MY-VLV-BU");
    assert_eq!(
        holds(&s, terminal),
        ["MY-VLV-BU", "-", "-", "-"].map(str::to_owned)
    );

    select(&mut s, terminal, 1, false);
    done(&mut s, "plc.rack_cell", json!({}));
    let shown = s.station_tab().and_then(|t| t.part_cell.clone());
    assert_eq!(shown.as_deref(), Some("MY-VLV-BU"));
    done(&mut s, "history.show", json!({"on": true}));
    let steps = |s: &ShellModel| s.history_pane().view().expect("the history").cursor;
    let before = steps(&s);
    // A number typed right after a refused one takes the refusal's words away, whichever way it is written.
    let refused_then = |s: &mut ShellModel, text: &str| {
        select(s, terminal, 1, false);
        failed(s, "plc.rack_cell", json!({"text": "MY-VLV-XX"}));
        assert!(s.station_tab().is_some_and(|t| t.error.is_some()));
        done(s, "plc.rack_cell", json!({"text": text}));
        assert!(s.station_tab().is_some_and(|t| t.error.is_none()), "{text}");
    };
    refused_then(&mut s, "my-vlv-bu");
    assert_eq!(steps(&s), before, "unchanged, nothing is written");

    refused_then(&mut s, "MY-VLV");
    assert_eq!(holds(&s, terminal)[0], "MY-VLV", "the variant is off");
    enter(&mut s, "MY-VLV-BU");
    select(&mut s, terminal, 1, false);
    select(&mut s, terminal, 4, true);
    done(&mut s, "plc.rack_positions", json!({"op": "fill_down"}));
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(holds(&s, terminal), vec!["MY-VLV-BU"; 4]);
}

/// Doc 11 §3.2 rule 2: a part made in a range asks its count on the tool options card while it hangs on the pointer;
/// a count outside the range stays there with its sentence, a new one grows the box drawn as positions, which the HUD
/// counts, and the click places the terminal with it.
#[test]
fn placing_a_terminal_asks_its_count() {
    let tmp = Tmp::new("positions-placing");
    let mut s = tmp.empty_shell(Mode::Headless);
    make_project(&mut s, &tmp.0.join("new.ew"), &[("102", "fluid", "Fluid")]);
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-VTM-2", "template": 0}),
    );
    let card = s.positions_card().expect("the card asks the count");
    assert_eq!((card.count, card.range), (4, (4, 24)));
    let words = failed(&mut s, "fluid.positions", json!({"text": "30"}));
    assert_eq!(
        words,
        "EW-GEN-VTM-2 can have 4 to 24 positions. Type a whole number in that range."
    );
    let held = s.typed_in(&Field::Positions).expect("it stays in the field");
    assert_eq!((held.text.as_str(), held.refused.as_ref()), ("30", Some(&words)));
    done(&mut s, "fluid.positions", json!({"text": "8"}));
    assert_eq!(s.typed_in(&Field::Positions), None);
    assert_eq!(s.positions_card().map(|c| c.count), Some(8));
    assert!(
        matches!(s.tool_ghost(), Some(Ghost::Box { plan: Some(p), .. }) if p == "8 positions"),
        "{:?}",
        s.tool_ghost()
    );
    let at = grid_point(&s, (10, 10));
    click_at(&mut s, at);
    let terminal = saved_device(&mut s, &tmp, |session, d| {
        session
            .query()
            .devices()
            .get(ew_viewmodel::ew_api::output::Id::from_uuid(d))
            .is_some_and(|d| d.aspects.valve_terminal.is_some())
    })
    .expect("the terminal stores its count");
    assert_eq!(holds(&s, terminal).len(), 8);
    // The field went with the tool: the refusal says where a placed terminal's count is changed.
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "select.set", json!({"ids": [terminal.to_string()]}));
    let words = failed(&mut s, "fluid.positions", json!({"text": "12"}));
    assert!(
        words.ends_with(
            " is already placed. Change the positions at the top of its station view (Positions… on its menu)."
        ),
        "{words}"
    );
    done(&mut s, "select.set", json!({"ids": []}));
    let reason = refused(&mut s, "fluid.positions", json!({"text": "12"}));
    assert_eq!(reason, "reason-no-positions-field");
}

/// Doc 11 §3.2 rule 2 and doc 16a P3: a count the Positions field refuses is said once, under the field: neither the
/// banner nor the status bar repeats it, when it is typed nor when the click it refuses follows.
#[test]
fn a_refused_count_is_said_under_its_field_alone() {
    let tmp = Tmp::new("positions-said-once");
    let mut s = tmp.empty_shell(Mode::Headless);
    make_project(&mut s, &tmp.0.join("new.ew"), &[("102", "fluid", "Fluid")]);
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-VTM-2", "template": 0}),
    );
    let typed = s.run_said(
        Some("fluid.positions"),
        |s| s.dispatch("fluid.positions", &json!({"text": "30"})),
        |_| false,
    );
    assert!(matches!(typed, ew_viewmodel::shell::Outcome::Failed { .. }));
    let sentence = s.refused_in(&Field::Positions).map(str::to_owned);
    assert!(sentence.is_some(), "the field says it");
    assert_eq!(s.banner(), None, "no banner repeats it");
    let at = grid_point(&s, (10, 10));
    crate::common::cursor(&mut s, at);
    let clicked = s.run_said(
        Some("canvas.activate"),
        |s| s.dispatch("canvas.activate", &json!({})),
        |_| false,
    );
    assert!(
        matches!(clicked, ew_viewmodel::shell::Outcome::Refused { .. }),
        "{clicked:?}"
    );
    assert_eq!(s.banner(), None);
    assert_eq!(s.tool_notice(), None, "the status bar does not repeat it");
    assert_eq!(s.refused_in(&Field::Positions).map(str::to_owned), sentence);
}

/// Doc 10 "the station's view": a multipin terminal, which is no station, opens the same view under Positions…: it
/// says it is wired by its plug, its catalogue lists the valves for a terminal alone, and its To do names the
/// electrical page its plug is on none of.
#[test]
fn a_multipin_terminal_opens_its_positions() {
    let tmp = Tmp::new("positions-multipin");
    let mut s = tmp.empty_shell(Mode::Headless);
    make_project(&mut s, &tmp.0.join("new.ew"), &[("102", "fluid", "Fluid")]);
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-VTP-1", "template": 0}),
    );
    let at = grid_point(&s, (10, 10));
    click_at(&mut s, at);
    let terminal = saved_device(&mut s, &tmp, |session, d| session.terminal_plug(d).is_some())
        .expect("the multipin terminal");
    done(
        &mut s,
        "plc.rack_editor",
        json!({"station": terminal.to_string()}),
    );
    let shown = s.station_shown().expect("the valve terminal view");
    assert!(shown.rack.multipin && shown.plug.is_some());
    assert!(
        shown
            .catalogue
            .iter()
            .all(|p| p.group == ew_viewmodel::ew_api::output::PlcGroup::Valve),
        "its catalogue lists valves alone"
    );
    let todo: Vec<String> = shown.todo.iter().map(|t| t.text.clone()).collect();
    assert!(
        todo.iter()
            .any(|t| t.starts_with("The plug of ") && t.ends_with("is not on an electrical page yet.")),
        "{todo:?}"
    );
    assert!(
        s.tab_title(s.area().unwrap().groups[0].active_tab())
            .ends_with("· positions")
    );
}
