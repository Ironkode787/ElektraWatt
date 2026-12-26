// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part's pins (doc 07 §5.4): named once, one cell per pin of a piece, on the schematic; Connection points lists the
//! same pins after it, a row per piece, level, pin of a box or kind of a card's pins. Each part here is the person's
//! own, made on its sheet.

use crate::common;

use ew_api::part_pieces::ConnOf;
use ew_api::{AnyCommand, PartDraftError, PartSheet, Session, SessionOptions};
use ew_ids::Uuid;

fn run(s: &mut Session, cmd: &AnyCommand) {
    match s.execute(cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => {
            let p = s.preview(cmd).expect("a preview");
            s.commit(p).expect("committed");
        }
        other => {
            other.expect("committed");
        }
    }
}

/// A new project whose person has a user folder under `root`.
fn project(root: &std::path::Path) -> Session {
    Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        SessionOptions {
            libraries: Some(common::tiers(root)),
            ..SessionOptions::default()
        },
    )
    .expect("a new project")
}

/// A new part of start `start`, maker Example, number `number`.
fn sheet(s: &Session, start: &str, number: &str) -> PartSheet {
    let start = ew_api::parts::start_named(start).expect(start);
    let mut d = s.start_sheet(start).expect("a sheet");
    for (f, v) in [("manufacturer", "Example"), ("part_number", number)] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    d
}

/// Sets `field` to `text`, which must read.
fn set(s: &Session, d: &mut PartSheet, field: &str, text: &str) {
    s.set_draft_field(d, field, text)
        .unwrap_or_else(|e| panic!("{field} = {text}: {e:?}"));
}

/// The contactor of the journey: a coil and a normally open contact, each piece's pins typed `how`.
fn contactor(s: &Session, number: &str, by_cells: bool) -> PartSheet {
    let mut d = sheet(s, "device", number);
    for (i, (what, pins)) in [
        ("ew.fn.coil", ["A1", "A2"]),
        ("ew.fn.contact-no", ["1/L1", "2/T1"]),
    ]
    .into_iter()
    .enumerate()
    {
        d.add_piece();
        set(s, &mut d, &format!("pieces[{i}].what"), what);
        if by_cells {
            for (k, pin) in pins.iter().enumerate() {
                set(s, &mut d, &format!("pieces[{i}].pins[{k}]"), pin);
            }
        } else {
            set(s, &mut d, &format!("pieces[{i}].pins"), &pins.join(", "));
        }
    }
    d
}

/// The saved part's item as JSON, its identity and the copy's own IDs left out.
fn saved(s: &mut Session, d: &PartSheet) -> serde_json::Value {
    let made = s.new_part_command(d).expect("the part saves");
    run(s, &made.command);
    let number = d.text("part_number").to_owned();
    let q = s.query();
    let mut item = q
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(_, c)| serde_json::to_value(&c.item).expect("JSON"))
        .expect("the part");
    item["part_number"] = serde_json::Value::Null;
    item["meta"] = serde_json::Value::Null;
    item
}

/// The copy the project holds of the part numbered `number`.
fn copy_of(s: &Session, number: &str) -> Uuid {
    s.query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .expect("the part")
}

#[test]
fn a_contactor_made_by_cells_is_the_one_made_by_the_joined_text() {
    let tmp = ew_testdir::Tmp::new("part-pins-cells");
    let mut s = project(&tmp.0);
    let by_cells = contactor(&s, "K-CELLS", true);
    assert_eq!(by_cells.pieces[1].pins, ["1/L1", "2/T1"]);
    let by_text = contactor(&s, "K-TEXT", false);
    assert_eq!(saved(&mut s, &by_cells), saved(&mut s, &by_text));
}

#[test]
fn a_piece_with_some_of_its_pins_named_is_refused_at_save_by_its_number() {
    let tmp = ew_testdir::Tmp::new("part-pins-half");
    let mut s = project(&tmp.0);
    let mut d = contactor(&s, "K-HALF", true);
    set(&s, &mut d, "pieces[1].pins[1]", "");
    let Err(PartDraftError::Field(m)) = s.new_part_command(&d) else {
        panic!("refused")
    };
    assert_eq!(m.text.key(), "error-part-piece-half-named");
    assert_eq!(
        (
            m.field.as_str(),
            m.text
                .args()
                .iter()
                .map(ew_api::TextArg::english)
                .collect::<Vec<_>>()
                .as_slice()
        ),
        ("pieces[1].pins", &["2", "1", "2"].map(String::from)[..])
    );
    // A name with a space is refused at its cell, the text kept out.
    let Err(PartDraftError::Field(m)) = s.set_draft_field(&mut d, "pieces[1].pins[1]", "2/T1 3/L2") else {
        panic!("refused")
    };
    assert_eq!(m.text.key(), "error-part-pin-cell");
    set(&s, &mut d, "pieces[1].pins[1]", "2/T1");
    assert!(s.new_part_command(&d).is_ok(), "both named");
}

/// The groups as (what, pins, how many rows).
fn groups(d: &PartSheet) -> Vec<(ConnOf, String, usize)> {
    d.connection_groups()
        .into_iter()
        .map(|g| (g.of, g.pins, g.rows.len()))
        .collect()
}

