// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shape primitives: `line` (with end markers), `rect`, `ellipse`, `circle`, `arc`, `polygon`.
//!
//! See the mapping table of [the module above](super).
//!
//! # Line end markers
//!
//! `end1` sits at `(x1, y1)` and `end2` at `(x2, y2)`. For an end point `E` and the other end point `O`,
//! let `d = E − O` (integer nm), `|d| = isqrt_round(dx² + dy²)` ([`crate::decimal::isqrt_round`]), `L` the
//! marker length (`length1` / `length2` in px, default 1.5 px, converted), and define, all in `i128` with
//! [`ew_units::arith::div_round_ties_even`]:
//!
//! - `back(t) = E − round(d × t / |d|)` (the point `t` nm back along the line from `E`);
//! - `side(p, t) = p + round(n × t / |d|)` with `n = (−dy, dx)` (the point `t` nm to one side of `p`).
//!
//! | `endN` | Primitive appended after the line (same stroke as the line) |
//! |---|---|
//! | `none` (default) | nothing |
//! | `simple` | [`Primitive::Polyline`] `[side(back(L), L/2), E, side(back(L), −L/2)]` (an open arrow head) |
//! | `triangle` | [`Primitive::Polygon`] `[E, side(back(L), L/2), side(back(L), −L/2)]`, closed, filled with the line's colour |
//! | `circle` | [`Primitive::Circle`] centre `back(L/2)`, radius `L/2` (integer halving toward zero), filled with the line's colour |
//! | `diamond` | [`Primitive::Polygon`] `[E, side(back(L/2), L/2), back(L), side(back(L/2), −L/2)]`, closed, filled with the line's colour |
//! | anything else | nothing; reported (EW-IMP-004, info: "line end `<value>` not supported, drawn without marker") |
//!
//! "Filled with the line's colour" is the stroke's colour, or [`ew_schema::Colour::ByLayer`] when the line has
//! no stroke. The line itself is not shortened. A zero-length line (`|d| = 0`) gets no markers and no report.
//! `end1` markers come before `end2` markers.

use std::collections::BTreeMap;

use ew_schema::{
    ArcPrim, Bounds, CirclePrim, Colour, EllipsePrim, Extra, LinePrim, PolygonPrim, PolylinePrim, Primitive,
    RectPrim, Stroke,
};
use ew_units::arith::div_round_ties_even;
use ew_units::{Nm, Pt2, Rect};
use roxmltree::Node;

use ew_interop_api::QetSay;

use super::{ItemError, Parsed, PrimCtx, value_bad};
use crate::decimal::{Decimal, DecimalError, isqrt_round};
use crate::style::{StyleSpec, parse_style};
use crate::{MAX_STYLE_PAIRS_PER_PRIMITIVE, MAX_UNSUPPORTED_STYLE_PAIRS_KEPT};

/// Maps an exact-decimal arithmetic failure to an [`ItemError`].
fn ov<T>(r: Result<T, DecimalError>, what: &str) -> Result<T, ItemError> {
    r.map_err(|e| value_bad(what, e))
}

/// Parses the `style` attribute of `node`, reporting unsupported pairs and keeping them in `extra`, within
/// the bounds of review N5: at most [`MAX_UNSUPPORTED_STYLE_PAIRS_KEPT`] per primitive (the others reported
/// once by count), at most [`crate::MAX_UNSUPPORTED_STYLE_PAIRS_PER_DEFINITION`] per definition (see
/// [`PrimCtx::claim_style_pairs`]), and only the first [`MAX_STYLE_PAIRS_PER_PRIMITIVE`] pairs parsed.
fn style(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>, extra: &mut Extra) -> StyleSpec {
    let s = parse_style(node.attribute("style").unwrap_or(""));
    let kept = s.unsupported.len().min(MAX_UNSUPPORTED_STYLE_PAIRS_KEPT);
    let granted = ctx.claim_style_pairs(kept);
    for (k, v) in &s.unsupported[..granted] {
        ctx.unsupported(
            node,
            QetSay::StyleUnsupported {
                name: ew_interop_api::Datum::from_file(k),
                value: ew_interop_api::Datum::from_file(v),
            },
        );
        extra.insert(format!("qet.style.{k}"), serde_json::Value::String(v.clone()));
    }
    let over_cap = s.unsupported.len() - kept;
    if over_cap > 0 {
        ctx.unsupported(
            node,
            QetSay::StylePairsDropped {
                count: over_cap.into(),
            },
        );
    }
    if s.dropped_pairs > 0 {
        ctx.unsupported(
            node,
            QetSay::StylePairsNotParsed {
                count: s.dropped_pairs.into(),
                limit: MAX_STYLE_PAIRS_PER_PRIMITIVE.into(),
            },
        );
    }
    s
}

