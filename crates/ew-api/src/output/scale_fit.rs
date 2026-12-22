// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fitting scale of a panel-layout page and a mounting surface: the first 1:n of
//! [`FIT_SCALES`] at which the outline the page draws ([`drawn_outline`]), at 1:n on paper, fits the room the page has
//! for it ([`layout_room`]); 1:100 when none fits; none when the surface records no outline or the page has
//! no frame. The centred datum centres the same outline in the same room, so what fits stands inside the frame. The list is doc 12's (FR-LAY-010: 1:2 to 1:20) with 1:1 and ISO 5455's 1:50 and 1:100.
//!
//! The window sends it with a surface view set on a page still drawn not to scale (`page.surface_view.set`'s
//! `scale`); a scale already chosen is kept.

use ew_derive::{PageRef, Q};
use ew_ids::{Id, Uuid};
use ew_scene::forms::{FrameGeometry, SheetMap};
use ew_schema::{
    Extra, FormDef, FormKind, FrameGrid, ItemMeta, MountingSurface, Page, Scale, SheetSpec, SurfaceKind,
};
use ew_units::{Nm, Pt2, Rect};

use super::view::PageFrameOf;
use crate::Session;

/// The scales a panel page is fitted at, 1:n by n, smallest reduction first.
pub const FIT_SCALES: [u32; 7] = [1, 2, 5, 10, 20, 50, 100];

/// The first n of [`FIT_SCALES`] at which the bounding box of `usable` (surface nm) fits a drawing area of `area`
/// (width, height on the sheet, nm) at 1:n on paper; the last, 1:100, when none fits; `None` for an empty outline.
pub fn fitting_scale(area: (i64, i64), usable: &[Pt2]) -> Option<u32> {
    fits_at(area, usable, 1)?;
    let last = FIT_SCALES[FIT_SCALES.len() - 1];
    Some(
        FIT_SCALES
            .into_iter()
            .find(|n| fits_at(area, usable, *n) == Some(true))
            .unwrap_or(last),
    )
}

/// Whether the bounding box of `usable` (surface nm), drawn at 1:`n` on paper, fits a drawing area of `area` (width,
/// height on the sheet, nm); `None` for an empty outline.
fn fits_at(area: (i64, i64), usable: &[Pt2], n: u32) -> Option<bool> {
    let xs = usable.iter().map(|p| i128::from(p.x.0));
    let ys = usable.iter().map(|p| i128::from(p.y.0));
    let w = xs.clone().max()? - xs.min()?;
    let h = ys.clone().max()? - ys.min()?;
    let (aw, ah) = (i128::from(area.0), i128::from(area.1));
    Some(w <= aw * i128::from(n) && h <= ah * i128::from(n))
}

/// The drawing area of `page` in page coordinates (the frame's geometry, as the scene emits it before the frame's
/// page-to-sheet map) and that map: the frame form's
/// grid; for a page whose frame form has no grid, or which has no frame form (a new project's pages), the frame grid
/// its cells read (the built-in default grid, `ew_derive::frame_grid`), as the canvas does. `None` without a grid.
pub(crate) fn drawing_area(q: &Q, page: Id<Page>) -> Option<(Rect, SheetMap)> {
    let frame = q.get::<PageFrameOf>(PageRef::Drawn(page)).as_ref().clone();
    let map = ew_scene::page::sheet_of(frame.as_ref().map(|f| &*f.form)).2;
    let area = match frame
        .as_ref()
        .and_then(|f| FrameGeometry::of(&f.form, f.title_block.as_deref()))
    {
        Some(g) => g.drawing_area,
        None => FrameGeometry::of(&grid_form(ew_derive::frame_grid(q, page)?), None)?.drawing_area,
    };
    Some((area, map))
}

/// A frame form that holds only `grid`, to read its geometry.
fn grid_form(grid: FrameGrid) -> FormDef {
    FormDef {
        kind: FormKind::Frame,
        sheet: SheetSpec {
            width: Nm::ZERO,
            height: Nm::ZERO,
            extra: Extra::new(),
        },
        page_to_sheet: None,
        grid: Some(grid),
        title_block: None,
        graphics: Vec::new(),
        cells: Vec::new(),
        data: None,
        continuation: None,
        meta: ItemMeta::default(),
        extra: Extra::new(),
    }
}

/// The outline a page of `surface` draws, in the surface's frame: the enclosure's for a plate that has one of a known
/// size (its corner at minus the frame's offset), else the bounds of the usable outline; `None` for an unknown surface or
/// one that records neither.
pub(crate) fn drawn_outline(q: &Q, surface: Id<MountingSurface>) -> Option<Rect> {
    let s = q.table::<MountingSurface>().get(surface)?;
    let at = |x: i128, y: i128| Some(Pt2::new(Nm(i64::try_from(x).ok()?), Nm(i64::try_from(y).ok()?)));
    let enclosure = (s.kind == SurfaceKind::Plate)
        .then(|| ew_derive::layout::enclosure_section(q, s.enclosure))
        .flatten()
        .and_then(|sec| {
            let (w, h) = (i128::from(sec.width?.0), i128::from(sec.height?.0));
            let [tx, ty, _] = s.frame.t;
            let (tx, ty) = (i128::from(tx.0), i128::from(ty.0));
            Some(Rect::from_points(at(-tx, -ty)?, at(w - tx, h - ty)?))
        });
    enclosure.or_else(|| {
        let us = s.usable.iter().map(|p| p.x);
        let vs = s.usable.iter().map(|p| p.y);
        Some(Rect::from_points(
            Pt2::new(us.clone().min()?, vs.clone().min()?),
            Pt2::new(us.max()?, vs.max()?),
        ))
    })
}

