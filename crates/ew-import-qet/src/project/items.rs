// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A diagram's free texts, shapes and images → page items (doc 14 §4.13), and where a QET text item lands
//! (doc 14 §4.4.2), which the texts placed elements print share.
//!
//! | QET | Page item |
//! |---|---|
//! | `<input>` | free text in its import style `qet.<size>…` (§4.10), left-aligned and anchored on its baseline at [`text_anchor`] |
//! | `<shape type="Line">` | graphic line |
//! | `<shape type="Rectangle">` | graphic rectangle; with corner radii `rx ry` a polygon through the rounded corners ([`rounded`]) |
//! | `<shape type="Ellipse">` | graphic circle when its box is square, else a polygon through the ellipse ([`rounded`]) |
//! | `<shape type="Polygon">` | graphic polygon (`closed`) or polyline |
//! | `<image>` | image item over the scaled picture; its bytes become a project asset |
//!
//! A pen maps to the dash (`SolidLine` solid, `DashLine` dashed, `DotLine` dotted, `DashDotLine` and
//! `DashDotDotLine` dash-dot) and the stroke width (`widthF` px; 0 or absent: the page's wire stroke); a brush
//! other than `NoBrush` fills the shape. What a page item cannot carry is a report entry and the item is kept
//! without it: a pen colour other than black, a dash-dot-dot or missing pen, a brush pattern, an image's rotation.
//! Source keys: `qet:item:<folio key>#text<n>`, `#shape<n>`, `#image<n>` (n = position among the diagram's
//! texts, shapes or images).

use std::collections::BTreeSet;

use ew_interop_api::{Code, QetSay, Severity};
use ew_mltext::{Ident, MlText};
use ew_schema::{
    Bounds, FreeText, Graphic, GraphicShape, GraphicStroke, ImageItem, LineDash, PageItem, PageItemKind,
    Record, Sha256, ShapeCircle, ShapeLine, ShapePoints, ShapeRect, TextAlign, TextAnchor,
};
use ew_units::arith::div_round_ties_even;
use ew_units::{Angle2, Nm, Pt2, Rect};
use sha2::Digest;

use super::cx::{Findings, Ids};
use super::elements::orientation;
use super::model::{QetDiagram, QetImage, QetShape, TextAt};
use crate::decimal::Decimal;
use crate::prims::text::{em_of, parse_qt_font, qt_ascent, qt_line, style_key, substitution};

/// The margin QET's text items keep around their text (Qt's default document margin), px.
pub const TEXT_MARGIN_PX: i64 = 4;

/// The point size of a QET text without a usable font: QET's default diagram font, 9 pt.
pub const DEFAULT_POINT_SIZE: i64 = 9;

/// What the page-item mapper emits.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ItemsOut {
    /// Page-item records.
    pub records: Vec<Record>,
    /// The image files, each once.
    pub assets: Vec<Vec<u8>>,
}

/// A QET text as it prints: its plain text, style and em height. QET stores a text as written or as Qt rich
/// text (an HTML document, [`rich_text`]); the style is that of the HTML body's size and weight when it sets
/// them, else of the `font` attribute; an absent or unreadable font is QET's default 9 pt in the default
/// style. A substituted family is reported once per project (`fonts` holds the families already reported).
pub(crate) fn qet_text(
    raw: &str,
    font: Option<&str>,
    fonts: &mut BTreeSet<String>,
    findings: &mut Findings,
) -> (String, Option<Ident>, Nm) {
    let default = || em_of(Decimal::from_int(DEFAULT_POINT_SIZE)).unwrap_or(Nm::ZERO);
    let (text, html) = match rich_text(raw) {
        Some((text, size, bold)) => (text, Some((size, bold))),
        None => (raw.to_owned(), None),
    };
    let f = font.and_then(parse_qt_font);
    if let Some(f) = &f
        && let Some(say) = substitution(&f.family)
        && fonts.insert(f.family.clone())
    {
        findings.file_level(Code::FONT_SUBSTITUTED, Severity::Info, say);
    }
    let size = html.and_then(|(s, _)| s).or(f.as_ref().map(|f| f.point_size));
    let Some(size) = size else {
        return (text, None, default());
    };
    let bold = html.map_or(f.as_ref().is_some_and(|f| f.bold), |(_, b)| b);
    let italic = f.as_ref().is_some_and(|f| f.italic);
    let style = Ident::from_input(&style_key(size, bold, italic)).ok();
    (text, style, em_of(size).unwrap_or_else(default))
}

