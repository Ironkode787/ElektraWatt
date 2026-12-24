// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Making a part (doc 07 §5.5): the journeys of the parts place's design, each on a new project from nothing. New
//! part… asks What is it? first; a card's start presets the sheet; the person types what the journey names and saves.
//! The part is then offered where its kind is offered, and Ready for lacks nothing for what the journey makes it for.

use crate::common::{Tmp, cursor, done, form, grid_point, tables};
use ew_viewmodel::shell::parts::dialogs::PartsDialog;

use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::ew_api::part_fields::Feature;
use ew_viewmodel::shell::parts_place_state::Asking;
use ew_viewmodel::shell::{ConfirmAnswer, Mode, Outcome, ShellModel};
use serde_json::json;

/// A shell in the window's mode on a new project from the built-in template with a schematic page 101, the person's
/// user folder (My parts) under `tmp`.
fn project(tmp: &Tmp) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    done(
        &mut s,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Control"}),
    );
    s
}

/// Types `fields` into the open sheet in order: `+<table>` adds a row of that table, `pin` a pin of that name, any
/// other a field.
fn fill(s: &mut ShellModel, fields: &[(&str, &str)]) {
    for (field, value) in fields {
        if let Some(table) = field.strip_prefix('+') {
            done(s, "parts.row", json!({"table": table}));
        } else if *field == "pin" {
            done(s, "part.pin", json!({"add": true, "name": value}));
        } else {
            done(s, "parts.field", json!({"field": field, "value": value}));
        }
    }
}

/// Makes part `number` of maker Example from the card `start`: New part…, the card, the fields, Save. Returns the
/// features Ready for names of the saved part, opened again.
fn make(s: &mut ShellModel, start: &str, number: &str, fields: &[(&str, &str)]) -> Vec<Feature> {
    done(s, "parts.new", json!({}));
    let place = s.parts_place().expect("Parts");
    assert!(
        place.sheet.is_none(),
        "New part… opens no sheet before its question"
    );
    assert_eq!(place.asking, Some(Asking::WhatIsIt));
    done(s, "parts.new", json!({"start": start}));
    fill(s, &[("manufacturer", "Example"), ("part_number", number)]);
    fill(s, fields);
    done(s, "parts.save", json!({}));
    saved(s, number)
}

/// The features Ready for names of part `number`, opened in Parts.
fn saved(s: &mut ShellModel, number: &str) -> Vec<Feature> {
    done(s, "parts.open", json!({"part": number}));
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the part opens");
    assert_eq!(open.sheet.text("part_number"), number);
    open.lacks.iter().map(|l| l.feature).collect()
}

#[track_caller]
fn lacks_none(lacks: &[Feature], of: &[Feature]) {
    for f in of {
        assert!(!lacks.contains(f), "it lacks something for {f:?}: {lacks:?}");
    }
}

/// Places part `number` from the device browser on page 101 at grid point `at`; whether the page draws it with its
/// symbols, as the pages draw a part drawn as its pieces or a terminal: no box on the page.
fn placed_with_symbols(s: &mut ShellModel, number: &str, at: (i64, i64)) -> bool {
    // Back to the page, wherever the previous step left the window.
    let _ = s.dispatch("parts.back", &json!({}));
    done(s, "page.goto", json!({"folio": "101"}));
    done(s, "tool.place", json!({}));
    done(s, "place.pick", json!({ "part": number }));
    let p = grid_point(s, at);
    cursor(s, p);
    done(s, "canvas.activate", json!({}));
    done(s, "ui.dismiss", json!({}));
    let t = tables(s);
    !t.reps.is_empty() && t.reps.iter().all(|r| r.black_box.is_none())
}

/// Whether the device browser of page 101 offers part `number`.
fn browser_offers(s: &mut ShellModel, number: &str) -> bool {
    done(s, "parts.back", json!({}));
    done(s, "page.goto", json!({"folio": "101"}));
    done(s, "tool.place", json!({}));
    let offered = s
        .picker()
        .expect("the device browser")
        .catalogue
        .parts
        .iter()
        .any(|p| p.part_number == number);
    done(s, "ui.dismiss", json!({}));
    offered
}

/// Whether the form `action` opens offers part `number` in one of its lists.
fn form_offers(s: &mut ShellModel, action: &str, number: &str) -> bool {
    done(s, "parts.back", json!({}));
    done(s, action, json!({}));
    let offered = form(s).fields.iter().any(|f| {
        f.options
            .iter()
            .any(|(v, w)| v.contains(number) || w.contains(number))
    });
    done(s, "ui.dismiss", json!({}));
    offered
}

/// Whether the project's workshop stock takes part `number`, from its sheet in Parts (Add to the stock).
fn stock_takes(s: &mut ShellModel, number: &str) -> bool {
    s.dispatch("parts.stock", &json!({"op": "add", "part": number})) == ew_viewmodel::shell::Outcome::Done
}

