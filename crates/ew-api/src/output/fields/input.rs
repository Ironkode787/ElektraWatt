// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A typed value read (see the module documentation of `fields`): a row's text parsed by its type, the refusal of a
//! text that does not read, a part found by its words, and the choices a row offers.

#[allow(clippy::wildcard_imports)]
use super::*;

/// A scale typed in the words [`scale_text`] shows: `1:n` (spaces allowed around the colon) is
/// `{"one_to": n}`, `not to scale` is `not_to_scale`; another ratio of numbers (`1:4.5`, `2:9`, `1:0`) is refused in
/// words, as it is no scale the page can draw; `None` for any other text (a
/// JSON value, parsed as before).
fn scale_input(text: &str) -> Option<Result<Value, InputError>> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("not to scale") {
        return Some(Ok(Value::String("not_to_scale".to_owned())));
    }
    let (one, n) = t.split_once(':')?;
    let (one, n) = (one.trim(), n.trim());
    let number = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',');
    if !number(one) || !number(n) {
        return None;
    }
    Some(match n.parse::<u32>() {
        Ok(k) if k > 0 && one == "1" => Ok(serde_json::json!({ "one_to": k })),
        _ => Err(invalid(text!("refusal-input-scale", t))),
    })
}

/// A rectangle typed in the words [`rect_text`] shows: its place as a point reads ([`point_place`]), then `·` and its
/// width `×` (or `x`) its height, each in millimetres or with its unit; `None` for any other text (a JSON value, parsed
/// as before).
fn rect_input(text: &str, comma: Option<bool>) -> Option<Result<Value, InputError>> {
    let t = text.trim();
    let (place, size) = t.split_once('·')?;
    let place = place.trim();
    let place = place.strip_suffix("mm").unwrap_or(place);
    let (x, y) = point_place(place)?;
    let (w, h) = size.split_once(['×', 'x'])?;
    let bad = || invalid(text!("refusal-input-rect", t));
    if let Some(why) = comma.and_then(|c| [x, y, w, h].iter().find_map(|s| two_readings(s, c))) {
        return Some(Err(invalid(why)));
    }
    let nm = |s: &str| parse_nm(s, None).ok().and_then(|v| v.as_i64());
    Some(match (nm(x), nm(y), nm(w), nm(h)) {
        (Some(x), Some(y), Some(w), Some(h)) if w > 0 && h > 0 => {
            match (x.checked_add(w), y.checked_add(h)) {
                (Some(x2), Some(y2)) => Ok(serde_json::json!([[x, y], [x2, y2]])),
                _ => Err(bad()),
            }
        }
        _ => Err(bad()),
    })
}

/// A point's two coordinates as [`point_text`] shows them in either decimal mark: separated by a semicolon (`20; 15,5`),
/// or by a comma and a space (`20, 15.5`).
fn point_place(place: &str) -> Option<(&str, &str)> {
    place.split_once(';').or_else(|| place.split_once(", "))
}

/// A point typed in the words [`point_text`] shows: its two coordinates ([`point_place`]), each in millimetres or with
/// its unit, `mm` after both allowed (`20, 15 mm`, `20; 15,5 mm`).
fn point_input(text: &str, comma: Option<bool>) -> Result<Value, InputError> {
    let t = text.trim();
    let place = t.strip_suffix("mm").unwrap_or(t);
    let nm = |s: &str| parse_nm(s, None).ok().and_then(|v| v.as_i64());
    let bad = || invalid(text!("refusal-input-point", t));
    let (x, y) = point_place(place).ok_or_else(bad)?;
    if let Some(why) = comma.and_then(|c| two_readings(x, c).or_else(|| two_readings(y, c))) {
        return Err(invalid(why));
    }
    Ok(serde_json::json!([
        nm(x).ok_or_else(bad)?,
        nm(y).ok_or_else(bad)?
    ]))
}

/// A JSON value typed in the words `json_words` shows, where it is no JSON: a range of whole numbers (`100–199`,
/// `100-199`) and one word (`child`); `None` for any other text.
fn json_words_input(text: &str) -> Option<Value> {
    let t = text.trim();
    if let Some((a, b)) = t.split_once(['–', '-'])
        && let (Ok(a), Ok(b)) = (a.trim().parse::<u64>(), b.trim().parse::<u64>())
    {
        return Some(serde_json::json!([a, b]));
    }
    (!t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || c == '_')).then(|| Value::String(t.to_owned()))
}

/// A parsed editor input.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParsedInput {
    /// The value in the field's JSON encoding.
    pub value: Value,
    /// Notes that do not block the commit: confusable code points, an alias that resolved a node.
    pub notes: Vec<String>,
}

/// Why an editor input does not parse.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum InputError {
    /// Not a value of the field's type; the text says why, by key: the window shows it in its language.
    Invalid(crate::Text),
    /// No part copy of the project has the typed part number (the text as typed, trimmed); the shell says so in a
    /// sentence of its strings table.
    UnknownPart(String),
    /// Two readings; the user picks one: (the choice's text, its value).
    Ambiguous {
        /// The choices.
        choices: Vec<(String, Value)>,
        /// What a field that cannot ask says instead; `None` for the words every such text takes.
        words: Option<crate::Text>,
    },
    /// Not one of an enumerated field's words: the text as typed, trimmed, and the stored words, which the
    /// shell names in its words ([`InputError::why`] names the stored words).
    NotOneOf {
        /// The text as typed, trimmed.
        typed: String,
        /// The stored words, in schema order.
        options: Vec<String>,
    },
}

