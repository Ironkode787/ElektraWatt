// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Save in Parts keeps what the sheet showed (doc 07 §5.4, §5.6): a part of his own, made in the window for every way a
//! part is drawn (a symbol he drew, its pieces, a box with its pins, a PLC card) and each with a network port as well,
//! is saved, opened again and placed on every page it is for: On the schematic reads as it did before Save, and the
//! Place tool places it on the schematic page and, with a port, on the bus page.

use crate::common::{Tmp, cursor, done, grid_point, tables};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

/// A shell on a new project, the person's user folder (My parts) under `tmp`.
fn project(tmp: &Tmp) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Headless, tmp.config().with_libraries(Some(mine)));
    done(
        &mut s,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    s
}

/// A schematic page `folio` of the 4 mm grid and a bus page `folio + 1`, for one part each.
fn pages(s: &mut ShellModel, folio: u32) {
    done(
        s,
        "command.run",
        json!({"cmd": "page.create", "params": {
            "number": folio, "title": "Control", "kind": "multi_line", "grid": {"num": 4_000_000, "den": 1},
        }}),
    );
    done(
        s,
        "page.new",
        json!({"folio": (folio + 1).to_string(), "type": "bus_topology", "title": "Network"}),
    );
}

/// What On the schematic shows of the open sheet: its box's pins or its pieces, every pin with what it carries (a
/// card's channels' and its own beside them), and the sizes of its pictures on the schematic and on a bus page.
#[derive(Debug, PartialEq)]
struct Shown {
    as_box: bool,
    as_pieces: bool,
    pieces: Vec<(String, String)>,
    pins: Vec<(String, String)>,
    schematic: Option<(i64, i64)>,
    bus_page: Option<(i64, i64)>,
}

fn shown(s: &ShellModel) -> Shown {
    let sheet = &s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("a sheet open")
        .sheet;
    Shown {
        as_box: sheet.drawn_as_box() && !sheet.drawn_as_pieces(),
        as_pieces: sheet.drawn_as_pieces(),
        pieces: sheet
            .pieces
            .iter()
            .map(|p| (p.what.clone(), p.pins_text()))
            .collect(),
        pins: sheet
            .pins
            .iter()
            .map(|p| (p.name.clone(), p.role.clone()))
            .collect(),
        schematic: s.part_schematic(sheet, None).map(|(_, (w, h))| (w.0, h.0)),
        bus_page: s.part_bus_symbol(sheet).map(|b| (b.size.0.0, b.size.1.0)),
    }
}

