// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Integration tests for part document storage, validation, reference-counted cleanup, cross-library copying,
//! read-only protection, crash recovery and 0.5.5 library compatibility (FT-3103, step 2).

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

use ew_ids::Uuid;
use ew_library::{
    DocumentError, DocumentFile, FormatError, LibManifest, LibraryError, LibraryTiers, Registry,
    check_document, starter_parts_library,
};
use ew_schema::{
    AssetFormat, AssetRef, Cause, DocumentKind, Extra, Kind, LibDocument, MAX_RASTER_BYTES,
    MAX_UNDERLAY_BYTES, PartDocument, SchemaError, Sha256, ValueCause,
};
use serde_json::json;

const ZERO: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";

fn pdf_bytes(tag: &str) -> Vec<u8> {
    format!("%PDF-1.7\n% {tag}\n1 0 obj <<>> endobj\n%%EOF\n").into_bytes()
}

fn png_bytes(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
    b.extend_from_slice(&13u32.to_be_bytes());
    b.extend_from_slice(b"IHDR");
    b.extend_from_slice(&w.to_be_bytes());
    b.extend_from_slice(&h.to_be_bytes());
    b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b
}

fn jpeg_bytes(w: u16, h: u16) -> Vec<u8> {
    let mut b = vec![0xff, 0xd8, 0xff, 0xc0, 0x00, 0x11, 0x08];
    b.extend_from_slice(&h.to_be_bytes());
    b.extend_from_slice(&w.to_be_bytes());
    b.push(0x03);
    b
}

fn manufacturer_doc(lib: Uuid, item: Uuid) -> LibDocument {
    LibDocument::from_value(json!({
        "$k": "manufacturer",
        "id": item.to_string(),
        "library_id": lib.to_string(),
        "item_id": item.to_string(),
        "version": "1.0.0",
        "sha256": ZERO,
        "key": "EWEX",
        "name": "Example Controls"
    }))
    .unwrap()
}

fn part_doc(
    lib: Uuid,
    item: Uuid,
    version: &str,
    number: &str,
    maker: Uuid,
    docs: Vec<PartDocument>,
) -> LibDocument {
    let mut doc = LibDocument::from_value(json!({
        "$k": "part",
        "id": item.to_string(),
        "library_id": lib.to_string(),
        "item_id": item.to_string(),
        "version": version,
        "sha256": ZERO,
        "meta": {"licence": "CC0-1.0"},
        "kind": "device",
        "manufacturer": {"library": lib.to_string(), "item": maker.to_string(), "version_req": "^1"},
        "part_number": number,
        "description": "Control relay"
    }))
    .unwrap();
    if let LibDocument::Part(copy) = &mut doc {
        copy.item.documents = docs;
    }
    doc
}

fn file_doc(title: &str, kind: DocumentKind, asset: AssetRef) -> PartDocument {
    PartDocument {
        title: title.into(),
        kind,
        file: Some(asset),
        url: None,
        extra: Extra::new(),
    }
}

fn url_doc(title: &str, kind: DocumentKind, url: &str) -> PartDocument {
    PartDocument {
        title: title.into(),
        kind,
        file: None,
        url: Some(url.into()),
        extra: Extra::new(),
    }
}

fn read_manifest(dir: &Path) -> LibManifest {
    LibManifest::parse(&std::fs::read(dir.join("library.json")).unwrap()).unwrap()
}

