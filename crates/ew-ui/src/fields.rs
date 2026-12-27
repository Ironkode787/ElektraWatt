// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every text field of the window (doc 16 §4.9.3), the one module that makes egui's `TextEdit` and `DragValue` (the
//! lint list refuses that elsewhere). A field is one of three:
//!
//! - a **typed field** ([`TypedField`], and [`number_field`] for a number) takes its text when it is left. The shell
//!   holds the text while it is typed ([`ew_viewmodel::shell::typed`]): the field draws the shell's text, else its value,
//!   and says what the person did in it as a [`Typing`], which nothing else can make;
//! - a **kept field** ([`kept_field`]) gives the shell every keystroke (a sheet, a form, a tool's measure), which holds it
//!   there and which a way out of the project asks ([`ew_viewmodel::shell::whole::Whole::held`]);
//! - a **field of view text** ([`view_field`]) holds what is only looked for or shown by (a filter, a search).

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{DragValue, Id, Key, Modifiers, Response, TextEdit, Ui};
use ew_viewmodel::ew_api::output::TypedRefusal;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::typed::{Field, LeftBy};
use ew_viewmodel::wizard::{FieldKind, Step};

use crate::app::Event;

/// What a person did in a typed field. The window applies it before every other event of its frame, so that what comes
/// next acts on what was typed.
#[derive(Clone, Debug)]
pub(crate) struct Typing(Did);

/// What a [`Typing`] says.
#[derive(Clone, Debug)]
pub(crate) enum Did {
    /// The text changed: the shell holds it.
    Typed {
        field: Field,
        text: String,
        name: String,
    },
    /// The field was left: its action takes the text.
    Left { field: Field, text: String, by: LeftBy },
    /// The field was left without its text.
    Dropped { field: Field },
    /// What is held of a field that is not on screen is given, by a press that no action of the shell's is.
    Given,
}

impl Typing {
    /// The held text is to be given ([`Did::Given`]).
    pub(crate) fn given() -> Typing {
        Typing(Did::Given)
    }

    /// The held text of `field` is to be dropped, its field closed without it.
    pub(crate) fn dropped(field: Field) -> Typing {
        Typing(Did::Dropped { field })
    }

    /// What was done.
    pub(crate) fn did(self) -> Did {
        self.0
    }

    /// [`Typing::did`], to look at.
    pub(crate) fn seen(&self) -> &Did {
        &self.0
    }

    /// What a session record's line says was done in a field ([`crate::session_record`]).
    pub(crate) fn replayed(did: Did) -> Typing {
        Typing(did)
    }
}

/// The text the last event of `events` says was typed in a field.
pub(crate) fn just_typed(events: &[Event]) -> Option<String> {
    match events.last()? {
        Event::Typing(Typing(Did::Typed { text, .. })) => Some(text.clone()),
        _ => None,
    }
}

/// The id of the typed field `field`, for what gives it the keyboard from outside.
pub(crate) fn field_id(field: &Field) -> Id {
    Id::unique(("typed-field", format!("{field:?}")))
}

/// Where the frame in which the field `field` was last on screen is kept.
fn drawn_key(field: Id) -> Id {
    field.with("on-screen")
}

/// Whether a field is on screen in this frame ([`ew_viewmodel::shell::whole::Whole::typed_drawn`]).
pub(crate) fn on_screen(ctx: &egui::Context) -> impl Fn(&Field) -> bool {
    let (ctx, frame) = (ctx.clone(), ctx.cumulative_frame_nr());
    move |field| ctx.data(|d| d.get_temp::<u64>(drawn_key(field_id(field)))) == Some(frame)
}

/// Where the frame in which a field opened in place was last drawn is kept.
fn in_place_key() -> Id {
    Id::unique("typed-field-in-place")
}

/// Whether the last frame drew a field opened in place (a name in a list, a cell, a value of Properties): Escape is then
/// that field's.
pub(crate) fn in_place(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<u64>(in_place_key()))
        .is_some_and(|at| at + 1 >= ctx.cumulative_frame_nr())
}

/// The lines a typed field holds.
enum Lines {
    /// One.
    One,
    /// More, each started with Shift+Enter; Enter leaves the field.
    ShiftEnter,
    /// More, each started with Enter.
    Enter,
}

/// The lines `field` holds.
fn lines_of(field: &Field) -> Lines {
    match field {
        Field::DrawingLines { .. } | Field::DrawnText { .. } => Lines::ShiftEnter,
        Field::WizardText { name } => {
            let mut all = Step::ALL.into_iter().flat_map(ew_viewmodel::wizard::fields_of);
            match all.any(|m| m.key == name && m.kind == FieldKind::Multiline) {
                true => Lines::Enter,
                false => Lines::One,
            }
        }
        _ => Lines::One,
    }
}

