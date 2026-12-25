// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The layout tables of the test tables' cabinet (U-50): the records they give, the mechanical
//! columns of `parts.csv`, and the defective rows the emitter refuses.

use crate::common::{self, check_defects};

use ew_import_tables::ids::record_id;
use ew_interop_api::{Code, ImportBatch, ImportInput};
use ew_schema::{
    Carrier, CarrierKind, CarrierParams, CarrierRef, Enclosure, LayoutSpace, LibDocument, LibItem, MountKind,
    MountingSurface, Part, Placement, Record, SurfaceKind,
};
use ew_units::{Nm, Pt2};

const MM: i64 = 1_000_000;

fn mm(v: i64) -> Nm {
    Nm(v * MM)
}

fn pt(u: i64, v: i64) -> Pt2 {
    Pt2::new(mm(u), mm(v))
}

/// The test tables with the file `name` replaced by `text`.
fn fixture_with(name: &str, text: &str) -> ImportBatch {
    let inputs: Vec<ImportInput> = common::fixture_inputs()
        .into_iter()
        .map(|i| {
            if i.name() == name {
                ImportInput::new(name, text.as_bytes().to_vec()).unwrap()
            } else {
                i
            }
        })
        .collect();
    common::import(&inputs).expect("the import succeeds")
}

fn fixture() -> ImportBatch {
    common::import(&common::fixture_inputs()).expect("the test tables import")
}

/// The messages of the findings with `code`.
fn messages(b: &ImportBatch, code: Code) -> Vec<String> {
    b.report.with_code(code).map(|e| e.say.to_string()).collect()
}

