// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways out of a project (doc 16 §4.9.2): every path that closes or replaces the open project, or ends the program,
//! asks [`Whole::leave_project`] about everything that is not saved and goes on only with the [`Leave`] it returns. The
//! two functions that write `Frame::project`, [`Whole::put_project`] and [`Whole::take_project`], take one, and
//! `cargo xtask rules` refuses a write of it anywhere else.

use serde_json::{Map, Value};

use super::said::Said;
use super::whole::Whole;
use super::{ConfirmAnswer, Dialog, Mode, Outcome, Pending, Project, failed, flag};
use crate::key;
use crate::layout::PaneKind;
use crate::notifications::{Note, NoteTone};
use crate::strings;

/// The word that a way out may close or replace the project: made by [`Whole::leave_project`], and by
/// [`Whole::end_project`] for an end nobody can answer.
#[derive(Debug)]
pub(in crate::shell) struct Leave(());

/// What holds something not saved, in the order in which one is saved into the next: the held text, the drawing, the
/// part or parts of Parts, a preview card, the project.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Holder {
    /// A text its field refused.
    Text,
    /// The drawing in hand: a symbol, or a part's box.
    Drawing,
    /// The part, or the several parts, typed in Parts.
    Part,
    /// A preview card that waits for Apply.
    Card,
    /// The project's own changes.
    Project,
}

impl Holder {
    /// The one a way out asks about after this one.
    fn next(self) -> Option<Holder> {
        match self {
            Holder::Text => Some(Holder::Drawing),
            Holder::Drawing => Some(Holder::Part),
            Holder::Part => Some(Holder::Card),
            Holder::Card => Some(Holder::Project),
            Holder::Project => None,
        }
    }
}

impl Whole {
    /// Asks about everything that is not saved before the way out `action`, called with `p`, closes the project: one
    /// thing at a time, in [`Holder`]'s order (W2). `Err` is the way out's outcome where it does not go on now: a
    /// question is open, or it stopped once at a refused text or a waiting card (W4). `discard: true` passes all.
    pub(in crate::shell) fn leave_project(
        &mut self,
        action: &'static str,
        p: &Map<String, Value>,
    ) -> Result<Leave, Outcome> {
        debug_assert!(
            crate::actions::find(action).is_some_and(|a| a.leaves_project),
            "{action} leaves the project: its row says `leaves_project`"
        );
        // An end that no action started (a report's read) finds a text nobody gave.
        self.give_typed();
        if flag(p, "discard") {
            return Ok(Leave(()));
        }
        let passed = self.stopped_at.filter(|(by, _)| *by == action).map(|(_, h)| h);
        let mut next = Some(Holder::Text);
        while let Some(holder) = next {
            next = holder.next();
            if passed.is_none_or(|passed| holder > passed)
                && let Some(out) = self.asks_about(holder, action, p)
            {
                return Err(out);
            }
        }
        Ok(Leave(()))
    }

    /// What the way out `action` does about `holder`: `None` where it holds nothing. A script and the headless mode get
    /// a refusal, never a question (W5).
    fn asks_about(
        &mut self,
        holder: Holder,
        action: &'static str,
        p: &Map<String, Value>,
    ) -> Option<Outcome> {
        let headless = self.mode == Mode::Headless;
        let pending = || Pending {
            action,
            params: Value::Object(p.clone()),
            cancelled: None,
        };
        match holder {
            Holder::Text => {
                let [name, text, why] = self.refused_text()?;
                let words = vec![name.into(), text.into(), why.into(), way_out(action).into()];
                Some(self.stop_once(holder, action, strings::keyed(key!("leave-text-refused"), words)))
            }
            Holder::Drawing => {
                if !self.drawing_unsaved() {
                    return None;
                }
                if headless {
                    return Some(failed(key!("symbol-unsaved"), &[]));
                }
                self.show_drawing_in_hand();
                self.stash_import_card();
                Some(self.open_dialog(Dialog::ConfirmDiscard {
                    pending: pending(),
                    symbol: true,
                }))
            }
            Holder::Part => {
                let number = self.part_unsaved()?;
                if headless {
                    return Some(Outcome::refused(key!("reason-parts-unsaved")));
                }
                self.stash_import_card();
                Some(self.ask_leave_part(number, pending()))
            }
            Holder::Card => {
                self.property_grid.card()?;
                let words = if headless {
                    key!("leave-card-script").into()
                } else {
                    self.step_aside();
                    let layout = self.panes.layout.showing(PaneKind::Preview);
                    self.replace_layout(layout);
                    strings::keyed(key!("leave-card"), vec![way_out(action).into()])
                };
                Some(self.stop_once(holder, action, words))
            }
            Holder::Project => {
                if !self.is_dirty() {
                    return None;
                }
                if headless {
                    return Some(failed(key!("error-unsaved"), &[]));
                }
                self.stash_import_card();
                Some(self.open_dialog(Dialog::ConfirmDiscard {
                    pending: pending(),
                    symbol: false,
                }))
            }
        }
    }

