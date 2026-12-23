// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The public items below the shell: the place catalogue on the sample project
//! and on a new project, the starter embedding, symbol shapes against the drawn CPs and `Orient2`, and the page
//! tables of folios 101 to 103 against what the sample's script draws, `cp_point` and the scene's wires.

use crate::common;

use ew_api::geometry::{orient_dir, orient_point};
use ew_api::output::{TableEnd, page_layer};
use ew_api::symbols::Ident;
use ew_api::{AnyCommand, NewProjectKind, ProjectTemplate, Session, SessionOptions};
use ew_derive::{PageOrder, cp_point};
use ew_dl::{ItemKind, Layer, PathEl};
use ew_ids::{Id, Uuid};
use ew_schema::{Device, Function, Representation};
use ew_units::{Grid, Nm, Orient2, Pt2};

/// A symbol's CP drawn at `pos` plus its turned offset `at` on a page of `grid`: the grid's own number where the sum
/// lies within 1 nm of a grid position (docs/design/06a-drafting.md §2.1).
fn drawn_at(grid: (i64, i64), pos: (i64, i64), at: (i64, i64)) -> (i64, i64) {
    let g = Grid::new(grid.0.unsigned_abs(), grid.1.unsigned_abs()).expect("a grid");
    let p = g.settle_point(Pt2::new(Nm(pos.0 + at.0), Nm(pos.1 + at.1)));
    (p.x.0, p.y.0)
}

fn fresh() -> Session {
    let options = SessionOptions {
        ids: Some(ew_testids::seeded_ids(7)),
        ..SessionOptions::default()
    };
    Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options).unwrap()
}

