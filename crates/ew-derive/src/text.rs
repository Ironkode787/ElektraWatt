// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a value of the domain is printed as a string that no language changes (doc 04 §3.4): one function per value.
//! Where two places print a value differently, both forms stand here side by side under names that say the
//! difference, and each caller keeps the form it had. The word for a kind of the domain is a [`Text`] by key of this
//! crate's text files (`texts/<language>/words.ftl`, architecture §18), which the checks, the lists and the session
//! print; [`in_languages`] renders one in every language of the files as the multi-language text the lists print.

use ew_l10n::{Text, TextArg};
use ew_mltext::MlText;
use ew_schema::{
    AcDc, AddrValue, ColourCode, ColourSpec, Corner, Csa, FluidPortRole, Hinge, Kind, LengthSource, LineKind,
    MountKind, PotentialType, SensorPosition, SurfaceKind, TagSpec,
};
use ew_units::{Dec3, Nm};

use crate::bus::net_address_text;
use crate::plc::{ChannelAddr, Slot};
use crate::rework::{ReworkAction, ReworkChange};
use crate::treatment::EndTreatment;
use crate::wire_record::WireLength;

/// A device's tag by its own letter and counter (`-K1`; `-K` before online numbering gives it a counter): how a
/// notice names a device the derivation has not tagged.
pub fn letter_counter_tag(tag: &TagSpec) -> String {
    match tag.counter {
        Some(c) => format!("-{}{c}", tag.letter.as_str()),
        None => format!("-{}", tag.letter.as_str()),
    }
}

/// The printed text of a cross-section on a wire marker (`2.5`, `AWG18`, `AWG2/0`, `250 kcmil`); `None` for a value of a
/// newer format.
pub fn csa_text(c: &Csa) -> Option<String> {
    // csa-form: a size printed as given.
    match c {
        Csa::Mm2(d) => Some(d.to_string()),
        Csa::Awg(n) => Some(format!("AWG{}", awg_gauge(*n))),
        Csa::Kcmil(d) => Some(format!("{d} kcmil")),
        Csa::Unknown(_) => None,
    }
}

/// A cross-section with its unit as the lists print it (`2.5 mm²`, `AWG18`, `AWG2/0`, `250 kcmil`): Properties' and the
/// checks' messages' form, where [`csa_text`] is a wire marker's, without the unit of square millimetres; `None` for a
/// value of a newer format.
pub fn csa_with_unit(c: &Csa) -> Option<String> {
    // csa-form: a size printed as given, with its unit.
    match c {
        Csa::Mm2(_) => csa_text(c).map(|t| format!("{t} mm²")),
        other => csa_text(other),
    }
}

/// A gauge as a list's column headed mm² names it before its area (`14 AWG`, `2/0 AWG`, `250 kcmil`, FR-CON-032); `None`
/// for a size in mm² or of a newer format.
pub fn csa_gauge(c: &Csa) -> Option<String> {
    // csa-form: a gauge printed as given, beside the area a list prints.
    match c {
        Csa::Awg(n) => Some(format!("{} AWG", awg_gauge(*n))),
        Csa::Kcmil(_) => csa_text(c),
        Csa::Mm2(_) | Csa::Unknown(_) => None,
    }
}

/// A gauge ([`csa_gauge`]) with its area in mm² to the hundredth, as a datasheet rounds it (`14 AWG (2.08)` for AWG 14's
/// 2.081), the area written by `number`: a list's size and a ferrule's size of a wire given by its gauge (FR-CON-032).
pub fn gauge_text(gauge: &str, area: Dec3, number: &dyn Fn(Dec3) -> String) -> String {
    let hundredths = Dec3((area.0 + 5).div_euclid(10) * 10);
    format!("{gauge} ({})", number(hundredths))
}

/// An AWG gauge as the wire trade writes it: `18`, and from 1/0 up the zeros (`1/0` for 0, `2/0` for −1).
pub fn awg_gauge(n: i8) -> String {
    if n <= 0 {
        format!("{}/0", 1 - i16::from(n))
    } else {
        n.to_string()
    }
}

/// The printed colour of a colour specification: its codes as written, concatenated (`BU`, `GNYE`, `DBU`), each as
/// [`colour_code_text`].
pub fn colour_text(c: &ColourSpec) -> String {
    c.codes().iter().map(colour_code_text).collect()
}

/// One colour code as written: the IEC or company code, a foreign code as stored, `?` for a code of a newer format.
pub fn colour_code_text(c: &ColourCode) -> String {
    match c {
        ColourCode::Iec(c) => c.as_str().to_owned(),
        ColourCode::Company(c) | ColourCode::Foreign(c) => c.as_str().to_owned(),
        ColourCode::Unknown(_) => "?".to_owned(),
    }
}

/// The word of an IEC 60757 colour ("black", "green").
pub fn iec_colour_word(c: ew_schema::IecColour) -> Text {
    use ew_schema::IecColour as C;
    match c {
        C::Bk => text!("colour-bk"),
        C::Bn => text!("colour-bn"),
        C::Rd => text!("colour-rd"),
        C::Og => text!("colour-og"),
        C::Ye => text!("colour-ye"),
        C::Gn => text!("colour-gn"),
        C::Bu => text!("colour-bu"),
        C::Vt => text!("colour-vt"),
        C::Gy => text!("colour-gy"),
        C::Wh => text!("colour-wh"),
        C::Pk => text!("colour-pk"),
        C::Gd => text!("colour-gd"),
        C::Tq => text!("colour-tq"),
        C::Sr => text!("colour-sr"),
    }
}

/// The IEC 60757 colour a person names by its word, in any language the program speaks and in any case ("Blue",
/// "blauw") or by the other common word for it ("purple" for violet); `None` for any other text. What every reader of a
/// typed colour takes beside the codes.
pub fn iec_colour_named(word: &str) -> Option<ew_schema::IecColour> {
    let word = word.trim().to_lowercase();
    let texts = crate::catalogue();
    ew_schema::IecColour::ALL.iter().copied().find(|c| {
        let also = (*c == ew_schema::IecColour::Vt).then(|| text!("colour-vt-also"));
        [Some(iec_colour_word(*c)), also].iter().flatten().any(|named| {
            texts
                .tags()
                .iter()
                .any(|tag| texts.text_or_english(named, tag) == word)
        })
    })
}

/// A company colour code's declaration: its IEC 60757 base and its shade (`dark`, `light`).
type Declared = (ew_schema::IecColour, Option<String>);

/// A colour in words, as the key of the wire list's codes and a ferrule's collar say it (doc 13 §3.1, §4.4): each
/// code's word, two or more joined by "-" ("green-yellow"); a company code by the base and the shade the project's
/// colour profile declares for it ("dark blue"); a code without words (one the profile does not declare, a foreign
/// one) as written beside the others; `None` when no code of the colour has a word, so that the key does not print the
/// code twice.
pub fn colour_words(q: &crate::Q, c: &ColourSpec) -> Option<Text> {
    profile_colour_words(q.project().settings.extra.get("colour_profile"), c, "-")
}

/// [`colour_words`] against `profile` using `sep` between codes (`"-"` or `" / "`).
pub fn profile_colour_words(profile: Option<&serde_json::Value>, c: &ColourSpec, sep: &str) -> Option<Text> {
    let declared = |code: &str| -> Option<Declared> {
        let profile = profile?;
        let (_, base) = crate::company_codes(profile)
            .into_iter()
            .find(|(k, _)| k == code)?;
        let shade = profile
            .get("codes")
            .and_then(serde_json::Value::as_array)
            .and_then(|codes| {
                codes
                    .iter()
                    .find(|d| d.get("code").and_then(serde_json::Value::as_str) == Some(code))
            })
            .and_then(|d| d.get("shade"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        Some((base.parse().ok()?, shade))
    };
    let worded = c.codes().iter().any(|code| match code {
        ColourCode::Iec(_) => true,
        ColourCode::Company(k) => declared(k.as_str()).is_some(),
        ColourCode::Foreign(_) | ColourCode::Unknown(_) => false,
    });
    worded.then(|| colour_words_sep(c, &declared, sep))
}

/// [`colour_words`] with the company codes `declared` gives (its base and shade), joined by `"-"`.
fn colour_words_by(c: &ColourSpec, declared: &dyn Fn(&str) -> Option<Declared>) -> Text {
    colour_words_sep(c, declared, "-")
}

/// [`colour_words`] with the company codes `declared` gives (its base and shade), joined by `sep`.
fn colour_words_sep(c: &ColourSpec, declared: &dyn Fn(&str) -> Option<Declared>, sep: &str) -> Text {
    let word = |code: &ColourCode| -> TextArg {
        match code {
            ColourCode::Iec(c) => iec_colour_word(*c).into(),
            ColourCode::Company(k) => match declared(k.as_str()) {
                Some((base, Some(shade))) if shade == "dark" => {
                    text!("colour-dark", iec_colour_word(base)).into()
                }
                Some((base, Some(shade))) if shade == "light" => {
                    text!("colour-light", iec_colour_word(base)).into()
                }
                Some((base, _)) => iec_colour_word(base).into(),
                None => colour_code_text(code).into(),
            },
            ColourCode::Foreign(_) | ColourCode::Unknown(_) => colour_code_text(code).into(),
        }
    };
    let sep_text = || Text::bare(TextArg::Plain(sep.to_owned()));
    Text::bare(ew_l10n::List::new(
        c.codes().iter().map(word).collect(),
        sep_text(),
        sep_text(),
    ))
}

/// A module's slot as the lists and the SQL view print it: a positional slot as its rank (`3`), else `<rack>.<slot>`
/// and `<rack>.<slot>.<subslot>`; `None` for a slot of a newer format.
pub fn slot_text(s: Slot) -> Option<String> {
    match s {
        Slot::Positional(n) => Some(n.to_string()),
        Slot::Rack {
            rack,
            slot,
            subslot: None,
        } => Some(format!("{rack}.{slot}")),
        Slot::Rack {
            rack,
            slot,
            subslot: Some(sub),
        } => Some(format!("{rack}.{slot}.{sub}")),
        Slot::Unresolved => None,
    }
}

/// A module's slot as the PLC grid prints it and its typed editor reads it back: [`slot_text`], but an authored slot
/// in rack 0 without a subslot as the slot alone (`3`, where the lists print `0.3`).
pub fn slot_short(s: Slot) -> Option<String> {
    match s {
        Slot::Rack {
            rack: 0,
            slot,
            subslot: None,
        } => Some(slot.to_string()),
        other => slot_text(other),
    }
}

/// The default-language open-item placeholder (`value-tbd`) as a `&'static str`.
pub(crate) fn tbd_default() -> &'static str {
    static VALUE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    VALUE
        .get_or_init(|| {
            let t = text!("value-tbd");
            crate::catalogue().text_for(&t, None)
        })
        .as_str()
}

/// A channel's derived address as printed: the profile's drawing form (`Q0.1`) or the `value-tbd` text; `None` for
/// a channel without one (excluded or not derivable), which a list and a grid leave empty and a sentence words as
/// [`channel_address_words`] does.
pub fn channel_address(a: &ChannelAddr) -> Option<&str> {
    match a {
        ChannelAddr::At { text, .. } => Some(text),
        ChannelAddr::Tbd => Some(tbd_default()),
        ChannelAddr::Excluded | ChannelAddr::Unresolved => None,
    }
}

/// A channel's derived address in a sentence, in the reader's language: its printed form ([`channel_address`]), the
/// localized `value-tbd` text for an open item, else "no address" (a channel without an entry, excluded or not
/// derivable).
pub fn channel_address_words(a: Option<&ChannelAddr>) -> TextArg {
    match a {
        Some(ChannelAddr::At { text, .. }) => text.as_str().into(),
        Some(ChannelAddr::Tbd) => text!("value-tbd").into(),
        _ => text!("channel-no-address").into(),
    }
}

/// A bus address as printed: the `value-tbd` text, or the address's text ([`net_address_text`]); `None` for a port
/// without one or an address of a newer format.
pub fn bus_address(a: &AddrValue) -> Option<String> {
    match a {
        AddrValue::Tbd => Some(tbd_default().to_owned()),
        AddrValue::Value(a) => net_address_text(a),
        AddrValue::NotApplicable | AddrValue::Unknown(_) => None,
    }
}

/// A length in nanometres as millimetres, exact, without trailing fraction zeros (`96`, `7.5`, `-0.000001`): the
/// layout's messages and fields.
pub fn mm_exact(nm: i128) -> String {
    let sign = if nm < 0 { "-" } else { "" };
    let a = nm.unsigned_abs();
    let (int, frac) = (a / 1_000_000, a % 1_000_000);
    if frac == 0 {
        format!("{sign}{int}")
    } else {
        let digits = format!("{frac:06}");
        format!("{sign}{int}.{}", digits.trim_end_matches('0'))
    }
}

/// What a rail or a duct is cut to ([`crate::carrier_cuts`]) in a sentence, without the unit, each length as `mm` writes
/// it: "470", "160 and 170", "2 × 215 and 100"; `None` where it has no length.
pub fn cut_lengths(cuts: &[(i128, u32)], mm: impl Fn(i128) -> TextArg) -> Option<TextArg> {
    let mut items = (cuts.iter()).map(|(length, n)| match n {
        1 => mm(*length),
        n => text!("cut-lengths-times", n.to_string(), mm(*length)).into(),
    });
    let first = items.next()?;
    let Some(last) = items.next_back() else {
        return Some(first);
    };
    let all_but_last = items.fold(first, |a, b| text!("cut-lengths-comma", a, b).into());
    Some(text!("cut-lengths-and", all_but_last, last).into())
}

/// Millimetres as the shortest decimal, with a decimal comma where `comma` (`7.5`, `7,5`): the one text of a length in
/// millimetres, Properties' and the window's (with its unit, [`mm_with_unit`]).
pub fn mm_words(nm: i128, comma: bool) -> String {
    let text = mm_exact(nm);
    if comma { text.replace('.', ",") } else { text }
}

/// A length in words, with its unit (`250 mm`, `7,5 mm` where `comma`): the one text of a length a finding, a card and
/// a message print (with a point); a sheet's row shows [`mm_sheet`].
pub fn mm_with_unit(nm: i128, comma: bool) -> String {
    format!("{} mm", mm_words(nm, comma))
}

/// A length as a sheet shows it (Properties, the frame editor, the text styles): millimetres with at most two
/// decimals, rounded half away from zero, trailing zeros dropped, a decimal comma where `comma` (`27.52` for a cell a
/// split made, `7,5`, `96`). The stored value stays exact: an editor that opens on this text and is left as it was
/// writes nothing. Not for a row whose value a person reads to type it again elsewhere, where it must be the same
/// value: the page grid's step and its multiplier show it exactly with [`mm_words`]
/// (`ew_viewmodel::properties::grid_in_words`); a rounded grid would place on another grid.
pub fn mm_sheet(nm: i128, comma: bool) -> String {
    let hundredths = ew_units::arith::div_round_ties_away(nm, 10_000);
    mm_words(hundredths * 10_000, comma)
}

/// [`mm_sheet`] with its unit (`27.52 mm`): a sheet's row of a length.
pub fn mm_sheet_with_unit(nm: i128, comma: bool) -> String {
    format!("{} mm", mm_sheet(nm, comma))
}

/// A length in millimetres cut toward zero at the micrometre, whole millimetres plain, else three decimals at most
/// (`6`, `2.7`): the fluid media's sizes.
pub fn mm_micro(nm: Nm) -> String {
    Dec3(nm.0 / 1_000).to_string()
}

/// A length in millimetres with one decimal, rounded half away from zero (`40.0`, `-0.5`): the layout checks' points.
pub fn mm_tenth(nm: i128) -> String {
    let tenths = ew_units::arith::div_round_ties_away(nm, 100_000);
    let sign = if tenths < 0 { "-" } else { "" };
    let tenths = tenths.unsigned_abs();
    format!("{sign}{}.{}", tenths / 10, tenths % 10)
}

/// A length as a text's argument, to the tenth ([`mm_tenth_short`]), its decimal sign the reader's ([`TextArg::Measured`]).
pub(crate) fn mm(nm: i128) -> TextArg {
    TextArg::Measured(mm_tenth_short(nm))
}

/// [`mm_tenth`] without a trailing `.0` (`10`, `2.5`): the bracket checks' lengths.
pub fn mm_tenth_short(nm: i128) -> String {
    let text = mm_tenth(nm);
    match text.strip_suffix(".0") {
        Some(whole) => whole.to_owned(),
        None => text,
    }
}

/// A length in millimetres to one decimal through its floating-point value (ties as the float rounds them), a whole
/// number without the decimal (`45.5`, `120`; 1 nm is `0`): the commands' refusals that name a point.
pub fn mm_tenth_float(n: Nm) -> String {
    let s = format!("{:.1}", n.to_mm_f64());
    match s.strip_suffix(".0") {
        Some("-0") => "0".to_owned(),
        Some(whole) => whole.to_owned(),
        None => s,
    }
}

/// A length in millimetres with two decimals, rounded half away from zero (`2.50`): the text-height check.
pub fn mm_hundredth(nm: i64) -> String {
    let hundredths = ew_units::arith::div_round_ties_away(i128::from(nm), 10_000);
    let sign = if hundredths < 0 { "-" } else { "" };
    let hundredths = hundredths.unsigned_abs();
    format!("{sign}{}.{:02}", hundredths / 100, hundredths % 100)
}

/// A length in millimetres cut at the micrometre: whole millimetres without decimals, else up to three decimals
/// without trailing zeros (`40`, `37.5`; a negative length under a micrometre `-0`): the panel page's dimensions.
pub fn mm_truncated(n: Nm) -> String {
    let (whole, frac) = (n.0 / 1_000_000, (n.0 % 1_000_000).abs());
    if frac == 0 {
        return whole.to_string();
    }
    let sign = if n.0 < 0 && whole == 0 { "-" } else { "" };
    let micro = format!("{:06}", frac);
    let dec = micro[..3].trim_end_matches('0');
    if dec.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{dec}")
    }
}

