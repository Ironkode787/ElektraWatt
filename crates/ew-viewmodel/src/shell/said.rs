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
///
/// It holds what it says as keyed lines ([`Line`]), and words them from those: `text` is their sentences in the language
/// that is set, and is worded again when the language switches ([`Banner::reword`]), so a banner that is up changes its
/// words with the window's, as a card's refusal does ([`strings::render`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Banner {
    /// The lines in the language that is set, one sentence after the other.
    pub(crate) text: String,
    pub(crate) key: String,
    /// What it says: the first sentence, then each note after it.
    lines: Vec<Line>,
}

/// One sentence of a banner, by what words it.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Line {
    /// The text of a key with its arguments, as they were given.
    Key(String, Vec<String>),
    /// A counted text: the words for one or for any other count.
    Count(strings::CountKey, usize),
    /// A refusal's reason, a keyed text, as a sentence of its own ([`strings::sentence_of`]: a reason that opens with
    /// one of its values keeps the value's case).
    Reason(ew_api::Text),
    /// A notice of the session on a line of its own ([`super::tools::row_words`]).
    Notice(ew_api::Text),
    /// A failure's or a rule's words as they came, started as a sentence ([`strings::sentence_start`]): a command's
    /// words are lower-case to stand after a title, and the window shows a banner as it is.
    Words(String),
}

impl Line {
    /// The sentence in the language that is set.
    fn words(&self) -> String {
        match self {
            Line::Key(key, args) => {
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                strings::format(Key::run_time(key), &args)
            }
            Line::Count(key, n) => strings::format_count(*key, *n),
            Line::Reason(reason) => strings::sentence_of(reason),
            Line::Notice(text) => super::tools::row_words(text),
            Line::Words(words) => strings::sentence_start(words).into_owned(),
        }
    }
}

impl Banner {
    fn from(key: &str, line: Line) -> Banner {
        Banner {
            text: line.words(),
            key: key.to_owned(),
            lines: vec![line],
        }
    }

    /// The banner that says the text of `key` with `args`.
    pub(crate) fn of(key: Key<'_>, args: &[&str]) -> Banner {
        Banner::from(
            key.as_str(),
            Line::Key(
                key.as_str().to_owned(),
                args.iter().map(|a| (*a).to_owned()).collect(),
            ),
        )
    }

    /// The banner that says the counted text `key` of `count`.
    pub(crate) fn counted(key: strings::CountKey, count: usize) -> Banner {
        Banner::from(key.as_str(), Line::Count(key, count))
    }

    /// The banner of a notice of the session, a keyed text on a line of its own.
    pub(crate) fn notice(text: &ew_api::Text) -> Banner {
        Banner::from(text.key(), Line::Notice(text.clone()))
    }

    /// The banner of a failure's message, which keeps no key ([`Outcome::Failed`], a refusal another crate words):
    /// its kind is `failed`.
    pub(crate) fn failed(message: String) -> Banner {
        Banner::from("failed", Line::Words(message))
    }

    /// The banner with the sentence `note` after its own; its key stays.
    pub(crate) fn and(mut self, note: &Banner) -> Banner {
        self.lines.extend(note.lines.iter().cloned());
        self.reword();
        self
    }

    /// The banner of a check rule's hint, which the rules' catalogue words: its kind is `hint`.
    pub(crate) fn hint(hint: String) -> Banner {
        Banner::from("hint", Line::Words(hint))
    }

    /// The banner of a refusal's reason, the text of its key as a sentence of its own.
    pub(crate) fn refusal(reason: &ew_api::Text) -> Banner {
        Banner::from(reason.key(), Line::Reason(reason.clone()))
    }

    /// Whether every line of the banner is a keyed text, so that it can say itself in another language: a failure's words
    /// and a rule's hint came in one language and cannot.
    fn rewordable(&self) -> bool {
        !self.lines.iter().any(|line| matches!(line, Line::Words(_)))
    }

    /// Says its lines again in the language that is set now: a language switch with the banner up.
    pub(crate) fn reword(&mut self) {
        self.text = self.lines.iter().map(Line::words).collect::<Vec<_>>().join(" ");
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
    /// The newest notification once the step's action had given the held text, so that what the give said (a renamed
    /// tag's toast) does not pass for the action's own words.
    pub(super) before: Option<u64>,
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
    /// In the line of the table of a navigator in table mode, where a refused cell edit stands.
    Table,
    /// Under the field of the active tool's options card that holds the refused text (a valve terminal's Positions).
    ToolField,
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
            Some(b) => b.and(&note),
            None => note,
        });
    }

    /// A language switch: the banners that are up, the message's and the state's under it, say their lines again in the
    /// new language; one whose words cannot be said again ([`Banner::rewordable`]: a failure's, a hint's) goes, as every
    /// banner went before a banner held keyed lines, rather than stand in the language it was made in beside the
    /// window's new one.
    pub(super) fn reword_banners(&mut self) {
        let ours = self.reported.message.is_some() && self.banner() == self.reported.message.as_deref();
        for slot in [&mut self.banner, &mut self.collab.state_banner] {
            if slot.as_ref().is_some_and(|b| !b.rewordable()) {
                *slot = None;
            }
            if let Some(banner) = slot {
                banner.reword();
            }
        }
        if ours {
            self.reported.message = self.banner().map(str::to_owned);
        }
    }

    /// Shows `banner` and fails with its text: a failure that says itself in the banner.
    pub(super) fn fail_banner(&mut self, banner: Banner) -> Outcome {
        let message = banner.text.clone();
        self.banner = Some(banner);
        Outcome::Failed { message }
    }
}

impl Whole {
    /// Whether the active tool's options card shows `text` under its field (a valve terminal's Positions it refused):
    /// said there, which is recorded, so that neither the banner nor the status bar says it again (P3).
    pub(super) fn said_in_tool_field(&mut self, text: &str) -> bool {
        let shown = self
            .tools
            .tool
            .as_any()
            .and_then(|a| a.downcast_ref::<crate::tools::BlackBoxTool>())
            .and_then(crate::tools::BlackBoxTool::positions_card)
            .and_then(|c| c.refused)
            .is_some_and(|(_, why)| why == text);
        if shown {
            self.said_at(Said::ToolField);
        }
        shown
    }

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
        if self.nav_rename_error().is_some() || self.says_typed(action) {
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
        // wizard's field, at the foot of Parts' sheet or under a tool's field, is not made a banner as well (P3).
        match self.reported.placed.take() {
            Some(Said::Row(row)) if action.is_some_and(|a| a.starts_with("props.")) && drew_row(&row) => {
                return;
            }
            Some(
                Said::Form
                | Said::Station
                | Said::Editor
                | Said::Toast
                | Said::Wizard
                | Said::Sheet
                | Said::Table
                | Said::ToolField,
            ) => {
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