/// The marker length attribute `name` in nm (default 1.5 px).
fn end_length(node: Node<'_, '_>, ctx: &PrimCtx<'_>, name: &str) -> Result<Nm, ItemError> {
    let d = ctx.decimal_or(node, name, Decimal::new(15, -1))?;
    ctx.nm(d, name)
}

/// `line`: a [`Primitive::Line`] plus its end markers.
///
/// # Errors
///
/// [`ItemError`] for a missing or unparsable coordinate or length.
pub fn line(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>, out: &mut Parsed) -> Result<(), ItemError> {
    let from = ctx.point(node, "x1", "y1")?;
    let to = ctx.point(node, "x2", "y2")?;
    let length1 = end_length(node, ctx, "length1")?;
    let length2 = end_length(node, ctx, "length2")?;
    let mut extra = Extra::new();
    let stroke = style(node, ctx, &mut extra).stroke;
    let mut markers = Vec::new();
    for (attr, end, other, length) in [("end1", from, to, length1), ("end2", to, from, length2)] {
        let kind = node.attribute(attr).unwrap_or("none");
        if !matches!(kind, "none" | "simple" | "triangle" | "circle" | "diamond") {
            ctx.unsupported(
                node,
                QetSay::LineEndUnsupported {
                    value: ew_interop_api::Datum::from_file(kind),
                },
            );
        }
        markers.extend(end_marker(kind, end, other, length, stroke.as_ref())?);
    }
    out.graphics.push(Primitive::Line(LinePrim {
        from,
        to,
        stroke,
        extra,
    }));
    out.graphics.extend(markers);
    Ok(())
}

/// `E - round(d × t / |d|)` or `p + round(n × t / |d|)` helper: the component `v × t / len`, rounded.
fn scaled(v: i128, t: i128, len: i128) -> i128 {
    div_round_ties_even(v * t, len)
}

/// An `i128` point back to a [`Pt2`].
fn pt(x: i128, y: i128) -> Result<Pt2, ItemError> {
    let conv = |v: i128| {
        i64::try_from(v)
            .map(Nm)
            .map_err(|_| ItemError(QetSay::ItemMarkerCoordinate))
    };
    Ok(Pt2::new(conv(x)?, conv(y)?))
}

