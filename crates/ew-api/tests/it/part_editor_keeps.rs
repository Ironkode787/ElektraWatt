// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part of the project's own holds what the part editor cannot show (a colour outside the project's table, a unit
//! it does not offer, a member it has no column for), section by section: its cable cores, a terminal's levels, a PLC
//! card's channels, a contactor's contacts, its connection points and its technical values. Opened in the editor,
//! changed in one unrelated field and saved, the part comes back with nothing else changed. A cable's cores show the
//! colour they hold; each row is the held core it was opened from, what the person changes in it written over it and
//! the rest of it kept.

use crate::common;

use ew_api::{AnyCommand, PartDraftError, Session};
use ew_ids::{Id, Uuid};
use serde_json::{Value, json};

fn run(s: &mut Session, cmd: &AnyCommand) -> Result<ew_api::Receipt, ew_api::CmdError> {
    match s.execute(cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(cmd).and_then(|p| s.commit(p)),
        other => other,
    }
}

/// The held part numbered `number`, only in this project, with `odd` done to its item: the copy.
fn own_part(s: &mut Session, number: &str, odd: impl Fn(&mut Value)) -> Uuid {
    let copy = (s.query().parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("the sample holds {number}"));
    let mut item =
        serde_json::to_value(&s.query().parts().get(Id::from_uuid(copy)).expect("held").item).expect("JSON");
    odd(&mut item);
    let edit = AnyCommand {
        name: "part.edit_copy".into(),
        params: json!({"copy": copy.to_string(), "part": item}),
    };
    run(s, &edit).expect("the part takes what the editor cannot show");
    copy
}

/// The item of copy `copy` as JSON.
fn item(s: &Session, copy: Uuid) -> Value {
    serde_json::to_value(&s.query().parts().get(Id::from_uuid(copy)).expect("held").item).expect("JSON")
}

/// Opens `copy` in the editor, types each of `typed` and saves: the item before and after, without the description.
fn saved(s: &mut Session, copy: Uuid, typed: &[(&str, &str)]) -> (Value, Value) {
    let mut before = item(s, copy);
    let mut d = s.part_draft(copy).expect("its draft");
    for (field, text) in typed {
        s.set_draft_field(&mut d, field, text)
            .unwrap_or_else(|e| panic!("{field} takes {text}: {e:?}"));
    }
    let cmd = s.part_edit_plan(&d).expect("Save").command;
    run(s, &cmd).expect("saved");
    let mut after = item(s, copy);
    for v in [&mut before, &mut after] {
        v.as_object_mut().expect("an object").remove("description");
    }
    (before, after)
}

/// The item `number` given `odd`, saved after its description alone changed: nothing else changes.
fn kept(number: &str, odd: impl Fn(&mut Value)) {
    let mut s = common::colleague_sample();
    let copy = own_part(&mut s, number, odd);
    let (before, after) = saved(&mut s, copy, &[("description", "Changed in one word")]);
    assert_eq!(after, before, "{number}");
}

/// Every object of `v` that is an item of the array at `path` (a member name each), given the member `x_walk`; the
/// array holds at least one, so that the member is there to lose.
fn unknown_in(v: &mut Value, path: &[&str]) {
    let mut at = v;
    for p in path {
        at = &mut at[*p];
    }
    match at {
        Value::Array(items) if !items.is_empty() => {
            items.iter_mut().filter_map(Value::as_object_mut).for_each(|o| {
                o.insert("x_walk".into(), json!(1));
            })
        }
        Value::Object(o) => {
            o.insert("x_walk".into(), json!(1));
        }
        _ => panic!("nothing at {path:?}"),
    }
}

/// The cores of a cable part with a colour outside the project's table (a foreign BR), a pair, a cross-section of three
/// decimals and members the form has no column for.
fn odd_cores() -> Value {
    json!([
        {"core": "1", "colour": ["BK"], "csa": "0.205", "x_walk": 1},
        {"core": "2", "colour": [{"foreign": "BR"}], "csa": "0.205", "pair": 1},
        {"core": "3", "colour": ["GN", "YE"], "csa": "0.205"},
        {"core": "SH", "shield": true, "x_walk": 2}
    ])
}

