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

/// One way of placing part `number` (with the Place tool its piece `piece`, where one is named) at grid point `k` of the page on show: its actions, the last a click there (with
/// Alt for a terminal, which starts a strip of its own there).
fn place(
    s: &mut ShellModel,
    way: &str,
    number: &str,
    piece: Option<usize>,
    k: (i64, i64),
    alt: bool,
) -> Result<(), String> {
    let steps: Vec<(&str, Value)> = match way {
        "the Device browser" => vec![
            ("tool.place_part", json!({})),
            ("picker.filter", json!({"text": number})),
            ("picker.choose", json!({})),
        ],
        "the Place tool" => {
            let mut pick = json!({"part": number});
            if let Some(n) = piece {
                pick["template"] = json!(n);
            }
            vec![("tool.place", json!({})), ("place.pick", pick)]
        }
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
            if let Err(why) = place(&mut s, way, &number, None, k, m.levels > 0) {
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

/// The edits a person makes of a card's part: as made (every piece that takes a pin names its pins; a box, a device
/// and a door get pins, so that none begins empty), then one thing more.
const EDITS: [&str; 6] = [
    "as made",
    "a piece added",
    "a piece taken out",
    "pins renamed",
    "a symbol chosen",
    "a piece left unnamed",
];

/// The shapes a maker's file has beside a part.
const SHAPES: [&str; 7] = [
    "the same pieces",
    "a piece fewer",
    "a piece more",
    "a function twice",
    "other names, as many",
    "other names, not as many",
    "no names",
];

/// A part of the walk as a person made it.
struct Walked {
    number: String,
    start: &'static str,
    /// Its pieces: each function with the names a file gives its pins.
    pieces: Vec<(String, Vec<String>)>,
    /// Its pins of no piece (a box's).
    pins: Vec<String>,
    fluid: bool,
    levels: bool,
    drawn: bool,
}

/// The sheet of start `start` with edit `edit`, and what a file says of it; `None` where the card has nothing to edit so.
fn walked(
    mine: &ew_api::Session,
    start: &'static ew_api::parts::Start,
    edit: &str,
    number: &str,
) -> Option<(ew_api::PartSheet, Walked)> {
    let mut d = mine.start_sheet(start).expect(start.name);
    let set = |d: &mut ew_api::PartSheet, field: &str, value: &str| {
        (mine.set_draft_field(d, field, value)).unwrap_or_else(|e| panic!("{number} {field}: {e:?}"));
    };
    for (field, value) in [("manufacturer", "Walk"), ("part_number", number)] {
        set(&mut d, field, value);
    }
    let fluid = ew_api::part_fields::Has::Fluid.holds(d.read(), &d.fndefs);
    let pieces = d.drawn_as_pieces();
    let added = if fluid {
        "ew.fn.check-valve"
    } else {
        "ew.fn.contact-no"
    };
    let add = |d: &mut ew_api::PartSheet, pins: &str| {
        d.add_piece();
        let i = d.pieces.len() - 1;
        set(d, &format!("pieces[{i}].what"), added);
        set(d, &format!("pieces[{i}].pins"), pins);
    };
    // A card has the pins of its channels and its supply.
    if d.pins_from() == Some(ew_api::part_box::PinsFrom::Channels) {
        for (field, value) in [
            ("plc.l_plus", "L+"),
            ("plc.m", "M"),
            ("plc.kind", "di"),
            ("plc.count", "4"),
        ] {
            if !(d.plc.role == "station" && (field == "plc.kind" || field == "plc.count")) {
                set(&mut d, field, value);
            }
        }
    }
    if d.pieces.is_empty() && d.pins_from().is_none() && d.places_pins() && !d.drawn_as_levels() {
        for name in ["L+", "M", "PE"] {
            d.add_pin(Some(name));
        }
    }
    match edit {
        "as made" | "pins renamed" => {}
        "a piece added" if pieces => add(&mut d, "C1, C2"),
        "a piece taken out" if d.pieces.len() > 1 => {
            d.remove_piece(d.pieces.len() - 1);
        }
        "a symbol chosen" if !d.pieces.is_empty() => {
            let symbols = mine.piece_symbols(&d.pieces[0].what, "en");
            let (symbol, _) = symbols.into_iter().find(|(s, _)| !s.is_empty())?;
            set(&mut d, "pieces[0].symbol", &symbol);
        }
        "a piece left unnamed" if pieces && !d.pieces.is_empty() => add(&mut d, "C1, C2"),
        _ => return None,
    }
    let renamed = edit == "pins renamed";
    for i in 0..d.pieces.len() {
        let names = d.piece_standards(i);
        let unnamed = edit == "a piece left unnamed" && i == 0;
        if names.is_empty() || unnamed || !d.pieces[i].pins.iter().all(String::is_empty) {
            continue;
        }
        let names: Vec<String> = (0..names.len())
            .map(|k| {
                if renamed {
                    format!("P{i}{k}")
                } else {
                    names[k].clone()
                }
            })
            .collect();
        set(&mut d, &format!("pieces[{i}].pins"), &names.join(", "));
    }
    if renamed && d.pieces.is_empty() && !d.pins.is_empty() && d.pins_from().is_none() {
        for idx in d.pins.iter().map(|p| p.idx).collect::<Vec<_>>() {
            d.set_pin(idx, Some(&format!("R{idx}")), None).expect("a name");
        }
    } else if renamed && d.pieces.is_empty() {
        return None;
    }
    let of = |i: usize| -> Vec<String> {
        let named: Vec<String> = d.pieces[i].named().map(str::to_owned).collect();
        if named.is_empty() {
            d.piece_standards(i)
        } else {
            named
        }
    };
    let walked = Walked {
        number: number.to_owned(),
        start: start.name,
        pieces: (d.pieces.iter().enumerate())
            .map(|(i, p)| (p.what.clone(), of(i)))
            .collect(),
        pins: d.pins.iter().map(|p| p.name.clone()).collect(),
        fluid,
        levels: d.drawn_as_levels(),
        drawn: ew_api::part_fields::Has::Drawn.holds(d.read(), &d.fndefs) && d.plc.role != "station",
    };
    Some((d, walked))
}

/// What a maker's file of shape `shape` says of part `w`; the rows of the test's own function table number the
/// functions as `functions` lists them.
fn shaped(shape: &str, w: &Walked, functions: &[String]) -> String {
    let code = |key: &str| {
        let n = functions
            .iter()
            .position(|f| f == key)
            .expect("a row of the table");
        format!("7000.1.{}", n + 1)
    };
    let template = |pins: &[String], code: &str| {
        let named = pins.join("&#10;");
        format!(r#"<functiontemplate connectionDesignation="{named}" functiondefinition="{code}"/>"#)
    };
    let mut pieces: Vec<(String, Vec<String>)> = (w.pieces.iter())
        .map(|(key, pins)| (code(key), pins.clone()))
        .collect();
    // A part that is a box: a function no table knows, with every pin.
    if pieces.is_empty() && !w.pins.is_empty() {
        pieces.push(("9999.9.9".to_owned(), w.pins.clone()));
    }
    let with_pins = pieces.iter().rposition(|(_, pins)| !pins.is_empty());
    let mut number = 0;
    match shape {
        "a piece fewer" => {
            if let Some(n) = with_pins {
                pieces.remove(n);
            }
        }
        "a piece more" => pieces.push((code("ew.fn.lamp"), vec!["Z1".into(), "Z2".into()])),
        "a function twice" => {
            if let Some(n) = with_pins {
                let (key, pins) = pieces[n].clone();
                pieces.push((key, pins.iter().map(|p| format!("{p}b")).collect()));
            }
        }
        "other names, as many" | "other names, not as many" => {
            for (_, pins) in pieces.iter_mut().filter(|(_, p)| !p.is_empty()) {
                let n = pins.len() + usize::from(shape.contains("not as many"));
                *pins = (0..n)
                    .map(|_| {
                        number += 1;
                        format!("N{number}")
                    })
                    .collect();
            }
        }
        "no names" => pieces.iter_mut().for_each(|(_, pins)| pins.clear()),
        _ => {}
    }
    let said: String = pieces.iter().map(|(code, pins)| template(pins, code)).collect();
    format!(
        r#"<part P_ARTICLE_PARTNR="{}" P_ARTICLE_MANUFACTURER="Walk" P_ARTICLE_DESCR1="As the maker has it">{said}</part>"#,
        w.number
    )
}

/// The walk's parts by number, each in its JSON form.
type Parts = std::collections::BTreeMap<String, Value>;

/// Each thing attached: the connection and its side, then the part's number, the piece of it, the pin (none: a point of
/// its function) and the index an endpoint names.
type Attached = std::collections::BTreeMap<(String, bool), (String, usize, Option<u16>, u16)>;

/// The walk's part copies of the project in `dir`, and what is attached to them.
fn in_project(dir: &std::path::Path) -> (Parts, Attached) {
    let (session, _) = ew_api::Session::open_read_only(dir, "test").expect("the project");
    let q = session.query();
    let mut parts = Parts::new();
    let mut used = std::collections::BTreeMap::new();
    for (_, c) in q
        .parts()
        .iter()
        .filter(|(_, c)| c.item.part_number.as_str().starts_with("WALK-"))
    {
        let number = c.item.part_number.to_string();
        for u in ew_api::part_store::used_pins(&q, c) {
            let piece = u.piece.unwrap_or(usize::MAX);
            used.insert((u.function, u.end), (number.clone(), piece, u.pin, u.end));
        }
        parts.insert(number, serde_json::to_value(&c.item).unwrap());
    }
    let mut attached = Attached::new();
    for (id, c) in q.connections().iter() {
        for (e, first) in [(&c.a, true), (&c.b, false)] {
            let end = serde_json::to_value(e).unwrap();
            let at = (used.iter()).find(|((f, idx), _)| end == json!({"cp": [f.to_string(), idx]}));
            let at = at.unwrap_or_else(|| panic!("connection {id} ends at no pin: {end}"));
            attached.insert((id.to_string(), first), at.1.clone());
        }
    }
    (parts, attached)
}

/// The walk's parts in My parts of `tmp`.
fn in_my_parts(tmp: &std::path::Path) -> Parts {
    let tiers = LibraryTiers::under(&tmp.join("data"), &tmp.join("cache"), Vec::new(), Vec::new());
    let options = ew_api::SessionOptions {
        libraries: Some(tiers),
        ..Default::default()
    };
    (ew_api::Session::libraries_only(options, None)
        .library_parts()
        .iter())
    .filter(|c| c.item.part_number.as_str().starts_with("WALK-"))
    .map(|c| {
        (
            c.item.part_number.to_string(),
            serde_json::to_value(&c.item).unwrap(),
        )
    })
    .collect()
}

fn list<'a>(part: &'a Value, member: &str) -> &'a [Value] {
    part[member].as_array().map_or(&[], Vec::as_slice)
}

/// Rules 5 and 9: what of the person's part `was` is not in `is`, laid from a file: each piece in its place with its
/// function, its symbol, its tick and its pins, each pin at its index with its name and what is typed on it. A box may
/// have more pins; a piece without names may have them.
fn kept(was: &Value, is: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let now = list(is, "function_template");
    for (k, a) in list(was, "function_template").iter().enumerate() {
        let Some(b) = now.get(k) else {
            out.push(format!("piece {k} went"));
            continue;
        };
        for m in ["fndef", "symbol", "main"] {
            if a[m] != b[m] {
                out.push(format!("piece {k}: {m} {} is {}", a[m], b[m]));
            }
        }
        let (a, b) = (list(a, "cps"), list(b, "cps"));
        if !b.starts_with(a) {
            out.push(format!("piece {k}: its pins {a:?} are {b:?}"));
        }
    }
    for a in list(was, "cp_pattern") {
        let b = list(is, "cp_pattern").iter().find(|c| c["idx"] == a["idx"]);
        let Some(b) = b else {
            out.push(format!("pin {} went", a["designation"]));
            continue;
        };
        for (m, v) in a.as_object().into_iter().flatten() {
            if b[m] != *v {
                out.push(format!("pin {}: {m} {v} is {}", a["designation"], b[m]));
            }
        }
    }
    out
}

/// Rule 11: what the parts `was` and `is` differ in that `lines` do not say, and what they say that is no difference.
fn unsaid(was: &Value, is: &Value, lines: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let count = |words: &str| lines.iter().filter(|l| l.contains(words)).count();
    let (a, b) = (list(was, "function_template"), list(is, "function_template"));
    if count(" comes in") - count(" comes in and waits") != b.len().saturating_sub(a.len()) {
        out.push(format!(
            "{} pieces came in: {lines:?}",
            b.len().saturating_sub(a.len())
        ));
    }
    let names = |p: &Value| -> Vec<String> {
        (list(p, "cp_pattern").iter())
            .map(|c| c["designation"].as_str().unwrap_or_default().to_owned())
            .collect()
    };
    for name in names(is).iter().filter(|n| !names(was).contains(n)) {
        if count(name) == 0 {
            out.push(format!("pin {name} came in unsaid: {lines:?}"));
        }
    }
    // A box that lists no pin has every pin of the part.
    let every =
        |p: &Value| list(p, "cps").is_empty() && was["cp_pattern"] != is["cp_pattern"] && b.len() == 1;
    let named = (a.iter().zip(b))
        .filter(|(a, b)| list(a, "cps") != list(b, "cps") || every(a))
        .count();
    let said = count("take their names from the file") + count("now has the pins");
    if named != said {
        out.push(format!("{named} pieces have other pins, {said} said: {lines:?}"));
    }
    if a == b && was["cp_pattern"] == is["cp_pattern"] && !lines.is_empty() {
        out.push(format!("said without a difference: {lines:?}"));
    }
    out
}

/// Rule 8: what is attached no more where it was: `was` in the parts `held`, `is` in the parts `laid`, whose pieces have
/// the same functions unless a person changed them (`functions`).
fn moved(was: &Attached, is: &Attached, (held, laid): (&Parts, &Parts), functions: bool) -> Vec<String> {
    let mut out = Vec::new();
    if was.len() != is.len() {
        out.push(format!("{} ends were attached, {} are", was.len(), is.len()));
    }
    for (key, (number, piece, pin, end)) in was {
        let Some((n, p, now, _)) = is.get(key) else {
            continue;
        };
        let same = match pin {
            Some(i) => now.as_ref() == Some(i),
            // A point of its function: the pin named there.
            None => now.is_none_or(|i| {
                let entry = &laid[number]["function_template"][*p];
                let points = &held[number]["function_template"][*piece];
                (!functions || points["fndef"] == entry["fndef"]) && list(entry, "cps").contains(&json!(i))
            }),
        };
        let of = |parts: &Parts, k: usize| parts[number]["function_template"][k]["fndef"].clone();
        if n != number || !same || functions && *piece != usize::MAX && of(held, *piece) != of(laid, *p) {
            out.push(format!(
                "{number}: piece {piece} pin {pin:?} ({end}) is piece {p} pin {now:?}"
            ));
        }
    }
    out
}

/// What a copy of the walk's project works on: the shell, its project and the folder of its libraries.
fn copy_of(base: &Tmp, name: &str) -> (Tmp, ShellModel, std::path::PathBuf) {
    let tmp = Tmp::new(name);
    for dir in ["p.ew", "data", "config"] {
        crate::common::copy_dir(&base.0.join(dir), &tmp.0.join(dir));
    }
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    let dir = tmp.0.join("p.ew");
    done(&mut s, "file.open", json!({"dir": dir.to_string_lossy()}));
    assert!(s.dialog().is_none(), "{:?}", s.dialog());
    (tmp, s, dir)
}

/// The walk's project: every start with every edit made in My parts, placed on its page, and every second connection
/// point on the pages attached; with the parts and the test's function table.
fn walk_project(tmp: &Tmp) -> (Vec<Walked>, Vec<String>) {
    let tiers = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let options = ew_api::SessionOptions {
        libraries: Some(tiers),
        ..Default::default()
    };
    let mut mine = ew_api::Session::libraries_only(options, None);
    let mut parts = Vec::new();
    for (n, start) in ew_api::parts::STARTS.iter().enumerate() {
        for (e, edit) in EDITS.iter().enumerate() {
            let number = format!("WALK-{n:02}-{e}");
            if let Some((sheet, w)) = walked(&mine, start, edit, &number) {
                mine.new_part_in_my_parts(&sheet)
                    .unwrap_or_else(|e| panic!("{number} ({}, {edit}): {e:?}", start.name));
                parts.push(w);
            }
        }
    }
    drop(mine);
    let mut functions: Vec<String> = (parts.iter())
        .flat_map(|w| w.pieces.iter().map(|(k, _)| k.clone()))
        .chain(["ew.fn.lamp".to_owned()])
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
    let imports = tmp.0.join("config").join("imports");
    std::fs::create_dir_all(&imports).unwrap();
    std::fs::write(imports.join("fndef-map.toml"), rows.join("\n")).unwrap();
    let mut s = project(tmp);
    // Each piece with pins on a page of its kind (a box and a terminal whole), two a page.
    let electrical = ew_api::part_pieces::has_electrical_pins;
    let mut on: [Vec<(&Walked, Option<usize>)>; 2] = Default::default();
    for w in parts.iter().filter(|w| w.drawn) {
        if w.pieces.is_empty() || w.levels {
            on[usize::from(w.fluid)].push((w, None));
        }
        for (i, (key, _)) in w
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, (_, pins))| !pins.is_empty())
        {
            on[usize::from(w.fluid && !electrical(key))].push((w, Some(i)));
        }
    }
    for (fluid, on) in [false, true].into_iter().zip(on) {
        for (n, pair) in on.chunks(2).enumerate() {
            let folio = 1001 + 500 * usize::from(fluid) + n;
            let kind = if fluid { "fluid" } else { "multi_line" };
            let page = json!({"cmd": "page.create", "params": {"number": folio, "title": "Walk", "kind": kind,
                "grid": {"num": 4_000_000, "den": 1}}});
            done(&mut s, "command.run", page);
            done(&mut s, "page.goto", json!({"folio": folio.to_string()}));
            for (x, (w, piece)) in [10, 60].into_iter().zip(pair) {
                if w.levels {
                    done(&mut s, "strip.new", json!({"letter": "X"}));
                }
                let way = if piece.is_some() {
                    "the Place tool"
                } else {
                    "the Device browser"
                };
                place(&mut s, way, &w.number, *piece, (x, 12), w.levels)
                    .unwrap_or_else(|why| panic!("{} ({}) {piece:?}: {why}", w.number, w.start));
            }
            // Its points joined two by two; one that takes no such line stays free.
            let cps: Vec<(String, u16)> = (tables(&s).cps.iter())
                .map(|c| (c.function.to_string(), c.idx))
                .collect();
            let page = crate::common::page_id(&s, &folio.to_string());
            let end = |(f, idx): &(String, u16)| json!({"cp": {"function": f, "idx": idx}});
            let kind = if fluid {
                json!({"fluid": {}})
            } else {
                json!("wire")
            };
            for pair in cps.as_chunks::<2>().0 {
                let draw = json!({"cmd": "connection.draw", "params": {
                    "a": end(&pair[0]), "b": end(&pair[1]), "page": page, "kind": kind}});
                let _ = s.dispatch("command.run", &draw);
            }
        }
    }
    done(&mut s, "file.save", json!({}));
    s.shutdown();
    (parts, functions)
}