/// Journey a: a cabinet with its mounting plate, made in passing from the plate's field (New plate…: Save returns to
/// the cabinet with the plate chosen), and one door; Enclosure… offers it.
#[test]
fn a_cabinet_with_its_plate_made_in_passing_and_a_door() {
    let tmp = Tmp::new("journey-a");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "enclosure"}));
    fill(
        &mut s,
        &[
            ("manufacturer", "Example"),
            ("part_number", "ENC-8-10-3"),
            ("sections.enclosure.width", "800"),
            ("sections.enclosure.height", "1000"),
            ("sections.enclosure.depth", "300"),
        ],
    );
    done(
        &mut s,
        "parts.new",
        json!({"start": "plate", "for_field": "sections.enclosure.plate"}),
    );
    let place = s.parts_place().expect("Parts");
    assert_eq!(place.under.len(), 1, "the cabinet waits under the plate");
    assert!(
        place.strip().is_some_and(|t| t.contains("ENC-8-10-3")),
        "{:?}",
        place.strip()
    );
    fill(
        &mut s,
        &[
            ("manufacturer", "Example"),
            ("part_number", "MP-8-10"),
            ("sections.mounting_plate.width", "760"),
            ("sections.mounting_plate.height", "960"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the cabinet again");
    assert_eq!(open.sheet.text("part_number"), "ENC-8-10-3");
    assert_eq!(
        open.sheet
            .row("sections.enclosure.plate")
            .map(|r| r.text.as_str()),
        Some("MP-8-10"),
        "the plate chosen"
    );
    fill(
        &mut s,
        &[
            ("+sections.enclosure.doors", ""),
            ("sections.enclosure.doors[0].hinge", "left"),
            ("sections.enclosure.doors[0].width", "800"),
            ("sections.enclosure.edge_margin", "30"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    let cabinet = saved(&mut s, "ENC-8-10-3");
    lacks_none(
        &cabinet,
        &[Feature::Cabinet, Feature::PlateFrame, Feature::Surfaces],
    );
    let plate = saved(&mut s, "MP-8-10");
    lacks_none(&plate, &[Feature::PlateFrame]);
    assert!(form_offers(&mut s, "layout.enclosure_new", "ENC-8-10-3"));
}

/// Journey b: a cabinet with two doors made like the first, its size and its doors changed.
#[test]
fn a_cabinet_like_another_with_two_doors() {
    let tmp = Tmp::new("journey-b");
    let mut s = project(&tmp);
    make(
        &mut s,
        "enclosure",
        "ENC-8-10-3",
        &[
            ("sections.enclosure.width", "800"),
            ("sections.enclosure.height", "1000"),
            ("sections.enclosure.depth", "300"),
            ("+sections.enclosure.doors", ""),
            ("sections.enclosure.doors[0].hinge", "left"),
            ("sections.enclosure.edge_margin", "30"),
        ],
    );
    done(&mut s, "parts.new", json!({"like": true}));
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the new part");
    assert!(open.sheet.new && open.sheet.text("part_number").is_empty());
    assert_eq!(
        open.sheet.text("manufacturer"),
        "Example",
        "everything but its number"
    );
    fill(
        &mut s,
        &[
            ("part_number", "ENC-12-10-3-2D"),
            ("sections.enclosure.width", "1200"),
            ("sections.enclosure.doors[0].width", "600"),
            ("+sections.enclosure.doors", ""),
            ("sections.enclosure.doors[1].hinge", "right"),
            ("sections.enclosure.doors[1].width", "600"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    let lacks = saved(&mut s, "ENC-12-10-3-2D");
    lacks_none(&lacks, &[Feature::Cabinet, Feature::Surfaces]);
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("opened");
    let doors = open.sheet.table("sections.enclosure.doors").expect("its doors");
    assert_eq!(doors.rows.len(), 2, "two doors");
    assert!(form_offers(&mut s, "layout.enclosure_new", "ENC-12-10-3-2D"));
}

/// Journeys c and d: a feed-through terminal with one level and a terminal made without a starter with two, each with
/// its clamps, its size and its rail; the device browser offers them, and each is drawn by the starter terminal, not as a
/// box. The second's pins stand at their levels: opened again, it has its two levels.
#[test]
fn terminals_with_their_levels_clamps_size_and_rail() {
    let tmp = Tmp::new("journey-c");
    let mut s = project(&tmp);
    for (number, levels, width, clamp, max) in [
        ("FT-4", 1, "6.2", "screw", "6"),
        ("DL-2.5", 2, "5.2", "push_in", "2.5"),
    ] {
        let mut fields: Vec<(String, String)> = vec![("levels".into(), levels.to_string())];
        for i in 0..2 * levels {
            for (member, value) in [
                ("clamp_type", clamp),
                ("csa_min", "0.5"),
                ("csa_max", max),
                ("max_conductors", "1"),
            ] {
                fields.push((format!("cp_pattern[{i}].{member}"), value.to_owned()));
            }
        }
        for (f, v) in [
            ("mech.width", width),
            ("mech.height", "65"),
            ("mech.depth", "45"),
            ("mech.mount_kind", "ts35x7_5"),
        ] {
            fields.push((f.into(), v.into()));
        }
        let typed: Vec<(&str, &str)> = fields.iter().map(|(f, v)| (f.as_str(), v.as_str())).collect();
        let lacks = make(&mut s, "terminal", number, &typed);
        lacks_none(
            &lacks,
            &[
                Feature::Placing,
                Feature::Footprint,
                Feature::RailFit,
                Feature::ClampFit,
            ],
        );
        let open = s
            .parts_place()
            .and_then(|p| p.sheet.as_ref())
            .expect("opened again");
        assert_eq!(open.sheet.levels.len(), levels, "{number}: its levels");
        assert!(!open.sheet.box_part, "{number} is drawn as a terminal, not a box");
        assert!(browser_offers(&mut s, number), "{number}");
    }
}

/// Journey e: a cable with seven numbered cores and its outer diameter; New cable… offers it.
#[test]
fn a_cable_with_its_cores_and_diameter() {
    let tmp = Tmp::new("journey-e");
    let mut s = project(&tmp);
    let lacks = make(
        &mut s,
        "cable",
        "CY-7x1.5",
        &[
            ("cable.cores", "7"),
            ("cable.csa", "1.5"),
            ("cable.diameter", "9.6"),
        ],
    );
    lacks_none(&lacks, &[Feature::CableCores, Feature::GlandChoice]);
    assert!(form_offers(&mut s, "cable.new", "CY-7x1.5"));
}

/// A cable sized in AWG made in Parts by its fields, saved and opened again with its cross-section standing as typed;
/// the Cable form puts it on two wires of the sample by its number, and the cable's mark on the page reads its size.
#[test]
fn a_cable_in_awg_made_in_parts_goes_on_two_wires_and_its_mark_reads_it() {
    use crate::common::{SAMPLE, copy_dir, select_ids};
    let tmp = Tmp::new("journey-awg");
    copy_dir(std::path::Path::new(SAMPLE), &tmp.sample_copy());
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    done(
        &mut s,
        "file.open",
        json!({"dir": tmp.sample_copy(), "read_only": false}),
    );
    let lacks = make(
        &mut s,
        "cable",
        "CY-3GAWG18",
        &[("cable.cores", "3"), ("cable.csa", "AWG18")],
    );
    lacks_none(&lacks, &[Feature::CableCores]);
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("opened again");
    assert_eq!(open.sheet.text("cable.csa"), "AWG18");
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "page.goto", json!({"folio": "101"}));
    let wires: Vec<String> = (tables(&s).connections.iter())
        .filter(|c| c.kind == "wire")
        .take(2)
        .map(|c| c.id.to_string())
        .collect();
    assert_eq!(wires.len(), 2, "two wires on the page");
    select_ids(&mut s, &wires);
    done(&mut s, "cable.from_wires", json!({"type": "CY-3GAWG18"}));
    done(&mut s, "file.save", json!({}));
    let (session, _) =
        ew_viewmodel::ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the saved copy");
    let q = session.query();
    let marks: Vec<String> = (q.pages().ids())
        .flat_map(|p| ew_viewmodel::ew_api::output::page_items(&q, p, true))
        .filter_map(|i| i.cable.map(|c| c.kind))
        .collect();
    assert!(marks.iter().any(|k| k == "3G AWG18"), "{marks:?}");
}

/// A journey of one part: its start, its number, the fields typed and the feature that must lack nothing.
type Journey = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
    Feature,
);

/// Journeys f and k: a wire, a ferrule, a marker and a cable gland; the workshop stock takes each, and the next project
/// starts with that stock once it is kept for new projects.
#[test]
fn a_wire_a_ferrule_a_marker_and_a_gland_for_the_stock() {
    let tmp = Tmp::new("journey-f");
    let mut s = project(&tmp);
    let parts: [Journey; 4] = [
        (
            "wire",
            "H07-1.5-BU",
            &[
                ("sections.wire.csa", "1.5"),
                ("sections.wire.colour", "BU"),
                ("sections.wire.class", "5"),
            ],
            Feature::StockMatch,
        ),
        (
            "ferrule",
            "FER-1.5-BK",
            &[
                ("sections.ferrule.csa_min", "1.5"),
                ("sections.ferrule.csa_max", "1.5"),
                ("sections.ferrule.colour", "BK"),
            ],
            Feature::FerruleChoice,
        ),
        (
            "marker",
            "WM-12",
            &[
                ("sections.marker.marks", "wire"),
                ("sections.marker.lines", "1"),
                ("sections.marker.chars", "12"),
            ],
            Feature::MarkerFit,
        ),
        (
            "gland",
            "CG-M25",
            &[
                ("sections.gland.thread", "m25"),
                ("sections.gland.clamp_min", "9"),
                ("sections.gland.clamp_max", "17"),
                ("sections.gland.nut", "33"),
            ],
            Feature::GlandChoice,
        ),
    ];
    for (start, number, fields, feature) in parts {
        let lacks = make(&mut s, start, number, fields);
        lacks_none(&lacks, &[feature]);
        assert!(stock_takes(&mut s, number), "{number}");
    }
    // Use this stock for new projects: the next project starts with it, his parts in it as they stand.
    let stock = |s: &mut ShellModel| -> Vec<String> {
        done(s, "parts.stock", json!({}));
        let place = s.parts_place().expect("Parts");
        place.found.iter().map(|f| f.offer.part_number.clone()).collect()
    };
    let kept = stock(&mut s);
    done(&mut s, "parts.stock", json!({"op": "default"}));
    done(&mut s, "parts.back", json!({}));
    done(
        &mut s,
        "file.new",
        json!({"dir": tmp.0.join("q.ew"), "template": "builtin", "discard": true}),
    );
    assert_eq!(stock(&mut s), kept);
}

/// Journey g: a rail of its profile and a wiring duct of its size; Rail and Duct offer them.
#[test]
fn a_rail_and_a_duct() {
    let tmp = Tmp::new("journey-g");
    let mut s = project(&tmp);
    let rail = make(&mut s, "rail", "TS35-15", &[("sections.rail.profile", "ts35x15")]);
    lacks_none(&rail, &[Feature::RailFit]);
    let duct = make(
        &mut s,
        "duct",
        "WD-60x80",
        &[("mech.width", "60"), ("mech.height", "80")],
    );
    lacks_none(&duct, &[Feature::DuctSize]);
    let numbers = |s: &ShellModel, kind: &str| -> Vec<String> {
        s.draw_part_offers(kind).into_iter().map(|o| o.number).collect()
    };
    assert!(numbers(&s, "rail").contains(&"TS35-15".to_owned()));
    assert!(numbers(&s, "duct").contains(&"WD-60x80".to_owned()));
}

/// Journeys i and j: a contactor drawn with symbols that exist, its pins, size and rail; a pushbutton in a door with
/// its round front and its cut-out. The device browser offers both.
#[test]
fn a_contactor_and_a_pushbutton_in_a_door() {
    let tmp = Tmp::new("journey-i");
    let mut s = project(&tmp);
    let contactor = make(
        &mut s,
        "device",
        "CON-18-24",
        &[
            ("description", "Contactor 18 A, coil 24 V DC"),
            ("+pieces", ""),
            ("pieces[0].what", "ew.fn.coil"),
            ("pieces[0].pins", "A1, A2"),
            ("+pieces", ""),
            ("pieces[1].what", "ew.fn.contact-no"),
            ("pieces[1].pins", "13, 14"),
            ("tech:rated_current", "18 A"),
            ("mech.width", "45"),
            ("mech.height", "85"),
            ("mech.depth", "80"),
            ("mech.mount_kind", "ts35x7_5"),
        ],
    );
    lacks_none(
        &contactor,
        &[
            Feature::PartsList,
            Feature::Placing,
            Feature::Footprint,
            Feature::RailFit,
        ],
    );
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("opened again");
    let whats: Vec<&str> = open.sheet.pieces.iter().map(|p| p.what.as_str()).collect();
    assert_eq!(
        whats,
        ["ew.fn.coil", "ew.fn.contact-no"],
        "a coil and its contact"
    );
    assert!(browser_offers(&mut s, "CON-18-24"));
    assert!(
        placed_with_symbols(&mut s, "CON-18-24", (10, 10)),
        "drawn as its coil, not a box"
    );
    let button = make(
        &mut s,
        "door",
        "PB-22-GN",
        &[
            ("+pieces", ""),
            ("pieces[0].what", "ew.fn.pushbutton-no"),
            ("pieces[0].pins", "13, 14"),
            ("mech.width", "30"),
            ("mech.height", "30"),
            ("mech.front_shape", "round"),
            ("+mech.holes", ""),
            ("mech.holes[0].x", "15"),
            ("mech.holes[0].y", "15"),
            ("mech.holes[0].hole.kind", "cutout"),
            ("mech.holes[0].hole.size", "22"),
        ],
    );
    lacks_none(
        &button,
        &[Feature::Placing, Feature::HoleTable, Feature::Footprint],
    );
    assert!(browser_offers(&mut s, "PB-22-GN"));
}

/// Journey l: a valve with its coil and its ports, and a tube; the device browser offers the valve.
#[test]
fn a_valve_with_its_coil_and_a_tube() {
    let tmp = Tmp::new("journey-l");
    let mut s = project(&tmp);
    let valve = make(
        &mut s,
        "valve",
        "VLV-52-24",
        &[
            ("+pieces", ""),
            ("pieces[0].what", "ew.fn.valve-5-2-sol-spring"),
            ("pieces[0].pins", "1, 2, 3, 4, 5"),
            ("sections.fluid.coil.voltage", "24"),
            ("sections.fluid.coil.env", "dc"),
            ("+sections.fluid.ports", ""),
            ("sections.fluid.ports[0].designation", "1"),
            ("sections.fluid.ports[0].push_in_od", "8"),
        ],
    );
    lacks_none(&valve, &[Feature::Placing, Feature::CoilCheck]);
    assert!(browser_offers(&mut s, "VLV-52-24"));
    let tube = make(
        &mut s,
        "tube",
        "PU-8",
        &[
            ("sections.fluid.tube.od", "8"),
            ("sections.fluid.tube.id", "5.5"),
            ("sections.fluid.tube.material", "PU"),
            ("sections.fluid.tube.colour", "BU"),
            ("sections.fluid.tube.p_rating", "10"),
        ],
    );
    lacks_none(&tube, &[Feature::TubeFit]);
}

/// A cylinder of one's own (doc 11 §2.6 rules 1 and 4): Other pneumatic device drawn as a cylinder's symbol shows the
/// Cylinder group as soon as its piece is chosen, by its function; its piston, rod, stroke and acting are kept through
/// Save, placing it and opening the project again.
#[test]
fn a_cylinder_keeps_its_sizes_and_acting_through_save_place_and_open() {
    let tmp = Tmp::new("journey-cylinder");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({}));
    done(&mut s, "parts.new", json!({"start": "fluid"}));
    fill(
        &mut s,
        &[
            ("manufacturer", "Example"),
            ("part_number", "CYL-40-160"),
            ("+pieces", ""),
            ("pieces[0].what", "ew.fn.cylinder-double-acting"),
            ("pieces[0].pins", "A, B"),
        ],
    );
    let sections = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the sheet")
        .sheet
        .sections();
    assert!(
        sections.contains(&ew_viewmodel::ew_api::part_fields::Group::Cylinder),
        "{sections:?}"
    );
    fill(
        &mut s,
        &[
            ("sections.fluid.cylinder.piston", "40"),
            ("sections.fluid.cylinder.rod", "16"),
            ("sections.fluid.cylinder.stroke", "160"),
            ("sections.fluid.cylinder.acting", "double"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    // Placed on a pneumatic page, where its symbol is drawn.
    done(&mut s, "parts.back", json!({}));
    done(
        &mut s,
        "page.new",
        json!({"folio": "201", "type": "fluid", "title": "Pneumatics"}),
    );
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "CYL-40-160"}));
    let at = grid_point(&s, (10, 10));
    cursor(&mut s, at);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "file.save", json!({}));
    let (session, _) = ew_viewmodel::ew_api::Session::open_read_only(&tmp.0.join("p.ew"), "test")
        .expect("the saved project");
    let q = session.query();
    let parts = q.parts();
    let (copy, part) = (parts.iter())
        .find(|(_, c)| c.item.part_number.as_str() == "CYL-40-160")
        .expect("the project holds the cylinder");
    let placed = (q.devices().iter()).any(|(_, d)| d.parts.iter().any(|u| u.part.copy == copy));
    assert!(placed, "a device of the cylinder");
    let cylinder = (part.item.sections.fluid.as_ref())
        .and_then(|f| f.cylinder.as_ref())
        .expect("its cylinder data");
    let mm = |n: i64| Some(ew_units::Nm(n * 1_000_000));
    assert_eq!(
        (cylinder.piston, cylinder.rod, cylinder.stroke),
        (mm(40), mm(16), mm(160))
    );
    assert_eq!(serde_json::to_value(&cylinder.acting).ok(), Some(json!("double")));
}

/// A new part needs a maker and a part number, and one of a maker and a number that exists is refused in words that
/// name it.
#[test]
fn a_part_that_exists_is_refused_by_its_maker_and_number() {
    let tmp = Tmp::new("journey-refused");
    let mut s = project(&tmp);
    make(&mut s, "device", "CON-18-24", &[]);
    done(&mut s, "parts.new", json!({"start": "device"}));
    fill(&mut s, &[("manufacturer", "Example")]);
    assert!(matches!(
        s.dispatch("parts.save", &json!({})),
        ew_viewmodel::shell::Outcome::Refused { .. } | ew_viewmodel::shell::Outcome::Failed { .. }
    ));
    fill(&mut s, &[("part_number", "CON-18-24")]);
    assert!(s.dispatch("parts.save", &json!({})) != ew_viewmodel::shell::Outcome::Done);
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("still open");
    let words = open.foot_message().expect("the refusal in words");
    assert!(words.contains("Example CON-18-24"), "{words}");
}

/// The refusal at the foot of an open sheet follows a language switch, as an open card does: it is kept by key and
/// worded where the sheet is drawn.
#[test]
fn a_sheets_refusal_follows_a_language_switch() {
    let tmp = Tmp::new("journey-refused-language");
    let mut s = project(&tmp);
    make(&mut s, "device", "CON-18-24", &[]);
    done(&mut s, "parts.new", json!({"start": "device"}));
    fill(
        &mut s,
        &[("manufacturer", "Example"), ("part_number", "CON-18-24")],
    );
    assert!(s.dispatch("parts.save", &json!({})) != ew_viewmodel::shell::Outcome::Done);
    let foot = |s: &ShellModel| {
        s.parts_place()
            .and_then(|p| p.sheet.as_ref())
            .and_then(|o| o.foot_message())
            .expect("the refusal in words")
    };
    let english = foot(&s);
    assert!(english.contains("is in My parts"), "{english}");
    done(&mut s, "view.language", json!({"value": "nl"}));
    let dutch = foot(&s);
    assert!(dutch.contains("staat al in Mijn artikelen"), "{dutch}");
    done(&mut s, "view.language", json!({"value": "en"}));
    assert_eq!(foot(&s), english);
}

/// Update library's card counts the library copies a person updates, not the records of the difference: one copy of
/// a contactor that is drawn otherwise in My parts (two contacts added) changes records under the copy too, and the card
/// says 1 wherever it counts: its summary, its Changes list, the status bar's waiting count, the describe line and
/// the sentence after Apply.
#[test]
fn an_update_of_one_copy_drawn_otherwise_counts_one() {
    let tmp = Tmp::new("journey-update-one");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    // Made in My parts with no project open, then placed in a new project, which holds a copy of it.
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.new", json!({"start": "device"}));
    fill(
        &mut s,
        &[
            ("manufacturer", "Example"),
            ("part_number", "CON-9"),
            ("+pieces", ""),
            ("pieces[0].what", "ew.fn.coil"),
            ("pieces[0].pins", "A1, A2"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    let p = tmp.0.join("p.ew");
    done(&mut s, "file.new", json!({"dir": p, "template": "builtin"}));
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Control"}),
    );
    placed_with_symbols(&mut s, "CON-9", (10, 10));
    done(&mut s, "file.save", json!({}));
    done(&mut s, "file.close", json!({}));
    // Drawn otherwise in My parts while the project is closed: the project's copy waits for the update.
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.find", json!({"text": "CON-9", "scope": "mine"}));
    let mine = (s.parts_place().expect("Parts").found.iter())
        .find_map(|f| match f.offer.pick {
            ew_viewmodel::ew_api::PartPick::Library { library, item } => {
                Some(format!("lib:{library}/{item}"))
            }
            ew_viewmodel::ew_api::PartPick::Held(_) => None,
        })
        .expect("My parts holds it");
    done(&mut s, "parts.open", json!({ "part": mine }));
    fill(
        &mut s,
        &[
            ("+pieces", ""),
            ("pieces[1].what", "ew.fn.contact-no"),
            ("pieces[1].pins", "13, 14"),
            ("+pieces", ""),
            ("pieces[2].what", "ew.fn.contact-nc"),
            ("pieces[2].pins", "21, 22"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "file.open", json!({"dir": p, "read_only": false}));
    done(&mut s, "navigator.show", json!({"kind": "libraries"}));
    done(&mut s, "libraries.update", json!({}));
    let records = (s.property_grid().card())
        .and_then(|c| c.preview.result.as_ref().ok())
        .map_or(0, |p| p.diff().len());
    assert!(records > 1, "records under the copy change with it: {records}");
    assert_eq!(s.preview_summary().as_deref(), Some("1 library item"));
    assert_eq!(s.preview_pane().entities().len(), 1, "one line in Changes");
    assert_eq!(
        ew_viewmodel::status::waiting_text(&s).as_deref(),
        Some("1 change waits for Apply")
    );
    let line = ew_viewmodel::script::card_summary(&s).expect("the card's line");
    assert!(line.ends_with(" \u{b7} 1 library item"), "{line}");
    let described = s.describe();
    assert!(
        described
            .lines()
            .any(|l| l.trim_start().starts_with("summary records 1 ")),
        "{described}"
    );
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(
        s.toast().map(|t| t.text.as_str()),
        Some("1 library item updated.")
    );
}

/// Update library of a breaker of his own that -102F1 of the sample uses, made three times as wide in My parts while
/// the project was closed: the card says under On the layout what moves on the rail, as Save's question says it.
#[test]
fn an_update_that_widens_a_part_says_what_moves_on_the_layout() {
    use crate::common::{SAMPLE, copy_dir};
    let tmp = Tmp::new("journey-update-wider");
    copy_dir(std::path::Path::new(SAMPLE), &tmp.sample_copy());
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    let open = json!({"dir": tmp.sample_copy(), "read_only": false});
    done(&mut s, "file.open", open.clone());
    // A breaker of his own, in My parts and the project, given to -102F1.
    done(&mut s, "parts.open", json!({"part": "EW-GEN-MCB-1"}));
    done(&mut s, "parts.own", json!({}));
    fill(&mut s, &[("manufacturer", "Example"), ("part_number", "OWN-MCB")]);
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "page.goto", json!({"folio": "102"}));
    done(&mut s, "select.set", json!({"refs": ["tag:-102F1"]}));
    done(&mut s, "part.replace", json!({}));
    done(&mut s, "part.pick", json!({"part": "OWN-MCB"}));
    done(&mut s, "file.save", json!({}));
    done(&mut s, "file.close", json!({}));
    // Made wider in My parts while the project is closed: the project's copy waits for the update.
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.find", json!({"text": "OWN-MCB", "scope": "mine"}));
    let held = (s.parts_place().expect("Parts").found.iter())
        .find_map(|f| match f.offer.pick {
            ew_viewmodel::ew_api::PartPick::Library { library, item } => {
                Some(format!("lib:{library}/{item}"))
            }
            ew_viewmodel::ew_api::PartPick::Held(_) => None,
        })
        .expect("My parts holds it");
    done(&mut s, "parts.open", json!({ "part": held }));
    fill(&mut s, &[("mech.width", "54")]);
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "file.open", open);
    done(&mut s, "navigator.show", json!({"kind": "libraries"}));
    done(&mut s, "libraries.update", json!({}));
    let notices: Vec<String> = (s.preview_pane().notices().iter()).map(|n| n.words()).collect();
    let at = (notices.iter())
        .position(|n| n == "On the layout")
        .unwrap_or_else(|| panic!("{notices:#?}"));
    assert!(
        notices[at + 1..].iter().any(|n| n.contains(", to make room.")),
        "{notices:#?}"
    );
}

/// Back with changes not saved asks, as every program does: Stay keeps the sheet, Save saves and leaves (doc 07 §5.2).
#[test]
fn back_with_changes_not_saved_asks_save_discard_or_stay() {
    let tmp = Tmp::new("journey-back");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "device"}));
    fill(&mut s, &[("manufacturer", "Example"), ("part_number", "SW-6")]);
    done(&mut s, "parts.back", json!({}));
    assert!(
        matches!(
            s.dialog(),
            Some(ew_viewmodel::shell::Dialog::Parts(
                PartsDialog::ConfirmLeavePart { .. }
            ))
        ),
        "Back asks first"
    );
    done(&mut s, "ui.dismiss", json!({}));
    assert!(
        s.parts_place().and_then(|p| p.sheet.as_ref()).is_some(),
        "Stay keeps the sheet as it was"
    );
    done(&mut s, "parts.back", json!({ "save": true }));
    assert!(s.parts_place().is_none(), "saved, and back on the page");
    saved(&mut s, "SW-6");
}

/// Whatever takes the place of the open part or of an import's set asks what Back asks: Stay leaves what was typed and
/// mapped, Save saves it and goes on, Discard goes on. Another row of the list and New part… dropped the part, and a second import the set with its
/// mapping, without a word; New part… over a set showed nothing.
#[test]
fn whatever_takes_the_place_of_the_unsaved_in_parts_asks_first() {
    let tmp = Tmp::new("journey-ways-in");
    let mut s = project(&tmp);
    let asks = |s: &ShellModel| {
        matches!(
            s.dialog(),
            Some(ew_viewmodel::shell::Dialog::Parts(
                PartsDialog::ConfirmLeavePart { .. }
            ))
        )
    };
    let file = |name: &str| {
        let path = tmp.0.join(name);
        std::fs::write(&path, "Nummer;Omschrijving\nOWN-1;Relay\n").expect("the table");
        json!({ "path": path.to_string_lossy() })
    };
    let (first, second) = (file("first.csv"), file("second.csv"));
    for number in ["SW-7", "SW-8"] {
        done(&mut s, "parts.new", json!({"start": "device"}));
        fill(&mut s, &[("manufacturer", "Example"), ("part_number", number)]);
        done(&mut s, "parts.save", json!({}));
    }
    let typed = |s: &ShellModel| {
        let open = s.parts_place()?.sheet.as_ref()?;
        Some(open.sheet.text("description").to_owned())
    };
    let ways = [
        ("parts.open", json!({"part": "SW-8"})),
        ("parts.open", json!({"part": "SW-8", "add": true})),
        ("parts.new", json!({})),
        ("parts.new", json!({"start": "terminal"})),
        ("parts.new", json!({"like": true})),
        ("parts.import", first.clone()),
    ];
    for (action, params) in ways {
        let way = format!("{action} {params}");
        done(&mut s, "parts.open", json!({"part": "SW-7"}));
        fill(&mut s, &[("description", &way)]);
        done(&mut s, "parts.open", json!({"part": "SW-7"}));
        assert_eq!(typed(&s).as_ref(), Some(&way), "its own row leaves it open");
        done(&mut s, action, params.clone());
        assert!(asks(&s), "{way}");
        s.answer_confirm(ConfirmAnswer::Cancel);
        assert_eq!(typed(&s).as_ref(), Some(&way), "{way}: Stay keeps it");
        for answer in [ConfirmAnswer::Discard, ConfirmAnswer::Save] {
            done(&mut s, "parts.open", json!({"part": "SW-7"}));
            fill(&mut s, &[("description", &way)]);
            done(&mut s, action, params.clone());
            assert!(asks(&s), "{way}");
            assert_eq!(s.answer_confirm(answer), Outcome::Done, "{way}, {answer:?}");
            assert_eq!(s.dialog(), None, "{way}, {answer:?}");
            let place = s.parts_place().expect("Parts");
            let shown = place.sheet.as_ref();
            assert!(
                shown.is_none_or(|o| o.sheet.text("part_number") != "SW-7"),
                "{way}, {answer:?}: it goes on"
            );
            if place.set.is_some() {
                done(&mut s, "parts.discard", json!({}));
            }
            done(&mut s, "parts.open", json!({"part": "SW-7"}));
            let saved = typed(&s).as_ref() == Some(&way);
            assert_eq!(saved, answer == ConfirmAnswer::Save, "{way}, {answer:?}");
        }
    }
    let set = |s: &ShellModel| Some(s.parts_place()?.set.as_deref()?.file.clone());
    for (action, params) in [("parts.import", second), ("parts.new", json!({}))] {
        done(&mut s, "parts.import", first.clone());
        done(
            &mut s,
            "parts.map",
            json!({"column": "Omschrijving", "member": "type_designation"}),
        );
        let mapped = s.parts_place().and_then(|p| p.set.clone());
        done(&mut s, action, params);
        assert!(asks(&s), "{action} over a set");
        s.answer_confirm(ConfirmAnswer::Cancel);
        let still = s.parts_place().and_then(|p| p.set.clone());
        assert!(
            still.is_some() && still == mapped,
            "{action}: Stay keeps the set and its map"
        );
        s.dispatch(
            action,
            &if action == "parts.new" {
                json!({})
            } else {
                file("second.csv")
            },
        );
        s.answer_confirm(ConfirmAnswer::Discard);
        assert_ne!(set(&s).as_deref(), Some("first.csv"), "{action} goes on");
        if action == "parts.new" {
            let asked = s.parts_place().and_then(|p| p.asking);
            assert!(asked.is_some(), "What is it? shows");
        } else {
            assert_eq!(set(&s).as_deref(), Some("second.csv"));
            done(&mut s, "parts.discard", json!({}));
        }
    }
    s.shutdown();
}

/// A device made without network ports or a PLC section is given them later: the contents list offers the groups a
/// part of its kind may have and does not show; one added shows, empty, and is offered no more.
#[test]
fn a_device_made_without_ports_is_given_them_from_the_contents() {
    use ew_viewmodel::ew_api::part_fields::Group;
    let tmp = Tmp::new("journey-add-group");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "device"}));
    let sheet = |s: &ShellModel| {
        s.parts_place()
            .and_then(|p| p.sheet.as_ref())
            .expect("the sheet")
            .sheet
            .clone()
    };
    let first = sheet(&s);
    assert!(!first.sections().contains(&Group::Ports));
    assert!(
        first.groups_to_add().contains(&Group::Ports),
        "{:?}",
        first.groups_to_add()
    );
    done(&mut s, "parts.row", json!({"group": "ports"}));
    let then = sheet(&s);
    assert!(then.sections().contains(&Group::Ports), "the group shows");
    assert!(
        !then.groups_to_add().contains(&Group::Ports),
        "and is offered no more"
    );
    assert!(
        matches!(
            s.dispatch("parts.row", &json!({"group": "ports"})),
            ew_viewmodel::shell::Outcome::Failed { .. }
        ),
        "a group shown is not added twice"
    );
}

