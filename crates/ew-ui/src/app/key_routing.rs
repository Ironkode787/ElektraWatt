// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The routing of the keyboard: what lies over the window, the panes' own keys, the command bar's arrows, the chords
//! by physical and by logical key in the keymap's contexts, the clipboard events, and the app menu's Alt.

use super::*;

impl App {
    /// The shell's shortcuts. Routing order: a focused text field, then an open popup or dialog, then the
    /// shortcuts; Escape closes the topmost popup or dialog and otherwise goes through `ui.dismiss` to what the screen
    /// shows (the wizard's Close, Parts' Back, the active canvas tool). Help's keys are handled at the end of the frame,
    /// in every state. While a canvas has the focus, `[` and `]` are matched as the physical keys (no AltGr on QWERTZ
    /// and AZERTY, doc 16 §4.4).
    pub(super) fn route_keys(&mut self, ctx: &egui::Context, events: &mut Vec<Event>) {
        // The platform answers the last frame's request for the clipboard in this frame, or not at all.
        let pasting = self.pasting.take();
        // What is typed into the field that holds the keyboard marks it as typed in (`typed_in`).
        if let Some(field) = super::frame::typing_field(ctx)
            && ctx.input(|i| i.events.iter().any(edits_text))
        {
            self.typed_in = Some(field);
        }
        let palette_open = self.shell.palette().is_some();
        if self.popup_keys(ctx, palette_open, events) || self.pane_keys(ctx, palette_open, events) {
            return;
        }
        let contexts = ew_viewmodel::keymap::key_contexts(&self.shell);
        let focused = self.key_context();
        if !palette_open && focused == Context::Canvas && self.card_keys(ctx) {
            return;
        }
        if !palette_open
            && (self.command_bar_keys(ctx, events)
                || self.physical_keys(ctx, &contexts, events)
                || self.clipboard_keys(ctx, focused, pasting, events))
        {
            return;
        }
        self.bound_keys(ctx, &contexts, focused, palette_open, events);
    }

