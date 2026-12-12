// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every refusal of a command's parameters reads in the window's words: the errors serde_json and the strict reader
//! make (a wrong type, a missing, unknown or doubled member, an unknown choice, a number with decimals or beyond the
//! format, text that is no JSON or ends early) for every built-in command, in both languages, hold none of the reader's
//! English and no name of the code outside the curly quotes that hold what was typed.

use super::*;

/// The words a refusal never holds: the readers' English.
const FOREIGN: &[&str] = &["expected", "one of", "invalid", "unknown", "at line"];

/// What in `words` a person should not read: a backtick or a straight quote (an apostrophe inside a word is one),
/// a word of the readers' English, a name of the code (`snake_case`) outside curly quotes; `None` for clean words.
fn flaw(words: &str) -> Option<String> {
    let chars: Vec<char> = words.chars().collect();
    let letter = |i: Option<usize>| i.and_then(|i| chars.get(i)).is_some_and(|c| c.is_alphabetic());
    for (i, c) in chars.iter().enumerate() {
        let quote = match c {
            '`' | '"' => true,
            '\'' => !(letter(i.checked_sub(1)) && letter(Some(i + 1))),
            _ => false,
        };
        if quote {
            return Some(format!("a straight quote: {words}"));
        }
    }
    let lower = words.to_lowercase();
    if let Some(w) = FOREIGN.iter().find(|w| lower.contains(*w)) {
        return Some(format!("“{w}”: {words}"));
    }
    // What a person typed is quoted in curly quotes; the rest is words.
    let mut outside = String::new();
    let mut inside = false;
    for c in words.chars() {
        match c {
            '“' => inside = true,
            '”' => inside = false,
            _ if !inside => outside.push(c),
            _ => {}
        }
    }
    outside
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .find(|t| t.trim_matches('_').contains('_'))
        .map(|t| format!("the name “{t}”: {words}"))
}

/// The parameter documents a person may give `schema`'s command wrongly: none, a list, a member it does not take, and
/// each member it takes with a value of every wrong kind.
fn wrong_documents(schema: &Value) -> Vec<Value> {
    let mut docs = vec![
        serde_json::json!({}),
        serde_json::json!([]),
        serde_json::json!("x"),
        serde_json::json!({"bogus_member": 1}),
        serde_json::json!({"kind": "teapot"}),
    ];
    let values = [
        serde_json::json!(1.5),
        serde_json::json!(9_007_199_254_740_993_u64),
        serde_json::json!(-1),
        serde_json::json!(70_000),
        serde_json::json!("teapot"),
        serde_json::json!(true),
        serde_json::json!(null),
        serde_json::json!([1]),
        serde_json::json!({"bogus_member": 1}),
    ];
    let members = schema
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|m| m.keys());
    for member in members {
        docs.extend(values.iter().map(|v| serde_json::json!({ member: v })));
    }
    docs
}

/// The errors of text that does not read: every one serde_json makes of a raw text (empty, a trailing character, a
/// doubled member read into a struct, a broken or unfinished text, a number beyond any float).
fn raw_text_errors() -> Vec<ew_api::Text> {
    #[derive(serde::Deserialize)]
    #[allow(dead_code)]
    struct Member {
        a: u8,
    }
    let texts = [
        "",
        "{} x",
        "{\"a\": 1, \"a\": 2}",
        "{\"a\": }",
        "[1, 2",
        "nul",
        "{\"a\": 1e400}",
    ];
    texts
        .iter()
        .flat_map(|t| {
            let value = serde_json::from_str::<Value>(t).err();
            let member = serde_json::from_str::<Member>(t).err();
            value
                .into_iter()
                .chain(member)
                .map(|e| ew_api::serde_error_text(&e))
        })
        .collect()
}

/// Every parameter refusal of every built-in command, and every refusal of text that does not read, is worded in
/// the window's words in both languages.
#[test]
fn every_parameter_refusal_reads_in_the_windows_words() {
    let registry = ew_api::CommandRegistry::builtin();
    let mut refusals: Vec<(CmdError, Value)> = Vec::new();
    for command in registry.commands() {
        let name = command.meta().name;
        for params in wrong_documents(command.schema()) {
            let any = AnyCommand {
                name: name.to_owned(),
                params: params.clone(),
            };
            if let Err(e @ CmdError::InvalidParams { .. }) = registry.resolve(&any) {
                refusals.push((e, params));
            }
        }
    }
    assert!(!refusals.is_empty());
    // Every error a JSON reader makes of a command's parameters has its words: none falls to the honest sentence.
    let unread: Vec<String> = refusals
        .iter()
        .map(|(e, _)| e.to_string())
        .filter(|e| e.contains("this value could not be read"))
        .collect();
    assert!(unread.is_empty(), "{unread:#?}");
    let raw: Vec<CmdError> = raw_text_errors()
        .into_iter()
        .map(|t| CmdError::invalid_params("fields.set", "", t))
        .collect();
    let mut flaws = std::collections::BTreeSet::new();
    for language in ["en", "nl"] {
        assert!(strings::set_locale(language));
        // The command's title is a name of the window, not the refusal's words.
        let reason = |e: &CmdError, words: String| match e {
            CmdError::InvalidParams { command, .. } => {
                let title = strings::render(&ew_api::Text::bare(strings::command_title_arg(command)));
                words
                    .strip_prefix(&format!("{title}: "))
                    .map_or(words.clone(), str::to_owned)
            }
            _ => words,
        };
        let shown = refusals
            .iter()
            .map(|(e, params)| reason(e, command_error_message(e, params)))
            .chain(
                raw.iter()
                    .map(|e| reason(e, command_error_message(e, &Value::Null))),
            );
        flaws.extend(shown.filter_map(|words| flaw(&words)));
    }
    assert!(strings::set_locale("en"));
    assert!(
        flaws.is_empty(),
        "{:#?}",
        flaws.iter().take(40).collect::<Vec<_>>()
    );
}