/// Parts from the start page, no project open (doc 07 §5.8): the place works on the libraries alone, a new part is
/// saved into My parts only and nothing offers to keep a part in a project; a project opened later finds it in My
/// parts.
#[test]
fn parts_with_no_project_save_a_new_part_into_my_parts_alone() {
    let tmp = Tmp::new("journey-alone");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    done(&mut s, "parts.open", json!({}));
    assert_eq!(s.screen(), ew_viewmodel::shell::Screen::Parts);
    assert!(s.parts_without_project());
    done(&mut s, "parts.new", json!({"start": "device"}));
    fill(&mut s, &[("manufacturer", "Example"), ("part_number", "ALONE-1")]);
    done(&mut s, "parts.save", json!({}));
    assert!(!s.has_project(), "no project is made");
    let open = s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the saved part");
    assert_eq!(open.sheet.text("part_number"), "ALONE-1");
    assert_eq!(open.lives, ew_viewmodel::ew_api::parts::Lives::Mine);
    assert!(
        s.dispatch("parts.keep", &json!({})) != ew_viewmodel::shell::Outcome::Done,
        "nothing is kept from a project"
    );
    done(&mut s, "parts.back", json!({}));
    assert_eq!(s.screen(), ew_viewmodel::shell::Screen::Start);
    done(
        &mut s,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    done(&mut s, "parts.open", json!({}));
    assert!(!s.parts_without_project());
    done(&mut s, "parts.find", json!({"text": "ALONE-1", "scope": "mine"}));
    let place = s.parts_place().expect("Parts");
    assert!(
        place.found.iter().any(|f| f.offer.part_number == "ALONE-1"),
        "My parts holds it"
    );
}

/// Save is one step (doc 07 §5.4): Save of a part the project holds writes My parts and the project's copy at once;
/// nothing waits, so another part opens at once, asking nothing.
#[test]
fn a_save_leaves_nothing_waiting_and_another_part_opens_at_once() {
    let tmp = Tmp::new("journey-card");
    let mut s = project(&tmp);
    make(&mut s, "device", "CARD-1", &[]);
    make(&mut s, "device", "CARD-2", &[]);
    done(&mut s, "parts.open", json!({"part": "CARD-1"}));
    fill(&mut s, &[("description", "Contactor")]);
    done(&mut s, "parts.save", json!({}));
    assert!(s.property_grid().card().is_none(), "no card");
    assert!(
        ew_viewmodel::status::waiting_text(&s).is_none(),
        "the status bar has no waiting field"
    );
    done(&mut s, "parts.open", json!({"part": "CARD-2"}));
    assert!(s.dialog().is_none(), "nothing asks");
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("a sheet");
    assert_eq!(open.sheet.text("part_number"), "CARD-2");
}

/// A pin renamed on a part of his own that a placed device uses (doc 07 §5.4, the journey's step 8): Save asks first,
/// in the middle of the window, naming the device; Cancel writes nothing (My parts' file and the project's revision as
/// they were); its yes saves both in one step, the wire stays on the renamed pin, and one Undo takes the project back.
#[test]
fn a_pin_renamed_on_a_placed_part_asks_first_and_saves_in_one_step() {
    use ew_viewmodel::shell::Dialog;
    let tmp = Tmp::new("journey-save-asks");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "device"}));
    done(&mut s, "parts.row", json!({"table": "pieces"}));
    fill(
        &mut s,
        &[
            ("manufacturer", "Example"),
            ("part_number", "K-ASK"),
            ("pieces[0].what", "ew.fn.contact-no"),
            ("pieces[0].pins", "13, 14"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "K-ASK"}));
    done(&mut s, "cursor.set", json!({"x_mm": 100.0, "y_mm": 100.0}));
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    let mine = |tmp: &Tmp| -> Vec<u8> {
        let dir = tmp.0.join("data");
        let mut all = Vec::new();
        for e in walk(&dir) {
            all.extend(std::fs::read(e).unwrap_or_default());
        }
        all
    };
    done(&mut s, "parts.open", json!({"part": "K-ASK"}));
    fill(
        &mut s,
        &[("pieces[0].pins[0]", "23"), ("pieces[0].pins[1]", "24")],
    );
    let (rev, file) = (s.revision(), mine(&tmp));
    done(&mut s, "parts.save", json!({}));
    let Some(Dialog::Parts(PartsDialog::SavePart(card))) = s.dialog() else {
        panic!("Save asks first: {:?}", s.dialog())
    };
    assert_eq!(card.devices.len(), 1, "{card:?}");
    let spec = ew_viewmodel::dialogs::spec(s.dialog().expect("the question"), &s);
    assert!(
        spec.title.contains("K-ASK") && spec.title.contains(&card.devices[0]),
        "{}",
        spec.title
    );
    // Per device the pins that change on its page, a line of its own under On the pages, and that another project keeps
    // its copy until it says Update.
    let sections = ew_viewmodel::shell::parts::dialogs::save_part_sections(card);
    assert!(
        sections[0].0 == "On the pages"
            && (sections[0].1.iter()).any(|l| l.text.starts_with(&format!("{} on page ", card.devices[0]))),
        "{sections:?}"
    );
    let body = ew_viewmodel::shell::parts::dialogs::save_part_lines(card).join(" ");
    assert!(
        body.contains(&format!("{} on page ", card.devices[0]))
            && body.contains("pin 13 becomes 23, pin 14 becomes 24")
            && body.contains(
                "Another project that holds it keeps its copy until it is opened there and says Update"
            ),
        "{body}"
    );
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(
        (s.revision(), mine(&tmp)),
        (rev, file.clone()),
        "Cancel wrote nothing"
    );
    done(&mut s, "parts.save", json!({"confirm": true}));
    assert!(s.dialog().is_none());
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one step");
    assert_ne!(mine(&tmp), file, "My parts has the next version");
    // One Undo takes the project's copy back to the pins it had.
    done(&mut s, "edit.undo", json!({}));
    let held = |s: &ShellModel| {
        let world = s.world_for_tests().expect("a project");
        ew_commands::rows::model_lines(&world.model)
            .expect("lines")
            .into_iter()
            .any(|(_, l)| l.contains("\"K-ASK\"") && l.contains("\"designation\":\"13\""))
    };
    assert!(held(&s), "the project's copy names pin 13 again");
}

