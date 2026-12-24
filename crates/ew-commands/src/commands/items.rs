// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page items: `item.place` (`PlaceItem`; graphics and free texts, FR-SYM-023,
//! FR-SYM-024, and from part 5 images, FR-SYM-025) and `marker.place` (`PlaceMarker`; the group wire marker, FR-CON-023, FR-CON-039), with the checks
//! that `fields.set` repeats after it writes a page item, and the translation `rep.move` applies to the page items
//! and structure boxes it moves.

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_mltext::{Ident, MlText};
use ew_schema::{
    BoxStyle, ColourCode, ColourSpec, Connection, Csa, Extra, FreeText, Graphic, GraphicShape, GraphicStroke,
    ImageItem, LineDash, MarkerField, Page, PageItem, PageItemKind, Representation, Sha256, ShapeArc,
    ShapeCircle, ShapeLine, ShapePoints, ShapeRect, StructureBox, TextAlign, TextAnchor, WireMarker,
};
use ew_units::{Angle2, Nm, Pt2};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::{Angle2S, IdentS, MlTextS, NmS, Pt2S, UuidS};
use crate::tx::TxBuilder;
use ew_l10n::Text;

// -------------------------------------------------------------------------------------------------------------
// Parameters

/// A graphic's shape in command parameters, absolute in page nm (the record's encoding).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ShapeParam {
    /// A straight line from `a` to `b`.
    Line {
        /// Start.
        #[schemars(with = "Pt2S")]
        a: Pt2,
        /// End.
        #[schemars(with = "Pt2S")]
        b: Pt2,
    },
    /// An open polyline (at least two distinct points).
    Polyline {
        /// The points.
        #[schemars(with = "Vec<Pt2S>")]
        points: Vec<Pt2>,
    },
    /// An axis-parallel rectangle by two opposite corners (stored with `min` the smaller coordinates).
    Rect {
        /// One corner.
        #[schemars(with = "Pt2S")]
        min: Pt2,
        /// The opposite corner.
        #[schemars(with = "Pt2S")]
        max: Pt2,
    },
    /// A circle.
    Circle {
        /// Centre.
        #[schemars(with = "Pt2S")]
        centre: Pt2,
        /// Radius, greater than 0.
        #[schemars(with = "NmS")]
        r: Nm,
    },
    /// A circular arc: positive sweeps run counter-clockwise on the sheet (the QET convention).
    Arc {
        /// Centre.
        #[schemars(with = "Pt2S")]
        centre: Pt2,
        /// Radius, greater than 0.
        #[schemars(with = "NmS")]
        r: Nm,
        /// Start angle in 10⁻³ degree; default 0.
        #[serde(default)]
        #[schemars(with = "Angle2S")]
        start: Angle2,
        /// Sweep in 10⁻³ degree, not 0.
        #[schemars(with = "Angle2S")]
        sweep: Angle2,
    },
    /// A closed polygon (at least three distinct points).
    Polygon {
        /// The points.
        #[schemars(with = "Vec<Pt2S>")]
        points: Vec<Pt2>,
    },
}

/// The dash pattern of a graphic.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DashParam {
    /// Solid (the default).
    #[default]
    Solid,
    /// Dashed.
    Dashed,
    /// Dotted.
    Dotted,
    /// Dash-dot.
    DashDot,
}

/// The stroke of a graphic.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrokeParam {
    /// The stroke width, greater than 0.
    #[schemars(with = "NmS")]
    pub width: Nm,
}

/// A graphic of `item.place`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GraphicParam {
    /// The shape.
    pub shape: ShapeParam,
    /// The stroke; absent: the page's wire stroke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<StrokeParam>,
    /// The dash pattern; default solid.
    #[serde(default, skip_serializing_if = "is_solid")]
    pub dash: DashParam,
    /// Fill a closed shape; default not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fill: bool,
}

fn is_solid(d: &DashParam) -> bool {
    *d == DashParam::Solid
}

/// The horizontal alignment of a free text at its point.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AlignParam {
    /// The text starts at the point.
    Left,
    /// The text is centred on the point.
    Centre,
    /// The text ends at the point.
    Right,
}

/// Where a free text's point lies on it vertically (doc 09 §4.8).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnchorParam {
    /// The text is centred on the point from its cap height to its baseline.
    Middle,
    /// The first line's baseline lies on the point.
    Baseline,
}

