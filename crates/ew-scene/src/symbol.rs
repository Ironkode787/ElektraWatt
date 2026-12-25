// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Symbol geometry lowering: [`SymbolDef`] to an `ew-dl` display list per orientation variant (doc 07 §2.3,
//! §3.2, §4.1; doc 06 §2.5; ADR-0015 decision 2).
//!
//! [`lower`] is pure and deterministic: the same definition and variant give an identical
//! [`SymbolGeometry`]. Everything is in the symbol's own frame (origin at the symbol origin, y down) with
//! the variant already applied; a placement adds only a translation.
//!
//! # Graphics
//!
//! Each primitive becomes one [`Item::path`] in definition order (a drop shadow adds one before its box);
//! texts become [`PlacedText`]s instead, since glyphs are shaped later by `ew-text`.
//!
//! | Primitive | Path |
//! |---|---|
//! | `Line` | [`Path::line`] |
//! | `Polyline` | [`Path::polyline`] |
//! | `Rect` | [`Path::rounded_rect`] (= [`Path::rect`] without radii); the shadow below |
//! | `Circle` | [`Path::circle`] |
//! | `Ellipse` | [`Path::ellipse`] about the box centre |
//! | `Arc` | [`Path::arc`] about the box centre ([`num::arc_to_cubics`](ew_dl::num::arc_to_cubics)), never filled |
//! | `Polygon` | [`Path::polygon`] if `closed`, else [`Path::polyline`] (a fill then closes implicitly) |
//! | `Text` | a [`PlacedText`] with [`TextSource::Static`] |
//! | `Image` | an [`Item::image`] over its rectangle, in a group carrying the variant (images turn and mirror with the symbol); its [`ImageData`] carries the asset's SHA-256 with format PNG and **empty bytes**, a placeholder until assets reach the scene, so renderers must resolve the bytes by hash |
//! | `Unknown` | nothing |
//!
//! A primitive with neither stroke nor fill draws nothing and is omitted.
//!
//! - **Box centres.** The centre of a box with an odd width or height in nm is rounded toward the box's
//!   minimum and the radius is half the size rounded toward zero, so the lowered ellipse may lie up to 1 nm
//!   inside the box.
//! - **Pens** ([`stroke`]): house pens map one to one to [`DlPen`]s; an explicit width is
//!   [`DlStroke::solid`]; an unknown pen counts as 0.26 mm. Dash patterns are scaled by the width
//!   ([`DashPattern::scaled`]). Butt caps and miter joins throughout. The stroke's colour becomes its
//!   [`Brush::Solid`] ([`DlStroke::with_brush`]).
//! - **Colours** ([`colour`]): `Rgb` maps one to one; `ByLayer` (and unknown colours) resolve to
//!   [`LAYER_COLOUR`], a placeholder black until layer colours exist. Strokes and fills are both
//!   [`Brush::Solid`].
//! - **Drop shadow** (FR-SYM-003): a `RectPrim.shadow` of `s > 0` adds a filled shape offset by `(s, s)`,
//!   **down and to the right** on the sheet, painted before the box, in the box's stroke colour (else its
//!   fill colour). For a box without corner radii and `s` below its width and height, the shape is only the
//!   visible L-shaped part (the offset box minus the box), so an unfilled box stays empty inside; otherwise
//!   it is the whole offset box, which the box itself paints over. `s ≤ 0` draws no shadow.
//!
//! # Variants
//!
//! The variant is [`Orient2::apply`], the integer matrix of doc 07 §4.1 (R90 is `(x, y) → (−y, x)` with y
//! down; M mirrors x before rotating). Every path point (Bézier control points included) maps exactly, so
//! an arc's sweep direction flips under a mirror automatically. CP positions map exactly and CP directions
//! map as directions ([`transform_dir`]); CP indices and their order never change (FR-SYM-004).
//!
//! # Texts
//!
//! Text positions transform, glyphs do not (doc 07 §3.2 rule 6, doc 06 §2.5), and turning or mirroring a symbol
//! never turns a text (owner, 2026-11-15: a text stays upright): a text keeps the angle it has in the symbol frame,
//! made readable by [`upright_angle`], in every variant. 90° is [`Angle2`] `90_000`, counter-clockwise on the
//! sheet: text reading bottom to top. Glyphs are **never mirrored**: a [`PlacedText`] carries a rotation only, so the
//! glyph run built from it has an unmirrored transform. The alignment is chosen instead ([`placed_align`]) so that
//! the text lies on the side of its anchor the variant maps its side in the symbol to; a connection point's
//! designation that a quarter turn brings centred above or below its point, beside a line that now leaves sideways,
//! runs along that line away from the body instead ([`slot_align`]). For a text without its own rotation:
//!
//! | Variant | A `R0` | B `R90` | C `R180` | D `R270` | E `M0` | F `M90` | G `M180` | H `M270` |
//! |---|---|---|---|---|---|---|---|---|
//! | Text angle | 0° | 0° | 0° | 0° | 0° | 0° | 0° | 0° |
//! | Middle right becomes | middle right | bottom centre | middle left | top centre | middle left | top centre | middle right | bottom centre |
//!
//! On a symbol turned a quarter the slot texts that print level are placed anew round the body instead
//! ([`slot_places`]): its tags centred above a body lying flat, its other texts centred below it, line under line.
//!
//! Slot texts come after static texts; a slot text's style key is the slot's own `style`, else none: it prints in the
//! binding of [`default_style_key`], which asks whether the symbol draws a terminal, a fact of its function definition
//! that the geometry does not hold. The page resolves it against the project's table ([`slot_style_key`], ADR-0032),
//! which a symbol's geometry does not depend on.
//!
//! # Anchor
//!
//! [`resolve_anchor`]: `Origin` → the origin; `Slot(kind)` → the first slot of that kind (the origin if
//! none); `GraphicCentre` → the centre of the graphics' bounds (the origin without graphics); `Named(p)` →
//! `p`; unknown → the origin. The point is snapped to `def.grid` per coordinate with ties toward the origin
//! ([`Grid::snap`]; doc 07 §3.2 rule 5) and then transformed; snapping commutes with the variant because the
//! grid is the same on both axes and `snap` is odd-symmetric.
//!
//! # Bounds
//!
//! [`SymbolGeometry::bounds`] is the smallest rectangle containing every path point (control points
//! included, stroke width excluded), every image corner, every CP and every text position; the origin alone
//! if there is none of these.