    /// Stops the way out `action` at `holder`, which it passes when it is chosen again with nothing done between, and
    /// says `words`: in a toast, headless as its reason alone.
    fn stop_once(&mut self, holder: Holder, action: &'static str, words: ew_api::Text) -> Outcome {
        self.stopped_at = Some((action, holder));
        if self.mode == Mode::Gui {
            self.notes
                .push(Note::new("leave", strings::render(&words)).toned(NoteTone::Warning));
            self.said_at(Said::Toast);
        }
        Outcome::Refused { reason: words }
    }

    /// The answer to a way out's question about `holder` (W3): Save runs the Save that Ctrl+S runs for that thing, Discard
    /// drops that thing's changes alone, and each then runs the way out again, which finds what is next; where Save is
    /// refused or asks a question of its own, the way out ends there. Cancel does nothing more.
    pub(in crate::shell) fn answer_leave(
        &mut self,
        holder: Holder,
        answer: ConfirmAnswer,
        pending: Pending,
    ) -> Outcome {
        self.dialog = None;
        // The import card that the question replaced comes back, for Cancel and for the Apply that follows.
        let card = self.recovery_stash.take();
        // An answer is part of its way out: what it stopped at before stays passed.
        let stopped = self.stopped_at;
        let mut params = pending.params.as_object().cloned().unwrap_or_default();
        let ends = match (answer, holder) {
            (ConfirmAnswer::Cancel, _) => {
                if let Some(key) = pending.cancelled {
                    self.notify(strings::text(key).to_owned(), false);
                }
                Some(Outcome::Done)
            }
            (ConfirmAnswer::Save, Holder::Drawing) => self.save_drawing_in_hand(),
            (ConfirmAnswer::Save, Holder::Part) => self.save_part_typed(),
            (ConfirmAnswer::Save, Holder::Project) => {
                let out = self.save_project();
                // A save that asks first (an older format's upgrade) has written nothing yet.
                (out != Outcome::Done || self.is_dirty()).then_some(out)
            }
            (ConfirmAnswer::Discard, Holder::Drawing) => {
                self.drop_drawing_in_hand();
                None
            }
            (ConfirmAnswer::Discard, Holder::Part) => {
                self.drop_part_typed();
                None
            }
            // The project's changes go with it, when the way out closes it.
            (ConfirmAnswer::Discard, Holder::Project) => {
                params.insert("discard".to_owned(), Value::Bool(true));
                None
            }
            // No question is asked about these two.
            (_, Holder::Text | Holder::Card) => None,
        };
        if let Some(out) = ends {
            self.return_import_card(card);
            return out;
        }
        self.dialog = None;
        self.return_import_card(card);
        self.stopped_at = stopped;
        self.dispatch(pending.action, &Value::Object(params))
    }

    /// Makes `project` the open one.
    pub(in crate::shell) fn put_project(&mut self, _leave: &Leave, project: Project) {
        self.typed = None;
        self.stopped_at = None;
        self.project = Some(project);
    }

    /// Takes the open project out of the shell; a text or a card its way out passed goes with it.
    pub(in crate::shell) fn take_project(&mut self, _leave: &Leave) -> Option<Project> {
        self.typed = None;
        self.stopped_at = None;
        self.project.take()
    }

    /// The project at an end nobody can answer (the window destroyed, a log-off): a clean one is closed, one with changes
    /// keeps its journal, which the next start offers (W6).
    pub(in crate::shell) fn end_project(&mut self) {
        match self.take_project(&Leave(())) {
            Some(p) if p.session.is_dirty() => drop(p),
            Some(p) => p.session.close(),
            None => {}
        }
    }
}

/// The way out as the person chose it: its command's label.
fn way_out(action: &str) -> &'static str {
    crate::actions::find(action).map_or("", |a| a.label())
}
