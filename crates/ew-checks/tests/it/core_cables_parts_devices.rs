// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EW-CORE rules of cables, parts and devices (EW-CORE-031, -032, -034, -036, -037, -041 to
//! -045, -048), EW-CORE-008's `form` half and the canonical finding order. One positive and one
//! negative fixture per rule, prevent rules refusing the candidate and only it, and the ID-permutation tests.

use crate::common;

use common::*;
use ew_checks::{CheckMode, PRE_DELIVERY, Severity, prevent, run};
use ew_derive::Q;
use ew_model::Model;
use ew_schema::{AnyId, Kind};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------------------------------------
// Cables

/// A conductor `n` of cable `cable` with core identification `core` and extra members.
fn conductor(fx: &mut Fx, n: u128, cable: u128, core: &str, extra: &Value) {
    let mut r = json!({"$k": "conductor", "id": us(n), "cable": us(cable), "core": core});
    if let Some(m) = extra.as_object() {
        for (k, v) in m {
            r[k] = v.clone();
        }
    }
    fx.push(r);
}

fn colour_profile() -> Value {
    json!({"colour_profile": {"key": "k", "codes": [{"code": "DBU", "base": "BU", "shade": "dark"}],
        "rows": [{"colour": ["DBU"]}]}})
}

fn colours_fx(settings: Value, c2: Value) -> Fx {
    let mut fx = Fx::new();
    fx.settings = settings;
    fx.cable(0x6000, 1);
    conductor(
        &mut fx,
        0x6001,
        0x6000,
        "1",
        &json!({"colour": [{"foreign": "BR"}]}),
    );
    conductor(&mut fx, 0x6002, 0x6000, "2", &json!({"colour": c2}));
    conductor(&mut fx, 0x6003, 0x6000, "3", &json!({"colour": ["GN", "YE"]}));
    fx
}

fn colours(settings: Value, c2: Value) -> Model {
    colours_fx(settings, c2).build()
}

/// EW-CORE-031: a foreign code and a company code the profile does not declare are errors; IEC codes and a declared
/// company code are not.
#[test]
fn core031_reports_foreign_and_undeclared_company_colours() {
    let f = findings_of(&colours(Value::Null, json!(["DBU"])), "EW-CORE-031");
    assert_eq!(
        texts(&f),
        [
            (
                "-W1 1".to_owned(),
                "the colour BR of core -W1 1 is not valid. \"BR\" is not an IEC 60757 code or a company code of the colour profile."
                    .to_owned()
            ),
            (
                "-W1 2".to_owned(),
                "the colour DBU of core -W1 2 is not valid. \"DBU\" is not an IEC 60757 code or a company code of the colour profile."
                    .to_owned()
            ),
        ]
    );
    assert_eq!(f[0].code, "003031");
    assert_eq!(f[0].severity, Severity::Error);
    assert_eq!(f[0].discriminator, "colour");
    assert_eq!(targets(&f[0]), [(Kind::Conductor, uid(0x6001))]);
    // With the profile declaring DBU only the foreign code is left.
    let f = findings_of(&colours(colour_profile(), json!(["DBU"])), "EW-CORE-031");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].subject_english(), "-W1 1");
}

/// EW-CORE-031 prevent: a batch that gives a touched core a foreign colour is refused; a foreign colour a lenient
/// import committed, left alone or touched without a colour change, is not.
#[test]
fn core031_prevent_refuses_a_new_invalid_colour_only() {
    let before = colours(Value::Null, json!(["BK"]));
    let after = colours(Value::Null, json!([{"foreign": "XX"}]));
    let key = (Kind::Conductor, uid(0x6002));
    let v = prevent(&Q::new(&before), &Q::new(&after), &[key]);
    assert_eq!(v.len(), 1, "{v:#?}");
    assert_eq!(v[0].rule, "EW-CORE-031");
    assert_eq!(v[0].subject_english(), "-W1 2");
    // The held "BR" of core 1 is not refused when core 1 is touched without a change.
    let v = prevent(
        &Q::new(&before),
        &Q::new(&before),
        &[(Kind::Conductor, uid(0x6001))],
    );
    assert!(v.is_empty(), "{v:#?}");
    // But one foreign colour changed for another is a new one: refused.
    let invalid = colours(Value::Null, json!([{"foreign": "YY"}]));
    let v = prevent(&Q::new(&invalid), &Q::new(&after), &[key]);
    assert_eq!(v.len(), 1, "{v:#?}");
}

/// The cable `-W1` of a part of the cores 1, 2 and SH, without conductors.
fn cable_of_a_part() -> Fx {
    let mut fx = Fx::new();
    fx.part(
        0x7200,
        "CAB-3G1.5",
        &json!({"kind": "cable", "description": "Cable", "sections": {"cable_cores": [
            {"core": "1", "colour": ["BK"], "csa": "1.5"},
            {"core": "2", "colour": ["BU"], "csa": "1.5"},
            {"core": "SH", "shield": true}
        ]}}),
    );
    fx.cable(0x6000, 1);
    fx.with_parts(0x6000, &[0x7200]);
    fx
}

fn cable_with_part_fx(c1: &Value, extra_core: bool) -> Fx {
    let mut fx = cable_of_a_part();
    conductor(&mut fx, 0x6001, 0x6000, "1", c1);
    conductor(
        &mut fx,
        0x6002,
        0x6000,
        "2",
        &json!({"colour": ["BU"], "csa": "1.5"}),
    );
    conductor(&mut fx, 0x6004, 0x6000, "SH", &json!({"shield": true}));
    if extra_core {
        conductor(&mut fx, 0x6003, 0x6000, "3", &json!({}));
    }
    fx
}

fn cable_with_part(c1: &Value, extra_core: bool) -> Model {
    cable_with_part_fx(c1, extra_core).build()
}

/// EW-CORE-032: a core whose colour or cross-section differs from the part's core of its identification, and a core
/// the part does not define, are warnings; matching and unset members are not.
#[test]
fn core032_reports_cores_that_differ_from_the_cable_part() {
    let f = findings_of(
        &cable_with_part(&json!({"colour": ["BN"], "csa": "2.5"}), true),
        "EW-CORE-032",
    );
    assert_eq!(
        texts(&f),
        [
            (
                "-W1 1".to_owned(),
                "core -W1 1 differs from the core 1 of the cable part CAB-3G1.5: colour BN ≠ BK, cross-section 2.5 mm² ≠ 1.5 mm²"
                    .to_owned()
            ),
            (
                "-W1 3".to_owned(),
                "core -W1 3 is not a core of the cable part CAB-3G1.5".to_owned()
            ),
        ]
    );
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(f[0].code, "003032");
    assert_eq!(
        targets(&f[0]),
        [(Kind::Conductor, uid(0x6001)), (Kind::Part, uid(0x7200))]
    );
    assert!(findings_of(&cable_with_part(&json!({"csa": "1.5"}), false), "EW-CORE-032").is_empty());
    // A pair the part's core does not have.
    let f = findings_of(
        &cable_with_part(&json!({"colour": ["BK"], "csa": "1.5", "pair": 1}), false),
        "EW-CORE-032",
    );
    assert_eq!(
        texts(&f),
        [(
            "-W1 1".to_owned(),
            "core -W1 1 differs from the core 1 of the cable part CAB-3G1.5: pair 1 ≠ none".to_owned()
        )]
    );
}