impl InputError {
    /// Why `typed`, a field's text (a part's sheet, a row of a parts table), does not parse, in words of every
    /// variant: where no one picks a reading, two readings are a refusal too; a word not among the field's values
    /// lists them as a file holds them.
    pub fn why(&self, typed: &str) -> crate::Text {
        self.words(typed, false)
    }

    /// [`InputError::why`] for a cell of a table round trip: a word not among the column's values.
    pub fn why_in_column(&self, typed: &str) -> crate::Text {
        self.words(typed, true)
    }

    fn words(&self, typed: &str, column: bool) -> crate::Text {
        // Stored words as a file holds them, each quoted: “used”, “spare”.
        let quoted = |options: &[String]| {
            options
                .iter()
                .map(|o| format!("“{o}”"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        match self {
            InputError::Invalid(why) => why.clone(),
            InputError::UnknownPart(number) => text!("error-no-part", number.as_str()),
            InputError::Ambiguous { words, .. } => words
                .clone()
                .unwrap_or_else(|| text!("refusal-input-ambiguous", typed.trim())),
            InputError::NotOneOf { typed, options } if column => {
                text!(
                    "refusal-input-not-a-column-value",
                    typed.as_str(),
                    quoted(options)
                )
            }
            InputError::NotOneOf { typed, options } => {
                text!("refusal-input-not-a-value", typed.as_str(), quoted(options))
            }
        }
    }
}

/// One option of a choice editor: its words are texts the window words in its language when it shows them (a form's
/// name, a colour's name), or a value as it is written (a part's number, a node's path, a colour's code).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FieldChoice {
    /// The text shown.
    pub text: crate::Text,
    /// The value it writes.
    pub value: Value,
    /// A note (a colour's name, a node's description), if any.
    pub note: Option<crate::Text>,
}

/// One part copy as the part resolver reads it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct PartCopyText {
    /// The copy ID (hyphenated UUID).
    pub id: String,
    /// The part number.
    pub number: String,
    /// The manufacturer's name.
    pub manufacturer: String,
    /// The part kind's word (`terminal`, `end_bracket`, `accessory`).
    pub kind: String,
    /// The description's neutral text (else its first language), `""` without one.
    pub description: String,
}

impl PartCopyText {
    /// The display form `<part number> (<manufacturer>)`.
    pub fn short(&self) -> String {
        format!("{} ({})", self.number, self.manufacturer)
    }

    /// The display form with the description, `<part number> (<manufacturer>) · <description>`; the short form
    /// when the description is empty.
    pub fn long(&self) -> String {
        if self.description.is_empty() {
            self.short()
        } else {
            format!("{} \u{b7} {}", self.short(), self.description)
        }
    }
}

fn invalid(text: crate::Text) -> InputError {
    InputError::Invalid(text)
}

/// A decimal input of a number without its unit; one that reads two ways ([`one_reading`]) offers both. `typed` is the
/// text a refusal quotes: the whole text the number stands in (`1,5,5 V`, `AWG x`).
fn parse_dec3(
    text: &str,
    typed: &str,
    wrap: &dyn Fn(String) -> Value,
    comma: Option<bool>,
) -> Result<Value, InputError> {
    let t = text.trim();
    one_reading(t, typed, wrap, comma, comma)?;
    Dec3::parse_lenient(t)
        .map(|d| wrap(dec3_text(d)))
        .map_err(|e| match e {
            ew_units::UnitsError::DecimalOverflow => invalid(text!("refusal-input-out-of-range", typed)),
            _ => invalid(text!("refusal-input-decimal", typed)),
        })
}

/// Refuses a number that reads two ways (doc 16 §6.3): exactly three digits after one mark, behind a group that a
/// thousands mark can follow (`1,500`, `1.500`; never `0,205`), where that mark is not the decimal mark of who typed
/// it. `comma` is their mark, which always reads as the decimal mark; `None` for a text no person typed, where either
/// mark can group thousands. The two readings are written, and worded, with the mark `written`; `None` for a reader
/// that has no words for them.
fn one_reading(
    number: &str,
    typed: &str,
    wrap: &dyn Fn(String) -> Value,
    comma: Option<bool>,
    written: Option<bool>,
) -> Result<(), InputError> {
    let digits = number.trim_start_matches(['+', '-']);
    let b = digits.as_bytes();
    // `^[1-9][0-9]{0,2}[.,][0-9]{3}$`
    let two = (5..=7).contains(&b.len())
        && b[0] != b'0'
        && matches!(b[b.len() - 4], b'.' | b',')
        && comma != Some(b[b.len() - 4] == b',')
        && b[..b.len() - 4].iter().all(u8::is_ascii_digit)
        && b[b.len() - 3..].iter().all(u8::is_ascii_digit);
    if !two {
        return Ok(());
    }
    let sign = if number.starts_with('-') { "-" } else { "" };
    let (int, frac) = (&digits[..digits.len() - 4], &digits[digits.len() - 3..]);
    let refused = |_| invalid(text!("refusal-input-decimal", typed));
    let decimal = Dec3::parse_lenient(&format!("{sign}{int}.{frac}")).map_err(refused)?;
    let thousands = Dec3::parse_lenient(&format!("{sign}{int}{frac}")).map_err(refused)?;
    // Written with their mark and the unit they typed, as they would type it (`1500 m`, never a bare `1500`).
    let unit = typed.trim().strip_prefix(number).unwrap_or_default();
    let shown = |d: Dec3| {
        let number = dec3_text(d);
        match written {
            Some(true) => number.replace('.', ",") + unit,
            _ => number + unit,
        }
    };
    Err(InputError::Ambiguous {
        words: written.map(|_| {
            text!(
                "refusal-input-two-readings",
                typed.trim(),
                shown(thousands),
                shown(decimal)
            )
        }),
        choices: vec![
            (shown(decimal), wrap(dec3_text(decimal))),
            (shown(thousands), wrap(dec3_text(thousands))),
        ],
    })
}

/// [`InputError::Ambiguous`] for a typed number, with its unit after it or without, that reads two ways to who typed
/// it (`comma`, their mark); nothing for a text no person typed (`None`).
pub(crate) fn asked(text: &str, comma: Option<bool>) -> Result<(), InputError> {
    if comma.is_none() {
        return Ok(());
    }
    let t = text.trim();
    one_reading(number_at_start(t), t, &Value::String, comma, comma)
}

/// [`InputError::Ambiguous`] for the number of a table file's cell that reads two ways: nobody typed it, so either mark
/// can group thousands, and the two readings are written with the project's mark `comma` (doc 16 §6.3).
pub(crate) fn asked_of_a_file(text: &str, comma: bool) -> Result<(), InputError> {
    let t = text.trim();
    one_reading(number_at_start(t), t, &Value::String, None, Some(comma))
}

/// The number at the start of `text`, before its unit.
fn number_at_start(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | '-')))
        .unwrap_or(text.len());
    &text[..end]
}

