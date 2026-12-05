// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part is placed as it was made (doc 07 §5.4, doc 08 §6.3). A part of every start of the Parts place
//! ([`ew_api::parts::STARTS`]), made in the window with what On the schematic asks of it, is placed wherever its kind
//! is drawn, by every way the window places it: the Device browser, the Place tool's part, Terminal… for a terminal, a
//! paste of one placed, the Place tool on a bus page for a part with network ports. Each time the page draws it with
//! the part's pins: every pin of a box or a card, a piece's pins among the part's, a terminal's every level.

use crate::common::{Tmp, cursor, done, grid_point, tables};
use ew_viewmodel::ew_api;
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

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

/// What the walk made of a start: how the page must draw it.
struct Made {
    /// The part's pins by name.
    pins: Vec<String>,
    /// Drawn as pieces: a placed piece draws some of the pins.
    pieces: bool,
    /// A terminal's levels; 0 for a part that is no terminal.
    levels: usize,
    /// Whether it is drawn on a schematic page by the ways of a page (a station is drawn from its view, a pneumatic
    /// part on a fluid page), and whether on a bus page.
    drawn: bool,
    ports: bool,
}

/// The open sheet.
fn sheet(s: &ShellModel) -> &ew_api::PartSheet {
    &s.parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("a sheet open")
        .sheet
}

fn field(s: &mut ShellModel, field: &str, value: &str) {
    done(s, "parts.field", json!({"field": field, "value": value}));
}

/// Makes the part `number` of start `start` with what On the schematic asks of it: a terminal's three levels, a
/// device's two pieces, a card's channels and supply with a PE of its own, a box's two pins; then Save.
fn make(s: &mut ShellModel, start: &str, number: &str) -> Made {
    done(s, "parts.new", json!({"start": start}));
    field(s, "manufacturer", "Walk");
    field(s, "part_number", number);
    let d = sheet(s);
    let (levels, pieces) = (d.drawn_as_levels(), d.drawn_as_pieces());
    let card = d.pins_from() == Some(ew_api::part_box::PinsFrom::Channels);
    let boxed = !levels
        && !pieces
        && d.places_pins()
        && d.sections().contains(&ew_api::part_fields::Group::Schematic);
    if levels {
        field(s, "levels", &ew_api::part_pieces::MOST_LEVELS.to_string());
    } else if pieces {
        // A contactor's coil and main pole, drawn on a schematic page.
        for (i, what) in ["ew.fn.coil", ew_api::part_pieces::MAIN_POLE].iter().enumerate() {
            done(s, "parts.row", json!({"table": "pieces"}));
            field(s, &format!("pieces[{i}].what"), what);
            let pins: Vec<String> = (0..ew_api::part_pieces::piece_pins(what).len())
                .map(|k| format!("P{i}{k}"))
                .collect();
            field(s, &format!("pieces[{i}].pins"), &pins.join(", "));
        }
    } else if card {
        for (f, v) in [("plc.l_plus", "L+"), ("plc.m", "M")] {
            field(s, f, v);
        }
        if sheet(s).plc.count.is_empty() {
            for (f, v) in [("plc.kind", "di"), ("plc.count", "4")] {
                field(s, f, v);
            }
        }
        done(s, "part.pin", json!({"add": true, "name": "PE"}));
    } else if boxed {
        for name in ["W1", "W2"] {
            done(s, "part.pin", json!({"add": true, "name": name}));
        }
    }
    let d = sheet(s);
    let made = Made {
        pins: d.pins.iter().map(|p| p.name.clone()).collect(),
        pieces,
        levels: if levels { d.levels.len() } else { 0 },
        drawn: ew_api::part_fields::Has::Drawn.holds(d.read())
            && !ew_api::part_fields::Has::Fluid.holds(d.read())
            && d.plc.role != "station",
        ports: s.part_bus_symbol(d).is_some(),
    };
    done(s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "{number} saved: {:?}", s.dialog());
    done(s, "parts.back", json!({}));
    made
}

/// The pin names the reps laid since `before` draw (`-K1:A1` as `A1`).
fn laid_pins(s: &ShellModel, before: &[String]) -> (Vec<String>, Vec<String>) {
    let t = tables(s);
    let reps: Vec<String> = (t.reps.iter())
        .map(|r| r.id.to_string())
        .filter(|r| !before.contains(r))
        .collect();
    let mut pins: Vec<String> = (t.cps.iter())
        .filter(|c| reps.contains(&c.rep.to_string()))
        .map(|c| c.label.rsplit(':').next().unwrap_or_default().to_owned())
        .collect();
    pins.sort();
    pins.dedup();
    (reps, pins)
}

fn reps(s: &ShellModel) -> Vec<String> {
    s.canvas()
        .map(|c| c.page().tables.reps.iter().map(|r| r.id.to_string()).collect())
        .unwrap_or_default()
}

/// Whether the pins `drawn` are those of `m`: a box's or a card's every pin, a piece's among the part's, a terminal's
/// every level (`1/a`, `2/a`, … its numbers before the clamp).
fn as_made(m: &Made, drawn: &[String]) -> bool {
    if m.levels > 0 {
        let mut numbers: Vec<&str> = drawn.iter().filter_map(|p| p.split('/').next()).collect();
        numbers.dedup();
        return numbers.len() == m.levels;
    }
    if m.pieces {
        return !drawn.is_empty() && drawn.iter().all(|p| m.pins.contains(p));
    }
    let mut pins = m.pins.clone();
    pins.sort();
    pins == drawn
}

