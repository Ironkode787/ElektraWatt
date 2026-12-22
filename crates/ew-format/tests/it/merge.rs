// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The three-way merge core: each row of the record
//! table and each strategy, the properties, typed inputs merging typed over the sample's records, a side that does not read
//! or is newer, the manifest merge and a page's merge on a wire. The sample is only read.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ew_format::{
    FilePath, FormatStep, Limits, MANIFEST, MIGRATIONS, Manifest, MergeSide, MigrationError, Migrations,
    PathClass, classify, load, merge_file, merge_record,
};
use ew_schema::{FORMAT, Kind, KindStatus, LibDocument, Record};
use proptest::prelude::*;
use serde_json::{Map, Value, json};

const ID: &str = "5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c";

/// A record of `kind` with the ID [`ID`] and `members`.
fn rec(kind: &str, members: Value) -> Value {
    let mut out = json!({"$k": kind, "id": ID});
    let (Value::Object(out_members), Value::Object(members)) = (&mut out, members) else {
        panic!("members are an object");
    };
    out_members.extend(members);
    out
}

/// The merge as compact texts: the merged record and the conflict record.
fn merged(o: Option<&Value>, a: Option<&Value>, b: Option<&Value>) -> (Option<String>, Option<String>) {
    let m = merge_record(o, a, b);
    (m.merged.map(|v| v.to_string()), m.conflict.map(|v| v.to_string()))
}

fn text(v: &Value) -> Option<String> {
    Some(v.to_string())
}

/// `merge_file` on bytes: the merged bytes and the conflicts.
fn merge_bytes(path: &str, sides: [&[u8]; 3], limits: &Limits) -> (Vec<u8>, usize) {
    let m = merge_file(
        path,
        MergeSide::current(sides[0]),
        MergeSide::current(sides[1]),
        MergeSide::current(sides[2]),
        limits,
        &MIGRATIONS,
    );
    (m.bytes, m.conflicts)
}

/// `merge_file` on UTF-8 texts under the default limits: the merged text and the conflicts.
fn merge_text(path: &str, o: &str, a: &str, b: &str) -> (String, usize) {
    let sides = [o.as_bytes(), a.as_bytes(), b.as_bytes()];
    let (bytes, conflicts) = merge_bytes(path, sides, &Limits::default());
    (String::from_utf8(bytes).expect("UTF-8"), conflicts)
}

// ---- The record table -------------------------------------------------------------------------------------

#[test]
fn a_record_on_one_side_only_is_kept() {
    let a = rec("connection", json!({"page": "p"}));
    assert_eq!(merged(None, Some(&a), None), (text(&a), None));
    assert_eq!(merged(None, None, Some(&a)), (text(&a), None));
    assert_eq!(merged(None, Some(&a), Some(&a)), (text(&a), None));
}

#[test]
fn a_record_added_differently_on_both_sides_merges_per_member_with_an_empty_base() {
    let a = rec("connection", json!({"page": "p", "overrides": {"csa": "1.5"}}));
    let b = rec("connection", json!({"number": 7, "overrides": {"csa": "2.5"}}));
    let (merged, conflict) = merged(None, Some(&a), Some(&b));
    assert_eq!(
        merged.as_deref(),
        Some(
            r#"{"$k":"connection","id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","number":7,"overrides":{"csa":"1.5"},"page":"p"}"#
        )
    );
    assert_eq!(
        conflict.as_deref(),
        Some(
            r#"{"$k":"conflict","base":{"overrides":{}},"id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","kind":"connection","ours":{"overrides":{"csa":"1.5"}},"theirs":{"overrides":{"csa":"2.5"}}}"#
        )
    );
}

#[test]
fn a_record_deleted_on_one_side_and_unchanged_on_the_other_is_deleted() {
    let o = rec("connection", json!({"page": "p"}));
    assert_eq!(merged(Some(&o), None, None), (None, None));
    assert_eq!(merged(Some(&o), None, Some(&o)), (None, None));
    assert_eq!(merged(Some(&o), Some(&o), None), (None, None));
}

#[test]
fn delete_modify_keeps_the_modified_side_with_a_conflict_of_its_changes() {
    let o = rec("connection", json!({"page": "p", "overrides": {"csa": "1.5"}}));
    let b = rec(
        "connection",
        json!({"page": "p", "overrides": {"csa": "2.5"}, "number": 3}),
    );
    assert_eq!(
        merged(Some(&o), None, Some(&b)),
        (
            text(&b),
            Some(r#"{"$k":"conflict","base":{"overrides":{"csa":"1.5"}},"id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","kind":"connection","ours":"deleted","theirs":{"number":3,"overrides":{"csa":"2.5"}}}"#.to_owned())
        )
    );
    assert_eq!(
        merged(Some(&o), Some(&b), None),
        (
            text(&b),
            Some(r#"{"$k":"conflict","base":{"overrides":{"csa":"1.5"}},"id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","kind":"connection","ours":{"number":3,"overrides":{"csa":"2.5"}},"theirs":"deleted"}"#.to_owned())
        )
    );
}

#[test]
fn disjoint_member_edits_on_both_sides_merge_cleanly() {
    let o = rec("connection", json!({"page": "p", "number": 1}));
    let a = rec("connection", json!({"page": "q", "number": 1}));
    let b = rec("connection", json!({"page": "p"}));
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (text(&rec("connection", json!({"page": "q"}))), None)
    );
}

#[test]
fn an_atomic_member_changed_on_both_sides_conflicts_and_keeps_ours() {
    let o = rec("connection", json!({"page": "p"}));
    let a = rec("connection", json!({"page": "q"}));
    let b = rec("connection", json!({}));
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&a),
            Some(r#"{"$k":"conflict","base":{"page":"p"},"id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","kind":"connection","ours":{"page":"q"},"theirs":{}}"#.to_owned())
        )
    );
}

// ---- The strategies ---------------------------------------------------------------------------------------

#[test]
fn object_merges_the_overrides_member_by_member() {
    // The clean variant: A adds colour BU, B sets csa 2.5.
    let o = rec(
        "connection",
        json!({"overrides": {"csa": "1.5", "show_marker": true}}),
    );
    let a = rec(
        "connection",
        json!({"overrides": {"csa": "1.5", "colour": ["BU"], "show_marker": true}}),
    );
    let b = rec(
        "connection",
        json!({"overrides": {"csa": "2.5", "show_marker": true}}),
    );
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec(
                "connection",
                json!({"overrides": {"csa": "2.5", "colour": ["BU"], "show_marker": true}})
            )),
            None
        )
    );
}

#[test]
fn object_conflict_holds_only_the_conflicting_member() {
    // The conflict variant: B also adds colour WH.
    let o = rec(
        "connection",
        json!({"overrides": {"csa": "1.5", "show_marker": true}}),
    );
    let a = rec(
        "connection",
        json!({"overrides": {"csa": "1.5", "colour": ["BU"], "show_marker": true}}),
    );
    let b = rec(
        "connection",
        json!({"overrides": {"csa": "2.5", "colour": ["WH"], "show_marker": true}}),
    );
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec("connection", json!({"overrides": {"csa": "2.5", "colour": ["BU"], "show_marker": true}}))),
            Some(r#"{"$k":"conflict","base":{"overrides":{}},"id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","kind":"connection","ours":{"overrides":{"colour":["BU"]}},"theirs":{"overrides":{"colour":["WH"]}}}"#.to_owned())
        )
    );
}

#[test]
fn an_object_absent_on_one_side_counts_as_empty() {
    let o = rec("connection", json!({"overrides": {"csa": "1.5"}}));
    let a = rec("connection", json!({}));
    let b = rec(
        "connection",
        json!({"overrides": {"csa": "1.5", "colour": ["BU"]}}),
    );
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec("connection", json!({"overrides": {"colour": ["BU"]}}))),
            None
        )
    );
}

/// A wire whose record held no overrides takes the cross-section on one side and the colour on the other;
/// the overrides absent at the base count as the empty object, so the two members merge (doc 05 §11.2).
#[test]
fn an_object_absent_at_the_base_counts_as_empty() {
    let o = rec("connection", json!({}));
    let a = rec("connection", json!({"overrides": {"csa": "1.5"}}));
    let b = rec("connection", json!({"overrides": {"colour": ["BU"]}}));
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec(
                "connection",
                json!({"overrides": {"csa": "1.5", "colour": ["BU"]}})
            )),
            None
        )
    );
}

#[test]
fn below_an_object_members_are_atomic() {
    let o = rec("connection", json!({"overrides": {"flags": {"shielded": true}}}));
    let a = rec(
        "connection",
        json!({"overrides": {"flags": {"shielded": true, "twisted": true}}}),
    );
    let b = rec("connection", json!({"overrides": {"flags": {}}}));
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&a),
            Some(r#"{"$k":"conflict","base":{"overrides":{"flags":{"shielded":true}}},"id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","kind":"connection","ours":{"overrides":{"flags":{"shielded":true,"twisted":true}}},"theirs":{"overrides":{"flags":{}}}}"#.to_owned())
        )
    );
}

#[test]
fn an_enum_changed_to_different_variants_is_one_conflict_without_a_union() {
    let o = rec("connection", json!({"kind": {"bridge": {"group": 1}}}));
    let a = rec(
        "connection",
        json!({"kind": {"core": "0192f3a4-5b6c-7d8e-9f01-23456789abcd"}}),
    );
    let b = rec("connection", json!({"kind": {"bridge": {"group": 2}}}));
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&a),
            Some(r#"{"$k":"conflict","base":{"kind":{"bridge":{"group":1}}},"id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","kind":"connection","ours":{"kind":{"core":"0192f3a4-5b6c-7d8e-9f01-23456789abcd"}},"theirs":{"kind":{"bridge":{"group":2}}}}"#.to_owned())
        )
    );
}

#[test]
fn keyed_cp_overrides_merge_by_idx_in_numeric_order() {
    let o = rec(
        "function",
        json!({"cp_overrides": [{"idx": 1, "alias": "A"}, {"idx": 9, "alias": "B"}]}),
    );
    let a = rec(
        "function",
        json!({"cp_overrides": [{"idx": 1, "alias": "A2"}, {"idx": 9, "alias": "B"}]}),
    );
    let b = rec(
        "function",
        json!({"cp_overrides": [{"idx": 1, "alias": "A"}, {"idx": 10, "alias": "C"}]}),
    );
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec(
                "function",
                json!({"cp_overrides": [{"idx": 1, "alias": "A2"}, {"idx": 10, "alias": "C"}]})
            )),
            None
        )
    );
}