/// The plain text of Qt rich text (`<!DOCTYPE HTML …><html>…<body style="…">…</body></html>`), with its
/// `font-size` in points and whether its `font-weight` is bold (600 or more), each from the first span that
/// sets it, else from the body; `None` for a text that is not rich text. Each paragraph is a line and
/// `<br />` a line break; tags are dropped and the five XML entities and `&nbsp;` decoded. A text has one
/// style, so further spans that change the size or weight are not kept.
pub(crate) fn rich_text(raw: &str) -> Option<(String, Option<Decimal>, bool)> {
    let at = raw.find("<body")?;
    let body = &raw[at..];
    let open_end = body.find('>')?;
    let content = &body[open_end + 1..];
    let content = &content[..content.find("</body>").unwrap_or(content.len())];
    // The first span that sets a value wins over the body (a text in one span is common), else the body.
    let css = |name: &str| {
        let value = |s: &str| {
            let v = &s[s.find(name)? + name.len()..];
            Some(v[..v.find([';', '"'])?].trim().to_owned())
        };
        value(content).or_else(|| value(&body[..open_end]))
    };
    let size = css("font-size:").and_then(|v| Decimal::parse(v.strip_suffix("pt")?).ok());
    let bold = css("font-weight:")
        .and_then(|v| v.parse::<u32>().ok())
        .is_some_and(|w| w >= 600);
    let content = content.replace(['\n', '\r'], "");
    let mut lines: Vec<String> = Vec::new();
    for piece in content.split("</p>") {
        let Some(p) = piece.rfind("<p") else { continue };
        let inner = &piece[p..];
        let inner = &inner[inner.find('>').map_or(inner.len(), |i| i + 1)..];
        let inner = inner
            .replace("<br />", "\n")
            .replace("<br/>", "\n")
            .replace("<br>", "\n");
        let mut text = String::new();
        let mut in_tag = false;
        for c in inner.chars() {
            match c {
                '<' => in_tag = true,
                '>' => in_tag = false,
                c if !in_tag => text.push(c),
                _ => {}
            }
        }
        let text = text
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&apos;", "'")
            .replace("&nbsp;", " ")
            .replace("&amp;", "&");
        // An empty paragraph is written as one line break.
        lines.push(if text == "\n" { String::new() } else { text });
    }
    Some((lines.join("\n"), size, bold))
}

/// The point where line `line` (from 0) of a QET text item stands, in its parent's frame, and its angle: QET
/// places the top-left corner of the item's box at `(x, y)` and turns the item by `rotation` (clockwise)
/// about it; EW draws a free text or an import slot on the baseline of the line (doc 09 §4.8), so that it stands
/// where QET prints it in any typeface. So the point is `(x, y)` plus the margin and, downward, Qt's ascent
/// ([`qt_ascent`]) and one line spacing ([`qt_line`]) per line before it, that offset turned by the rotation rounded
/// to a quarter turn.
/// The angle is the negated rotation (Qt counts clockwise, `Angle2` counter-clockwise). `None` when `x` or
/// `y` is missing or out of range. A text of several lines is placed line by line, so that its lines keep
/// QET's spacing whatever EW's line spacing is.
pub(crate) fn text_anchor(at: &TextAt, line: usize, em: Nm) -> Option<(Pt2, Angle2)> {
    text_anchor_across(at, line, em, margin_nm()?)
}

/// [`text_anchor`] for a line drawn from `across` nm right of the box's left edge instead of from the margin.
pub(crate) fn text_anchor_across(at: &TextAt, line: usize, em: Nm, across: i128) -> Option<(Pt2, Angle2)> {
    let margin = margin_nm()?;
    let line = i128::try_from(line).ok()?;
    let down = margin + qt_ascent(em) + qt_line(em).checked_mul(line)?;
    text_point(at, across, down)
}