/// A Save that changes a size says what it does in the cabinet as Replace's dialog does: under On the layout, what
/// moves, then, marked, where the rail cannot make room, first where the pages draw and connect as before, whose
/// section would name the device alone and is left out (it said "-102F1. What is connected stays connected."); after On
/// the pages where a pin takes another name; a Save that changes no size has no such section.
#[test]
fn a_save_that_changes_a_size_says_what_moves_on_the_layout() {
    use ew_viewmodel::ew_api::Text;
    let card =
        |cabinet: (Vec<Text>, Vec<Text>), pins: Vec<(String, Text)>| ew_viewmodel::properties::PartCard {
            title: Text::bare("MCB-OWN"),
            fields: Vec::new(),
            replaces: Vec::new(),
            devices: vec!["-102F1".into()],
            pins,
            removed: Vec::new(),
            added: Vec::new(),
            changed: Vec::new(),
            lost: Vec::new(),
            drawn: Vec::new(),
            boxes: Vec::new(),
            cabinet,
            keeps_only: false,
            kept: Vec::new(),
            stays: Vec::new(),
            fork: false,
            saves: Vec::new(),
            held: Vec::new(),
            blocked: None,
        };
    // The preview's sentences as they come, worded by the session.
    let moves = Text::bare("-101G1 moves by 36 mm");
    let short = Text::bare("-102F1 is 36 mm wider than its rail has free after it");
    let cabinet = (vec![moves], vec![short]);
    let sections =
        ew_viewmodel::shell::parts::dialogs::save_part_sections(&card(cabinet.clone(), Vec::new()));
    let headings: Vec<&str> = sections.iter().map(|(h, _)| h.as_str()).collect();
    assert_eq!(headings[0], "On the layout", "{sections:?}");
    assert!(!headings.contains(&"On the pages"), "{sections:?}");
    let layout = &sections[0].1;
    assert!(
        layout[0].text.contains("-101G1") && !layout[0].marked && layout[1].marked,
        "{layout:?}"
    );
    let renamed = vec![(
        "-102F1".to_owned(),
        Text::bare("-102F1 on page 102: pin 2 becomes 4"),
    )];
    let both = ew_viewmodel::shell::parts::dialogs::save_part_sections(&card(cabinet, renamed));
    let headings: Vec<&str> = both.iter().map(|(h, _)| h.as_str()).collect();
    assert_eq!(headings[..2], ["On the pages", "On the layout"], "{both:?}");
    let none =
        ew_viewmodel::shell::parts::dialogs::save_part_sections(&card((Vec::new(), Vec::new()), Vec::new()));
    assert!(none.iter().all(|(h, _)| h != "On the layout"), "{none:?}");
}