/// EW-CORE-032: a core of the part the cable lacks and a core without the cross-section the part gives it are warnings,
/// each with the fix that gives the cable its part again.
#[test]
fn core032_reports_a_lacking_core_and_a_core_without_its_cross_section() {
    let mut fx = cable_of_a_part();
    conductor(&mut fx, 0x6001, 0x6000, "1", &json!({"colour": ["BK"]}));
    conductor(
        &mut fx,
        0x6002,
        0x6000,
        "2",
        &json!({"colour": ["BU"], "csa": "1.5"}),
    );
    let f = findings_of(&fx.build(), "EW-CORE-032");
    assert_eq!(
        texts(&f),
        [
            (
                "-W1 1".to_owned(),
                "core -W1 1 differs from the core 1 of the cable part CAB-3G1.5: cross-section none ≠ 1.5 mm²"
                    .to_owned()
            ),
            (
                "-W1 SH".to_owned(),
                "core -W1 SH of the cable part CAB-3G1.5 is missing from the cable".to_owned()
            ),
        ]
    );
    for finding in &f {
        let fix = finding.fix.as_ref().expect("a quick fix");
        assert_eq!(fix.command, "part.assign");
        assert_eq!(
            fix.params,
            json!({"devices": [us(0x6000)], "part": us(0x7200), "mode": "replace"})
        );
    }
    // Where wired cores do not fit the part (two ordinary cores available, three wired), the fix is not offered.
    let mut crowded = Fx::base();
    crowded.part(
        0x7200,
        "CAB-3G1.5",
        &json!({"kind": "cable", "description": "Cable", "sections": {"cable_cores": [
            {"core": "1", "colour": ["BK"], "csa": "1.5"},
            {"core": "2", "colour": ["BU"], "csa": "1.5"},
            {"core": "SH", "shield": true}
        ]}}),
    );
    crowded.cable(0x6000, 1);
    crowded.with_parts(0x6000, &[0x7200]);
    for (i, core) in [(0u128, "1"), (1, "2"), (2, "3")] {
        crowded.func_tagged(0x1001 + i * 2, (i * 2 + 1) as u32, P1);
        crowded.func_tagged(0x1002 + i * 2, (i * 2 + 2) as u32, P1);
        conductor(&mut crowded, 0x6001 + i, 0x6000, core, &json!({}));
        crowded.conn(
            0x2001 + i,
            P1,
            cp(0x1001 + i * 2),
            cp(0x1002 + i * 2),
            &json!({"kind": {"core": us(0x6001 + i)}}),
        );
    }
    let f = findings_of(&crowded.build(), "EW-CORE-032");
    assert!(!f.is_empty());
    assert!(
        f.iter().all(|finding| finding.fix.is_none()),
        "a fix that part.assign would refuse is not offered: {f:#?}"
    );
}

/// An external interruption point `n` (pairing name `name`) at location `+J-E-206`, wired to CP 0 of the function
/// `dev` by connection `conn`; `core` makes the connection a core of cable `-W9`.
pub(crate) fn external(fx: &mut Fx, n: u128, name: &str, dev: u128, conn: u128, core: Option<u128>) {
    fx.ip(n, P1, name, "target");
    let ext = n + 0x100;
    fx.rec_mut(&us(n))["kind"]["ip"]["external"] = json!(us(ext));
    fx.push(json!({"$k": "external_ref", "id": us(ext), "location": us(0x900), "device": "N1", "connection": name}));
    let extra = core.map_or(Value::Null, |c| json!({"kind": {"core": us(c)}}));
    fx.conn(conn, P1, cp(n), cp(dev), &extra);
}

fn supply_fx(cored: bool) -> Fx {
    let mut fx = Fx::base();
    fx.push(json!({"$k": "structure_node", "id": us(0x900), "aspect": "location", "code": "J-E-206"}));
    fx.func_tagged(0x1001, 1, P1);
    fx.func_tagged(0x1002, 2, P1);
    let core = if cored {
        fx.cable(0x6000, 9);
        conductor(&mut fx, 0x6001, 0x6000, "1", &json!({}));
        conductor(&mut fx, 0x6002, 0x6000, "2", &json!({}));
        [Some(0x6001), Some(0x6002)]
    } else {
        [None, None]
    };
    external(&mut fx, 0x3001, "L", 0x1001, 0x2001, core[0]);
    external(&mut fx, 0x3002, "N", 0x1002, 0x2002, core[1]);
    fx
}

fn supply(cored: bool) -> Model {
    supply_fx(cored).build()
}

/// EW-CORE-034 (D-19): the wired external points of one location without a cable are one warning naming the
/// location, the inside devices and the wires; cored wires are not reported.
#[test]
fn core034_reports_an_external_connection_without_cable() {
    let f = findings_of(&supply(false), "EW-CORE-034");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "003034");
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(f[0].subject_english(), "+J-E-206 → -1K1, -1K2");
    assert!(
        f[0].message()
            .starts_with("the external connection +J-E-206 → -1K1, -1K2 has no cable: wires "),
        "{}",
        f[0].message()
    );
    assert_eq!(f[0].page, Some(uid(P1).cast()));
    assert!(targets(&f[0]).contains(&(Kind::StructureNode, uid(0x900))));
    // It shows the wires Cable… takes, not the arrows they end at, and its fix opens the form on them.
    let wires = [uid(0x2001), uid(0x2002)];
    let shown: Vec<_> = (targets(&f[0]).into_iter())
        .filter(|(k, _)| *k != Kind::StructureNode)
        .collect();
    assert_eq!(shown, wires.map(|w| (Kind::Connection, w)));
    assert_eq!(fixed_wires(&f[0]), wires.map(|w| w.to_string()));
    assert!(findings_of(&supply(true), "EW-CORE-034").is_empty());
}

/// The location codes `+CAB`, laid out as a cabinet, and `+FLD`.
const CAB: u128 = 0x900;
const FLD: u128 = 0x901;
/// The strip `-X1` in the cabinet, and the device `-B1` outside it.
const STRIP: u128 = 0x100;
pub(crate) const SENSOR: u128 = 0x200;

/// `wires` single wires, each from a terminal of the strip `-X1` in the cabinet `+CAB` to its own symbol of the device
/// `-B1` in `+FLD`: `(page, extra)` is the page it is drawn on and the connection's extra members.
pub(crate) fn field_fx(wires: &[(u128, Value)]) -> Fx {
    let mut fx = Fx::base();
    for (n, code) in [(CAB, "CAB"), (FLD, "FLD")] {
        fx.push(json!({"$k": "structure_node", "id": us(n), "aspect": "location", "code": code}));
    }
    fx.push(json!({"$k": "layout_space", "id": us(0x910), "location": us(CAB)}));
    fx.strip(STRIP, 1).with("structure", json!({"location": us(CAB)}));
    fx.device(SENSOR, "B", Some(1))
        .with("structure", json!({"location": us(FLD)}));
    for (i, (page, extra)) in (1..).zip(wires) {
        let at = [20_000_000 * i as i64, 40_000_000];
        fx.drawn_terminal(STRIP + i, STRIP, &i.to_string(), 0x1000 + i, *page, at);
        fx.rec_mut(&us(STRIP + i))["structure"] = json!({"location": us(CAB)});
        fx.drawn_function(0x1100 + i, SENSOR, *page, [at[0], 80_000_000]);
        if i > 1 {
            fx.rec_mut(&us(0x1100 + i))["role"] = json!("aux");
        }
        fx.conn(0x2000 + i, *page, cp(0x1000 + i), cp(0x1100 + i), extra);
    }
    fx
}

