// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What a hole's text form and its kind's word mean, when a front is round, and where a fork names what it was made
//! from. That the members of surfaces, holes and parts are read and written is `typed_members`.

use crate::common;

use common::fill;
use ew_schema::{Cutout, FrontShape, Gland, Hole, HoleKind, HoleParseError, LibDocument, MechData, Screw};
use ew_units::Nm;

const MM: i64 = 1_000_000;

/// A hole kind's word is the member that names it in a hole's stored form, and names the kind back.
#[test]
fn a_hole_kinds_word_names_its_stored_form() {
    for (kind, text) in [
        (HoleKind::Round, "4.5"),
        (HoleKind::Fixing, "M5"),
        (HoleKind::Cutout, "22"),
        (HoleKind::Gland, "M20"),
        (HoleKind::Rect, "92 x 92"),
    ] {
        let json = serde_json::to_value(Hole::parse(kind, text).unwrap()).unwrap();
        let stored = json
            .as_object()
            .and_then(|o| o.keys().next().cloned())
            .or_else(|| json.as_str().map(str::to_owned))
            .unwrap();
        assert_eq!(stored, kind.word(), "{json}");
        assert_eq!(HoleKind::of_word(kind.word()), Some(kind));
    }
}

/// Round only where the width is the height.
#[test]
fn a_front_is_round_only_where_it_is_square() {
    let mut m = MechData {
        width: Some(Nm(30 * MM)),
        height: Some(Nm(30 * MM)),
        front_shape: Some(FrontShape::Round),
        ..MechData::default()
    };
    assert!(m.front_is_round());
    m.height = Some(Nm(40 * MM));
    assert!(!m.front_is_round());
    m.height = m.width;
    m.front_shape = Some(FrontShape::Rectangle);
    assert!(!m.front_is_round());
    m.front_shape = Some(FrontShape::Round);
    m.width = None;
    m.height = None;
    assert!(!m.front_is_round(), "no size, no circle");
}

/// The one parser of a hole's text form, by kind.
#[test]
fn a_hole_parses_by_its_kind() {
    let mm = |n: i64| Nm(n * MM);
    for (kind, text, hole) in [
        (HoleKind::Cutout, "22 mm", Hole::Cutout(Cutout::D22)),
        (HoleKind::Cutout, "Ø 30", Hole::Cutout(Cutout::D30)),
        (HoleKind::Fixing, "M5", Hole::Fixing(Screw::M5)),
        (HoleKind::Gland, "m20", Hole::Gland(Gland::M20)),
        (HoleKind::Round, "Ø 4.5", Hole::Round { d: Nm(4_500_000) }),
        (HoleKind::Round, "4,5", Hole::Round { d: Nm(4_500_000) }),
        (HoleKind::Round, "6 mm", Hole::Round { d: mm(6) }),
        (
            HoleKind::Rect,
            "92 × 92 R 2",
            Hole::Rect {
                w: mm(92),
                h: mm(92),
                r: Some(mm(2)),
            },
        ),
        (
            HoleKind::Rect,
            "92x92",
            Hole::Rect {
                w: mm(92),
                h: mm(92),
                r: None,
            },
        ),
        (
            HoleKind::Rect,
            "92 x 45, R 2",
            Hole::Rect {
                w: mm(92),
                h: mm(45),
                r: Some(mm(2)),
            },
        ),
    ] {
        assert_eq!(Hole::parse(kind, text), Ok(hole.clone()), "{text}");
        assert_eq!(
            Hole::parse(kind, &hole.to_string()),
            Ok(hole),
            "the text form reads back"
        );
    }
    assert_eq!(
        Hole::parse(HoleKind::Fixing, "M7"),
        Err(HoleParseError::NotAScrew { text: "M7".into() })
    );
    assert_eq!(
        Hole::parse(HoleKind::Cutout, "25 mm"),
        Err(HoleParseError::NotACutout { text: "25 mm".into() })
    );
    assert_eq!(
        Hole::parse(HoleKind::Gland, "M22"),
        Err(HoleParseError::NotAGland { text: "M22".into() })
    );
    assert_eq!(
        Hole::parse(HoleKind::Round, "-3"),
        Err(HoleParseError::NotPositive)
    );
    assert_eq!(
        Hole::parse(HoleKind::Round, "0"),
        Err(HoleParseError::NotPositive)
    );
    assert_eq!(
        Hole::parse(HoleKind::Round, "wide"),
        Err(HoleParseError::NoNumber)
    );
    assert_eq!(
        Hole::parse(HoleKind::Rect, "92"),
        Err(HoleParseError::NotRect { text: "92".into() })
    );
    assert_eq!(
        Hole::parse(HoleKind::Rect, "0 × 92"),
        Err(HoleParseError::NotPositive)
    );
}

/// A project's own copy as an earlier build saved it, with `meta.source.fork_of` written by hand: `fork_of` reads its
/// library, item and version, and `set_fork_of` writes the same bytes again.
#[test]
fn a_fork_saved_before_reads_and_writes_its_fork_of_as_it_was() {
    let line = fill(concat!(
        r#"{"$k":"part","id":"@PART_MECH","library_id":"@LIB","item_id":"@ITEM_PSU","version":"0.1.1","sha256":"@HASH","#,
        r#""meta":{"source":{"fork_of":{"item":"79825947-aa61-5360-8e00-c535c2db0168","#,
        r#""library":"75d07cef-7a38-5814-a2ca-4610c08d9a8b","version":"0.1.1"}}},"#,
        r#""manufacturer":{"library":"@LIB","item":"@ITEM_MFR","version_req":"^0.1"},"part_number":"EW-GEN-FER-1.5"}"#
    ));
    let doc: LibDocument = serde_json::from_str(&line).unwrap();
    assert_eq!(serde_json::to_string(&doc).unwrap(), line, "not canonical");
    let LibDocument::Part(mut copy) = doc else {
        panic!("a part")
    };
    let fork = copy.item.meta.fork_of().expect("a fork");
    assert_eq!(
        (
            fork.library.to_string().as_str(),
            fork.item.to_string().as_str(),
            fork.version.as_str()
        ),
        (
            "75d07cef-7a38-5814-a2ca-4610c08d9a8b",
            "79825947-aa61-5360-8e00-c535c2db0168",
            "0.1.1"
        )
    );
    copy.item.meta.extra.clear();
    assert!(copy.item.meta.fork_of().is_none());
    copy.item.meta.set_fork_of(&fork);
    assert_eq!(serde_json::to_string(&LibDocument::Part(copy)).unwrap(), line);
}
