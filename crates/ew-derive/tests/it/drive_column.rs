// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column of Drive a cylinder (doc 11 §7.1 rules 1 to 8, 11): where its pieces and tubes stand, in grid steps
//! above a valve, read from the symbols' own ports (symbols a person drew, never a starter part's name).

use ew_derive::drive_column::{
    AreaSide, Column, ColumnChoice, ColumnMisfit, ColumnSymbol, ColumnTexts, Extends, FitItem, FitOwner,
    FitShape, Misfit, Piece, Speed, TubeEnd, ValveFrame, column_fit,
};
use ew_ids::Id;
use ew_schema::{Dir4, FluidPortRole, SymbolDef};
use ew_units::{Grid, Nm, Orient2, Pt2, Rect};

const MM: i64 = 1_000_000;
/// The em of a port's name and of a tube's number in a new project.
const EM: i64 = 1_852_083;

/// The column of `c` on `f` with no texts to make room for.
fn drive_column(f: &ValveFrame, c: &ColumnChoice<'_>) -> Result<Column, ColumnMisfit> {
    ew_derive::drive_column::drive_column(f, c, &ColumnTexts::default())
}

/// A symbol on `grid` with a rectangle `body` (mm) and CPs `(fn_cp, x mm, y mm, dir)`.
fn symbol(grid: Grid, body: [i64; 4], cps: &[(u16, i64, i64, &str)]) -> SymbolDef {
    // A whole number of 4 mm steps is that many steps of `grid`; the rest in proportion.
    let scale = |v: i64| {
        if v % (4 * MM) == 0 {
            grid.at(v / (4 * MM)).unwrap().0
        } else {
            i64::try_from(
                i128::from(v) * i128::from(grid.num()) / (i128::from(grid.den()) * i128::from(4 * MM)),
            )
            .unwrap()
        }
    };
    let cps: Vec<serde_json::Value> = cps
        .iter()
        .enumerate()
        .map(|(i, (f, x, y, d))| {
            serde_json::json!({ "idx": i, "fn_cp": f, "pos": [scale(x * MM), scale(y * MM)], "dir": d,
                "discipline": "pneumatic" })
        })
        .collect();
    serde_json::from_value(serde_json::json!({
        "fndef": { "library": "7202fd8b-1024-4bf1-9e99-670772eaa589", "item": "3e54d172-19a6-5704-9be8-3c21d992112d", "version_req": "^0.1" },
        "grid": { "num": grid.num(), "den": grid.den() },
        "graphics": [{ "rect": { "rect": [[scale(body[0] * MM), scale(body[1] * MM)],
            [scale(body[2] * MM), scale(body[3] * MM)]], "stroke": { "pen": "p026" } } }],
        "cps": cps,
    }))
    .unwrap()
}

/// A 5/2 valve a person drew on `grid`: ports 4 and 2 up on its top edge two steps apart, 5, 1 and 3 down below.
fn valve(grid: Grid) -> SymbolDef {
    symbol(
        grid,
        [0, 0, 36, 16],
        &[
            (0, 24, 16, "down"),
            (1, 28, 0, "up"),
            (2, 28, 16, "down"),
            (3, 20, 0, "up"),
            (4, 20, 16, "down"),
        ],
    )
}

/// The roles of [`valve`]'s CPs.
const ROLES: [(u16, FluidPortRole); 5] = [
    (0, FluidPortRole::Supply1),
    (1, FluidPortRole::Working2),
    (2, FluidPortRole::Exhaust3),
    (3, FluidPortRole::Working4),
    (4, FluidPortRole::Exhaust5),
];

/// A cylinder a person drew standing, its ports A and B on its left three steps apart, pointing left; its rod down.
fn cylinder(grid: Grid) -> SymbolDef {
    symbol(grid, [2, 2, 8, 24], &[(0, 0, 4, "left"), (1, 0, 16, "left")])
}

/// A one-way flow control (or a throttle) drawn lying: port 1 left, port 2 right, four steps apart.
fn flow_control(grid: Grid) -> SymbolDef {
    symbol(grid, [2, 2, 14, 14], &[(0, 0, 8, "left"), (1, 16, 8, "right")])
}

/// [`flow_control`] with its ports' names where the starter's symbol stands them: a millimetre past each port and
/// three above its line.
fn named_flow_control(grid: Grid) -> SymbolDef {
    let mut fc = flow_control(grid);
    let name = |cp: usize, past: i64, align: &str| -> ew_schema::TextSlot {
        let at = fc.cps.as_slice()[cp].pos;
        serde_json::from_value(serde_json::json!({ "kind": { "cp_designation": cp },
            "pos": [at.x.0 + past, at.y.0 - 3 * MM], "align": align, "visible": true }))
        .unwrap()
    };
    let names = [name(0, -MM, "middle_right"), name(1, MM, "middle_left")];
    fc.text_slots.extend(names);
    fc
}