/// A voltage as a person types it and every place shows it: `230 V AC`, `24 V DC`, `24 V`.
pub fn volts_text(voltage: Dec3, ac_dc: Option<&AcDc>) -> String {
    let current = match ac_dc {
        Some(AcDc::Ac) => " AC",
        Some(AcDc::Dc) => " DC",
        _ => "",
    };
    format!("{voltage} V{current}")
}

/// The code of an electrical potential type (`L1`, `PE`, `L+`, `M`); `None` for a signal, an undefined type and a type
/// of a newer format.
pub fn potential_type_code(t: &PotentialType) -> Option<&'static str> {
    Some(match t {
        PotentialType::L1 => "L1",
        PotentialType::L2 => "L2",
        PotentialType::L3 => "L3",
        PotentialType::L => "L",
        PotentialType::N => "N",
        PotentialType::Pe => "PE",
        PotentialType::Pen => "PEN",
        PotentialType::Fe => "FE",
        PotentialType::LPlus => "L+",
        PotentialType::LMinus => "L-",
        PotentialType::M => "M",
        PotentialType::Signal | PotentialType::Undefined | PotentialType::Unknown(_) => return None,
    })
}

/// Whether a number the project prints writes a decimal comma: the project's decimal separator `separator` when it
/// sets one; else whether its print language `lang` writes one ([`ew_l10n::render::writes_decimal_comma`]); else the
/// point. The one rule of the lists, Properties and the panel tools.
pub fn decimal_comma(
    separator: Option<&ew_schema::DecimalSeparator>,
    lang: Option<&ew_mltext::LangTag>,
) -> bool {
    match separator {
        Some(separator) => matches!(separator, ew_schema::DecimalSeparator::Comma),
        None => lang.is_some_and(|l| ew_l10n::render::writes_decimal_comma(l.language())),
    }
}

/// Whether a quantity prints with a decimal comma: the project's `settings.formatting.decimal_separator` when it sets
/// one and the output is in the project's own language (none, or the language of its source language: the list pages
/// print so, doc 09 §4.7); else the output language's; else the point.
pub fn writes_comma(q: &crate::Q, lang: Option<&ew_mltext::LangTag>) -> bool {
    let project = q.project();
    let own = match (lang, project.languages.as_ref()) {
        (None, _) => true,
        (Some(l), Some(langs)) => l.language().eq_ignore_ascii_case(langs.source.language()),
        (Some(_), None) => false,
    };
    let setting = project
        .settings
        .formatting
        .decimal_separator
        .as_ref()
        .filter(|_| own);
    decimal_comma(setting, lang)
}

/// A potential type in words, as the lists print it and the checks name it: its code (`L1`, `PE`, the same in every
/// language), `signal`, `undefined` for an undefined type and `other` for a type of a newer format. The SQL view prints
/// its English.
pub fn potential_type(t: &PotentialType) -> Text {
    if let Some(code) = potential_type_code(t) {
        return text!("potential-type-code", code);
    }
    match t {
        PotentialType::Signal => text!("potential-type-signal"),
        PotentialType::Undefined => text!("potential-type-undefined"),
        _ => text!("potential-type-other"),
    }
}

/// A circuit class in words, as the lists print it and the checks name it (`mains`, `PE`); `other` for a class of a newer
/// format. The SQL view prints its English.
pub fn circuit_class(c: &ew_schema::CircuitClass) -> Text {
    use ew_schema::CircuitClass as C;
    match c {
        C::Mains => text!("circuit-class-mains"),
        C::Control => text!("circuit-class-control"),
        C::Analogue => text!("circuit-class-analogue"),
        C::Bus => text!("circuit-class-bus"),
        C::Pe => text!("circuit-class-pe"),
        C::Unknown(_) => text!("circuit-class-other"),
    }
}

/// A port's role in words ("working").
pub fn port_role(role: &FluidPortRole) -> Text {
    match role {
        FluidPortRole::Supply1 => text!("port-role-supply"),
        FluidPortRole::Working2 | FluidPortRole::Working4 => text!("port-role-working"),
        FluidPortRole::Exhaust3 | FluidPortRole::Exhaust5 => text!("port-role-exhaust"),
        FluidPortRole::Pilot10 | FluidPortRole::Pilot12 | FluidPortRole::Pilot14 => text!("port-role-pilot"),
        FluidPortRole::PilotExhaust82 | FluidPortRole::PilotExhaust84 => text!("port-role-pilot-exhaust"),
        FluidPortRole::ExternalPilot => text!("port-role-external-pilot"),
        FluidPortRole::Consumer => text!("port-role-consumer"),
        FluidPortRole::Sensing => text!("port-role-sensing"),
        FluidPortRole::Generic | FluidPortRole::Unknown(_) => text!("port-role-other"),
    }
}

/// A cylinder sensor's position on its actuator in a sentence ("retracted", "intermediate 2"; doc 11 §3.4).
pub fn sensor_position(at: &SensorPosition) -> Text {
    match at {
        SensorPosition::Retracted => text!("sensor-position-retracted"),
        SensorPosition::Extended => text!("sensor-position-extended"),
        SensorPosition::Intermediate(n) => text!("sensor-position-intermediate", n.to_string()),
        SensorPosition::Unknown(_) => text!("sensor-position-other"),
    }
}

/// A cylinder sensor's position as a row of the window names it ("Retracted", "Intermediate 2").
pub fn sensor_position_label(at: &SensorPosition) -> Text {
    match at {
        SensorPosition::Retracted => text!("sensor-position-label-retracted"),
        SensorPosition::Extended => text!("sensor-position-label-extended"),
        SensorPosition::Intermediate(n) => text!("sensor-position-label-intermediate", n.to_string()),
        SensorPosition::Unknown(_) => text!("sensor-position-label-other"),
    }
}

/// A line kind in words ("pilot").
pub fn line_kind(kind: &LineKind) -> Text {
    match kind {
        LineKind::Working => text!("line-kind-working"),
        LineKind::Pilot => text!("line-kind-pilot"),
        LineKind::Exhaust => text!("line-kind-exhaust"),
        LineKind::Drain => text!("line-kind-drain"),
        LineKind::Flexible => text!("line-kind-flexible"),
        LineKind::Unknown(_) => text!("line-kind-other"),
    }
}

/// Where a wire's length comes from (doc 13 §3.3, doc 12 §9): "typed", "cable", "routed", "stale", "missing", "not
/// laid".
pub fn wire_length_source(length: &WireLength) -> Text {
    LengthFrom::of_length(length).text()
}

/// Where a wire's length comes from as the wire list's Length from and the SQL view's `length_source` name it (doc 13
/// §3.1, doc 12 §9): the length's source, and site for a field wire without a length of a cabinet Route has laid.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LengthFrom {
    /// Typed by hand.
    Typed,
    /// A cable's core: its cable's.
    Cable,
    /// Along a stored way that holds.
    Routed,
    /// Along a stored way that no longer holds.
    Stale,
    /// None.
    Missing,
    /// Made on site: a field wire without a length of a cabinet Route has laid.
    Site,
    /// Not laid: a device it needs is not fitted.
    NotLaid,
}

impl LengthFrom {
    /// The source of a length alone, without asking where the wire runs.
    pub fn of_length(length: &WireLength) -> LengthFrom {
        match length {
            WireLength::Typed(_) => LengthFrom::Typed,
            WireLength::WithCable(_) => LengthFrom::Cable,
            WireLength::Routed { .. } => LengthFrom::Routed,
            WireLength::Stale { .. } => LengthFrom::Stale,
            WireLength::Missing => LengthFrom::Missing,
            WireLength::NotLaid(_) => LengthFrom::NotLaid,
        }
    }

    /// Where the length of the wire of `r` comes from: its source, and site for a field wire without a length that a
    /// cabinet Route has laid makes on site (a cabinet without a stored way says missing as before; a wire between two
    /// cabinets is made on site for both).
    pub fn of(q: &crate::Q, r: &crate::WireRecord) -> LengthFrom {
        use crate::layout::{CabinetWire, LaidSpaces, cabinet_wire};
        let site_of_laid = || {
            q.get::<LaidSpaces>(())
                .iter()
                .any(|space| cabinet_wire(q, *space, &r.wire) == Some(CabinetWire::Site))
        };
        match (r.length, r.flags.field) {
            (WireLength::Missing, true) if site_of_laid() => LengthFrom::Site,
            _ => LengthFrom::of_length(&r.length),
        }
    }

    /// Its stored spelling, which no language changes: the SQL view's `length_source`.
    pub fn word(self) -> &'static str {
        match self {
            LengthFrom::Typed => "typed",
            LengthFrom::Cable => "cable",
            LengthFrom::Routed => "routed",
            LengthFrom::Stale => "stale",
            LengthFrom::Missing => "missing",
            LengthFrom::Site => "site",
            LengthFrom::NotLaid => "not laid",
        }
    }

    /// Its word for a person.
    pub fn text(self) -> Text {
        match self {
            LengthFrom::Typed => text!("length-source-typed"),
            LengthFrom::Cable => text!("length-source-cable"),
            LengthFrom::Routed => text!("length-source-routed"),
            LengthFrom::Stale => text!("length-source-stale"),
            LengthFrom::Missing => text!("length-source-missing"),
            LengthFrom::Site => text!("length-source-site"),
            LengthFrom::NotLaid => text!("length-source-not-laid"),
        }
    }
}

/// A rework action in words (doc 13 §3.5): "Pull", "Move end".
pub fn rework_action(action: ReworkAction) -> Text {
    match action {
        ReworkAction::MakeHoles => text!("rework-make-holes"),
        ReworkAction::Mount => text!("rework-mount"),
        ReworkAction::MoveCarrier => text!("rework-move"),
        ReworkAction::Slide => text!("rework-slide"),
        ReworkAction::TakeOut => text!("rework-take-out"),
        ReworkAction::CloseHole => text!("rework-close-hole"),
        ReworkAction::CheckSetting => text!("rework-check-setting"),
        ReworkAction::Reconnect => text!("rework-reconnect"),
        ReworkAction::RemoveDevice => text!("rework-remove-device"),
        ReworkAction::RemoveTerminal => text!("rework-remove-terminal"),
        ReworkAction::RemoveCable => text!("rework-remove-cable"),
        ReworkAction::ReplaceDevice => text!("rework-replace-device"),
        ReworkAction::ReplaceTerminal => text!("rework-replace-terminal"),
        ReworkAction::ReplaceCable => text!("rework-replace-cable"),
        ReworkAction::MoveDevice => text!("rework-move-device"),
        ReworkAction::MoveTerminal => text!("rework-move-terminal"),
        ReworkAction::ChangeParts => text!("rework-change-parts"),
        ReworkAction::Unplug => text!("rework-unplug"),
        ReworkAction::Pull => text!("rework-pull"),
        ReworkAction::PullBus => text!("rework-pull-bus"),
        ReworkAction::PullTube => text!("rework-pull-tube"),
        ReworkAction::ChangeCore => text!("rework-change-core"),
        ReworkAction::Replace | ReworkAction::ReplaceCarrier => text!("rework-replace"),
        ReworkAction::ReplaceTube => text!("rework-replace-tube"),
        ReworkAction::MoveEnd => text!("rework-move-end"),
        ReworkAction::MovePlug => text!("rework-move-plug"),
        ReworkAction::RemakeEnd => text!("rework-remake-end"),
        ReworkAction::CheckLength => text!("rework-check-length"),
        ReworkAction::Remark => text!("rework-remark"),
        ReworkAction::Relabel => text!("rework-relabel"),
        ReworkAction::MountDevice => text!("rework-mount-device"),
        ReworkAction::AddTerminal => text!("rework-add-terminal"),
        ReworkAction::AddCable => text!("rework-add-cable"),
        ReworkAction::Add => text!("rework-add"),
        ReworkAction::AddBus => text!("rework-add-bus"),
        ReworkAction::AddTube => text!("rework-add-tube"),
        ReworkAction::PlugIn => text!("rework-plug-in"),
    }
}