fn fields(s: &mut ShellModel, fields: &[(&str, &str)]) {
    for (field, value) in fields {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
}

/// One PROFINET port X1 of one socket, a device on the bus, as the sheet's Network ports take it.
fn port(s: &mut ShellModel) {
    done(s, "parts.row", json!({"table": "bus"}));
    fields(
        s,
        &[
            ("bus.0.interface", "X1"),
            ("bus.0.bus", "profinet"),
            ("bus.0.role", "device"),
            ("bus.0.ports", "1"),
        ],
    );
}

/// Places part `number` on page `folio` with the Place tool at grid point (10, 10) (a second click at (26, 20) where the
/// first one only began a box): the page draws one thing more.
fn placed(s: &mut ShellModel, number: &str, folio: &str) {
    done(s, "page.goto", json!({"folio": folio}));
    let before = tables(s).reps.len();
    done(s, "tool.place", json!({}));
    done(s, "place.pick", json!({"part": number}));
    for k in [(10, 10), (26, 20)] {
        if tables(s).reps.len() > before {
            break;
        }
        let p = grid_point(s, k);
        cursor(s, p);
        let out = s.dispatch("canvas.activate", &json!({}));
        assert_eq!(out, Outcome::Done, "{number} on page {folio} at {k:?}");
    }
    done(s, "ui.dismiss", json!({}));
    done(s, "tool.select", json!({}));
    assert!(
        tables(s).reps.len() > before,
        "{number} is placed on page {folio}"
    );
}

/// Saves the open sheet of part `number`, opens it again and compares On the schematic with what it showed before
/// Save; then places it on a schematic page `folio` of its own and, with a port, on the bus page after it.
fn saved_and_placed(s: &mut ShellModel, number: &str, with_port: bool, folio: u32) {
    let before = shown(s);
    done(s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "{number} saved: {:?}", s.dialog());
    done(s, "parts.back", json!({}));
    done(s, "parts.open", json!({"part": number}));
    assert_eq!(shown(s), before, "{number} reads as the sheet showed it");
    done(s, "parts.back", json!({}));
    pages(s, folio);
    placed(s, number, &folio.to_string());
    if with_port {
        placed(s, number, &(folio + 1).to_string());
    }
}

/// A box with its pins L+, M and PE, as the librarian's operator panel was.
fn a_box(s: &mut ShellModel, number: &str) {
    done(s, "parts.new", json!({"start": "box"}));
    fields(s, &[("manufacturer", "Example"), ("part_number", number)]);
    for (name, role) in [("L+", "l_plus"), ("M", "m"), ("PE", "pe")] {
        done(s, "part.pin", json!({"add": true, "name": name}));
        let idx = s
            .parts_place()
            .and_then(|p| p.sheet.as_ref())
            .and_then(|o| o.sheet.pins.iter().find(|p| p.name == name))
            .map(|p| p.idx)
            .expect("the pin");
        done(s, "part.pin", json!({"pin": idx, "role": role}));
    }
}

/// A contactor drawn as its pieces: a coil A1, A2 and a normally open contact 13, 14.
fn pieces(s: &mut ShellModel, number: &str) {
    done(s, "parts.new", json!({"start": "device"}));
    fields(s, &[("manufacturer", "Example"), ("part_number", number)]);
    for (i, what, pins) in [(0, "ew.fn.coil", "A1, A2"), (1, "ew.fn.contact-no", "13, 14")] {
        done(s, "parts.row", json!({"table": "pieces"}));
        fields(
            s,
            &[
                (&format!("pieces[{i}].what"), what),
                (&format!("pieces[{i}].pins"), pins),
            ],
        );
    }
}

/// A PLC input card with a pin of its own beside its channels': PE, which the role never drops.
fn card_with_pe(s: &mut ShellModel, number: &str) {
    card(s, number);
    done(s, "part.pin", json!({"add": true, "name": "PE"}));
}

/// A PLC input card of four channels with its supply pins.
fn card(s: &mut ShellModel, number: &str) {
    done(s, "parts.new", json!({"start": "module"}));
    fields(
        s,
        &[
            ("manufacturer", "Example"),
            ("part_number", number),
            ("plc.kind", "di"),
            ("plc.count", "4"),
            ("plc.pin_of", "{n+1}"),
            ("plc.l_plus", "L+"),
            ("plc.m", "M"),
        ],
    );
}

/// A part drawn with a symbol he drew in Parts (a contact of two pins), made for that symbol.
fn drawn_with_a_symbol(s: &mut ShellModel, number: &str) {
    done(s, "parts.open", json!({}));
    done(s, "parts.new_symbol", json!({}));
    fields(s, &[("symbol.name", &format!("Contact of {number}"))]);
    done(
        s,
        "symbol.draw",
        json!({"tool": "line", "x": 0, "y": 0, "x2": 0, "y2": 8}),
    );
    for (y, d) in [(0, "1"), (8, "2")] {
        done(s, "symbol.cp", json!({"x": 0, "y": y, "designation": d}));
    }
    done(s, "parts.save", json!({}));
    let address = s.settings().symbols_recent.first().cloned().expect("saved");
    done(s, "parts.back", json!({"discard": true}));
    done(s, "parts.new", json!({"symbol": address}));
    fields(s, &[("manufacturer", "Example"), ("part_number", number)]);
}

/// A way to make a part on the open project: a start and its fields, under a part number.
type Make = fn(&mut ShellModel, &str);

#[test]
fn every_way_a_part_is_drawn_is_saved_as_shown_and_placed() {
    let tmp = Tmp::new("parts-saved-as-shown");
    let mut s = project(&tmp);
    let ways: [(&str, Make); 5] = [
        ("BOX", a_box),
        ("PCS", pieces),
        ("CARD", card),
        ("CARDPE", card_with_pe),
        ("SYM", drawn_with_a_symbol),
    ];
    let mut folio = 101;
    for (name, make) in ways {
        for with_port in [false, true] {
            let number = format!("{name}-{}", if with_port { "PN" } else { "1" });
            make(&mut s, &number);
            if with_port {
                port(&mut s);
            }
            saved_and_placed(&mut s, &number, with_port, folio);
            folio += 2;
        }
    }
}

/// The sheet of the part open in Parts as the text interface describes it, but for who the part is (its number and
/// maker, its variants' numbers, and the lack of them that Make my own leaves), where it comes from and where it lives:
/// what Make my own must show of the part it copies.
fn sheet_lines(s: &ShellModel) -> Vec<String> {
    let text = ew_viewmodel::describe::describe(s);
    let lines: Vec<&str> = text.lines().collect();
    let from = lines
        .iter()
        .position(|l| l.starts_with("  open "))
        .expect("an open part");
    let to = lines
        .iter()
        .position(|l| l.starts_with("  source "))
        .expect("where it comes from");
    lines[from + 1..to]
        .iter()
        .filter(|l| !l.starts_with("  field \"Part number\"") && !l.starts_with("  field \"Manufacturer\""))
        .filter(|l| {
            **l != "  lacks \"Without manufacturer and part number, the part cannot be identified in the parts list.\""
        })
        // A variant without its number, which stands between its name and its order number, and without its description,
        // its last cell.
        .map(
            |l| match (l.split_once(" part_number "), l.split_once(" order_number ")) {
                (Some((variant, _)), Some((_, rest))) if l.starts_with("  variants ") => {
                    let rest = rest
                        .split_once(" description ")
                        .map_or(rest, |(before, _)| before);
                    format!("{variant} order_number {rest}")
                }
                _ => (*l).to_owned(),
            },
        )
        .collect()
}

/// Make my own shows everything the part has (doc 07 §5.4): of every part of the starter content, the sheet of the copy
/// says what the part's own sheet says (its groups, rows, tables, technical data, sections, functions and pins), but for
/// who it is and where it comes from; Save keeps it (ew-api's make_my_own_carries_everything_the_part_has).
#[test]
fn make_my_own_shows_everything_the_part_has() {
    let tmp = Tmp::new("parts-own-shows-all");
    let mut s = project(&tmp);
    let starter = ew_viewmodel::ew_api::Session::new_project(
        ew_viewmodel::ew_api::ProjectTemplate::Builtin,
        ew_viewmodel::ew_api::NewProjectKind::Schematic,
        ew_viewmodel::ew_api::SessionOptions::default(),
    )
    .expect("a project with the starter content");
    // One part of each kind and each set of members it stores (its functions, pins, technical data, accessories,
    // symbols…), as its stored form says.
    let mut shapes = std::collections::BTreeSet::new();
    for c in starter.library_parts() {
        let stored = serde_json::to_value(&c.item).expect("a part has a JSON form");
        let members: Vec<String> = stored.as_object().expect("an object").keys().cloned().collect();
        if !shapes.insert((stored["kind"].to_string(), members)) {
            continue;
        }
        let number = c.item.part_number.as_str();
        let part = format!("lib:{}/{}", c.library_id.as_uuid(), c.item_id.as_uuid());
        done(&mut s, "parts.open", json!({ "part": part }));
        let shown = sheet_lines(&s);
        done(&mut s, "parts.own", json!({}));
        assert_eq!(sheet_lines(&s), shown, "Make my own of {number}");
        done(&mut s, "parts.discard", json!({}));
    }
}
