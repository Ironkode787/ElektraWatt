// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text a person types, held by the shell from its first changed character until its field's own action takes it
//! (doc 16 §4.9.1): [`Field`] says where a text belongs and which action takes it, [`Typed`] is the one text held
//! ([`Frame::typed`]), and [`Whole::give_typed`] gives it before any action that does not leave it held
//! ([`crate::actions::ActionMeta::keeps_typed`]).

use ew_api::output::{NavKind, Uuid};
use serde_json::{Map, Value, json};

use super::whole::Whole;
use super::{Frame, Mode, Outcome, flag};
use crate::actions;
use crate::key;
use crate::notifications::{Note, NoteTone};
use crate::properties::ChoiceKind;
use crate::strings;

/// How a person left a typed field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LeftBy {
    /// Enter.
    Enter,
    /// Tab.
    Tab,
    /// Shift+Tab.
    BackTab,
    /// A click elsewhere, or the keyboard taken from it.
    Click,
}

/// A navigator's kind as its word in a session record's line.
mod kind_word {
    use ew_api::output::NavKind;
    use serde::{Deserialize as _, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(kind: &NavKind, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(kind.word())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<NavKind, D::Error> {
        let word = String::deserialize(d)?;
        NavKind::from_word(&word).ok_or_else(|| serde::de::Error::custom("no navigator's word"))
    }
}

/// [`Field`] and [`FieldKind`], one variant of each per kind of typed field, from one list.
macro_rules! fields {
    ($($(#[$doc:meta])* $name:ident $({ $($(#[$at:meta])* $member:ident: $ty:ty),* $(,)? })?),* $(,)?) => {
        /// A typed field and where its text belongs: the row, the column, the record it was typed for, never the
        /// cursor, so that the text is given where it was typed after the cursor moved on.
        #[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
        #[serde(tag = "field", rename_all = "snake_case")]
        pub enum Field {
            $($(#[$doc])* $name $({ $($(#[$at])* $member: $ty),* })?),*
        }

        /// The kinds of typed field, a [`Field`] without its place.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
        pub enum FieldKind {
            $($(#[$doc])* $name),*
        }

        impl FieldKind {
            /// Every kind, in the order of [`Field`].
            pub const ALL: &'static [FieldKind] = &[$(FieldKind::$name),*];
        }

        impl Field {
            /// The field's kind.
            pub fn kind(&self) -> FieldKind {
                match self {
                    $(Field::$name { .. } => FieldKind::$name),*
                }
            }
        }
    };
}

fields! {
    /// A cell of a navigator's table.
    TableCell {
        /// The navigator.
        #[serde(with = "kind_word")]
        kind: NavKind,
        /// The row's key.
        row: String,
        /// The column's key.
        column: String,
    },
    /// A row of Properties.
    Property {
        /// The records the sheet is for.
        of: Vec<Uuid>,
        /// The row's key.
        row: String,
    },
    /// A row of Properties in one language, or in none (`language` absent: the neutral text).
    PropertyLanguage {
        /// The records the sheet is for.
        of: Vec<Uuid>,
        /// The row's key.
        row: String,
        /// The language.
        language: Option<String>,
    },
    /// A row's name in a navigator (F2).
    RowName {
        /// The navigator.
        #[serde(with = "kind_word")]
        kind: NavKind,
        /// The row's key.
        row: String,
    },
    /// A fact in the header of a station's view (`plc.rack_fact`'s word).
    RackFact {
        /// `positions`, `order_code_1` or `order_code_2`.
        fact: String,
    },
    /// A tag in a station's view, or its PLC's name.
    RackName {
        /// The device, or the PLC.
        device: Uuid,
    },
    /// A channel's cell in a station's view or the PLC grid.
    RackChannel {
        /// The channel.
        channel: Uuid,
        /// `symbol` or `function_text`.
        column: String,
    },
    /// The part of a valve terminal's position.
    RackPart {
        /// The module it is on.
        module: Uuid,
        /// The position on it.
        position: u32,
    },
    /// The value of a macro's variable in its card.
    MacroValue {
        /// The variable.
        name: String,
    },
    /// A text of the Drive card.
    DriveText {
        /// `function`, `cycles` or `load`.
        name: String,
    },
    /// Saved as of an EPLAN report's column map.
    MapSource,
    /// Saved as of the set of a table being read into Parts.
    SetSource,
    /// The name of a pin of the part in Parts.
    PinName {
        /// The pin.
        pin: u32,
    },
    /// The voltage a pin of the part in Parts gives.
    PinGives {
        /// The pin.
        pin: u32,
    },
    /// A one-line text of a drawing's Properties.
    DrawingText {
        /// The row's key.
        row: String,
        /// What is selected on the drawing, as its rows name it.
        of: String,
        /// Whether the row is the drawing's own (`parts.field`), not its selection's.
        own: bool,
    },
    /// A text of a drawing's Properties that may hold line breaks.
    DrawingLines {
        /// The row's key.
        row: String,
        /// What is selected on the drawing, as its rows name it.
        of: String,
        /// Whether the row is the drawing's own (`parts.field`), not its selection's.
        own: bool,
    },
    /// A number of a drawing's Properties.
    DrawingNumber {
        /// The row's key.
        row: String,
        /// What is selected on the drawing, as its rows name it.
        of: String,
        /// Whether the row is the drawing's own (`parts.field`), not its selection's.
        own: bool,
    },
    /// A text typed at a place of a drawing.
    DrawnText {
        /// The place, in nanometres from the drawing's insertion point.
        x_nm: i64,
        /// The place, in nanometres from the drawing's insertion point.
        y_nm: i64,
    },
    /// A template's name in Templates.
    TemplateName {
        /// The template's place in the list, from 1.
        index: usize,
    },
    /// A text style's height in Text styles.
    StyleHeight {
        /// The style.
        style: String,
    },
    /// A field of the Wire marker tool.
    MarkerField {
        /// `csa` or `colours`.
        name: String,
    },
    /// A field of the Structure box tool.
    BoxField {
        /// `caption` or `location`.
        name: String,
    },
    /// A duct's size on the card of Draw duct.
    DrawSize {
        /// `width` or `height`.
        name: String,
    },
    /// The name the interruption point tool gives its next point.
    LinkName,
    /// The count of a valve terminal's positions while it hangs on the pointer.
    Positions,
    /// A text of the company standard's wizard.
    WizardText {
        /// The wizard's field.
        name: String,
    },
    /// A colour's code in the wizard's table.
    WizardColour {
        /// The row.
        row: usize,
    },
}

/// What takes a field's text: its action, the place it acts on and the parameter that holds the text.
struct Taker {
    action: &'static str,
    at: Value,
    text: String,
}

impl Field {
    /// The one place that says which action takes which field.
    fn taker(&self) -> Taker {
        let taker = |action: &'static str, at: Value, text: &str| Taker {
            action,
            at,
            text: text.to_owned(),
        };
        match self {
            Field::TableCell { kind, row, column } => taker(
                "table.commit",
                json!({ "kind": kind.word(), "row": row, "column": column }),
                "text",
            ),
            Field::Property { row, .. } => taker("props.commit", json!({ "row": row }), "text"),
            Field::PropertyLanguage { row, language, .. } => {
                let mut at = json!({ "row": row });
                if let Some(language) = language {
                    at["lang"] = json!(language);
                }
                taker("props.mltext", at, "text")
            }
            Field::RowName { kind, row } => taker(
                "navigator.rename",
                json!({ "kind": kind.word(), "row": row }),
                "text",
            ),
            Field::RackFact { fact } => taker("plc.rack_fact", json!({ "fact": fact }), "text"),
            Field::RackName { device } => {
                taker("plc.rack_rename", json!({ "device": device.to_string() }), "text")
            }
            Field::RackChannel { channel, column } => taker(
                "plc.rack_channel",
                json!({ "channel": channel.to_string(), "column": column }),
                "text",
            ),
            Field::RackPart { module, position } => taker(
                "plc.rack_cell",
                json!({ "module": module.to_string(), "position": position }),
                "text",
            ),
            Field::MacroValue { name } => taker("macros.value", json!({ "name": name }), "value"),
            Field::DriveText { name } => taker("fluid.drive_set", json!({}), name),
            Field::MapSource | Field::SetSource => taker("parts.map", json!({}), "source"),
            Field::PinName { pin } => taker("part.pin", json!({ "pin": pin }), "name"),
            Field::PinGives { pin } => taker("part.pin", json!({ "pin": pin }), "gives"),
            Field::DrawingText { row, own, .. }
            | Field::DrawingLines { row, own, .. }
            | Field::DrawingNumber { row, own, .. } => {
                if *own {
                    taker(
                        "parts.field",
                        json!({ "field": format!("symbol.{row}") }),
                        "value",
                    )
                } else {
                    taker("symbol.prop", json!({ "key": row }), "value")
                }
            }
            Field::DrawnText { x_nm, y_nm } => taker(
                "symbol.draw",
                json!({ "tool": "text", "x": *x_nm as f64 / 1e6, "y": *y_nm as f64 / 1e6 }),
                "text",
            ),
            Field::TemplateName { index } => taker("templates.rename", json!({ "index": index }), "name"),
            Field::StyleHeight { style } => taker("text_styles.set", json!({ "style": style }), "height"),
            Field::MarkerField { name } => taker("marker.fields", json!({}), name),
            Field::BoxField { name } => taker("structure_box.fields", json!({}), name),
            Field::DrawSize { name } => taker("layout.draw_options", json!({}), name),
            Field::LinkName => taker("ip.name", json!({}), "text"),
            Field::Positions => taker("fluid.positions", json!({}), "text"),
            // The logo's file goes by the action whose parameter says that it is a path, as Browse… sends it.
            Field::WizardText { name } if name == crate::wizard::LOGO_FIELD => {
                taker("wizard.logo", json!({}), "path")
            }
            Field::WizardText { name } => taker("wizard.set", json!({ "field": name }), "value"),
            Field::WizardColour { row } => taker("wizard.set_colour_row", json!({ "row": row }), "colour"),
        }
    }

    /// The field's own action with `text`; `left` adds how it was left (Enter goes down, Tab goes on).
    pub fn take(&self, text: &str, left: Option<LeftBy>) -> (&'static str, Value) {
        let Taker {
            action,
            at,
            text: member,
        } = self.taker();
        let mut params = at;
        params[member.as_str()] = json!(self.given(text));
        match (self, left) {
            (Field::TableCell { .. } | Field::RackPart { .. }, Some(LeftBy::Enter)) => {
                params["down"] = json!(true);
            }
            (Field::RackChannel { .. }, Some(LeftBy::Tab)) => params["next"] = json!(true),
            // Enter says the value is meant, also one on show that nobody typed.
            (Field::Property { .. }, Some(LeftBy::Enter)) => params["confirm"] = json!(true),
            (Field::Property { .. }, Some(LeftBy::Tab)) => params["step"] = json!(1),
            (Field::Property { .. }, Some(LeftBy::BackTab)) => params["step"] = json!(-1),
            _ => {}
        }
        (action, params)
    }

    /// Whether the text is a file's or a folder's path.
    pub fn holds_path(&self) -> bool {
        let Taker { action, text, .. } = self.taker();
        actions::find(action).is_some_and(|a| a.takes_path(&text))
    }

    /// Its action that closes it without the text, where it is opened in place; `None` for a field that always shows.
    pub fn cancel(&self) -> Option<(&'static str, Value)> {
        match self {
            Field::TableCell { kind, .. } => {
                Some(("table.commit", json!({ "kind": kind.word(), "cancel": true })))
            }
            Field::Property { .. } => Some(("props.cancel", json!({}))),
            Field::RowName { kind, .. } => {
                Some(("navigator.rename", json!({ "kind": kind.word(), "cancel": true })))
            }
            Field::RackFact { fact } => Some(("plc.rack_fact", json!({ "fact": fact, "cancel": true }))),
            Field::RackName { .. } => Some(("plc.rack_rename", json!({ "cancel": true }))),
            Field::RackChannel { .. } => Some(("plc.rack_channel", json!({ "cancel": true }))),
            Field::RackPart { .. } => Some(("plc.rack_cell", json!({ "cancel": true }))),
            Field::TemplateName { index } => {
                Some(("templates.rename", json!({ "index": index, "cancel": true })))
            }
            Field::PropertyLanguage { .. }
            | Field::MacroValue { .. }
            | Field::DriveText { .. }
            | Field::MapSource
            | Field::SetSource
            | Field::PinName { .. }
            | Field::PinGives { .. }
            | Field::DrawingText { .. }
            | Field::DrawingLines { .. }
            | Field::DrawingNumber { .. }
            | Field::DrawnText { .. }
            | Field::StyleHeight { .. }
            | Field::MarkerField { .. }
            | Field::BoxField { .. }
            | Field::DrawSize { .. }
            | Field::LinkName
            | Field::Positions
            | Field::WizardText { .. }
            | Field::WizardColour { .. } => None,
        }
    }

    /// Whether `action` with `params` is the field's own: it takes the field's text or closes the field, so it settles
    /// what is held itself. A call of the same action that sets something else (the Sensors of the Drive card while its
    /// Function is typed) or acts on another place is not.
    fn is_own(&self, action: &str, params: &Map<String, Value>) -> bool {
        let Taker {
            action: own,
            at,
            text,
        } = self.taker();
        if action != own {
            return match self {
                // A choice from the list under the field takes its text; `props.cancel` closes it.
                Field::Property { .. } => {
                    action == "props.cancel" || (action == "props.choose" && !params.contains_key("step"))
                }
                Field::PropertyLanguage { .. } => action == "props.choose" && !params.contains_key("step"),
                _ => false,
            };
        }
        let here = at
            .as_object()
            .into_iter()
            .flatten()
            .all(|(name, value)| params.get(name).is_none_or(|p| p == value));
        // The table's and Properties' commit take the text of the open field where the call names none.
        let takes = params.contains_key(&text)
            || matches!(self, Field::TableCell { .. } | Field::Property { .. })
            || flag(params, "cancel");
        here && takes
    }

    /// Whether the field takes its text at Escape, which leaves it (the wizard's fields, doc 16 §6.3); every other
    /// field's Escape discards it.
    pub fn takes_at_escape(&self) -> bool {
        matches!(self, Field::WizardText { .. } | Field::WizardColour { .. })
    }

    /// Whether the field stands in a dialog or on a card over the window: its Escape goes before the dialog's.
    fn over_the_window(&self) -> bool {
        matches!(
            self,
            Field::TemplateName { .. } | Field::StyleHeight { .. } | Field::MapSource
        )
    }

    /// Whether the field emptied keeps what it had (a pin its name, a drawing's text its words) or gives nothing (a
    /// text for a drawing).
    pub fn keeps_when_empty(&self) -> bool {
        matches!(
            self,
            Field::PinName { .. } | Field::DrawnText { .. } | Field::DrawingLines { .. }
        )
    }

    /// Whether the field's area follows each keystroke and holds what is typed as well (a table's cell, Properties' list
    /// of choices).
    pub fn area_follows(&self) -> bool {
        matches!(self, Field::TableCell { .. } | Field::Property { .. })
    }

    /// What the field gives of `text`: without the blanks around it, where they mean nothing.
    pub fn given<'t>(&self, text: &'t str) -> &'t str {
        match self {
            Field::MacroValue { .. }
            | Field::DriveText { .. }
            | Field::MapSource
            | Field::SetSource
            | Field::PinGives { .. }
            | Field::StyleHeight { .. }
            | Field::MarkerField { .. }
            | Field::BoxField { .. }
            | Field::DrawSize { .. }
            | Field::DrawingNumber { .. }
            | Field::LinkName
            | Field::Positions => text.trim(),
            Field::TableCell { .. }
            | Field::Property { .. }
            | Field::PropertyLanguage { .. }
            | Field::RowName { .. }
            | Field::RackFact { .. }
            | Field::RackName { .. }
            | Field::RackChannel { .. }
            | Field::RackPart { .. }
            | Field::PinName { .. }
            | Field::DrawingText { .. }
            | Field::DrawingLines { .. }
            | Field::DrawnText { .. }
            | Field::TemplateName { .. }
            | Field::WizardText { .. }
            | Field::WizardColour { .. } => text,
        }
    }
}

/// The text typed in a field and not yet taken by its action.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Typed {
    /// Where it belongs.
    pub field: Field,
    /// The text as typed.
    pub text: String,
    /// The name the field is announced by.
    pub name: String,
    /// Why its action did not take it; it is not given again until it changes or the person leaves the field.
    pub refused: Option<String>,
    /// Whether the refusal has been said: under the field, or in a toast where the field was not on screen.
    said: bool,
}

impl Typed {
    /// `text`, typed in `field` announced as `name`.
    fn new(field: Field, text: &str, name: &str) -> Typed {
        Typed {
            field,
            text: text.to_owned(),
            name: name.to_owned(),
            refused: None,
            said: false,
        }
    }

    /// The words of its refusal: the field's name, the text and why; `None` while it is not refused.
    fn not_taken(&self) -> Option<String> {
        let why = self.refused.as_deref()?;
        Some(strings::format(
            key!("typed-not-taken"),
            &[&self.name, &self.text, why],
        ))
    }
}

impl Frame {
    /// The text held of what a person typed.
    pub fn typed(&self) -> Option<&Typed> {
        self.typed.as_ref()
    }

    /// The text held for `field`, which the field draws in place of its value.
    pub fn typed_in(&self, field: &Field) -> Option<&Typed> {
        self.typed.as_ref().filter(|t| t.field == *field)
    }

    /// Says a refusal nobody has read yet in a toast that names the field and quotes the text (T5); whether there was
    /// one.
    fn say_not_taken(&mut self) -> bool {
        if let Some(typed) = self.typed.as_mut().filter(|t| !t.said)
            && let Some(words) = typed.not_taken()
        {
            typed.said = true;
            self.notes
                .push(Note::new("typed", words).toned(NoteTone::Warning));
            return true;
        }
        false
    }

    /// The window's word, once a frame, whether it drew the field of the held text (`drawn`): a refusal stands under the
    /// field where it was drawn, and is said in a toast where it was not. Whether it was said now.
    pub fn typed_drawn(&mut self, drawn: bool) -> bool {
        if drawn && let Some(typed) = self.typed.as_mut().filter(|t| t.refused.is_some()) {
            typed.said = true;
        }
        !drawn && self.say_not_taken()
    }

    /// The refused text for the way out that stops at it (W4), which says it: the field's name, the text and why.
    pub(super) fn refused_text(&mut self) -> Option<[String; 3]> {
        let typed = self.typed.as_mut()?;
        let why = typed.refused.clone()?;
        typed.said = true;
        Some([typed.name.clone(), typed.text.clone(), why])
    }

    /// Whether `action` was refused the held text just now: the window says it at the field or in the field's toast
    /// ([`Frame::typed_drawn`]), so no banner says it too.
    pub(super) fn says_typed(&self, action: Option<&str>) -> bool {
        self.mode == Mode::Gui
            && self
                .typed
                .as_ref()
                .is_some_and(|t| t.refused.is_some() && !t.said && action == Some(t.field.taker().action))
    }
}

impl Whole {
    /// Holds `text`, typed in `field` announced as `name`: the one way a text becomes held. Where the field's area
    /// follows each keystroke (a table's cell, Properties' list of choices) it hears it here.
    pub fn type_text(&mut self, field: Field, text: &str, name: &str) {
        // Another field typed in with no action between (two fields of one card): the first gives its text, and one it
        // could not give is said before it goes.
        if self.typed.as_ref().is_some_and(|t| t.field != field) {
            self.give_typed();
            self.say_not_taken();
        }
        match &field {
            Field::TableCell { kind, row, column } => self.cell_typed(*kind, row, column, text),
            Field::Property { row, .. } => {
                self.property_typed(row, text);
            }
            _ => {}
        }
        self.hold_typed(field, text, name);
    }

    /// [`Whole::type_text`] once the field's area has the text (`table.input`, `props.input`).
    pub(super) fn hold_typed(&mut self, field: Field, text: &str, name: &str) {
        self.stopped_at = None;
        self.typed = Some(Typed::new(field, text, name));
    }

    /// Discards the text held for `field` and closes the field without it (Escape in it). A refusal nobody has read yet
    /// (a press on Close left the field and discards its text) is said first.
    pub fn drop_typed(&mut self, field: &Field) -> Outcome {
        if self.typed_in(field).is_some() {
            self.say_not_taken();
        }
        let refused = (self.typed.take_if(|t| t.field == *field)).is_some_and(|t| t.refused.is_some());
        if let Some((action, params)) = field.cancel() {
            return self.dispatch(action, &params);
        }
        // The place of these keeps the refused text too, and refuses what comes next by it: its value set again clears it.
        let value = match field {
            Field::Positions if refused => self.positions_card().map(|c| c.count.to_string()),
            Field::WizardText { name } if refused => self.wizard().map(|w| w.draft().get(name).to_owned()),
            _ => None,
        };
        match value {
            Some(value) => {
                let (action, params) = field.take(&value, None);
                self.dispatch(action, &params)
            }
            None => Outcome::Done,
        }
    }

    /// Escape while a text is held: the first one discards it, closes its field and does nothing more (T4), or, in the
    /// wizard, gives it. What lies over the window (a dialog, the command search, a popup) has its own Escape before a
    /// field under it. `None` where nothing is held or it is not its turn.
    pub(super) fn dismiss_typed(&mut self) -> Option<Outcome> {
        let typed = self.typed.as_ref()?;
        let (field, refused) = (typed.field.clone(), typed.refused.is_some());
        let covered = self.palette.is_some()
            || self.dialog.is_some()
            || self.notes.popup
            || self.history.changes.is_some()
            || self.tools.picker.is_some()
            || self.tools.chooser.is_some()
            || self.parts_map.is_some()
            || self.tools.junction_editor.is_some();
        if covered && !field.over_the_window() {
            return None;
        }
        if field.takes_at_escape() && !refused {
            self.give_typed();
            return Some(Outcome::Done);
        }
        Some(self.drop_typed(&field))
    }

    /// Gives the held text to its field's own action, as leaving the field does; one refused stays held and is not given
    /// again.
    pub fn give_typed(&mut self) {
        let Some(typed) = self.typed.as_ref().filter(|t| t.refused.is_none()) else {
            return;
        };
        let field = typed.field.clone();
        if field.keeps_when_empty() && typed.text.trim().is_empty() {
            self.typed = None;
            return;
        }
        let (action, params) = field.take(&typed.text, None);
        let why = if self.place_gone(&field) {
            Some(strings::sentence(strings::text(key!("props-gone"))))
        } else {
            let _ = self.dispatch(action, &params);
            // Still held and not refused: its action asks which of two readings is meant and has taken nothing.
            Some(strings::text(key!("typed-needs-choice")).to_owned())
        };
        if let Some(typed) = self.typed.as_mut().filter(|t| t.field == field) {
            typed.refused = typed.refused.take().or(why);
            typed.said = false;
        }
        // No window draws a field here, so the refusal is said at once.
        if self.mode == Mode::Headless {
            self.say_not_taken();
        }
    }

    /// Whether the record a text was typed for is not the one its field shows any more. A row that left a list answers
    /// for itself: its action finds it by its key.
    fn place_gone(&self, field: &Field) -> bool {
        match field {
            Field::Property { of, row } | Field::PropertyLanguage { of, row, .. } => {
                !self.shows_row_of(of, row)
            }
            _ => false,
        }
    }

    /// Whether the field asks which of the choices under it is meant, its text not taken yet.
    fn asks_choice(&self, field: &Field) -> bool {
        let (Field::Property { row, .. } | Field::PropertyLanguage { row, .. }) = field else {
            return false;
        };
        self.property_grid
            .choices
            .as_ref()
            .is_some_and(|c| c.row == *row && c.kind != ChoiceKind::Options)
    }
}

impl Whole {
    /// Before `action` with `params` runs: the held text is given, unless the action leaves it held or settles it itself
    /// (T2), and a way out that stopped starts over at any other action (W4). `false` where a way out does not run: the
    /// give asked a question of its own, which is answered first.
    pub(super) fn before_action(&mut self, action: &str, params: &Value) -> bool {
        let Some(meta) = actions::find(action).filter(|a| !a.keeps_typed) else {
            return true;
        };
        if self.owns_typed(action, params) {
            return true;
        }
        let dialog = self.dialog_gen;
        self.give_typed();
        if self.dispatch_depth == 0 {
            // What the give said is not what the action says ([`ShellModel::run_said`]).
            let newest = self.notes.entries().next().map(|n| n.serial);
            self.reported.before = newest;
            if self.stopped_at.is_some_and(|(stopped, _)| stopped != action) {
                self.stopped_at = None;
            }
        }
        !(meta.leaves_project && self.dialog.is_some() && self.dialog_gen != dialog)
    }

    /// Whether `action` with `params` is the held text's own ([`Field::is_own`]).
    pub(super) fn owns_typed(&self, action: &str, params: &Value) -> bool {
        let empty = Map::new();
        let params = params.as_object().unwrap_or(&empty);
        (self.typed.as_ref()).is_some_and(|t| t.field.is_own(action, params))
    }

    /// After the held text's own action ran with `params` to `outcome`: a text taken, or a field closed without it, is
    /// forgotten; a refused one is held again with the reason, and one its field asks about without.
    pub(super) fn settle_typed(&mut self, held: Typed, params: &Value, outcome: &Outcome) {
        let why = match outcome {
            Outcome::Done if self.asks_choice(&held.field) => None,
            Outcome::Done => return,
            // The sheet keeps a voltage the pin cannot give, marked with its reason, and judges it again with what the
            // pin carries (doc 07 §5.4): held here as well it would stay refused once that mended it.
            Outcome::Failed { .. } if matches!(held.field, Field::PinGives { .. }) => return,
            Outcome::Failed { message } => Some(strings::sentence(message)),
            Outcome::Refused { reason } => Some(strings::sentence_of(reason)),
        };
        if self.typed.is_some() {
            return;
        }
        let text = params.get(&held.field.taker().text).and_then(Value::as_str);
        self.typed = Some(Typed {
            text: text.map_or_else(|| held.text.clone(), str::to_owned),
            refused: why,
            // Headless the outcome says it, where a person's script gave the field's own action.
            said: self.mode == Mode::Headless,
            ..held
        });
    }
}
