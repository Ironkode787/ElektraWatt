// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Defective tables on small in-memory inputs: what is refused, what is dropped and what is kept with a finding. A
//! defect is a row of the table of its family ([`common::Defect`]); connections, junctions, potentials and bonds are
//! in `connect.rs`, the cabinet in `layout.rs`.

use crate::common::{self, assert_clean, check_defects, device, run};

use ew_ids::Uuid;
use ew_import_tables::{TablesImporter, ids};
use ew_interop_api::{ImportBatch, ImportError, LineageInfo};
use ew_schema::{
    AddrSpec, Channel, ChannelKind, ChannelState, Device, DeviceLinkKind, Endpoint, IoClass, IoDir, LibDocument,
    MapSpec, Part, PlcRole, Project, Record, StationRole,
};

/// The base tables import without a single finding.
#[test]
fn the_base_tables_are_clean() {
    let b = run(&[]);
    assert_clean(&b);
    assert!(device(&b, "-1F1").is_some());
    assert!(b.records.iter().any(|r| matches!(r, Record::Representation(_))));
}

/// Without project.csv the import is refused.
#[test]
fn a_missing_project_table_is_refused() {
    let r = common::import(&common::inputs(&[("pages.csv", common::PAGES)]));
    assert!(matches!(r, Err(ImportError::Malformed { .. })), "{r:?}");
}

/// A foreign lineage is unsupported.
#[test]
fn a_foreign_lineage_is_unsupported() {
    let inputs = common::inputs(&[("project.csv", common::PROJECT_CSV)]);
    let mut ctx = common::context();
    ctx.lineage = Some(LineageInfo {
        id: ids::lineage_id(),
        namespace: Uuid::from_u128(0x1234_5678_9abc_def0),
    });
    let r = TablesImporter::new(common::library()).import(&inputs, &ctx);
    assert!(matches!(r, Err(ImportError::Unsupported { .. })), "{r:?}");
}

/// A file that is no table of the import or no table at all is reported and the other tables import.
#[test]
fn a_file_that_is_no_good_table_is_reported() {
    check_defects(
        &[],
        &[
            (
                "a missing required column",
                &[("devices.csv", "key,counter\n-1F1,1\n")],
                &[
                    "002 devices tables-columns-missing: columns=letter",
                    "003 functions|-1F1 tables-unknown: what=device, value=-1F1",
                    "003 functions|-2F1 tables-unknown: what=device, value=-2F1",
                    "003 functions|-3F1 tables-unknown: what=device, value=-3F1",
                    "003 representations|-1F1 tables-unknown: what=function, value=-1F1",
                ],
                &[],
            ),
            (
                "a malformed CSV",
                &[("devices.csv", "key,letter\n-1F1,F\"x\n")],
                &[
                    "002 devices tables-csv-stray-quote: line=2, column=2",
                    "003 functions|-1F1 tables-unknown: what=device, value=-1F1",
                    "003 functions|-2F1 tables-unknown: what=device, value=-2F1",
                    "003 functions|-3F1 tables-unknown: what=device, value=-3F1",
                    "003 representations|-1F1 tables-unknown: what=function, value=-1F1",
                ],
                &[],
            ),
            (
                "an unknown table and a file that is no table",
                &[
                    ("mystery.csv", "key\nx\n"),
                    ("notes.txt", "hello"),
                    ("connections.csv", "key,a,b\nW1,-1F1:1,-2F1:1\n"),
                ],
                &[
                    "warning 004 mystery tables-table-unknown",
                    "info 004 notes.txt tables-file-not-csv",
                ],
                &["connections|W1"],
            ),
        ],
    );
}

const PROFILE_COLOURS: (&str, &str) = (
    "colour_profile.csv",
    "key,voltage_class,function,code\n1,24 VDC,Positive,DBU\n",
);
const PROFILE_ROW: (&str, &str) = (
    "profiles.csv",
    "key,profile,name,basis,dbu_code\nc.p,colour,P,company_convention,DBU:BU:dark\n",
);
const REPS: &str = "key,functions,page,symbol,cell,";
const BLOCKS: &str = "key,kind,form,first_folio,include,embedded_page,embedded_rect\n";