/// The frame of [`valve`] at `pos` on `grid`.
fn frame(grid: Grid, symbol: &SymbolDef, pos: Pt2, orient: Orient2) -> ValveFrame {
    ValveFrame::of_symbol(
        Id::from_uuid(ew_ids::Uuid::from_u128(1)),
        grid,
        symbol,
        (pos, orient),
        &ROLES,
        Nm(EM),
    )
}

/// The grid column and row (counted upward from the valve's working ports) of `p`.
fn steps(grid: Grid, f: &ValveFrame, p: Pt2) -> (i64, i64) {
    let w4 = f.port(&FluidPortRole::Working4).unwrap().at;
    (grid.snap(p.x) - grid.snap(w4.x), grid.snap(w4.y) - grid.snap(p.y))
}

/// Where `piece`'s port `idx` stands, in steps from W4 and row 0.
fn port_steps(
    grid: Grid,
    f: &ValveFrame,
    column: &ew_derive::drive_column::Column,
    end: TubeEnd,
) -> (i64, i64) {
    let tube = column.tubes.iter().find(|t| t.a == end || t.b == end).unwrap();
    let at = if tube.a == end {
        tube.route[0]
    } else {
        *tube.route.last().unwrap()
    };
    steps(grid, f, at)
}

const AT: Pt2 = Pt2::new(Nm(100 * MM), Nm(200 * MM));
const A: [u16; 2] = [0, 1];

fn choice<'a>(
    act: &'a SymbolDef,
    extends: Extends,
    speed: Speed,
    fc: Option<&'a SymbolDef>,
) -> ColumnChoice<'a> {
    ColumnChoice {
        actuator: ColumnSymbol {
            symbol: act,
            ports: &A,
        },
        extends,
        speed,
        speed_symbol: fc.map(|s| ColumnSymbol { symbol: s, ports: &A }),
        joint: false,
    }
}

/// Rules 2 to 5 on a 5/2 valve, on the 4 mm grid and on the QET 10 px grid alike: the cylinder lies (turned a quarter
/// counter-clockwise), port A on W4, port B three steps right, its lowest point on row 4; line A runs straight, line B
/// turns across at row 1 from W2.
#[test]
fn a_lying_cylinder_stands_with_port_a_over_port_4() {
    for grid in [Grid::MM4, Grid::QET_10PX] {
        let (v, c) = (valve(grid), cylinder(grid));
        let at = Pt2::new(
            grid.at(grid.snap(AT.x)).unwrap(),
            grid.at(grid.snap(AT.y)).unwrap(),
        );
        let f = frame(grid, &v, at, Orient2::R0);
        let column = drive_column(&f, &choice(&c, Extends::With14, Speed::None, None)).unwrap();
        assert_eq!(column.placed.len(), 1);
        assert_eq!(column.placed[0].orient, Orient2::R270, "{grid:?}");
        assert_eq!(
            port_steps(grid, &f, &column, TubeEnd::Piece(Piece::Actuator, 0)),
            (0, 4)
        );
        assert_eq!(
            port_steps(grid, &f, &column, TubeEnd::Piece(Piece::Actuator, 1)),
            (3, 4)
        );
        assert_eq!(column.tubes.len(), 2);
        assert_eq!(column.tubes[0].route.len(), 2, "line A runs straight");
        let b: Vec<(i64, i64)> = column.tubes[1]
            .route
            .iter()
            .map(|p| steps(grid, &f, *p))
            .collect();
        assert_eq!(
            b,
            vec![(2, 0), (2, 1), (3, 1), (3, 4)],
            "line B turns once, at row 1"
        );
        assert_eq!(column.plug, None);
    }
}

/// Rules 2 and 3 with Extends with 12: the cylinder is also mirrored left to right, port A on W2, B three steps left
/// of it; the lines never cross.
#[test]
fn extends_with_12_mirrors_the_actuator_onto_port_2() {
    let grid = Grid::MM4;
    let (v, c) = (valve(grid), cylinder(grid));
    let f = frame(grid, &v, AT, Orient2::R0);
    let column = drive_column(&f, &choice(&c, Extends::With12, Speed::None, None)).unwrap();
    assert!(column.placed[0].orient.is_mirrored());
    assert_eq!(
        port_steps(grid, &f, &column, TubeEnd::Piece(Piece::Actuator, 0)),
        (2, 4)
    );
    assert_eq!(
        port_steps(grid, &f, &column, TubeEnd::Piece(Piece::Actuator, 1)),
        (-1, 4)
    );
    let valve_end = |k: usize| column.tubes[k].a;
    assert_eq!(valve_end(0), TubeEnd::Valve(1), "port 2 drives A");
    assert_eq!(valve_end(1), TubeEnd::Valve(3), "port 4 drives B");
}

