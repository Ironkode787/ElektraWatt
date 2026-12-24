// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window's words for what the engine refuses in a library operation: a strip gesture ([`strip_refusal`]), an
//! operation on a library item ([`api_refusal`], [`library_item_refusal`]), a parts table's error
//! ([`catalog_error_words`]). They build on the wording of a command's refusal ([`super::tools::command_failed`]), and
//! the part dialog, the clipboard's paste, the macros, the strip editor and the table files all say a refusal through
//! them.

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
                .map(|c| strings::render(&c.text))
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
        ApiError::InUse(lines) => Outcome::Refused {
            reason: ew_api::Text::bare(strings::joined(lines.into_iter().map(Into::into).collect(), "; ")),
        },
        ApiError::NothingToDo => Outcome::refused(key!("reason-lib-nothing-to-do")),
        ApiError::Strip(e) => strip_refusal(e),
    }
}

/// A parts table's error as a text worded where it is shown: a library error as the window words every library error
/// ([`super::symbol_document::library_error`]), any other by the error's own words in every language
/// ([`strings::said_text`]), so a kept refusal (the mapping's) follows a language switch.
pub(in crate::shell) fn catalog_error_text(e: &ew_api::catalog::CatalogError) -> ew_api::Text {
    use ew_api::import::Said;
    match e {
        ew_api::catalog::CatalogError::Library(library) => super::symbol_document::library_error(library),
        other => strings::said_text(|lang| other.said(lang)),
    }
}

/// [`catalog_error_text`] in the window's language, for a sentence said at once.
pub(in crate::shell) fn catalog_error_words(e: &ew_api::catalog::CatalogError) -> String {
    super::tools::rejected_words(&catalog_error_text(e))
}
