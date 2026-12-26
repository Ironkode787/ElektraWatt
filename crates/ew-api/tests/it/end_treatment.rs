// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The treatment of a wire's ends on the sample (doc 13 §4): the two wires of 2.5 mm² on -X1031:PE clamp a (from the
//! earth stud -101W2 and on to -X1031:SH) share a twin ferrule, with its part from the generic stock; the shop's
//! `two_wires` set to a ferrule each gives two ferrules, which the terminal's clamp of one conductor cannot take
//! (EW-POT-010); the wires that leave the earth stud through one star each keep their own end there;
//! `project.settings.set` sets the two members in words.

use crate::common;

use ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_api::output::NavKind;
use ew_api::{AnyCommand, Session};
use ew_ids::Id;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) -> Result<ew_api::Receipt, ew_api::CmdError> {
    let cmd = AnyCommand {
        name: name.into(),
        params,
    };
    match s.execute(&cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&cmd).and_then(|p| s.commit(p)),
        other => other,
    }
}

/// The cells of the columns `keys` of the wire `no` in the Connections table.
fn cells(s: &Session, no: &str, keys: &[&str]) -> Vec<String> {
    let t = s.navigator_table(NavKind::Connections);
    let row = (t.nodes.iter())
        .find(|n| n.table_row && n.label == no)
        .unwrap_or_else(|| panic!("no wire {no}"));
    keys.iter()
        .map(|k| {
            let c = t.columns.iter().position(|c| c.key == *k).expect("the column");
            row.cells[c].clone()
        })
        .collect()
}

/// The EW-POT-010 findings of a check before delivery, as their messages.
fn over_capacity(s: &Session) -> Vec<String> {
    s.check(&PRE_DELIVERY, CheckMode::Release)
        .findings
        .iter()
        .filter(|f| f.rule == "EW-POT-010")
        .map(|f| f.message())
        .collect()
}

#[test]
fn two_wires_of_one_size_on_one_clamp_share_a_twin_ferrule() {
    let mut s = common::sample();
    let keys = ["to_end", "to_part", "to_strip"];
    let from_stud = common::wire_between(&s, "-101W2,PE", "-X1031:PE,a");
    let on = common::wire_between(&s, "-X1031:PE,a", "-X1031:SH,a");
    assert_eq!(
        cells(&s, &from_stud, &keys),
        [
            format!("twin 2.5, blue collar · {on}").as_str(),
            "EW-GEN-FER-2X2.5",
            "10"
        ]
    );
    assert_eq!(
        cells(&s, &on, &["from_end"]),
        [format!("twin 2.5, blue collar · {from_stud}")]
    );
    assert_eq!(over_capacity(&s), Vec::<String>::new());
    run(
        &mut s,
        "project.settings.set",
        json!({"member": "workshop.two_wires", "value": "ferrule_each"}),
    )
    .expect("a ferrule each");
    assert_eq!(
        cells(&s, &from_stud, &keys),
        ["ferrule 2.5, blue collar", "EW-GEN-FER-2.5", "10"]
    );
    let over = over_capacity(&s);
    assert!(
        over.iter()
            .any(|m| m.starts_with("-X1031:PE")
                && m.contains("accepts 1 conductor, but 2 are connected to it. ")),
        "{over:?}"
    );
}

#[test]
fn the_workshop_members_are_set_in_words() {
    let mut s = common::sample();
    run(
        &mut s,
        "project.settings.set",
        json!({"member": "workshop.ferrules", "value": "every_fine_stranded_end"}),
    )
    .expect("every fine-stranded end");
    assert_eq!(
        s.query().project().settings.workshop.ferrules,
        ew_schema::FerruleRule::EveryFineStrandedEnd
    );
    let refused = run(
        &mut s,
        "project.settings.set",
        json!({"member": "workshop.ferrules", "value": "sideways"}),
    )
    .expect_err("an unknown rule");
    assert!(
        format!("{refused}").contains("not_into_spring_clamps"),
        "{refused}"
    );
    run(
        &mut s,
        "project.settings.set",
        json!({"member": "workshop.ferrules", "value": null}),
    )
    .expect("the default");
    assert_eq!(
        s.query().project().settings.workshop.ferrules,
        ew_schema::FerruleRule::NotIntoSpringClamps
    );
}