#[test]
fn the_catalogue_of_folio_102_keeps_the_grid_family_and_maps_the_letters() {
    let s = common::sample();
    let cat = s.place_catalogue("102").expect("folio 102 is drawn");
    assert!(!cat.symbols.is_empty());
    assert!(
        cat.symbols.iter().all(|r| r.key.ends_with("@qet10")),
        "a QET-grid page lists the @qet10 edition only"
    );
    let keys: Vec<&str> = cat.symbols.iter().map(|r| r.key.as_str()).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted, "key order");
    let row = |key: &str| {
        cat.symbols
            .iter()
            .find(|r| r.key == key)
            .unwrap_or_else(|| panic!("{key}"))
    };
    // The MCB is embedded in the sample; its letter is the identifier set's mapping of its category, which -102F1's
    // letter F shows.
    let mcb = row("ew.iec.mcb-1p@qet10");
    assert!(mcb.copy.is_some(), "embedded");
    assert!(
        s.starter_embed("ew.iec.mcb-1p@qet10").is_none(),
        "an embedded symbol needs no embedding"
    );
    assert_eq!(mcb.fndef_key, "ew.fn.mcb-1p");
    assert_eq!(mcb.rep_type, "multi_line");
    assert!(mcb.allowed && !mcb.black_box && !mcb.terminal);
    let tables = s.page_tables("102").unwrap();
    let q = s.query();
    let f1 = tables
        .reps
        .iter()
        .find(|r| r.symbol_key == "ew.iec.mcb-1p@qet10")
        .and_then(|r| r.device)
        .and_then(|d| q.devices().get(Id::<Device>::from_uuid(d)).cloned())
        .expect("-102F1");
    assert_eq!(mcb.letter.as_ref(), Some(&f1.tag.letter));
    assert_eq!(mcb.letter.as_ref().map(Ident::as_str), Some("F"));
    assert!(row("ew.gen.blackbox@qet10").black_box);
    assert!(row("ew.iec.terminal@qet10").terminal);
    assert_eq!(
        row("ew.iec.terminal@qet10").letter.as_ref().map(Ident::as_str),
        Some("X")
    );
    // A starter symbol the sample has not embedded is listed as one.
    assert!(
        cat.symbols.iter().any(|r| r.copy.is_none()),
        "starter rows beside the embedded ones"
    );
    // Parts: every embedded part copy, then every part with a template of the system libraries the project does not
    // hold, each group in the order (maker, part number, copy) (the project's own first);
    // a template function names a symbol of the page that draws its FnDef.
    let order: Vec<(bool, &str, &str, Uuid)> = cat
        .parts
        .iter()
        .map(|p| {
            (
                p.library.is_some(),
                p.manufacturer.as_str(),
                p.part_number.as_str(),
                p.copy,
            )
        })
        .collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(order, sorted, "the embedded parts first, then the library parts");
    // The sample's own copy of the breaker part EW-GEN-MCB-1 is a project row with its template's one function.
    let mcb_part = cat
        .parts
        .iter()
        .find(|p| p.part_number == "EW-GEN-MCB-1")
        .expect("the project's EW-GEN-MCB-1");
    assert_eq!((mcb_part.library, mcb_part.functions.len()), (None, 1));
    // An embedded part's maker comes from its own maker field, as the Parts row names it.
    for p in cat.parts.iter().filter(|p| p.library.is_none()) {
        let copy = q.parts().get(Id::from_uuid(p.copy)).expect("held");
        assert_eq!(
            p.manufacturer,
            ew_derive::manufacturer_name(&q, &copy.item.manufacturer),
            "{}",
            p.part_number
        );
    }
    assert_eq!(mcb_part.manufacturer, "Generic");
    assert!(cat.parts.iter().any(|p| p.library.is_none()), "embedded rows");
    let library: Vec<&str> = cat
        .parts
        .iter()
        .filter(|p| p.library.is_some())
        .map(|p| p.part_number.as_str())
        .collect();
    assert!(!library.is_empty());
    assert!(library.iter().all(|n| n.starts_with("EW-GEN-")), "{library:?}");
    for p in &cat.parts {
        assert!(p.library.is_none() || !p.functions.is_empty());
        for (i, f) in p.functions.iter().enumerate() {
            assert_eq!(usize::from(f.index), i);
            // The picker's words for the entry, never its FnDef key where the FnDef has a category.
            assert!(!f.kind_text.english().is_empty());
            if f.fndef_key == "ew.fn.contact-no" {
                assert!(
                    f.kind_text.english().starts_with("NO contact "),
                    "{}",
                    f.kind_text.english()
                );
            }
            // A change-over contact is spelled out, never "CO".
            if f.fndef_key == "ew.fn.contact-co" {
                assert!(
                    f.kind_text.english().starts_with("Changeover contact "),
                    "{}",
                    f.kind_text.english()
                );
            }
            if let Some(key) = &f.symbol {
                let r = row(key);
                // A black box on its own FnDef (the supply's) is drawn by the black box frame.
                assert!(
                    r.fndef_key == f.fndef_key || r.black_box,
                    "{} {}",
                    r.fndef_key,
                    f.fndef_key
                );
                assert!(r.allowed);
            }
        }
    }
    // The contactor's second entry reads as the part names it.
    let con = cat
        .parts
        .iter()
        .find(|p| p.part_number == "EW-GEN-CON-1")
        .expect("the generic contactor");
    assert_eq!(con.functions[1].kind_text.english(), "NO contact 1-2");
    // A coil's category entry that repeats its CPs (`A1A2`) is dropped.
    assert_eq!(con.functions[0].fndef_key, "ew.fn.coil");
    assert_eq!(con.functions[0].kind_text.english(), "Coil A1-A2");
    // The picker leads with the part's description in words.
    assert!(!con.description.is_empty(), "the generic contactor's description");
    assert_ne!(con.description, con.part_number);
    // The generic relay's change-over contacts read as words (not "CO").
    let rly = cat
        .parts
        .iter()
        .find(|p| p.part_number == "EW-GEN-RLY-1")
        .expect("the generic relay");
    assert!(
        rly.functions
            .iter()
            .any(|f| f.kind_text.english().starts_with("Changeover contact ")),
        "{:?}",
        rly.functions.iter().map(|f| &f.kind_text).collect::<Vec<_>>()
    );
    // An unknown or generated page has no catalogue.
    assert!(s.place_catalogue("no such folio").is_none());
}