/// The rows of the project, its pages, its structure, its devices, its symbols and its report blocks. A position off
/// the page grid is refused, never snapped; a cell that a value type refuses names the reason as a word of the program
/// (`number_why`, `colour_why`), not as the error's own English.
#[test]
fn a_bad_project_row_is_dropped() {
    let rep = |head: &str, tail: &str| format!("{REPS}{head}\n-1F1,-1F1,101,ew.iec.mcb-1pn@qet10,{tail}\n");
    let blocks = |bad: &str| {
        format!("{BLOCKS}R1,{bad}\nR2,toc,ew.frame.qet-a4-landscape-nogrid,3,,,\n")
    };
    let slot = |cell: &str| rep("slot_pos", &format!("B2,{cell}"));
    check_defects(
        &[],
        &[
            (
                "a page of an unknown kind",
                &[(
                    "pages.csv",
                    "key,number,kind,form,grid\n\
                     101,101,multi_line,ew.frame.qet-a4-landscape-grid,qet10\n\
                     102,102,nonsense,ew.frame.qet-a4-landscape-grid,qet10\n",
                )],
                &["002 pages|102 tables-cell-not-one-of: column=kind, value=nonsense"],
                &["pages|101"],
            ),
            (
                "a symbol on an unknown page",
                &[(
                    "representations.csv",
                    "key,functions,page,symbol,cell\n-1F1,-1F1,999,ew.iec.mcb-1pn@qet10,B2\n",
                )],
                &["003 representations|-1F1 tables-unknown: what=page, value=999"],
                &[],
            ),
            (
                "a symbol off the page grid",
                &[("representations.csv", &rep("dx,dy", "B2,5,"))],
                &["002 representations|-1F1 tables-place-off-grid"],
                &[],
            ),
            (
                "a cell the page does not have",
                &[("representations.csv", &rep("dx", "Z9,"))],
                &["002 representations|-1F1 tables-frame-row-range: cell=Z9"],
                &[],
            ),
            (
                "an arrangement the symbol does not define",
                &[("representations.csv", &rep("arrangement", "B2,nonexistent"))],
                &[
                    "002 representations|-1F1 tables-symbol-no-arrangement: \
                     symbol=ew.iec.mcb-1pn@qet10, arrangement=nonexistent",
                ],
                &[],
            ),
            (
                "an arrangement that is no identifier",
                &[("representations.csv", &rep("arrangement", "B2,not an ident!"))],
                &[
                    "002 representations|-1F1 tables-symbol-no-arrangement: \
                     symbol=ew.iec.mcb-1pn@qet10, arrangement=not an ident!",
                ],
                &[],
            ),
            (
                "a text slot the symbol does not have",
                &[("representations.csv", &slot("9 0 0"))],
                &[
                    "002 representations|-1F1 tables-symbol-no-text-slot: symbol=ew.iec.mcb-1pn@qet10, \
                     slot=9",
                ],
                &[],
            ),
            (
                "a text slot moved twice",
                &[("representations.csv", &slot("1 0 0;1 10 10"))],
                &["002 representations|-1F1 tables-slot-moved-twice: slot=1"],
                &[],
            ),
            (
                "a text slot without its second coordinate",
                &[("representations.csv", &slot("1 0"))],
                &["002 representations|-1F1 tables-slot-pos-bad: value=1 0"],
                &[],
            ),
            (
                "a terminal key that is no strip and designation",
                &[
                    (
                        "devices.csv",
                        "key,letter,counter,strip_label_mode\n-1F1,F,1,\n-2F1,F,2,\n-3F1,F,3,\n-1X1,X,1,designation\n",
                    ),
                    ("terminals.csv", "key,strip,seq,designation\nbogus,-1X1,1,1\n"),
                ],
                &["002 terminals|bogus tables-key-must-be: key=-1X1:1"],
                &["devices|-1F1", "devices|-2F1", "devices|-3F1", "devices|-1X1"],
            ),
            (
                "a structure node under an unknown parent",
                &[(
                    "structure.csv",
                    "key,aspect,code,parent\n+A,location,A,\n+B,location,B,+NOPE\n+C,location,C,+A\n",
                )],
                &["003 structure|+B tables-unknown: what=parent, value=+NOPE"],
                &["structure|+A", "structure|+C"],
            ),
            (
                "a structure node under itself",
                &[(
                    "structure.csv",
                    "key,aspect,code,parent\n+A,location,A,+A\n+B,location,B,\n",
                )],
                &["002 structure|+A tables-parent-cycle: rows=structure"],
                &["structure|+B"],
            ),
            (
                "a structure parent cycle and a child of it",
                &[(
                    "structure.csv",
                    "key,aspect,code,parent\n\
                     +A,location,A,+B\n+B,location,B,+A\n+C,location,C,+A\n+D,location,D,\n",
                )],
                &[
                    "002 structure|+A tables-parent-cycle: rows=structure",
                    "002 structure|+B tables-parent-cycle: rows=structure",
                    "003 structure|+C tables-parent-dropped: parent=+A",
                ],
                &["structure|+D"],
            ),
            (
                "a device parent cycle and a child of it",
                &[
                    (
                        "devices.csv",
                        "key,letter,counter,parent\n\
                         -1F1,F,1,\n-1F2,F,2,-1F3\n-1F3,F,3,-1F2\n-1F4,F,4,-1F2\n",
                    ),
                    ("functions.csv", "key,device,fndef\n-1F1,-1F1,ew.fn.mcb-1pn\n"),
                ],
                &[
                    "002 devices|-1F2 tables-parent-cycle: rows=devices",
                    "002 devices|-1F3 tables-parent-cycle: rows=devices",
                    "003 devices|-1F4 tables-parent-dropped: parent=-1F2",
                ],
                &["devices|-1F1", "functions|-1F1"],
            ),
            (
                "a date of another form",
                &[("revisions.csv", "key,date,state\nA,31-12-2026,open\n")],
                &["002 revisions|A tables-cell-not-date: column=date, value=31-12-2026"],
                &[],
            ),
            (
                "a colour profile row of three codes",
                &[
                    (
                        "colour_profile.csv",
                        "key,voltage_class,function,code\n1,24 VDC,Positive,BKBNRD\n",
                    ),
                    PROFILE_ROW,
                ],
                &[
                    "002 colour_profile|1 tables-cell-colour-invalid: column=code, value=BKBNRD, \
                     colour_why=count",
                ],
                &[],
            ),
            (
                "a profile table without its row in profiles.csv",
                &[PROFILE_COLOURS],
                &["003 colour_profile tables-profile-row-missing: kind=colour"],
                &[],
            ),
            (
                "a company code without its colour",
                &[
                    PROFILE_COLOURS,
                    ("profiles.csv", "key,profile,name,dbu_code\nc.p,colour,P,DBU\n"),
                ],
                &[
                    "002 profiles|c.p tables-dbu-code-bad: value=DBU",
                    "003 colour_profile tables-profile-row-missing: kind=colour",
                ],
                &[],
            ),
            (
                "a report block of an unknown form",
                &[("report_blocks.csv", &blocks("toc,ew.frame.nope,2,,,"))],
                &["003 report_blocks|R1 tables-unknown: what=form, value=ew.frame.nope"],
                &["report_blocks|R2"],
            ),
            (
                "a report block of an unknown kind",
                &[(
                    "report_blocks.csv",
                    &blocks("bus_lists,ew.frame.qet-a4-landscape-nogrid,2,,,"),
                )],
                &["002 report_blocks|R1 tables-cell-not-one-of: column=kind, value=bus_lists"],
                &["report_blocks|R2"],
            ),
            (
                "a report block that includes an unknown device",
                &[(
                    "report_blocks.csv",
                    &blocks("toc,ew.frame.qet-a4-landscape-nogrid,2,-1F1;-9Z9,,"),
                )],
                &[
                    "003 report_blocks|R1 tables-unknown-in: what=device, value=-9Z9, column=include",
                ],
                &["report_blocks|R2"],
            ),
            (
                "an embedded page without its rectangle",
                &[(
                    "report_blocks.csv",
                    &blocks("toc,ew.frame.qet-a4-landscape-nogrid,,,101,"),
                )],
                &["002 report_blocks|R1 tables-embedded-columns-go-together"],
                &["report_blocks|R2"],
            ),
            (
                "a rectangle whose second corner is before the first",
                &[(
                    "report_blocks.csv",
                    &blocks("toc,ew.frame.qet-a4-landscape-nogrid,,,101,10;10;0;0"),
                )],
                &["002 report_blocks|R1 tables-rect-reversed: value=10;10;0;0"],
                &["report_blocks|R2"],
            ),
            (
                "a report block with neither a first folio nor a page",
                &[(
                    "report_blocks.csv",
                    &blocks("toc,ew.frame.qet-a4-landscape-nogrid,,,,"),
                )],
                &["002 report_blocks|R1 tables-block-needs-first-folio"],
                &["report_blocks|R2"],
            ),
        ],
    );
}

