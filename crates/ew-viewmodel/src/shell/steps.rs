// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The step of the history that a commit of the window makes: its name, and one step of what one act of the person
//! took several commands for.

use ew_api::Session;

use crate::notifications::Validity;
use crate::shell::whole::Whole;

/// Where the history stood before a commit ([`Whole::step_mark`]).
pub(in crate::shell) struct StepMark {
    rev: Option<u64>,
    /// How many commands the record held.
    recorded: usize,
    /// What the offers on the step before it are valid by.
    undo: Option<Validity>,
}

impl Whole {
    /// The undo stack's cursor before a commit, for `name_step`.
    pub(in crate::shell) fn history_cursor(&self) -> Option<usize> {
        (self.project.as_ref()).map(|p| p.session.history().cursor())
    }

    /// Names the step a commit just made `step` (the text key of the menu entry the person used, which the history
    /// and Undo read: "Add accessory", not its command's "Set property"); nothing where the commit made no step since
    /// the cursor `before`, or `step` is `None`.
    pub(in crate::shell) fn name_step(
        &mut self,
        before: Option<usize>,
        step: Option<crate::strings::Key<'static>>,
    ) {
        if let (Some(step), Some(project)) = (step, self.project.as_mut())
            && Some(project.session.history().cursor()) > before
        {
            project.session.label_last_step(step.as_str());
        }
    }

    /// Where the history stands before a commit that [`Self::fold_since`] folds into the step before it.
    pub(in crate::shell) fn step_mark(&self) -> StepMark {
        StepMark {
            rev: self.revision(),
            recorded: self.record.steps.len(),
            undo: self.undo_validity(),
        }
    }

    /// Folds what was committed since `mark` into the step before it: what one act of the person took several commands
    /// for is one step of the history, of the record and of the toast that offers to undo it. Whether anything was
    /// committed.
    pub(in crate::shell) fn fold_since(&mut self, mark: &StepMark) -> bool {
        self.fold_with(mark, Session::fold_last_step)
    }

    /// [`Self::fold_since`], the step named as the newest one is.
    pub(in crate::shell) fn fold_named_newest(&mut self, mark: &StepMark) -> bool {
        self.fold_with(mark, Session::fold_last_step_named_newest)
    }

    fn fold_with(&mut self, mark: &StepMark, fold: fn(&mut Session) -> bool) -> bool {
        let Some(p) = self.project.as_mut() else {
            return false;
        };
        let history = p.session.history();
        let applied = history.entries().iter().take(history.cursor()).rev();
        let made = applied.take_while(|e| Some(e.rev().0) > mark.rev).count();
        if made == 0 {
            return false;
        }
        for _ in 0..made {
            if !fold(&mut p.session) {
                return true;
            }
        }
        for step in self.record.steps.iter_mut().skip(mark.recorded) {
            step.folded = true;
        }
        if let (Some(was), Some(now)) = (&mark.undo, self.undo_validity()) {
            self.notes.renew(was, &now);
        }
        true
    }
}
