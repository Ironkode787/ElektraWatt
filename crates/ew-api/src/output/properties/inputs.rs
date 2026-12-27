// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parse rules of the property sheet's editors (doc 16 §6.3): a row's typed text read back, the PLC typed editors,
//! a cable's length, a frozen tag, and the choices of a choice editor.
//!
//! Not here: a bus port's address (`bus_rows.rs`); the field types' own parsers (`output/fields.rs`).

use ew_ids::Id;
use serde_json::Value;

use super::bus_rows::bus_address_input;
use super::context::SheetCx;
use crate::Session;
use crate::output::asked;
use crate::output::fields::{
    FieldChoice, FieldType, InputError, ParsedInput, catalogue_kind, choices, field_catalogue, spec_of,
};
use crate::output::table_edit::{Seg, segments};

impl Session {
    /// The parse rules of doc 16 §6.3 for the row `row_path` of `kind` (list indices allowed), of a text a person
    /// typed in the project: a number that reads two ways to them is refused ([`crate::output::two_readings`]).
    ///
    /// # Errors
    ///
    /// [`InputError::Invalid`] with the reason, or [`InputError::Ambiguous`] with the two readings.
    pub fn parse_field_input(
        &self,
        kind: &str,
        row_path: &str,
        text: &str,
    ) -> Result<ParsedInput, InputError> {
        self.parse_field(kind, row_path, text, Some(self.decimal_comma()))
    }

    /// [`Session::parse_field_input`] of a text no person typed (a text the program shows), which
    /// no decimal mark is asked about.
    ///
    /// # Errors
    ///
    /// As [`Session::parse_field_input`].
    pub fn read_field_text(&self, kind: &str, row_path: &str, text: &str) -> Result<ParsedInput, InputError> {
        self.parse_field(kind, row_path, text, None)
    }

    /// The parse rules of the two readers above, `comma` the mark of who typed.
    pub(crate) fn parse_field(
        &self,
        kind: &str,
        row_path: &str,
        text: &str,
        comma: Option<bool>,
    ) -> Result<ParsedInput, InputError> {
        let generic = crate::output::fields::generic_path(row_path);
        if let Some(FieldType::Variant(forms)) = row_type(kind, row_path).as_ref().map(FieldType::inner) {
            let typed = text.trim().to_lowercase().replace([' ', '-'], "_");
            // A form that no grid makes says where it is made. The word is not quoted: by now it is the stored one, and the
            // field above the sentence keeps what the person typed.
            if let Some(place) = crate::output::form_place(kind, &generic, &typed) {
                return Err(InputError::Invalid(text!("refusal-input-form-elsewhere", place)));
            }
            // A field with a typed reader of its own reads what follows a form's word (`rack 3`, `manual I4.0`).
            if crate::output::typed_reader(kind, &generic) {
                return self.parse_field_text(kind, row_path, strip_form_word(forms, text), comma);
            }
        }
        self.parse_field_text(kind, row_path, text, comma)
    }

