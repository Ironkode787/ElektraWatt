// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Real exporters' raster files through the PDF writer.

// EW_RASTER_PDF_DIR names a folder that the test writes each PDF to for veraPDF; it never changes the compared bytes.
#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};

use ew_dl::ImageFormat::{self, Jpeg, Png};

use crate::pdf::{contains, fonts, image, mm, options, page};

/// The real-exporter raster corpus with each picture's size in pixels, in the table order of `SOURCES.md`.
const CORPUS: &[(&str, ImageFormat, (u32, u32))] = &[
    ("jpeg-progressive-gimp-icc.jpg", Jpeg, (945, 945)),
    ("jpeg-progressive-photoshop.jpg", Jpeg, (600, 362)),
    ("jpeg-illustrator-export.jpg", Jpeg, (2560, 1707)),
    ("png-rgba-inkscape-export.png", Png, (10, 10)),
    ("png-rgba-translucent.png", Png, (803, 770)),
    ("png-rgba-gama.png", Png, (1100, 550)),
    ("png-palette-trns.png", Png, (1056, 107)),
    ("png-grey-gama.png", Png, (257, 257)),
];

#[test]
fn every_raster_file_prints_in_a_pdf_a() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/raster-exporters");
    let out_dir = std::env::var_os("EW_RASTER_PDF_DIR").map(PathBuf::from);
    if let Some(out_dir) = &out_dir {
        std::fs::create_dir_all(out_dir).unwrap();
    }
    let mut mismatches = Vec::new();
    for &(name, format, (width, height)) in CORPUS {
        let bytes = std::fs::read(dir.join(name)).unwrap();
        let pages = [page(
            1,
            "1",
            None,
            vec![image(1, format, &bytes, mm(10, 10), mm(110, 80))],
        )];
        let out = match ew_export::pdf(&pages, &options(), &fonts(), None) {
            Ok(out) => out,
            Err(e) => {
                mismatches.push(format!("{name}: the PDF writer failed: {e}"));
                continue;
            }
        };
        if out.report.images != 1 {
            mismatches.push(format!("{name}: report.images is {}, ruled 1", out.report.images));
        }
        if out.report.skipped_images != 0 {
            mismatches.push(format!(
                "{name}: report.skipped_images is {}, ruled 0",
                out.report.skipped_images
            ));
        }
        let b = &out.bytes;
        if !contains(b, "/Subtype/Image") {
            mismatches.push(format!("{name}: the PDF has no /Subtype/Image"));
        }
        // The whole picture is in it, whatever the size on the paper.
        for size in [format!("/Width {width}"), format!("/Height {height}")] {
            if !contains(b, &size) {
                mismatches.push(format!("{name}: the picture in the PDF has not {size}"));
            }
        }
        // The JPEGs are RGB or grey: each stands in the PDF as it is.
        if format == Jpeg {
            if !contains(b, "/Filter/DCTDecode") {
                mismatches.push(format!("{name}: the JPEG is not embedded as DCT"));
            }
            if !b.windows(bytes.len()).any(|w| w == bytes.as_slice()) {
                mismatches.push(format!("{name}: the JPEG's own bytes are not in the PDF"));
            }
        }
        if let Some(out_dir) = &out_dir {
            let stem = Path::new(name).file_stem().unwrap().to_string_lossy();
            std::fs::write(out_dir.join(format!("{stem}.pdf")), b).unwrap();
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} corpus file(s) did not print as ruled:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}