/// A field that takes its text when it is left, named `name`, whose value is `value`.
pub(crate) struct TypedField<'a> {
    field: Field,
    name: &'a str,
    value: &'a str,
    start: Option<String>,
    takes: bool,
    stays: bool,
    said: bool,
}

impl<'a> TypedField<'a> {
    /// The field `field`, announced as `name`, on `value`.
    pub(crate) fn new(field: Field, name: &'a str, value: &'a str) -> TypedField<'a> {
        TypedField {
            field,
            name,
            value,
            start: None,
            takes: false,
            stays: false,
            said: false,
        }
    }

    /// `text`, typed on the page before the field had the keyboard, starts the field's text, and the field takes the
    /// keyboard.
    pub(crate) fn started(mut self, text: Option<String>) -> Self {
        self.start = text;
        self
    }

    /// While `takes` the field takes the keyboard (a cell's, from its grid).
    pub(crate) fn takes(mut self, takes: bool) -> Self {
        self.takes = takes;
        self
    }

    /// While `stays` the field gives nothing when it loses the keyboard: a press on the choices under it.
    pub(crate) fn stays(mut self, stays: bool) -> Self {
        self.stays = stays;
        self
    }

    /// Whether the area shows a refusal of the text itself; else the field shows it under it.
    pub(crate) fn said(mut self, said: bool) -> Self {
        self.said = said;
        self
    }

    /// The text the field shows, for a look that grows with it.
    pub(crate) fn text<'s>(&'s self, shell: &'s ShellModel) -> &'s str {
        shell.typed_in(&self.field).map_or(self.value, |t| &t.text)
    }

    /// Draws the field; `place` gives it its look and puts it where it stands. A field opened in place takes the
    /// keyboard as it opens, and again when it comes back on screen with its text.
    pub(crate) fn show(
        self,
        ui: &mut Ui,
        shell: &ShellModel,
        events: &mut Vec<Event>,
        place: impl FnOnce(&mut Ui, TextEdit<'_>) -> Response,
    ) -> Response {
        let ctx = ui.ctx().clone();
        let id = field_id(&self.field);
        let held = shell.typed_in(&self.field);
        let refused = held.and_then(|t| t.refused.clone());
        let in_place = self.field.cancel().is_some();
        let frame = ctx.cumulative_frame_nr();
        let last = id.with("last");
        let was = ctx.data(|d| d.get_temp::<(u64, usize)>(last));
        let opened = in_place && was.is_none_or(|(at, _)| at + 1 < frame);
        let takes =
            self.takes || self.start.is_some() || (opened && (held.is_none() || !ctx.text_edit_focused()));
        // It has the keyboard before it reads this frame's input, so that a key pressed in the frame it opens is its.
        if takes {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        let started = self.start.is_some();
        let mut text = (self.start)
            .or_else(|| held.map(|t| t.text.clone()))
            .unwrap_or_else(|| self.value.to_owned());
        // A cell or a name opened on its own text has it selected, so that what is typed replaces it; one opened by a typed
        // character has the caret behind it; one back on screen keeps the caret where it was.
        if opened && held.is_none() && self.field.opens_selected() && !text.is_empty() {
            crate::tool_view::focus_selected(&ctx, id, &text);
        } else if started || (opened && held.is_some_and(|t| was.is_none_or(|(_, len)| len != t.text.len())))
        {
            let mut state = TextEditState::load(&ctx, id).unwrap_or_default();
            let end = CCursor::new(text.chars().count());
            state.cursor.set_char_range(Some(CCursorRange::one(end)));
            state.store(&ctx, id);
        }
        let key = |key| ctx.input(|i| i.key_pressed(key));
        let (edit, ends) = match lines_of(&self.field) {
            Lines::One => (TextEdit::singleline(&mut text), false),
            Lines::ShiftEnter => {
                let ends = ctx.memory(|m| m.has_focus(id)) && enter_alone(&ctx);
                let new_line = egui::KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter);
                let edit = TextEdit::multiline(&mut text)
                    .desired_rows(1)
                    .return_key(new_line);
                (edit, ends)
            }
            Lines::Enter => (TextEdit::multiline(&mut text), false),
        };
        let response = place(ui, edit.id(id));
        if ends {
            response.surrender_focus();
        }
        // Every focusable node has a name (ADR-0014 amendment 2), given after `place`: naming the field by the caption
        // beside it (`labelled_by`) takes the node's own name off it.
        ctx.accesskit_node_builder(response.id, |n| n.set_label(self.name));
        // A refused text's field stays drawn without the keyboard, whose Escape is not its own then.
        let has_keyboard = response.has_focus() || response.lost_focus();
        ctx.data_mut(|d| {
            d.insert_temp(last, (frame, text.len()));
            if in_place && (refused.is_none() || has_keyboard) {
                d.insert_temp(in_place_key(), frame);
            }
        });
        if let Some(why) = refused.as_deref().filter(|_| !self.said) {
            ctx.accesskit_node_builder(response.id, |n| n.set_description(why));
            let tip = egui::containers::Tooltip::for_widget(&response);
            crate::components::show_tip(&ctx, tip, why);
        }
        let changed = response.changed() || started;
        if changed {
            events.push(Event::Typing(Typing(Did::Typed {
                field: self.field.clone(),
                text: text.clone(),
                name: self.name.to_owned(),
            })));
        }
        if (held.is_some() || changed) && ui.is_rect_visible(response.rect) {
            ctx.data_mut(|d| d.insert_temp(drawn_key(id), frame));
        }
        let tab = tab_of(&ctx, id, &response, frame);
        let enter = key(Key::Enter) || ends;
        // An Enter in the frame the field took the keyboard in ends it too: egui counts no lost focus for a field that
        // had none at the frame's start.
        let left = response.lost_focus() || ends || (takes && enter && !response.has_focus());
        // Escape discards: the shell's, where it holds the text ([`crate::app`] sends it `ui.dismiss`), and the
        // field's own while nothing was typed in it.
        if key(Key::Escape) || (response.lost_focus() && crate::focus::escape_pressed(&ctx)) {
            if held.is_none() && (in_place || (changed && !self.field.takes_at_escape())) {
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                events.push(Event::Typing(Typing(Did::Dropped { field: self.field })));
            }
            return response;
        }
        if !left || self.stays {
            return response;
        }
        let by = match tab {
            _ if enter => LeftBy::Enter,
            Some(true) => LeftBy::BackTab,
            Some(false) => LeftBy::Tab,
            None => LeftBy::Click,
        };
        let typed = held.is_some() || changed;
        let empty = self.field.keeps_when_empty() && text.trim().is_empty();
        // A place that keeps what it refused shows it as its value (the wizard, the Drive card): it is not taken by that.
        let kept = refused.is_none() && !self.field.area_follows() && self.field.given(&text) == self.value;
        let same = empty || kept;
        let gives = match (in_place, by) {
            // A click elsewhere with the text as it was refused leaves the field open: the click may be on what the
            // refusal proposes. A script's text (`props.set`) was refused where nobody typed it: its area says so.
            (true, LeftBy::Click)
                if (refused.is_some() || (self.said && self.field.area_follows())) && !changed =>
            {
                return response;
            }
            (true, LeftBy::Click) => typed && !same,
            (true, _) => !empty,
            // Enter in one language closes the list of languages, which its action does.
            (false, LeftBy::Enter) if matches!(self.field, Field::PropertyLanguage { .. }) => true,
            (false, _) => !same,
        };
        if gives {
            // Refused, it is still open in the next frame and takes the keyboard again.
            ctx.data_mut(|d| d.remove::<(u64, usize)>(last));
            events.push(Event::Typing(Typing(Did::Left {
                field: self.field,
                text,
                by,
            })));
        } else if typed || in_place {
            events.push(Event::Typing(Typing(Did::Dropped { field: self.field })));
        }
        response
    }
}

