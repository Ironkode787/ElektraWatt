// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The value types deferred from `ew-units` (ADR-0005, doc 03 §3) and the shared value encodings of
//! doc 05 §3.2: `Quantity`, `Unit`, `Csa`, `ColourCode`, `ColourSpec`, the `Rect` encoding ([`Bounds`]),
//! authored dates, hashes, endpoints, structure slots, part and library references, tech values and
//! import provenance.
//!
//! Strings are NFC (doc 05 §3.1): `MlText` and `Ident` members reject other text, and plain `String`
//! members are normalised with every other string by the loader's [`normalize_nfc`](crate::normalize_nfc)
//! pass before typed reading.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use ew_ids::{Id, Uuid};
use ew_mltext::Ident;
use ew_rds::Aspect;
use ew_units::{Dec3, Pt2, Rect};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::json::{Extra, de_extra};
use crate::proxy::{Dec3S, IdentS, Pt2S, UuidS};
use crate::set::keyed;
use crate::track::{
    buffer, caused, de_here, de_member, kept_unknown, malformed, not_a_variant, open_enum, raise_write,
};
use crate::{
    Function, ImportLineage, Junction, LibItem, Library, Part, SchemaError, StructureNode, ValueCause,
};

// ---------------------------------------------------------------------------------------------------------
// Quantity and Unit