#[test]
fn a_new_project_lists_starter_rows_only_and_embeds_a_starter_symbol_once() {
    let mut s = fresh();
    let folio = s.page_labels()[0].clone();
    let cat = s.place_catalogue(&folio).unwrap();
    assert!(!cat.symbols.is_empty());
    assert!(cat.symbols.iter().all(|r| r.copy.is_none()), "starter rows only");
    // The parts are the starter parts' rows, none embedded.
    assert!(!cat.parts.is_empty());
    assert!(
        cat.parts
            .iter()
            .all(|p| p.library.is_some() || p.part_number.starts_with("EW-GEN-LKN-")),
        "library rows only (except stock locknut accessories)"
    );
    // The page's grid family: the native edition on a page that is not on the QET grid.
    let qet = s.page_grid(&folio).unwrap().num_nm == 7_937_500;
    assert!(cat.symbols.iter().all(|r| r.key.ends_with("@qet10") == qet));
    let key = cat
        .symbols
        .iter()
        .find(|r| r.key.starts_with("ew.iec.mcb-1p"))
        .unwrap()
        .key
        .clone();
    // The closure: the symbol and its FnDef.
    let params = s.starter_embed(&key).expect("nothing embedded yet");
    let copies = &params.copies;
    assert_eq!(copies.len(), 2);
    assert_eq!(copies[0]["$k"], "symbol");
    assert_eq!(copies[1]["$k"], "fndef");
    s.execute(&AnyCommand {
        name: "library.embed".into(),
        params: serde_json::json!(params),
    })
    .unwrap();
    assert!(s.starter_embed(&key).is_none(), "both embedded");
    let cat = s.place_catalogue(&folio).unwrap();
    let row = cat.symbols.iter().find(|r| r.key == key).unwrap();
    assert!(row.copy.is_some(), "listed once, as embedded");
    assert_eq!(cat.symbols.iter().filter(|r| r.key == key).count(), 1);
    // A second symbol of the same FnDef family: only what is not embedded (the 1+N MCB has its own FnDef).
    let other = if qet {
        "ew.iec.mcb-1pn@qet10"
    } else {
        "ew.iec.mcb-1pn"
    };
    let params = s.starter_embed(other).unwrap();
    assert_eq!(params.copies.len(), 2);
    // Not a starter symbol, or a FnDef key: none.
    assert!(s.starter_embed("ew.fn.mcb-1p").is_none());
    assert!(s.starter_embed("no.such.symbol").is_none());
}

#[test]
fn symbol_shapes_give_the_drawn_cp_positions_under_every_orientation() {
    let s = common::sample();
    let tables = s.page_tables("101").unwrap();
    let q = s.query();
    let page = Id::from_uuid(tables.page);
    for rep in &tables.reps {
        let shape = s.symbol_shape(rep.symbol).expect("an embedded symbol");
        assert_eq!(shape.key, rep.symbol_key);
        let record = q
            .reps()
            .get(Id::<Representation>::from_uuid(rep.id))
            .unwrap()
            .clone();
        let symbol = q.symbols().get(record.symbol).unwrap().clone();
        assert_eq!(shape.cps.len(), symbol.item.cps.len());
        for (cp, def) in shape.cps.iter().zip(symbol.item.cps.iter()) {
            assert_eq!((cp.symbol_cp, cp.fn_cp), (def.idx, def.fn_cp));
            // The drawn position at the representation's orientation is `cp_point`.
            let (function, idx) = match record.pin_map.iter().find(|p| p.symbol_cp == cp.symbol_cp) {
                Some(p) => (p.function, p.idx),
                None => (record.functions[0], cp.fn_cp),
            };
            let at = orient_point(rep.orient, cp.at);
            let drawn = cp_point(&q, function, idx, page).unwrap();
            assert_eq!(drawn_at(tables.grid, rep.pos, at), (drawn.x.0, drawn.y.0));
            // Under all eight orientations, `Orient2`'s mapping (the scene's `lower` places CPs by it).
            for (o, v) in Orient2::ALL.iter().enumerate() {
                let p = v.apply(Pt2::new(Nm(cp.at.0), Nm(cp.at.1)));
                assert_eq!(orient_point(o as u8, cp.at), (p.x.0, p.y.0));
                let _ = orient_dir(o as u8, cp.dir);
            }
        }
        assert!(shape.body[0] <= shape.body[2] && shape.body[1] <= shape.body[3]);
        assert!(!shape.outline.is_empty(), "{}", shape.key);
    }
    assert!(s.symbol_shape(Uuid::nil()).is_none());
}