#[test]
fn a_keyed_conflict_holds_ours_and_theirs_lists_as_merged() {
    let o = rec(
        "function",
        json!({"cp_overrides": [{"idx": 1, "alias": "A"}, {"idx": 9, "alias": "B"}]}),
    );
    let a = rec(
        "function",
        json!({"cp_overrides": [{"idx": 1, "alias": "A2"}, {"idx": 9, "alias": "B"}]}),
    );
    let b = rec(
        "function",
        json!({"cp_overrides": [{"idx": 1, "alias": "A3"}, {"idx": 9, "alias": "B"}, {"idx": 10, "alias": "C"}]}),
    );
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec(
                "function",
                json!({"cp_overrides": [{"idx": 1, "alias": "A2"}, {"idx": 9, "alias": "B"}, {"idx": 10, "alias": "C"}]})
            )),
            Some(r#"{"$k":"conflict","base":{"cp_overrides":[{"alias":"A","idx":1},{"alias":"B","idx":9}]},"id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","kind":"function","ours":{"cp_overrides":[{"alias":"A2","idx":1},{"alias":"B","idx":9},{"alias":"C","idx":10}]},"theirs":{"cp_overrides":[{"alias":"A3","idx":1},{"alias":"B","idx":9},{"alias":"C","idx":10}]}}"#.to_owned())
        )
    );
}

#[test]
fn a_keyed_list_whose_keys_mix_integers_and_other_numbers_merges_atomically() {
    // 40 elements, more than a sort orders by insertion alone: `idx` 1 to 20 and 1.5 to 20.5, which no order sorts both
    // as numbers and as text (10 < 2.5 by text, 2.5 < 3 by number). The keys are neither all unsigned integers nor
    // all strings, so the list merges as one value.
    let list = |changed: (usize, &str)| {
        let mut items = Vec::new();
        for i in 1..=20u32 {
            items.push(json!({"idx": i, "alias": "A"}));
            items.push(json!({"idx": f64::from(i) + 0.5, "alias": "B"}));
        }
        items[changed.0]["alias"] = json!(changed.1);
        Value::Array(items)
    };
    let (lo, la, lb) = (list((0, "A")), list((0, "A2")), list((2, "A3")));
    let o = rec("function", json!({"cp_overrides": lo}));
    let a = rec("function", json!({"cp_overrides": la}));
    let b = rec("function", json!({"cp_overrides": lb}));
    let m = std::panic::catch_unwind(|| merge_record(Some(&o), Some(&a), Some(&b))).expect("no panic");
    assert_eq!(m.merged, Some(a));
    assert_eq!(
        m.conflict,
        Some(json!({
            "$k": "conflict", "id": ID, "kind": "function",
            "base": {"cp_overrides": lo}, "ours": {"cp_overrides": la}, "theirs": {"cp_overrides": lb}
        }))
    );
}

#[test]
fn keyed_tech_data_merges_by_key_in_byte_order() {
    let o = rec(
        "device",
        json!({"tech_data": [{"key": "curve", "value": "B"}, {"key": "i_out", "value": "6 A"}]}),
    );
    let a = rec(
        "device",
        json!({"tech_data": [{"key": "curve", "value": "B"}, {"key": "i_out", "value": "6 A"}, {"key": "u_n", "value": "230 V"}]}),
    );
    let b = rec(
        "device",
        json!({"tech_data": [{"key": "Z", "value": "1"}, {"key": "curve", "value": "C"}, {"key": "i_out", "value": "6 A"}]}),
    );
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec(
                "device",
                json!({"tech_data": [{"key": "Z", "value": "1"}, {"key": "curve", "value": "C"}, {"key": "i_out", "value": "6 A"}, {"key": "u_n", "value": "230 V"}]})
            )),
            None
        )
    );
}

#[test]
fn a_part_s_keyed_tech_data_merges_by_key() {
    // The `keyed(key)` names `tech_data` without a kind: a part's list merges as a device's does.
    let o = rec("part", json!({"tech_data": [{"key": "curve", "value": "B"}]}));
    let a = rec(
        "part",
        json!({"tech_data": [{"key": "curve", "value": "B"}, {"key": "u_n", "value": "230 V"}]}),
    );
    let b = rec("part", json!({"tech_data": [{"key": "curve", "value": "C"}]}));
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec(
                "part",
                json!({"tech_data": [{"key": "curve", "value": "C"}, {"key": "u_n", "value": "230 V"}]})
            )),
            None
        )
    );
}

#[test]
fn a_device_s_tag_and_the_project_s_settings_merge_member_by_member() {
    // The "each row": without its row, either member would merge atomically and conflict here.
    for (kind, member) in [("device", "tag"), ("project", "settings")] {
        let side = |x: u8, y: u8| rec(kind, json!({member: {"x": x, "y": y}}));
        assert_eq!(
            merged(Some(&side(1, 1)), Some(&side(2, 1)), Some(&side(1, 3))),
            (text(&side(2, 3)), None),
            "{kind}.{member}"
        );
    }
}

#[test]
fn keyed_parties_merge_by_role_in_ours_order_then_theirs_additions() {
    let o = rec("project", json!({"parties": [{"role": "customer", "name": "c"}]}));
    let a = rec(
        "project",
        json!({"parties": [{"role": "engineer", "name": "e"}, {"role": "customer", "name": "c2"}]}),
    );
    let b = rec(
        "project",
        json!({"parties": [{"role": "customer", "name": "c"}, {"role": "author", "name": "w"}]}),
    );
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec(
                "project",
                json!({"parties": [{"role": "engineer", "name": "e"}, {"role": "customer", "name": "c2"}, {"role": "author", "name": "w"}]})
            )),
            None
        )
    );
}

#[test]
fn two_parties_of_one_role_merge_the_member_atomically() {
    let o = rec("project", json!({"parties": [{"role": "customer", "name": "c"}]}));
    let a = rec(
        "project",
        json!({"parties": [{"role": "customer", "name": "c"}, {"role": "customer", "name": "d"}]}),
    );
    let b = rec(
        "project",
        json!({"parties": [{"role": "customer", "name": "c"}, {"role": "author", "name": "w"}]}),
    );
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&a),
            Some(r#"{"$k":"conflict","base":{"parties":[{"name":"c","role":"customer"}]},"id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","kind":"project","ours":{"parties":[{"name":"c","role":"customer"},{"name":"d","role":"customer"}]},"theirs":{"parties":[{"name":"c","role":"customer"},{"name":"w","role":"author"}]}}"#.to_owned())
        )
    );
}

#[test]
fn a_set_keeps_both_sides_additions_less_either_sides_removals_sorted() {
    let o = rec("structure_node", json!({"aliases": ["JE2416", "M"]}));
    let a = rec("structure_node", json!({"aliases": ["JE2416", "M", "ZZ"]}));
    let b = rec("structure_node", json!({"aliases": ["AA", "M"]}));
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec("structure_node", json!({"aliases": ["AA", "M", "ZZ"]}))),
            None
        )
    );
}

#[test]
fn a_set_of_a_plain_list_keeps_ours_order_then_theirs_additions() {
    let o = rec("manufacturer", json!({"aliases": ["Schneider", "Merlin"]}));
    let a = rec("manufacturer", json!({"aliases": ["Schneider", "Merlin", "SE"]}));
    let b = rec("manufacturer", json!({"aliases": ["Telemecanique", "Schneider"]}));
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec(
                "manufacturer",
                json!({"aliases": ["Schneider", "SE", "Telemecanique"]})
            )),
            None
        )
    );
}

#[test]
fn max_takes_the_later_edited_date_and_its_object_merges_beside_it() {
    let o = rec(
        "project",
        json!({"master": {"description": "x", "edited": "2025-04-14"}}),
    );
    let a = rec(
        "project",
        json!({"master": {"description": "x", "edited": "2025-06-01"}}),
    );
    let b = rec(
        "project",
        json!({"master": {"description": "y", "edited": "2025-05-02"}}),
    );
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&b)),
        (
            text(&rec(
                "project",
                json!({"master": {"description": "y", "edited": "2025-06-01"}})
            )),
            None
        )
    );
    assert_eq!(
        merged(Some(&o), Some(&b), Some(&a)),
        (
            text(&rec(
                "project",
                json!({"master": {"description": "y", "edited": "2025-06-01"}})
            )),
            None
        )
    );
    // A value that is not a date merges atomically.
    let c = rec(
        "project",
        json!({"master": {"description": "x", "edited": "soon"}}),
    );
    assert_eq!(
        merged(Some(&o), Some(&a), Some(&c)),
        (
            text(&a),
            Some(r#"{"$k":"conflict","base":{"master":{"edited":"2025-04-14"}},"id":"5e07c3b9-1a4d-7f82-a6c3-90d8e2b71f4c","kind":"project","ours":{"master":{"edited":"2025-06-01"}},"theirs":{"master":{"edited":"soon"}}}"#.to_owned())
        )
    );
}

#[test]
fn a_record_of_a_kind_this_reader_does_not_implement_merges_as_a_whole() {
    for kind in ["frobnicator", "comment"] {
        let o = rec(kind, json!({"x": 1, "y": 1}));
        let a = rec(kind, json!({"x": 2, "y": 1}));
        let b = rec(kind, json!({"x": 1, "y": 2}));
        let (merged_text, conflict) = merged(Some(&o), Some(&a), Some(&b));
        assert_eq!(merged_text, text(&a));
        assert_eq!(
            conflict,
            Some(format!(
                r#"{{"$k":"conflict","base":{o},"id":"{ID}","kind":"{kind}","ours":{a},"theirs":{b}}}"#
            ))
        );
        // One side's change alone is taken whole.
        assert_eq!(merged(Some(&o), Some(&o), Some(&b)), (text(&b), None));
    }
}

// ---- Properties ------------------------------------------------------------------------------------------

fn member(values: &[Value]) -> BoxedStrategy<Option<Value>> {
    prop::option::of(prop::sample::select(values.to_vec())).boxed()
}

fn put(record: &mut Value, name: &str, value: Option<Value>) {
    if let (Some(value), Value::Object(members)) = (value, record) {
        members.insert(name.to_owned(), value);
    }
}

fn connection() -> BoxedStrategy<Value> {
    let overrides = prop::option::of((
        member(&[json!("1.5"), json!("2.5")]),
        member(&[json!(["BU"]), json!(["WH"])]),
        member(&[json!(true)]),
        member(&[
            json!({"shielded": true}),
            json!({"shielded": true, "twisted": true}),
        ]),
    ));
    (member(&[json!(1), json!(2)]), overrides)
        .prop_map(|(number, overrides)| {
            let mut r = rec("connection", json!({}));
            put(&mut r, "number", number);
            if let Some((csa, colour, show, flags)) = overrides {
                let mut o = json!({});
                put(&mut o, "csa", csa);
                put(&mut o, "colour", colour);
                put(&mut o, "show_marker", show);
                put(&mut o, "flags", flags);
                put(&mut r, "overrides", Some(o));
            }
            r
        })
        .boxed()
}

