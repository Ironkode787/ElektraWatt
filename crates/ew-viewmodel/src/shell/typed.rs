// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text a person types, held by the shell from its first changed character until its field's own action takes it
//! (doc 16 §4.9.1): [`Field`] says where a text belongs and which action takes it, [`Typed`] is a text held, one a field
//! ([`Frame::typed_in`]): those their fields refused, and last the one being typed, which [`Whole::give_typed`] gives
//! before any action that does not leave it held ([`crate::actions::ActionMeta::keeps_typed`]). No area keeps a copy.

use ew_api::output::{NavKind, Uuid};
use serde_json::{Map, Value, json};

use super::leave::Holder;
use super::whole::Whole;
use super::{Frame, Mode, Outcome, flag};
use crate::actions;
use crate::key;
use crate::notifications::{Note, NoteTone};
use crate::properties::ChoiceKind;
use crate::strings;
use crate::tools::{CanvasEvent, ToolOutput};
use ew_api::Text;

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
    /// How far a pin of the box being arranged stands along its edge.
    PinPlace {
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
            Field::PinPlace { pin } => taker("part.pin", json!({ "pin": pin }), "at"),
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

    /// Whether it stands in Parts, whose Save and Discard act on what it holds as on any change of the sheet.
    pub fn in_parts(&self) -> bool {
        matches!(
            self,
            Field::SetSource
                | Field::PinName { .. }
                | Field::PinGives { .. }
                | Field::PinPlace { .. }
                | Field::DrawingText { .. }
                | Field::DrawingLines { .. }
                | Field::DrawingNumber { .. }
                | Field::DrawnText { .. }
        )
    }

    /// Its action that closes it without the text, where it is opened in place; `None` for a field that always shows.
    pub fn cancel(&self) -> Option<(&'static str, Value)> {
        match self {
            Field::TableCell { .. }
            | Field::RowName { .. }
            | Field::RackFact { .. }
            | Field::RackName { .. }
            | Field::RackChannel { .. }
            | Field::RackPart { .. }
            | Field::TemplateName { .. } => {
                let Taker { action, at, .. } = self.taker();
                let mut params = at;
                params["cancel"] = json!(true);
                Some((action, params))
            }
            Field::Property { row, .. } => Some(("props.cancel", json!({ "row": row }))),
            Field::PropertyLanguage { .. }
            | Field::MacroValue { .. }
            | Field::DriveText { .. }
            | Field::MapSource
            | Field::SetSource
            | Field::PinName { .. }
            | Field::PinGives { .. }
            | Field::PinPlace { .. }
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
                Field::Property { row, .. } => {
                    (action == "props.cancel"
                        && params.get("row").is_none_or(|r| r.as_str() == Some(row.as_str())))
                        || (action == "props.choose" && !params.contains_key("step"))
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

    /// Whether the field opens with its text selected, so that what is typed replaces it: a cell, a value, a name (F2).
    pub fn opens_selected(&self) -> bool {
        self.area_follows() || matches!(self, Field::RowName { .. } | Field::TemplateName { .. })
    }

    /// What the field gives of `text`: without the blanks around it, where they mean nothing.
    pub fn given<'t>(&self, text: &'t str) -> &'t str {
        match self {
            Field::MacroValue { .. }
            | Field::DriveText { .. }
            | Field::MapSource
            | Field::SetSource
            | Field::PinGives { .. }
            | Field::PinPlace { .. }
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
    /// The surface it was typed on ([`Whole::surface_of`]).
    on: Option<String>,
}

impl Typed {
    /// The words of its refusal: the field's name, the text and why; `None` while it is not refused.
    fn not_taken(&self) -> Option<String> {
        let why = self.refused.as_deref()?;
        Some(if self.text.trim().is_empty() {
            strings::format(key!("typed-empty-not-taken"), &[&self.name, why])
        } else {
            strings::format(key!("typed-not-taken"), &[&self.name, &self.text, why])
        })
    }
}

impl Frame {
    /// Something was typed or chosen for the tool in hand, which a way out of the project stops at until the tool commits
    /// it or lets it go (doc 16 §4.9.2).
    pub(in crate::shell) fn tool_takes_typed(&mut self) {
        self.tool_typed = Some(self.tool_epoch);
    }

    /// The newest text held: the one being typed, else the last one refused.
    pub fn typed(&self) -> Option<&Typed> {
        self.typed.last()
    }

    /// The text being typed, which the next action gives.
    pub fn being_typed(&self) -> Option<&Typed> {
        self.typed().filter(|t| t.refused.is_none())
    }

    /// Whether a field of Parts holds a text, being typed or refused.
    pub(crate) fn parts_typed(&self) -> bool {
        self.typed.iter().any(|t| t.field.in_parts())
    }

    /// The texts their fields refused, the oldest first: each stands until the person changes or cancels it.
    pub fn texts_refused(&self) -> impl Iterator<Item = &Typed> {
        self.typed.iter().filter(|t| t.refused.is_some())
    }

    /// The texts not applied in words, each with its field and why; `None` while there is none.
    pub fn refused_words(&self) -> Option<String> {
        let words: Vec<String> = self.typed.iter().filter_map(Typed::not_taken).collect();
        (!words.is_empty()).then(|| words.join(" "))
    }

    /// Lets the texts of the fields `gone` names go: their field took another value, or its form was let go.
    pub(in crate::shell) fn forget_typed(&mut self, gone: impl Fn(&Field) -> bool) {
        self.typed.retain(|t| !gone(&t.field));
    }

    /// Says the refusals nobody has read yet in a toast that names each field and quotes its text (T5); whether there was
    /// one.
    fn say_not_taken(&mut self, drawn: &[Field]) -> bool {
        let mut words = Vec::new();
        for typed in &mut self.typed {
            if typed.refused.is_some() && !typed.said {
                typed.said = true;
                words.extend(typed.not_taken().filter(|_| !drawn.contains(&typed.field)));
            }
        }
        if words.is_empty() {
            return false;
        }
        self.notes
            .push(Note::new("typed", words.join(" ")).toned(NoteTone::Warning));
        true
    }

    /// The refused texts for the way out that stops at them (W4), which says them all.
    pub(super) fn say_refused(&mut self) -> Text {
        let words = self.refused_words().unwrap_or_default();
        self.typed
            .iter_mut()
            .filter(|t| t.refused.is_some())
            .for_each(|t| t.said = true);
        Text::bare(words)
    }

    /// Whether `action` was refused a held text just now: the window says it at the field or in the field's toast
    /// ([`Frame::typed_drawn`]), so no banner says it too.
    pub(super) fn says_typed(&self, action: Option<&str>) -> bool {
        self.mode == Mode::Gui
            && (self.texts_refused()).any(|t| !t.said && action == Some(t.field.taker().action))
    }
}

impl Whole {
    /// The surface `field` stands on now, where another of its kind can take its place (another part's sheet, the next
    /// tool, a dialog opened again): a text is held for the one it was typed on. `None` where that surface is gone, and
    /// for a field that names its record itself.
    fn surface_of(&self, field: &Field) -> Option<String> {
        match field {
            Field::TableCell { .. }
            | Field::RowName { .. }
            | Field::Property { .. }
            | Field::PropertyLanguage { .. }
            | Field::RackName { .. }
            | Field::RackChannel { .. }
            | Field::RackPart { .. } => None,
            Field::RackFact { .. } => self.station_tab().map(|t| format!("{:?}", t.station)),
            Field::MacroValue { .. } | Field::DriveText { .. } => {
                self.property_grid.card().map(|c| c.command().into_owned())
            }
            Field::MapSource => self.parts_map().map(|_| String::new()),
            Field::SetSource => self.import_set().map(|s| s.file.clone()),
            Field::PinName { .. } | Field::PinGives { .. } | Field::PinPlace { .. } => {
                let sheet = self.parts_place()?.sheet.as_ref()?;
                Some(sheet.opened.to_string())
            }
            Field::DrawingText { .. }
            | Field::DrawingLines { .. }
            | Field::DrawingNumber { .. }
            | Field::DrawnText { .. } => self.symbol_editor().map(|e| e.generation.to_string()),
            Field::TemplateName { .. } | Field::StyleHeight { .. } => {
                let under = self.under.as_ref().map(super::leave::Under::generation);
                let open = self.dialog.as_ref().map(|_| self.dialog_gen);
                under.or(open).map(|n| n.to_string())
            }
            Field::MarkerField { .. }
            | Field::BoxField { .. }
            | Field::DrawSize { .. }
            | Field::LinkName
            | Field::Positions => Some(self.tool_epoch.to_string()),
            Field::WizardText { .. } | Field::WizardColour { .. } => self.wizard().map(|_| String::new()),
        }
    }

    /// The text held for `field`, which the field draws in place of its value.
    pub fn typed_in(&self, field: &Field) -> Option<&Typed> {
        let held = self.typed.iter().find(|t| t.field == *field)?;
        (held.on == self.surface_of(field)).then_some(held)
    }

    /// Why the text held for `field` was not taken.
    pub fn refused_in(&self, field: &Field) -> Option<&str> {
        self.typed_in(field)?.refused.as_deref()
    }

    /// Holds `text` of `field`, announced as `name`, as refused for `why`: what a place found in a file and cannot use, or
    /// a script gave it.
    pub(in crate::shell) fn hold_refused(&mut self, field: Field, text: &str, name: &str, why: String) {
        self.typed.retain(|t| t.field != field);
        let being_typed = usize::from(self.being_typed().is_some());
        let typed = Typed {
            on: self.surface_of(&field),
            field,
            text: text.to_owned(),
            name: name.to_owned(),
            refused: Some(why),
            said: true,
        };
        let at = self.typed.len() - being_typed;
        self.typed.insert(at, typed);
    }

    /// The window's word, once a frame, which fields it drew (`drawn`): a refusal stands under its field where that was
    /// drawn, and is said in a toast where it was not. Whether one was said now.
    pub fn typed_drawn(&mut self, drawn: impl Fn(&Field) -> bool) -> bool {
        let shown: Vec<Field> = (self.texts_refused())
            .filter(|t| drawn(&t.field) && self.typed_in(&t.field).is_some())
            .map(|t| t.field.clone())
            .collect();
        self.say_not_taken(&shown)
    }

    /// Holds `text`, typed in `field` announced as `name`: the one way a text becomes held. Where the field's area
    /// follows each keystroke (a table's cell, Properties' list of choices) it hears it here.
    pub fn type_text(&mut self, field: Field, text: &str, name: &str) {
        // Another field typed in with no action between (two fields of one card): the first gives its text.
        if self.being_typed().is_some_and(|t| t.field != field) {
            self.give_typed();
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
        self.typed.retain(|t| t.field != field);
        let on = self.surface_of(&field);
        self.typed.push(Typed {
            field,
            text: text.to_owned(),
            name: name.to_owned(),
            refused: None,
            said: false,
            on,
        });
    }

    /// Discards the text held for `field` and closes the field without it (Escape in it).
    pub fn drop_typed(&mut self, field: &Field) -> Outcome {
        self.typed.retain(|t| t.field != *field);
        match field.cancel() {
            Some((action, params)) => self.dispatch(action, &params),
            None => Outcome::Done,
        }
    }

    /// The click or Enter that would place a valve terminal while its Positions field refused a text: nothing is placed,
    /// and it says the range (doc 11 §3.2 rule 2).
    pub(super) fn count_refused(&mut self, ev: &CanvasEvent) -> Option<Outcome> {
        if !matches!(ev, CanvasEvent::Press { .. } | CanvasEvent::Activate) {
            return None;
        }
        let why = self.refused_in(&Field::Positions)?.to_owned();
        Some(self.apply_tool_output(ToolOutput::RefusedWith(key!("rack-count-range"), why)))
    }

    /// Whether something lies over the window: a dialog, the command search, a popup. Its Escape goes before that of a
    /// field under it, and its keys are its own.
    pub fn lies_over(&self) -> bool {
        self.palette.is_some()
            || self.dialog.is_some()
            || self.notes.popup
            || self.history.changes.is_some()
            || self.tools.picker.is_some()
            || self.tools.chooser.is_some()
            || self.parts_map.is_some()
            || self.tools.junction_editor.is_some()
            || self.text_popup().is_some()
            || self.frame_cell_editor().is_some()
    }

    /// Escape while a text is being typed: the first one discards it, closes its field and does nothing more (T4), or, in
    /// the wizard, gives it. What lies over the window has its own Escape before a field under it. A refused text's
    /// Escape is its field's, which the window sends ([`Whole::drop_typed`]); a script has no field, so it is the last
    /// one's. `None` where nothing is held or it is not its turn.
    pub(super) fn dismiss_typed(&mut self) -> Option<Outcome> {
        let headless = self.mode == Mode::Headless;
        let typed = self.being_typed().or_else(|| self.typed().filter(|_| headless))?;
        let (field, refused) = (typed.field.clone(), typed.refused.is_some());
        if self.lies_over() && !field.over_the_window() {
            return None;
        }
        if field.takes_at_escape() && !refused {
            self.give_typed();
            return Some(Outcome::Done);
        }
        Some(self.drop_typed(&field))
    }

    /// Close of a dialog that is a place to work in (T8): it gives the text, and stops once at one refused in it. `None`
    /// where the dialog closes, without what it refused.
    pub(super) fn close_typed(&mut self) -> Option<Outcome> {
        const CLOSE: &str = "ui.dismiss";
        self.give_typed();
        let here = |t: &Typed| t.refused.is_some() && t.field.over_the_window();
        if self.typed.iter().any(here) && self.stopped(CLOSE).is_none() {
            let words = self.say_refused();
            let close = strings::text(key!("dialog-close"));
            return Some(self.stop_once(Holder::Text, CLOSE, close, words));
        }
        self.typed.retain(|t| !here(t));
        None
    }

    /// Gives the text being typed to its field's own action, as leaving the field does; one refused stays held and is not
    /// given again.
    pub fn give_typed(&mut self) {
        let Some(typed) = self.being_typed() else {
            return;
        };
        let field = typed.field.clone();
        if field.keeps_when_empty() && typed.text.trim().is_empty() {
            self.typed.pop();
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
        if let Some(typed) = self.typed.iter_mut().find(|t| t.field == field) {
            typed.refused = typed.refused.take().or(why);
            typed.said = false;
        }
        // No window draws a field here, so the refusal is said at once.
        if self.mode == Mode::Headless {
            self.say_not_taken(&[]);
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

    /// Whether the refused text `typed` has no field left to mend it in (T6): its record or its row left the model, or
    /// the card, the dialog or the tool it stood in is gone.
    fn no_field_left(&self, typed: &Typed) -> bool {
        let session = self.project_session();
        let record = |id: &Uuid| !id.is_nil() && session.is_none_or(|s| !s.record_exists(*id));
        let row = |kind: NavKind, row: &str| {
            self.nav(kind)
                .is_some_and(|n| n.table().is_some() && n.node_of(row).is_none())
        };
        match &typed.field {
            Field::TableCell { kind, row: key, .. } | Field::RowName { kind, row: key } => row(*kind, key),
            Field::Property { of, .. } | Field::PropertyLanguage { of, .. } => of.iter().any(record),
            Field::RackName { device: id }
            | Field::RackChannel { channel: id, .. }
            | Field::RackPart { module: id, .. } => record(id),
            // Another station's view is not the end of this one's.
            Field::RackFact { .. } => (self.area.as_ref()).is_none_or(|a| {
                let mut stations = a
                    .groups
                    .iter()
                    .flat_map(|g| &g.tabs)
                    .filter_map(|t| t.station.as_ref());
                !stations.any(|t| typed.on == Some(format!("{:?}", t.station)))
            }),
            field => typed.on != self.surface_of(field),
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
    /// Before `action` with `params` runs: the held text is given, unless the action leaves it held, settles it itself or
    /// puts it away (T2), and a way out that stopped starts over at any other action (W4). `false` where a way out does
    /// not run: the give asked a question of its own, which is answered first.
    pub(super) fn before_action(&mut self, action: &str, params: &Value) -> bool {
        let Some(meta) = actions::find(action).filter(|a| !a.keeps_typed) else {
            return true;
        };
        // A refused text that was said and has no field left goes here (T6); a way out stops at it first.
        if !meta.leaves_project {
            let gone: Vec<Field> = (self.texts_refused())
                .filter(|t| t.said && self.no_field_left(t))
                .map(|t| t.field.clone())
                .collect();
            self.typed.retain(|t| !gone.contains(&t.field));
        }
        if self.owned_typed(action, params).is_some() {
            return true;
        }
        let dialog = self.dialog_gen;
        if self.put_away_by(action).is_none() {
            self.give_typed();
        }
        if self.dispatch_depth == 0 {
            // What the give said is not what the action says ([`ShellModel::run_said`]).
            let newest = self.notes.entries().next().map(|n| n.serial);
            self.reported.before = newest;
            if self.stopped_at.as_ref().is_some_and(|stop| stop.by != action) {
                self.stopped_at = None;
            }
        }
        !(meta.leaves_project && self.dialog.is_some() && self.dialog_gen != dialog)
    }

    /// No text of Parts outlives what it was typed on (T10): where an action let that sheet or drawing go, or closed
    /// Parts, what its fields still hold is let go, a refusal nobody has read said first.
    pub(super) fn end_parts_typed(&mut self) {
        if !self.parts_typed() {
            return;
        }
        let gone: Vec<&Typed> = (self.typed.iter())
            .filter(|t| t.field.in_parts() && !self.parts_holds(t))
            .collect();
        let unread: Vec<String> = (gone.iter())
            .filter(|t| !t.said)
            .filter_map(|t| t.not_taken())
            .collect();
        let gone: Vec<Field> = gone.into_iter().map(|t| t.field.clone()).collect();
        if !unread.is_empty() {
            self.notes
                .push(Note::new("typed", unread.join(" ")).toned(NoteTone::Warning));
        }
        self.forget_typed(|f| gone.contains(f));
    }

    /// Whether Parts still has what `typed` was typed on: a sheet in front or one that waits under it, the drawing it
    /// shows (with its box, for how far a pin stands), the set of an import.
    fn parts_holds(&self, typed: &Typed) -> bool {
        let Some(place) = self.parts_place() else {
            return false;
        };
        let sheet = || {
            let waiting = place.under.iter().map(|(open, _)| open);
            (place.sheet.iter().chain(waiting)).any(|o| typed.on == Some(o.opened.to_string()))
        };
        let drawing = self.kept_symbol_editor().filter(|e| e.shown);
        match typed.field {
            Field::PinName { .. } | Field::PinGives { .. } => sheet(),
            Field::PinPlace { .. } => drawing.is_some_and(|e| e.device_box.is_some()) && sheet(),
            Field::DrawingText { .. }
            | Field::DrawingLines { .. }
            | Field::DrawingNumber { .. }
            | Field::DrawnText { .. } => drawing.is_some_and(|e| typed.on == Some(e.generation.to_string())),
            _ => typed.on == self.surface_of(&typed.field),
        }
    }

    /// The field whose text `action` puts away instead of running (T9): Undo, chosen as a command of its own and not
    /// run as a step of another action, while a field holds a text, being typed or refused.
    pub(super) fn put_away_by(&self, action: &str) -> Option<Field> {
        let chosen = action == "edit.undo" && self.dispatch_depth == 0;
        chosen.then(|| self.typed().map(|t| t.field.clone())).flatten()
    }

    /// The held text that `action` with `params` is the own one of ([`Field::is_own`]), by its place among them. An action
    /// that names no row is that of the row or the cell open for typing.
    pub(super) fn owned_typed(&self, action: &str, params: &Value) -> Option<usize> {
        let empty = Map::new();
        let params = params.as_object().unwrap_or(&empty);
        let named = params.contains_key("row");
        let here = |field: &Field| match field {
            Field::Property { of, row } | Field::PropertyLanguage { of, row, .. } => {
                self.shows_row_of(of, row)
                    && (named || self.property_grid.edit.as_ref().is_none_or(|e| e.row == *row))
            }
            Field::TableCell { kind, row, column } => {
                let open = self.nav(*kind).and_then(|n| n.table_mode()?.edit());
                named || open.is_none_or(|e| e.row == *row && e.column == *column)
            }
            field => self.typed_in(field).is_some(),
        };
        self.typed
            .iter()
            .rposition(|t| t.field.is_own(action, params) && here(&t.field))
    }

    /// After the held text's own action ran with `params` to `outcome`: a text taken, or a field closed without it, is
    /// forgotten; a refused one is held again with the reason, and one its field asks about without.
    pub(super) fn settle_typed(&mut self, held: Typed, params: &Value, outcome: &Outcome) {
        let why = match outcome {
            Outcome::Done if self.asks_choice(&held.field) => None,
            Outcome::Done => return,
            // The sheet keeps a voltage the pin cannot give, marked with its reason, and judges it again with what the
            // pin carries (doc 08 §14.7): held here as well it would stay refused once that mended it.
            Outcome::Failed { .. } if matches!(held.field, Field::PinGives { .. }) => return,
            Outcome::Failed { message } => Some(strings::sentence(message)),
            Outcome::Refused { reason } => Some(strings::sentence_of(reason)),
        };
        if self.typed_in(&held.field).is_some_and(|t| t.refused.is_none()) {
            return;
        }
        let text = params.get(&held.field.taker().text).and_then(Value::as_str);
        let text = text.map_or_else(|| held.text.clone(), str::to_owned);
        match why {
            Some(why) => {
                self.hold_refused(held.field.clone(), &text, &held.name, why);
                // Headless the outcome says it, where a person's script gave the field's own action.
                if self.mode == Mode::Gui
                    && let Some(typed) = self.typed.iter_mut().find(|t| t.field == held.field)
                {
                    typed.said = false;
                }
            }
            None => self.typed.push(Typed { text, ..held }),
        }
    }
}
