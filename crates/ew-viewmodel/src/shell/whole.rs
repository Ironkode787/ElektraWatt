// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell's three levels as views of one [`ShellModel`] (ADR-0035 amendment 5): the [`Whole`], what runs actions
//! and reaches the areas, and an area's lens [`Area`], the shell seen as one area's. `ShellModel` derefs to `Whole`,
//! `Whole` to the [`Frame`], `Area<S>` to `Whole`; nothing derefs to `ShellModel`, so no area reaches it. A view is
//! the very `ShellModel` it was made from, cast by `ref-cast` (`#[repr(transparent)]`), so it costs nothing and
//! changes no order of effects.

use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};

use ref_cast::RefCast;

use serde_json::{Map, Value};

use super::read_jobs::Finish;
use super::{Dialog, Frame, Outcome, ShellModel, failed};
use crate::actions::{self, ActionId};
use crate::key;

// The faces: what each area offers the frame, the other areas and the window, one forward each (decision 6).
mod cabinet;
mod fluid;
mod outputs;
mod pages;
mod parts;
mod plc;
mod properties;
mod schematic;
mod start;

/// The shell as the whole sees it: the [`Frame`] (by `Deref`), and what runs actions and reaches the areas.
#[derive(RefCast)]
#[repr(transparent)]
pub struct Whole {
    shell: ShellModel,
}

/// The shell seen as area `S`'s: its own state, and the [`Whole`] by `Deref`.
#[derive(RefCast)]
#[repr(transparent)]
pub(crate) struct Area<S> {
    shell: ShellModel,
    state: PhantomData<S>,
}

/// The state of one area, found among the [`Areas`] by its type.
pub(crate) trait AreaState {
    /// The area's state among `areas`.
    fn of(areas: &Areas) -> &Self;
    /// The area's state among `areas`, to change.
    fn of_mut(areas: &mut Areas) -> &mut Self;
}

/// `Areas`, one field per area named by its folder, and each area's [`AreaState`].
macro_rules! areas {
    ($($area:ident),* $(,)?) => {
        /// The state of each area, its own (`shell/<area>/state.rs`).
        #[derive(Default)]
        pub(crate) struct Areas {
            $(
                #[doc = concat!("The ", stringify!($area), " area's state.")]
                pub(in crate::shell) $area: super::$area::State,
            )*
        }

        $(
            impl AreaState for super::$area::State {
                fn of(areas: &Areas) -> &Self {
                    &areas.$area
                }
                fn of_mut(areas: &mut Areas) -> &mut Self {
                    &mut areas.$area
                }
            }
        )*
    };
}

areas!(
    schematic, parts, pages, start, properties, cabinet, plc, outputs, fluid
);

impl Whole {
    /// [`ShellModel::open_dialog`], for a job's end: it closes schematic's Potential panel, so it is the whole's
    /// until schematic is converted.
    pub(crate) fn open_dialog(&mut self, dialog: Dialog) -> Outcome {
        ShellModel::open_dialog(&mut self.shell, dialog)
    }

    /// Runs action `action` through the shell's one door, [`ShellModel::dispatch`]: its gate, its log entry and its
    /// closing steps, at this point of the calling act (a nested dispatch, decision 2).
    pub(crate) fn dispatch(&mut self, action: &ActionId, params: &Value) -> Outcome {
        self.shell.dispatch(action, params)
    }

    /// Runs the handler of action `action` alone, as a direct call of it did: no gate, no log entry, no closing step,
    /// no alias resolution and no question for a missing parameter. Reached only through [`run_handler!`], which
    /// refuses at compile time an id that no row of the table has.
    pub(crate) fn run_handler(&mut self, action: &ActionId, params: &Map<String, Value>) -> Outcome {
        match actions::find(action) {
            Some(meta) => (meta.handler)(&mut self.shell, params),
            None => failed(key!("error-unknown-action"), &[action]),
        }
    }

    /// [`ShellModel::menu_item`], for an area's menu entries: it hands the shell to the action's gate.
    pub(crate) fn menu_item(&self, id: &str) -> Option<actions::ActionItem> {
        self.shell.menu_item(id)
    }

    /// [`ShellModel::aimed`], for an area's menu entries: it hands the shell to the action's gate.
    pub(crate) fn aimed(&self, id: &str, params: Value, label: String) -> Option<actions::ActionItem> {
        self.shell.aimed(id, params, label)
    }