/// The wires a finding's fix opens the Cable form on.
fn fixed_wires(f: &ew_checks::Finding) -> Vec<String> {
    let fix = f.fix.as_ref().expect("a fix");
    assert_eq!(fix.command, "cable.from_wires");
    serde_json::from_value(fix.params["wires"].clone()).expect("the wires")
}

/// EW-CORE-034 (doc 08 §7.7): the single wires from a cabinet to a device outside it are one finding per pair of devices
/// across the pages, a terminal by its strip, on the first page that draws one; its fix is on all of them.
#[test]
fn core034_names_the_field_wires_of_a_pair_across_pages_once() {
    let m = field_fx(&[(P2, none()), (P1, none()), (P2, none())]).build();
    let f = findings_of(&m, "EW-CORE-034");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].subject_english(), "-1X1 → +FLD-2B1");
    let said = f[0].message();
    assert!(
        said.starts_with("the wires from -1X1 to +FLD-2B1 are not in a cable: "),
        "{said}"
    );
    assert!(
        said.contains(" and ") && said.ends_with(". Make them cores of a cable."),
        "{said}"
    );
    let nl = &dutch(&m, "EW-CORE-034")[0];
    assert!(
        nl.starts_with("de draden van -1X1 naar +FLD-2B1 zitten niet in een kabel: "),
        "{nl}"
    );
    assert!(nl.ends_with(". Maak er aders van een kabel van."), "{nl}");
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(f[0].page, Some(uid(P1).cast()));
    let mut about: Vec<_> = [STRIP + 1, STRIP + 2, STRIP + 3, SENSOR]
        .map(|d| (Kind::Device, uid(d)))
        .into_iter()
        .chain([0x2001, 0x2002, 0x2003].map(|c| (Kind::Connection, uid(c))))
        .collect();
    about.sort();
    assert_eq!(
        targets(&f[0]),
        about,
        "the terminals at the wires, not the whole strip"
    );
    let mut wires = fixed_wires(&f[0]);
    wires.sort();
    assert_eq!(wires, [us(0x2001), us(0x2002), us(0x2003)]);
    // A wire more is the same finding: a waiver holds.
    let more = findings_of(
        &field_fx(&[(P2, none()), (P1, none()), (P2, none()), (P1, none())]).build(),
        "EW-CORE-034",
    );
    assert_eq!(more[0].fingerprint, f[0].fingerprint);
}

/// The wires that are a cable's cores are not named, the loose one beside them is; a pair within the cabinet, one with a
/// device that has no place, and a project without a layout have no field wires.
#[test]
fn core034_leaves_cores_and_the_wires_of_one_cabinet_alone() {
    let core = json!({"kind": {"core": us(0x6001)}});
    let mut fx = field_fx(&[(P1, core), (P1, none())]);
    fx.cable(0x6000, 9);
    conductor(&mut fx, 0x6001, 0x6000, "1", &json!({}));
    let f = findings_of(&fx.build(), "EW-CORE-034");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(
        f[0].message()
            .starts_with("the wire from -1X1 to +FLD-1B1 is not in a cable: ")
    );
    assert!(f[0].message().ends_with(". Make it a core of a cable."));
    assert_eq!(fixed_wires(&f[0]), [us(0x2002)]);
    for place in [json!({"location": us(CAB)}), json!({})] {
        let mut fx = field_fx(&[(P1, none()), (P1, none())]);
        fx.rec_mut(&us(SENSOR))["structure"] = place;
        assert!(findings_of(&fx.build(), "EW-CORE-034").is_empty());
    }
    let mut fx = field_fx(&[(P1, none()), (P1, none())]);
    fx.rec_mut(&us(0x910))["location"] = json!(us(FLD));
    fx.rec_mut(&us(SENSOR))["structure"] = json!({"location": us(CAB)});
    assert!(
        findings_of(&fx.build(), "EW-CORE-034").is_empty(),
        "both outside the cabinet laid out"
    );
}

/// A pair joined by one protective conductor alone is not named; with another wire beside it both are.
#[test]
fn core034_leaves_a_protective_conductor_on_its_own_alone() {
    let earth = |fx: &mut Fx| fx.def(0x5001, cp(0x1001), &json!({"ptype": "pe"}));
    let mut fx = field_fx(&[(P1, none())]);
    assert_eq!(
        findings_of(&fx.build(), "EW-CORE-034").len(),
        1,
        "a wire of another potential"
    );
    earth(&mut fx);
    assert!(findings_of(&fx.build(), "EW-CORE-034").is_empty());
    let mut fx = field_fx(&[(P1, none()), (P2, none())]);
    earth(&mut fx);
    let f = findings_of(&fx.build(), "EW-CORE-034");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(fixed_wires(&f[0]).len(), 2);
}

/// The wires between two cabinets are one finding, whichever way each is drawn.
#[test]
fn core034_names_the_wires_between_two_cabinets_once() {
    let mut fx = field_fx(&[(P1, none()), (P1, none())]);
    fx.push(json!({"$k": "layout_space", "id": us(0x911), "location": us(FLD)}));
    let wire = fx.rec_mut(&us(0x2002));
    let (a, b) = (wire["a"].clone(), wire["b"].clone());
    wire["a"] = b;
    wire["b"] = a;
    let f = findings_of(&fx.build(), "EW-CORE-034");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].subject_english(), "-1B1 → +CAB-1X1");
    assert_eq!(fixed_wires(&f[0]).len(), 2);
}

/// A cable with core `1` used by connections `conns` (each between two fresh functions).
fn cores_fx(conns: &[u128]) -> Fx {
    let mut fx = Fx::base();
    fx.cable(0x6000, 1);
    conductor(&mut fx, 0x6001, 0x6000, "1", &json!({}));
    for (i, c) in conns.iter().enumerate() {
        let a = 0x1001 + 2 * i as u128;
        fx.func(a, P1);
        fx.func(a + 1, P1);
        fx.conn(*c, P1, cp(a), cp(a + 1), &json!({"kind": {"core": us(0x6001)}}));
    }
    fx
}

fn cores(conns: &[u128]) -> Model {
    cores_fx(conns).build()
}

/// EW-CORE-036 (CI-05): a core assigned to two physical wires is an error; one wire is not.
#[test]
fn core036_reports_a_core_assigned_to_two_wires() {
    let f = findings_of(&cores(&[0x2001, 0x2002]), "EW-CORE-036");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "003036");
    assert_eq!(f[0].subject_english(), "-1W1 1");
    assert!(
        f[0].message().starts_with("core -1W1 1 is assigned to 2 wires ("),
        "{}",
        f[0].message()
    );
    assert!(targets(&f[0]).contains(&(Kind::Connection, uid(0x2002))));
    assert!(findings_of(&cores(&[0x2001]), "EW-CORE-036").is_empty());
}

