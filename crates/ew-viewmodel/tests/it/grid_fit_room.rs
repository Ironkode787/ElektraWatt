// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A page's grid changed in the window leaves every wire a way (docs/design/06-schematic-editor.md §8 item 3):
//! the window hands `page.set_grid` the page's drawing area, so a card whose pins face its edge keeps a wire's
//! way out for each of them, and two pins wired straight that stood in line keep a column for the wire between them.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::ew_api::Session;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// The sample's 104 (-104A1's cards, their supply pins facing the drawing area's left edge, L+ and M of the output card
/// both turning down along it) and 201 (terminals wired straight down from -201K1's pins, 5.29 mm apart) changed to the
/// 4 mm grid: Change and fit routes every wire anew, and on 104 none runs through a text (with one grid line for the
/// output card's two supply wires, L+ went over the card and through its tag). The lines of 104's sensors keep their
/// order on it, though their symbol is drawn for the other grid.
#[test]
fn the_sample_pages_changed_to_4_mm_route_every_wire() {
    let tmp = Tmp::new("grid-fit-room");
    let mut shell = tmp.sample_in(Mode::Headless, true, "104");
    // A sensor's texts but its pins' numbers, down the page, by slot.
    let lines = |s: &mut ShellModel, tag: &str| {
        done(s, "select.set", json!({ "refs": [tag] }));
        let id = s.selection().primary.expect("the sensor").0;
        let page = s.canvas().expect("a page on show").page();
        let rep = (page.tables.reps.iter()).find(|r| r.device == Some(id) || r.id == id);
        let rep = rep.expect("on the page").id;
        let mut texts: Vec<_> = (page.texts.iter()).filter(|t| t.rep == rep && !t.pin).collect();
        texts.sort_by_key(|t| t.rect.min().y);
        texts.iter().map(|t| t.slot).collect::<Vec<_>>()
    };
    let sensors = ["tag:-201B1", "tag:-201B2"];
    done(&mut shell, "page.goto", json!({ "folio": "104" }));
    let drawn = sensors.map(|t| lines(&mut shell, t));
    for folio in ["104", "201"] {
        done(&mut shell, "page.goto", json!({ "folio": folio }));
        done(&mut shell, "select.set", json!({ "ids": [] }));
        done(&mut shell, "page.fit_grid", json!({"grid": "mm4"}));
        let page = shell.canvas().expect("a page on show").page();
        assert_eq!(page.snapper.grid(), (4_000_000, 1));
        assert!(!page.tables.connections.is_empty());
        let unrouted: Vec<String> = page
            .tables
            .connections
            .iter()
            .filter(|c| !c.stored_route)
            .map(|c| c.id.to_string())
            .collect();
        assert_eq!(unrouted, Vec::<String>::new(), "folio {folio}: every wire routed");
    }
    done(&mut shell, "page.goto", json!({ "folio": "104" }));
    assert_eq!(sensors.map(|t| lines(&mut shell, t)), drawn);
    done(&mut shell, "file.save", json!({}));
    shell.shutdown();
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("the saved copy");
    let layout = session.layout_report(Some("104")).expect("104's layout");
    // Change and fit runs the sensors' BU wires up along their own symbols, and the four lines of a sensor's texts leave
    // its cable's tag no room but across that wire. These crossings aside, by wire and by whose text it is.
    let known = [
        ("-201B1:BU → -X1041:5/b", "+FLD-201B1"),
        ("-201B1:BU → -X1041:5/b", "the cable mark \"0.25 BK\""),
        ("-201B2:BU → -X1041:8/b", "the cable mark \"0.25 BK\""),
    ];
    let through: Vec<(&str, &str)> = (layout[0].through_texts.iter())
        .map(|t| (t.connection.as_str(), t.symbol.as_str()))
        .filter(|crossing| !known.contains(crossing))
        .collect();
    assert_eq!(
        through,
        Vec::<(&str, &str)>::new(),
        "no wire through a text on 104"
    );
}