/// Doc 14 §5.2.3, the walk of its *Proof*: every start card with every edit of a person ([`EDITS`]), placed and wired in
/// a project, then its maker's file of every shape ([`SHAPES`]) laid over the project's copy and over My parts, the
/// project's copy updated from there, and the file read again. Every piece and pin of his is there (rules 5 and 9),
/// everything attached is where it was (rule 8), what differs is what the lines say (rule 11), the file read again
/// changes nothing and says the same (rule 12), and one Undo gives the project back.
#[test]
fn a_part_of_every_card_stays_what_a_person_made_it_under_every_file() {
    let base = Tmp::new("parts-walk");
    let (parts, functions) = walk_project(&base);
    let (held, attached) = in_project(&base.0.join("p.ew"));
    assert!(
        attached.len() > parts.len(),
        "the parts stand wired: {}",
        attached.len()
    );
    let mine = in_my_parts(&base.0);
    assert_eq!(mine.len(), parts.len());
    let mut found: Vec<String> = Vec::new();
    for shape in SHAPES {
        let mut said = |path: &str, number: &str, what: Vec<String>| {
            found.extend(
                what.into_iter()
                    .map(|w| format!("{shape}, {path}, {number}: {w}")),
            );
        };
        let (tmp, mut s, dir) = copy_of(&base, "parts-walk-shape");
        let file: String = parts.iter().map(|w| shaped(shape, w, &functions)).collect();
        let path = tmp.0.join("walk.xml");
        std::fs::write(&path, format!("<partsmanagement>{file}</partsmanagement>")).unwrap();
        let read = |s: &mut ShellModel| {
            done(s, "parts.import", json!({"path": path.to_string_lossy()}));
            s.wait_jobs();
            s.import_set().and_then(|i| i.set.clone()).expect("the set")
        };
        let set = read(&mut s);
        let lines = |number: &str, stays: bool| -> Vec<String> {
            let row = set.rows.iter().find(|r| r.number == number).expect(number);
            let words = row.laid_said("en-GB");
            let is_stay = |l: &String| l.contains(" stays ") || l.contains("is not taken");
            words.into_iter().filter(|l| is_stay(l) == stays).collect()
        };
        let before = crate::common::files(&dir);
        // The file over the project's own copies, one step.
        done(&mut s, "parts.import", json!({"update": true}));
        done(&mut s, "preview.apply", json!({}));
        done(&mut s, "parts.back", json!({}));
        done(&mut s, "file.save", json!({}));
        let (now, ends) = in_project(&dir);
        for (number, was) in &held {
            said("the project's copy", number, kept(was, &now[number]));
            // A card without a piece (a tube, a fitting) has none under its file.
            let pieces = |p: &Value| list(p, "function_template").len();
            if shape == "the same pieces" && pieces(was) != pieces(&now[number]) {
                said(
                    "the project's copy",
                    number,
                    vec!["another number of pieces".to_owned()],
                );
            }
            said(
                "the project's copy",
                number,
                unsaid(was, &now[number], &lines(number, false)),
            );
        }
        said(
            "the project's copy",
            "wires",
            moved(&attached, &ends, (&held, &now), true),
        );
        done(&mut s, "edit.undo", json!({}));
        done(&mut s, "file.save", json!({}));
        // The manifest counts the saves.
        let undone: Vec<String> = (before.iter())
            .filter(|(name, bytes)| {
                *name != "manifest.json" && crate::common::files(&dir).get(*name) != Some(*bytes)
            })
            .map(|(name, _)| format!("{name} is not as before"))
            .collect();
        said("one Undo", "the project", undone);
        // The file over My parts, and the project's copies updated from there.
        let set = read(&mut s);
        let refused: Vec<&str> = (set.rows.iter())
            .filter(|r| matches!(r.status, ew_api::parts_set::SetStatus::Refused(_)))
            .map(|r| r.number.as_str())
            .collect();
        assert!(refused.is_empty(), "{shape}: {refused:?}");
        done(&mut s, "parts.save", json!({}));
        let laid = in_my_parts(&tmp.0);
        for (number, was) in &mine {
            said("My parts", number, kept(was, &laid[number]));
            said(
                "My parts",
                number,
                unsaid(was, &laid[number], &lines(number, false)),
            );
        }
        done(&mut s, "parts.back", json!({}));
        done(&mut s, "libraries.update", json!({}));
        done(&mut s, "preview.apply", json!({}));
        done(&mut s, "file.save", json!({}));
        let (now, ends) = in_project(&dir);
        for number in held.keys() {
            let same = |m: &str| now[number][m] == laid[number][m];
            let same = same("function_template") && same("cp_pattern");
            said(
                "updated from My parts",
                number,
                if same {
                    vec![]
                } else {
                    vec!["not as in My parts".into()]
                },
            );
        }
        said(
            "updated from My parts",
            "wires",
            moved(&attached, &ends, (&held, &now), true),
        );
        // The same file again.
        let again = read(&mut s);
        for row in &again.rows {
            let first = lines(&row.number, true);
            if row.laid_said("en-GB") != first || row.status != ew_api::parts_set::SetStatus::Same {
                said(
                    "read again",
                    &row.number,
                    vec![format!(
                        "{:?} says {:?}, first {first:?}",
                        row.status,
                        row.laid_said("en-GB")
                    )],
                );
            }
        }
        s.shutdown();
    }
    let total = found.len();
    // One of a kind is enough to read.
    let mut seen = std::collections::BTreeSet::new();
    found.retain(|l| {
        let (at, what) = l.rsplit_once(": ").unwrap_or((l, ""));
        seen.insert((
            at.split(',').take(2).collect::<String>(),
            what.chars().take(24).collect::<String>(),
        ))
    });
    found.truncate(60);
    assert!(found.is_empty(), "{total} findings:\n{}", found.join("\n"));
}