/// A row of devices.csv is dropped for a quantity of parts that is none or is not written as a number of the project
/// is, and for technical data that are no `<key>=<value>` items of known units, each key once.
#[test]
fn a_bad_cell_of_a_device_drops_it() {
    for (column, cell, says) in [
        (
            "parts",
            "PN-1*1.50",
            "tables-cell-not-dec: column=parts, value=1.50, number_why=not-canonical",
        ),
        (
            "parts",
            "PN-1*x",
            "tables-cell-not-dec: column=parts, value=x, number_why=malformed",
        ),
        ("tech_data", "rated_current", "tables-cell-tech-malformed"),
        (
            "tech_data",
            "rated_current=10 A;rated_current=16 A",
            "tables-cell-key-repeated",
        ),
        (
            "tech_data",
            "rated_current=10 parsec",
            "tables-cell-tech-unit-unknown: column=tech_data, symbol=parsec",
        ),
        ("tech_data", "rated_current=x A", "tables-cell-not-dec"),
        ("tech_data", "=10 A", "tables-cell-not-ident"),
    ] {
        let csv = format!("key,letter,counter,{column}\n-1F1,F,1,\n-2F1,F,2,\n-3F1,F,3,\n-4F1,F,4,{cell}\n");
        let good = ["devices|-1F1", "devices|-2F1", "devices|-3F1"];
        let says = format!("002 devices|-4F1 {says}");
        check_defects(&[], &[(cell, &[("devices.csv", &csv)], &[&says], &good)]);
    }
}

