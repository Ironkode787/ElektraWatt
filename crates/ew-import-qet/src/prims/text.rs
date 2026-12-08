// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text primitives: static `text`, `dynamic_text` and the legacy `input` (doc 14 §4.3, §4.10).
//!
//! # Angles
//!
//! QET's `rotation` is Qt's angle, **clockwise-positive** on screen; `Angle2` is
//! counter-clockwise-positive (ADR-0005 amendment 2), so every text angle is the **negated** decimal:
//! `rotation="90"` → `Angle2(-90_000)`. Absent = 0.
//!
//! # Static `text`
//!
//! [`Primitive::Text`] with `pos = (x, y)` relative to the hotspot, `text = MlText::neutral(text)`,
//! `align = Align::BaselineLeft` (QET draws a static text from its baseline; doc 09 §4.8), one text per line,
//! `angle = −rotation`, `style` from [`font_style`]. `extra`: `"qet.font"` = the raw `font` attribute if
//! present; `"qet.color"` = the `color` attribute if it is present and not black (`black`, `#000000`), which is also reported
//! (EW-IMP-004, info: "text colour `<c>` dropped"). A missing `text` attribute is an empty text.
//!
//! # `dynamic_text`
//!
//! `pos = (x, y)`, `angle = −rotation`, alignment from `Halignment` × `Valignment`:
//!
//! | | `AlignLeft` (default) | `AlignHCenter` | `AlignRight` |
//! |---|---|---|---|
//! | `AlignTop` (default) | `TopLeft` | `TopCentre` | `TopRight` |
//! | `AlignVCenter` | `MiddleLeft` | `Centre` | `MiddleRight` |
//! | `AlignBottom` | `BottomLeft` | `BottomCentre` | `BottomRight` |
//!
//! An unknown alignment value counts as the default and is reported (EW-IMP-004).
//!
//! | `text_from` | Result |
//! |---|---|
//! | `UserText` (default) | static [`Primitive::Text`] with the content of the `<text>` child (empty if absent), the alignment above, `style` from `font` |
//! | `ElementInfo` | [`TextSlot`] whose kind comes from the `<info_name>` child by [`slot_kind_for_info`] |
//! | `CompositeText` | [`TextSlot`] of kind `UserProp("qet.composite")` with `extra["qet.format"]` = the `<composite_text>` child's text verbatim (QET's `%{name}` format) |
//! | anything else | [`ItemError`] |
//!
//! A slot has `rot = −rotation`, the alignment above, `visible = true`, `max_width` = `text_width` converted
//! when it is greater than 0 (else `None`). Slot `extra` (only the members that apply): `"qet.uuid"` (the
//! `uuid` attribute), `"qet.info_name"` (ElementInfo), `"qet.format"` (CompositeText), `"qet.style"` (the
//! style key from `font`, as a string), `"qet.font"` (the raw `font`), `"qet.frame": true` when
//! `frame="true"`. A static text from `UserText` carries `"qet.font"` and `"qet.uuid"` the same way.
//!
//! # Legacy `input` (QET ≤ 0.6)
//!
//! `pos = (x, y)`, `align = TopLeft`, angle `−rotation` (absent = 0), style from the legacy `size`
//! ([`size_style`]). The `tagg` attribute decides:
//!
//! | `tagg` | Result |
//! |---|---|
//! | `label` | [`TextSlot`] of kind `Tag` |
//! | `function` | [`TextSlot`] of kind `FunctionText` |
//! | absent, empty or `none` | static [`Primitive::Text`] of the `text` attribute |
//! | anything else `t` | [`TextSlot`] of kind `UserProp("qet.<t>")` |
//!
//! Slots get `visible = true`, `max_width = None`, and `extra["qet.style"]` when a size is given; a
//! `rotate` attribute is kept as `extra["qet.rotate"]` (its string) on slots and static texts.
//!
//! # Definitions of a project ([`PrimCtx::instance_texts`])
//!
//! A placed QET element prints its own texts, not its definition's (doc 14 §4.4.2). Read for a project, a
//! `UserText` dynamic text and an `input` without `tagg` give nothing, and every slot is hidden
//! (`visible = false`), aligned [`INSTANCE_ALIGN`] and named by its import style (`style = qet.<size>…`, which
//! the project import adds to the project's text styles); a representation shows the slot where its element's
//! own text stands.
//!
//! # Fonts (doc 14 §4.10)
//!
//! See [`font_style`] and [`size_style`]. Each substituted family is reported **once per definition**
//! (EW-IMP-006, info), tracked in [`PrimCtx::reported_families`].

use ew_interop_api::{Code, QetSay, Severity};
use ew_mltext::{Ident, MlText};
use ew_schema::{Align, Extra, Primitive, SlotKind, TextPrim, TextSlot, TextStyleSpec, TextWeight};
use ew_units::arith::div_round_ties_even;
use ew_units::{Angle2, Grid, Nm, Pt2};
use roxmltree::Node;

use super::{ItemError, Parsed, PrimCtx, value_bad};
use crate::decimal::Decimal;

/// The alignment of a slot read with [`PrimCtx::instance_texts`]: an element's own text moves the slot to a
/// point on the baseline of its first line's left end (the anchor an imported free text has too; doc 09 §4.8),
/// whatever the definition said.
pub const INSTANCE_ALIGN: Align = Align::BaselineLeft;

/// Sets `extra[key]` to a string value.
fn put(extra: &mut Extra, key: &str, value: &str) {
    extra.insert(key.to_owned(), serde_json::Value::String(value.to_owned()));
}

/// The text angle of `rotation` (absent = 0): the negated decimal, in 10⁻³ degree.
fn rotation(node: Node<'_, '_>, ctx: &PrimCtx<'_>) -> Result<Angle2, ItemError> {
    let a = ctx
        .decimal_or(node, "rotation", Decimal::ZERO)?
        .deg_to_angle()
        .map_err(|e| value_bad("rotation", e))?;
    a.0.checked_neg().map(Angle2).ok_or_else(|| {
        ItemError(QetSay::ItemValueBad {
            attribute: ew_interop_api::Datum::from_file("rotation"),
            why: ew_interop_api::DecimalWhy::OutOfRange,
        })
    })
}