/// Every file under `dir`, in a fixed order.
fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// A sheet follows its draft, not the part as it was opened: Mounts on made a door cut-out, the room kept free in front
/// of the part is gone (the closed door clears only what stands behind it); Kind made Enclosure, Ready for says what a
/// cabinet lacks at once (it kept the device's until the part was opened again).
#[test]
fn the_sheet_follows_a_change_of_mounting_and_of_kind() {
    let tmp = Tmp::new("journey-follows");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "device"}));
    fill(
        &mut s,
        &[
            ("manufacturer", "Example"),
            ("part_number", "DEV-1"),
            ("mech.mount_kind", "ts35x7_5"),
        ],
    );
    let sheet = |s: &ShellModel| {
        s.parts_place()
            .and_then(|p| p.sheet.as_ref())
            .expect("the sheet")
            .clone()
    };
    assert!(
        sheet(&s).sheet.shows("mech.clearance.front"),
        "on a rail, behind the door"
    );
    fill(&mut s, &[("mech.mount_kind", "door_cutout")]);
    assert!(
        !sheet(&s).sheet.shows("mech.clearance.front"),
        "in the door's cut-out"
    );
    let features = |s: &ShellModel| -> Vec<Feature> { sheet(s).ready.iter().map(|r| r.feature).collect() };
    assert!(!features(&s).contains(&Feature::Cabinet), "{:?}", features(&s));
    fill(&mut s, &[("kind", "enclosure")]);
    let open = sheet(&s);
    assert!(
        features(&s).contains(&Feature::Cabinet) && !features(&s).contains(&Feature::RailFit),
        "{:?} {:?}",
        features(&s),
        open.sheet.messages
    );
}

