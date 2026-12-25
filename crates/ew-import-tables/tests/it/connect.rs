// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The connectivity emitters on tiny in-memory tables: connections, junctions (CI-04), conductors,
//! potentials and bonds.

use crate::common::{assert_clean, check_defects, findings, run};

use ew_ids::Id;
use ew_import_tables::ids::record_id;
use ew_interop_api::ImportBatch;
use ew_schema::{
    Bond, BridgeKind, BusLine, Conductor, Connection, ConnectionKind, Endpoint, Function, Junction,
    JunctionStyle, JunctionWiring, PotentialDef, Record,
};
use ew_units::Grid;

fn cp(device: &str, idx: u16) -> Endpoint {
    let function: Id<Function> = record_id("functions", device);
    Endpoint::Cp(function, idx)
}

fn connection<'a>(batch: &'a ImportBatch, key: &str) -> Option<&'a Connection> {
    let id: Id<Connection> = record_id("connections", key);
    batch.records.iter().find_map(|r| match r {
        Record::Connection(c) if c.id == id => Some(c),
        _ => None,
    })
}

fn junction<'a>(batch: &'a ImportBatch, key: &str) -> Option<&'a Junction> {
    let id: Id<Junction> = record_id("junctions", key);
    batch.records.iter().find_map(|r| match r {
        Record::Junction(j) if j.id == id => Some(j),
        _ => None,
    })
}

/// The three connections of a star junction `J1` (feed, then two arms).
const STAR: (&str, &str) = (
    "connections.csv",
    "key,page,a,b\n\
     J1.feed,101,-1F1:2,@J1\n\
     W2,101,@J1,-2F1:1\n\
     W3,101,@J1,-3F1:1\n",
);

/// The two connections of a junction `J1` on a line.
const LINE: (&str, &str) = (
    "connections.csv",
    "key,page,a,b\nJ1.1,101,-1F1:2,@J1\nW2,101,@J1,-2F1:1\n",
);

#[test]
fn a_direct_wire_is_emitted_between_the_cps() {
    let batch = run(&[("connections.csv", "key,page,a,b\nW1,101,-1F1:2,-2F1:N#2\n")]);
    assert_clean(&batch);
    let c = connection(&batch, "W1").expect("W1 is emitted");
    assert_eq!((&c.a, &c.b), (&cp("-1F1", 1), &cp("-2F1", 3)));
    assert_eq!(c.kind, ConnectionKind::Wire);
    assert!(c.page.is_some());
    assert!(c.route.is_empty());
    assert_eq!(
        c.source_ref.as_ref().map(|s| s.key.as_str()),
        Some("connections|W1")
    );
}

#[test]
fn wire_overrides_are_read() {
    let batch = run(&[(
        "connections.csv",
        "key,a,b,csa,colour,show_marker,wire\nW1,-1F1:1,-2F1:1,2.5,BK,true,W1\n",
    )]);
    assert_clean(&batch);
    let c = connection(&batch, "W1").unwrap();
    assert!(c.overrides.csa.is_some());
    assert!(c.overrides.colour.is_some());
    assert!(c.overrides.show_marker);
    assert!(c.page.is_none());
}

#[test]
fn a_star_junction_loads_consistently() {
    let batch = run(&[
        STAR,
        (
            "junctions.csv",
            "key,page,cell,style,wiring,sequence\nJ1,101,C11,dot,star,J1.feed;W3;W2\n",
        ),
    ]);
    assert_clean(&batch);
    let j = junction(&batch, "J1").expect("J1 is emitted");
    assert_eq!(j.style, JunctionStyle::Dot);
    assert_eq!(j.wiring, Some(JunctionWiring::Star));
    let expected: Vec<Id<Connection>> = ["J1.feed", "W3", "W2"]
        .iter()
        .map(|k| record_id("connections", k))
        .collect();
    assert_eq!(j.sequence, expected, "the sequence order is kept");
    let jid = Endpoint::Junction(j.id);
    assert_eq!(connection(&batch, "J1.feed").unwrap().b, jid);
    assert_eq!(connection(&batch, "W2").unwrap().a, jid);
    assert_eq!(connection(&batch, "W3").unwrap().a, jid);
}

#[test]
fn a_bevel_junction_without_wiring_uses_the_default() {
    let batch = run(&[
        LINE,
        (
            "junctions.csv",
            "key,page,cell,style,sequence\nJ1,101,C6,bevel,J1.1;W2\n",
        ),
    ]);
    assert_clean(&batch);
    let j = junction(&batch, "J1").unwrap();
    assert!(matches!(j.style, JunctionStyle::Bevel(_)));
    assert_eq!(j.wiring, None);
}