/// The marker primitive of end type `kind` at end point `end` of a line from `other`, by the table of the
/// module documentation; `Ok(None)` for `none`, a zero-length line, or an unsupported type (which the caller
/// reports).
///
/// # Errors
///
/// [`ItemError`] only for arithmetic overflow.
pub fn end_marker(
    kind: &str,
    end: Pt2,
    other: Pt2,
    length: Nm,
    stroke: Option<&Stroke>,
) -> Result<Option<Primitive>, ItemError> {
    if !matches!(kind, "simple" | "triangle" | "circle" | "diamond") {
        return Ok(None);
    }
    let (ex, ey) = (i128::from(end.x.0), i128::from(end.y.0));
    let (dx, dy) = (ex - i128::from(other.x.0), ey - i128::from(other.y.0));
    let len = isqrt_round(dx.unsigned_abs().pow(2) + dy.unsigned_abs().pow(2));
    let len = i128::try_from(len).map_err(|_| ItemError(QetSay::ItemLineLength))?;
    if len == 0 {
        return Ok(None);
    }
    let l = i128::from(length.0);
    let half = l / 2;
    // back(t): the point t nm back along the line from E.
    let back = |t: i128| (ex - scaled(dx, t, len), ey - scaled(dy, t, len));
    // side(p, t): the point t nm to one side of p, along n = (-dy, dx).
    let side = |p: (i128, i128), t: i128| (p.0 + scaled(-dy, t, len), p.1 + scaled(dx, t, len));
    let colour = stroke.map_or(Colour::ByLayer, |s| s.colour.clone());
    let stroke = stroke.cloned();
    let e = (ex, ey);
    let marker = match kind {
        "simple" => {
            let b = back(l);
            Primitive::Polyline(PolylinePrim {
                points: vec![pt_of(side(b, half))?, pt_of(e)?, pt_of(side(b, -half))?],
                stroke,
                extra: Extra::new(),
            })
        }
        "triangle" => {
            let b = back(l);
            Primitive::Polygon(PolygonPrim {
                points: vec![pt_of(e)?, pt_of(side(b, half))?, pt_of(side(b, -half))?],
                closed: true,
                stroke,
                fill: Some(colour),
                extra: Extra::new(),
            })
        }
        "circle" => Primitive::Circle(CirclePrim {
            centre: pt_of(back(half))?,
            r: Nm(i64::try_from(half).map_err(|_| ItemError(QetSay::ItemMarkerRadius))?),
            stroke,
            fill: Some(colour),
            extra: Extra::new(),
        }),
        _ => {
            let m = back(half);
            Primitive::Polygon(PolygonPrim {
                points: vec![
                    pt_of(e)?,
                    pt_of(side(m, half))?,
                    pt_of(back(l))?,
                    pt_of(side(m, -half))?,
                ],
                closed: true,
                stroke,
                fill: Some(colour),
                extra: Extra::new(),
            })
        }
    };
    Ok(Some(marker))
}

/// A tuple point to a [`Pt2`].
fn pt_of(p: (i128, i128)) -> Result<Pt2, ItemError> {
    pt(p.0, p.1)
}

/// The normalised box over `(x, y)`–`(x + width, y + height)`.
fn bbox(node: Node<'_, '_>, ctx: &PrimCtx<'_>) -> Result<Bounds, ItemError> {
    let x = ctx.decimal(node, "x")?;
    let y = ctx.decimal(node, "y")?;
    let w = ctx.decimal(node, "width")?;
    let h = ctx.decimal(node, "height")?;
    let x2 = ov(x.checked_add(w), "x + width")?;
    let y2 = ov(y.checked_add(h), "y + height")?;
    let a = Pt2::new(ctx.rel_x(x)?, ctx.rel_y(y)?);
    let b = Pt2::new(ctx.rel_x(x2)?, ctx.rel_y(y2)?);
    Ok(Bounds(Rect::from_points(a, b)))
}

/// The absolute value of a decimal.
fn abs(d: Decimal) -> Result<Decimal, ItemError> {
    if d.is_negative() {
        ov(Decimal::ZERO.checked_sub(d), "abs")
    } else {
        Ok(d)
    }
}

/// `rect`.
///
/// # Errors
///
/// [`ItemError`] for a missing or unparsable coordinate or length.
pub fn rect(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>, out: &mut Parsed) -> Result<(), ItemError> {
    let rect = bbox(node, ctx)?;
    let rx = abs(ctx.decimal_or(node, "rx", Decimal::ZERO)?)?;
    let ry = abs(ctx.decimal_or(node, "ry", Decimal::ZERO)?)?;
    let (rx, ry) = (ctx.nm(rx, "rx")?, ctx.nm(ry, "ry")?);
    let mut extra = Extra::new();
    let s = style(node, ctx, &mut extra);
    out.graphics.push(Primitive::Rect(RectPrim {
        rect,
        rx,
        ry,
        shadow: None,
        stroke: s.stroke,
        fill: s.fill,
        extra,
    }));
    Ok(())
}