/// The copy of the stock part numbered `number`.
fn stock(s: &Session, number: &str) -> String {
    let q = s.query();
    let parts = q.parts();
    q.project()
        .settings
        .workshop
        .stock
        .iter()
        .find(|r| {
            parts
                .get(r.copy)
                .is_some_and(|c| c.item.part_number.as_str() == number)
        })
        .map(|r| r.copy.to_string())
        .unwrap_or_else(|| panic!("no stock part {number}"))
}

/// The connection that lands on the end `end` of wire `no` and the member that holds its end set by hand.
fn end_of(s: &Session, no: &str, end: usize) -> (String, &'static str) {
    let t = s.navigator_table(NavKind::Connections);
    let row = (t.nodes.iter())
        .find(|n| n.table_row && n.label == no)
        .unwrap_or_else(|| panic!("no wire {no}"));
    let (c, at_a) = s.wire_end(&row.records, end).expect("an end of the project");
    (
        c.to_string(),
        if at_a {
            "overrides.end_a"
        } else {
            "overrides.end_b"
        },
    )
}

/// The EW-MFG-009 findings, as their messages and the commands of their quick fixes.
fn misfits(s: &Session) -> Vec<(String, Option<(String, Value)>)> {
    s.check(&PRE_DELIVERY, CheckMode::Release)
        .findings
        .iter()
        .filter(|f| f.rule == "EW-MFG-009")
        .map(|f| {
            (
                f.message(),
                f.fix.as_ref().map(|x| (x.command.clone(), x.params.clone())),
            )
        })
        .collect()
}

/// The sample's 103.8 lands on its earth stud -103W2 with a ring lug set by hand (the stock's ring lug M6, its sleeve the
/// strip length); a twin ferrule set there instead has no second wire and a ferrule part of 0.75 mm² does not fit the 2.5 mm² wire (EW-MFG-009), whose
/// quick fix gives the rule's end back, a ring lug, as the stud's clamp takes ring lugs; a part the project does not hold
/// is refused.
#[test]
fn an_end_set_by_hand_prints_as_set_and_a_misfit_is_reported() {
    let mut s = common::sample();
    let keys = ["to_end", "to_part", "to_strip"];
    assert_eq!(
        cells(&s, "103.8", &keys),
        ["ring lug M6", "EW-GEN-LUG-2.5-M6", "6"]
    );
    let (holder, member) = end_of(&s, "103.8", 1);
    let set = |s: &mut Session, value: Value| {
        run(
            s,
            "fields.set",
            json!({"kind": "connection", "targets": [holder], "path": member, "value": value}),
        )
    };
    assert_eq!(misfits(&s), Vec::new());
    // Its To end row in Properties: the ring lug, set by hand, with Reset; the stored member is not shown again.
    let sheet = s.property_sheet(&[holder.parse().expect("an ID")]);
    let rows: Vec<&ew_api::output::PropRow> = sheet.sections.iter().flat_map(|x| x.rows.iter()).collect();
    assert!(
        rows.iter().all(|r| !r.path.starts_with("overrides.end_")),
        "{:?}",
        rows.iter().map(|r| &r.path).collect::<Vec<_>>()
    );
    let row = (sheet.sections.iter().flat_map(|x| x.rows.iter()))
        .find(|r| r.key == "connection/derived.to_end")
        .expect("the To end row");
    assert_eq!(
        (&row.value, common::chip(&row.provenance), row.path.as_str()),
        (
            &ew_api::output::RowValue::One {
                json: json!("ring_lug"),
                text: "ring_lug".into()
            },
            ("overridden", "set manually".into()),
            "derived.to_end"
        )
    );
    assert!(row.actions.contains(&ew_api::output::RowAction::Reset), "{row:?}");
    set(&mut s, json!({"treatment": "twin_ferrule"})).expect("a twin ferrule");
    assert_eq!(cells(&s, "103.8", &keys[..1]), ["twin 2.5, blue collar"]);
    let found = misfits(&s);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0]
            .0
            .ends_with("does not fit: a twin ferrule without a second wire"),
        "{found:?}"
    );
    let (command, params) = found[0].1.clone().expect("Reset to the rule");
    run(&mut s, &command, params).expect("the quick fix");
    assert_eq!(cells(&s, "103.8", &keys[..1]), ["ring lug M6"]);
    assert_eq!(misfits(&s), Vec::new());
    let small = stock(&s, "EW-GEN-FER-0.75");
    set(&mut s, json!({"treatment": "ferrule", "part": {"copy": small}})).expect("a ferrule part");
    assert_eq!(cells(&s, "103.8", &keys[1..2]), ["EW-GEN-FER-0.75"]);
    let found = misfits(&s);
    assert!(
        found
            .iter()
            .any(|(m, _)| m.ends_with("a ferrule for 0.75 mm² on a 2.5 mm² wire")),
        "{found:?}"
    );
    let unknown = ew_ids::Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0042).to_string();
    set(&mut s, json!({"part": {"copy": unknown}})).expect_err("a part the project does not hold");
}