use std::sync::Arc;

use ew_derive::{
    SlotLine, centre_radii, placed_align, slot_angle, slot_places, transform_dir, turned_with_body,
    upright_angle,
};
use ew_dl::{
    Brush, Color, DashPattern, DisplayList, ImageData, ImageFormat, Item, Path, Pen as DlPen,
    Stroke as DlStroke, Transform,
};
use ew_mltext::MlText;
use ew_schema::{
    Align, AnchorPolicy, Colour, Dash, Dir4, Pen, Primitive, RectPrim, SlotKind, Stroke, SymbolDef, TextSlot,
};
use ew_text::TextStyleTable;
use ew_units::{Angle2, Grid, Nm, Orient2, Pt2, Rect};

/// The colour `Colour::ByLayer` resolves to until layer colours exist: black.
pub const LAYER_COLOUR: Color = Color::BLACK;

/// The style key of a static text without a style.
pub const DEFAULT_TEXT_STYLE: &str = "text.normal";

/// The geometry of one symbol in one orientation variant, in the symbol's frame.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SymbolGeometry {
    /// The graphics, painted in order.
    pub graphics: DisplayList,
    /// The connection points, in definition order.
    pub cps: Vec<CpPlacement>,
    /// Static texts (in graphics order), then slot texts (in slot order).
    pub texts: Vec<PlacedText>,
    /// The resolved cross-reference anchor, on `grid`.
    pub anchor: Pt2,
    /// The bounds (see the module documentation).
    pub bounds: Rect,
    /// The symbol's connection grid.
    pub grid: Grid,
}

/// A connection point placed in a variant.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CpPlacement {
    /// The symbol's CP index.
    pub idx: u16,
    /// The FnDef CP it draws.
    pub fn_cp: u16,
    /// Position.
    pub pos: Pt2,
    /// Direction a wire leaves the CP.
    pub dir: Dir4,
}