    /// [`actions::ActionMeta::enabled_now`], for an area's menu entries: it hands the shell to the action's gate.
    pub(in crate::shell) fn enabled_now(&self, meta: &actions::ActionMeta) -> Result<(), ew_api::Text> {
        meta.enabled_now(&self.shell)
    }

    /// [`crate::command_bar::tab_reason`], for an area's command tab: it hands the shell to the tab's gate.
    pub(in crate::shell) fn tab_reason(&self, tab: crate::command_bar::Tab) -> Option<&'static str> {
        crate::command_bar::tab_reason(&self.shell, tab)
    }

    /// [`crate::help::context_topic`], for an area's F1: it hands the shell to the topic of what is under the pointer.
    pub(in crate::shell) fn context_topic(&self) -> String {
        crate::help::context_topic(&self.shell)
    }

    /// [`crate::actions::save_front`], for an area's save: it hands the shell to the gate of what is in front.
    pub(in crate::shell) fn save_front(&self) -> actions::SaveFront {
        actions::save_front(&self.shell)
    }

    /// [`crate::actions::editable_page`], for an area's act that checks its gate's page: it hands the shell to
    /// the gate.
    pub(in crate::shell) fn editable_page(&self) -> Result<(), ew_api::Text> {
        actions::editable_page(&self.shell)
    }
}

/// The functions of `ShellModel` in a frame or a whole file that a converted area calls and that still reach an area not
/// converted yet, one forward each (decision 6, test 6): each goes when the areas it reaches are converted and it
/// becomes the whole's where it stands.
impl Whole {
    /// [`ShellModel::activate_tool`].
    pub(in crate::shell) fn activate_tool(&mut self, tool: Box<dyn crate::tools::Tool>) {
        ShellModel::activate_tool(&mut self.shell, tool)
    }
    /// [`ShellModel::move_keep`].
    pub(in crate::shell) fn move_keep(&mut self) -> Option<ew_api::commands::KeepAsIps> {
        ShellModel::move_keep(&mut self.shell)
    }
    /// [`ShellModel::act_press`].
    pub(in crate::shell) fn act_press(&mut self, p: &Map<String, Value>, release: bool) -> Outcome {
        ShellModel::act_press(&mut self.shell, p, release)
    }
    /// [`ShellModel::form_missing`].
    pub(in crate::shell) fn form_missing(
        &mut self,
        spec: &'static super::forms::Spec,
        p: &Map<String, Value>,
        name: &str,
    ) -> Outcome {
        ShellModel::form_missing(&mut self.shell, spec, p, name)
    }
    /// [`ShellModel::ask_put_station`].
    pub(in crate::shell) fn ask_put_station(
        &mut self,
        pending: Option<(ew_api::output::Uuid, Option<String>, u16)>,
    ) -> Outcome {
        ShellModel::ask_put_station(&mut self.shell, pending)
    }
    /// [`ShellModel::sync_tool_context`].
    pub(in crate::shell) fn sync_tool_context(&mut self) {
        ShellModel::sync_tool_context(&mut self.shell)
    }
    /// [`ShellModel::act_discipline_picker`].
    pub(in crate::shell) fn act_discipline_picker(
        &mut self,
        mode: crate::tools::PickerMode,
        category: &str,
    ) -> Outcome {
        ShellModel::act_discipline_picker(&mut self.shell, mode, category)
    }
    /// [`ShellModel::send_tool`].
    pub(in crate::shell) fn send_tool(&mut self, ev: &crate::tools::CanvasEvent) -> Outcome {
        ShellModel::send_tool(&mut self.shell, ev)
    }
    /// [`ShellModel::apply_tool_output`].
    pub(in crate::shell) fn apply_tool_output(&mut self, out: crate::tools::ToolOutput) -> Outcome {
        ShellModel::apply_tool_output(&mut self.shell, out)
    }
    /// [`ShellModel::open_list`].
    pub(in crate::shell) fn open_list(&mut self, folio: &str) -> Outcome {
        ShellModel::open_list(&mut self.shell, folio)
    }
    /// [`ShellModel::sync_views`].
    pub(in crate::shell) fn sync_views(&mut self) {
        ShellModel::sync_views(&mut self.shell)
    }
    /// [`ShellModel::dismiss_tool`].
    pub(in crate::shell) fn dismiss_tool(&mut self) -> Outcome {
        ShellModel::dismiss_tool(&mut self.shell)
    }
    /// [`ShellModel::grid_question`].
    pub(in crate::shell) fn grid_question(
        &mut self,
        page: ew_api::output::Uuid,
        word: &str,
    ) -> Option<Outcome> {
        ShellModel::grid_question(&mut self.shell, page, word)
    }
    /// [`ShellModel::apply_paste_update_card`].
    pub(in crate::shell) fn apply_paste_update_card(&mut self, card: crate::properties::Card) -> Outcome {
        ShellModel::apply_paste_update_card(&mut self.shell, card)
    }
    /// [`ShellModel::cursor_moved`].
    pub(in crate::shell) fn cursor_moved(&mut self, g: usize) {
        ShellModel::cursor_moved(&mut self.shell, g)
    }
    /// [`ShellModel::run_tool`].
    pub(in crate::shell) fn run_tool(
        &mut self,
        ev: &crate::tools::CanvasEvent,
    ) -> Option<crate::tools::ToolOutput> {
        ShellModel::run_tool(&mut self.shell, ev)
    }
    /// [`ShellModel::open_strip_form`].
    pub(in crate::shell) fn open_strip_form(&mut self, tag: &str) -> Outcome {
        ShellModel::open_strip_form(&mut self.shell, tag)
    }
    /// [`ShellModel::step_history`].
    pub(in crate::shell) fn step_history(&mut self, redo: bool) -> Outcome {
        ShellModel::step_history(&mut self.shell, redo)
    }
    /// [`ShellModel::set_form_field`].
    pub(in crate::shell) fn set_form_field(&mut self, name: &str, value: &str) {
        ShellModel::set_form_field(&mut self.shell, name, value)
    }
    /// [`ShellModel::delete_terminals`].
    pub(in crate::shell) fn delete_terminals(&mut self, terminals: &[ew_api::output::Uuid]) -> Outcome {
        ShellModel::delete_terminals(&mut self.shell, terminals)
    }
}

