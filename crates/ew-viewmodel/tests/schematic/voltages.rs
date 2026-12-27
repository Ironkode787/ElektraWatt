// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A voltage at an end (doc 08 §14.13): the two tables of that section, a case a row, by what a person does. The return
//! of a source he makes in Parts is wired, read in Properties and in the wire list; two voltages are brought together
//! once with the infeed placed last and once with the wire drawn last, and the two orders agree.

use crate::common;
use crate::infeeds::{clamps, float, goto, point, project, shown};
use crate::supply_form::{marks, select, strip, terminals, wire};

use common::{Tmp, cursor, done, grid_point, make_project, own_open, tables, toast};
use ew_api::checks::CheckMode;
use ew_api::library::LibraryTiers;
use ew_api::output::{RowExport, TableCp, row_export};
use ew_viewmodel::properties::find_row;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::{Value, json};

/// The open findings that speak of a voltage: its conflicts, its absence and a coil that does not fit.
fn found(tmp: &Tmp, s: &mut ShellModel) -> Vec<String> {
    let session = crate::supply_form::saved(tmp, s);
    let report = session.check(session.online_scheme(), CheckMode::Online);
    let of = |rule: &str| ["EW-POT-001", "EW-CORE-086", "EW-FL-009"].contains(&rule);
    let open = report.findings.iter().filter(|f| f.is_open() && of(f.rule));
    open.map(|f| format!("{}: {}", f.rule, f.message())).collect()
}

/// A source made in Parts, and what its return reads.
struct Case {
    says: &'static str,
    /// The starter part it is a copy of, its pins renamed in their order; `None` for a box of his own.
    of: Option<&'static str>,
    /// Each pin: its name, what it carries and what it gives, empty where nothing is typed.
    pins: &'static [(&'static str, &'static str, &'static str)],
    /// The part's Output voltage as typed; empty for none.
    output_voltage: &'static str,
    /// Of each return: its pin; Voltage and Type of its potential in Properties; the colour and the cross-section of its
    /// wire in the wire list; the sentences of doc 08 §14.7 that the wire says in Properties.
    returns: &'static [(
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
    )],
    /// What the finding says that names its outputs; empty for none.
    finding: &'static str,
}

const SUPPLY: &str = "EW-GEN-PSU-1";