/// The cells `keys` of the wires `nos`.
fn ends(s: &Session, nos: &[&str], key: &str) -> Vec<String> {
    nos.iter().map(|n| cells(s, n, &[key]).remove(0)).collect()
}

/// The wires to -101G1:PE, -X1021:8 and -X1031:PE leave the earth stud -101W2 through one star's feed arm: each wire's
/// end there is its own. Two of them set by hand to two treatments keep them, and the third keeps the rule's ring lug;
/// each is stored on a connection of its own wire, never on the shared arm. The star then loses the wire to -X1021:8:
/// the two ends set by hand stay.
#[test]
fn two_wires_at_one_clamp_keep_their_own_ends() {
    let mut s = common::sample();
    let star = [
        common::wire_between(&s, "-101W2,PE", "-101G1,PE"),
        common::wire_between(&s, "-101W2,PE", "-X1021:8,b"),
        common::wire_between(&s, "-101W2,PE", "-X1031:PE,a"),
    ];
    let star: Vec<&str> = star.iter().map(String::as_str).collect();
    let shared: Vec<String> = {
        let t = s.navigator_table(NavKind::Connections);
        let records = |no: &str| {
            (t.nodes.iter())
                .find(|n| n.table_row && n.label == no)
                .map(|n| n.records.iter().map(ToString::to_string).collect::<Vec<_>>())
                .unwrap_or_default()
        };
        let (a, b) = (records(star[0]), records(star[2]));
        a.into_iter().filter(|r| b.contains(r)).collect()
    };
    assert!(!shared.is_empty(), "the star's feed arm");
    for (no, treatment) in [(star[0], "ferrule"), (star[2], "bare")] {
        let (holder, member) = end_of(&s, no, 0);
        assert!(!shared.contains(&holder), "{no} holds its end on the shared arm");
        run(
            &mut s,
            "fields.set",
            json!({"kind": "connection", "targets": [holder], "path": member, "value": {"treatment": treatment}}),
        )
        .expect("an end set by hand");
    }
    assert_eq!(
        ends(&s, &star, "from_end"),
        ["ferrule 2.5, blue collar", "ring lug M6", "bare"]
    );
    // The wire to -X1021:8 is pulled: the connections no other wire stands for go, the star keeps two wires.
    let gone: Vec<String> = {
        let t = s.navigator_table(NavKind::Connections);
        let row = (t.nodes.iter())
            .find(|n| n.table_row && n.label == star[1])
            .expect("the wire to -X1021:8");
        let others: Vec<String> = (t.nodes.iter())
            .filter(|n| n.table_row && n.label != star[1])
            .flat_map(|n| n.records.iter().map(ToString::to_string))
            .collect();
        row.records
            .iter()
            .map(ToString::to_string)
            .filter(|r| !others.contains(r))
            .collect()
    };
    run(&mut s, "connection.delete", json!({ "connections": gone })).expect("the wire to -X1021:8 pulled");
    // The numbers follow the pull; the two wires are known by their To ends, -101G1 and -X1031:PE.
    let t = s.navigator_table(NavKind::Connections);
    let col = |k: &str| t.columns.iter().position(|c| c.key == k).expect("a column");
    let from_end_to = |to: &str| {
        (t.nodes.iter())
            .find(|n| n.table_row && n.cells[col("from")] == "-101W2" && n.cells[col("to")] == to)
            .map(|n| n.cells[col("from_end")].clone())
            .unwrap_or_else(|| panic!("no wire to {to}"))
    };
    assert_eq!(
        [from_end_to("-101G1"), from_end_to("-X1031:PE")],
        ["ferrule 2.5, blue collar", "bare"]
    );
}

