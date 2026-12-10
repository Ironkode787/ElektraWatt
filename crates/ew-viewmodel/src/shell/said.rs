// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the outcome of an act of the window is said (architecture §9.1): the one function that runs a step and
//! places its failure or refusal, in the banner, the open dialog, a toast and the status line, or nowhere when the
//! screen shows it already (one fact in one place, doc 16a P3). The window calls it for every act it dispatches, and
//! the headless script runner for every step, so a script sees what a person sees.

use super::{Outcome, ShellModel};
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
    /// its kind is `failed`.
    pub(crate) fn failed(message: String) -> Banner {
        Banner::keyed("failed", message)
    }

    /// The banner with the sentence `note` after its own; its key stays.
    pub(crate) fn and(mut self, note: &str) -> Banner {
        self.text.push(' ');
        self.text.push_str(note);
        self
    }

    /// The banner of a check rule's hint, which the rules' catalogue words: its kind is `hint`.
    pub(crate) fn hint(hint: String) -> Banner {
        Banner::keyed("hint", hint)
    }
}

/// The banner [`ShellModel::run_said`] raised for a failure, while it stands: the next failure replaces it, where a
/// banner the shell raised itself keeps precedence; with the action that failed, whose next success clears it.
#[derive(Default)]
pub(super) struct Reported {
    /// The banner's text.
    message: Option<String>,
    /// The action whose failure raised it: the open palette form's when the form ran it.
    by: Option<String>,
    /// Where the step running now said its failure or refusal itself ([`Frame::said_at`]).
    placed: Option<Said>,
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
}

impl Frame {
    /// Records that the step running now said its failure or refusal at `place`.
    pub(super) fn said_at(&mut self, place: Said) {
        self.reported.placed = Some(place);
    }

    /// Shows `message` under the Properties row `row`, and records that it is said there.
    pub(super) fn error_under_row(&mut self, row: impl Into<String>, message: impl AsRef<str>) {
        let row = row.into();
        self.property_grid.set_error(row.clone(), message);
        self.said_at(Said::Row(row));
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

impl ShellModel {
    /// Runs `step` on the shell, says its outcome where the person looks and returns it. A banner that changed across
    /// the step was the shell's own (raised, replaced or cleared for its own reason): the banner this raised before is
    /// then forgotten. `drew_row` answers whether the Properties pane drew the row of a key in its last frame (a
    /// refusal it shows under that row is not said again; headless no row is drawn).
    pub fn run_said(
        &mut self,
        action: Option<&str>,
        step: impl FnOnce(&mut ShellModel) -> Outcome,
        drew_row: impl Fn(&str) -> bool,
    ) -> Outcome {
        let before = self.banner().map(str::to_owned);
        // The palette form's run is reported as its action, and the palette's run of
        // its selected action without a form as that action.
        let form = self.palette().and_then(|p| match &p.form {
            Some(f) => Some(f.action),
            None => match self.palette_entries().get(p.selected)?.run {
                crate::actions::PaletteRun::Action(id) => Some(id),
                _ => None,
            },
        });
        // What the screen shows before the step, so that a refusal the step said there itself is not said again.
        let toast = self.notifications().entries().next().map(|n| n.serial);
        let notice = self.tool_notice().map(str::to_owned);
        let dialog = self.dialog().cloned();
        let generation = self.dialog_generation();
        self.reported.placed = None;
        let outcome = step(self);
        let said_outcome = outcome.clone();
        let banner_changed = self.banner() != before.as_deref();
        if banner_changed {
            self.reported.message = None;
        }
        let said = banner_changed
            || self.notifications().entries().next().map(|n| n.serial) != toast
            || self.tool_notice().is_some_and(|n| Some(n) != notice.as_deref())
            || (dialog.is_some()
                && self.dialog().is_some()
                && (self.dialog_generation() != generation || self.dialog() != dialog.as_ref()));
        self.report(outcome, action.or(form), said, drew_row);
        said_outcome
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
    fn report(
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
                Banner::keyed(reason_key.key(), strings::render(&reason_key)),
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
        // under a station's rack, with the symbol editor's draft, in a toast that offers the way on or under the
        // wizard's field, is not made a banner as well (P3).
        match self.reported.placed.take() {
            Some(Said::Row(row)) if action.is_some_and(|a| a.starts_with("props.")) && drew_row(&row) => {
                return;
            }
            Some(Said::Form | Said::Station | Said::Editor | Said::Toast | Said::Wizard) => return,
            _ => {}
        }
        if refused {
            // The pointer's moves over a canvas (`canvas.pointer`, sent while it moves) are no act of the person.
            if !said && action != Some("canvas.pointer") && self.tool_notice() != Some(banner.text.as_str()) {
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