/// A decimal value with its unit (doc 03 §3.2): `{"value": Dec3, "unit": Unit}`. Rendering ("0.75 mm²",
/// decimal comma in nl and de) is a query, never stored text (D-18).
///
/// ```
/// use ew_schema::{Quantity, Unit};
///
/// let q: Quantity = serde_json::from_str(r#"{"value":"20","unit":"A"}"#).unwrap();
/// assert_eq!(q.unit, Unit::A);
/// assert_eq!(serde_json::to_string(&q).unwrap(), r#"{"value":"20","unit":"A"}"#);
/// ```
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Quantity {
    /// The number.
    #[schemars(with = "Dec3S")]
    pub value: Dec3,
    /// Its unit.
    pub unit: Unit,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl Quantity {
    /// The quantity `value unit` with no extra members.
    pub fn new(value: Dec3, unit: Unit) -> Quantity {
        Quantity {
            value,
            unit,
            extra: Extra::new(),
        }
    }
}

/// The units of doc 03 §3.2 and the order units of FR-PRT-026. Persisted as the unit symbol in ASCII
/// (`"mm2"`, `"degC"`), so files stay greppable; rendering uses the typographic symbol.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(remote = "Self")]
#[schemars(rename = "Unit")]
pub enum Unit {
    /// Square millimetre (cross-sections).
    #[serde(rename = "mm2")]
    Mm2,
    /// Ampere.
    #[serde(rename = "A")]
    A,
    /// Volt.
    #[serde(rename = "V")]
    V,
    /// Hertz.
    #[serde(rename = "Hz")]
    Hz,
    /// Bar (pressure).
    #[serde(rename = "bar")]
    Bar,
    /// Degree Celsius.
    #[serde(rename = "degC")]
    DegC,
    /// Kilogram.
    #[serde(rename = "kg")]
    Kg,
    /// Watt.
    #[serde(rename = "W")]
    W,
    /// Metre (lengths and the order unit of cables).
    #[serde(rename = "m")]
    M,
    /// Millimetre (a cable's outer diameter).
    #[serde(rename = "mm")]
    Mm,
    /// Piece (the default order unit).
    #[serde(rename = "piece")]
    Piece,
    /// Set (order unit).
    #[serde(rename = "set")]
    Set,
    /// Milliampere (a coil's or an input's current; 0.3.5).
    #[serde(rename = "mA")]
    Ma,
    /// A unit of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

impl Unit {
    /// Every unit this build knows, in the order of the enum: the one list the parsers of a typed or imported unit
    /// read. A test holds it to the variants the schema names.
    pub const ALL: [Unit; 13] = [
        Unit::Mm2,
        Unit::A,
        Unit::V,
        Unit::Hz,
        Unit::Bar,
        Unit::DegC,
        Unit::Kg,
        Unit::W,
        Unit::M,
        Unit::Mm,
        Unit::Piece,
        Unit::Set,
        Unit::Ma,
    ];

    /// The symbol as printed (`A`, `°C`, `mm²`, `pc`); empty for a unit of a newer format.
    pub fn symbol(&self) -> &'static str {
        match self {
            Unit::Mm2 => "mm²",
            Unit::A => "A",
            Unit::V => "V",
            Unit::Hz => "Hz",
            Unit::Bar => "bar",
            Unit::DegC => "°C",
            Unit::Kg => "kg",
            Unit::W => "W",
            Unit::M => "m",
            Unit::Mm => "mm",
            Unit::Piece => "pc",
            Unit::Set => "set",
            Unit::Ma => "mA",
            Unit::Unknown(_) => "",
        }
    }

    /// The spelling the format persists (`mm2`, `degC`); `None` for a unit of a newer format.
    pub fn spelling(&self) -> Option<String> {
        serde_json::to_value(self).ok()?.as_str().map(str::to_owned)
    }

    /// The unit `text` names: its spelling or its symbol (`mm2` or `mm²`).
    pub fn named(text: &str) -> Option<Unit> {
        Unit::ALL
            .into_iter()
            .find(|u| u.symbol() == text || u.spelling().as_deref() == Some(text))
    }
}

// ---------------------------------------------------------------------------------------------------------
// Csa

/// A conductor cross-section in the unit it was entered in (doc 03 §3.2, doc 08 §4.6, FR-CON-032).
///
/// Encoding: the square-millimetre form is a bare `Dec3` string (`"2.5"`, as in the doc 05 §3.5 example);
/// AWG is `{"awg": n}` with 1/0 encoded as 0, 2/0 as −1 and so on; kcmil is `{"kcmil": Dec3}`. Any other
/// object or a non-numeric string is kept as [`Csa::Unknown`]; a numeric string that is not a canonical
/// `Dec3` is rejected.
///
/// ```
/// use ew_schema::Csa;
/// use ew_units::Dec3;
///
/// let c: Csa = serde_json::from_str("\"2.5\"").unwrap();
/// assert_eq!(c, Csa::Mm2(Dec3(2_500)));
/// let awg: Csa = serde_json::from_str(r#"{"awg":-1}"#).unwrap();
/// assert_eq!(awg, Csa::Awg(-1)); // 2/0 AWG
/// ```
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Csa {
    /// Square millimetres.
    Mm2(Dec3),
    /// American wire gauge; 1/0 is 0, 2/0 is −1, 3/0 is −2, 4/0 is −3.
    Awg(i8),
    /// Thousands of circular mils.
    Kcmil(Dec3),
    /// A form of a newer format, kept verbatim.
    Unknown(Value),
}

/// The standard area of AWG 4/0 (−3) to 40 in thousandths of a square millimetre: `π/4 · d²` with `d = 0.127 mm ·
/// 92^((36 − n) / 39)` (ASTM B258), rounded; a table, so that every platform reads the same.
const AWG_AREA: [i64; 44] = [
    107_219, 85_029, 67_431, 53_475, 42_408, 33_631, 26_670, 21_151, 16_773, 13_302, 10_549, 8_366, 6_634,
    5_261, 4_172, 3_309, 2_624, 2_081, 1_650, 1_309, 1_038, 823, 653, 518, 410, 326, 258, 205, 162, 129, 102,
    81, 64, 51, 40, 32, 25, 20, 16, 13, 10, 8, 6, 5,
];

impl Csa {
    /// The cross-section's area in square millimetres, the one measure a size in any unit is compared by (FT-2549):
    /// mm² as given, an AWG gauge by its standard area, kcmil at 0.506 707 479 mm² each (rounded to the thousandth);
    /// `None` for a gauge beyond 4/0 or 40 and for a form of a newer format.
    ///
    /// ```
    /// use ew_schema::Csa;
    /// use ew_units::Dec3;
    ///
    /// assert_eq!(Csa::Awg(24).area_mm2(), Some(Dec3(205)));
    /// assert_eq!(Csa::Awg(-3).area_mm2(), Some(Dec3(107_219))); // 4/0 AWG
    /// assert_eq!(Csa::Kcmil(Dec3(250_000)).area_mm2(), Some(Dec3(126_677)));
    /// ```
    pub fn area_mm2(&self) -> Option<Dec3> {
        match self {
            Csa::Mm2(d) => Some(*d),
            Csa::Awg(n) => usize::try_from(i16::from(*n) + 3)
                .ok()
                .and_then(|i| AWG_AREA.get(i))
                .map(|a| Dec3(*a)),
            Csa::Kcmil(d) => {
                let area = (i128::from(d.0) * 506_707_479 + 500_000_000).div_euclid(1_000_000_000);
                i64::try_from(area).ok().map(Dec3)
            }
            Csa::Unknown(_) => None,
        }
    }

    /// Whether the areas `a` and `b` in mm² are one size: at most [`Csa::AREA_TOLERANCE`] apart. The one way a rule
    /// compares a wire's area with a part's wire section ([`Csa::area_in`] for a range), so that a part a datasheet
    /// gives as 2.08 mm² is AWG 14's 2.081.
    ///
    /// ```
    /// use ew_schema::Csa;
    /// use ew_units::Dec3;
    ///
    /// let awg14 = Csa::Awg(14).area_mm2().unwrap();
    /// assert!(Csa::same_area(awg14, Dec3(2_080)));
    /// assert!(!Csa::same_area(awg14, Dec3(2_500)));
    /// ```
    pub fn same_area(a: Dec3, b: Dec3) -> bool {
        (i128::from(a.0) - i128::from(b.0)).abs() <= i128::from(Self::AREA_TOLERANCE.0)
    }

    /// Whether the area `a` in mm² lies in the range from `min` to `max` (`None`: open at that end), each end
    /// [`Csa::AREA_TOLERANCE`] wider: a ferrule's or a clamp's range a datasheet rounds to the hundredth (`0.5–2.08`)
    /// takes AWG 14's 2.081, one up to 2.07 does not.
    ///
    /// ```
    /// use ew_schema::Csa;
    /// use ew_units::Dec3;
    ///
    /// let awg14 = Csa::Awg(14).area_mm2().unwrap();
    /// assert!(Csa::area_in(awg14, Some(Dec3(500)), Some(Dec3(2_080))));
    /// assert!(!Csa::area_in(awg14, Some(Dec3(500)), Some(Dec3(2_070))));
    /// ```
    pub fn area_in(a: Dec3, min: Option<Dec3>, max: Option<Dec3>) -> bool {
        let (a, t) = (i128::from(a.0), i128::from(Self::AREA_TOLERANCE.0));
        min.is_none_or(|m| i128::from(m.0) - t <= a) && max.is_none_or(|m| a <= i128::from(m.0) + t)
    }

    /// How far apart two areas in mm² may lie and still be one size (FT-2549): 0.005 mm², half the hundredth a
    /// datasheet rounds a gauge's area to (AWG 14 is 2.081 mm², written 2.08).
    pub const AREA_TOLERANCE: Dec3 = Dec3(5);
}

impl Serialize for Csa {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Csa::Mm2(d) => d.serialize(serializer),
            Csa::Awg(n) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("awg", n)?;
                map.end()
            }
            Csa::Kcmil(d) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("kcmil", d)?;
                map.end()
            }
            Csa::Unknown(v) => v.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Csa {
    /// Tag first (doc 05 §10.3 rule 3): a string starting with a digit or `-` is the `mm2` form, the keys
    /// `awg` and `kcmil` name the other forms; any other string or one-member object is kept as
    /// [`Csa::Unknown`]. A known form whose payload does not parse is a malformed variant.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = buffer(deserializer)?;
        let parsed = match &value {
            Value::String(s) if s.starts_with(|c: char| c.is_ascii_digit() || c == '-') => {
                ("mm2", s.parse::<Dec3>().map(Csa::Mm2).map_err(caused))
            }
            Value::String(_) => return Ok(Csa::Unknown(kept_unknown(value))),
            Value::Object(map) if map.len() == 1 => {
                if let Some(n) = map.get("awg") {
                    ("awg", de_member("awg", n).map(Csa::Awg))
                } else if let Some(d) = map.get("kcmil") {
                    ("kcmil", de_member("kcmil", d).map(Csa::Kcmil))
                } else {
                    return Ok(Csa::Unknown(kept_unknown(value)));
                }
            }
            _ => return Err(not_a_variant()),
        };
        match parsed {
            (_, Ok(csa)) => Ok(csa),
            (variant, Err(e)) => malformed(variant, e, value, Csa::Unknown),
        }
    }
}