/// The words that refuse `text` where its number reads two ways to who typed it (doc 16 §6.3), `comma` their mark:
/// for a field that cannot ask which of the two is meant.
pub fn two_readings(text: &str, comma: bool) -> Option<crate::Text> {
    asked(text, Some(comma)).err().map(|e| e.why(text))
}

/// A cross-section as Properties shows it, or with a space before the gauge, in any case
/// ([`ew_import_tables::CsaWritten`], the rule a table's cell is read by): `0.75`, `0.75 mm²`, `AWG18`, `AWG 18`,
/// `18 AWG`, `AWG2/0`, `250 kcmil`.
pub(crate) fn parse_csa(text: &str, comma: Option<bool>) -> Result<Value, InputError> {
    use ew_import_tables::CsaWritten;
    // A refusal quotes the text as typed.
    let t = text.trim();
    match CsaWritten::read(t) {
        CsaWritten::Awg(Some(n)) => Ok(serde_json::json!({ "awg": n })),
        CsaWritten::Awg(None) => Err(invalid(text!("refusal-input-awg", t))),
        CsaWritten::Kcmil(n) => parse_dec3(n, t, &|d| serde_json::json!({ "kcmil": d }), comma),
        CsaWritten::Mm2(n) => parse_dec3(n, t, &Value::String, comma),
    }
}

/// A cross-section a person gives (the Cable form's type, a cable part's cores, the wizard's size profile), read as
/// [`parse_csa`] reads one and above nothing; `None` for a text that is none. `comma` as in [`two_readings`].
pub fn given_csa(text: &str, comma: Option<bool>) -> Option<ew_schema::Csa> {
    use ew_schema::Csa;
    let csa: Csa = serde_json::from_value(parse_csa(text, comma).ok()?).ok()?;
    // Above nothing by its area: a gauge without a standard area is none either.
    csa.area_mm2().is_some_and(|a| a > Dec3(0)).then_some(csa)
}

/// The words for a cross-section that reads two ways (`1,500`, `1,000 kcmil`: doc 16 §6.3), which Properties asks
/// about and a field that cannot ask refuses; `None` for one that reads one way.
pub(crate) fn csa_reads_two_ways(text: &str, comma: Option<bool>) -> Option<crate::Text> {
    match parse_csa(text, comma) {
        Err(e @ InputError::Ambiguous { .. }) => Some(e.why(text)),
        _ => None,
    }
}

/// A length typed as [`parse_mm`](crate::output::parse_mm) reads it, as whole nanometres.
fn parse_nm(text: &str, comma: Option<bool>) -> Result<Value, InputError> {
    if let Some(why) = comma.and_then(|c| two_readings(text, c)) {
        return Err(invalid(why));
    }
    crate::output::parse_mm(text)
        .and_then(|nm| i64::try_from(nm).ok())
        .map(Value::from)
        .ok_or_else(|| invalid(text!("refusal-input-mm", text.trim())))
}

/// The colour of one wire as a person types it ([`crate::window::wire_colour`]), by the project's company codes and its
/// profile's colour names; a text that is none is refused in words that name what is unknown.
fn parse_colour(
    text: &str,
    company: &[(String, String)],
    profile: Option<&Value>,
) -> Result<Value, InputError> {
    let t = text.trim();
    let codes: Vec<String> = company.iter().map(|(c, _)| c.clone()).collect();
    let names = profile.map(crate::window::colour_names).unwrap_or_default();
    let read = |t: &str| crate::window::entry_codes(t, &codes, &names);
    if let Some(colour) = read(t) {
        return Ok(Value::Array(colour.into_iter().map(Value::String).collect()));
    }
    let accepted = || {
        let mut all: Vec<String> = IecColour::ALL.iter().map(|c| c.as_str().to_owned()).collect();
        all.extend(codes.iter().cloned());
        all.join(", ")
    };
    let unknown = |code: &str| {
        let alias = ew_import_tables::COLOUR_ALIASES
            .iter()
            .find(|(a, _)| a.eq_ignore_ascii_case(code))
            .map(|(_, iec)| iec.as_str());
        match alias {
            Some(iec) => invalid(text!(
                "refusal-input-colour-alias",
                code,
                iec,
                iec_name(iec),
                accepted()
            )),
            None => invalid(text!("refusal-input-colour", code, accepted())),
        }
    };
    let parts: Vec<&str> = t
        .split(|c: char| c.is_whitespace() || matches!(c, '/' | '+'))
        .filter(|s| !s.is_empty())
        .collect();
    match parts[..] {
        [] => Err(invalid(text!("refusal-input-colour-none"))),
        // One run of letters that starts with a code: what follows the code is what is unknown (`BKX`).
        [one] => {
            let rest = one
                .split_at_checked(2)
                .filter(|(code, rest)| read(code).is_some() && !rest.is_empty())
                .map_or(one, |(_, rest)| rest);
            Err(unknown(rest))
        }
        [a, b] => Err(unknown(if read(a).is_none() { a } else { b })),
        _ => Err(invalid(text!("refusal-input-colour-count"))),
    }
}