/// The junction row is reported once, and each of its connections as dropped with it.
#[test]
fn a_junction_missing_a_connection_is_dropped_with_its_connections() {
    let batch = run(&[
        STAR,
        (
            "junctions.csv",
            "key,page,cell,style,sequence\nJ1,101,C11,dot,J1.feed;W2\n",
        ),
    ]);
    assert_eq!(
        findings(&batch),
        [
            "002 junctions|J1 tables-sequence-missing: connection=W3, junction=J1",
            "003 connections|J1.feed tables-junction-dropped: value=J1",
            "003 connections|W2 tables-junction-dropped: value=J1",
            "003 connections|W3 tables-junction-dropped: value=J1"
        ]
    );
    assert!(
        !(batch.records.iter()).any(|r| matches!(r, Record::Junction(_) | Record::Connection(_)))
    );
}

/// Doc 10 §2.7: a bus connection carries its cable device, or none for the plug-on mating; it may
/// be page-less.
#[test]
fn a_bus_connection_reads_its_cable() {
    let batch = run(&[(
        "connections.csv",
        "key,page,a,b,kind,cable\nDP.1,101,-1F1:1,-2F1:1,bus,-1W1\nDP.2,,-1F1:2,-2F1:2,bus,\n",
    )]);
    assert_clean(&batch);
    let bus = |cable| {
        ConnectionKind::Bus(BusLine {
            cable,
            ..Default::default()
        })
    };
    let one = connection(&batch, "DP.1").expect("DP.1 is emitted");
    assert_eq!(one.kind, bus(Some(record_id("devices", "-1W1"))));
    assert!(one.page.is_some());
    let two = connection(&batch, "DP.2").expect("DP.2 is emitted");
    assert_eq!(two.kind, bus(None));
    assert!(two.page.is_none());
}

/// Doc 06 §5.7, doc 14 §9 strict mode: an off-grid junction is refused, never snapped; its
/// connections go with it. An on-grid one sits exactly on the page grid.
#[test]
fn an_off_grid_junction_is_refused_not_snapped() {
    let batch = run(&[
        LINE,
        (
            "junctions.csv",
            "key,page,cell,dx,dy,style,sequence\nJ1,101,C11,5,,dot,J1.1;W2\n",
        ),
    ]);
    assert_eq!(
        findings(&batch),
        [
            "002 junctions|J1 tables-place-off-grid",
            "003 connections|J1.1 tables-junction-dropped: value=J1",
            "003 connections|W2 tables-junction-dropped: value=J1"
        ]
    );
    assert!(junction(&batch, "J1").is_none());
    assert!(connection(&batch, "W2").is_none());

    let batch = run(&[
        LINE,
        (
            "junctions.csv",
            "key,page,cell,dx,dy,style,sequence\nJ1,101,C11,10,,dot,J1.1;W2\n",
        ),
    ]);
    assert_clean(&batch);
    let j = junction(&batch, "J1").expect("emitted");
    let grid = Grid::QET_10PX;
    for v in [j.at.x, j.at.y] {
        assert_eq!(grid.at(grid.snap(v)), Some(v), "on the page grid");
    }
}

#[test]
fn a_conductor_and_its_core_connection_are_read() {
    let batch = run(&[
        (
            "conductors.csv",
            "key,cable,core,colour,csa,shield,pair\n-1W1:A,-1W1,A,BK,1.5,,1\n-1W1:S,-1W1,S,,,true,\n",
        ),
        (
            "connections.csv",
            "key,a,b,kind,core\nW1,-1F1:1,-2F1:1,core,-1W1:A\n",
        ),
    ]);
    assert_clean(&batch);
    let conductor = |key: &str| {
        let id: Id<Conductor> = record_id("conductors", key);
        (batch.records.iter())
            .find_map(|r| match r {
                Record::Conductor(c) if c.id == id => Some(c),
                _ => None,
            })
            .expect("the conductor")
    };
    let core = conductor("-1W1:A");
    assert_eq!(core.cable, record_id("devices", "-1W1"));
    assert_eq!(core.pair, Some(1));
    assert!(core.colour.is_some() && core.csa.is_some() && !core.shield);
    assert!(conductor("-1W1:S").shield);
    assert_eq!(
        connection(&batch, "W1").unwrap().kind,
        ConnectionKind::Core(core.id)
    );
}

