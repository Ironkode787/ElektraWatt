// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of a wire's ends (doc 13 §4.6) over a small drawing: a black box whose part gives its pin 1 a clamp, and
//! two wires that land on it. EW-MFG-008: an insulation-displacement clamp cannot take the fine-stranded wires (no
//! wire part names a class: fine-stranded is assumed); EW-POT-010: two conductors land on a clamp that takes one.

use crate::common;

use common::*;
use ew_model::Model;
use ew_schema::Kind;
use serde_json::{Value, json};

const PART: u128 = 0x7001;
const BOX: u128 = 0x1001;
const BOX_DEVICE: u128 = 0x3001;

/// The black box with its clamp `clamp` on pin 1, and `wires` wires from it to functions of their own.
fn clamp(clamp: &Value, wires: u128) -> Model {
    clamp_with(clamp, wires, &none())
}

/// [`clamp`] with the wires' members `wire` (their overrides).
fn clamp_with(clamp: &Value, wires: u128, wire: &Value) -> Model {
    clamp_on(clamp, wires, wire, &none())
}

/// [`clamp_with`], the part of the box with the sections `sections`.
fn clamp_on(clamp: &Value, wires: u128, wire: &Value, sections: &Value) -> Model {
    let mut fx = Fx::base();
    let mut pin = json!({"idx": 0, "designation": "1"});
    for (k, v) in clamp.as_object().expect("an object") {
        pin[k] = v.clone();
    }
    fx.part(
        PART,
        "BOX-1",
        &json!({"cp_pattern": [pin, {"idx": 1, "designation": "2"}], "sections": sections}),
    );
    fx.device(BOX_DEVICE, "A", Some(1))
        .with_parts(BOX_DEVICE, &[PART]);
    fx.drawn_function(BOX, BOX_DEVICE, P1, [0, 0]);
    fx.rec_mut(&us(BOX))["kind"] = json!("black_box");
    for n in 0..wires {
        fx.func(0x1100 + n, P1);
        fx.conn(0x2001 + n, P1, cp(BOX), cp(0x1100 + n), wire);
    }
    fx.build()
}

/// The clamp 1 of -A1, which takes one wire, and two other devices: their lines meet at one junction, whose first wire is
/// the clamp's.
fn met_at_a_junction() -> Model {
    let mut fx = Fx::base();
    fx.part(
        PART,
        "BOX-1",
        &json!({"cp_pattern": [{"idx": 0, "designation": "1", "clamp_type": "screw", "max_conductors": 1}]}),
    );
    fx.device(BOX_DEVICE, "A", Some(1))
        .with_parts(BOX_DEVICE, &[PART]);
    fx.drawn_function(BOX, BOX_DEVICE, P1, [0, 0]);
    fx.rec_mut(&us(BOX))["kind"] = json!("black_box");
    fx.func(0x1100, P1);
    fx.func(0x1101, P1);
    fx.conn(0x2001, P1, cp(0x1100), Ep::J(0x3001), &json!({}));
    fx.conn(0x2002, P1, cp(BOX), Ep::J(0x3001), &json!({}));
    fx.conn(0x2003, P1, cp(0x1101), Ep::J(0x3001), &json!({}));
    fx.junction(0x3001, P1, &[0x2002, 0x2001, 0x2003]);
    fx.build()
}

#[test]
fn mfg008_reports_a_fine_stranded_wire_into_an_idc_clamp() {
    rule_table(
        "EW-MFG-008",
        vec![
            Case::reports("idc", clamp(&json!({"clamp_type": "idc"}), 2), |c, f| {
                assert_eq!(f.len(), 2, "case {c}: {f:#?}");
                assert_eq!(f[0].code, "140008");
                assert_eq!(f[0].severity, ew_checks::Severity::Warning);
                assert!(f.iter().all(|x| x.targets[0].kind == Kind::Connection), "{f:#?}");
                assert!(
                    f[0].message()
                        .contains("fine-stranded wire cannot be used in an insulation-displacement clamp"),
                    "{}",
                    f[0].message()
                );
                assert_worded(f);
            }),
            Case::silent("screw", clamp(&json!({"clamp_type": "screw"}), 2)),
            Case::silent("no clamp data", clamp(&json!({}), 2)),
        ],
    );
}