/// The same walk under a table, by the window and by the command line (doc 14 §5.2.3 rule 10): a row gives every part
/// its order number and its description, and leaves its pieces, its pins and where its data came from; then under a
/// person's own Save in Parts, each change on every part at once: whatever he changes, everything attached stays at
/// its pin of its piece (rule 8), and one Undo of each gives the project back.
/// Rule 8 where nothing of the file is left to do: the copy of a relay whose contact 23, 24 is drawn and attached stays
/// whole under a file without that contact, no update is offered for it, and What was read says why, with the device and
/// the pin, though its row changes My parts.
#[test]
fn a_copy_that_stays_whole_for_a_pin_in_use_says_so_in_what_was_read() {
    let tmp = Tmp::new("parts-copy-stays");
    let mut s = project(&tmp);
    let read = |s: &mut ShellModel, contacts: &[&str]| {
        let contacts: String = (contacts.iter())
            .map(|c| format!(r#"<functiontemplate connectionDesignation="{c}" functiondefinition="4.2.1"/>"#))
            .collect();
        let path = tmp.0.join("relay.xml");
        std::fs::write(
            &path,
            format!(
                r#"<partsmanagement><part P_ARTICLE_PARTNR="RL-2" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_ORDERNR="RL-2"><functiontemplate connectionDesignation="A1&#10;A2" functiondefinition="4.1.1"/>{contacts}</part></partsmanagement>"#
            ),
        )
        .unwrap();
        done(s, "parts.import", json!({"path": path.to_string_lossy()}));
        s.wait_jobs();
    };
    read(&mut s, &["13&#10;14", "23&#10;24"]);
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    place(&mut s, "the Place tool", "RL-2", Some(2), (20, 20), false).expect("its second contact");
    let end = (tables(&s).cps.iter())
        .find(|c| c.label.ends_with(":23"))
        .map(|c| json!({"cp": {"function": c.function.to_string(), "idx": c.idx}}))
        .expect("the contact draws 23");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "potential.define", "params": {"at": end, "name": "L1", "ptype": "l"}}),
    );
    read(&mut s, &["13&#10;14"]);
    let shown = s.import_set().expect("the set");
    assert_eq!(shown.project, Some((1, 0)), "nothing is left to update");
    let said = ew_viewmodel::shell::parts::project_stays(shown);
    assert_eq!(said.len(), 1, "{said:?}");
    for word in ["RL-2", "(23, 24)", "stays as it is in this project", "at pin 23"] {
        assert!(said[0].contains(word), "{word}: {said:?}");
    }
}