/// From any connection of a wire, Properties set both of its ends (`Session::layout_edit` of the rows From end and
/// To end); the stored member is the wire's own connection's.
#[test]
fn properties_set_either_end_of_a_wire() {
    let mut s = common::sample();
    let (holder, _) = end_of(&s, "101.1", 0);
    for (row, text, cell) in [
        ("derived.from_end", "bare", "from_end"),
        ("derived.to_end", "ring_lug", "to_end"),
    ] {
        let cmd = s
            .layout_edit(&ew_api::output::LayoutEdit {
                kind: "connection".into(),
                target: holder.parse().expect("an ID"),
                others: Vec::new(),
                row: row.into(),
                text: text.into(),
            })
            .expect("the end's command");
        run(&mut s, &cmd.name, cmd.params).expect("the end set by hand");
        // A ring lug names the stud of the stock's lug that fits the wire ("ring lug M6").
        let shown = cells(&s, "101.1", &[cell]).remove(0);
        assert!(shown.starts_with(&text.replace('_', " ")), "{shown}");
    }
}

/// A workshop setting that is not set shows the value that applies, as the project's default.
#[test]
fn an_unset_workshop_setting_shows_its_default() {
    let s = common::sample();
    let sheet = s.property_sheet(&[s.query().project().id.as_uuid()]);
    let row = (sheet.sections.iter().flat_map(|x| x.rows.iter()))
        .find(|r| r.key == "project/settings.workshop.two_wires")
        .expect("the Two wires row");
    assert_eq!(
        (&row.value, common::chip(&row.provenance)),
        (
            &ew_api::output::RowValue::One {
                json: json!("twin_ferrule"),
                text: "twin_ferrule".into()
            },
            ("derived", "project default".into())
        )
    );
}