#[test]
fn pot010_reports_more_conductors_than_the_clamp_takes() {
    rule_table(
        "EW-POT-010",
        vec![
            Case::reports(
                "two on one",
                clamp(&json!({"clamp_type": "screw", "max_conductors": 1}), 2),
                |c, f| {
                    assert_eq!(f.len(), 1, "case {c}: {f:#?}");
                    assert_eq!(f[0].code, "005010");
                    assert_eq!(f[0].severity, ew_checks::Severity::Error);
                    assert_eq!(f[0].targets, vec![target(Kind::Function, BOX)]);
                    assert!(
                        f[0].message().ends_with(
                            "accepts 1 conductor, but 2 are connected to it. Move one to another clamp, or use a twin ferrule for two of the same size."
                        ),
                        "{}",
                        f[0].message()
                    );
                    assert_worded(f);
                },
            ),
            Case::reports("two that meet at a junction", met_at_a_junction(), |c, f| {
                assert_eq!(f.len(), 1, "case {c}: {f:#?}");
                let fix = f[0].fix.as_ref().expect("its junction's order");
                assert_eq!(fix.command, "junction.open");
                assert_eq!(fix.params, json!({"junction": us(0x3001)}));
                assert_worded(f);
            }),
            Case::silent(
                "one on one",
                clamp(&json!({"clamp_type": "screw", "max_conductors": 1}), 1),
            ),
            Case::silent("capacity not named", clamp(&json!({"clamp_type": "screw"}), 3)),
            Case::silent(
                "a wire of a cable moulded on, whatever clamp the part gives",
                clamp_on(
                    &json!({"designation": "BN", "clamp_type": "screw", "max_conductors": 1, "csa_max": "1.5"}),
                    2,
                    &json!({"overrides": {"csa": "2.5"}}),
                    &json!({"lead": {"moulded": true}}),
                ),
            ),
            Case::reports(
                "a size outside the range",
                clamp_with(
                    &json!({"clamp_type": "screw", "csa_min": "0.5", "csa_max": "1.5"}),
                    1,
                    &json!({"overrides": {"csa": "2.5"}}),
                ),
                |c, f| {
                    assert_eq!(f.len(), 1, "case {c}: {f:#?}");
                    assert!(
                        f[0].message().contains("accepts 0.5–1.5 mm², but ")
                            && f[0].message().ends_with(
                                "of 2.5 mm² is connected to it. Connect the wire to a clamp for its size."
                            ),
                        "{}",
                        f[0].message()
                    );
                    assert_worded(f);
                },
            ),
            Case::silent(
                "a size inside the range",
                clamp_with(
                    &json!({"clamp_type": "screw", "csa_min": "0.5", "csa_max": "2.5"}),
                    1,
                    &json!({"overrides": {"csa": "2.5"}}),
                ),
            ),
            // A gauge by its standard area (FT-2549): 4/0 AWG is 107.219 mm², AWG 14 is 2.081 mm²; the message prints
            // the wire's size as given.
            Case::reports(
                "a 4/0 AWG wire on a 2.5 mm² clamp",
                clamp_with(
                    &json!({"clamp_type": "screw", "csa_min": "0.5", "csa_max": "2.5"}),
                    1,
                    &json!({"overrides": {"csa": {"awg": -3}}}),
                ),
                |c, f| {
                    assert_eq!(f.len(), 1, "case {c}: {f:#?}");
                    assert!(
                        f[0].message().ends_with(
                            "of AWG4/0 is connected to it. Connect the wire to a clamp for its size."
                        ),
                        "{}",
                        f[0].message()
                    );
                    assert_worded(f);
                },
            ),
            Case::silent(
                "an AWG 14 wire on a 2.5 mm² clamp",
                clamp_with(
                    &json!({"clamp_type": "screw", "csa_min": "0.5", "csa_max": "2.5"}),
                    1,
                    &json!({"overrides": {"csa": {"awg": 14}}}),
                ),
            ),
            // A range as a datasheet rounds it to the hundredth: AWG 14 is 2.081 mm², within 0.005 mm² of 2.08, not of 2.07.
            Case::silent(
                "an AWG 14 wire on a clamp up to 2.08 mm²",
                clamp_with(
                    &json!({"clamp_type": "screw", "csa_min": "0.5", "csa_max": "2.08"}),
                    1,
                    &json!({"overrides": {"csa": {"awg": 14}}}),
                ),
            ),
            Case::reports(
                "an AWG 14 wire on a clamp up to 2.07 mm²",
                clamp_with(
                    &json!({"clamp_type": "screw", "csa_min": "0.5", "csa_max": "2.07"}),
                    1,
                    &json!({"overrides": {"csa": {"awg": 14}}}),
                ),
                |c, f| assert_eq!(f.len(), 1, "case {c}: {f:#?}"),
            ),
        ],
    );
}