/// A part of one's own with PDF, PNG and web documents: written through `Registry::write_with_files`,
/// read back via `Registry::document`, survives reopen, and refuses tampered bytes in plain words.
#[test]
fn part_with_document_file_writes_reads_and_refuses_tampered_bytes() {
    let root = ew_testdir::Tmp::new("ew-lib-docs-basic");
    let tiers = LibraryTiers::under(&root.join("data"), &root.join("cache"), Vec::new(), Vec::new());
    let mut reg = Registry::open(&tiers).unwrap();
    let dir = tiers.user.join("mine.ewlib");
    let lib = reg.create(&dir, "mine", "My parts", "CC0-1.0").unwrap();

    let maker = Uuid::from_u128(0x1001);
    let item = Uuid::from_u128(0x2001);
    let pdf = pdf_bytes("datasheet-a");
    let png = png_bytes(160, 120);
    let pdf_ref = check_document("sheet.pdf", &pdf).unwrap();
    let png_ref = check_document("front.png", &png).unwrap();

    let part = part_doc(
        lib,
        item,
        "1.0.0",
        "EW-DOC-001",
        maker,
        vec![
            file_doc("Datasheet", DocumentKind::Datasheet, pdf_ref),
            file_doc("Front view", DocumentKind::Picture, png_ref),
            url_doc(
                "Product page",
                DocumentKind::Document,
                "https://example.invalid/p",
            ),
        ],
    );
    let report = reg
        .write_with_files(
            lib,
            &[manufacturer_doc(lib, maker), part],
            &[
                DocumentFile {
                    name: "sheet.pdf",
                    bytes: &pdf,
                },
                DocumentFile {
                    name: "front.png",
                    bytes: &png,
                },
            ],
        )
        .unwrap();
    assert_eq!(report.generation, 2);
    assert_eq!(report.added.len(), 2);
    // Write order: asset files first, then shards, then library.json last.
    let pdf_pos = report.written.iter().position(|p| p == &pdf_ref.path()).unwrap();
    let png_pos = report.written.iter().position(|p| p == &png_ref.path()).unwrap();
    let shard_pos = report
        .written
        .iter()
        .position(|p| p.starts_with("parts/"))
        .unwrap();
    let manifest_pos = report.written.iter().position(|p| p == "library.json").unwrap();
    assert!(pdf_pos < shard_pos && png_pos < shard_pos && shard_pos < manifest_pos);

    assert_eq!(
        reg.document(&pdf_ref.sha256).unwrap(),
        (AssetFormat::Pdf, pdf.clone())
    );
    assert_eq!(
        reg.document(&png_ref.sha256).unwrap(),
        (AssetFormat::Png, png.clone())
    );
    assert_eq!(reg.document(&Sha256([0xee; 32])), Err(LibraryError::NotFound));

    // A second part referencing the already-stored PDF keeps one file on disk and does not rewrite it.
    let second = part_doc(
        lib,
        Uuid::from_u128(0x2002),
        "1.0.0",
        "EW-DOC-002",
        maker,
        vec![file_doc("Datasheet copy", DocumentKind::Datasheet, pdf_ref)],
    );
    let report2 = reg
        .write_with_files(
            lib,
            &[second],
            &[DocumentFile {
                name: "sheet.pdf",
                bytes: &pdf,
            }],
        )
        .unwrap();
    assert!(
        !report2.written.contains(&pdf_ref.path()),
        "already-kept file should not be written again: {:?}",
        report2.written
    );
    assert_eq!(
        std::fs::read_dir(dir.join("assets")).unwrap().count(),
        2,
        "only the one PDF and one PNG exist in assets/"
    );

    // Reopen from disk and check both records and files.
    drop(reg);
    let reg = Registry::open(&tiers).unwrap();
    let docs = reg.documents(lib, Kind::Part);
    assert_eq!(docs.len(), 2);
    let LibDocument::Part(copy) = docs
        .iter()
        .find(|d| d.copy_meta().unwrap().item_id.as_uuid() == item)
        .unwrap()
    else {
        panic!("expected part");
    };
    assert_eq!(copy.item.documents.len(), 3);
    assert_eq!(copy.item.documents[0].file, Some(pdf_ref));
    assert_eq!(copy.item.documents[1].file, Some(png_ref));
    assert_eq!(
        copy.item.documents[2].url.as_deref(),
        Some("https://example.invalid/p")
    );
    assert_eq!(
        reg.document(&pdf_ref.sha256).unwrap(),
        (AssetFormat::Pdf, pdf.clone())
    );

    // Tampering with the asset bytes on disk is refused in words by `Registry::document`.
    let asset_file = dir.join(pdf_ref.path());
    let mut tampered = pdf.clone();
    tampered[0] = b'X';
    std::fs::write(&asset_file, &tampered).unwrap();
    let err = reg.document(&pdf_ref.sha256).unwrap_err();
    match &err {
        LibraryError::Format(FormatError::Damaged(msg)) => {
            assert!(msg.contains("SHA-256"), "{msg}");
            assert!(msg.contains(&pdf_ref.path()), "{msg}");
        }
        other => panic!("expected Damaged hash mismatch, got {other:?}"),
    }
}

/// One document shared by two parts in different shards stays when the first part is removed, and goes when
/// the second part is removed. Updating a part to drop its sole reference also removes the file.
#[test]
fn shared_document_stays_until_last_part_is_deleted_or_updated() {
    let root = ew_testdir::Tmp::new("ew-lib-docs-refcount");
    let tiers = LibraryTiers::under(&root.join("data"), &root.join("cache"), Vec::new(), Vec::new());
    let mut reg = Registry::open(&tiers).unwrap();
    let dir = tiers.user.join("mine.ewlib");
    let lib = reg.create(&dir, "mine", "My parts", "CC0-1.0").unwrap();

    let maker = Uuid::from_u128(0x1001);
    // Distinct last bytes so the two parts live in different shards (01 and 02).
    let part_a = Uuid::from_u128(0x3001);
    let part_b = Uuid::from_u128(0x3002);
    let manual = pdf_bytes("shared-manual");
    let manual_ref = check_document("manual.pdf", &manual).unwrap();
    let addendum = pdf_bytes("addendum-v2");
    let addendum_ref = check_document("addendum.pdf", &addendum).unwrap();

    reg.write_with_files(
        lib,
        &[
            manufacturer_doc(lib, maker),
            part_doc(
                lib,
                part_a,
                "1.0.0",
                "EW-SH-1",
                maker,
                vec![file_doc("Manual", DocumentKind::Manual, manual_ref)],
            ),
            part_doc(
                lib,
                part_b,
                "1.0.0",
                "EW-SH-2",
                maker,
                vec![file_doc("Manual", DocumentKind::Manual, manual_ref)],
            ),
        ],
        &[DocumentFile {
            name: "manual.pdf",
            bytes: &manual,
        }],
    )
    .unwrap();
    assert!(dir.join(manual_ref.path()).is_file());
    assert!(read_manifest(&dir).files.contains_key(&manual_ref.path()));

    // Delete first part: second part (in another shard) still names the manual, so the file stays.
    let r1 = reg.remove(lib, Kind::Part, &[part_a]).unwrap();
    assert_eq!(r1.deleted, [part_a]);
    assert!(!r1.removed.contains(&manual_ref.path()));
    assert!(dir.join(manual_ref.path()).is_file());
    assert!(read_manifest(&dir).files.contains_key(&manual_ref.path()));
    assert_eq!(
        reg.document(&manual_ref.sha256).unwrap(),
        (AssetFormat::Pdf, manual.clone())
    );

    // Update second part to replace manual with addendum: manual goes, addendum is kept.
    let r2 = reg
        .write_with_files(
            lib,
            &[part_doc(
                lib,
                part_b,
                "1.1.0",
                "EW-SH-2",
                maker,
                vec![file_doc("Addendum", DocumentKind::Manual, addendum_ref)],
            )],
            &[DocumentFile {
                name: "addendum.pdf",
                bytes: &addendum,
            }],
        )
        .unwrap();
    assert!(r2.removed.contains(&manual_ref.path()), "{:?}", r2.removed);
    assert!(!dir.join(manual_ref.path()).exists());
    assert!(!read_manifest(&dir).files.contains_key(&manual_ref.path()));
    assert_eq!(reg.document(&manual_ref.sha256), Err(LibraryError::NotFound));
    assert_eq!(
        reg.document(&addendum_ref.sha256).unwrap(),
        (AssetFormat::Pdf, addendum)
    );

    // Delete second part: addendum goes too.
    let r3 = reg.remove(lib, Kind::Part, &[part_b]).unwrap();
    assert_eq!(r3.deleted, [part_b]);
    assert!(r3.removed.contains(&addendum_ref.path()), "{:?}", r3.removed);
    assert!(!dir.join(addendum_ref.path()).exists());
    assert!(!read_manifest(&dir).files.contains_key(&addendum_ref.path()));
    assert_eq!(reg.document(&addendum_ref.sha256), Err(LibraryError::NotFound));

    // Two parts in the SAME shard (both ending in 0x05) sharing one document: deleting the first leaves
    // the file; deleting the second removes it.
    let same_a = Uuid::from_u128(0x3105);
    let same_b = Uuid::from_u128(0x3205);
    let same_pdf = pdf_bytes("same-shard-doc");
    let same_ref = check_document("same.pdf", &same_pdf).unwrap();
    reg.write_with_files(
        lib,
        &[
            part_doc(
                lib,
                same_a,
                "1.0.0",
                "EW-SS-1",
                maker,
                vec![file_doc("Sheet", DocumentKind::Datasheet, same_ref)],
            ),
            part_doc(
                lib,
                same_b,
                "1.0.0",
                "EW-SS-2",
                maker,
                vec![file_doc("Sheet", DocumentKind::Datasheet, same_ref)],
            ),
        ],
        &[DocumentFile {
            name: "same.pdf",
            bytes: &same_pdf,
        }],
    )
    .unwrap();
    let rs1 = reg.remove(lib, Kind::Part, &[same_a]).unwrap();
    assert_eq!(rs1.deleted, [same_a]);
    assert!(!rs1.removed.contains(&same_ref.path()));
    assert!(dir.join(same_ref.path()).is_file());
    assert_eq!(
        reg.document(&same_ref.sha256).unwrap(),
        (AssetFormat::Pdf, same_pdf)
    );
    let rs2 = reg.remove(lib, Kind::Part, &[same_b]).unwrap();
    assert_eq!(rs2.deleted, [same_b]);
    assert!(rs2.removed.contains(&same_ref.path()));
    assert!(!dir.join(same_ref.path()).exists());
    assert_eq!(reg.document(&same_ref.sha256), Err(LibraryError::NotFound));
}

