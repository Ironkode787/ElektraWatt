// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Library documents embedded in a project under `lib/` (doc 05 §3.4, §13.2; doc 07 §2; doc 09 §2.5):
//! `part` (the part copy), `symbol`, `fndef`, `form`, `manufacturer` and `macro`, each a [`LibCopy`] of its
//! item; and the project record `macro_instance` that a placed macro leaves (doc 03 §7).
//!
//! Strings are NFC (doc 05 §3.1): `MlText` and `Ident` members reject other text, and plain `String`
//! members are normalised with every other string by the loader's [`normalize_nfc`](crate::normalize_nfc)
//! pass before typed reading.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use ew_ids::Id;
use ew_mltext::{Ident, MlText};
use ew_units::{Angle2, Dec3, Grid, Nm, Pt2, Rect, Vec2Nm};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::connect::{AcDc, PotentialType};
use crate::json::{Extra, de_extra, is_default, is_false, is_true, is_v1, r#true, v1};
use crate::part_sections::PartSections;
use crate::proxy::{Angle2S, Dec3S, GridS, IdentS, MlTextS, NmS, Pt2S, UuidS, Vec2NmS, WebAddressS};
use crate::set::{KeyedList, Set, keyed};
use crate::track::{buffer, caused, de_here, de_member, invalid, open_enum, path_of, push_token, raise};
use crate::value::{AnyId, Bounds, Date, LibRef, Sha256, TechValue};
use crate::{SchemaError, ValueCause};

mod form;
mod part;

pub use form::*;
pub use part::*;

// ---------------------------------------------------------------------------------------------------------
// Copy envelope and item metadata

/// An embedded library copy (doc 07 §2.1, doc 05 §13.2): `$k`, `id` (the copy ID
/// `v5(NS_LIBCOPY, library ‖ item)`), `$v`, the copy metadata, then the item's own members.
///
/// `sha256` is taken over the canonical compact JSON of the item's own members, without `id` and the copy
/// metadata, so the copy's hash equals the published item's (EW-CORE-014).
///
/// Deserialisation reads the copy metadata itself and hands the remaining members to the item's own
/// deserialiser, so errors inside the item keep their paths (a flattened field would lose them).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, JsonSchema)]
pub struct LibCopy<T> {
    /// The copy ID.
    #[schemars(with = "UuidS")]
    pub id: Id<T>,
    /// Per-kind schema version `$v`, omitted when 1.
    #[serde(rename = "$v", default = "v1", skip_serializing_if = "is_v1")]
    pub v: u16,
    /// The library's UUID (the project ID for project-local items).
    #[schemars(with = "UuidS")]
    pub library_id: Id<Library>,
    /// The item's UUID, stable across versions.
    #[schemars(with = "UuidS")]
    pub item_id: Id<LibItem>,
    /// The item's semantic version (`MAJOR.MINOR.PATCH`).
    pub version: String,
    /// Hash of the item's own members.
    pub sha256: Sha256,
    /// The item.
    #[serde(flatten)]
    pub item: T,
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for LibCopy<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        fn take<U: DeserializeOwned>(map: &mut Map<String, Value>, key: &str) -> Result<U, SchemaError> {
            match map.remove(key) {
                Some(value) => de_member(key, &value),
                None => Err(invalid(format!("missing field `{key}`"))),
            }
        }
        let Value::Object(mut map) = buffer(deserializer)? else {
            return Err(raise(caused(crate::Cause::Value(
                crate::ValueCause::NotADocument,
            ))));
        };
        let mut read = || -> Result<LibCopy<T>, SchemaError> {
            let v = match map.remove("$v") {
                Some(value) => de_member("$v", &value)?,
                None => v1(),
            };
            Ok(LibCopy {
                id: take(&mut map, "id")?,
                v,
                library_id: take(&mut map, "library_id")?,
                item_id: take(&mut map, "item_id")?,
                version: take(&mut map, "version")?,
                sha256: take(&mut map, "sha256")?,
                item: de_here(&Value::Object(std::mem::take(&mut map)))?,
            })
        };
        read().map_err(raise)
    }
}

/// The numeric core `[major, minor, patch]` of the semantic version `v` (a [`LibCopy`]'s `version`): the text
/// before the first `-` or `+` (a pre-release or build part is ignored) as three dot-separated decimal numbers, leading
/// zeros allowed, no white space; `None` for anything else.
pub fn semver_core(v: &str) -> Option<[u64; 3]> {
    let core = v.split(['-', '+']).next()?;
    let parts: Vec<u64> = core.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    match parts[..] {
        [a, b, c] => Some([a, b, c]),
        _ => None,
    }
}

/// The next patch version of `v` (`1.0.0` → `1.0.1`): `v` is exactly three dot-separated decimal numbers; `None` for
/// any other text and on overflow. The form an import into a library takes for a changed item.
pub fn next_patch(v: &str) -> Option<String> {
    let mut it = v.split('.');
    let (major, minor, patch) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() {
        return None;
    }
    let n = |s: &str| s.parse::<u64>().ok();
    Some(format!(
        "{}.{}.{}",
        n(major)?,
        n(minor)?,
        n(patch)?.checked_add(1)?
    ))
}

/// The version after `v` by its last number (`1.0.0` → `1.0.1`, `1.0` → `1.1`); `None` for a version that does not end
/// in a number up to 2³² − 1 and on overflow. The symbol editor's form for a symbol saved again.
pub fn next_by_last_number(v: &str) -> Option<String> {
    let (head, last) = v.rsplit_once('.')?;
    let next = last.parse::<u32>().ok()?.checked_add(1)?;
    Some(format!("{head}.{next}"))
}

/// The next minor version of `v`'s numeric core ([`semver_core`]: `1.2.3` → `1.3.0`); `None` for a version without
/// one and when the minor number is the largest one. The form a macro saved again takes.
pub fn next_minor(v: &str) -> Option<String> {
    let [a, b, _] = semver_core(v)?;
    Some(format!("{a}.{}.0", b.checked_add(1)?))
}