/// A new cable's description reads its protective conductor as its cores are stored, however its colour was typed.
#[test]
fn a_new_cables_description_reads_a_green_yellow_typed_in_words() {
    let mut s = common::colleague_sample();
    let mut d = s.new_part_draft().expect("a new part");
    d.to_library = false;
    for (field, text) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-GY"),
        ("kind", "cable"),
        ("cable.marking", "own"),
        ("cable.colour.0", "BN"),
        ("cable.colour.1", "BU"),
        ("cable.colour.2", "green/yellow"),
    ] {
        s.set_draft_field(&mut d, field, text).expect(field);
    }
    let made = s.new_part_command(&d).expect("Save");
    run(&mut s, &made.command).expect("saved");
    let described = (s.query().parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == "OWN-GY")
        .map(|(_, c)| ew_derive::text_in(&c.item.description, None).to_owned())
        .expect("the new part");
    assert!(described.starts_with("3G1.5"), "{described}");
}

#[test]
fn a_cable_parts_cores_show_and_keep_what_they_hold() {
    let mut s = common::colleague_sample();
    // A part no cable takes: a cable takes its part's cores, and none may have a colour outside the project's table.
    let copy = crate::drive_cylinder::own_part_with(&mut s, "EW-GEN-CBL-6", "OWN-ODD", 40, |v| {
        v["sections"]["cable_cores"] = odd_cores();
    })
    .as_uuid();
    // The editor shows the held code and the cross-section with its unit.
    let d = s.part_draft(copy).expect("its draft");
    let colours: Vec<&str> = d.cable.table.iter().map(|r| r.colour.as_str()).collect();
    assert_eq!(colours, ["BK", "BR", "GNYE"]);
    assert_eq!(d.cable.csa, "0.205 mm\u{b2}");
    // Another field, then the outer diameter alone: the cores as they were, byte for byte.
    let (before, after) = saved(&mut s, copy, &[("description", "Changed in one word")]);
    assert_eq!(after, before);
    let (before, after) = saved(&mut s, copy, &[("cable.diameter", "7.25")]);
    assert_eq!(
        after["sections"]["cable_cores"],
        before["sections"]["cable_cores"]
    );
    assert_ne!(
        after["sections"]["cable"], before["sections"]["cable"],
        "the diameter is written"
    );
    // One colour changed: that row takes it and keeps the rest, every other row is kept.
    let (before, after) = saved(&mut s, copy, &[("cable.colour.0", "bu")]);
    let (was, now) = (
        &before["sections"]["cable_cores"],
        &after["sections"]["cable_cores"],
    );
    assert_eq!(
        now[0],
        json!({"core": "1", "colour": ["BU"], "csa": "0.205", "x_walk": 1})
    );
    for i in 1..4 {
        assert_eq!(now[i], was[i], "core {i}");
    }
    // A code the project's table does not know is refused in words, by the rule of the Cable form's cores.
    let mut d = s.part_draft(copy).expect("its draft");
    match s.set_draft_field(&mut d, "cable.colour.0", "BR") {
        Err(PartDraftError::Field(m)) => assert_eq!(m.text.key(), "error-cable-section-colour"),
        other => panic!("BR typed is refused: {other:?}"),
    }
    assert!(
        s.typed_colours("BR").is_err(),
        "the Cable form's rule refuses it too"
    );
}

/// A changed core row starts from the held core it was opened from and takes only what was typed in it: in a cable of
/// a pair, mixed cross-sections and a member the form has no column for, a colour changed keeps the pair of both
/// cores, a core renamed keeps its own cross-section, and a row the count drops and adds again is a new core. The
/// editor adds and drops rows only at the table's end (the count); there is no row inserted or deleted before another.
#[test]
fn a_changed_core_row_keeps_the_core_it_was_opened_from() {
    let mixed = json!([
        {"core": "1", "colour": ["BK"], "csa": {"awg": 18}, "pair": 1, "x_walk": 1},
        {"core": "2", "colour": ["WH"], "csa": {"awg": 18}, "pair": 1},
        {"core": "3", "colour": ["GN", "YE"], "csa": {"awg": 16}},
        {"core": "SCREEN", "shield": true}
    ]);
    let cores = |typed: &[(&str, &str)]| {
        let mut s = common::colleague_sample();
        let copy = own_part(&mut s, "EW-GEN-CBL-6", |v| {
            v["sections"]["cable_cores"] = mixed.clone();
        });
        let (_, after) = saved(&mut s, copy, typed);
        after["sections"]["cable_cores"].clone()
    };
    let now = cores(&[("cable.colour.0", "BN")]);
    assert_eq!(
        now[0],
        json!({"core": "1", "colour": ["BN"], "csa": {"awg": 18}, "pair": 1, "x_walk": 1})
    );
    assert_eq!(now[1], mixed[1], "its pair partner");
    let now = cores(&[("cable.core.2", "PE")]);
    assert_eq!(
        now[2],
        json!({"core": "PE", "colour": ["GN", "YE"], "csa": {"awg": 16}})
    );
    assert_eq!(now[3], mixed[3], "the shield keeps its name");
    let now = cores(&[("cable.cores", "2"), ("cable.cores", "3")]);
    assert_eq!(
        now.as_array().expect("cores")[..2],
        mixed.as_array().expect("cores")[..2]
    );
    assert_eq!(
        now[2],
        json!({"core": "BN", "colour": ["BN"], "csa": {"awg": 18}}),
        "a row added again is a new core"
    );
}

