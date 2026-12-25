// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two lines of a symbol stand at least a line's height apart (docs/design/06a-texts-window.md §5.6.1), whatever the
//! page's grid, as a person meets it: a sensor placed, named and wired in the window, and a card with eight of them.

use crate::common::{Tmp, at, done, grid_point, sheet, tables};
use ew_api::Session;
use ew_api::output::Uuid;
use ew_units::Rect;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

const SENSOR: &str = "EW-GEN-PRX-1";

/// The two grids a page is drawn on, by the word New page takes.
const GRIDS: [&str; 2] = ["qet_10px", "mm4"];

/// A new project with page 101 on the grid `grid`, its wires unnumbered.
fn page_on(tmp: &Tmp, grid: &str) -> ShellModel {
    let mut s = tmp.new_project_in(Mode::Headless, &[]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Inputs", "grid": grid}),
    );
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "project.wire_numbers", json!({}));
    s
}

/// A click at the grid point `k`; `alt`: free of what stands there.
fn click(s: &mut ShellModel, k: (i64, i64), alt: bool) {
    let p = sheet(s, grid_point(s, k));
    for action in ["canvas.pointer", "canvas.press", "canvas.release"] {
        done(s, action, at(p, json!({"alt": alt})));
    }
}

/// Places a sensor with its first pin at the grid point `k` and names what it senses: its symbol.
fn sensor(s: &mut ShellModel, k: (i64, i64), alt: bool, function: &str) -> Uuid {
    let known: Vec<Uuid> = tables(s).reps.iter().map(|r| r.id).collect();
    done(s, "place.pick", json!({"part": SENSOR, "template": 0}));
    click(s, k, alt);
    done(s, "tool.select", json!({}));
    let rep = (tables(s).reps.iter())
        .map(|r| r.id)
        .find(|r| !known.contains(r))
        .expect("the sensor");
    done(s, "select.set", json!({"ids": [rep.to_string()]}));
    done(
        s,
        "props.set",
        json!({"row": "device/function_text", "value": function}),
    );
    done(s, "select.set", json!({"ids": []}));
    rep
}

/// The lines beside the body of the symbol `rep`, from the top, its pins' numbers left out.
fn lines(s: &ShellModel, rep: Uuid) -> Vec<Rect> {
    let page = s.canvas().expect("a page").page();
    let mut out: Vec<Rect> = (page.texts.iter())
        .filter(|t| t.rep == rep && !t.pin)
        .map(|t| t.rect)
        .collect();
    out.sort_by_key(|r| (r.min().y, r.min().x));
    out
}

/// Asserts that the lines stand one under the other, none begun before the one over it ends, and the block stands
/// together: no two further apart than half a step of the smaller grid.
fn assert_apart(lines: &[Rect], what: &str) {
    for w in lines.windows(2) {
        let gap = w[1].min().y.0 - w[0].max().y.0;
        assert!((0..=1_300_000).contains(&gap), "{what}: {gap} nm between {w:?}");
    }
}

/// The texts of the project that lie on another text, in the words of Check project.
fn on_texts(s: &mut ShellModel, tmp: &Tmp) -> Vec<String> {
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.0.join("new.ew"), "test").expect("the saved project");
    (session
        .check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
        .findings
        .iter())
    .filter(|f| f.rule == "EW-CORE-075")
    .map(|f| ew_api::checks::render(f, "en-GB"))
    .collect()
}

/// A sensor with its rating and its function: on either grid its lines stand apart at home, and a wire led round its
/// left side sends the tag and the lines to the right together, as far apart as they stood; the check names none.
#[test]
fn a_sensors_lines_stand_a_line_apart_at_home_and_after_a_wire() {
    for grid in GRIDS {
        let tmp = Tmp::new("symbol-lines-sensor");
        let mut s = page_on(&tmp, grid);
        let (x, y) = (30, 12);
        let foot = y + 16;
        done(&mut s, "tool.place_terminal", json!({"strip": "new"}));
        click(&mut s, (x - 4, foot), false);
        done(&mut s, "tool.select", json!({}));
        let rep = sensor(&mut s, (x, y), true, "Vessel filled");
        let home = lines(&s, rep);
        assert_eq!(home.len(), 3, "{grid}: tag, rating and function");
        assert_apart(&home, &format!("{grid}, at home"));
        assert_eq!(on_texts(&mut s, &tmp), [""; 0], "{grid}, at home");

        done(&mut s, "tool.wire", json!({}));
        for k in [(x, y), (x, y - 3), (x - 4, y - 3), (x - 4, foot - 1)] {
            click(&mut s, k, false);
        }
        done(&mut s, "tool.select", json!({}));
        assert_eq!(tables(&s).connections.len(), 1, "{grid}: the wire");
        let away = lines(&s, rep);
        let right = grid_point(&s, (x, y)).0;
        assert!(
            away.iter().all(|r| r.min().x.0 > right),
            "{grid}: right of the wire, {away:?}"
        );
        assert_apart(&away, &format!("{grid}, after the wire"));
        assert_eq!(on_texts(&mut s, &tmp), [""; 0], "{grid}, after the wire");
        s.shutdown();
    }
}

/// An input card with a sensor on each of its eight channels on the smaller grid: no line of a sensor lies on another,
/// none lies on another text, and the lines of a sensor stand beside it, left of its pins, where they are narrow enough
/// for the room between two sensors.
#[test]
fn eight_sensors_on_a_card_print_no_line_over_another() {
    let tmp = Tmp::new("symbol-lines-card");
    let mut s = page_on(&tmp, "qet_10px");
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(&mut s, "plc.rack_add", json!({"part": "EW-GEN-DI-1"}));
    done(&mut s, "plc.rack_create", json!({}));
    done(&mut s, "plc.rack_select", json!({"slot": 1}));
    done(&mut s, "plc.module_draw", json!({"folio": "101"}));
    let mut pins: Vec<(i64, i64)> = (tables(&s).cps.iter())
        .filter(|c| c.dir == Some(ew_api::geometry::Dir::Up))
        .map(|c| {
            let sn = &s.canvas().expect("a page").page().snapper;
            (sn.grid_index_of(c.at.0), sn.grid_index_of(c.at.1))
        })
        .collect();
    pins.sort_unstable();
    assert_eq!(pins.len(), 8, "eight channels");
    let functions = [
        "Vessel filled",
        "Lid closed",
        "Pump at home position",
        "Gripper open",
        "Drum turns",
        "Belt runs",
        "Part present",
        "Door shut",
    ];
    let mut narrow = Vec::new();
    for ((x, y), function) in pins.into_iter().zip(functions) {
        let rep = sensor(&mut s, (x, y - 12), false, function);
        if [
            "Vessel filled",
            "Lid closed",
            "Drum turns",
            "Belt runs",
            "Door shut",
        ]
        .contains(&function)
        {
            narrow.push((rep, grid_point(&s, (x, y)).0));
        }
    }
    for (rep, pin) in narrow {
        let own = lines(&s, rep);
        assert!(own.iter().all(|r| r.max().x.0 < pin), "{own:?} beside {pin}");
    }
    let page = s.canvas().expect("a page").page().clone();
    for r in page.tables.reps.iter() {
        let own = lines(&s, r.id);
        for (i, a) in own.iter().enumerate() {
            for b in &own[i + 1..] {
                let over = a.min().x < b.max().x
                    && b.min().x < a.max().x
                    && a.min().y < b.max().y
                    && b.min().y < a.max().y;
                assert!(!over, "{a:?} on {b:?}");
            }
        }
    }
    assert_eq!(on_texts(&mut s, &tmp), [""; 0]);
    s.shutdown();
}