/// Whether Enter was pressed without Shift.
fn enter_alone(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|e| {
            matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift)
        })
    })
}

/// The Tab that leaves the field `id`, `Some(true)` with Shift: egui moves the keyboard a frame after the key.
fn tab_of(ctx: &egui::Context, id: Id, response: &Response, frame: u64) -> Option<bool> {
    let slot = id.with("tab");
    let pressed = ctx.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Key {
                key: Key::Tab,
                pressed: true,
                modifiers,
                ..
            } => Some(modifiers.shift),
            _ => None,
        })
    });
    if let Some(back) = pressed.filter(|_| response.has_focus() || response.lost_focus()) {
        ctx.data_mut(|d| d.insert_temp(slot, (back, frame)));
    }
    ctx.data(|d| d.get_temp::<(bool, u64)>(slot))
        .filter(|(_, at)| at + 1 >= frame)
        .map(|(back, _)| back)
}

/// The reader of a number field's text, to millionths of what the field counts in.
pub(crate) type Reader = fn(&str, Option<bool>) -> Result<i128, TypedRefusal>;

/// What a number field may hold and how fast a drag moves it.
pub(crate) struct NumberLook<'a> {
    /// The value's step for each point of a drag.
    pub(crate) speed: f64,
    /// The least and the most.
    pub(crate) range: std::ops::RangeInclusive<f64>,
    /// What an empty field says: the values differ.
    pub(crate) varies: &'a str,
    /// The reader of what is typed in it, which the arrow keys step from.
    pub(crate) read: Reader,
}