impl Whole {
    /// The shell seen as area `S`'s, to read. (Not `area`: the frame's `area` is the canvas area.)
    pub(crate) fn lens<S: AreaState>(&self) -> &Area<S> {
        Area::ref_cast(&self.shell)
    }

    /// The shell seen as area `S`'s, to act.
    pub(crate) fn lens_mut<S: AreaState>(&mut self) -> &mut Area<S> {
        Area::ref_cast_mut(&mut self.shell)
    }
}

impl<S: AreaState> Area<S> {
    /// The area's own state.
    pub(crate) fn state(&self) -> &S {
        S::of(&self.shell.areas)
    }

    /// The area's own state, to change.
    pub(crate) fn state_mut(&mut self) -> &mut S {
        S::of_mut(&mut self.shell.areas)
    }

    /// The frame and the area's own state apart, for a function that holds a field of each at once.
    pub(crate) fn split(&mut self) -> (&mut Frame, &mut S) {
        let shell = &mut self.shell;
        (&mut shell.frame, S::of_mut(&mut shell.areas))
    }

    /// The end of a job, `f`, run when the job is done on the shell seen as this area's.
    pub(crate) fn later(f: impl FnOnce(&mut Area<S>) -> Outcome + Send + 'static) -> Finish
    where
        S: 'static,
    {
        Box::new(move |whole: &mut Whole| f(Area::ref_cast_mut(&mut whole.shell)))
    }
}

/// `run_handler!(self, "<action id>", &params)`: the handler of the action alone ([`Whole::run_handler`], decision
/// 2). An id that no row of the action table has does not compile.
macro_rules! run_handler {
    ($whole:expr, $id:literal, $params:expr) => {{
        const _: () = assert!(
            crate::actions::has_action($id),
            concat!("no row of the action table is `", $id, "`")
        );
        $whole.run_handler($id, $params)
    }};
}
pub(crate) use run_handler;

impl Deref for ShellModel {
    type Target = Whole;
    fn deref(&self) -> &Whole {
        Whole::ref_cast(self)
    }
}

impl DerefMut for ShellModel {
    fn deref_mut(&mut self) -> &mut Whole {
        Whole::ref_cast_mut(self)
    }
}

impl Deref for Whole {
    type Target = Frame;
    fn deref(&self) -> &Frame {
        &self.shell.frame
    }
}

impl DerefMut for Whole {
    fn deref_mut(&mut self) -> &mut Frame {
        &mut self.shell.frame
    }
}

impl<S> Deref for Area<S> {
    type Target = Whole;
    fn deref(&self) -> &Whole {
        Whole::ref_cast(&self.shell)
    }
}

impl<S> DerefMut for Area<S> {
    fn deref_mut(&mut self) -> &mut Whole {
        Whole::ref_cast_mut(&mut self.shell)
    }
}