fn part<'b>(b: &'b ImportBatch, key: &str) -> &'b Part {
    b.lib
        .iter()
        .find_map(|d| match d {
            LibDocument::Part(p) if p.item.meta.key.as_ref().is_some_and(|k| k.as_str() == key) => {
                Some(&p.item)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("part {key} is embedded"))
}

fn placements(b: &ImportBatch) -> Vec<&Placement> {
    b.records
        .iter()
        .filter_map(|r| match r {
            Record::Placement(p) => Some(p),
            _ => None,
        })
        .collect()
}

/// The space, the enclosure and its plate surface carry the identities of the rule, the plate frame and outline of
/// the tables (plate 650 × 900 mm at (50, 50) mm in the 750 × 1000 mm enclosure) and `pe_bond`.
#[test]
fn the_space_enclosure_and_plate_are_those_of_the_tables() {
    let b = fixture();
    let space = record_id::<LayoutSpace>("layout_spaces", "+J-E-2416");
    let enclosure = record_id::<Enclosure>("enclosures", "-UC1");
    let surface = record_id::<MountingSurface>("mounting_surfaces", "-UC1");
    let s = b
        .records
        .iter()
        .find_map(|r| match r {
            Record::MountingSurface(s) => Some(s),
            _ => None,
        })
        .expect("the plate surface");
    assert_eq!(
        (s.id, s.enclosure, s.kind.clone()),
        (surface, enclosure, SurfaceKind::Plate)
    );
    assert_eq!(s.frame.t, [mm(50), mm(50), Nm::ZERO]);
    assert_eq!(s.usable, vec![pt(0, 0), pt(650, 0), pt(650, 900), pt(0, 900)]);
    assert!(s.pe_bond);
    assert!(s.device.is_some(), "the plate device -UC1-plate");
    assert!(
        b.records
            .iter()
            .any(|r| matches!(r, Record::Enclosure(e) if e.id == enclosure && e.space == space))
    );
    assert!(
        b.records
            .iter()
            .any(|r| matches!(r, Record::LayoutSpace(l) if l.id == space))
    );
}

/// R1 is a TS 35 × 7.5 rail from (40, 740) to (610, 740) mm with its part and `pe_bond`; D1 a 40 × 60 mm duct.
#[test]
fn the_carriers_are_those_of_the_tables() {
    let b = fixture();
    let carrier = |key: &str| -> &Carrier {
        let id = record_id::<Carrier>("carriers", key);
        b.records
            .iter()
            .find_map(|r| match r {
                Record::Carrier(c) if c.id == id => Some(c),
                _ => None,
            })
            .unwrap_or_else(|| panic!("carrier {key}"))
    };
    let r1 = carrier("R1");
    assert_eq!(r1.kind, CarrierKind::Rail);
    assert_eq!(r1.path, vec![pt(40, 740), pt(610, 740)]);
    assert!(matches!(&r1.params, CarrierParams::Rail(p) if p.profile == MountKind::Ts35x7_5));
    assert!(r1.pe_bond && r1.part.is_some());
    let d1 = carrier("D1");
    assert_eq!(d1.kind, CarrierKind::Duct);
    assert!(matches!(&d1.params, CarrierParams::Duct(p) if p.width == mm(40) && p.height == mm(60)));
    assert!(!d1.pe_bond);
}

/// A placement sits at `t = (s, 0, 0)` on its rail; a strip has no part, a device with a part names its copy.
#[test]
fn the_placements_are_rail_poses() {
    let b = fixture();
    let all = placements(&b);
    let by_key = |key: &str| {
        let id = record_id::<Placement>("placements", key);
        *all.iter()
            .find(|p| p.id == id)
            .unwrap_or_else(|| panic!("placement {key}"))
    };
    let x1031 = by_key("-X1031");
    assert_eq!(x1031.pose.t, [Nm(58_600_000), Nm::ZERO, Nm::ZERO]);
    assert_eq!(x1031.part, None, "a strip is placed whole");
    assert_eq!(x1031.carrier, CarrierRef::Carrier(record_id("carriers", "R2")));
    let g1 = by_key("-102G1");
    assert!(g1.part.is_some());
    assert!(all.iter().all(|p| !p.locked && p.function.is_none()));
}

/// The mechanical columns give `mech` and the carrier sections; the enclosure section names its plate part.
#[test]
fn the_parts_carry_their_mechanical_data() {
    let b = fixture();
    let psu = part(&b, "2904602");
    let mech = psu.mech.as_ref().expect("2904602 has mech");
    assert_eq!(
        (mech.width, mech.height, mech.depth),
        (Some(mm(70)), Some(mm(130)), Some(mm(125)))
    );
    assert_eq!(mech.mount_kind, Some(MountKind::Ts35x7_5));
    let enc = part(&b, "NSYPLA1074G")
        .sections
        .enclosure
        .as_ref()
        .expect("an enclosure section");
    assert_eq!(
        (enc.width, enc.height, enc.depth),
        (Some(mm(750)), Some(mm(1000)), Some(mm(420)))
    );
    let plate = enc.plate.as_ref().expect("the plate part");
    assert_eq!(plate.item, record_id::<LibItem>("parts", "NSYPMM107"));
    let mp = part(&b, "NSYPMM107")
        .sections
        .mounting_plate
        .as_ref()
        .expect("a plate section");
    assert_eq!((mp.width, mp.height), (Some(mm(650)), Some(mm(900))));
    let rail = part(&b, "TBD DIN rail")
        .sections
        .rail
        .as_ref()
        .expect("a rail section");
    assert_eq!(rail.profile, MountKind::Ts35x7_5);
}

/// Folio 902's view columns give its surface view (the plate of -UC1, its origin at (25, 167) mm,
/// abbreviated labels).
#[test]
fn the_view_columns_give_902_its_surface_view() {
    let b = fixture();
    let views: Vec<_> = b
        .records
        .iter()
        .filter_map(|r| match r {
            Record::PageItem(i) => match &i.kind {
                ew_schema::PageItemKind::SurfaceView(v) => Some((i.page, v)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(views.len(), 1);
    let (page, view) = views[0];
    assert_eq!(page, record_id("pages", "902"));
    assert_eq!(
        (view.surface, view.datum_at, view.label_mode.clone()),
        (
            record_id::<MountingSurface>("mounting_surfaces", "-UC1"),
            pt(25, 167),
            ew_schema::SurfaceLabelMode::Abbreviated
        )
    );
}

/// A cabinet at +A: the enclosure -UC1 with a rail and a duct, and the devices -1G1 with its part and -1F1.
const CABINET: [(&str, &str); 6] = [
    ("structure.csv", "key,aspect,code\n+A,location,A\n+B,location,B\n"),
    ("layout_spaces.csv", "key,location\n+A,+A\n"),
    (
        "parts.csv",
        "key,manufacturer,part_number,mount_kind\nPSU,ACME,PSU,ts35x7_5\nNODE,ACME,NODE,ts35x7_5\n",
    ),
    (
        "devices.csv",
        "key,letter,counter,parts\n-1F1,F,1,\n-2F1,F,2,\n-3F1,F,3,\n-1G1,G,1,PSU\n-UC1,U,1,\n-UC1-plate,U,2,\n",
    ),
    (
        "enclosures.csv",
        "key,space,device,plate_device,plate_frame,plate_usable\n\
         -UC1,+A,-UC1,-UC1-plate,50 50,0 0;650 0;650 900;0 900\n",
    ),
    (
        "carriers.csv",
        "key,surface,kind,path,profile,width,height\n\
         D1,-UC1,duct,0 880;650 880,,40,60\nR1,-UC1,rail,40 740;610 740,ts35x7_5,,\n",
    ),
];

/// The rows of the layout tables and of the view columns of pages.csv.
#[test]
fn a_bad_layout_row_is_dropped() {
    let views = [
        ("multi_line", "-UC1,0 0,full"),
        ("panel_layout", "-UC9,25 167,abbreviated"),
        ("panel_layout", "-UC1,,"),
    ]
    .map(|(kind, columns)| {
        format!(
            "key,number,kind,form,grid,view_surface,view_datum,view_label_mode\n\
             101,101,multi_line,ew.frame.qet-a4-landscape-grid,qet10,,,\n\
             902,902,{kind},ew.frame.qet-a4-landscape-grid,qet10,{columns}\n"
        )
    });
    check_defects(
        &CABINET,
        &[
            (
                "placements on a duct, of a part of another device, twice, on no carrier and before the rail",
                &[(
                    "placements.csv",
                    "key,device,part,carrier,s\n\
                     a,-1G1,PSU,D1,10\n\
                     b,-1G1,NODE,R1,10\n\
                     c,-1G1,PSU,R1,10\n\
                     d,-1G1,PSU,R1,90\n\
                     e,-1F1,,R9,10\n\
                     f,-2F1,,R1,-1\n",
                )],
                &[
                    "002 placements|a tables-carrier-is-duct: carrier=D1",
                    "002 placements|b tables-device-not-using-part: device=-1G1, part=NODE",
                    "002 placements|d tables-device-already-placed: device=-1G1, first=c",
                    "003 placements|e tables-unknown: what=carrier, value=R9",
                    "002 placements|f tables-rail-position-negative",
                ],
                &["placements|c"],
            ),
            (
                "a rail of three points, a slanted duct, a rail without a profile and one in no enclosure",
                &[(
                    "carriers.csv",
                    "key,surface,kind,path,profile,width,height\n\
                     R1,-UC1,rail,0 0;10 0;20 0,ts35x7_5,,\n\
                     D1,-UC1,duct,0 0;10 10,,40,60\n\
                     R2,-UC1,rail,0 0;10 0,,,\n\
                     R3,-UC9,rail,0 0;10 0,ts32,,\n",
                )],
                &[
                    "002 carriers|R1 tables-path-rail-points: count=3",
                    "002 carriers|D1 tables-path-slanted: index=0",
                    "002 carriers|R2 tables-rail-profile-bad",
                    "003 carriers|R3 tables-unknown-in: what=enclosure, value=-UC9, column=surface",
                ],
                &[],
            ),
            (
                "a second space of one location and one of an unknown location",
                &[(
                    "layout_spaces.csv",
                    "key,location\n+A,+A\nsecond,+A\nnowhere,+NOWHERE\n",
                )],
                &[
                    "002 layout_spaces|second tables-location-has-space: first=+A",
                    "003 layout_spaces|nowhere tables-unknown: what=structure_node, value=+NOWHERE",
                ],
                &["layout_spaces|+A"],
            ),
            (
                "a cabinet view on a schematic page",
                &[("pages.csv", &views[0])],
                &["002 pages|902 tables-surface-view-needs-panel-layout"],
                &["pages|101", "pages|902"],
            ),
            (
                "a cabinet view of an unknown enclosure",
                &[("pages.csv", &views[1])],
                &[
                    "003 pages|902 tables-unknown-in: what=enclosure, value=-UC9, column=view_surface",
                ],
                &["pages|101", "pages|902"],
            ),
            (
                "a cabinet view without its datum",
                &[("pages.csv", &views[2])],
                &["002 pages|902 tables-view-columns-go-together"],
                &["pages|101", "pages|902"],
            ),
        ],
    );
    // The page of a bad view stays, without the view.
    for pages in &views {
        let b = common::run(&[&CABINET[..], &[("pages.csv", pages)]].concat());
        assert!(!b.records.iter().any(|r| matches!(r, Record::PageItem(_))), "{pages}");
    }
}

/// Of a repeated `pages.csv` key, the page and its view come from the same row. A malformed first row of 902
/// (grid `bad`) does not import, its valid second row does, and the view is the second row's; with a valid first
/// row, the first row gives both and the repeated row is dropped whole.
#[test]
fn a_repeated_page_key_takes_its_view_from_the_row_that_imported() {
    let pages_and_views = |b: &ImportBatch| -> (Vec<ew_schema::Page>, Vec<ew_schema::PageItem>) {
        let page = record_id::<ew_schema::Page>("pages", "902");
        let pages = b
            .records
            .iter()
            .filter_map(|r| match r {
                Record::Page(p) if p.id == page => Some(p.clone()),
                _ => None,
            })
            .collect();
        let items = b
            .records
            .iter()
            .filter_map(|r| match r {
                Record::PageItem(i) if i.page == page => Some(i.clone()),
                _ => None,
            })
            .collect();
        (pages, items)
    };
    let expected = pages_and_views(&fixture());
    assert_eq!((expected.0.len(), expected.1.len()), (1, 1));

    let pages = std::fs::read_to_string(common::fixture_dir().join("pages.csv")).unwrap();
    let row = pages.lines().find(|l| l.starts_with("902,")).unwrap().to_owned();
    let other = row.replace(",qet10,-UC1,25 167,abbreviated", ",qet10,-UC1,0 0,full");
    let malformed = row.replace(",qet10,-UC1,25 167,abbreviated", ",bad,-UC1,0 0,full");
    assert!(other != row && malformed != row);
    let with_902 = |rows: [&str; 2]| -> String {
        pages
            .lines()
            .map(|l| {
                if l.starts_with("902,") {
                    rows.join("\n")
                } else {
                    l.to_owned()
                }
            })
            .map(|l| l + "\n")
            .collect()
    };

    // The malformed first row is refused, and the second row gives the page and the view.
    let b = fixture_with("pages.csv", &with_902([&malformed, &row]));
    assert_eq!(
        messages(&b, Code::MALFORMED_ITEM)
            .into_iter()
            .filter(|m| m.contains("=bad"))
            .collect::<Vec<_>>(),
        vec!["tables-grid-bad: value=bad".to_owned()]
    );
    assert_eq!(pages_and_views(&b), expected);

    // A valid first row gives both; the repeated second row is dropped as a duplicate.
    let b = fixture_with("pages.csv", &with_902([&row, &other]));
    assert_eq!(pages_and_views(&b), expected);
}