/// [`TEXT_MARGIN_PX`] in nm.
fn margin_nm() -> Option<i128> {
    Some(i128::from(Decimal::from_int(TEXT_MARGIN_PX).px_to_nm().ok()?.0))
}

/// The average advance of a character of a label, per mille of the em (digits, capitals and signs of the
/// substituted families), for a box whose width the import does not know.
pub const ADVANCE_PER_MILLE: i128 = 550;

/// Where an element text's lines stand across its box: the distance from the box's left edge to the point a
/// line is anchored at, nm, and the line's alignment there. QET 0.100 lays an element text out centred in its
/// box (its `Halignment` only keeps the box's anchor when the text changes), so a box of fixed `width` px
/// (QET's `text_width`) holds its lines centred; any other box fits its text, whose lines start at the left
/// margin.
pub(crate) fn line_place(width: Option<Decimal>) -> Option<(i128, TextAlign)> {
    match width {
        Some(width) => Some((
            div_round_ties_even(i128::from(width.px_to_nm().ok()?.0), 2),
            TextAlign::Centre,
        )),
        None => Some((margin_nm()?, TextAlign::Left)),
    }
}

/// The middle across of an element text's box, nm from its left edge: half its fixed `width` px, else the
/// margin and half the longest line of `text` at [`ADVANCE_PER_MILLE`] of the em per character.
pub(crate) fn box_middle(width: Option<Decimal>, text: &str, em: Nm) -> Option<i128> {
    if let Some(width) = width {
        return Some(div_round_ties_even(i128::from(width.px_to_nm().ok()?.0), 2));
    }
    let chars = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
    let chars = i128::try_from(chars).ok()?;
    Some(margin_nm()? + div_round_ties_even(i128::from(em.0) * ADVANCE_PER_MILLE * chars, 2000))
}

/// Where QET draws the cross-reference of a master or slave whose label text item is `at` with `lines` lines
/// of em `em`: the point the cross-reference's text of em `xref` is centred on, `gap` px below the item's box
/// (`above`: above it), `middle` nm right of the box's left edge ([`box_middle`]), in the label's frame, and the
/// label's angle. The point is on the baseline of the cross-reference's first line, as QET prints it inside the
/// cross-reference item's own margin: Qt's ascent below the item's top below the box, Qt's descent above its bottom
/// above it (a slave's one line); the box is the text and the margin on each side.
pub(crate) fn below_text(
    at: &TextAt,
    (lines, em): (usize, Nm),
    middle: i128,
    gap: Decimal,
    above: bool,
    xref: Nm,
) -> Option<(Pt2, Angle2)> {
    let margin = margin_nm()?;
    let gap = i128::from(gap.px_to_nm().ok()?.0);
    let lines = i128::try_from(lines).ok()?;
    let height = 2 * margin + qt_line(em).checked_mul(lines)?;
    let down = if above {
        -(gap + margin + qt_line(xref) - qt_ascent(xref))
    } else {
        height + gap + margin + qt_ascent(xref)
    };
    text_point(at, middle, down)
}

/// The point `(right, down)` nm from the top-left corner of text item `at`, turned with the item by its
/// rotation rounded to a quarter turn, and the item's angle (see [`text_anchor`]).
fn text_point(at: &TextAt, right: i128, down: i128) -> Option<(Pt2, Angle2)> {
    let x = at.x?.px_to_nm().ok()?;
    let y = at.y?.px_to_nm().ok()?;
    let rotation = at.rotation.unwrap_or(Decimal::ZERO).deg_to_angle().ok()?.0;
    let quarters = u8::try_from(div_round_ties_even(i128::from(rotation), 90_000).rem_euclid(4)).ok()?;
    let offset = orientation(quarters).apply(Pt2::new(
        Nm(i64::try_from(right).ok()?),
        Nm(i64::try_from(down).ok()?),
    ));
    let point = Pt2::new(Nm(x.0.checked_add(offset.x.0)?), Nm(y.0.checked_add(offset.y.0)?));
    Some((point, Angle2(rotation.checked_neg()?)))
}