    /// [`Session::parse_field_input`] without its forms: the typed readers, then the field's type.
    fn parse_field_text(
        &self,
        kind: &str,
        row_path: &str,
        text: &str,
        comma: Option<bool>,
    ) -> Result<ParsedInput, InputError> {
        if (kind, row_path) == ("device", "tag.frozen")
            && let Some(parsed) = frozen_tag_input(text)
        {
            return parsed;
        }
        if (kind, row_path) == ("connection", "number")
            && let Some(parsed) = wire_number_input(text)
        {
            return parsed;
        }
        if (kind, row_path) == ("device", "cable.length")
            && let Some(parsed) = cable_length_input(text, comma)
        {
            return parsed;
        }
        // A page's grid is typed as one of the grids the window lists (the window reads those before this); no other text
        // is a grid, and the grid's own JSON is not typed.
        if (kind, row_path) == ("page", "grid") {
            return Err(InputError::Invalid(text!(
                "refusal-input-grid-words",
                text.trim()
            )));
        }
        // An actuator's duty typed in its unit, which may follow the number ("400 N"; doc 11 §5.7 rules 16 and 17).
        if kind == "device"
            && let Some(member) = row_path.strip_prefix("duty.")
        {
            let v = ew_commands::commands::duty_value(member, &serde_json::Value::String(text.to_owned()))
                .map_err(InputError::Invalid)?;
            // Asked only of a number in the member's own unit: another one ("1,500 kN") is refused above.
            asked(text, comma)?;
            return Ok(ParsedInput {
                value: v.map_or(Value::Null, |v| Value::String(v.to_string())),
                notes: Vec::new(),
            });
        }
        // A medium's pressure typed as the Medium table prints it, its unit after the number ("6 bar").
        if (kind, row_path) == ("medium", "p_nom") {
            let typed = text.trim();
            let number = typed.strip_suffix("bar").unwrap_or(typed);
            let p = ew_units::Dec3::parse_lenient(number)
                .map_err(|_| InputError::Invalid(text!("refusal-input-pressure", typed)))?;
            asked(text, comma)?;
            return Ok(ParsedInput {
                value: Value::String(p.to_string()),
                notes: Vec::new(),
            });
        }
        // A bus port's address typed as its row shows it.
        if (kind, row_path) == ("function", "bus_port.address")
            && let Some(parsed) = bus_address_input(text)
        {
            return parsed;
        }
        // The PLC grid's typed editors. A channel's address and a module's start as the
        // profile's text or a keyword (the command reads it with the configuration project's profile), a channel's
        // target as a device tag (its main function), a module's slot as a number.
        if let Some(parsed) = self.plc_input(kind, row_path, text) {
            return parsed;
        }
        let q = self.query();
        let ty = row_type(kind, row_path)
            .ok_or_else(|| InputError::Invalid(text!("refusal-input-not-a-field", row_path, kind)))?;
        // An end of a connection is typed as the pages print it: its device's tag and the point's designation, resolved by
        // the resolver of the command log's references; an empty text clears an optional one.
        if matches!(ty.inner(), FieldType::Endpoint) {
            let typed = text.trim();
            let value = if typed.is_empty() && ty.is_optional() {
                Ok(Value::Null)
            } else {
                self.endpoint_by_text(typed)
            };
            return value
                .map(|value| ParsedInput {
                    value,
                    notes: Vec::new(),
                })
                .map_err(InputError::Invalid);
        }
        let member = last_member(row_path);
        let cx = match offers_library_parts(kind, &member, &ty) {
            true => SheetCx::new(&q, self).with_library_parts(),
            false => SheetCx::new(&q, self),
        };
        crate::output::fields::parse_input(&cx.typed(comma), &ty, &member, text)
    }

    /// The options of the choice editor of the row `row_path` of `kind` matching the case-folded `filter`:
    /// an enum's words, the colour codes, the part copies, the structure nodes of a slot's aspect; empty otherwise.
    pub fn field_choices(&self, kind: &str, row_path: &str, filter: &str) -> Vec<FieldChoice> {
        let Some(ty) = row_type(kind, row_path) else {
            return Vec::new();
        };
        let q = self.query();
        let member = last_member(row_path);
        let cx = match offers_library_parts(kind, &member, &ty) {
            true => SheetCx::new(&q, self).with_library_parts(),
            false => SheetCx::new(&q, self),
        };
        choices(&cx, &ty, &member, filter)
    }
}

/// `text` without the word of a form that holds members at its start (`rack 3` is `3`); the text itself where it starts
/// with none.
fn strip_form_word<'t>(forms: &[crate::output::Form], text: &'t str) -> &'t str {
    let typed = text.trim();
    let lower = typed.to_lowercase();
    forms
        .iter()
        .filter(|f| f.payload.is_some())
        .find_map(|f| {
            let rest = lower.strip_prefix(&f.name.replace('_', " "))?.strip_prefix(' ')?;
            typed.get(typed.len() - rest.len()..)
        })
        .unwrap_or(text)
}

/// Whether the row of member `member` of `kind`, of type `ty`, offers and takes the libraries' parts beside the
/// project's (choosing one embeds it): a Parts row, the Part row of one part use (a cable's Part row refused a
/// catalogue cable's number), a wire's or potential's wire part, a fluid line's tube part and the fittings at its ends,
/// a medium's default tube.
fn offers_library_parts(kind: &str, member: &str, ty: &FieldType) -> bool {
    ty.is_part_uses()
        || (kind == "device"
            && member == "part"
            && matches!(ty.inner(), FieldType::Link { kind } if kind == "part"))
        || (kind == "medium" && member == crate::output::fields::TUBE_PART)
        || (kind == "potential_def" && member == crate::output::fields::WIRE_PART)
        || (kind == "connection"
            && (member == crate::output::fields::TUBE_PART
                || member == crate::output::fields::WIRE_PART
                || crate::output::fields::FITTING_PATHS.contains(&member)))
}