/// The typed revisions: a row that would break a revision invariant is dropped with one error each (a second open
/// revision, EW-INV-016; the author as checker, EW-INV-018; a page listed twice, EW-INV-019), so the batch always
/// loads as a model.
#[test]
fn a_revision_row_that_breaks_an_invariant_is_dropped() {
    check_defects(
        &[("parties.csv", "key,role,name\neng,engineer,<engineer>\nchk,checker,<checker>\n")],
        &[(
            "revisions",
            &[(
                "revisions.csv",
                "key,date,state,author,checker,changed_pages\n\
                 V1.0,2025-03-03,released,,,\n\
                 V2.0,2025-04-14,open,eng,chk,101\n\
                 V3.0,,open,,,\n\
                 V4.0,,released,eng,eng,\n\
                 V5.0,,released,,,101;101\n",
            )],
            &[
                "002 revisions|V3.0 tables-second-open-revision",
                "002 revisions|V4.0 tables-checker-is-author",
                "002 revisions|V5.0 tables-changed-page-twice: value=101",
            ],
            &["revisions|V1.0", "revisions|V2.0"],
        )],
    );
}

fn part<'b>(b: &'b ImportBatch, key: &str) -> &'b Part {
    let id = ids::record_id("parts", key);
    b.lib
        .iter()
        .find_map(|d| match d {
            LibDocument::Part(p) if p.item_id == id => Some(&p.item),
            _ => None,
        })
        .unwrap_or_else(|| panic!("part {key}"))
}

/// Of two rows with one key the first stays; the second is reported and dropped.
#[test]
fn of_a_repeated_key_the_first_row_stays() {
    let b = run(&[
        (
            "devices.csv",
            "key,letter,counter\n-1F1,F,1\n-1F1,F,9\n-2F1,F,2\n-3F1,F,3\n",
        ),
        (
            "parts.csv",
            "key,manufacturer,part_number\nP1,ACME,N1\nP1,ACME,N9\n",
        ),
        (
            "connections.csv",
            "key,a,b,csa\nW1,-1F1:1,-2F1:1,\nW1,-1F1:2,-2F1:2,\n",
        ),
    ]);
    assert_eq!(
        common::findings(&b),
        [
            "002 parts|P1 tables-row-key-duplicate",
            "002 devices|-1F1 tables-row-key-duplicate",
            "002 connections|W1 tables-row-key-duplicate"
        ]
    );
    let ends = b.records.iter().find_map(|r| match r {
        Record::Connection(c) => Some((&c.a, &c.b)),
        _ => None,
    });
    let first = |key: &str| Endpoint::Cp(ids::record_id("functions", key), 0);
    assert_eq!(ends, Some((&first("-1F1"), &first("-2F1"))));
    assert_eq!(part(&b, "P1").part_number.as_str(), "N1");
    assert_eq!(device(&b, "-1F1").expect("the device").tag.counter, Some(1));
}