/// What a placed text prints.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TextSource {
    /// A text slot, resolved from the function's data when the page is built.
    Slot(SlotKind),
    /// A static symbol text.
    Static(MlText),
}

/// A text placed in a variant: an anchor point, its upright angle and the layout parameters `ew-text` needs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlacedText {
    /// What it prints.
    pub source: TextSource,
    /// The anchor point.
    pub pos: Pt2,
    /// The angle, counter-clockwise on the sheet, in `[0°, 90°] ∪ (270°, 360°)`: the symbol frame's, whatever the
    /// variant ([`upright_angle`]).
    pub angle: Angle2,
    /// Alignment at `pos` after the variant ([`placed_align`]), so the text keeps its side of the anchor.
    pub align: Align,
    /// The text style key: a static text's (its own, else the default style), a slot's own; `None` for a slot that
    /// names none, which prints in its kind's style ([`default_style_key`]).
    pub style_key: Option<String>,
    /// Maximum width before shrinking.
    pub max_width: Option<Nm>,
    /// Visible by default.
    pub visible: bool,
}

/// Lowers `def` in `variant`.
pub fn lower(def: &SymbolDef, variant: Orient2) -> SymbolGeometry {
    let t = Transform::from_orient(variant);
    let bus = ew_derive::is_bus_symbol(def);
    let mut graphics = DisplayList::new();
    let mut texts = Vec::new();
    let mut points: Vec<Pt2> = Vec::new();
    for prim in &def.graphics {
        for item in lower_primitive(prim) {
            let item = place_item(item, variant);
            points.extend(item_points(&item));
            graphics.push(item);
        }
        if let Primitive::Text(text) = prim {
            let (angle, align) = if bus {
                turned_with_body(&text.align, text.angle, variant)
            } else {
                (
                    upright_angle(text.angle),
                    placed_align(&text.align, text.angle, variant),
                )
            };
            texts.push(PlacedText {
                source: TextSource::Static(text.text.clone()),
                pos: variant.apply(text.pos),
                angle,
                align,
                style_key: Some(
                    text.style
                        .as_ref()
                        .map_or_else(|| DEFAULT_TEXT_STYLE.to_owned(), |s| s.as_str().to_owned()),
                ),
                max_width: None,
                visible: true,
            });
        }
    }
    // A preview prints with the styles of a new project.
    let high = |slot: &TextSlot| {
        let own = slot
            .style
            .as_ref()
            .and_then(|s| ew_schema::standard_text_style(s.as_str()));
        let style = own.or_else(|| ew_schema::standard_text_style(default_style_key(false, &slot.kind)));
        style.map_or(Nm::ZERO, |s| ew_derive::line_height(s.em, &s.face))
    };
    let places = slot_places(def, variant, high, |i| {
        // A preview shows every place its author gave a text.
        if def.text_slots[i].visible {
            SlotLine::Prints
        } else {
            SlotLine::Quiet
        }
    });
    for (slot, (pos, align)) in def.text_slots.iter().zip(places) {
        texts.push(PlacedText {
            source: TextSource::Slot(slot.kind.clone()),
            pos,
            angle: slot_angle(def, slot.rot, variant),
            align,
            style_key: slot.style.as_ref().map(|s| s.as_str().to_owned()),
            max_width: slot.max_width,
            visible: slot.visible,
        });
    }
    let cps: Vec<CpPlacement> = def
        .cps
        .iter()
        .map(|cp| CpPlacement {
            idx: cp.idx,
            fn_cp: cp.fn_cp,
            pos: variant.apply(cp.pos),
            dir: transform_dir(&cp.dir, variant),
        })
        .collect();
    points.extend(cps.iter().map(|cp| cp.pos));
    points.extend(texts.iter().map(|text| text.pos));
    let bounds = points
        .into_iter()
        .map(Rect::from_point)
        .reduce(Rect::union)
        .unwrap_or(Rect::from_point(Pt2::ORIGIN));
    SymbolGeometry {
        graphics,
        cps,
        texts,
        anchor: t.apply(resolve_anchor(def)),
        bounds,
        grid: def.grid,
    }
}

