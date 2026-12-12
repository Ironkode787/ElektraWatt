// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A person's text in a decomposed Unicode form is taken composed (FT-2543): an accent typed or pasted as a character of
//! its own ("Cafe" and U+0301) and a Hangul syllable given as its jamo are the same texts as the composed ones, at every
//! door a person's text comes in by. What is refused for another reason still is.

use crate::common;

use ew_api::{AnyCommand, CmdLog, Origin, Session};
use serde_json::{Value, json};

const CAFE: &str = "Cafe\u{301}";
const CAFE_NFC: &str = "Caf\u{e9}";
const HAN: &str = "\u{1112}\u{1161}\u{11ab}";
const HAN_NFC: &str = "\u{d55c}";

fn set(s: &mut Session, kind: &str, target: &str, path: &str, value: Value) {
    let target = s.resolve_reference(target).expect("the target").to_string();
    s.execute(&AnyCommand {
        name: "fields.set".into(),
        params: json!({"kind": kind, "targets": [target], "path": path, "value": value}),
    })
    .unwrap_or_else(|e| panic!("{path}: {e}"));
}

fn stored(s: &Session, kind: &str, target: &str, path: &str) -> Value {
    let id = s.resolve_reference(target).expect("the target");
    s.stored_field_json(kind, id, path).unwrap_or(Value::Null)
}

/// The door of a command's parameters (`CommandRegistry::resolve`): what Properties, a form and a table cell send. The
/// stored text, the history's command and undo and redo hold the composed text.
#[test]
fn a_decomposed_text_through_a_command_is_stored_composed() {
    let mut s = common::sample();
    // A multi-language text (Properties' Function text) and an identifier (a frozen tag).
    set(&mut s, "device", "tag:-102F1", "function_text", json!(CAFE));
    assert_eq!(
        stored(&s, "device", "tag:-102F1", "function_text"),
        json!(CAFE_NFC)
    );
    let logged = s
        .history()
        .entries()
        .last()
        .expect("a step")
        .command()
        .params
        .to_string();
    assert!(logged.contains(CAFE_NFC) && !logged.contains(CAFE), "{logged}");
    // An identifier a Properties row sets (a process tag), where a decomposed one was refused as not in NFC.
    set(&mut s, "device", "tag:-102F1", "process_tag", json!(CAFE));
    assert_eq!(
        stored(&s, "device", "tag:-102F1", "process_tag"),
        json!(CAFE_NFC)
    );
    set(
        &mut s,
        "device",
        "tag:-102F1",
        "tag.frozen",
        json!({"text": format!("K{HAN}")}),
    );
    let frozen = json!({"text": format!("K{HAN_NFC}")});
    assert_eq!(
        stored(&s, "device", &format!("tag:-K{HAN_NFC}"), "tag.frozen"),
        frozen
    );
    s.undo(&Origin::Gui).expect("undo");
    s.redo(&Origin::Gui).expect("redo");
    assert_eq!(
        stored(&s, "device", &format!("tag:-K{HAN}"), "tag.frozen"),
        frozen
    );
    // A page title.
    set(&mut s, "page", "folio:102", "title", json!(HAN));
    assert_eq!(stored(&s, "page", "folio:102", "title"), json!(HAN_NFC));
    // What is refused for another reason still is: a control character in an identifier.
    let target = s
        .resolve_reference(&format!("tag:-K{HAN_NFC}"))
        .unwrap()
        .to_string();
    let refused = s.execute(&AnyCommand {
        name: "fields.set".into(),
        params: json!({"kind": "device", "targets": [target], "path": "tag.frozen", "value": {"text": "K\u{1}"}}),
    });
    assert!(refused.is_err());
}

/// The door of a script (`ew apply`, `CmdLog::parse`): its lines are read composed, so a reference typed decomposed
/// finds the composed tag, and the text it sets is stored composed.
#[test]
fn a_script_line_in_a_decomposed_form_runs_composed() {
    let mut s = common::sample();
    set(
        &mut s,
        "device",
        "tag:-102F1",
        "tag.frozen",
        json!({"text": CAFE_NFC}),
    );
    let text = format!(
        "{{\"$schema\":\"ew.cmdlog/1\"}}\n{{\"cmd\":\"fields.set\",\"params\":{{\"kind\":\"device\",\"targets\":[{{\"ref\":\"tag:-{CAFE}\"}}],\"path\":\"function_text\",\"value\":\"{HAN}\"}}}}\n"
    );
    let log = CmdLog::parse(&text).expect("the script reads");
    s.run_script(&log, "typed.ewcmd").expect("the script runs");
    assert_eq!(
        stored(&s, "device", &format!("tag:-{CAFE}"), "function_text"),
        json!(HAN_NFC)
    );
}

/// Typed decomposed and typed composed leave the same project.
#[test]
fn typed_either_way_the_project_is_the_same() {
    let typed = |text: &str| {
        let mut s = common::sample();
        set(&mut s, "device", "tag:-102F1", "function_text", json!(text));
        stored(&s, "device", "tag:-102F1", "function_text")
    };
    assert_eq!(typed(CAFE), typed(CAFE_NFC));
}