/// A wire number with its release number beside it where the two differ ("102.50 (was 102.40)").
fn partner_arg(now: &str, was: Option<&str>) -> TextArg {
    match was {
        Some(old) => text!("rework-wire-was", now.to_owned(), old.to_owned()).into(),
        None => now.to_owned().into(),
    }
}

/// An end as the rework list names how it is made ("ferrule 0.75, grey collar", "twin 0.75, grey collar · 104.6"); "—"
/// for none.
fn end_made(e: &crate::rework::EndMade) -> TextArg {
    let partner = e
        .partner
        .as_deref()
        .map(|now| partner_arg(now, e.partner_was.as_deref()));
    end_treatment_with_partner(
        &e.treatment,
        e.wire.as_ref(),
        e.colour.as_ref(),
        e.stud.as_deref(),
        partner,
    )
    .map_or_else(|| "—".into(), TextArg::from)
}

/// A step of the rework list's work in words (doc 13 §3.5): "Drill and mount", "Mark".
pub fn rework_step(step: crate::rework::ReworkStep) -> Text {
    use crate::rework::ReworkStep as S;
    match step {
        S::Mount => text!("rework-step-mount"),
        S::Pull => text!("rework-step-pull"),
        S::Ends => text!("rework-step-ends"),
        S::Add => text!("rework-step-add"),
        S::Mark => text!("rework-step-mark"),
    }
}

/// A step with its number in the order of work, from 1: "2. Pull, take out and exchange".
pub fn rework_step_numbered(step: crate::rework::ReworkStep) -> Text {
    text!(
        "rework-step-numbered",
        step.number().to_string(),
        rework_step(step)
    )
}

/// The line the rework list opens with: the order of work, every step in it, numbered (doc 13 §3.5).
pub fn rework_order() -> Text {
    let steps: Vec<TextArg> = crate::rework::ReworkStep::ALL
        .into_iter()
        .map(|s| TextArg::from(rework_step_numbered(s)))
        .collect();
    let between = || text!("rework-changes-between");
    text!(
        "rework-order",
        Text::bare(ew_l10n::List::new(steps, between(), between()))
    )
}

/// What the rework list between `base` and `now` does not compare, so that a reader who trusts it knows where else to
/// look, and what it leaves out because it is no work (doc 13 §3.5, "What it does not report"): the line under the list
/// and the export's second. The cabinets and faces the release has no layout of stand first.
pub fn rework_not_listed(base: &crate::Q, now: &crate::Q) -> Text {
    let list = |no_work: bool| {
        let between = || text!("rework-changes-between");
        let all = crate::rework::NotListed::ALL
            .into_iter()
            .filter(|n| n.is_no_work() == no_work)
            .map(|n| TextArg::from(n.words()))
            .collect();
        Text::bare(ew_l10n::List::new(all, between(), between()))
    };
    let mut sentences: Vec<TextArg> = (crate::rework::left_out(base, now).into_iter())
        .map(TextArg::from)
        .collect();
    sentences.push(text!("rework-not-listed", list(false), list(true)).into());
    let space = || Text::bare(" ");
    Text::bare(ew_l10n::List::new(sentences, space(), space()))
}

/// A step's heading with the number of rows under it: "2. Pull, take out and exchange (3)".
pub fn rework_step_heading(step: crate::rework::ReworkStep, rows: usize) -> Text {
    text!(
        "rework-step-heading",
        rework_step_numbered(step),
        rows.to_string()
    )
}

/// A change of the rework list in words (doc 13 §3.5): "size 1.5 → 2.5 mm²", "colour BK → BU", "end -104A1-A1:2 →
/// -104A1-A1:4", "length 600 → 650 mm"; a value that is not there is "—", the unit stands once, after the new value.
pub fn rework_change(change: &ReworkChange) -> Text {
    const NONE: &str = "—";
    let or_none = |s: Option<String>| s.unwrap_or_else(|| NONE.to_owned());
    let lines = |l: &[String]| {
        if l.is_empty() {
            NONE.to_owned()
        } else {
            l.join(" / ")
        }
    };
    match change {
        ReworkChange::Size(b, a) => text!(
            "rework-change-size",
            TextArg::Measured(or_none(b.as_ref().and_then(csa_text))),
            TextArg::Measured(or_none(a.as_ref().and_then(csa_with_unit)))
        ),
        ReworkChange::Colour(b, a) => text!(
            "rework-change-colour",
            or_none(b.as_ref().map(colour_text)),
            or_none(a.as_ref().map(colour_text))
        ),
        ReworkChange::WirePart(b, a) => {
            text!("rework-change-wire-part", or_none(b.clone()), or_none(a.clone()))
        }
        // A replaced wire is cut new: no end stays and nothing goes along.
        ReworkChange::End(m) if m.anew => text!("rework-change-end-anew", m.from.clone(), m.to.clone()),
        ReworkChange::End(m) => {
            let end = match &m.stays {
                Some(stays) => text!(
                    "rework-change-end-stays",
                    m.from.clone(),
                    m.to.clone(),
                    stays.clone()
                ),
                None => text!("rework-change-end", m.from.clone(), m.to.clone()),
            };
            // What goes along with the end as it is: its ferrule or lug, its marker.
            // Where the marker at the end that stays is another or gone, the row says which marker stays.
            let keeps = match (m.made.as_ref().map(end_made), m.marker) {
                (Some(made), true) if m.stays_remarked => Some(text!("rework-change-keeps-both-moved", made)),
                (Some(made), true) => Some(text!("rework-change-keeps-both", made)),
                (Some(made), false) => Some(text!("rework-change-keeps-made", made)),
                (None, true) if m.stays_remarked => Some(text!("rework-change-keeps-marker-moved")),
                (None, true) => Some(text!("rework-change-keeps-marker")),
                (None, false) => None,
            };
            let keeps = keeps.map(|keeps| {
                if m.marker && m.stays_remarked && m.stays_marked {
                    text!("rework-change-keeps-other-marker-new", keeps)
                } else {
                    keeps
                }
            });
            match keeps {
                Some(keeps) => text!("rework-change-end-keeps", end, keeps),
                None => end,
            }
        }
        ReworkChange::RemakeEnd(at, b, a) => {
            text!("rework-change-remake", at.clone(), end_made(b), end_made(a))
        }
        ReworkChange::Remark(at, b, a) => {
            text!("rework-change-remark", at.clone(), lines(b), lines(a))
        }
        ReworkChange::Relabel(b, a) => text!("rework-change-relabel", lines(b), lines(a)),
        ReworkChange::Plate(b, a) => text!("rework-change-plate", lines(b), lines(a)),
        ReworkChange::Part(Some(b), None) => text!("rework-change-part-lost", b.clone()),
        ReworkChange::Part(None, Some(a)) => text!("rework-change-part-new", a.clone()),
        ReworkChange::Part(b, a) => {
            text!("rework-change-part", or_none(b.clone()), or_none(a.clone()))
        }
        ReworkChange::Location(b, a) => {
            text!("rework-change-location", or_none(b.clone()), or_none(a.clone()))
        }
        // Alone on the row of a device that goes in: where it goes.
        ReworkChange::Seat(None, Some(a)) => seat(a),
        ReworkChange::Seat(b, a) => {
            let side = |s: &Option<crate::rework::Seat>| -> TextArg {
                s.as_ref().map_or_else(|| NONE.into(), |s| seat(s).into())
            };
            text!("rework-change-seat", side(b), side(a))
        }
        ReworkChange::Closure(at, b, a) => {
            let side = |c: &Option<crate::rework::Closed>| -> TextArg {
                c.as_ref().map_or_else(|| NONE.into(), |c| closed(c).into())
            };
            text!("rework-change-remake", at.clone(), side(b), side(a))
        }
        ReworkChange::Plug(b, a) => match (b.as_ref().map(plug_at), a.as_ref().map(plug_at)) {
            (Some(b), Some(a)) => text!("rework-change-plug", b, a),
            (Some(b), None) => text!("rework-change-plug-out", b),
            (None, Some(a)) => text!("rework-change-plug-in", a),
            (None, None) => Text::bare(NONE),
        },
        ReworkChange::Core(Some(b), Some(a)) if b.device == a.device || b.cable == a.cable => {
            text!("rework-change-core-same", b.core.clone(), a.core.clone())
        }
        ReworkChange::Core(b, a) => {
            let side = |c: &Option<crate::rework::CoreAt>| match c {
                Some(c) => text!("rework-core-of", c.core.clone(), c.cable.clone()),
                None => text!("rework-core-none"),
            };
            text!("rework-change-seat", side(b), side(a))
        }
        ReworkChange::BusEnd(ends) => text!("rework-change-end", bus_end(&ends[0]), bus_end(&ends[1])),
        ReworkChange::BusPlug(at, b, a) => text!(
            "rework-change-bus-plug",
            bus_end(at),
            or_none(b.clone()),
            or_none(a.clone())
        ),
        ReworkChange::BusBetween(ends) => {
            text!("rework-change-bus-between", bus_end(&ends[0]), bus_end(&ends[1]))
        }
        ReworkChange::Fit(n, part) => {
            text!(
                "rework-change-fit",
                TextArg::Measured(n.to_string()),
                part.clone()
            )
        }
        ReworkChange::TakeOff(n, part) => {
            text!(
                "rework-change-take-off",
                TextArg::Measured(n.to_string()),
                part.clone()
            )
        }
        ReworkChange::FitBridge(joined, None) => text!("rework-change-fit-bridge", joined.clone()),
        ReworkChange::FitBridge(joined, Some(part)) => {
            text!("rework-change-fit-bridge-part", joined.clone(), part.clone())
        }
        ReworkChange::TakeOffBridge(joined, None) => {
            text!("rework-change-take-off-bridge", joined.clone())
        }
        ReworkChange::TakeOffBridge(joined, Some(part)) => {
            text!("rework-change-take-off-bridge-part", joined.clone(), part.clone())
        }
        // Alone on the row of a tube pulled or added: what it is.
        ReworkChange::Tube(Some(kind), None) | ReworkChange::Tube(None, Some(kind)) => kind.clone(),
        ReworkChange::Tube(b, a) => {
            let side = |k: &Option<Text>| k.clone().unwrap_or_else(|| Text::bare(NONE));
            text!("rework-change-tube", side(b), side(a))
        }
        ReworkChange::TubeEnd { from, to } => text!("rework-change-end", from.clone(), to.clone()),
        ReworkChange::Fitting(at, b, a) => text!(
            "rework-change-fitting",
            at.clone(),
            or_none(b.clone()),
            or_none(a.clone())
        ),
        ReworkChange::TubeRemark(at, b, a) => {
            text!("rework-change-remark", at.clone(), lines(b), lines(a))
        }
        ReworkChange::Layout(_, words) => words.clone(),
        ReworkChange::Length(b, a) => {
            let value = |l: &WireLength, unit: bool| -> TextArg {
                match l {
                    WireLength::WithCable(_) => wire_length_source(l).into(),
                    WireLength::Missing | WireLength::NotLaid(_) => NONE.into(),
                    _ => {
                        let n = l.value().map_or(0, |n| i128::from(n.0));
                        let n = if unit {
                            format!("{} mm", mm_exact(n))
                        } else {
                            mm_exact(n)
                        };
                        TextArg::Measured(match l {
                            WireLength::Stale { .. } => format!("≈ {n}"),
                            _ => n,
                        })
                    }
                }
            };
            text!("rework-change-length", value(b, false), value(a, true))
        }
    }
}

/// The device another one sits on and where on it, in words: "on -201M1, retracted", "in -101K1, slot 3".
fn seat(s: &crate::rework::Seat) -> Text {
    use crate::rework::SeatAt;
    let on = s.on.clone();
    match &s.at {
        SeatAt::Sensor(Some(at)) => text!("rework-seat-sensor", on, sensor_position(at)),
        SeatAt::Valve(position) => text!("rework-seat-position", on, position.to_string()),
        SeatAt::Slot(slot) => match slot_text(*slot) {
            Some(slot) => text!("rework-seat-slot", on, slot),
            None => text!("rework-seat", on),
        },
        SeatAt::Port(_) => text!("place-in-port", on),
        SeatAt::Sensor(None) | SeatAt::Device => text!("rework-seat", on),
    }
}

/// How a port is closed, in words: "plug", "silencer EW-GEN-SIL-8".
fn closed(c: &crate::rework::Closed) -> Text {
    use ew_schema::ClosureKind;
    let kind = match c.kind {
        ClosureKind::Plug => text!("rework-closure-plug"),
        ClosureKind::Silencer => text!("rework-closure-silencer"),
        ClosureKind::Blanked => text!("rework-closure-blanked"),
        ClosureKind::Unknown(_) => text!("rework-closure-other"),
    };
    match &c.part {
        Some(part) => text!("rework-closure-part", kind, part.clone()),
        None => kind,
    }
}

/// The input a plug sits in, in words: "I0.3 at -201K1".
fn plug_at(p: &crate::rework::PlugAt) -> Text {
    text!("rework-plug-at", p.input.clone(), p.station.clone())
}

/// An end of a bus cable as a text's argument: as the bus lists name it, a branch by its word.
pub(crate) fn bus_end(e: &crate::rework::BusEnd) -> TextArg {
    match e.at {
        ew_model::EndpointKey::Junction(_) => text!("rework-bus-branch").into(),
        ew_model::EndpointKey::Cp(..) => e.text.clone().into(),
    }
}

/// The changes of a rework row in words, joined by "; " (the Change cell).
pub fn rework_changes(changes: &[ReworkChange]) -> Text {
    let between = || text!("rework-changes-between");
    Text::bare(ew_l10n::List::new(
        changes.iter().map(|c| TextArg::from(rework_change(c))).collect(),
        between(),
        between(),
    ))
}