/// The items of one primitive in the symbol frame (R0), before the variant: zero, one or (a box with a
/// drop shadow) two items; texts give none.
///
/// An `Image` lowers to an item whose [`ImageData`] carries the asset's SHA-256 with format PNG and **empty
/// bytes**: a placeholder until assets reach the scene, so renderers must resolve the bytes by hash.
pub fn lower_primitive(prim: &Primitive) -> Vec<Item> {
    let fill_of = |c: &Option<Colour>| c.as_ref().map(|c| Brush::Solid(colour(c)));
    let item = |path: Path, s: &Option<Stroke>, fill: Option<Brush>| {
        let st = s.as_ref().map(stroke);
        if st.is_none() && fill.is_none() {
            Vec::new()
        } else {
            vec![Item::path(path, st, fill)]
        }
    };
    match prim {
        Primitive::Line(p) => item(Path::line(p.from, p.to), &p.stroke, None),
        Primitive::Polyline(p) => item(Path::polyline(&p.points), &p.stroke, None),
        Primitive::Rect(p) => {
            let r: Rect = p.rect.0;
            let mut items = shadow(p).into_iter().collect::<Vec<_>>();
            items.extend(item(
                Path::rounded_rect(r, p.rx, p.ry),
                &p.stroke,
                fill_of(&p.fill),
            ));
            items
        }
        Primitive::Circle(p) => item(Path::circle(p.centre, p.r), &p.stroke, fill_of(&p.fill)),
        Primitive::Ellipse(p) => {
            let (c, rx, ry) = centre_radii(p.rect.0);
            item(Path::ellipse(c, rx, ry), &p.stroke, fill_of(&p.fill))
        }
        Primitive::Arc(p) => {
            let (c, rx, ry) = centre_radii(p.rect.0);
            item(Path::arc(c, rx, ry, p.start, p.sweep), &p.stroke, None)
        }
        Primitive::Polygon(p) => {
            let path = if p.closed {
                Path::polygon(&p.points)
            } else {
                Path::polyline(&p.points)
            };
            item(path, &p.stroke, fill_of(&p.fill))
        }
        Primitive::Image(p) => {
            let data = ImageData {
                sha256: p.asset.0,
                format: ImageFormat::Png,
                bytes: Arc::from(Vec::new()),
            };
            vec![Item::image(Arc::new(data), p.rect.0)]
        }
        Primitive::Text(_) | Primitive::Unknown(_) => Vec::new(),
    }
}

/// The drop-shadow item of a box, if it has one (see the module documentation).
fn shadow(p: &RectPrim) -> Option<Item> {
    let s = p.shadow.filter(|s| s.0 > 0)?;
    let colour_src = p
        .stroke
        .as_ref()
        .map(|st| &st.colour)
        .or(p.fill.as_ref())
        .unwrap_or(&Colour::ByLayer);
    let brush = Brush::Solid(colour(colour_src));
    let r: Rect = p.rect.0;
    let (x0, y0, x1, y1) = (r.min().x, r.min().y, r.max().x, r.max().y);
    let square = p.rx.0 <= 0 || p.ry.0 <= 0;
    let path = if square && s < r.width() && s < r.height() {
        let pt = Pt2::new;
        Path::polygon(&[
            pt(x1, y0 + s),
            pt(x1 + s, y0 + s),
            pt(x1 + s, y1 + s),
            pt(x0 + s, y1 + s),
            pt(x0 + s, y1),
            pt(x1, y1),
        ])
    } else {
        let off = Rect::from_points(Pt2::new(x0 + s, y0 + s), Pt2::new(x1 + s, y1 + s));
        Path::rounded_rect(off, p.rx, p.ry)
    };
    Some(Item::path(path, None, Some(brush)))
}

/// An item placed in `variant`: paths map point by point, images go into a group with the variant.
fn place_item(item: Item, variant: Orient2) -> Item {
    if variant == Orient2::R0 {
        return item;
    }
    let t = Transform::from_orient(variant);
    match item.kind {
        ew_dl::ItemKind::Path(p) => Item::path(p.path.transformed(t), p.stroke, p.fill),
        kind => Item::group(Some(t), None, vec![Item::new(kind)]),
    }
}

