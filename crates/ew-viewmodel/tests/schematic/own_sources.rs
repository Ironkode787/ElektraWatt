// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sources a person makes in Parts (doc 08 §14.6 rule 1): each is made by the fields of the window, placed and wired
//! to a breaker and a coil, and what its pins give stands at each potential, in the name offered, in Fed from and in the
//! check. The supply that comes in from outside is walked in `supply_walk.rs`.

use crate::common;
use crate::infeeds::{G9, clamps, float, goto, shown};
use crate::supply_form::{saved, strip, terminals, wire};

use common::{Tmp, cursor, done, grid_point, make_project, own_open, toast};
use ew_api::checks::CheckMode;
use ew_api::library::LibraryTiers;
use ew_viewmodel::properties::{chip_text, find_row};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

/// A source: how it is drawn, what goes in, and what each output is named, carries and gives.
pub(crate) struct Source {
    number: &'static str,
    /// The starter part it is a copy of, its pins renamed in their order; `None` for a box of his own.
    of: Option<&'static str>,
    inputs: &'static [&'static str],
    outputs: &'static [Out],
}

pub(crate) struct Out {
    pin: &'static str,
    carries: &'static str,
    gives: &'static str,
    /// The name its potential is offered; its return is offered one too.
    offered: &'static str,
}

const fn out(pin: &'static str, carries: &'static str, gives: &'static str, offered: &'static str) -> Out {
    Out {
        pin,
        carries,
        gives,
        offered,
    }
}

/// The last output of each is the return of the others.
pub(crate) const SOURCES: &[Source] = &[
    Source {
        number: "ONE",
        of: None,
        inputs: &["L", "N", "PE"],
        outputs: &[out("+", "l_plus", "48 V DC", "48V"), out("-", "m", "0 V", "0V")],
    },
    Source {
        number: "TWO",
        of: None,
        inputs: &["L", "N", "PE"],
        outputs: &[
            out("V1", "l_plus", "24 V DC", "24V"),
            out("V2", "l_plus", "12 V DC", "12V"),
            out("COM", "m", "0 V", "0V"),
        ],
    },
    // A copy of the starter supply of two plus and two minus: the third stands at the place of a minus.
    Source {
        number: "THREE",
        of: Some("EW-GEN-PSU-1"),
        inputs: &["L", "N", "PE"],
        outputs: &[
            out("+24V", "l_plus", "24 V DC", "24V"),
            out("+12V", "l_plus", "12 V DC", "12V"),
            out("+5V", "l_plus", "5 V DC", "5V"),
            out("0V", "m", "0 V", "0V"),
        ],
    },
    Source {
        number: "TRAFO",
        of: None,
        inputs: &["1", "2"],
        outputs: &[out("3", "l", "24 V AC", "24VAC"), out("4", "n", "0 V", "N")],
    },
    Source {
        number: "UPS",
        of: None,
        inputs: &["L", "N"],
        outputs: &[out("L'", "l", "230 V AC", "230VAC"), out("N'", "n", "0 V", "N")],
    },
    Source {
        number: "BATTERY",
        of: None,
        inputs: &[],
        outputs: &[
            out("+", "l_plus", "12 V DC", "12V"),
            out("-", "l_minus", "0 V", "L-"),
        ],
    },
];

/// A supply whose part does not say what its outputs give.
const QUIET: &Source = &Source {
    number: "QUIET",
    of: None,
    inputs: &[],
    outputs: &[out("+24V", "l_plus", "", ""), out("0V", "m", "", "")],
};

/// A project with My parts of its own under `tmp`.
pub(crate) fn project(tmp: &Tmp) -> ShellModel {
    let mut s = shell(tmp);
    let pages = [("101", "multi_line", "Source")];
    make_project(&mut s, &tmp.0.join("new.ew"), &pages);
    goto(&mut s, "101");
    s
}