/// Why a row of the rework list is there (doc 13 §3.5): "104.4 at -104A1:L+, in the same twin ferrule, changed size",
/// "-104E2 is removed", "the size is set by potential 24V". `now` is the project as it is, whose devices a stale way
/// names by `name`.
pub fn rework_reason(now: &crate::Q, reason: &crate::ReworkReason, name: &crate::Naming) -> Text {
    use crate::{CarrierFate, FollowedFrom, LengthOf, ReworkReason};
    match reason {
        ReworkReason::PartnerPulled { at, partner } => {
            text!("rework-reason-partner-pulled", partner.clone(), at.clone())
        }
        ReworkReason::PartnerResized { at, partner, was } => {
            text!(
                "rework-reason-partner-resized",
                partner_arg(partner, was.as_deref()),
                at.clone()
            )
        }
        ReworkReason::PartnerLeft { at, partner, was } => {
            text!(
                "rework-reason-partner-left",
                partner_arg(partner, was.as_deref()),
                at.clone()
            )
        }
        ReworkReason::SiteApart {
            at,
            partner,
            was,
            partner_on_site: true,
        } => text!(
            "rework-reason-site-apart-partner",
            partner_arg(partner, was.as_deref()),
            at.clone()
        ),
        ReworkReason::SiteApart { at, partner, was, .. } => {
            text!(
                "rework-reason-site-apart-own",
                partner_arg(partner, was.as_deref()),
                at.clone()
            )
        }
        ReworkReason::Joined { at, wire } => text!("rework-reason-joined", wire.clone(), at.clone()),
        ReworkReason::ClampPulled { at, wire } => {
            text!("rework-reason-clamp-pulled", wire.clone(), at.clone())
        }
        ReworkReason::ClampResized { at, wire, was } => {
            text!(
                "rework-reason-clamp-resized",
                partner_arg(wire, was.as_deref()),
                at.clone()
            )
        }
        ReworkReason::ClampLeft { at, wire, was } => {
            text!(
                "rework-reason-clamp-left",
                partner_arg(wire, was.as_deref()),
                at.clone()
            )
        }
        ReworkReason::ClampPart(at) => text!("rework-reason-clamp-part", at.clone()),
        ReworkReason::Setting(setting) => {
            use crate::WorkshopSetting;
            let name = match setting {
                WorkshopSetting::Reserve => text!("workshop-setting-reserve"),
                WorkshopSetting::DoorLoop => text!("workshop-setting-door-loop"),
                WorkshopSetting::CutTo => text!("workshop-setting-cut-to"),
                WorkshopSetting::Ferrules => text!("workshop-setting-ferrules"),
                WorkshopSetting::TwoWires => text!("workshop-setting-two-wires"),
                WorkshopSetting::Stock => text!("workshop-setting-stock"),
            };
            text!("rework-reason-setting", name)
        }
        ReworkReason::DeviceGone(tag) => text!("rework-reason-device-gone", tag.clone()),
        ReworkReason::PartFollows(from) => match from {
            FollowedFrom::Shared(w) => text!("rework-reason-part-shared", w.join(", ")),
            FollowedFrom::Potential(p) => text!("rework-reason-part-potential", p.clone()),
            FollowedFrom::Rules => text!("rework-reason-part-rules"),
            FollowedFrom::Cable(c) => text!("rework-reason-part-cable", c.clone()),
            FollowedFrom::Stock => text!("rework-reason-part-stock"),
        },
        ReworkReason::Follows { size, from } => match (size, from) {
            (true, FollowedFrom::Shared(w)) => text!("rework-reason-size-shared", w.join(", ")),
            (false, FollowedFrom::Shared(w)) => text!("rework-reason-colour-shared", w.join(", ")),
            (true, FollowedFrom::Potential(p)) => text!("rework-reason-size-potential", p.clone()),
            (false, FollowedFrom::Potential(p)) => text!("rework-reason-colour-potential", p.clone()),
            (true, FollowedFrom::Rules) => text!("rework-reason-size-rules"),
            (false, FollowedFrom::Rules) => text!("rework-reason-colour-rules"),
            (true, FollowedFrom::Cable(c)) => text!("rework-reason-size-cable", c.clone()),
            (false, FollowedFrom::Cable(c)) => text!("rework-reason-colour-cable", c.clone()),
            (_, FollowedFrom::Stock) => text!("rework-reason-part-stock"),
        },
        ReworkReason::NotInStock { csa, colour } => {
            let kind: Vec<String> = [
                csa.as_ref().and_then(csa_with_unit),
                colour.as_ref().map(colour_text),
            ]
            .into_iter()
            .flatten()
            .collect();
            // A wire with neither: the stock gives a wire part by them, and so gives it none.
            if kind.is_empty() {
                text!("rework-reason-not-in-stock-bare")
            } else {
                text!("rework-reason-not-in-stock", TextArg::Measured(kind.join(" ")))
            }
        }
        ReworkReason::TooShort { of, by, to } => {
            let by = TextArg::Measured(mm_exact(i128::from(by.0)));
            match of {
                LengthOf::Wire => text!("rework-reason-too-short", by, to.clone()),
                LengthOf::Cable => text!("rework-reason-cable-too-short", by, to.clone()),
                LengthOf::Tube => text!("rework-reason-tube-too-short", by, to.clone()),
            }
        }
        ReworkReason::LengthUnknown(LengthOf::Wire) => text!("rework-reason-length-unknown"),
        ReworkReason::LengthUnknown(LengthOf::Cable) => text!("rework-reason-cable-reach"),
        ReworkReason::LengthUnknown(LengthOf::Tube) => text!("rework-reason-tube-reach"),
        ReworkReason::WayGone => text!("rework-reason-way-gone"),
        ReworkReason::Laid => text!("rework-reason-laid"),
        ReworkReason::Rerouted => text!("rework-reason-rerouted"),
        ReworkReason::WayStale(why) => text!("rework-reason-way-stale", stale_why(now, *why, name)),
        ReworkReason::Moved(tag) => text!("rework-reason-moved", tag.clone()),
        ReworkReason::Carrier(what, CarrierFate::Moved) => text!("rework-reason-moved", what.clone()),
        ReworkReason::Carrier(what, CarrierFate::Replaced) => text!("rework-reason-replaced", what.clone()),
        ReworkReason::Carrier(what, CarrierFate::Removed) => text!("rework-reason-device-gone", what.clone()),
        ReworkReason::StillThere(what) => text!("rework-reason-still-there", what.clone()),
        ReworkReason::LargerHole(true) => text!("rework-reason-larger-hole-thread"),
        ReworkReason::LargerHole(false) => text!("rework-reason-larger-hole"),
        ReworkReason::Waits(what) => {
            let step = crate::ReworkAction::RemoveDevice.step();
            text!("rework-reason-waits", what.clone(), step.number().to_string())
        }
    }
}

/// A row's reasons in words, joined as its changes are ([`rework_reason`]).
pub fn rework_reasons(now: &crate::Q, reasons: &[crate::ReworkReason], name: &crate::Naming) -> Text {
    let between = || text!("rework-changes-between");
    Text::bare(ew_l10n::List::new(
        reasons
            .iter()
            .map(|r| TextArg::from(rework_reason(now, r, name)))
            .collect(),
        between(),
        between(),
    ))
}

/// A device's places in words, joined as a row's changes are ([`device_place`]).
pub fn device_places(q: &crate::Q, places: &[crate::layout::DevicePlace], name: &crate::Naming) -> Text {
    let between = || text!("rework-changes-between");
    Text::bare(ew_l10n::List::new(
        (places.iter())
            .map(|p| TextArg::from(device_place(q, p, name)))
            .collect(),
        between(),
        between(),
    ))
}

/// What a list prints for the part of a cable that comes with the device tagged `tag` ([`crate::comes_with`]), in every
/// language: "comes with -201B1".
pub fn comes_with(tag: &str) -> MlText {
    in_languages(&text!("cable-comes-with", tag))
}

/// Where a cable's length comes from: "typed", "from part", "missing" (a source of a newer format too).
pub fn length_source(source: &LengthSource) -> Text {
    match source {
        LengthSource::Manual(_) => text!("length-source-typed"),
        LengthSource::FromPart => text!("length-source-from-part"),
        LengthSource::Missing | LengthSource::Unknown(_) => text!("length-source-missing"),
    }
}

/// Where a tube's length comes from (doc 11 §2.4 rule 5): "typed", "estimate", "missing".
pub fn tube_length_source(length: &crate::TubeLength) -> Text {
    match length {
        crate::TubeLength::Typed(_) => text!("length-source-typed"),
        crate::TubeLength::Estimate { .. } => text!("length-source-estimate"),
        crate::TubeLength::Missing => text!("length-source-missing"),
    }
}

/// A section divider's title (FR-PAG-009): "Section 1 - Page 100 - 199 - Wiring Definition", in every language of
/// the program and of the section's title ([`around_title`]).
pub fn divider_title(number: u16, (first, last): (u32, u32), title: &MlText) -> MlText {
    around_title(title, |t| {
        let (number, first, last, title): (TextArg, TextArg, TextArg, TextArg) = (
            number.to_string().into(),
            first.to_string().into(),
            last.to_string().into(),
            t.into(),
        );
        text!("divider-title", number, first, last, title)
    })
}

/// A section as the PDF's outline names it: "Section 1 - Wiring Definition", in every language of the program and of
/// the section's title ([`around_title`]).
pub fn section_title(number: u16, title: &MlText) -> MlText {
    around_title(title, |t| {
        let (number, title): (TextArg, TextArg) = (number.to_string().into(), t.into());
        text!("section-title", number, title)
    })
}

/// The languages the program has words for, then those of `title` beside them.
fn languages_with(title: &MlText) -> Vec<ew_mltext::LangTag> {
    let tags = crate::catalogue().tags();
    let mut tags: Vec<ew_mltext::LangTag> = tags.iter().filter_map(|t| t.parse().ok()).collect();
    for l in title.languages() {
        if !tags.contains(l) {
            tags.push(l.clone());
        }
    }
    tags
}

/// The program's words `words` around a title of the project's: one entry for each language the program has words for
/// and each language of `title`, the words in that language (else English), the title in its own (as a page prints
/// it, [`crate::text_in`]). A neutral title gives the program's languages.
fn around_title(title: &MlText, words: impl Fn(&str) -> Text) -> MlText {
    let catalogue = crate::catalogue();
    MlText::from_langs(languages_with(title).into_iter().map(|tag| {
        let text = words(crate::text_in(title, Some(&tag)));
        let printed = catalogue.text_or_english(&text, tag.as_str());
        (tag, printed)
    }))
}

/// A tube by its two ends (`-201U3-Q1:2 → -203Q1:A`).
pub fn tube_ends(from: impl Into<TextArg>, to: impl Into<TextArg>) -> Text {
    let (from, to): (TextArg, TextArg) = (from.into(), to.into());
    text!("tube-ends", from, to)
}

/// A junction by the frame cell it stands in ("the junction in C11").
pub fn junction_in(cell: impl Into<TextArg>) -> Text {
    let cell: TextArg = cell.into();
    text!("junction-in", cell)
}

/// A junction as the end of a tube ("tee").
pub fn tube_end_junction() -> Text {
    text!("tube-end-junction")
}

/// The medium `name` at the pressure `bar` ("Compressed air, 6 bar").
pub fn medium_at(name: impl Into<TextArg>, bar: ew_units::Dec3) -> Text {
    let name: TextArg = name.into();
    text!("medium-at", name, bar.to_string())
}

/// The medium `medium` behind a regulator that sets `bar` ("Compressed air, 6 bar → 2.5 bar").
pub fn medium_regulated(medium: impl Into<TextArg>, bar: ew_units::Dec3) -> Text {
    let medium: TextArg = medium.into();
    text!("medium-regulated", medium, TextArg::Measured(bar.to_string()))
}

/// The medium `name`, whose nominal pressure is `own`, as it stands at the pressure `bar`, as the page and the lists
/// print it ("Compressed air, 4 bar"): in every language of the program and of the name, the pressure as they print a
/// quantity in that language ([`writes_comma`]). A name that ends in the medium's own pressure says it once ("Air 6
/// bar", behind a regulator "Air, 4 bar"); a pressure of 0 is left out.
pub fn medium_standing(q: &crate::Q, name: &MlText, own: ew_units::Dec3, bar: ew_units::Dec3) -> MlText {
    MlText::from_langs(languages_with(name).into_iter().map(|tag| {
        let name = crate::text_in(name, Some(&tag));
        let said = crate::fluid_media::without_pressure(name, own);
        let text = match said {
            _ if bar == ew_units::Dec3::ZERO => name.to_owned(),
            Some(_) if bar == own => name.to_owned(),
            said => format!("{}, {} bar", said.unwrap_or(name), quantity(q, bar, &tag)),
        };
        (tag, text)
    }))
}

/// The medium's name `name` in each of its languages, without the medium's own pressure `own` where it ends in it.
pub(crate) fn medium_alone(name: &MlText, own: ew_units::Dec3) -> MlText {
    MlText::from_langs(languages_with(name).into_iter().map(|tag| {
        let name = crate::text_in(name, Some(&tag));
        let alone = crate::fluid_media::without_pressure(name, own).unwrap_or(name);
        (tag, alone.to_owned())
    }))
}

/// `text`, a measured value written with a point (`2.5 mm²`, `6×4`), with the decimal mark the project's pages print.
pub fn printed_measure(q: &crate::Q, text: String) -> String {
    if writes_comma(q, crate::print_language(q).as_ref()) {
        ew_l10n::render::decimal_with_comma(&text)
    } else {
        text
    }
}

/// The number `value` as the lists print a quantity in the language `tag` ([`writes_comma`]).
fn quantity(q: &crate::Q, value: ew_units::Dec3, tag: &ew_mltext::LangTag) -> String {
    let text = value.to_string();
    if writes_comma(q, Some(tag)) {
        ew_l10n::render::decimal_with_comma(&text)
    } else {
        text
    }
}

/// `text`, which holds measured values and no word, in every language of the program, each decimal point between two
/// digits written as the lists print a quantity in that language ([`writes_comma`]).
pub(crate) fn in_languages_with_quantities(q: &crate::Q, text: &str) -> MlText {
    let tags = crate::catalogue().tags().into_iter();
    MlText::from_langs(tags.filter_map(|t| {
        let tag: ew_mltext::LangTag = t.parse().ok()?;
        let text = if writes_comma(q, Some(&tag)) {
            ew_l10n::render::decimal_with_comma(text)
        } else {
            text.to_owned()
        };
        Some((tag, text))
    }))
}

/// `make`'s text of the number `value` in every language of the program, the number as the lists print a quantity in
/// that language.
pub(crate) fn in_languages_of_quantity(
    q: &crate::Q,
    value: ew_units::Dec3,
    make: impl Fn(String) -> Text,
) -> MlText {
    let catalogue = crate::catalogue();
    MlText::from_langs(catalogue.tags().into_iter().filter_map(|t| {
        let tag: ew_mltext::LangTag = t.parse().ok()?;
        let text = make(quantity(q, value, &tag));
        Some((tag, catalogue.text_or_english(&text, t)))
    }))
}

/// The vacuum a vacuum generator makes from the medium `medium` ("vacuum (from compressed air 6 bar)").
pub fn medium_vacuum(medium: impl Into<TextArg>) -> Text {
    let medium: TextArg = medium.into();
    text!("medium-vacuum", medium)
}

/// The air a valve vents ("exhaust").
pub fn medium_exhaust() -> Text {
    text!("medium-exhaust")
}