impl JsonSchema for Csa {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Csa")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let dec3 = generator.subschema_for::<Dec3S>();
        json_schema!({
            "description": "A cross-section: a Dec3 string in mm², {\"awg\": n} or {\"kcmil\": Dec3} (doc 08 §4.6).",
            "anyOf": [
                dec3,
                {
                    "type": "object",
                    "properties": {"awg": {"type": "integer", "minimum": -128, "maximum": 127}},
                    "required": ["awg"],
                    "additionalProperties": false
                },
                {
                    "type": "object",
                    "properties": {"kcmil": dec3},
                    "required": ["kcmil"],
                    "additionalProperties": false
                }
            ]
        })
    }
}

// ---------------------------------------------------------------------------------------------------------
// Colours

/// The IEC 60757 colour codes (doc 03 §3.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IecColour {
    /// Black.
    Bk,
    /// Brown.
    Bn,
    /// Red.
    Rd,
    /// Orange.
    Og,
    /// Yellow.
    Ye,
    /// Green.
    Gn,
    /// Blue.
    Bu,
    /// Violet.
    Vt,
    /// Grey.
    Gy,
    /// White.
    Wh,
    /// Pink.
    Pk,
    /// Gold.
    Gd,
    /// Turquoise.
    Tq,
    /// Silver.
    Sr,
}

