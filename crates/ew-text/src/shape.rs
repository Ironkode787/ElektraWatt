// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shaping: a string and a [`TextStyle`] to a [`ShapedRun`] in integer nanometres.

use std::ops::Range;
use std::sync::Arc;

use ew_dl::{Brush, FontKey, Glyph, ShapedRun, Transform};
use ew_units::{Nm, Pt2, Rect, arith};
use parley::{
    Alignment, AlignmentOptions, FontFamily, FontStyle, FontWeight, Layout, LineHeight, PositionedLayoutItem,
    StyleProperty,
};
use skrifa::MetadataProvider;

use crate::fonts::{Family, FontSet, Weight, engine_family};

/// What a text is shaped with: a family role, the em height and the face.
///
/// `size` is the **em height in nm** (the font size), in the page's coordinates; a text style table maps
/// style keys to it ([`TextStyleTable`](crate::TextStyleTable)).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TextStyle {
    /// Family role.
    pub family: Family,
    /// Em height in nm.
    pub size: Nm,
    /// Weight.
    pub weight: Weight,
    /// Italic.
    pub italic: bool,
}

impl TextStyle {
    /// A regular upright style of the default family.
    pub const fn regular(size: Nm) -> TextStyle {
        TextStyle {
            family: Family::Default,
            size,
            weight: Weight::Regular,
            italic: false,
        }
    }

    /// This style at another size.
    pub const fn with_size(self, size: Nm) -> TextStyle {
        TextStyle { size, ..self }
    }
}

/// One line of a shaped text.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct LineSpan {
    /// The line's glyphs in [`ShapedRun::glyphs`].
    pub glyphs: Range<usize>,
    /// The line's byte range in the source text.
    pub text: Range<usize>,
    /// The line's advance (pen travel, trailing spaces included), nm.
    pub advance: Nm,
    /// The line's baseline in run space (0 for the first line, y down).
    pub baseline: Nm,
}

/// A stretch of glyphs of one line that one face drew: the style's own face or the symbol fallback.
///
/// The spans of a [`Shaped`] partition [`ShapedRun::glyphs`] in order, and no span crosses a line. A text
/// without fallback glyphs has one span per line, all with the style's face.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct FaceSpan {
    /// The face that drew these glyphs.
    pub font: FontKey,
    /// The glyphs, as an index range of [`ShapedRun::glyphs`].
    pub glyphs: Range<usize>,
    /// The source text they stand for, as a byte range of [`ShapedRun::text`].
    pub text: Range<usize>,
}

/// The result of [`FontSet::shape`].
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Shaped {
    /// The glyphs, at origin `(0, 0)` with the identity transform and a black brush; callers place and
    /// colour a copy. Positions are in run space: nm, y down, first baseline at y = 0.
    pub run: Arc<ShapedRun>,
    /// The lines (one unless `max_width` broke the text or it contains line breaks).
    pub lines: Vec<LineSpan>,
    /// Which face drew which glyphs. [`ShapedRun::font`] is the style's face; glyphs the face lacks come
    /// from the symbol fallback and show up here with that face's key. A writer or renderer that draws
    /// `run` must draw each span with its own font.
    pub faces: Vec<FaceSpan>,
    /// The characters neither the selected face nor the symbol fallback has a glyph for, in
    /// first-occurrence order, each once (FR-OUT-027). They are drawn as the selected face's `.notdef`
    /// glyph.
    pub missing: Vec<char>,
    /// For each glyph of [`ShapedRun::glyphs`], in the same order, the byte offset in the source text where the
    /// cluster it belongs to starts (the shaper's grapheme cluster: a ligature's glyph belongs to its first character,
    /// a combining sequence's glyphs to its base). In a left-to-right line the offsets do not decrease along the line;
    /// in a right-to-left run they decrease. A text span's glyphs are those whose cluster starts inside it.
    pub clusters: Vec<usize>,
}

impl Shaped {
    /// The widest line's advance.
    pub fn advance(&self) -> Nm {
        self.lines.iter().map(|l| l.advance).max().unwrap_or(Nm::ZERO)
    }
}