/// A channel kind in words (`DO`, `AI`, `counter`, `multi-function`): a signal code is the same in every language.
pub fn channel_kind(k: &ew_schema::ChannelKind) -> Text {
    use ew_schema::ChannelKind as K;
    match k {
        K::Di => text!("channel-kind-di"),
        K::Do => text!("channel-kind-do"),
        K::Ai => text!("channel-kind-ai"),
        K::Ao => text!("channel-kind-ao"),
        K::Counter => text!("channel-kind-counter"),
        K::IoLinkPort => text!("channel-kind-io-link"),
        K::PowerSupply => text!("channel-kind-supply"),
        K::MultiFunction => text!("channel-kind-multi-function"),
        K::Unknown(_) => text!("channel-kind-other"),
    }
}

/// A text style's name as the Text styles page lists it, the symbol editor offers it and EW-CORE-061 names it: a built-in
/// style by its name (`text-style-tag-main`, "Device tag"), a style a QElectroTech import made (`qet.<size>[.b][.i]`) as
/// imported text of its point size, any other style a project adds as a text style of this project. Never the key.
pub fn text_style_name(key: &str) -> Text {
    if let Some(rest) = key.strip_prefix("qet.") {
        let rest = rest.strip_suffix(".i").unwrap_or(rest);
        return match rest.strip_suffix(".b") {
            Some(size) => text!("text-style-imported-bold", size.to_owned()),
            None => text!("text-style-imported", rest.to_owned()),
        };
    }
    match key {
        "tag.main" => text!("text-style-tag-main"),
        "data.small" => text!("text-style-data-small"),
        "cp.small" => text!("text-style-cp-small"),
        "pin" => text!("text-style-pin"),
        "xref.device" => text!("text-style-xref-device"),
        "marker" => text!("text-style-marker"),
        "terminal" => text!("text-style-terminal"),
        "titleblock.notice" => text!("text-style-titleblock-notice"),
        "text.normal" => text!("text-style-text-normal"),
        "field.label" => text!("text-style-field-label"),
        "box.title" => text!("text-style-box-title"),
        "cover.table" => text!("text-style-cover-table"),
        "cover.title" => text!("text-style-cover-title"),
        "cover.subtitle" => text!("text-style-cover-subtitle"),
        "section.id" => text!("text-style-section-id"),
        "section.subtitle" => text!("text-style-section-subtitle"),
        _ => text!("text-style-own"),
    }
}

/// A PLC channel by its number and its module's tag ("channel 1 of -201U3").
pub fn channel_of_module(number: impl Into<TextArg>, module: impl Into<TextArg>) -> Text {
    let (number, module): (TextArg, TextArg) = (number.into(), module.into());
    text!("channel-of-module", number, module)
}

/// A record by its kind with its article only (`a device`… `an enclosure`, a representation `a symbol`, a connection `a
/// connection`, which can be a wire, a cable core, a bridge, a bus line or a tube), for a sentence, where no model is at
/// hand: the one table of a record kind's words ([`record_words`]). A kind of a newer format is `an item`
/// ([`record_other`]).
pub fn record(kind: Kind) -> Text {
    let [with_article, _, _] = record_words(Some(kind));
    with_article
}

/// A record kind's name, the bare noun (`device`, `structure node`, a representation `symbol`): what a cell, a column,
/// a heading or a label shows, with the capital it needs ([`record`]'s word without its article).
pub fn record_name(kind: Kind) -> Text {
    let [_, name, _] = record_words(Some(kind));
    name
}

/// The words of the record kind named `name` (`potential_def`), as [`record_words`] holds them; a name no kind has is
/// an item.
pub fn record_words_named(name: &str) -> [Text; 3] {
    record_words(Kind::from_name(name))
}

/// The three forms of a record kind's words, with its article, its name and its plural: the one table ([`record`],
/// [`record_name`], [`record_words_named`]).
fn record_words(kind: Option<Kind>) -> [Text; 3] {
    match kind {
        Some(Kind::Project) => [
            text!("record-project"),
            text!("record-project-name"),
            text!("record-project-names"),
        ],
        Some(Kind::PlcConfigProject) => [
            text!("record-plc-config-project"),
            text!("record-plc-config-project-name"),
            text!("record-plc-config-project-names"),
        ],
        Some(Kind::LogicalNet) => [
            text!("record-logical-net"),
            text!("record-logical-net-name"),
            text!("record-logical-net-names"),
        ],
        Some(Kind::PhysicalNet) => [
            text!("record-physical-net"),
            text!("record-physical-net-name"),
            text!("record-physical-net-names"),
        ],
        Some(Kind::Medium) => [
            text!("record-medium"),
            text!("record-medium-name"),
            text!("record-medium-names"),
        ],
        Some(Kind::ImportLineage) => [
            text!("record-import-lineage"),
            text!("record-import-lineage-name"),
            text!("record-import-lineage-names"),
        ],
        Some(Kind::StructureNode) => [
            text!("record-structure-node"),
            text!("record-structure-node-name"),
            text!("record-structure-node-names"),
        ],
        Some(Kind::Section) => [
            text!("record-section"),
            text!("record-section-name"),
            text!("record-section-names"),
        ],
        Some(Kind::ExternalRef) => [
            text!("record-external-ref"),
            text!("record-external-ref-name"),
            text!("record-external-ref-names"),
        ],
        Some(Kind::Page) => [
            text!("record-page"),
            text!("record-page-name"),
            text!("record-page-names"),
        ],
        Some(Kind::Device) => [
            text!("record-device"),
            text!("record-device-name"),
            text!("record-device-names"),
        ],
        Some(Kind::Function) => [
            text!("record-function"),
            text!("record-function-name"),
            text!("record-function-names"),
        ],
        Some(Kind::Representation) => [
            text!("record-representation"),
            text!("record-representation-name"),
            text!("record-representation-names"),
        ],
        Some(Kind::Connection) => [
            text!("record-connection"),
            text!("record-connection-name"),
            text!("record-connection-names"),
        ],
        Some(Kind::Junction) => [
            text!("record-junction"),
            text!("record-junction-name"),
            text!("record-junction-names"),
        ],
        Some(Kind::Conductor) => [
            text!("record-conductor"),
            text!("record-conductor-name"),
            text!("record-conductor-names"),
        ],
        Some(Kind::Channel) => [
            text!("record-channel"),
            text!("record-channel-name"),
            text!("record-channel-names"),
        ],
        Some(Kind::PotentialDef) => [
            text!("record-potential-def"),
            text!("record-potential-def-name"),
            text!("record-potential-def-names"),
        ],
        Some(Kind::NetDef) => [
            text!("record-net-def"),
            text!("record-net-def-name"),
            text!("record-net-def-names"),
        ],
        Some(Kind::MediumDef) => [
            text!("record-medium-def"),
            text!("record-medium-def-name"),
            text!("record-medium-def-names"),
        ],
        Some(Kind::Bond) => [
            text!("record-bond"),
            text!("record-bond-name"),
            text!("record-bond-names"),
        ],
        Some(Kind::DeviceLink) => [
            text!("record-device-link"),
            text!("record-device-link-name"),
            text!("record-device-link-names"),
        ],
        Some(Kind::PageItem) => [
            text!("record-page-item"),
            text!("record-page-item-name"),
            text!("record-page-item-names"),
        ],
        Some(Kind::StructureBox) => [
            text!("record-structure-box"),
            text!("record-structure-box-name"),
            text!("record-structure-box-names"),
        ],
        Some(Kind::ReportBlock) => [
            text!("record-report-block"),
            text!("record-report-block-name"),
            text!("record-report-block-names"),
        ],
        Some(Kind::MacroInstance) => [
            text!("record-macro-instance"),
            text!("record-macro-instance-name"),
            text!("record-macro-instance-names"),
        ],
        Some(Kind::PlaceholderGroup) => [
            text!("record-placeholder-group"),
            text!("record-placeholder-group-name"),
            text!("record-placeholder-group-names"),
        ],
        Some(Kind::LayoutSpace) => [
            text!("record-layout-space"),
            text!("record-layout-space-name"),
            text!("record-layout-space-names"),
        ],
        Some(Kind::Enclosure) => [
            text!("record-enclosure"),
            text!("record-enclosure-name"),
            text!("record-enclosure-names"),
        ],
        Some(Kind::MountingSurface) => [
            text!("record-mounting-surface"),
            text!("record-mounting-surface-name"),
            text!("record-mounting-surface-names"),
        ],
        Some(Kind::Carrier) => [
            text!("record-carrier"),
            text!("record-carrier-name"),
            text!("record-carrier-names"),
        ],
        Some(Kind::Placement) => [
            text!("record-placement"),
            text!("record-placement-name"),
            text!("record-placement-names"),
        ],
        Some(Kind::RouteOverride) => [
            text!("record-route-override"),
            text!("record-route-override-name"),
            text!("record-route-override-names"),
        ],
        Some(Kind::CommittedRoute) => [
            text!("record-committed-route"),
            text!("record-committed-route-name"),
            text!("record-committed-route-names"),
        ],
        Some(Kind::RoutingPath) => [
            text!("record-routing-path"),
            text!("record-routing-path-name"),
            text!("record-routing-path-names"),
        ],
        Some(Kind::SurfaceFeature) => [
            text!("record-surface-feature"),
            text!("record-surface-feature-name"),
            text!("record-surface-feature-names"),
        ],
        Some(Kind::Revision) => [
            text!("record-revision"),
            text!("record-revision-name"),
            text!("record-revision-names"),
        ],
        Some(Kind::Waiver) => [
            text!("record-waiver"),
            text!("record-waiver-name"),
            text!("record-waiver-names"),
        ],
        Some(Kind::Comment) => [
            text!("record-comment"),
            text!("record-comment-name"),
            text!("record-comment-names"),
        ],
        Some(Kind::Transmittal) => [
            text!("record-transmittal"),
            text!("record-transmittal-name"),
            text!("record-transmittal-names"),
        ],
        Some(Kind::ExchangeRecord) => [
            text!("record-exchange-record"),
            text!("record-exchange-record-name"),
            text!("record-exchange-record-names"),
        ],
        Some(Kind::ForeignId) => [
            text!("record-foreign-id"),
            text!("record-foreign-id-name"),
            text!("record-foreign-id-names"),
        ],
        Some(Kind::ImportRun) => [
            text!("record-import-run"),
            text!("record-import-run-name"),
            text!("record-import-run-names"),
        ],
        Some(Kind::Conflict) => [
            text!("record-conflict"),
            text!("record-conflict-name"),
            text!("record-conflict-names"),
        ],
        Some(Kind::Part) => [
            text!("record-part"),
            text!("record-part-name"),
            text!("record-part-names"),
        ],
        Some(Kind::Symbol) => [
            text!("record-symbol"),
            text!("record-symbol-name"),
            text!("record-symbol-names"),
        ],
        Some(Kind::Fndef) => [
            text!("record-fndef"),
            text!("record-fndef-name"),
            text!("record-fndef-names"),
        ],
        Some(Kind::Form) => [
            text!("record-form"),
            text!("record-form-name"),
            text!("record-form-names"),
        ],
        Some(Kind::Macro) => [
            text!("record-macro"),
            text!("record-macro-name"),
            text!("record-macro-names"),
        ],
        Some(Kind::Manufacturer) => [
            text!("record-manufacturer"),
            text!("record-manufacturer-name"),
            text!("record-manufacturer-names"),
        ],
        Some(Kind::PlcProfile) => [
            text!("record-plc-profile"),
            text!("record-plc-profile-name"),
            text!("record-plc-profile-names"),
        ],
        Some(Kind::MachineProfile) => [
            text!("record-machine-profile"),
            text!("record-machine-profile-name"),
            text!("record-machine-profile-names"),
        ],
        Some(Kind::LabelProfile) => [
            text!("record-label-profile"),
            text!("record-label-profile-name"),
            text!("record-label-profile-names"),
        ],
        _ => [
            text!("record-other"),
            text!("record-other-name"),
            text!("record-other-names"),
        ],
    }
}

/// A record of a kind this build does not word ("an item").
pub fn record_other() -> Text {
    text!("record-other")
}

/// The category of an open item: a value still to be decided, a device without a part, a device not placed, a
/// connection point not connected, a cable without a length.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpenItem {
    /// "TBD value".
    TbdValue,
    /// "Device without part".
    DeviceWithoutPart,
    /// "Unplaced device".
    UnplacedDevice,
    /// "Unconnected connection point".
    UnconnectedCp,
    /// "Missing length".
    MissingLength,
}

/// The category of an open item, as the list of open items prints it ("TBD value").
pub fn open_item(category: OpenItem) -> Text {
    match category {
        OpenItem::TbdValue => text!("open-item-tbd-value"),
        OpenItem::DeviceWithoutPart => text!("open-item-device-without-part"),
        OpenItem::UnplacedDevice => text!("open-item-unplaced-device"),
        OpenItem::UnconnectedCp => text!("open-item-unconnected-cp"),
        OpenItem::MissingLength => text!("open-item-missing-length"),
    }
}

/// A mount kind in words, as every text names one (the refusals of the `layout.*` commands, the Unplaced devices
/// navigator's Mount column, the checks, the layout tool's texts): a rail profile as printed ("TS 35×7.5", the same in
/// every language), "screw-mounted", "in a cut-out", "busbar adapter", "mounted on another device", "not mounted"; a kind
/// of a newer format by its stored name.
pub fn mount_kind(kind: &MountKind) -> Text {
    match kind {
        MountKind::Ts35x7_5 => Text::bare(TextArg::Plain("TS 35\u{d7}7.5".into())),
        MountKind::Ts35x15 => Text::bare(TextArg::Plain("TS 35\u{d7}15".into())),
        MountKind::Ts32 => Text::bare(TextArg::Plain("TS 32".into())),
        MountKind::Ts15 => Text::bare(TextArg::Plain("TS 15".into())),
        MountKind::Screw => text!("mount-screw"),
        MountKind::BusbarAdapter => text!("mount-busbar-adapter"),
        MountKind::DoorCutout => text!("mount-door-cutout"),
        MountKind::OnParent => text!("mount-on-parent"),
        MountKind::None => text!("mount-none"),
        MountKind::Unknown(v) => Text::bare(TextArg::Plain(v.to_string())),
    }
}

/// A carrier's label as it stands alone (a legend cell, a Properties row, a ghost's chip, a hole's owner): "Rail 1",
/// "Duct 3".
pub fn carrier_label(label: crate::layout::CarrierLabel) -> Text {
    match label.kind {
        crate::layout::CarrierLabelKind::Rail => text!("carrier-rail", label.n.to_string()),
        crate::layout::CarrierLabelKind::Duct => text!("carrier-duct", label.n.to_string()),
    }
}

/// A carrier's label inside a sentence (doc 16a §8, sentence case): "rail 1", "duct 3".
pub fn carrier_in_sentence(label: crate::layout::CarrierLabel) -> Text {
    match label.kind {
        crate::layout::CarrierLabelKind::Rail => text!("carrier-rail-in-sentence", label.n.to_string()),
        crate::layout::CarrierLabelKind::Duct => text!("carrier-duct-in-sentence", label.n.to_string()),
    }
}