impl IecColour {
    /// Every IEC 60757 code.
    pub const ALL: [IecColour; 14] = [
        IecColour::Bk,
        IecColour::Bn,
        IecColour::Rd,
        IecColour::Og,
        IecColour::Ye,
        IecColour::Gn,
        IecColour::Bu,
        IecColour::Vt,
        IecColour::Gy,
        IecColour::Wh,
        IecColour::Pk,
        IecColour::Gd,
        IecColour::Tq,
        IecColour::Sr,
    ];

    /// The two-letter code.
    pub const fn as_str(self) -> &'static str {
        match self {
            IecColour::Bk => "BK",
            IecColour::Bn => "BN",
            IecColour::Rd => "RD",
            IecColour::Og => "OG",
            IecColour::Ye => "YE",
            IecColour::Gn => "GN",
            IecColour::Bu => "BU",
            IecColour::Vt => "VT",
            IecColour::Gy => "GY",
            IecColour::Wh => "WH",
            IecColour::Pk => "PK",
            IecColour::Gd => "GD",
            IecColour::Tq => "TQ",
            IecColour::Sr => "SR",
        }
    }
}

impl FromStr for IecColour {
    type Err = ();

    fn from_str(s: &str) -> Result<IecColour, ()> {
        IecColour::ALL.into_iter().find(|c| c.as_str() == s).ok_or(())
    }
}

/// One colour code (doc 03 §3.4): an IEC 60757 code, a company code declared by the project's colour
/// profile (DBU: blue, dark), or a foreign code kept by a lenient import (EW-CORE-031).
///
/// Encoding (doc 05 §3.2): IEC and company codes are strings (`"BK"`, `"DBU"`); a foreign code is
/// `{"foreign": "BR"}`. Whether a company code is declared, and whether a foreign code is allowed, are
/// checks over the profile and the project mode, not schema rules.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ColourCode {
    /// An IEC 60757 code.
    Iec(IecColour),
    /// A company code declared by the colour profile.
    Company(Ident),
    /// A code outside both sets, kept by a lenient import (FR-IMP-044).
    Foreign(Ident),
    /// A form of a newer format, kept verbatim.
    Unknown(Value),
}

impl ColourCode {
    /// A company code, or [`SchemaError::CompanyCodeIsIec`] for one of the 14 IEC 60757 codes: written as
    /// a string, it would re-read as [`ColourCode::Iec`].
    ///
    /// ```
    /// use ew_schema::ColourCode;
    ///
    /// assert!(ColourCode::company("DBU".parse().unwrap()).is_ok());
    /// assert!(ColourCode::company("BK".parse().unwrap()).is_err());
    /// ```
    pub fn company(code: Ident) -> Result<ColourCode, SchemaError> {
        if code.as_str().parse::<IecColour>().is_ok() {
            Err(SchemaError::CompanyCodeIsIec(code.as_str().to_owned()))
        } else {
            Ok(ColourCode::Company(code))
        }
    }
}

impl Serialize for ColourCode {
    /// Fails for a [`ColourCode::Company`] holding an IEC 60757 code (built without
    /// [`ColourCode::company`]), which would otherwise re-read as a different variant.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            ColourCode::Iec(c) => serializer.serialize_str(c.as_str()),
            ColourCode::Company(c) if c.as_str().parse::<IecColour>().is_ok() => {
                Err(raise_write(SchemaError::CompanyCodeIsIec(c.as_str().to_owned())))
            }
            ColourCode::Company(c) => c.serialize(serializer),
            ColourCode::Foreign(c) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("foreign", c)?;
                map.end()
            }
            ColourCode::Unknown(v) => v.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for ColourCode {
    /// Tag first: a string is an IEC code or else a company code (which must be an [`Ident`]); the key
    /// `foreign` names the foreign form; any other one-member object is kept as [`ColourCode::Unknown`].
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = buffer(deserializer)?;
        let parsed = match &value {
            Value::String(s) => match s.parse::<IecColour>() {
                Ok(c) => return Ok(ColourCode::Iec(c)),
                Err(()) => (
                    "company",
                    s.parse::<Ident>().map(ColourCode::Company).map_err(caused),
                ),
            },
            Value::Object(map) if map.len() == 1 => match map.get("foreign") {
                Some(code) => ("foreign", de_member("foreign", code).map(ColourCode::Foreign)),
                None => return Ok(ColourCode::Unknown(kept_unknown(value))),
            },
            _ => return Err(not_a_variant()),
        };
        match parsed {
            (_, Ok(code)) => Ok(code),
            (variant, Err(e)) => malformed(variant, e, value, ColourCode::Unknown),
        }
    }
}

impl JsonSchema for ColourCode {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("ColourCode")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let ident = generator.subschema_for::<IdentS>();
        json_schema!({
            "description": "An IEC 60757 or profile-declared company colour code, or {\"foreign\": code} (doc 05 §3.2).",
            "anyOf": [
                ident,
                {
                    "type": "object",
                    "properties": {"foreign": ident},
                    "required": ["foreign"],
                    "additionalProperties": false
                }
            ]
        })
    }
}