/// The first table of doc 08 §14.13. The rows of a breaker and of two in parallel are [`a_breaker_and_a_second_source`].
const RETURNS: &[Case] = &[
    Case {
        says: "a 230/24 V AC transformer",
        of: None,
        pins: &[
            ("230V", "l", ""),
            ("0V", "n", ""),
            ("24V", "l", "24 V AC"),
            ("0V'", "n", "0 V"),
        ],
        output_voltage: "",
        returns: &[("0V'", "24 V AC", "n", "BU 0.75", "")],
        finding: "",
    },
    Case {
        says: "a transformer with a winding of 24 V and one of 230 V",
        of: None,
        pins: &[
            ("400V", "l", ""),
            ("0V", "n", ""),
            ("24V", "l", "24 V AC"),
            ("0V1", "n", "0 V"),
            ("230V'", "l", "230 V AC"),
            ("0V2", "n", "0 V"),
        ],
        output_voltage: "",
        returns: &[("0V1", "", "n", "BU 1.5", ""), ("0V2", "", "n", "BU 1.5", "")],
        finding: "",
    },
    Case {
        says: "the same with an Output voltage",
        of: None,
        pins: &[
            ("400V", "l", ""),
            ("0V", "n", ""),
            ("24V", "l", "24 V AC"),
            ("0V1", "n", "0 V"),
            ("230V'", "l", "230 V AC"),
            ("0V2", "n", "0 V"),
        ],
        output_voltage: "230 V",
        returns: &[("0V1", "", "n", "BU 1.5", ""), ("0V2", "", "n", "BU 1.5", "")],
        finding: "",
    },
    Case {
        says: "a transformer with two windings of 24 V",
        of: None,
        pins: &[
            ("400V", "l", ""),
            ("0V", "n", ""),
            ("24V", "l", "24 V AC"),
            ("0V1", "n", "0 V"),
            ("24V'", "l", "24 V AC"),
            ("0V2", "n", "0 V"),
        ],
        output_voltage: "",
        returns: &[
            ("0V1", "24 V AC", "n", "BU 0.75", ""),
            ("0V2", "24 V AC", "n", "BU 0.75", ""),
        ],
        finding: "",
    },
    Case {
        says: "outputs of 24 and 230 V AC on one return",
        of: None,
        pins: &[
            ("400V", "l", ""),
            ("0V", "n", ""),
            ("24V", "l", "24 V AC"),
            ("0V1", "n", "0 V"),
            ("230V'", "l", "230 V AC"),
        ],
        output_voltage: "",
        returns: &[("0V1", "230 V AC", "n", "BU 1.5", "")],
        finding: "",
    },
    Case {
        says: "a 48/24 V DC converter",
        of: None,
        pins: &[
            ("+48V", "l_plus", ""),
            ("-48V", "m", ""),
            ("+24V", "l_plus", "24 V DC"),
            ("0V", "m", "0 V"),
        ],
        output_voltage: "",
        returns: &[("0V", "24 V DC", "m", "WH 0.75", "")],
        finding: "",
    },
    Case {
        says: "a 24 V DC supply, Carries empty at 0V",
        of: None,
        pins: &[
            ("230V", "l", ""),
            ("N", "n", ""),
            ("+24V", "l_plus", "24 V DC"),
            ("0V", "", "0 V"),
        ],
        output_voltage: "",
        returns: &[("0V", "24 V DC", "", "BK 0.75", "S4")],
        finding: "",
    },
    Case {
        says: "outputs of 24, 12 and 5 V DC on one COM",
        of: None,
        pins: &[
            ("V1", "l_plus", "24 V DC"),
            ("V2", "l_plus", "12 V DC"),
            ("V3", "l_plus", "5 V DC"),
            ("COM", "m", "0 V"),
        ],
        output_voltage: "",
        returns: &[("COM", "24 V DC", "m", "WH 0.75", "")],
        finding: "",
    },
    Case {
        says: "a UPS with a 24 V DC output, Output voltage 24 V",
        of: None,
        pins: &[
            ("L'", "l", "230 V AC"),
            ("N'", "n", "0 V"),
            ("+24V", "l_plus", "24 V DC"),
            ("0V", "m", "0 V"),
        ],
        output_voltage: "24 V",
        returns: &[
            ("N'", "230 V AC", "n", "BU 1.5", ""),
            ("0V", "24 V DC", "m", "WH 0.75", ""),
        ],
        finding: "",
    },
    Case {
        says: "the same without an Output voltage, Carries empty at 0V",
        of: None,
        pins: &[
            ("L'", "l", "230 V AC"),
            ("N'", "n", "0 V"),
            ("+24V", "l_plus", "24 V DC"),
            ("0V", "", "0 V"),
        ],
        output_voltage: "",
        returns: &[("0V", "", "", "BK 0.75", "S4")],
        finding: "",
    },
    Case {
        says: "outputs give 24 V DC, 48 V typed as Output voltage",
        of: None,
        pins: &[("+", "l_plus", "24 V DC"), ("-", "m", "0 V")],
        output_voltage: "48 V",
        returns: &[("-", "24 V DC", "m", "WH 0.75", "")],
        finding: "",
    },
    Case {
        says: "+24V and +12V carry L+ and give nothing",
        of: None,
        pins: &[("+24V", "l_plus", ""), ("+12V", "l_plus", ""), ("0V", "m", "0 V")],
        output_voltage: "",
        returns: &[("0V", "24 V DC", "m", "WH 0.75", "")],
        finding: "",
    },
    Case {
        says: "the same with +48V in and +24V out",
        of: None,
        pins: &[("+48V", "l_plus", ""), ("+24V", "l_plus", ""), ("0V", "m", "0 V")],
        output_voltage: "",
        returns: &[("0V", "48 V DC", "m", "WH 0.75", "")],
        finding: "",
    },
    Case {
        says: "the transformer with Gives at 0V' alone",
        of: None,
        pins: &[
            ("230V", "l", ""),
            ("0V", "n", ""),
            ("24V", "l", ""),
            ("0V'", "n", "0 V"),
        ],
        output_voltage: "",
        returns: &[("0V'", "", "n", "BU 1.5", "")],
        finding: "",
    },
    Case {
        says: "no voltage stated anywhere",
        of: Some(SUPPLY),
        pins: &[
            ("L", "", ""),
            ("N", "", ""),
            ("PE", "", ""),
            ("+1", "", ""),
            ("+2", "", ""),
            ("0V", "", ""),
            ("0V'", "", ""),
        ],
        output_voltage: "none",
        returns: &[("0V", "", "m", "BU 0.75", "")],
        finding: "EW-CORE-086",
    },
    Case {
        says: "pin names alone, drawn as a box",
        of: None,
        pins: &[("+24V", "", ""), ("0V", "", "")],
        output_voltage: "",
        returns: &[("0V", "", "", "BK 0.75", "S3 S4")],
        finding: "",
    },
    Case {
        says: "the same drawn as a power supply's piece",
        of: Some(SUPPLY),
        pins: &[
            ("L", "", ""),
            ("N", "", ""),
            ("PE", "", ""),
            ("+24V", "", ""),
            ("+24V'", "", ""),
            ("0V", "", ""),
            ("0V'", "", ""),
        ],
        output_voltage: "none",
        returns: &[("0V", "24 V DC", "m", "WH 0.75", "")],
        finding: "",
    },
];