/// EW-CORE-036 prevent: assigning the core to a second wire is refused; a batch that leaves an existing double
/// assignment alone is not.
#[test]
fn core036_prevent_refuses_the_second_assignment_only() {
    let before = cores(&[0x2001]);
    let after = cores(&[0x2001, 0x2002]);
    let v = prevent(
        &Q::new(&before),
        &Q::new(&after),
        &[(Kind::Connection, uid(0x2002))],
    );
    assert_eq!(v.len(), 1, "{v:#?}");
    assert_eq!(v[0].rule, "EW-CORE-036");
    let v = prevent(
        &Q::new(&after),
        &Q::new(&after),
        &[(Kind::Connection, uid(0x2001))],
    );
    assert!(v.is_empty(), "{v:#?}");
}

/// EW-CORE-037: a shield no connection assigns, in a cable wired core by core, is a warning (online only); a connected
/// shield, a core and a cable drawn as a whole are not.
#[test]
fn core037_reports_a_shield_connected_at_neither_end() {
    let mut fx = Fx::base();
    fx.cable(0x6000, 1);
    conductor(&mut fx, 0x6001, 0x6000, "SH", &json!({"shield": true}));
    conductor(&mut fx, 0x6002, 0x6000, "1", &json!({}));
    // A cable none of whose conductors is assigned is drawn as a whole: not judged.
    assert!(
        findings_of(&fx.build(), "EW-CORE-037").is_empty(),
        "single-line cable"
    );
    fx.func(0x1003, P1);
    fx.func(0x1004, P1);
    fx.conn(
        0x2002,
        P1,
        cp(0x1003),
        cp(0x1004),
        &json!({"kind": {"core": us(0x6002)}}),
    );
    let open = fx.clone();
    let f = findings_of(&open.build(), "EW-CORE-037");
    assert_eq!(
        texts(&f),
        [(
            "-1W1 SH".to_owned(),
            "shield -1W1 SH is not connected at either end. Connect it at one end or at both ends."
                .to_owned()
        )]
    );
    assert!(
        release_findings_of(&open.build(), "EW-CORE-037").is_empty(),
        "online only"
    );
    fx.func(0x1001, P1);
    fx.func(0x1002, P1);
    fx.conn(
        0x2001,
        P1,
        cp(0x1001),
        cp(0x1002),
        &json!({"kind": {"core": us(0x6001)}}),
    );
    assert!(findings_of(&fx.build(), "EW-CORE-037").is_empty());
}

// ---------------------------------------------------------------------------------------------------------
// Devices and parts

/// EW-CORE-041: a device with functions and no part is a warning, and so is a cable without a cable part (its
/// type is what is ordered); a device with a part, a strip and a device without functions are not reported.
#[test]
fn core041_reports_a_device_without_part() {
    let mut fx = Fx::base();
    fx.part(0x7100, "P-1", &json!({"description": "Relay"}));
    fx.func_tagged(0x1001, 1, P1);
    fx.func_tagged(0x1002, 2, P1);
    fx.with_parts(0x21002, &[0x7100]);
    fx.device(0x103, "A", Some(1));
    fx.strip(0x104, 1);
    fx.cable(0x6000, 1);
    let f = findings_of(&fx.build(), "EW-CORE-041");
    assert_eq!(f.len(), 2, "{f:#?}");
    assert_eq!(f[0].code, "102041");
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(f[0].discriminator, "");
    let mut reported: Vec<_> = f.iter().flat_map(targets).collect();
    reported.sort();
    let mut want = [(Kind::Device, uid(0x21001)), (Kind::Device, uid(0x6000))];
    want.sort();
    assert_eq!(reported, want);
    assert!(f[0].message().ends_with(
        "has no part, so it cannot be ordered from the parts list. Choose one in Properties (Part)."
    ));
}

/// EW-CORE-041 on a cable from a strip in a cabinet to one outside it, of one core and of two: no device's lead, so it is asked for its part in the
/// words of any device, and no fix is offered (the lead's words and fix: `ew-api`, `sensor_lead`).
#[test]
fn core041_asks_a_cable_between_two_strips_for_its_part_alone() {
    for cores in [1_u128, 2] {
        let mut fx = Fx::base();
        for (n, code) in [(CAB, "CAB"), (FLD, "FLD")] {
            fx.push(json!({"$k": "structure_node", "id": us(n), "aspect": "location", "code": code}));
        }
        fx.push(json!({"$k": "layout_space", "id": us(0x910), "location": us(CAB)}));
        fx.strip(0x100, 1).with("structure", json!({"location": us(CAB)}));
        fx.strip(0x200, 2).with("structure", json!({"location": us(FLD)}));
        fx.cable(0x6000, 9);
        for i in 1..=cores {
            let x = 20_000_000 * i as i64;
            conductor(&mut fx, 0x6000 + i, 0x6000, &i.to_string(), &json!({}));
            fx.drawn_terminal(0x100 + i, 0x100, &i.to_string(), 0x1000 + i, P1, [x, 40_000_000]);
            fx.drawn_terminal(0x200 + i, 0x200, &i.to_string(), 0x1100 + i, P1, [x, 80_000_000]);
            fx.rec_mut(&us(0x100 + i))["structure"] = json!({"location": us(CAB)});
            fx.rec_mut(&us(0x200 + i))["structure"] = json!({"location": us(FLD)});
            let core = json!({"kind": {"core": us(0x6000 + i)}});
            fx.conn(0x2000 + i, P1, cp(0x1000 + i), cp(0x1100 + i), &core);
        }
        let m = fx.build();
        let f = findings_of(&m, "EW-CORE-041");
        let on_cable = f.iter().find(|f| targets(f) == [(Kind::Device, uid(0x6000))]);
        let on_cable = on_cable.expect("the cable is asked for its part");
        assert!(
            on_cable.message().ends_with(". Choose one in Properties (Part)."),
            "{cores}: {}",
            on_cable.message()
        );
        assert!(on_cable.fix.is_none(), "{cores}: {:?}", on_cable.fix);
        let nl = ew_checks::render(on_cable, "nl-NL");
        assert!(
            nl.ends_with("besteld. Kies er een in de eigenschappen (Artikel)."),
            "{nl}"
        );
    }
}

/// EW-CORE-041 asks no part of an earth connection: a device drawn only with earth symbols, protective and functional
/// earth alike, and given no part. A device with an earth symbol and another function is asked as before.
#[test]
fn core041_asks_no_part_of_an_earth_connection() {
    let mut fx = Fx::base();
    for (def, sym, kind) in [
        (0xE100, 0xE200, "ProtectiveEarth"),
        (0xE101, 0xE201, "FunctionalEarth"),
    ] {
        fx.fndef_with(
            def,
            sym,
            &[(0, "PE", Value::Null)],
            &json!([]),
            &json!({"category": ["EarthingBar", kind, "Point"], "contact_kind": "terminal"}),
        );
    }
    fx.func_of(0x1001, 0xE100, 0xE200, P1);
    fx.func_of(0x1002, 0xE101, 0xE201, P1);
    fx.func_of(0x1003, 0xE100, 0xE200, P1);
    fx.push(
        json!({"$k": "function", "id": us(0x1004), "device": us(0x21003), "def": us(FNDEF), "role": "aux"}),
    );
    let f = findings_of(&fx.build(), "EW-CORE-041");
    let reported: Vec<_> = f.iter().flat_map(targets).collect();
    assert_eq!(reported, [(Kind::Device, uid(0x21003))], "{f:#?}");
}