/// One or two colour codes (doc 03 §3.4): GNYE is `["GN","YE"]`. There is no free-text colour.
///
/// ```
/// use ew_schema::{ColourCode, ColourSpec, IecColour};
///
/// let gnye: ColourSpec = serde_json::from_str(r#"["GN","YE"]"#).unwrap();
/// assert_eq!(gnye.codes(), [ColourCode::Iec(IecColour::Gn), ColourCode::Iec(IecColour::Ye)]);
/// assert!(serde_json::from_str::<ColourSpec>("[]").is_err());
/// ```
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ColourSpec(Vec<ColourCode>);

impl ColourSpec {
    /// A single-colour specification.
    pub fn one(code: ColourCode) -> ColourSpec {
        ColourSpec(vec![code])
    }

    /// A two-colour specification such as GNYE.
    pub fn two(first: ColourCode, second: ColourCode) -> ColourSpec {
        ColourSpec(vec![first, second])
    }

    /// A specification from one or two codes.
    pub fn new(codes: Vec<ColourCode>) -> Result<ColourSpec, SchemaError> {
        if (1..=2).contains(&codes.len()) {
            Ok(ColourSpec(codes))
        } else {
            Err(SchemaError::ColourCount)
        }
    }

    /// The codes, one or two.
    pub fn codes(&self) -> &[ColourCode] {
        &self.0
    }
}

impl Serialize for ColourSpec {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ColourSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        ValueCause::begin_read();
        ColourSpec::new(Vec::<ColourCode>::deserialize(deserializer)?)
            .map_err(|_| ValueCause::ColourCount.refuse())
    }
}

impl JsonSchema for ColourSpec {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("ColourSpec")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let code = generator.subschema_for::<ColourCode>();
        json_schema!({
            "description": "One or two colour codes (doc 03 §3.4).",
            "type": "array",
            "items": code,
            "minItems": 1,
            "maxItems": 2
        })
    }
}

// ---------------------------------------------------------------------------------------------------------
// Rect encoding

/// The persisted form of [`ew_units::Rect`] (doc 05 §3.2): `[[x0, y0], [x1, y1]]`, the minimum corner
/// first. A degenerate rectangle is allowed; a reversed one is a schema violation and is rejected on read.
///
/// ```
/// use ew_schema::Bounds;
///
/// let b: Bounds = serde_json::from_str("[[10000000,180000000],[120000000,270000000]]").unwrap();
/// assert_eq!(serde_json::to_string(&b).unwrap(), "[[10000000,180000000],[120000000,270000000]]");
/// assert!(serde_json::from_str::<Bounds>("[[5,5],[0,0]]").is_err());
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Bounds(pub Rect);

impl Bounds {
    /// The rectangle with corners `min` and `max`, or [`SchemaError::ReversedRect`] if `max` is smaller
    /// than `min` on an axis.
    pub fn new(min: Pt2, max: Pt2) -> Result<Bounds, SchemaError> {
        if min.x <= max.x && min.y <= max.y {
            Ok(Bounds(Rect::from_points(min, max)))
        } else {
            Err(SchemaError::ReversedRect)
        }
    }
}

impl From<Rect> for Bounds {
    fn from(rect: Rect) -> Bounds {
        Bounds(rect)
    }
}

impl From<Bounds> for Rect {
    fn from(bounds: Bounds) -> Rect {
        bounds.0
    }
}

impl Serialize for Bounds {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        [self.0.min(), self.0.max()].serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Bounds {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let [min, max] = <[Pt2; 2]>::deserialize(deserializer)?;
        ValueCause::begin_read();
        Bounds::new(min, max).map_err(|_| ValueCause::ReversedRect.refuse())
    }
}

impl JsonSchema for Bounds {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Rect")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let pt = generator.subschema_for::<Pt2S>();
        json_schema!({
            "description": "A rectangle [[x0, y0], [x1, y1]] in nanometres, minimum corner first (doc 05 §3.2).",
            "type": "array",
            "prefixItems": [pt, pt],
            "items": false,
            "minItems": 2
        })
    }
}

// ---------------------------------------------------------------------------------------------------------
// Date