fn function() -> BoxedStrategy<Value> {
    let cps = prop::collection::btree_map(0u16..3, prop::sample::select(vec!["A", "B"]), 0..3);
    (member(&[json!("t1"), json!("t2")]), prop::option::of(cps))
        .prop_map(|(text, cps)| {
            let mut r = rec("function", json!({}));
            put(&mut r, "function_text", text);
            let cps = cps.map(|cps| {
                Value::Array(
                    cps.into_iter()
                        .map(|(idx, alias)| json!({"idx": idx, "alias": alias}))
                        .collect(),
                )
            });
            put(&mut r, "cp_overrides", cps);
            r
        })
        .boxed()
}

fn project() -> BoxedStrategy<Value> {
    let master = prop::option::of((
        member(&[json!("2025-04-14"), json!("2025-05-02"), json!("2025-06-01")]),
        member(&[json!("p"), json!("q")]),
    ));
    let party = (
        prop::sample::select(vec!["customer", "author"]),
        prop::sample::select(vec!["n1", "n2"]),
    )
        .prop_map(|(role, name)| json!({"role": role, "name": name}));
    let parties = prop::option::of(prop::collection::vec(party, 0..3));
    (master, parties)
        .prop_map(|(master, parties)| {
            let mut r = rec("project", json!({}));
            if let Some((edited, description)) = master {
                let mut m = json!({});
                put(&mut m, "edited", edited);
                put(&mut m, "description", description);
                put(&mut r, "master", Some(m));
            }
            put(&mut r, "parties", parties.map(Value::Array));
            r
        })
        .boxed()
}

fn structure_node() -> BoxedStrategy<Value> {
    let aliases = prop::collection::btree_set(prop::sample::select(vec!["X", "Y", "Z"]), 0..3);
    (member(&[json!("c1"), json!("c2")]), prop::option::of(aliases))
        .prop_map(|(code, aliases)| {
            let mut r = rec("structure_node", json!({}));
            put(&mut r, "code", code);
            put(&mut r, "aliases", aliases.map(|a| json!(a)));
            r
        })
        .boxed()
}

/// Three records of one kind (or a side without it), from small domains so that sides often agree.
fn sides() -> impl Strategy<Value = (Option<Value>, Option<Value>, Option<Value>)> {
    (0..4usize).prop_flat_map(|k| {
        let one = move || match k {
            0 => connection(),
            1 => function(),
            2 => project(),
            _ => structure_node(),
        };
        let side = move || prop::option::weighted(0.9, one());
        (side(), side(), side())
    })
}

/// The value at `path` (`None` when absent on the way).
fn at<'v>(v: Option<&'v Value>, path: &[&str]) -> Option<&'v Value> {
    path.iter().try_fold(v?, |v, name| v.get(*name))
}

fn kept(slot: u16, x: i64) -> Value {
    json!({"slot": slot, "rect": [[x, 0], [x + 100, 50]]})
}

/// The places the program keeps for a symbol's texts merge text by text and never ask (doc 05 §11.2, doc 06a §5.5
/// rule 11), also where the base has no list: each side's own come together, and a text both sides keep at two places
/// is left out.
#[test]
fn kept_text_places_merge_text_by_text_and_never_ask() {
    let sides = |o: Value, a: Value, b: Value| {
        let r = |v: Value| match v {
            Value::Null => rec("representation", json!({})),
            v => rec("representation", json!({"kept_texts": v})),
        };
        merge_record(Some(&r(o)), Some(&r(a)), Some(&r(b)))
    };
    // Two neighbours' tags pushed by two people's wires, the base without a list.
    let m = sides(Value::Null, json!([kept(3, 10)]), json!([kept(1, 20)]));
    assert_eq!(m.conflict, None);
    assert_eq!(m.merged.unwrap()["kept_texts"], json!([kept(1, 20), kept(3, 10)]));
    // One text at two places: neither, and no question; the other texts stay.
    let m = sides(
        json!([kept(1, 0), kept(2, 0)]),
        json!([kept(1, 10), kept(2, 0)]),
        json!([kept(1, 20), kept(2, 0)]),
    );
    assert_eq!(m.conflict, None);
    assert_eq!(m.merged.unwrap()["kept_texts"], json!([kept(2, 0)]));
    // Nothing left: the member goes.
    let m = sides(Value::Null, json!([kept(1, 10)]), json!([kept(1, 20)]));
    assert_eq!(
        (m.conflict, m.merged),
        (None, Some(rec("representation", json!({}))))
    );
}

/// One side drags a text, the other keeps its place: the drag stands, and nobody is asked. A symbol one side deletes
/// and the other only kept texts of is deleted.
#[test]
fn a_kept_place_never_stands_against_a_person_s_edit() {
    let o = rec("representation", json!({"pos": [0, 0]}));
    let drag = json!([{"slot": 1, "pos": [5, 5]}]);
    let a = rec("representation", json!({"pos": [0, 0], "text_slots": drag}));
    let b = rec(
        "representation",
        json!({"pos": [0, 0], "kept_texts": [kept(1, 20)]}),
    );
    let m = merge_record(Some(&o), Some(&a), Some(&b));
    assert_eq!(m.conflict, None);
    assert_eq!(m.merged.unwrap()["text_slots"], drag);
    assert_eq!(merged(Some(&o), None, Some(&b)), (None, None));
    assert_eq!(merged(Some(&o), Some(&b), None), (None, None));
    // Moved as well: that is asked, and the question names the move alone.
    let moved = rec(
        "representation",
        json!({"pos": [9, 0], "kept_texts": [kept(1, 20)]}),
    );
    let m = merge_record(Some(&o), Some(&moved), None);
    assert_eq!(m.conflict.unwrap()["ours"], json!({"pos": [9, 0]}));
}

/// What a leaf of the generated kinds is merged as.
enum Leaf {
    Atomic(&'static [&'static str]),
    Keyed(&'static [&'static str], &'static str),
    Set(&'static [&'static str]),
    Max(&'static [&'static str]),
}

fn leaves(kind: &str) -> &'static [Leaf] {
    match kind {
        "connection" => &[
            Leaf::Atomic(&["number"]),
            Leaf::Atomic(&["overrides", "csa"]),
            Leaf::Atomic(&["overrides", "colour"]),
            Leaf::Atomic(&["overrides", "show_marker"]),
            Leaf::Atomic(&["overrides", "flags"]),
        ],
        "function" => &[
            Leaf::Atomic(&["function_text"]),
            Leaf::Keyed(&["cp_overrides"], "idx"),
        ],
        "project" => &[
            Leaf::Atomic(&["master", "description"]),
            Leaf::Max(&["master", "edited"]),
            Leaf::Keyed(&["parties"], "role"),
        ],
        _ => &[Leaf::Atomic(&["code"]), Leaf::Set(&["aliases"])],
    }
}

/// Whether the conflict record covers `path` with ours' value `a` and theirs' value `b`.
fn covers(conflict: Option<&Value>, path: &[&str], a: Option<&Value>, b: Option<&Value>) -> bool {
    conflict.is_some_and(|c| {
        (a.is_some() || b.is_some()) && at(Some(&c["ours"]), path) == a && at(Some(&c["theirs"]), path) == b
    })
}

/// The elements of a keyed list by key text, `None` when two share a key.
fn by_key(list: Option<&Value>, key: &str) -> Option<BTreeMap<String, Value>> {
    let mut out = BTreeMap::new();
    for e in list.and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
        if out.insert(e[key].to_string(), e.clone()).is_some() {
            return None;
        }
    }
    Some(out)
}

/// The texts of a list's elements.
fn elements(list: Option<&Value>) -> BTreeSet<String> {
    list.and_then(Value::as_array)
        .map(|l| l.iter().map(Value::to_string).collect())
        .unwrap_or_default()
}

/// Every value a side changed is in the result or in the conflict record, by the leaf's strategy.
fn assert_kept(o: &Value, a: &Value, b: &Value, r: &Value, c: Option<&Value>) {
    let kind = a["$k"].as_str().unwrap_or_default();
    for leaf in leaves(kind) {
        match leaf {
            Leaf::Atomic(p) => {
                let (vo, va, vb, vr) = (at(Some(o), p), at(Some(a), p), at(Some(b), p), at(Some(r), p));
                for v in [va, vb] {
                    if v != vo {
                        assert!(vr == v || covers(c, p, va, vb), "{p:?} lost {v:?}");
                    }
                }
            }
            Leaf::Max(p) => {
                let (vo, va, vb, vr) = (at(Some(o), p), at(Some(a), p), at(Some(b), p), at(Some(r), p));
                if vo.is_some() && va != vo && vb != vo {
                    let later = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_owned);
                    assert_eq!(later(vr), later(va).max(later(vb)), "{p:?}");
                } else {
                    for v in [va, vb] {
                        if v != vo {
                            assert!(vr == v || covers(c, p, va, vb), "{p:?} lost {v:?}");
                        }
                    }
                }
            }
            Leaf::Keyed(p, key) => {
                let lists = [at(Some(o), p), at(Some(a), p), at(Some(b), p), at(Some(r), p)];
                let maps: Option<Vec<_>> = lists.iter().map(|l| by_key(*l, key)).collect();
                let Some(maps) = maps else {
                    // Two elements of one key: the list is atomic.
                    let (va, vb) = (lists[1], lists[2]);
                    for v in [va, vb] {
                        if v != lists[0] {
                            assert!(lists[3] == v || covers(c, p, va, vb), "{p:?} lost {v:?}");
                        }
                    }
                    continue;
                };
                let in_conflict = |side: &str| c.and_then(|c| by_key(at(Some(&c[side]), p), key));
                let keys: BTreeSet<&String> = maps.iter().flat_map(|m| m.keys()).collect();
                for k in keys {
                    let (eo, ea, eb, er) = (maps[0].get(k), maps[1].get(k), maps[2].get(k), maps[3].get(k));
                    for e in [ea, eb] {
                        if e != eo {
                            let held = in_conflict("ours").is_some_and(|m| m.get(k) == ea)
                                && in_conflict("theirs").is_some_and(|m| m.get(k) == eb);
                            assert!(er == e || held, "{p:?}[{k}] lost {e:?}");
                        }
                    }
                }
            }
            Leaf::Set(p) => {
                let (lo, la, lb, lr) = (at(Some(o), p), at(Some(a), p), at(Some(b), p), at(Some(r), p));
                if lo.is_none() {
                    for v in [la, lb] {
                        if v != lo {
                            assert!(lr == v || covers(c, p, la, lb), "{p:?} lost {v:?}");
                        }
                    }
                    continue;
                }
                let (eo, ea, eb, er) = (elements(lo), elements(la), elements(lb), elements(lr));
                for added in ea.difference(&eo).chain(eb.difference(&eo)) {
                    assert!(er.contains(added), "{p:?} lost the addition {added}");
                }
                for removed in eo.difference(&ea).chain(eo.difference(&eb)) {
                    assert!(!er.contains(removed), "{p:?} kept the removal {removed}");
                }
            }
        }
    }
}