/// EW-CORE-042: a part copy without description or manufacturer is a warning; a complete one is not.
#[test]
fn core042_reports_incomplete_part_data() {
    let mut fx = Fx::base();
    fx.part(0x7100, "P-1", &json!({"description": "Relay"}));
    fx.part(
        0x7101,
        "P-2",
        &json!({"manufacturer": {"library": us(0x7000), "item": us(0x7FFE), "version_req": "*"}}),
    );
    fx.func_tagged(0x1001, 1, P1);
    fx.with_parts(0x21001, &[0x7100, 0x7101]);
    let f = findings_of(&fx.build(), "EW-CORE-042");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "102042");
    assert_eq!(f[0].discriminator, "part-data");
    assert!(
        f[0].message().starts_with("part P-2 of ")
            && f[0]
                .message()
                .ends_with(" has no description and no manufacturer"),
        "{}",
        f[0].message()
    );
    assert_eq!(
        targets(&f[0]),
        [(Kind::Device, uid(0x21001)), (Kind::Part, uid(0x7101))]
    );
}

/// Two devices sharing the placeholder part `0x7300` and a real part; the devices' IDs are `ids` (tags K1, K2).
pub(crate) fn placeholders_fx(ids: [u128; 2]) -> Fx {
    let mut fx = Fx::base();
    fx.part(
        0x7300,
        "TBD",
        &json!({"kind": "duct", "description": "Wiring duct"}),
    );
    fx.part(0x7100, "P-1", &json!({"description": "Relay"}));
    for (counter, n) in [(1, ids[0]), (2, ids[1])] {
        fx.drawn_device(n, "K", Some(counter), P1);
        fx.with_parts(n, &[0x7300, 0x7100]);
    }
    fx
}

fn placeholders(ids: [u128; 2]) -> Model {
    placeholders_fx(ids).build()
}

/// EW-CORE-043 (D-04, EF-17): one finding per placeholder copy (part number TBD), info online and an error in
/// release mode, naming every device that uses it; a real part is not reported. Permuting the devices' IDs leaves the
/// finding unchanged.
#[test]
fn core043_reports_each_placeholder_part_once() {
    let a = placeholders([0x301, 0x302]);
    let f = findings_of(&a, "EW-CORE-043");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "102043");
    assert_eq!(f[0].severity, Severity::Info);
    assert_eq!(f[0].subject_english(), "TBD Wiring duct");
    assert_eq!(
        f[0].message(),
        "placeholder part “Wiring duct” (part number TBD) is used by -1K1, -1K2. Choose the part before release."
    );
    assert_eq!(
        targets(&f[0]),
        [
            (Kind::Device, uid(0x301)),
            (Kind::Device, uid(0x302)),
            (Kind::Part, uid(0x7300))
        ]
    );
    let r = release_findings_of(&a, "EW-CORE-043");
    assert_eq!(r[0].severity, Severity::Error);
    // ID permutation: the tags stay, the IDs swap.
    let b = placeholders([0x302, 0x301]);
    let g = findings_of(&b, "EW-CORE-043");
    assert_eq!(texts(&g), texts(&f));
    assert_eq!(g[0].fingerprint, f[0].fingerprint, "keyed on the part copy");
    // A device that uses only the real part is not named; a placeholder with one user is reported once.
    let mut fx = placeholders_fx([0x301, 0x302]);
    fx.drawn_device(0x303, "K", Some(3), P1);
    fx.with_parts(0x303, &[0x7100]);
    assert_eq!(texts(&findings_of(&fx.build(), "EW-CORE-043")), texts(&f));
    let mut fx = placeholders_fx([0x301, 0x302]);
    fx.with_parts(0x302, &[0x7100]);
    let one = findings_of(&fx.build(), "EW-CORE-043");
    assert_eq!(one.len(), 1, "{one:#?}");
    assert!(
        one[0].message().contains("is used by -1K1."),
        "{}",
        one[0].message()
    );
}

/// EW-CORE-043 names a placeholder part by its description in the project's language, as the papers print it.
#[test]
fn core043_names_the_placeholder_in_the_projects_language() {
    let mut fx = Fx::base();
    fx.part(
        0x7300,
        "TBD",
        &json!({"kind": "duct", "description": {"en-GB": "Wiring duct", "nl-NL": "Bedradingskoker"}}),
    );
    fx.drawn_device(0x301, "K", Some(1), P1);
    fx.with_parts(0x301, &[0x7300]);
    let f = findings_of(&fx.build_in("nl-NL"), "EW-CORE-043");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(f[0].message().contains("“Bedradingskoker”"), "{}", f[0].message());
}

/// A PLC module `-A1` with its input start `input` and channel 0's address `address`.
pub(crate) fn module_fx(input: &str, address: &str) -> Fx {
    let mut fx = Fx::new();
    let module = 0x500u128;
    fx.push(
        json!({"$k": "device", "id": us(module), "tag": {"letter": "A", "counter": 1},
        "plc_module": {"start": {"input": input}}}),
    );
    let channel: AnyId = ew_ids::v5::plc_channel_id(uid(module), 0);
    fx.push(
        json!({"$k": "channel", "id": channel.to_string(), "module": us(module), "number": 0, "kind": "di",
        "address": address}),
    );
    fx
}

fn module(input: &str, address: &str) -> Model {
    module_fx(input, address).build()
}

/// EW-CORE-044 (D-15): a `Tbd` module start and a `Tbd` channel address are infos online and errors in release
/// mode; `auto` values are not reported.
#[test]
fn core044_reports_open_tbd_values() {
    let m = module("tbd", "tbd");
    let f = findings_of(&m, "EW-CORE-044");
    assert_eq!(f.len(), 2, "{f:#?}");
    assert!(
        f.iter()
            .all(|f| f.severity == Severity::Info && f.code == "102044")
    );
    let mut discriminators: Vec<&str> = f.iter().map(|f| f.discriminator.as_str()).collect();
    discriminators.sort_unstable();
    assert_eq!(discriminators, ["address", "start.input"]);
    let r = release_findings_of(&m, "EW-CORE-044");
    assert!(r.iter().all(|f| f.severity == Severity::Error), "{r:#?}");
    assert!(findings_of(&module("auto", "auto"), "EW-CORE-044").is_empty());
}

/// The function definitions of the contacts by kind, and of a coil, each the ID of its copy.
const CONTACT_DEFS: [(&str, u128); 4] = [("no", 0x520), ("nc", 0x521), ("co", 0x522), ("coil", 0x523)];

/// The pieces of a part with a contact of each of `kinds`: they name their definitions by library and item, as Parts
/// writes them, so `fx` takes a copy of each under that name.
fn pieces(fx: &mut Fx, kinds: &[&str]) -> Vec<Value> {
    let mut entries = Vec::new();
    for (i, k) in kinds.iter().enumerate() {
        let def = CONTACT_DEFS
            .iter()
            .find(|(d, _)| d == k)
            .expect("a contact kind")
            .1;
        let mut doc = (fx.lib.iter())
            .find(|d| d["id"] == json!(us(def)))
            .cloned()
            .expect("the contact's definition");
        let library = (doc["library_id"].as_str())
            .expect("a library")
            .parse()
            .expect("a UUID");
        let item = ew_ids::Uuid::from_u128(0x9000 + def);
        doc["item_id"] = json!(item.to_string());
        doc["id"] = json!(ew_ids::v5::lib_copy_id::<()>(library, item).to_string());
        if !fx.lib.contains(&doc) {
            fx.lib.push(doc);
        }
        entries.push(
            json!({"fndef": {"library": library.to_string(), "item": item.to_string(),
            "version_req": "^1"}, "main": i == 0, "cps": []}),
        );
    }
    entries
}