/// A free text of `item.place`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FreeTextParam {
    /// The text; may be empty only with `bind`.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub text: MlText,
    /// A bindable name (`project.description`, `project.document_title`, `project.drawing_id`, `page.title`,
    /// `page.folio`, `page.full_name`), or with `of` a symbol's (`device.function_text`, `strip.tag`): the text prints
    /// that value instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub bind: Option<Ident>,
    /// The symbol (a representation on the page) the text belongs to: it moves with it and goes with it, and with
    /// `bind` prints the symbol's value (doc 06 §3.8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub of: Option<Id<Representation>>,
    /// The anchor point.
    #[schemars(with = "Pt2S")]
    pub at: Pt2,
    /// The angle in 10⁻³ degree: 0, 90000, 180000 or 270000; default 0.
    #[serde(default, skip_serializing_if = "is_zero_angle")]
    #[schemars(with = "Angle2S")]
    pub angle: Angle2,
    /// The text style; default `text.normal`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<IdentS>")]
    pub style: Option<Ident>,
    /// The horizontal alignment at `at`; default left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<AlignParam>,
    /// Where `at` lies on the text vertically; default its middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<AnchorParam>,
}

fn is_zero_angle(a: &Angle2) -> bool {
    *a == Angle2::ZERO
}

/// An image of `item.place` (FR-SYM-025).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImageParam {
    /// The asset: `sha256:<64 hex>`, one the project holds (doc 05 §13.3). Exactly one of `asset` and `data`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<Sha256>,
    /// The image file itself, in base64 (RFC 4648 §4), for an image the project does not hold yet: validated and
    /// stored as the company logo is (`project.company.set`: the formats, the SVG rejecter, the size limits, at most
    /// 512 KiB), in the same transaction. Exactly one of `asset` and `data`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// Two opposite corners of the rectangle the image is drawn in, absolute in page nm (stored with the smaller
    /// coordinates first); the rectangle has an area.
    #[schemars(with = "[Pt2S; 2]")]
    pub rect: (Pt2, Pt2),
}

/// What `item.place` places: `{"graphic": {…}}`, `{"free_text": {…}}` or `{"image": {…}}`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ItemKindParam {
    /// A graphic (FR-SYM-023).
    Graphic(GraphicParam),
    /// A free text (FR-SYM-024).
    FreeText(FreeTextParam),
    /// An image asset in a rectangle (FR-SYM-025, part 5).
    Image(ImageParam),
}

// -------------------------------------------------------------------------------------------------------------
// Checks shared with `fields.set`

/// The number of distinct points of a list.
fn distinct(points: &[Pt2]) -> usize {
    points
        .iter()
        .map(|p| (p.x, p.y))
        .collect::<BTreeSet<(Nm, Nm)>>()
        .len()
}

/// Whether all points lie on one line (fewer than two distinct points included): a polygon or an outline without
/// area. Exact in `i128`; a cross product beyond it (points more than 2⁶³ nm apart) counts as not on one line.
pub(crate) fn collinear(points: &[Pt2]) -> bool {
    let Some(o) = points.first() else {
        return true;
    };
    let d = |p: &Pt2| {
        (
            i128::from(p.x.0) - i128::from(o.x.0),
            i128::from(p.y.0) - i128::from(o.y.0),
        )
    };
    let Some(u) = points.iter().map(d).find(|v| *v != (0, 0)) else {
        return true;
    };
    points.iter().map(d).all(|v| {
        v.0.checked_mul(u.1)
            .zip(v.1.checked_mul(u.0))
            .is_some_and(|(a, b)| a == b)
    })
}

/// Why a graphic is refused (a degenerate shape, a stroke without width, a value of a newer format); `None` when it
/// is accepted.
pub(crate) fn graphic_problem(g: &Graphic) -> Option<Text> {
    let problem = match &g.shape {
        GraphicShape::Line(l) if l.a == l.b => text!("refusal-items-line-zero"),
        GraphicShape::Polyline(p) if distinct(&p.points) < 2 => text!("refusal-items-polyline-points"),
        GraphicShape::Polygon(p) if distinct(&p.points) < 3 => text!("refusal-items-polygon-points"),
        GraphicShape::Polygon(p) if collinear(&p.points) => text!("refusal-items-polygon-no-area"),
        GraphicShape::Rect(r) if r.min.x == r.max.x || r.min.y == r.max.y => {
            text!("refusal-items-rect-no-area")
        }
        GraphicShape::Circle(c) if c.r.0 <= 0 => text!("refusal-items-circle-radius"),
        GraphicShape::Arc(a) if a.r.0 <= 0 => text!("refusal-items-arc-radius"),
        GraphicShape::Arc(a) if a.sweep == Angle2::ZERO => text!("refusal-items-arc-sweep"),
        GraphicShape::Unknown(_) => text!("refusal-items-shape-unknown"),
        _ => match (&g.stroke, &g.dash) {
            (Some(s), _) if s.width.0 <= 0 => text!("refusal-items-stroke-width"),
            (_, LineDash::Unknown(_)) => text!("refusal-items-dash-unknown"),
            _ => return None,
        },
    };
    Some(problem)
}