/// A parsed value without notes.
fn plain(value: Value) -> Result<ParsedInput, InputError> {
    Ok(ParsedInput {
        value,
        notes: Vec::new(),
    })
}

/// Parses `text` as a value of type `ty`. `member` is the field's last path member (a slot's aspect).
pub(crate) fn parse_input(
    cx: &dyn ParseCx,
    ty: &FieldType,
    member: &str,
    text: &str,
) -> Result<ParsedInput, InputError> {
    // A scale is typed as it shows ("1:5").
    if ty.is_json_valued()
        && let Some(scale) = scale_input(text)
    {
        return scale.and_then(plain);
    }
    // A rectangle is typed as it shows ("20, 15 mm · 60 × 40 mm").
    if ty.is_json_valued()
        && let Some(rect) = rect_input(text, cx.typed_comma())
    {
        return rect.and_then(plain);
    }
    // A form with one member of a plain type is typed as its word and the member (`named page-based`, `one page Draft`).
    if let FieldType::Variant(forms) = ty
        && let Some((form, rest, payload)) = scalar_form_prefix(forms, text)
    {
        return parse_input(cx, payload, member, rest).map(|parsed| ParsedInput {
            value: serde_json::json!({ form: parsed.value }),
            notes: parsed.notes,
        });
    }
    match ty {
        FieldType::Optional(inner) => {
            if text.trim().is_empty() {
                return plain(Value::Null);
            }
            parse_input(cx, inner, member, text)
        }
        FieldType::Text => {
            if text.chars().any(char::is_control) {
                return Err(invalid(text!("refusal-input-text-control")));
            }
            plain(Value::String(text.to_owned()))
        }
        FieldType::Ident => {
            let ident = Ident::from_input(text).map_err(|e| invalid(crate::ident_error_text(&e)))?;
            let notes = ident_notes(ident.as_str());
            Ok(ParsedInput {
                value: Value::String(ident.as_str().to_owned()),
                notes,
            })
        }
        // The text of one language, which knows no record: a place that writes it over a stored text composes it with
        // `table_edit::compose_leaf` (`Session::typed_value`), which writes the language the field opened on and keeps
        // the others (FT-2515).
        FieldType::MlText => {
            if text.chars().any(char::is_control) {
                return Err(invalid(text!("refusal-input-text-control")));
            }
            if text.is_empty() {
                plain(Value::Null)
            } else {
                plain(Value::String(text.to_owned()))
            }
        }
        FieldType::Bool => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "yes" | "1" => plain(Value::Bool(true)),
            "false" | "no" | "0" => plain(Value::Bool(false)),
            _ => Err(invalid(text!("refusal-input-yes-no", text.trim()))),
        },
        FieldType::Int { min, max } => parse_int(text, *min, *max),
        FieldType::Dec3 => {
            parse_dec3(text, text.trim(), &Value::String, cx.typed_comma()).map(|value| ParsedInput {
                value,
                notes: Vec::new(),
            })
        }
        FieldType::Quantity => parse_quantity(text, cx.typed_comma()),
        FieldType::Csa => parse_csa(text, cx.typed_comma()).map(|value| ParsedInput {
            value,
            notes: Vec::new(),
        }),
        FieldType::Nm => parse_nm(text, cx.typed_comma()).map(|value| ParsedInput {
            value,
            notes: Vec::new(),
        }),
        FieldType::Point => point_input(text, cx.typed_comma()).and_then(plain),
        FieldType::Date => parse_date(cx, text),
        FieldType::Colour => {
            parse_colour(text, &cx.company_codes(), cx.colour_profile().as_ref()).map(|value| ParsedInput {
                value,
                notes: Vec::new(),
            })
        }
        FieldType::Enum { options } => parse_enum(options, text),
        // A part link whose member names a kind (tube, wire, fitting) accepts only parts of that kind.
        FieldType::Link { kind } if kind == "part" => {
            let fitting = crate::output::fields::FITTING_PATHS.contains(&member) || member == TEE_FITTING;
            // The words the Fitting cell shows at a port that takes the tube itself stand for no fitting.
            if fitting && ew_reports::words::says_tube_port(text) {
                return plain(Value::Null);
            }
            let wanted = part_link_kind(member);
            let found = resolve_part(cx, text, wanted.as_ref().map(std::slice::from_ref));
            // The project has the part, of another kind than this row takes: the refusal says that.
            let found = match found {
                Err(InputError::UnknownPart(t)) if wanted.is_some() && resolve_part(cx, &t, None).is_ok() => {
                    Err(invalid(text!("refusal-input-part-other-kind", t)))
                }
                found => found,
            };
            found.map(|copy| ParsedInput {
                value: serde_json::json!({ "copy": copy }),
                notes: Vec::new(),
            })
        }
        FieldType::Link { kind } if kind == "form" => parse_form(cx, text),
        FieldType::Slot => parse_slot(cx, member, text),
        FieldType::Uuid | FieldType::Link { .. } => Err(invalid(text!("refusal-input-shown"))),
        FieldType::List(_) if ty.is_part_uses() => parse_part_uses(cx, text),
        // One of the bare words of a tagged value (`child`), typed in any case with spaces for its underscores; any
        // other word is refused, never stored.
        FieldType::Variant(forms) if is_word(text) && !ty.formable_forms().is_empty() => {
            let typed = text.trim().to_lowercase().replace([' ', '-'], "_");
            ty.form_value(&typed)
                .map(|value| ParsedInput {
                    value,
                    notes: Vec::new(),
                })
                .ok_or_else(|| {
                    // The word of a form typed with a plain value of a person's own, alone: the value is missing, not the
                    // word.
                    let plain = |p: &FieldType| !matches!(p.inner(), FieldType::Group(_));
                    if forms
                        .iter()
                        .any(|f| f.name == typed && f.payload.as_ref().is_some_and(plain))
                    {
                        return invalid(text!("refusal-input-form-needs"));
                    }
                    InputError::NotOneOf {
                        typed: text.trim().to_owned(),
                        options: ty.formable_forms().into_iter().map(str::to_owned).collect(),
                    }
                })
        }
        // A value of one of several types is typed as the first of them that reads it (a quantity, else an identifier).
        FieldType::Either(types) => {
            let mut refusal = None;
            for each in types {
                match parse_input(cx, each, member, text) {
                    Ok(parsed) => return Ok(parsed),
                    Err(e) => refusal = refusal.or(Some(e)),
                }
            }
            Err(refusal.unwrap_or_else(|| invalid(text!("refusal-input-shown"))))
        }
        // A range of whole numbers is typed as it shows (`100–199`).
        FieldType::Tuple(items)
            if matches!(items.as_slice(), [FieldType::Int { .. }, FieldType::Int { .. }]) =>
        {
            match json_words_input(text) {
                Some(value @ Value::Array(_)) => plain(value),
                _ => Err(invalid(text!("refusal-input-range-words", text.trim()))),
            }
        }
        // A tagged value is typed as the word of a form (and its member): any other text is refused, never read as JSON.
        FieldType::Variant(_) if !ty.formable_forms().is_empty() => Err(InputError::NotOneOf {
            typed: text.trim().to_owned(),
            options: ty.formable_forms().into_iter().map(str::to_owned).collect(),
        }),
        // No editor of words exists for these: the grid offers none. They are read as strict JSON only where a caller
        // outside the Properties pane (a table's cell, the command line) hands one in.
        FieldType::Tuple(_) | FieldType::Variant(_) | FieldType::Endpoint => {
            Err(invalid(text!("refusal-input-shown")))
        }
        // The JSON reader's sentence alone: it says that the text is no JSON, and where.
        FieldType::List(_) | FieldType::Group(_) | FieldType::Map(_) | FieldType::Any | FieldType::Json => {
            ew_schema::parse_value(text)
                .map_err(|e| invalid(crate::schema_error_text(&e)))
                .and_then(plain)
        }
    }
}