/// The project in `dir`, opened again.
fn project_at(tmp: &Tmp, dir: &std::path::Path) -> ShellModel {
    let mut s = shell(tmp);
    done(&mut s, "file.open", json!({ "dir": dir }));
    goto(&mut s, "101");
    s
}

fn shell(tmp: &Tmp) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    ShellModel::new(Mode::Headless, tmp.config().with_libraries(Some(mine)))
}

pub(crate) fn field(s: &mut ShellModel, field: &str, value: &str) {
    done(s, "parts.field", json!({"field": field, "value": value}));
}

pub(crate) fn part(s: &mut ShellModel, start: &str, number: &str) {
    done(s, "parts.new", json!({"start": start}));
    field(s, "manufacturer", "Example");
    field(s, "part_number", number);
}

pub(crate) fn save(s: &mut ShellModel) {
    done(s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "saved: {:?}", s.dialog());
    done(s, "parts.back", json!({}));
}

/// The part of `source`, made in Parts.
pub(crate) fn make(s: &mut ShellModel, source: &Source) {
    let pins: Vec<&str> = source
        .inputs
        .iter()
        .copied()
        .chain(source.outputs.iter().map(|o| o.pin))
        .collect();
    if let Some(starter) = source.of {
        own_open(s, starter, source.number);
        let sheet = &s
            .parts_place()
            .and_then(|p| p.sheet.as_ref())
            .expect("a sheet")
            .sheet;
        let had: Vec<u16> = sheet.pins.iter().map(|p| p.idx).collect();
        for (idx, name) in had.into_iter().zip(&pins) {
            done(s, "part.pin", json!({"pin": idx, "name": name}));
        }
    } else {
        part(s, "box", source.number);
        for pin in &pins {
            done(s, "part.pin", json!({"add": true, "name": pin}));
        }
    }
    for o in source.outputs {
        let sheet = &s
            .parts_place()
            .and_then(|p| p.sheet.as_ref())
            .expect("a sheet")
            .sheet;
        let idx = sheet.pins.iter().find(|p| p.name == o.pin).expect("the pin").idx;
        done(
            s,
            "part.pin",
            json!({"pin": idx, "role": o.carries, "gives": o.gives}),
        );
    }
    save(s);
}

/// A box of one's own with the pins `pins`, each with what it carries.
pub(crate) fn own_box(s: &mut ShellModel, number: &str, pins: &[(&str, &str)]) {
    part(s, "box", number);
    for (idx, (name, role)) in pins.iter().enumerate() {
        done(s, "part.pin", json!({"add": true, "name": name}));
        if !role.is_empty() {
            done(s, "part.pin", json!({"pin": idx, "role": role}));
        }
    }
    save(s);
}

pub(crate) fn back_to_the_page(s: &mut ShellModel) {
    while s.parts_place().is_some() {
        done(s, "parts.back", json!({}));
    }
}

/// A relay of one's own whose coil takes `volts`.
fn relay(s: &mut ShellModel, volts: &str) {
    part(s, "device", &format!("RLY-{volts}"));
    field(s, "tech:coil_voltage", &format!("{volts} V"));
    done(s, "parts.row", json!({"table": "pieces"}));
    field(s, "pieces[0].what", "ew.fn.coil");
    field(s, "pieces[0].pins", "A1, A2");
    save(s);
}

/// Places the part `number` at the grid point `k`; the tag of its device.
pub(crate) fn place(s: &mut ShellModel, number: &str, k: (i64, i64)) -> String {
    let had: Vec<_> = common::tables(s).reps.iter().map(|r| r.id).collect();
    done(s, "tool.place", json!({}));
    done(s, "place.pick", json!({"part": number}));
    let p = grid_point(s, k);
    cursor(s, p);
    done(s, "canvas.activate", json!({"alt": true}));
    done(s, "tool.select", json!({}));
    let t = common::tables(s);
    let rep = t.reps.iter().find(|r| !had.contains(&r.id)).expect("placed").id;
    let cp = t.cps.iter().find(|c| c.rep == rep).expect("a pin");
    cp.label.split(':').next().expect("a tag").to_owned()
}