#[test]
fn a_bridge_reads_its_spec() {
    let batch = run(&[(
        "connections.csv",
        "key,a,b,kind,bridge_group,bridge_kind,bridge_shaft\nBR1.1,-1F1:1,-2F1:1,bridge,2,saddle,\n",
    )]);
    assert_clean(&batch);
    match &connection(&batch, "BR1.1").unwrap().kind {
        ConnectionKind::Bridge(b) => {
            assert_eq!((b.kind.clone(), b.group, b.shaft), (BridgeKind::Saddle, 2, 1));
        }
        other => panic!("not a bridge: {other:?}"),
    }
}

#[test]
fn a_bond_names_its_ends_and_its_wire() {
    let batch = run(&[
        ("connections.csv", "key,a,b\nW27,-1F1:1,-2F1:1\n"),
        ("bonds.csv", "key,a,b,kind,via\nB1,-1F1:2,-2F1:2,pelv_0v_pe,W27\n"),
    ]);
    assert_clean(&batch);
    let bonds: Vec<&Bond> = (batch.records.iter())
        .filter_map(|r| match r {
            Record::Bond(b) => Some(b),
            _ => None,
        })
        .collect();
    assert_eq!(bonds.len(), 1);
    assert_eq!(bonds[0].via, Some(record_id("connections", "W27")));
    assert_eq!((&bonds[0].a, &bonds[0].b), (&cp("-1F1", 1), &cp("-2F1", 1)));
}

#[test]
fn a_potential_reads_its_environment() {
    let batch = run(&[(
        "potentials.csv",
        "key,at,ptype,voltage,ac_dc,frequency,earthing,circuit_class\n\
         +24V,-1F1:2,l_plus,24,dc,,pelv,control\n\
         L-S,-2F1:1,,,,,,\n",
    )]);
    assert_clean(&batch);
    let potential = |name: &str| -> &PotentialDef {
        (batch.records.iter())
            .find_map(|r| match r {
                Record::PotentialDef(p) if p.name.as_str() == name => Some(p),
                _ => None,
            })
            .expect("the potential")
    };
    let p = potential("+24V");
    assert_eq!(p.at, cp("-1F1", 1));
    assert!(p.ptype.is_some() && p.voltage.is_some() && p.circuit_class.is_some());
    assert!(p.env.ac_dc.is_some() && p.env.earthing.is_some());
    assert!(potential("L-S").ptype.is_none());
}

/// Two breakers on page 101: -1F1 at B2 (its CP 2 at (160, 160) px) and -2F1 at B4 (its CP 1 at (280, 120) px).
const ROUTE_REPS: (&str, &str) = (
    "representations.csv",
    "key,functions,page,symbol,cell\n\
     -1F1,-1F1,101,ew.iec.mcb-1pn@qet10,B2\n\
     -2F1,-2F1,101,ew.iec.mcb-1pn@qet10,B4\n",
);

/// The `route` column gives the corners between the ends in cells; the stored route runs
/// from the CP of `a` through them to the CP of `b`.
#[test]
fn a_route_runs_from_cp_to_cp_through_its_corners() {
    let batch = run(&[
        ROUTE_REPS,
        (
            "connections.csv",
            "key,page,a,b,route\nW1,101,-1F1:2,-2F1:1,B2 -10 40;B4 -10 40\n",
        ),
    ]);
    assert_clean(&batch);
    let px = |v: i64| Grid::QET_1PX.at(v).unwrap();
    let p = |x, y| ew_units::Pt2::new(px(x), px(y));
    assert_eq!(
        connection(&batch, "W1").expect("emitted").route,
        [p(160, 160), p(160, 180), p(280, 180), p(280, 120)]
    );
}