/// The style of `font`, else of the legacy `size`, of `node`.
fn node_style(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>) -> Option<Ident> {
    if let Some(font) = node.attribute("font") {
        font_style(node, font, ctx)
    } else if let Some(size) = node.attribute("size") {
        size_style(node, size, ctx)
    } else {
        None
    }
}

/// The alignment of `Halignment` × `Valignment`; an unknown value counts as the default and is reported.
fn alignment(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>) -> Align {
    let h = node.attribute("Halignment").unwrap_or("AlignLeft");
    let v = node.attribute("Valignment").unwrap_or("AlignTop");
    let hi = match h {
        "AlignLeft" => 0,
        "AlignHCenter" => 1,
        "AlignRight" => 2,
        _ => {
            ctx.unsupported(
                node,
                QetSay::AlignmentUnsupported {
                    attribute: ew_interop_api::Datum::from_file("Halignment"),
                    value: ew_interop_api::Datum::from_file(h),
                    used: ew_interop_api::Datum::from_file("AlignLeft"),
                },
            );
            0
        }
    };
    let vi = match v {
        "AlignTop" => 0,
        "AlignVCenter" => 1,
        "AlignBottom" => 2,
        _ => {
            ctx.unsupported(
                node,
                QetSay::AlignmentUnsupported {
                    attribute: ew_interop_api::Datum::from_file("Valignment"),
                    value: ew_interop_api::Datum::from_file(v),
                    used: ew_interop_api::Datum::from_file("AlignTop"),
                },
            );
            0
        }
    };
    [
        [Align::TopLeft, Align::TopCentre, Align::TopRight],
        [Align::MiddleLeft, Align::Centre, Align::MiddleRight],
        [Align::BottomLeft, Align::BottomCentre, Align::BottomRight],
    ][vi][hi]
        .clone()
}

/// The text of the child element `name` (empty if absent).
fn child_text<'a>(node: Node<'a, '_>, name: &str) -> &'a str {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
        .map_or("", |c| c.text().unwrap_or(""))
}

/// The bundled default family that every non-bundled family maps to (Noto Sans, proposed ADR-0028).
pub const DEFAULT_FAMILY: &str = "Noto Sans";

/// The families of the font table of doc 14 §4.10 that map to [`DEFAULT_FAMILY`]. A family neither here nor
/// bundled is substituted too; the report message then says it is not in the table.
pub const SUBSTITUTED_FAMILIES: [&str; 6] = [
    "Tahoma",
    "Sans Serif",
    "MS Shell Dlg 2",
    "Arial",
    "Helvetica",
    "Liberation Sans",
];

/// A Qt `QFont::toString()` font, as far as styles need it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QtFont {
    /// Field 0, trimmed.
    pub family: String,
    /// The point size: field 1, or field 2 (pixel size) × 0.75 when field 1 is `-1`.
    pub point_size: Decimal,
    /// Bold: weight (field 4) ≥ 63 in the Qt 5 form, ≥ 600 in the Qt 6 form. A string is Qt 6 only with at
    /// least 16 fields or a weight above 99; the optional trailing style name of Qt 5 does not matter.
    pub bold: bool,
    /// Italic: style (field 5) is not `0`.
    pub italic: bool,
}

/// Parses a `QFont::toString()` string: comma-separated, at least 6 fields; `None` if it has fewer fields,
/// a field that should be a number is not one, the resulting point size (after the pixel size × 0.75 path)
/// is not positive, is above 1,000 pt or has more than 6 decimal places.
///
/// ```
/// # use ew_import_qet::prims::text::parse_qt_font;
/// let f = parse_qt_font("Sans Serif,9,-1,5,50,0,0,0,0,0").unwrap();
/// assert_eq!((f.family.as_str(), f.point_size.to_plain_string(), f.bold, f.italic), ("Sans Serif", "9".to_owned(), false, false));
/// let f = parse_qt_font("Liberation Sans,-1,13,5,700,1,0,0,0,0,Bold Italic").unwrap();
/// assert_eq!((f.point_size.to_plain_string(), f.bold, f.italic), ("9.75".to_owned(), true, true));
/// ```
pub fn parse_qt_font(font: &str) -> Option<QtFont> {
    let fields: Vec<&str> = font.split(',').map(str::trim).collect();
    if fields.len() < 6 {
        return None;
    }
    let mut point_size = Decimal::parse(fields[1]).ok()?;
    if point_size == Decimal::from_int(-1) {
        let pixels = Decimal::parse(fields[2]).ok()?;
        point_size = pixels.checked_mul(Decimal::parse("0.75").ok()?).ok()?;
    }
    if point_size.is_zero() || point_size.is_negative() {
        return None;
    }
    // Bounded sizes only: at most 1,000 pt and 6 decimal places.
    if point_size.exp() < -6 || point_size.checked_sub(Decimal::from_int(1_000)).ok()?.mantissa() > 0 {
        return None;
    }
    let weight: i64 = fields[4].parse().ok()?;
    let style: i64 = fields[5].parse().ok()?;
    // Qt 5 writes 10 fields, or 11 with a trailing style name, with weights on the 0..99 scale; Qt 6 writes
    // 16 or more fields with weights on the 1..1000 scale. A string is Qt 6 only with at least 16 fields or
    // a weight above 99; anything else is read like Qt 5.
    let qt6 = fields.len() >= 16 || weight > 99;
    let bold_from = if qt6 { 600 } else { 63 };
    Some(QtFont {
        family: fields[0].to_owned(),
        point_size,
        bold: weight >= bold_from,
        italic: style != 0,
    })
}

/// The import style key of a font: `qet.<size>[.b][.i]` with `<size>` the point size as
/// [`Decimal::to_plain_string`], such as `qet.9`, `qet.9.75.b`, `qet.12.i`.
pub fn style_key(point_size: Decimal, bold: bool, italic: bool) -> String {
    format!(
        "qet.{}{}{}",
        point_size.to_plain_string(),
        if bold { ".b" } else { "" },
        if italic { ".i" } else { "" }
    )
}

