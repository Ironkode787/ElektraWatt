// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The doc 14 §11 limits of an element definition: they refuse the text before the parser sees it, and the importer
//! applies its own preset of them. What counts against each limit is tested in `src/xml.rs`, the caps on findings
//! and style pairs in `src/prims`.

use ew_ids::{Id, Uuid};
use ew_import_qet::{ElementSource, QetElementImporter, read_element};
use ew_interop_api::{ImportContext, ImportError, ImportInput, LimitWhat, Limits, LineageInfo};

/// Every limit of the XML refuses a text above it. The text breaks off, so a parser that ran first would refuse it as
/// malformed.
#[test]
fn a_text_above_a_limit_is_refused_before_it_is_parsed() {
    let d = Limits::default();
    let cases = [
        (
            Limits { max_xml_depth: 2, ..d },
            "<a><b>",
            ImportError::limit(LimitWhat::XmlDepth, 2),
        ),
        (
            Limits { max_xml_nodes: 2, ..d },
            "<a/><a/>",
            ImportError::limit(LimitWhat::XmlNodeCount, 2),
        ),
        (
            Limits {
                max_xml_attributes_per_element: 1,
                ..d
            },
            "<a x='1' y='2'/>",
            ImportError::limit(LimitWhat::XmlAttributesPerElement, 1),
        ),
        (
            Limits {
                max_xml_attributes: 2,
                ..d
            },
            "<a x='1' y='2'/><a x='3'/>",
            ImportError::limit(LimitWhat::XmlAttributeCount, 2),
        ),
        (
            Limits {
                max_xml_attribute_work: 4,
                ..d
            },
            "<a x='1' y='2'/><a x='3'/>",
            ImportError::limit(LimitWhat::XmlAttributeWork, 4),
        ),
        (
            Limits { max_text_bytes: 3, ..d },
            "four",
            ImportError::limit(LimitWhat::XmlTextNode, 3),
        ),
        (
            Limits {
                max_xml_nodes: 2,
                max_xml_attributes: 2,
                ..d
            },
            "<!--<<<<<-->",
            ImportError::limit(LimitWhat::XmlMarkupCharacters, 6),
        ),
    ];
    let lineage = LineageInfo {
        id: Id::from_uuid(Uuid::from_u128(1)),
        namespace: Uuid::from_u128(2),
    };
    for (limits, body, refusal) in cases {
        let text = format!("<definition>{body}<open");
        let source = ElementSource::new("x.elmt", None).unwrap();
        let project = Id::from_uuid(Uuid::from_u128(1));
        let read = read_element(&text, &source, &lineage, project, &limits, &|_| None);
        assert_eq!(read.err(), Some(refusal), "{body}");
    }
}

/// The importer reads an element under the element-definition preset, whatever wider limits its context has: at the
/// shipped limits a flood of nodes and an oversized file are refused by the preset's figures.
#[test]
fn the_importer_applies_the_element_preset() {
    let preset = Limits::element_definition();
    let flood = format!(
        "<definition type=\"element\">{}</definition>",
        "<x/>".repeat(preset.max_xml_nodes as usize)
    );
    let oversized = vec![b' '; usize::try_from(preset.max_input_bytes).unwrap() + 1];
    for (bytes, what, limit) in [
        (
            flood.into_bytes(),
            LimitWhat::XmlNodeCount,
            u64::from(preset.max_xml_nodes),
        ),
        (oversized, LimitWhat::InputSize, preset.max_input_bytes),
    ] {
        let input = ImportInput::new("x.elmt", bytes).unwrap();
        let mut ctx = ImportContext::new(Id::from_uuid(Uuid::from_u128(1)));
        let read = QetElementImporter::default().import(&input, &mut ctx);
        assert_eq!(read.err(), Some(ImportError::limit(what, limit)));
    }
}