/// Rules 4 to 6 (choice A, side by side): the flow controls stand upright on W4 − 1 and W2 + 1, port 2 on row 2 and
/// port 1 on row 6; the actuator's lowest point on row 8; line A bends out to its flow control and back.
#[test]
fn flow_controls_stand_side_by_side_under_the_actuator() {
    let grid = Grid::MM4;
    let (v, c, fc) = (valve(grid), cylinder(grid), flow_control(grid));
    let f = frame(grid, &v, AT, Orient2::R0);
    let column = drive_column(&f, &choice(&c, Extends::With14, Speed::FlowControls, Some(&fc))).unwrap();
    assert_eq!(column.placed.len(), 3);
    assert_eq!(column.tubes.len(), 4);
    for (k, col) in [(0, -1), (1, 3)] {
        let piece = Piece::Speed(k);
        assert_eq!(column.placed[k + 1].orient, Orient2::R90, "port 1 up");
        assert_eq!(port_steps(grid, &f, &column, TubeEnd::Piece(piece, 1)), (col, 2));
        assert_eq!(port_steps(grid, &f, &column, TubeEnd::Piece(piece, 0)), (col, 6));
    }
    assert_eq!(
        port_steps(grid, &f, &column, TubeEnd::Piece(Piece::Actuator, 0)),
        (0, 8)
    );
    let route = |k: usize| -> Vec<(i64, i64)> {
        column.tubes[k]
            .route
            .iter()
            .map(|p| steps(grid, &f, *p))
            .collect()
    };
    assert_eq!(route(0), vec![(0, 0), (0, 1), (-1, 1), (-1, 2)]);
    assert_eq!(
        route(1),
        vec![(-1, 6), (-1, 7), (0, 7), (0, 8)],
        "line A comes back under the cylinder"
    );
    assert_eq!(
        route(3),
        vec![(3, 6), (3, 8)],
        "line B rises straight from its flow control"
    );
}

/// Rules 2, 3 and 5 for a gripper a person drew with both ports down, two steps apart: it keeps its turn, port A on W4
/// and port B on W2, both lines straight.
#[test]
fn a_gripper_with_its_ports_down_keeps_its_turn_and_straight_lines() {
    let grid = Grid::MM4;
    let v = valve(grid);
    let g = symbol(grid, [0, 0, 16, 16], &[(0, 4, 16, "down"), (1, 12, 16, "down")]);
    let f = frame(grid, &v, AT, Orient2::R0);
    let column = drive_column(&f, &choice(&g, Extends::With14, Speed::None, None)).unwrap();
    assert_eq!(column.placed[0].orient, Orient2::R0);
    assert!(
        column.tubes.iter().all(|t| t.route.len() == 2),
        "{:?}",
        column.tubes
    );
    assert_eq!(
        port_steps(grid, &f, &column, TubeEnd::Piece(Piece::Actuator, 1)),
        (2, 4)
    );
}

/// Rules 2, 3 and 5 for a rodless cylinder (ports left and right): it keeps its turn, its middle on W4 + 1, and each
/// line rises one step outside it to its port's row and turns in.
#[test]
fn a_rodless_cylinder_is_reached_from_outside() {
    let grid = Grid::MM4;
    let v = valve(grid);
    let r = symbol(grid, [0, 4, 32, 12], &[(0, 0, 8, "left"), (1, 32, 8, "right")]);
    let f = frame(grid, &v, AT, Orient2::R0);
    let column = drive_column(&f, &choice(&r, Extends::With14, Speed::None, None)).unwrap();
    assert_eq!(column.placed[0].orient, Orient2::R0);
    let middle = column.placed[0].pos.x.0 + 16 * MM;
    assert_eq!(
        steps(grid, &f, Pt2::new(Nm(middle), AT.y)).0,
        1,
        "its middle on W4 + 1"
    );
    let route = |k: usize| -> Vec<(i64, i64)> {
        column.tubes[k]
            .route
            .iter()
            .map(|p| steps(grid, &f, *p))
            .collect()
    };
    // Its outline's bottom on row 4, its ports a step above it.
    assert_eq!(route(0), vec![(0, 0), (0, 1), (-4, 1), (-4, 5), (-3, 5)]);
    assert_eq!(route(1), vec![(2, 0), (2, 1), (6, 1), (6, 5), (5, 5)]);
}