/// A number that is typed in as a typed field, or dragged: a drag gives the number at its end, never per frame. `None`
/// is a value that differs among what is selected, typed over for all.
pub(crate) fn number_field(
    ui: &mut Ui,
    shell: &ShellModel,
    events: &mut Vec<Event>,
    (field, name): (Field, &str),
    value: Option<f64>,
    look: NumberLook<'_>,
) {
    let id = field_id(&field);
    let size = ui.spacing().interact_size;
    let Some(value) = value else {
        TypedField::new(field, name, "").show(ui, shell, events, |ui, e| {
            ui.add(e.desired_width(2.0 * size.x).hint_text(look.varies))
        });
        return;
    };
    // What the field shows is what it reads back: a number in the window's decimal mark.
    let comma = ew_viewmodel::strings::LengthOf::Library.comma();
    let shown = number_text(value, comma);
    ui.push_id(id, |ui| {
        let drag = ui.next_auto_id();
        // The number the keyboard reached, or a click opened, is a text field.
        if ui.memory(|m| m.has_focus(drag)) {
            crate::tool_view::focus_selected(ui.ctx(), id, &shown);
        }
        if ui.memory(|m| m.has_focus(id)) || shell.typed_in(&field).is_some() {
            let steps = ui.input_mut(|i| {
                i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as f64
                    - i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as f64
            });
            // A text the reader refuses (a number that reads two ways) is not stepped: it stays as typed, to be refused
            // in words where it is given.
            let typed = shell.typed_in(&field).map_or(shown.as_str(), |t| &t.text).trim();
            let from = match typed {
                "" => Some(value),
                typed => ((look.read)(typed, Some(comma)).ok()).map(|millionths| millionths as f64 / 1e6),
            };
            let stepped = from.filter(|_| steps != 0.0).map(|from| {
                let now = (from + steps * look.speed).clamp(*look.range.start(), *look.range.end());
                number_text(now, comma)
            });
            TypedField::new(field, name, &shown)
                .started(stepped)
                .show(ui, shell, events, |ui, e| {
                    ui.add(e.desired_width(size.x).min_size(size))
                });
            return;
        }
        // While it is dragged the number is the pointer's, not a text: it is the window's until the drag ends.
        let dragged = id.with("dragged");
        let mut v = ui.data(|d| d.get_temp::<f64>(dragged)).unwrap_or(value);
        let response = ui.add(
            DragValue::new(&mut v)
                .speed(look.speed)
                .range(look.range)
                .update_while_editing(false)
                .custom_formatter(|v, _| number_text(v, comma)),
        );
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::drag_value(ui.is_enabled(), v);
            info.label = Some(name.to_owned());
            info
        });
        if response.dragged() {
            ui.data_mut(|d| d.insert_temp(dragged, v));
            return;
        }
        ui.data_mut(|d| d.remove::<f64>(dragged));
        if (response.drag_stopped() || response.changed()) && v != value {
            events.push(Event::Typing(Typing(Did::Left {
                field,
                text: number_text(v, comma),
                by: LeftBy::Click,
            })));
        }
    });
}

/// `v` as its field shows it: to a nanometre of a millimetre, no noughts after it, `comma` the decimal mark.
fn number_text(v: f64, comma: bool) -> String {
    let text = ((v * 1e6).round() / 1e6).to_string();
    if comma { text.replace('.', ",") } else { text }
}

