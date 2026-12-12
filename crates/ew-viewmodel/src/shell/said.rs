// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the outcome of an act of the window is said (architecture §9.1): what the one function that runs a step,
//! `ShellModel::run_said` (in `shell.rs`, as it hands the step the shell), calls to place its failure or refusal, in
//! the banner, the open dialog, a toast and the status line, or nowhere when the screen shows it already (one fact in
//! one place, doc 16a P3). The window calls it for every act it dispatches, and the headless script runner for every
//! step, so a script sees what a person sees.

use super::Outcome;
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::strings::Key;
use crate::{key, strings};

/// A banner: the sentence it shows, and its key, which is no sentence in a language and by which a line of a session
/// record names it (doc 16 §3.11): the key of its text (of its first sentence, where notes follow it:
/// [`Banner::and`]), or the word of its kind where no key says its text ([`Banner::failed`], [`Banner::hint`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Banner {
    pub(crate) text: String,
    pub(crate) key: String,
}

impl Banner {
    /// The banner that says the text of `key` with `args`.
    pub(crate) fn of(key: Key<'_>, args: &[&str]) -> Banner {
        Banner::keyed(key.as_str(), strings::format(key, args))
    }

    /// The banner that says `text`, the text of `key` made another way than [`Banner::of`] makes it (a counted text,
    /// a refusal's reason).
    pub(crate) fn keyed(key: &str, text: String) -> Banner {
        Banner {
            text,
            key: key.to_owned(),
        }
    }

    /// The banner of a failure's message, which keeps no key ([`Outcome::Failed`], a refusal another crate words):
    /// its kind is `failed`. A command's words are lower-case to stand after a title, so the banner starts them as a
    /// sentence ([`strings::sentence_start`]): the window shows a banner as it is.
    pub(crate) fn failed(message: String) -> Banner {
        Banner::keyed("failed", strings::sentence_start(&message).into_owned())
    }

    /// The banner with the sentence `note` after its own; its key stays.
    pub(crate) fn and(mut self, note: &str) -> Banner {
        self.text.push(' ');
        self.text.push_str(note);
        self
    }

    /// The banner of a check rule's hint, which the rules' catalogue words: its kind is `hint`.
    pub(crate) fn hint(hint: String) -> Banner {
        Banner::keyed("hint", strings::sentence_start(&hint).into_owned())
    }

    /// The banner of a refusal's reason, the text of its key as a sentence of its own ([`strings::sentence_of`]: a
    /// reason that opens with one of its values keeps the value's case).
    pub(crate) fn refusal(reason: &ew_api::Text) -> Banner {
        Banner::keyed(reason.key(), strings::sentence_of(reason))
    }
}

/// The banner `ShellModel::run_said` raised for a failure, while it stands: the next failure replaces it, where a
/// banner the shell raised itself keeps precedence; with the action that failed, whose next success clears it.
#[derive(Default)]
pub(super) struct Reported {
    /// The banner's text.
    pub(super) message: Option<String>,
    /// The action whose failure raised it: the open palette form's when the form ran it.
    by: Option<String>,
    /// Where the step running now said its failure or refusal itself ([`Frame::said_at`]).
    pub(super) placed: Option<Said>,
}

/// A place on screen where a step says its failure or refusal itself, so that it is not said again (doc 16a P3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Said {
    /// Under the Properties row of this key.
    Row(String),
    /// Under the fields of the palette's parameter form.
    Form,
    /// Under the rack of a station's view.
    Station,
    /// With the symbol editor's draft.
    Editor,
    /// In a toast that offers the way on (a refusal for a part's missing datum: Edit part…).
    Toast,
    /// On the company-standard wizard's step, under the field it refused.
    Wizard,
    /// At the foot of the open part's sheet in Parts, where a refused Save or value stands.
    Sheet,
}

impl Frame {
    /// Records that the step running now said its failure or refusal at `place`.
    pub(super) fn said_at(&mut self, place: Said) {
        self.reported.placed = Some(place);
    }

    /// Shows `message` under the Properties row `row`, and records that it is said there.
    pub(super) fn error_under_row(&mut self, row: impl Into<String>, message: impl Into<strings::Kept>) {
        let row = row.into();
        self.property_grid.set_error(row.clone(), message);
        self.said_at(Said::Row(row));
    }