/// One wire from -K<counter> to -K2 whose end at the first is set bare by hand (`end_a`: the end the connection reaches
/// through its endpoint a). The wire reads From the lower tag: numbering the first 3 turns the wire round, and the end
/// set by hand stays at its connection point.
#[test]
fn an_end_set_by_hand_stays_with_its_cp_when_the_wire_turns_round() {
    let mut from = Vec::new();
    for counter in [1, 3] {
        let mut fx = Fx::base();
        fx.func_tagged(0x1001, counter, P1);
        fx.func_tagged(0x1002, 2, P1);
        fx.conn(
            0x2001,
            P1,
            cp(0x1001),
            cp(0x1002),
            &json!({"overrides": {"end_a": {"treatment": "bare"}}}),
        );
        let m = fx.build();
        let q = ew_derive::Q::new(&m);
        let set = q.get::<ew_derive::WireRecordSet>(());
        let r = set.first().expect("the wire");
        let at = (r.wire.ends.iter())
            .position(|e| e.cp.function.to_string() == us(0x1001))
            .expect("its end at the first function");
        assert_eq!(
            (r.ends[at].treatment, r.ends[at].treated_by),
            (ew_derive::EndTreatment::Bare, ew_derive::TreatedBy::Hand),
            "counter {counter}"
        );
        assert!(
            r.ends[1 - at].treated_by != ew_derive::TreatedBy::Hand,
            "counter {counter}"
        );
        from.push(at);
    }
    assert_eq!(from, [0, 1], "the wire turned round");
}

/// EW-MFG-009's finding about an end names the clamp and the wire, not the wire's From or To: a twin ferrule set by hand
/// that no second wire shares keeps its fingerprint when numbering the first device 3 turns the wire round.
#[test]
fn an_end_s_finding_keeps_its_fingerprint_when_the_wire_turns_round() {
    let fingerprints: Vec<_> = [1, 3]
        .into_iter()
        .map(|counter| {
            let mut fx = Fx::base();
            fx.func_tagged(0x1001, counter, P1);
            fx.func_tagged(0x1002, 2, P1);
            fx.conn(
                0x2001,
                P1,
                cp(0x1001),
                cp(0x1002),
                &json!({"overrides": {"end_a": {"treatment": "twin_ferrule"}}}),
            );
            let f = findings_of(&fx.build(), "EW-MFG-009");
            assert_eq!(f.len(), 1, "counter {counter}: {f:#?}");
            f[0].fingerprint
        })
        .collect();
    assert_eq!(fingerprints[0], fingerprints[1]);
}

/// EW-POT-010's finding about a wire of a size outside its clamp's range names the wire by its identity: a wire to -K1,
/// which takes the number of the wire to -K9, leaves the finding's fingerprint as it was.
#[test]
fn a_size_finding_keeps_its_fingerprint_when_the_wire_is_renumbered() {
    let model = |thin: bool| {
        let mut fx = Fx::base();
        fx.part(
            PART,
            "BOX-1",
            &json!({"cp_pattern": [
                {"idx": 0, "designation": "1", "clamp_type": "screw", "csa_min": "0.5", "csa_max": "1.5"},
                {"idx": 1, "designation": "2"},
            ]}),
        );
        fx.device(BOX_DEVICE, "A", Some(1))
            .with_parts(BOX_DEVICE, &[PART]);
        fx.drawn_function(BOX, BOX_DEVICE, P1, [0, 0]);
        fx.rec_mut(&us(BOX))["kind"] = json!("black_box");
        fx.func_tagged(0x1100, 9, P1);
        // The wire's number: renumbered from 1.1 to 1.2 where the thin wire is drawn.
        fx.conn(
            0x2001,
            P1,
            cp(BOX),
            cp(0x1100),
            &json!({"overrides": {"csa": "2.5"}, "number": {"assigned": {"counter": if thin { 2 } else { 1 }}}}),
        );
        if thin {
            // A wire of a size the clamp takes, to -K1.
            fx.func_tagged(0x1101, 1, P1);
            fx.conn(
                0x2002,
                P1,
                cp(BOX),
                cp(0x1101),
                &json!({"overrides": {"csa": "1"}, "number": {"assigned": {"counter": 1}}}),
            );
        }
        let f = findings_of(&fx.build(), "EW-POT-010");
        assert_eq!(f.len(), 1, "{f:#?}");
        (f[0].message(), f[0].fingerprint)
    };
    let (alone, both) = (model(false), model(true));
    assert_ne!(alone.0, both.0, "the wire took another number");
    assert_eq!(alone.1, both.1);
}