/// The points of an item for the bounds: path points, or the four corners of grouped images under the
/// group's transform.
fn item_points(item: &Item) -> Vec<Pt2> {
    match &item.kind {
        ew_dl::ItemKind::Path(p) => p.path.points().collect(),
        ew_dl::ItemKind::Image(img) => corners(img.rect).to_vec(),
        ew_dl::ItemKind::Group(g) => {
            let t = g.transform.unwrap_or(Transform::IDENTITY);
            g.items.iter().flat_map(item_points).map(|p| t.apply(p)).collect()
        }
        _ => Vec::new(),
    }
}

fn corners(r: Rect) -> [Pt2; 4] {
    let (a, b) = (r.min(), r.max());
    [a, Pt2::new(b.x, a.y), b, Pt2::new(a.x, b.y)]
}

/// An `ew-schema` stroke as an `ew-dl` stroke (see the module documentation).
pub fn stroke(s: &Stroke) -> DlStroke {
    let base = match &s.pen {
        Pen::P013 => DlStroke::pen(DlPen::P013),
        Pen::P018 => DlStroke::pen(DlPen::P018),
        Pen::P026 => DlStroke::pen(DlPen::P026),
        Pen::P042 => DlStroke::pen(DlPen::P042),
        Pen::P052 => DlStroke::pen(DlPen::P052),
        Pen::P130 => DlStroke::pen(DlPen::P130),
        Pen::Width(w) => DlStroke::solid(*w),
        Pen::Unknown(_) => DlStroke::pen(DlPen::P026),
    };
    let base = base.with_brush(Brush::Solid(colour(&s.colour)));
    match &s.dash {
        Dash::Dash42 => base.dashed(DashPattern::Dash42),
        Dash::Dot12 => base.dashed(DashPattern::Dot12),
        Dash::DashDot => base.dashed(DashPattern::DashDot),
        Dash::Solid | Dash::Unknown(_) => base,
    }
}

/// A schema colour as a concrete colour: `ByLayer` and unknown colours are [`LAYER_COLOUR`].
pub fn colour(c: &Colour) -> Color {
    match c {
        Colour::Rgb(rgb) => Color::from_rgb8(rgb.0[0], rgb.0[1], rgb.0[2]),
        Colour::ByLayer | Colour::Unknown(_) => LAYER_COLOUR,
    }
}

/// The text-style key of a slot of a symbol that draws a terminal when `terminal` is set: its own `style` member when
/// it names a style of `styles` (the project's effective table, ADR-0032), else [`default_style_key`] of its kind. The
/// second value is the unknown name when the slot's style is not in the table and the kind's style was used instead.
pub fn slot_style_key<'a>(
    terminal: bool,
    slot: &'a TextSlot,
    styles: &TextStyleTable,
) -> (&'a str, Option<&'a str>) {
    match &slot.style {
        Some(name) if styles.get(name.as_str()).is_some() => (name.as_str(), None),
        Some(name) => (default_style_key(terminal, &slot.kind), Some(name.as_str())),
        None => (default_style_key(terminal, &slot.kind), None),
    }
}

/// The default text-style key bound to a slot kind of a symbol that draws a terminal when `terminal` is set
/// (`ew_schema::slot_default_style`; [`RepView::terminal`](crate::page::RepView::terminal)): `terminal` for a terminal
/// symbol's tag, `tag.main` for other tags, `cp.small` for CP designations, `data.small` for every other known kind,
/// `text.normal` for unknown kinds.
pub fn default_style_key(terminal: bool, kind: &SlotKind) -> &'static str {
    ew_schema::slot_default_style(terminal, kind)
}

/// The anchor of `def` in its own frame (R0), snapped to `def.grid` (see the module documentation).
pub fn resolve_anchor(def: &SymbolDef) -> Pt2 {
    let raw = match &def.anchor {
        AnchorPolicy::Slot(kind) => def
            .text_slots
            .iter()
            .find(|s| &s.kind == kind)
            .map_or(Pt2::ORIGIN, |s| s.pos),
        AnchorPolicy::GraphicCentre => graphics_bounds(def).map_or(Pt2::ORIGIN, |r| {
            Pt2::new(r.min().x + Nm(r.width().0 / 2), r.min().y + Nm(r.height().0 / 2))
        }),
        AnchorPolicy::Named(p) => *p,
        AnchorPolicy::Origin | AnchorPolicy::Unknown(_) => Pt2::ORIGIN,
    };
    let snap = |x: Nm| def.grid.snap_point(x).unwrap_or(x);
    Pt2::new(snap(raw.x), snap(raw.y))
}