/// A project with My parts of its own under `tmp`, pages 101 and 102.
fn with_parts(tmp: &Tmp) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Headless, tmp.config().with_libraries(Some(mine)));
    make_project(&mut s, &tmp.0.join("new.ew"), &[("101", "multi_line", "Source")]);
    goto(&mut s, "101");
    // The colours of the starter content.
    done(&mut s, "project.colour_profile", json!({"profile": "sample"}));
    s
}

/// The part of `case`, made in Parts under `number`.
fn make(s: &mut ShellModel, case: &Case, number: &str) {
    let field = |s: &mut ShellModel, field: &str, value: &str| {
        done(s, "parts.field", json!({"field": field, "value": value}));
    };
    if let Some(starter) = case.of {
        own_open(s, starter, number);
    } else {
        done(s, "parts.new", json!({"start": "box"}));
        field(s, "manufacturer", "Example");
        field(s, "part_number", number);
        for (pin, ..) in case.pins {
            done(s, "part.pin", json!({"add": true, "name": pin}));
        }
    }
    let had: Vec<u16> = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("a sheet")
        .sheet
        .pins
        .iter()
        .map(|p| p.idx)
        .collect();
    for (idx, (pin, carries, gives)) in had.into_iter().zip(case.pins) {
        let mut typed = json!({"pin": idx, "name": pin});
        for (key, value) in [("role", carries), ("gives", gives)] {
            if !value.is_empty() {
                typed[key] = json!(value);
            }
        }
        done(s, "part.pin", typed);
    }
    match case.output_voltage {
        "" => {}
        "none" => field(s, "tech:output_voltage", ""),
        volts => field(s, "tech:output_voltage", volts),
    }
    done(s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "saved: {:?}", s.dialog());
    while s.parts_place().is_some() {
        done(s, "parts.back", json!({}));
    }
}

/// Places `pick` at the grid point `k`; the tag of its device.
fn place(s: &mut ShellModel, pick: &Value, k: (i64, i64)) -> String {
    let had: Vec<_> = tables(s).reps.iter().map(|r| r.id).collect();
    done(s, "tool.place", json!({}));
    done(s, "place.pick", pick.clone());
    let p = grid_point(s, k);
    cursor(s, p);
    done(s, "canvas.activate", json!({"alt": true}));
    done(s, "tool.select", json!({}));
    let t = tables(s);
    let rep = t.reps.iter().find(|r| !had.contains(&r.id)).expect("placed").id;
    let cp = t.cps.iter().find(|c| c.rep == rep).expect("a pin");
    cp.label.split(':').next().expect("a tag").to_owned()
}

/// The potential at `pin` in Properties: its voltage and its type's stored word.
fn read(s: &mut ShellModel, pin: &str) -> (String, String) {
    done(s, "potential.show", json!({ "at": pin }));
    let word = shown(s, "potential_def/ptype");
    let words = [("n", "N"), ("m", "M"), ("l_plus", "L+"), ("", "")];
    let kind = words
        .iter()
        .find(|(_, shown)| *shown == word)
        .map_or("", |(w, _)| w);
    (shown(s, "potential_def/voltage"), kind.to_owned())
}

/// The wire at `pin` in the wire list, its colour and its cross-section (`BU 0.75`), and what its Properties say
/// of a missing supply (S3) and of a missing type (S4).
fn listed(tmp: &Tmp, s: &mut ShellModel, pin: &str) -> (String, String) {
    let session = crate::supply_form::saved(tmp, s);
    let csv = row_export(&session.query(), &RowExport::Kind("wire_list".to_owned()), None)
        .expect("the wire list")
        .csv;
    let (device, clamp) = pin.split_once(':').expect("a pin");
    let head: Vec<&str> = csv
        .lines()
        .find(|l| l.contains(",Colour,"))
        .expect("a head")
        .split(',')
        .collect();
    let row: Vec<&str> = csv
        .lines()
        .map(|l| l.split(',').collect::<Vec<_>>())
        .find(|r| r.windows(2).any(|w| w[0].ends_with(device) && w[1] == clamp))
        .unwrap_or_else(|| panic!("no wire at {pin}:\n{csv}"));
    let cell = |name: &str| {
        let at = head.iter().position(|h| *h == name);
        row[at.unwrap_or_else(|| panic!("no column {name}: {head:?}"))]
    };
    let look = format!("{} {}", cell("Colour"), cell("mm²"));
    let t = tables(s);
    let cp = t.cps.iter().find(|c| c.label == pin).expect("the pin");
    let wire = cp.connections[0].to_string();
    done(s, "select.set", json!({ "ids": [wire] }));
    let sheet = s.property_grid().sheet().expect("a sheet");
    let says = |key: &str, words: &str| {
        let (_, row) = find_row(sheet, key).unwrap_or_else(|| panic!("no row {key}"));
        row.note.as_ref().is_some_and(|n| n.english().contains(words))
    };
    let mut said = Vec::new();
    if says("connection/derived.csa", "This wire has no supply") {
        said.push("S3");
    }
    if says("connection/derived.colour", "The potential has no type") {
        said.push("S4");
    }
    (look, said.join(" "))
}

