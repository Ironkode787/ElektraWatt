// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A terminal part of three levels of one's own (its clamps 1-2, 3-4, 5-6) is placed as one terminal of three levels
//! whichever way it comes onto the page (doc 08 §6.3): Terminal…, whose Levels shows the part's and offers nothing the
//! part cannot be, and the Device browser.

use crate::common::{Tmp, cursor, done, grid_point, tables};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::{Dialog, Mode, ShellModel};
use serde_json::json;

/// A project with page 101 and a strip, and the terminal part EX-TB-3L of three levels made in Parts.
fn project(tmp: &Tmp) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    crate::common::make_project(&mut s, &tmp.0.join("p.ew"), &[("101", "multi_line", "Control")]);
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "EX-TB-3L"),
        ("levels", "3"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "strip.new", json!({"letter": "X"}));
    s
}

/// The terminals drawn on the page, each as its device and the pin names its symbols show, sorted.
fn terminals(s: &ShellModel) -> Vec<(String, Vec<String>)> {
    let t = tables(s);
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for r in t.reps.iter().filter(|r| r.terminal) {
        let device = r.device.map(|d| d.to_string()).unwrap_or_default();
        let pins: Vec<String> = t
            .cps
            .iter()
            .filter(|c| c.rep == r.id)
            .map(|c| c.label.rsplit(':').next().unwrap_or_default().to_owned())
            .collect();
        match out.iter_mut().find(|(d, _)| *d == device) {
            Some((_, all)) => all.extend(pins),
            None => out.push((device, pins)),
        }
    }
    for (_, pins) in &mut out {
        pins.sort();
    }
    out
}

/// Terminal…'s Levels as the form offers it: its value and its choices.
fn levels_field(s: &ShellModel) -> (String, Vec<String>) {
    let Some(Dialog::Form(f)) = s.dialog() else {
        panic!("Terminal… is open: {:?}", s.dialog())
    };
    let field = f.fields.iter().find(|f| f.name == "levels").expect("Levels");
    (
        field.value.clone(),
        field.options.iter().map(|(v, _)| v.clone()).collect(),
    )
}

#[test]
fn a_terminal_of_three_levels_is_one_terminal_from_terminal_form_as_from_the_browser() {
    let tmp = Tmp::new("terminal-levels-every-way");
    let mut s = project(&tmp);
    // Terminal…: the part chosen, Levels follows it.
    done(&mut s, "tool.place_terminal", json!({}));
    let part = {
        let Some(Dialog::Form(f)) = s.dialog() else {
            panic!("Terminal… is open: {:?}", s.dialog())
        };
        let field = f.fields.iter().find(|f| f.name == "part").expect("Part");
        (field.options.iter())
            .find(|(_, words)| words.starts_with("EX-TB-3L"))
            .map(|(v, _)| v.clone())
            .expect("the part offered")
    };
    s.set_form_field("part", &part);
    assert_eq!(levels_field(&s), ("3".to_owned(), vec!["3".to_owned()]));
    done(&mut s, "ui.dismiss", json!({}));
    done(
        &mut s,
        "tool.place_terminal",
        json!({"part": "EX-TB-3L", "count": "1"}),
    );
    let p = grid_point(&s, (10, 20));
    cursor(&mut s, p);
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    // Its three levels numbered on from the strip's next number, each with its clamps a and b (doc 08 §6.3).
    let names: Vec<String> = ["1/a", "1/b", "2/a", "2/b", "3/a", "3/b"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        terminals(&s)
            .into_iter()
            .map(|(_, pins)| pins)
            .collect::<Vec<_>>(),
        vec![names.clone()],
        "one terminal of three levels"
    );
    // The Device browser: the same.
    done(&mut s, "tool.place_part", json!({}));
    done(&mut s, "picker.filter", json!({"text": "EX-TB-3L"}));
    done(&mut s, "picker.choose", json!({}));
    done(&mut s, "picker.choose", json!({}));
    let p = grid_point(&s, (40, 20));
    cursor(&mut s, p);
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(
        terminals(&s)
            .into_iter()
            .map(|(_, pins)| pins)
            .collect::<Vec<_>>(),
        vec![
            names,
            ["4/a", "4/b", "5/a", "5/b", "6/a", "6/b"]
                .map(String::from)
                .to_vec()
        ],
        "the next block numbered on after the first's levels"
    );
    // Placing stored nothing in the part: Wired at stays "From the drawing", the edge the drawing gives shown beside it.
    done(&mut s, "parts.open", json!({"part": "EX-TB-3L"}));
    let sheet = &s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the part")
        .sheet;
    let table = sheet.table("cp_pattern").expect("Connection points");
    let face = table
        .columns
        .iter()
        .position(|(c, _)| *c == "face")
        .expect("Wired at");
    assert!(table.rows.iter().all(|r| r[face].is_empty()), "no edge stored");
    assert!(
        sheet.drawn_faces.iter().any(|f| !f.is_empty()),
        "the drawing's edge, derived"
    );
}