/// The style of a `font` attribute: parses it, reports its family once per definition when it is
/// substituted (EW-IMP-006, info, [`QetSay::FontSubstituted`], or [`QetSay::FontSubstitutedNoTable`] for families
/// outside [`SUBSTITUTED_FAMILIES`]), and returns the style key as an [`Ident`]. An unparsable font is reported
/// (EW-IMP-004, info, [`QetSay::FontNotUnderstood`]) and gives `None`.
pub fn font_style(node: Node<'_, '_>, font: &str, ctx: &mut PrimCtx<'_>) -> Option<Ident> {
    let Some(f) = parse_qt_font(font) else {
        ctx.unsupported(
            node,
            QetSay::FontNotUnderstood {
                value: ew_interop_api::Datum::from_file(font),
            },
        );
        return None;
    };
    if let Some(say) = substitution(&f.family)
        && ctx.reported_families.insert(f.family.clone())
    {
        ctx.report(node, Code::FONT_SUBSTITUTED, Severity::Info, say);
    }
    Ident::from_input(&style_key(f.point_size, f.bold, f.italic)).ok()
}

/// What the EW-IMP-006 finding of a family that is substituted says; `None` for [`DEFAULT_FAMILY`].
pub fn substitution(family: &str) -> Option<QetSay> {
    if family == DEFAULT_FAMILY {
        return None;
    }
    let listed = SUBSTITUTED_FAMILIES.contains(&family);
    let (family, by) = (
        ew_interop_api::Datum::from_file(family),
        ew_interop_api::Datum::from_file(DEFAULT_FAMILY),
    );
    Some(if listed {
        QetSay::FontSubstituted { family, by }
    } else {
        QetSay::FontSubstitutedNoTable { family, by }
    })
}

/// The em height of a QET font of `point_size` points as QET prints it: Qt lays QET's texts out at its 96 dpi
/// with a whole number of pixels per em, [`qt_pixels`], and a px is `793_750 / 3` nm (9 pt → 12 px → 3,175,000 nm,
/// the `text.normal` style; 7 pt → 9 px, not 9⅓; doc 14 §4.10). `None` out of range or below zero.
pub fn em_of(point_size: Decimal) -> Option<Nm> {
    Grid::QET_1PX.at(qt_pixels(point_size)?)
}

/// The pixels per em Qt gives a font of `point_size` points at 96 dpi: `point_size × 4/3` rounded to a whole pixel,
/// halves up (`qRound`), and at least 1 for a size above zero. `None` out of range or below zero.
pub fn qt_pixels(point_size: Decimal) -> Option<i64> {
    let m = point_size.mantissa().checked_mul(4)?;
    let e = point_size.exp();
    let (num, den) = if e >= 0 {
        (m.checked_mul(10i128.checked_pow(u32::try_from(e).ok()?)?)?, 3)
    } else {
        (m, 10i128.checked_pow(e.unsigned_abs())?.checked_mul(3)?)
    };
    if num < 0 {
        return None;
    }
    let px = num.checked_mul(2)?.checked_add(den)? / den.checked_mul(2)?;
    i64::try_from(if num > 0 { px.max(1) } else { 0 }).ok()
}

/// The ascent and descent of the face QET's texts print in, in its 2,048 units per em: Liberation Sans and Arial,
/// whose metrics are the same (`usWinAscent` 1,854, `usWinDescent` 434).
const QT_ASCENT_UNITS: i128 = 1854;
const QT_DESCENT_UNITS: i128 = 434;
const QT_UNITS_PER_EM: i128 = 2048;

/// The whole pixels of `units` of the face at an em of `em` ([`em_of`]): Qt rounds a line's ascent and descent up
/// to a whole pixel at 96 dpi.
fn qt_metric_px(em: Nm, units: i128) -> i128 {
    let ppem = div_round_ties_even(i128::from(em.0) * 3, 793_750);
    (ppem * units + QT_UNITS_PER_EM - 1).div_euclid(QT_UNITS_PER_EM)
}

/// From the top of a QET text line to its baseline, nm: Qt's ascent of the face, rounded up to a whole pixel
/// (8 px for 6 pt, 11 px for 9 pt).
pub fn qt_ascent(em: Nm) -> i128 {
    div_round_ties_even(qt_metric_px(em, QT_ASCENT_UNITS) * 793_750, 3)
}

/// From one baseline of a QET text to the next, nm: Qt's ascent and descent of the face, each rounded up to a whole
/// pixel (10 px for 6 pt, 14 px for 9 pt), as QET's rich and plain texts space their lines.
pub fn qt_line(em: Nm) -> i128 {
    let px = qt_metric_px(em, QT_ASCENT_UNITS) + qt_metric_px(em, QT_DESCENT_UNITS);
    div_round_ties_even(px * 793_750, 3)
}

/// The project text style an import style key stands for (doc 14 §4.10): the inverse of [`style_key`],
/// `qet.<size>[.b][.i]` → the em height of [`em_of`], bold for `.b`; italic is not a text-style property and
/// is dropped. `None` for any other key or a size outside the text-style limits.
pub fn style_spec(key: &str) -> Option<TextStyleSpec> {
    let rest = key.strip_prefix("qet.")?;
    let rest = rest.strip_suffix(".i").unwrap_or(rest);
    let (size, bold) = match rest.strip_suffix(".b") {
        Some(s) => (s, true),
        None => (rest, false),
    };
    let size = em_of(Decimal::parse(size).ok()?).filter(|s| ew_schema::text_style_size_ok(*s))?;
    Some(TextStyleSpec {
        size,
        weight: bold.then_some(TextWeight::Bold),
        face: None,
        extra: Extra::new(),
    })
}

/// The style of a legacy `size` attribute (points): `qet.<size>`; `None` (and an EW-IMP-004 info report) if
/// it is not a positive decimal.
pub fn size_style(node: Node<'_, '_>, size: &str, ctx: &mut PrimCtx<'_>) -> Option<Ident> {
    match Decimal::parse(size.trim()) {
        Ok(d) if !d.is_zero() && !d.is_negative() => Ident::from_input(&style_key(d, false, false)).ok(),
        _ => {
            ctx.unsupported(
                node,
                QetSay::SizeNotUnderstood {
                    value: ew_interop_api::Datum::from_file(size),
                },
            );
            None
        }
    }
}