/// An authored calendar date, `"YYYY-MM-DD"` (doc 05 §3.2): a revision date or the project's created and
/// edited dates. There is no time of day and no time zone; wall-clock save times are never stored.
///
/// ```
/// use ew_schema::Date;
///
/// let d: Date = serde_json::from_str("\"2025-04-14\"").unwrap();
/// assert_eq!((d.year(), d.month(), d.day()), (2025, 4, 14));
/// assert!(serde_json::from_str::<Date>("\"2025-02-29\"").is_err());
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    /// The date `year-month-day`, years 1 to 9999.
    pub fn new(year: u16, month: u8, day: u8) -> Result<Date, SchemaError> {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return Err(SchemaError::InvalidDate),
        };
        if (1..=9999).contains(&year) && (1..=days).contains(&day) {
            Ok(Date { year, month, day })
        } else {
            Err(SchemaError::InvalidDate)
        }
    }

    /// The year.
    pub const fn year(self) -> u16 {
        self.year
    }

    /// The month, 1 to 12.
    pub const fn month(self) -> u8 {
        self.month
    }

    /// The day of the month.
    pub const fn day(self) -> u8 {
        self.day
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for Date {
    type Err = SchemaError;

    fn from_str(s: &str) -> Result<Date, SchemaError> {
        let b = s.as_bytes();
        let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !digits(0..4) || !digits(5..7) || !digits(8..10) {
            return Err(SchemaError::InvalidDate);
        }
        let num = |r: std::ops::Range<usize>| s[r].parse::<u16>().map_err(|_| SchemaError::InvalidDate);
        let month = u8::try_from(num(5..7)?).map_err(|_| SchemaError::InvalidDate)?;
        let day = u8::try_from(num(8..10)?).map_err(|_| SchemaError::InvalidDate)?;
        Date::new(num(0..4)?, month, day)
    }
}

impl Serialize for Date {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Date {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        ValueCause::begin_read();
        let s = Cow::<str>::deserialize(deserializer)?;
        s.parse().map_err(|_: SchemaError| ValueCause::Date.refuse())
    }
}

impl JsonSchema for Date {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Date")
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "An authored date YYYY-MM-DD (doc 05 §3.2).",
            "type": "string",
            "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}$"
        })
    }
}

// ---------------------------------------------------------------------------------------------------------
// Hash

/// A SHA-256 digest, `"sha256:<64 lower-case hex>"` (doc 05 §3.2): library copies, assets, import anchors.
///
/// ```
/// use ew_schema::Sha256;
///
/// let text = format!("\"sha256:{}\"", "ab".repeat(32));
/// let h: Sha256 = serde_json::from_str(&text).unwrap();
/// assert_eq!(h.0, [0xab; 32]);
/// assert!(serde_json::from_str::<Sha256>(&text.to_uppercase()).is_err());
/// // Neither a short digest nor a sign or a space in place of a digit.
/// assert!("sha256:00".parse::<Sha256>().is_err());
/// assert!(format!("sha256:+f{}", &text[10..72]).parse::<Sha256>().is_err());
/// assert!(format!("sha256: f{}", &text[10..72]).parse::<Sha256>().is_err());
/// assert_eq!(Sha256::from_hex(&text[8..72]).map(|h| h.to_string()), Some(text[1..72].to_owned()));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Sha256(pub [u8; 32]);

impl fmt::Display for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("sha256:")?;
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl Sha256 {
    /// The digest of its 64 lower-case hex digits alone (an asset's file name); `None` for anything else.
    pub fn from_hex(hex: &str) -> Option<Sha256> {
        let b = hex.as_bytes();
        if b.len() != 64 || !b.iter().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
            return None;
        }
        let nibble = |c: u8| if c <= b'9' { c - b'0' } else { c - b'a' + 10 };
        let mut out = [0u8; 32];
        for (i, pair) in b.chunks_exact(2).enumerate() {
            out[i] = (nibble(pair[0]) << 4) | nibble(pair[1]);
        }
        Some(Sha256(out))
    }
}

impl FromStr for Sha256 {
    type Err = SchemaError;

    fn from_str(s: &str) -> Result<Sha256, SchemaError> {
        let hex = s.strip_prefix("sha256:").ok_or(SchemaError::InvalidHash)?;
        Sha256::from_hex(hex).ok_or(SchemaError::InvalidHash)
    }
}

impl Serialize for Sha256 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Sha256 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        ValueCause::begin_read();
        let s = Cow::<str>::deserialize(deserializer)?;
        s.parse().map_err(|_: SchemaError| ValueCause::Hash.refuse())
    }
}

impl JsonSchema for Sha256 {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Sha256")
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "A SHA-256 digest sha256:<64 lower-case hex> (doc 05 §3.2).",
            "type": "string",
            "pattern": "^sha256:[0-9a-f]{64}$"
        })
    }
}

// ---------------------------------------------------------------------------------------------------------
// Endpoint