/// A wire from -1K<counter> to -1K2 whose markers (the far ends, `-1K2:1` and `-1K<counter>:1`) do not fit the stock's wire
/// marker of one line of 3 characters.
fn misfit_markers(counter: u32) -> ew_model::Model {
    const MARKER: u128 = 0x7101;
    let mut fx = Fx::base();
    fx.part(
        MARKER,
        "MRK-3",
        &json!({"kind": "marker", "sections": {"marker": {"marks": "wire", "lines": 1, "chars": 3}}}),
    );
    fx.settings = json!({"workshop": {"stock": [{"copy": us(MARKER)}]}});
    fx.func_tagged(0x1001, counter, P1);
    fx.func_tagged(0x1002, 2, P1);
    fx.conn(0x2001, P1, cp(0x1001), cp(0x1002), &none());
    fx.build()
}

/// EW-MFG-004's finding about an end's marker names the wire and the clamp, not the wire's From or To: the marker at
/// -1K2 keeps its fingerprint when numbering the first device 3 turns the wire round.
#[test]
fn a_marker_s_finding_keeps_its_fingerprint_when_the_wire_turns_round() {
    let fingerprints: Vec<_> = [1, 3]
        .into_iter()
        .map(|counter| {
            let f = findings_of(&misfit_markers(counter), "EW-MFG-004");
            assert_eq!(f.len(), 2, "counter {counter}: {f:#?}");
            let at_k2: Vec<_> = f.iter().filter(|x| x.message().contains(" at -1K2")).collect();
            assert_eq!(at_k2.len(), 1, "counter {counter}: {f:#?}");
            // What the text needs is counted after the shortening, as Labels… counts it: "1K1:1" of "-1K1:1".
            assert!(
                at_k2[0].message().contains("needs 5 characters"),
                "{}",
                at_k2[0].message()
            );
            at_k2[0].fingerprint
        })
        .collect();
    assert_eq!(fingerprints[0], fingerprints[1]);
}

/// EW-MFG-004 judges in release mode as well as online, as EW-MFG-008 and 009 do (doc 15 §4.5.5): the check before a
/// release names a marker that does not fit.
#[test]
fn mfg004_reports_in_release_mode() {
    let m = misfit_markers(1);
    let q = ew_derive::Q::new(&m);
    let found = ew_checks::run(&q, &ew_checks::FULL, ew_checks::CheckMode::Release)
        .findings
        .into_iter()
        .filter(|f| f.rule == "EW-MFG-004")
        .count();
    assert_eq!(found, 2);
}

/// A project of its own with the strips -X1 and -X1031 and the terminal 1, whose stock holds the markers `stock`: each
/// what it marks, its lines and its characters.
fn strips_on(stock: &[(&str, u32, u32)]) -> Model {
    let mut fx = Fx::base();
    let mut copies = Vec::new();
    for (n, (marks, lines, chars)) in (0u128..).zip(stock) {
        let marker = json!({"marks": marks, "lines": lines, "chars": chars});
        fx.part(
            0x7100 + n,
            &format!("OWN-{marks}"),
            &json!({"kind": "marker", "sections": {"marker": marker}}),
        );
        copies.push(json!({"copy": us(0x7100 + n)}));
    }
    fx.settings = json!({"workshop": {"stock": copies}});
    fx.strip(0x4001, 1);
    fx.strip(0x4002, 1031);
    fx.rail_terminal(1, 0x4001, None, None);
    fx.rail_terminal(2, 0x4002, None, None);
    fx.build()
}