/// The slot kind of an `ElementInfo` name (seed table, extensible: add rows, never change one):
///
/// | `info_name` | Kind |
/// |---|---|
/// | `label` | `Tag` |
/// | `function` | `FunctionText` |
/// | `manufacturer` | `Manufacturer` |
/// | `manufacturer_reference` | `PartNumber` |
/// | `designation` | `TypeDesignation` |
/// | any other `n` | `UserProp("qet.<n>")` |
///
/// # Errors
///
/// [`ItemError`] if `qet.<n>` is not a valid [`Ident`] (empty name, control characters).
pub fn slot_kind_for_info(info_name: &str) -> Result<SlotKind, ItemError> {
    Ok(match info_name {
        "label" => SlotKind::Tag,
        "function" => SlotKind::FunctionText,
        "manufacturer" => SlotKind::Manufacturer,
        "manufacturer_reference" => SlotKind::PartNumber,
        "designation" => SlotKind::TypeDesignation,
        n => user_prop(n)?,
    })
}

/// `UserProp("qet.<n>")`; an empty or blank name or an invalid identifier is an [`ItemError`].
fn user_prop(n: &str) -> Result<SlotKind, ItemError> {
    if n.trim().is_empty() {
        return Err(ItemError(QetSay::ItemUserPropertyEmpty));
    }
    Ident::from_input(&format!("qet.{n}"))
        .map(SlotKind::UserProp)
        .map_err(|e| {
            ItemError(QetSay::ItemUserPropertyBad {
                name: ew_interop_api::Datum::from_file(format!("qet.{n}")),
                ident_why: ew_interop_api::IdentWhy::from(&e),
            })
        })
}

/// Static `text`.
///
/// # Errors
///
/// [`ItemError`] for a missing or unparsable coordinate or rotation.
pub fn static_text(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>, out: &mut Parsed) -> Result<(), ItemError> {
    let pos = ctx.point(node, "x", "y")?;
    let angle = rotation(node, ctx)?;
    let style = node_style(node, ctx);
    let mut extra = Extra::new();
    if let Some(font) = node.attribute("font") {
        put(&mut extra, "qet.font", font);
    }
    if let Some(colour) = node.attribute("color")
        && !matches!(colour.to_ascii_lowercase().as_str(), "black" | "#000000")
    {
        ctx.unsupported(
            node,
            QetSay::TextColourDropped {
                value: ew_interop_api::Datum::from_file(colour),
            },
        );
        put(&mut extra, "qet.color", colour);
    }
    // QET writes the baseline of the first line; each further line stands one line spacing lower in the text's
    // own frame. One text per line keeps that spacing, as a page's free texts do; each stands on its baseline.
    let spacing = qt_line(node_em(node));
    let quarters = u8::try_from(div_round_ties_even(-i128::from(angle.0), 90_000).rem_euclid(4)).unwrap_or(0);
    let turn = crate::project::elements::orientation(quarters);
    for (i, line) in node.attribute("text").unwrap_or("").split('\n').enumerate() {
        let down = i64::try_from(spacing * i128::try_from(i).unwrap_or(i128::MAX))
            .map_err(|_| ItemError(QetSay::ItemTextLines))?;
        let offset = turn.apply(Pt2::new(Nm(0), Nm(down)));
        let (Some(x), Some(y)) = (pos.x.0.checked_add(offset.x.0), pos.y.0.checked_add(offset.y.0)) else {
            return Err(ItemError(QetSay::ItemTextLineRange));
        };
        out.graphics.push(Primitive::Text(TextPrim {
            pos: Pt2::new(Nm(x), Nm(y)),
            text: MlText::neutral(line.trim_end_matches('\r')),
            style: style.clone(),
            align: Align::BaselineLeft,
            angle,
            extra: extra.clone(),
        }));
    }
    Ok(())
}

/// The em height of a text node's font: its `font`, else its legacy `size`, else QET's default 9 pt.
fn node_em(node: Node<'_, '_>) -> Nm {
    let size = match (node.attribute("font"), node.attribute("size")) {
        (Some(font), _) => parse_qt_font(font).map(|f| f.point_size),
        (None, Some(size)) => Decimal::parse(size.trim()).ok(),
        (None, None) => None,
    };
    size.and_then(em_of)
        .or_else(|| em_of(Decimal::from_int(crate::project::items::DEFAULT_POINT_SIZE)))
        .unwrap_or(Nm::ZERO)
}

/// `dynamic_text`.
///
/// # Errors
///
/// [`ItemError`] for a missing or unparsable coordinate or rotation, or an unknown `text_from`.
pub fn dynamic_text(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>, out: &mut Parsed) -> Result<(), ItemError> {
    let pos = ctx.point(node, "x", "y")?;
    let angle = rotation(node, ctx)?;
    let text_from = node.attribute("text_from").unwrap_or("UserText");
    if !matches!(text_from, "UserText" | "ElementInfo" | "CompositeText") {
        return Err(ItemError(QetSay::ItemTextFromBad {
            value: ew_interop_api::Datum::from_file(text_from),
        }));
    }
    let align = alignment(node, ctx);
    let style = node.attribute("font").and_then(|f| font_style(node, f, ctx));
    let mut extra = Extra::new();
    if let Some(font) = node.attribute("font") {
        put(&mut extra, "qet.font", font);
    }
    if let Some(uuid) = node.attribute("uuid") {
        put(&mut extra, "qet.uuid", uuid);
    }
    if text_from == "UserText" {
        if ctx.instance_texts {
            return Ok(());
        }
        out.graphics.push(Primitive::Text(TextPrim {
            pos,
            text: MlText::neutral(child_text(node, "text")),
            style,
            align,
            angle,
            extra,
        }));
        return Ok(());
    }
    let kind = if text_from == "ElementInfo" {
        let name = child_text(node, "info_name");
        put(&mut extra, "qet.info_name", name);
        slot_kind_for_info(name)?
    } else {
        put(&mut extra, "qet.format", child_text(node, "composite_text"));
        SlotKind::UserProp(Ident::from_input("qet.composite").map_err(|e| {
            ItemError(QetSay::ItemCompositeBad {
                ident_why: ew_interop_api::IdentWhy::from(&e),
            })
        })?)
    };
    if let Some(style) = &style {
        put(&mut extra, "qet.style", style.as_str());
    }
    if node.attribute("frame") == Some("true") {
        extra.insert("qet.frame".to_owned(), serde_json::Value::Bool(true));
    }
    let width = ctx.decimal_or(node, "text_width", Decimal::from_int(-1))?;
    let max_width = if width.is_zero() || width.is_negative() {
        None
    } else {
        Some(ctx.nm(width, "text_width")?)
    };
    out.slots.push(TextSlot {
        kind,
        pos,
        rot: angle,
        align: if ctx.instance_texts { INSTANCE_ALIGN } else { align },
        visible: !ctx.instance_texts,
        max_width,
        style: style.filter(|_| ctx.instance_texts),
        fallback: None,
        solenoid: None,
        interface: None,
        port_label: None,
        extra,
    });
    Ok(())
}