/// A whole number within the schema's bounds.
fn parse_int(text: &str, min: Option<i64>, max: Option<i64>) -> Result<ParsedInput, InputError> {
    let t = text.trim();
    let n: i64 = t.parse().map_err(|e: std::num::ParseIntError| match e.kind() {
        std::num::IntErrorKind::PosOverflow | std::num::IntErrorKind::NegOverflow => {
            invalid(text!("refusal-input-out-of-range", t))
        }
        _ => invalid(text!("refusal-input-whole", t)),
    })?;
    // The bounds in words: a range without an upper or a lower bound has none to name.
    let why = match (min, max) {
        (Some(lo), Some(hi)) if n < lo || n > hi => {
            text!("refusal-input-range", t, lo.to_string(), hi.to_string())
        }
        (Some(lo), None) if n < lo => text!("refusal-input-below", t, lo.to_string()),
        (None, Some(hi)) if n > hi => text!("refusal-input-above", t, hi.to_string()),
        _ => return plain(Value::from(n)),
    };
    Err(invalid(why))
}

/// A number with its unit.
fn parse_quantity(text: &str, comma: Option<bool>) -> Result<ParsedInput, InputError> {
    let t = text.trim();
    // The unit is the longest suffix that names one (its persisted spelling or its symbol); the number before it.
    let names: Vec<(String, String)> = ew_schema::Unit::ALL
        .iter()
        .filter_map(|u| u.spelling().map(|p| (p, u.symbol())))
        .flat_map(|(p, s)| [(p.clone(), p.clone()), (p, s.to_owned())])
        .collect();
    let found = names.iter().fold(None::<(&str, &str)>, |best, (p, s)| {
        if t.ends_with(s.as_str()) && best.is_none_or(|(_, b)| s.len() > b.len()) {
            Some((p, s))
        } else {
            best
        }
    });
    let Some((unit, spelling)) = found else {
        // "24 V DC", as a panel builder writes a control voltage: DC or AC is no part of the value.
        let current = ["DC", "AC"].iter().any(|w| {
            t.len() > w.len()
                && t.get(t.len() - w.len()..)
                    .is_some_and(|end| end.eq_ignore_ascii_case(w))
        });
        if current {
            return Err(invalid(text!("refusal-input-ac-dc", t)));
        }
        // The units by their symbols.
        let units: Vec<&str> = ew_schema::Unit::ALL.iter().map(ew_schema::Unit::symbol).collect();
        return Err(invalid(text!("refusal-input-no-unit", t, units.join(", "))));
    };
    let number = t[..t.len() - spelling.len()].trim();
    parse_dec3(
        number,
        t,
        &|d| serde_json::json!({ "value": d, "unit": unit }),
        comma,
    )
    .map(|value| ParsedInput {
        value,
        notes: Vec::new(),
    })
}