/// Copying a part to another library through `Registry::write` (passing no file bytes) fetches every named
/// document file the target lacks from any installed library.
#[test]
fn copying_part_to_another_library_fetches_its_document_files() {
    let root = ew_testdir::Tmp::new("ew-lib-docs-copy");
    let company_dir = root.join("company");
    let tiers = LibraryTiers::under(
        &root.join("data"),
        &root.join("cache"),
        Vec::new(),
        vec![company_dir.clone()],
    );
    let mut reg = Registry::open(&tiers).unwrap();
    let src_dir = company_dir.join("shop.ewlib");
    let dst_dir = tiers.user.join("mine.ewlib");
    let src = reg.create(&src_dir, "shop", "Company parts", "CC0-1.0").unwrap();
    let dst = reg.create(&dst_dir, "mine", "My parts", "CC0-1.0").unwrap();

    let maker = Uuid::from_u128(0x1001);
    let item = Uuid::from_u128(0x4001);
    let pdf = pdf_bytes("company-datasheet");
    let jpg = jpeg_bytes(320, 240);
    let pdf_ref = check_document("ds.pdf", &pdf).unwrap();
    let jpg_ref = check_document("pic.jpg", &jpg).unwrap();

    reg.write_with_files(
        src,
        &[
            manufacturer_doc(src, maker),
            part_doc(
                src,
                item,
                "1.0.0",
                "EW-CP-1",
                maker,
                vec![
                    file_doc("Datasheet", DocumentKind::Datasheet, pdf_ref),
                    file_doc("Photo", DocumentKind::Picture, jpg_ref),
                ],
            ),
        ],
        &[
            DocumentFile {
                name: "ds.pdf",
                bytes: &pdf,
            },
            DocumentFile {
                name: "pic.jpg",
                bytes: &jpg,
            },
        ],
    )
    .unwrap();

    // Copy the part into My parts via plain `Registry::write` (no files argument).
    let dst_maker = Uuid::from_u128(0x1002);
    let dst_item = Uuid::from_u128(0x4002);
    let copied = part_doc(
        dst,
        dst_item,
        "1.0.0",
        "EW-CP-1",
        dst_maker,
        vec![
            file_doc("Datasheet", DocumentKind::Datasheet, pdf_ref),
            file_doc("Photo", DocumentKind::Picture, jpg_ref),
        ],
    );
    let report = reg
        .write(dst, &[manufacturer_doc(dst, dst_maker), copied])
        .unwrap();
    assert!(report.written.contains(&pdf_ref.path()));
    assert!(report.written.contains(&jpg_ref.path()));
    assert!(dst_dir.join(pdf_ref.path()).is_file());
    assert!(dst_dir.join(jpg_ref.path()).is_file());

    // If the earlier-tier company library's file becomes unreadable (e.g. disconnected share), `Registry::document`
    // falls back to the user library's copy and succeeds; if both fail, it returns `Damaged`.
    std::fs::remove_file(src_dir.join(pdf_ref.path())).unwrap();
    assert_eq!(
        reg.document(&pdf_ref.sha256).unwrap(),
        (AssetFormat::Pdf, pdf.clone())
    );
    let saved_dst_pdf = std::fs::read(dst_dir.join(pdf_ref.path())).unwrap();
    std::fs::remove_file(dst_dir.join(pdf_ref.path())).unwrap();
    assert!(matches!(
        reg.document(&pdf_ref.sha256),
        Err(LibraryError::Format(FormatError::Damaged(_)))
    ));
    std::fs::write(dst_dir.join(pdf_ref.path()), saved_dst_pdf).unwrap();

    // Reopen a registry WITHOUT the company library: target library alone still serves both files.
    drop(reg);
    let user_only = LibraryTiers::under(&root.join("data"), &root.join("cache2"), Vec::new(), Vec::new());
    let reg = Registry::open(&user_only).unwrap();
    assert_eq!(reg.document(&pdf_ref.sha256).unwrap(), (AssetFormat::Pdf, pdf));
    assert_eq!(reg.document(&jpg_ref.sha256).unwrap(), (AssetFormat::Jpeg, jpg));
}