/// A device whose part has a contact of each of the kinds `part`, and contact functions of the kinds `functions`.
fn contacts_fx(part: &[&str], functions: &[&str]) -> Fx {
    let mut fx = Fx::base();
    for (kind, n) in CONTACT_DEFS {
        fx.fndef_with(
            n,
            n + 0x10,
            &[(0, "1", Value::Null), (1, "2", Value::Null)],
            &json!([]),
            &json!({"contact_kind": kind}),
        );
    }
    let entries = pieces(&mut fx, part);
    fx.part(
        0x7100,
        "K-1",
        &json!({"description": "Contactor", "function_template": entries}),
    );
    fx.device(0x301, "K", Some(1));
    fx.with_parts(0x301, &[0x7100]);
    for (i, k) in functions.iter().enumerate() {
        let def = CONTACT_DEFS
            .iter()
            .find(|(d, _)| d == k)
            .expect("a contact kind")
            .1;
        fx.push(
            json!({"$k": "function", "id": us(0x1101 + i as u128), "device": us(0x301), "def": us(def),
            "role": if i == 0 { "main" } else { "aux" },
            "cp_overrides": [{"idx": 0, "designation": format!("{}1", i + 1)}, {"idx": 1, "designation": format!("{}2", i + 1)}]}),
        );
    }
    fx
}

fn contacts(part: &[&str], functions: &[&str]) -> Model {
    contacts_fx(part, functions).build()
}

/// EW-CORE-045: contact functions beyond the part's contacts, or of another kind, are an error; a change-over contact
/// serves a normally closed one; a part whose pieces are no contacts is not judged.
#[test]
fn core045_reports_contacts_beyond_the_part() {
    let f = findings_of(&contacts(&["no", "nc"], &["no", "no"]), "EW-CORE-045");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "102045");
    assert_eq!(f[0].severity, Severity::Error);
    assert!(
        f[0].message().ends_with(
            "uses 2 NO, 0 NC and 0 changeover contacts. Its parts have 1 NO, 1 NC and 0 changeover."
        ),
        "{}",
        f[0].message()
    );
    assert!(findings_of(&contacts(&["no", "co"], &["no", "nc"]), "EW-CORE-045").is_empty());
    assert!(findings_of(&contacts(&[], &["no", "no", "no"]), "EW-CORE-045").is_empty());
}

/// EW-CORE-045: an auxiliary block a person made in Parts gives the contacts of its pieces (one NO, one NC), counted
/// with the contactor's: a contactor of two NO with the block holds three
/// NO and one NC drawn, and a fourth NO is beyond them.
#[test]
fn core045_an_added_part_made_in_parts_gives_its_templates_contacts() {
    let with_block = |functions: &[&str]| {
        let mut fx = contacts_fx(&["no", "no"], functions);
        let entries = pieces(&mut fx, &["no", "nc"]);
        fx.part(0x7101, "OWN-AUX-NO-NC", &json!({"function_template": entries}));
        fx.with_parts(0x301, &[0x7100, 0x7101]);
        fx.build()
    };
    assert!(findings_of(&with_block(&["no", "no", "no", "nc"]), "EW-CORE-045").is_empty());
    let f = findings_of(&with_block(&["no", "no", "no", "no", "nc"]), "EW-CORE-045");
    assert!(
        f.len() == 1
            && f[0]
                .message()
                .ends_with("Its parts have 3 NO, 1 NC and 0 changeover."),
        "{f:#?}"
    );
}

/// EW-CORE-045: a part set to Type not known yet, an added block or the device's own, may be any part: the counts and a
/// contact left over wait for its type, and return once it gets a real part. A contact printed twice is named all the
/// same.
#[test]
fn core045_waits_for_a_part_whose_type_is_not_known_yet() {
    let with_block = |unknown: u128, functions: &[&str]| {
        let mut fx = contacts_fx(&["no"], functions);
        let entries = pieces(&mut fx, &["no", "nc"]);
        fx.part(0x7101, "OWN-AUX-NO-NC", &json!({"function_template": entries}));
        fx.part(0x7102, "TBD", &json!({"description": "Aux block"}));
        let own = if unknown == 0x7100 { 0x7102 } else { 0x7100 };
        let block = if unknown == 0x7101 { 0x7102 } else { 0x7101 };
        fx.with_parts(0x301, &[own, block]);
        fx.rec_mut(&us(0x301))["parts"][1]["added"] = json!(1);
        fx
    };
    let drawn = ["no", "no", "no", "no"];
    for (case, unknown) in [("the added block", 0x7101), ("the own part", 0x7100)] {
        let f = findings_of(&with_block(unknown, &drawn).build(), "EW-CORE-045");
        assert!(f.is_empty(), "{case}: {f:#?}");
        let mut twice = with_block(unknown, &drawn);
        twice.rec_mut(&us(0x1102))["cp_overrides"] = twice.rec_mut(&us(0x1101))["cp_overrides"].clone();
        let f = findings_of(&twice.build(), "EW-CORE-045");
        assert!(
            f.len() == 1 && f[0].discriminator == "pins:11,12",
            "{case}: {f:#?}"
        );
    }
    // A contact that no known part holds, on a relay of two whose added block is TBD: the block may be what holds it.
    let mut left = with_block(0x7101, &["no", "no"]);
    for o in left.rec_mut(&us(0x1102))["cp_overrides"]
        .as_array_mut()
        .expect("its pins")
    {
        o["by_program"] = json!(true);
    }
    let f = findings_of(&left.build(), "EW-CORE-045");
    assert!(f.is_empty(), "left over, waiting: {f:#?}");
    // With a real block the numbers fit, and the contact left over is named.
    left.rec_mut(&us(0x301))["parts"][1]["part"]["copy"] = json!(us(0x7101));
    let f = findings_of(&left.build(), "EW-CORE-045");
    assert!(
        f.len() == 1 && f[0].discriminator == "left:21,22",
        "left over, type known: {f:#?}"
    );
    // Once the placeholder gets a real part (with too few contacts, or with no contacts at all), the count returns.
    let mut chosen = with_block(0x7101, &drawn);
    chosen.part(0x7103, "OWN-AUX-EMPTY", &json!({"description": "Blank block"}));
    for (case, part) in [("real block", 0x7101u128), ("part without contacts", 0x7103)] {
        chosen.rec_mut(&us(0x301))["parts"][1]["part"]["copy"] = json!(us(part));
        let f = findings_of(&chosen.build(), "EW-CORE-045");
        assert!(f.len() == 1 && f[0].discriminator == "contacts", "{case}: {f:#?}");
    }
}