/// The free-text angles (10⁻³ degree).
const TEXT_ANGLES: [i32; 4] = [0, 90_000, 180_000, 270_000];

/// Why a free text is refused (an unknown bindable name, a symbol's name without its symbol or a page's with one, an
/// empty text without `bind`, an angle other than the four quarter turns, an alignment of a newer format); `None` when it is
/// accepted. Whether its symbol exists, on its page, is checked by [`symbol_problem`].
pub(crate) fn free_text_problem(t: &FreeText) -> Option<Text> {
    let part = |b: &str| ew_derive::SYMBOL_BINDABLE.contains(&b);
    match (&t.bind, t.of) {
        (Some(b), None) if part(b.as_str()) => {
            return Some(text!("refusal-items-bind-needs-part", b.to_string()));
        }
        (Some(b), Some(_)) if !part(b.as_str()) => {
            return Some(text!(
                "refusal-items-part-bind-unknown",
                b.to_string(),
                ew_derive::SYMBOL_BINDABLE.join(", ")
            ));
        }
        (Some(b), None) if !ew_derive::BINDABLE.contains(&b.as_str()) => {
            return Some(text!(
                "refusal-items-bind-unknown",
                b.to_string(),
                ew_derive::BINDABLE.join(", ")
            ));
        }
        (None, _) if t.text.is_empty() => return Some(text!("refusal-items-text-empty")),
        _ => {}
    }
    if !TEXT_ANGLES.contains(&t.angle.0) {
        return Some(text!("refusal-items-text-angle", t.angle.0.to_string()));
    }
    if matches!(t.align, Some(TextAlign::Unknown(_))) {
        return Some(text!("refusal-items-align-unknown"));
    }
    if matches!(t.anchor, Some(TextAnchor::Unknown(_))) {
        return Some(text!("refusal-items-anchor-unknown"));
    }
    None
}

/// Why the symbol of a text (`of`) is refused: a representation that does not exist or stands on
/// another page than the text, or for `strip.tag` one that draws no terminal of a strip; `None` when it is accepted or
/// the text names no symbol.
pub(crate) fn symbol_problem(tx: &TxBuilder<'_>, page: Id<Page>, t: &FreeText) -> Option<Text> {
    let id = t.of?;
    let Some(rep) = tx.get::<Representation>(id) else {
        return Some(text!("refusal-items-part-gone"));
    };
    if rep.page != page {
        return Some(text!(
            "refusal-items-part-other-page",
            crate::words::symbol(tx, id)
        ));
    }
    bind_problem(tx, t)
}

/// Why the name a text of a symbol prints is refused: `strip.tag` of a symbol that draws no terminal of a strip; `None`
/// when it is accepted, the text names no symbol, or its symbol is gone (a stale `of` an older build left, which an
/// edit may keep). `item.place` asks it through [`symbol_problem`], `fields.set` after it edits a page item.
pub(crate) fn bind_problem(tx: &TxBuilder<'_>, t: &FreeText) -> Option<Text> {
    let id = t.of?;
    let rep = tx.get::<Representation>(id)?;
    let terminal = rep
        .functions
        .first()
        .and_then(|f| tx.get::<ew_schema::Function>(*f))
        .and_then(|f| f.device)
        .and_then(|d| tx.get::<ew_schema::Device>(d))
        .is_some_and(|d| d.aspects.terminal.is_some());
    (t.bind.as_ref().is_some_and(|b| b.as_str() == "strip.tag") && !terminal)
        .then(|| text!("refusal-items-part-not-terminal", crate::words::symbol(tx, id)))
}