    /// The keys of what lies over the window, in order: Escape for an open menu, the collapsed bar's popover, the
    /// palette, a dialog or a popup, the start-up offer, the first run and the wizard (every key theirs); then nothing
    /// more while a dialog or a popup is open or a text field outside the palette has the focus. `true` when the routing
    /// ends here.
    fn popup_keys(&mut self, ctx: &egui::Context, palette_open: bool, events: &mut Vec<Event>) -> bool {
        let overlay = self.shell.lies_over();
        // Quit reaches the window from inside a field and from what lies over it, as the window's close button does.
        if self.chord(ctx, "app.quit") {
            events.push(Event::Action("app.quit", Value::Null));
            return true;
        }
        // Escape in the field of a refused text cancels that text alone, wherever others wait.
        let refused = (self.shell.texts_refused())
            .find(|t| self.keyboard == Some(crate::fields::field_id(&t.field)))
            .map(|t| t.field.clone());
        if let Some(field) = refused
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            events.push(Event::Typing(crate::fields::Typing::dropped(field)));
            return true;
        }
        // Escape closes the app menu (with its submenus), then the collapsed bar's command-row popover.
        // Any open menu, a context menu among them, closes and nothing else (the selection stays).
        if egui::Popup::is_any_open(ctx) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            egui::Popup::close_all(ctx);
            if self.shell.property_grid().choices().is_some() || self.shell.property_grid().popup().is_some()
            {
                events.push(Event::Action("props.cancel", Value::Null));
            }
            return true;
        }
        // The open document takes Escape and the page keys; where it covers the window, every key. A text field in use has
        // them first. egui leaves a field on Escape before the frame, so the last frame says that one had the keyboard.
        if self.shell.reader().is_some() && !palette_open {
            let in_field = self.keyboard.is_some() || ctx.text_edit_focused();
            if !in_field {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                    events.push(Event::Action("document.close", json!({})));
                    return true;
                }
                if self.chord(ctx, "page.next")
                    || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageDown))
                {
                    events.push(Event::Action("document.page", json!({ "to": "next" })));
                    return true;
                }
                if self.chord(ctx, "page.previous")
                    || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageUp))
                {
                    events.push(Event::Action("document.page", json!({ "to": "previous" })));
                    return true;
                }
            } else if self.shell.being_typed().is_none() && ctx.input(|i| i.key_pressed(Key::Escape)) {
                // The field's Escape, which has left it, and nothing more; a text the shell holds is discarded below.
                return true;
            }
            if self.shell.reader_over_window() {
                return true;
            }
        }
        if self.command_bar.popover_open()
            && !overlay
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.command_bar.close_popover();
            return true;
        }
        // Escape while a text is being typed discards the text and does nothing more; what lies over the window has its
        // own Escape first ([`ew_viewmodel::shell::Whole::act_dismiss`] decides).
        if (overlay || self.shell.being_typed().is_some())
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            events.push(Event::Action("ui.dismiss", Value::Null));
            return true;
        }
        // Escape in a text field typed in, on a screen that takes the whole window (the first run, the wizard, Parts),
        // leaves the field and does nothing more: egui drops the field's focus on it before the frame, so the field
        // the last frame left typed in says it was the field's. What was typed stays, and so does the screen: the next
        // Escape is the wizard's Close, Parts' Back, as it is at once from a field nothing was typed in (the first
        // field of a new part). A dialog's, a popup's and the palette's Escape is their Cancel, field or not, as an
        // editor's in a pane is (a table cell's, the tool options card's: [`App::pane_keys`]).
        if self.typed_in.is_some()
            && matches!(
                self.shell.screen(),
                Screen::FirstRun | Screen::Wizard | Screen::Parts
            )
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            return true;
        }
        // The start-up offer is modal; Escape is its Not now.
        if self.shell.startup_offer().is_some() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                events.push(Event::Action("startup.dismiss", Value::Null));
            }
            return true;
        }
        // A screen that takes the whole window as a flow of its own (the first run, the company-standard wizard) is
        // modal too: its keys stay with its controls (Tab moves the focus, Enter presses the focused one), never a
        // shortcut of the window behind it, and Escape is `ui.dismiss` (the wizard's Close), once a field of it has
        // had its own Escape (above; doc 16a §6.8).
        if matches!(self.shell.screen(), Screen::FirstRun | Screen::Wizard) {
            // F6 and Shift+F6 still move the keyboard between the panes of the flow (the bar, the step, the status
            // bar), as the window's own keys.
            if self.focus_keys(ctx, events) {
                return true;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                events.push(Event::Action("ui.dismiss", Value::Null));
            }
            return true;
        }
        // Save from inside a text field, as its button does; the shell gives what is typed in the field first. From a
        // form or a popup it saves what lies under it and says that the form is not finished; a question comes first.
        let asks = (self.shell.dialog()).is_some_and(|d| ew_viewmodel::dialogs::spec(d, &self.shell).asks);
        if (overlay || ctx.text_edit_focused())
            && !asks
            && let Some(save) = self.save_chord(ctx)
        {
            events.push(Event::Action(save, Value::Null));
            return true;
        }
        // The command search opens from inside a field too.
        if !overlay && ctx.text_edit_focused() && self.chord(ctx, "tools.palette") {
            events.push(Event::Action("tools.palette", Value::Null));
            return true;
        }
        // F6 and Shift+F6 leave a text field for the next pane: a function key types nothing, and a field is no trap
        // for the keyboard (doc 16 §10.2).
        if !overlay && ctx.text_edit_focused() && self.focus_keys(ctx, events) {
            return true;
        }
        (overlay && !palette_open)
            || (ctx.text_edit_focused() && !palette_open)
            || self.parts_widget_keys(ctx)
    }

    /// F6 and Shift+F6, as the keymap binds `ui.focus_next` and `ui.focus_previous`: the shell moves the keyboard to
    /// the next pane or the one before ([`ew_viewmodel::shell::Whole::stops`]), and a text field that has it gives it
    /// up, so that the pane that gets it takes egui's focus too. `true` when one was taken.
    fn focus_keys(&mut self, ctx: &egui::Context, events: &mut Vec<Event>) -> bool {
        let hit = self
            .bindings
            .iter()
            .filter(|b| matches!(b.action, "ui.focus_next" | "ui.focus_previous") && !b.physical)
            .find(|b| ctx.input_mut(|i| crate::keys::take_chord(i, &b.shortcut)));
        let Some(binding) = hit else {
            return false;
        };
        if let Some(field) = super::frame::typing_field(ctx) {
            ctx.memory_mut(|m| m.surrender_focus(field));
        }
        events.push(Event::Action(binding.action, Value::Null));
        true
    }

    /// Whether the chord of `action` was pressed, taken from the input.
    fn chord(&self, ctx: &egui::Context, action: &str) -> bool {
        (self.bindings.iter())
            .filter(|b| b.action == action && !b.physical)
            .any(|b| ctx.input_mut(|i| crate::keys::take_chord(i, &b.shortcut)))
    }

    /// The save whose chord was pressed, taken from the input: `file.save` (Ctrl+S), and while the symbol editor shows
    /// its own (Ctrl+Enter, the step its button names).
    fn save_chord(&self, ctx: &egui::Context) -> Option<&'static str> {
        let editor = self.shell.symbol_editor().is_some();
        self.bindings
            .iter()
            .filter(|b| !b.physical)
            .filter(|b| b.action == "file.save" || (editor && b.context == Context::SymbolEditor))
            .find(|b| ctx.input_mut(|i| crate::keys::take_chord(i, &b.shortcut)))
            .map(|b| b.action)
    }

    /// Whether a widget of Parts has the keys and a key that moves in it or presses it is pressed (an arrow, Enter,
    /// Space, without a modifier): a choice list's list takes Arrow Down and Enter as its own (doc 16a §6.13), where
    /// the page behind Parts, which keeps the window's focus, moved its cursor. The global shortcuts still run; the
    /// page's never do on Parts ([`ew_viewmodel::keymap::key_contexts`]). The drawing's own node is no widget: its arrows
    /// move the selection.
    fn parts_widget_keys(&self, ctx: &egui::Context) -> bool {
        use egui::Key as K;
        let drawing = crate::focus::node_id(Focus::Stop(ew_viewmodel::shell::Stop::EditorDrawing));
        self.shell.parts_place().is_some()
            && ctx.memory(|m| m.focused().is_some_and(|id| id != drawing))
            && ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. }
                        if modifiers.is_none()
                            && matches!(key, K::ArrowDown | K::ArrowUp | K::ArrowLeft | K::ArrowRight | K::Enter | K::Space))
                })
            })
    }

    /// The keys a pane keeps before the shortcuts: Escape with a field open in place, Escape as `ui.dismiss`, the
    /// history panel's row keys, and Apply's keys for an open parts import card. `true` when the routing ends here.
    fn pane_keys(&mut self, ctx: &egui::Context, palette_open: bool, events: &mut Vec<Event>) -> bool {
        // Escape with a field opened in place (a cell, a value of Properties, a name in a list) in which nothing was
        // typed is the field's, which closes, whether or not it still holds the focus: egui drops the focus on Escape
        // before the frame. Escape in the Properties filter is the filter's: it clears and closes it.
        if (crate::fields::in_place(ctx) || self.properties.filter_typing())
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            return true;
        }
        // So is Escape in a field of the tool options card: it leaves the field without committing (as egui drops the
        // focus before the frame, by the field the last frame left typing), and the tool stays.
        if self.options_typing && ctx.input(|i| i.key_pressed(Key::Escape)) {
            return true;
        }
        // While the symbol editor shows, Escape is its own (a gesture ends, then Select). On the start page Escape has
        // nothing to leave; Parts opened from it (no project) leaves by it as over a project.
        if !palette_open
            && self.shell.screen() != Screen::Start
            && self.shell.symbol_editor().is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            events.push(Event::Action("ui.dismiss", Value::Null));
            return true;
        }
        // The history panel's row keys while it has the focus.
        if !palette_open && crate::history::keys(ctx, events) {
            return true;
        }
        // The start page's list keys while it has the keyboard.
        if !palette_open
            && let Some(view) = self.start_view.as_mut()
            && crate::start_page::keys(ctx, &self.shell, view, events)
        {
            return true;
        }
        false
    }

    /// The context of the focus among the keymap's contexts ([`ew_viewmodel::keymap::key_contexts`]): the first that is
    /// not the symbol editor's (its drawing is a canvas); the global one where the focus has none.
    fn key_context(&self) -> Context {
        ew_viewmodel::keymap::key_contexts(&self.shell)
            .into_iter()
            .find(|c| *c != Context::SymbolEditor)
            .unwrap_or(Context::Global)
    }

    /// Doc 16a §5.9: on the command bar Left and Right move between the tabs. `true` when one did.
    fn command_bar_keys(&mut self, ctx: &egui::Context, events: &mut Vec<Event>) -> bool {
        if self.shell.focus() != Some(Focus::CommandBar) {
            return false;
        }
        let step = ctx.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                -1
            } else if i.consume_key(Modifiers::NONE, Key::ArrowRight) {
                1
            } else {
                0
            }
        });
        if step == 0 {
            return false;
        }
        let tab = crate::command_bar::step_tab(self.shell.command_tab(), step);
        events.push(Event::Action("view.command_tab", json!({ "tab": tab.word() })));
        ctx.memory_mut(|m| m.request_focus(crate::command_bar::tab_id(tab)));
        true
    }

    /// The chords bound by physical key (`]` and `[` in the canvas, any `phys:` key of a keymap), matched on the key's
    /// position, so they need no AltGr on QWERTZ and AZERTY; a chord without Shift also takes the key with Shift.
    /// `true` when one matched.
    fn physical_keys(&mut self, ctx: &egui::Context, contexts: &[Context], events: &mut Vec<Event>) -> bool {
        let physical = candidates(&self.bindings, true, contexts);
        let hit = ctx.input_mut(|i| {
            let mut hit = None;
            i.events.retain(|e| match e {
                // A platform that reports no physical key (a test's) has its logical key matched instead.
                egui::Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    modifiers,
                    ..
                } if hit.is_none() => {
                    let k = physical_key.unwrap_or(*key);
                    let found = physical.iter().find(|b| {
                        let want = b.shortcut.modifiers;
                        b.shortcut.logical_key == k
                            && want.command == (modifiers.command || modifiers.ctrl)
                            && want.alt == modifiers.alt
                            && (!want.shift || modifiers.shift)
                    });
                    match found {
                        Some(b) => {
                            hit = Some(b.action);
                            false
                        }
                        None => true,
                    }
                }
                _ => true,
            });
            hit
        });
        let Some(action) = hit else {
            return false;
        };
        let (action, params) = self.shell.shortcut_action(action);
        self.shell.note_shortcut_use(action);
        events.push(Event::Action(action, params));
        true
    }

    /// The clipboard events, which the platform layer makes of Ctrl+C, Ctrl+X and Ctrl+V (egui-winit), not key
    /// presses: on the canvas the clipboard actions (a paste with the system clipboard's text, by `pasting` when the
    /// canvas's action asked for it), in a navigator's table its copy and paste, in a navigator's list a paste onto the
    /// page shown.
    /// A text field never gets here (the routing ended before), so the grid and the find pane keep egui's own copy and
    /// paste. `true` when one was taken.
    fn clipboard_keys(
        &mut self,
        ctx: &egui::Context,
        focused: Context,
        pasting: Option<&'static str>,
        events: &mut Vec<Event>,
    ) -> bool {
        if focused == Context::Canvas {
            let clip = take_clip_event(ctx, |e| {
                matches!(e, egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_))
            });
            // In the symbol editor they run its own clipboard (`shortcut_action`).
            let routed = |shell: &ShellModel, action: &'static str, params: Value| {
                let (to, own) = shell.shortcut_action(action);
                if to == action {
                    Event::Action(action, params)
                } else {
                    Event::Action(to, own)
                }
            };
            match clip {
                Some(egui::Event::Copy) => {
                    events.push(routed(&self.shell, "edit.copy", Value::Null));
                    return true;
                }
                Some(egui::Event::Cut) => {
                    events.push(routed(&self.shell, "edit.cut", Value::Null));
                    return true;
                }
                Some(egui::Event::Paste(text)) => {
                    let action = pasting
                        .filter(|a| {
                            ew_viewmodel::actions::find(a).is_some_and(|a| a.context == Context::Canvas)
                        })
                        .unwrap_or("edit.paste_clip");
                    events.push(routed(&self.shell, action, json!({ "text": text })));
                    return true;
                }
                _ => {}
            }
        }
        // In a navigator's table the clipboard events run the table's copy and paste.
        if focused == Context::Navigator
            && let Some(kind) = self.shell.focused_navigator()
            && self.shell.nav(kind).is_some_and(|n| n.table_mode().is_some())
        {
            let clip = take_clip_event(ctx, |e| matches!(e, egui::Event::Copy | egui::Event::Paste(_)));
            match clip {
                Some(egui::Event::Copy) => {
                    events.push(Event::Action("table.copy", json!({ "kind": kind.word() })));
                    return true;
                }
                Some(egui::Event::Paste(text)) => {
                    events.push(Event::Action(
                        "table.paste",
                        json!({ "kind": kind.word(), "text": text }),
                    ));
                    return true;
                }
                _ => {}
            }
        }
        // Ctrl+V with the focus in a navigator's list (no table) pastes onto the page shown (after a page was
        // opened from the page list, Ctrl+V did nothing and said nothing).
        if focused == Context::Navigator
            && let Some(egui::Event::Paste(text)) =
                take_clip_event(ctx, |e| matches!(e, egui::Event::Paste(_)))
        {
            events.push(Event::Action("edit.paste_clip", json!({ "text": text })));
            return true;
        }
        false
    }

    /// The chords matched by their logical key, the focused context's first ([`candidates`]); the palette lets
    /// only its own toggle through, and a navigator, Properties and the find pane keep their own keys.
    fn bound_keys(
        &mut self,
        ctx: &egui::Context,
        contexts: &[Context],
        focused: Context,
        palette_open: bool,
        events: &mut Vec<Event>,
    ) {
        for binding in candidates(&self.bindings, false, contexts) {
            // Plain Escape is `ui.dismiss`'s own path above; a `ui.dismiss` the keymap binds to another key is matched
            // here, as the physical-key loop matches one.
            let escape =
                binding.shortcut.logical_key == Key::Escape && binding.shortcut.modifiers == Modifiers::NONE;
            // Tab and Shift+Tab step what the canvas has to step; with nothing to step they stay the window's own and
            // move the focus on (doc 16 §10.2: nothing traps the focus).
            let tab_on_nothing = binding.shortcut.logical_key == Key::Tab
                && matches!(binding.action, "tool.next_proposal" | "layout.previous")
                && !self.shell.canvas_takes_tab();
            if binding.action == "help.documentation"
                || tab_on_nothing
                || (binding.action == "ui.dismiss" && escape)
                || (palette_open && binding.action != "tools.palette")
                || (focused == Context::Navigator && keys::is_navigator_key(&binding.shortcut))
                || (focused == Context::Properties
                    && binding.context != Context::Properties
                    && crate::properties::is_grid_key(&binding.shortcut))
                // The find pane's own keys (the arrows, Home, End, Enter) stay with it.
                || (focused == Context::Find
                    && binding.context != Context::Find
                    && crate::properties::is_grid_key(&binding.shortcut))
            {
                continue;
            }
            if ctx.input_mut(|i| crate::keys::take_chord(i, &binding.shortcut)) {
                // A chord that sets a parameter sends its place (`rail.entry`'s Ctrl+1 to Ctrl+9 pick the left rail's
                // entries in their order, doc 16a §5.4).
                if let Some((param, n)) = binding.sets {
                    let mut params = serde_json::Map::new();
                    params.insert(param.to_owned(), n.into());
                    events.push(Event::Action(binding.action, Value::Object(params)));
                    return;
                }
                let (action, params) = self.shell.shortcut_action(binding.action);
                // A shortcut invocation counts for the palette's recents.
                self.shell.note_shortcut_use(action);
                events.push(Event::Action(action, params));
                return;
            }
        }
    }

    /// Alt pressed and released with nothing else runs `ui.app_menu`, as its binding (F10) does (doc 16a §5.2).
    pub(super) fn app_menu_keys(&mut self, ctx: &egui::Context) {
        let (alt, other) = ctx.input(|i| {
            let other = i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key { pressed: true, .. }
                        | egui::Event::PointerButton { pressed: true, .. }
                        | egui::Event::Text(_)
                )
            });
            (i.modifiers.alt, other)
        });
        let mut open = false;
        if alt && !self.alt_down {
            self.alt_alone = !other;
        } else if alt && other {
            self.alt_alone = false;
        }
        if !alt && self.alt_down && self.alt_alone {
            open = true;
        }
        if !alt {
            self.alt_alone = false;
        }
        self.alt_down = alt;
        if open {
            self.window_actions.push("ui.app_menu");
        }
    }

    /// Runs the actions only the window runs ([`ew_viewmodel::actions::ActionMeta::window_only`]) that this frame
    /// asked for: the app menu (not while a dialog or a file dialog is open) and the canvas's context menu.
    pub(super) fn window_actions(&mut self, ctx: &egui::Context) {
        let actions = std::mem::take(&mut self.window_actions);
        self.canvas.ask_context_menu(actions.contains(&"ui.context_menu"));
        self.symbol_editor_view
            .ask_context_menu(actions.contains(&"ui.context_menu"));
        if actions.contains(&"ui.app_menu") && self.shell.dialog().is_none() && self.pending_pick.is_none() {
            egui::Popup::open_id(ctx, crate::command_bar::app_menu_id());
        }
    }
}