#[test]
fn the_page_tables_of_folios_101_to_103_match_the_drawing_and_the_scene() {
    let s = common::sample();
    let q = s.query();
    let order = q.get::<PageOrder>(());
    // The symbols the script draws: on 101 five incoming marks, the five supply terminals, the main switch, the
    // breaker, the power supply, six outgoing marks and the earth stud; on 102 three incoming marks, the breaker, eight terminals,
    // two push buttons, the contactor's contact and coil and the lamp; on 103 four incoming marks, the motor breaker,
    // the contactor's three main contacts, five terminals, the motor and the plate's earth stud.
    for (folio, reps) in [("101", 20), ("102", 17), ("103", 15)] {
        let t = s.page_tables(folio).unwrap();
        assert_eq!(t.folio, folio);
        assert_eq!(t.grid, (7_937_500, 3));
        assert_eq!(t.reps.len(), reps, "{folio}");
        // By place and label, the ID only as the last key.
        let rep_key = |r: &ew_api::output::TableRep| (r.pos.1, r.pos.0, r.id);
        assert!(
            t.reps.windows(2).all(|w| rep_key(&w[0]) < rep_key(&w[1])),
            "place order"
        );
        assert!(
            t.cps.windows(2).all(|w| {
                ew_mltext::natural_cmp(&w[0].label, &w[1].label)
                    .then_with(|| w[0].label.cmp(&w[1].label))
                    .then_with(|| (w[0].at.1, w[0].at.0, w[0].id).cmp(&(w[1].at.1, w[1].at.0, w[1].id)))
                    .is_lt()
            }),
            "label order"
        );
        let conn_key = |c: &ew_api::output::TableConnection| {
            let yx = |p: Option<&(i64, i64)>| p.map(|p| (p.1, p.0));
            (yx(c.polyline.first()), yx(c.polyline.last()), c.id)
        };
        assert!(
            t.connections
                .windows(2)
                .all(|w| conn_key(&w[0]) < conn_key(&w[1])),
            "place order"
        );
        let junction_key = |j: &ew_api::output::TableJunction| (j.at.1, j.at.0, j.id);
        assert!(
            t.junctions
                .windows(2)
                .all(|w| junction_key(&w[0]) < junction_key(&w[1])),
            "place order"
        );
        // A CP lists its connections in the table's order.
        for cp in &t.cps {
            let pos: Vec<usize> = cp
                .connections
                .iter()
                .map(|c| t.connections.iter().position(|x| x.id == *c).unwrap())
                .collect();
            assert!(pos.windows(2).all(|w| w[0] < w[1]), "{}", cp.label);
        }
        // Not the ID order of the tables: on 101 the script drew the incoming marks before the terminals beside them.
        if folio == "101" {
            assert!(
                !t.reps.windows(2).all(|w| w[0].id < w[1].id),
                "{folio}: the place order is not the ID order"
            );
        }
        // Every CP: `cp_point`, and for a symbol CP the shape's position at the orientation (the arithmetic of
        // `ew_commands::geometry::cp_position`).
        let page = Id::from_uuid(t.page);
        for cp in &t.cps {
            let f = Id::<Function>::from_uuid(cp.function);
            let p = cp_point(&q, f, cp.idx, page).unwrap();
            assert_eq!(cp.at, (p.x.0, p.y.0), "{}", cp.label);
            let rep = t.reps.iter().find(|r| r.id == cp.rep).unwrap();
            if rep.black_box.is_none() && rep.rep_type != "strip_segment" {
                let shape = s.symbol_shape(rep.symbol).unwrap();
                let hit = shape
                    .cps
                    .iter()
                    .any(|sc| drawn_at(t.grid, rep.pos, orient_point(rep.orient, sc.at)) == cp.at);
                assert!(hit, "{}", cp.label);
            }
            assert!(cp.dir.is_some(), "{}", cp.label);
        }
        // The page CPs of the viewer are these CPs (same IDs).
        let mut viewer: Vec<Uuid> = s.page_cps(folio).iter().map(|c| c.id).collect();
        viewer.sort();
        let mut ours: Vec<Uuid> = t.cps.iter().map(|c| c.id).collect();
        ours.sort();
        assert_eq!(viewer, ours, "{folio}");
        // Every connection's polyline is the scene's wire.
        let entry = order.entries.iter().find(|e| e.folio == folio).unwrap();
        let wires = page_layer(&q, entry.page, Layer::Wires);
        for c in &t.connections {
            let drawn: Vec<(i64, i64)> = wires
                .list
                .items
                .iter()
                .find(|i| i.entity.map(|e| e.0) == Some(c.id))
                .and_then(|i| match &i.kind {
                    ItemKind::Path(p) => Some(
                        p.path
                            .els
                            .iter()
                            .filter_map(|el| match el {
                                PathEl::MoveTo(p) | PathEl::LineTo(p) => Some((p.x.0, p.y.0)),
                                _ => None,
                            })
                            .collect(),
                    ),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("no wire for {}", c.id));
            assert!(
                crate::drawn_path_agreement::drawn_as(
                    &c.polyline,
                    &drawn,
                    crate::drawn_path_agreement::bevel_ends(c, &t.junctions),
                ),
                "{folio} {}: {:?} {drawn:?}",
                c.id,
                c.polyline
            );
            for end in [c.a, c.b] {
                if let TableEnd::Junction { id } = end {
                    assert!(t.junctions.iter().any(|j| j.id == id));
                }
            }
        }
    }
    // Junctions, where the script starts a wire on another: 4 on 101, 2 on 102, 1 on 103, with effective wirings.
    let j = |f: &str| s.page_tables(f).unwrap().junctions;
    assert_eq!((j("101").len(), j("102").len(), j("103").len()), (4, 2, 1));
    for junction in j("101").iter().chain(j("102").iter()) {
        assert!(matches!(junction.wiring.as_str(), "star" | "chain"));
        assert!(matches!(junction.style.as_str(), "dot" | "bevel"));
        assert!(!junction.sequence.is_empty());
    }
    // A black box's outline and CPs are absolute; folio 104's boxes (the PLC CPU, its two cards, and -201K1).
    let t = s.page_tables("104").unwrap();
    let boxes: std::collections::BTreeSet<Uuid> = t
        .reps
        .iter()
        .filter_map(|r| {
            let b = r.black_box.as_ref()?;
            assert!(!b.outline.is_empty() && !b.cps.is_empty(), "box {}", r.id);
            Some(r.id)
        })
        .collect();
    for prefix in ["-104A1:", "-104A1-A1:", "-104A1-A2:", "-201K1:"] {
        assert!(
            t.cps
                .iter()
                .any(|c| boxes.contains(&c.rep) && c.label.starts_with(prefix)),
            "missing black box CPs for {prefix}"
        );
    }
    // IPs carry their names.
    let t = s.page_tables("101").unwrap();
    let ips: Vec<&str> = t
        .reps
        .iter()
        .filter_map(|r| r.ip.as_ref().map(|i| i.name.as_str()))
        .collect();
    assert!(ips.contains(&"24V"), "{ips:?}");
    assert!(s.page_tables("no such folio").is_none());
}

/// `TableRep::tag_at` stands where the scene prints the tag, after the tag rule
/// moved it, never at the tag slot's default: on every drawn page of the sample,
/// each reported tag is the labels layer's anchor of its representation's tag, raised by the one text height of its
/// style: one for the devices' tags, one for the terminals' designations, one for the small tags of the cylinder
/// sensors' marks.
#[test]
fn tag_at_is_where_the_labels_layer_prints_the_tag() {
    let s = common::sample();
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let mut raised = std::collections::BTreeSet::new();
    let mut reported = 0;
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Kind {
        Device,
        Terminal,
        Mark,
    }
    let kind = |rep: &ew_api::output::TableRep| {
        if rep.symbol_key.starts_with("ew.iso.cylinder-sensor@") {
            return Kind::Mark;
        }
        let terminal = rep
            .device
            .and_then(|d| q.devices().get(Id::<Device>::from_uuid(d)).cloned())
            .is_some_and(|d| d.aspects.terminal.is_some());
        if terminal { Kind::Terminal } else { Kind::Device }
    };
    for entry in &order.entries {
        let Some(t) = s.page_tables(&entry.folio) else {
            continue;
        };
        let labels = page_layer(&q, entry.page, Layer::Labels);
        let ew_derive::PageRef::Drawn(page) = entry.page else {
            continue;
        };
        let quiet = q.get::<ew_derive::QuietSlotsOf>(page);
        for rep in &t.reps {
            let Some(at) = rep.tag_at else { continue };
            let Some(drawn) = labels.tags.get(&rep.id) else {
                // A row of one device's symbols prints its tag once.
                let id = Id::from_uuid(rep.id);
                let in_row =
                    (quiet.iter()).any(|((r, _), at)| *r == id && matches!(at, ew_derive::Quiet::InRow(_)));
                assert!(
                    in_row,
                    "{}: the labels layer prints the tag of {}",
                    entry.folio, rep.id
                );
                continue;
            };
            assert_eq!(at.0, drawn.x.0, "{}: {}", entry.folio, rep.id);
            raised.insert((kind(rep), drawn.y.0 - at.1));
            reported += 1;
        }
    }
    assert!(reported > 0);
    let kinds: Vec<Kind> = raised.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        kinds,
        [Kind::Device, Kind::Terminal, Kind::Mark],
        "one raise each, the style's text height: {raised:?}"
    );
}