impl FontSet {
    /// Shapes `text` in `style`, breaking lines greedily at `max_width` if given.
    ///
    /// Deterministic: the same font bytes, text, style and width give the same glyph ids and positions on
    /// every platform (see the crate documentation for the exact numeric pipeline). There is no cache
    /// here; memoisation belongs to the `shaped_text` query of `ew-memo`.
    ///
    /// A text without line breaks and without `max_width` gives one line; `\n` always breaks. A
    /// `max_width` narrower than a single word lets that word overflow (parley never breaks inside a word
    /// unless no other opportunity exists).
    pub fn shape(&self, text: &str, style: &TextStyle, max_width: Option<Nm>) -> Shaped {
        let face = self.select(style.family, style.weight, style.italic);
        let m = face.info.metrics;
        let upem = m.units_per_em;
        let size = style.size.0.max(0);
        let to_nm = |v: f32| Nm(units_to_nm(v, size, upem));
        // Shaping happens at a font size equal to the units per em, so parley's scale factor is exactly 1
        // and every position is a whole number of font units (see the crate documentation).
        let max_units = max_width.map(|w| nm_to_units_floor(w, size, upem));

        let mut engine = self.engine.lock().unwrap_or_else(|e| e.into_inner());
        let engine = &mut *engine;
        let mut builder = engine.layout.ranged_builder(&mut engine.fonts, text, 1.0, false);
        builder.push_default(StyleProperty::FontFamily(FontFamily::named(engine_family(
            face.info.family,
        ))));
        builder.push_default(StyleProperty::FontSize(f32::from(upem)));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(f32::from(
            face.info.weight.value(),
        ))));
        builder.push_default(StyleProperty::FontStyle(if face.info.italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        }));
        builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(
            m.line_pitch() as f32
        )));
        let mut layout: Layout<()> = builder.build(text);
        layout.break_all_lines(max_units);
        layout.align(Alignment::Start, AlignmentOptions::default());

        let mut glyphs = Vec::new();
        let mut clusters: Vec<usize> = Vec::new();
        let mut spans: Vec<FaceSpan> = Vec::new();
        let mut lines = Vec::new();
        let mut first_baseline: Option<f32> = None;
        for line in layout.lines() {
            let baseline = line.metrics().baseline;
            let base0 = *first_baseline.get_or_insert(baseline);
            let start = glyphs.len();
            let first_span = spans.len();
            let mut end_units = 0f32;
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let drawn_by = self.face_of(run.run().font()).unwrap_or(face).info.key;
                let run_start = glyphs.len();
                for g in run.positioned_glyphs() {
                    glyphs.push(Glyph {
                        id: g.id,
                        x: to_nm(g.x),
                        y: to_nm(g.y - base0),
                    });
                    end_units = end_units.max(g.x + g.advance);
                }
                end_units = end_units.max(run.offset() + run.advance());
                if glyphs.len() > run_start {
                    // Runs of one face that follow each other (a line split into several runs) merge.
                    let text = run.run().text_range();
                    match spans[first_span..].last_mut() {
                        Some(last) if last.font == drawn_by => {
                            last.glyphs.end = glyphs.len();
                            last.text.end = text.end.max(last.text.end);
                        }
                        _ => spans.push(FaceSpan {
                            font: drawn_by,
                            glyphs: run_start..glyphs.len(),
                            text,
                        }),
                    }
                }
            }
            // The cluster of each glyph: the line's runs and each run's clusters in visual order give the glyphs in
            // the order the items placed them (a cluster's glyphs belong to its first character).
            let line_end = line.text_range().end;
            let owners = line.runs().flat_map(|r| {
                r.visual_clusters().flat_map(|c| {
                    let at = c.text_range().start;
                    c.glyphs().map(move |_| at)
                })
            });
            clusters.extend(
                owners
                    .chain(std::iter::repeat(line_end))
                    .take(glyphs.len() - start),
            );
            lines.push(LineSpan {
                glyphs: start..glyphs.len(),
                text: line.text_range(),
                advance: to_nm(end_units),
                baseline: to_nm(baseline - base0),
            });
        }
        if lines.is_empty() {
            lines.push(LineSpan {
                glyphs: 0..0,
                text: 0..text.len(),
                advance: Nm::ZERO,
                baseline: Nm::ZERO,
            });
        }
        let ascent = Nm(units_to_nm(m.ascent as f32, size, upem));
        let descent = Nm(units_to_nm(m.descent as f32, size, upem));
        let last = lines.last().map_or(Nm::ZERO, |l| l.baseline);
        let width = lines.iter().map(|l| l.advance).max().unwrap_or(Nm::ZERO);
        let layout_box =
            Rect::from_points(Pt2::new(Nm::ZERO, Nm(-ascent.0)), Pt2::new(width, last + descent));
        let run = ShapedRun {
            font: face.info.key,
            size: Nm(size),
            origin: Pt2::ORIGIN,
            transform: Transform::IDENTITY,
            glyphs,
            text: text.to_owned(),
            brush: Brush::BLACK,
            layout_box,
        };
        let missing = self.missing_chars(text, &spans);
        Shaped {
            run: Arc::new(run),
            lines,
            faces: spans,
            missing,
            clusters,
        }
    }

    /// The vertical metrics of the face `style` selects, in nm at `style.size`: (ascent, descent, cap
    /// height, line pitch), each positive.
    pub fn vertical_metrics(&self, style: &TextStyle) -> VerticalMetrics {
        let m = self.select(style.family, style.weight, style.italic).info.metrics;
        let size = style.size.0.max(0);
        let n = |u: i32| Nm(units_to_nm(u as f32, size, m.units_per_em));
        VerticalMetrics {
            ascent: n(m.ascent),
            descent: n(m.descent),
            cap_height: n(m.cap_height),
            line_pitch: n(m.line_pitch()),
        }
    }

    /// Upper bounds of the advances [`shape`](FontSet::shape) gives texts in `style` on one line, without shaping
    /// them ([`AdvanceBounds::units`]).
    pub fn advance_bounds(&self, style: &TextStyle) -> AdvanceBounds<'_> {
        let face = self.select(style.family, style.weight, style.italic);
        let faces: Vec<_> = std::iter::once(face)
            .chain(self.fallback_faces())
            .map(|f| {
                let font = f.font_ref();
                let metrics = font.glyph_metrics(
                    skrifa::instance::Size::unscaled(),
                    skrifa::instance::LocationRef::default(),
                );
                (font.charmap(), metrics, f.info.metrics.units_per_em)
            })
            .collect();
        let notdef = faces[0].1.advance_width(skrifa::GlyphId::NOTDEF).unwrap_or(0.0);
        AdvanceBounds {
            faces,
            bundled: std::ptr::eq(self, crate::bundled()),
            upem: face.info.metrics.units_per_em,
            notdef,
            chars: std::collections::BTreeMap::new(),
        }
    }
}