/// `value` with every `parties` list sorted: a plain list keeps ours' order, so the
/// two side orders compare up to it.
fn unordered(value: Option<Value>) -> Option<Value> {
    fn walk(v: &mut Value) {
        match v {
            Value::Object(members) => {
                for (name, member) in members.iter_mut() {
                    if let (true, Value::Array(items)) = (name == "parties", &mut *member) {
                        items.sort_by_key(Value::to_string);
                    }
                    walk(member);
                }
            }
            Value::Array(items) => items.iter_mut().for_each(walk),
            _ => {}
        }
    }
    value.map(|mut v| {
        walk(&mut v);
        v
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// On `merge_record`. Not on `merge_file`'s one loss, where a merged file would pass a reader limit and ours is
    /// kept as it is (`a_merge_that_would_pass_a_reader_limit_keeps_ours_as_it_is`).
    #[test]
    fn md2_merge_properties((o, a, b) in sides()) {
        let (o, a, b) = (o.as_ref(), a.as_ref(), b.as_ref());
        // merge(o,a,a) = a and merge(o,o,b) = b.
        prop_assert_eq!(merge_record(o, a, a).merged, a.cloned());
        prop_assert_eq!(merge_record(o, a, a).conflict, None);
        prop_assert_eq!(merge_record(o, o, b).merged, b.cloned());
        prop_assert_eq!(merge_record(o, o, b).conflict, None);
        // merge(o,a,b) equals merge(o,b,a) up to the side names.
        let ab = merge_record(o, a, b);
        let ba = merge_record(o, b, a);
        match (&ab.conflict, &ba.conflict) {
            (None, None) => prop_assert_eq!(unordered(ab.merged.clone()), unordered(ba.merged.clone())),
            (Some(x), Some(y)) => {
                prop_assert_eq!(&x["id"], &y["id"]);
                prop_assert_eq!(&x["kind"], &y["kind"]);
                prop_assert_eq!(unordered(Some(x["base"].clone())), unordered(Some(y["base"].clone())));
                prop_assert_eq!(unordered(Some(x["ours"].clone())), unordered(Some(y["theirs"].clone())));
                prop_assert_eq!(unordered(Some(x["theirs"].clone())), unordered(Some(y["ours"].clone())));
            }
            _ => prop_assert!(false, "a conflict one way only: {:?} / {:?}", ab.conflict, ba.conflict),
        }
        // Every value of a and b is in the result or in the conflict record.
        if let (Some(o), Some(a), Some(b), Some(r)) = (o, a, b, ab.merged.as_ref()) {
            assert_kept(o, a, b, r, ab.conflict.as_ref());
        }
        if let (Some(o), None, Some(b)) = (o, a, b) {
            if o != b {
                prop_assert_eq!(ab.merged.as_ref(), Some(b));
                prop_assert_eq!(&ab.conflict.as_ref().map(|c| c["ours"].clone()), &Some(json!("deleted")));
            }
        }
    }
}

// ---- Typed inputs merge typed, over the sample -------------------------------------------------------------

/// Every file of `fixtures/sample/sample.ew`, read only, by project-relative path.
fn sample() -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("reading {}: {e}", dir.display())) {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .expect("below the base")
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, std::fs::read(&path).expect("a readable file"));
            }
        }
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sample/sample.ew");
    let mut out = BTreeMap::new();
    walk(&dir, &dir, &mut out);
    assert!(!out.is_empty(), "the sample project {} is missing", dir.display());
    out
}

/// The sample's manufacturer copy: its path and its document.
fn manufacturer() -> (String, Value) {
    let (path, bytes) = sample()
        .into_iter()
        .find(|(path, _)| path.starts_with("lib/manufacturers/"))
        .expect("a manufacturer copy");
    (path, serde_json::from_slice(&bytes).expect("JSON"))
}

fn typed(value: &Value) -> bool {
    match value["$k"].as_str().and_then(Kind::from_name) {
        Some(kind) if kind.is_library() => LibDocument::from_value(value.clone()).is_ok(),
        _ => Record::from_value(value.clone()).is_ok(),
    }
}

/// `r` with the members of `s` chosen by `pick` (by their index among the names), recursing into objects both hold.
fn mix(r: &Value, s: &Value, pick: &dyn Fn(usize) -> bool) -> Value {
    let (Value::Object(rm), Value::Object(sm)) = (r, s) else {
        return s.clone();
    };
    let names: BTreeSet<&String> = rm.keys().chain(sm.keys()).collect();
    let mut out = Map::new();
    for (i, name) in names.into_iter().enumerate() {
        let keep = name == "$k" || name == "id" || !pick(i);
        let value = match (rm.get(name), sm.get(name)) {
            (r, _) if keep => r.cloned(),
            (Some(rv @ Value::Object(_)), Some(sv @ Value::Object(_))) => Some(mix(rv, sv, pick)),
            (_, s) => s.cloned(),
        };
        if let Some(value) = value {
            out.insert(name.clone(), value);
        }
    }
    Value::Object(out)
}

#[test]
fn typed_records_and_documents_of_the_sample_merge_typed() {
    let mut by_kind: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (path, bytes) in sample() {
        let text = String::from_utf8(bytes).expect("UTF-8");
        let values: Vec<Value> = match classify(&path) {
            PathClass::Records(_) => text
                .lines()
                .map(|l| serde_json::from_str(l).expect("JSON"))
                .collect(),
            PathClass::LibDocument { .. } => vec![serde_json::from_str(&text).expect("JSON")],
            _ => continue,
        };
        for value in values {
            let kind = value["$k"].as_str().and_then(Kind::from_name);
            if kind.is_some_and(|k| k.status() == KindStatus::Implemented) && typed(&value) {
                let name = value["$k"].as_str().unwrap_or_default().to_owned();
                by_kind.entry(name).or_default().push(value);
            }
        }
    }
    let (mut merges, mut failures) = (0, BTreeSet::new());
    for (kind, records) in &by_kind {
        let n = records.len();
        for (i, r) in records.iter().enumerate() {
            let (s, t) = (&records[(i + 1) % n], &records[(i + 2) % n]);
            let even = |i: usize| i % 2 == 0;
            let odd = |i: usize| i % 2 == 1;
            let all = |_: usize| true;
            for (a, b) in [
                (mix(r, s, &even), mix(r, t, &odd)),
                (mix(r, s, &all), mix(r, t, &all)),
                (mix(r, s, &odd), mix(r, t, &all)),
            ] {
                if !typed(&a) || !typed(&b) {
                    continue;
                }
                merges += 1;
                let m = merge_record(Some(r), Some(&a), Some(&b));
                if !m.merged.as_ref().is_some_and(typed) {
                    failures.insert(kind.clone());
                }
            }
        }
    }
    assert!(merges > 0);
    assert_eq!(
        failures,
        BTreeSet::new(),
        "kinds whose merged record does not read typed"
    );
}

#[test]
fn the_project_merges_typed_through_its_strategies() {
    let files = sample();
    let text = String::from_utf8(files["project.jsonl"].clone()).expect("UTF-8");
    let line = text.lines().next().expect("the project line");
    let mut project: Value = serde_json::from_str(line).expect("JSON");
    // The edit date a strategy merges must be in the base; the sample's script sets none.
    project["master"]["edited"] = json!("2025-04-14");
    // The base holds no checker, whichever parties the sample's script names: one side adds one.
    project["parties"]
        .as_array_mut()
        .expect("parties")
        .retain(|p| p["role"] != json!("checker"));
    let mut a = project.clone();
    a["master"]["edited"] = json!("2025-06-01");
    a["parties"]
        .as_array_mut()
        .expect("parties")
        .insert(0, json!({"role": "checker", "name": "w"}));
    let mut b = project.clone();
    b["master"]["edited"] = json!("2025-05-02");
    b["master"]["description"] = json!("Expansion");
    b["parties"][0]["name"] = json!("c2");
    let m = merge_record(Some(&project), Some(&a), Some(&b));
    assert_eq!(m.conflict, None);
    let merged = m.merged.expect("merged");
    assert!(typed(&merged));
    assert_eq!(merged["master"]["edited"], json!("2025-06-01"));
    assert_eq!(merged["master"]["description"], json!("Expansion"));
    assert_eq!(merged["parties"][0], json!({"role": "checker", "name": "w"}));
    assert_eq!(merged["parties"][1]["name"], json!("c2"));
}

// ---- files: a page ---------------------------------------------------------------------------------------

/// The wire's overrides in the base of these tests.
const WIRE_OVERRIDES: &str = r#""overrides":{"csa":"1.5","show_marker":true}"#;

/// The page file of the merges below: the sample's page 103, its shield wire given [`WIRE_OVERRIDES`].
struct WirePage {
    /// The file's path.
    path: String,
    /// The file's text.
    text: String,
    /// The shield wire's ID.
    wire: String,
}

