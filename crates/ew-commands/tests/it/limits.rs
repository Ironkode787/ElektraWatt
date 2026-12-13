// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The size limits of command parameters (finding F6): a document exactly at a bound is accepted,
//! one over is rejected with the JSON Pointer of the offending value, an oversize document is rejected
//! fast, and messages never quote more than a short excerpt of the instance. A typed command passes the same
//! limits as an untyped one.

use crate::common::{engine, mini_model, set_fields};
use ew_commands::commands::KindName;
use ew_commands::{
    AnyCommand, CmdError, CommandRegistry, LimitViolation, MAX_PARAM_BYTES, MAX_PARAM_DEPTH, MAX_PARAM_ITEMS,
    MAX_PARAM_STRING, check_limits,
};
use ew_model::fixture::DEV_102F2;
use serde_json::{Value, json};

fn rejected(doc: &Value) -> LimitViolation {
    check_limits(doc).expect_err("must be rejected")
}

/// `depth` arrays nested in each other around `0`: `[[0]]` is depth 2.
fn nested(depth: usize) -> Value {
    let mut v = json!(0);
    for _ in 0..depth {
        v = Value::Array(vec![v]);
    }
    v
}

/// Four strings whose compact JSON length is `MAX_PARAM_BYTES` plus `extra` bytes.
fn document_of_length(extra: usize) -> Value {
    // `["…","…","…","…"]`: two brackets, three commas, four times two quotes.
    let overhead = 2 + 3 + 4 * 2;
    let payload = MAX_PARAM_BYTES + extra - overhead;
    let each = MAX_PARAM_STRING.min(payload / 4);
    let mut lengths = [each; 4];
    let mut rest = payload - 4 * each;
    for len in &mut lengths {
        let add = rest.min(MAX_PARAM_STRING - *len);
        *len += add;
        rest -= add;
    }
    assert_eq!(rest, 0, "the document must fit four strings");
    Value::Array(lengths.iter().map(|n| Value::String("x".repeat(*n))).collect())
}

#[test]
fn byte_length_bound() {
    let at = document_of_length(0);
    assert_eq!(
        serde_json::to_string(&at).expect("serialises").len(),
        MAX_PARAM_BYTES
    );
    assert_eq!(check_limits(&at), Ok(()));

    let over = document_of_length(1);
    assert_eq!(
        serde_json::to_string(&over).expect("serialises").len(),
        MAX_PARAM_BYTES + 1
    );
    let v = rejected(&over);
    assert_eq!(v.path, "");
    assert!(
        v.text
            .english()
            .contains(&ew_l10n::render::size_words("en-GB", MAX_PARAM_BYTES as u64)),
        "{}",
        v.text.english()
    );
}

#[test]
fn nesting_bound() {
    assert_eq!(check_limits(&json!(0)), Ok(()));
    assert_eq!(check_limits(&nested(MAX_PARAM_DEPTH)), Ok(()));
    let over = nested(MAX_PARAM_DEPTH + 1);
    let v = rejected(&over);
    assert_eq!(v.path, "/0".repeat(MAX_PARAM_DEPTH));
    assert!(
        v.text.english().contains(&MAX_PARAM_DEPTH.to_string()),
        "{}",
        v.text.english()
    );
    // Objects count as well.
    let mut obj = json!({});
    for _ in 1..MAX_PARAM_DEPTH {
        obj = json!({ "k": obj });
    }
    assert_eq!(check_limits(&obj), Ok(()));
    let v = rejected(&json!({ "k": obj }));
    assert_eq!(v.path, "/k".repeat(MAX_PARAM_DEPTH));
}

#[test]
fn array_item_bound() {
    let at = Value::Array(vec![json!(0); MAX_PARAM_ITEMS]);
    assert_eq!(check_limits(&json!({ "a": at })), Ok(()));
    let over = Value::Array(vec![json!(0); MAX_PARAM_ITEMS + 1]);
    let v = rejected(&json!({ "a": over }));
    assert_eq!(v.path, "/a");
    assert!(
        v.text
            .english()
            .contains(&ew_l10n::render::count_words(MAX_PARAM_ITEMS as u64)),
        "{}",
        v.text.english()
    );
}