/// Why a wire marker's own members are refused (an angle other than 0 or 90000); its connections are checked by
/// `marker.place` and EW-INV-023.
pub(crate) fn marker_problem(m: &WireMarker) -> Option<Text> {
    (m.angle != Angle2::ZERO && m.angle != Angle2(90_000))
        .then(|| text!("refusal-items-marker-angle", m.angle.0.to_string()))
}

/// Why an image's own members are refused (a rectangle without area); whether the project holds its asset is checked
/// by `item.place` and `rep.move` needs no check (the asset does not change).
pub(crate) fn image_problem(i: &ImageItem) -> Option<Text> {
    let r = i.rect.0;
    (r.min().x == r.max().x || r.min().y == r.max().y).then(|| text!("refusal-items-image-no-area"))
}

/// Why a page item is refused by the commands; `None` when it is accepted (a variant this build keeps verbatim is
/// not judged).
pub(crate) fn item_problem(item: &PageItem) -> Option<Text> {
    match &item.kind {
        PageItemKind::Graphic(g) => graphic_problem(g),
        PageItemKind::FreeText(t) => free_text_problem(t),
        PageItemKind::WireMarker(m) => marker_problem(m),
        PageItemKind::Image(i) => image_problem(i),
        // Set and judged by `page.surface_view.set` only; an underlay is placed by an import only.
        PageItemKind::SurfaceView(_) | PageItemKind::Underlay(_) | PageItemKind::Unknown(_) => None,
    }
}

/// The next edit of a wire marker writes a clean list: the entries that name a connection which
/// does not exist or is not drawn on the marker's page (a file of an older build) are dropped.
pub(crate) fn clean_marker(tx: &TxBuilder<'_>, item: &mut PageItem) {
    let page = item.page;
    if let PageItemKind::WireMarker(m) = &mut item.kind {
        m.connections
            .retain(|c| tx.get::<Connection>(*c).is_some_and(|c| c.page == Some(page)));
    }
}

// -------------------------------------------------------------------------------------------------------------
// item.place

fn shape_of(shape: &ShapeParam) -> GraphicShape {
    let points = |points: &[Pt2]| ShapePoints {
        points: points.to_vec(),
        extra: Extra::new(),
    };
    match shape {
        ShapeParam::Line { a, b } => GraphicShape::Line(ShapeLine {
            a: *a,
            b: *b,
            extra: Extra::new(),
        }),
        ShapeParam::Polyline { points: p } => GraphicShape::Polyline(points(p)),
        ShapeParam::Rect { min, max } => GraphicShape::Rect(ShapeRect {
            min: Pt2::new(min.x.min(max.x), min.y.min(max.y)),
            max: Pt2::new(min.x.max(max.x), min.y.max(max.y)),
            extra: Extra::new(),
        }),
        ShapeParam::Circle { centre, r } => GraphicShape::Circle(ShapeCircle {
            centre: *centre,
            r: *r,
            extra: Extra::new(),
        }),
        ShapeParam::Arc {
            centre,
            r,
            start,
            sweep,
        } => GraphicShape::Arc(ShapeArc {
            centre: *centre,
            r: *r,
            start: *start,
            sweep: *sweep,
            extra: Extra::new(),
        }),
        ShapeParam::Polygon { points: p } => GraphicShape::Polygon(points(p)),
    }
}

fn graphic_of(g: &GraphicParam) -> Graphic {
    Graphic {
        shape: shape_of(&g.shape),
        stroke: g.stroke.map(|s| GraphicStroke {
            width: s.width,
            extra: Extra::new(),
        }),
        dash: match g.dash {
            DashParam::Solid => LineDash::Solid,
            DashParam::Dashed => LineDash::Dashed,
            DashParam::Dotted => LineDash::Dotted,
            DashParam::DashDot => LineDash::DashDot,
        },
        fill: g.fill,
        extra: Extra::new(),
    }
}

fn free_text_of(t: &FreeTextParam) -> FreeText {
    FreeText {
        text: t.text.clone(),
        bind: t.bind.clone(),
        at: t.at,
        angle: t.angle,
        style: t.style.clone(),
        height: None,
        align: t.align.map(|a| match a {
            AlignParam::Left => TextAlign::Left,
            AlignParam::Centre => TextAlign::Centre,
            AlignParam::Right => TextAlign::Right,
        }),
        anchor: t.anchor.map(|a| match a {
            AnchorParam::Middle => TextAnchor::Middle,
            AnchorParam::Baseline => TextAnchor::Baseline,
        }),
        of: t.of,
        extra: Extra::new(),
    }
}

