// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The page's drawing area ([`drawing_area`]) and the one rule of what a tool puts down in it (doc 06 window edges,
//! item 2): what one click places, a pasted block and a macro stand inside the area with their whole outline, moved
//! in by whole grid steps ([`fit_in_area`], [`fit_on_page`]), or are refused with their size where they are larger than
//! the area; a tool whose click takes what lies under it (an interruption point, a potential's mark) is refused in words
//! instead ([`outside_words`]). A free text and a black box's pin are left out: a text may stand in the frame's bands, a
//! pin stands on its box, already inside.

use super::ToolOutput;
use super::wire::PageGridMap;
use crate::canvas::CanvasPage;
use crate::key;

/// The page's drawing area in page nm: from the first to the last cell of the frame grid (found by stepping from the
/// sheet's edges along its middle lines, a quarter of a cell at a time); `None` without a frame grid.
pub fn drawing_area(page: &CanvasPage) -> Option<[i64; 4]> {
    let cells = page.cells.as_ref()?;
    let (w, h) = page.sheet;
    let mid = (w / 2, h / 2);
    let (cw, ch) = cells.pitch_nm();
    let (sx, sy) = ((cw / 4).max(1), (ch / 4).max(1));
    let probe = |mut p: (i64, i64), step: (i64, i64)| -> Option<[i64; 4]> {
        while (0..=w).contains(&p.0) && (0..=h).contains(&p.1) {
            if let Some(c) = cells.cell_at(p) {
                return cells.cell_rect(&c);
            }
            p = (p.0 + step.0, p.1 + step.1);
        }
        None
    };
    let left = probe((0, mid.1), (sx, 0))?[0];
    let right = probe((w, mid.1), (-sx, 0))?[2];
    let top = probe((mid.0, 0), (0, sy))?[1];
    let bottom = probe((mid.0, h), (0, -sy))?[3];
    let a = page.snapper.sheet_to_page((left, top));
    let b = page.snapper.sheet_to_page((right, bottom));
    Some([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)])
}

/// `pos` moved by whole grid steps so that the outline `outline` (points relative to `pos`) at it stands inside the
/// frame's drawing area `area` (page nm, [`drawing_area`]); unmoved on a page without a frame grid. `Err` with the
/// outline's and the area's width and height (nm) when the outline is wider or higher than the area.
pub(super) fn fit_in_area(
    area: Option<[i64; 4]>,
    grid: PageGridMap,
    pos: (i64, i64),
    outline: &[(i64, i64)],
) -> Result<(i64, i64), [i64; 4]> {
    let (Some(area), Some(&first)) = (area, outline.first()) else {
        return Ok(pos);
    };
    let (lo, hi) = outline.iter().fold((first, first), |(lo, hi), p| {
        ((lo.0.min(p.0), lo.1.min(p.1)), (hi.0.max(p.0), hi.1.max(p.1)))
    });
    let (w, h) = (hi.0 - lo.0, hi.1 - lo.1);
    let (aw, ah) = (area[2] - area[0], area[3] - area[1]);
    if w > aw || h > ah {
        return Err([w, h, aw, ah]);
    }
    // The coordinate `p` moved by whole grid steps until the outline's edges `lo`, `hi` (relative to it) stand inside
    // `min … max`.
    let inward = |p: i64, lo: i64, hi: i64, min: i64, max: i64| -> i64 {
        let base = grid.index(p);
        let mut k = 0;
        while p + lo < min && grid.coord(base + k) + lo < min && k < 100_000 {
            k += 1;
        }
        while p + hi > max && grid.coord(base + k) + hi > max && k > -100_000 {
            k -= 1;
        }
        if k == 0 { p } else { grid.coord(base + k) }
    };
    Ok((
        inward(pos.0, lo.0, hi.0, area[0], area[2]),
        inward(pos.1, lo.1, hi.1, area[1], area[3]),
    ))
}

/// Whether the outline `outline` (points relative to `pos`, page nm) at `pos` stands inside `area`, its edges included.
pub(super) fn stands_inside(area: [i64; 4], pos: (i64, i64), outline: &[(i64, i64)]) -> bool {
    outline.iter().all(|&(x, y)| {
        let (x, y) = (pos.0.saturating_add(x), pos.1.saturating_add(y));
        (area[0]..=area[2]).contains(&x) && (area[1]..=area[3]).contains(&y)
    })
}

/// The one rule of a thing placed by one click (a box, a terminal, a device from the browser, an interruption point, the
/// supply marks): `pos` moved by whole grid steps so that the outline `outline` (points relative to `pos`, page nm)
/// stands inside the drawing area of `page` ([`fit_in_area`]), else the refusal of an outline larger than the area,
/// with its words ([`too_large`]).
pub(crate) fn fit_on_page(
    page: &CanvasPage,
    pos: (i64, i64),
    outline: &[(i64, i64)],
) -> Result<(i64, i64), ToolOutput> {
    fit_page(page, pos, outline)
        .map_err(|sizes| ToolOutput::RefusedWith(key!("reason-box-too-large"), too_large(sizes)))
}

/// [`fit_in_area`] on the drawing area and the grid of `page`.
fn fit_page(page: &CanvasPage, pos: (i64, i64), outline: &[(i64, i64)]) -> Result<(i64, i64), [i64; 4]> {
    fit_in_area(
        drawing_area(page),
        PageGridMap::new(page.tables.grid),
        pos,
        outline,
    )
}

/// The words of a thing larger than the page's drawing area, with both sizes in whole millimetres
/// (`reason-box-too-large`; the sizes as [`fit_in_area`] gives them).
fn too_large(sizes: [i64; 4]) -> String {
    let mm = |nm: i64| ((nm + 500_000) / 1_000_000).to_string();
    let [w, h, aw, ah] = sizes.map(mm);
    crate::strings::format(key!("reason-box-too-large"), &[&w, &h, &aw, &ah])
}

/// The words of a placement that a click at a point would put past the page's drawing area, where moving it inside
/// would undo what the click chose (a pin it joins, the next place along its strip): refused, the tool stays armed.
pub(super) fn outside_area() -> ToolOutput {
    ToolOutput::Refused(key!("reason-outside-area"))
}

/// The words a tool whose host asks before the click (the IP tool's, the Supply tool's) refuses a placement
/// with whose outline `outline` (relative to `pos`, page nm) would not stand inside the drawing area of `page` where
/// the click puts it ([`fit_on_page`]); `None` where it stands inside.
pub(super) fn outside_words(page: &CanvasPage, pos: (i64, i64), outline: &[(i64, i64)]) -> Option<String> {
    match fit_page(page, pos, outline) {
        Ok(inside) if inside == pos => None,
        Ok(_) => Some(crate::strings::text(key!("reason-outside-area")).to_owned()),
        Err(sizes) => Some(too_large(sizes)),
    }
}