/// EW-CORE-045: a contact kept from another part, that the parts of the device have none for, is named by its pins
/// where the counts fit or no part gives contacts. A part without pieces says nothing of its contacts, nor does a
/// device without a part.
#[test]
fn core045_names_a_contact_kept_from_another_part() {
    // The part's pieces, the drawn contacts and the quantity; the last drawn contact prints names the program gave.
    let kept = |part: &[&str], functions: &[&str], qty: &str| {
        let mut fx = contacts_fx(part, functions);
        let device = fx.rec_mut(&us(0x301));
        if !device["parts"].as_array().expect("its parts").is_empty() {
            device["parts"][0]["qty"] = json!(qty);
        }
        let last = fx.rec_mut(&us(0x1100 + functions.len() as u128));
        for o in last["cp_overrides"].as_array_mut().expect("its pins") {
            o["by_program"] = json!(true);
        }
        fx
    };
    let mut paired = kept(&["no"], &["no"], "1");
    paired.rec_mut(&us(0x1101))["template_entry"] = json!(0);
    let mut partless = kept(&["coil"], &["no"], "1");
    partless.rec_mut(&us(0x301))["parts"] = json!([]);
    let cases = [
        (
            "a coil alone in a relay's place",
            kept(&["coil"], &["no"], "1"),
            Some("11-12"),
        ),
        (
            "the counts fit",
            kept(&["no", "no"], &["no", "no"], "1"),
            Some("21-22"),
        ),
        (
            "a quantity of two",
            kept(&["nc"], &["nc", "nc"], "2"),
            Some("21-22"),
        ),
        ("a contact with its piece", paired, None),
        ("a part without pieces", kept(&[], &["no"], "1"), None),
        ("a device without a part", partless, None),
    ];
    for (case, fx, pins) in cases {
        let m = fx.build();
        let f = findings_of(&m, "EW-CORE-045");
        assert_eq!(f.len(), usize::from(pins.is_some()), "{case}: {f:#?}");
        for (f, p) in f.iter().zip(pins) {
            let says = format!(" has a contact with pins {p} that its parts do not have.");
            assert!(f.message().ends_with(&says), "{case}: {}", f.message());
            assert_eq!(f.severity, Severity::Error, "{case}");
            let targets = targets(f);
            assert!(targets.contains(&(Kind::Device, uid(0x301))), "{case}");
            assert_eq!(targets.len(), 2, "{case}");
            let nl = &dutch(&m, "EW-CORE-045")[0];
            let says = format!(" heeft een contact met de aansluitingen {p} dat de artikelen niet hebben.");
            assert!(nl.ends_with(&says), "{case}: {nl}");
        }
    }
}

/// EW-CORE-045: a change-over contact of the part serves one normally open or one normally closed function,
/// each change-over at most once; a change-over function needs a change-over contact.
#[test]
fn core045_a_change_over_contact_serves_one_no_or_nc_function() {
    // A relay's change-over contact used as a normally open or a normally closed contact, or as itself.
    assert!(findings_of(&contacts(&["co"], &["no"]), "EW-CORE-045").is_empty());
    assert!(findings_of(&contacts(&["co"], &["co"]), "EW-CORE-045").is_empty());
    // A part used twice has its contacts twice.
    let mut twice = contacts_fx(&["no"], &["no", "no"]);
    twice.rec_mut(&us(0x301))["parts"][0]["qty"] = json!("2");
    assert!(findings_of(&twice.build(), "EW-CORE-045").is_empty());
    assert!(findings_of(&contacts(&["co"], &["nc"]), "EW-CORE-045").is_empty());
    // A four-change-over relay with one normally open and one normally closed contact drawn.
    let relay = ["co", "co", "co", "co"];
    assert!(findings_of(&contacts(&relay, &["no", "nc"]), "EW-CORE-045").is_empty());
    assert!(findings_of(&contacts(&relay, &["no", "no", "nc", "co"]), "EW-CORE-045").is_empty());
    // One change-over serves one function, not two.
    let f = findings_of(&contacts(&["co"], &["no", "no"]), "EW-CORE-045");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(
        f[0].message().ends_with(
            "uses 2 NO, 0 NC and 0 changeover contacts. Its parts have 0 NO, 0 NC and 1 changeover."
        ),
        "{}",
        f[0].message()
    );
    assert_eq!(
        findings_of(&contacts(&["co"], &["no", "nc"]), "EW-CORE-045").len(),
        1
    );
    assert_eq!(
        findings_of(&contacts(&relay, &["no", "no", "nc", "co", "nc"]), "EW-CORE-045").len(),
        1
    );
    // A change-over function is not served by a normally open and a normally closed contact.
    assert_eq!(
        findings_of(&contacts(&["no", "nc"], &["co"]), "EW-CORE-045").len(),
        1
    );
}

/// An assembly `-U1` with children `-U1-Q1` and `-U1-Q2` (both with parts), its order codes covering `covers`.
pub(crate) fn assembly_fx(covers: &[&[u128]], basis: &str) -> Fx {
    let configs: Vec<Value> = covers
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let ids: Vec<String> = c.iter().map(|n| us(*n)).collect();
            json!({"order_code": format!("OC{i}"), "part": {"copy": us(0x7101)}, "covers": ids})
        })
        .collect();
    assembly_with(configs, basis)
}

/// The assembly of [`assembly_fx`] with the order codes `configs`.
fn assembly_with(configs: Vec<Value>, basis: &str) -> Fx {
    let mut fx = Fx::new();
    fx.part(0x7100, "VALVE", &json!({"description": "Valve"}));
    fx.part(
        0x7101,
        "CONF",
        &json!({"kind": "configured", "description": "Valve terminal"}),
    );
    fx.push(
        json!({"$k": "device", "id": us(0x100), "tag": {"letter": "U", "counter": 1},
        "assembly": {"configs": configs, "bom_basis": basis}}),
    );
    for (n, counter) in [(0x101u128, 1u32), (0x102, 2)] {
        fx.push(json!({"$k": "device", "id": us(n), "parent": us(0x100),
            "tag": {"letter": "Q", "counter": counter, "scheme": "child"}}));
        fx.with_parts(n, &[0x7100]);
    }
    fx
}

fn assembly(covers: &[&[u128]], basis: &str) -> Model {
    assembly_fx(covers, basis).build()
}

/// EW-CORE-048 (D-36): a child with parts that no order code covers, and one two order codes cover, are warnings;
/// covering each child once, or an assembly listing its components, is not reported.
#[test]
fn core048_reports_children_not_covered_exactly_once() {
    let f = findings_of(&assembly(&[&[0x101], &[0x101]], "assembly"), "EW-CORE-048");
    let mut d: Vec<&str> = f.iter().map(|f| f.discriminator.as_str()).collect();
    d.sort_unstable();
    assert_eq!(d, ["covered-twice", "uncovered"], "{f:#?}");
    assert!(
        f.iter()
            .all(|f| f.code == "102048" && f.severity == Severity::Warning)
    );
    assert!(findings_of(&assembly(&[&[0x100, 0x101, 0x102]], "assembly"), "EW-CORE-048").is_empty());
    assert!(findings_of(&assembly(&[&[0x101]], "components"), "EW-CORE-048").is_empty());
}