/// The rows of the connection tables: each is reported with its reason and dropped, and what names a dropped junction
/// goes with it.
#[test]
fn a_bad_connectivity_row_is_dropped() {
    let route = |row: &str| format!("key,page,a,b,route\nW1,{row}\n");
    check_defects(
        &[],
        &[
            (
                "a junction that names an unknown connection",
                &[
                    ("connections.csv", "key,page,a,b\nW1,101,-1F1:2,@J1\n"),
                    (
                        "junctions.csv",
                        "key,page,cell,style,sequence\nJ1,101,C11,dot,W1;nope\n",
                    ),
                ],
                &[
                    "003 junctions|J1 tables-sequence-unknown-connection: value=nope",
                    "003 connections|W1 tables-junction-dropped: value=J1",
                ],
                &[],
            ),
            (
                "a junction on an unknown page",
                &[
                    ("connections.csv", "key,a,b\nW1,-1F1:2,@J1\n"),
                    (
                        "junctions.csv",
                        "key,page,cell,style,sequence\nJ1,999,C11,dot,W1\n",
                    ),
                ],
                &[
                    "003 connections|W1 tables-unknown: what=junction, value=J1",
                    "003 junctions|J1 tables-unknown: what=page, value=999",
                ],
                &[],
            ),
            (
                "a junction key twice",
                &[
                    LINE,
                    (
                        "junctions.csv",
                        "key,page,cell,style,sequence\nJ1,101,C6,dot,J1.1;W2\nJ1,101,C7,dot,J1.1;W2\n",
                    ),
                ],
                &["002 junctions|J1 tables-row-key-duplicate"],
                &["connections|J1.1", "connections|W2", "junctions|J1"],
            ),
            (
                "an end that is unknown or two points",
                &[(
                    "connections.csv",
                    "key,a,b\nW1,-9F1:1,-2F1:1\nW2,-1F1:9,-2F1:1\nW3,-1F1:N,-2F1:1\nW4,-1F1:1,-2F1:1\n",
                )],
                &[
                    "003 connections|W1 tables-unknown: what=device, value=-9F1",
                    "003 connections|W2 tables-device-no-cp: device=-1F1, designation=9, count=3, \
                     points=1, 2, N",
                    "003 connections|W3 tables-endpoint-ambiguous: value=-1F1:N, count=2, \
                     designation=N",
                ],
                &["connections|W4"],
            ),
            (
                "two equal ends",
                &[("connections.csv", "key,a,b\nW1,-1F1:1,-1F1:1\n")],
                &["002 connections|W1 tables-endpoints-same"],
                &[],
            ),
            (
                "a connection key twice",
                &[(
                    "connections.csv",
                    "key,a,b\nW1,-1F1:1,-2F1:1\nW1,-1F1:2,-2F1:2\n",
                )],
                &["002 connections|W1 tables-row-key-duplicate"],
                &["connections|W1"],
            ),
            (
                "an unknown kind and an unknown page",
                &[(
                    "connections.csv",
                    "key,a,b,kind,page\nW1,-1F1:1,-2F1:1,twisted,\nW2,-1F1:1,-2F1:2,,777\n",
                )],
                &[
                    "002 connections|W1 tables-kind-unsupported: value=twisted",
                    "003 connections|W2 tables-unknown: what=page, value=777",
                ],
                &[],
            ),
            (
                "a bus cable that is unknown or no cable",
                &[(
                    "connections.csv",
                    "key,a,b,kind,cable\nDP.1,-1F1:1,-2F1:1,bus,-9W1\nDP.2,-1F1:2,-2F1:2,bus,-1F1\n",
                )],
                &[
                    "003 connections|DP.1 tables-not-cable-device-in: value=-9W1, column=cable",
                    "003 connections|DP.2 tables-not-cable-device-in: value=-1F1, column=cable",
                ],
                &[],
            ),
            (
                "a cable of a wire",
                &[(
                    "connections.csv",
                    "key,a,b,kind,cable\n\
                     W1,-1F1:1,-2F1:1,,-1W1\nW2,-1F1:2,-2F1:2,wire,-1W1\nW3,-1F1:1,-3F1:1,,\n",
                )],
                &[
                    "002 connections|W1 tables-cable-only-for-bus",
                    "002 connections|W2 tables-cable-only-for-bus",
                ],
                &["connections|W3"],
            ),
            (
                "a core that is unknown or not named",
                &[(
                    "connections.csv",
                    "key,a,b,kind,core\nW2,-1F1:2,-2F1:2,core,-1W1:Z\nW3,-1F1:1,-3F1:1,core,\n",
                )],
                &[
                    "003 connections|W2 tables-unknown: what=conductor, value=-1W1:Z",
                    "002 connections|W3 tables-cell-empty: column=core",
                ],
                &[],
            ),
            (
                "a conductor of a device that is no cable or unknown",
                &[(
                    "conductors.csv",
                    "key,cable,core\nx:A,-1F1,A\ny:A,-9W9,A\n",
                )],
                &[
                    "003 conductors|x:A tables-not-cable-device: value=-1F1",
                    "003 conductors|y:A tables-not-cable-device: value=-9W9",
                ],
                &[],
            ),
            (
                "a bridge without its group",
                &[(
                    "connections.csv",
                    "key,a,b,kind,bridge_group\nBR1.2,-1F1:2,-2F1:2,bridge,\n",
                )],
                &["002 connections|BR1.2 tables-cell-empty: column=bridge_group"],
                &[],
            ),
            (
                "a potential at an unknown device",
                &[(
                    "potentials.csv",
                    "key,at,ptype\n+24V,-1F1:2,l_plus\n+12V,-9X9:1,l_plus\n",
                )],
                &["003 potentials|+12V tables-unknown: what=device, value=-9X9"],
                &["potentials|+24V"],
            ),
            (
                "a potential of an unknown type",
                &[(
                    "potentials.csv",
                    "key,at,ptype\n+24V,-1F1:2,nonsense\n+12V,-1F1:1,l_plus\n",
                )],
                &["002 potentials|+24V tables-cell-not-one-of: column=ptype, value=nonsense"],
                &["potentials|+12V"],
            ),
            (
                "a potential whose key is no name",
                &[(
                    "potentials.csv",
                    "key,at\nbad\u{7}key,-1F1:2\n\" lead\",-2F1:1\n+12V,-1F1:1\n",
                )],
                &[
                    "002 potentials|bad\u{7}key tables-cell-not-ident: column=key, value=bad\u{7}key, \
                     ident_why=control-character",
                    "002 potentials| lead tables-cell-not-ident: column=key, value= lead, \
                     ident_why=surrounding-whitespace",
                ],
                &["potentials|+12V"],
            ),
        ],
    );
    check_defects(
        &[("connections.csv", "key,a,b\nW1,-1F1:1,-1F1:2\n")],
        &[
            (
                "a bond of two equal ends",
                &[(
                    "bonds.csv",
                    "key,a,b,kind,via\nB1,-1F1:1,-1F1:1,fe_pe,W1\nB2,-1F1:1,-1F1:2,fe_pe,W1\n",
                )],
                &["002 bonds|B1 tables-endpoints-same"],
                &["bonds|B2"],
            ),
            (
                "a bond by an unknown wire",
                &[(
                    "bonds.csv",
                    "key,a,b,kind,via\nB1,-1F1:1,-1F1:2,fe_pe,W99\nB2,-1F1:1,-1F1:2,fe_pe,W1\n",
                )],
                &["003 bonds|B1 tables-unknown-in: what=connection, value=W99, column=via"],
                &["bonds|B2"],
            ),
            (
                "a bond of an unknown kind",
                &[(
                    "bonds.csv",
                    "key,a,b,kind,via\nB1,-1F1:1,-1F1:2,nonsense,W1\nB2,-1F1:1,-1F1:2,shield,W1\n",
                )],
                &["002 bonds|B1 tables-cell-not-one-of: column=kind, value=nonsense"],
                &["bonds|B2"],
            ),
            (
                "a bond without its wire",
                &[(
                    "bonds.csv",
                    "key,a,b,kind,via\nB1,-1F1:1,-1F1:2,fe_pe,\nB2,-1F1:1,-1F1:2,fe_pe,W1\n",
                )],
                &["002 bonds|B1 tables-cell-empty: column=via"],
                &["bonds|B2"],
            ),
        ],
    );
    check_defects(
        &[ROUTE_REPS],
        &[
            (
                "a route corner off the page grid",
                &[("connections.csv", &route("101,-1F1:2,-2F1:1,B2 -5 40"))],
                &["002 connections|W1 tables-route-corner-off-grid"],
                &[],
            ),
            (
                "a route without a page",
                &[("connections.csv", &route(",-1F1:2,-2F1:1,B2 -10 40"))],
                &["002 connections|W1 tables-route-needs-page"],
                &[],
            ),
            (
                "a route to an end the page does not draw",
                &[("connections.csv", &route("101,-1F1:2,-3F1:1,B2 -10 40"))],
                &["002 connections|W1 tables-route-end-not-drawn: value=-3F1:1"],
                &[],
            ),
            (
                "a route corner that is no cell",
                &[("connections.csv", &route("101,-1F1:2,-2F1:1,B2 -10"))],
                &["002 connections|W1 tables-route-item-bad: value=B2 -10"],
                &[],
            ),
        ],
    );
}