/// Legacy `input`.
///
/// # Errors
///
/// [`ItemError`] for a missing or unparsable coordinate or rotation.
pub fn input(node: Node<'_, '_>, ctx: &mut PrimCtx<'_>, out: &mut Parsed) -> Result<(), ItemError> {
    let pos = ctx.point(node, "x", "y")?;
    let angle = rotation(node, ctx)?;
    let tagg = node.attribute("tagg").unwrap_or("none");
    let kind = match tagg {
        "" | "none" => None,
        "label" => Some(SlotKind::Tag),
        "function" => Some(SlotKind::FunctionText),
        other => Some(user_prop(other)?),
    };
    let style = node.attribute("size").and_then(|s| size_style(node, s, ctx));
    let mut extra = Extra::new();
    if let Some(rotate) = node.attribute("rotate") {
        put(&mut extra, "qet.rotate", rotate);
    }
    let Some(kind) = kind else {
        if ctx.instance_texts {
            return Ok(());
        }
        out.graphics.push(Primitive::Text(TextPrim {
            pos,
            text: MlText::neutral(node.attribute("text").unwrap_or("")),
            style,
            align: Align::TopLeft,
            angle,
            extra,
        }));
        return Ok(());
    };
    if let Some(style) = &style {
        put(&mut extra, "qet.style", style.as_str());
    }
    out.slots.push(TextSlot {
        kind,
        pos,
        rot: angle,
        align: if ctx.instance_texts {
            INSTANCE_ALIGN
        } else {
            Align::TopLeft
        },
        visible: !ctx.instance_texts,
        max_width: None,
        style: style.filter(|_| ctx.instance_texts),
        fallback: None,
        solenoid: None,
        interface: None,
        port_label: None,
        extra,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use ew_interop_api::{Code, ReportEntry, Say};
    use ew_units::{Nm, Pt2};

    use super::*;

    type Parser = fn(Node<'_, '_>, &mut PrimCtx<'_>, &mut Parsed) -> Result<(), ItemError>;

    fn run(xml: &str, f: Parser) -> (Result<(), ItemError>, Parsed, Vec<ReportEntry>) {
        let doc = roxmltree::Document::parse(xml).unwrap();
        let mut ctx = PrimCtx::new("t.elmt", None, Decimal::ZERO, Decimal::ZERO);
        let mut out = Parsed::default();
        let r = f(doc.root_element(), &mut ctx, &mut out);
        (r, out, ctx.entries)
    }

    fn px(s: &str) -> Nm {
        Decimal::parse(s).unwrap().px_to_nm().unwrap()
    }

    fn s(v: &str) -> serde_json::Value {
        serde_json::Value::String(v.to_owned())
    }

    fn text_of(out: &Parsed) -> &TextPrim {
        assert_eq!(out.graphics.len(), 1);
        let Primitive::Text(t) = &out.graphics[0] else {
            panic!()
        };
        t
    }

    fn slot_of(out: &Parsed) -> &TextSlot {
        assert_eq!(out.slots.len(), 1);
        assert!(out.graphics.is_empty());
        &out.slots[0]
    }

    fn ident(v: &str) -> Ident {
        Ident::from_input(v).unwrap()
    }

    #[test]
    fn static_text_rotation_is_negated() {
        let (r, out, entries) = run(r#"<text x="10" y="-20" text="Hi" rotation="90"/>"#, static_text);
        r.unwrap();
        assert!(entries.is_empty());
        let t = text_of(&out);
        assert_eq!(t.angle, Angle2(-90_000));
        // QET's point is the baseline, and the text stands on it (doc 09 §4.8).
        assert_eq!(t.pos, Pt2::new(px("10"), px("-20")));
        assert_eq!(t.text, MlText::neutral("Hi"));
        assert_eq!(t.align, Align::BaselineLeft);
        assert_eq!(t.style, None);
        assert!(t.extra.is_empty());
        let (r, out, _) = run(r#"<text x="0" y="0"/>"#, static_text);
        r.unwrap();
        assert_eq!(text_of(&out).angle, Angle2(0));
        assert_eq!(text_of(&out).text, MlText::neutral(""));
        let (r, ..) = run(r#"<text x="0" y="0" rotation="zz"/>"#, static_text);
        assert!(r.is_err());
    }

    #[test]
    fn a_static_text_of_two_lines_keeps_its_first_baseline_on_qets_point_and_qets_line_spacing() {
        // 9 pt: 12 px, so a line spacing of Qt's ascent and descent in whole px, 11 + 3 = 14 px (3,704,167 nm), downward
        // in the text's frame; each line stands on its baseline.
        let font = r#"font="Sans Serif,9,-1,5,50,0,0,0,0,0""#;
        for (rotation, step) in [("0", (0, 3_704_167)), ("90", (-3_704_167, 0))] {
            let xml = format!(r#"<text x="10" y="20" rotation="{rotation}" {font} text="AB&#xa;CD"/>"#);
            let (r, out, _) = run(&xml, static_text);
            r.unwrap();
            let texts: Vec<&TextPrim> = out
                .graphics
                .iter()
                .filter_map(|g| match g {
                    Primitive::Text(t) => Some(t),
                    _ => None,
                })
                .collect();
            assert_eq!(texts.len(), 2, "rotation {rotation}");
            assert_eq!(texts[0].text, MlText::neutral("AB"));
            assert_eq!(texts[1].text, MlText::neutral("CD"));
            let first = Pt2::new(px("10"), px("20"));
            assert_eq!(texts[0].pos, first, "rotation {rotation}");
            assert_eq!(texts[0].align, Align::BaselineLeft);
            assert_eq!(
                texts[1].pos,
                Pt2::new(Nm(first.x.0 + step.0), Nm(first.y.0 + step.1)),
                "rotation {rotation}"
            );
        }
    }

    #[test]
    fn a_qet_font_prints_in_whole_pixels_of_qts_96_dpi() {
        let pt = |s: &str| Decimal::parse(s).unwrap();
        // Its em: the points' 4/3 px rounded to a whole px, halves up, at least 1.
        for (size, px) in [
            ("9", 12),
            ("7", 9),
            ("5", 7),
            ("6", 8),
            ("4", 5),
            ("7.5", 10),
            ("4.875", 7),
            ("0.1", 1),
            ("0", 0),
        ] {
            assert_eq!(qt_pixels(pt(size)), Some(px), "{size} pt");
            assert_eq!(em_of(pt(size)), Grid::QET_1PX.at(px), "{size} pt");
        }
        assert_eq!(qt_pixels(pt("-1")), None);
        // Its ascent and descent each rounded up to a whole px (Liberation Sans: 0.905 and 0.212 em), as the lines of
        // QET's texts stand in its print: 8 + 2 px at 8 px, 11 + 3 px at 12 px.
        let em = |px: i64| Grid::QET_1PX.at(px).unwrap();
        let nm = |px: i128| div_round_ties_even(px * 793_750, 3);
        for (px, ascent, line) in [(7, 7, 9), (8, 8, 10), (9, 9, 11), (12, 11, 14), (16, 15, 19)] {
            assert_eq!(qt_ascent(em(px)), nm(ascent), "{px} px");
            assert_eq!(qt_line(em(px)), nm(line), "{px} px");
        }
    }

    #[test]
    fn font_qt5_and_qt6_forms() {
        let font = |f: &str| {
            let xml = format!(r#"<text x="0" y="0" text="a" font="{f}"/>"#);
            let (r, out, _) = run(&xml, static_text);
            r.unwrap();
            text_of(&out).style.clone()
        };
        assert_eq!(font("Sans Serif,9,-1,5,50,0,0,0,0,0"), Some(ident("qet.9")));
        assert_eq!(
            font("Liberation Sans,-1,13,5,700,1,0,0,0,0,Bold Italic"),
            Some(ident("qet.9.75.b.i"))
        );
        assert_eq!(font("Arial,8,-1,5,75,0,0,0,0,0"), Some(ident("qet.8.b")));
        // The Qt 6 threshold is 600: weight 500 is not bold, 600 is.
        assert_eq!(
            font("Noto Sans,10,-1,5,500,0,0,0,0,0,Regular"),
            Some(ident("qet.10"))
        );
        assert_eq!(
            font("Noto Sans,10,-1,5,600,0,0,0,0,0,Regular"),
            Some(ident("qet.10.b"))
        );
        // Qt 5 weight 63 is bold, 62 is not.
        assert_eq!(font("Noto Sans,10,-1,5,63,0,0,0,0,0"), Some(ident("qet.10.b")));
        assert_eq!(font("Noto Sans,10,-1,5,62,0,0,0,0,0"), Some(ident("qet.10")));
    }

    #[test]
    fn qt5_and_qt6_font_forms_with_and_without_style_names() {
        let bold = |f: &str| parse_qt_font(f).unwrap().bold;
        // Qt 5: 10 fields, or 11 with a style name.
        assert!(bold("Arial,8,-1,5,75,0,0,0,0,0"));
        assert!(!bold("Arial,8,-1,5,50,0,0,0,0,0"));
        assert!(bold("Arial,8,-1,5,75,0,0,0,0,0,Bold"));
        assert!(!bold("Arial,8,-1,5,50,0,0,0,0,0,Regular"));
        // Qt 6: 16 fields, 17 with a style name.
        assert!(bold("Arial,8,-1,5,700,0,0,0,0,0,0,0,0,0,0,1"));
        assert!(!bold("Arial,8,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"));
        assert!(bold("Arial,8,-1,5,700,0,0,0,0,0,0,0,0,0,0,1,Bold"));
        // A weight above 99 is Qt 6 whatever the field count.
        assert!(!bold("Arial,8,-1,5,500,0,0,0,0,0,Regular"));
        assert!(bold("Arial,8,-1,5,600,0,0,0,0,0,Regular"));
    }

    #[test]
    fn font_point_size_is_bounded() {
        let font = |size: &str| parse_qt_font(&format!("Arial,{size},-1,5,50,0,0,0,0,0"));
        for bad in ["1e6", "1001", "9.1234567"] {
            assert!(font(bad).is_none(), "{bad}");
        }
        for good in ["1000", "9.123456"] {
            assert!(font(good).is_some(), "{good}");
        }
    }

    #[test]
    fn parse_qt_font_details() {
        let f = parse_qt_font("Tahoma,-1,13,5,50,1,0,0,0,0").unwrap();
        assert_eq!(f.family, "Tahoma");
        assert_eq!(f.point_size.to_plain_string(), "9.75");
        assert!(!f.bold && f.italic);
        assert!(parse_qt_font("Tahoma,9,-1,5,50").is_none());
        assert!(parse_qt_font("Tahoma,0,-1,5,50,0,0,0,0,0").is_none());
        assert!(parse_qt_font("Tahoma,-3,-1,5,50,0,0,0,0,0").is_none());
        assert!(parse_qt_font("Tahoma,x,-1,5,50,0,0,0,0,0").is_none());
        assert!(parse_qt_font("Tahoma,9,-1,5,heavy,0,0,0,0,0").is_none());
        assert!(parse_qt_font("Tahoma,-1,-1,5,50,0,0,0,0,0").is_none());
        assert_eq!(style_key(Decimal::from_int(12), false, true), "qet.12.i");
    }

    #[test]
    fn family_substitution_reported_once_per_family() {
        let doc = roxmltree::Document::parse(
            r#"<description>
                <text x="0" y="0" text="a" font="Arial,8,-1,5,50,0,0,0,0,0"/>
                <text x="0" y="0" text="b" font="Arial,10,-1,5,50,0,0,0,0,0"/>
                <text x="0" y="0" text="c" font="Noto Sans,10,-1,5,50,0,0,0,0,0"/>
                <text x="0" y="0" text="d" font="Comic Sans,10,-1,5,50,0,0,0,0,0"/>
                <text x="0" y="0" text="e" font="Comic Sans,12,-1,5,50,0,0,0,0,0"/>
            </description>"#,
        )
        .unwrap();
        let mut ctx = PrimCtx::new("t.elmt", None, Decimal::ZERO, Decimal::ZERO);
        let mut out = Parsed::default();
        super::super::parse_description(doc.root_element(), &mut ctx, &mut out);
        assert_eq!(out.graphics.len(), 5);
        let msgs: Vec<_> = ctx.entries.iter().map(|e| (e.code, e.say.clone())).collect();
        assert_eq!(
            msgs,
            vec![
                (
                    Code::FONT_SUBSTITUTED,
                    Say::from(QetSay::FontSubstituted {
                        family: ew_interop_api::Datum::from_file("Arial"),
                        by: ew_interop_api::Datum::from_file("Noto Sans")
                    })
                ),
                (
                    Code::FONT_SUBSTITUTED,
                    Say::from(QetSay::FontSubstitutedNoTable {
                        family: ew_interop_api::Datum::from_file("Comic Sans"),
                        by: ew_interop_api::Datum::from_file("Noto Sans")
                    })
                ),
            ]
        );
        assert!(ctx.entries.iter().all(|e| e.severity == Severity::Info));
    }

    #[test]
    fn unparsable_font_is_reported_and_style_none() {
        let (r, out, entries) = run(r#"<text x="0" y="0" text="a" font="garbage"/>"#, static_text);
        r.unwrap();
        assert_eq!(text_of(&out).style, None);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].code, Code::DROPPED_BY_DESIGN);
        assert_eq!(
            entries[0].say,
            Say::from(QetSay::FontNotUnderstood {
                value: ew_interop_api::Datum::from_file("garbage")
            })
        );
        assert_eq!(text_of(&out).extra["qet.font"], s("garbage"));
    }

    #[test]
    fn legacy_size_style() {
        let (r, out, entries) = run(r#"<text x="0" y="0" text="a" size="9"/>"#, static_text);
        r.unwrap();
        assert!(entries.is_empty());
        assert_eq!(text_of(&out).style, Some(ident("qet.9")));
        let (r, out, entries) = run(r#"<text x="0" y="0" text="a" size="-2"/>"#, static_text);
        r.unwrap();
        assert_eq!(text_of(&out).style, None);
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn text_colour_reported_and_kept() {
        let (r, out, entries) = run(r#"<text x="0" y="0" text="a" color="red"/>"#, static_text);
        r.unwrap();
        assert_eq!(text_of(&out).extra["qet.color"], s("red"));
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].say,
            Say::from(QetSay::TextColourDropped {
                value: ew_interop_api::Datum::from_file("red")
            })
        );
        let (r, out, entries) = run(r#"<text x="0" y="0" text="a" color="black"/>"#, static_text);
        r.unwrap();
        assert!(entries.is_empty());
        assert!(out.graphics.len() == 1 && text_of(&out).extra.is_empty());
    }

    #[test]
    fn dynamic_element_info_label() {
        let xml = r#"<dynamic_text x="5" y="-5" rotation="270" text_from="ElementInfo" text_width="40"
            font="Sans Serif,9,-1,5,50,0,0,0,0,0" uuid="{u-1}" frame="true" Halignment="AlignHCenter" Valignment="AlignBottom">
            <text></text><info_name>label</info_name></dynamic_text>"#;
        let (r, out, entries) = run(xml, dynamic_text);
        r.unwrap();
        assert_eq!(entries.len(), 1); // Sans Serif substituted
        let sl = slot_of(&out);
        assert_eq!(sl.kind, SlotKind::Tag);
        assert_eq!(sl.pos, Pt2::new(px("5"), px("-5")));
        assert_eq!(sl.rot, Angle2(-270_000));
        assert_eq!(sl.align, Align::BottomCentre);
        assert!(sl.visible);
        assert_eq!(sl.max_width, Some(px("40")));
        assert_eq!(sl.extra["qet.uuid"], s("{u-1}"));
        assert_eq!(sl.extra["qet.info_name"], s("label"));
        assert_eq!(sl.extra["qet.style"], s("qet.9"));
        assert_eq!(sl.extra["qet.font"], s("Sans Serif,9,-1,5,50,0,0,0,0,0"));
        assert_eq!(sl.extra["qet.frame"], serde_json::Value::Bool(true));
    }

    #[test]
    fn dynamic_text_width_minus_one_is_none() {
        let xml = r#"<dynamic_text x="0" y="0" text_from="ElementInfo" text_width="-1"><info_name>function</info_name></dynamic_text>"#;
        let (r, out, entries) = run(xml, dynamic_text);
        r.unwrap();
        assert!(entries.is_empty());
        let sl = slot_of(&out);
        assert_eq!(sl.max_width, None);
        assert_eq!(sl.kind, SlotKind::FunctionText);
        assert_eq!(sl.align, Align::TopLeft);
        assert!(!sl.extra.contains_key("qet.frame"));
    }

    #[test]
    fn alignment_table_and_unknown_alignment() {
        let want = [
            ("AlignLeft", "AlignTop", Align::TopLeft),
            ("AlignHCenter", "AlignTop", Align::TopCentre),
            ("AlignRight", "AlignTop", Align::TopRight),
            ("AlignLeft", "AlignVCenter", Align::MiddleLeft),
            ("AlignHCenter", "AlignVCenter", Align::Centre),
            ("AlignRight", "AlignVCenter", Align::MiddleRight),
            ("AlignLeft", "AlignBottom", Align::BottomLeft),
            ("AlignHCenter", "AlignBottom", Align::BottomCentre),
            ("AlignRight", "AlignBottom", Align::BottomRight),
        ];
        for (h, v, a) in want {
            let xml = format!(
                r#"<dynamic_text x="0" y="0" Halignment="{h}" Valignment="{v}"><text>t</text></dynamic_text>"#
            );
            let (r, out, entries) = run(&xml, dynamic_text);
            r.unwrap();
            assert!(entries.is_empty());
            assert_eq!(text_of(&out).align, a, "{h} {v}");
        }
        let xml = r#"<dynamic_text x="0" y="0" Halignment="AlignJustify" Valignment="AlignBottom"><text>t</text></dynamic_text>"#;
        let (r, out, entries) = run(xml, dynamic_text);
        r.unwrap();
        assert_eq!(text_of(&out).align, Align::BottomLeft);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].code, Code::DROPPED_BY_DESIGN);
    }

    #[test]
    fn dynamic_composite_text() {
        let xml = r#"<dynamic_text x="0" y="0" text_from="CompositeText"><composite_text>%{label} %{comment}</composite_text></dynamic_text>"#;
        let (r, out, _) = run(xml, dynamic_text);
        r.unwrap();
        let sl = slot_of(&out);
        assert_eq!(sl.kind, SlotKind::UserProp(ident("qet.composite")));
        assert_eq!(sl.extra["qet.format"], s("%{label} %{comment}"));
    }

    #[test]
    fn dynamic_user_text_is_static_text() {
        let xml = r#"<dynamic_text x="1" y="2" uuid="{x}" font="Noto Sans,12,-1,5,50,1,0,0,0,0" Valignment="AlignVCenter">
            <text>Hello</text></dynamic_text>"#;
        let (r, out, entries) = run(xml, dynamic_text);
        r.unwrap();
        assert!(entries.is_empty()); // Noto Sans is the bundled family
        assert!(out.slots.is_empty());
        let t = text_of(&out);
        assert_eq!(t.text, MlText::neutral("Hello"));
        assert_eq!(t.align, Align::MiddleLeft);
        assert_eq!(t.style, Some(ident("qet.12.i")));
        assert_eq!(t.extra["qet.uuid"], s("{x}"));
        assert_eq!(t.extra["qet.font"], s("Noto Sans,12,-1,5,50,1,0,0,0,0"));
        // No <text> child: empty text.
        let (r, out, _) = run(r#"<dynamic_text x="1" y="2"/>"#, dynamic_text);
        r.unwrap();
        assert_eq!(text_of(&out).text, MlText::neutral(""));
    }

    #[test]
    fn dynamic_unknown_text_from_is_item_error() {
        let (r, out, _) = run(r#"<dynamic_text x="0" y="0" text_from="Magic"/>"#, dynamic_text);
        assert_eq!(
            r.unwrap_err().0,
            QetSay::ItemTextFromBad {
                value: ew_interop_api::Datum::from_file("Magic")
            }
        );
        assert!(out.graphics.is_empty() && out.slots.is_empty());
    }

    #[test]
    fn info_name_table() {
        let want = [
            ("label", SlotKind::Tag),
            ("function", SlotKind::FunctionText),
            ("manufacturer", SlotKind::Manufacturer),
            ("manufacturer_reference", SlotKind::PartNumber),
            ("designation", SlotKind::TypeDesignation),
            ("comment", SlotKind::UserProp(ident("qet.comment"))),
        ];
        for (n, k) in want {
            assert_eq!(slot_kind_for_info(n), Ok(k), "{n}");
        }
        assert!(slot_kind_for_info("").is_err());
        assert!(slot_kind_for_info("a\nb").is_err());
    }

    #[test]
    fn legacy_input_tagg() {
        let input_xml = |tagg: &str| {
            format!(r#"<input x="3" y="4" text="T" size="9" tagg="{tagg}" rotation="45" rotate="true"/>"#)
        };
        let (r, out, _) = run(&input_xml("label"), input);
        r.unwrap();
        let sl = slot_of(&out);
        assert_eq!(sl.kind, SlotKind::Tag);
        assert_eq!(sl.pos, Pt2::new(px("3"), px("4")));
        assert_eq!(sl.rot, Angle2(-45_000));
        assert_eq!(sl.align, Align::TopLeft);
        assert!(sl.visible);
        assert_eq!(sl.max_width, None);
        assert_eq!(sl.extra["qet.style"], s("qet.9"));
        assert_eq!(sl.extra["qet.rotate"], s("true"));

        let (r, out, _) = run(&input_xml("function"), input);
        r.unwrap();
        assert_eq!(slot_of(&out).kind, SlotKind::FunctionText);

        for tagg in ["none", ""] {
            let (r, out, _) = run(&input_xml(tagg), input);
            r.unwrap();
            assert!(out.slots.is_empty());
            let t = text_of(&out);
            assert_eq!(t.text, MlText::neutral("T"));
            assert_eq!(t.align, Align::TopLeft);
            assert_eq!(t.style, Some(ident("qet.9")));
            assert_eq!(t.angle, Angle2(-45_000));
            assert_eq!(t.extra["qet.rotate"], s("true"));
        }
        let (r, out, _) = run(r#"<input x="0" y="0" text="T"/>"#, input);
        r.unwrap();
        assert_eq!(text_of(&out).angle, Angle2(0));

        let (r, out, _) = run(&input_xml("comment"), input);
        r.unwrap();
        assert_eq!(slot_of(&out).kind, SlotKind::UserProp(ident("qet.comment")));
    }

    #[test]
    fn size_style_reports_bad_size() {
        let doc = roxmltree::Document::parse(r#"<input/>"#).unwrap();
        let mut ctx = PrimCtx::new("t.elmt", None, Decimal::ZERO, Decimal::ZERO);
        assert_eq!(size_style(doc.root_element(), "x", &mut ctx), None);
        assert_eq!(ctx.entries.len(), 1);
        assert_eq!(
            size_style(doc.root_element(), "12", &mut ctx),
            Some(ident("qet.12"))
        );
        assert_eq!(ctx.entries.len(), 1);
    }
}