/// The page item `kind` with ID from `key` on the diagram's page.
fn item(ids: &Ids, page: ew_ids::Id<ew_schema::Page>, key: &str, kind: PageItemKind) -> Record {
    Record::PageItem(PageItem {
        id: ids.id(key),
        v: 1,
        page,
        layer: None,
        kind,
        extra: Default::default(),
    })
}

/// The source key of line `line` of the text keyed `key`: the key itself for the first line, `<key>.<line>`
/// for the others.
pub(crate) fn line_key(key: &str, line: usize) -> String {
    if line == 0 {
        key.to_owned()
    } else {
        format!("{key}.{line}")
    }
}

/// A free text of `text` standing on `at` (page coordinates: its baseline, doc 09 §4.8) at `angle` (taken into
/// 0 … 360°), in `style`, aligned `align` there (left is written as absent).
pub(crate) fn free_text(
    text: &str,
    at: Pt2,
    angle: Angle2,
    style: Option<Ident>,
    align: TextAlign,
) -> PageItemKind {
    PageItemKind::FreeText(FreeText {
        text: MlText::neutral(text),
        bind: None,
        at,
        angle: Angle2(angle.0.rem_euclid(360_000)),
        style,
        height: None,
        align: (align != TextAlign::Left).then_some(align),
        anchor: Some(TextAnchor::Baseline),
        of: None,
        extra: Default::default(),
    })
}

/// Maps the free texts, shapes and images of diagram `d` on `page` (folio `folio`, folio key `folio_key`).
pub(crate) fn map(
    d: &QetDiagram,
    page: ew_ids::Id<ew_schema::Page>,
    (folio, folio_key): (&str, &str),
    ids: &Ids,
    fonts: &mut BTreeSet<String>,
    findings: &mut Findings,
    out: &mut ItemsOut,
) {
    let note = |findings: &mut Findings, line: u32, item: String, code: Code, say: QetSay| {
        let loc = findings.loc(Some(folio), Some(item), Some(line));
        let severity = if code == Code::MALFORMED_ITEM {
            Severity::Warning
        } else {
            Severity::Info
        };
        findings.push(code, severity, loc, say);
    };
    for (n, t) in d.free_texts.iter().enumerate() {
        let (text, style, em) = qet_text(&t.text, t.at.font.as_deref(), fonts, findings);
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let Some((at, angle)) = text_anchor(&t.at, i, em) else {
                note(
                    findings,
                    t.line,
                    format!("text {n}"),
                    Code::MALFORMED_ITEM,
                    QetSay::FreeTextBadPosition,
                );
                break;
            };
            let key = line_key(&format!("qet:item:{folio_key}#text{n}"), i);
            out.records.push(item(
                ids,
                page,
                &key,
                free_text(line.trim_end(), at, angle, style.clone(), TextAlign::Left),
            ));
        }
    }
    for (n, s) in d.shapes.iter().enumerate() {
        let what = format!("shape {n}");
        match graphic(s) {
            Ok((g, notes)) => {
                for m in notes {
                    note(findings, s.line, what.clone(), Code::DROPPED_BY_DESIGN, m);
                }
                let key = format!("qet:item:{folio_key}#shape{n}");
                out.records.push(item(ids, page, &key, PageItemKind::Graphic(g)));
            }
            Err(say) => note(findings, s.line, what, Code::MALFORMED_ITEM, say),
        }
    }
    for (n, i) in d.images.iter().enumerate() {
        let what = format!("image {n}");
        match image(i, out) {
            Ok((sha, rect)) => {
                if i.rotation.is_some_and(|r| !r.is_zero()) {
                    note(
                        findings,
                        i.line,
                        what,
                        Code::DROPPED_BY_DESIGN,
                        QetSay::ImageRotationDropped,
                    );
                }
                let key = format!("qet:item:{folio_key}#image{n}");
                let kind = PageItemKind::Image(ImageItem {
                    asset: sha,
                    rect,
                    extra: Default::default(),
                });
                out.records.push(item(ids, page, &key, kind));
            }
            Err(say) => note(findings, i.line, what, Code::MALFORMED_ITEM, say),
        }
    }
}