const PARTS: (&str, &str) = (
    "parts.csv",
    "key,manufacturer,part_number,kind\nP1,ACME,N1,device\n",
);

/// The rows of the part tables.
#[test]
fn a_bad_part_row_is_dropped() {
    check_defects(
        &[],
        &[
            (
                "a part without its manufacturer",
                &[(
                    "parts.csv",
                    "key,manufacturer,part_number\nP1,,N1\nP2,ACME,N2\n",
                )],
                &["002 parts|P1 tables-cell-empty: column=manufacturer"],
                &["parts|P2"],
            ),
            (
                "a part of an unknown kind",
                &[(
                    "parts.csv",
                    "key,manufacturer,part_number,kind\nP1,ACME,N1,nonsense\nP2,ACME,N2,cable\n",
                )],
                &["002 parts|P1 tables-cell-not-one-of: column=kind, value=nonsense"],
                &["parts|P2"],
            ),
        ],
    );
    check_defects(
        &[PARTS],
        &[
            (
                "a point of an unknown part",
                &[(
                    "part_cps.csv",
                    "key,part,idx,designation\nP1:0,P1,0,1\nX:0,NOPE,0,1\n",
                )],
                &["003 part_cps|X:0 tables-unknown: what=part, value=NOPE"],
                &["part_cps|P1 x1"],
            ),
            (
                "a point on an unknown clamp",
                &[(
                    "part_cps.csv",
                    "key,part,idx,designation,clamp\nP1:0,P1,0,1,ZZ\nP1:1,P1,1,2,b\n",
                )],
                &["002 part_cps|P1:0 tables-clamp-bad: column=clamp, value=ZZ"],
                &["part_cps|P1 x1"],
            ),
            (
                "a point number twice",
                &[(
                    "part_cps.csv",
                    "key,part,idx,designation\nP1:0,P1,0,1\nP1:0b,P1,0,2\nP1:1,P1,1,3\n",
                )],
                &["002 part_cps|P1:0b tables-pattern-index-repeats: index=0"],
                &["part_cps|P1 x2"],
            ),
            (
                "PLC data that lack a column or hold an unknown word, and of an unknown part",
                &[(
                    "part_plc.csv",
                    "key,role,io,channel_count,channel_kind,data_type,designation,bit_of,unbound\n\
                     P1,module,,,,,,,\n\
                     P9,module,,,,,,,\n\
                     P2,module,,8,,,,,\n\
                     P3,module,sideways:8,,,,,,\n\
                     P4,robot,,,,,,,\n\
                     P5,module,,,,Bool,,,\n\
                     P6,module,,,,,,,gone\n",
                )],
                &[
                    "002 part_plc|P2 tables-column-required-with: column=channel_kind, \
                     other=channel_count",
                    "002 part_plc|P3 tables-io-bad: value=sideways:8",
                    "002 part_plc|P4 tables-cell-not-one-of: column=role, value=robot",
                    "002 part_plc|P5 tables-columns-need: columns=data_type, designation, \
                     other=channel_count",
                    "002 part_plc|P6 tables-cell-not-one-of: column=unbound, value=gone",
                    "003 part_plc|P9 tables-unknown: what=part, value=P9",
                ],
                &["part_plc|P1 x1"],
            ),
            (
                "a core without its name",
                &[(
                    "cable_cores.csv",
                    "key,part,n,core\nP1:A,P1,0,\nP1:B,P1,1,B\n",
                )],
                &["002 cable_cores|P1:A tables-cell-empty: column=core"],
                &["cable_cores|P1 x1"],
            ),
            (
                "a core of an unknown part",
                &[(
                    "cable_cores.csv",
                    "key,part,n,core\nP1:A,P1,0,A\nX:A,NOPE,0,A\n",
                )],
                &["003 cable_cores|X:A tables-unknown: what=part, value=NOPE"],
                &["cable_cores|P1 x1"],
            ),
            (
                "a function that names a point the part does not have",
                &[
                    ("part_cps.csv", "key,part,idx,designation\nP1:0,P1,0,1\n"),
                    (
                        "part_templates.csv",
                        "key,part,n,fndef,main,cps\nP1:t0,P1,0,ew.fn.mcb-1pn,true,0\nP1:t1,P1,1,ew.fn.mcb-1pn,,5\n",
                    ),
                ],
                &["002 part_templates|P1:t1 tables-template-cp-not-in-pattern: value=5"],
                &["part_cps|P1 x1", "part_templates|P1 x1"],
            ),
            (
                "a function of an unknown definition",
                &[
                    ("part_cps.csv", "key,part,idx,designation\nP1:0,P1,0,1\n"),
                    (
                        "part_templates.csv",
                        "key,part,n,fndef,main,cps\nP1:t0,P1,0,ew.fn.nope,true,0\nP1:t1,P1,1,ew.fn.mcb-1pn,,0\n",
                    ),
                ],
                &["003 part_templates|P1:t0 tables-unknown: what=fndef, value=ew.fn.nope"],
                &["part_cps|P1 x1", "part_templates|P1 x1"],
            ),
        ],
    );
}