/// `ellipse`.
///
/// # Errors
///
/// [`ItemError`] for a missing or unparsable coordinate or length.
pub fn ellipse(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>, out: &mut Parsed) -> Result<(), ItemError> {
    let rect = bbox(node, ctx)?;
    let mut extra = Extra::new();
    let s = style(node, ctx, &mut extra);
    out.graphics.push(Primitive::Ellipse(EllipsePrim {
        rect,
        stroke: s.stroke,
        fill: s.fill,
        extra,
    }));
    Ok(())
}

/// `circle`.
///
/// # Errors
///
/// [`ItemError`] for a missing or unparsable coordinate or length.
pub fn circle(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>, out: &mut Parsed) -> Result<(), ItemError> {
    let x = ctx.decimal(node, "x")?;
    let y = ctx.decimal(node, "y")?;
    let d = ctx.decimal(node, "diameter")?;
    let half = ov(d.half(), "diameter")?;
    let centre = Pt2::new(
        ctx.rel_x(ov(x.checked_add(half), "x + d/2")?)?,
        ctx.rel_y(ov(y.checked_add(half), "y + d/2")?)?,
    );
    let r = ctx.nm(abs(half)?, "diameter")?;
    let mut extra = Extra::new();
    let s = style(node, ctx, &mut extra);
    out.graphics.push(Primitive::Circle(CirclePrim {
        centre,
        r,
        stroke: s.stroke,
        fill: s.fill,
        extra,
    }));
    Ok(())
}

/// `arc`.
///
/// # Errors
///
/// [`ItemError`] for a missing or unparsable coordinate, length or angle.
pub fn arc(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>, out: &mut Parsed) -> Result<(), ItemError> {
    let rect = bbox(node, ctx)?;
    let start = ov(ctx.decimal(node, "start")?.deg_to_angle(), "start")?;
    let sweep = ov(ctx.decimal(node, "angle")?.deg_to_angle(), "angle")?;
    let mut extra = Extra::new();
    let s = style(node, ctx, &mut extra);
    if s.fill.is_some() {
        ctx.unsupported(node, QetSay::ArcFillUnsupported);
    }
    out.graphics.push(Primitive::Arc(ArcPrim {
        rect,
        start,
        sweep,
        stroke: s.stroke,
        extra,
    }));
    Ok(())
}