fn wire_page() -> &'static WirePage {
    static PAGE: std::sync::OnceLock<WirePage> = std::sync::OnceLock::new();
    PAGE.get_or_init(|| {
        let files: Vec<(String, String)> = sample()
            .into_iter()
            .map(|(path, bytes)| (path, String::from_utf8(bytes).expect("UTF-8")))
            .collect();
        // The shield wire is the wire whose cable core is a shield (the sample draws one such core, -103W1's).
        let shields: Vec<String> = files
            .iter()
            .flat_map(|(_, text)| text.lines())
            .filter(|l| l.starts_with(r#"{"$k":"conductor""#) && l.contains(r#""shield":true"#))
            .map(|l| {
                serde_json::from_str::<Value>(l).expect("JSON")["id"]
                    .as_str()
                    .expect("an ID")
                    .to_owned()
            })
            .collect();
        let is_shield = |l: &str| {
            l.starts_with(r#"{"$k":"connection""#)
                && shields
                    .iter()
                    .any(|s| l.contains(&format!(r#""kind":{{"core":"{s}"}}"#)))
        };
        let (path, text) = files
            .into_iter()
            .find(|(path, text)| path.starts_with("pages/") && text.lines().any(is_shield))
            .expect("the shield wire's page");
        let line = text.lines().find(|l| is_shield(l)).expect("the wire");
        let wire = serde_json::from_str::<Value>(line).expect("JSON")["id"]
            .as_str()
            .expect("an ID")
            .to_owned();
        // The overrides are the line's last member, where the canonical writer puts them.
        let open = line.strip_suffix('}').expect("a JSON line");
        let text = text.replace(line, &format!("{open},{WIRE_OVERRIDES}}}"));
        WirePage { path, text, wire }
    })
}

/// Whether `line` is the shield wire's.
fn is_wire(line: &str) -> bool {
    line.starts_with(&format!(r#"{{"$k":"connection","id":"{}""#, wire_page().wire))
}

/// The page file and the file with the wire's overrides replaced.
fn page_with(overrides: &str) -> (String, String) {
    let base = wire_page().text.clone();
    let wire = base.lines().find(|l| is_wire(l)).expect("the wire").to_owned();
    let changed = base.replace(&wire, &wire.replace(WIRE_OVERRIDES, overrides));
    (base, changed)
}

fn merge_page(o: &str, a: &str, b: &str) -> (String, usize) {
    merge_text(&wire_page().path, o, a, b)
}

/// The page file loaded alone: its records, kept lines and findings.
fn load_page(bytes: &str) -> ew_format::Loaded {
    let files = BTreeMap::from([(
        FilePath::new(&wire_page().path).expect("a path"),
        bytes.as_bytes().to_vec(),
    )]);
    load(None, &files, &Limits::default())
}

/// The record-level conflict record on the wire, holding `members` (the order: `base`, `ours`, `theirs`).
fn wire_conflict(members: &str) -> String {
    format!(
        r#"{{"$k":"conflict","id":"{}","kind":"connection",{members}}}"#,
        wire_page().wire
    )
}

#[test]
fn one_side_s_colour_and_the_other_s_size_of_a_wire_merge_cleanly() {
    let (base, ours) = page_with(r#""overrides":{"csa":"1.5","colour":["BU"],"show_marker":true}"#);
    let (_, theirs) = page_with(r#""overrides":{"csa":"2.5","show_marker":true}"#);
    let (_, expected) = page_with(r#""overrides":{"csa":"2.5","colour":["BU"],"show_marker":true}"#);
    assert_eq!(merge_page(&base, &ours, &theirs), (expected.clone(), 0));
    assert_eq!(merge_page(&base, &theirs, &ours), (expected, 0));
}

#[test]
fn both_sides_colouring_a_wire_write_one_conflict_record_and_keep_ours() {
    let (base, ours) = page_with(r#""overrides":{"csa":"1.5","colour":["BU"],"show_marker":true}"#);
    let (_, theirs) = page_with(r#""overrides":{"csa":"2.5","colour":["WH"],"show_marker":true}"#);
    let (_, kept) = page_with(r#""overrides":{"csa":"2.5","colour":["BU"],"show_marker":true}"#);
    // The member order: `$k`, `id`, `kind`, `base`, `ours`, `theirs`.
    let conflict = wire_conflict(
        r#""base":{"overrides":{}},"ours":{"overrides":{"colour":["BU"]}},"theirs":{"overrides":{"colour":["WH"]}}"#,
    );
    let (merged, conflicts) = merge_page(&base, &ours, &theirs);
    assert_eq!(merged, format!("{kept}{conflict}\n"));
    assert_eq!(conflicts, 1);
    // The file opens editable with nothing reported: the conflict is a typed record now, written back as it was read.
    let loaded = load_page(&merged);
    assert_eq!(loaded.findings, []);
    assert!(!loaded.read_only);
    assert!(loaded.kept.is_empty());
    let conflicts: Vec<String> = loaded
        .records
        .iter()
        .filter(|r| matches!(r, Record::Conflict(_)))
        .map(|r| ew_format::record_line(r).expect("a line"))
        .collect();
    assert_eq!(conflicts, [conflict]);
    // Every merged record reads typed.
    for line in merged.lines().filter(|l| !l.starts_with(r#"{"$k":"conflict""#)) {
        assert!(typed(&serde_json::from_str(line).expect("JSON")), "{line}");
    }
}

/// The file-level conflict line of the page holding `side`'s `text`, members in the order. Its ID is
/// `v5(NS_CONFLICT, path)`, which `ew-ids` pins.
fn file_conflict(side: &str, text: &str) -> String {
    let lines: Vec<&str> = text.strip_suffix('\n').unwrap_or(text).split('\n').collect();
    let path = &wire_page().path;
    format!(
        r#"{{"$k":"conflict","id":"{}","kind":"file","path":"{path}","side":"{side}","lines":{}}}"#,
        ew_ids::v5::conflict_file_id::<()>(path),
        serde_json::to_string(&lines).expect("JSON")
    )
}

#[test]
fn a_side_that_does_not_parse_keeps_the_other_with_one_file_level_conflict() {
    let (base, ours) = page_with(r#""overrides":{"csa":"1.5","colour":["BU"],"show_marker":true}"#);
    let broken = format!("{base}{{\"$k\":\"connection\",\r\n");
    assert_eq!(
        merge_page(&base, &ours, &broken),
        (format!("{ours}{}\n", file_conflict("theirs", &broken)), 1)
    );
    assert_eq!(
        merge_page(&base, &broken, &ours),
        (format!("{ours}{}\n", file_conflict("ours", &broken)), 1)
    );
    // The result opens: the file-level record is a typed conflict record.
    let (merged, _) = merge_page(&base, &ours, &broken);
    let loaded = load_page(&merged);
    assert_eq!(loaded.findings, []);
    assert!(loaded.kept.is_empty());
    let held: Vec<String> = loaded
        .records
        .iter()
        .filter(|r| matches!(r, Record::Conflict(_)))
        .map(|r| ew_format::record_line(r).expect("a line"))
        .collect();
    assert_eq!(held, [file_conflict("theirs", &broken)]);
}

// ---- conflict markers ---------------------------------------------------

/// The page file with the wire's line replaced by a marker hunk: ours, the diff3 base when `base` is given,
/// theirs; each side `WIRE_OVERRIDES` replaced by its own.
fn page_with_hunk(ours: &str, base: Option<&str>, theirs: &str) -> String {
    let (page, _) = page_with(WIRE_OVERRIDES);
    let wire = page.lines().find(|l| is_wire(l)).expect("the wire").to_owned();
    let side = |overrides: &str| wire.replace(WIRE_OVERRIDES, overrides);
    let mut hunk = format!("<<<<<<< ours\n{}\n", side(ours));
    if let Some(b) = base {
        hunk.push_str(&format!("||||||| base\n{}\n", side(b)));
    }
    hunk.push_str(&format!("=======\n{}\n>>>>>>> theirs", side(theirs)));
    page.replace(&wire, &hunk)
}

/// The record lines of the loaded page that are conflict records, and the line of the wire.
fn conflicts_and_wire(loaded: &ew_format::Loaded) -> (Vec<String>, String) {
    let line = |r: &Record| ew_format::record_line(r).expect("a line");
    let conflicts = loaded
        .records
        .iter()
        .filter(|r| matches!(r, Record::Conflict(_)))
        .map(line)
        .collect();
    let wire = loaded
        .records
        .iter()
        .map(line)
        .find(|l| is_wire(l))
        .expect("the wire");
    (conflicts, wire)
}

/// The finding of a file the reader rewrites at the next save.
fn rewritten() -> ew_format::Finding {
    ew_format::Finding::new(
        ew_format::FindingKind::NonCanonical,
        Some(FilePath::new(&wire_page().path).expect("a path")),
        None,
        "not in canonical form; rewritten at the next save",
    )
}

/// A diff3 hunk whose sides are whole record lines merges through `merge_record`: `csa` (theirs only) merges
/// cleanly, `colour` (both) keeps ours with one conflict record, the same as the merge driver's; the file opens
/// editable and is rewritten canonically.
#[test]
fn markers_on_a_wire_merge_to_one_conflict_record_and_the_clean_parts() {
    let file = page_with_hunk(
        r#""overrides":{"csa":"1.5","colour":["BU"],"show_marker":true}"#,
        Some(WIRE_OVERRIDES),
        r#""overrides":{"csa":"2.5","colour":["WH"],"show_marker":true}"#,
    );
    let (_, kept) = page_with(r#""overrides":{"csa":"2.5","colour":["BU"],"show_marker":true}"#);
    let kept_wire = kept.lines().find(|l| is_wire(l)).expect("the wire");
    let loaded = load_page(&file);
    assert_eq!(loaded.findings, [rewritten()]);
    assert!(!loaded.read_only);
    assert!(loaded.kept.is_empty());
    assert!(
        loaded
            .rewrite
            .contains(&FilePath::new(&wire_page().path).expect("a path"))
    );
    let conflict = wire_conflict(
        r#""base":{"overrides":{}},"ours":{"overrides":{"colour":["BU"]}},"theirs":{"overrides":{"colour":["WH"]}}"#,
    );
    assert_eq!(
        conflicts_and_wire(&loaded),
        (vec![conflict], kept_wire.to_owned())
    );
}

/// A record-level conflict whose target is not in the project is kept verbatim and reported (EW-CORE-007), the file
/// editable.
#[test]
fn a_conflict_record_without_its_target_is_kept_verbatim_and_reported() {
    let (page, _) = page_with(WIRE_OVERRIDES);
    let conflict = r#"{"$k":"conflict","id":"00000000-0000-7000-8000-00000000c0f1","kind":"connection","base":{},"ours":{"overrides":{"colour":["BU"]}},"theirs":{"overrides":{"colour":["WH"]}}}"#;
    let file = format!("{page}{conflict}\n");
    let loaded = load_page(&file);
    let line = u32::try_from(file.lines().count()).expect("a line number");
    assert_eq!(
        loaded.findings,
        [ew_format::Finding::new(
            ew_format::FindingKind::SchemaViolation,
            Some(FilePath::new(&wire_page().path).expect("a path")),
            Some(line),
            "a conflict record whose target, a record of the kind \"connection\", is not in the project; kept verbatim",
        )]
    );
    assert!(!loaded.read_only);
    let kept: Vec<(u32, &[u8])> = loaded.kept.iter().map(|k| (k.line, k.text.as_slice())).collect();
    assert_eq!(kept, [(line, conflict.as_bytes())]);
    assert!(!loaded.records.iter().any(|r| matches!(r, Record::Conflict(_))));
}

/// Without a base the hunk takes the no-base rule: ours kept, one conflict holding each member that differs
/// whole, base `{}`.
#[test]
fn markers_without_a_base_keep_ours_with_a_conflict_of_every_differing_member() {
    let ours = r#""overrides":{"csa":"1.5","colour":["BU"],"show_marker":true}"#;
    let file = page_with_hunk(
        ours,
        None,
        r#""overrides":{"csa":"2.5","colour":["WH"],"show_marker":true}"#,
    );
    let (_, kept) = page_with(ours);
    let kept_wire = kept.lines().find(|l| is_wire(l)).expect("the wire");
    let loaded = load_page(&file);
    assert_eq!(loaded.findings, [rewritten()]);
    assert!(!loaded.read_only);
    let conflict = wire_conflict(
        r#""base":{},"ours":{"overrides":{"colour":["BU"],"csa":"1.5","show_marker":true}},"theirs":{"overrides":{"colour":["WH"],"csa":"2.5","show_marker":true}}"#,
    );
    assert_eq!(
        conflicts_and_wire(&loaded),
        (vec![conflict], kept_wire.to_owned())
    );
}

/// A side line that does not parse (torn) leaves the markers as they are: EW-CORE-006 on each marker line, the
/// lines read as before (the torn one EW-CORE-005, the wire of both sides EW-CORE-009), read-only.
#[test]
fn a_torn_line_in_a_hunk_keeps_the_file_ew_core_006_and_read_only() {
    let file = page_with_hunk(
        r#""overrides":{"csa":"1.5","colour":["BU"],"show_marker":true}"#,
        Some(WIRE_OVERRIDES),
        r#""overrides":{"csa":"2.5","colour":["WH"],"show_marker":true}"#,
    )
    .replace(">>>>>>> theirs", "{\"$k\":\"connection\",\n>>>>>>> theirs");
    let loaded = load_page(&file);
    assert!(loaded.read_only);
    let codes: Vec<Option<&str>> = loaded.findings.iter().map(ew_format::Finding::code).collect();
    assert_eq!(
        codes,
        [
            Some("EW-CORE-005"),
            Some("EW-CORE-006"),
            Some("EW-CORE-006"),
            Some("EW-CORE-006"),
            Some("EW-CORE-006"),
            Some("EW-CORE-009"),
            Some("EW-CORE-009"),
            None
        ]
    );
    assert!(!loaded.records.iter().any(|r| matches!(r, Record::Conflict(_))));
}

#[test]
fn a_side_with_a_newer_record_or_format_keeps_the_other_side() {
    let (base, ours) = page_with(r#""overrides":{"csa":"1.5","colour":["BU"],"show_marker":true}"#);
    let (_, newer) = page_with(r#""$v":2,"overrides":{"csa":"2.5","show_marker":true}"#);
    assert_eq!(
        merge_page(&base, &ours, &newer),
        (format!("{ours}{}\n", file_conflict("theirs", &newer)), 1)
    );
    // A side of a format above the reader's.
    let (_, theirs) = page_with(r#""overrides":{"csa":"2.5","show_marker":true}"#);
    let m = merge_file(
        &wire_page().path,
        MergeSide::current(base.as_bytes()),
        MergeSide::current(ours.as_bytes()),
        MergeSide {
            bytes: theirs.as_bytes(),
            format: "0.2",
        },
        &Limits::default(),
        &MIGRATIONS,
    );
    assert_eq!(FORMAT, "0.1", "the test's newer format is above the reader's");
    assert_eq!(
        (String::from_utf8(m.bytes).expect("UTF-8"), m.conflicts),
        (format!("{ours}{}\n", file_conflict("theirs", &theirs)), 1)
    );
}

#[test]
fn a_side_above_a_reader_limit_keeps_the_other_side() {
    let (base, ours) = page_with(r#""overrides":{"csa":"1.5","colour":["BU"],"show_marker":true}"#);
    let deep = format!("{}1{}", "[".repeat(80), "]".repeat(80));
    let (_, theirs) = page_with(&format!(
        r#""overrides":{{"csa":"2.5","show_marker":true}},"x":{deep}"#
    ));
    assert_eq!(
        merge_page(&base, &ours, &theirs),
        (format!("{ours}{}\n", file_conflict("theirs", &theirs)), 1)
    );
    let limits = Limits {
        max_line_bytes: 64,
        ..Limits::default()
    };
    // Neither side reads (ours is above the line limit, theirs has no ID): ours stays as it is, and the file-level
    // record that would hold theirs is above the line limit too, so it is not written.
    assert_eq!(
        merge_bytes(
            &wire_page().path,
            [
                base.as_bytes(),
                ours.as_bytes(),
                b"{\"$k\":\"page\"}
"
            ],
            &limits
        ),
        (ours.into_bytes(), 1)
    );
}

#[test]
fn neither_side_parsing_keeps_ours_and_holds_theirs() {
    assert_eq!(
        merge_text(
            &wire_page().path,
            "",
            "<<<<<<< ours",
            "not json
"
        ),
        (
            format!("<<<<<<< ours\n{}\n", file_conflict("theirs", "not json\n")),
            1
        )
    );
}

/// A bond record's line with the ID `0190d8a4-6d3e-7c41-8f00-00000000000<n>` and `members`, as compact JSON.
fn bond(n: u8, members: Value) -> String {
    let mut out = json!({"$k": "bond", "id": format!("0190d8a4-6d3e-7c41-8f00-00000000000{n}")});
    if let (Value::Object(out), Value::Object(members)) = (&mut out, members) {
        out.extend(members);
    }
    out.to_string()
}

#[test]
fn a_base_that_does_not_read_follows_the_no_base_rule() {
    // A committed marker line makes the base unreadable (doc 05 §11.4). the no-base rule holds, never an empty base:
    // a record equal on both sides is kept; one that differs keeps ours with a conflict of
    // every member that differs; one on one side only is kept with a conflict whose other side is deleted.
    let base = "<<<<<<< ours\n";
    let ours = [
        bond(1, json!({"number": 1})),
        bond(2, json!({"number": 1, "page": "p"})),
    ];
    let theirs = [
        bond(1, json!({"number": 1})),
        bond(2, json!({"number": 2})),
        bond(3, json!({"number": 3})),
    ];
    let m = merge_text(
        "waivers.jsonl",
        base,
        &format!(
            "{}
",
            ours.join(
                "
"
            )
        ),
        &format!(
            "{}
",
            theirs.join(
                "
"
            )
        ),
    );
    let conflict = |n: u8, ours: &str, theirs: &str| {
        format!(
            r#"{{"$k":"conflict","id":"0190d8a4-6d3e-7c41-8f00-00000000000{n}","kind":"bond","base":{{}},"ours":{ours},"theirs":{theirs}}}"#
        )
    };
    let expected = [
        bond(1, json!({"number": 1})),
        bond(2, json!({"number": 1, "page": "p"})),
        bond(3, json!({"number": 3})),
        conflict(2, r#"{"number":1,"page":"p"}"#, r#"{"number":2}"#),
        conflict(3, r#""deleted""#, r#"{"number":3}"#),
    ];
    assert_eq!(m, (format!("{}\n", expected.join("\n")), 2));

    // A library document: theirs deleted a member that ours holds; with no base to tell, ours is kept and `$conflict`
    // holds theirs' document.
    let (path, mut a) = manufacturer();
    let path = path.as_str();
    a["aliases"] = json!(["Schneider"]);
    let mut b = a.clone();
    b.as_object_mut().expect("an object").remove("aliases");
    let doc = |v: &Value| ew_format::pretty(&v.to_string());
    let m = merge_file(
        path,
        MergeSide::current(base.as_bytes()),
        MergeSide::current(doc(&a).as_bytes()),
        MergeSide::current(doc(&b).as_bytes()),
        &Limits::default(),
        &MIGRATIONS,
    );
    assert_eq!(m.conflicts, 1);
    let mut merged: Value = serde_json::from_slice(&m.bytes).expect("JSON");
    let held = merged
        .as_object_mut()
        .and_then(|m| m.remove("$conflict"))
        .expect("$conflict");
    assert_eq!((merged, held), (a, b));
}

#[test]
fn a_library_document_neither_side_reads_keeps_ours_and_holds_theirs() {
    // The `$conflict` record needs a readable ours: theirs goes in the file-level record, as for other files.
    let path = "lib/manufacturers/221fd06e-3263-5cab-bbb9-27aee71c8d79.json";
    let id = ew_ids::v5::conflict_file_id::<()>(path);
    let ours = "{\n  \"$k\": \"manufacturer\",\n<<<<<<< ours\n";
    let merge = |ours: &str| {
        merge_text(
            path,
            "{}
",
            ours,
            "not json
",
        )
    };
    assert_eq!(
        merge(ours),
        (
            format!(
                r#"{ours}{{"$k":"conflict","id":"{id}","kind":"file","path":"{path}","side":"theirs","lines":["not json"]}}
"#
            ),
            1
        )
    );
    // An ours that opens (JSON, but no document this reader merges) stays as it is: a line after it would make it a
    // syntax error.
    assert_eq!(merge("[]\n"), ("[]\n".to_owned(), 1));
}

#[test]
fn a_record_unchanged_on_its_side_is_written_as_that_side_s_own_line() {
    // FR-COL-010, doc 05 §10.3: a second wire's line with `page` before `a` (out of schema order),
    // untouched on every side, and a record of an unknown kind with its members out of byte order are written as
    // ours' lines; a third wire, changed on theirs only (a member of a newer minor, first), as theirs' line.
    let (base, ours) = page_with(r#""overrides":{"csa":"1.5","colour":["BU"],"show_marker":true}"#);
    let (_, theirs) = page_with(r#""overrides":{"csa":"2.5","show_marker":true}"#);
    let (_, expected) = page_with(r#""overrides":{"csa":"2.5","colour":["BU"],"show_marker":true}"#);
    let mut wires = base
        .lines()
        .filter(|l| l.starts_with(r#"{"$k":"connection""#) && !is_wire(l));
    let second = wires.next().expect("a second wire").to_owned();
    let third = wires.next().expect("a third wire").to_owned();
    let page_row: Value = serde_json::from_str(base.lines().next().expect("the page row")).expect("JSON");
    let page_member = format!(r#","page":"{}""#, page_row["id"].as_str().expect("the page's ID"));
    let at = second.find(r#","a":"#).expect("a");
    let second_moved = format!(
        "{}{page_member}{}",
        &second[..at],
        second[at..].replacen(&page_member, "", 1)
    );
    let third_newer = third.replacen(r#","a":"#, r#","zz_newer":1,"a":"#, 1);
    let unknown = r#"{"$k":"frobnicator","id":"0190d8a4-6d3e-7c41-8f00-000000000001","z":1,"a":2}"#;
    let side = |text: &str, third_line: &str| {
        format!(
            "{}{unknown}\n",
            text.replace(&second, &second_moved).replace(&third, third_line)
        )
    };
    let m = merge_page(
        &side(&base, &third),
        &side(&ours, &third),
        &side(&theirs, &third_newer),
    );
    assert_eq!(m, (side(&expected, &third_newer), 0));
}

#[test]
fn a_merge_that_would_pass_a_reader_limit_keeps_ours_as_it_is() {
    // The loadable file over its "nothing lost": the result is ours as it is, with 1 conflict.
    let merge = |path: &str, sides: [&str; 3], limits: &Limits| {
        let sides = sides.map(str::as_bytes);
        let (bytes, conflicts) = merge_bytes(path, sides, limits);
        (String::from_utf8(bytes).expect("UTF-8"), conflicts)
    };
    // Theirs, a 100-byte line that does not parse, under a 64-byte line limit: the file-level record holding it would
    // be one line above the limit.
    let lines = Limits {
        max_line_bytes: 64,
        ..Limits::default()
    };
    let ours = format!("{}\n", bond(1, json!({})));
    let theirs = format!("{}\n", "x".repeat(100));
    assert_eq!(
        merge("waivers.jsonl", ["", &ours, &theirs], &lines),
        (ours.clone(), 1)
    );
    // A record 4 deep under a depth limit of 4, changed at its leaf on both sides: its conflict record nests the leaf
    // one level deeper.
    let depth = Limits {
        max_depth: 4,
        ..Limits::default()
    };
    let leaf = |n: u8| bond(1, json!({"x": {"y": {"z": [n]}}}));
    let [o, a, b] = [1, 2, 3].map(|n| format!("{}\n", leaf(n)));
    assert_eq!(merge("waivers.jsonl", [&o, &a, &b], &depth), (a.clone(), 1));
    // A library document 4 deep: `$conflict` holds theirs' document one level below ours'.
    let path = "lib/manufacturers/221fd06e-3263-5cab-bbb9-27aee71c8d79.json";
    let doc = |n: u8| {
        ew_format::pretty(
            &json!({"$k": "manufacturer", "id": "221fd06e-3263-5cab-bbb9-27aee71c8d79", "x": {"y": {"z": [n]}}})
                .to_string(),
        )
    };
    let [o, a, b] = [1, 2, 3].map(doc);
    assert_eq!(merge(path, [&o, &a, &b], &depth), (a.clone(), 1));
}

fn same(value: Value) -> Result<Value, MigrationError> {
    Ok(value)
}

/// The test chain's record step from "0.0": the member `nr` became `number`.
fn rename_nr(mut value: Value) -> Result<Value, MigrationError> {
    if let Value::Object(members) = &mut value {
        if let Some(nr) = members.remove("nr") {
            members.insert("number".to_owned(), nr);
        }
    }
    Ok(value)
}

static TEST_CHAIN: Migrations = Migrations {
    kinds: &[],
    formats: &[FormatStep {
        from: "0.0",
        to: "0.1",
        manifest: same,
        record: rename_nr,
    }],
};

#[test]
fn an_older_side_is_migrated_before_the_merge() {
    let o = format!("{}\n", rec("bond", json!({"number": 1})));
    let a = format!("{}\n", rec("bond", json!({"number": 1, "page": "p"})));
    let b = format!("{}\n", rec("bond", json!({"nr": 2})));
    let older = MergeSide {
        bytes: b.as_bytes(),
        format: "0.0",
    };
    let path = "waivers.jsonl";
    let m = merge_file(
        path,
        MergeSide::current(o.as_bytes()),
        MergeSide::current(a.as_bytes()),
        older,
        &Limits::default(),
        &TEST_CHAIN,
    );
    assert_eq!(
        (String::from_utf8(m.bytes).expect("UTF-8"), m.conflicts),
        (format!("{}\n", rec("bond", json!({"number": 2, "page": "p"}))), 0)
    );
    // The shipped chain has no step from "0.0": that side keeps the other one.
    let m = merge_file(
        path,
        MergeSide::current(o.as_bytes()),
        MergeSide::current(a.as_bytes()),
        older,
        &Limits::default(),
        &MIGRATIONS,
    );
    assert_eq!(m.conflicts, 1);
}

// ---- library documents ------------------------------------------------------------------------------------------

#[test]
fn a_library_document_merges_as_one_record_and_a_conflict_holds_theirs_document() {
    let (path, base) = manufacturer();
    let path = path.as_str();
    let side = |aliases: Value, name: &str| {
        let mut v = base.clone();
        v["aliases"] = aliases;
        v["name"] = json!(name);
        v
    };
    let o = side(json!(["Schneider"]), "Siemens");
    let a = side(json!(["Schneider", "SE"]), "Siemens");
    let b = side(json!(["Telemecanique", "Schneider"]), "Siemens AG");
    let doc = |v: &Value| ew_format::pretty(&v.to_string());
    let merge = |a: &Value, b: &Value| {
        merge_file(
            path,
            MergeSide::current(doc(&o).as_bytes()),
            MergeSide::current(doc(a).as_bytes()),
            MergeSide::current(doc(b).as_bytes()),
            &Limits::default(),
            &MIGRATIONS,
        )
    };
    let m = merge(&a, &b);
    let expected = side(json!(["Schneider", "SE", "Telemecanique"]), "Siemens AG");
    let canonical = |v: &Value| {
        ew_format::lib_document_text(&LibDocument::from_value(v.clone()).expect("typed")).expect("text")
    };
    assert_eq!(
        (String::from_utf8(m.bytes).expect("UTF-8"), m.conflicts),
        (canonical(&expected), 0)
    );
    // Both change the name: ours stays, `$conflict` holds theirs' document.
    let c = side(json!(["Schneider", "SE"]), "Siemens Energy");
    let m = merge(&c, &b);
    assert_eq!(m.conflicts, 1);
    let merged: Value = serde_json::from_slice(&m.bytes).expect("JSON");
    let mut without = merged.clone();
    let held = without
        .as_object_mut()
        .and_then(|m| m.remove("$conflict"))
        .expect("$conflict");
    assert_eq!(held, b);
    assert_eq!(
        without,
        side(json!(["Schneider", "SE", "Telemecanique"]), "Siemens Energy")
    );
    assert!(LibDocument::load(merged).is_ok());
}

// ---- manifest.json -----------------------------------------------------------------------------------------

const PROJECT: &str = "d76f5765-c456-5393-935c-4cec32a87b01";

fn hash(n: u8) -> String {
    format!("sha256:{}", format!("{n:02x}").repeat(32))
}

fn manifest(generation: u64, files: &[(&str, u8)], extra: &str) -> String {
    let files: Vec<String> = files
        .iter()
        .map(|(p, h)| format!("    \"{p}\": \"{}\"", hash(*h)))
        .collect();
    format!(
        "{{\n  \"format\": \"0.1\",\n  \"min_reader\": \"0.1\",\n  \"generator\": \"ElektraWatt 0.0.{generation}\",\n  \"project\": \"{PROJECT}\",\n  \"generation\": {generation},\n  \"files\": {{\n{}\n  }}{extra}\n}}\n",
        files.join(",\n")
    )
}

fn merge_manifests(o: &str, a: &str, b: &str) -> (String, usize) {
    merge_text(MANIFEST, o, a, b)
}

#[test]
fn the_manifest_merges_by_max_plus_one_with_pending_where_both_changed() {
    let base_member = |n: u8| format!(",\n  \"base\": \"{}\"", hash(n));
    let o = manifest(
        3,
        &[("a.jsonl", 1), ("b.jsonl", 2), ("c.jsonl", 3), ("d.jsonl", 4)],
        "",
    );
    let a = manifest(
        5,
        &[
            ("a.jsonl", 11),
            ("b.jsonl", 2),
            ("c.jsonl", 3),
            ("d.jsonl", 4),
            ("e.jsonl", 5),
        ],
        &base_member(9),
    );
    let b = manifest(
        4,
        &[("a.jsonl", 12), ("b.jsonl", 22), ("c.jsonl", 3)],
        &format!("{},\n  \"newer\": 1", base_member(8)),
    );
    let expected = format!(
        "{{\n  \"format\": \"0.1\",\n  \"min_reader\": \"0.1\",\n  \"generator\": \"ElektraWatt 0.0.5\",\n  \"project\": \"{PROJECT}\",\n  \"generation\": 6,\n  \"files\": {{\n    \"a.jsonl\": \"sha256:pending\",\n    \"b.jsonl\": \"{}\",\n    \"c.jsonl\": \"{}\",\n    \"e.jsonl\": \"{}\"\n  }},\n  \"merged\": true,\n  \"newer\": 1\n}}\n",
        hash(22),
        hash(3),
        hash(5)
    );
    assert_eq!(merge_manifests(&o, &a, &b), (expected, 0));
    // The result reads as a merged manifest.
    let merged =
        Manifest::parse(merge_manifests(&o, &a, &b).0.as_bytes(), &Limits::default()).expect("readable");
    assert!(merged.merged);
    assert_eq!(merged.extra.get("base"), None);
}

/// A side that names a format newer than this reader's, theirs, ours or the ancestor, is not
/// merged: ours as it is, not clean, so the merge never takes a format this reader cannot read.
#[test]
fn a_manifest_side_of_a_newer_format_keeps_ours_as_it_is() {
    let newer = |m: String| m.replace("\"0.1\"", "\"0.2\"");
    let o = manifest(1, &[("a.jsonl", 1)], "");
    let a = manifest(2, &[("a.jsonl", 2)], "");
    let b = manifest(3, &[("a.jsonl", 1)], "");
    assert_eq!(merge_manifests(&o, &a, &newer(b.clone())), (a.clone(), 1));
    assert_eq!(merge_manifests(&newer(o.clone()), &a, &b), (a.clone(), 1));
    assert_eq!(merge_manifests(&o, &newer(a.clone()), &b), (newer(a), 1));
}

#[test]
fn a_manifest_side_that_does_not_read_keeps_the_other_and_is_not_clean() {
    let o = manifest(1, &[("a.jsonl", 1)], "");
    let a = manifest(2, &[("a.jsonl", 2)], ",\n  \"base\": \"x\"");
    let b = "{\n<<<<<<< ours\n}\n";
    let (merged, conflicts) = merge_manifests(&o, &a, b);
    assert_eq!(conflicts, 1);
    assert_eq!(
        merged,
        format!(
            "{{\n  \"format\": \"0.1\",\n  \"min_reader\": \"0.1\",\n  \"generator\": \"ElektraWatt 0.0.2\",\n  \"project\": \"{PROJECT}\",\n  \"generation\": 3,\n  \"files\": {{\n    \"a.jsonl\": \"{}\"\n  }},\n  \"merged\": true\n}}\n",
            hash(2)
        )
    );
}

#[test]
fn a_file_of_another_class_keeps_ours_when_both_sides_changed_it() {
    let path = "assets/logo.png";
    let limits = Limits::default();
    assert_eq!(merge_bytes(path, [b"o", b"a", b"b"], &limits), (b"a".to_vec(), 1));
    assert_eq!(merge_bytes(path, [b"o", b"o", b"b"], &limits), (b"b".to_vec(), 0));
}

// ---- binary and unreadable sides ------------------------------------------------------------

#[test]
fn a_side_that_is_not_utf8_is_a_binary_conflict_that_keeps_the_side_that_reads() {
    // Never held lossily; the side that reads is kept and the other in git's index, as for a binary file
    // (doc 05 §11.2: B when A is the failing side).
    let ours = format!("{}\n", bond(1, json!({"number": 1})));
    let not_utf8 = b"{\"$k\":\"bond\",\"name\":\"\xff\"}\n".as_slice();
    let base = format!("{}\n", bond(1, json!({})));
    let limits = Limits::default();
    assert_eq!(
        merge_bytes(
            "waivers.jsonl",
            [base.as_bytes(), ours.as_bytes(), not_utf8],
            &limits
        ),
        (ours.clone().into_bytes(), 1)
    );
    assert_eq!(
        merge_bytes(
            "waivers.jsonl",
            [base.as_bytes(), not_utf8, ours.as_bytes()],
            &limits
        ),
        (ours.clone().into_bytes(), 1)
    );
    // Neither reads: ours as it is.
    assert_eq!(
        merge_bytes("waivers.jsonl", [base.as_bytes(), not_utf8, b"x\n"], &limits),
        (not_utf8.to_vec(), 1)
    );
    let (path, _) = manufacturer();
    let doc = sample()[&path].clone();
    let path = path.as_str();
    assert_eq!(
        merge_bytes(path, [b"{}\n", &doc, not_utf8], &limits),
        (doc.clone(), 1)
    );
    assert_eq!(
        merge_bytes(path, [b"{}\n", not_utf8, &doc], &limits),
        (doc.clone(), 1)
    );
}

/// Ours does not read and theirs holds a `$conflict`: theirs is kept, ours' text held at the end of its
/// `$conflict`'s chain.
#[test]
fn an_unreadable_ours_is_held_below_theirs_conflict() {
    let (path, base) = manufacturer();
    let path = path.as_str();
    let mut b = base.clone();
    b["name"] = json!("Siemens AG");
    let mut earlier = base.clone();
    earlier["name"] = json!("Siemens Old");
    b["$conflict"] = earlier.clone();
    let doc = |v: &Value| ew_format::pretty(&v.to_string());
    let ours = "not json\n";
    let (bytes, conflicts) = merge_bytes(
        path,
        [doc(&base).as_bytes(), ours.as_bytes(), doc(&b).as_bytes()],
        &Limits::default(),
    );
    assert_eq!(conflicts, 1);
    let merged: Value = serde_json::from_slice(&bytes).expect("JSON");
    let mut expected = b.clone();
    earlier["$conflict"] = json!(ours);
    expected["$conflict"] = earlier;
    assert_eq!(merged, expected);
}

#[test]
fn a_second_conflict_on_a_target_joins_its_conflict_record() {
    // One conflict record per target. Ours and theirs hold the record of an earlier conflict on
    // `number`; both now change `page`: one record holds both, never a second line with the same ID.
    let earlier = r#"{"$k":"conflict","id":"0190d8a4-6d3e-7c41-8f00-000000000001","kind":"bond","base":{"number":0},"ours":{"number":1},"theirs":{"number":2}}"#;
    let side = |page: &str| format!("{}\n{earlier}\n", bond(1, json!({"number": 1, "page": page})));
    let (o, a, b) = (side("p"), side("q"), side("r"));
    let joined = r#"{"$k":"conflict","id":"0190d8a4-6d3e-7c41-8f00-000000000001","kind":"bond","base":{"number":0,"page":"p"},"ours":{"number":1,"page":"q"},"theirs":{"number":2,"page":"r"}}"#;
    let (bytes, conflicts) = merge_bytes(
        "waivers.jsonl",
        [o.as_bytes(), a.as_bytes(), b.as_bytes()],
        &Limits::default(),
    );
    assert_eq!(
        (String::from_utf8(bytes).expect("UTF-8"), conflicts),
        (
            format!("{}\n{joined}\n", bond(1, json!({"number": 1, "page": "q"}))),
            1
        )
    );
    // The sides added different conflict records of one target, on different members: one record holds both.
    let conflict = |ours: &str, theirs: &str| {
        format!(
            r#"{{"$k":"conflict","id":"0190d8a4-6d3e-7c41-8f00-000000000001","kind":"bond","base":{{}},"ours":{ours},"theirs":{theirs}}}"#
        )
    };
    let o = format!("{}\n", bond(1, json!({})));
    let a = format!("{o}{}\n", conflict(r#"{"number":1}"#, r#"{"number":2}"#));
    let b = format!("{o}{}\n", conflict(r#"{"page":"q"}"#, r#"{"page":"r"}"#));
    let (bytes, conflicts) = merge_bytes(
        "waivers.jsonl",
        [o.as_bytes(), a.as_bytes(), b.as_bytes()],
        &Limits::default(),
    );
    assert_eq!(
        (String::from_utf8(bytes).expect("UTF-8"), conflicts),
        (
            format!(
                "{o}{}\n",
                conflict(r#"{"number":1,"page":"q"}"#, r#"{"number":2,"page":"r"}"#)
            ),
            1
        )
    );
    // On one member with different values: ours' record stays as it is and the file is conflicted, so that git keeps
    // theirs in its index; nothing pending is dropped.
    let b = format!("{o}{}\n", conflict(r#"{"number":1}"#, r#"{"number":3}"#));
    let (bytes, conflicts) = merge_bytes(
        "waivers.jsonl",
        [o.as_bytes(), a.as_bytes(), b.as_bytes()],
        &Limits::default(),
    );
    assert_eq!(
        (String::from_utf8(bytes).expect("UTF-8"), conflicts),
        (a.clone(), 1)
    );
}

/// Ours holds an unresolved conflict on `number` (1 against 2); a later merge brings theirs' `number` to 3.
/// The pending 2 is not replaced: ours' record stays as it is, W's ours value with it, and the file is conflicted.
#[test]
fn a_new_conflict_on_a_member_already_in_conflict_keeps_the_pending_one() {
    let pending = r#"{"$k":"conflict","id":"0190d8a4-6d3e-7c41-8f00-000000000001","kind":"bond","base":{"number":0},"ours":{"number":1},"theirs":{"number":2}}"#;
    let o = format!("{}\n", bond(1, json!({"number": 0})));
    let a = format!("{}\n{pending}\n", bond(1, json!({"number": 1})));
    let b = format!("{}\n", bond(1, json!({"number": 3})));
    let (bytes, conflicts) = merge_bytes(
        "waivers.jsonl",
        [o.as_bytes(), a.as_bytes(), b.as_bytes()],
        &Limits::default(),
    );
    assert_eq!((String::from_utf8(bytes).expect("UTF-8"), conflicts), (a, 1));
}

/// One side resolved and deleted the conflict record C of X, the other changed C; X conflicts in the same
/// merge. C's own delete/modify keeps the changed C and raises no conflict of kind `conflict`, and X's new conflict
/// joins it: one record of kind `bond`.
#[test]
fn a_conflict_record_deleted_on_one_side_keeps_the_changed_one_and_x_s_conflict() {
    let record = |theirs: &str| {
        format!(
            r#"{{"$k":"conflict","id":"0190d8a4-6d3e-7c41-8f00-000000000001","kind":"bond","base":{{"page":"p"}},"ours":{{"page":"q"}},"theirs":{{"page":"{theirs}"}}}}"#
        )
    };
    let o = format!("{}\n{}\n", bond(1, json!({"number": 1})), record("r"));
    let a = format!("{}\n{}\n", bond(1, json!({"number": 5})), record("s"));
    let b = format!("{}\n", bond(1, json!({"number": 2})));
    let joined = r#"{"$k":"conflict","id":"0190d8a4-6d3e-7c41-8f00-000000000001","kind":"bond","base":{"number":1,"page":"p"},"ours":{"number":5,"page":"q"},"theirs":{"number":2,"page":"s"}}"#;
    let (bytes, conflicts) = merge_bytes(
        "waivers.jsonl",
        [o.as_bytes(), a.as_bytes(), b.as_bytes()],
        &Limits::default(),
    );
    assert_eq!(
        (String::from_utf8(bytes).expect("UTF-8"), conflicts),
        (format!("{}\n{joined}\n", bond(1, json!({"number": 5}))), 1)
    );
}

#[test]
fn a_library_document_conflict_keeps_the_earlier_conflict_below_theirs() {
    // Ours holds the `$conflict` of an earlier merge; both now change the name. `$conflict` holds theirs'
    // document, and the earlier conflict at the end of its chain.
    let (path, base) = manufacturer();
    let path = path.as_str();
    let named = |name: &str| {
        let mut v = base.clone();
        v["name"] = json!(name);
        v
    };
    let earlier = named("Siemens Old");
    let mut a = named("Siemens Energy");
    a["$conflict"] = earlier.clone();
    let b = named("Siemens AG");
    let doc = |v: &Value| ew_format::pretty(&v.to_string());
    let (bytes, conflicts) = merge_bytes(
        path,
        [doc(&base).as_bytes(), doc(&a).as_bytes(), doc(&b).as_bytes()],
        &Limits::default(),
    );
    assert_eq!(conflicts, 1);
    let merged: Value = serde_json::from_slice(&bytes).expect("JSON");
    let mut held = b.clone();
    held["$conflict"] = earlier;
    let mut expected = named("Siemens Energy");
    expected["$conflict"] = held;
    assert_eq!(merged, expected);
    assert!(LibDocument::load(merged).is_ok());
}

#[test]
fn a_manifest_base_that_does_not_read_makes_a_path_on_one_side_only_a_conflict() {
    // Markers a web merge committed (doc 05 §11.4) cannot tell theirs' delete from ours' add.
    let o = "{\n<<<<<<< ours\n}\n";
    let a = manifest(2, &[("a.jsonl", 1), ("b.jsonl", 2)], "");
    let b = manifest(3, &[("a.jsonl", 3)], "");
    let (merged, conflicts) = merge_manifests(o, &a, &b);
    let merged = Manifest::parse(merged.as_bytes(), &Limits::default()).expect("readable");
    let files: Vec<&str> = merged.files.keys().map(|p| p.as_str()).collect();
    assert_eq!((files, conflicts), (vec!["a.jsonl", "b.jsonl"], 1));
    // Both sides list the same paths: nothing is on one side only.
    let b = manifest(3, &[("a.jsonl", 3), ("b.jsonl", 2)], "");
    assert_eq!(merge_manifests(o, &a, &b).1, 0);
}

#[test]
fn a_merge_that_would_pass_a_file_limit_keeps_ours_as_it_is() {
    // The record file's size and line count, and the manifest's size and file count.
    let o = format!("{}\n", bond(1, json!({})));
    let a = format!("{o}{}\n", bond(2, json!({})));
    let b = format!("{o}{}\n", bond(3, json!({})));
    let sides = [o.as_bytes(), a.as_bytes(), b.as_bytes()];
    let lines = Limits {
        max_lines_per_file: 2,
        ..Limits::default()
    };
    assert_eq!(
        merge_bytes("waivers.jsonl", sides, &lines),
        (a.clone().into_bytes(), 1)
    );
    let size = Limits {
        max_file_bytes: a.len() as u64,
        ..Limits::default()
    };
    assert_eq!(
        merge_bytes("waivers.jsonl", sides, &size),
        (a.clone().into_bytes(), 1)
    );
    assert_eq!(merge_bytes("waivers.jsonl", sides, &Limits::default()).1, 0);

    let o = manifest(1, &[("a.jsonl", 1)], "");
    let a = manifest(2, &[("a.jsonl", 1), ("b.jsonl", 2)], "");
    let b = manifest(3, &[("a.jsonl", 1), ("c.jsonl", 3)], "");
    let sides = [o.as_bytes(), a.as_bytes(), b.as_bytes()];
    let files = Limits {
        max_files: 2,
        ..Limits::default()
    };
    assert_eq!(merge_bytes(MANIFEST, sides, &files), (a.clone().into_bytes(), 1));
    let size = Limits {
        max_manifest_bytes: b.len() as u64,
        ..Limits::default()
    };
    assert_eq!(merge_bytes(MANIFEST, sides, &size), (a.clone().into_bytes(), 1));
    assert_eq!(merge_bytes(MANIFEST, sides, &Limits::default()).1, 0);
}