/// The catalogue lists every terminal strip of the project by its printed tag, with the next free decimal
/// designation and the next sequence number as `terminal.add` would take them; a new strip has none used.
#[test]
fn the_catalogue_lists_the_strips_with_their_next_designation_and_sequence_number() {
    let s = common::sample();
    let cat = s.place_catalogue("103").unwrap();
    let strip = |tag: &str| {
        cat.strips
            .iter()
            .find(|r| r.tag == tag)
            .unwrap_or_else(|| panic!("{tag} in {:?}", cat.strips))
    };
    // -X1021's terminals are 1 to 8: the next designation is 9, the next sequence number 9.
    let x1021 = strip("-X1021");
    assert_eq!((x1021.next_designation.as_str(), x1021.next_seq), ("9", 9));
    // -X1031's terminals are U, V, W, PE and SH (sequence 5): no decimal designation is used, so the next is 1, the
    // next sequence number 6.
    let x1031 = strip("-X1031");
    assert_eq!((x1031.next_designation.as_str(), x1031.next_seq), ("1", 6));
    let tags: Vec<&str> = cat.strips.iter().map(|r| r.tag.as_str()).collect();
    let mut sorted = tags.clone();
    sorted.sort();
    assert_eq!(tags, sorted, "by tag");
    // The ID is the strip device's.
    let q = s.query();
    assert!(
        q.devices()
            .get(Id::<Device>::from_uuid(x1031.id))
            .is_some_and(|d| d.aspects.strip.is_some())
    );
    drop(q);
    // A new strip in a new project: nothing used yet.
    let mut s = fresh();
    let folio = s.page_labels()[0].clone();
    assert!(s.place_catalogue(&folio).unwrap().strips.is_empty());
    s.execute(&AnyCommand {
        name: "device.create".into(),
        params: serde_json::json!({"letter": "X", "counter": 7, "strip": {}}),
    })
    .unwrap();
    let cat = s.place_catalogue(&folio).unwrap();
    assert_eq!(cat.strips.len(), 1);
    assert_eq!(cat.strips[0].next_designation, "1");
    assert_eq!(cat.strips[0].next_seq, 1);
    assert!(cat.strips[0].tag.contains("X7"), "{}", cat.strips[0].tag);
}

