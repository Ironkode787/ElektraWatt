// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways out of a project (doc 16 §4.9.2): every path that closes or replaces the open project, or ends the program,
//! asks [`Whole::leave_project`] about everything that is neither in the project nor on disk ([`Whole::held`], the one
//! question about each [`Holder`]) and goes on only with the [`Leave`] it returns. The two functions that write
//! `Frame::project`, [`Whole::put_project`] and [`Whole::take_project`], take one, and `cargo xtask rules` refuses a
//! write of it anywhere else.

use ew_api::{Text, TextArg};
use serde_json::{Map, Value};

use super::said::Said;
use super::typed::Field;
use super::whole::Whole;
use super::{ConfirmAnswer, Dialog, Mode, Outcome, PaletteState, Pending, Project, failed, flag};
use crate::dialogs::{DialogAnswer, DialogSpec, spec};
use crate::key;
use crate::layout::PaneKind;
use crate::notifications::{Note, NoteTone};
use crate::strings;

/// The word that a way out, the action it holds, may close or replace the project: made by [`Whole::leave_project`], and
/// by [`Whole::end_project`] for an end nobody can answer.
#[derive(Debug)]
pub(in crate::shell) struct Leave(&'static str);

/// [`Holder`] with its list, from one list.
macro_rules! holders {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {
        /// Where something typed or chosen waits that is neither in the project nor on disk, in the order in which a way
        /// out comes to each: one is saved into the next.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
        pub enum Holder {
            $($(#[$doc])* $name),*
        }

        impl Holder {
            /// Every holder, in that order.
            pub const ALL: &'static [Holder] = &[$(Holder::$name),*];
        }
    };
}

holders! {
    /// The texts their fields refused.
    Text,
    /// A form: the open dialog, one that waits, the command search's, a table's pattern fill.
    Form,
    /// What is typed or chosen for the tool in hand.
    Tool,
    /// The drawing in hand: a symbol, or a part's box.
    Drawing,
    /// What Parts holds: a part, several, an import's set.
    Parts,
    /// A station not made yet.
    Station,
    /// The column map of an EPLAN report.
    Map,
    /// A preview card that waits for Apply.
    Card,
    /// The project's own changes.
    Project,
}

/// What a question stands over, which is there again as it was when none is left.
#[derive(Debug)]
pub(in crate::shell) struct Under {
    dialog: Option<Dialog>,
    opened: Option<Dialog>,
    generation: u64,
    palette: Option<PaletteState>,
}

impl Under {
    /// The number of the opening of the dialog that waits.
    pub(in crate::shell) fn generation(&self) -> u64 {
        self.generation
    }
}

/// What a form that is open holds now: the dialog, the command search and a table's pattern, whichever is there.
type Forms = (Option<Dialog>, Option<PaletteState>, Option<String>);

/// A way out that stopped once (W4).
#[derive(Debug)]
pub(in crate::shell) struct Stop {
    /// The way out.
    pub(super) by: &'static str,
    /// The last thing not saved that it stopped at.
    holder: Holder,
    /// The forms as they were: what is typed or chosen in one since is done between.
    forms: Forms,
}

impl Stop {
    /// Whether `dialog` is still the one it stopped over, with nothing typed in it since.
    pub(super) fn stands_over(&self, dialog: Option<&Dialog>) -> bool {
        self.forms.0.as_ref() == dialog
    }
}

impl Whole {
    /// The one question about `holder`: the name of what it holds now, in words; `None` where it holds nothing.
    pub fn held(&self, holder: Holder) -> Option<String> {
        let words = |key| strings::text(key).to_owned();
        match holder {
            Holder::Text => self.texts_refused().next().map(|t| t.name.clone()),
            Holder::Form => self.form_held(),
            Holder::Tool => self.tool_typed_for(),
            Holder::Drawing => self.drawing_unsaved().then(|| words(key!("symbol-title"))),
            Holder::Parts => self.part_unsaved(),
            Holder::Station => (self.area.as_ref()?.unmade_station()).map(|_| words(key!("rack-new-title"))),
            Holder::Map => self.parts_map().map(|_| words(key!("parts-map-title"))),
            Holder::Card => {
                let card = self.property_grid.card()?;
                Some(strings::format(key!("preview-title"), &[&card.command()]))
            }
            Holder::Project => self
                .is_dirty()
                .then(|| self.project_name().unwrap_or_default().to_owned()),
        }
    }

    /// The title of the form that differs from how it opened, or that waits. Only a question, a dialog whose Primary is
    /// Close and one that says what to look for or to print ([`DialogSpec::view`]) hold nothing: a dialog added without
    /// a thought stops a way out once too often and loses nothing.
    fn form_held(&self) -> Option<String> {
        let title = |dialog: &Dialog, opened: Option<&Dialog>| {
            let spec = spec(dialog, self);
            (holds(&spec) && opened != Some(dialog)).then_some(spec.title)
        };
        let under = self.under.as_ref();
        let palette = self
            .palette
            .as_ref()
            .or_else(|| under.and_then(|u| u.palette.as_ref()));
        (self.dialog.as_ref())
            .and_then(|d| title(d, self.dialog_opened.as_ref()))
            .or_else(|| under.and_then(|u| title(u.dialog.as_ref()?, u.opened.as_ref())))
            .or_else(|| {
                let form = self.form_under_parts().or_else(|| self.floating_supply())?;
                Some(spec(&Dialog::Form(form), self).title)
            })
            .or_else(|| Some(way_out(palette?.form.as_ref()?.action).to_owned()))
            .or_else(|| {
                self.pattern_typed()
                    .map(|_| strings::text(key!("table-pattern-title")).to_owned())
            })
    }

    /// The pattern in the open fill of a table.
    fn pattern_typed(&self) -> Option<&str> {
        let mut tables = self.navs.values().chain(&self.pages_table);
        tables.find_map(|n| n.table_mode()?.pattern())
    }

    /// Whether `dialog` asks about something not saved.
    fn is_question(&self, dialog: &Dialog) -> bool {
        matches!(spec(dialog, self).primary.answer, DialogAnswer::Confirm(_))
    }

    /// The forms on hand now, where a question is open those under it.
    fn forms_now(&self) -> Forms {
        let (dialog, palette) = match &self.under {
            Some(under) => (under.dialog.clone(), under.palette.clone()),
            None => (
                self.dialog.clone().filter(|d| !self.is_question(d)),
                self.palette.clone(),
            ),
        };
        (dialog, palette, self.pattern_typed().map(str::to_owned))
    }

    /// Stops the way out `action` at `holder`.
    fn stop_at(&mut self, action: &'static str, holder: Holder) {
        self.stopped_at = Some(Stop {
            by: action,
            holder,
            forms: self.forms_now(),
        });
    }

    /// What the way out `action` stopped at, while nothing is done since.
    pub(super) fn stopped(&self, action: &str) -> Option<Holder> {
        let stop = self.stopped_at.as_ref().filter(|s| s.by == action)?;
        (stop.forms == self.forms_now()).then_some(stop.holder)
    }

    /// What the text or the choice typed for the tool in hand belongs to: its popup, else the tool itself.
    fn tool_typed_for(&self) -> Option<String> {
        self.tool_typed.filter(|epoch| *epoch == self.tool_epoch)?;
        let popup = (self.text_popup().map(|p| p.title_key))
            .or_else(|| self.frame_cell_editor().map(|_| key!("tool-frame")));
        match (popup, self.tools.tool.name()) {
            (Some(title), _) => Some(strings::text(title).to_owned()),
            // The popup closed: its text went into the drawing, or with it.
            (None, "text" | "text_edit" | "box_pin" | "frame" | "select") => None,
            (None, tool) => Some(crate::tools::tool_label(tool)),
        }
    }

    /// Brings `holder` on screen, behind its question or its stop.
    fn show_holder(&mut self, holder: Holder) {
        match holder {
            // A refused text's field shows it, and the toast names it; an open form, popup or map lies over the window.
            // The question about Parts brings its part to the front itself.
            Holder::Text | Holder::Form | Holder::Tool | Holder::Parts | Holder::Map | Holder::Project => {}
            Holder::Drawing => self.show_drawing_in_hand(),
            Holder::Station => {
                self.step_aside();
                if let Some(area) = &mut self.area
                    && let Some((group, tab)) = area.unmade_station()
                {
                    let _ = area.activate(group, tab);
                }
                self.sync_tool_context();
            }
            Holder::Card => {
                self.step_aside();
                let layout = self.panes.layout.showing(PaneKind::Preview);
                self.replace_layout(layout);
            }
        }
    }

    /// Asks about everything that is not saved before the way out `action`, called with `p`, closes the project: one
    /// thing at a time, in [`Holder`]'s order (W2). `Err` is the way out's outcome where it does not go on now: a
    /// question is open, or it stopped once at what has a button of its own (W4). `discard: true` passes all.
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
            return Ok(Leave(action));
        }
        let passed = self.stopped(action);
        // The way out that a dialog's or the map's own button is does not stop at that dialog.
        let own = match holder_of(action) {
            None if self.dialog_answered_by(action) => Some(Holder::Form),
            own => own,
        };
        for holder in Holder::ALL {
            if passed.is_none_or(|passed| *holder > passed)
                && own != Some(*holder)
                && let Some(name) = self.held(*holder)
            {
                return Err(self.stop_or_ask(*holder, name, action, p));
            }
        }
        Ok(Leave(action))
    }

    /// Asks about the texts Parts' fields refused before `action` leaves those fields, as a way out asks about a
    /// refused text (W4): it stops once at them, and chosen again it goes on without them. `None` where it goes on.
    pub(in crate::shell) fn leave_parts_typed(&mut self, action: &'static str) -> Option<Outcome> {
        if self.stopped(action) != Some(Holder::Text) && self.texts_refused().any(|t| t.field.in_parts()) {
            return Some(self.stop_or_ask(Holder::Text, String::new(), action, &Map::new()));
        }
        self.forget_typed(Field::in_parts);
        None
    }

    /// Whether a button of the open dialog, or of the one a question stands over, answers it with `action`.
    fn dialog_answered_by(&self, action: &str) -> bool {
        let under = self.under.as_ref().and_then(|u| u.dialog.as_ref());
        (self.dialog.iter().chain(under)).any(|d| spec(d, self).answered_by(action))
    }

    /// What the way out `action` does about `holder`, which holds `name`: it asks where a Save of its own answers, and
    /// stops once elsewhere. A script and the headless mode get a refusal, never a question (W5).
    fn stop_or_ask(
        &mut self,
        holder: Holder,
        name: String,
        action: &'static str,
        p: &Map<String, Value>,
    ) -> Outcome {
        let pending = Pending {
            action,
            params: Value::Object(p.clone()),
            cancelled: None,
        };
        // First, as what showing it says (a tool that ends as another page shows) must not stand over its stop.
        if self.mode == Mode::Gui {
            self.show_holder(holder);
        }
        match (holder, self.mode) {
            (Holder::Drawing, Mode::Headless) => failed(key!("symbol-unsaved"), &[]),
            (Holder::Parts, Mode::Headless) => Outcome::refused(key!("reason-parts-unsaved")),
            (Holder::Project, Mode::Headless) => failed(key!("error-unsaved"), &[]),
            (Holder::Parts, Mode::Gui) => self.ask_leave_part(name, pending),
            (Holder::Drawing | Holder::Project, Mode::Gui) => self.ask(Dialog::ConfirmDiscard {
                pending,
                symbol: holder == Holder::Drawing,
            }),
            (Holder::Text, _) => {
                let words = self.say_refused();
                self.stop_once(holder, action, way_out(action), words)
            }
            (_, Mode::Headless) => {
                self.stop_at(action, holder);
                Outcome::Refused {
                    reason: strings::keyed(key!("leave-unfinished-script"), vec![name.into()]),
                }
            }
            (_, Mode::Gui) => self.stop_once(holder, action, way_out(action), unfinished(name)),
        }
    }

    /// Stops the way out `action`, named `command`, at `holder`, which it passes when it is chosen again with nothing
    /// done between: `words` with that, beside the buttons of the open dialog, else in a toast; headless as its reason
    /// alone.
    pub(super) fn stop_once(
        &mut self,
        holder: Holder,
        action: &'static str,
        command: &str,
        words: Text,
    ) -> Outcome {
        self.stop_at(action, holder);
        let words = strings::keyed(key!("leave-again"), vec![TextArg::Text(words), command.into()]);
        if self.mode == Mode::Gui {
            let said = strings::render(&words);
            if self.dialog.is_some() {
                self.say_refusal(said);
            } else {
                // The key of the toast that says a refused text (T5): the one takes the other's place.
                let toast = self.notes.push(Note::new("typed", said).toned(NoteTone::Warning));
                self.unfinished = Some((holder, toast));
            }
            self.said_at(Said::Toast);
        }
        Outcome::Refused { reason: words }
    }

    /// After Ctrl+S: a form or a popup that lies over what was saved is not in it, which a toast says.
    pub(crate) fn say_unfinished(&mut self) {
        let open = [Holder::Form, Holder::Tool];
        if self.mode == Mode::Gui
            && let Some((holder, name)) = open.into_iter().find_map(|h| Some((h, self.held(h)?)))
        {
            let words = strings::render(&unfinished(name));
            let toast = (self.notes).push(Note::new("typed", words).toned(NoteTone::Warning));
            self.unfinished = Some((holder, toast));
        }
    }

    /// The toast that something is not finished leaves the screen once it is: applied, saved or cancelled.
    pub(super) fn finished(&mut self) {
        if let Some((holder, toast)) = self.unfinished
            && self.held(holder).is_none()
        {
            self.notes.dismiss(toast);
            self.unfinished = None;
        }
    }

    /// Opens `question` over what is open, which is there again when no question is left ([`Whole::under_back`]). One
    /// question takes the place of another.
    pub(in crate::shell) fn ask(&mut self, question: Dialog) -> Outcome {
        let asked = self.dialog.as_ref().is_some_and(|d| self.is_question(d));
        if !asked && self.under.is_none() && (self.dialog.is_some() || self.palette.is_some()) {
            self.under = Some(Under {
                dialog: self.dialog.take(),
                opened: self.dialog_opened.take(),
                generation: self.dialog_gen,
                palette: self.palette.take(),
            });
        }
        self.open_dialog(question)
    }

    /// Where no question is left, what it stood over is open again, as it was.
    pub(super) fn under_back(&mut self) {
        if self.dialog.is_none()
            && let Some(under) = self.under.take()
        {
            self.dialog = under.dialog;
            self.dialog_opened = under.opened;
            self.dialog_gen = under.generation;
            self.palette = under.palette;
        }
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
        // An answer is part of its way out: what it stopped at before stays passed.
        let stopped = self.stopped_at.take();
        let mut params = pending.params.as_object().cloned().unwrap_or_default();
        let ends = match (answer, holder) {
            (ConfirmAnswer::Cancel, _) => {
                if let Some(key) = pending.cancelled {
                    self.notify(strings::text(key).to_owned(), false);
                }
                Some(Outcome::Done)
            }
            (ConfirmAnswer::Save, Holder::Drawing) => self.save_drawing_in_hand(),
            (ConfirmAnswer::Save, Holder::Parts) => self.save_part_typed(),
            (ConfirmAnswer::Discard, Holder::Drawing) => {
                self.drop_drawing_in_hand();
                None
            }
            (ConfirmAnswer::Discard, Holder::Parts) => {
                self.drop_part_typed();
                None
            }
            (ConfirmAnswer::Save, _) => {
                let out = self.save_project();
                // A save that asks first (an older format's upgrade) has written nothing yet.
                (out != Outcome::Done || self.is_dirty()).then_some(out)
            }
            // The project's changes go with it, when the way out closes it.
            (ConfirmAnswer::Discard, _) => {
                params.insert("discard".to_owned(), Value::Bool(true));
                None
            }
        };
        if ends.is_none() {
            self.dialog = None;
        }
        self.under_back();
        if let Some(out) = ends {
            return out;
        }
        self.stopped_at = stopped;
        self.dispatch(pending.action, &Value::Object(params))
    }

    /// Makes `project` the open one.
    pub(in crate::shell) fn put_project(&mut self, leave: &Leave, project: Project) {
        self.put_wizard_away();
        self.drop_waiting(leave);
        self.project = Some(project);
        self.sync_project_mark();
    }

    /// Takes the open project out of the shell.
    pub(in crate::shell) fn take_project(&mut self, leave: &Leave) -> Option<Project> {
        self.drop_waiting(leave);
        let project = self.project.take();
        self.sync_project_mark();
        project
    }

    /// The window's words write a sentence's measures in the open project's mark ([`strings::set_project_mark`]).
    pub(in crate::shell) fn sync_project_mark(&self) {
        strings::set_project_mark(self.project_session().map(ew_api::Session::decimal_comma));
    }

    /// What the way out passed goes with the project: the texts, and the forms but the one whose button it is.
    fn drop_waiting(&mut self, leave: &Leave) {
        self.typed.clear();
        self.stopped_at = None;
        self.under = None;
        if let Some(dialog) = &self.dialog {
            let spec = spec(dialog, self);
            if holds(&spec) && !spec.answered_by(leave.0) {
                self.dialog = None;
            }
        }
    }

    /// The project at an end nobody can answer (the window destroyed, a log-off): a clean one is closed, one with changes
    /// keeps its journal, which the next start offers (W6).
    pub(in crate::shell) fn end_project(&mut self) {
        match self.take_project(&Leave("")) {
            Some(p) if p.session.is_dirty() => drop(p),
            Some(p) => p.session.close(),
            None => {}
        }
    }
}

/// Whether a dialog of this specification can hold something that is not in the project.
fn holds(spec: &DialogSpec) -> bool {
    !spec.asks && !spec.view && !spec.primary.cancels()
}

/// The holder whose own button the way out `action` is.
fn holder_of(action: &str) -> Option<Holder> {
    (action == "parts.map_import").then_some(Holder::Map)
}

/// The words of what `name` is and what to do with it.
fn unfinished(name: String) -> Text {
    strings::keyed(key!("leave-unfinished"), vec![name.into()])
}

/// The action as the person chose it: its command's label.
fn way_out(action: &str) -> &'static str {
    crate::actions::find(action).map_or("", |a| a.label())
}