/// EW-CORE-048 (doc 10 §3.7): order codes typed for the configuration list alone, none naming a part, order nothing,
/// so the children's own parts stand and none is reported; once one code names a part, a child it leaves out is.
#[test]
fn core048_judges_only_order_codes_that_name_a_part() {
    let typed = vec![
        json!({"order_code": "OC-TEST-1"}),
        json!({"order_code": "OC-TEST-2"}),
    ];
    assert!(findings_of(&assembly_with(typed, "assembly").build(), "EW-CORE-048").is_empty());
    let f = findings_of(&assembly(&[&[0x101]], "assembly"), "EW-CORE-048");
    assert_eq!(
        f.iter().map(|f| f.discriminator.as_str()).collect::<Vec<_>>(),
        ["uncovered"],
        "{f:#?}"
    );
}

/// EW-CORE-008 `form`: a page whose frame defaults name form copies the project does not hold is an error in
/// release mode, one finding per page; frame defaults that name nothing are not reported.
#[test]
fn core008_reports_frame_defaults_naming_a_missing_form() {
    let mut fx = Fx::base();
    fx.settings = json!({"frames": {"default": us(0xBAD0), "per_page_type": [
        {"page_type": "multi_line", "form": us(0xBAD1)}
    ]}});
    let m = fx.build();
    let f = release_findings_of(&m, "EW-CORE-008");
    assert_eq!(f.len(), 2, "{f:#?}");
    assert!(
        f.iter()
            .all(|f| f.discriminator == "form" && f.severity == Severity::Error)
    );
    assert_eq!(f[0].subject_english(), "folio 1");
    assert!(
        f[0].message()
            .contains("the frame for page type multi_line uses form copy"),
        "{}",
        f[0].message()
    );
    assert!(
        f[0].message().contains("the default frame uses form copy"),
        "{}",
        f[0].message()
    );
    assert_eq!(
        findings_of(&m, "EW-CORE-008"),
        f,
        "the window's check says the same"
    );
    assert!(release_findings_of(&Fx::base().build(), "EW-CORE-008").is_empty());
}

// ---------------------------------------------------------------------------------------------------------
// The canonical order

/// Three functions with an unconnected CP 1 each, on devices tagged -K10, -K2 and -K1, whose IDs are `ids` in that
/// tag order.
fn unconnected(ids: [u128; 3]) -> Model {
    let mut fx = Fx::base();
    for (n, counter) in ids.iter().zip([10u32, 2, 1]) {
        fx.func_tagged(*n, counter, P1);
    }
    fx.conn(0x2001, P1, cp(ids[0]), cp(ids[1]), &Value::Null);
    fx.conn(0x2002, P1, cp(ids[1]), cp(ids[2]), &Value::Null);
    fx.build()
}

/// The findings of one code print in natural order of their subjects, whatever the record IDs: permuting the
/// IDs of the functions gives the same report order (the self-test recordings' `check.txt` no longer churns).
#[test]
fn findings_of_one_code_order_by_printed_subject_under_id_permutation() {
    let order = |m: &Model| -> Vec<(String, String)> {
        run(&Q::new(m), &PRE_DELIVERY, CheckMode::Release)
            .findings
            .iter()
            .filter(|f| f.rule == "EW-POT-009")
            .map(|f| (f.subject_english().clone(), f.message().clone()))
            .collect()
    };
    let subjects = |v: &[(String, String)]| v.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>();
    let a = order(&unconnected([0x1001, 0x1002, 0x1003]));
    assert_eq!(subjects(&a), ["-1K1:2", "-1K2:2", "-1K10:2"], "natural order");
    for ids in [
        [0x1003, 0x1002, 0x1001],
        [0x1002, 0x1003, 0x1001],
        [0x1001, 0x1003, 0x1002],
    ] {
        assert_eq!(order(&unconnected(ids)), a, "{ids:x?}");
    }
}

// ---------------------------------------------------------------------------------------------------------
// ID permutation

/// One permutation case: the rule, its fixture and the ID pairs to swap.
type Case = (&'static str, Fx, Vec<(u128, u128)>);

/// The ID-permutation test of every part-3 rule: swapping record IDs (conductors, connections, devices, functions,
/// part copies, pages) changes no printed finding and no report order, so a fresh project, whose IDs are random,
/// prints the same findings in the same order.
#[test]
fn findings_do_not_follow_record_ids() {
    let cases: Vec<Case> = vec![
        (
            "EW-CORE-031",
            colours_fx(Value::Null, json!(["DBU"])),
            vec![(0x6001, 0x6002), (0x6000, 0x6003)],
        ),
        (
            "EW-CORE-032",
            cable_with_part_fx(&json!({"colour": ["BN"]}), true),
            vec![(0x6001, 0x6003)],
        ),
        (
            "EW-CORE-034",
            supply_fx(false),
            vec![(0x3001, 0x3002), (0x1001, 0x1002), (0x2001, 0x2002)],
        ),
        (
            "EW-CORE-034",
            field_fx(&[(P1, none()), (P1, none())]),
            vec![(STRIP, SENSOR), (0x2001, 0x2002)],
        ),
        (
            "EW-CORE-036",
            cores_fx(&[0x2001, 0x2002, 0x2003]),
            vec![(0x2001, 0x2003), (0x1001, 0x1006)],
        ),
        ("EW-CORE-041", supply_fx(false), vec![(0x21001, 0x21002)]),
        (
            "EW-CORE-043",
            placeholders_fx([0x301, 0x302]),
            vec![(0x301, 0x302), (0x7100, 0x7300)],
        ),
        ("EW-CORE-044", module_fx("tbd", "tbd"), vec![]),
        (
            "EW-CORE-045",
            contacts_fx(&["no", "nc"], &["no", "no"]),
            vec![(0x1101, 0x1102)],
        ),
        (
            "EW-CORE-048",
            assembly_fx(&[&[0x101], &[0x101]], "assembly"),
            vec![(0x101, 0x102)],
        ),
    ];
    let mut shield = Fx::base();
    shield.cable(0x6000, 1);
    conductor(&mut shield, 0x6001, 0x6000, "SH", &json!({"shield": true}));
    conductor(&mut shield, 0x6002, 0x6000, "SH2", &json!({"shield": true}));
    conductor(&mut shield, 0x6003, 0x6000, "1", &json!({}));
    shield.func(0x1001, P1);
    shield.func(0x1002, P1);
    shield.conn(
        0x2001,
        P1,
        cp(0x1001),
        cp(0x1002),
        &json!({"kind": {"core": us(0x6003)}}),
    );
    let mut parts = Fx::base();
    parts.part(0x7100, "P-1", &json!({}));
    parts.part(0x7101, "P-2", &json!({}));
    parts.func_tagged(0x1001, 1, P1);
    parts.with_parts(0x21001, &[0x7100, 0x7101]);
    let mut frames = Fx::base();
    frames.settings = json!({"frames": {"default": us(0xBAD0)}});
    let mut cases = cases;
    cases.push(("EW-CORE-037", shield, vec![(0x6001, 0x6002)]));
    cases.push(("EW-CORE-042", parts, vec![(0x7100, 0x7101)]));
    cases.push(("EW-CORE-008", frames, vec![(0x100, 0x101)]));
    for (rule, fx, pairs) in cases {
        let base = printed(&fx.build());
        assert!(base.iter().any(|l| l.starts_with(rule)), "{rule}: {base:#?}");
        assert_eq!(printed(&permuted(&fx, &pairs)), base, "{rule}");
    }
}