/// One way of placing part `number` at grid point `k` of the page on show: its actions, the last a click there (with
/// Alt for a terminal, which starts a strip of its own there).
fn place(s: &mut ShellModel, way: &str, number: &str, k: (i64, i64), alt: bool) -> Result<(), String> {
    let steps: Vec<(&str, Value)> = match way {
        "the Device browser" => vec![
            ("tool.place_part", json!({})),
            ("picker.filter", json!({"text": number})),
            ("picker.choose", json!({})),
        ],
        "the Place tool" => vec![("tool.place", json!({})), ("place.pick", json!({"part": number}))],
        "Terminal…" => vec![("tool.place_terminal", json!({"part": number, "count": "1"}))],
        _ => {
            let out = s.dispatch("edit.copy", &json!({}));
            if out != Outcome::Done {
                return Err(format!("edit.copy: {out:?}"));
            }
            let text = s.clipboard().text().unwrap_or_default().to_owned();
            vec![("edit.paste_clip", json!({"text": text}))]
        }
    };
    for (action, params) in steps {
        let out = s.dispatch(action, &params);
        if out != Outcome::Done {
            return Err(format!("{action}: {out:?}"));
        }
    }
    // A part of several functions is chosen by its function next, a part of one is armed at once.
    if way == "the Device browser" && s.picker().is_some() {
        let out = s.dispatch("picker.choose", &json!({}));
        if out != Outcome::Done {
            return Err(format!("picker.choose: {out:?}"));
        }
    }
    // A box drawn by two clicks takes its second.
    let before = reps(s).len();
    for k in [k, (k.0 + 16, k.1 + 10)] {
        if reps(s).len() > before {
            break;
        }
        if s.canvas().is_none() {
            return Err(format!("no page on show: {:?}", s.dialog()));
        }
        let p = grid_point(s, k);
        cursor(s, p);
        let out = s.dispatch("canvas.activate", &json!({"alt": alt}));
        if out != Outcome::Done {
            return Err(format!("canvas.activate: {out:?}"));
        }
    }
    if reps(s).len() == before {
        return Err(format!("nothing placed: {:?}", s.dialog()));
    }
    done(s, "ui.dismiss", json!({}));
    done(s, "tool.select", json!({}));
    Ok(())
}

#[test]
fn every_kind_of_part_is_placed_as_it_was_made() {
    let tmp = Tmp::new("parts-placed-as-made");
    let mut s = project(&tmp);
    let mut found: Vec<String> = Vec::new();
    for (n, start) in ew_api::parts::STARTS.iter().enumerate() {
        let number = format!("PLACED-{n}");
        let m = make(&mut s, start.name, &number);
        let folio = 101 + 2 * n;
        done(
            &mut s,
            "command.run",
            json!({"cmd": "page.create", "params": {
                "number": folio, "title": "Control", "kind": "multi_line", "grid": {"num": 4_000_000, "den": 1},
            }}),
        );
        done(
            &mut s,
            "page.new",
            json!({"folio": (folio + 1).to_string(), "type": "bus_topology", "title": "Network"}),
        );
        let mut ways: Vec<(&str, String)> = Vec::new();
        if m.drawn {
            // A terminal by its strip's ways: the Device browser and Terminal….
            let by = if m.levels > 0 {
                "Terminal…"
            } else {
                "the Place tool"
            };
            ways.extend(["the Device browser", by].map(|w| (w, folio.to_string())));
            ways.push(("a paste", folio.to_string()));
        }
        if m.ports {
            ways.push(("the Place tool", (folio + 1).to_string()));
        }
        let mut last: Vec<String> = Vec::new();
        for (i, (way, page)) in ways.into_iter().enumerate() {
            done(&mut s, "page.goto", json!({"folio": page}));
            if s.canvas().is_none() {
                found.push(format!(
                    "{number} ({}): no page {page} on show for {way}",
                    start.name
                ));
                continue;
            }
            if m.levels > 0 && i == 0 {
                done(&mut s, "strip.new", json!({"letter": "X"}));
            }
            if way == "a paste" {
                done(&mut s, "select.set", json!({"ids": last}));
            }
            let before = reps(&s);
            let k = (10, 8 + 16 * i64::try_from(i).unwrap_or(0));
            if let Err(why) = place(&mut s, way, &number, k, m.levels > 0) {
                found.push(format!("{number} ({}) by {way} on {page}: {why}", start.name));
                continue;
            }
            let (laid, pins) = laid_pins(&s, &before);
            if laid.is_empty() {
                found.push(format!(
                    "{number} ({}) by {way} on {page}: nothing placed",
                    start.name
                ));
            } else if page == folio.to_string() && !as_made(&m, &pins) {
                found.push(format!(
                    "{number} ({}) by {way} on {page}: drawn with {pins:?}, made with {:?} ({} levels)",
                    start.name, m.pins, m.levels
                ));
            }
            last = laid;
        }
    }
    assert!(
        found.is_empty(),
        "{} findings:\n{}",
        found.len(),
        found.join("\n")
    );
}