/// A cable with a size on every core but one shows no size in Cross-section, the sized cores' one kept beside the
/// field: a change of another field keeps what each core has, and a size typed goes to every core.
#[test]
fn a_core_without_a_cross_section_leaves_the_field_empty_until_one_is_typed() {
    let gap = json!([
        {"core": "1", "colour": ["BN"], "csa": "1.5"},
        {"core": "2", "colour": ["BU"], "csa": "1.5"},
        {"core": "3", "colour": ["GN", "YE"]}
    ]);
    let mut s = common::colleague_sample();
    let copy = own_part(&mut s, "EW-GEN-CBL-6", |v| {
        v["sections"]["cable_cores"] = gap.clone();
    });
    let mut d = s.part_draft(copy).expect("its draft");
    assert_eq!(
        (d.cable.csa.as_str(), d.cable.others.as_deref()),
        ("", Some("1.5 mm\u{b2}"))
    );
    // The preview does not claim a shared cross-section while a core has none, and shows it once one is typed.
    assert_eq!(d.cable.preview(false, None).as_deref(), Some("3G \u{b7} 1 2 3"));
    assert!(
        !d.cable
            .preview(false, d.name())
            .is_some_and(|p| p.contains("3G1.5")),
        "{:?}",
        d.cable.preview(false, d.name())
    );
    let _ = s.set_draft_field(&mut d, "cable.csa", "1.5");
    assert_eq!(
        d.cable.preview(false, d.name()).as_deref(),
        Some("3G1.5 \u{b7} 1 2 3")
    );
    let (_, after) = saved(&mut s, copy, &[("cable.colour.0", "bk")]);
    let now = &after["sections"]["cable_cores"];
    assert_eq!(now[0], json!({"core": "1", "colour": ["BK"], "csa": "1.5"}));
    assert_eq!(now[2], gap[2]);
    let (_, after) = saved(&mut s, copy, &[("cable.csa", "1.5")]);
    let now = after["sections"]["cable_cores"].as_array().expect("cores");
    assert!(now.iter().all(|c| c["csa"] == "1.5"), "{now:?}");
}

/// A terminal's levels, a PLC card's channels, a contactor's contacts and connection points, a member the editor has
/// no field for in every item of each: saved after another field changed, each part comes back as it was, so a section
/// that the save reads again and drops a member of fails here.
#[test]
fn every_section_keeps_what_the_editor_cannot_show() {
    kept("EW-GEN-TRM-1", |v| {
        unknown_in(v, &["cp_pattern"]);
        unknown_in(v, &["function_template"]);
    });
    kept("EW-GEN-DI-1", |v| {
        unknown_in(v, &["sections", "plc"]);
        unknown_in(v, &["sections", "plc", "channels"]);
        unknown_in(v, &["sections", "plc", "io"]);
        unknown_in(v, &["cp_pattern"]);
    });
    kept("EW-GEN-CON-1", |v| {
        unknown_in(v, &["function_template"]);
        unknown_in(v, &["cp_pattern"]);
        v["cp_pattern"][0]["csa_min"] = json!("0.205");
        v["cp_pattern"][0]["twin_ferrule"] = json!(true);
    });
}

#[test]
fn technical_values_keep_what_the_editor_cannot_show() {
    kept("EW-GEN-CON-1", |v| {
        let tech = v["tech_data"].as_array_mut().expect("technical data");
        tech.push(json!({"key": "walk_span", "value": {"value": "3", "unit": "furlong"}}));
        tech.push(json!({"key": "walk_newer", "value": 42}));
        tech.push(json!({"key": "walk_note", "value": "Free", "x_walk": 1}));
    });
}