/// The index `k` of a polygon coordinate attribute `x<k>` or `y<k>`: `k` in canonical decimal (no sign, no
/// leading zero), at least 1, fitting `u32`. Other names give `None`.
fn coordinate_index(digits: &str) -> Option<u32> {
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// `polygon`. The attributes are walked once into a map by point index, so the cost is
/// O(attributes · log points), not a lookup per coordinate.
///
/// # Errors
///
/// [`ItemError`] for an unparsable coordinate or fewer than two points.
pub fn polygon(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>, out: &mut Parsed) -> Result<(), ItemError> {
    // Index → (x value, y value). For a duplicated name (refused by the XML parser anyway) the first wins,
    // as with `Node::attribute`.
    let mut coords: BTreeMap<u32, (Option<&str>, Option<&str>)> = BTreeMap::new();
    for a in node.attributes() {
        let name = a.name();
        let (is_x, digits) = match name.as_bytes().first() {
            Some(b'x') => (true, &name[1..]),
            Some(b'y') => (false, &name[1..]),
            _ => continue,
        };
        let Some(k) = coordinate_index(digits) else {
            continue;
        };
        let slot = coords.entry(k).or_default();
        let value = if is_x { &mut slot.0 } else { &mut slot.1 };
        value.get_or_insert(a.value());
    }
    let value = |name: String, v: &str| -> Result<Decimal, ItemError> {
        Decimal::parse(v).map_err(|e| {
            ItemError(QetSay::ItemAttributeBad {
                name: ew_interop_api::Datum::from_file(name),
                value: ew_interop_api::Datum::from_file(v),
                why: e.word(),
            })
        })
    };
    let mut points = Vec::new();
    // Consecutive indices from 1 until `x<k>` is missing; a missing `y<k>` is an error.
    for (expected, (&k, &(x, y))) in (1u32..).zip(&coords) {
        let (true, Some(x)) = (k == expected, x) else {
            break;
        };
        let x = ctx.rel_x(value(format!("x{k}"), x)?)?;
        let y = y.ok_or_else(|| {
            ItemError(QetSay::ItemAttributeMissing {
                name: ew_interop_api::Datum::from_file(format!("y{k}")),
            })
        })?;
        let y = ctx.rel_y(value(format!("y{k}"), y)?)?;
        points.push(Pt2::new(x, y));
    }
    if points.len() < 2 {
        return Err(ItemError(QetSay::ItemPolygonPoints {
            count: points.len().into(),
        }));
    }
    let closed = node.attribute("closed") != Some("false");
    let mut extra = Extra::new();
    let s = style(node, ctx, &mut extra);
    out.graphics.push(if closed {
        Primitive::Polygon(PolygonPrim {
            points,
            closed: true,
            stroke: s.stroke,
            fill: s.fill,
            extra,
        })
    } else {
        Primitive::Polyline(PolylinePrim {
            points,
            stroke: s.stroke,
            extra,
        })
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use ew_interop_api::{Code, ReportEntry, Say};

    use super::*;

    type Parser = fn(Node<'_, '_>, &mut PrimCtx<'_>, &mut Parsed) -> Result<(), ItemError>;

    fn run(xml: &str, f: Parser) -> (Result<(), ItemError>, Parsed, Vec<ReportEntry>) {
        let doc = roxmltree::Document::parse(xml).unwrap();
        let mut ctx = PrimCtx::new("t.elmt", None, Decimal::ZERO, Decimal::ZERO);
        let mut out = Parsed::default();
        let r = f(doc.root_element(), &mut ctx, &mut out);
        (r, out, ctx.entries)
    }

    fn p(x: i64, y: i64) -> Pt2 {
        Pt2::new(Nm(x), Nm(y))
    }

    /// One element of a description each: the primitives it gives, as the symbol stores them (nm; `PEN` stands for the
    /// default stroke), and what is reported of it.
    #[test]
    fn an_element_gives_its_primitives_and_its_findings() {
        let cases: &[(&str, &str, &[&str])] = &[
            (
                r#"<line x1="0" y1="-20" x2="10" y2="5.5"/>"#,
                r#"{"line":{"from":[0,-5291667],"to":[2645833,1455208],PEN}}"#,
                &[],
            ),
            // A coordinate in Qt's exponent form.
            (
                r#"<line x1="1.23457e+01" y1="0" x2="0" y2="0"/>"#,
                r#"{"line":{"from":[3266466,0],"to":[0,0],PEN}}"#,
                &[],
            ),
            (
                r#"<line x1="0" y1="0" x2="10" y2="0" style="color:blue"/>"#,
                r##"{"line":{"from":[0,0],"to":[2645833,0],"stroke":{"pen":"p026","colour":{"rgb":"#0000ff"}}}}"##,
                &[],
            ),
            (
                r#"<line x1="0" y1="0" x2="1"/>"#,
                "",
                &["EW-IMP-002 qet-item-attribute-missing: name=y2"],
            ),
            (
                r#"<line x1="abc" y1="0" x2="1" y2="1"/>"#,
                "",
                &["EW-IMP-002 qet-item-attribute-bad: name=x1, value=abc, why=syntax"],
            ),
            // The four line ends, at end 2 of a line downward: the end's figure follows the line.
            (
                r#"<line x1="0" y1="0" x2="0" y2="10" end2="simple" length2="3"/>"#,
                r#"{"line":{"from":[0,0],"to":[0,2645833],PEN}} {"polyline":{"points":[[-396875,1852083],[0,2645833],[396875,1852083]],PEN}}"#,
                &[],
            ),
            (
                r#"<line x1="0" y1="0" x2="0" y2="10" end2="triangle" length2="3"/>"#,
                r#"{"line":{"from":[0,0],"to":[0,2645833],PEN}} {"polygon":{"points":[[0,2645833],[-396875,1852083],[396875,1852083]],"closed":true,PEN,"fill":"by_layer"}}"#,
                &[],
            ),
            (
                r#"<line x1="0" y1="0" x2="0" y2="10" end2="circle" length2="3"/>"#,
                r#"{"line":{"from":[0,0],"to":[0,2645833],PEN}} {"circle":{"centre":[0,2248958],"r":396875,PEN,"fill":"by_layer"}}"#,
                &[],
            ),
            (
                r#"<line x1="0" y1="0" x2="0" y2="10" end2="diamond" length2="3"/>"#,
                r#"{"line":{"from":[0,0],"to":[0,2645833],PEN}} {"polygon":{"points":[[0,2645833],[-396875,2248958],[0,1852083],[396875,2248958]],"closed":true,PEN,"fill":"by_layer"}}"#,
                &[],
            ),
            // End 1 comes first and points the other way.
            (
                r#"<line x1="0" y1="0" x2="0" y2="10" end1="simple" end2="circle" length1="3" length2="3"/>"#,
                r#"{"line":{"from":[0,0],"to":[0,2645833],PEN}} {"polyline":{"points":[[396875,793750],[0,0],[-396875,793750]],PEN}} {"circle":{"centre":[0,2248958],"r":396875,PEN,"fill":"by_layer"}}"#,
                &[],
            ),
            // An end is filled in the colour of its line.
            (
                r#"<line x1="0" y1="0" x2="0" y2="10" end2="triangle" style="color:red"/>"#,
                r##"{"line":{"from":[0,0],"to":[0,2645833],"stroke":{"pen":"p026","colour":{"rgb":"#ff0000"}}}} {"polygon":{"points":[[0,2645833],[-198437,2248958],[198437,2248958]],"closed":true,"stroke":{"pen":"p026","colour":{"rgb":"#ff0000"}},"fill":{"rgb":"#ff0000"}}}"##,
                &[],
            ),
            // A slanted line, 3-4-5: the base of the end is 0.6 and 0.8 of its length (1.5 px) back.
            (
                r#"<line x1="0" y1="0" x2="30" y2="40" end2="triangle"/>"#,
                r#"{"line":{"from":[0,0],"to":[7937500,10583333],PEN}} {"polygon":{"points":[[7937500,10583333],[7540625,10384895],[7858125,10146771]],"closed":true,PEN,"fill":"by_layer"}}"#,
                &[],
            ),
            // A line without a length has no direction for an end.
            (
                r#"<line x1="5" y1="5" x2="5" y2="5" end1="simple" end2="triangle"/>"#,
                r#"{"line":{"from":[1322917,1322917],"to":[1322917,1322917],PEN}}"#,
                &[],
            ),
            (
                r#"<line x1="0" y1="0" x2="0" y2="10" end1="none" end2="square"/>"#,
                r#"{"line":{"from":[0,0],"to":[0,2645833],PEN}}"#,
                &["EW-IMP-004 qet-line-end-unsupported: value=square"],
            ),
            (
                r#"<rect x="10" y="20" width="-30" height="10" rx="2" ry="-3"/>"#,
                r#"{"rect":{"rect":[[-5291667,5291667],[2645833,7937500]],"rx":529167,"ry":793750,PEN}}"#,
                &[],
            ),
            (
                r#"<rect x="0" y="0" width="4" height="4" style="line-style:dashed;filling:black"/>"#,
                r#"{"rect":{"rect":[[0,0],[1058333,1058333]],"stroke":{"pen":"p026","dash":"dash42"},"fill":"by_layer"}}"#,
                &[],
            ),
            // A style that is not known is kept as it stands.
            (
                r#"<rect x="0" y="0" width="1" height="1" style="line-style:wavy;filling:none"/>"#,
                r#"{"rect":{"rect":[[0,0],[264583,264583]],PEN,"qet.style.line-style":"wavy"}}"#,
                &["EW-IMP-004 qet-style-unsupported: name=line-style, value=wavy"],
            ),
            (
                r#"<ellipse x="-5" y="-2.5" width="10" height="5"/>"#,
                r#"{"ellipse":{"rect":[[-1322917,-661458],[1322917,661458]],PEN}}"#,
                &[],
            ),
            (
                r#"<circle x="-7.5" y="2" diameter="15"/>"#,
                r#"{"circle":{"centre":[0,2513542],"r":1984375,PEN}}"#,
                &[],
            ),
            (
                r#"<arc x="0" y="0" width="10" height="20" start="90" angle="-180.5"/>"#,
                r#"{"arc":{"rect":[[0,0],[2645833,5291667]],"start":90000,"sweep":-180500,PEN}}"#,
                &[],
            ),
            (
                r#"<arc x="0" y="0" width="1" height="1" start="0" angle="1" style="filling:red"/>"#,
                r#"{"arc":{"rect":[[0,0],[264583,264583]],"sweep":1000,PEN}}"#,
                &["EW-IMP-004 qet-arc-fill-unsupported"],
            ),
            (
                r#"<polygon x1="0" y1="0" x2="10" y2="0" x3="10" y3="10" style="filling:black"/>"#,
                r#"{"polygon":{"points":[[0,0],[2645833,0],[2645833,2645833]],"closed":true,PEN,"fill":"by_layer"}}"#,
                &[],
            ),
            // An open polygon has no fill.
            (
                r#"<polygon x1="0" y1="0" x2="10" y2="0" closed="false" style="filling:black"/>"#,
                r#"{"polyline":{"points":[[0,0],[2645833,0]],PEN}}"#,
                &[],
            ),
            // Its points end at the first number that is missing, count from 1 without a leading zero and stand in
            // the order of their numbers.
            (
                r#"<polygon x1="0" y1="0" x2="1" y2="1" x4="5" y4="5"/>"#,
                r#"{"polygon":{"points":[[0,0],[264583,264583]],"closed":true,PEN}}"#,
                &[],
            ),
            (
                r#"<polygon y2="1" x2="1" x02="5" y02="5" x0="7" y0="7" y1="0" x1="0" y3="9" xa="3"/>"#,
                r#"{"polygon":{"points":[[0,0],[264583,264583]],"closed":true,PEN}}"#,
                &[],
            ),
            (
                r#"<polygon x1="0" y1="0"/>"#,
                "",
                &["EW-IMP-002 qet-item-polygon-points: count=1"],
            ),
            (
                r#"<polygon x1="0" y1="0" x2="1"/>"#,
                "",
                &["EW-IMP-002 qet-item-attribute-missing: name=y2"],
            ),
            (
                r#"<polygon x1="0" y1="0" x2="z" y2="1"/>"#,
                "",
                &["EW-IMP-002 qet-item-attribute-bad: name=x2, value=z, why=syntax"],
            ),
        ];
        let mut wrong = String::new();
        for (element, primitives, says) in cases {
            let xml = format!("<description>{element}</description>");
            let doc = roxmltree::Document::parse(&xml).unwrap();
            let mut ctx = PrimCtx::new("t.elmt", None, Decimal::ZERO, Decimal::ZERO);
            let mut out = Parsed::default();
            super::super::parse_description(doc.root_element(), &mut ctx, &mut out);
            let got: Vec<String> = (out.graphics.iter())
                .map(|g| serde_json::to_string(g).unwrap())
                .collect();
            let got = got.join(" ").replace(r#""stroke":{"pen":"p026"}"#, "PEN");
            let said: Vec<String> = (ctx.entries.iter())
                .map(|e| format!("{} {}", e.code, e.say))
                .collect();
            if got != *primitives || said != *says {
                wrong += &format!("{element}\n  {got}\n  {said:?}\n");
            }
        }
        assert!(wrong.is_empty(), "{wrong}");
    }

    #[test]
    fn marker_without_stroke_fills_by_layer() {
        let m = end_marker("triangle", p(0, 100), p(0, 0), Nm(10), None)
            .unwrap()
            .unwrap();
        let Primitive::Polygon(m) = m else { panic!() };
        assert_eq!(m.fill, Some(Colour::ByLayer));
        assert_eq!(m.stroke, None);
    }

    #[test]
    fn unsupported_style_pairs_kept_are_capped_per_primitive() {
        let style = (0..20).map(|i| format!("k{i}:v")).collect::<Vec<_>>().join(";");
        let xml = format!(r#"<rect x="0" y="0" width="1" height="1" style="{style}"/>"#);
        let (r, out, entries) = run(&xml, rect);
        r.unwrap();
        let Primitive::Rect(rc) = &out.graphics[0] else {
            panic!()
        };
        let kept: Vec<_> = rc.extra.keys().filter(|k| k.starts_with("qet.style.")).collect();
        assert_eq!(kept.len(), MAX_UNSUPPORTED_STYLE_PAIRS_KEPT);
        assert!(rc.extra.contains_key("qet.style.k0") && rc.extra.contains_key("qet.style.k7"));
        assert!(!rc.extra.contains_key("qet.style.k8"));
        assert_eq!(entries.len(), MAX_UNSUPPORTED_STYLE_PAIRS_KEPT + 1);
        let last = entries.last().unwrap();
        assert_eq!(last.code, Code::DROPPED_BY_DESIGN);
        assert_eq!(
            last.say,
            Say::from(QetSay::StylePairsDropped {
                count: 12usize.into()
            })
        );
    }

    #[test]
    fn style_pairs_beyond_the_definition_budget_are_summarised() {
        let mut ctx = PrimCtx::new("t.elmt", None, Decimal::from_int(0), Decimal::from_int(0));
        let style = (0..3).map(|i| format!("k{i}:v")).collect::<Vec<_>>().join(";");
        let xml = format!(r#"<rect x="0" y="0" width="1" height="1" style="{style}"/>"#);
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let mut kept = 0;
        for _ in 0..400 {
            let mut out = Parsed::default();
            rect(doc.root_element(), &mut ctx, &mut out).unwrap();
            let Primitive::Rect(rc) = &out.graphics[0] else {
                panic!()
            };
            kept += rc.extra.keys().filter(|k| k.starts_with("qet.style.")).count();
        }
        assert_eq!(kept, crate::MAX_UNSUPPORTED_STYLE_PAIRS_PER_DEFINITION);
        let entries = ctx.take_entries();
        let last = entries.last().unwrap();
        assert_eq!(last.code, Code::DROPPED_BY_DESIGN);
        assert_eq!(last.say.kind, "qet-style-pairs-over-budget");
        assert_eq!(last.say.arg("count"), Some(&200usize.into()));
    }

    #[test]
    fn origin_is_subtracted() {
        let doc = roxmltree::Document::parse(r#"<line x1="10" y1="10" x2="20" y2="10"/>"#).unwrap();
        let mut ctx = PrimCtx::new("t.elmt", None, Decimal::from_int(10), Decimal::from_int(10));
        let mut out = Parsed::default();
        line(doc.root_element(), &mut ctx, &mut out).unwrap();
        let Primitive::Line(l) = &out.graphics[0] else {
            panic!()
        };
        assert_eq!(l.from, p(0, 0));
    }
}