/// Rule 8: a single-acting actuator on a 5/2 valve has one line, from the extend port, and the other working port is
/// closed; on a valve with one working port a double-acting one is refused.
#[test]
fn a_single_acting_actuator_closes_the_other_working_port() {
    let grid = Grid::MM4;
    let v = valve(grid);
    let single = symbol(grid, [0, 0, 8, 16], &[(0, 4, 16, "down")]);
    let f = frame(grid, &v, AT, Orient2::R0);
    let one = [0u16];
    let c = ColumnChoice {
        actuator: ColumnSymbol {
            symbol: &single,
            ports: &one,
        },
        extends: Extends::With14,
        speed: Speed::None,
        speed_symbol: None,
        joint: false,
    };
    let column = drive_column(&f, &c).unwrap();
    assert_eq!(column.tubes.len(), 1);
    assert_eq!(column.plug, Some(1), "port 2 is plugged");
    // A 3/2 valve: one working port.
    let v32 = symbol(
        grid,
        [0, 0, 32, 16],
        &[(0, 20, 16, "down"), (1, 24, 0, "up"), (2, 28, 16, "down")],
    );
    let roles = [
        (0, FluidPortRole::Supply1),
        (1, FluidPortRole::Working2),
        (2, FluidPortRole::Exhaust3),
    ];
    let f32 = ValveFrame::of_symbol(
        Id::from_uuid(ew_ids::Uuid::from_u128(1)),
        grid,
        &v32,
        (AT, Orient2::R0),
        &roles,
        Nm(EM),
    );
    let cyl = cylinder(grid);
    assert_eq!(
        drive_column(&f32, &choice(&cyl, Extends::With14, Speed::None, None)),
        Err(ColumnMisfit::OneWorkingPort)
    );
    let column = drive_column(&f32, &c).unwrap();
    assert_eq!((column.tubes.len(), column.plug), (1, None));
}

/// Rule 1: a valve whose working ports do not point up is refused, with the way they point.
#[test]
fn a_valve_turned_sideways_is_refused() {
    let grid = Grid::MM4;
    let (v, c) = (valve(grid), cylinder(grid));
    let f = frame(grid, &v, AT, Orient2::R270);
    assert_eq!(
        drive_column(&f, &choice(&c, Extends::With14, Speed::None, None)),
        Err(ColumnMisfit::NotUpright(Dir4::Left))
    );
}

/// Rule 7: a throttle under each exhaust port, upright, its port 1 two rows under the ports' row on W4 − 1 and W2 + 1.
#[test]
fn exhaust_throttles_stand_under_ports_5_and_3() {
    let grid = Grid::MM4;
    let (v, c, t) = (valve(grid), cylinder(grid), flow_control(grid));
    let f = frame(grid, &v, AT, Orient2::R0);
    let column = drive_column(
        &f,
        &choice(&c, Extends::With14, Speed::ExhaustThrottles, Some(&t)),
    )
    .unwrap();
    assert_eq!(column.placed.len(), 3);
    assert_eq!(
        port_steps(grid, &f, &column, TubeEnd::Piece(Piece::Speed(0), 0)),
        (-1, -6)
    );
    assert_eq!(
        port_steps(grid, &f, &column, TubeEnd::Piece(Piece::Speed(1), 0)),
        (3, -6)
    );
    assert_eq!(column.tubes.len(), 4, "two working lines and two exhaust lines");
}