/// `item.place` (`PlaceItem`, FR-SYM-023, FR-SYM-024, FR-SYM-025): creates a page item on a page, a
/// graphic (`{"graphic": {shape, stroke?, dash?, fill?}}`), a free text (`{"free_text": {text, bind?, of?, at, angle?,
/// style?, align?, anchor?}}`; with `of` a text bound to that part, doc 06 §3.8) or an image (`{"image": {asset | data, rect}}`, part 5: an asset of the project's store, or the
/// image file as base64 `data`, which the command validates and stores as the company logo is stored, in the
/// rectangle of two opposite corners, stored with the smaller coordinates first), absolute in page nm; a rectangle is
/// stored with `min` the smaller coordinates. Rejected: a missing page (not found); a degenerate shape (a zero-length
/// line, a polyline or polygon with fewer than two or three distinct points, a rectangle without area, a radius of 0,
/// an arc without sweep) or a stroke width of 0 or less, at
/// `/kind/graphic`; a `bind` that is not one of the six bindable names (without `of`) or of a symbol's two (with `of`),
/// an empty `text` without `bind`, or an angle other than 0, 90000, 180000 or 270000, at
/// `/kind/free_text`; an `of` that names no representation of the page, or for `strip.tag` none of a terminal, at
/// `/kind/free_text/of`; an image with both or neither of `asset` and `data`, or
/// whose rectangle has no area, at `/kind/image`; one whose asset the project does not hold, at `/kind/image/asset`;
/// one whose `data` is no accepted image file (the logo's checks and texts), at `/kind/image/data`. Interactive.
/// Outcome: the item.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceItem {
    /// The page.
    #[schemars(with = "UuidS")]
    pub page: Id<Page>,
    /// What to place.
    pub kind: ItemKindParam,
}

impl Command for PlaceItem {
    const NAME: &'static str = "item.place";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        tx.require::<Page>(self.page)?;
        let (kind, problem, pointer) = match &self.kind {
            ItemKindParam::Graphic(g) => {
                let g = graphic_of(g);
                let p = graphic_problem(&g);
                (PageItemKind::Graphic(g), p, "/kind/graphic")
            }
            ItemKindParam::FreeText(t) => {
                let t = free_text_of(t);
                if let Some(p) = free_text_problem(&t) {
                    return Err(CmdError::invalid_params(Self::NAME, "/kind/free_text", p));
                }
                let p = symbol_problem(tx, self.page, &t);
                (PageItemKind::FreeText(t), p, "/kind/free_text/of")
            }
            ItemKindParam::Image(i) => {
                let asset = match (&i.asset, &i.data) {
                    (Some(_), Some(_)) | (None, None) => {
                        return Err(CmdError::invalid_params(
                            Self::NAME,
                            "/kind/image",
                            text!("refusal-items-image-asset-or-data"),
                        ));
                    }
                    (Some(asset), None) => {
                        let Some(r) = tx.asset(asset) else {
                            return Err(CmdError::invalid_params(
                                Self::NAME,
                                "/kind/image/asset",
                                text!("refusal-items-image-asset-missing", asset.to_string()),
                            ));
                        };
                        // A held image over the pixel limit, which an earlier build took in, is
                        // refused as the data gate refuses it.
                        ew_schema::pixel_limit(r.format, r.size).map_err(|e| {
                            CmdError::invalid_params(
                                Self::NAME,
                                "/kind/image/asset",
                                text!("refusal-params-detail", crate::error::asset_error_text(&e)),
                            )
                        })?;
                        *asset
                    }
                    (None, Some(data)) => {
                        crate::commands::company::store_image(
                            tx,
                            Self::NAME,
                            "/kind/image/data",
                            (
                                text!("refusal-items-the-image"),
                                text!("refusal-items-image-as-data"),
                            ),
                            data,
                        )?
                        .sha256
                    }
                };
                let (a, b) = i.rect;
                let item = ImageItem {
                    asset,
                    rect: ew_schema::Bounds(ew_units::Rect::from_points(a, b)),
                    extra: Extra::new(),
                };
                let p = image_problem(&item);
                (PageItemKind::Image(item), p, "/kind/image")
            }
        };
        if let Some(p) = problem {
            return Err(CmdError::invalid_params(Self::NAME, pointer, p));
        }
        let id = tx.mint::<PageItem>();
        let key = tx.insert(PageItem {
            id,
            v: 1,
            page: self.page,
            layer: None,
            kind,
            extra: Extra::new(),
        })?;
        Ok(Outcome::primary(<PageItem as ew_model::Entity>::key(key)))
    }
}