/// Invalid formats (non-PDF/PNG/JPEG, executables renamed `.pdf.exe`, SVG, DXF, ZIP, broken headers) and
/// oversized files (> 16 MiB picture, > 64 MiB PDF) are refused before anything is written, using the exact
/// sentences of section 5.
#[test]
fn invalid_and_oversized_files_are_refused_before_anything_is_written() {
    let root = ew_testdir::Tmp::new("ew-lib-docs-refuse");
    let tiers = LibraryTiers::under(&root.join("data"), &root.join("cache"), Vec::new(), Vec::new());
    let mut reg = Registry::open(&tiers).unwrap();
    let dir = tiers.user.join("mine.ewlib");
    let lib = reg.create(&dir, "mine", "My parts", "CC0-1.0").unwrap();
    let manifest_before = std::fs::read(dir.join("library.json")).unwrap();

    let maker = Uuid::from_u128(0x1001);
    let item = Uuid::from_u128(0x5001);
    let plain_part = part_doc(lib, item, "1.0.0", "EW-REF-1", maker, Vec::new());

    let bad_formats: &[(&str, &[u8])] = &[
        ("notes.txt", b"plain text"),
        ("manual.pdf.exe", b"MZ\x90\x00executable"),
        ("bundle.zip", b"PK\x03\x04zipped"),
        ("icon.svg", b"<svg width='10' height='10'></svg>"),
        ("front.dxf", b"0\nSECTION\n2\nHEADER\n"),
        ("broken.png", b"\x89PNG\r\n\x1a\ncut"),
    ];
    for (name, bytes) in bad_formats {
        let err = reg
            .write_with_files(
                lib,
                &[manufacturer_doc(lib, maker), plain_part.clone()],
                &[DocumentFile { name, bytes }],
            )
            .unwrap_err();
        assert_eq!(
            err,
            LibraryError::Document(DocumentError::UnsupportedFormat {
                name: (*name).to_owned(),
            })
        );
        assert_eq!(
            err.to_string(),
            format!("{name} is not a PDF, PNG or JPEG file, so it cannot be added.")
        );
        assert_eq!(std::fs::read(dir.join("library.json")).unwrap(), manifest_before);
        assert!(!dir.join("assets").exists());
        assert!(!dir.join("parts").exists());
    }

    // Oversized PNG (16 MiB + 1 byte).
    let mut big_png = png_bytes(8, 8);
    big_png.resize(MAX_RASTER_BYTES + 1, 0);
    let err = reg
        .write_with_files(
            lib,
            &[manufacturer_doc(lib, maker), plain_part.clone()],
            &[DocumentFile {
                name: "photo.png",
                bytes: &big_png,
            }],
        )
        .unwrap_err();
    assert_eq!(
        err,
        LibraryError::Document(DocumentError::TooLarge {
            name: "photo.png".into(),
            len: MAX_RASTER_BYTES + 1,
            limit: MAX_RASTER_BYTES,
        })
    );
    assert_eq!(
        err.to_string(),
        "photo.png is 16.1 MB. A document can be 16 MB at most."
    );
    assert_eq!(std::fs::read(dir.join("library.json")).unwrap(), manifest_before);
    assert!(!dir.join("assets").exists());

    // Oversized PDF (64 MiB + 1 byte).
    let mut big_pdf = b"%PDF-1.7\n".to_vec();
    big_pdf.resize(MAX_UNDERLAY_BYTES + 1, b' ');
    let err = reg
        .write_with_files(
            lib,
            &[manufacturer_doc(lib, maker), plain_part],
            &[DocumentFile {
                name: "catalogue.pdf",
                bytes: &big_pdf,
            }],
        )
        .unwrap_err();
    assert_eq!(
        err,
        LibraryError::Document(DocumentError::TooLarge {
            name: "catalogue.pdf".into(),
            len: MAX_UNDERLAY_BYTES + 1,
            limit: MAX_UNDERLAY_BYTES,
        })
    );
    assert_eq!(
        err.to_string(),
        "catalogue.pdf is 64.1 MB. A document can be 64 MB at most."
    );
    assert_eq!(std::fs::read(dir.join("library.json")).unwrap(), manifest_before);
    assert!(!dir.join("assets").exists());

    // A PartDocument naming a non-document AssetFormat (SVG) is refused with typed DocumentError.
    let svg_part = part_doc(
        lib,
        Uuid::from_u128(0x5002),
        "1.0.0",
        "EW-REF-2",
        maker,
        vec![file_doc(
            "Vector logo",
            DocumentKind::Picture,
            AssetRef {
                sha256: Sha256([0x11; 32]),
                format: AssetFormat::Svg,
                size: None,
            },
        )],
    );
    assert_eq!(
        reg.write_with_files(lib, &[manufacturer_doc(lib, maker), svg_part], &[]),
        Err(LibraryError::Document(DocumentError::UnsupportedFormat {
            name: "Vector logo".into(),
        }))
    );
    assert_eq!(std::fs::read(dir.join("library.json")).unwrap(), manifest_before);

    // Bytes whose sniffed format disagrees with the format the PartDocument claims (PNG bytes, Pdf record)
    // are refused before anything is written.
    let png = png_bytes(16, 16);
    let png_hash = Sha256(ew_format::sha256(&png));
    let mismatch_part = part_doc(
        lib,
        Uuid::from_u128(0x5003),
        "1.0.0",
        "EW-REF-3",
        maker,
        vec![file_doc(
            "Wrong kind",
            DocumentKind::Datasheet,
            AssetRef {
                sha256: png_hash,
                format: AssetFormat::Pdf,
                size: None,
            },
        )],
    );
    assert!(matches!(
        reg.write_with_files(
            lib,
            &[manufacturer_doc(lib, maker), mismatch_part],
            &[DocumentFile {
                name: "sheet.png",
                bytes: &png,
            }],
        ),
        Err(LibraryError::Format(FormatError::Damaged(_)))
    ));
    assert_eq!(std::fs::read(dir.join("library.json")).unwrap(), manifest_before);
    assert!(!dir.join("assets").exists());
    assert!(reg.documents(lib, Kind::Part).is_empty());
}