/// Rule 4 on both grids: the rows make room for each tube's number on a straight stretch, a step clear of either end,
/// and a line turns across only past the name of the port it leaves. The texts as a new project prints them: a tube's
/// number of six characters ("201.15"), ports' names an em high a millimetre past their ports.
#[test]
fn rows_make_room_for_the_tube_numbers_and_the_port_names() {
    let texts = ColumnTexts {
        number: Nm(EM * 6 * 6 / 10),
        name: Nm(EM),
    };
    for grid in [Grid::MM4, Grid::QET_10PX] {
        let step = grid.at(1).unwrap().0;
        let (v, c, fc) = (valve(grid), cylinder(grid), named_flow_control(grid));
        let at = Pt2::new(
            grid.at(grid.snap(AT.x)).unwrap(),
            grid.at(grid.snap(AT.y)).unwrap(),
        );
        let f = frame(grid, &v, at, Orient2::R0);
        let column = |speed: Speed| {
            ew_derive::drive_column::drive_column(&f, &choice(&c, Extends::With14, speed, Some(&fc)), &texts)
                .unwrap()
        };
        for speed in [Speed::None, Speed::FlowControls, Speed::ExhaustThrottles] {
            for t in column(speed).tubes {
                let longest = (t.route.windows(2))
                    .map(|w| (w[1].x.0 - w[0].x.0).abs() + (w[1].y.0 - w[0].y.0).abs())
                    .max()
                    .unwrap();
                assert!(
                    longest >= texts.number.0 + 2 * step,
                    "{grid:?} {speed:?}: no stretch holds the number of {:?}",
                    t.route
                );
            }
        }
        // The line from a flow control's port 1 turns across past the port's name, which reaches a millimetre and an
        // em above it.
        let up = column(Speed::FlowControls).tubes[1].route.clone();
        assert_eq!(up[0].x, up[1].x, "{grid:?}: it leaves port 1 upward");
        assert!(
            up[0].y.0 - up[1].y.0 >= MM + EM,
            "{grid:?}: it turns {} nm above port 1",
            up[0].y.0 - up[1].y.0
        );
        // So does a joint, whichever port goes in, and a quarter step past the name: nearer, the page would print the
        // name elsewhere (doc 11 §2.8 rule 18).
        for speed in [Speed::FlowControls, Speed::ExhaustThrottles] {
            let joints = ColumnChoice {
                joint: true,
                ..choice(&c, Extends::With14, speed, Some(&fc))
            };
            let made = ew_derive::drive_column::drive_column(&f, &joints, &texts).unwrap();
            let mut seen = 0;
            for t in made.tubes.iter().filter(|t| t.joint) {
                let rise: i64 = (t.route.windows(2)).map(|w| (w[1].y.0 - w[0].y.0).abs()).sum();
                assert!(
                    rise >= MM + EM + step / 4,
                    "{grid:?} {speed:?}: a joint rises {rise} nm"
                );
                seen += 1;
            }
            assert!(seen > 0, "{grid:?} {speed:?}: the column has joints");
        }
    }
}

/// Rule 11: a column near the top edge is refused with the steps it needs and the steps the area leaves; one past the
/// right edge with how far; one over another device's text with that device.
#[test]
fn the_fit_tells_room_side_and_what_it_crosses() {
    let grid = Grid::MM4;
    let (v, c) = (valve(grid), cylinder(grid));
    let f = frame(grid, &v, AT, Orient2::R0);
    let column = drive_column(&f, &choice(&c, Extends::With14, Speed::None, None)).unwrap();
    // Its shapes: the cylinder's body and its tubes' segments.
    let p = column.placed[0];
    let (lo, hi) = c.graphic_bounds().unwrap();
    let corner = |q: Pt2| p.pos.checked_add(p.orient.apply(q)).unwrap();
    let mut shapes = vec![FitShape::Body(Rect::from_points(corner(lo), corner(hi)))];
    shapes.extend(
        column
            .tubes
            .iter()
            .flat_map(|t| t.route.windows(2).map(|w| FitShape::Segment(w[0], w[1]))),
    );
    let area = |x0: i64, y0: i64, x1: i64, y1: i64| {
        Some(Rect::from_points(
            Pt2::new(Nm(x0 * MM), Nm(y0 * MM)),
            Pt2::new(Nm(x1 * MM), Nm(y1 * MM)),
        ))
    };
    let row0 = f.port(&FluidPortRole::Working4).unwrap().at.y;
    // The column reaches six steps above row 0 (row 4 and the cylinder's two-step barrel).
    assert_eq!(
        column_fit(grid, row0, area(0, 188, 400, 400), &shapes, &[]),
        Err(Misfit::Room { needs: 6, leaves: 3 })
    );
    assert_eq!(
        column_fit(grid, row0, area(0, 0, 134, 400), &shapes, &[]),
        Err(Misfit::Past {
            side: AreaSide::Right,
            steps: 2
        })
    );
    let other = Id::from_uuid(ew_ids::Uuid::from_u128(9));
    let text = FitItem {
        owner: FitOwner::Device(other),
        shape: FitShape::Text(Rect::from_points(
            Pt2::new(Nm(118 * MM), Nm(180 * MM)),
            Pt2::new(Nm(130 * MM), Nm(184 * MM)),
        )),
    };
    assert_eq!(
        column_fit(grid, row0, area(0, 0, 400, 400), &shapes, &[text]),
        Err(Misfit::Crosses(vec![FitOwner::Device(other)]))
    );
    assert_eq!(column_fit(grid, row0, area(0, 0, 400, 400), &shapes, &[]), Ok(()));
}