impl Session {
    /// The PLC typed editors of [`Session::parse_field_input`]; `None` for another field.
    fn plc_input(&self, kind: &str, row_path: &str, text: &str) -> Option<Result<ParsedInput, InputError>> {
        let t = text.trim();
        // A JSON string (`"excluded"`) is read as its text.
        let decoded = match serde_json::from_str::<Value>(t) {
            Ok(Value::String(s)) => Some(s),
            _ => None,
        };
        let t = decoded.as_deref().map_or(t, str::trim);
        let plain = |value: Value| {
            Some(Ok(ParsedInput {
                value,
                notes: Vec::new(),
            }))
        };
        match (kind, row_path) {
            // `auto`, `excluded`, `tbd` or an address text (`I4.0`); `fields.set` reads it by the channel's profile and
            // refuses a text that does not parse with the profile's example.
            ("channel", "address") if !t.is_empty() => plain(Value::String(t.to_owned())),
            ("channel", "address") => Some(Err(InputError::Invalid(text!("refusal-input-plc-address")))),
            // `auto`, `excluded`, `tbd` or a start text (`Q10`): `plc.set_start` reads it.
            ("device", "plc_module.start.input" | "plc_module.start.output") if !t.is_empty() => {
                plain(Value::String(t.to_owned()))
            }
            ("device", "plc_module.slot") => Some(plc_slot_input(t)),
            ("channel", "target") if t.is_empty() => plain(Value::Null),
            ("channel", "target") => {
                let q = self.query();
                let id = match self.resolve_reference(t) {
                    Ok(id) => id,
                    // The script references' resolver words its reasons by key (`cmdlog`), in the window's language.
                    Err(reason) => {
                        return Some(Err(InputError::Invalid(crate::Text::bare(reason))));
                    }
                };
                if q.functions().get(Id::from_uuid(id)).is_some() {
                    return plain(Value::String(id.to_string()));
                }
                let device: Id<ew_schema::Device> = Id::from_uuid(id);
                match q
                    .devices()
                    .get(device)
                    .and(*q.get::<ew_derive::MainFunction>(device))
                {
                    Some(f) => plain(Value::String(f.as_uuid().to_string())),
                    None => Some(Err(InputError::Invalid(text!("refusal-input-plc-target", t)))),
                }
            }
            _ => None,
        }
    }
}

/// A module's slot typed as the PLC grid prints it: empty, `auto` or `positional` for the positional
/// slot, a number for that slot in rack 0, `<rack>.<slot>` and `<rack>.<slot>.<subslot>`.
pub(crate) fn plc_slot_input(t: &str) -> Result<ParsedInput, InputError> {
    let lower = t.to_ascii_lowercase();
    if lower.is_empty() || lower == "auto" || lower == "positional" {
        return Ok(ParsedInput {
            value: Value::String("positional".to_owned()),
            notes: Vec::new(),
        });
    }
    let parts: Result<Vec<u16>, _> = lower.split('.').map(str::parse::<u16>).collect();
    let rack = match parts.as_deref() {
        Ok([slot]) => serde_json::json!({"rack": 0, "slot": slot}),
        Ok([rack, slot]) => serde_json::json!({"rack": rack, "slot": slot}),
        Ok([rack, slot, sub]) => serde_json::json!({"rack": rack, "slot": slot, "subslot": sub}),
        _ => {
            return Err(InputError::Invalid(text!("refusal-input-plc-slot", t)));
        }
    };
    Ok(ParsedInput {
        value: serde_json::json!({ "rack": rack }),
        notes: Vec::new(),
    })
}