/// An unset workshop length prints its default in millimetres, an optional length as a required one: the door loop's
/// "300 mm" beside the reserve's "50 mm".
#[test]
fn an_unset_workshop_length_prints_in_millimetres() {
    let mut s = common::sample();
    let text = |s: &Session, key: &str| {
        let sheet = s.property_sheet(&[s.query().project().id.as_uuid()]);
        let row = (sheet.sections.iter().flat_map(|x| x.rows.iter()))
            .find(|r| r.key == key)
            .unwrap_or_else(|| panic!("the row {key}"))
            .clone();
        match row.value {
            ew_api::output::RowValue::One { text, .. } => text,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(text(&s, "project/settings.workshop.door_loop"), "300 mm");
    assert_eq!(text(&s, "project/settings.workshop.reserve"), "50 mm");
    // A length set reads as the unset one does, whether typed bare, with its millimetres or in centimetres; with the
    // project's decimal comma, with that comma.
    for typed in ["250", "250 mm", "25 cm"] {
        let value = s
            .parse_field_input("project", "settings.workshop.reserve", typed)
            .expect("a length")
            .value;
        let set = json!({"member": "workshop.reserve", "value": value});
        run(&mut s, "project.settings.set", set).expect("the reserve set");
        assert_eq!(text(&s, "project/settings.workshop.reserve"), "250 mm", "{typed}");
    }
    let set = json!({"member": "workshop.door_loop", "value": 7_500_000});
    run(&mut s, "project.settings.set", set).expect("the door loop set");
    let comma = json!({"member": "languages", "value": {"source": "en-GB", "decimal_separator": "comma"}});
    run(&mut s, "project.settings.set", comma).expect("a decimal comma");
    assert_eq!(text(&s, "project/settings.workshop.door_loop"), "7,5 mm");
}

/// Each end's marker names the far end (doc 13 §5.1); a core and a jumper carry none; a long one is broken to the
/// stock's wire marker, and one that still does not fit is kept whole and EW-MFG-004 names it; wire-number marking
/// prints the number; a marker set by hand wins, `none` leaves the end unmarked.
#[test]
fn each_end_is_marked_with_its_far_end() {
    let mut s = common::sample_with_field_wires(true);
    let keys = ["from_marker", "to_marker"];
    assert_eq!(cells(&s, "101.1", &keys), ["-101Q1:1", "-X1011:L1"]);
    assert_eq!(cells(&s, "-101W1 BN", &keys), ["", ""]);
    let jumper = common::wire_between(&s, "-101G1,+1", "-101G1,+2");
    assert_eq!(cells(&s, &jumper, &keys), ["", ""]);
    // The stock's wire marker holds two lines of 12: a field wire's marker that is longer is broken over the two (102.8,
    // its lamp moved to +FLD).
    let long = |r: &ew_derive::WireRecord| r.ends.iter().any(|e| lines(e).len() == 2);
    let records = s.query().get::<ew_derive::WireRecordSet>(());
    assert!(
        records
            .iter()
            .any(|r| r.number.as_deref() == Some("102.8") && long(r))
    );
    let fits = |s: &Session| {
        s.check(&PRE_DELIVERY, CheckMode::Online)
            .findings
            .iter()
            .filter(|f| f.rule == "EW-MFG-004")
            .map(|f| f.message())
            .collect::<Vec<_>>()
    };
    assert_eq!(fits(&s), Vec::<String>::new());
    // Both ends on two lines of 12 do not fit a field wire's: kept whole, named by EW-MFG-004.
    run(
        &mut s,
        "project.settings.set",
        json!({"member": "workshop.marking", "value": "both_ends"}),
    )
    .expect("both-ends marking");
    let found = fits(&s);
    assert!(
        found.iter().any(|m| m.contains(" characters, but a line has 12")),
        "{found:?}"
    );
    run(
        &mut s,
        "project.settings.set",
        json!({"member": "workshop.marking", "value": null}),
    )
    .expect("the default");
    let (holder, member) = end_of(&s, "101.1", 0);
    for (marker, shown) in [(json!({"text": "K1"}), "K1"), (json!("none"), "")] {
        run(
            &mut s,
            "fields.set",
            json!({"kind": "connection", "targets": [holder], "path": member, "value": {"marker": marker}}),
        )
        .expect("a marker set by hand");
        assert_eq!(cells(&s, "101.1", &keys[..1]), [shown]);
    }
    run(
        &mut s,
        "project.settings.set",
        json!({"member": "workshop.marking", "value": "wire_number"}),
    )
    .expect("wire-number marking");
    assert_eq!(cells(&s, "101.2", &keys), ["101.2", "101.2"]);
}

/// The lines an end's marker carries.
fn lines(end: &ew_derive::EndRecord) -> Vec<String> {
    match &end.marker {
        ew_derive::MarkerText::Lines(l) => l.clone(),
        ew_derive::MarkerText::NotMarked(_) => Vec::new(),
    }
}

/// Only a tag loses its product sign on a marker too short for it (doc 13 §5.2), here one line of 7: the far end.
/// The name of a potential and a text set by hand keep their minus, on the wire and on its label, and EW-MFG-004 says
/// that they do not fit.
#[test]
fn only_a_tag_loses_its_sign_on_a_short_marker() {
    use ew_schema::Marking::{Destination, Potential};
    // The sample with the potential of 101.1 named -24V/PS1.
    let sample = |marking: ew_schema::Marking| {
        let (mut project, mut records, lib) = common::sample_records();
        for r in &mut records {
            if let ew_schema::Record::PotentialDef(d) = r
                && d.name.as_str() == "L1"
            {
                d.name = "-24V/PS1".parse().expect("a name");
            }
        }
        let lib = (lib.into_iter())
            .map(|d| match d {
                ew_schema::LibDocument::Part(mut c) if c.item.part_number.as_str() == "EW-GEN-MRK-1" => {
                    let marker = c.item.sections.marker.as_mut().expect("a marker section");
                    (marker.lines, marker.chars) = (Some(1), Some(7));
                    let whole = ew_schema::LibDocument::Part(c.clone());
                    c.sha256 = ew_schema::Sha256(ew_format::library_copy_hash(&whole).expect("a hash"));
                    ew_schema::LibDocument::Part(c)
                }
                other => other,
            })
            .collect();
        project.settings.workshop.marking = marking;
        common::session_of(project, records, lib)
    };
    let from = |s: &Session| {
        let q = s.query();
        let records = q.get::<ew_derive::WireRecordSet>(());
        let wire = (records.iter()).find(|r| r.number.as_deref() == Some("101.1"));
        let wire = wire.expect("wire 101.1");
        let label = (q.get::<ew_derive::LabelRows>(()).iter())
            .find(|l| l.target == ew_derive::LabelTarget::WireEnd(wire.wire.id, 0))
            .expect("its label")
            .clone();
        assert_eq!(label.lines, lines(&wire.ends[0]));
        assert_eq!(label.fits, wire.ends[0].marker_fits);
        let shown = label.lines.join(" / ");
        let report = s.check(&PRE_DELIVERY, CheckMode::Online);
        let found = (report.findings.iter()).any(|f| f.rule == "EW-MFG-004" && f.message().contains(&shown));
        assert!(label.fits || found, "no finding says that {shown} does not fit");
        (shown, label.fits)
    };
    let (shown, fits) = from(&sample(Destination));
    assert_eq!((shown.as_str(), fits), ("101Q1:1", true), "the far end is a tag");
    let mut s = sample(Potential);
    let (shown, fits) = from(&s);
    assert_eq!((shown.as_str(), fits), ("-24V/PS1", false), "a potential's name");
    let (holder, member) = end_of(&s, "101.1", 0);
    let by_hand = json!({"kind": "connection", "targets": [holder], "path": member,
        "value": {"marker": {"text": "-24V1 ab"}}});
    run(&mut s, "fields.set", by_hand).expect("a marker set by hand");
    let (shown, fits) = from(&s);
    assert_eq!((shown.as_str(), fits), ("-24V1 ab", false), "a text set by hand");
}

/// A marker is corrected in the text a person wrote: Properties and the Connections table offer the text itself, never
/// the lines it is broken over, so one corrected word leaves every label line a part of that text; with both ends
/// marked they offer the two tags.
#[test]
fn a_broken_marker_is_corrected_in_its_text() {
    let mut s = common::sample();
    let (holder, member) = end_of(&s, "101.1", 0);
    let holder: ew_ids::Uuid = holder.parse().expect("an ID");
    let offered = |s: &Session| {
        let sheet = s.property_sheet(&[holder]);
        let row = (sheet.sections.iter().flat_map(|x| x.rows.iter()))
            .find(|r| r.key.ends_with("derived.from_marker"))
            .expect("the From marker row");
        let ew_api::output::RowValue::One { text, .. } = &row.value else {
            panic!("{:?}", row.value)
        };
        assert_eq!(
            cells(s, "101.1", &["from_marker"]),
            [text.as_str()],
            "the table's cell"
        );
        text.clone()
    };
    let correct = |s: &mut Session, was: &str, is: &str| {
        let text = offered(s).replace(was, is);
        let cmd = s
            .layout_edit(&ew_api::output::LayoutEdit {
                kind: "connection".into(),
                target: holder,
                others: Vec::new(),
                row: "derived.from_marker".into(),
                text: text.clone(),
            })
            .expect("the marker's command");
        run(s, &cmd.name, cmd.params).expect("the marker corrected");
        assert_eq!(offered(s), text);
        let records = s.query().get::<ew_derive::WireRecordSet>(());
        let wire = (records.iter()).find(|r| r.number.as_deref() == Some("101.1"));
        lines(&wire.expect("wire 101.1").ends[0])
    };
    let by_hand = |s: &mut Session, value: Value| {
        let set = json!({"kind": "connection", "targets": [holder], "path": member, "value": value});
        run(s, "fields.set", set).expect("the marker set");
    };
    by_hand(&mut s, json!({"marker": {"text": "Pump motor left"}}));
    assert_eq!(correct(&mut s, "left", "right"), ["Pump motor", "right"]);
    // As it was typed: a text of one's own keeps its minus.
    by_hand(&mut s, json!({"marker": {"text": "-X1011:L1 left"}}));
    assert_eq!(correct(&mut s, "left", "right"), ["-X1011:L1", "right"]);
    assert_eq!(offered(&s), "-X1011:L1 right");
    by_hand(&mut s, Value::Null);
    let both = json!({"member": "workshop.marking", "value": "both_ends"});
    run(&mut s, "project.settings.set", both).expect("both-ends marking");
    assert_eq!(offered(&s), "-X1011:L1 -101Q1:1");
    assert_eq!(correct(&mut s, ":L1", ":L2"), ["-X1011:L2", "-101Q1:1"]);
}

/// The part of an end set by hand is a link: a part that an end names is not deleted: the delete policy refuses it,
/// naming the wire.
#[test]
fn the_part_of_an_end_set_by_hand_is_a_link() {
    let mut s = common::colleague_sample();
    let copy = stock(&s, "EW-GEN-FER-2.5");
    let (holder, member) = end_of(&s, "101.4", 0);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [holder], "path": member, "value": {"treatment": "ferrule", "part": {"copy": copy}}}),
    )
    .expect("an end set by hand");
    let stored = |s: &Session| {
        let q = s.query();
        let c = q
            .connections()
            .get(Id::from_uuid(holder.parse().expect("an ID")))
            .expect("the end's connection")
            .clone();
        let end = if member.ends_with("end_a") {
            c.overrides.end_a.clone()
        } else {
            c.overrides.end_b.clone()
        };
        end.and_then(|e| e.part).map(|p| p.copy.to_string())
    };
    assert_eq!(stored(&s), Some(copy.clone()));
    // Taken off the stock, only the end names it.
    let stock_now: Vec<Value> = (s.query().project().settings.workshop.stock.iter())
        .map(|r| r.copy.to_string())
        .filter(|id| *id != copy)
        .map(|id| json!({ "copy": id }))
        .collect();
    run(&mut s, "workshop.stock", json!({ "stock": stock_now })).expect("the stock without it");
    let refused = match run(&mut s, "part.delete", json!({ "copy": copy })).expect_err("named by an end") {
        ew_api::CmdError::Model(_, Some(words)) => words.english(),
        other => panic!("refused in words: {other}"),
    };
    assert_eq!(
        refused,
        "part EW-GEN-FER-2.5 cannot be removed because wire 101.4 still refers to it"
    );
}