/// 3 (part 2): the physical wires through a junction, for the junction sequence editor (WR7). On folio 101 of the
/// sample, the star junction on the PE line carries the wires from the earth stud -101W2 to the power supply's PE, to
/// 102's 0 V–PE bond terminal -X1021:8 and to 103's -X1031:PE (over the PE marks); each prints its derived number.
#[test]
fn the_physical_wires_through_a_junction_name_their_numbers_and_ends() {
    let s = common::sample();
    let tables = s.page_tables("101").unwrap();
    let mut seen = Vec::new();
    for j in &tables.junctions {
        let wires = s.junction_wires(j.id);
        // By printed number (natural), then the ends' labels.
        let text = |x: &str, y: &str| ew_mltext::natural_cmp(x, y).then_with(|| x.cmp(y));
        assert!(
            wires.windows(2).all(|w| text(&w[0].label, &w[1].label)
                .then_with(|| text(&w[0].from, &w[1].from))
                .then_with(|| text(&w[0].to, &w[1].to))
                .is_le()),
            "{wires:?}"
        );
        let mut ends: Vec<String> = wires
            .iter()
            .map(|w| {
                assert!(w.label.starts_with("101."), "{w:?}");
                let mut pair = [w.from.clone(), w.to.clone()];
                pair.sort();
                pair.join(" ")
            })
            .collect();
        ends.sort();
        if j.wiring == "star" {
            seen.push(ends.join(" | "));
        }
    }
    assert_eq!(
        seen,
        ["-101G1:PE -101W2:PE | -101W2:PE -X1021:8/b | -101W2:PE -X1031:PE/a"]
    );

    // An unknown junction has none.
    assert!(s.junction_wires(Uuid::from_u128(7)).is_empty());
}