/// A surface of a cabinet in words as it stands alone (doc 12 §2.8): "Mounting plate", "Door", of two doors "Left
/// door" and "Right door", of three or more "Door 1" … from the left, "Left side", "Right side", "Top", "Bottom";
/// "Surface" for a kind of a newer format. `door` is a door's place from the left, `doors` how many the cabinet has.
pub fn surface_word(kind: &SurfaceKind, door: Option<usize>, doors: usize) -> Text {
    match kind {
        SurfaceKind::Plate => text!("surface-plate"),
        SurfaceKind::Door => match (doors, door.unwrap_or(0)) {
            (0 | 1, _) => text!("surface-door"),
            (2, 0) => text!("surface-door-left"),
            (2, _) => text!("surface-door-right"),
            (_, i) => text!("surface-door-n", (i + 1).to_string()),
        },
        SurfaceKind::Left => text!("surface-left"),
        SurfaceKind::Right => text!("surface-right"),
        SurfaceKind::Top => text!("surface-top"),
        SurfaceKind::Bottom => text!("surface-bottom"),
        SurfaceKind::Unknown(_) => text!("surface-other"),
    }
}

/// A surface inside a sentence with its article: "the mounting plate", "the left door", "door 3".
pub fn surface_the(kind: &SurfaceKind, door: Option<usize>, doors: usize) -> Text {
    match kind {
        SurfaceKind::Plate => text!("surface-the-plate"),
        SurfaceKind::Door => match (doors, door.unwrap_or(0)) {
            (0 | 1, _) => text!("surface-the-door"),
            (2, 0) => text!("surface-the-door-left"),
            (2, _) => text!("surface-the-door-right"),
            (_, i) => text!("surface-the-door-n", (i + 1).to_string()),
        },
        SurfaceKind::Left => text!("surface-the-left"),
        SurfaceKind::Right => text!("surface-the-right"),
        SurfaceKind::Top => text!("surface-the-top"),
        SurfaceKind::Bottom => text!("surface-the-bottom"),
        SurfaceKind::Unknown(_) => text!("surface-the-other"),
    }
}

/// A surface after its cabinet's tag, as the page's Surface row and a refusal name it: "-UC1 mounting plate",
/// "-UC1 door", "-UC1 left door", "-UC1 door 3".
pub fn surface_of(tag: impl Into<TextArg>, kind: &SurfaceKind, door: Option<usize>, doors: usize) -> Text {
    let tag = tag.into();
    match kind {
        SurfaceKind::Plate => text!("surface-of-plate", tag),
        SurfaceKind::Door => match (doors, door.unwrap_or(0)) {
            (0 | 1, _) => text!("surface-of-door", tag),
            (2, 0) => text!("surface-of-door-left", tag),
            (2, _) => text!("surface-of-door-right", tag),
            (_, i) => text!("surface-of-door-n", tag, (i + 1).to_string()),
        },
        SurfaceKind::Left => text!("surface-of-left", tag),
        SurfaceKind::Right => text!("surface-of-right", tag),
        SurfaceKind::Top => text!("surface-of-top", tag),
        SurfaceKind::Bottom => text!("surface-of-bottom", tag),
        SurfaceKind::Unknown(_) => text!("surface-of-other", tag),
    }
}

/// How a surface is seen on its page and its drawings: "seen from the front", "seen from outside", "seen from
/// below; the door's edge at the top".
pub fn surface_seen(kind: &SurfaceKind) -> Text {
    match kind {
        SurfaceKind::Plate | SurfaceKind::Unknown(_) => text!("surface-seen-front"),
        SurfaceKind::Door => text!("surface-seen-outside"),
        SurfaceKind::Left => text!("surface-seen-left"),
        SurfaceKind::Right => text!("surface-seen-right"),
        SurfaceKind::Top => text!("surface-seen-above"),
        SurfaceKind::Bottom => text!("surface-seen-below"),
    }
}

/// The caption under a surface's drawing: "Mounting plate, seen from the front", "Door, seen from outside".
pub fn surface_caption(kind: &SurfaceKind, door: Option<usize>, doors: usize) -> Text {
    text!(
        "surface-caption",
        surface_word(kind, door, doors),
        surface_seen(kind)
    )
}

/// A corner of a sheet as a choice names it: "Bottom left", "Top right"; a corner of a newer format as the
/// bottom-left one, which is what a build reads it as.
pub fn corner(c: &Corner) -> Text {
    match c {
        Corner::BottomLeft | Corner::Unknown(_) => text!("corner-bottom-left"),
        Corner::BottomRight => text!("corner-bottom-right"),
        Corner::TopLeft => text!("corner-top-left"),
        Corner::TopRight => text!("corner-top-right"),
    }
}

/// Things on a face counted by the word a person has for their kind (doc 12-3d §12.6): "4 devices", "1 cable gland",
/// "2 holes", "1 rail", "3 ducts".
pub fn things_counted(kind: crate::layout::ThingKind, n: usize) -> Text {
    use crate::layout::ThingKind;
    let key = match kind {
        ThingKind::Device => "thing-devices",
        ThingKind::Gland => "thing-glands",
        ThingKind::Hole => "thing-holes",
        ThingKind::Rail => "thing-rails",
        ThingKind::Duct => "thing-ducts",
    };
    Text::checked_by_macro(
        key,
        crate::text_english(key).unwrap_or("?"),
        Some(crate::catalogue),
        Vec::new(),
    )
    .with("count", if n == 1 { "one" } else { "many" })
    .with("n", n.to_string())
}

/// A selection of things on a face by their kinds counted, in the kinds' order: "4 devices, 3 cable glands".
pub fn things_words(kinds: &[(crate::layout::ThingKind, usize)]) -> Text {
    let comma = || Text::bare(TextArg::Plain(", ".to_owned()));
    let items = kinds
        .iter()
        .map(|(k, n)| TextArg::from(things_counted(*k, *n)))
        .collect();
    Text::bare(ew_l10n::List::new(items, comma(), comma()))
}

/// Parts of a kind as a heading of many names them ("Terminals", "End brackets"): the list of Parts and the order
/// list's headings (doc 13 §3.7); "Other parts" for a kind of a newer format.
pub fn part_kind_plural(kind: &ew_schema::PartKind) -> Text {
    use ew_schema::PartKind as K;
    match kind {
        K::Device => text!("part-kind-device-plural"),
        K::Terminal => text!("part-kind-terminal-plural"),
        K::Cable => text!("part-kind-cable-plural"),
        K::Wire => text!("part-kind-wire-plural"),
        K::Ferrule => text!("part-kind-ferrule-plural"),
        K::Marker => text!("part-kind-marker-plural"),
        K::Duct => text!("part-kind-duct-plural"),
        K::Rail => text!("part-kind-rail-plural"),
        K::Busbar => text!("part-kind-busbar-plural"),
        K::EndBracket => text!("part-kind-end-bracket-plural"),
        K::Enclosure => text!("part-kind-enclosure-plural"),
        K::MountingPlate => text!("part-kind-mounting-plate-plural"),
        K::Tube => text!("part-kind-tube-plural"),
        K::Accessory => text!("part-kind-accessory-plural"),
        K::Configured => text!("part-kind-configured-plural"),
        K::Gland => text!("part-kind-gland-plural"),
        K::Unknown(_) => text!("part-kind-other-plural"),
    }
}

/// A door's hinge side as a choice names it: "Left", "Right".
pub fn hinge(h: &Hinge) -> Text {
    match h {
        Hinge::Right => text!("hinge-right"),
        Hinge::Left | Hinge::Unknown(_) => text!("hinge-left"),
    }
}

/// The word a door's page writes beside its hinge: "Hinge".
pub fn hinge_word() -> Text {
    text!("hinge-word")
}

/// A template's file name without its extension: "+CAB Door template" (doc 13 §9.1).
pub fn template_file(location: &str, surface: &str) -> Text {
    text!("template-file", location, surface)
}

/// The words of an edge at a template's corner (`left`, `right`, `top`, `bottom`) of the surface `surface` (of kind
/// `kind`) in lower case: "Lay this edge on the left edge of the door". The top and the bottom, seen from another side
/// than the fitter stands at, name their edges as he stands at the door: the left and the right edge by the cabinet's
/// side, the others as its back edge and its door's edge (the bottom's page shows the door's edge at the top, the top's
/// at the bottom).
pub fn template_edge(edge: &str, kind: &SurfaceKind, surface: &str) -> Text {
    let door_at_top = match kind {
        SurfaceKind::Bottom => Some(true),
        SurfaceKind::Top => Some(false),
        _ => None,
    };
    match (edge, door_at_top) {
        ("right", Some(_)) => text!("template-edge-side-right", surface),
        ("left", Some(_)) => text!("template-edge-side-left", surface),
        ("top", Some(true)) | ("bottom", Some(false)) => text!("template-edge-door", surface),
        ("top" | "bottom", Some(_)) => text!("template-edge-back", surface),
        ("right", None) => text!("template-edge-right", surface),
        ("top", None) => text!("template-edge-top", surface),
        ("bottom", None) => text!("template-edge-bottom", surface),
        _ => text!("template-edge-left", surface),
    }
}

/// A template sheet's first band line: "SAMPLE · +CAB Door, seen from outside · V1.0".
pub fn template_band_what(project: &str, location: &str, caption: &str, revision: &str) -> Text {
    text!("template-band-what", project, location, caption, revision)
}

/// A template sheet's place: "Sheet 4 of 5, row 2, column 1: 0–180 mm from the left edge, 255–510 mm from the top
/// edge"; `x_edge` and `y_edge` are `left`/`right` and `top`/`bottom`.
#[allow(clippy::too_many_arguments)]
pub fn template_band_sheet(
    n: u32,
    of: usize,
    row: u32,
    col: u32,
    (x0, x1): (&str, &str),
    x_edge: &str,
    (y0, y1): (&str, &str),
    y_edge: &str,
) -> Text {
    let edge = |e: &str| match e {
        "right" => text!("word-edge-right"),
        "top" => text!("word-edge-top"),
        "bottom" => text!("word-edge-bottom"),
        _ => text!("word-edge-left"),
    };
    text!(
        "template-band-sheet",
        n.to_string(),
        of.to_string(),
        row.to_string(),
        col.to_string(),
        TextArg::Measured(x0.to_owned()),
        TextArg::Measured(x1.to_owned()),
        edge(x_edge),
        TextArg::Measured(y0.to_owned()),
        TextArg::Measured(y1.to_owned()),
        edge(y_edge)
    )
}

/// A template sheet's datum line: "Hole table: X and Y from the bottom-left corner, marked 0".
pub fn template_band_datum(corner: &Corner) -> Text {
    text!("template-band-datum", corner_in_sentence(corner))
}

/// A template's first sheet's line for the holes no sheet holds whole: "Drawn across the sheets, with the centre and the
/// corners crossed on each: H5, H7".
pub fn template_band_larger(holes: &[u32]) -> Text {
    let list: Vec<String> = holes.iter().map(|n| format!("H{n}")).collect();
    text!("template-band-larger", list.join(", "))
}

/// How a template sheet joins the printed sheets on its left and below it, as the paper shows them (doc 13 §9.1): "Join:
/// lay the dashed edges on the tinted 10 mm of sheet 3 on the left and of sheet 5 below"; `None` for a sheet with
/// neither.
pub fn template_band_joins(left: Option<u32>, below: Option<u32>) -> Option<Text> {
    let overlap = mm_tenth_short(i128::from(crate::layout::TEMPLATE_OVERLAP.0));
    Some(match (left, below) {
        (Some(l), Some(b)) => text!("template-band-joins-both", overlap, l.to_string(), b.to_string()),
        (Some(l), None) => text!("template-band-joins-left", overlap, l.to_string()),
        (None, Some(b)) => text!("template-band-joins-below", overlap, b.to_string()),
        (None, None) => return None,
    })
}

/// The join line of a template sheet that lies under its neighbours: "Join: the sheets beside it lie on its tinted
/// 10 mm".
pub fn template_band_joined() -> Text {
    text!(
        "template-band-joined",
        mm_tenth_short(i128::from(crate::layout::TEMPLATE_OVERLAP.0))
    )
}

/// The words of a template's 100 mm bar.
pub fn template_bar() -> Text {
    text!("template-bar")
}

/// A drilling DXF's datum text: "0,0: bottom-left corner of the door, seen from outside".
pub fn drill_datum(corner: &Corner, surface: &str, seen: Text) -> Text {
    text!("drill-datum", corner_in_sentence(corner), surface, seen)
}

/// The words the top's and the bottom's page write at the edge that meets the door: "Door's edge".
pub fn door_edge_word() -> Text {
    text!("door-edge-word")
}

/// How a hole is made, as the hole table's Hole cell and a hole's Properties say it (doc 13 §9.2): "Ø 22.3", "Ø 4.2,
/// tap M5", "92 × 92, R 2"; a diameter to the 0.1 mm, a rectangle's sides to the millimetre.
pub fn made(m: &crate::layout::Made) -> Text {
    use crate::layout::Made;
    let d = |n: Nm| format!("\u{d8} {}", mm_tenth(i128::from(n.0)));
    match m {
        Made::Drill { d: n } | Made::Punch { d: n } => Text::bare(TextArg::Measured(d(*n))),
        Made::Tap { drill, screw } => text!(
            "made-tap",
            TextArg::Measured(mm_tenth(i128::from(drill.0))),
            screw
                .mm()
                .map_or_else(|| format!("{screw:?}"), |n| format!("M{n}"))
        ),
        Made::Cut { w, h, r } => {
            let side = |n: Nm| mm_tenth_short(i128::from(n.0));
            let sides = format!("{} \u{d7} {}", side(*w), side(*h));
            Text::bare(TextArg::Measured(match r {
                Some(r) => format!("{sides}, R {}", side(*r)),
                None => sides,
            }))
        }
    }
}

/// A hole's kind and size, as the hole table's What cell says it (doc 13 §9.2): "Round cut-out 22 mm", "Fixing M5",
/// "Gland M20", "Hole Ø 6", "Rectangular cut-out 92 × 92"; a hole of a newer format by its stored form.
pub fn hole_what(hole: &ew_schema::Hole) -> Text {
    use ew_schema::Hole;
    let mm = |n: Nm| TextArg::Measured(mm_tenth_short(i128::from(n.0)));
    match hole {
        Hole::Round { d } => text!("hole-what-round", mm(*d)),
        Hole::Fixing(_) => text!("hole-what-fixing", hole.to_string()),
        Hole::Cutout(_) => text!("hole-what-cutout", hole.to_string()),
        Hole::Gland(_) => text!("hole-what-gland", hole.to_string()),
        Hole::Rect { w, h, .. } => text!("hole-what-rect", mm(*w), mm(*h)),
        Hole::Unknown(_) => Text::bare(TextArg::Plain(hole.to_string())),
    }
}

