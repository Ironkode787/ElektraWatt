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
    let card = s.part_draft(copy_of(&s, "DI-4")).expect("its sheet");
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
        d.set_pin(idx, None, Some(role)).expect(name);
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
    let opened = s.part_draft(copy_of(&s, "RIO-16")).expect("its sheet");
    assert_eq!(pin_rows(&opened), before, "the part reads as the sheet showed it");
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
        format!("“99” is no number of levels from 1 to {most}")
    );
    let mut d = contactor(&s, "K-WHY", true);
    assert_eq!(
        words(s.set_draft_field(&mut d, "pieces[0].what", "nonsense")),
        "“nonsense” is not one of the kinds of piece"
    );
    let why = words(s.set_draft_field(&mut d, "pieces[0].pins[0]", "A\u{7}1"));
    assert!(!why.is_empty() && !why.contains("A\u{7}1"), "{why}");
}
