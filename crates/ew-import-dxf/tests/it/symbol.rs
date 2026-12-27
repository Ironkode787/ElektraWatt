// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The DXF→symbol wizard's automatic steps (doc 14 §6.2, FR-IMP-034) and the part outline (FR-IMP-035).

use ew_import_dxf::{Unit, outline, symbols};
use ew_interop_api::Limits;
use ew_interop_api::ew_schema::{Colour, Dir4, Primitive};
use ew_units::{Grid, Nm, Pt2};

use crate::common::Dxf;

/// A drawing with block `B`: a 12 × 8 rectangle, and `extra` pairs inside the block.
fn block(extra: &[(i32, &str)]) -> Vec<u8> {
    let mut d = Dxf::new("AC1015", Some(4));
    d.section("BLOCKS");
    d.ps(&[(0, "BLOCK"), (8, "0"), (2, "B"), (70, "2"), (10, "0"), (20, "0")]);
    d.ps(&[
        (0, "LWPOLYLINE"),
        (8, "0"),
        (90, "4"),
        (70, "1"),
        (10, "0"),
        (20, "0"),
        (10, "12"),
        (20, "0"),
    ]);
    d.ps(&[(10, "12"), (20, "8"), (10, "0"), (20, "8")]);
    d.ps(extra);
    d.ps(&[(0, "ENDBLK"), (8, "0")]);
    d.end();
    d.ascii()
}

fn attdef<'a>(tag: &'a str, x: &'a str, y: &'a str, default: &'a str) -> Vec<(i32, &'a str)> {
    vec![
        (0, "ATTDEF"),
        (8, "0"),
        (10, x),
        (20, y),
        (40, "1"),
        (1, default),
        (2, tag),
        (70, "1"),
    ]
}