/// One end of a connection, a definition or a bond (ADR-0007, doc 03 §9): a connection point of a function
/// or a junction. Encoding (doc 05 §3.2): `{"cp": [function, idx]}` or `{"junction": id}`.
///
/// ```
/// use ew_schema::Endpoint;
///
/// let e: Endpoint = serde_json::from_str(r#"{"cp":["d40b6e93-25f7-5c1a-9e8d-7a3f1c05b6e2",0]}"#).unwrap();
/// assert!(matches!(e, Endpoint::Cp(_, 0)));
/// ```
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Endpoint")]
pub enum Endpoint {
    /// Connection point `idx` of a function; its ID `v5(function, idx)` is derived, never stored.
    Cp(#[schemars(with = "UuidS")] Id<Function>, u16),
    /// A junction.
    Junction(#[schemars(with = "UuidS")] Id<Junction>),
    /// A form of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

impl Endpoint {
    /// The function of a CP endpoint.
    pub fn function(&self) -> Option<Id<Function>> {
        match self {
            Endpoint::Cp(f, _) => Some(*f),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// Structure assignment

/// One aspect slot of a [`StructureAssignment`] (doc 03 §5). An absent slot inherits; `"none"` is an
/// explicit "no node"; otherwise the slot names a structure node.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Slot {
    /// Explicitly no node in this aspect.
    None,
    /// The node of this aspect.
    Node(Id<StructureNode>),
    /// A form of a newer format, kept verbatim.
    Unknown(Value),
}

impl Serialize for Slot {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Slot::None => serializer.serialize_str("none"),
            Slot::Node(id) => id.serialize(serializer),
            Slot::Unknown(v) => v.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Slot {
    /// Tag first: `"none"`; a canonical node ID; a string that is a UUID in another spelling (upper case,
    /// braces, no hyphens) is a malformed node ID; any other string or one-member object is kept as
    /// [`Slot::Unknown`].
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = buffer(deserializer)?;
        match &value {
            Value::String(s) if s == "none" => Ok(Slot::None),
            Value::String(s) => match s.parse::<Id<StructureNode>>() {
                Ok(id) => Ok(Slot::Node(id)),
                Err(e) if Uuid::try_parse(s).is_ok() => malformed("node", caused(e), value, Slot::Unknown),
                Err(_) => Ok(Slot::Unknown(kept_unknown(value))),
            },
            Value::Object(map) if map.len() == 1 => Ok(Slot::Unknown(kept_unknown(value))),
            _ => Err(not_a_variant()),
        }
    }
}

impl JsonSchema for Slot {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Slot")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let uuid = generator.subschema_for::<UuidS>();
        json_schema!({
            "description": "A structure slot: a structure node ID or \"none\"; absent means inherit (doc 05 §3.2).",
            "anyOf": [uuid, {"const": "none"}]
        })
    }
}

/// Which structure node a page, device or structure box belongs to, one slot per aspect (doc 03 §5).
/// Members follow the canonical aspect order of `ew_rds::Aspect`; the product aspect is the device tree and
/// has no slot.
///
/// ```
/// use ew_schema::StructureAssignment;
///
/// let s: StructureAssignment = serde_json::from_str(
///     r#"{"function":"7d2c95e0-1f4a-5b38-a6e7-0c93b5d1f284","location":"none"}"#,
/// ).unwrap();
/// assert!(s.installation_site.is_none()); // absent: inherit
/// ```
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct StructureAssignment {
    /// `==`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub functional_assignment: Option<Slot>,
    /// `=`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<Slot>,
    /// `++`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installation_site: Option<Slot>,
    /// `+`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Slot>,
    /// `&` (pages only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_kind: Option<Slot>,
    /// `#`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_defined: Option<Slot>,
    /// `%`
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_: Option<Slot>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl StructureAssignment {
    /// Whether every slot inherits and nothing unknown is held (the default, omitted on write).
    pub fn is_empty(&self) -> bool {
        *self == StructureAssignment::default()
    }

    /// Returns the slot for `aspect`, or `None` for `Aspect::Product`.
    pub fn slot(&self, aspect: Aspect) -> Option<&Slot> {
        match aspect {
            Aspect::FunctionalAssignment => self.functional_assignment.as_ref(),
            Aspect::Function => self.function.as_ref(),
            Aspect::InstallationSite => self.installation_site.as_ref(),
            Aspect::Location => self.location.as_ref(),
            Aspect::DocumentKind => self.document_kind.as_ref(),
            Aspect::UserDefined => self.user_defined.as_ref(),
            Aspect::Type => self.type_.as_ref(),
            Aspect::Product => None,
        }
    }

    /// Returns a mutable reference to the slot option for `aspect`, or `None` for `Aspect::Product`.
    pub fn slot_mut(&mut self, aspect: Aspect) -> Option<&mut Option<Slot>> {
        match aspect {
            Aspect::FunctionalAssignment => Some(&mut self.functional_assignment),
            Aspect::Function => Some(&mut self.function),
            Aspect::InstallationSite => Some(&mut self.installation_site),
            Aspect::Location => Some(&mut self.location),
            Aspect::DocumentKind => Some(&mut self.document_kind),
            Aspect::UserDefined => Some(&mut self.user_defined),
            Aspect::Type => Some(&mut self.type_),
            Aspect::Product => None,
        }
    }

    /// The seven slots with their aspects and JSON field names, in canonical aspect order.
    pub fn slots(&self) -> [(Aspect, &'static str, Option<&Slot>); 7] {
        [
            (
                Aspect::FunctionalAssignment,
                "functional_assignment",
                self.functional_assignment.as_ref(),
            ),
            (Aspect::Function, "function", self.function.as_ref()),
            (
                Aspect::InstallationSite,
                "installation_site",
                self.installation_site.as_ref(),
            ),
            (Aspect::Location, "location", self.location.as_ref()),
            (Aspect::DocumentKind, "document_kind", self.document_kind.as_ref()),
            (Aspect::UserDefined, "user_defined", self.user_defined.as_ref()),
            (Aspect::Type, "type", self.type_.as_ref()),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// References

/// A part on a device (doc 03 §7): the embedded copy and an optional part variant (FR-PRT-003).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PartRef {
    /// The copy ID of the embedded part, `v5(NS_LIBCOPY, library ‖ item)`.
    #[schemars(with = "UuidS")]
    pub copy: Id<Part>,
    /// A variant key of the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub variant: Option<Ident>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl PartRef {
    /// A reference to `copy` without a variant.
    pub fn new(copy: Id<Part>) -> PartRef {
        PartRef {
            copy,
            variant: None,
            extra: Extra::new(),
        }
    }
}

/// A part use on a device (ADR-0006): the part and its quantity in the part's order unit.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PartUse {
    /// The part.
    pub part: PartRef,
    /// The quantity in the part's order unit (pieces, metres, sets).
    #[schemars(with = "Dec3S")]
    pub qty: Dec3,
    /// The number of an added part (doc 07 §5.11, an auxiliary block on a main switch): absent for a part of the
    /// device's own, at most one per part copy; `n ≥ 1`, unique in the device, for a part added to it, whose functions
    /// carry the same number (`Function.added`), and for the second use of a copy (doc 12 §2.3). Appended, since 0.1:
    /// an optional member without cascade semantics (ADR-0011).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub added: Option<u16>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A reference between library items (doc 07 §2.1): library, item and a semantic-version requirement.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct LibRef {
    /// The library's UUID.
    #[schemars(with = "UuidS")]
    pub library: Id<Library>,
    /// The item's UUID, stable across versions.
    #[schemars(with = "UuidS")]
    pub item: Id<LibItem>,
    /// A semantic-version requirement such as `"^1"`.
    pub version_req: String,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One technical value (doc 05 §3.2 `TechValue`): `{"key", "value"}` whose value is a [`Quantity`] or an
/// [`Ident`], told apart by JSON type.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct TechValue {
    /// The property key, such as `i_out` or `curve`.
    #[schemars(with = "IdentS")]
    pub key: Ident,
    /// The value.
    pub value: TechVal,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

keyed!(TechValue, key: Ident);

/// The value of a [`TechValue`], told apart by JSON type: an object is a [`Quantity`], a string an
/// [`Ident`]. Any other JSON type is kept as [`TechVal::Unknown`]; an object that is not a quantity or a
/// string that is not an identifier is a malformed variant (`quantity`, `ident`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum TechVal {
    /// A quantity such as 20 A.
    Quantity(Quantity),
    /// An identifier such as the tripping curve `C`.
    Ident(#[schemars(with = "IdentS")] Ident),
    /// A form of a newer format, kept verbatim.
    #[schemars(skip)]
    Unknown(Value),
}

impl<'de> Deserialize<'de> for TechVal {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = buffer(deserializer)?;
        let parsed = match &value {
            Value::Object(_) => ("quantity", de_here(&value).map(TechVal::Quantity)),
            Value::String(s) => ("ident", s.parse::<Ident>().map(TechVal::Ident).map_err(caused)),
            _ => return Ok(TechVal::Unknown(kept_unknown(value))),
        };
        match parsed {
            (_, Ok(v)) => Ok(v),
            (variant, Err(e)) => malformed(variant, e, value, TechVal::Unknown),
        }
    }
}

/// The import provenance of a record (doc 14 §2.3, ADR-0004 amendment 1): the lineage and the source key
/// from which the record's ID `v5(lineage namespace, key)` was derived.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SourceRef {
    /// The import lineage.
    #[schemars(with = "UuidS")]
    pub lineage: Id<ImportLineage>,
    /// The source key, byte for byte (NFC), such as `qet:el:<uuid>`.
    pub key: String,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// An ID whose target kind is open (a report block's manual selection, an import namespace).
pub type AnyId = Id<()>;

open_enum!(Unit, Endpoint,);