// -------------------------------------------------------------------------------------------------------------
// marker.place

/// Why a colour is refused (FR-CON-019): a code that is neither an IEC 60757 code nor a company code the project's
/// colour profile declares; `None` when it is accepted.
pub(crate) fn colour_problem(company: &BTreeSet<String>, c: &ColourSpec) -> Option<Text> {
    for code in c.codes() {
        match code {
            ColourCode::Iec(_) => {}
            ColourCode::Company(k) if company.contains(k.as_str()) => {}
            ColourCode::Company(k) => {
                return Some(text!("refusal-items-colour-not-company", k.to_string()));
            }
            ColourCode::Foreign(k) => {
                return Some(text!("refusal-items-colour-foreign", k.to_string()));
            }
            ColourCode::Unknown(_) => return Some(text!("refusal-items-colour-unknown")),
        }
    }
    None
}

/// The company codes of the project's colour profile (`settings.extra.colour_profile.codes`).
pub(crate) fn company_codes(tx: &TxBuilder<'_>) -> BTreeSet<String> {
    let project = tx.project();
    project
        .settings
        .extra
        .get("colour_profile")
        .map(|p| {
            ew_derive::company_codes(p)
                .into_iter()
                .map(|(code, _)| code)
                .collect()
        })
        .unwrap_or_default()
}

/// `marker.place` (`PlaceMarker`, FR-CON-023, FR-CON-039): places the group wire marker of several
/// connections of one page. One transaction: on each connection `overrides.show_marker` becomes true,
/// `overrides.csa` becomes `csa` when given and `overrides.colour` becomes `colours[i]` when given; then a page item
/// `{"wire_marker": {connections, at, angle, fields: ["csa", "colour"]}}` lists the connections in the order their
/// colours are given (the printed order follows where the wires stand under the mark's line, doc 06 §3.6). The marker
/// displays the connections' effective values; it stores none of its own (doc 08 §4.5). Nothing
/// derived is read. Rejected: no connection, or one listed twice (at `/connections`); a connection that does not
/// exist (not found) or is not drawn on `page` (at `/connections/<i>`); an angle other than 0 or 90000 (at
/// `/angle`); `colours` neither empty nor one per connection (at `/colours`); a colour that is neither an IEC 60757
/// code nor a company code of the project's colour profile (at `/colours/<i>`, FR-CON-019); a missing page (not
/// found). Interactive. Outcome: the marker.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceMarker {
    /// The page.
    #[schemars(with = "UuidS")]
    pub page: Id<Page>,
    /// The connections in the order their colours are given: at least one, distinct, all drawn on `page`.
    #[schemars(with = "Vec<UuidS>")]
    pub connections: Vec<Id<Connection>>,
    /// The anchor point of the group.
    #[schemars(with = "Pt2S")]
    pub at: Pt2,
    /// The angle in 10⁻³ degree: 0 or 90000; default 0.
    #[serde(default, skip_serializing_if = "is_zero_angle")]
    #[schemars(with = "Angle2S")]
    pub angle: Angle2,
    /// A cross-section to set on every connection (its level-7 override).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csa: Option<Csa>,
    /// The colours to set: empty, or one per connection in order (their level-7 overrides).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colours: Vec<ColourSpec>,
}