/// A date, typed as the project shows it, stored ISO.
fn parse_date(cx: &dyn ParseCx, text: &str) -> Result<ParsedInput, InputError> {
    let format = cx.date_format();
    match format.parse(text) {
        Ok(d) => plain(Value::String(d.to_string())),
        Err(_) => Err(invalid(text!(
            "refusal-input-date",
            text.trim(),
            format.example()
        ))),
    }
}

/// The form of a tagged value that `text` starts with, with the rest of the text and the type of its one member: the
/// form's word in any case, its underscores as spaces, and a space before the rest. `None` for a form that holds a group.
pub(crate) fn scalar_form_prefix<'f, 't>(
    forms: &'f [Form],
    text: &'t str,
) -> Option<(&'f str, &'t str, &'f FieldType)> {
    let typed = text.trim();
    let lower = typed.to_lowercase();
    forms.iter().find_map(|f| {
        let payload = f.payload.as_ref().filter(|p| !matches!(p, FieldType::Group(_)))?;
        let word = f.name.replace('_', " ");
        let rest = lower.strip_prefix(&word)?.strip_prefix(' ')?;
        // The rest as typed, from the same place.
        let rest = typed.get(typed.len() - rest.len()..)?.trim();
        (!rest.is_empty()).then_some((f.name.as_str(), rest, payload))
    })
}

/// Whether `text` is a word or words (`child`, `p013`), not JSON (`{…}`, `[…]`, `"…"`) and not a ratio or a range.
fn is_word(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty()
        && t.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
}

/// One of the closed list's words, matched without regard to case.
fn parse_enum(options: &[String], text: &str) -> Result<ParsedInput, InputError> {
    let t = text.trim();
    options
        .iter()
        .find(|o| o.eq_ignore_ascii_case(t))
        .map(|o| ParsedInput {
            value: Value::String(o.clone()),
            notes: Vec::new(),
        })
        .ok_or_else(|| InputError::NotOneOf {
            typed: t.to_owned(),
            options: options.to_vec(),
        })
}

/// A page's or a report block's form by its name, as the row's choices word it, or by its copy ID.
fn parse_form(cx: &dyn ParseCx, text: &str) -> Result<ParsedInput, InputError> {
    let t = text.trim();
    let forms = cx.frame_forms();
    match forms
        .iter()
        .find(|(id, name)| name.english().eq_ignore_ascii_case(t) || id == t)
    {
        Some((id, _)) => Ok(ParsedInput {
            value: Value::String(id.clone()),
            notes: Vec::new(),
        }),
        None => {
            // The forms' names joined by "; ", each in the reader's language.
            let names = forms.into_iter().rev().fold(None, |tail, (_, name)| {
                Some(match tail {
                    None => crate::TextArg::from(name),
                    Some(tail) => ew_commands::text!("refusal-words-list", name, tail).into(),
                })
            });
            Err(invalid(text!(
                "refusal-input-form",
                t,
                names.unwrap_or_else(|| "".into())
            )))
        }
    }
}

/// A structure slot: empty (inherit), `none`, or a node as a person types it ([`crate::output::navigators::named_node`]), or by an alias.
fn parse_slot(cx: &dyn ParseCx, member: &str, text: &str) -> Result<ParsedInput, InputError> {
    let t = text.trim();
    if t.is_empty() {
        return plain(Value::Null);
    }
    if t.eq_ignore_ascii_case("none") {
        return plain(Value::String("none".into()));
    }
    let nodes = cx.slot_nodes(member);
    let aspect = member.parse().unwrap_or(ew_rds::Aspect::Location);
    let named: Vec<(&str, &str)> = (nodes.iter())
        .map(|(id, designation, _)| (id.as_str(), designation.as_str()))
        .collect();
    let why = match crate::output::navigators::named_node(aspect, &named, t) {
        Ok(id) => return plain(Value::String(id.to_owned())),
        Err(why) => why,
    };
    match nodes
        .iter()
        .find(|(_, _, aliases)| aliases.iter().any(|a| a == t))
    {
        Some((id, _, _)) => Ok(ParsedInput {
            value: Value::String(id.clone()),
            notes: vec![format!("resolved through alias '{t}'")],
        }),
        None => Err(invalid(why)),
    }
}

/// The copy ID of the part typed as `text`: `id:<uuid>`, a part number, the display form `<part number>
/// (<manufacturer>)`, or the long display form `<part number> (<manufacturer>) · <description>`,
/// matched without regard to case, among the copies of the `kinds` given (every kind for `None`). Two or more matches
/// are [`InputError::Ambiguous`] with every match as a choice (its long form, the value `{"copy": <id>}`).
pub(crate) fn resolve_part(
    cx: &dyn ParseCx,
    text: &str,
    kinds: Option<&[&str]>,
) -> Result<String, InputError> {
    match find_part(cx, text, kinds) {
        Ok(id) => Ok(id),
        Err(PartMiss::Unknown(t)) => Err(InputError::UnknownPart(t)),
        Err(PartMiss::Invalid(m)) => Err(invalid(m)),
        Err(PartMiss::Ambiguous(hits)) => Err(InputError::Ambiguous {
            words: None,
            choices: hits
                .into_iter()
                .map(|c| (c.long(), serde_json::json!({ "copy": c.id })))
                .collect(),
        }),
    }
}