/// The `slot_pos` column moves a text slot of the symbol, in symbol coordinates in QET px.
#[test]
fn slot_pos_moves_a_text_slot() {
    let reps = format!("{REPS}slot_pos\n-1F1,-1F1,101,ew.iec.mcb-1pn@qet10,B2,1 -30 45\n");
    let b = run(&[("representations.csv", &reps)]);
    assert_clean(&b);
    let px = |v: i64| ew_units::Grid::QET_1PX.at(v).unwrap();
    let moved: Vec<_> = b
        .records
        .iter()
        .filter_map(|r| match r {
            Record::Representation(r) => Some(&r.text_slots),
            _ => None,
        })
        .flat_map(|slots| slots.iter().map(|s| (s.slot, s.pos, s.angle, s.visible)))
        .collect();
    assert_eq!(
        moved,
        [(1, Some(ew_units::Pt2::new(px(-30), px(45))), None, None)]
    );
}

/// The kind of a report block row is any report kind of this build by its stored spelling, the bus, PLC and fluid
/// lists among them.
#[test]
fn a_report_block_row_takes_every_report_kind() {
    for kind in ["bus_cable_list", "plc_card_list", "tube_list", "medium_overview"] {
        let csv = format!("{BLOCKS}R1,{kind},ew.frame.qet-a4-landscape-nogrid,3,,,\n");
        let b = run(&[("report_blocks.csv", &csv)]);
        assert_clean(&b);
        assert!(b.records.iter().any(|r| matches!(r, Record::ReportBlock(_))), "{kind}");
    }
}

/// With its row in `profiles.csv` a profile table gives the members of the project settings; without one it gives
/// none.
#[test]
fn a_profile_table_gives_the_project_its_profile() {
    let project = |b: &ImportBatch| -> Project {
        (b.records.iter())
            .find_map(|r| match r {
                Record::Project(p) => Some(p.clone()),
                _ => None,
            })
            .expect("the project")
    };
    let b = run(&[PROFILE_COLOURS, PROFILE_ROW]);
    assert_clean(&b);
    let project_with = project(&b);
    let colour = &project_with.settings.extra["colour_profile"];
    assert_eq!(colour["key"], "c.p");
    assert_eq!(colour["codes"][0]["code"], "DBU");
    let without = project(&run(&[PROFILE_COLOURS]));
    assert!(!without.settings.extra.contains_key("colour_profile"));
}

/// Good technical data become typed values of the device, in key order.
#[test]
fn technical_data_cells_are_typed() {
    let csv = "key,letter,counter,tech_data\n-1F1,F,1,setpoint=15 degC;characteristic=C\n-2F1,F,2,\n-3F1,F,3,\n";
    let b = run(&[("devices.csv", csv)]);
    assert_clean(&b);
    let dev = device(&b, "-1F1").expect("the device");
    let keys: Vec<&str> = dev.tech_data.iter().map(|t| t.key.as_str()).collect();
    assert_eq!(keys, ["characteristic", "setpoint"]);
}

// ---- PLC tables ------------------------------------------------------------------------------------------

const PLC: [(&str, &str); 2] = [
    (
        "devices.csv",
        "key,letter,counter,plc_station,plc_role,plc_order,plc_module\n\
         -1F1,F,1,,,,\n\
         -2F1,F,2,,,,\n\
         -3F1,F,3,,,,\n\
         -1U1,U,1,PLC1,valve_terminal,2,\n\
         -1U3,U,3,,,,true\n",
    ),
    (
        "plc_config_projects.csv",
        "key,name,profile,cpu\nPLC1,PLC1,siemens-tia-intl@2027.1,-1F1\n",
    ),
];