/// Restores directory permissions on drop so temporary test folders clean up even if an assertion panics.
#[cfg(unix)]
struct RestoreMode {
    path: PathBuf,
    mode: u32,
}

#[cfg(unix)]
impl Drop for RestoreMode {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(self.mode));
    }
}

/// Read-only libraries — the compiled-in starter, the starter parts, a community library, and a company
/// library opened read-only on disk — refuse writes without modifying anything.
#[test]
fn read_only_libraries_are_not_written() {
    let root = ew_testdir::Tmp::new("ew-lib-docs-readonly");
    let company_dir = root.join("company");
    let tiers = LibraryTiers::under(
        &root.join("data"),
        &root.join("cache"),
        Vec::new(),
        vec![company_dir.clone()],
    );

    // Seed a community-tier library on disk before opening the registry.
    let comm_dir = tiers.community.join("pack.ewlib");
    let comm_id = Uuid::from_u128(0x7001);
    std::fs::create_dir_all(&comm_dir).unwrap();
    let comm_manifest = LibManifest::new(comm_id, "pack", "Community pack", "CC0-1.0");
    std::fs::write(comm_dir.join("library.json"), comm_manifest.to_text()).unwrap();

    let mut reg = Registry::open(&tiers).unwrap();
    let pdf = pdf_bytes("readonly-test");
    let pdf_ref = check_document("ro.pdf", &pdf).unwrap();
    let file = DocumentFile {
        name: "ro.pdf",
        bytes: &pdf,
    };

    // Starter and starter-parts libraries are read-only.
    for ro_lib in [ew_schema::starter::LIBRARY, starter_parts_library(), comm_id] {
        let p = part_doc(
            ro_lib,
            Uuid::from_u128(0x7101),
            "1.0.0",
            "EW-RO-1",
            Uuid::from_u128(0x7100),
            vec![file_doc("Sheet", DocumentKind::Datasheet, pdf_ref)],
        );
        assert_eq!(
            reg.write_with_files(ro_lib, &[p], &[file]),
            Err(LibraryError::ReadOnly)
        );
    }
    assert!(!comm_dir.join("assets").exists());

    // A company library created, populated with one document, then made read-only on disk.
    let co_dir = company_dir.join("co.ewlib");
    let co_lib = reg.create(&co_dir, "co", "Company", "CC0-1.0").unwrap();
    let maker = Uuid::from_u128(0x7200);
    let p1 = part_doc(
        co_lib,
        Uuid::from_u128(0x7201),
        "1.0.0",
        "EW-CO-1",
        maker,
        vec![file_doc("Initial", DocumentKind::Datasheet, pdf_ref)],
    );
    reg.write_with_files(co_lib, &[manufacturer_doc(co_lib, maker), p1], &[file])
        .unwrap();

    #[cfg(unix)]
    {
        let manifest_before = std::fs::read(co_dir.join("library.json")).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&co_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let _restore = RestoreMode {
            path: co_dir.clone(),
            mode: 0o755,
        };
        drop(reg);
        let mut reg = Registry::open(&tiers).unwrap();
        // Reading still works on the read-only company library.
        assert_eq!(
            reg.document(&pdf_ref.sha256).unwrap(),
            (AssetFormat::Pdf, pdf.clone())
        );
        // Writing a new part and document is refused with ReadOnly and leaves nothing behind.
        let pdf2 = pdf_bytes("should-not-write");
        let pdf2_ref = check_document("ro2.pdf", &pdf2).unwrap();
        let p2 = part_doc(
            co_lib,
            Uuid::from_u128(0x7202),
            "1.0.0",
            "EW-CO-2",
            maker,
            vec![file_doc("Blocked", DocumentKind::Datasheet, pdf2_ref)],
        );
        assert_eq!(
            reg.write_with_files(
                co_lib,
                &[p2],
                &[DocumentFile {
                    name: "ro2.pdf",
                    bytes: &pdf2,
                }],
            ),
            Err(LibraryError::ReadOnly)
        );
        assert_eq!(
            std::fs::read(co_dir.join("library.json")).unwrap(),
            manifest_before
        );
        assert!(!co_dir.join(pdf2_ref.path()).exists());
    }
}