    /// Refuses an edit of the Properties row `row` with `why` under it, worded again after a switch of the language.
    pub(super) fn failed_under_row(
        &mut self,
        row: impl Into<String>,
        why: impl Into<ew_api::Text>,
    ) -> Outcome {
        let why = why.into();
        let message = crate::shell::text_words(&why);
        self.error_under_row(row, why);
        Outcome::Failed { message }
    }

    /// Adds `note` to the banner: after the message that stands, whose key stays, else as the banner itself (what a
    /// project just opened says of itself, one note after the other).
    pub(super) fn note_banner(&mut self, note: Banner) {
        self.banner = Some(match self.banner.take() {
            Some(b) => b.and(&note.text),
            None => note,
        });
    }

    /// Shows `banner` and fails with its text: a failure that says itself in the banner.
    pub(super) fn fail_banner(&mut self, banner: Banner) -> Outcome {
        let message = banner.text.clone();
        self.banner = Some(banner);
        Outcome::Failed { message }
    }
}

impl Whole {
    /// A failure or incomplete Cut refusal becomes a banner when the shell shows none of its own; a banner this raised
    /// before is replaced by the new failure (a second refusal kept the first's banner, which named the wrong
    /// point). One fact in one place (doc 16a P3): a refusal the navigator's inline field shows under itself (an F2
    /// tag's) or that the Properties pane shows under a drawn row (`action` a
    /// `props.*` one whose dispatch set the row's error) is not made a banner as well.
    ///
    /// A failure the open palette form shows under its fields is not made a banner either, and the
    /// banner this raised for an action's failure clears when that action next succeeds.
    ///
    /// Any other refusal is said where the person looks ([`Frame::say_refusal`]: beside the open dialog's buttons,
    /// else in a toast and the status line), unless the step said it on screen itself (`said`: a banner, a toast, the
    /// HUD's notice, the dialog's own line) or one of the places above shows it (a button that is not greyed
    /// and was refused stayed silent).
    pub(super) fn report(
        &mut self,
        outcome: Outcome,
        action: Option<&str>,
        said: bool,
        drew_row: impl Fn(&str) -> bool,
    ) {
        if self.nav_rename_error().is_some() {
            return;
        }
        let ours = self.reported.message.is_some() && self.banner() == self.reported.message.as_deref();
        // What a banner of the outcome is: a failure's message, or the text of a refusal's reason.
        let (banner, refused) = match outcome {
            Outcome::Failed { message } => (Banner::failed(message), false),
            Outcome::Refused { reason: reason_key } => (
                Banner::refusal(&reason_key),
                reason_key != key!("reason-cut-incomplete-items"),
            ),
            // An action that opened its parameter form has not run: its banner stays.
            Outcome::Done
                if ours
                    && action.is_some()
                    && self.reported.by.as_deref() == action
                    && !self
                        .palette()
                        .and_then(|p| p.form.as_ref())
                        .is_some_and(|f| Some(f.action) == action) =>
            {
                self.dismiss_banner();
                self.reported.message = None;
                self.reported.by = None;
                return;
            }
            _ => return,
        };
        // What the step said itself, under the palette's form, under a drawn Properties row (a `props.*` action's),
        // under a station's rack, with the symbol editor's draft, in a toast that offers the way on, under the
        // wizard's field or at the foot of Parts' sheet, is not made a banner as well (P3).
        match self.reported.placed.take() {
            Some(Said::Row(row)) if action.is_some_and(|a| a.starts_with("props.")) && drew_row(&row) => {
                return;
            }
            Some(Said::Form | Said::Station | Said::Editor | Said::Toast | Said::Wizard | Said::Sheet) => {
                return;
            }
            _ => {}
        }
        if refused {
            // The pointer's moves over a canvas (`canvas.pointer`, sent while it moves) are no act of the person.
            if !said
                && action != Some("canvas.pointer")
                && self.tool_notice().as_deref() != Some(banner.text.as_str())
            {
                self.say_refusal(banner.text);
            }
            return;
        }
        // A state banner lies under a message: the message shows over it.
        if self.message_banner().is_none() || ours {
            self.reported.message = Some(banner.text.clone());
            self.banner = Some(banner);
            self.reported.by = action.map(str::to_owned);
        }
    }
}