/// An end stored on any connection of the wire's own is where Properties and Reset find it: an end set on one of a
/// wire's own connections other than its carrier (as a carrier change leaves it) is the one the Properties row resets, and the Connections
/// table's first record of the wire is the connection that keeps its own values.
#[test]
fn an_end_is_reset_where_it_is_stored() {
    use ew_derive::WireRecordSet;
    let mut s = common::sample();
    let (wire, k, holder, at_a) = {
        let q = s.query();
        let records = q.get::<WireRecordSet>(());
        let shared = |c: &Id<ew_schema::Connection>| {
            records.iter().filter(|r| r.wire.constituents.contains(c)).count() > 1
        };
        records
            .iter()
            .filter(|r| r.number.is_some())
            .find_map(|r| {
                let own: Vec<(usize, Id<ew_schema::Connection>)> =
                    (r.wire.constituents.iter().copied().enumerate())
                        .filter(|(_, c)| !shared(c))
                        .collect();
                // Not the carrier, where an edit writes first: a connection of its own the wire takes its values from later.
                let (k, c) = *own
                    .iter()
                    .find(|(_, c)| *c != r.wire.id)
                    .filter(|_| own.len() >= 2)?;
                let a = [true, false]
                    .into_iter()
                    .find(|a| ew_derive::end_through(&q, &r.wire, k, *a) == Some(0))?;
                Some((r.number.clone()?, k, c, a))
            })
            .expect("a wire with two connections of its own")
    };
    let _ = k;
    let member = if at_a {
        "overrides.end_a"
    } else {
        "overrides.end_b"
    };
    run(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [holder.to_string()], "path": member, "value": {"treatment": "bare"}}),
    )
    .expect("an end stored on the last own connection");
    assert_eq!(cells(&s, &wire, &["from_end"]), ["bare"]);
    assert_eq!(
        end_of(&s, &wire, 0),
        (
            holder.to_string(),
            if at_a {
                "overrides.end_a"
            } else {
                "overrides.end_b"
            }
        )
    );
    let cmd = s
        .layout_edit(&ew_api::output::LayoutEdit {
            kind: "connection".into(),
            target: holder.as_uuid(),
            others: Vec::new(),
            row: "derived.from_end".into(),
            text: String::new(),
        })
        .expect("Reset's command");
    run(&mut s, &cmd.name, cmd.params).expect("the end reset");
    assert_ne!(
        cells(&s, &wire, &["from_end"]),
        ["bare"],
        "Reset gave the rule's back"
    );
}

