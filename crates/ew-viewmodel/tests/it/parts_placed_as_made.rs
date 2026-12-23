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
pub(crate) fn project(tmp: &Tmp) -> ShellModel {
    project_in(tmp, Mode::Headless)
}

/// [`project`] in `mode` (the window's dialogs ask in `Mode::Gui`).
pub(crate) fn project_in(tmp: &Tmp, mode: Mode) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(mode, tmp.config().with_libraries(Some(mine)));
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
    /// Whether it is drawn on a page by the ways of a page (a station is drawn from its view), on a fluid page (a
    /// pneumatic part), and whether on a bus page.
    drawn: bool,
    fluid: bool,
    ports: bool,
    /// Whether it is placed on a rail or a surface of the cabinet by itself.
    placed: bool,
    /// Whether it heads a station, set up in the PLC station view.
    station: bool,
    /// The technical values typed, by key, as Properties must read them.
    tech: Vec<(String, String)>,
}

/// The open sheet.
fn sheet(s: &ShellModel) -> &ew_api::PartSheet {
    &s.parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("a sheet open")
        .sheet
}

pub(crate) fn field(s: &mut ShellModel, field: &str, value: &str) {
    done(s, "parts.field", json!({"field": field, "value": value}));
}

/// Makes the part `number` of start `start` with what On the schematic asks of it: a terminal's three levels, a
/// device's two pieces, a card's channels and supply with a PE of its own, a box's two pins; then Save.
fn make(s: &mut ShellModel, start: &str, number: &str, sizes: &[(&str, String)]) -> Made {
    done(s, "parts.new", json!({"start": start}));
    field(s, "manufacturer", "Walk");
    field(s, "part_number", number);
    // The rows of its place in the cabinet that its kind has.
    for (path, text) in sizes {
        if sheet(s).shows(path) {
            field(s, path, text);
        }
    }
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
        // A contactor's coil and main pole on a schematic page; a pneumatic part's first two pieces with pins.
        let kinds: Vec<String> = if ew_api::part_fields::Has::Fluid.holds(sheet(s).read(), &sheet(s).fndefs) {
            (ew_api::part_pieces::piece_kinds().into_iter())
                .map(|k| k.key.to_owned())
                .filter(|k| !ew_api::part_pieces::piece_pins(k).is_empty())
                .take(2)
                .collect()
        } else {
            vec!["ew.fn.coil".into(), ew_api::part_pieces::MAIN_POLE.into()]
        };
        for (i, what) in kinds.iter().enumerate() {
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
        // A station's head takes cards.
        if sheet(s).plc.role == "station" {
            field(s, "plc.max_modules", "8");
        }
    } else if boxed {
        for name in ["W1", "W2"] {
            done(s, "part.pin", json!({"add": true, "name": name}));
        }
    }
    // A technical value of its kind, typed in its unit.
    let tech: Vec<(String, String)> = (sheet(s).tech_rows().into_iter())
        .filter_map(|(k, _)| Some((ew_api::unit_of(&format!("tech:{k}"))?, k)))
        .take(1)
        .map(|(unit, k)| (k, format!("7 {unit}")))
        .collect();
    for (k, v) in &tech {
        field(s, &format!("tech:{k}"), v);
    }
    let d = sheet(s);
    let station = d.plc.role == "station";
    let made = Made {
        pins: d.pins.iter().map(|p| p.name.clone()).collect(),
        pieces,
        levels: if levels { d.levels.len() } else { 0 },
        drawn: ew_api::part_fields::Has::Drawn.holds(d.read(), &d.fndefs) && !station,
        placed: ew_api::part_fields::Has::Placed.holds(d.read(), &d.fndefs),
        station,
        fluid: ew_api::part_fields::Has::Fluid.holds(d.read(), &d.fndefs),
        ports: s.part_bus_symbol(d).is_some(),
        tech,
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

/// Properties of the one device placed (`laid`, its symbols) read the technical values its part was made with.
fn properties(s: &mut ShellModel, m: &Made, laid: &[String], label: &str, found: &mut Vec<String>) {
    done(s, "select.set", json!({"ids": laid}));
    let Some(sheet) = s.property_grid().sheet().cloned() else {
        found.push(format!("{label}: Properties shows no sheet"));
        return;
    };
    let rows: Vec<String> = (sheet.sections.iter())
        .flat_map(|x| &x.rows)
        .map(|r| format!("{} {:?}", r.path, r.value))
        .collect();
    for (key, text) in &m.tech {
        let number = text.split(' ').next().unwrap_or_default();
        if !rows
            .iter()
            .any(|r| r.contains(key.as_str()) && r.contains(number))
        {
            found.push(format!("{label}: Properties does not read {key} {text}"));
        }
    }
    done(s, "select.set", json!({"ids": []}));
}

#[test]
fn every_kind_of_part_is_placed_as_it_was_made() {
    let tmp = Tmp::new("parts-placed-as-made");
    let mut s = project(&tmp);
    let mut found: Vec<String> = Vec::new();
    for (n, start) in ew_api::parts::STARTS.iter().enumerate() {
        let number = format!("PLACED-{n}");
        let m = make(&mut s, start.name, &number, &[]);
        let folio = 101 + 2 * n;
        done(
            &mut s,
            "command.run",
            json!({"cmd": "page.create", "params": {
                "number": folio, "title": "Control", "kind": if m.fluid { "fluid" } else { "multi_line" },
                "grid": {"num": 4_000_000, "den": 1},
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
            // The second way clicks near the drawing area's right edge: a box there moves inside it with every pin.
            let x = if i == 1 { 90 } else { 10 };
            let k = (x, 8 + 16 * i64::try_from(i).unwrap_or(0));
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
            if i == 0 {
                properties(
                    &mut s,
                    &m,
                    &laid,
                    &format!("{number} ({})", start.name),
                    &mut found,
                );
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

/// What a maker's file says of a part drawn as `pieces` (each its function and its pins) with the pins `pins`: `form`
/// 0 each piece by its function, 1 with the maker's own numbers for its pins, 2 the pieces that have no pin and each
/// other pin as a device connection (as a sensor's wires come), 3 a function no table knows with every pin. The rows
/// of the test's own function table number the functions as `functions` lists them.
fn file_of(form: usize, pieces: &[(String, Vec<String>)], pins: &[String], functions: &[String]) -> String {
    let template = |pins: &[String], code: &str| {
        let named = pins.join("&#10;");
        format!(r#"<functiontemplate connectionDesignation="{named}" functiondefinition="{code}"/>"#)
    };
    let code = |key: &String| {
        let n = functions
            .iter()
            .position(|f| f == key)
            .expect("a row of the table");
        format!("7000.1.{}", n + 1)
    };
    let mut number = 0;
    let mut numbered = |pins: &[String]| -> Vec<String> {
        (pins.iter().map(|_| {
            number += 1;
            number.to_string()
        }))
        .collect()
    };
    match form {
        0 => (pieces.iter().map(|(key, pins)| template(pins, &code(key)))).collect(),
        1 => (pieces
            .iter()
            .map(|(key, pins)| template(&numbered(pins), &code(key))))
        .collect(),
        2 => {
            let marks = pieces.iter().filter(|(_, pins)| pins.is_empty());
            let marks = marks.map(|(key, _)| template(&[], &code(key)));
            marks
                .chain(pins.iter().map(|p| template(std::slice::from_ref(p), "1302.1.1")))
                .collect()
        }
        _ => template(pins, "9999.9.9"),
    }
}

/// Doc 14 §5.2.1 rule 12, for every start: a part saved as its card begins it, with a maker and a number alone, and
/// then read from its maker's file, however much of its pieces the file knows ([`file_of`]), is what it was: What
/// changes names no piece, and every page it is placed on draws the pins of its twin that no file was read for.
#[test]
fn a_part_as_its_card_begins_it_is_drawn_the_same_after_its_maker_s_file() {
    const FORMS: usize = 4;
    let tmp = Tmp::new("parts-placed-after-file");
    let imports = tmp.0.join("config").join("imports");
    let mut functions: Vec<String> = (ew_api::parts::STARTS.iter())
        .flat_map(|x| x.first.iter().map(|k| (*k).to_owned()))
        .collect();
    functions.sort();
    functions.dedup();
    let rows: Vec<String> = (functions.iter().enumerate())
        .map(|(n, f)| {
            format!(
                "[[map]]\ncategory = \"7000\"\ngroup = \"1\"\nid = \"{}\"\nfndef = \"{f}\"\n",
                n + 1
            )
        })
        .collect();
    std::fs::create_dir_all(&imports).unwrap();
    std::fs::write(imports.join("fndef-map.toml"), rows.join("\n")).unwrap();
    // Each start's part once per form and once more, its twin.
    let tiers = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let options = ew_api::SessionOptions {
        libraries: Some(tiers),
        ..Default::default()
    };
    let mut mine = ew_api::Session::libraries_only(options, None);
    let mut file = String::new();
    let mut sheets: Vec<ew_api::PartSheet> = Vec::new();
    for (n, start) in ew_api::parts::STARTS.iter().enumerate() {
        for form in 0..=FORMS {
            let number = format!("FILE-{n}-{form}");
            let mut d = mine.start_sheet(start).expect(start.name);
            for (field, value) in [("manufacturer", "Walk"), ("part_number", &number)] {
                mine.set_draft_field(&mut d, field, value).unwrap();
            }
            if form < FORMS {
                let pieces: Vec<(String, Vec<String>)> = (d.pieces.iter().enumerate())
                    .map(|(i, p)| (p.what.clone(), d.piece_standards(i)))
                    .collect();
                let mut pins: Vec<String> = d.pins.iter().map(|p| p.name.clone()).collect();
                pins.extend(pieces.iter().flat_map(|(_, p)| p.iter().cloned()));
                let said = file_of(form, &pieces, &pins, &functions);
                file += &format!(
                    r#"<part P_ARTICLE_PARTNR="{number}" P_ARTICLE_MANUFACTURER="Walk" P_ARTICLE_DESCR1="As the maker has it">{said}</part>"#
                );
            }
            mine.new_part_in_my_parts(&d).expect(start.name);
            sheets.push(d);
        }
    }
    drop(mine);
    let mut s = project(&tmp);
    let path = tmp.0.join("walk.xml");
    std::fs::write(&path, format!("<partsmanagement>{file}</partsmanagement>")).unwrap();
    done(&mut s, "parts.import", json!({"path": path.to_string_lossy()}));
    s.wait_jobs();
    let set = s.import_set().and_then(|i| i.set.clone()).expect("the set");
    let said = |n: &str| (set.import.report.entries.iter()).any(|e| format!("{:?}", e.say).contains(n));
    assert!(
        said("9999.9.9") && !said("7000.1"),
        "the test's own table is read"
    );
    let mut found: Vec<String> = Vec::new();
    assert_eq!(
        set.counts().1,
        FORMS * ew_api::parts::STARTS.len(),
        "each part of the file changes one of his"
    );
    for row in &set.rows {
        for (what, old, new) in ew_viewmodel::shell::parts::row_changes(row) {
            if !["Description", "Licence", "Under the source's terms"].contains(&what.as_str()) {
                found.push(format!("{}: {what}: {old} \u{2192} {new}", row.number));
            }
        }
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    for (n, start) in ew_api::parts::STARTS.iter().enumerate() {
        for (k, kind) in ["fluid", "multi_line"].into_iter().enumerate() {
            let d = &sheets[n * (FORMS + 1)];
            let fluid = ew_api::part_fields::Has::Fluid.holds(d.read(), &d.fndefs);
            // A station's head is drawn from its view.
            if d.plc.role == "station" || kind == "fluid" && !fluid {
                continue;
            }
            let folio = 1001 + 2 * n + k;
            done(
                &mut s,
                "command.run",
                json!({"cmd": "page.create", "params": {
                    "number": folio, "title": "Walk", "kind": kind, "grid": {"num": 4_000_000, "den": 1},
                }}),
            );
            done(&mut s, "page.goto", json!({"folio": folio.to_string()}));
            let level = d.drawn_as_levels();
            if level {
                done(&mut s, "strip.new", json!({"letter": "X"}));
            }
            let mut drawn = |form: usize| -> Result<Vec<String>, String> {
                let number = format!("FILE-{n}-{form}");
                let before = reps(&s);
                let at = (10 + 30 * (form as i64 % 3), 8 + 24 * (form as i64 / 3));
                place(&mut s, "the Device browser", &number, at, level)
                    .map(|()| {
                        // A strip numbers its terminals on: its clamps by their letters.
                        let pins = laid_pins(&s, &before).1.into_iter();
                        pins.map(|p| p.rsplit('/').next().unwrap_or_default().to_owned())
                            .collect()
                    })
                    .map_err(|why| why.replace(&number, "the part"))
            };
            let twin = drawn(FORMS);
            for form in 0..FORMS {
                let is = drawn(form);
                if is != twin {
                    found.push(format!(
                        "{} read from file {form} on a {kind} page: {is:?}, its twin {twin:?}",
                        start.name
                    ));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "{} findings:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// A station of one's own set up in the PLC station view, for every start that heads a station, with a card of one's
/// own (channels, supply and a pin added by hand): the card drawn on its page from there draws every pin.
#[test]
fn a_station_of_ones_own_draws_its_card_with_every_pin() {
    let tmp = Tmp::new("parts-placed-station");
    let mut s = project(&tmp);
    let card = make(&mut s, "module", "CARD-1", &[]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Control"}),
    );
    let mut found: Vec<String> = Vec::new();
    for (n, start) in ew_api::parts::STARTS.iter().enumerate() {
        let number = format!("HEAD-{n}");
        let head = make(&mut s, start.name, &number, &[]);
        if !head.station {
            continue;
        }
        done(&mut s, "page.goto", json!({"folio": "101"}));
        for (action, params) in [
            ("plc.new_station", json!({})),
            ("plc.rack_set", json!({"head": number})),
            ("plc.rack_add", json!({"part": "CARD-1"})),
            ("plc.rack_create", json!({})),
            // The card after the head, wherever the head's rack numbers it.
            ("plc.rack_select", json!({"head": true})),
            ("plc.rack_select", json!({"step": 1})),
        ] {
            let out = s.dispatch(action, &params);
            if out != Outcome::Done {
                found.push(format!("{number} ({}): {action}: {out:?}", start.name));
            }
        }
        let before = reps(&s);
        let out = s.dispatch("plc.module_draw", &json!({"folio": "101"}));
        if out != Outcome::Done {
            found.push(format!("{number} ({}): plc.module_draw: {out:?}", start.name));
            continue;
        }
        if s.station_tab().is_some() {
            done(&mut s, "ui.dismiss", json!({}));
        }
        done(&mut s, "page.goto", json!({"folio": "101"}));
        let (_, pins) = laid_pins(&s, &before);
        if !as_made(&card, &pins) {
            found.push(format!(
                "{number} ({}): its card drawn with {pins:?}, made with {:?}",
                start.name, card.pins
            ));
        }
    }
    assert!(
        found.is_empty(),
        "{} findings:
{}",
        found.len(),
        found.join(
            "
"
        )
    );
}

/// Every part with a place by itself in the cabinet (the declaration's `Has::Placed`) drawn on a schematic page and
/// given its size in the window, and a cabinet of one's own with its plate: the cabinet comes on a layout page as his
/// with its plate's size, and Auto-fill rail places each device in its part's size.
#[test]
fn every_part_with_a_place_in_the_cabinet_is_placed_in_its_size() {
    let tmp = Tmp::new("parts-placed-layout");
    let mut s = project_in(&tmp, Mode::Gui);
    let mut found: Vec<String> = Vec::new();
    done(&mut s, "parts.new", json!({"start": "enclosure"}));
    for (f, v) in [
        ("manufacturer", "Walk"),
        ("part_number", "LAY-CAB"),
        ("sections.enclosure.width", "800"),
        ("sections.enclosure.height", "1000"),
        ("sections.enclosure.depth", "300"),
    ] {
        field(&mut s, f, v);
    }
    done(
        &mut s,
        "parts.new",
        json!({"start": "plate", "for_field": "sections.enclosure.plate"}),
    );
    for (f, v) in [
        ("manufacturer", "Walk"),
        ("part_number", "LAY-CAB-MP"),
        ("sections.mounting_plate.width", "760"),
        ("sections.mounting_plate.height", "960"),
    ] {
        field(&mut s, f, v);
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Control"}),
    );
    let rail = ew_api::mount_words()
        .into_iter()
        .find(|w| w.contains("35"))
        .expect("a 35 mm rail's mounting");
    // (device, width in mm) of each part placed.
    let mut devices: Vec<(String, i64, String)> = Vec::new();
    for (n, start) in ew_api::parts::STARTS.iter().enumerate() {
        let number = format!("LAY-{n}");
        let width = 20 + i64::try_from(n).unwrap_or(0);
        let sizes = [
            ("mech.width", width.to_string()),
            ("mech.height", "60".to_owned()),
            ("mech.depth", "70".to_owned()),
            ("mech.mount_kind", rail.clone()),
        ];
        let m = make(&mut s, start.name, &number, &sizes);
        if !(m.placed && m.drawn && !m.fluid) || m.levels > 0 {
            continue;
        }
        done(&mut s, "page.goto", json!({"folio": "101"}));
        let before = reps(&s);
        let k = (
            10 + 22 * i64::try_from(devices.len() % 4).unwrap_or(0),
            8 + 16 * i64::try_from(devices.len() / 4).unwrap_or(0),
        );
        if let Err(why) = place(&mut s, "the Device browser", &number, k, false) {
            found.push(format!("{number} ({}): {why}", start.name));
            continue;
        }
        let t = tables(&s);
        if let Some(d) = (t.reps.iter())
            .find(|r| !before.contains(&r.id.to_string()))
            .and_then(|r| r.device)
        {
            devices.push((d.to_string(), width, format!("{number} ({})", start.name)));
        }
    }
    done(
        &mut s,
        "page.new",
        json!({"folio": "301", "type": "panel_layout", "title": "Layout"}),
    );
    done(&mut s, "page.goto", json!({"folio": "301"}));
    done(&mut s, "layout.enclosure_new", json!({}));
    let part = crate::common::form(&s)
        .fields
        .iter()
        .find(|f| f.name == "part")
        .and_then(|f| {
            f.options
                .iter()
                .find(|(_, w)| w.starts_with("LAY-CAB"))
                .map(|(v, _)| v.clone())
        })
        .expect("his cabinet offered");
    s.set_form_field("part", &part);
    assert_eq!(s.submit_form(), Outcome::Done, "his cabinet drawn on 301");
    let t = s.panel_tables().expect("the plate on 301");
    let xs: Vec<i64> = t.usable.iter().map(|p| p.0).collect();
    let plate = xs.iter().max().unwrap_or(&0) - xs.iter().min().unwrap_or(&0);
    if plate != 760_000_000 {
        found.push(format!("his cabinet's plate is {plate} nm wide, made 760 mm"));
    }
    // A rail across the plate, filled with the devices.
    let click_mm = |s: &mut ShellModel, u: i128, v: i128| {
        let t = s.panel_tables().expect("the plate");
        let p = s
            .canvas()
            .unwrap()
            .page()
            .snapper
            .page_to_sheet(t.to_page((u * 1_000_000, v * 1_000_000)));
        cursor(s, p);
        done(s, "canvas.activate", json!({}));
    };
    done(&mut s, "tool.rail_draw", json!({}));
    click_mm(&mut s, 20, 300);
    click_mm(&mut s, 740, 300);
    done(&mut s, "tool.finish", json!({}));
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "layout.auto_fill_rail", json!({}));
    assert_eq!(s.submit_form(), Outcome::Done, "Fill");
    let t = s.panel_tables().expect("the plate");
    for (device, width, label) in &devices {
        match t.placements.iter().find(|p| p.device.to_string() == *device) {
            None => found.push(format!("{label}: not placed by Auto-fill rail")),
            Some(p) => {
                let (w, h) = (p.footprint.width().0, p.footprint.height().0);
                let along = if p.pose.2 % 2 == 0 { w } else { h };
                if along != *width * 1_000_000 {
                    found.push(format!("{label}: placed {along} nm wide, made {width} mm"));
                }
            }
        }
    }
    assert!(!devices.is_empty(), "parts placed in the cabinet");
    assert!(
        found.is_empty(),
        "{} findings:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// A card of one's own with more channels than one row of the drawing area takes, placed by the Place tool, the Device
/// browser and the Black box tool (doc 10 §3.6): the hint says before the click where its shares go; the click puts
/// the first share of eight channels there, and each further share on a new page of its own after this one, at the
/// same place; every pin is drawn, and one undo takes the card and its pages whole.
#[test]
fn a_card_wider_than_a_row_continues_on_pages_of_its_own() {
    let tmp = Tmp::new("parts-placed-wide-card");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "module"}));
    for (f, v) in [
        ("manufacturer", "Walk"),
        ("part_number", "WIDE-1"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
        ("plc.kind", "di"),
        ("plc.count", "32"),
    ] {
        field(&mut s, f, v);
    }
    let mut pins: Vec<String> = sheet(&s).pins.iter().map(|p| p.name.clone()).collect();
    pins.sort();
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    let folios = |s: &ShellModel| -> Vec<String> { s.page_rows().iter().map(|r| r.folio.clone()).collect() };
    for (i, way) in ["the Place tool", "the Device browser", "the Black box tool"]
        .into_iter()
        .enumerate()
    {
        let folio = (110 + 10 * i).to_string();
        done(
            &mut s,
            "page.new",
            json!({"folio": folio, "type": "multi_line", "title": "Control"}),
        );
        done(&mut s, "page.goto", json!({"folio": folio}));
        let (pages, before) = (folios(&s), reps(&s));
        // The hint before the click: the first share here, the rest on three new pages after this one.
        let hint = if way == "the Black box tool" {
            done(&mut s, "tool.black_box", json!({"part": "WIDE-1", "template": 0}));
            let p = grid_point(&s, (10, 8));
            cursor(&mut s, p);
            let hint = ew_viewmodel::command_bar::hud(&s).prompt;
            done(&mut s, "canvas.activate", json!({}));
            let p = grid_point(&s, (26, 18));
            cursor(&mut s, p);
            done(&mut s, "canvas.activate", json!({}));
            done(&mut s, "tool.select", json!({}));
            hint
        } else {
            place(&mut s, way, "WIDE-1", (10, 8), false).unwrap_or_else(|why| panic!("{way}: {why}"));
            String::new()
        };
        if way == "the Black box tool" {
            assert!(
                hint.contains(" here, ") && hint.contains(&format!("on 3 new pages after {folio}.")),
                "{way}: the hint names the pages: {hint}"
            );
        }
        let (laid, mut drawn) = laid_pins(&s, &before);
        assert_eq!(laid.len(), 1, "{way}: one box on the page placed on: {laid:?}");
        let at = |s: &ShellModel, rep: &str| {
            (tables(s).reps.iter())
                .find(|r| r.id.to_string() == rep)
                .map(|r| r.pos)
        };
        let here = at(&s, &laid[0]);
        let made: Vec<String> = folios(&s).into_iter().filter(|f| !pages.contains(f)).collect();
        assert_eq!(made.len(), 3, "{way}: a page for each further share: {made:?}");
        for f in &made {
            done(&mut s, "page.goto", json!({"folio": f}));
            let (boxes, more) = laid_pins(&s, &[]);
            assert_eq!(boxes.len(), 1, "{way}: one share on {f}");
            assert_eq!(
                at(&s, &boxes[0]),
                here,
                "{way}: at the first share's place on {f}"
            );
            drawn.extend(more);
        }
        drawn.sort();
        drawn.dedup();
        assert_eq!(drawn, pins, "{way}: every pin drawn");
        done(&mut s, "page.goto", json!({"folio": folio}));
        done(&mut s, "edit.undo", json!({}));
        assert_eq!(reps(&s), before, "{way}: one undo takes the card whole");
        assert_eq!(folios(&s), pages, "{way}: and its pages");
    }
}

/// The Place tool's hint pill over a page names where a card wider than the page goes before the click (doc 10 §3.6):
/// its first share here, the rest on new pages after this one.
#[test]
fn the_place_tools_hint_says_where_a_wide_cards_shares_go() {
    let tmp = Tmp::new("parts-placed-wide-card-hint");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "module"}));
    for (f, v) in [
        ("manufacturer", "Walk"),
        ("part_number", "WIDE-16"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
        ("plc.kind", "do"),
        ("plc.count", "16"),
    ] {
        field(&mut s, f, v);
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(
        &mut s,
        "page.new",
        json!({"folio": "104", "type": "multi_line", "title": "Control"}),
    );
    done(&mut s, "page.goto", json!({"folio": "104"}));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "WIDE-16"}));
    let p = grid_point(&s, (10, 8));
    cursor(&mut s, p);
    let hint = ew_viewmodel::command_bar::hud(&s).prompt;
    assert!(
        hint.contains(" here, ") && hint.contains("on a new page after 104."),
        "{hint}"
    );
}