/// The vertical metrics of a style in nm ([`FontSet::vertical_metrics`]).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct VerticalMetrics {
    /// Ascent above the baseline.
    pub ascent: Nm,
    /// Descent below the baseline.
    pub descent: Nm,
    /// Cap height.
    pub cap_height: Nm,
    /// Baseline-to-baseline distance of wrapped lines.
    pub line_pitch: Nm,
}

/// Code points with the Unicode `Default_Ignorable_Code_Point` property (UAX #44,
/// `DerivedCoreProperties.txt`) that a text stack renders invisibly: soft hyphen, joiners and marks,
/// variation selectors, bidi controls, the byte order mark and similar. A face needs no glyph for them, so
/// lacking one is not a missing glyph for [`Shaped::missing`]. This is a small explicit list of the ranges
/// below, not the full property; no Unicode data crate is involved.
const DEFAULT_IGNORABLE: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x034F, 0x034F),
    (0x061C, 0x061C),
    (0x115F, 0x1160),
    (0x17B4, 0x17B5),
    (0x180B, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x206F),
    (0x3164, 0x3164),
    (0xFE00, 0xFE0F),
    (0xFEFF, 0xFEFF),
    (0xFFA0, 0xFFA0),
    (0xE0100, 0xE01EF),
];

fn is_default_ignorable(ch: char) -> bool {
    let c = u32::from(ch);
    DEFAULT_IGNORABLE.iter().any(|&(lo, hi)| (lo..=hi).contains(&c))
}