/// A pin of a file that no piece has goes by the × beside it (doc 14 §5.2.3 rule 7), the window's `part.pin`; a pin of
/// a piece is still its row's.
#[test]
fn a_waiting_pin_is_taken_away_and_stays_out() {
    let tmp = Tmp::new("parts-waiting-pin");
    let mut s = project(&tmp);
    let read = |s: &mut ShellModel| {
        let wires: String = ["BN", "BK", "BU", "WH"]
            .map(|n| format!(r#"<functiontemplate connectionDesignation="{n}" functiondefinition="1302.1.1"/>"#))
            .concat();
        let path = tmp.0.join("sensor.xml");
        std::fs::write(
            &path,
            format!(
                r#"<partsmanagement><part P_ARTICLE_PARTNR="WALK-SN" P_ARTICLE_MANUFACTURER="Walk"><functiontemplate functiondefinition="603.99.1"/>{wires}</part></partsmanagement>"#
            ),
        )
        .unwrap();
        done(s, "parts.import", json!({"path": path.to_string_lossy()}));
        s.wait_jobs();
        s.dispatch("parts.save", &json!({}))
    };
    assert_eq!(read(&mut s), Outcome::Done);
    done(&mut s, "parts.open", json!({"part": "WALK-SN"}));
    done(&mut s, "parts.row", json!({"table": "pieces"}));
    field(&mut s, "pieces[1].what", "ew.fn.proximity-sensor-pnp");
    done(&mut s, "parts.save", json!({}));
    assert_eq!(sheet(&s).waiting_pins(), ["WH"]);
    let pin = |s: &ShellModel, name: &str| sheet(s).pins.iter().find(|p| p.name == name).map(|p| p.idx);
    let (wh, bn) = (pin(&s, "WH").unwrap(), pin(&s, "BN").unwrap());
    assert!(matches!(
        s.dispatch("part.pin", &json!({"remove": bn})),
        Outcome::Failed { .. }
    ));
    done(&mut s, "part.pin", json!({"remove": wh}));
    done(&mut s, "parts.save", json!({}));
    assert_eq!(pin(&s, "WH"), None);
    // The file read again leaves it out.
    let _ = read(&mut s);
    done(&mut s, "parts.open", json!({"part": "WALK-SN"}));
    assert_eq!(pin(&s, "WH"), None);
    s.shutdown();
}

/// The sheet of a part of My parts is My parts' own (doc 14 §5.2.3), where the open project holds an older copy: a Save
/// after a file taken into My parts alone keeps what the file brought, and a Save after a contact taken out, which the
/// project keeps for the wire on it, does not bring the contact back.
#[test]
fn a_save_after_a_newer_my_parts_keeps_what_my_parts_has() {
    let tmp = Tmp::new("parts-sheet-is-mine");
    let mut s = project(&tmp);
    let of = |tmp: &Tmp| in_my_parts(&tmp.0)["WALK-RL"].clone();
    let pins = |p: &Value| list(p, "function_template").len();
    done(&mut s, "parts.new", json!({"start": "device"}));
    field(&mut s, "manufacturer", "Walk");
    field(&mut s, "part_number", "WALK-RL");
    for (i, (what, names)) in [
        ("ew.fn.coil", "A1, A2"),
        ("ew.fn.contact-no", "13, 14"),
        ("ew.fn.contact-no", "23, 24"),
    ]
    .into_iter()
    .enumerate()
    {
        done(&mut s, "parts.row", json!({"table": "pieces"}));
        field(&mut s, &format!("pieces[{i}].what"), what);
        field(&mut s, &format!("pieces[{i}].pins"), names);
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    place(&mut s, "the Place tool", "WALK-RL", Some(2), (20, 20), false).expect("its second contact");
    let end = (tables(&s).cps.iter())
        .find(|c| c.label.ends_with(":23"))
        .map(|c| json!({"cp": {"function": c.function.to_string(), "idx": c.idx}}))
        .expect("the contact draws 23");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "potential.define", "params": {"at": end, "name": "L1", "ptype": "l"}}),
    );
    // A file with a third contact and an order number, into My parts and not into the project.
    let path = tmp.0.join("relay.xml");
    std::fs::write(
        &path,
        r#"<partsmanagement><part P_ARTICLE_PARTNR="WALK-RL" P_ARTICLE_MANUFACTURER="Walk" P_ARTICLE_ORDERNR="O-RL"><functiontemplate connectionDesignation="A1&#10;A2" functiondefinition="4.1.1"/><functiontemplate connectionDesignation="13&#10;14" functiondefinition="4.2.1"/><functiontemplate connectionDesignation="23&#10;24" functiondefinition="4.2.1"/><functiontemplate connectionDesignation="33&#10;34" functiondefinition="4.2.1"/></part></partsmanagement>"#,
    )
    .unwrap();
    done(&mut s, "parts.import", json!({"path": path.to_string_lossy()}));
    s.wait_jobs();
    done(&mut s, "parts.save", json!({}));
    let brought = of(&tmp);
    assert_eq!((pins(&brought), &brought["order_number"]), (4, &json!("O-RL")));
    done(&mut s, "parts.open", json!({"part": "WALK-RL"}));
    assert_eq!(sheet(&s).text("order_number"), "O-RL", "the sheet is My parts'");
    field(&mut s, "description", "A word of mine");
    done(&mut s, "parts.save", json!({"confirm": true}));
    let saved = of(&tmp);
    for member in ["function_template", "cp_pattern", "order_number", "as_read"] {
        assert_eq!(saved[member], brought[member], "{member}");
    }
    assert_ne!(saved["description"], brought["description"]);
    // The wired contact out: the project keeps it, My parts does not, at the next Save either.
    done(&mut s, "parts.row", json!({"table": "pieces", "remove": 3}));
    done(&mut s, "parts.save", json!({"confirm": true}));
    let out = of(&tmp);
    assert_eq!(pins(&out), 3);
    field(&mut s, "description", "Another word of mine");
    done(&mut s, "parts.save", json!({"confirm": true}));
    let after = of(&tmp);
    assert_eq!(after["function_template"], out["function_template"]);
    done(&mut s, "file.save", json!({}));
    let (held, _) = in_project(&tmp.0.join("p.ew"));
    let kept = &held["WALK-RL"];
    assert_eq!(pins(kept), 4, "the wired contact stays in the project");
    assert_eq!(kept["description"], after["description"], "the rest follows");
    s.shutdown();
}