#[test]
fn connection_points_are_grouped_as_the_part_is_drawn() {
    let tmp = ew_testdir::Tmp::new("part-pins-groups");
    let mut s = project(&tmp.0);
    // A contactor: a row per piece, its pins joined by an en dash where the piece joins them.
    let mut d = contactor(&s, "K-1", true);
    let before = groups(&d);
    assert_eq!(
        before,
        [
            (ConnOf::Piece("ew.fn.coil".into()), "A1, A2".into(), 2),
            (
                ConnOf::Piece("ew.fn.contact-no".into()),
                "1/L1 \u{2013} 2/T1".into(),
                2
            ),
        ]
    );
    // A value typed on one pin leaves the groups as they were: the rows are the pieces', not the values'.
    let table = d.table("cp_pattern").expect("the pins' table");
    let row = table.keys.iter().position(|k| k == "1/L1").expect("1/L1");
    set(&s, &mut d, &format!("cp_pattern[{row}].csa_max"), "6");
    assert_eq!(groups(&d), before);
    // A terminal of three levels: a row per level.
    let mut t = sheet(&s, "terminal", "T-3");
    set(&s, &mut t, "levels", "3");
    let levels: Vec<(ConnOf, usize)> = groups(&t).into_iter().map(|(of, _, n)| (of, n)).collect();
    assert_eq!(
        levels,
        [
            (ConnOf::Level(1), 2),
            (ConnOf::Level(2), 2),
            (ConnOf::Level(3), 2)
        ]
    );
    // An opened level reads its clamps by the letters its head has, not by the names a wire end never prints.
    for g in t.connection_groups() {
        assert_eq!(g.pins, g.names.join(" \u{2013} "), "{:?}", g.of);
    }
    // A box of three pins: a row each.
    let mut b = sheet(&s, "box", "B-3");
    for name in ["L", "N", "PE"] {
        b.add_pin(Some(name));
    }
    assert_eq!(
        groups(&b),
        ["L", "N", "PE"].map(|n| (ConnOf::Pin, n.to_owned(), 1))
    );
    // A PLC card: its channels' pins and its supply pins.
    let mut c = sheet(&s, "device", "DI-4");
    for (f, v) in [
        ("plc.role", "module"),
        ("plc.kind", "di"),
        ("plc.count", "4"),
        ("plc.pin_of", "{n+1}"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
    ] {
        set(&s, &mut c, f, v);
    }
    let made = s.new_part_command(&c).expect("the card saves");
    run(&mut s, &made.command);
    let card = s.part_draft(copy_of(&s, "DI-4")).expect("the sheet");
    let kinds: Vec<(ConnOf, usize)> = groups(&card).into_iter().map(|(of, _, n)| (of, n)).collect();
    assert_eq!(kinds, [(ConnOf::Channels, 4), (ConnOf::Supply, 2)]);
}

/// The pins' table as (pin, what it carries, its values from the first cross-section on).
fn pin_rows(d: &PartSheet) -> Vec<(String, String, Vec<String>)> {
    let table = d.table("cp_pattern").expect("the pins' table");
    let at = |m: &str| table.columns.iter().position(|(c, _)| *c == m).expect(m);
    let cells = [at("csa_min"), at("csa_max"), at("max_conductors")];
    table
        .keys
        .iter()
        .zip(&table.rows)
        .map(|(k, row)| {
            let role = d
                .pins
                .iter()
                .find(|p| p.name == *k)
                .map(|p| p.role.clone())
                .unwrap_or_default();
            (k.clone(), role, cells.iter().map(|c| row[*c].clone()).collect())
        })
        .collect()
}

/// A remote I/O head as a parts librarian typed it: a box with its own pins L+, M and PE and what each carries, their
/// clamps, a network socket of two ports, then a station of sixteen inputs with L+ and M as its supply. The sheet
/// shows before Save the pins Save writes (PE its own, not a channel), Save keeps every pin a person gave with what it
/// carries and its clamp values and adds the channels' pins, and the part opened again reads as the sheet did.
#[test]
fn a_station_with_pins_of_its_own_keeps_them_and_their_clamps_on_save() {
    let tmp = ew_testdir::Tmp::new("part-pins-station");
    let mut s = project(&tmp.0);
    let mut d = sheet(&s, "box", "RIO-16");
    for (name, role) in [("L+", "l_plus"), ("M", "m"), ("PE", "pe")] {
        let idx = d.add_pin(Some(name));
        d.set_pin(idx, None, Some(role), None).expect(name);
    }
    d.add_bus_row();
    for (f, v) in [
        ("bus.0.interface", "X1"),
        ("bus.0.bus", "profinet"),
        ("bus.0.role", "device"),
        ("bus.0.ports", "2"),
    ] {
        set(&s, &mut d, f, v);
    }
    for row in 0..3 {
        for (m, v) in [("csa_min", "0.14"), ("csa_max", "1.5"), ("max_conductors", "1")] {
            set(&s, &mut d, &format!("cp_pattern[{row}].{m}"), v);
        }
    }
    for (f, v) in [
        ("plc.role", "station"),
        ("plc.kind", "di"),
        ("plc.count", "16"),
        ("plc.pin_of", "{n+1}"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
    ] {
        set(&s, &mut d, f, v);
    }
    let before = pin_rows(&d);
    let names: Vec<&str> = before.iter().map(|(n, ..)| n.as_str()).collect();
    for name in ["1", "16", "L+", "M", "PE"] {
        assert!(names.contains(&name), "{name} before Save: {names:?}");
    }
    let pe = before.iter().find(|(n, ..)| n == "PE").expect("PE");
    assert_eq!(
        (pe.1.as_str(), pe.2.as_slice()),
        ("pe", &["0.14", "1.5", "1"].map(String::from)[..])
    );
    assert!(
        groups(&d)
            .iter()
            .all(|(of, pins, _)| *of != ConnOf::Channels || !pins.contains("PE")),
        "PE is no channel: {:?}",
        groups(&d)
    );
    let made = s.new_part_command(&d).expect("the head saves");
    run(&mut s, &made.command);
    let opened = s.part_draft(copy_of(&s, "RIO-16")).expect("the sheet");
    assert_eq!(pin_rows(&opened), before, "the part reads as the sheet showed it");
}

/// An input card of eight channels of the person's own (pins 1 to 8, L+, M) in a station with the starter CPU, drawn
/// on the first page as one box, with a wire from pin 2 to pin 5 and one from pin 7 to L+: its copy and the card.
fn own_card_wired(s: &mut Session) -> (Uuid, Uuid) {
    use serde_json::json;
    let mut c = sheet(s, "device", "DI-8-OWN");
    for (f, v) in [
        ("plc.role", "module"),
        ("plc.kind", "di"),
        ("plc.count", "8"),
        ("plc.pin_of", "{n+1}"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
    ] {
        set(s, &mut c, f, v);
    }
    let made = s.new_part_command(&c).expect("the card saves");
    run(s, &made.command);
    let own = copy_of(s, "DI-8-OWN");
    let cpu = common::library_part(s, "EW-GEN-CPU-1");
    let part = |p: Uuid| json!({"part": {"copy": p.to_string()}, "qty": "1"});
    run(
        s,
        &AnyCommand {
            name: "plc.add_station".into(),
            params: json!({"part": part(cpu), "modules": [{"part": part(own)}],
                "copies": s.module_part_copies(cpu)}),
        },
    );
    let q = s.query();
    let users = |p: Uuid| {
        q.devices()
            .iter()
            .find(|(_, d)| d.parts.iter().any(|u| u.part.copy.as_uuid() == p))
            .map(|(id, _)| id.as_uuid())
    };
    let (station, card) = (users(cpu).expect("the station"), users(own).expect("the card"));
    drop(q);
    let page = common::first_page(s);
    let params = s.station_draw_params(station, page).expect("the page's frame");
    let step3 = 7_937_500_i64;
    let cps: Vec<serde_json::Value> = (0..10_u16)
        .map(|i| json!({"idx": i, "pos": [(i64::from(i) + 1) * step3, 0], "dir": "up"}))
        .collect();
    run(
        s,
        &AnyCommand {
            name: "plc.draw_station".into(),
            params: json!({
                "station": station.to_string(), "page": page.to_string(), "symbol": params.symbol.to_string(),
                "copies": params.copies,
                "boxes": [{"device": card.to_string(), "pos": [2 * step3, 20 * step3],
                    "box": {"outline": [[0, 0], [11 * step3, 0], [11 * step3, 2 * step3], [0, 2 * step3]],
                        "cps": cps}}],
            }),
        },
    );
    let function = s
        .query()
        .idx()
        .functions_of_device(ew_ids::Id::from_uuid(card))
        .next()
        .expect("the card's function")
        .as_uuid();
    let end = |idx: u16| json!({"cp": {"function": function.to_string(), "idx": idx}});
    for (a, b) in [(1, 4), (6, 8)] {
        run(
            s,
            &AnyCommand {
                name: "connection.draw".into(),
                params: json!({"a": end(a), "b": end(b), "page": page.to_string()}),
            },
        );
    }
    (own, card)
}

/// Every wire on the pins of `device`'s functions, as (wire, the pins it ends on by their names), in wire order.
fn wired_pins(s: &Session, device: Uuid) -> Vec<(Uuid, Vec<String>)> {
    let q = s.query();
    let functions: Vec<ew_ids::Id<ew_schema::Function>> = q
        .idx()
        .functions_of_device(ew_ids::Id::from_uuid(device))
        .collect();
    let name = |e: &ew_schema::Endpoint| match e {
        ew_schema::Endpoint::Cp(f, i) if functions.contains(f) => Some(
            q.get::<ew_derive::FunctionCps>(*f)
                .iter()
                .find(|c| c.idx == *i)
                .map_or_else(|| format!("no pin {i}"), |c| c.designation.to_string()),
        ),
        _ => None,
    };
    let mut out: Vec<(Uuid, Vec<String>)> = q
        .connections()
        .iter()
        .filter_map(|(id, c)| {
            let ends: Vec<String> = [&c.a, &c.b].into_iter().filter_map(name).collect();
            (!ends.is_empty()).then(|| (id.as_uuid(), ends))
        })
        .collect();
    out.sort();
    out
}

/// A channel count typed digit by digit on a card in use, as the window sends each keystroke: the form reads "1" on
/// the way to "16". Saved, every wire on the card's pins ends on the pins it ended on.
#[test]
fn a_count_typed_digit_by_digit_on_a_card_in_use_keeps_its_wires() {
    // Without a user library, the person's own part is the project's.
    let mut s = common::new_project(5_416);
    let (copy, card) = own_card_wired(&mut s);
    let before = wired_pins(&s, card);
    assert_eq!(before.len(), 2, "the card is wired: {before:?}");
    let mut d = s.part_draft(copy).expect("the sheet");
    for typed in ["", "1", "16"] {
        let _ = s.set_draft_field(&mut d, "plc.count", typed);
    }
    let plan = s.part_edit_plan(&d).expect("the card saves");
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    run(&mut s, &plan.command);
    let opened = s.part_draft(copy).expect("the sheet");
    assert!(opened.pins.iter().any(|p| p.name == "16"), "{:?}", opened.pins);
    assert_eq!(wired_pins(&s, card), before);
}

/// The person's own input card of eight channels, its channels' clamps 0.14 to 1.5 mm² but pin 2's up to 2.5, its
/// supply's 0.5 to 2.5, saved and opened again.
fn own_card_with_clamps(s: &mut Session) -> PartSheet {
    let mut c = sheet(s, "device", "DI-8-CLAMPS");
    for (f, v) in [
        ("plc.role", "module"),
        ("plc.kind", "di"),
        ("plc.count", "8"),
        ("plc.pin_of", "{n+1}"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
    ] {
        set(s, &mut c, f, v);
    }
    let table = c.table("cp_pattern").expect("the pins' table");
    for (row, pin) in table.keys.clone().iter().enumerate() {
        let supply = pin == "L+" || pin == "M";
        let max = if supply || pin == "2" { "2.5" } else { "1.5" };
        let min = if supply { "0.5" } else { "0.14" };
        set(s, &mut c, &format!("cp_pattern[{row}].csa_min"), min);
        set(s, &mut c, &format!("cp_pattern[{row}].csa_max"), max);
    }
    let made = s.new_part_command(&c).expect("the card saves");
    run(s, &made.command);
    s.part_draft(copy_of(s, "DI-8-CLAMPS")).expect("the sheet")
}

/// A channel count typed digit by digit on a card of one's own ("3" on the way to "32"): the pins it takes away and
/// gives back keep their rows of Connection points, each new channel pin takes the values the card's channels agree
/// on (the cross-section From, not pin 2's Up to) and is named under the table as taken over, and the pins stand as
/// a person numbers them: the channels in order, then the supply; Save keeps them so.
#[test]
fn the_pins_a_typed_count_takes_and_gives_back_keep_their_rows() {
    // Without a user library, the person's own part is the project's.
    let mut s = common::new_project(5_417);
    let mut d = own_card_with_clamps(&mut s);
    for typed in ["", "3", "32"] {
        let _ = s.set_draft_field(&mut d, "plc.count", typed);
    }
    let rows = pin_rows(&d);
    let names: Vec<&str> = rows.iter().map(|(n, ..)| n.as_str()).collect();
    let mut numbered: Vec<String> = (1..=32).map(|n: u32| n.to_string()).collect();
    numbered.extend(["L+", "M"].map(String::from));
    assert_eq!(names, numbered, "as a person numbers them");
    let values = |pin: &str| {
        (rows.iter())
            .find(|(n, ..)| n == pin)
            .map(|(_, _, v)| v[..2].to_vec())
            .expect(pin)
    };
    let pair = |a: &str, b: &str| [a, b].map(String::from).to_vec();
    assert_eq!(values("2"), pair("0.14", "2.5"), "pin 2 kept its own row");
    assert_eq!(values("8"), pair("0.14", "1.5"), "pin 8 kept its row");
    assert_eq!(
        values("9"),
        pair("0.14", ""),
        "a new channel pin took what the channels agree on"
    );
    assert_eq!(values("M"), pair("0.5", "2.5"), "the supply kept its own");
    assert!(
        d.taken_over.iter().any(|n| n == "32") && !d.taken_over.iter().any(|n| n == "8"),
        "{:?}",
        d.taken_over
    );
    let plan = s.part_edit_plan(&d).expect("the card saves");
    run(&mut s, &plan.command);
    let opened = s.part_draft(copy_of(&s, "DI-8-CLAMPS")).expect("the sheet");
    assert_eq!(pin_rows(&opened), rows, "the part reads as the sheet showed it");
}

/// The Up to of each row of `d`'s Connection points by its pin.
fn up_to(d: &PartSheet) -> Vec<(String, String)> {
    pin_rows(d)
        .into_iter()
        .map(|(n, _, v)| (n, v[1].clone()))
        .collect()
}

/// A card never saved, its count typed down and up again ("1" on the way to "16"): every Up to typed on its pins is
/// there again, none of them taken over from the other channels.
#[test]
fn a_count_typed_digit_by_digit_on_a_card_never_saved_keeps_every_typed_value() {
    let tmp = ew_testdir::Tmp::new("part-pins-unsaved-card");
    let s = project(&tmp.0);
    let mut c = sheet(&s, "device", "DI-8-NEW");
    for (f, v) in [
        ("plc.role", "module"),
        ("plc.kind", "di"),
        ("plc.count", "8"),
        ("plc.pin_of", "{n+1}"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
    ] {
        set(&s, &mut c, f, v);
    }
    for (row, pin) in c
        .table("cp_pattern")
        .expect("the pins' table")
        .keys
        .clone()
        .iter()
        .enumerate()
    {
        let max = if pin == "2" { "2.5" } else { "1.5" };
        set(&s, &mut c, &format!("cp_pattern[{row}].csa_max"), max);
    }
    let typed = up_to(&c);
    for count in ["", "1", "16"] {
        let _ = s.set_draft_field(&mut c, "plc.count", count);
    }
    let now = up_to(&c);
    for row in &typed {
        assert!(now.contains(row), "{row:?} in {now:?}");
    }
    assert!(!c.taken_over.iter().any(|n| n == "2"), "{:?}", c.taken_over);
}

/// A terminal never saved, its levels typed 3, then 1, then 3: each level's clamps keep what was typed on them, not
/// the first level's.
#[test]
fn levels_typed_down_and_up_on_a_terminal_never_saved_keep_every_typed_value() {
    let tmp = ew_testdir::Tmp::new("part-pins-unsaved-levels");
    let s = project(&tmp.0);
    let mut t = sheet(&s, "terminal", "T-NEW");
    set(&s, &mut t, "levels", "3");
    for (row, max) in ["1.5", "2.5", "4", "6", "10", "16"].into_iter().enumerate() {
        set(&s, &mut t, &format!("cp_pattern[{row}].csa_max"), max);
    }
    let typed = up_to(&t);
    for levels in ["1", "3"] {
        set(&s, &mut t, "levels", levels);
    }
    assert_eq!(up_to(&t), typed);
}

/// A saved card whose count grows in the session (8 to 16): a value typed on a pin it gained (12) is there again
/// after the count is typed down and up.
#[test]
fn a_pin_gained_in_the_session_keeps_its_typed_value_through_a_retyped_count() {
    let mut s = common::new_project(5_418);
    let mut d = own_card_with_clamps(&mut s);
    let _ = s.set_draft_field(&mut d, "plc.count", "16");
    let row = (d.table("cp_pattern").expect("the pins' table").keys.iter())
        .position(|k| k == "12")
        .expect("pin 12");
    set(&s, &mut d, &format!("cp_pattern[{row}].csa_max"), "4");
    for count in ["", "1", "16"] {
        let _ = s.set_draft_field(&mut d, "plc.count", count);
    }
    assert!(
        up_to(&d).contains(&("12".to_owned(), "4".to_owned())),
        "{:?}",
        up_to(&d)
    );
}

/// A pin renamed in its cell on a contactor never saved (A1 to A3) keeps the Up to typed on its row, as one renamed on
/// a part saved does.
#[test]
fn a_pin_renamed_in_its_cell_on_a_part_never_saved_keeps_its_row() {
    let tmp = ew_testdir::Tmp::new("part-pins-renamed-cell");
    let s = project(&tmp.0);
    let mut d = contactor(&s, "K-RENAMED", true);
    let row = (d.table("cp_pattern").expect("the pins' table").keys.iter())
        .position(|k| k == "A1")
        .expect("pin A1");
    set(&s, &mut d, &format!("cp_pattern[{row}].csa_max"), "2.5");
    set(&s, &mut d, "pieces[0].pins[0]", "A3");
    assert!(
        up_to(&d).contains(&("A3".to_owned(), "2.5".to_owned())),
        "{:?}",
        up_to(&d)
    );
}

/// A terminal's new level takes the clamp values its other levels agree on, named as taken over.
#[test]
fn a_new_level_takes_the_values_of_the_other_levels() {
    let tmp = ew_testdir::Tmp::new("part-pins-level");
    let s = project(&tmp.0);
    let mut t = sheet(&s, "terminal", "T-LEVELS");
    set(&s, &mut t, "levels", "2");
    for row in 0..4 {
        set(&s, &mut t, &format!("cp_pattern[{row}].csa_max"), "4");
    }
    set(&s, &mut t, "levels", "3");
    let rows = pin_rows(&t);
    assert_eq!(rows.len(), 6, "{rows:?}");
    assert!(rows.iter().all(|(_, _, v)| v[1] == "4"), "{rows:?}");
    assert_eq!(t.taken_over.len(), 2, "{:?}", t.taken_over);
}

/// A value the sheet refuses says why, not the value alone: a number of levels out of range, a kind of piece that
/// is none, and a pin's name that is no name (by the identifier's own reason).
#[test]
fn a_refused_value_on_the_sheet_says_why() {
    let tmp = ew_testdir::Tmp::new("part-pins-why");
    let s = project(&tmp.0);
    let words = |r: Result<(), PartDraftError>| match r {
        Err(PartDraftError::Field(m)) => m.text.english(),
        other => panic!("{other:?}"),
    };
    let mut t = sheet(&s, "terminal", "T-WHY");
    let most = ew_api::part_pieces::MOST_LEVELS;
    assert_eq!(
        words(s.set_draft_field(&mut t, "levels", "99")),
        format!("“99” is not a valid number of levels. Type a number from 1 to {most}.")
    );
    let mut d = contactor(&s, "K-WHY", true);
    assert_eq!(
        words(s.set_draft_field(&mut d, "pieces[0].what", "nonsense")),
        "“nonsense” is not one of the kinds of piece"
    );
    let why = words(s.set_draft_field(&mut d, "pieces[0].pins[0]", "A\u{7}1"));
    assert!(!why.is_empty() && !why.contains("A\u{7}1"), "{why}");
}

/// A part's next pin is numbered one above the highest whole number its pins have, as a strip's next terminal is
/// (doc 07 §5.4): at Add pin and on a terminal's new level. A gap is not filled and a name that is no number counts
/// for none.
#[test]
fn a_parts_next_pin_is_numbered_after_its_highest() {
    let tmp = ew_testdir::Tmp::new("part-pins-next");
    let s = project(&tmp.0);
    let mut d = sheet(&s, "device", "BOX");
    assert_eq!(d.next_pin().1, "1");
    for name in ["1", "2", "5", "PE"] {
        d.add_pin(Some(name));
    }
    assert_eq!(d.next_pin().1, "6");
    let mut t = sheet(&s, "terminal", "T-GAP");
    // Clamps numbered apart, as a part copied from a maker's file has them.
    t.levels[0].right = "5".to_owned();
    set(&s, &mut t, "levels", "2");
    assert_eq!(
        (t.levels[1].left.as_str(), t.levels[1].right.as_str()),
        ("6", "7")
    );
}

/// A supply of one's own drawn as a box, with what each pin carries and gives set in Parts.
fn own_supply(s: &Session, number: &str, pins: &[(&str, &str, &str)]) -> PartSheet {
    let mut d = sheet(s, "box", number);
    for (name, role, gives) in pins {
        let idx = d.add_pin(Some(name));
        d.set_pin(idx, None, Some(role), Some(gives)).expect(name);
    }
    d
}

/// The refusal of `set_pin`, in English.
fn refusal(r: Result<(), PartDraftError>) -> String {
    match r {
        Err(PartDraftError::Field(m)) => m.text.english(),
        other => panic!("{other:?}"),
    }
}

/// What a pin gives is typed beside what it carries, saved with the part and read again; a pin that contradicts itself is
/// refused in words and stays as it was (doc 08 §14.1, R17 and R20).
#[test]
fn r20_a_pin_gives_what_its_conductor_can() {
    let tmp = ew_testdir::Tmp::new("part-pins-gives");
    let mut s = project(&tmp.0);
    let pins = [
        ("L", "l", ""),
        ("24V", "l_plus", "24 V DC"),
        ("12V", "l_plus", "12,0VDC"),
        ("0V", "m", "0 V"),
    ];
    let mut d = own_supply(&s, "PSU-2", &pins);
    let gives = |d: &PartSheet| -> Vec<String> { d.pins.iter().map(|p| p.gives.clone()).collect() };
    assert_eq!(
        gives(&d),
        ["", "24 V DC", "12 V DC", "0 V"],
        "as every place shows a voltage"
    );
    let before = d.clone();
    for (pin, role, text, words) in [
        (3, None, "5 V DC", "0V carries M, which is a return at 0 V."),
        (
            1,
            None,
            "24 V AC",
            "24V carries L+, which is DC, but 24 V AC was typed.",
        ),
        (
            1,
            Some("l1"),
            "24 V DC",
            "24V carries L1, which is AC, but 24 V DC was typed.",
        ),
        (1, None, "lots", "\u{201c}lots\u{201d} is not a voltage."),
        (1, None, "-5 V", "\u{201c}-5 V\u{201d} is not a voltage."),
    ] {
        let why = refusal(d.set_pin(pin, None, role, Some(text)));
        assert!(why.starts_with(words), "{why}");
        assert_eq!(d, before, "nothing is changed");
    }
    // The conductor alone is judged against what the pin gives.
    let why = refusal(d.set_pin(1, None, Some("m"), None));
    assert!(why.starts_with("24V carries M, which is a return"), "{why}");
    let made = s.new_part_command(&d).expect("the supply saves");
    run(&mut s, &made.command);
    let opened = s.part_draft(copy_of(&s, "PSU-2")).expect("the sheet");
    assert_eq!(gives(&opened), gives(&d));
    let own = opened.pins.iter().find(|p| p.name == "12V").expect("the pin");
    assert_eq!(own.role, "l_plus");
    let Err((_, PartDraftError::Refused(why))) = s.own_parts_save(&[&opened]) else {
        panic!("saved unchanged it writes nothing")
    };
    assert_eq!(why, "reason-part-unchanged");
}

/// On the sheet of Parts a voltage the pin cannot give stays as it was typed, with its message: Save refuses it, and it
/// is judged again with another conductor. It was dropped in silence where the next change of the pin went through.
#[test]
fn r20_a_refused_voltage_stays_on_the_sheet_until_it_is_mended() {
    let tmp = ew_testdir::Tmp::new("part-pins-gives-sheet");
    let mut s = project(&tmp.0);
    let pins = [("24V", "l_plus", "24 V DC"), ("0V", "m", "0 V")];
    let mut d = own_supply(&s, "PSU-4", &pins);
    let words = |d: &PartSheet| {
        d.message(&ew_api::part_box::gives_field(1))
            .map(|m| m.text.english())
    };
    let row = |d: &PartSheet| (d.pins[1].role.clone(), d.pins[1].gives.clone());
    let why = refusal(d.type_pin(1, None, None, Some("5 V DC")));
    assert_eq!(words(&d), Some(why.clone()), "the line says it");
    assert_eq!(row(&d), ("m".into(), "5 V DC".into()), "as typed");
    let Err(PartDraftError::Field(m)) = s.new_part_command(&d) else {
        panic!("saved with a voltage it cannot give")
    };
    assert_eq!(m.text.english(), why);
    // Another pin's change leaves it; the pin named anew is said by its new name.
    d.type_pin(0, None, None, Some("12 V DC")).expect("another pin");
    refusal(d.type_pin(1, Some("COM"), None, None));
    assert!(words(&d).is_some_and(|w| w.starts_with("COM carries M")));
    // Carries set to the conductor it is mends it, and so does the voltage of a return.
    let mut other = d.clone();
    other.type_pin(1, None, Some("l_plus"), None).expect("an output");
    assert_eq!(
        (words(&other), row(&other)),
        (None, ("l_plus".into(), "5 V DC".into()))
    );
    d.type_pin(1, None, None, Some("0 V")).expect("a return");
    assert_eq!((words(&d), row(&d)), (None, ("m".into(), "0 V".into())));
    s.new_part_command(&d).expect("it saves");
}

/// A pin that leaves the sheet takes the refusal of its voltage with it, whether its row, its piece or its cell of a piece
/// goes: Save would refuse the part for a cell nobody can mend. A pin named anew in its piece keeps it, by its new name.
#[test]
fn r20_a_refusal_leaves_with_its_pin() {
    let tmp = ew_testdir::Tmp::new("part-pins-gives-gone");
    let mut s = project(&tmp.0);
    let mut boxed = own_supply(&s, "PSU-5", &[("24V", "l_plus", "24 V DC"), ("0V", "m", "0 V")]);
    refusal(boxed.type_pin(1, None, None, Some("5 V DC")));
    let mut piece = contactor(&s, "SRC-2", true);
    let out = piece.pins.iter().find(|p| p.name == "2/T1").expect("the pin").idx;
    refusal(piece.type_pin(out, None, Some("m"), Some("5 V DC")));
    let mut renamed = piece.clone();
    set(&s, &mut renamed, "pieces[1].pins[1]", "T1.1");
    let said = renamed.message(&ew_api::part_box::gives_field(out));
    let said = said.expect("it stays refused").text.english();
    assert!(said.starts_with("T1.1 carries M"), "by its name now: {said}");
    let mut cell = piece.clone();
    assert!(boxed.remove_pin(1), "the row");
    assert!(piece.remove_piece(1), "the piece");
    set(&s, &mut cell, "pieces[1].pins[1]", "");
    for (d, gone) in [(&boxed, "0V"), (&piece, "2/T1"), (&cell, "2/T1")] {
        assert!(d.pins.iter().all(|p| p.name != gone), "{gone} is off the sheet");
        assert_eq!(d.messages, [], "{gone}");
    }
    s.new_part_command(&boxed).expect("the box saves");
    s.new_part_command(&piece).expect("the rest of the pieces saves");
}

/// A part drawn with symbols says what its pins carry and give as one drawn as a box does, whatever its symbols say; the
/// rest of the pins stays (R17, R18).
#[test]
fn r17_a_part_drawn_with_symbols_says_what_its_pins_give() {
    let tmp = ew_testdir::Tmp::new("part-pins-gives-pieces");
    let mut s = project(&tmp.0);
    let mut d = contactor(&s, "SRC-1", true);
    let idx = |d: &PartSheet, n: &str| d.pins.iter().find(|p| p.name == n).expect("the pin").idx;
    let out = idx(&d, "2/T1");
    d.set_pin(out, None, Some("l_plus"), Some("5 V DC"))
        .expect("it gives");
    let made = s.new_part_command(&d).expect("the part saves");
    run(&mut s, &made.command);
    let read = |s: &Session| {
        let q = s.query();
        let part = q
            .parts()
            .get(ew_ids::Id::from_uuid(copy_of(s, "SRC-1")))
            .expect("the part");
        let pins = part.item.cp_pattern.iter();
        pins.map(|c| {
            (
                c.designation.to_string(),
                c.output.as_ref().map(|o| o.voltage.to_string()),
            )
        })
        .collect::<Vec<_>>()
    };
    let five = |v: Option<&str>| {
        [("A1", None), ("A2", None), ("1/L1", None), ("2/T1", v)]
            .map(|(n, v)| (n.to_owned(), v.map(str::to_owned)))
            .to_vec()
    };
    assert_eq!(read(&s), five(Some("5")));
    // Changed on the part that stands, whose names its pieces hold.
    let mut d = s.part_draft(copy_of(&s, "SRC-1")).expect("the sheet");
    let out = idx(&d, "2/T1");
    d.set_pin(out, None, None, Some("12 V DC")).expect("it gives");
    let save = s.own_parts_save(&[&d]).expect("planned");
    s.write_own_save(&save).expect("written");
    let plan = save.plan.expect("the project's copy follows");
    run(&mut s, &plan.command);
    assert_eq!(read(&s), five(Some("12")));
}

/// Swapping a contact piece's pins in Parts (13, 14 → 14, 13) and saving, both for a part in My parts
/// (`library.update`) and one only in this project (`part.edit_copy`): each wire stays on its pin by name, its stored
/// route follows the pin to its new point (never stale), and it goes round the contact's symbol rather than straight
/// through it.
#[test]
fn swapping_a_contacts_pins_in_parts_moves_the_wires_routes_round_the_symbol() {
    use ew_ids::Id;
    use ew_schema::{Connection, Endpoint, FnRole, Function, Page};
    use ew_units::Pt2;
    use serde_json::json;

    for in_my_parts in [true, false] {
        let tmp = ew_testdir::Tmp::new("part-pins-swap-route");
        let mut s = if in_my_parts {
            project(&tmp.0)
        } else {
            common::new_project(5_421)
        };
        let mut d = sheet(&s, "device", "RLY-SWP-1");
        for (i, (what, pins)) in [("ew.fn.coil", ["A1", "A2"]), ("ew.fn.contact-no", ["13", "14"])]
            .into_iter()
            .enumerate()
        {
            d.add_piece();
            set(&s, &mut d, &format!("pieces[{i}].what"), what);
            for (k, pin) in pins.iter().enumerate() {
                set(&s, &mut d, &format!("pieces[{i}].pins[{k}]"), pin);
            }
        }
        let made = s.new_part_command(&d).expect("the part saves");
        run(&mut s, &made.command);
        let copy = copy_of(&s, "RLY-SWP-1");

        let page_id: Id<Page> = Id::from_uuid(common::first_page(&s));
        let (grid, folio) = {
            let q = s.query();
            let p = q.pages().get(page_id).expect("the first page");
            (p.grid, p.folio.number.to_string())
        };
        let suffix = if grid == ew_units::Grid::MM4 { "" } else { "@qet10" };
        let sym_key = |base: &str| format!("{base}{suffix}");
        let embed_sym = |s: &mut Session, base: &str| {
            let key = sym_key(base);
            if let Some(embed) = s.starter_embed(&key) {
                common::run_cmd(s, "library.embed", json!(embed));
            }
            s.starter_symbol_copy(&key).expect("symbol copy")
        };
        let coil_sym = embed_sym(&mut s, "ew.iec.coil");
        let contact_sym = embed_sym(&mut s, "ew.iec.contact-no");
        let lamp_sym = embed_sym(&mut s, "ew.iec.lamp");
        let at = |kx: i64, ky: i64| [grid.at(kx).expect("x").0, grid.at(ky).expect("y").0];

        // Place the relay's coil, give it our own part, then place its NO contact (13, 14) on the same page.
        let r = common::run_cmd(
            &mut s,
            "device.place",
            json!({
                "page": page_id.to_string(),
                "symbol": coil_sym.to_string(),
                "pos": at(12, 20),
                "target": {"new_device": {"letter": "K"}},
            }),
        );
        let coil_rep =
            Id::<ew_schema::Representation>::from_uuid(r.outcome.primary.expect("rep").1.as_uuid());
        let relay = {
            let q = s.query();
            let f0 = q.reps().get(coil_rep).expect("rep").functions[0];
            q.functions().get(f0).expect("fn").device.expect("device")
        };
        let assign = s
            .part_pick_command(
                &ew_api::PartTarget::Devices {
                    devices: vec![relay.as_uuid()],
                    mode: ew_api::AssignMode::Own,
                },
                &ew_api::PartPick::Held(copy),
            )
            .expect("part.assign");
        run(&mut s, &assign);
        let contact_fn = {
            let q = s.query();
            q.idx()
                .functions_of_device(relay)
                .find(|f| q.functions().get(*f).is_some_and(|x| x.role != FnRole::Main))
                .expect("the NO contact function")
        };
        common::run_cmd(
            &mut s,
            "device.place",
            json!({
                "page": page_id.to_string(),
                "symbol": contact_sym.to_string(),
                "pos": at(30, 20),
                "target": {"existing_function": {"function": contact_fn.to_string()}},
            }),
        );

        // Place two lamps straight above and below the contact, wired to 13 (top) and 14 (bottom).
        let place_lamp = |s: &mut Session, ky: i64| -> Id<Function> {
            let r = common::run_cmd(
                s,
                "device.place",
                json!({
                    "page": page_id.to_string(),
                    "symbol": lamp_sym.to_string(),
                    "pos": at(30, ky),
                    "target": {"new_device": {"letter": "P"}},
                }),
            );
            let rep = Id::<ew_schema::Representation>::from_uuid(r.outcome.primary.expect("rep").1.as_uuid());
            s.query().reps().get(rep).expect("rep").functions[0]
        };
        let top_lamp = place_lamp(&mut s, 8);
        let bot_lamp = place_lamp(&mut s, 32);

        let cp_pt = |s: &Session, f: Id<Function>, idx: u16| -> Pt2 {
            ew_derive::cp_point(&s.query(), f, idx, page_id).expect("drawn cp")
        };
        let wire = |s: &mut Session, a: (Id<Function>, u16), b: (Id<Function>, u16)| -> Id<Connection> {
            let pa = cp_pt(s, a.0, a.1);
            let pb = cp_pt(s, b.0, b.1);
            assert_eq!(pa.x, pb.x, "aligned vertically");
            let r = common::run_cmd(
                s,
                "connection.draw",
                json!({
                    "a": {"cp": {"function": a.0.to_string(), "idx": a.1}},
                    "b": {"cp": {"function": b.0.to_string(), "idx": b.1}},
                    "page": page_id.to_string(),
                    "route": [[pa.x.0, pa.y.0], [pb.x.0, pb.y.0]],
                }),
            );
            Id::from_uuid(r.outcome.primary.expect("wire").1.as_uuid())
        };
        let w13 = wire(&mut s, (top_lamp, 1), (contact_fn, 0));
        let w14 = wire(&mut s, (contact_fn, 1), (bot_lamp, 0));

        // Sanity before swapping: nets right, routes not stale, nothing through a part.
        let draft_before = s.page_draft(&folio).expect("draft page");
        assert!(
            draft_before.wires.iter().all(|w| !w.stale),
            "in_my_parts={in_my_parts}"
        );
        assert!(
            ew_drafting::measure(&draft_before)
                .findings
                .through_parts
                .is_empty(),
            "in_my_parts={in_my_parts}: clean before swap"
        );

        // Swap the contact's pins 13, 14 → 14, 13 in Parts and Save.
        let mut sheet = s.part_draft(copy).expect("the sheet");
        set(&s, &mut sheet, "pieces[1].pins[0]", "14");
        set(&s, &mut sheet, "pieces[1].pins[1]", "13");
        if in_my_parts {
            let save = s.own_parts_save(&[&sheet]).expect("planned");
            s.write_own_save(&save).expect("written");
            let plan = save.plan.expect("the project's copy follows");
            run(&mut s, &plan.command);
        } else {
            let plan = s.part_edit_plan(&sheet).expect("the edit plans");
            assert!(plan.refused.is_none(), "{:?}", plan.refused);
            run(&mut s, &plan.command);
        }

        // Nets stay on their named pins (w13 on "13", w14 on "14").
        let pin_name = |s: &Session, w: Id<Connection>| -> String {
            let q = s.query();
            let c = q.connections().get(w).expect("wire");
            let idx = match (&c.a, &c.b) {
                (Endpoint::Cp(f, i), _) | (_, Endpoint::Cp(f, i)) if *f == contact_fn => *i,
                other => panic!("not on contact: {other:?}"),
            };
            q.get::<ew_derive::FunctionCps>(contact_fn)
                .iter()
                .find(|cp| cp.idx == idx)
                .expect("pin")
                .designation
                .to_string()
        };
        assert_eq!(pin_name(&s, w13), "13", "in_my_parts={in_my_parts}");
        assert_eq!(pin_name(&s, w14), "14", "in_my_parts={in_my_parts}");
        let _ = relay;

        // Stored routes meet their moved endpoints, stay orthogonal, are never stale, and clear the symbol.
        for (label, wid) in [("w13", w13), ("w14", w14)] {
            let q = s.query();
            let c = q.connections().get(wid).expect("wire");
            let end_pt = |e: &Endpoint| match e {
                Endpoint::Cp(f, i) => ew_derive::cp_point(&q, *f, *i, page_id).expect("cp"),
                other => panic!("{other:?}"),
            };
            assert_eq!(
                c.route.first(),
                Some(&end_pt(&c.a)),
                "in_my_parts={in_my_parts} {label}: route start meets a: {:?}",
                c.route
            );
            assert_eq!(
                c.route.last(),
                Some(&end_pt(&c.b)),
                "in_my_parts={in_my_parts} {label}: route end meets b: {:?}",
                c.route
            );
            assert!(
                c.route
                    .windows(2)
                    .all(|seg| seg[0].x == seg[1].x || seg[0].y == seg[1].y),
                "in_my_parts={in_my_parts} {label}: orthogonal: {:?}",
                c.route
            );
        }
        let draft_after = s.page_draft(&folio).expect("draft page");
        for w in &draft_after.wires {
            assert!(!w.stale, "in_my_parts={in_my_parts}: stale wire {w:?}");
        }
        let measured = ew_drafting::measure(&draft_after);
        assert!(
            measured.findings.through_parts.is_empty(),
            "in_my_parts={in_my_parts}: wire runs through symbol: {:?}",
            measured.findings.through_parts
        );

        // One undo step restores the routes and endpoints; redo brings them back.
        let routes_after: Vec<Vec<Pt2>> = [w13, w14]
            .into_iter()
            .map(|w| s.query().connections().get(w).expect("wire").route.clone())
            .collect();
        s.undo(&ew_api::Origin::Gui).expect("undo");
        assert_eq!(pin_name(&s, w13), "13", "in_my_parts={in_my_parts}: undo");
        assert_eq!(pin_name(&s, w14), "14", "in_my_parts={in_my_parts}: undo");
        let draft_undone = s.page_draft(&folio).expect("draft page");
        assert!(
            draft_undone.wires.iter().all(|w| !w.stale),
            "in_my_parts={in_my_parts}: undo"
        );
        s.redo(&ew_api::Origin::Gui).expect("redo");
        let routes_redone: Vec<Vec<Pt2>> = [w13, w14]
            .into_iter()
            .map(|w| s.query().connections().get(w).expect("wire").route.clone())
            .collect();
        assert_eq!(routes_redone, routes_after, "in_my_parts={in_my_parts}: redo");
    }
}