/// A corner inside a sentence: "bottom-left", "top-right" (the hole table's heading, the drawings' band).
pub fn corner_in_sentence(c: &Corner) -> Text {
    match c {
        Corner::BottomLeft | Corner::Unknown(_) => text!("corner-in-sentence-bottom-left"),
        Corner::BottomRight => text!("corner-in-sentence-bottom-right"),
        Corner::TopLeft => text!("corner-in-sentence-top-left"),
        Corner::TopRight => text!("corner-in-sentence-top-right"),
    }
}

/// The heading of a surface's holes in the hole table (doc 13 §9.2): "Door 600 × 800 mm, page 904, seen from outside,
/// measured from the bottom-left corner"; without the size where the surface has none.
pub fn hole_table_heading(
    surface: Text,
    size: Option<(Nm, Nm)>,
    folio: &str,
    seen: Text,
    corner: &Corner,
) -> Text {
    let corner = corner_in_sentence(corner);
    match size {
        Some((w, h)) => text!(
            "hole-table-heading-sized",
            surface,
            format!(
                "{} \u{d7} {}",
                mm_tenth_short(i128::from(w.0)),
                mm_tenth_short(i128::from(h.0))
            ),
            folio,
            seen,
            corner
        ),
        None => text!("hole-table-heading", surface, folio, seen, corner),
    }
}

/// The end of a rail its positions are measured from, inside a sentence: "left end", "lower end".
pub fn rail_start(s: crate::layout::RailStart) -> Text {
    use crate::layout::RailStart;
    match s {
        RailStart::Left => text!("rail-start-left"),
        RailStart::Right => text!("rail-start-right"),
        RailStart::Bottom => text!("rail-start-bottom"),
        RailStart::Top => text!("rail-start-top"),
    }
}

/// The holes a device sits in, after its place: ", in hole H5", ", in holes H1, H2, H8"; empty for none.
pub fn place_holes(holes: &[u32]) -> Text {
    let numbers = holes
        .iter()
        .map(|n| format!("H{n}"))
        .collect::<Vec<_>>()
        .join(", ");
    match holes.len() {
        0 => Text::bare(TextArg::Plain(String::new())),
        1 => text!("place-hole", numbers),
        _ => text!("place-holes", numbers),
    }
}

/// A surface by its word alone: "Door", "Mounting plate".
pub fn surface_name(q: &crate::Q, surface: ew_ids::Id<ew_schema::MountingSurface>) -> Text {
    crate::layout::face_of(q, surface).map_or_else(
        || text!("surface-other"),
        |f| surface_word(&f.kind, f.door, f.doors),
    )
}

/// An enclosure by its tag in a list of the whole project: its short tag, its full designation where another enclosure
/// of the project has the same short one ("+CAB-UC1" beside "+FLD-UC1").
pub fn enclosure_tag(q: &crate::Q, enclosure: ew_ids::Id<ew_schema::Enclosure>) -> String {
    let enclosures = q.table::<ew_schema::Enclosure>();
    let Some(device) = enclosures.get(enclosure).map(|e| e.device) else {
        return String::new();
    };
    let short = crate::short_tag(q, device);
    let alike =
        (enclosures.iter()).any(|(_, e)| e.device != device && crate::short_tag(q, e.device) == short);
    match q.get::<crate::DeviceTag>(device).as_ref() {
        Some(tag) if alike => tag.full.clone(),
        _ => short,
    }
}

/// Whether the lists name the enclosure of a place: the project has more than one, each with its own door, bottom and
/// Rail 1.
pub fn names_enclosures(q: &crate::Q) -> bool {
    q.table::<ew_schema::Enclosure>().len() > 1
}

/// A surface as every list of the project heads it: "Mounting plate", after its enclosure's tag where the project has
/// more than one ("-UC2 mounting plate", [`names_enclosures`]).
pub fn surface_heading(q: &crate::Q, surface: ew_ids::Id<ew_schema::MountingSurface>) -> Text {
    if names_enclosures(q) {
        Text::bare(surface_words(q, surface))
    } else {
        surface_name(q, surface)
    }
}

/// The page number of a surface's first layout page; `None` for a surface no layout page shows.
pub fn surface_folio(q: &crate::Q, surface: ew_ids::Id<ew_schema::MountingSurface>) -> Option<String> {
    let page = crate::layout::surface_page(q, surface)?;
    let order = q.get::<crate::DrawnPageOrder>(());
    order.entry(crate::PageRef::Drawn(page)).map(|e| e.folio.clone())
}

/// A surface as the papers name it, by its heading ([`surface_heading`]) and its first layout page: "Door, page 904"
/// (the rework list's places); one no layout page shows by its cabinet: "Door of +CAB2".
pub fn surface_on_page(q: &crate::Q, surface: ew_ids::Id<ew_schema::MountingSurface>) -> Text {
    let word = surface_heading(q, surface);
    if let Some(folio) = surface_folio(q, surface) {
        return text!("surface-on-page", word, folio);
    }
    let space = (q.table::<ew_schema::MountingSurface>().get(surface))
        .and_then(|s| q.table::<ew_schema::Enclosure>().get(s.enclosure))
        .map(|e| e.space);
    match space.map(|s| crate::layout::cabinet_name(q, s)) {
        Some(cabinet) => text!("surface-in-cabinet", word, cabinet),
        None => word,
    }
}

/// A rail or a duct as a list of the whole project names it: "Rail 1 · Mounting plate, page 902", since its label counts
/// on its own surface ([`crate::layout::carrier_labels`]) and the next cabinet, or the door, has a Rail 1 too; `None`
/// for a carrier without a label.
pub fn carrier_on_page(q: &crate::Q, carrier: ew_ids::Id<ew_schema::Carrier>) -> Option<Text> {
    let label = crate::layout::carrier_label(q, carrier)?;
    let surface = q.table::<ew_schema::Carrier>().get(carrier)?.surface;
    Some(text!(
        "carrier-on-page",
        carrier_label(label),
        surface_on_page(q, surface)
    ))
}

/// "centre at 100" (device without a width) or "from 100" (strip of unknown length): where a thing without a width
/// stands along its rail (doc 13 §6.1), shared by the assembly list, the rework list and device labels.
pub fn rail_point_at(at: i128, strip: bool) -> Text {
    if strip {
        text!("place-from-at", mm(at))
    } else {
        text!("place-centre-at", mm(at))
    }
}

/// Along a rail, before "mm from its left end": `from–to` when sized, `starts <start>` for a strip of unknown length
/// (never a second "from"), or `centre at <mid>` for a device without a width.
pub(crate) fn rail_span(from: i128, to: i128, unknown: bool, strip: bool) -> Text {
    let at = (from + to).div_euclid(2);
    if unknown && strip {
        text!("place-starts-at", mm(at))
    } else if unknown {
        rail_point_at(at, false)
    } else {
        text!("place-span", mm(from), mm(to))
    }
}

/// A place of a device in the layout (doc 13 §6.1), as the rework list's Mount device and Remove device rows name it,
/// in the assembly list's words: "Rail 2 · Mounting plate, page 902 · 25–70 mm from its left end", "Rail 1 · Mounting
/// plate, page 902 · centre at 100 mm from its left end", "Rail 2 · Mounting plate, page 902 · starts 100 mm from its
/// left end" (strip of unknown length), "Door, page 904 · X 360, Y 560 mm from its bottom-left corner, in hole H5".
/// The device it stands on is written by `name`.
pub fn device_place(q: &crate::Q, place: &crate::layout::DevicePlace, name: &crate::Naming) -> Text {
    use crate::layout::DevicePlace;
    match place {
        DevicePlace::Rail {
            surface,
            number,
            start,
            from,
            to,
            unknown,
            strip,
        } => {
            text!(
                "place-on-rail",
                carrier_label(crate::layout::CarrierLabel {
                    kind: crate::layout::CarrierLabelKind::Rail,
                    n: *number,
                }),
                surface_on_page(q, *surface),
                rail_span(*from, *to, *unknown, *strip),
                rail_start(*start)
            )
        }
        DevicePlace::Surface { surface, at, holes } => {
            let corner = q
                .table::<ew_schema::MountingSurface>()
                .get(*surface)
                .map(|s| crate::layout::surface_datum(q, s))
                .unwrap_or_default();
            text!(
                "place-on-surface",
                surface_on_page(q, *surface),
                mm(at.0),
                mm(at.1),
                corner_in_sentence(&corner),
                place_holes(holes)
            )
        }
        DevicePlace::OnDevice(on) => on_device(q, on, name),
    }
}

/// What a device that mounts on another stands on (doc 13 §6.1): "on -201K1, position 2", "on -201K1", "on the tube from
/// -201K1:3", "on an unknown device"; the device is written by `name`.
pub fn on_device(q: &crate::Q, on: &crate::layout::OnWhat, name: &crate::Naming) -> Text {
    use crate::layout::OnWhat;
    match on {
        OnWhat::Parent(p, Some(n)) => text!("place-on-parent-at", name(*p, None), n.to_string()),
        OnWhat::Parent(p, None) => text!("place-on-parent", name(*p, None)),
        OnWhat::Tube(end) => text!("place-on-tube", end.arg(q, name)),
        OnWhat::Port(end) => text!("place-in-port", end.arg(q, name)),
        OnWhat::Unknown => text!("place-on-unknown"),
    }
}

/// Why a hole's text does not parse ([`ew_schema::Hole::parse`]), as the sheet's Holes table and the forms that
/// take a hole say it: "\"M7\" is no screw size: type one of M3, M4, M5, M6, M8".
pub fn hole_error(e: &ew_schema::HoleParseError) -> Text {
    use ew_schema::{Cutout, Gland, HoleParseError, Screw};
    fn sizes<T>(all: &[T], mm: impl Fn(&T) -> Option<u32>, form: impl Fn(u32) -> String) -> String {
        all.iter().filter_map(mm).map(form).collect::<Vec<_>>().join(", ")
    }
    let metric = |n: u32| format!("M{n}");
    match e {
        HoleParseError::NoNumber => text!("hole-error-no-number"),
        HoleParseError::NotAScrew { text } => text!(
            "hole-error-not-a-screw",
            text.as_str(),
            sizes(&Screw::ALL, Screw::mm, metric)
        ),
        HoleParseError::NotACutout { text } => text!(
            "hole-error-not-a-cutout",
            text.as_str(),
            sizes(&Cutout::ALL, Cutout::mm, |n| n.to_string())
        ),
        HoleParseError::NotAGland { text } => text!(
            "hole-error-not-a-gland",
            text.as_str(),
            sizes(&Gland::ALL, Gland::mm, metric)
        ),
        HoleParseError::NotRect { text } => text!("hole-error-not-rect", text.as_str()),
        HoleParseError::NotPositive => text!("hole-error-not-positive"),
    }
}

/// `text` in every language of this crate's text files, as the lists print a word of the program in the project's
/// language.
pub fn in_languages(text: &Text) -> MlText {
    crate::catalogue().in_languages_kept(text)
}

/// An end's treatment as the wire list's end cell prints it (doc 13 §4.4): "ferrule 1.5, black collar", "twin 2.5, blue
/// collar · 102.8", "ring lug M6", "bare", "connector", "?" for an end the rule table cannot decide; `None` for an end
/// made outside the project, which prints "—". `wire` is the size of the wire it is made on: a ferrule of the size of a
/// wire given by its gauge names the gauge with its area, as a list's size column prints it ("ferrule 14 AWG (2.08)",
/// [`gauge_text`]). `colour` and `stud` are the part's (the colour of its collar, said in words, and the stud of a ring
/// lug), `partner` the partner wire's number (a core's cable and core). The size takes the reader's decimal sign
/// ([`TextArg::Measured`]), the partner's number keeps its point.
pub fn end_treatment(
    t: &EndTreatment,
    wire: Option<&Csa>,
    colour: Option<&ColourSpec>,
    stud: Option<&str>,
    partner: Option<&str>,
) -> Option<Text> {
    end_treatment_with_partner(
        t,
        wire,
        colour,
        stud,
        partner.map(|p| TextArg::from(p.to_owned())),
    )
}

fn end_treatment_with_partner(
    t: &EndTreatment,
    wire: Option<&Csa>,
    colour: Option<&ColourSpec>,
    stud: Option<&str>,
    partner: Option<TextArg>,
) -> Option<Text> {
    let gauge = wire.and_then(|c| csa_gauge(c).zip(c.area_mm2()));
    let sized = |d: Dec3| match &gauge {
        Some((g, area)) if *area == d => gauge_text(g, d, &|d| d.to_string()),
        _ => d.to_string(),
    };
    // The size and the collar in words ("2.5, blue collar"): a collar's code beside the wire's colour code reads as a
    // second wire colour.
    let size = |csa: &Option<Dec3>| -> Option<TextArg> {
        let collar = colour.map(|c| colour_words_by(c, &|_| None));
        match (csa.map(|d| TextArg::Measured(sized(d))), collar) {
            (Some(n), Some(c)) => Some(text!("treatment-size-collar", n, c).into()),
            (None, Some(c)) => Some(text!("treatment-collar", c).into()),
            (Some(n), None) => Some(n),
            (None, None) => None,
        }
    };
    let size_or_none = |csa: &Option<Dec3>| size(csa).unwrap_or_else(|| String::new().into());
    Some(match t {
        EndTreatment::Ferrule { csa } => match size(csa) {
            None => text!("treatment-ferrule"),
            Some(s) => text!("treatment-ferrule-size", s),
        },
        EndTreatment::TwinFerrule { csa, .. } => match partner {
            Some(p) => text!("treatment-twin", size_or_none(csa), p),
            None => text!("treatment-twin-alone", size_or_none(csa)),
        },
        EndTreatment::RingLug => match stud {
            Some(s) => text!("treatment-ring-lug-stud", s.to_owned()),
            None => text!("treatment-ring-lug"),
        },
        EndTreatment::Bare => text!("treatment-bare"),
        EndTreatment::Connector => text!("treatment-connector"),
        EndTreatment::Unknown { .. } => text!("treatment-unknown"),
        EndTreatment::External => return None,
    })
}

/// A label set in words (doc 13 §5.3): "Wire markers", "Device labels".
pub fn label_set(set: crate::labels::LabelSet) -> Text {
    use crate::labels::LabelSet as S;
    match set {
        S::WireMarkers => text!("label-set-wire-markers"),
        S::TerminalMarkers => text!("label-set-terminal-markers"),
        S::StripMarkers => text!("label-set-strip-markers"),
        S::CableMarkers => text!("label-set-cable-markers"),
        S::DeviceLabels => text!("label-set-device-labels"),
        S::TubeMarkers => text!("label-set-tube-markers"),
        S::Plates => text!("label-set-plates"),
    }
}