/// The return of a source reads the voltage of its circuit, by the outputs beside it, by its device or by the names of
/// its plus pins, and no input's; its wire has the size and the colour of that.
#[test]
fn a_return_has_the_voltage_of_its_circuit() {
    let mut wrong = Vec::new();
    for (i, case) in RETURNS.iter().enumerate() {
        let tmp = Tmp::new(&format!("voltage-return-{i}"));
        let mut s = with_parts(&tmp);
        make(&mut s, case, "SOURCE");
        let tag = place(&mut s, &json!({"part": "SOURCE"}), (30, 16));
        let names: Vec<String> = (1..=case.pins.len()).map(|n| n.to_string()).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        strip(&mut s, &names, (12, 44), (4, 0), 0);
        let ends: Vec<_> = terminals(&s).iter().map(|r| clamps(&s, r)).collect();
        for ((pin, ..), end) in case.pins.iter().zip(&ends) {
            wire(&mut s, &[&format!("{tag}:{pin}"), &end[0].label]);
        }
        for (pin, volts, kind, look, says) in case.returns {
            let pin = format!("{tag}:{pin}");
            let has = (read(&mut s, &pin), listed(&tmp, &mut s, &pin));
            let want = (
                ((*volts).to_owned(), (*kind).to_owned()),
                ((*look).to_owned(), (*says).to_owned()),
            );
            if has != want {
                wrong.push(format!("{}, {pin}: {has:?}, not {want:?}", case.says));
            }
        }
        let said = found(&tmp, &mut s);
        let fits = match case.finding {
            "" => said.is_empty(),
            rule => said.len() == 1 && said[0].starts_with(rule) && !said[0].contains(case.returns[0].0),
        };
        if !fits {
            wrong.push(format!("{}: {said:?}", case.says));
        }
        s.shutdown();
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A supply behind a breaker, a breaker behind it, and two in parallel read as one supply does.
#[test]
fn a_breaker_and_a_second_source_change_no_return() {
    let tmp = Tmp::new("voltage-return-parallel");
    let mut s = with_parts(&tmp);
    let converter = RETURNS.iter().find(|c| c.says == "a 48/24 V DC converter");
    make(&mut s, converter.expect("the row"), "SOURCE");
    let (one, two) = (
        place(&mut s, &json!({"part": "SOURCE"}), (16, 16)),
        place(&mut s, &json!({"part": "SOURCE"}), (40, 16)),
    );
    let mcb = json!({"part": "EW-GEN-MCB-1"});
    let (before, behind) = (place(&mut s, &mcb, (28, 8)), place(&mut s, &mcb, (28, 32)));
    strip(&mut s, &["1", "2", "3"], (12, 44), (4, 0), 0);
    let ends: Vec<_> = terminals(&s).iter().map(|r| clamps(&s, r)).collect();
    for (a, b) in [
        (format!("{before}:2"), format!("{one}:+48V")),
        (format!("{one}:+24V"), format!("{behind}:1")),
        (format!("{behind}:2"), ends[0][0].label.clone()),
        (format!("{one}:0V"), ends[1][0].label.clone()),
        (format!("{two}:0V"), ends[1][1].label.clone()),
        (format!("{two}:+24V"), format!("{one}:+24V")),
    ] {
        wire(&mut s, &[&a, &b]);
    }
    for tag in [one, two] {
        let pin = format!("{tag}:0V");
        assert_eq!(read(&mut s, &pin), ("24 V DC".to_owned(), "m".to_owned()));
        assert_eq!(listed(&tmp, &mut s, &pin), ("WH 0.75".to_owned(), String::new()));
    }
    assert_eq!(found(&tmp, &mut s), Vec::<String>::new());
    s.shutdown();
}

/// A placement asks a free point's own name where no potential names it. A power supply's `+1` and `-1` join no free
/// terminal of the other pole, whichever of the two is placed, and each joins a terminal of its own pole.
#[test]
fn a_placement_asks_a_free_points_own_name() {
    let psu = json!({ "part": SUPPLY });
    // The wires the page has after a click with the armed tool at grid index `k`.
    let wired = |s: &mut ShellModel, k| {
        let p = grid_point(s, k);
        cursor(s, p);
        done(s, "canvas.activate", json!({}));
        tables(s).connections.len()
    };
    let mut wrong = Vec::new();
    for (names, wires) in [(["0V", "24V"], 0), (["24V", "0V"], 2)] {
        // The supply over two standing terminals, under its +1 and its -1.
        let tmp = Tmp::new(&format!("voltage-own-name-supply-{}", names[0]));
        let mut s = project(&tmp);
        strip(&mut s, &names, (30, 30), (4, 0), 0);
        done(&mut s, "tool.place", json!({}));
        done(&mut s, "place.pick", psu.clone());
        let got = wired(&mut s, (30, 16));
        if got != wires {
            wrong.push(format!("the supply over {names:?}: {got} wires"));
        }
        s.shutdown();

        // A row of two terminals under the standing supply, under its +1 and its -1: each takes its own name.
        let tmp = Tmp::new(&format!("voltage-own-name-row-{}", names[0]));
        let mut s = project(&tmp);
        place(&mut s, &psu, (30, 16));
        done(&mut s, "strip.new", json!({"letter": "X"}));
        done(&mut s, "tool.place", json!({}));
        let terminals = json!({"designation": names[0], "names": [names[1]], "count": 2, "spacing": 4,
                               "strip": "-?X?", "part": "EW-GEN-TRM-1"});
        done(&mut s, "place.pick", terminals);
        let got = wired(&mut s, (30, 30));
        if got != wires {
            wrong.push(format!("{names:?} under the supply: {got} wires"));
        }
        s.shutdown();
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A placement asks what a free pin carries where its name says nothing: a `+` terminal joins no free pin that
/// carries 0 V or N, and joins one that carries L+ or nothing.
#[test]
fn a_placement_asks_what_a_free_pin_carries() {
    let tmp = Tmp::new("voltage-free-pin-carries");
    let mut s = with_parts(&tmp);
    // A box of his own: pins 1 to 4 on top, the others below.
    let case = Case {
        says: "a box of pins",
        of: None,
        pins: &[
            ("1", "m", ""),
            ("2", "n", ""),
            ("3", "l_plus", ""),
            ("4", "", ""),
            ("5", "", ""),
            ("6", "", ""),
            ("7", "", ""),
            ("8", "", ""),
        ],
        output_voltage: "",
        returns: &[],
        finding: "",
    };
    make(&mut s, &case, "CARRIES");
    let plus = json!({"designation": "+", "count": 1, "strip": "-?X?", "part": "EW-GEN-TRM-1"});
    let mut joined = Vec::new();
    for (at, pin) in [(12, "1"), (28, "2"), (44, "3"), (60, "4")] {
        let tag = place(&mut s, &json!({"part": "CARRIES"}), (at, 30));
        let free = |s: &ShellModel| {
            let cps = tables(s).cps.clone();
            let label = format!("{tag}:{pin}");
            cps.into_iter().find(|c| c.label == label).expect("the pin")
        };
        let below = free(&s).at;
        let above = (below.0, below.1 - 6 * tables(&s).grid.0);
        done(&mut s, "strip.new", json!({"letter": "X"}));
        done(&mut s, "tool.place", json!({}));
        done(&mut s, "place.pick", plus.clone());
        cursor(&mut s, above);
        done(&mut s, "canvas.activate", json!({}));
        done(&mut s, "tool.select", json!({}));
        joined.push((pin, !free(&s).connections.is_empty()));
    }
    assert_eq!(joined, [("1", false), ("2", false), ("3", true), ("4", true)]);
    s.shutdown();
}

/// A placement asks what the placed pin's part says it carries, then its own name, as it asks a standing one. A power
/// supply of his own, its pins numbers and its poles the other way round than its symbol's, joins no terminal of the
/// other pole, at its first click, at the next and where its symbol is drawn again; a PE terminal named `1` joins no
/// `24V`; and a `0V` terminal set on a plus stays there.
#[test]
fn a_placement_asks_what_a_placed_pin_carries() {
    let supply = Case {
        says: "a supply whose pins are numbers",
        of: Some(SUPPLY),
        pins: &[
            ("1", "l", ""),
            ("2", "n", ""),
            ("3", "pe", ""),
            ("4", "m", ""),
            ("5", "m", ""),
            ("6", "l_plus", ""),
            ("7", "l_plus", ""),
        ],
        output_voltage: "",
        returns: &[],
        finding: "",
    };
    // The wires the page has after a click with the armed tool at grid index `k`.
    let wired = |s: &mut ShellModel, k| {
        let p = grid_point(s, k);
        cursor(s, p);
        done(s, "canvas.activate", json!({}));
        tables(s).connections.len()
    };
    // Terminal… of `name` with the part `part` on a new strip.
    let terminal = |s: &mut ShellModel, name: &str, part: &str| {
        done(s, "strip.new", json!({"letter": "X"}));
        done(s, "tool.place", json!({}));
        let pick = json!({"designation": name, "part": part, "strip": "-?X?"});
        done(s, "place.pick", pick);
    };
    for (names, wires) in [(["0V", "24V"], [2, 4]), (["24V", "0V"], [0, 0])] {
        let tmp = Tmp::new(&format!("voltage-placed-pins-supply-{}", names[0]));
        let mut s = with_parts(&tmp);
        make(&mut s, &supply, "OWN-SUPPLY");
        strip(&mut s, &names, (30, 30), (4, 0), 0);
        strip(&mut s, &names, (46, 30), (4, 0), 0);
        done(&mut s, "tool.place", json!({}));
        done(&mut s, "place.pick", json!({"part": "OWN-SUPPLY"}));
        let got = [wired(&mut s, (30, 16)), wired(&mut s, (46, 16))];
        assert_eq!(got, wires, "the supply over {names:?}");
        s.shutdown();
    }
    for (part, wires) in [("EW-GEN-TRM-2", 0), ("EW-GEN-TRM-1", 1)] {
        let tmp = Tmp::new(&format!("voltage-placed-pins-{part}"));
        let mut s = with_parts(&tmp);
        strip(&mut s, &["24V"], (30, 30), (4, 0), 0);
        terminal(&mut s, "1", part);
        assert_eq!(wired(&mut s, (30, 22)), wires, "{part} named 1 over 24V");
        s.shutdown();
    }
    // Its symbol taken off the page and drawn again for the same device.
    let tmp = Tmp::new("voltage-placed-pins-again");
    let mut s = with_parts(&tmp);
    make(&mut s, &supply, "OWN-SUPPLY");
    let device = place(&mut s, &json!({"part": "OWN-SUPPLY"}), (30, 16));
    let supply_rep = tables(&s).reps[0].id.to_string();
    // A contact beside it keeps the device while the supply's symbol is off the page.
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "device": device}),
    );
    wired(&mut s, (60, 16));
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "select.set", json!({"ids": [supply_rep]}));
    done(&mut s, "edit.delete_selection", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    strip(&mut s, &["24V", "0V"], (30, 30), (4, 0), 0);
    let pick = json!({"symbol": "ew.iec.psu-ac-dc@qet10", "device": device});
    done(&mut s, "place.pick", pick);
    assert_eq!(wired(&mut s, (30, 16)), 0, "the supply drawn again");
    s.shutdown();
    // On the supply's plus, a terminal that may join it steps back and is wired; one that may not stays.
    let tmp = Tmp::new("voltage-placed-pins-on-the-pin");
    let mut s = with_parts(&tmp);
    place(&mut s, &json!({ "part": SUPPLY }), (30, 16));
    for (name, at, pin, wires) in [("0V", (30, 25), (30, 24), 0), ("24V", (32, 25), (32, 24), 1)] {
        terminal(&mut s, name, "EW-GEN-TRM-1");
        assert_eq!(wired(&mut s, at), wires, "{name} on a plus");
        done(&mut s, "tool.select", json!({}));
        let pin = grid_point(&s, pin);
        let on_it = tables(&s).cps.iter().filter(|c| c.at == pin).count();
        assert_eq!(on_it, 2 - wires, "{name}: the points on the supply's pin");
    }
    s.shutdown();
}

/// What joins the two places.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Join {
    Wire,
    Bridge,
    /// Interruption points on two pages.
    Pages,
    Breaker,
    Fuse,
    Contact,
    /// A breaker and a fuse in a row.
    TwoDevices,
    /// The two throws of a changeover contact, a lamp at its common pin.
    Changeover,
    /// The infeed at the pin of a breaker that no wire reaches; there is no wire to draw last.
    FreePin,
}

