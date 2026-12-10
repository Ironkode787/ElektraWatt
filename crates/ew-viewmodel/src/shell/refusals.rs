// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window's words for what the engine refuses in a library operation: a strip gesture ([`strip_refusal`]), an
//! operation on a library item ([`api_refusal`], [`library_item_refusal`]), a parts table's error
//! ([`catalog_error_words`]). They build on the wording of a command's refusal ([`super::tools::command_failed`]), and
//! the part dialog, the clipboard's paste, the macros, the strip editor and the table files all say a refusal through
//! them. The records a refusal of the property grid, the tables or Find names are said by their words
//! ([`replace_uuids`], for `PreviewRefusal`).

use serde_json::Value;

use super::{Outcome, failed};
use crate::key;
use crate::strings::{self, Key};
use ew_api::ApiError;
use ew_api::output::StripEditError;

/// A strip gesture's refusal in the window's words, as every shell path that composes a strip edit says it
/// (`Session::strip_edit`, the part dialog's `api_refusal`): a reason by its key, a command's own refusal by its text,
/// a command error as every command error is worded, the parts that fit an accessory by their names.
pub(in crate::shell) fn strip_refusal(e: StripEditError) -> Outcome {
    match e {
        StripEditError::Refused(reason_key) => Outcome::Refused {
            reason: Key::run_time(reason_key).into(),
        },
        StripEditError::Invalid(message) => Outcome::Failed {
            message: super::tools::rejected_words(&message),
        },
        StripEditError::Command(e) => super::tools::command_failed(&e, &Value::Null),
        StripEditError::Ambiguous(choices) => failed(
            key!("error-accessory-part-ambiguous"),
            &[&choices
                .iter()
                .map(|c| c.text.as_str())
                .collect::<Vec<_>>()
                .join("; ")],
        ),
    }
}

/// [`api_refusal`] for an operation on a library item that is not a part (an update, a macro's insert, a paste's
/// update): the reasons of a library not installed and an item at another version name an item, not a part.
pub(in crate::shell) fn library_item_refusal(e: ApiError) -> Outcome {
    match e {
        ApiError::OtherVersionHeld { .. } => Outcome::refused(key!("reason-lib-other-version")),
        ApiError::Library { .. } => Outcome::refused(key!("reason-lib-not-installed")),
        other => api_refusal(other),
    }
}

/// A library operation's refusal in the window's words: a refusal of the command by the window's own function for those,
/// a reference that no library holds, an item at another version or nothing to bring in by its reason (a person can
/// act on those); a copy the project does not hold or an item of the wrong kind is a failure of the program's own
/// composing, which says so.
pub(in crate::shell) fn api_refusal(e: ApiError) -> Outcome {
    match e {
        ApiError::Cmd(command) => super::tools::command_failed(&command, &Value::Null),
        ApiError::OtherVersionHeld { .. } => Outcome::refused(key!("reason-part-other-version")),
        ApiError::Library { .. } => Outcome::refused(key!("reason-part-not-installed")),
        ApiError::NotHeld(_) => failed(key!("error-lib-not-held"), &[]),
        ApiError::NotAPart(_) => failed(key!("error-lib-not-part"), &[]),
        ApiError::NotAMacro(_) => failed(key!("error-lib-not-macro"), &[]),
        ApiError::NothingToDo => Outcome::refused(key!("reason-lib-nothing-to-do")),
        ApiError::Strip(e) => strip_refusal(e),
    }
}

/// A parts table's error in the window's language: a library error as the window words every library error
/// ([`super::symbol_document::library_error`]), any other by the error's own words.
pub(in crate::shell) fn catalog_error_words(e: &ew_api::catalog::CatalogError) -> String {
    use ew_api::import::Said;
    match e {
        ew_api::catalog::CatalogError::Library(library) => super::symbol_document::library_error(library),
        other => other.said(strings::rule_language()),
    }
}

/// `text` with every hyphenated UUID replaced by `name(uuid)` (no UUID reaches the transcript).
pub(in crate::shell) fn replace_uuids(text: &str, name: &dyn Fn(&str) -> String) -> String {
    let b = text.as_bytes();
    let is_uuid = |w: &[u8]| {
        w.len() == 36
            && w.iter().enumerate().all(|(k, c)| match k {
                8 | 13 | 18 | 23 => *c == b'-',
                _ => c.is_ascii_hexdigit(),
            })
    };
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < b.len() {
        if i + 36 <= b.len() && is_uuid(&b[i..i + 36]) && text.is_char_boundary(i + 36) {
            out.push_str(&name(&text[i..i + 36]));
            i += 36;
        } else {
            let ch = text[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}