/// Where a label of a set goes and what it says, as the package's Contents says it of a label file (doc 13 §5.3), each
/// from what decides it: a wire marker by the shop's marking, a device label by its copies, a strip's tag by whether
/// the terminals' marker prints it (the stock holds none for a strip).
pub fn label_goes(q: &crate::Q, set: crate::labels::LabelSet) -> Text {
    use crate::labels::LabelSet as S;
    use ew_schema::{DeviceLabels, Marking};
    let ws = &q.project().settings.workshop;
    match set {
        S::WireMarkers => match ws.marking {
            Marking::WireNumber => text!("label-goes-wire-number"),
            Marking::BothEnds => text!("label-goes-wire-both"),
            Marking::Potential => text!("label-goes-wire-potential"),
            Marking::Destination | Marking::Unknown(_) => text!("label-goes-wire"),
        },
        S::TerminalMarkers => text!("label-goes-terminal"),
        S::StripMarkers => {
            let has_bracket = q
                .devices()
                .iter()
                .any(|(_, d)| d.aspects.strip.is_some() && crate::strip_bracket(q, d).is_some());
            let borrowed = match crate::set_marker(q, set) {
                Some((_, m)) if m.marks != set.marks().0 => "yes",
                _ => "no",
            };
            let key = if has_bracket {
                "label-goes-strip"
            } else {
                "label-goes-strip-no-bracket"
            };
            Text::checked_by_macro(
                key,
                crate::text_english(key).unwrap_or("?"),
                Some(crate::catalogue),
                Vec::new(),
            )
            .with("borrowed", borrowed)
        }
        S::CableMarkers => text!("label-goes-cable"),
        S::DeviceLabels => match ws.device_labels {
            DeviceLabels::OnDeviceAndBeside => text!("label-goes-device-beside"),
            DeviceLabels::OnDevice | DeviceLabels::Unknown(_) => text!("label-goes-device"),
        },
        S::TubeMarkers => text!("label-goes-tube"),
        S::Plates => text!("label-goes-plate"),
    }
}

/// The word of a strip accessory's kind (doc 07 §2.5): "End plate", "End bracket"; "Accessory" for a kind of a newer
/// format. The strip editor's rows and the assembly list's Item column print it.
pub fn accessory_kind(kind: &ew_schema::AccessoryKind) -> Text {
    use ew_schema::AccessoryKind as K;
    match kind {
        K::EndPlate => text!("accessory-end-plate"),
        K::EndClamp => text!("accessory-end-clamp"),
        K::Partition => text!("accessory-partition"),
        K::Marker => text!("accessory-marker"),
        K::Cover => text!("accessory-cover"),
        K::Unknown(_) => text!("accessory-other"),
    }
}

/// The plural of an accessory kind's word ([`accessory_kind`]): "End brackets" for a row that counts the pair.
pub fn accessory_kinds(kind: &ew_schema::AccessoryKind) -> Text {
    use ew_schema::AccessoryKind as K;
    match kind {
        K::EndPlate => text!("accessory-end-plate-plural"),
        K::EndClamp => text!("accessory-end-clamp-plural"),
        K::Partition => text!("accessory-partition-plural"),
        K::Marker => text!("accessory-marker-plural"),
        K::Cover => text!("accessory-cover-plural"),
        K::Unknown(_) => text!("accessory-other-plural"),
    }
}

/// A length in millimetres with its unit, exact (`821.3 mm`): the ways' words.
fn mm_unit(n: Nm) -> TextArg {
    TextArg::Measured(format!("{} mm", mm_exact(i128::from(n.0))))
}

/// Why a stored way no longer holds, in words (doc 12 §8.5): "-X1031 moved", "its end moved from -102Q1:2 to
/// -102Q1:4", "-102S1 is no longer placed", "duct 1 changed", "a duct on the route was removed". EW-LAY-011, a wire's
/// Properties, the toast, Route's card and the rework list print it, each device written by `name`.
pub fn stale_why(q: &crate::Q, why: crate::layout::StaleWhy, name: &crate::Naming) -> Text {
    use crate::layout::StaleWhy;
    let pin = |(f, i)| crate::cp_label_with(q, crate::CpRef::new(f, i), name);
    match why {
        StaleWhy::Moved(d) => text!("way-moved", name(d, None)),
        StaleWhy::EndChanged { from, to } => {
            let (from_s, to_s) = (pin(from), pin(to));
            match (from_s.is_empty(), to_s.is_empty(), from_s == to_s) {
                (false, false, false) => text!("way-end-moved", from_s, to_s),
                (true, false, _) | (false, false, true) => text!("way-end-moved-to", to_s),
                (false, true, _) => text!("way-end-moved-from", from_s),
                (true, true, _) => text!("way-end-changed"),
            }
        }
        StaleWhy::Unplaced(d) => text!("way-unplaced", name(d, None)),
        StaleWhy::DuctChanged(c) => match crate::layout::carrier_label(q, c) {
            Some(l) => text!("way-duct-changed", carrier_in_sentence(l)),
            None => text!("way-duct-gone"),
        },
        StaleWhy::DuctGone(_) => text!("way-duct-gone"),
        StaleWhy::PinMoved(cp) => text!("way-pin-moved", pin(cp)),
        StaleWhy::OverFront(d) => text!("way-over-front", name(d, None)),
        StaleWhy::DuctOrDoor { duct, door } => match crate::layout::carrier_label(q, duct) {
            Some(l) => text!("way-duct-or-door", carrier_in_sentence(l), surface_words(q, door)),
            None => text!("way-duct-gone"),
        },
    }
}

/// A surface of a cabinet inside a sentence, after its enclosure's tag ([`enclosure_tag`]: "-UC1 door", "-UC1 left
/// side").
pub fn surface_words(q: &crate::Q, surface: ew_ids::Id<ew_schema::MountingSurface>) -> TextArg {
    let face = crate::layout::face_of(q, surface);
    let tag = q
        .table::<ew_schema::MountingSurface>()
        .get(surface)
        .map(|s| enclosure_tag(q, s.enclosure));
    match (face, tag) {
        (Some(f), Some(t)) => surface_of(t, &f.kind, f.door, f.doors).into(),
        _ => text!("surface-other").into(),
    }
}

/// Whether a person can type a length for the wire `r`: it keeps a value of its own ([`crate::PhysicalWire::own`]),
/// which a wire every connection of which another wire shares does not. A sentence asks for a length only then.
pub fn length_can_be_typed(r: &crate::WireRecord) -> bool {
    !r.own().is_empty()
}

/// Why the wire `r` of a cabinet gets no way, in words with what to do (doc 12 §8.2): "-102S1 is not placed: place it,
/// then route again", "there is no duct at -104A1-A1:M. Draw a duct above or below rail 2, or enter the length.",
/// "-109E1 is on a side wall: …".
pub fn no_way(q: &crate::Q, why: crate::layout::NoWay, r: &crate::WireRecord) -> Text {
    use crate::layout::NoWay;
    // How a sentence ends that asks for the length: as an alternative to what it says, or as all there is to do. A wire
    // whose length is typed is not asked for it.
    let typable = length_can_be_typed(r) && !matches!(r.length, WireLength::Typed(_));
    let or_length = || {
        if typable {
            text!("no-way-or-length")
        } else {
            text!("no-way-stop")
        }
    };
    let enter_length = || {
        if typable {
            text!("no-way-enter-length")
        } else {
            text!("no-way-stop")
        }
    };
    let pin = |cp: (ew_ids::Id<ew_schema::Function>, u16)| crate::cp_label(q, crate::CpRef::new(cp.0, cp.1));
    let device = |d| crate::short_tag(q, d);
    match why {
        NoWay::Unplaced(d) => text!("no-way-unplaced", device(d)),
        NoWay::NotMounted(d) => text!("no-way-not-mounted", device(d), enter_length()),
        NoWay::NoDuct { cp, rail } => match rail.and_then(|r| crate::layout::carrier_label(q, r)) {
            Some(l) => text!("no-way-no-duct", pin(cp), carrier_in_sentence(l), or_length()),
            None => text!("no-way-no-duct-here", pin(cp), or_length()),
        },
        NoWay::Blocked(cp) => text!("no-way-blocked", pin(cp), or_length()),
        NoWay::OffPlate { device: d, surface } => text!(
            "no-way-off-plate",
            device(d),
            surface_words(q, surface),
            enter_length()
        ),
        NoWay::OtherPlate { device: d, surface } => text!(
            "no-way-other-plate",
            device(d),
            surface_words(q, surface),
            enter_length()
        ),
        NoWay::TwoDoors(a, b) => text!("no-way-two-doors", device(a), device(b), enter_length()),
        NoWay::DuctsApart { a, b } => text!("no-way-ducts-apart", pin(a), pin(b), or_length()),
        NoWay::DoorWithoutSize(door) => {
            text!("no-way-door-size", surface_words(q, door), enter_length())
        }
        NoWay::OpenEnd(cp) => text!("no-way-open-end", pin(cp), or_length()),
        NoWay::NoLocation(cp) => text!("no-way-no-location", pin(cp)),
    }
}

/// How a routed or stale length is made, in words (doc 12 §9): "Routed: 820.7 mm of way, 50 mm reserve at each end and
/// a 300 mm door loop, rounded up to 1225 mm"; "Outdated: -X1031 moved. Use Route to route the wire again.". `None` for a length of
/// another source.
pub fn length_words(q: &crate::Q, length: WireLength) -> Option<Text> {
    let reserve = mm_unit(crate::layout::reserve(q));
    match length {
        WireLength::Routed {
            length,
            run,
            door: false,
        } => Some(text!("length-routed", mm_unit(run), reserve, mm_unit(length))),
        WireLength::Routed {
            length,
            run,
            door: true,
        } => Some(text!(
            "length-routed-door",
            mm_unit(run),
            reserve,
            mm_unit(crate::layout::door_loop(q)),
            mm_unit(length)
        )),
        WireLength::Stale { why, .. } => {
            Some(text!("length-stale", stale_why(q, why, &crate::short_names(q))))
        }
        WireLength::Typed(_) | WireLength::WithCable(_) | WireLength::Missing | WireLength::NotLaid(_) => {
            None
        }
    }
}

/// A stored way of `wire` told along its course (a wire's Way row, under it): "From -104A1-A1:M, into duct 1, along it
/// to its end, across the hinge to -104E1"; "From -101G1:+#1 straight to -101G1:+#2" for a direct way. Each kind
/// of step is a text of its own. An end is named by its pin; one whose pin is gone since Route laid the way (a contact
/// changed from NO to NC) by the pin the wire ends at now, and one that names nothing as "an open end", never by
/// nothing.
pub fn way_line(q: &crate::Q, way: &ew_schema::CommittedRoute, wire: &crate::PhysicalWire) -> Text {
    let stored = |i: usize| crate::CpRef::new(way.ends[i].cp.0, way.ends[i].cp.1);
    let held = |c: crate::CpRef| q.functions().get(c.function).is_some();
    // An end whose pin is gone stands where the wire ends now: its end that is not the way's other end (the wire's end
    // of the same side when both are gone).
    let end = |i: usize| {
        let (at, other) = (stored(i), stored(1 - i));
        if held(at) {
            return Some(at);
        }
        if !held(other) {
            return Some(wire.ends[i].cp);
        }
        wire.ends.iter().map(|w| w.cp).find(|c| *c != other)
    };
    let pin = |i: usize| {
        end(i)
            .map(|c| crate::cp_label(q, c))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| text!("way-end-open").english())
    };
    let device = |i: usize| {
        end(i)
            .and_then(|c| q.functions().get(c.function))
            .and_then(|f| f.device)
            .map(|d| crate::short_tag(q, d))
            .unwrap_or_default()
    };
    if way.way.is_empty() {
        return text!("way-line-direct", pin(0), pin(1));
    }
    let mut parts: Vec<String> = vec![text!("way-line-from", pin(0)).english()];
    let last = way.way.len() - 1;
    for (i, step) in way.way.iter().enumerate() {
        match step {
            ew_schema::WayStep::Duct(d) => {
                let duct = crate::layout::carrier_label(q, d.carrier)
                    .map_or_else(|| text!("way-duct-gone"), carrier_in_sentence);
                parts.push(text!("way-line-into", duct).english());
                let at_end = crate::layout::DuctLine::of(q, d.carrier)
                    .is_some_and(|l| d.to.0 == 0 || i128::from(d.to.0) == l.len);
                parts.push(
                    if at_end {
                        text!("way-line-along-end")
                    } else {
                        text!("way-line-along")
                    }
                    .english(),
                );
            }
            ew_schema::WayStep::Door(_) if i == 0 => parts.push(text!("way-line-hinge").english()),
            ew_schema::WayStep::Door(_) => parts.push(text!("way-line-hinge-to", device(1)).english()),
            ew_schema::WayStep::Unknown(_) => {}
        }
        if i == last && !matches!(step, ew_schema::WayStep::Door(_)) {
            parts.push(text!("way-line-to", pin(1)).english());
        }
    }
    text!("way-line", parts.join(", "))
}

/// A way in words (a wire's Way row): the ducts it runs along by their labels, then "door" where it crosses into one
/// ("Duct 1, door"); "direct" for a way without a duct.
pub fn way_words(q: &crate::Q, way: &[ew_schema::WayStep]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for step in way {
        let part = match step {
            ew_schema::WayStep::Duct(d) => {
                crate::layout::carrier_label(q, d.carrier).map(|l| carrier_label(l).english())
            }
            ew_schema::WayStep::Door(_) => Some(text!("way-door").english()),
            ew_schema::WayStep::Unknown(_) => None,
        };
        if let Some(p) = part
            && !parts.contains(&p)
        {
            parts.push(p);
        }
    }
    if parts.is_empty() {
        text!("way-direct").english()
    } else {
        parts.join(", ")
    }
}

/// Where a wire's length comes from as the wire list's Length from prints it (doc 13 §3.1, doc 12 §9): the source's
/// word ([`wire_length_source`]), "site" for a field wire without a length that a cabinet Route has laid makes on
/// site (a cabinet without a stored way prints "missing" as before; a wire between two cabinets is made on site for
/// both), and for a wire that is not laid the device that is not fitted, written by `name` ("-F2 not fitted").
pub fn wire_length_from(q: &crate::Q, r: &crate::WireRecord, name: &crate::Naming) -> Text {
    match r.length {
        WireLength::NotLaid(device) => text!("length-not-fitted", name(device, None)),
        _ => LengthFrom::of(q, r).text(),
    }
}

/// What a list prints at a wire that is not laid, in its length or beside its far end: "not connected" for the core of a
/// cable that is fitted, else "not laid"; `None` for a wire that is laid.
pub fn not_laid_word(q: &crate::Q, r: &crate::WireRecord) -> Option<Text> {
    let WireLength::NotLaid(device) = r.length else {
        return None;
    };
    let cable = r.wire.core.and_then(|c| q.conductors().get(c)).map(|c| c.cable);
    Some(if cable.is_some_and(|c| c != device) {
        text!("length-not-connected")
    } else {
        LengthFrom::NotLaid.text()
    })
}