/// The name offered for the wire on the pin labelled `pin`, and whether it is a new potential's.
fn offered(tmp: &Tmp, s: &mut ShellModel, pin: &str) -> (String, bool) {
    let t = common::tables(s);
    let cp = t.cps.iter().find(|c| c.label == pin);
    let wire = *cp
        .unwrap_or_else(|| panic!("no pin {pin}"))
        .connections
        .first()
        .expect("a wire");
    let offer = saved(tmp, s).potential_offer(wire).expect("an offer");
    (offer.name, offer.new)
}

/// The open findings of `rule` in the project, by their message.
pub(crate) fn found(tmp: &Tmp, s: &mut ShellModel, rule: &str) -> Vec<String> {
    let session = saved(tmp, s);
    let report = session.check(session.online_scheme(), CheckMode::Online);
    let of = report.findings.iter().filter(|f| f.is_open() && f.rule == rule);
    of.map(ew_api::checks::Finding::message).collect()
}

/// Every source of one's own: each output's potential has the voltage and the current its pin gives, its wire is offered
/// the name of that, it is fed from the source, and a coil for that voltage is right where one for another is not. A
/// breaker behind the first output is fed.
#[test]
fn r16_r17_r18_a_source_of_ones_own_feeds_what_is_wired_to_it() {
    for source in SOURCES {
        let n = source.number;
        let tmp = Tmp::new(&format!("own-source-{n}"));
        let mut s = project(&tmp);
        make(&mut s, source);
        let (back, given) = source.outputs.split_last().expect("a return");
        let volts = |o: &Out| o.gives.split(' ').next().expect("a number").to_owned();
        for o in given {
            relay(&mut s, &volts(o));
        }
        relay(&mut s, "99");
        while s.parts_place().is_some() {
            done(&mut s, "parts.back", json!({}));
        }
        let tag = place(&mut s, n, (30, 16));
        let breaker = place(&mut s, "EW-GEN-MCB-1", (14, 40));
        let mut wrong = String::new();
        for (i, o) in given.iter().enumerate() {
            let x = 24 + 10 * i64::try_from(i).expect("few");
            let coil = place(&mut s, &format!("RLY-{}", volts(o)), (x, 44));
            let pin = format!("{tag}:{}", o.pin);
            // The first output goes by the breaker.
            let to = if i == 0 {
                format!("{breaker}:1")
            } else {
                format!("{coil}:A1")
            };
            wire(&mut s, &[&pin, &to]);
            assert_eq!(offered(&tmp, &mut s, &pin), (o.offered.to_owned(), true), "{n}");
            if i == 0 {
                wire(&mut s, &[&format!("{breaker}:2"), &format!("{coil}:A1")]);
                wrong = coil.clone();
            }
            wire(&mut s, &[&format!("{coil}:A2"), &format!("{tag}:{}", back.pin)]);
            for at in [pin, to] {
                done(&mut s, "potential.show", json!({"at": at}));
                assert_eq!(shown(&s, "potential_def/voltage"), o.gives, "{n} {at}");
                assert_eq!(
                    shown(&s, "potential_def/derived.fed_from"),
                    format!("{tag}, output {}", o.gives),
                    "{n} {at}"
                );
            }
        }
        assert_eq!(
            found(&tmp, &mut s, "EW-FL-009"),
            Vec::<String>::new(),
            "{n}: every coil fits"
        );
        let unfed = found(&tmp, &mut s, "EW-POT-023");
        assert!(unfed.iter().all(|m| !m.contains(&breaker)), "{n}: {unfed:?}");
        assert_eq!(found(&tmp, &mut s, "EW-POT-001"), Vec::<String>::new(), "{n}");
        // A coil for another voltage beside the first.
        let other = place(&mut s, "RLY-99", (14, 52));
        wire(&mut s, &[&format!("{wrong}:A1"), &format!("{other}:A1")]);
        wire(&mut s, &[&format!("{other}:A2"), &format!("{tag}:{}", back.pin)]);
        let said = found(&tmp, &mut s, "EW-FL-009");
        assert!(
            said.len() == 1 && said[0].contains(&volts(&given[0])),
            "{n}: {said:?}"
        );
        s.shutdown();
    }
}