/// Characters that end a line instead of becoming a glyph (the mandatory breaks of the line breaker).
fn is_line_break(ch: char) -> bool {
    matches!(
        ch,
        '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

impl FontSet {
    /// The characters of `text` that were drawn as the `.notdef` glyph (id 0, a visible box), first
    /// occurrence order, each once, derived from what was shaped: a character is missing when the face that
    /// drew its stretch of text ([`FaceSpan`]) has no glyph for it. A character the symbol fallback drew is
    /// not missing; a character in a script without a fallback (the fallback serves Latin, Greek and
    /// Cyrillic text only) is drawn by the style's face and is missing there even if the fallback face
    /// maps it. This includes control characters such as tabs, which are shaped to `.notdef` like any other
    /// unmapped character. Not reported: line breaks (they end a line and produce no glyph) and
    /// default-ignorable code points ([`DEFAULT_IGNORABLE`]), which render invisibly.
    fn missing_chars(&self, text: &str, spans: &[FaceSpan]) -> Vec<char> {
        let mut out: Vec<char> = Vec::new();
        for span in spans {
            let Some(face) = self.faces.iter().find(|f| f.info.key == span.font) else {
                continue;
            };
            let font = face.font_ref();
            let charmap = font.charmap();
            for ch in text.get(span.text.clone()).unwrap_or_default().chars() {
                if charmap.map(ch).is_none()
                    && !is_line_break(ch)
                    && !is_default_ignorable(ch)
                    && !out.contains(&ch)
                {
                    out.push(ch);
                }
            }
        }
        out
    }
}

/// `v` font units at em height `size_nm` in nm, for a face with `upem` units per em:
/// `round(v × size_nm / upem)` with exact ties **toward zero**.
///
/// The `f32` is decomposed into its exact binary value `m × 2^e` and the product and quotient are formed in
/// `i128`, so no floating-point rounding occurs at all: the result depends only on the bits of `v`.
/// Non-finite values give 0.
pub fn units_to_nm(v: f32, size_nm: i64, upem: u16) -> i64 {
    if !v.is_finite() || v == 0.0 || upem == 0 {
        return 0;
    }
    let bits = v.to_bits();
    let negative = bits >> 31 == 1;
    let biased = ((bits >> 23) & 0xff) as i32;
    let frac = i128::from(bits & 0x7f_ffff);
    let (mantissa, exp) = if biased == 0 {
        (frac, -149)
    } else {
        (frac | 0x80_0000, biased - 150)
    };
    let mut num = mantissa * i128::from(size_nm);
    let mut den = i128::from(upem);
    if exp >= 0 {
        // |v| ≥ 2^23 font units: far beyond any text; saturate rather than overflow.
        num = num.checked_shl(exp as u32).unwrap_or(i128::MAX / 4);
    } else {
        let s = (-exp) as u32;
        if s > 64 {
            return 0; // |v| < 2^-40 font units: below 1 nm for any em height below 2^40 nm.
        }
        den <<= s;
    }
    let q = arith::div_round_ties_toward_zero(num, den);
    let q = if negative { -q } else { q };
    i64::try_from(q).unwrap_or(if q < 0 { i64::MIN } else { i64::MAX })
}

/// The largest whole number of font units not exceeding `w` nm at em height `size_nm`, as `f32` (exact:
/// widths are far below 2^24 units). A non-positive size gives 0.
fn nm_to_units_floor(w: Nm, size_nm: i64, upem: u16) -> f32 {
    if size_nm <= 0 {
        return 0.0;
    }
    let u = (i128::from(w.0.max(0)) * i128::from(upem)).div_euclid(i128::from(size_nm));
    u.min(1 << 24) as f32
}

/// Upper bounds of the advances [`FontSet::shape`] gives texts in one style ([`FontSet::advance_bounds`]): a table reads
/// them to know without shaping that a cell fits its column (`ew_scene::table`).
pub struct AdvanceBounds<'f> {
    faces: Vec<(
        skrifa::charmap::Charmap<'f>,
        skrifa::metrics::GlyphMetrics<'f>,
        u16,
    )>,
    /// Whether the set is the bundled one, whose kerning the bound is checked against.
    bundled: bool,
    upem: u16,
    notdef: f32,
    /// Each character's nominal advance, looked up once.
    chars: std::collections::BTreeMap<char, f32>,
}

impl AdvanceBounds<'_> {
    /// The units per em of the style's face: [`units_to_nm`] of a bound at a size of the style gives it in nm.
    pub fn units_per_em(&self) -> u16 {
        self.upem
    }

    /// An upper bound, in the face's font units, of the advance of `text` on one line: each character's nominal advance
    /// in the face that draws it (the style's face, else the first symbol fallback face that has it, else the style
    /// face's `.notdef`), and a sixteenth of an em more for each character for kerning (the bundled faces kern a pair
    /// by at most 0.06 em more than nominal, "¿J"). `None` for a text with a character outside [`bounded_chars`], and
    /// for every text of a set other than the bundled one (a project's typeface may kern more).
    pub fn units(&mut self, text: &str) -> Option<i64> {
        if !self.bundled {
            return None;
        }
        let upem = f32::from(self.upem);
        let mut units = 0f32;
        for c in text.chars() {
            if !is_bounded(c) {
                return None;
            }
            let adv = match self.chars.get(&c) {
                Some(a) => *a,
                None => {
                    let a = self
                        .faces
                        .iter()
                        .find_map(|(charmap, metrics, face_upem)| {
                            let glyph = charmap.map(c)?;
                            Some(metrics.advance_width(glyph)? * upem / f32::from(*face_upem))
                        })
                        .unwrap_or(self.notdef)
                        .max(0.0);
                    self.chars.insert(c, a);
                    a
                }
            };
            units += adv + upem / 16.0;
        }
        // Whole units: the sum of a text's characters stays far below 2^24.
        #[allow(clippy::cast_possible_truncation)]
        Some(units.ceil() as i64)
    }
}