/// Simulates a crash after writing a new asset file and shard file, before `library.json` is atomically
/// replaced: the library opens cleanly at its prior generation without exposing uncommitted files, and the
/// next committed write cleans up the crash leftovers.
#[test]
fn crash_between_asset_file_and_manifest_leaves_openable_library_and_cleans_up() {
    let root = ew_testdir::Tmp::new("ew-lib-docs-crash");
    let tiers = LibraryTiers::under(&root.join("data"), &root.join("cache"), Vec::new(), Vec::new());
    let mut reg = Registry::open(&tiers).unwrap();
    let dir = tiers.user.join("mine.ewlib");
    let lib = reg.create(&dir, "mine", "My parts", "CC0-1.0").unwrap();

    let maker = Uuid::from_u128(0x1001);
    let item1 = Uuid::from_u128(0x8001);
    let pdf1 = pdf_bytes("committed-doc");
    let pdf1_ref = check_document("doc1.pdf", &pdf1).unwrap();
    reg.write_with_files(
        lib,
        &[
            manufacturer_doc(lib, maker),
            part_doc(
                lib,
                item1,
                "1.0.0",
                "EW-CR-1",
                maker,
                vec![file_doc("Committed", DocumentKind::Datasheet, pdf1_ref)],
            ),
        ],
        &[DocumentFile {
            name: "doc1.pdf",
            bytes: &pdf1,
        }],
    )
    .unwrap();
    assert_eq!(read_manifest(&dir).generation, 2);

    // Plant crash leftovers as if the process died after writing the new asset, shard and temp files,
    // before committing generation 3's `library.json`.
    let pdf2 = pdf_bytes("uncommitted-crash-doc");
    let pdf2_ref = check_document("doc2.pdf", &pdf2).unwrap();
    std::fs::write(dir.join(pdf2_ref.path()), &pdf2).unwrap();
    std::fs::write(dir.join("assets").join("ab.tmp-999"), b"partial").unwrap();
    std::fs::write(dir.join("parts").join("01.3.jsonl"), b"{}\n").unwrap();

    // Reopen: generation 2 opens cleanly, committed document works, uncommitted document is invisible.
    drop(reg);
    let mut reg = Registry::open(&tiers).unwrap();
    let info = reg.libraries().into_iter().find(|l| l.id == lib).unwrap();
    assert_eq!(info.generation, 2);
    assert_eq!(
        reg.document(&pdf1_ref.sha256).unwrap(),
        (AssetFormat::Pdf, pdf1.clone())
    );
    assert_eq!(reg.document(&pdf2_ref.sha256), Err(LibraryError::NotFound));

    // Next committed write cleans up the uncommitted asset, temp file and shard.
    let item3 = Uuid::from_u128(0x8003);
    let report = reg
        .write(
            lib,
            &[part_doc(lib, item3, "1.0.0", "EW-CR-3", maker, Vec::new())],
        )
        .unwrap();
    assert_eq!(report.generation, 3);
    assert!(report.removed.contains(&pdf2_ref.path()), "{:?}", report.removed);
    assert!(
        report.removed.contains(&"assets/ab.tmp-999".to_owned()),
        "{:?}",
        report.removed
    );
    assert!(
        report.removed.contains(&"parts/01.3.jsonl".to_owned()),
        "{:?}",
        report.removed
    );
    assert!(!dir.join(pdf2_ref.path()).exists());
    assert!(!dir.join("assets/ab.tmp-999").exists());
    assert!(!dir.join("parts/01.3.jsonl").exists());
    // Committed document is still intact.
    assert_eq!(
        reg.document(&pdf1_ref.sha256).unwrap(),
        (AssetFormat::Pdf, pdf1.clone())
    );

    // Simulate a stop AFTER the new manifest committed (generation 3) and BEFORE post-commit clean-up ran
    // (old generation-1 shard and a dropped document file still sitting on disk beside committed gen 3).
    let dropped_pdf = pdf_bytes("dropped-before-cleanup");
    let dropped_ref = check_document("dropped.pdf", &dropped_pdf).unwrap();
    std::fs::write(dir.join(dropped_ref.path()), &dropped_pdf).unwrap();
    std::fs::write(dir.join("parts/03.1.jsonl"), b"{}\n").unwrap();

    drop(reg);
    let mut reg = Registry::open(&tiers).unwrap();
    let info = reg.libraries().into_iter().find(|l| l.id == lib).unwrap();
    assert_eq!(info.generation, 3);
    assert_eq!(reg.document(&dropped_ref.sha256), Err(LibraryError::NotFound));
    assert_eq!(
        reg.document(&pdf1_ref.sha256).unwrap(),
        (AssetFormat::Pdf, pdf1.clone())
    );

    let item4 = Uuid::from_u128(0x8004);
    let report4 = reg
        .write(
            lib,
            &[part_doc(lib, item4, "1.0.0", "EW-CR-4", maker, Vec::new())],
        )
        .unwrap();
    assert_eq!(report4.generation, 4);
    assert!(
        report4.removed.contains(&dropped_ref.path()),
        "{:?}",
        report4.removed
    );
    assert!(
        report4.removed.contains(&"parts/03.1.jsonl".to_owned()),
        "{:?}",
        report4.removed
    );
    assert!(!dir.join(dropped_ref.path()).exists());
    assert!(!dir.join("parts/03.1.jsonl").exists());
    assert_eq!(reg.document(&pdf1_ref.sha256).unwrap(), (AssetFormat::Pdf, pdf1));
}