/// What a side states: its conductor, and its voltage as typed.
type Side = (&'static str, &'static str);

/// The answer of a row in both orders.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Meet {
    /// S18; EW-POT-001.
    No,
    /// Placed; no finding.
    Yes,
}

/// The second table of doc 08 §14.13: what stands (`supply` the 24 V DC output of a power supply, else an infeed), what
/// comes in or is joined, what joins them, and whether they meet.
fn meetings() -> Vec<(Side, Side, Vec<Join>, Meet)> {
    use Join::{Breaker, Bridge, Changeover, Contact, FreePin, Fuse, Pages, TwoDevices, Wire};
    let supply = ("supply", "24 V DC");
    let dc = |v| ("l_plus", v);
    let one = || vec![Wire, Bridge, Pages];
    vec![
        (supply, dc("12 V DC"), one(), Meet::No),
        (
            supply,
            dc("12 V DC"),
            vec![Breaker, Fuse, Contact, FreePin],
            Meet::No,
        ),
        (supply, dc("12 V DC"), vec![TwoDevices], Meet::Yes),
        (dc("24 V DC"), dc("12 V DC"), vec![Changeover], Meet::Yes),
        (
            ("l1", "400 V AC"),
            ("l", "230 V AC"),
            vec![Breaker, FreePin],
            Meet::Yes,
        ),
        (
            ("l", "230 V AC"),
            ("l1", "400 V AC"),
            vec![Breaker, FreePin],
            Meet::Yes,
        ),
        (("l1", "230 V AC"), ("l1", "400 V AC"), one(), Meet::Yes),
        (("l1", "400 V AC"), ("l1", "230 V AC"), one(), Meet::Yes),
        (
            ("l1", "230 V AC"),
            ("l", "400 V AC"),
            vec![Breaker, FreePin],
            Meet::No,
        ),
        (("l1", "400 V AC"), ("l", "110 V AC"), vec![Breaker], Meet::No),
        (dc("24 V DC"), ("", "24 V AC"), vec![Wire, Breaker], Meet::No),
        (dc("24 V DC"), dc("24 V"), vec![Wire, Breaker], Meet::Yes),
        (("m", "24 V DC"), ("m", "12 V DC"), one(), Meet::Yes),
        (supply, dc("24 V DC"), vec![Wire, Breaker], Meet::Yes),
    ]
}