/// Properties on a stretch several wires share (the feed arm of the star at the earth stud -101W2) show no one wire's
/// length or ends as editable: the rows are read-only and say that several wires share it; on a wire's own connection
/// a length typed in Properties is where the Connections table writes it, the wire's first own connection.
#[test]
fn properties_of_a_shared_stretch_are_read_only() {
    use ew_api::output::RowAction;
    use ew_derive::WireRecordSet;
    let mut s = common::sample();
    let arms = [
        common::wire_between(&s, "-101W2,PE", "-101G1,PE"),
        common::wire_between(&s, "-101W2,PE", "-X1031:PE,a"),
    ];
    let (shared, own) = {
        let q = s.query();
        let records = q.get::<WireRecordSet>(());
        let star: Vec<&ew_derive::WireRecord> = records
            .iter()
            .filter(|r| r.number.as_ref().is_some_and(|n| arms.contains(n)))
            .collect();
        let shared = (star[0].wire.constituents.iter())
            .find(|c| star[1].wire.constituents.contains(c))
            .copied()
            .expect("the star's feed arm");
        let wire = records
            .iter()
            .find(|r| r.own().len() >= 2)
            .expect("a wire with two connections of its own");
        (
            shared,
            (
                wire.own()[0],
                wire.own()[1],
                wire.number.clone().expect("a number"),
            ),
        )
    };
    let sheet = s.property_sheet(&[shared.as_uuid()]);
    for key in [
        "connection/derived.length",
        "connection/derived.from_end",
        "connection/derived.to_part",
    ] {
        let row = (sheet.sections.iter().flat_map(|x| x.rows.iter()))
            .find(|r| r.key == key)
            .unwrap_or_else(|| panic!("no row {key}"));
        assert!(
            !row.actions
                .iter()
                .any(|a| matches!(a, RowAction::Edit | RowAction::Override | RowAction::Reset)),
            "{key}: {:?}",
            row.actions
        );
        assert_eq!(
            common::chip(&row.provenance),
            (
                "derived",
                "several wires share this stretch. Set the values of one wire in the Connections table."
                    .into()
            ),
            "{key}"
        );
    }
    // On the wire's second own connection a length typed in Properties lands on its first, as the table's does.
    let (first, second, no) = own;
    let cmd = s
        .layout_edit(&ew_api::output::LayoutEdit {
            kind: "connection".into(),
            target: second.as_uuid(),
            others: Vec::new(),
            row: "derived.length".into(),
            text: "750".into(),
        })
        .expect("the length's command");
    run(&mut s, &cmd.name, cmd.params).expect("a length typed");
    assert_eq!(cells(&s, &no, &["length"]), ["750"]);
    let q = s.query();
    let length = |c: Id<ew_schema::Connection>| q.connections().get(c).and_then(|c| c.overrides.length);
    assert!(length(first).is_some() && length(second).is_none());
}