/// A px decimal in nm.
fn nm(d: Decimal) -> Result<Nm, QetSay> {
    d.px_to_nm()
        .map_err(|e| QetSay::ShapeOutOfRange { why: e.word() })
}

/// The graphic of a shape and what it could not carry, said.
fn graphic(s: &QetShape) -> Result<(Graphic, Vec<QetSay>), QetSay> {
    let mut notes = Vec::new();
    let points = s
        .points
        .iter()
        .map(|p| {
            let (x, y) = p.ok_or(QetSay::ShapePointNoXy)?;
            Ok(Pt2::new(nm(x)?, nm(y)?))
        })
        .collect::<Result<Vec<Pt2>, QetSay>>()?;
    let corners = || match points.as_slice() {
        [a, b, ..] => Ok(Rect::from_points(*a, *b)),
        _ => Err(QetSay::ShapeFewPoints),
    };
    let shape = match s.kind.as_str() {
        "Line" | "0" => match points.as_slice() {
            [a, b, ..] => GraphicShape::Line(ShapeLine {
                a: *a,
                b: *b,
                extra: Default::default(),
            }),
            _ => return Err(QetSay::ShapeFewPoints),
        },
        "Rectangle" | "1" => {
            let r = corners()?;
            let radius = |d: Option<Decimal>, half: i64| -> Result<i64, QetSay> {
                Ok(nm(d.unwrap_or(Decimal::ZERO))?.0.abs().min(half))
            };
            let rx = radius(s.radii.0, r.width().0 / 2)?;
            let ry = radius(s.radii.1, r.height().0 / 2)?;
            if rx == 0 || ry == 0 {
                GraphicShape::Rect(ShapeRect {
                    min: r.min(),
                    max: r.max(),
                    extra: Default::default(),
                })
            } else {
                polygon(rounded(r, rx, ry))
            }
        }
        "Ellipse" | "2" => {
            let r = corners()?;
            if r.width() == r.height() {
                GraphicShape::Circle(ShapeCircle {
                    centre: Pt2::new(r.min().x + Nm(r.width().0 / 2), r.min().y + Nm(r.height().0 / 2)),
                    r: Nm(r.width().0 / 2),
                    extra: Default::default(),
                })
            } else {
                polygon(rounded(r, r.width().0 / 2, r.height().0 / 2))
            }
        }
        "Polygon" | "3" => {
            if points.len() < 2 {
                return Err(QetSay::ShapeFewPoints);
            }
            let p = ShapePoints {
                points,
                extra: Default::default(),
            };
            if s.closed {
                GraphicShape::Polygon(p)
            } else {
                GraphicShape::Polyline(p)
            }
        }
        other => {
            return Err(QetSay::ShapeTypeUnknown {
                value: ew_interop_api::Datum::from_file(other),
            });
        }
    };
    let dash = match s.pen_style.as_str() {
        "" | "SolidLine" => LineDash::Solid,
        "DashLine" => LineDash::Dashed,
        "DotLine" => LineDash::Dotted,
        "DashDotLine" => LineDash::DashDot,
        "DashDotDotLine" => {
            notes.push(QetSay::ShapeDashDotDot);
            LineDash::DashDot
        }
        other => {
            notes.push(QetSay::ShapePenStyle {
                value: ew_interop_api::Datum::from_file(other),
            });
            LineDash::Solid
        }
    };
    if !matches!(
        s.pen_color.to_ascii_lowercase().as_str(),
        "" | "#000000" | "#ff000000" | "black"
    ) {
        notes.push(QetSay::ShapePenColour {
            value: ew_interop_api::Datum::from_file(&s.pen_color),
        });
    }
    let fill = match s.brush_style.as_str() {
        "" | "NoBrush" => false,
        "SolidPattern" => true,
        other => {
            notes.push(QetSay::ShapeBrush {
                value: ew_interop_api::Datum::from_file(other),
            });
            true
        }
    };
    let stroke = match s.pen_width.filter(|w| !w.is_zero() && !w.is_negative()) {
        Some(w) => Some(GraphicStroke {
            width: nm(w)?,
            extra: Default::default(),
        }),
        None => None,
    };
    Ok((
        Graphic {
            shape,
            stroke,
            dash,
            fill,
            extra: Default::default(),
        },
        notes,
    ))
}