/// A cable's length source typed as the lists and the field print it: a length with its unit or the number alone in
/// metres (`12.5 m`, `12,5`, `1250 mm`; read as [`read_metres`](crate::output::read_metres) reads a length) is a manual length, `missing` or the lists' words for a missing length in a shipped
/// language none, `from part` or the lists' words for it the part's. `None` for anything else, which the field's own type reads.
fn cable_length_input(text: &str, comma: Option<bool>) -> Option<Result<ParsedInput, InputError>> {
    use ew_schema::LengthSource;
    use ew_units::Nm;
    let t = text.trim();
    let plain = |source: LengthSource| {
        Some(
            serde_json::to_value(&source)
                .map(|value| ParsedInput {
                    value,
                    notes: Vec::new(),
                })
                .map_err(|e| InputError::Invalid(crate::serde_error_text(&e))),
        )
    };
    match t.to_lowercase().as_str() {
        "missing" => return plain(LengthSource::Missing),
        "from part" | "from_part" => return plain(LengthSource::FromPart),
        _ => {}
    }
    if let Some(source) = ew_reports::cable_length_words(t) {
        return plain(source);
    }
    if t.is_empty() {
        return None;
    }
    // A number with or without its unit is a length; any other non-empty text is refused with both numbers and choices named.
    let lower = t.to_ascii_lowercase();
    let number = ["mm", "cm", "m"]
        .iter()
        .find_map(|u| lower.strip_suffix(u))
        .map_or(lower.as_str(), str::trim_end);
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') {
        return Some(Err(InputError::Invalid(text!("refusal-input-cable-length", t))));
    }
    // The number alone is metres; the one reader of a typed length reads the rest.
    match crate::output::read_metres(t, comma) {
        Err(crate::output::TypedRefusal::TwoWays(why)) => Some(Err(InputError::Invalid(why))),
        read => match read.ok().and_then(|nm| i64::try_from(nm).ok()) {
            Some(nm) => plain(LengthSource::Manual(Nm(nm))),
            None => Some(Err(InputError::Invalid(text!("refusal-input-metres", t)))),
        },
    }
}

/// The frozen tag typed as the page should print it (item 2): `S51` freezes the text `S51` with the sign hidden,
/// `-S51` the text `S51` with the sign shown (the default sign, left out of the value); a JSON string (`"S51"`) is read
/// as its text. An empty text unfreezes (`null`). A JSON object is no tag: it is refused as one.
fn frozen_tag_input(text: &str) -> Option<Result<ParsedInput, InputError>> {
    let t = text.trim();
    let t = match serde_json::from_str::<Value>(t) {
        Ok(Value::String(s)) => s,
        _ => t.to_owned(),
    };
    let t = t.trim();
    if t.is_empty() {
        return Some(Ok(ParsedInput {
            value: Value::Null,
            notes: Vec::new(),
        }));
    }
    let (shown, body) = match t.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, t),
    };
    Some(match ew_mltext::Ident::from_input(body) {
        Err(e) => Err(InputError::Invalid(crate::ident_error_text(&e))),
        Ok(ident) => {
            let mut value = serde_json::json!({ "text": ident.as_str() });
            if !shown {
                value["sign"] = Value::from("hidden");
            }
            Ok(ParsedInput {
                value,
                notes: Vec::new(),
            })
        }
    })
}

/// A wire's number typed as the page should print it (doc 08 §5.3): `6A03` freezes that number; a JSON string
/// (`"6A03"`) is read as its text; an empty text unfreezes (`null`, the scheme's number again). A JSON object is
/// no number: it is refused as one.
fn wire_number_input(text: &str) -> Option<Result<ParsedInput, InputError>> {
    let t = text.trim();
    let t = match serde_json::from_str::<Value>(t) {
        Ok(Value::String(s)) => s,
        _ => t.to_owned(),
    };
    let t = t.trim();
    let value = if t.is_empty() {
        Value::Null
    } else {
        match ew_mltext::Ident::from_input(t) {
            Err(e) => return Some(Err(InputError::Invalid(crate::ident_error_text(&e)))),
            Ok(ident) => serde_json::json!({ "frozen": ident.as_str() }),
        }
    };
    Some(Ok(ParsedInput {
        value,
        notes: Vec::new(),
    }))
}

/// The last member of a row path (`structure.location` → `location`).
fn last_member(row_path: &str) -> String {
    segments(row_path)
        .into_iter()
        .rev()
        .find_map(|s| match s {
            Seg::Member(m) => Some(m),
            Seg::Index(_) => None,
        })
        .unwrap_or_default()
}

/// The type of a row: the catalogue's, a derived row's partner's, or `Any` for an unlisted member.
fn row_type(kind: &str, row_path: &str) -> Option<FieldType> {
    catalogue_kind(kind)?;
    let catalogue = field_catalogue(kind)?;
    if let Some(spec) = spec_of(&catalogue, row_path) {
        return Some(spec.ty.clone());
    }
    // A member of a map under a free key (an added row's cell) is of the map's value type.
    if let Some((parent, _)) = row_path.rsplit_once('.')
        && let Some(FieldType::Map(value)) = spec_of(&catalogue, parent).map(|s| s.ty.inner().clone())
    {
        return Some(*value);
    }
    // An unlisted member (a derived row's partner such as `overrides.flags.shielded` is a catalogue node).
    Some(FieldType::Any)
}