/// A marker whose far end is made outside the project names it as the wire list does (doc 13 §3.2, §5.2): with cores
/// marked, the core -101W1 BN from the external point L1 carries `ext. L1` at -X1011:L1, never the point's bare name.
#[test]
fn a_marker_names_an_external_far_end_as_the_list_does() {
    let mut s = common::sample();
    run(
        &mut s,
        "project.settings.set",
        json!({"member": "workshop.mark_cores", "value": true}),
    )
    .expect("cores marked");
    assert_eq!(
        cells(&s, "-101W1 BN", &["from", "to", "from_marker", "to_marker"]),
        ["ext. L1", "-X1011:L1", "", "ext. L1"]
    );
}

/// A cable's shield has the size and the colour its cable's part states for it, and the sample's part states none: its
/// row prints neither, and its ends take no ferrule, so its cable's earth core on the same clamp keeps a ferrule of its
/// own rather than a twin ferrule with a braid.
#[test]
fn a_shield_has_no_size_colour_or_ferrule_that_nothing_states() {
    let s = common::sample();
    let keys = [
        "colour",
        "cross_section",
        "from_end",
        "to_end",
        "from_part",
        "to_part",
    ];
    let shield = cells(&s, "-103W1 SHIELD", &keys);
    assert!(
        shield[..2]
            .iter()
            .all(|c| !c.contains("2.5") && !c.contains("GNYE")),
        "{shield:?}"
    );
    assert_eq!(shield[2..4], ["bare", "bare"], "{shield:?}");
    assert!(shield[4..].iter().all(String::is_empty), "{shield:?}");
    assert_eq!(
        cells(&s, "-103W1 GNYE", &["to_end"]),
        ["ferrule 2.5, blue collar"]
    );
}

/// A twin ferrule is never crimped of a wire the shop makes and one made on site (doc 13 §4.3): with the lamp -102E1
/// moved to +FLD, the jumper 102.7 and the field wire 102.8 leave -102Q1:14, both 2.5 mm²; 102.7 takes a ferrule of its
/// own there and says that 102.8 joins the clamp on site, 102.8 a ferrule of its own.
#[test]
fn a_shop_wire_and_a_site_wire_share_no_twin_ferrule() {
    let s = common::sample_with_field_wires(true);
    assert_eq!(
        cells(&s, "102.7", &["from_end", "from_part"]),
        [
            "ferrule 2.5, blue collar · 102.8 is added on site",
            "EW-GEN-FER-2.5"
        ]
    );
    assert_eq!(cells(&s, "102.8", &["from_end"]), ["ferrule 2.5, blue collar"]);
}