/// A 0.5.5-form library (no `assets/`, part lines without `documents`) opens unchanged and writes parts
/// without `documents` byte-for-byte without emitting `"documents"` or creating `assets/`.
#[test]
fn library_of_0_5_5_form_opens_and_writes_without_documents_unchanged() {
    let root = ew_testdir::Tmp::new("ew-lib-docs-compat");
    let tiers = LibraryTiers::under(&root.join("data"), &root.join("cache"), Vec::new(), Vec::new());
    let dir = tiers.user.join("legacy.ewlib");
    std::fs::create_dir_all(dir.join("parts")).unwrap();

    let lib = Uuid::from_u128(0x9000);
    let maker = Uuid::from_u128(0x9001);
    let item1 = Uuid::from_u128(0x9002);
    let mfr_line =
        format!(r#"{{"$k":"manufacturer","id":"{maker}","version":"1.0.0","key":"EWEX","name":"Example"}}"#);
    let part_line = format!(
        r#"{{"$k":"part","id":"{item1}","version":"1.0.0","meta":{{"licence":"CC0-1.0"}},"manufacturer":{{"library":"{lib}","item":"{maker}","version_req":"^1"}},"part_number":"EW-LEG-1","description":"Legacy part"}}"#
    );
    let mfr_bytes = format!("{mfr_line}\n").into_bytes();
    let part_bytes = format!("{part_line}\n").into_bytes();
    std::fs::write(dir.join("manufacturers.1.jsonl"), &mfr_bytes).unwrap();
    std::fs::write(dir.join("parts/02.1.jsonl"), &part_bytes).unwrap();

    let mut manifest = LibManifest::new(lib, "legacy", "Legacy library", "CC0-1.0");
    manifest
        .files
        .insert("manufacturers.1.jsonl".into(), ew_format::sha256(&mfr_bytes));
    manifest
        .files
        .insert("parts/02.1.jsonl".into(), ew_format::sha256(&part_bytes));
    std::fs::write(dir.join("library.json"), manifest.to_text()).unwrap();

    let mut reg = Registry::open(&tiers).unwrap();
    let info = reg.libraries().into_iter().find(|l| l.id == lib).unwrap();
    assert!(info.findings.is_empty(), "{:?}", info.findings);
    let docs = reg.documents(lib, Kind::Part);
    assert_eq!(docs.len(), 1);
    let LibDocument::Part(copy) = &docs[0] else {
        panic!("expected part");
    };
    assert!(copy.item.documents.is_empty());

    // Re-writing the exact same part reports unchanged and touches nothing.
    let report = reg.write(lib, &[docs[0].clone()]).unwrap();
    assert_eq!(report.unchanged, [item1]);
    assert!(report.written.is_empty());
    assert_eq!(report.generation, 1);

    // Adding a second part without documents keeps the shard free of `"documents"` and creates no `assets/`.
    let item2 = Uuid::from_u128(0x9102);
    let report = reg
        .write(
            lib,
            &[part_doc(lib, item2, "1.0.0", "EW-LEG-2", maker, Vec::new())],
        )
        .unwrap();
    assert_eq!(report.generation, 2);
    let shard = std::fs::read_to_string(dir.join("parts/02.2.jsonl")).unwrap();
    assert!(shard.lines().any(|l| l == part_line), "{shard}");
    assert!(!shard.contains("\"documents\""), "{shard}");
    assert!(!dir.join("assets").exists());
}

/// If an untouched record shard is truncated or damaged on disk (so its bytes no longer match its SHA-256 in
/// `library.json`), deleting a part in another shard conservatively keeps any shared document file rather than
/// dropping it based on a damaged scan.
#[test]
fn truncated_untouched_shard_keeps_referenced_document_conservatively() {
    let root = ew_testdir::Tmp::new("ew-lib-docs-damaged-shard");
    let tiers = LibraryTiers::under(&root.join("data"), &root.join("cache"), Vec::new(), Vec::new());
    let mut reg = Registry::open(&tiers).unwrap();
    let dir = tiers.user.join("mine.ewlib");
    let lib = reg.create(&dir, "mine", "My parts", "CC0-1.0").unwrap();

    let maker = Uuid::from_u128(0x1001);
    let part_a = Uuid::from_u128(0xa001);
    let part_b = Uuid::from_u128(0xa002);
    let manual = pdf_bytes("shared-manual-damaged-shard");
    let manual_ref = check_document("manual.pdf", &manual).unwrap();

    reg.write_with_files(
        lib,
        &[
            manufacturer_doc(lib, maker),
            part_doc(
                lib,
                part_a,
                "1.0.0",
                "EW-DMG-1",
                maker,
                vec![file_doc("Manual", DocumentKind::Manual, manual_ref)],
            ),
            part_doc(
                lib,
                part_b,
                "1.0.0",
                "EW-DMG-2",
                maker,
                vec![file_doc("Manual", DocumentKind::Manual, manual_ref)],
            ),
        ],
        &[DocumentFile {
            name: "manual.pdf",
            bytes: &manual,
        }],
    )
    .unwrap();

    // Truncate part_b's shard (`parts/02.2.jsonl`) on disk without updating `library.json`.
    let shard_b = dir.join("parts/02.2.jsonl");
    assert!(shard_b.is_file());
    std::fs::write(&shard_b, b"").unwrap();

    // Removing part_a must NOT delete the manual, because part_b's shard failed its hash check.
    let report = reg.remove(lib, Kind::Part, &[part_a]).unwrap();
    assert_eq!(report.deleted, [part_a]);
    assert!(
        !report.removed.contains(&manual_ref.path()),
        "{:?}",
        report.removed
    );
    assert!(dir.join(manual_ref.path()).is_file());
    assert!(read_manifest(&dir).files.contains_key(&manual_ref.path()));
    assert_eq!(
        reg.document(&manual_ref.sha256).unwrap(),
        (AssetFormat::Pdf, manual)
    );
}

/// Major 1 reproduction: a file whose bytes are not a PDF (even with a matching SHA-256 in `library.json` and
/// named `assets/<sha256>.pdf`) must be refused by `Registry::document` and must not be copied to another
/// library by `Registry::write`.
#[test]
fn document_read_and_cross_library_copy_refuse_non_document_content_disguised_as_pdf() {
    let root = ew_testdir::Tmp::new("ew-lib-docs-sniff-read");
    let company_dir = root.join("company");
    let tiers = LibraryTiers::under(
        &root.join("data"),
        &root.join("cache"),
        Vec::new(),
        vec![company_dir.clone()],
    );
    let mut reg = Registry::open(&tiers).unwrap();
    let src_dir = company_dir.join("untrusted.ewlib");
    let dst_dir = tiers.user.join("mine.ewlib");
    let _src = reg.create(&src_dir, "untrusted", "Untrusted", "CC0-1.0").unwrap();
    let dst = reg.create(&dst_dir, "mine", "My parts", "CC0-1.0").unwrap();

    // Plant an executable named `assets/<sha256>.pdf` with a matching manifest hash directly in `untrusted.ewlib`.
    let fake_bytes = b"MZ\x90\x00not a pdf at all";
    let fake_hash = ew_format::sha256(fake_bytes);
    let fake_ref = AssetRef {
        sha256: Sha256(fake_hash),
        format: AssetFormat::Pdf,
        size: None,
    };
    std::fs::create_dir_all(src_dir.join("assets")).unwrap();
    std::fs::write(src_dir.join(fake_ref.path()), fake_bytes).unwrap();
    let mut manifest = read_manifest(&src_dir);
    manifest.generation += 1;
    manifest.files.insert(fake_ref.path(), fake_hash);
    std::fs::write(src_dir.join("library.json"), manifest.to_text()).unwrap();

    drop(reg);
    let mut reg = Registry::open(&tiers).unwrap();

    // Reading through `Registry::document` must refuse because content sniffing rejects it.
    assert!(
        matches!(
            reg.document(&fake_ref.sha256),
            Err(LibraryError::Format(FormatError::Damaged(_)))
        ),
        "expected Damaged refusal on disguised executable, got {:?}",
        reg.document(&fake_ref.sha256)
    );

    // Copying a part naming that hash via `Registry::write` must also refuse and write nothing to `dst`.
    let maker = Uuid::from_u128(0xb001);
    let item = Uuid::from_u128(0xb002);
    let copied = part_doc(
        dst,
        item,
        "1.0.0",
        "EW-SNF-1",
        maker,
        vec![file_doc("Disguised", DocumentKind::Datasheet, fake_ref)],
    );
    assert!(
        matches!(
            reg.write(dst, &[manufacturer_doc(dst, maker), copied]),
            Err(LibraryError::Format(FormatError::Damaged(_)))
        ),
        "cross-library copy must refuse disguised executable"
    );
    assert!(!dst_dir.join(fake_ref.path()).exists());
}

/// Major 2 reproduction: writing a part with a non-`http(s)://` URL (or whitespace / control characters / empty
/// host) is refused before anything is written.
#[test]
fn write_refuses_non_web_addresses() {
    let root = ew_testdir::Tmp::new("ew-lib-docs-bad-url");
    let tiers = LibraryTiers::under(&root.join("data"), &root.join("cache"), Vec::new(), Vec::new());
    let mut reg = Registry::open(&tiers).unwrap();
    let dir = tiers.user.join("mine.ewlib");
    let lib = reg.create(&dir, "mine", "My parts", "CC0-1.0").unwrap();
    let manifest_before = std::fs::read(dir.join("library.json")).unwrap();

    let maker = Uuid::from_u128(0xc001);
    let bad_urls = [
        "",
        "http://",
        "https://",
        "file:///etc/passwd",
        "javascript:alert(1)",
        r"\\server\share\doc.pdf",
        "ftp://example.invalid/manual.pdf",
        "https://example.invalid/has space.pdf",
        "https://example.invalid/line\nbreak",
        "https://example.invalid/ctrl\x00char",
    ];
    for (idx, bad_url) in bad_urls.iter().enumerate() {
        let item = Uuid::from_u128(0xc100 + idx as u128);
        let p = part_doc(
            lib,
            item,
            "1.0.0",
            &format!("EW-URL-{idx}"),
            maker,
            vec![url_doc("Link", DocumentKind::Datasheet, bad_url)],
        );
        let err = reg
            .write(lib, &[manufacturer_doc(lib, maker), p])
            .expect_err(&format!("expected refusal for url {bad_url:?}"));
        assert_eq!(
            err,
            LibraryError::Format(FormatError::Invalid {
                item,
                error: Box::new(SchemaError::Cause {
                    path: "/documents/0/url".into(),
                    cause: Cause::Value(ValueCause::WebAddress),
                }),
            }),
            "for {bad_url:?}"
        );
        assert_eq!(std::fs::read(dir.join("library.json")).unwrap(), manifest_before);
    }

    // A library already holding a non-http(s) URL on disk still opens cleanly on read.
    let legacy_dir = tiers.user.join("legacy-url.ewlib");
    let legacy_lib = Uuid::from_u128(0xc900);
    let legacy_item = Uuid::from_u128(0xc902);
    std::fs::create_dir_all(legacy_dir.join("parts")).unwrap();
    let part_line = format!(
        r#"{{"$k":"part","id":"{legacy_item}","version":"1.0.0","manufacturer":{{"library":"{legacy_lib}","item":"{maker}","version_req":"^1"}},"part_number":"EW-LEGACY-URL","documents":[{{"title":"Old FTP","url":"ftp://example.invalid/old.pdf"}}]}}"#
    );
    let part_bytes = format!("{part_line}\n").into_bytes();
    std::fs::write(legacy_dir.join("parts/02.1.jsonl"), &part_bytes).unwrap();
    let mut legacy_manifest = LibManifest::new(legacy_lib, "legacy-url", "Legacy URL", "CC0-1.0");
    legacy_manifest
        .files
        .insert("parts/02.1.jsonl".into(), ew_format::sha256(&part_bytes));
    std::fs::write(legacy_dir.join("library.json"), legacy_manifest.to_text()).unwrap();

    drop(reg);
    let reg = Registry::open(&tiers).unwrap();
    let docs = reg.documents(legacy_lib, Kind::Part);
    assert_eq!(docs.len(), 1);
    let LibDocument::Part(copy) = &docs[0] else {
        panic!("expected part");
    };
    assert_eq!(
        copy.item.documents[0].url.as_deref(),
        Some("ftp://example.invalid/old.pdf")
    );
}
