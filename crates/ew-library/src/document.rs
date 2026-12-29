// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Validation and metadata for part documents stored in a library (`assets/<sha256>.<ext>`, doc 07 §2.2, §3.6).
//!
//! Only PDF, PNG and JPEG files (told by content through [`ew_schema::sniff`], within their byte limits: 64 MiB for
//! PDF and 16 MiB for PNG/JPEG) are admitted. The stored extension comes from the sniffed format, never from the
//! caller's file name.

use std::fmt;

use ew_schema::{AssetError, AssetFormat, AssetRef, MAX_RASTER_BYTES, MAX_UNDERLAY_BYTES, Sha256, sniff};

/// One document file passed to [`Registry::write_with_files`](crate::Registry::write_with_files): its display file
/// name (used in refusal sentences) and raw bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DocumentFile<'a> {
    /// Original file name as chosen by the user or read from an archive (for refusal messages only).
    pub name: &'a str,
    /// Raw file bytes.
    pub bytes: &'a [u8],
}

/// Why a document file is refused before anything is written to a library.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DocumentError {
    /// The bytes are not a valid PDF, PNG or JPEG file.
    UnsupportedFormat {
        /// File name for the refusal sentence.
        name: String,
    },
    /// The file exceeds the byte limit for its document format (64 MiB for PDF, 16 MiB for PNG/JPEG).
    TooLarge {
        /// File name for the refusal sentence.
        name: String,
        /// Actual length in bytes.
        len: usize,
        /// Allowed limit in bytes.
        limit: usize,
    },
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocumentError::UnsupportedFormat { name } => {
                write!(f, "{name} is not a PDF, PNG or JPEG file, so it cannot be added.")
            }
            DocumentError::TooLarge { name, len, limit } => write!(
                f,
                "{name} is {} MB. A document can be {} MB at most.",
                format_mb(*len),
                format_mb(*limit)
            ),
        }
    }
}

impl std::error::Error for DocumentError {}

/// The byte limit of a document format; `None` for formats that are not part documents.
pub(crate) const fn document_limit(format: AssetFormat) -> Option<usize> {
    match format {
        AssetFormat::Pdf => Some(MAX_UNDERLAY_BYTES),
        AssetFormat::Png | AssetFormat::Jpeg => Some(MAX_RASTER_BYTES),
        AssetFormat::Svg | AssetFormat::Dxf | AssetFormat::Ttf | AssetFormat::Otf => None,
    }
}

/// Formats `bytes` in MiB with integer arithmetic, rounding up to tenths so a file even 1 byte over a whole-MiB
/// limit reads above the limit (`16.1`), while exact MiB limits drop the `.0` (`16`, `64`).
fn format_mb(bytes: usize) -> String {
    const MIB: u128 = 1024 * 1024;
    let tenths = ((bytes as u128) * 10).div_ceil(MIB);
    let whole = tenths / 10;
    let frac = tenths % 10;
    if frac == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{frac}")
    }
}

/// Validates `bytes` as a part document (PDF, PNG or JPEG by content, within its byte limit) and returns its
/// [`AssetRef`] with SHA-256 hash, sniffed format and intrinsic size (for PNG/JPEG).
///
/// # Errors
///
/// Returns [`DocumentError`] with the user-facing refusal sentence if the bytes are not a valid PDF, PNG or JPEG
/// or exceed the size limit (64 MiB for PDF, 16 MiB for PNG/JPEG).
pub fn check_document(name: &str, bytes: &[u8]) -> Result<AssetRef, DocumentError> {
    match sniff(bytes) {
        Ok((format, size)) if format.is_document() => Ok(AssetRef {
            sha256: Sha256(ew_format::sha256(bytes)),
            format,
            size,
        }),
        Err(AssetError::TooLarge { format, len, limit }) if format.is_document() => {
            Err(DocumentError::TooLarge {
                name: name.to_owned(),
                len,
                limit,
            })
        }
        _ => Err(DocumentError::UnsupportedFormat {
            name: name.to_owned(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
        b.extend_from_slice(&13u32.to_be_bytes());
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    fn jpeg(w: u16, h: u16) -> Vec<u8> {
        let mut b = vec![0xff, 0xd8, 0xff, 0xc0, 0x00, 0x11, 0x08];
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&w.to_be_bytes());
        b.push(0x03);
        b
    }

    #[test]
    fn format_mb_rounds_up_to_tenths_and_drops_trailing_zero() {
        assert_eq!(format_mb(MAX_RASTER_BYTES), "16");
        assert_eq!(format_mb(MAX_UNDERLAY_BYTES), "64");
        assert_eq!(format_mb(MAX_RASTER_BYTES + 1), "16.1");
        assert_eq!(format_mb(MAX_UNDERLAY_BYTES + 1), "64.1");
        assert_eq!(format_mb(20 * 1024 * 1024 + 512 * 1024), "20.5");
    }

    #[test]
    fn check_document_accepts_pdf_png_jpeg_and_refuses_others() {
        let pdf = b"%PDF-1.7\n%%EOF\n";
        let got = check_document("sheet.pdf", pdf).unwrap();
        assert_eq!(got.format, AssetFormat::Pdf);
        assert_eq!(got.size, None);
        assert_eq!(got.sha256, Sha256(ew_format::sha256(pdf)));

        let img = png(120, 80);
        let got = check_document("photo.png", &img).unwrap();
        assert_eq!(got.format, AssetFormat::Png);
        assert_eq!(got.size, Some((120, 80)));

        let jpg = jpeg(320, 240);
        let got = check_document("front.jpg", &jpg).unwrap();
        assert_eq!(got.format, AssetFormat::Jpeg);
        assert_eq!(got.size, Some((320, 240)));

        // Non-document formats and executables are refused with the exact sentence.
        for (name, bytes) in [
            ("readme.txt", b"hello world".as_slice()),
            ("x.pdf.exe", b"MZ\x90\x00not a pdf".as_slice()),
            ("archive.zip", b"PK\x03\x04zip".as_slice()),
            ("logo.svg", b"<svg width='10' height='10'></svg>".as_slice()),
            ("outline.dxf", b"0\nSECTION\n2\nHEADER\n".as_slice()),
            ("broken.png", b"\x89PNG\r\n\x1a\nshort".as_slice()),
        ] {
            let err = check_document(name, bytes).unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("{name} is not a PDF, PNG or JPEG file, so it cannot be added.")
            );
        }

        // Oversized PNG (> 16 MiB) and oversized PDF (> 64 MiB).
        let mut big_png = png(4, 4);
        big_png.resize(MAX_RASTER_BYTES + 1, 0);
        let err = check_document("huge.png", &big_png).unwrap_err();
        assert_eq!(
            err.to_string(),
            "huge.png is 16.1 MB. A document can be 16 MB at most."
        );

        let mut big_pdf = b"%PDF-1.7\n".to_vec();
        big_pdf.resize(MAX_UNDERLAY_BYTES + 1, b' ');
        let err = check_document("huge.pdf", &big_pdf).unwrap_err();
        assert_eq!(
            err.to_string(),
            "huge.pdf is 64.1 MB. A document can be 64 MB at most."
        );
    }
}