#[test]
fn a_part_of_every_card_keeps_its_pieces_under_a_table_and_its_wires_under_a_save() {
    let base = Tmp::new("parts-walk-own");
    let (parts, _) = walk_project(&base);
    let (held, attached) = in_project(&base.0.join("p.ew"));
    let mine = in_my_parts(&base.0);
    let mut found: Vec<String> = Vec::new();
    let rows: String = (parts.iter())
        .map(|w| format!("Walk,{},O-{},As the table has it\n", w.number, w.number))
        .collect();
    let table = format!("Manufacturer,Part number,Order number,Description\n{rows}");
    for way in ["the window", "the command line"] {
        let (tmp, mut s, _) = copy_of(&base, "parts-walk-table");
        let path = tmp.0.join("walk.csv");
        std::fs::write(&path, &table).unwrap();
        if way == "the window" {
            done(&mut s, "parts.import", json!({"path": path.to_string_lossy()}));
            done(&mut s, "parts.save", json!({}));
        }
        s.shutdown();
        if way == "the command line" {
            let tiers =
                LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
            let mut reg = ew_api::library::Registry::open(&tiers).unwrap();
            let lib = ew_api::eplan::find_user_parts_library(&reg).expect("My parts");
            let columns = [
                ("manufacturer", "Manufacturer"),
                ("part_number", "Part number"),
                ("order_number", "Order number"),
                ("description", "Description"),
            ];
            let map = ew_api::catalog::ColumnMap::new(None, columns).expect("a map");
            let input = ew_api::catalog::ImportInput::new("walk.csv", table.clone().into_bytes()).unwrap();
            ew_api::catalog::import_into_library(&mut reg, lib, &input, &map, None, true, false).unwrap();
        }
        let laid = in_my_parts(&tmp.0);
        for (number, was) in &mine {
            let is = &laid[number];
            if is["order_number"] != json!(format!("O-{number}")) {
                found.push(format!("{way}, {number}: no order number"));
            }
            let sources = |p: &Value| p["meta"]["sources"].clone();
            let told = sources(was);
            let lost = told
                .as_array()
                .into_iter()
                .flatten()
                .any(|x| !(sources(is).as_array().into_iter().flatten()).any(|y| y == x));
            let same = |m: &str| was[m] == is[m];
            if !(same("function_template") && same("cp_pattern") && same("as_read") && same("kind")) || lost {
                found.push(format!("{way}, {number}: not as it was: {is}"));
            }
        }
    }
    for change in [
        "a pin renamed",
        "the first piece taken out",
        "a piece added",
        "another function",
    ] {
        let (tmp, mut s, dir) = copy_of(&base, "parts-walk-save");
        let mut steps = 0;
        for w in parts.iter().filter(|w| held.contains_key(&w.number)) {
            let other = if w.fluid {
                "ew.fn.check-valve"
            } else {
                "ew.fn.lamp"
            };
            let n = w.pieces.len();
            done(&mut s, "parts.open", json!({"part": w.number}));
            let took = match change {
                "a pin renamed" => {
                    let pins = &sheet(&s).pins;
                    let at = w.pieces.iter().position(|(_, p)| !p.is_empty());
                    match (at, pins.first()) {
                        (Some(i), _) => {
                            let names: Vec<String> =
                                (0..w.pieces[i].1.len()).map(|k| format!("Q{k}")).collect();
                            field(&mut s, &format!("pieces[{i}].pins"), &names.join(", "));
                            true
                        }
                        (None, Some(p)) if sheet(&s).pins_from().is_none() => {
                            let pin = json!({"pin": p.idx, "name": "Q9"});
                            s.dispatch("part.pin", &pin) == Outcome::Done
                        }
                        _ => false,
                    }
                }
                "the first piece taken out" if n > 1 => {
                    done(&mut s, "parts.row", json!({"table": "pieces", "remove": 1}));
                    true
                }
                "a piece added" if n > 0 && !w.levels => {
                    done(&mut s, "parts.row", json!({"table": "pieces"}));
                    field(&mut s, &format!("pieces[{n}].what"), other);
                    field(&mut s, &format!("pieces[{n}].pins"), "Q1, Q2");
                    true
                }
                "another function" if n > 0 && !w.levels && w.pieces[0].0 != other => {
                    field(&mut s, "pieces[0].what", other);
                    true
                }
                _ => false,
            };
            if took {
                let before = s.revision();
                let out = s.dispatch("parts.save", &json!({"confirm": true}));
                if out != Outcome::Done {
                    found.push(format!("{change}, {} ({}): {out:?}", w.number, w.start));
                }
                steps += usize::from(s.revision() != before);
            }
            done(&mut s, "parts.back", json!({"discard": true}));
        }
        done(&mut s, "file.save", json!({}));
        let (now, ends) = in_project(&dir);
        found.extend(
            moved(&attached, &ends, (&held, &now), change != "another function")
                .into_iter()
                .map(|w| format!("{change}: {w}")),
        );
        for _ in 0..steps {
            done(&mut s, "edit.undo", json!({}));
        }
        done(&mut s, "file.save", json!({}));
        if in_project(&dir) != (held.clone(), attached.clone()) {
            found.push(format!(
                "{change}: {steps} steps undone are not the project as it was"
            ));
        }
        assert_ne!(in_my_parts(&tmp.0), mine, "{change}: My parts has it");
        s.shutdown();
    }
    assert!(
        found.is_empty(),
        "{} findings:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// A relay made in Parts with two named contacts and an unnamed coil, placed and wired, as a build before doc 14 §5.2.3
/// rule 1 left it: the coil took every pin of the part, and a wire and a potential stand at two of them that it has no
/// more. The project opens and is edited as any; the two checks name the piece and what is attached, in both languages;
/// every list, every page and the package read it; the coil is named in Parts and the wire put on it.
#[test]
fn a_project_of_the_old_reading_opens_and_two_checks_name_it() {
    use ew_api::checks::{CheckMode, FULL};
    let tmp = Tmp::new("old-reading");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "device"}));
    field(&mut s, "manufacturer", "Walk");
    field(&mut s, "part_number", "OLD-1");
    let pieces = [
        ("ew.fn.coil", ""),
        ("ew.fn.contact-no", "13, 14"),
        ("ew.fn.contact-no", "23, 24"),
    ];
    for (i, (what, pins)) in pieces.into_iter().enumerate() {
        if sheet(&s).pieces.len() == i {
            done(&mut s, "parts.row", json!({"table": "pieces"}));
        }
        field(&mut s, &format!("pieces[{i}].what"), what);
        if !pins.is_empty() {
            field(&mut s, &format!("pieces[{i}].pins"), pins);
        }
    }
    done(&mut s, "parts.save", json!({"confirm": true}));
    done(&mut s, "parts.back", json!({}));
    for (piece, x) in [(0, 10), (1, 40), (2, 70)] {
        place(&mut s, "the Place tool", "OLD-1", Some(piece), (x, 12), false).expect("placed");
    }
    let cps: Vec<(String, u16, String)> = (tables(&s).cps.iter())
        .map(|c| (c.function.to_string(), c.idx, c.label.clone()))
        .collect();
    let at = |pin: &str| {
        let c = cps
            .iter()
            .find(|c| c.2.ends_with(pin))
            .unwrap_or_else(|| panic!("{pin}: {cps:?}"));
        json!({"cp": {"function": c.0, "idx": c.1}})
    };
    let page = crate::common::page_id(&s, "1");
    let draw = json!({"cmd": "connection.draw", "params": {
        "a": at("A1"), "b": at("13"), "page": page, "kind": "wire"}});
    done(&mut s, "command.run", draw);
    let define = json!({"cmd": "potential.define", "params": {
        "at": at("A2"), "name": "24V1", "ptype": "l_plus"}});
    done(&mut s, "command.run", define);
    done(&mut s, "file.save", json!({}));
    s.shutdown();
    // The build before: the coil's points by the part's pins 23 and 24, the third and the fourth of its list.
    let dir = tmp.0.join("p.ew");
    let coil = cps
        .iter()
        .find(|c| c.2.ends_with("A1"))
        .expect("the coil")
        .0
        .clone();
    let mut moved = 0;
    for (name, bytes) in crate::common::files(&dir) {
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        if !name.ends_with(".jsonl") && !name.ends_with(".json") || name == "manifest.json" {
            continue;
        }
        let mut now = text.clone();
        for (from, to) in [(0, 2), (1, 3)] {
            now = now.replace(&format!(r#"["{coil}",{from}]"#), &format!(r#"["{coil}",{to}]"#));
        }
        moved += usize::from(now != text);
        std::fs::write(dir.join(name), now).unwrap();
    }
    assert!(moved > 0, "the ends are in the project's files");

    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    done(&mut s, "file.open", json!({"dir": dir.to_string_lossy()}));
    assert!(s.dialog().is_none(), "{:?}", s.dialog());
    let findings = |dir: &std::path::Path, rule: &str, mode: CheckMode| -> Vec<(String, String)> {
        let (session, _) = ew_api::Session::open_read_only(dir, "test").expect("the project");
        (session.check(&FULL, mode).findings.iter())
            .filter(|f| f.rule == rule)
            .map(|f| (f.message(), ew_api::catalogue().text_or_english(&f.text, "nl-NL")))
            .collect()
    };
    for mode in [CheckMode::Online, CheckMode::Release] {
        let named = findings(&dir, "EW-CORE-087", mode);
        assert_eq!(named.len(), 1, "{named:?}");
        assert_eq!(
            named[0].0,
            "-1K1: part OLD-1 names pins, but none for its piece “Coil, rectangular”, which stands with the standard A1, A2; name them in Parts"
        );
        assert_eq!(
            named[0].1,
            "-1K1: artikel OLD-1 benoemt aansluitingen, maar geen voor zijn deel “Spoel, rechthoekig”, dat met de standaard A1, A2 staat; benoem ze in Artikelen"
        );
        let mut lost = findings(&dir, "EW-CORE-088", mode);
        lost.sort();
        let en: Vec<&str> = lost.iter().map(|l| l.0.as_str()).collect();
        assert_eq!(
            en,
            [
                "-1K1: potential 24V1 is at pin 24, which its piece “Coil, rectangular” does not have; put it on a pin of the piece",
                "-1K1: the wire to -1K1:13 is at pin 23, which its piece “Coil, rectangular” does not have; put it on a pin of the piece",
            ]
        );
    }
    // Every page, every list, the queries and the package read it.
    let (session, _) = ew_api::Session::open_read_only(&dir, "test").expect("the project");
    // Go to selects the wire alone, so that Delete takes off the wire and no symbol.
    let lost = session.check(&FULL, CheckMode::Online);
    let wire = (lost.findings.iter())
        .find(|f| f.rule == "EW-CORE-088" && f.message().contains("the wire to"))
        .expect("the wire's finding");
    assert_eq!(wire.targets.len(), 1, "{:?}", wire.targets);
    let bytes = (session
        .package_job(&ew_api::PackageAsk::default())
        .expect("a package"))
    .run(None)
    .expect("the package is written")
    .bytes;
    assert!(bytes.starts_with(b"PK"));
    for kind in ew_api::output::NavKind::ALL.into_iter().filter(|k| k.has_table()) {
        let _ = session.navigator_table(kind);
    }
    drop(session);
    let view = |s: &ShellModel| (tables(s).cps.len(), tables(s).reps.len());
    assert_eq!(view(&s).0, 6, "three pieces of two points");
    // Edited as any project: a page, the device's pieces named in Parts, one Undo each.
    let page_create = json!({"cmd": "page.create", "params": {"number": 9, "title": "More", "kind": "multi_line",
        "grid": {"num": 4_000_000, "den": 1}}});
    done(&mut s, "command.run", page_create);
    done(&mut s, "parts.open", json!({"part": "OLD-1"}));
    field(&mut s, "pieces[0].pins", "A1, A2");
    done(&mut s, "parts.save", json!({"confirm": true}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "file.save", json!({}));
    assert!(
        findings(&dir, "EW-CORE-087", CheckMode::Online).is_empty(),
        "the coil is named"
    );
    assert_eq!(
        findings(&dir, "EW-CORE-088", CheckMode::Online).len(),
        2,
        "its ends are where they were"
    );
    // What the finding asks: each taken off by its quick fix, and the wire drawn again on the coil's pin.
    let (session, _) = ew_api::Session::open_read_only(&dir, "test").expect("the project");
    let fixes: Vec<Value> = (session.check(&FULL, CheckMode::Online).findings.iter())
        .filter(|f| f.rule == "EW-CORE-088")
        .filter_map(|f| f.fix.as_ref())
        .map(|f| json!({"cmd": f.command, "params": f.params}))
        .collect();
    drop(session);
    assert_eq!(fixes.len(), 2, "the wire's and the potential's");
    for fix in fixes {
        done(&mut s, "command.run", fix);
    }
    done(&mut s, "page.goto", json!({"folio": "1"}));
    let end = |pin: &str| {
        let page = tables(&s);
        let c = (page.cps.iter())
            .find(|c| c.label == format!("-1K1:{pin}"))
            .expect(pin);
        json!({"cp": {"function": c.function.to_string(), "idx": c.idx}})
    };
    let draw = json!({"cmd": "connection.draw", "params": {
        "a": end("A1"), "b": end("13"), "page": page, "kind": "wire"}});
    done(&mut s, "command.run", draw);
    done(&mut s, "file.save", json!({}));
    assert!(findings(&dir, "EW-CORE-088", CheckMode::Online).is_empty());
    s.shutdown();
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
        if let Err(why) = place(&mut s, "the Device browser", &number, None, k, false) {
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
            place(&mut s, way, "WIDE-1", None, (10, 8), false).unwrap_or_else(|why| panic!("{way}: {why}"));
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