/// Save in Parts of a part in use says what its Gives did to the wires, for a part of My parts and for one that is in
/// the project alone (doc 08 §14.4 rule 9): the wires changed their colour without a word.
#[test]
fn a_save_that_changes_wires_says_so() {
    let tmp = Tmp::new("own-source-save-wires");
    let mut s = project(&tmp);
    done(&mut s, "project.colour_profile", json!({"profile": "sample"}));
    make(&mut s, QUIET);
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    let tag = place(&mut s, "QUIET", (40, 16));
    strip(&mut s, &["1", "2"], (12, 30), (4, 0), 0);
    for (r, pin) in terminals(&s).iter().zip(["+24V", "0V"]) {
        let to = clamps(&s, r)[1].label.clone();
        wire(&mut s, &[&format!("{tag}:{pin}"), &to]);
    }
    let gives = |s: &mut ShellModel, volts: &str| {
        done(s, "parts.open", json!({"part": "QUIET"}));
        for (idx, text) in [(0, volts), (1, if volts.is_empty() { "" } else { "0 V" })] {
            done(s, "part.pin", json!({"pin": idx, "gives": text}));
        }
        done(s, "parts.save", json!({}));
        let said = toast(s);
        while s.parts_place().is_some() {
            done(s, "parts.back", json!({}));
        }
        said
    };
    let mine = gives(&mut s, "24 V DC");
    assert!(
        mine.contains("My parts") && mine.contains(" changed from "),
        "{mine}"
    );
    // Where Save asks first, as a pin with a wire takes another name, the question names what the pin gives too.
    done(&mut s, "parts.open", json!({"part": "QUIET"}));
    done(
        &mut s,
        "part.pin",
        json!({"pin": 0, "name": "P24", "gives": "12 V DC"}),
    );
    let asked = common::save_asked(&mut s).join(" ");
    assert!(
        asked.contains("P24 \u{b7} Gives: 24 V DC \u{2192} 12 V DC"),
        "{asked}"
    );
    assert!(!asked.contains("Carries"), "{asked}");
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    done(&mut s, "file.save", json!({}));
    s.shutdown();
    // On another computer, whose My parts does not have it.
    let other = Tmp::new("own-source-save-wires-other");
    let mut s = project_at(&other, &tmp.0.join("new.ew"));
    let here = gives(&mut s, "");
    assert!(
        here.contains("saved in this project") && here.contains(" changed from "),
        "{here}"
    );
    s.shutdown();
}

/// An output of a box whose part does not say what it gives (every own supply made before Gives) reads as fed from
/// nothing, and Properties offers Gives in Parts beside the supply that could come in; its return does not (doc 08 §14.4
/// rule 7). Once given, the potential is fed by it and the offer is gone.
#[test]
fn an_output_that_does_not_say_what_it_gives_offers_gives() {
    let tmp = Tmp::new("own-source-silent");
    let mut s = project(&tmp);
    make(&mut s, QUIET);
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    let tag = place(&mut s, "QUIET", (40, 16));
    strip(&mut s, &["1", "2"], (12, 30), (4, 0), 0);
    for (r, pin) in terminals(&s).iter().zip(["+24V", "0V"]) {
        let to = clamps(&s, r)[1].label.clone();
        wire(&mut s, &[&format!("{tag}:{pin}"), &to]);
    }
    const GIVES: &str = "potential_def/derived.gives";
    let offers = |s: &mut ShellModel, pin: &str| {
        done(s, "potential.show", json!({"at": format!("{tag}:{pin}")}));
        find_row(s.property_grid().sheet().expect("a sheet"), GIVES).is_some()
    };
    assert!(!offers(&mut s, "0V"));
    assert!(offers(&mut s, "+24V"));
    assert_eq!(shown(&s, "potential_def/derived.fed_from"), "nothing");
    assert_eq!(shown(&s, GIVES), format!("not given at {tag}:+24V"));
    done(&mut s, "props.follow", json!({"row": GIVES}));
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
    assert_eq!(
        (open.sheet.text("part_number"), open.field),
        ("QUIET", Some("cp_pattern[].output.voltage"))
    );
    done(&mut s, "part.pin", json!({"pin": 0, "gives": "24 V DC"}));
    save(&mut s);
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    assert!(!offers(&mut s, "+24V"));
    assert_eq!(
        shown(&s, "potential_def/derived.fed_from"),
        format!("{tag}, output 24 V DC")
    );
    s.shutdown();
}