/// Whether `v` is a plain version `MAJOR.MINOR.PATCH`, as a symbol drawn in the symbol editor takes it: three
/// non-empty parts, none with a leading zero, each a number up to 2³² − 1, and no pre-release or build part.
pub fn is_plain_semver(v: &str) -> bool {
    let parts: Vec<_> = v.split('.').collect();
    parts.len() == 3
        && !parts
            .iter()
            .any(|p| p.is_empty() || (p.len() > 1 && p.starts_with('0')) || p.parse::<u32>().is_err())
}

/// The marker type of library IDs (`library_id`, `LibRef.library`).
#[derive(Debug)]
pub enum Library {}

/// The marker type of library item IDs (`item_id`, `LibRef.item`), stable across versions.
#[derive(Debug)]
pub enum LibItem {}

/// Provenance of a library item (doc 07 §2.1, §2.5). The item's semantic version is the copy metadata
/// `version` of the [`LibCopy`] and is stored once, there.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct ItemMeta {
    /// Human key (`pxc.2904602`, `ew.iec.mcb-1pn`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub key: Option<Ident>,
    /// SPDX licence expression of the item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    /// Where the data came from: datasheet references, file hashes, manual entry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
    /// Date of the data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of: Option<Date>,
    /// Confidence per section, keyed by section name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub confidence: BTreeMap<String, Confidence>,
    /// Item status; default released.
    #[serde(default, skip_serializing_if = "is_default")]
    pub status: ItemStatus,
    /// Imported content under foreign terms.
    #[serde(default, skip_serializing_if = "is_false")]
    pub foreign_terms: bool,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl ItemMeta {
    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        *self == ItemMeta::default()
    }
}

