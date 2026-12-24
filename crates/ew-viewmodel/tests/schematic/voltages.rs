// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A voltage at an end (doc 08 §14.13): the table of that section, a case a row, by what a person does. The return of a
//! source he makes in Parts is wired, read in Properties and in the wire list.

use crate::common;
use crate::infeeds::{clamps, goto, shown};
use crate::supply_form::{strip, terminals, wire};

use common::{Tmp, cursor, done, grid_point, make_project, own_open, tables};
use ew_api::checks::CheckMode;
use ew_api::library::LibraryTiers;
use ew_api::output::{RowExport, row_export};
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
    if says("connection/derived.csa", "No supply reaches this wire") {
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
    make(&mut s, &RETURNS[1], "SOURCE");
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