/// A source shares its 0 V with a supply that comes in: Fed from of that potential reads both, and the 24 V of the two
/// are two potentials.
#[test]
fn r13_a_source_shares_its_return_with_a_supply_that_comes_in() {
    let tmp = Tmp::new("own-source-shared");
    let mut s = project(&tmp);
    make(&mut s, &SOURCES[1]);
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    let tag = place(&mut s, "TWO", (40, 16));
    strip(&mut s, &["1", "2"], (12, 30), (4, 0), 0);
    let common = clamps(&s, &terminals(&s)[1]);
    wire(&mut s, &[&format!("{tag}:COM"), &common[1].label]);
    let supply = json!({"system": "supply_dc", "location": "UPS", "device": "-G9"});
    let first = clamps(&s, &terminals(&s)[0])[0].at;
    assert_eq!(float(&mut s, supply, first), Outcome::Done, "{}", toast(&s));
    done(&mut s, "potential.show", json!({"at": common[1].label}));
    let fed = shown(&s, "potential_def/derived.fed_from");
    assert!(fed.contains(G9) && fed.contains(&tag), "{fed}");
    assert_eq!(found(&tmp, &mut s, "EW-POT-001"), Vec::<String>::new());
    // The type alone, chosen in Properties, names the output's potential by what it gives.
    let pin = format!("{tag}:V2");
    wire(&mut s, &[&pin, &format!("{tag}:L")]);
    done(&mut s, "potential.show", json!({"at": pin}));
    done(
        &mut s,
        "props.set",
        json!({"row": "potential_def/ptype", "value": "l_plus"}),
    );
    assert_eq!(shown(&s, "potential_def/name"), "12V");
    s.shutdown();
}

/// A potential that is named 24V alone is one of 24 V: it is not offered to an output that gives 12 V DC, and is to one
/// that gives 24 V DC (doc 08 §14.6 rule 3).
#[test]
fn an_offer_reads_the_voltage_a_name_states() {
    let tmp = Tmp::new("own-source-offer");
    let mut s = project(&tmp);
    make(&mut s, &SOURCES[1]);
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    let tag = place(&mut s, "TWO", (40, 16));
    strip(&mut s, &["1", "2", "3"], (12, 40), (4, 0), 0);
    let ends: Vec<_> = terminals(&s).iter().map(|r| clamps(&s, r)).collect();
    crate::infeeds::point(&mut s, "24V", &ends[0][0], "target");
    for (pin, to, offer) in [("V2", 1, ("12V", true)), ("V1", 2, ("24V", false))] {
        let pin = format!("{tag}:{pin}");
        wire(&mut s, &[&pin, &ends[to][0].label]);
        assert_eq!(offered(&tmp, &mut s, &pin), (offer.0.to_owned(), offer.1));
    }
    s.shutdown();
}