/// The characters [`AdvanceBounds::units`] bounds, as ranges of code points: the printable ASCII and Latin-1
/// characters, the dashes, quotes, bullets and ellipsis of U+2010 to U+2027, U+2030 to U+203A, the euro sign, four
/// arrows and the operators −, √, ∞, ≈, ≠, ≤ and ≥; a text with any other is shaped to be measured.
const BOUNDED: [(u32, u32); 12] = [
    (0x20, 0x7E),
    (0xA0, 0xFF),
    (0x2010, 0x2027),
    (0x2030, 0x203A),
    (0x20AC, 0x20AC),
    (0x2190, 0x2193),
    (0x2212, 0x2212),
    (0x221A, 0x221A),
    (0x221E, 0x221E),
    (0x2248, 0x2248),
    (0x2260, 0x2260),
    (0x2264, 0x2265),
];

/// The characters [`AdvanceBounds::units`] bounds (`BOUNDED`).
pub fn bounded_chars() -> impl Iterator<Item = char> {
    BOUNDED
        .into_iter()
        .flat_map(|(a, b)| a..=b)
        .filter_map(char::from_u32)
}

/// Whether `c` is one of [`bounded_chars`].
fn is_bounded(c: char) -> bool {
    let u = u32::from(c);
    BOUNDED.iter().any(|(a, b)| (*a..=*b).contains(&u))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_to_nm_is_exact() {
        // 1000 units at a 3.175 mm em with upem 1000 → 3.175 mm.
        assert_eq!(units_to_nm(1000.0, 3_175_000, 1000), 3_175_000);
        assert_eq!(units_to_nm(-1000.0, 3_175_000, 1000), -3_175_000);
        // 1 unit at 1 nm per 2 units: 0.5 nm, a tie, goes toward zero.
        assert_eq!(units_to_nm(1.0, 1, 2), 0);
        assert_eq!(units_to_nm(3.0, 1, 2), 1);
        assert_eq!(units_to_nm(-3.0, 1, 2), -1);
        // Fractions are exact: 0.5 units × 3 nm / 1 = 1.5 nm → 1.
        assert_eq!(units_to_nm(0.5, 3, 1), 1);
        assert_eq!(units_to_nm(0.75, 4, 1), 3);
        assert_eq!(units_to_nm(f32::NAN, 4, 1), 0);
        assert_eq!(units_to_nm(1e-30, 4, 1), 0);
    }

    #[test]
    fn floor_units() {
        assert_eq!(nm_to_units_floor(Nm(3_175_000), 3_175_000, 1000), 1000.0);
        assert_eq!(nm_to_units_floor(Nm(3_174_999), 3_175_000, 1000), 999.0);
        assert_eq!(nm_to_units_floor(Nm(-5), 3_175_000, 1000), 0.0);
    }
}