/// The room `page` has for the outline of `surface`, in page coordinates, and the frame's page-to-sheet map: the
/// frame's drawing area, on the page of any surface but a plate less the caption that stands under its outline.
pub(crate) fn layout_room(q: &Q, page: Id<Page>, surface: Id<MountingSurface>) -> Option<(Rect, SheetMap)> {
    let s = q.table::<MountingSurface>().get(surface)?;
    let (area, map) = drawing_area(q, page)?;
    let caption = if s.kind == SurfaceKind::Plate {
        0
    } else {
        let line = (ew_derive::text_styles(q).iter())
            .find(|t| t.key.as_str() == ew_scene::panel::FACE_CAPTION_STYLE)
            .map_or(3_500_000, |t| t.em.0);
        ew_scene::panel::CAPTION_GAP.0 + line
    };
    let foot = (area.max().y.0 - caption).max(area.min().y.0);
    Some((
        Rect::from_points(area.min(), Pt2::new(area.max().x, Nm(foot))),
        map,
    ))
}

/// What [`fitting_scale`] and [`fits_at`] judge for `surface` on `page`: the size of its room on the sheet, and the
/// outline drawn.
fn to_fit(q: &Q, page: Id<Page>, surface: Id<MountingSurface>) -> Option<((i64, i64), [Pt2; 2])> {
    let outline = drawn_outline(q, surface)?;
    let (room, map) = layout_room(q, page, surface)?;
    let ppb = match map.scale_ppb {
        0 => i128::from(ew_scene::forms::PPB_ONE),
        ppb => i128::from(ppb),
    };
    let on_sheet = |l: Nm| {
        i64::try_from(i128::from(l.0) * ppb / i128::from(ew_scene::forms::PPB_ONE)).unwrap_or(i64::MAX)
    };
    Some((
        (on_sheet(room.width()), on_sheet(room.height())),
        [outline.min(), outline.max()],
    ))
}

/// [`fitting_scale`] of `surface` in `page`'s room for it; `None` for an unknown page or surface, a page without
/// a frame grid or a surface without an outline.
pub(crate) fn page_fitting_scale(q: &Q, page: Id<Page>, surface: Id<MountingSurface>) -> Option<u32> {
    let (room, outline) = to_fit(q, page, surface)?;
    fitting_scale(room, &outline)
}

impl Session {
    /// The fitting scale's n (1:n) of the mounting surface `surface` on the panel page `page`:
    /// see [`fitting_scale`]. `None` for an unknown page or surface, a page without a frame grid or a surface that
    /// records no usable outline.
    pub fn fitting_scale(&self, page: Uuid, surface: Uuid) -> Option<u32> {
        page_fitting_scale(&self.query(), Id::from_uuid(page), Id::from_uuid(surface))
    }

    /// The panel page `page` drawn at a scale at which its surface's outline runs over the room the frame has for it:
    /// its scale's n and the fitting scale's n (Fit the layout to the sheet's); `None` for a page whose layout fits, one
    /// drawn not to scale, without a surface view or without a frame grid.
    pub fn layout_overruns(&self, page: Uuid) -> Option<(u32, u32)> {
        let q = self.query();
        let id: Id<Page> = Id::from_uuid(page);
        let Scale::OneTo(k) = q.pages().get(id)?.scale.clone() else {
            return None;
        };
        let view = q.get::<super::panel::PageSurfaceView>(id).as_ref().clone()?;
        let (room, outline) = to_fit(&q, id, view.surface)?;
        if fits_at(room, &outline, k)? {
            return None;
        }
        Some((k, fitting_scale(room, &outline)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MM: i64 = 1_000_000;

    fn rect(w: i64, h: i64) -> Vec<Pt2> {
        [(0, 0), (w, 0), (w, h), (0, h)]
            .map(|(x, y)| Pt2::new(Nm(x * MM), Nm(y * MM)))
            .to_vec()
    }

    #[test]
    fn the_first_scale_of_the_list_at_which_the_outline_fits() {
        let area = (380 * MM, 250 * MM);
        assert_eq!(fitting_scale(area, &rect(380, 250)), Some(1), "exactly the area");
        assert_eq!(fitting_scale(area, &rect(381, 10)), Some(2));
        assert_eq!(
            fitting_scale(area, &rect(10, 1250)),
            Some(5),
            "the height decides"
        );
        assert_eq!(fitting_scale(area, &rect(650, 1251)), Some(10));
        assert_eq!(fitting_scale(area, &rect(7600, 100)), Some(20));
        assert_eq!(fitting_scale(area, &rect(19_000, 100)), Some(50));
        assert_eq!(fitting_scale(area, &rect(38_000, 100)), Some(100));
        assert_eq!(
            fitting_scale(area, &rect(38_001, 100)),
            Some(100),
            "none fits: 1:100"
        );
    }

    #[test]
    fn an_outline_off_the_origin_counts_by_its_bounding_box() {
        let area = (100 * MM, 100 * MM);
        let off: Vec<Pt2> = rect(150, 90)
            .into_iter()
            .map(|p| Pt2::new(Nm(p.x.0 - 500 * MM), Nm(p.y.0 + 900 * MM)))
            .collect();
        assert_eq!(fitting_scale(area, &off), Some(2));
        assert_eq!(fitting_scale(area, &[]), None, "no outline has no fitting scale");
    }
}