impl Command for PlaceMarker {
    const NAME: &'static str = "marker.place";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        tx.require::<Page>(self.page)?;
        if self.connections.is_empty() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/connections",
                text!("refusal-params-no-connection"),
            ));
        }
        let mut seen = BTreeSet::new();
        for (i, c) in self.connections.iter().enumerate() {
            if !seen.insert(*c) {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    format!("/connections/{i}"),
                    text!("refusal-params-connection-twice"),
                ));
            }
            let conn = tx.require::<Connection>(*c)?;
            if conn.page != Some(self.page) {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    format!("/connections/{i}"),
                    text!(
                        "refusal-items-marker-wire-other-page",
                        crate::words::page(tx, self.page)
                    ),
                ));
            }
        }
        if self.angle != Angle2::ZERO && self.angle != Angle2(90_000) {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/angle",
                text!("refusal-items-marker-angle", self.angle.0.to_string()),
            ));
        }
        if !self.colours.is_empty() && self.colours.len() != self.connections.len() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/colours",
                text!(
                    "refusal-items-marker-colours",
                    self.connections.len().to_string(),
                    self.colours.len().to_string()
                ),
            ));
        }
        if !self.colours.is_empty() {
            let company = company_codes(tx);
            for (i, c) in self.colours.iter().enumerate() {
                if let Some(p) = colour_problem(&company, c) {
                    return Err(CmdError::invalid_params(Self::NAME, format!("/colours/{i}"), p));
                }
            }
        }
        if matches!(self.csa, Some(Csa::Unknown(_))) {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/csa",
                text!("refusal-items-csa-unknown"),
            ));
        }
        for (i, c) in self.connections.iter().enumerate() {
            let colour = self.colours.get(i).cloned();
            tx.update::<Connection>(*c, |conn| {
                conn.overrides.show_marker = true;
                if let Some(csa) = &self.csa {
                    conn.overrides.csa = Some(csa.clone());
                }
                if let Some(colour) = colour {
                    conn.overrides.colour = Some(colour);
                }
            })?;
        }
        let id = tx.mint::<PageItem>();
        let key = tx.insert(PageItem {
            id,
            v: 1,
            page: self.page,
            layer: None,
            kind: PageItemKind::WireMarker(WireMarker {
                connections: self.connections.clone(),
                at: self.at,
                angle: self.angle,
                fields: vec![MarkerField::Csa, MarkerField::Colour],
                tag_at: None,
                extra: Extra::new(),
            }),
            extra: Extra::new(),
        })?;
        Ok(Outcome::primary(<PageItem as ew_model::Entity>::key(key)))
    }
}

// -------------------------------------------------------------------------------------------------------------
// The translation of `rep.move`

/// `p + d`, `None` out of the format's range.
fn moved(p: Pt2, d: Pt2) -> Option<Pt2> {
    let x = p.x.0.checked_add(d.x.0)?;
    let y = p.y.0.checked_add(d.y.0)?;
    let p = Pt2::new(Nm(x), Nm(y));
    (crate::geometry::in_range(p.x) && crate::geometry::in_range(p.y)).then_some(p)
}

fn moved_all(points: &mut [Pt2], d: Pt2) -> Option<()> {
    for p in points.iter_mut() {
        *p = moved(*p, d)?;
    }
    Some(())
}

/// A page item translated by `d`; `None` when a point would leave the format's range or the item is of a kind this
/// build does not know how to move.
pub(crate) fn translate_item(item: &PageItem, d: Pt2) -> Option<PageItem> {
    let mut next = item.clone();
    match &mut next.kind {
        PageItemKind::Graphic(g) => match &mut g.shape {
            GraphicShape::Line(l) => {
                l.a = moved(l.a, d)?;
                l.b = moved(l.b, d)?;
            }
            GraphicShape::Polyline(p) | GraphicShape::Polygon(p) => moved_all(&mut p.points, d)?,
            GraphicShape::Rect(r) => {
                r.min = moved(r.min, d)?;
                r.max = moved(r.max, d)?;
            }
            GraphicShape::Circle(c) => c.centre = moved(c.centre, d)?,
            GraphicShape::Arc(a) => a.centre = moved(a.centre, d)?,
            GraphicShape::Unknown(_) => return None,
        },
        PageItemKind::FreeText(t) => t.at = moved(t.at, d)?,
        PageItemKind::WireMarker(m) => m.at = moved(m.at, d)?,
        PageItemKind::Image(i) => {
            let (min, max) = (moved(i.rect.0.min(), d)?, moved(i.rect.0.max(), d)?);
            i.rect = ew_schema::Bounds(ew_units::Rect::from_points(min, max));
        }
        // A surface view is set by `page.surface_view.set`, never moved with a selection; an underlay is locked.
        PageItemKind::SurfaceView(_) | PageItemKind::Underlay(_) | PageItemKind::Unknown(_) => return None,
    }
    Some(next)
}

/// A structure box translated by `d`; `None` out of the format's range.
pub(crate) fn translate_box(b: &StructureBox, d: Pt2) -> Option<StructureBox> {
    let mut next = b.clone();
    moved_all(&mut next.outline, d)?;
    Some(next)
}

/// Whether a box style is one this build draws (`fields.set` refuses another).
pub(crate) fn known_box_style(s: &BoxStyle) -> bool {
    !matches!(s, BoxStyle::Unknown(_))
}
