// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of a kept preview's refusal ([`PreviewRefusal`]): the session's refusal of a command, the shell's own,
//! and the one the property grid, the tables and Find make on records, whose record IDs read as the words kept with
//! it. They build on the wording of a command's error in `shell/tools.rs` ([`command_error_message`]).

use ew_api::CmdError;
use serde_json::Value;

use super::tools::{command_error_message, command_error_words, rejected_words};
use crate::key;
use crate::strings;
use crate::tools::{PreviewRefusal, Refusal};

/// The words of a kept preview's refusal: the one place a [`PreviewRefusal`] is made and worded.
impl PreviewRefusal {
    /// The session's refusal of a command, worded as a command error with the preview's parameters.
    pub(crate) fn command(error: CmdError) -> PreviewRefusal {
        PreviewRefusal(Refusal::Command {
            error,
            rule_first: false,
        })
    }

    /// [`PreviewRefusal::command`] whose words a prevent rule's code leads: the macro card's, whose lead line shows the
    /// code after its sentence ([`Card::failed_lead`](crate::properties::Card::failed_lead)).
    pub(crate) fn command_rule_first(error: CmdError) -> PreviewRefusal {
        PreviewRefusal(Refusal::Command {
            error,
            rule_first: true,
        })
    }

    /// A refusal the shell made before a command ran: a keyed text with its arguments.
    pub(crate) fn shell(text: ew_api::Text) -> PreviewRefusal {
        PreviewRefusal(Refusal::Shell(text))
    }

    /// The session's refusal as the property grid, the tables and Find word it: `on` names the record an invalid
    /// parameter sits on (its own words, or a keyed text worded when shown), and `name` gives the words of each record
    /// ID the sentence holds, kept with the refusal.
    pub(super) fn on_records(
        error: CmdError,
        on: Option<ew_api::Text>,
        name: &dyn Fn(&str) -> Option<String>,
    ) -> PreviewRefusal {
        let named = std::cell::RefCell::new(Vec::new());
        replace_uuids(&on_records_sentence(&error, on.as_ref()), &|id| {
            named.borrow_mut().push((id.to_owned(), name(id)));
            String::new()
        });
        PreviewRefusal(Refusal::OnRecords {
            error,
            on,
            records: named.into_inner(),
        })
    }

    /// The refusal in the window's language with the refused command's `params` (its kept preview's `command`), as
    /// everything that shows it says it: a prevent rule's code first where it leads
    /// ([`PreviewRefusal::command_rule_first`]).
    pub(crate) fn words(&self, params: &Value) -> String {
        let sentence = self.sentence(params);
        match (&self.0, self.rule()) {
            (Refusal::Command { rule_first: true, .. }, Some(rule)) => format!("{rule}: {sentence}"),
            _ => sentence,
        }
    }

    /// [`PreviewRefusal::words`] without a prevent rule's code: the sentence a card's lead line holds. A record ID in
    /// the grid's, the tables' and Find's sentence reads as its kept words, "a record" for one without.
    pub(crate) fn sentence(&self, params: &Value) -> String {
        match &self.0 {
            Refusal::Command { error, .. } => command_error_message(error, params),
            Refusal::OnRecords { error, on, records } => {
                replace_uuids(&on_records_sentence(error, on.as_ref()), &|id| {
                    records
                        .iter()
                        .find(|(r, _)| r == id)
                        .and_then(|(_, words)| words.clone())
                        .unwrap_or_else(|| strings::text(key!("props-a-record")).to_owned())
                })
            }
            Refusal::Shell(text) => strings::render(text),
        }
    }

    /// [`PreviewRefusal::sentence`] as a text by key, which a line kept on show words again after a switch of the
    /// language; `None` where the sentence is made of more than keyed texts (a record named in it, a command error the
    /// shell words in its own terms).
    pub(crate) fn text(&self) -> Option<ew_api::Text> {
        match &self.0 {
            Refusal::OnRecords { error, on, records } if records.is_empty() => match (error, on) {
                (CmdError::InvalidParams { text, .. }, Some(record)) => Some(strings::keyed(
                    key!("props-refused-on"),
                    vec![
                        ew_api::TextArg::Text(record.clone()),
                        ew_api::TextArg::Text((**text).clone()),
                    ],
                )),
                (CmdError::InvalidParams { text, .. } | CmdError::Rejected { text, .. }, _) => {
                    Some((**text).clone())
                }
                _ => None,
            },
            Refusal::Shell(text) => Some(text.clone()),
            _ => None,
        }
    }

    /// The rule that prevented the command, where one did.
    pub(crate) fn rule(&self) -> Option<&str> {
        match &self.0 {
            Refusal::Command { error, .. } | Refusal::OnRecords { error, .. } => match error {
                CmdError::Prevented { rule, .. } => Some(rule),
                _ => None,
            },
            Refusal::Shell(_) => None,
        }
    }
}

/// The grid's, the tables' and Find's sentence of `e` before its record IDs read as words: an invalid parameter under
/// a record leads with that record's words (`on`, "on -101F1: …").
fn on_records_sentence(e: &CmdError, on: Option<&ew_api::Text>) -> String {
    match e {
        // The reason in the window's language.
        CmdError::InvalidParams { text, .. } => {
            let message = rejected_words(text);
            match on {
                Some(record) => {
                    strings::format(key!("props-refused-on"), &[&strings::render(record), &message])
                }
                None => message,
            }
        }
        CmdError::Rejected { text, .. } => rejected_words(text),
        CmdError::NotFound { .. } => strings::text(key!("props-gone")).to_owned(),
        // A prevent rule, a model or history error in the window's language.
        other => command_error_words(other),
    }
}

/// `text` with every hyphenated UUID replaced by `name(uuid)` (no UUID reaches the transcript).
fn replace_uuids(text: &str, name: &dyn Fn(&str) -> String) -> String {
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