/// The bindings of `bindings` matched by their physical key (`physical`) or by their logical one that take a key press
/// in `contexts` ([`ew_viewmodel::keymap::context_takes`]), most modifiers first (a digit or a symbol key also takes an
/// extra Shift, [`crate::keys::chord_held`], so Ctrl+Shift+1 must be asked before Ctrl+1), the earlier context first on
/// a tie.
fn candidates<'b>(bindings: &'b [Binding], physical: bool, contexts: &[Context]) -> Vec<&'b Binding> {
    let mut candidates: Vec<(usize, &Binding)> = bindings
        .iter()
        .filter(|b| b.physical == physical)
        .filter_map(|b| ew_viewmodel::keymap::context_takes(contexts, b.context, b.action).map(|at| (at, b)))
        .collect();
    candidates.sort_by_key(|(at, b)| {
        let m = b.shortcut.modifiers;
        (
            std::cmp::Reverse(usize::from(m.shift) + usize::from(m.alt) + usize::from(m.command)),
            *at,
        )
    });
    candidates.into_iter().map(|(_, b)| b).collect()
}

/// Whether `e` changes the text of the field that has the keyboard: typed text, a paste, Backspace or Delete.
fn edits_text(e: &egui::Event) -> bool {
    matches!(
        e,
        egui::Event::Text(_)
            | egui::Event::Paste(_)
            | egui::Event::Key {
                key: Key::Backspace | Key::Delete,
                pressed: true,
                ..
            }
    )
}

/// Takes the first of the frame's input events that `wanted` picks (a clipboard event), the others left in place.
fn take_clip_event(ctx: &egui::Context, wanted: impl Fn(&egui::Event) -> bool) -> Option<egui::Event> {
    ctx.input_mut(|i| {
        let mut hit = None;
        i.events.retain(|e| {
            if hit.is_none() && wanted(e) {
                hit = Some(e.clone());
                false
            } else {
                true
            }
        });
        hit
    })
}