/// Why a part text did not resolve to one copy.
pub(crate) enum PartMiss {
    /// No copy matches (the text as typed, trimmed).
    Unknown(String),
    /// A malformed `id:` text.
    Invalid(crate::Text),
    /// Two or more copies match, in the order of [`part_order`].
    Ambiguous(Vec<PartCopyText>),
}

/// The order of part choices: natural part number, then manufacturer, description, ID.
pub(crate) fn part_order(a: &PartCopyText, b: &PartCopyText) -> std::cmp::Ordering {
    ew_mltext::natural_cmp(&a.number, &b.number)
        .then_with(|| ew_mltext::natural_cmp(&a.manufacturer, &b.manufacturer))
        .then_with(|| ew_mltext::natural_cmp(&a.description, &b.description))
        .then_with(|| a.id.cmp(&b.id))
}

/// [`resolve_part`]'s matching, with the matches of an ambiguous text.
pub(crate) fn find_part(cx: &dyn ParseCx, text: &str, kinds: Option<&[&str]>) -> Result<String, PartMiss> {
    let t = text.trim();
    let copies: Vec<PartCopyText> = cx
        .part_copies()
        .into_iter()
        .chain(cx.library_parts())
        .filter(|c| kinds.is_none_or(|k| k.contains(&c.kind.as_str())))
        .collect();
    if let Some(id) = t.strip_prefix("id:") {
        return match copies.iter().find(|c| c.id == id) {
            Some(c) => Ok(c.id.clone()),
            None => Err(PartMiss::Invalid(text!("refusal-input-no-part-copy", id))),
        };
    }
    let mut hits: Vec<&PartCopyText> = copies
        .iter()
        .filter(|c| c.number.eq_ignore_ascii_case(t))
        .collect();
    // The long display form `<part number> (<manufacturer>) · <description>` parses back.
    if hits.is_empty()
        && let Some((short, description)) = t.split_once(" \u{b7} ")
    {
        let description = description.trim();
        hits = copies
            .iter()
            .filter(|c| {
                c.short().eq_ignore_ascii_case(short.trim())
                    && c.description.eq_ignore_ascii_case(description)
            })
            .collect();
    }
    // The display form `<part number> (<manufacturer>)` parses back.
    if hits.is_empty()
        && let Some((pn, rest)) = t.rsplit_once(" (")
        && let Some(mfr) = rest.strip_suffix(')')
    {
        hits = copies
            .iter()
            .filter(|c| c.number.eq_ignore_ascii_case(pn) && c.manufacturer.eq_ignore_ascii_case(mfr))
            .collect();
    }
    match hits.as_slice() {
        [one] => Ok(one.id.clone()),
        [] => Err(PartMiss::Unknown(t.to_owned())),
        _ => {
            let mut all: Vec<PartCopyText> = hits.into_iter().cloned().collect();
            all.sort_by(part_order);
            Err(PartMiss::Ambiguous(all))
        }
    }
}

/// A list of part uses typed as text (the minimal part chooser): part numbers separated by commas, each optionally
/// followed by `× <quantity>` (the row's display form, `533356 × 1`), quantity 1 when left out; an empty text is the
/// empty list; a JSON list is read as a part number and refused. An ambiguous item
/// makes the whole list ambiguous: one choice per match of the first ambiguous item, each the whole list.
fn parse_part_uses(cx: &dyn ParseCx, text: &str) -> Result<ParsedInput, InputError> {
    let mut uses = Vec::new();
    let mut ambiguous: Option<(usize, Vec<PartCopyText>)> = None;
    for item in text.split(',').map(str::trim).filter(|i| !i.is_empty()) {
        let (part, qty) = match item.rsplit_once('\u{d7}') {
            Some((p, q)) => {
                let q = q.trim();
                let qty = Dec3::parse_lenient(q)
                    .ok()
                    .filter(|d| d.0 > 0)
                    .ok_or_else(|| invalid(text!("refusal-input-quantity", q)))?;
                (p.trim(), dec3_text(qty))
            }
            None => (item, "1".to_owned()),
        };
        let copy = match find_part(cx, part, None) {
            Ok(copy) => copy,
            Err(PartMiss::Unknown(t)) => return Err(InputError::UnknownPart(t)),
            Err(PartMiss::Invalid(m)) => return Err(invalid(m)),
            Err(PartMiss::Ambiguous(hits)) => {
                if ambiguous.is_none() {
                    ambiguous = Some((uses.len(), hits.clone()));
                }
                hits[0].id.clone()
            }
        };
        uses.push(serde_json::json!({ "part": { "copy": copy }, "qty": qty }));
    }
    if let Some((at, hits)) = ambiguous {
        let choices = hits
            .into_iter()
            .map(|c| {
                let mut list = uses.clone();
                list[at]["part"]["copy"] = Value::String(c.id.clone());
                (c.long(), Value::Array(list))
            })
            .collect();
        return Err(InputError::Ambiguous { choices, words: None });
    }
    Ok(ParsedInput {
        value: Value::Array(uses),
        notes: Vec::new(),
    })
}