/// EW-MFG-024: a strip's name that is too long for the marker it is printed on is a finding of the check, in release
/// mode too, with what the marker holds, what the name needs and the workshop stock as its way; a marker made for
/// strips prints it, whatever the terminals' marker holds, and a name that does not fit that one says so of it.
#[test]
fn mfg024_names_the_strip_labels_their_marker_is_too_short_for() {
    let mfg024 = |m: &Model| release_findings_of(m, "EW-MFG-024");
    let found = mfg024(&strips_on(&[("terminal", 1, 4)]));
    assert_eq!(found.len(), 1, "{found:#?}");
    let f = &found[0];
    assert_eq!(f.severity, ew_checks::Severity::Warning);
    assert_eq!(f.targets.len(), 1, "-X1 fits: {f:#?}");
    assert_eq!(
        f.message(),
        "-?X1031 does not fit OWN-terminal, which has 1 line of 4 characters: it needs 6. The stock has no marker for strips, so the terminal marker is used."
    );
    assert_eq!(f.fix.as_ref().expect("a way").command, "parts.stock");
    assert!(mfg024(&strips_on(&[("terminal", 1, 4), ("strip", 1, 12)])).is_empty());
    let own = mfg024(&strips_on(&[("strip", 1, 5), ("terminal", 1, 12)]));
    assert_eq!(own.len(), 1, "{own:#?}");
    assert!(
        own[0]
            .message()
            .ends_with("OWN-strip, which has 1 line of 5 characters: it needs 6"),
        "{}",
        own[0].message()
    );
    // The stock has no marker at all: nothing says what holds.
    assert!(mfg024(&strips_on(&[])).is_empty());
}

/// EW-MFG-024 names a text once, however many labels print it: a terminal L1234 on each of two strips.
#[test]
fn mfg024_names_each_text_once() {
    let mut fx = Fx::base();
    fx.part(
        0x7100,
        "OWN-terminal",
        &json!({"kind": "marker", "sections": {"marker": {"marks": "terminal", "lines": 1, "chars": 4}}}),
    );
    fx.settings = json!({"workshop": {"stock": [{"copy": us(0x7100)}]}});
    for (n, strip) in [(1, 0x4001), (2, 0x4002)] {
        fx.strip(strip, u32::try_from(n).expect("a counter"));
        fx.drawn_terminal(
            n,
            strip,
            "L1234",
            0x1000 + n,
            P1,
            [40 * i64::try_from(n).expect("a place"), 40],
        );
    }
    let found = release_findings_of(&fx.build(), "EW-MFG-024");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].targets.len(), 2, "both terminals");
    assert_eq!(
        found[0].message(),
        "L1234 does not fit OWN-terminal, which has 1 line of 4 characters: it needs 5"
    );
}

/// EW-MFG-001 asks a length only of a project with a panel layout: wires without one in a project without a layout
/// are no finding (doc 12 §9).
#[test]
fn mfg001_is_quiet_in_a_project_without_a_layout() {
    let m = clamp(&json!({}), 2);
    assert!(findings_of(&m, "EW-MFG-001").is_empty());
}

#[test]
fn pot010_includes_part_number_in_en_and_nl() {
    let m_count = clamp(&json!({"clamp_type": "screw", "max_conductors": 1}), 2);
    let f_count = findings_of(&m_count, "EW-POT-010");
    assert_eq!(f_count.len(), 1);
    assert!(f_count[0].message().contains("BOX-1"), "{}", f_count[0].message());
    let nl_count = ew_checks::messages::render(&f_count[0], "nl");
    assert!(nl_count.contains("BOX-1"), "{nl_count}");

    let m_csa = clamp_with(
        &json!({"clamp_type": "screw", "csa_min": "0.5", "csa_max": "1.5"}),
        1,
        &json!({"overrides": {"csa": "2.5"}}),
    );
    let f_csa = findings_of(&m_csa, "EW-POT-010");
    assert_eq!(f_csa.len(), 1);
    assert!(f_csa[0].message().contains("BOX-1"), "{}", f_csa[0].message());
    let nl_csa = ew_checks::messages::render(&f_csa[0], "nl");
    assert!(nl_csa.contains("BOX-1"), "{nl_csa}");
}