/// A drawing of two places, the first with what stands there.
struct Drawing {
    s: ShellModel,
    /// The clamps of the two places, or the free pin alone at the second.
    here: Vec<TableCp>,
    there: Vec<TableCp>,
    /// The device between them.
    device: String,
}

fn infeed((conductor, volts): Side) -> Value {
    json!({"system": "supply_own", "conductors": [{"name": "Feed", "conductor": conductor, "voltage": volts}]})
}

/// What the clamp `cp` is labelled now: a wire at a terminal adds its clamp's letter.
fn label(s: &ShellModel, cp: &TableCp) -> String {
    let t = tables(s);
    let at = t
        .cps
        .iter()
        .find(|c| (c.function, c.idx) == (cp.function, cp.idx));
    at.expect("the clamp").label.clone()
}

/// What joins the places: all of it, but for its last step where `open`, which [`close`] takes.
fn draw(tmp: &Tmp, stands: Side, join: Join) -> Drawing {
    let mut s = project(tmp);
    let names: &[&str] = if join == Join::Bridge { &["1", "2"] } else { &["1"] };
    strip(&mut s, names, (12, 24), (4, 0), 0);
    let ends = |s: &ShellModel| -> Vec<Vec<TableCp>> { terminals(s).iter().map(|r| clamps(s, r)).collect() };
    let here = ends(&s)[0].clone();
    if stands.0 == "supply" {
        let tag = place(&mut s, &json!({ "part": SUPPLY }), (30, 10));
        wire(&mut s, &[&format!("{tag}:+1"), &here[0].label]);
    } else {
        let _ = float(&mut s, infeed(stands), here[0].at);
        assert_eq!(marks(&s).len(), 1, "{}", toast(&s));
    }
    let mut device = String::new();
    let mut from = here[1].label.clone();
    let through: &[(Value, &str, &str)] = &match join {
        Join::Breaker | Join::FreePin => vec![(json!({"part": "EW-GEN-MCB-1"}), "1", "2")],
        Join::Fuse => vec![(json!({"part": "EW-GEN-FUS-1"}), "1", "2")],
        Join::Contact => vec![(json!({"part": "EW-GEN-RLY-1", "template": 1}), "11", "14")],
        Join::Changeover => vec![(json!({"part": "EW-GEN-RLY-1", "template": 1}), "12", "14")],
        Join::TwoDevices => vec![
            (json!({"part": "EW-GEN-MCB-1"}), "1", "2"),
            (json!({"part": "EW-GEN-FUS-1"}), "1", "2"),
        ],
        Join::Wire | Join::Bridge | Join::Pages => Vec::new(),
    };
    for (i, (part, a, b)) in through.iter().enumerate() {
        device = place(&mut s, part, (12, 34 + 10 * i64::try_from(i).expect("few")));
        wire(&mut s, &[&from, &format!("{device}:{a}")]);
        from = format!("{device}:{b}");
    }
    if join == Join::Changeover {
        let lamp = place(&mut s, &json!({"part": "EW-GEN-RLY-1", "template": 0}), (30, 50));
        wire(&mut s, &[&format!("{device}:11"), &format!("{lamp}:A1")]);
    }
    let there = match join {
        Join::Bridge => ends(&s)[1].clone(),
        Join::FreePin => {
            let pin = tables(&s).cps.iter().find(|c| c.label == from).cloned();
            vec![pin.expect("the free pin")]
        }
        Join::Pages => {
            goto(&mut s, "102");
            strip(&mut s, &["1"], (12, 24), (4, 0), 0);
            ends(&s)[0].clone()
        }
        _ => {
            strip(&mut s, &["1"], (44, 24), (4, 0), 0);
            let new = |e: &Vec<TableCp>| e[0].function != here[0].function;
            ends(&s).into_iter().find(new).expect("the second strip")
        }
    };
    Drawing {
        s,
        here,
        there,
        device,
    }
}

