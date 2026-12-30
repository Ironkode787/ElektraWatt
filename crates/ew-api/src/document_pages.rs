// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A document's pages as the reader shows them (doc 07 §5.15): the size of each, and one page's pixels at a width. The
//! file is not trusted: a page is drawn into no more than [`MAX_PAGE_PIXELS`], the size taken before any memory is, and
//! a file or a page that cannot be drawn is `None`.

use std::sync::Arc;

use ew_dl::ImageFormat;
use ew_schema::AssetFormat;

/// The most pixels one page is drawn into (24 MB as RGBA8).
pub const MAX_PAGE_PIXELS: f32 = 6_000_000.0;
/// The longest side of a drawn page, in pixels.
pub const MAX_PAGE_SIDE: f32 = 4096.0;
/// The longest side of a page that is drawn, in points: 200 inches, the most the PDF format gives a page of its
/// default unit.
pub const MAX_PAGE_POINTS: f32 = 14_400.0;

/// One page of a document drawn: premultiplied RGBA8 on white, row-major, top row first.
#[derive(Clone, PartialEq, Eq)]
pub struct PagePixels {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width × height × 4` bytes.
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for PagePixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PagePixels({} × {})", self.width, self.height)
    }
}

/// Whether a page of `w` × `h` points is drawn: a page, not larger than [`MAX_PAGE_POINTS`] either side.
pub fn page_is_drawn((w, h): (f32, f32)) -> bool {
    let side = |s: f32| (1.0..=MAX_PAGE_POINTS).contains(&s);
    side(w) && side(h)
}

/// The pixels a page of `w` × `h` points takes drawn `width` pixels wide: its shape kept, within [`MAX_PAGE_SIDE`] and
/// [`MAX_PAGE_PIXELS`].
pub fn page_pixels((w, h): (f32, f32), width: u32) -> (u32, u32) {
    let (w, h) = (w.max(1.0), h.max(1.0));
    let (x, y) = (width.max(1) as f32, width.max(1) as f32 * h / w);
    let shrink = (MAX_PAGE_SIDE / x.max(y))
        .min((MAX_PAGE_PIXELS / (x * y)).sqrt())
        .min(1.0);
    (((x * shrink) as u32).max(1), ((y * shrink) as u32).max(1))
}

fn image_format(format: AssetFormat) -> Option<ImageFormat> {
    match format {
        AssetFormat::Png => Some(ImageFormat::Png),
        AssetFormat::Jpeg => Some(ImageFormat::Jpeg),
        _ => None,
    }
}

/// The size of each page in points (a picture: one page of its pixels at 96 to the inch); `None` for a file that cannot
/// be read, one with no page, or one with more pages than a PDF underlay may have.
pub fn document_pages(format: AssetFormat, bytes: &Arc<[u8]>) -> Option<Vec<(f32, f32)>> {
    let pages = if format == AssetFormat::Pdf {
        ew_scene::underlay::pdf_page_sizes(bytes.clone()).ok()?
    } else {
        let image = ew_render_cpu::decode_image(image_format(format)?, bytes)?;
        vec![(f32::from(image.width) * 0.75, f32::from(image.height) * 0.75)]
    };
    (!pages.is_empty()).then_some(pages)
}

/// Page `page` (0-based) drawn `width` pixels wide ([`page_pixels`]); a picture no wider than its own pixels. `None`
/// where the page cannot be shown.
pub fn document_page(format: AssetFormat, bytes: &Arc<[u8]>, page: usize, width: u32) -> Option<PagePixels> {
    if format == AssetFormat::Pdf {
        let number = u32::try_from(page).ok()?.checked_add(1)?;
        let (_, w, h) = ew_scene::underlay::pdf_page_size(bytes.clone(), number).ok()?;
        if !page_is_drawn((w, h)) {
            return None;
        }
        let (width, height) = page_pixels((w, h), width);
        let pixmap = ew_scene::underlay::pdf_pixmap(bytes.clone(), number, (width, height)).ok()?;
        return Some(PagePixels {
            width: u32::from(pixmap.width()),
            height: u32::from(pixmap.height()),
            rgba: pixmap.data_as_u8_slice().to_vec(),
        });
    }
    if page != 0 {
        return None;
    }
    let image = ew_render_cpu::decode_image(image_format(format)?, bytes)?;
    let (from_w, from_h) = (usize::from(image.width), usize::from(image.height));
    let (width, height) = page_pixels((from_w as f32, from_h as f32), width.min(u32::from(image.width)));
    Some(PagePixels {
        width,
        height,
        rgba: on_white(&image.rgba, (from_w, from_h), (width as usize, height as usize)),
    })
}

/// The straight-alpha pixels `rgba` of `from` on white in `to` pixels, no larger: each the mean of those it covers.
fn on_white(rgba: &[u8], from: (usize, usize), to: (usize, usize)) -> Vec<u8> {
    let mut out = Vec::with_capacity(to.0 * to.1 * 4);
    for y in 0..to.1 {
        let rows = y * from.1 / to.1..((y + 1) * from.1 / to.1).max(y * from.1 / to.1 + 1);
        for x in 0..to.0 {
            let columns = x * from.0 / to.0..((x + 1) * from.0 / to.0).max(x * from.0 / to.0 + 1);
            let (mut sum, mut n) = ([0u64; 3], 0u64);
            for row in rows.clone() {
                for column in columns.clone() {
                    let p = &rgba[(row * from.0 + column) * 4..][..4];
                    let a = u64::from(p[3]);
                    for c in 0..3 {
                        sum[c] += (u64::from(p[c]) * a + 255 * (255 - a)) / 255;
                    }
                    n += 1;
                }
            }
            out.extend(sum.map(|s| (s / n.max(1)) as u8));
            out.push(255);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_drawn_within_its_pixel_caps_and_a_huge_one_not_at_all() {
        assert_eq!(page_pixels((595.0, 842.0), 1200), (1200, 1698));
        let (w, h) = page_pixels((10.0, 14_400.0), 1200);
        assert!(h <= 4096 && w >= 1, "{w} × {h}");
        let (w, h) = page_pixels((100.0, 100.0), 100_000);
        assert!(
            f64::from(w) * f64::from(h) <= f64::from(MAX_PAGE_PIXELS),
            "{w} × {h}"
        );
        assert!(page_is_drawn((595.0, 842.0)));
        // A square kilometre.
        assert!(!page_is_drawn((2_834_645.7, 2_834_645.7)));
        assert!(!page_is_drawn((0.0, 10.0)));
        assert!(!page_is_drawn((f32::NAN, 10.0)));
    }

    #[test]
    fn a_page_a_square_kilometre_large_is_measured_and_not_drawn() {
        let bytes: Arc<[u8]> = Arc::from(
            &b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
               2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
               3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2834646 2834646] >>\nendobj\n\
               trailer\n<< /Root 1 0 R /Size 4 >>\n%%EOF\n"[..],
        );
        let pages = document_pages(AssetFormat::Pdf, &bytes).expect("it has a page");
        assert!(!page_is_drawn(pages[0]), "{pages:?}");
        assert_eq!(document_page(AssetFormat::Pdf, &bytes, 0, 1200), None);
    }
}