/// The station, module, channel, link and project rows import cleanly; a channel ID is `plc_channel_id`.
#[test]
fn the_plc_tables_import() {
    let b = run(&[
        PLC[0],
        PLC[1],
        (
            "channels.csv",
            "key,module,number,kind,address,state,symbol,comment,binding\n\
             -1U3:0,-1U3,0,do,tbd,spare,Y0,a comment,\n\
             -1U3:1,-1U3,1,do,,,,,-1F1:1\n",
        ),
        ("device_links.csv", "key,from,to,kind\nL1,-1U3,-1F1,drives\n"),
    ]);
    assert_clean(&b);
    assert!(
        (b.records.iter())
            .any(|r| matches!(r, Record::DeviceLink(l) if l.kind == DeviceLinkKind::Drives))
    );
    let station = device(&b, "-1U1")
        .and_then(|d| d.aspects.plc_station.as_ref())
        .unwrap();
    assert_eq!(station.role, StationRole::ValveTerminal);
    assert_eq!(station.order, Some(2));
    assert_eq!(
        station.config_project,
        ids::record_id("plc_config_projects", "PLC1")
    );
    let cpu = b.records.iter().find_map(|r| match r {
        Record::PlcConfigProject(p) => p.cpu,
        _ => None,
    });
    assert_eq!(cpu, Some(ids::record_id("devices", "-1F1")));
    assert!(device(&b, "-1U3").unwrap().aspects.plc_module.is_some());
    assert!(device(&b, "-1F1").unwrap().aspects.plc_module.is_none());
    let module: ew_ids::Id<Device> = ids::record_id("devices", "-1U3");
    let all: Vec<&Channel> = b
        .records
        .iter()
        .filter_map(|r| match r {
            Record::Channel(c) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(all.len(), 2);
    let c0 = all.iter().find(|c| c.number == 0).unwrap();
    assert_eq!(c0.id, ew_ids::v5::plc_channel_id::<_, Channel>(module, 0));
    assert_eq!(c0.address, AddrSpec::Tbd);
    assert_eq!(c0.state, Some(ChannelState::Spare));
    assert_eq!(c0.symbol.as_ref().map(|s| s.as_str()), Some("Y0"));
    assert_eq!(c0.comment.as_neutral(), Some("a comment"));
    assert!(c0.binding.is_none());
    let c1 = all.iter().find(|c| c.number == 1).unwrap();
    assert_eq!(c1.address, AddrSpec::Auto);
    assert!(matches!(c1.binding, Some(ew_schema::Endpoint::Cp(_, 0))));
}

/// The rows of the PLC tables. Two rows of one module and number are one channel, whatever their keys; an address is
/// `auto`, `tbd` or `excluded`.
#[test]
fn a_bad_plc_row_is_dropped() {
    check_defects(
        &PLC,
        &[
            (
                "a channel twice",
                &[(
                    "channels.csv",
                    "key,module,number,kind\n-1U3:1,-1U3,1,do\n-1U3:1b,-1U3,1,do\n",
                )],
                &["002 channels|-1U3:1b tables-channel-repeats: module=-1U3, number=1"],
                &["channels|-1U3:1"],
            ),
            (
                "a channel with an address by hand",
                &[(
                    "channels.csv",
                    "key,module,number,kind,address\n-1U3:1,-1U3,1,do,Q0.1\n",
                )],
                &["002 channels|-1U3:1 tables-cell-not-one-of: column=address, value=Q0.1"],
                &[],
            ),
            (
                "channels that name what is not there",
                &[(
                    "channels.csv",
                    "key,module,number,kind,binding,target\n\
                     A,-9U9,0,do,,\n\
                     B,-1U3,1,do,-1F1:99,\n\
                     C,-1U3,2,do,,nope\n\
                     D,-1U3,3,laser,,\n\
                     E,-1U3,70000,do,,\n\
                     F,-1U3,4,do,@J9,\n",
                )],
                &[
                    "003 channels|A tables-unknown-in: what=device, value=-9U9, column=module",
                    "003 channels|B tables-device-no-cp: device=-1F1, designation=99, count=3, \
                     points=1, 2, N",
                    "003 channels|C tables-unknown-in: what=function, value=nope, column=target",
                    "002 channels|D tables-cell-not-one-of: column=kind, value=laser",
                    "002 channels|E tables-cell-out-of-range: column=number, value=70000",
                    "003 channels|F tables-unknown: what=junction, value=J9",
                ],
                &[],
            ),
            (
                "device links to nothing, to itself and of an unknown kind",
                &[(
                    "device_links.csv",
                    "key,from,to,kind\n\
                     ok,-1U3,-1F1,drives\n\
                     unknown,-1U3,-9Z9,drives\n\
                     same,-1U3,-1U3,drives\n\
                     odd,-1U3,-1F1,pushes\n",
                )],
                &[
                    "003 device_links|unknown tables-unknown-in: what=device, value=-9Z9, column=to",
                    "002 device_links|same tables-ends-same-device",
                    "002 device_links|odd tables-cell-not-one-of: column=kind, value=pushes",
                ],
                &["device_links|ok"],
            ),
        ],
    );
    check_defects(
        &[PLC[1]],
        &[(
            "stations without a role, a project or a known one",
            &[(
                "devices.csv",
                "key,letter,counter,plc_station,plc_role,plc_order\n\
                 -1F1,F,1,,,\n\
                 -2F1,F,2,,,\n\
                 -3F1,F,3,,,\n\
                 -1U0,U,9,,valve_terminal,\n\
                 -1U1,U,1,PLC1,,\n\
                 -1U2,U,2,,,5\n\
                 -1U3,U,3,PLC1,sideways,\n\
                 -1U4,U,4,PLC9,drive,\n",
            )],
            &[
                "002 devices|-1U0 tables-column-needs: column=plc_role, other=plc_station",
                "002 devices|-1U1 tables-column-required-with: column=plc_role, other=plc_station",
                "002 devices|-1U2 tables-column-needs: column=plc_order, other=plc_station",
                "002 devices|-1U3 tables-cell-not-one-of: column=plc_role, value=sideways",
                "003 devices|-1U4 tables-unknown-in: what=plc_config_project, value=PLC9, \
                 column=plc_station",
            ],
            &["devices|-1F1", "devices|-2F1", "devices|-3F1"],
        )],
    );
}

/// A project whose CPU is unknown is dropped, and the stations that named it stay as devices without that aspect.
#[test]
fn a_station_of_a_dropped_project_loses_its_aspect_only() {
    let projects = "key,name,profile,cpu\nPLC1,PLC1,siemens-tia-intl@2027.1,-9X9\n";
    let b = run(&[PLC[0], ("plc_config_projects.csv", projects)]);
    assert_eq!(
        common::findings(&b),
        [
            "003 plc_config_projects|PLC1 tables-unknown-in: what=device, value=-9X9, column=cpu",
            "003 devices|-1U1 tables-station-dropped: value=PLC1"
        ]
    );
    assert!(!(b.records.iter()).any(|r| matches!(r, Record::PlcConfigProject(_))));
    let station = device(&b, "-1U1").expect("the device");
    assert!(station.aspects.plc_station.is_none());
}

#[test]
fn the_plc_section_of_a_part_is_read() {
    let b = run(&[
        PARTS,
        (
            "part_plc.csv",
            "key,role,io,channel_count,channel_kind,data_type,designation,bit_of,unbound\n\
             P1,module,out:8;in:16:analog,8,do,Bool,{n},n,deactivated\n",
        ),
    ]);
    assert_clean(&b);
    let plc = part(&b, "P1").sections.plc.as_ref().expect("the PLC section");
    assert_eq!(plc.role, PlcRole::Module);
    let io: Vec<_> = (plc.io.iter())
        .map(|r| (r.dir.clone(), r.bits, r.class.clone()))
        .collect();
    assert_eq!(
        io,
        [
            (IoDir::Out, 8, IoClass::Digital),
            (IoDir::In, 16, IoClass::Analog)
        ]
    );
    let channels = plc.channels.as_ref().unwrap();
    assert_eq!((channels.count, channels.kind.clone()), (8, ChannelKind::Do));
    assert_eq!(channels.designation.as_deref(), Some("{n}"));
    assert_eq!(plc.bit_of, Some(MapSpec::Expr("n".to_owned())));
    assert_eq!(plc.unbound, Some(ChannelState::Deactivated));
}