/// What the sheet no longer shows is not written: room kept free in front typed for a part on a rail, then Mounts on
/// made a door cut-out, which has no room in front: Save leaves the part without it (it was written, unseen). A value
/// the part held for such a row stays as it had it.
#[test]
fn a_row_the_sheet_no_longer_shows_is_not_saved() {
    let tmp = Tmp::new("journey-hidden-row");
    let mut s = project(&tmp);
    let front = |s: &mut ShellModel, number: &str| {
        saved(s, number);
        let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("opened");
        open.sheet
            .row("mech.clearance.front")
            .map(|r| r.text.clone())
            .unwrap_or_default()
    };
    done(&mut s, "parts.new", json!({"start": "device"}));
    fill(
        &mut s,
        &[
            ("manufacturer", "Example"),
            ("part_number", "DEV-1"),
            ("mech.mount_kind", "ts35x7_5"),
            ("mech.clearance.front", "20"),
            ("mech.mount_kind", "door_cutout"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    assert_eq!(front(&mut s, "DEV-1"), "", "typed, then no longer shown");
    // One that has it on its rail keeps it when it moves into the door.
    done(&mut s, "parts.new", json!({"start": "device"}));
    fill(
        &mut s,
        &[
            ("manufacturer", "Example"),
            ("part_number", "DEV-2"),
            ("mech.mount_kind", "ts35x7_5"),
            ("mech.clearance.front", "20"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    assert_eq!(front(&mut s, "DEV-2"), "20");
    fill(
        &mut s,
        &[("mech.clearance.front", "30"), ("mech.mount_kind", "door_cutout")],
    );
    // A part the project holds is saved with its copy in one step.
    done(&mut s, "parts.save", json!({}));
    assert_eq!(front(&mut s, "DEV-2"), "20", "as the part had it");
}

/// The label of Save in the app menu.
fn save_label(s: &ShellModel) -> String {
    ew_viewmodel::actions::menu_model(s)
        .iter()
        .flat_map(|m| m.items())
        .find(|i| i.id == "file.save")
        .map(|i| i.label.clone())
        .expect("Save in the app menu")
}

/// Save saves what is in front (doc 07 §5.4; Ctrl+S, the app menu's Save, the quick-access button): with a part's
/// sheet changed it is the sheet's Save, named Save part, with its one sentence; with nothing changed on the sheet it
/// saves the project. It saved the project and left the part unsaved.
#[test]
fn save_saves_the_part_in_front_and_else_the_project() {
    let tmp = Tmp::new("journey-ctrl-s");
    let mut s = project(&tmp);
    make(&mut s, "device", "CTRL-S", &[]);
    done(&mut s, "parts.open", json!({"part": "CTRL-S"}));
    assert_eq!(save_label(&s), "Save", "nothing changed: the project's Save");
    fill(&mut s, &[("description", "Relay")]);
    assert_eq!(save_label(&s), "Save part");
    let dirty = s.title();
    done(&mut s, "file.save", json!({}));
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the sheet");
    assert!(!open.changed, "the part is saved");
    assert_eq!(s.title(), dirty, "the project is not saved by it");
    done(&mut s, "file.save", json!({}));
    assert!(
        !s.title().contains('*'),
        "nothing changed on the sheet: the project is saved"
    );
}

/// A gland of his own put first in the workshop stock: the glands the program proposes for
/// cables he never touched follow it, and the step says so, with Undo, from the derivation the gland check reads.
#[test]
fn a_gland_first_in_the_stock_says_which_cables_follow() {
    let tmp = Tmp::new("journey-stock-gland");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    let dir = tmp.0.join("s.ew");
    ew_testdir::copy_dir(std::path::Path::new(ew_testdir::SAMPLE), &dir);
    done(&mut s, "file.open", json!({ "dir": dir.to_string_lossy() }));
    make(
        &mut s,
        "gland",
        "SHOP-GL-M20",
        &[
            ("sections.gland.thread", "m20"),
            ("sections.gland.clamp_min", "4"),
            ("sections.gland.clamp_max", "13"),
            ("sections.gland.nut", "24"),
        ],
    );
    assert!(stock_takes(&mut s, "SHOP-GL-M20"));
    let toast = s.toast().expect("what followed from the stock").text.clone();
    assert!(toast.contains("The gland is now SHOP-GL-M20 for -10"), "{toast}");
    // Taken out again, the cables go back to the starter's glands, and the step says so too.
    assert_eq!(
        s.dispatch("parts.stock", &json!({"op": "remove", "part": "SHOP-GL-M20"})),
        ew_viewmodel::shell::Outcome::Done
    );
    let toast = s.toast().expect("what followed").text.clone();
    assert!(toast.contains("The gland is now EW-GEN-GLD-"), "{toast}");
}