/// The bounds of the graphics in the symbol frame (paths and images; texts excluded).
fn graphics_bounds(def: &SymbolDef) -> Option<Rect> {
    def.graphics
        .iter()
        .flat_map(lower_primitive)
        .flat_map(|item| item_points(&item))
        .map(Rect::from_point)
        .reduce(Rect::union)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_dl::PathEl;

    #[test]
    fn a_turned_or_mirrored_text_keeps_its_angle_and_its_side() {
        // A tag left of its body (middle right): the side of the body it lands on, in all eight variants.
        let want = [
            Align::MiddleRight,
            Align::BottomCentre,
            Align::MiddleLeft,
            Align::TopCentre,
            Align::MiddleLeft,
            Align::TopCentre,
            Align::MiddleRight,
            Align::BottomCentre,
        ];
        for (v, w) in Orient2::ALL.into_iter().zip(want) {
            assert_eq!(placed_align(&Align::MiddleRight, Angle2(0), v), w, "{v:?}");
        }
        // A designation right of a connection line leaving up, starting at the point and running up and right
        // (bottom left): turned a quarter clockwise the line leaves right, and the text stands below it.
        assert_eq!(
            placed_align(&Align::BottomLeft, Angle2(0), Orient2::R90),
            Align::TopLeft
        );
        // A text at 90° (reading bottom to top) keeps 90°; mirrored, it keeps its side along the baseline.
        assert_eq!(upright_angle(Angle2(90_000)), Angle2(90_000));
        assert_eq!(
            placed_align(&Align::MiddleLeft, Angle2(90_000), Orient2::M0),
            Align::MiddleLeft
        );
        assert_eq!(
            placed_align(&Align::TopLeft, Angle2(90_000), Orient2::M0),
            Align::BottomLeft
        );
        // Every result is readable, for every input angle.
        for a in (0..360_000).step_by(7_500) {
            let r = upright_angle(Angle2(a)).0;
            assert!(
                (0..=90_000).contains(&r) || (270_001..360_000).contains(&r),
                "{a} → {r}"
            );
        }
    }

    #[test]
    fn directions() {
        assert_eq!(transform_dir(&Dir4::Up, Orient2::R90), Dir4::Right);
        assert_eq!(transform_dir(&Dir4::Right, Orient2::R90), Dir4::Down);
        assert_eq!(transform_dir(&Dir4::Right, Orient2::M0), Dir4::Left);
        assert_eq!(transform_dir(&Dir4::Up, Orient2::M0), Dir4::Up);
        assert_eq!(transform_dir(&Dir4::Up, Orient2::M90), Dir4::Right);
        assert_eq!(transform_dir(&Dir4::Left, Orient2::R270), Dir4::Down);
    }

    #[test]
    fn square_shadow_is_the_visible_l() {
        // The L-shaped shadow of a 10 × 6 box with s = 2 covers exactly the offset box minus the box.
        let r = Rect::from_points(Pt2::new(Nm(0), Nm(0)), Pt2::new(Nm(10), Nm(6)));
        let p = RectPrim {
            rect: r.into(),
            rx: Nm(0),
            ry: Nm(0),
            shadow: Some(Nm(2)),
            stroke: None,
            fill: None,
            extra: Default::default(),
        };
        let item = shadow(&p).unwrap();
        let ew_dl::ItemKind::Path(path) = item.kind else {
            panic!("path");
        };
        assert_eq!(path.fill, Some(Brush::Solid(LAYER_COLOUR)));
        assert_eq!(path.path.els.len(), 7);
        assert_eq!(path.path.els[0], PathEl::MoveTo(Pt2::new(Nm(10), Nm(2))));
        assert_eq!(
            path.path.bounds(),
            Some(Rect::from_points(Pt2::new(Nm(2), Nm(2)), Pt2::new(Nm(12), Nm(8))))
        );
    }
}