/// A closed polygon through `points`.
fn polygon(points: Vec<Pt2>) -> GraphicShape {
    GraphicShape::Polygon(ShapePoints {
        points,
        extra: Default::default(),
    })
}

/// Cosine of 0°, 15°, … 90°, in millionths (the sine is the same table backwards): seven points per quarter,
/// in integers, so the import is the same on every platform.
const QUARTER: [i128; 7] = [1_000_000, 965_926, 866_025, 707_107, 500_000, 258_819, 0];

/// The outline of rectangle `r` with elliptic corners of radii `rx`, `ry` (at most half the sides; with
/// both at half, an ellipse), clockwise from the left end of the top-left corner, without repeated points.
pub(crate) fn rounded(r: Rect, rx: i64, ry: i64) -> Vec<Pt2> {
    let (rx, ry) = (i128::from(rx), i128::from(ry));
    let (x0, y0) = (i128::from(r.min().x.0), i128::from(r.min().y.0));
    let (x1, y1) = (i128::from(r.max().x.0), i128::from(r.max().y.0));
    let s = |v: i128, f: i128| div_round_ties_even(v * f, 1_000_000);
    let mut out: Vec<Pt2> = Vec::with_capacity(28);
    for k in 0..4 {
        for i in 0..7 {
            let (c, n) = (QUARTER[i], QUARTER[6 - i]);
            let (x, y) = match k {
                0 => (x0 + rx - s(rx, c), y0 + ry - s(ry, n)),
                1 => (x1 - rx + s(rx, n), y0 + ry - s(ry, c)),
                2 => (x1 - rx + s(rx, c), y1 - ry + s(ry, n)),
                _ => (x0 + rx - s(rx, n), y1 - ry + s(ry, c)),
            };
            let p = Pt2::new(
                Nm(i64::try_from(x).unwrap_or(i64::MAX)),
                Nm(i64::try_from(y).unwrap_or(i64::MAX)),
            );
            if out.last() != Some(&p) && out.first() != Some(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// An image of a project that is not taken: the reason the asset rules give, each of them with its word (an exhaustive
/// match, so a reason added to them has no way into the report before it has its words).
fn image_refused(e: &ew_schema::AssetError) -> QetSay {
    use ew_interop_api::ImageWhy as W;
    use ew_schema::AssetError as A;
    QetSay::ImageRefused {
        image_why: match e {
            A::UnknownFormat => W::UnknownFormat,
            A::TooLarge { .. } => W::TooLarge,
            A::TooManyNodes => W::TooManyNodes,
            A::TooManyPixels { .. } => W::TooManyPixels,
            A::Damaged(_) => W::Damaged,
            A::Base64 => W::NotBase64,
            A::UnsafeSvg(_) => W::UnsafeSvg,
        },
    }
}

impl ItemsOut {
    /// Takes an image file into the batch's assets, once per content, and returns its SHA-256 and its pixel
    /// size (`None` for an SVG without one). The bytes are held to the limits an image given as data to
    /// `item.place` meets: at most 512 KiB, a known format, the pixel limit; `import.apply` stores them as
    /// project assets. The one path for every image a QET project brings (the diagram's images; a title-block
    /// logo, PNG or SVG).
    ///
    /// # Errors
    ///
    /// The reason in words when the file is refused.
    pub(crate) fn store_image(&mut self, bytes: Vec<u8>) -> Result<(Sha256, Option<(u32, u32)>), QetSay> {
        if bytes.len() > ew_schema::MAX_LOGO_BYTES {
            return Err(QetSay::ImageTooLarge {
                size: bytes.len().into(),
                limit: ew_schema::MAX_LOGO_BYTES.into(),
            });
        }
        let (format, size) = ew_schema::sniff(&bytes).map_err(|e| image_refused(&e))?;
        ew_schema::pixel_limit(format, size).map_err(|e| image_refused(&e))?;
        let sha = Sha256(sha2::Sha256::digest(&bytes).into());
        if !self
            .assets
            .iter()
            .any(|a| Sha256(sha2::Sha256::digest(a).into()) == sha)
        {
            self.assets.push(bytes);
        }
        Ok((sha, size))
    }
}

/// The asset of an image ([`ItemsOut::store_image`]) and the rectangle QET draws it in: the picture's own
/// size in px scaled by `size` about its centre (QET turns and scales an image about its middle), the item
/// at `(x, y)`.
fn image(i: &QetImage, out: &mut ItemsOut) -> Result<(Sha256, Bounds), QetSay> {
    let (x, y) = i.x.zip(i.y).ok_or(QetSay::ImageBadPosition)?;
    let bytes = ew_schema::base64_decode(&i.data).map_err(|e| image_refused(&e))?;
    let (sha, size) = out.store_image(bytes)?;
    let (w, h) = size.ok_or(QetSay::ImageNoSize)?;
    let scale = i.scale.unwrap_or(Decimal::from_int(1));
    let range = |e: crate::decimal::DecimalError| QetSay::ImageOutOfRange { why: e.word() };
    let corner = |pos: Decimal, len: u32, sign: i64| -> Result<Nm, QetSay> {
        let half = Decimal::from_int(i64::from(len)).half().map_err(range)?;
        let reach = half
            .checked_mul(scale)
            .and_then(|r| r.checked_mul(Decimal::from_int(sign)))
            .map_err(range)?;
        nm(pos
            .checked_add(half)
            .and_then(|c| c.checked_add(reach))
            .map_err(range)?)
        .map_err(|_| QetSay::ImageOutOfRange {
            why: ew_interop_api::DecimalWhy::OutOfRange,
        })
    };
    let a = Pt2::new(corner(x, w, -1)?, corner(y, h, -1)?);
    let b = Pt2::new(corner(x, w, 1)?, corner(y, h, 1)?);
    Ok((sha, Bounds(Rect::from_points(a, b))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ellipse_outline_touches_its_box_on_four_sides() {
        let r = Rect::from_points(Pt2::new(Nm(0), Nm(0)), Pt2::new(Nm(400), Nm(200)));
        let p = rounded(r, 200, 100);
        for want in [
            Pt2::new(Nm(0), Nm(100)),
            Pt2::new(Nm(200), Nm(0)),
            Pt2::new(Nm(400), Nm(100)),
            Pt2::new(Nm(200), Nm(200)),
        ] {
            assert!(p.contains(&want), "{want:?} in {p:?}");
        }
        assert!(p.iter().all(|q| r.contains(*q)), "{p:?}");
        let unique: BTreeSet<_> = p.iter().map(|q| (q.x, q.y)).collect();
        assert_eq!(unique.len(), p.len(), "no repeated point");
    }

    /// An image the asset rules refuse is refused by a word of the program, never by the rules' own English.
    #[test]
    fn an_image_the_asset_rules_refuse_names_its_reason_as_a_word() {
        use ew_interop_api::{Arg, ImageWhy, Word};
        let mut out = ItemsOut {
            records: Vec::new(),
            assets: Vec::new(),
        };
        let mut why = |bytes: Vec<u8>| match out.store_image(bytes) {
            Err(say) => {
                let say = ew_interop_api::Say::from(say);
                assert_eq!(say.kind, "qet-image-refused");
                match say.arg("image_why") {
                    Some(Arg::Text(w)) => w.clone(),
                    other => panic!("a word of the program, not {other:?}"),
                }
            }
            Ok(_) => panic!("the image is refused"),
        };
        assert_eq!(why(b"not an image".to_vec()), ImageWhy::UnknownFormat.stored());
        // The signature of a PNG file and nothing after it: a header cut short.
        assert_eq!(why(b"\x89PNG\r\n\x1a\n".to_vec()), ImageWhy::Damaged.stored());
        let bad = ew_schema::base64_decode("not base64!").expect_err("not base64");
        assert_eq!(
            ew_interop_api::Say::from(image_refused(&bad)).arg("image_why"),
            Some(&Arg::Text(ImageWhy::NotBase64.stored().to_owned()))
        );
    }
}