/// Confidence of one section of library data.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Confidence")]
pub enum Confidence {
    /// Checked against a source.
    Verified,
    /// Not yet checked.
    Unverified,
    /// Test data.
    Test,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// Status of a library item.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "ItemStatus")]
pub enum ItemStatus {
    /// Draft.
    Draft,
    /// Released (the default).
    #[default]
    Released,
    /// Deprecated, with an optional successor: `{"deprecated": {"successor": …}}`.
    Deprecated(Deprecation),
    /// Withdrawn.
    Withdrawn,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// The payload of [`ItemStatus::Deprecated`].
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct Deprecation {
    /// The successor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub successor: Option<LibRef>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A three-level function category `[category, group, definition]`, such as
/// `["ProtectionOvercurrent", "MCB", "1P+N"]` (doc 07 §2.4, FR-SYM-005).
pub type CategoryKey = (Ident, Ident, Ident);

/// Schema of [`CategoryKey`].
pub(crate) type CategoryKeyS = (IdentS, IdentS, IdentS);

// ---------------------------------------------------------------------------------------------------------
// Graphics

/// A house pen or an explicit width (doc 07 §2.3, FR-SYM-003): `"p026"` or `{"width": nm}`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Pen")]
pub enum Pen {
    /// 0.13 mm.
    P013,
    /// 0.18 mm.
    P018,
    /// 0.26 mm.
    P026,
    /// 0.42 mm.
    P042,
    /// 0.52 mm.
    P052,
    /// 1.30 mm.
    P130,
    /// An explicit width.
    Width(#[schemars(with = "NmS")] Nm),
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// A dash pattern scaled by the pen width (doc 07 §2.3).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Dash")]
pub enum Dash {
    /// Solid (the default).
    #[default]
    Solid,
    /// Dash 4, gap 2 (× pen width).
    Dash42,
    /// Dot 1, gap 2.
    Dot12,
    /// Dash-dot.
    DashDot,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// An sRGB colour, `"#rrggbb"` in lower case.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rgb(pub [u8; 3]);

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0[0], self.0[1], self.0[2])
    }
}

impl FromStr for Rgb {
    type Err = String;

    fn from_str(s: &str) -> Result<Rgb, String> {
        let hex = s.strip_prefix('#').unwrap_or("");
        let ok = hex.len() == 6 && hex.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
        if !ok {
            return Err(format!("not a colour \"#rrggbb\" in lower case: {s:?}"));
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|e| e.to_string());
        Ok(Rgb([byte(0)?, byte(2)?, byte(4)?]))
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        ValueCause::begin_read();
        let s = Cow::<str>::deserialize(deserializer)?;
        s.parse()
            .map_err(|_: String| ValueCause::Rgb(s.to_string()).refuse())
    }
}

impl JsonSchema for Rgb {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Rgb")
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({"type": "string", "pattern": "^#[0-9a-f]{6}$"})
    }
}

/// A drawing colour: the layer's colour (the default) or an explicit sRGB value.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Colour")]
pub enum Colour {
    /// The layer's colour (the default).
    #[default]
    ByLayer,
    /// An explicit colour.
    Rgb(Rgb),
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// How a primitive is stroked.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Stroke {
    /// Pen.
    pub pen: Pen,
    /// Dash pattern; default solid.
    #[serde(default, skip_serializing_if = "is_default")]
    pub dash: Dash,
    /// Colour; default by layer.
    #[serde(default, skip_serializing_if = "is_default")]
    pub colour: Colour,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A graphic primitive in nanometres, relative to its owner's origin (doc 07 §2.3).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Primitive")]
pub enum Primitive {
    /// A straight line.
    Line(LinePrim),
    /// An open polyline.
    Polyline(PolylinePrim),
    /// A rectangle with optional rounded corners and drop shadow.
    Rect(RectPrim),
    /// A circle.
    Circle(CirclePrim),
    /// An ellipse in a bounding rectangle.
    Ellipse(EllipsePrim),
    /// An elliptic arc in a bounding rectangle.
    Arc(ArcPrim),
    /// A polygon.
    Polygon(PolygonPrim),
    /// A text.
    Text(TextPrim),
    /// An image asset.
    Image(ImagePrim),
    /// A primitive of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// A straight line.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct LinePrim {
    /// Start.
    #[schemars(with = "Pt2S")]
    pub from: Pt2,
    /// End.
    #[schemars(with = "Pt2S")]
    pub to: Pt2,
    /// Stroke; absent means not stroked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Stroke>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// An open polyline.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PolylinePrim {
    /// Points in order.
    #[schemars(with = "Vec<Pt2S>")]
    pub points: Vec<Pt2>,
    /// Stroke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Stroke>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A rectangle.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct RectPrim {
    /// The rectangle.
    pub rect: Bounds,
    /// Horizontal corner radius.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "NmS")]
    pub rx: Nm,
    /// Vertical corner radius.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "NmS")]
    pub ry: Nm,
    /// Offset of the filled drop shadow (FR-SYM-003).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<NmS>")]
    pub shadow: Option<Nm>,
    /// Stroke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Stroke>,
    /// Fill; absent means not filled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Colour>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A circle.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct CirclePrim {
    /// Centre.
    #[schemars(with = "Pt2S")]
    pub centre: Pt2,
    /// Radius.
    #[schemars(with = "NmS")]
    pub r: Nm,
    /// Stroke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Stroke>,
    /// Fill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Colour>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// An ellipse.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct EllipsePrim {
    /// The bounding rectangle.
    pub rect: Bounds,
    /// Stroke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Stroke>,
    /// Fill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Colour>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// An elliptic arc (QET's arc: bounding rectangle, start angle and sweep, counter-clockwise).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ArcPrim {
    /// The bounding rectangle of the full ellipse.
    pub rect: Bounds,
    /// Start angle.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "Angle2S")]
    pub start: Angle2,
    /// Sweep angle.
    #[schemars(with = "Angle2S")]
    pub sweep: Angle2,
    /// Stroke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Stroke>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A polygon.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PolygonPrim {
    /// Points in order.
    #[schemars(with = "Vec<Pt2S>")]
    pub points: Vec<Pt2>,
    /// Whether the last point joins the first.
    #[serde(default, skip_serializing_if = "is_false")]
    pub closed: bool,
    /// Stroke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Stroke>,
    /// Fill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Colour>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A text primitive.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct TextPrim {
    /// Anchor point.
    #[schemars(with = "Pt2S")]
    pub pos: Pt2,
    /// The text.
    #[schemars(with = "MlTextS")]
    pub text: MlText,
    /// Text style key (`text.normal`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub style: Option<Ident>,
    /// Alignment of the text at `pos`.
    pub align: Align,
    /// Rotation.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "Angle2S")]
    pub angle: Angle2,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// An image asset placed in a rectangle.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ImagePrim {
    /// The placement.
    pub rect: Bounds,
    /// The asset `assets/<sha256>.<ext>`.
    pub asset: Sha256,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Text alignment at the anchor point: nine positions of the text's box, and three on its first line's baseline
/// (doc 09 §4.8; since 0.3.5, an older build prints those three as centred).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Align")]
pub enum Align {
    /// Top left.
    TopLeft,
    /// Top centre.
    TopCentre,
    /// Top right.
    TopRight,
    /// Middle left.
    MiddleLeft,
    /// Centre.
    Centre,
    /// Middle right.
    MiddleRight,
    /// Bottom left.
    BottomLeft,
    /// Bottom centre.
    BottomCentre,
    /// Bottom right.
    BottomRight,
    /// The first line's baseline on the point, the text starting there.
    BaselineLeft,
    /// The first line's baseline on the point, the text centred on it.
    BaselineCentre,
    /// The first line's baseline on the point, the text ending there.
    BaselineRight,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// One of four directions on the sheet.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Dir4")]
pub enum Dir4 {
    /// Up (−y).
    Up,
    /// Right (+x).
    Right,
    /// Down (+y).
    Down,
    /// Left (−x).
    Left,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

// ---------------------------------------------------------------------------------------------------------
// Symbol

/// Representation types (doc 03 §6, doc 07 §2.3). `panel_front` is a symbol type only: panel-front
/// representations are derived, never stored (ADR-0006 amendment 3).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "RepType")]
pub enum RepType {
    /// Multi-line (the default).
    #[default]
    MultiLine,
    /// Single-line.
    SingleLine,
    /// Overview.
    Overview,
    /// Fluid.
    Fluid,
    /// Bus topology.
    Topology,
    /// Contact image.
    ContactImage,
    /// Panel front (symbol graphics only).
    PanelFront,
    /// Strip segment.
    StripSegment,
    /// Graphic.
    Graphic,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

impl RepType {
    /// The kinds of symbol that draw a piece of a part where the part is drawn: a schematic page's first, then a fluid
    /// page's, which a pneumatic piece alone has (doc 07 §5.14 rule 6).
    pub const PIECE: [RepType; 2] = [RepType::MultiLine, RepType::Fluid];
}

/// Discipline of a connection point.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Discipline")]
pub enum Discipline {
    /// Electrical (the default).
    #[default]
    Electrical,
    /// Pneumatic.
    Pneumatic,
    /// Vacuum.
    Vacuum,
    /// Hydraulic.
    Hydraulic,
    /// Bus.
    Bus,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// Graphics plus CP geometry (doc 07 §2.3), library item kind `symbol`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SymbolDef {
    /// Provenance.
    #[serde(default, skip_serializing_if = "ItemMeta::is_empty")]
    pub meta: ItemMeta,
    /// Name.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub name: MlText,
    /// Search keywords (a set, sorted).
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    #[schemars(with = "Set<IdentS>")]
    pub keywords: Set<Ident>,
    /// Representation type; default multi-line.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rep_type: RepType,
    /// Exactly one function definition (FR-SYM-005).
    pub fndef: LibRef,
    /// Native connection grid.
    #[schemars(with = "GridS")]
    pub grid: Grid,
    /// Graphics relative to the origin.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphics: Vec<Primitive>,
    /// Connection points, keyed by `idx`.
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub cps: KeyedList<SymbolCp>,
    /// Typed text slots.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_slots: Vec<TextSlot>,
    /// Named slot sets (FR-SYM-012).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arrangements: Vec<Arrangement>,
    /// Anchor policy for cross-references (FR-SYM-010); default the origin.
    #[serde(default, skip_serializing_if = "is_default")]
    pub anchor: AnchorPolicy,
    /// Ends of derived mechanical linkages (FR-SYM-014).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub link_points: Vec<NamedPoint>,
    /// Stored contact-image and CP variants; orientation variants A–H are derived.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_variants: Vec<ExtraVariant>,
    /// IEC 60617 identifier ("S00nnn"), metadata only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub iec60617_ref: Option<Ident>,
    /// ISO 1219 identifier, metadata only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub iso1219_ref: Option<Ident>,
    /// Unknown members and plugin keys.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One connection point of a symbol.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SymbolCp {
    /// The symbol's own CP index.
    pub idx: u16,
    /// The FnDef CP it draws.
    pub fn_cp: u16,
    /// Position on the connection grid.
    #[schemars(with = "Pt2S")]
    pub pos: Pt2,
    /// Direction a wire leaves the CP.
    pub dir: Dir4,
    /// Discipline; default electrical.
    #[serde(default, skip_serializing_if = "is_default")]
    pub discipline: Discipline,
    /// The bus interface whose socket `fn_cp` this CP draws, on a bus symbol (doc 10 §2.7): it stands for CP
    /// `fn_cp` of the drawn function whose bus port carries this interface and [`port_label`](Self::port_label);
    /// absent, the CP draws as any symbol's (its pin-map entry, else the first function's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub interface: Option<Ident>,
    /// The port label of an interface listed port by port ("P1R"), beside [`interface`](Self::interface).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub port_label: Option<Ident>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A typed text slot of a symbol (doc 07 §2.3). Its height comes from the text style bound to its kind unless
/// the slot names its own `style`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct TextSlot {
    /// What the slot prints.
    pub kind: SlotKind,
    /// Position.
    #[schemars(with = "Pt2S")]
    pub pos: Pt2,
    /// Rotation.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(with = "Angle2S")]
    pub rot: Angle2,
    /// Alignment at `pos`.
    pub align: Align,
    /// Visible by default.
    #[serde(default, skip_serializing_if = "is_false")]
    pub visible: bool,
    /// Maximum width before shrinking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<NmS>")]
    pub max_width: Option<Nm>,
    /// Name of the text style that replaces the style bound to the slot's kind; absent
    /// means the kind's style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub style: Option<Ident>,
    /// What the slot prints when its own value is empty (doc 11 §3.1); absent means nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<SlotFallback>,
    /// The solenoid (its designation, `14` or `12`) whose PLC address a `plc_address` slot prints, so that a valve
    /// with two solenoids shows each address at its own solenoid (0.3.0); absent prints every solenoid's address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub solenoid: Option<Ident>,
    /// The bus interface whose address a `bus_address` slot of a bus symbol prints (doc 10 §2.7), in the symbol's
    /// form (a PROFINET name and its IP address on two lines); absent, the slot prints the drawn first function's
    /// address as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub interface: Option<Ident>,
    /// The port label of an interface listed port by port ("P1R"), beside [`interface`](Self::interface).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub port_label: Option<Ident>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// What a text slot prints when its own value is empty.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "SlotFallback")]
pub enum SlotFallback {
    /// The process tag of the device the valve drives, else the valve's own (doc 11 §3.3).
    ProcessTag,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// What a text slot prints (doc 07 §2.3).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "SlotKind")]
pub enum SlotKind {
    /// Device tag.
    Tag,
    /// Function text.
    FunctionText,
    /// Technical data.
    TechData,
    /// Manufacturer.
    Manufacturer,
    /// Part number.
    PartNumber,
    /// Type designation.
    TypeDesignation,
    /// Designation of CP `idx`.
    CpDesignation(u16),
    /// Cross-reference.
    Xref,
    /// PLC address.
    PlcAddress,
    /// Process tag.
    ProcessTag,
    /// A user property.
    UserProp(#[schemars(with = "IdentS")] Ident),
    /// Contact image.
    ContactImage,
    /// The order code of the device's first assembly config (doc 10 §6 folio 3, D-36).
    OrderCode,
    /// The station address of the drawn function's bus port, "Node TBD" or "Node 3" (FR-BUS-006); empty for a port without an address.
    BusAddress,
    /// The termination of the drawn function's bus port, `Switch to "ON"` (FR-BUS-004); empty for a
    /// port without a termination switch.
    BusTermination,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// A named set of visible text slots, by index into `text_slots` ("full", "tag + rating").
#[derive(Clone, PartialEq, Eq, Debug, Serialize, JsonSchema)]
pub struct Arrangement {
    /// The name.
    #[schemars(with = "IdentS")]
    pub name: Ident,
    /// Indices of the visible slots (a set, sorted).
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    pub slots: Set<u16>,
    /// Unknown members.
    #[serde(flatten)]
    pub extra: Extra,
}

/// An arrangement as a file lists it: the slots a plain list, which [`Arrangement`] reads as a set.
#[derive(Deserialize)]
struct ArrangementWire {
    name: Ident,
    #[serde(default)]
    slots: Vec<u16>,
    #[serde(flatten, deserialize_with = "de_extra")]
    extra: Extra,
}

/// The slots are a set: a file may list them in any order (they are held in the stored order, the order of the numbers'
/// text: `[0, 1, 10, 11, 2, …]`, 10 before 2), and nothing a person meant is lost by it. A slot listed twice is a slip
/// that is refused with the arrangement and the slot named ([`SchemaError::SlotListedTwice`]), which is why the
/// arrangement reads its own slots.
impl<'de> Deserialize<'de> for Arrangement {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = ArrangementWire::deserialize(deserializer)?;
        let mut seen = std::collections::BTreeSet::new();
        if let Some(at) = wire.slots.iter().position(|slot| !seen.insert(*slot)) {
            let mut path = path_of("slots");
            push_token(&mut path, &at.to_string());
            return Err(raise(SchemaError::SlotListedTwice {
                path,
                arrangement: wire.name.as_str().to_owned(),
                slot: wire.slots[at],
            }));
        }
        Ok(Arrangement {
            name: wire.name,
            slots: Set::from(wire.slots),
            extra: wire.extra,
        })
    }
}

/// Where a symbol's cross-reference anchor lies (FR-SYM-010).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "AnchorPolicy")]
pub enum AnchorPolicy {
    /// The symbol origin (the default).
    #[default]
    Origin,
    /// The position of a text slot.
    Slot(SlotKind),
    /// The centre of the graphics.
    GraphicCentre,
    /// A named point.
    Named(#[schemars(with = "Pt2S")] Pt2),
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// A named point of a symbol.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct NamedPoint {
    /// The name.
    #[schemars(with = "IdentS")]
    pub name: Ident,
    /// The point.
    #[schemars(with = "Pt2S")]
    pub pos: Pt2,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A stored symbol variant with its own graphics and CPs.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExtraVariant {
    /// The variant kind.
    pub kind: ExtraVariantKind,
    /// Its graphics.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphics: Vec<Primitive>,
    /// Its CPs, keyed by `idx`.
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub cps: KeyedList<SymbolCp>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Kind of a stored symbol variant.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "ExtraVariantKind")]
pub enum ExtraVariantKind {
    /// Contact image.
    ContactImage,
    /// CP variant.
    CpVariant,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

// ---------------------------------------------------------------------------------------------------------
// Function definition

/// What a function is, independent of how it looks (doc 03 §7, doc 07 §2.4), library item kind `fndef`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct FnDef {
    /// Provenance.
    #[serde(default, skip_serializing_if = "ItemMeta::is_empty")]
    pub meta: ItemMeta,
    /// Three-level category.
    #[schemars(with = "CategoryKeyS")]
    pub category: CategoryKey,
    /// Contact kind.
    pub contact_kind: ContactKind,
    /// Connection points, keyed by `idx`.
    #[serde(default, skip_serializing_if = "KeyedList::is_empty")]
    pub cps: KeyedList<CpDef>,
    /// Internal connectivity.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub internal: Vec<InternalLinkDef>,
    /// Flags.
    #[serde(default, skip_serializing_if = "FnFlags::is_empty")]
    pub flags: FnFlags,
    /// The switching model of a valve or another fluid component with flow paths (doc 11 §2.3, FR-FLU-007);
    /// optional and additive within format 0.1 (ADR-0011 amendment 6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valve_model: Option<ValveModel>,
    /// Unknown members and plugin keys.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl FnDef {
    /// Whether this is a mark FnDef (doc 11 §3.4 rule 2): no connection points and a category level
    /// `CylinderSensor`. A function on one stands for its sensor beside the actuator and takes none of its part's
    /// pins ([`TemplateFn::function_cps`]).
    #[must_use]
    pub fn is_mark(&self) -> bool {
        let (a, b, c) = &self.category;
        self.cps.is_empty() && [a, b, c].iter().any(|l| l.as_str() == "CylinderSensor")
    }
}

/// The switching model of a valve (doc 11 §2.3): one section, or two for a body with independently switched halves
/// (2×3/2). Media propagation reads the union of the paths of every position (doc 11 §5.3).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct ValveModel {
    /// The sections.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<ValveSection>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One independently switched section of a valve (doc 11 §2.3).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct ValveSection {
    /// The switching positions in drawn order (ISO 1219 labels a, b, and 0 for a centre position).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub positions: Vec<SwitchPos>,
    /// The index of the position held without a signal; absent: bistable (the last command holds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<u8>,
    /// Which actuator drives which position.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actuation: Vec<Actuation>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One switching position: its label and its flow paths between CPs of the FnDef (by CP index).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SwitchPos {
    /// The label ("a", "b", "0").
    #[schemars(with = "IdentS")]
    pub label: Ident,
    /// The paths of this position.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<ValvePath>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One path of a switching position (doc 11 §2.3), between CP indexes of the FnDef.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "ValvePath")]
pub enum ValvePath {
    /// A directional path: a medium flows from `from` to `to` only.
    Flow {
        /// The CP the medium enters at.
        from: u16,
        /// The CP it leaves at.
        to: u16,
    },
    /// A path that conducts both ways.
    Open {
        /// One CP.
        a: u16,
        /// The other CP.
        b: u16,
    },
    /// A closed CP.
    Closed(u16),
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// Which actuator selects which position of a section (doc 11 §2.3).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Actuation {
    /// The actuator.
    pub actuator: Actuator,
    /// The index of the position it selects.
    pub selects: u8,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// An actuator of a valve section (doc 11 §2.3). Which side of the symbol carries it is graphics only.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Actuator")]
pub enum Actuator {
    /// A solenoid, matched to the part's `fluid.solenoids` and the coil function ("14", "12").
    Solenoid {
        /// The solenoid's designation.
        #[schemars(with = "IdentS")]
        solenoid: Ident,
    },
    /// A pilot signal at a CP of the FnDef.
    Pilot {
        /// The pilot port's CP index.
        port: u16,
    },
    /// A spring.
    Spring,
    /// An air spring.
    AirSpring,
    /// A manual override, with or without detent.
    ManualOverride {
        /// Whether it latches.
        #[serde(default, skip_serializing_if = "is_false")]
        detent: bool,
    },
    /// A detent.
    Detent,
    /// A pushbutton.
    Pushbutton,
    /// A lever.
    Lever,
    /// A roller.
    Roller,
    /// A pedal.
    Pedal,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// Contact kinds (doc 03 §7).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "ContactKind")]
pub enum ContactKind {
    /// Normally open.
    No,
    /// Normally closed.
    Nc,
    /// Change-over.
    Co,
    /// Coil.
    Coil,
    /// Pole.
    Pole,
    /// Terminal.
    Terminal,
    /// Black box.
    BlackBox,
    /// PLC input or output.
    PlcIo,
    /// Bus port.
    BusPort,
    /// Valve.
    Valve,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

impl ContactKind {
    /// Whether this is a contact's kind: normally open, normally closed or change-over.
    #[must_use]
    pub fn is_contact(&self) -> bool {
        matches!(self, ContactKind::No | ContactKind::Nc | ContactKind::Co)
    }
}

/// One connection point of a function definition (doc 03 §7).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct CpDef {
    /// Internal, unique index.
    pub idx: u16,
    /// Printed designation; duplicates allowed (REF-029).
    #[schemars(with = "IdentS")]
    pub designation: Ident,
    /// Alias ("L1").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub alias: Option<Ident>,
    /// Discipline; default electrical.
    #[serde(default, skip_serializing_if = "is_default")]
    pub discipline: Discipline,
    /// Potential role (PSU "+" is L+).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potential_role: Option<PotentialType>,
    /// Output of a source function; roots potential flow.
    #[serde(default, skip_serializing_if = "is_false")]
    pub source_output: bool,
    /// May stay free by design (EW-POT-009 skips it).
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
    /// Terminal level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// Terminal side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    /// Terminal clamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clamp: Option<ClampKey>,
    /// A drawn, wireable point; default true (false for an internal VMPA coil).
    #[serde(default = "r#true", skip_serializing_if = "is_true")]
    pub physical: bool,
    /// The role of a fluid port (doc 11 §2.2); absent on an electrical CP.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port_role: Option<FluidPortRole>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The role of a fluid port (doc 11 §2.2), named by its ISO 5599 port number where it has one.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "FluidPortRole")]
pub enum FluidPortRole {
    /// Supply, port 1.
    Supply1,
    /// Working port 2.
    Working2,
    /// Working port 4.
    Working4,
    /// Exhaust port 3.
    Exhaust3,
    /// Exhaust port 5.
    Exhaust5,
    /// Pilot port 10.
    Pilot10,
    /// Pilot port 12.
    Pilot12,
    /// Pilot port 14.
    Pilot14,
    /// Pilot exhaust port 82.
    PilotExhaust82,
    /// Pilot exhaust port 84.
    PilotExhaust84,
    /// External pilot supply.
    ExternalPilot,
    /// A consumer's port (a cylinder's A or B).
    Consumer,
    /// A sensing port.
    Sensing,
    /// Any other fluid port.
    Generic,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// A terminal side (doc 08 §2.1: side 1 is internal and side 2 external unless `Strip.field_side` says
/// otherwise).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "Side")]
pub enum Side {
    /// Side 1.
    Side1,
    /// Side 2.
    Side2,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// The clamp of a terminal CP (doc 08 §2.3): `{"clamp": "a"}`, `{"shaft": 1}` or `"rail_foot"`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "ClampKey")]
pub enum ClampKey {
    /// A wire clamp a, b, c ….
    Clamp(char),
    /// A bridge shaft.
    Shaft(u8),
    /// The rail foot of a PE terminal.
    RailFoot,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// One internal link between two CPs of a definition.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct InternalLinkDef {
    /// First CP index.
    pub a: u16,
    /// Second CP index.
    pub b: u16,
    /// Link kind.
    pub kind: InternalKind,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Kind of an internal link.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "InternalKind")]
pub enum InternalKind {
    /// A short: the CPs are one signal.
    Short,
    /// A pass-through pair: propagates the potential type; `opens` sets "switched".
    PassThrough(PassThroughSpec),
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// The payload of [`InternalKind::PassThrough`].
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct PassThroughSpec {
    /// The contact can open.
    #[serde(default, skip_serializing_if = "is_false")]
    pub opens: bool,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// Flags of a function definition.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct FnFlags {
    /// A 2-pole switch that disconnects N with L (EW-POT-013).
    #[serde(default, skip_serializing_if = "is_false")]
    pub switches_n_with_l: bool,
    /// A neutral isolating terminal.
    #[serde(default, skip_serializing_if = "is_false")]
    pub n_isolation: bool,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

impl FnFlags {
    /// Whether no flag is set.
    pub fn is_empty(&self) -> bool {
        *self == FnFlags::default()
    }
}

// ---------------------------------------------------------------------------------------------------------
// Manufacturer

/// A manufacturer master record (FR-PRT-002, doc 07 §2.5), library item kind `manufacturer`; embedded under
/// `lib/manufacturers/` as a `LibCopy<Manufacturer>`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Manufacturer {
    /// Provenance.
    #[serde(default, skip_serializing_if = "ItemMeta::is_empty")]
    pub meta: ItemMeta,
    /// The short code ("PXC").
    #[schemars(with = "IdentS")]
    pub key: Ident,
    /// The name ("Phoenix Contact").
    #[schemars(with = "MlTextS")]
    pub name: MlText,
    /// Other spellings that importers resolve to this record ("Schneider").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<IdentS>")]
    pub aliases: Vec<Ident>,
    /// Brands of the manufacturer ("Holec").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<IdentS>")]
    pub brands: Vec<Ident>,
    /// Unknown members and plugin keys.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

// ---------------------------------------------------------------------------------------------------------
// PLC address profile

/// A PLC address profile (doc 10 §2.5, FR-PLC-008), library item kind `plc_profile`; embedded under
/// `lib/plc-profiles/` as a `LibCopy<PlcProfileDef>`. The item's version is the library's semver; `profile.version`
/// is the pin a configuration project names (`id@version`), and what a profile renders changes only with a new
/// `profile.version`, never by an edit of a published one. Whether the notation renders is `ew-plcaddr`'s check.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlcProfileDef {
    /// Provenance.
    #[serde(default, skip_serializing_if = "ItemMeta::is_empty")]
    pub meta: ItemMeta,
    /// The pin: the profile's ID and version.
    pub profile: PlcProfilePin,
    /// The display label ("Siemens TIA (international)").
    pub label: String,
    /// Whether addresses are absolute (false for a tag-based platform).
    pub absolute: bool,
    /// The number base of rendered numbers.
    pub base: u32,
    /// Bits per addressing unit.
    pub unit_bits: u32,
    /// The alignment of multi-unit values, in units.
    pub word_align: u32,
    /// The area and size mnemonics.
    pub mnemonics: PlcMnemonics,
    /// The render templates and prefixes.
    pub render: PlcRender,
    /// What the parser accepts beyond the render form.
    #[serde(default, skip_serializing_if = "is_default")]
    pub parse: PlcParse,
    /// The allocation defaults.
    pub allocation: PlcAllocation,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The pin of an address profile: `id@version` (`siemens-tia-intl@2027.1`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlcProfilePin {
    /// The profile ID.
    pub id: String,
    /// The profile version.
    pub version: String,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The mnemonics of an address profile.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlcMnemonics {
    /// The area mnemonics.
    pub area: PlcAreaMnemonics,
    /// The size mnemonics.
    pub size: PlcSizeMnemonics,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The area mnemonics of an address profile ("I", "Q", "M", "PI", "PQ").
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlcAreaMnemonics {
    /// Inputs.
    #[serde(rename = "I")]
    pub i: String,
    /// Outputs.
    #[serde(rename = "Q")]
    pub q: String,
    /// Memory.
    #[serde(rename = "M")]
    pub m: String,
    /// Peripheral inputs.
    #[serde(rename = "PI")]
    pub pi: String,
    /// Peripheral outputs.
    #[serde(rename = "PQ")]
    pub pq: String,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The size mnemonics of an address profile ("", "B", "W", "D", "L").
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlcSizeMnemonics {
    /// A bit.
    pub bit: String,
    /// A byte.
    pub byte: String,
    /// A word.
    pub word: String,
    /// A double word.
    pub dword: String,
    /// A long word.
    pub lword: String,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The render templates of an address profile: `{area}`, `{size}`, `{byte}` and `{bit}` are replaced.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlcRender {
    /// A bit address ("{area}{byte}.{bit}").
    pub bit: String,
    /// A unit address ("{area}{size}{byte}").
    pub unit: String,
    /// The prefix on pages and reports.
    pub drawing: String,
    /// The prefix in exchange files.
    pub exchange: String,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// What the parser of an address profile accepts beyond the render form (doc 10 §2.5 `[profile.parse]`): kept as
/// data; the parser reads the drawing and exchange prefixes.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct PlcParse {
    /// The accepted prefixes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prefixes: Vec<String>,
    /// A suffix accepted on import and reported (":P").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peripheral_suffix: Option<String>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The allocation defaults of an address profile.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlcAllocation {
    /// The allocation scheme ("packed").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    /// The first units of digital and analogue allocation.
    pub start: PlcAllocationStart,
    /// Whether the allocation rules are verified against the vendor's.
    pub verified: bool,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The first units of an address profile's allocation.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlcAllocationStart {
    /// Digital.
    pub digital: u32,
    /// Analogue.
    pub analog: u32,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

// ---------------------------------------------------------------------------------------------------------
// Macro

/// A reusable fragment (doc 07 §2.7, doc 03 §7), library item kind `macro`; embedded under `lib/macros/` as a
/// `LibCopy<MacroDef>`. Placeholder groups live inside the macro, so `placeholder_group` stays a reserved
/// record kind.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct MacroDef {
    /// Provenance.
    #[serde(default, skip_serializing_if = "ItemMeta::is_empty")]
    pub meta: ItemMeta,
    /// Name.
    #[schemars(with = "MlTextS")]
    pub name: MlText,
    /// Description.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub description: MlText,
    /// Window, symbol or page macro.
    pub kind: MacroKind,
    /// The variants, one per representation type and key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<MacroVariant>,
    /// The variables (FR-MAC-004).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<VarDef>,
    /// The placeholder groups (FR-MAC-018).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<PlaceholderGroup>,
    /// The value sets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub value_sets: Vec<ValueSet>,
    /// The thumbnail asset `assets/<sha256>.<ext>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<Sha256>,
    /// Unknown members and plugin keys.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The kind of a macro (FR-MAC-001, FR-MAC-002, FR-MAC-012).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "MacroKind")]
pub enum MacroKind {
    /// A window macro: a selection on one page.
    Window,
    /// A symbol macro.
    Symbol,
    /// A page macro: whole pages.
    Page,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// One variant of a macro.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct MacroVariant {
    /// The representation type it is drawn for.
    pub rep_type: RepType,
    /// The variant key.
    #[schemars(with = "IdentS")]
    pub key: Ident,
    /// The project fragment (`#ew-fragment v1`), kept as JSON here; `ew-commands` parses it.
    pub fragment: Value,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A macro variable (FR-MAC-004).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct VarDef {
    /// The variable name.
    #[schemars(with = "IdentS")]
    pub name: Ident,
    /// The variable type.
    pub ty: VarType,
    /// The field paths the variable sets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bindings: Vec<VarBinding>,
    /// The default value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// The type of a macro variable (doc 07 §2.7).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(remote = "Self")]
#[schemars(rename = "VarType")]
pub enum VarType {
    /// A multilingual text.
    Text,
    /// An identifier.
    Ident,
    /// A number with its unit.
    Number,
    /// A boolean; a placeholder group's `include`.
    Bool,
    /// A device state (used, spare, reserved, not fitted).
    State,
    /// A part (a library reference).
    Part,
    /// A process tag.
    ProcessTag,
    /// The channel number in a module.
    ChannelBinding,
    /// A manual PLC address.
    Address,
    /// A tag counter.
    TagCounter,
    /// An existing device chosen at insertion.
    DeviceRef,
    /// A representation's text slots, a list (a value set moves or resets a slot).
    TextSlots,
    /// A value of a newer format, kept verbatim.
    #[serde(skip)]
    Unknown(Value),
}

/// Where a variable's value goes (doc 07 §2.7 `Binding`): a field path of one fragment record.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct VarBinding {
    /// The fragment-local record ID.
    #[schemars(with = "UuidS")]
    pub record: AnyId,
    /// The field path, such as `device.function_text`.
    pub field: String,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A placeholder group (FR-MAC-018): fragment records that a boolean variable includes or omits.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlaceholderGroup {
    /// The group name.
    #[schemars(with = "IdentS")]
    pub name: Ident,
    /// The fragment-local record IDs of the group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<UuidS>")]
    pub members: Vec<AnyId>,
    /// The name of the boolean variable that includes the group; absent means always included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include: Option<String>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// A named set of variable values.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ValueSet {
    /// The value-set name.
    #[schemars(with = "IdentS")]
    pub name: Ident,
    /// The values, by variable name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, Value>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

/// One placed macro (doc 03 §7, doc 07 §2.7), record kind `macro_instance` (rank 46), in the file of its anchor
/// page: its provenance and "where used".
///
/// Links (`crates/ew-model/invariants.md` §4): `page` cascades (deleting the anchor page deletes the instance),
/// `members` unlinks (a deleted member leaves the list), `macro` forbids removing the macro copy.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct MacroInstance {
    /// The instance ID.
    #[schemars(with = "UuidS")]
    pub id: Id<MacroInstance>,
    /// Per-kind schema version `$v`, omitted when 1.
    #[serde(rename = "$v", default = "v1", skip_serializing_if = "is_v1")]
    pub v: u16,
    /// The macro copy (`lib/macros/`), written `macro`.
    #[serde(rename = "macro")]
    #[schemars(with = "UuidS")]
    pub macro_copy: Id<MacroDef>,
    /// The key of the variant placed.
    #[schemars(with = "IdentS")]
    pub variant: Ident,
    /// The value set used, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub value_set: Option<Ident>,
    /// The values used, by variable name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, Value>,
    /// Fragment-local ID → the record created from it, in insertion order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<(UuidS, UuidS)>")]
    pub members: Vec<(AnyId, AnyId)>,
    /// The anchor page.
    #[schemars(with = "UuidS")]
    pub page: Id<crate::Page>,
    /// Unknown members.
    #[serde(flatten, deserialize_with = "de_extra")]
    pub extra: Extra,
}

keyed!(SymbolCp, idx: u16);
keyed!(CpDef, idx: u16);
keyed!(CpData, idx: u16);
keyed!(FreeProp, key: Ident);
keyed!(PartVariant, key: Ident);

open_enum!(
    Confidence,
    PinFace,
    ItemStatus,
    Pen,
    Dash,
    Colour,
    Primitive,
    Align,
    Dir4,
    RepType,
    Discipline,
    SlotKind,
    SlotFallback,
    AnchorPolicy,
    ExtraVariantKind,
    ContactKind,
    FluidPortRole,
    ValvePath,
    Actuator,
    Side,
    ClampKey,
    InternalKind,
    PartKind,
    OrderUnit,
    ClampType,
    MountKind,
    FrontShape,
    AccessoryPer,
    AlternativeKind,
    DocumentKind,
    FormKind,
    Counting,
    Overflow,
    WrapPolicy,
    MacroKind,
    VarType,
);

#[cfg(test)]
mod tests {
    use super::*;

    /// The three next versions, each by its rule.
    #[test]
    fn the_next_versions_follow_their_rules() {
        assert_eq!(next_patch("1.0.9").as_deref(), Some("1.0.10"));
        assert_eq!(next_patch("1.0"), None);
        assert_eq!(next_by_last_number("1.0").as_deref(), Some("1.1"));
        assert_eq!(next_by_last_number("1.0.0").as_deref(), Some("1.0.1"));
        assert_eq!(next_minor("1.4.7").as_deref(), Some("1.5.0"));
        assert_eq!(next_minor("one"), None);
    }

    #[test]
    fn the_core_of_a_semantic_version() {
        assert_eq!(semver_core("1.2.3"), Some([1, 2, 3]));
        assert_eq!(semver_core("1.10.0-rc.1+b"), Some([1, 10, 0]));
        assert_eq!(semver_core("1.0.0+build-1"), Some([1, 0, 0]));
        assert_eq!(semver_core("01.2.3"), Some([1, 2, 3]));
        assert!(
            semver_core("1.2").is_none() && semver_core("x").is_none() && semver_core("1.2.3.4").is_none()
        );
        assert!(semver_core(" 1.2.3").is_none() && semver_core("").is_none());
        assert!(semver_core("1.10.0") > semver_core("1.9.9"));
    }

    #[test]
    fn a_plain_version() {
        assert!(is_plain_semver("1.0.0") && is_plain_semver("0.10.4294967295"));
        for v in [
            "01.0.0",
            "1.0",
            "1.0.0.0",
            "1..0",
            "1.0.0-rc",
            "1.0.0+b",
            "4294967296.0.0",
            " 1.0.0",
            "",
        ] {
            assert!(!is_plain_semver(v), "{v:?}");
        }
    }
}