fn ident_notes(text: &str) -> Vec<String> {
    use ew_mltext::IdentFinding;
    ident_findings(text)
        .into_iter()
        .map(|f| match f {
            IdentFinding::MixedScript => "mixed scripts".to_owned(),
            IdentFinding::Confusable { ch, prototype, .. } => format!(
                "{} {ch} (U+{:04X}) looks like {prototype}",
                script_name(ch),
                u32::from(ch)
            ),
            other => format!("{other:?}"),
        })
        .collect()
}

/// The script of a confusable character, for the note text.
fn script_name(ch: char) -> &'static str {
    match u32::from(ch) {
        0x0370..=0x03FF => "Greek",
        0x0400..=0x04FF => "Cyrillic",
        0x0530..=0x058F => "Armenian",
        _ => "character",
    }
}

/// The options of a choice editor matching the case-folded `filter`: empty for other types.
pub(crate) fn choices(cx: &dyn ParseCx, ty: &FieldType, member: &str, filter: &str) -> Vec<FieldChoice> {
    let filter = filter.to_lowercase();
    // The filter reads a choice's words as the session has them (a value as written, a name's English); the window
    // filters a choice it words itself in its own language (a form's name, an enumeration's word).
    let keep = |c: &FieldChoice| filter.is_empty() || c.text.english().to_lowercase().contains(&filter);
    let all: Vec<FieldChoice> = match ty.inner() {
        FieldType::Enum { options } => options
            .iter()
            .map(|o| FieldChoice {
                text: crate::Text::bare(o.clone()),
                value: Value::String(o.clone()),
                note: None,
            })
            .collect(),
        FieldType::Colour => {
            let mut out: Vec<FieldChoice> = IecColour::ALL
                .iter()
                .map(|c| FieldChoice {
                    text: crate::Text::bare(c.as_str()),
                    value: Value::Array(vec![Value::String(c.as_str().to_owned())]),
                    note: Some(ew_derive::text::iec_colour_word(*c)),
                })
                .collect();
            out.extend(cx.company_codes().into_iter().map(|(code, base)| FieldChoice {
                text: crate::Text::bare(code.clone()),
                value: Value::Array(vec![Value::String(code)]),
                note: Some(text!("choice-note-company-code", base)),
            }));
            out
        }
        // A part link whose member names a kind (tube, wire, fitting) offers only parts of that kind.
        FieldType::Link { kind } if kind == "part" => {
            let mut all = part_choices(cx, |id| serde_json::json!({ "copy": id }));
            if let Some(wanted) = part_link_kind(member) {
                let kept: BTreeSet<String> = cx
                    .part_copies()
                    .into_iter()
                    .chain(cx.library_parts())
                    .filter(|c| c.kind == wanted)
                    .map(|c| c.id)
                    .collect();
                all.retain(|c| c.value["copy"].as_str().is_some_and(|id| kept.contains(id)));
            }
            // An actuator's sensor part is a mountable part the project holds (doc 11 §3.4).
            if member == SENSOR_PART {
                let mountable = cx.mountable_parts();
                all.retain(|c| c.value["copy"].as_str().is_some_and(|id| mountable.contains(id)));
            }
            all
        }
        // A page's or a report block's form: the project's forms a page prints on, by name.
        FieldType::Link { kind } if kind == "form" => cx
            .frame_forms()
            .into_iter()
            .map(|(id, name)| FieldChoice {
                text: name,
                value: Value::String(id),
                note: None,
            })
            .collect(),
        // The minimal part chooser: one part use of quantity 1 replaces the list.
        FieldType::List(_) if ty.is_part_uses() => part_choices(
            cx,
            |id| serde_json::json!([{ "part": { "copy": id }, "qty": "1" }]),
        ),
        // The nodes in the order `slot_nodes` gives: the one order of the structure, the Project structure panel's.
        FieldType::Slot => cx
            .slot_nodes(member)
            .into_iter()
            .map(|(id, path, _)| FieldChoice {
                text: crate::Text::bare(path),
                value: Value::String(id),
                note: None,
            })
            .collect(),
        _ => Vec::new(),
    };
    all.into_iter().filter(keep).collect()
}

/// The part kind word a `Link { kind: "part" }` member is limited to, if any: `tube` for a tube part, `wire` for a
/// wire part, `accessory` for a tee or tube-end fitting.
fn part_link_kind(member: &str) -> Option<&'static str> {
    if member == TUBE_PART {
        Some("tube")
    } else if member == WIRE_PART {
        Some("wire")
    } else if member == TEE_FITTING || crate::output::fields::FITTING_PATHS.contains(&member) {
        Some("accessory")
    } else {
        None
    }
}

/// The project's part copies and the libraries' parts the project does not hold as options,
/// `<part number> (<manufacturer>)`, each writing `value(id)`; in the place chooser's one order, (maker, part number,
/// copy), embedded and library parts alike, so that embedding a part does not move it (item 4).
fn part_choices(cx: &dyn ParseCx, value: impl Fn(&str) -> Value) -> Vec<FieldChoice> {
    let mut copies = cx.part_copies();
    copies.extend(cx.library_parts());
    copies.sort_by(|a, b| (&a.manufacturer, &a.number, &a.id).cmp(&(&b.manufacturer, &b.number, &b.id)));
    copies
        .into_iter()
        .map(|c| FieldChoice {
            text: crate::Text::bare(c.short()),
            value: value(&c.id),
            note: None,
        })
        .collect()
}