#[test]
fn the_earth_studs_on_folios_101_and_103_print_their_tags() {
    let s = common::sample();
    let q = s.query();
    let order = q.get::<PageOrder>(());
    for (folio, tag) in [("101", "-101W2"), ("103", "-103W2")] {
        let dev_id = q
            .devices()
            .iter()
            .find(|(id, _)| {
                q.get::<ew_derive::DeviceTag>(*id)
                    .as_ref()
                    .as_ref()
                    .is_some_and(|t| t.product == tag.trim_start_matches('-'))
            })
            .map(|(id, _)| id)
            .unwrap_or_else(|| panic!("device {tag} not found"));
        let entry = order
            .entries
            .iter()
            .find(|e| e.folio == folio)
            .unwrap_or_else(|| panic!("folio {folio} not found"));
        let table = s.page_tables(folio).expect("page tables");
        let rep = table
            .reps
            .iter()
            .find(|r| r.device == Some(dev_id.as_uuid()))
            .unwrap_or_else(|| panic!("{tag} representation on folio {folio}"));
        assert!(rep.tag_at.is_some(), "{tag} on folio {folio} has no tag_at");
        let labels = page_layer(&q, entry.page, Layer::Labels);
        assert!(
            labels.tags.contains_key(&rep.id),
            "{tag} on folio {folio} has no printed label tag"
        );
    }
}