/// A block's text takes the built-in style nearest its height, as a page's does, and its filled area and its dot take
/// the colour of their layer, so that they follow the theme.
#[test]
fn a_blocks_text_takes_the_nearest_style_and_its_fills_are_by_layer() {
    let mut extra = Vec::new();
    for (height, text) in [("4", "Titel"), ("2.3", "Hinweis")] {
        extra.extend([
            (0, "TEXT"),
            (8, "0"),
            (10, "1"),
            (20, "1"),
            (40, height),
            (1, text),
        ]);
    }
    extra.extend([(0, "SOLID"), (8, "0"), (10, "2"), (20, "2"), (11, "3"), (21, "2")]);
    extra.extend([(12, "2"), (22, "3"), (13, "3"), (23, "3")]);
    extra.extend([(0, "POINT"), (8, "0"), (10, "6"), (20, "6")]);
    let s = symbols(&block(&extra), &Limits::default(), None, Grid::MM4, "v.dxf").unwrap();
    let styles: Vec<&str> = (s[0].graphics.iter())
        .filter_map(|p| match p {
            Primitive::Text(t) => t.style.as_ref().map(|s| s.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(styles, ["box.title", "text.normal"]);
    let fills: Vec<&Colour> = (s[0].graphics.iter())
        .filter_map(|p| match p {
            Primitive::Polygon(p) => p.fill.as_ref(),
            Primitive::Circle(c) => c.fill.as_ref(),
            _ => None,
        })
        .collect();
    assert_eq!(fills, [&Colour::ByLayer, &Colour::ByLayer], "{:?}", s[0].graphics);
}

#[test]
fn pin_attribute_definitions_become_four_points_on_the_grid_with_their_directions_and_the_tag_slot() {
    let mut extra = Vec::new();
    for (tag, x, y) in [
        ("PIN1", "0", "4"),
        ("PIN2", "12", "4"),
        ("PIN_3", "4", "0"),
        ("PIN4", "8", "8"),
    ] {
        extra.extend(attdef(tag, x, y, ""));
    }
    extra.extend(attdef("TAG", "0", "10", "-K?"));
    let s = symbols(&block(&extra), &Limits::default(), None, Grid::MM4, "v.dxf").unwrap();
    assert_eq!(s.len(), 1);
    let b = &s[0];
    let p = |x: i64, y: i64| Pt2::new(Nm(x * 1_000_000), Nm(y * 1_000_000));
    let pins: Vec<(&str, Pt2, &Dir4)> = b
        .pins
        .iter()
        .map(|p| (p.designation.as_str(), p.pos, &p.dir))
        .collect();
    // y down in the symbol frame: the drawing's y = 8 is −8.
    assert_eq!(
        pins,
        [
            ("1", p(0, -4), &Dir4::Left),
            ("2", p(12, -4), &Dir4::Right),
            ("3", p(4, 0), &Dir4::Down),
            ("4", p(8, -8), &Dir4::Up),
        ]
    );
    assert_eq!(b.tag.as_ref().map(|t| t.pos), Some(p(0, -10)));
    assert!(b.entries.is_empty(), "{:?}", b.entries);
}

#[test]
fn points_on_a_connection_layer_are_the_fallback_and_a_point_off_the_grid_is_snapped_and_reported() {
    let extra = [
        (0, "POINT"),
        (8, "CONN"),
        (10, "0"),
        (20, "3"),
        (0, "CIRCLE"),
        (8, "EW-CP"),
        (10, "12"),
        (20, "4"),
        (40, "0.5"),
    ];
    let s = symbols(&block(&extra), &Limits::default(), None, Grid::MM4, "v.dxf").unwrap();
    let b = &s[0];
    assert_eq!(b.pins.len(), 2);
    assert_eq!(
        b.pins[0].pos,
        Pt2::new(Nm(0), Nm(-4_000_000)),
        "(0, 3) snaps to (0, 4) on the 4 mm grid"
    );
    let snapped: Vec<String> = b.entries.iter().map(|e| e.code.to_string()).collect();
    assert_eq!(snapped, ["EW-IMP-256"]);
}

#[test]
fn a_block_without_connection_points_says_so() {
    let s = symbols(&block(&[]), &Limits::default(), None, Grid::MM4, "v.dxf").unwrap();
    assert!(s[0].pins.is_empty());
    assert_eq!(s[0].entries[0].code.to_string(), "EW-IMP-004");
}

/// The outline's own drawing says nothing beside it; without a unit, with a line on a frozen layer and a solid the
/// reader does not take, it says each, but nothing of the font of a text, which is no outline.
#[test]
fn the_outline_is_in_the_part_frame_from_the_lower_left_corner_and_says_what_it_left_out() {
    let mut d = Dxf::new("AC1015", Some(4));
    d.section("ENTITIES");
    d.ps(&[
        (0, "LWPOLYLINE"),
        (8, "0"),
        (90, "4"),
        (70, "1"),
        (10, "100"),
        (20, "50"),
        (10, "145"),
        (20, "50"),
    ]);
    d.ps(&[(10, "145"), (20, "140"), (10, "100"), (20, "140")]);
    d.end();
    let front = outline(&d.ascii(), &Limits::default(), None, "v.dxf").unwrap();
    let mm = |x: i64, y: i64| Pt2::new(Nm(x * 1_000_000), Nm(y * 1_000_000));
    assert_eq!(
        front.lines,
        [vec![mm(0, 0), mm(45, 0), mm(45, 90), mm(0, 90), mm(0, 0)]]
    );
    assert!(front.entries.is_empty(), "{:?}", front.entries);

    let mut d = Dxf::new("AC1015", None);
    d.section("TABLES");
    d.ps(&[
        (0, "TABLE"),
        (2, "LAYER"),
        (0, "LAYER"),
        (2, "OLD"),
        (70, "1"),
        (62, "7"),
    ]);
    d.ps(&[(0, "ENDTAB")]).end();
    d.section("ENTITIES");
    for layer in ["0", "OLD"] {
        d.ps(&[
            (0, "LINE"),
            (8, layer),
            (10, "0"),
            (20, "0"),
            (11, "2"),
            (21, "0"),
        ]);
    }
    d.ps(&[(0, "3DSOLID"), (8, "0")]);
    d.ps(&[(0, "TEXT"), (8, "0"), (10, "0"), (20, "0"), (40, "1"), (1, "A1")]);
    d.end();
    let front = outline(&d.ascii(), &Limits::default(), Some(Unit::Inch), "v.dxf").unwrap();
    assert_eq!(front.lines, [vec![mm(0, 0), Pt2::new(Nm(50_800_000), Nm(0))]]);
    let codes: Vec<String> = front.entries.iter().map(|e| e.code.to_string()).collect();
    assert_eq!(codes, ["EW-IMP-251", "EW-IMP-004", "EW-IMP-253"]);
}

/// A filled area is outline by its boundary: a solid hatch with a hole gives both loops, its outer one first and the
/// extents' corner, and a `SOLID` its own.
#[test]
fn a_filled_area_gives_its_boundary_to_the_outline() {
    let mut d = Dxf::new("AC1015", Some(4));
    d.section("ENTITIES");
    d.ps(&[(0, "HATCH"), (8, "0"), (2, "SOLID"), (70, "1"), (91, "2")]);
    for (path, lo, hi) in [("3", "0", "20"), ("2", "5", "15")] {
        d.ps(&[(92, path), (72, "0"), (73, "1"), (93, "4")]);
        d.ps(&[(10, lo), (20, lo), (10, hi), (20, lo)]);
        d.ps(&[(10, hi), (20, hi), (10, lo), (20, hi), (97, "0")]);
    }
    d.ps(&[(75, "0"), (76, "1"), (98, "0")]);
    d.ps(&[(0, "SOLID"), (8, "0"), (10, "30"), (20, "0")]);
    d.ps(&[(11, "40"), (21, "0"), (12, "30"), (22, "10")]);
    d.end();
    let front = outline(&d.ascii(), &Limits::default(), None, "v.dxf").unwrap();
    let mm = |x: i64, y: i64| Pt2::new(Nm(x * 1_000_000), Nm(y * 1_000_000));
    let square = |lo, hi| vec![mm(lo, lo), mm(hi, lo), mm(hi, hi), mm(lo, hi), mm(lo, lo)];
    let triangle = vec![mm(30, 0), mm(40, 0), mm(30, 10), mm(30, 0)];
    assert_eq!(front.lines, [square(0, 20), square(5, 15), triangle]);
    assert!(front.entries.is_empty(), "{:?}", front.entries);
}