/// A field whose every keystroke the shell takes (a sheet, a form, a dialog, a tool's measure): the caller sends `text`
/// where the response says that it changed. `place` gives it its look and puts it where it stands.
#[must_use]
pub(crate) fn kept_field(
    ui: &mut Ui,
    text: &mut String,
    place: impl FnOnce(&mut Ui, TextEdit<'_>) -> Response,
) -> Response {
    place(ui, TextEdit::singleline(text))
}

/// A field of text that is only looked for or shown by (a filter, a search, a tool's next name), which no project holds.
pub(crate) fn view_field(
    ui: &mut Ui,
    text: &mut String,
    place: impl FnOnce(&mut Ui, TextEdit<'_>) -> Response,
) -> Response {
    place(ui, TextEdit::singleline(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect, Vec2};
    use ew_viewmodel::shell::{Mode, ShellConfig};

    /// A field drawn frame by frame, what is typed in it held by a shell of its own.
    struct Drawn {
        ctx: egui::Context,
        shell: ShellModel,
        n: usize,
        /// What the field gave.
        given: Vec<String>,
    }

    impl Drawn {
        fn new() -> Drawn {
            let config = ShellConfig::in_dir(std::path::Path::new("no-such-folder"), "0.0.0-test");
            Drawn {
                ctx: egui::Context::default(),
                shell: ShellModel::new(Mode::Gui, config),
                n: 0,
                given: Vec::new(),
            }
        }

        fn frame(&mut self, input: Vec<egui::Event>, field: &dyn Fn(&mut Ui, &ShellModel, &mut Vec<Event>)) {
            let input = egui::RawInput {
                events: input,
                time: Some(self.n as f64 / 60.0),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                ..Default::default()
            };
            self.n += 1;
            let mut events = Vec::new();
            let mut output = self.ctx.run_ui(input, |ui| field(ui, &self.shell, &mut events));
            output.textures_delta.clear();
            for event in events {
                match event {
                    Event::Typing(Typing(Did::Typed { field, text, name })) => {
                        self.shell.type_text(field, &text, &name);
                    }
                    Event::Typing(Typing(Did::Left { text, .. })) => self.given.push(text),
                    other => panic!("{other:?}"),
                }
            }
        }
    }

    /// A slow drag of one point per frame moves a number (egui keeps the precise value between frames), and the number
    /// is given once, at the drag's end. The arrow keys step what is typed as the field reads it; a number that reads
    /// two ways stays as typed.
    #[test]
    fn a_slow_drag_of_a_number_moves_it_and_gives_it_once_at_its_end() {
        let mut d = Drawn::new();
        let number = |ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>| {
            let field = Field::DrawingNumber {
                row: "x".to_owned(),
                of: String::new(),
                own: false,
            };
            let look = NumberLook {
                speed: 0.5,
                range: -100.0..=100.0,
                varies: "",
                read: ew_viewmodel::ew_api::output::read_mm,
            };
            number_field(ui, shell, events, (field, "x"), Some(0.0), look);
        };
        let start = Pos2::new(20.0, 16.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        d.frame(vec![egui::Event::PointerMoved(start)], &number);
        d.frame(vec![button(start, true)], &number);
        for i in 1..=40 {
            let at = start + Vec2::new(i as f32, 0.0);
            d.frame(vec![egui::Event::PointerMoved(at)], &number);
        }
        assert!(d.given.is_empty(), "nothing is given while the drag lasts");
        d.frame(vec![button(start + Vec2::new(40.0, 0.0), false)], &number);
        assert_eq!(d.given.len(), 1);
        let value: f64 = d.given[0].parse().expect("a number");
        assert!(value >= 10.0, "a slow drag stalls: {value}");

        let field = Field::DrawingNumber {
            row: "x".to_owned(),
            of: String::new(),
            own: false,
        };
        let up = || egui::Event::Key {
            key: Key::ArrowUp,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for (typed, stepped) in [
            ("2", "2.5"),
            ("1.5 cm", "15.5"),
            ("1,500", "1,500"),
            ("1e2", "1e2"),
        ] {
            d.shell.type_text(field.clone(), typed, "x");
            d.frame(vec![up()], &number);
            let held = d.shell.typed_in(&field).map(|t| t.text.as_str());
            assert_eq!(held, Some(stepped), "{typed}");
        }
    }

    /// In a drawing's text Shift+Enter starts a new line and Enter alone gives the text with it.
    #[test]
    fn shift_enter_breaks_a_texts_line_and_enter_gives_it() {
        let mut d = Drawn::new();
        let field = Field::DrawingLines {
            row: "text".to_owned(),
            of: String::new(),
            own: false,
        };
        let text = |ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>| {
            TypedField::new(field.clone(), "Text", "A")
                .show(ui, shell, events, |ui, e| ui.add(e.desired_width(200.0)));
        };
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        d.ctx.memory_mut(|m| m.request_focus(field_id(&field)));
        d.frame(Vec::new(), &text);
        d.frame(vec![key(Key::End, Modifiers::NONE)], &text);
        d.frame(vec![key(Key::Enter, Modifiers::SHIFT)], &text);
        d.frame(vec![egui::Event::Text("B".into())], &text);
        assert!(d.given.is_empty(), "nothing is given while typing");
        d.frame(vec![key(Key::Enter, Modifiers::NONE)], &text);
        assert_eq!(d.given, ["A\nB"]);
    }
}