/// The step that joins the two places.
fn close(d: &mut Drawing, join: Join) {
    let s = &mut d.s;
    let from = |pin: &str| format!("{}:{pin}", d.device);
    let there = label(s, d.there.last().expect("a clamp"));
    match join {
        Join::Wire => {
            let here = label(s, &d.here[1]);
            wire(s, &[&here, &there]);
        }
        Join::Bridge => {
            let both = terminals(s);
            select(s, &both);
            done(s, "strip.bridge", json!({}));
        }
        Join::Pages => {
            point(s, "Feed", &d.there[1], "target");
            goto(s, "101");
            point(s, "Feed", &d.here[1], "source");
            goto(s, "102");
        }
        Join::Breaker | Join::Fuse | Join::TwoDevices => wire(s, &[&from("2"), &there]),
        Join::Contact | Join::Changeover => wire(s, &[&from("14"), &there]),
        Join::FreePin => {}
    }
}

/// Two voltages meet or they do not, whichever is drawn last: an infeed that does not is refused with S18, a wire is
/// EW-POT-001 with both voltages, across a device with its tag. A conductor that comes in on a potential of its own name
/// leaves it the voltage it has.
#[test]
fn two_voltages_meet_in_either_order() {
    let mut wrong = Vec::new();
    for (i, (stands, comes, joins, meet)) in meetings().into_iter().enumerate() {
        for join in joins {
            let row = format!("{comes:?} on {stands:?} by {join:?}");
            let tmp = Tmp::new(&format!("voltage-meet-{i}-{join:?}"));
            let mut d = draw(&tmp, stands, join);
            close(&mut d, join);
            let had = marks(&d.s).len();
            let at = d.there[0].at;
            let there = label(&d.s, &d.there[0]);
            let before = read(&mut d.s, &there).0;
            let _ = float(&mut d.s, infeed(comes), at);
            let said = toast(&d.s);
            let placed = marks(&d.s).len() > had;
            if meet == Meet::Yes {
                let findings = found(&tmp, &mut d.s);
                let conflict = findings.iter().any(|f| f.starts_with("EW-POT-001"));
                if !placed || conflict {
                    wrong.push(format!("{row}, the infeed last: {placed} {said:?} {findings:?}"));
                }
                if placed && [Join::Wire, Join::Bridge, Join::Pages].contains(&join) {
                    let there = label(&d.s, &d.there[0]);
                    let now = read(&mut d.s, &there).0;
                    if now != before {
                        wrong.push(format!("{row}: the potential had {before} and has {now}"));
                    }
                }
            } else {
                let there = format!(
                    "but Feed at {} has {}",
                    d.there[0].label.split('/').next().unwrap_or_default(),
                    stands.1
                );
                let named = stands.0 == "supply" || join != Join::FreePin || said.contains(&there);
                if placed || !said.starts_with(&format!("Feed comes in with {}, but ", comes.1)) || !named {
                    wrong.push(format!("{row}, the infeed last: {placed} {said:?}"));
                }
            }
            d.s.shutdown();
            if join == Join::FreePin {
                continue;
            }

            let tmp = Tmp::new(&format!("voltage-meet-{i}-{join:?}-wire"));
            let mut d = draw(&tmp, stands, join);
            let at = d.there[0].at;
            let _ = float(&mut d.s, infeed(comes), at);
            close(&mut d, join);
            let conflicts: Vec<String> = (found(&tmp, &mut d.s).into_iter())
                .filter(|f| f.starts_with("EW-POT-001"))
                .collect();
            let volts = |f: &String| f.contains(stands.1) && f.contains(comes.1) && f.contains(&d.device);
            let right = match meet {
                Meet::Yes => conflicts.is_empty(),
                Meet::No => conflicts.len() == 1 && volts(&conflicts[0]),
            };
            if !right {
                wrong.push(format!("{row}, the wire last: {conflicts:?}"));
            }
            d.s.shutdown();
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