/// A project as it stood before these rules (doc 08 §14.12): a potential named L+, two marks on one potential, a supply
/// whose outputs are named +24V and +12V and whose part says nothing of what they give. It opens and saves without a
/// changed file, keeps every name, reads both origins, gives each output the voltage of its name, and offers its next
/// 24 V supply the potential it has.
#[test]
fn r16_a_project_that_stands_keeps_its_names() {
    let tmp = Tmp::new("own-source-stands");
    let mut s = project(&tmp);
    for number in ["OLD", "NEXT"] {
        own_open(&mut s, "EW-GEN-PSU-1", number);
        let sheet = &s
            .parts_place()
            .and_then(|p| p.sheet.as_ref())
            .expect("a sheet")
            .sheet;
        let had: Vec<u16> = sheet.pins.iter().map(|p| p.idx).collect();
        let names = ["L", "N", "PE", "+24V", "+12V", "0V", "0V2"];
        for (idx, name) in had.into_iter().zip(names) {
            done(&mut s, "part.pin", json!({"pin": idx, "name": name}));
        }
        save(&mut s);
    }
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    let old = place(&mut s, "OLD", (40, 16));
    let next = place(&mut s, "NEXT", (40, 32));
    strip(&mut s, &["1", "2", "3", "4", "5"], (8, 40), (4, 0), 0);
    let ends: Vec<_> = terminals(&s).iter().map(|r| clamps(&s, r)).collect();
    let low = |i: usize| ends[i][1].label.clone();
    // Two marks on two potentials, joined by a wire afterwards: one potential with two marks.
    for (i, device) in [(0, "-X0"), (1, "-G9")] {
        let supply = json!({"system": "supply_own", "names": "PE", "location": "Supply", "device": device});
        assert_eq!(
            float(&mut s, supply, ends[i][0].at),
            Outcome::Done,
            "{}",
            toast(&s)
        );
    }
    wire(&mut s, &[&low(0), &low(1)]);
    for (pin, to) in [("+24V", 2), ("+12V", 3)] {
        wire(&mut s, &[&format!("{old}:{pin}"), &low(to)]);
    }
    done(&mut s, "potential.show", json!({"at": low(2)}));
    done(
        &mut s,
        "props.set",
        json!({"row": "potential_def/name", "value": "L+"}),
    );
    done(&mut s, "file.save", json!({}));
    s.shutdown();

    let dir = tmp.0.join("new.ew");
    let mut s = project_at(&tmp, &dir);
    let before = files(&dir);
    done(&mut s, "file.save", json!({}));
    assert_eq!(
        files(&dir),
        before,
        "nothing is written into a project that stands"
    );
    let read = |s: &mut ShellModel, at: &str, row: &str| {
        done(s, "potential.show", json!({ "at": at }));
        shown(s, row)
    };
    assert_eq!(read(&mut s, &low(2), "potential_def/name"), "L+");
    assert_eq!(read(&mut s, &low(2), "potential_def/voltage"), "24 V DC");
    assert_eq!(read(&mut s, &low(3), "potential_def/voltage"), "12 V DC");
    let sheet = s.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, "potential_def/voltage").expect("Voltage");
    let chip = chip_text(&row.provenance);
    assert!(
        chip.ends_with(&format!("what output +12V of {old} gives")),
        "{chip}"
    );
    let fed = read(&mut s, &low(0), "potential_def/derived.fed_from");
    assert_eq!(fed, "+Supply / -X0, +Supply / -G9");
    let pin = format!("{next}:+24V");
    wire(&mut s, &[&pin, &low(4)]);
    assert_eq!(offered(&tmp, &mut s, &pin), ("L+".to_owned(), false));
    s.shutdown();
}

/// Every file of the project in `dir` with its bytes.
fn files(dir: &std::path::Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    let mut open = vec![dir.to_owned()];
    while let Some(d) = open.pop() {
        for e in std::fs::read_dir(d).expect("a folder").flatten() {
            if e.path().is_dir() {
                open.push(e.path());
            } else {
                out.insert(e.path(), std::fs::read(e.path()).expect("a file"));
            }
        }
    }
    out
}