#[test]
fn string_bound() {
    let at = "x".repeat(MAX_PARAM_STRING);
    assert_eq!(check_limits(&json!({ "s": at })), Ok(()));
    let v = rejected(&json!({ "s": "x".repeat(MAX_PARAM_STRING + 1) }));
    assert_eq!(v.path, "/s");
    assert!(
        v.text
            .english()
            .contains(&ew_l10n::render::size_words("en-GB", MAX_PARAM_STRING as u64)),
        "{}",
        v.text.english()
    );
    // The bound counts UTF-8 bytes, not characters.
    let wide = "é".repeat(MAX_PARAM_STRING / 2 + 1);
    assert_eq!(rejected(&json!([[wide]])).path, "/0/0");
}

#[test]
fn object_keys_count_as_strings() {
    let mut at = serde_json::Map::new();
    at.insert("k".repeat(MAX_PARAM_STRING), json!(1));
    assert_eq!(check_limits(&Value::Object(at)), Ok(()));
    let mut over = serde_json::Map::new();
    over.insert("k".repeat(MAX_PARAM_STRING + 1), json!(1));
    let v = rejected(&Value::Object(over));
    assert!(
        v.text
            .english()
            .contains(&ew_l10n::render::size_words("en-GB", MAX_PARAM_STRING as u64)),
        "{}",
        v.text.english()
    );
}

#[test]
fn a_ten_megabyte_string_is_rejected_at_its_member() {
    let cmd = AnyCommand {
        name: "fields.set".into(),
        params: json!({"kind": "device", "targets": [], "path": "function_text",
            "value": "x".repeat(10 * 1024 * 1024)}),
    };
    let result = CommandRegistry::builtin().resolve(&cmd);
    match result {
        Err(CmdError::InvalidParams { command, path, text }) => {
            let message = text.english();
            assert_eq!(command, "fields.set");
            assert_eq!(path, "/value");
            assert!(message.contains("1\u{a0}MiB"), "{message}");
        }
        other => panic!("expected InvalidParams, got {:?}", other.map(|c| c.name())),
    }
}

/// One door: a typed command whose parameters pass a limit is refused on preview and on execute as its untyped form
/// is, before it runs (the target exists, so the command would otherwise set the text).
#[test]
fn a_typed_command_over_a_limit_is_refused_as_the_untyped_one_is() {
    let typed = set_fields(
        KindName::Device,
        DEV_102F2.cast(),
        "function_text",
        json!("x".repeat(MAX_PARAM_STRING + 1)),
    );
    let untyped = AnyCommand::of(&typed).expect("a JSON form");
    let mut e = engine(mini_model());
    let refused = e
        .preview(&untyped)
        .map(|_| ())
        .expect_err("over the string limit");
    assert!(
        matches!(&refused, CmdError::InvalidParams { path, .. } if path == "/value"),
        "{refused:?}"
    );
    assert_eq!(e.preview(&typed).map(|_| ()), Err(refused.clone()));
    assert_eq!(e.execute(&untyped).map(|_| ()), Err(refused.clone()));
    assert_eq!(e.execute(&typed).map(|_| ()), Err(refused));
}

#[test]
fn messages_render_at_most_256_chars_of_the_instance() {
    let big = "z".repeat(100_000);
    // A 100 kB string where an enum is expected.
    let cmd = AnyCommand {
        name: "fields.set".into(),
        params: json!({"kind": big, "targets": [], "path": "function_text", "value": "v"}),
    };
    let Err(CmdError::InvalidParams { text, .. }) = CommandRegistry::builtin().resolve(&cmd) else {
        panic!("must be rejected");
    };
    let message = text.english();
    // The refusal names the kinds it takes and quotes at most 256 characters of the string.
    let quoted = message.chars().filter(|c| *c == 'z').count();
    assert!(
        quoted <= 256 && message.contains('…'),
        "{quoted} of {}",
        message.len()
    );
}

#[test]
fn unknown_name_wins_over_limits() {
    let cmd = AnyCommand {
        name: "no.such_command".into(),
        params: json!({ "value": "x".repeat(10 * 1024 * 1024) }),
    };
    assert!(matches!(
        CommandRegistry::builtin().resolve(&cmd),
        Err(CmdError::UnknownCommand { name }) if name == "no.such_command"
    ));
}
