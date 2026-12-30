// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Route on the sample's panel page 902 (doc 12 §8.5, §12.5): the card of the cabinet's plan, Apply in one step, a
//! wire's Length and Way rows, a duct's fill rows, `layout.route`'s refusals and the shop's numbers of
//! `project.settings.set`. Named wires only, never totals.

use std::collections::BTreeSet;

use crate::common;
use crate::qet_elements::{functions, offer, own_part, tagged};

use ew_api::output::Uuid;
use ew_api::{AnyCommand, AssignMode, CmdError, PartTarget, Session};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) -> Result<(), CmdError> {
    let cmd = AnyCommand {
        name: name.into(),
        params,
    };
    match s.execute(&cmd) {
        Err(CmdError::NeedsPreview { .. }) => s.preview(&cmd).and_then(|p| s.commit(p)),
        other => other,
    }
    .map(|_| ())
}

/// The carrier connection of the wire numbered `number`.
fn wire(s: &Session, number: &str) -> Uuid {
    let q = s.query();
    q.get::<ew_derive::WireRecordSet>(())
        .iter()
        .find(|r| r.number.as_deref() == Some(number))
        .map(|r| r.wire.id.as_uuid())
        .unwrap_or_else(|| panic!("no wire {number}"))
}

/// The wire's row `name` of its Properties: its text and its chip.
fn wire_row(s: &Session, number: &str, name: &str) -> Option<(String, String)> {
    let sheet = s.property_sheet(&[wire(s, number)]);
    sheet.sections.iter().flat_map(|sec| &sec.rows).find_map(|r| {
        (r.key == format!("connection/derived.{name}")).then(|| {
            let text = match &r.value {
                ew_api::output::RowValue::One { text, .. } => text.clone(),
                _ => String::new(),
            };
            let chip = match &r.provenance {
                ew_api::output::Provenance::Derived { via } => via.english(),
                ew_api::output::Provenance::Overridden { note } => note.english(),
                _ => String::new(),
            };
            (text, chip)
        })
    })
}

/// Route's card on 902 names a wire with its new length, keeps a length typed for a wire with what Route gives (101.1
/// given 400 mm), keeps 103.8's typed 800 mm, longer than the way it gives to the earth stud -103W2 screwed to the
/// plate (the loop to the stud's ring lug), and shows duct 1's fill; Apply stores the plan in one step, after which
/// Route finds nothing due and counts the ways that hold.
#[test]
fn routes_card_on_902_and_its_apply() {
    let mut s = common::sample_without_ways();
    let w101 = wire(&s, "101.1").to_string();
    run(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [w101], "path": "overrides.length", "value": 400_000_000}),
    )
    .expect("101.1 given 400 mm");
    let (card, preview) = s
        .cabinet_route("902", false)
        .expect("902 shows a cabinet")
        .expect("a plan");
    assert_eq!(card.cabinet, "+CAB");
    let row =
        |rows: &[ew_api::cabinet_route::CardWire], n: &str| rows.iter().find(|w| w.number == n).cloned();
    // The wire from -101Q1:2 to -103F1:1 gets a way.
    let w = (card.lengths.iter())
        .find(|w| w.ends == "-101Q1:2 → -103F1:1")
        .cloned()
        .expect("-101Q1:2 → -103F1:1 gets a way");
    assert!(w.length.is_some() && w.was.is_none(), "{w:?}");
    let typed = row(&card.typed, "101.1").expect("101.1 keeps its typed length");
    assert_eq!(typed.typed, Some(ew_units::Nm::from_mm(400)));
    assert!(typed.length.is_some());
    let stud = row(&card.typed, "103.8").expect("103.8 keeps its typed length");
    assert_eq!(stud.typed, Some(ew_units::Nm::from_mm(800)));
    assert!(stud.length.is_some(), "Route gives it a way: {stud:?}");
    let duct = card
        .ducts
        .iter()
        .find(|d| d.label.english() == "Duct 1")
        .expect("duct 1");
    assert!(duct.size == "40×60" && !duct.over && duct.limit == 60, "{duct:?}");
    assert!(card.ways.iter().any(|way| way.wire == wire(&s, &w.number)));
    assert!(
        s.cabinet_route("101", false).is_none(),
        "a schematic page shows no cabinet"
    );

    let before = s.history().cursor();
    s.commit(preview).expect("Apply");
    assert_eq!(s.history().cursor(), before + 1, "one undo step");
    let (again, _) = s.cabinet_route("902", false).unwrap().unwrap();
    assert!(again.laid().next().is_none() && again.holding > 0, "{again:?}");
    let (all, _) = s.cabinet_route("902", true).unwrap().unwrap();
    assert!(
        row(&all.lengths, &w.number).is_some(),
        "the tick plans every wire again"
    );
}

/// A wire between two devices of one door has its length on the card and no line on the plate's page: its way runs on
/// the door, where the plate shows nothing at its ends.
#[test]
fn a_wire_within_the_door_is_a_length_and_no_line_on_the_plate() {
    let mut s = common::sample_without_ways();
    let number = common::wire_between(&s, "-102S2 (door),12", "-102S1 (door),13");
    let (card, _) = s.cabinet_route("902", false).unwrap().unwrap();
    let within = (card.lengths.iter().find(|w| w.number == number)).expect("the door's wire has its length");
    assert!(within.length.is_some());
    assert!(
        !card.ways.iter().any(|w| w.wire == within.wire),
        "drawn on the plate"
    );
    assert!(
        card.ways.iter().any(|w| w.door),
        "a wire from the plate into the door is drawn"
    );
}

/// Route's card marks a page with what runs on the surface that page shows: the door's 904 with the wires between two
/// devices of the door, the bottom's 905 with none, and the plate's 902 alone with the ducts' fill. The card holds
/// every wire of the cabinet on each.
#[test]
fn routes_card_marks_a_page_with_the_ways_of_its_surface_alone() {
    let mut s = common::sample_without_ways();
    let within = wire(
        &s,
        &common::wire_between(&s, "-102S2 (door),12", "-102S1 (door),13"),
    );
    let mut marks = |folio: &str| {
        let (card, _) = s.cabinet_route(folio, false).unwrap().unwrap();
        let ways: Vec<_> = card.ways.iter().map(|w| w.wire).collect();
        let chips = card.ducts.iter().filter(|d| d.chip.is_some()).count();
        (ways, chips, card.lengths.len())
    };
    let (plate, chips, lengths) = marks("902");
    assert!(!plate.is_empty() && !plate.contains(&within) && chips > 0);
    let (door, chips, on_door) = marks("904");
    assert!(door.contains(&within), "{door:?}");
    assert!(!door.iter().any(|w| plate.contains(w)), "{door:?}");
    assert_eq!((chips, on_door), (0, lengths));
    let (bottom, chips, on_bottom) = marks("905");
    assert_eq!((bottom.len(), chips, on_bottom), (0, 0, lengths));
}

/// A wire to a device that mounts on no surface of its own (the stud -103W2 given a copy of its part mounted `none`, as
/// a part of one's own may come, and taken off the plate) gets no way: the card keeps its typed length and says why in
/// words.
#[test]
fn a_wire_to_a_device_without_a_surface_keeps_its_typed_length() {
    use ew_schema::{LibCopy, LibDocument, MountKind, Part, Sha256};
    let mut s = common::sample_without_ways();
    let stud = s.resolve_reference("tag:-103W2").expect("-103W2");
    let q = s.query();
    let old = q
        .devices()
        .get(ew_ids::Id::from_uuid(stud))
        .expect("-103W2")
        .parts[0]
        .part
        .copy;
    let mut copy: LibCopy<Part> = LibCopy::clone(q.table::<LibCopy<Part>>().get(old).expect("its part"));
    drop(q);
    let item = Uuid::from_u128(0x5e42_0000_0000_4000_8000_0000_0000_0502);
    copy.item_id = ew_ids::Id::from_uuid(item);
    copy.library_id = ew_ids::Id::from_uuid(Uuid::from_u128(0x5e42_0000_0000_4000_8000_0000_0000_0001));
    copy.id = ew_ids::v5::lib_copy_id(copy.library_id.as_uuid(), item);
    copy.item.meta.key = Some("STUD-LOOSE".parse().unwrap());
    copy.item.part_number = "STUD-LOOSE".parse().unwrap();
    copy.item.mech.as_mut().expect("its mechanical data").mount_kind = Some(MountKind::None);
    copy.sha256 = Sha256(ew_format::library_copy_hash(&LibDocument::Part(copy.clone())).unwrap());
    run(
        &mut s,
        "part.assign",
        json!({"devices": [stud.to_string()], "part": copy.id.to_string(),
               "copies": [serde_json::to_value(LibDocument::Part(copy.clone())).unwrap()],
               "mode": "replace", "from": old.to_string()}),
    )
    .expect("-103W2 with its loose copy");
    let placement = s
        .query()
        .table::<ew_schema::Placement>()
        .iter()
        .find(|(_, p)| p.device.as_uuid() == stud)
        .map(|(id, _)| id);
    if let Some(p) = placement {
        run(&mut s, "layout.remove", json!({"placement": p})).expect("off the plate");
    }
    let (card, _) = s.cabinet_route("902", false).unwrap().expect("a plan");
    let row = card
        .typed
        .iter()
        .find(|w| w.number == "103.8")
        .expect("103.8 keeps its typed length");
    assert_eq!((row.typed, row.length), (Some(ew_units::Nm::from_mm(800)), None));
    let why = row.reason.as_ref().map(|(_, t)| t.english()).unwrap_or_default();
    assert!(
        why.starts_with("-103W2 is not mounted on a surface and cannot be"),
        "{why}"
    );
    assert!(card.laid().all(|w| w.number != "103.8"), "Route lays it no way");
}

/// After Route a wire's Length row says how its length is made and its Way row where it runs, with Show on 902 (the
/// page, then the wire selected, whose way 902 then draws); a typed length says what Route gives; before Route the row
/// says that Route on 902 gives one; a way over the front of a device says so, a jumper along an edge does not. A
/// duct's rows give its inner area and its fill, its Wires row Select them, and its fullest piece is the duct's mark on 902.
#[test]
fn a_routed_wires_length_and_way_rows_and_a_ducts_fill() {
    let mut s = common::sample_without_ways();
    let w101 = wire(&s, "101.1").to_string();
    run(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [w101], "path": "overrides.length", "value": 400_000_000}),
    )
    .expect("101.1 given 400 mm");
    let (_, chip) = wire_row(&s, "101.9", "length").expect("a Length row");
    assert!(
        chip.starts_with("Not routed yet. Use Route on page 902"),
        "{chip}"
    );
    assert!(wire_row(&s, "101.9", "way").is_none(), "no way before Route");
    let space = s.cabinet_of_folio("902").unwrap();
    run(&mut s, "layout.route", json!({"space": space})).expect("Route");
    let (text, chip) = wire_row(&s, "101.9", "length").unwrap();
    assert!(
        text.ends_with(" mm") && chip.starts_with("Routed: "),
        "{text} · {chip}"
    );
    assert!(
        chip.contains("50 mm reserve at each end, rounded up to "),
        "{chip}"
    );
    let (way, chip) = wire_row(&s, "101.9", "way").expect("a Way row");
    assert_eq!((way.as_str(), chip.as_str()), ("Duct 1", "routed"));
    // -101G1:L is at the top of -101G1 with no duct above it; the jumper runs along the bottom edge.
    let front = "The wire runs over the front of a device because there is no other route through the ducts.";
    let (_, chip) = wire_row(&s, "101.13", "length").unwrap();
    assert!(chip.starts_with("Routed: ") && chip.contains(front), "{chip}");
    let (_, chip) = wire_row(&s, "101.15", "length").unwrap();
    assert!(chip.starts_with("Routed: ") && !chip.contains(front), "{chip}");
    let w = wire(&s, "101.9");
    let link = |s: &Session, id: Uuid, key: &str| {
        s.property_sheet(&[id])
            .sections
            .iter()
            .flat_map(|sec| &sec.rows)
            .find(|r| r.key == key)
            .and_then(|r| r.link.clone())
    };
    let show = link(&s, w, "connection/derived.way").expect("Show on 902");
    assert_eq!(show.label.english(), "Show on 902");
    assert_eq!(
        show.actions,
        [
            ("page.goto", json!({"folio": "902"})),
            ("select.set", json!({"ids": [w]})),
        ]
    );
    assert_eq!(s.ways_at("902", &[w]).len(), 1, "the selected wire's way on 902");
    let (text, chip) = wire_row(&s, "101.1", "length").unwrap();
    assert!(
        text == "400 mm" && chip.starts_with("Entered manually. The routed length is "),
        "{text} · {chip}"
    );

    let q = s.query();
    let duct = q
        .table::<ew_schema::Carrier>()
        .iter()
        .find(|(_, c)| c.kind == ew_schema::CarrierKind::Duct)
        .map(|(id, _)| id.as_uuid())
        .expect("the sample's duct");
    let rows = s.property_sheet(&[duct]);
    let text = |key: &str| {
        rows.sections
            .iter()
            .flat_map(|sec| &sec.rows)
            .find(|r| r.key == key)
            .and_then(|r| match &r.value {
                ew_api::output::RowValue::One { text, .. } => Some(text.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no row {key}"))
    };
    assert_eq!(
        text("carrier/derived.inner_area"),
        "2040 mm² · 0.85 × 40 × 60 · no inner size in the part"
    );
    let fill = text("carrier/derived.fill");
    assert!(fill.contains("% at the fullest point · limit 60 %"), "{fill}");
    assert!(fill.ends_with("with default diameters (unverified)"), "{fill}");
    let select = link(&s, duct, "carrier/derived.wires").expect("Select them");
    assert_eq!(select.label.english(), "Select them");
    assert!(
        matches!(&select.actions[..], [("select.set", p)] if p["ids"].as_array().is_some_and(|ids| ids.contains(&json!(w)))),
        "{select:?}"
    );
    let marks = s.duct_marks("902", &[duct]);
    assert!(
        matches!(&marks[..], [m] if m.piece[0] != m.piece[1] && !m.over && m.limit == 60),
        "{marks:?}"
    );
}

/// `layout.route` refuses a space that does not exist and a wire Route does not lay (a field wire: 102.9 with its lamp
/// moved to +FLD), in words;
/// `project.settings.set` refuses a reserve below nothing and a fill limit outside 1 … 100, and a reserve it takes
/// changes a routed length at once.
#[test]
fn route_and_the_shops_numbers_refuse_in_words() {
    let mut s = common::sample_with_field_wires(true);
    let space = s.cabinet_of_folio("902").unwrap();
    let refusal = |r: Result<(), CmdError>| match r {
        Err(CmdError::InvalidParams { text, .. }) => text.english(),
        other => panic!("{other:?}"),
    };
    let gone = refusal(run(&mut s, "layout.route", json!({"space": Uuid::from_u128(7)})));
    assert_eq!(gone, "the layout space is not in the project");
    let field = wire(&s, "102.9");
    let not = refusal(run(
        &mut s,
        "layout.route",
        json!({"space": space, "wires": [field]}),
    ));
    assert_eq!(
        not,
        "Route cannot lay this wire in cabinet +CAB. Both ends of the wire must be in the cabinet."
    );
    let set = |member: &str, value: Value| json!({"member": member, "value": value});
    let below = refusal(run(
        &mut s,
        "project.settings.set",
        set("workshop.reserve", json!(-1)),
    ));
    assert_eq!(below, "A length cannot be less than zero");
    for limit in [0, 101] {
        let out = refusal(run(
            &mut s,
            "project.settings.set",
            set("workshop.fill_limit", json!(limit)),
        ));
        assert_eq!(out, "A fill limit must be a percentage from 1 to 100");
    }
    let w = wire(&s, "101.8");
    run(&mut s, "layout.route", json!({"space": space, "wires": [w]})).expect("Route 101.8");
    let length = |s: &Session| {
        let q = s.query();
        q.get::<ew_derive::WireRecordSet>(())
            .iter()
            .find(|r| r.number.as_deref() == Some("101.8"))
            .and_then(|r| r.length.value())
            .expect("a length")
    };
    let was = length(&s);
    run(
        &mut s,
        "project.settings.set",
        set("workshop.reserve", json!(60_000_000)),
    )
    .expect("a reserve");
    assert_eq!(length(&s).0, was.0 + 20_000_000, "10 mm more at each end");
}

/// -X1031 turned half round where it stands on its rail, as the window's X turns it (`layout.move` to the clip point with
/// mode free, which keeps it where it fits): its placement.
fn turn_x1031(s: &mut Session) -> ew_ids::Id<ew_schema::Placement> {
    let q = s.query();
    let (placement, p) = q
        .table::<ew_schema::Placement>()
        .iter()
        .find(|(_, p)| ew_derive::short_tag(&q, p.device) == "-X1031")
        .map(|(id, p)| (id, p.clone()))
        .expect("-X1031 placed");
    drop(q);
    assert!(
        matches!(p.carrier, ew_schema::CarrierRef::Carrier(_)),
        "-X1031 is on a rail"
    );
    let pose = json!({"t": [p.pose.t[0].0, 0, 0], "q": [0, 0, 0, 1_000_000_000]});
    let cmd = json!({"placement": placement.as_uuid(), "pose": pose, "mode": "free"});
    run(s, "layout.move", cmd).expect("turned");
    placement
}

/// After Route, -X1031 turned half round on its rail stales the ways of its wires: the wire list prints 103.5's length
/// after "≈" with Length from "stale", the cut list and the consumables print their pieces and metres with "≈"; Route
/// lays them again, 101.6 and 103.6 too.
#[test]
fn a_turned_strip_stales_its_wires_and_the_lists_say_so() {
    use ew_api::output::{RowExport, row_export};
    let mut s = common::sample();
    let space = s.cabinet_of_folio("902").unwrap();
    run(&mut s, "layout.route", json!({"space": space})).expect("Route");
    let lines = |s: &Session, kind: &str| {
        let q = s.query();
        row_export(&q, &RowExport::Kind(kind.to_owned()), None)
            .unwrap_or_else(|e| panic!("{kind}: {e}"))
            .csv
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let row = |s: &Session, number: &str| {
        lines(s, "wire_list")
            .into_iter()
            .find(|l| l.starts_with(&format!("data,{number},")))
            .unwrap_or_else(|| panic!("no row {number}"))
    };
    assert!(row(&s, "103.5").contains(",routed,"));
    assert!(!lines(&s, "cut_list").iter().any(|l| l.contains('≈')));
    turn_x1031(&mut s);
    let stale = row(&s, "103.5");
    assert!(stale.contains(",≈ ") && stale.contains(",outdated,"), "{stale}");
    assert!(lines(&s, "cut_list").iter().any(|l| l.contains('≈')));
    assert!(lines(&s, "consumables").iter().any(|l| l.contains('≈')));
    run(&mut s, "layout.route", json!({"space": space})).expect("Route again");
    for n in ["103.5", "101.6", "103.6"] {
        assert!(row(&s, n).contains(",routed,"), "{}", row(&s, n));
    }
}

/// The sample as an earlier program left it: the ways of its wires on the plate (`door`: of those over the door's hinge)
/// run past the ducts, straight between the pins, over the devices' fronts.
fn routed_by_an_earlier_program(door: bool) -> Session {
    use ew_schema::{Record, WayStep};
    let (project, mut records, lib) = common::sample_records();
    for r in &mut records {
        if let Record::CommittedRoute(r) = r
            && r.way.iter().any(|s| matches!(s, WayStep::Door(_))) == door
        {
            r.way.retain(|s| matches!(s, WayStep::Door(_)));
            let [a, b] = [&r.ends[0].at, &r.ends[1].at];
            r.run = ew_units::Nm((a.x.0 - b.x.0).abs() + (a.y.0 - b.y.0).abs());
        }
    }
    common::session_of(project, records, lib)
}

/// An older project opened and not routed again: the wire list, the cut list, the consumables and the order list each
/// say once at their head, in English and in Dutch, what "≈" before a wire's length means and that Route mends it, and
/// so does the CSV of the three that print their head in rows; after Route none of them does.
#[test]
fn every_list_with_a_stale_length_says_so_at_its_head_until_route() {
    use ew_api::output::{RowExport, row_export};
    use ew_reports::render::{RenderOptions, render};
    use ew_schema::ReportKind;
    const EN: &str = "can be too short or too long. Run Route on the panel page of the cabinet before cutting or ordering anything.";
    const NL: &str = "kan te kort of te lang zijn. Gebruik Routeren op de paneelpagina van de kast voordat er iets wordt geknipt of besteld.";
    // Per list how often its head says it in English and in Dutch, and how often its CSV does.
    let said = |s: &Session| {
        let q = s.query();
        let notes = ew_reports::kinds::reading_notes(&q, true, &ew_derive::short_names(&q));
        let in_notes = |lang: &str, words: &str| {
            let lang = lang.parse().expect("a language");
            (notes.iter())
                .filter(|t| ew_reports::words::text(t, Some(&lang)).contains(words))
                .count()
        };
        let mut out = vec![("wire_list", [in_notes("en-GB", EN), in_notes("nl-NL", NL), 0])];
        for (name, kind) in [
            ("cut_list", ReportKind::CutList),
            ("consumables", ReportKind::Consumables),
            ("order_list", ReportKind::OrderList),
        ] {
            let set = ew_reports::project_rows(&q, &kind, None).expect("its rows");
            let in_rows = |lang: &str, words: &str| {
                let options = RenderOptions {
                    lang: Some(lang.parse().expect("a language")),
                    ..RenderOptions::default()
                };
                (set.rows.iter())
                    .filter(|r| render(&q, &r.cells[0], &options).contains(words))
                    .count()
            };
            let csv = row_export(&q, &RowExport::Kind(name.to_owned()), None)
                .unwrap_or_else(|e| panic!("{name}: {e}"))
                .csv;
            assert_eq!(csv.contains(",≈ "), csv.contains(EN), "{name}: {csv}");
            out.push((
                name,
                [
                    in_rows("en-GB", EN),
                    in_rows("nl-NL", NL),
                    csv.matches(EN).count(),
                ],
            ));
        }
        out
    };
    for door in [false, true] {
        let mut s = routed_by_an_earlier_program(door);
        let space = s.cabinet_of_folio("902").unwrap();
        assert_eq!(
            said(&s),
            [
                ("wire_list", [1, 1, 0]),
                ("cut_list", [1; 3]),
                ("consumables", [1; 3]),
                ("order_list", [1; 3])
            ],
            "over the door's hinge: {door}"
        );
        run(&mut s, "layout.route", json!({"space": space})).expect("Route");
        assert!(
            said(&s).iter().all(|(_, times)| *times == [0; 3]),
            "over the door's hinge: {door}, after Route: {:?}",
            said(&s)
        );
    }
}

/// The order list takes over the consumables' head whole and in its order: what is laid on site, then the stale lengths.
#[test]
fn the_order_list_keeps_the_order_of_the_consumables_head() {
    use ew_api::output::{RowExport, row_export};
    let mut s = common::sample_with_field_wires(true);
    turn_x1031(&mut s);
    let q = s.query();
    for kind in ["consumables", "order_list"] {
        let csv = row_export(&q, &RowExport::Kind(kind.to_owned()), None)
            .unwrap_or_else(|e| panic!("{kind}: {e}"))
            .csv;
        let (site, stale) = (csv.find("are laid on site"), csv.find("Run Route on"));
        assert!(site.is_some() && site < stale, "{kind}: {site:?}, {stale:?}");
    }
}

/// With 103.5 alone routed before -X1031 turns, its consumables row sums a stale length beside wires without one: the
/// metres print after "≈" with the wires without a length beside them.
#[test]
fn a_sum_beside_wires_without_a_length_is_approximate_when_it_holds_a_stale_one() {
    use ew_api::output::{RowExport, row_export};
    let mut s = common::sample_without_ways();
    let space = s.cabinet_of_folio("902").unwrap();
    let w = wire(&s, "103.5");
    run(&mut s, "layout.route", json!({"space": space, "wires": [w]})).expect("Route 103.5");
    turn_x1031(&mut s);
    let q = s.query();
    let csv = row_export(&q, &RowExport::Kind("consumables".to_owned()), None)
        .expect("consumables")
        .csv;
    assert!(
        csv.lines()
            .any(|l| l.contains(",≈ ") && l.contains(" wires without a length")),
        "{csv}"
    );
}

/// Whether a finding of `rule` has the wire `w` among its targets.
fn names(s: &Session, rule: &str, w: Uuid) -> bool {
    (findings(s, rule).iter()).any(|f| f.targets.iter().any(|t| t.id.as_uuid() == w))
}

/// The findings of `rule` on the session.
fn findings(s: &Session, rule: &str) -> Vec<ew_checks::Finding> {
    let q = s.query();
    ew_checks::run(&q, &ew_checks::FULL, ew_checks::CheckMode::Online)
        .findings
        .into_iter()
        .filter(|f| f.rule == rule)
        .collect()
}

/// EW-MFG-001: before Route the sample's cabinet has wires without a length, one finding naming +CAB with them as its
/// targets (101.9, not a field wire, 102.9 with its lamp moved to +FLD, nor a core of -101W1); after Route none.
#[test]
fn ew_mfg_001_counts_the_cabinets_wires_without_a_length() {
    let mut s = common::sample_with_field_wires(false);
    let f = findings(&s, "EW-MFG-001");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(
        f[0].message()
            .contains(" wires of +CAB have no length. Use Route, or enter the lengths."),
        "{}",
        f[0].message()
    );
    let has = |n: &str| f[0].targets.iter().any(|t| t.id.as_uuid() == wire(&s, n));
    assert!(
        has("101.9") && !has("102.9"),
        "the field wire 102.9 is the site's"
    );
    let q = s.query();
    let cores: Vec<_> = q
        .get::<ew_derive::WireRecordSet>(())
        .iter()
        .filter(|r| r.wire.core.is_some())
        .map(|r| r.wire.id.as_uuid())
        .collect();
    assert!(
        !cores.is_empty() && !f[0].targets.iter().any(|t| cores.contains(&t.id.as_uuid())),
        "a core is its cable's"
    );
    drop(q);
    let space = s.cabinet_of_folio("902").unwrap();
    run(&mut s, "layout.route", json!({"space": space})).expect("Route");
    assert!(findings(&s, "EW-MFG-001").is_empty());
}

/// EW-LAY-011: -X1031 turned after Route stales the ways of its wires: one finding at -X1031 with Route as its fix;
/// one of them routed again leaves the finding with the same fingerprint.
#[test]
fn ew_lay_011_is_one_finding_per_cause_whatever_its_wires() {
    let mut s = common::sample();
    let space = s.cabinet_of_folio("902").unwrap();
    run(&mut s, "layout.route", json!({"space": space})).expect("Route");
    assert!(findings(&s, "EW-LAY-011").is_empty());
    let placement = turn_x1031(&mut s);
    let f = findings(&s, "EW-LAY-011");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(
        f[0].message()
            .contains(" wires at +CAB-X1031 are out of date because the device was moved. Use Route to route them again."),
        "{}",
        f[0].message()
    );
    // The strip's Properties say how many of its ways no longer hold, with Route.
    let ways = s
        .property_sheet(&[placement.as_uuid()])
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .find(|r| r.key == "placement/derived.ways")
        .cloned()
        .expect("a Ways row");
    assert!(
        matches!(&ways.value, ew_api::output::RowValue::One { text, .. } if text.ends_with(" no longer valid")),
        "{ways:?}"
    );
    assert_eq!(
        ways.link.map(|l| (l.label.english(), l.actions)),
        Some(("Route".to_owned(), vec![("layout.route", Value::Null)]))
    );
    assert_eq!(
        f[0].fix.as_ref().map(|x| x.command.as_str()),
        Some("layout.route")
    );
    let w = wire(&s, "103.5");
    run(&mut s, "layout.route", json!({"space": space, "wires": [w]})).expect("103.5 again");
    let again = findings(&s, "EW-LAY-011");
    assert_eq!(again.len(), 1);
    assert_eq!(
        again[0].fingerprint, f[0].fingerprint,
        "the cause keeps its finding"
    );
    assert!(again[0].targets.len() < f[0].targets.len());
}

/// A typed length is not out of date, its wire's old way is, until Route has run. 103.5 given 900 mm, then -X1031 at
/// one of its ends turned: EW-LAY-011, the page's next step, the strip's Ways, the wire's Way row and the page all say
/// so. After Route none of them does, and the length typed stands.
#[test]
fn a_typed_wire_with_an_old_way_is_out_of_date_until_route_has_run() {
    let mut s = common::sample();
    let space = s.cabinet_of_folio("902").unwrap();
    run(&mut s, "layout.route", json!({"space": space})).expect("Route");
    let w = wire(&s, "103.5");
    let typed = json!({"kind": "connection", "targets": [w.to_string()], "path": "overrides.length", "value": 900_000_000});
    run(&mut s, "fields.set", typed).expect("typed");
    let placement = turn_x1031(&mut s);
    let strip_ways = |s: &Session| {
        let sheet = s.property_sheet(&[placement.as_uuid()]);
        let row =
            (sheet.sections.iter().flat_map(|sec| &sec.rows)).find(|r| r.key == "placement/derived.ways");
        match row.map(|r| &r.value) {
            Some(ew_api::output::RowValue::One { text, .. }) => text.clone(),
            _ => panic!("no Ways row"),
        }
    };
    let dashed = |s: &Session| {
        (s.ways_at("902", &[w]).iter())
            .map(|x| x.stale)
            .collect::<Vec<_>>()
    };
    let way_chip = |s: &Session| wire_row(s, "103.5", "way").expect("a Way row").1;

    assert!(names(&s, "EW-LAY-011", w));
    assert!(s.cabinet_due("902").expect("the cabinet page").1 > 0);
    assert!(strip_ways(&s).ends_with(" no longer valid"), "{}", strip_ways(&s));
    assert_eq!(way_chip(&s), "outdated");
    assert_eq!(dashed(&s), [true]);
    // Its Length row gives no length of the old way.
    let (length, chip) = wire_row(&s, "103.5", "length").expect("a Length row");
    assert_eq!((length.as_str(), chip.as_str()), ("900 mm", "entered manually"));

    run(&mut s, "layout.route", json!({"space": space})).expect("Route again");
    assert!(findings(&s, "EW-LAY-011").is_empty());
    assert_eq!(s.cabinet_due("902").expect("the cabinet page").1, 0);
    assert!(!strip_ways(&s).contains("no longer"), "{}", strip_ways(&s));
    assert_eq!(way_chip(&s), "entered manually");
    assert_eq!(dashed(&s), [false]);
    let (length, chip) = wire_row(&s, "103.5", "length").expect("a Length row");
    assert!(
        length == "900 mm" && chip.starts_with("Entered manually. The routed length is "),
        "{chip}"
    );
}

/// The dead end a person met: a contact of an added block drawn into the routed wire 101.6, another device on both sides
/// of the contact's pin, so Route finds no way and the old way stays. A length typed, the wire is still out of date;
/// Route then removes the old way, and EW-LAY-011 and the page are quiet about the wire.
#[test]
fn a_typed_length_ends_the_warning_once_route_finds_no_way() {
    let mut s = common::sample();
    let space = s.cabinet_of_folio("902").unwrap();
    run(&mut s, "layout.route", json!({"space": space})).expect("Route");
    let contact = added_contact(&mut s);

    // The contact drawn onto 101.6, which it splits: the part that keeps the wire's record ends at one of its pins.
    let w = wire(&s, "101.6");
    let page = {
        let q = s.query();
        q.connections()
            .get(ew_ids::Id::from_uuid(w))
            .and_then(|c| c.page)
            .expect("a drawn wire")
    };
    place_contact(&mut s, contact, page, [137_583_333, 66_145_833]);
    let (plate, footprint, at) = {
        let q = s.query();
        let records = q.get::<ew_derive::WireRecordSet>(());
        let r = (records.iter().find(|r| r.wire.id.as_uuid() == w)).expect("the wire");
        let end = (r.wire.ends.iter().find(|e| e.cp.function == contact)).expect("an end at the contact");
        let placement =
            ew_derive::layout::placement_of_function(&q, contact).expect("placed with its device");
        let spots = q
            .get::<ew_derive::layout::PinSpots>(placement)
            .as_ref()
            .clone()
            .expect("pins");
        let spot = spots.spot((end.cp.function, end.cp.idx)).expect("its pin");
        (spots.surface, spots.footprint, spot.at)
    };
    for (counter, y) in [
        (98, footprint.min().y.0 - 15_000_000),
        (99, footprint.max().y.0 + 15_000_000),
    ] {
        let devices = |s: &Session| {
            (s.query().devices().iter())
                .map(|(id, _)| id)
                .collect::<BTreeSet<_>>()
        };
        let had = devices(&s);
        run(
            &mut s,
            "device.create",
            json!({"letter": "B", "counter": counter}),
        )
        .expect("a device");
        let blocker = *devices(&s).difference(&had).next().expect("the new device");
        run(
            &mut s,
            "layout.place",
            json!({"device": blocker, "carrier": {"surface": plate}, "pose": {"t": [at.x.0, y, 0], "q": [1_000_000_000, 0, 0, 0]}}),
        )
        .expect("placed");
    }

    let drawn = |s: &Session| s.ways_at("902", &[w]).len();
    let (card, preview) = s.cabinet_route("902", false).expect("902").expect("a plan");
    let row = (card.without.iter().find(|r| r.wire == w)).expect("without a way");
    assert_eq!(row.reason_key(), Some("blocked"), "{row:?}");
    s.commit(preview).expect("Apply");
    assert!(names(&s, "EW-LAY-011", w) && drawn(&s) == 1);

    let typed = json!({"kind": "connection", "targets": [w.to_string()], "path": "overrides.length", "value": 600_000_000});
    run(&mut s, "fields.set", typed).expect("typed");
    assert!(names(&s, "EW-LAY-011", w), "its old way is still there");

    let (card, preview) = s.cabinet_route("902", false).expect("902").expect("a plan");
    let row = (card.typed.iter().find(|r| r.wire == w)).expect("under Entered manually");
    assert_eq!(row.reason_key(), Some("blocked"), "{row:?}");
    let (_, reason) = row.reason.as_ref().expect("a reason");
    assert!(
        reason.english().ends_with("Move that device or the duct."),
        "{}",
        reason.english()
    );
    // The old way goes: said as that, not as a wire the cabinet no longer lays, nor as a wire left unfinished.
    let number = row.number.clone();
    assert_eq!(card.dropped_wires, std::slice::from_ref(&number));
    assert_eq!(card.gone, 0, "{card:?}");
    let lines: Vec<String> = (s.preview_entities(&preview).iter())
        .filter_map(|e| e.words.as_ref().map(ew_api::Text::english))
        .filter(|l| l.starts_with(&format!("{number}: ")))
        .collect();
    assert_eq!(
        lines,
        [format!(
            "{number}: the way is removed and the wire keeps its entered length"
        )]
    );
    s.commit(preview).expect("Apply");
    assert!(!names(&s, "EW-LAY-011", w));
    assert_eq!(drawn(&s), 0, "the page draws no old way");
}

/// A contact block of a person's own added to the contactor -102Q1: one of its contacts.
fn added_contact(s: &mut Session) -> ew_ids::Id<ew_schema::Function> {
    own_part(
        s,
        "OWN-CB-11",
        &[
            ("ew.fn.contact-no", &["13", "14"]),
            ("ew.fn.contact-nc", &["21", "22"]),
        ],
    );
    let contactor = tagged(s, "-102Q1");
    let had: BTreeSet<_> = functions(s, contactor).into_iter().map(|f| f.0).collect();
    let target = PartTarget::Devices {
        devices: vec![contactor.as_uuid()],
        mode: AssignMode::Append,
    };
    let pick = offer(s, contactor, "OWN-CB-11").pick;
    let add = s.part_pick_command(&target, &pick).expect("Add part…");
    run(s, &add.name, add.params.clone()).expect("added");
    (functions(s, contactor).into_iter())
        .find(|f| !had.contains(&f.0))
        .expect("a contact of the block")
        .0
}

/// The contact `function` drawn at `pos` of `page`.
fn place_contact(
    s: &mut Session,
    function: ew_ids::Id<ew_schema::Function>,
    page: ew_ids::Id<ew_schema::Page>,
    pos: [i64; 2],
) {
    let key = "ew.iec.contact-no@qet10";
    let symbol = s.starter_symbol_copy(key).expect("a starter symbol");
    let copies = s.starter_embed(key).map_or_else(Vec::new, |c| c.copies);
    run(
        s,
        "device.place",
        json!({"page": page, "symbol": symbol, "pos": pos,
               "target": {"existing_function": {"function": function}}, "copies": copies}),
    )
    .expect("the contact drawn");
}

/// A contact block of a person's own added to the routed contactor -102Q1: its pins leave where the contactor's own do,
/// so a wire led through one of its contacts is routed through the ducts, and nothing is left without a length.
#[test]
fn a_wire_through_a_contact_of_an_added_block_is_routed() {
    let mut s = common::sample();
    let space = s.cabinet_of_folio("902").unwrap();
    run(&mut s, "layout.route", json!({"space": space})).expect("Route");
    let contact = added_contact(&mut s);

    // 102.4, from -102S1:13 in the door to -102Q1:13, led through that contact instead.
    let (page, carrier, ends) = {
        let q = s.query();
        let records = q.get::<ew_derive::WireRecordSet>(());
        let r = (records.iter().find(|r| r.number.as_deref() == Some("102.4"))).expect("102.4");
        let page = q.connections().get(r.wire.id).and_then(|c| c.page);
        let ends = r
            .wire
            .ends
            .map(|e| json!({"cp": {"function": e.cp.function, "idx": e.cp.idx}}));
        (page.expect("a drawn wire"), r.wire.id, ends)
    };
    run(&mut s, "connection.delete", json!({"connections": [carrier]})).expect("deleted");
    place_contact(&mut s, contact, page, [317_500_000, 63_500_000]);
    for (idx, end) in ends.into_iter().enumerate() {
        let pin = json!({"cp": {"function": contact, "idx": idx}});
        run(
            &mut s,
            "connection.draw",
            json!({"a": end, "b": pin, "page": page}),
        )
        .expect("drawn");
    }

    let (card, preview) = s.cabinet_route("902", false).expect("902").expect("a plan");
    assert!(card.without.is_empty(), "{:?}", card.without);
    s.commit(preview).expect("Apply");
    let q = s.query();
    let records = q.get::<ew_derive::WireRecordSet>(());
    let through: Vec<_> = (records.iter())
        .filter(|r| r.wire.ends.iter().any(|e| e.cp.function == contact))
        .collect();
    assert_eq!(through.len(), 2, "a wire at each pin");
    let routed = |r: &&&ew_derive::WireRecord| matches!(r.length, ew_derive::WireLength::Routed { .. });
    assert!(through.iter().all(|r| routed(&r)), "{through:?}");
    // The one into the door goes by a duct.
    let in_duct = |r: &&ew_derive::WireRecord| {
        let way = ew_derive::layout::stored_way(&q, &r.wire).expect("a way");
        way.way
            .iter()
            .any(|step| matches!(step, ew_schema::WayStep::Duct(_)))
    };
    assert!(through.iter().any(in_duct), "{through:?}");
    drop(q);
    assert!(findings(&s, "EW-LAY-011").is_empty());
}

/// The release check (doc 13-package §8.6), which the release gate and the package ask: a way that no longer holds
/// stops a release (EW-LAY-011 at error); wires without a length do not (EW-MFG-001 an info, not among the blockers).
#[test]
fn the_release_check_stops_at_a_stale_way_and_not_at_a_missing_length() {
    let check = |s: &Session| {
        let q = s.query();
        ew_checks::release_check(
            &q,
            ew_checks::release_scheme_of(&q),
            ew_checks::Evidence::default(),
        )
    };
    let mut s = common::sample();
    let space = s.cabinet_of_folio("902").unwrap();
    run(&mut s, "layout.route", json!({"space": space})).expect("Route");
    turn_x1031(&mut s);
    let report = check(&s);
    let stale: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.rule == "EW-LAY-011")
        .collect();
    assert!(!stale.is_empty() && stale.iter().all(|f| f.severity == ew_checks::Severity::Error));
    assert!(
        ew_checks::blockers(&report)
            .iter()
            .any(|f| f.rule == "EW-LAY-011")
    );
    let s = common::sample_without_ways();
    let report = check(&s);
    let lengths: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.rule == "EW-MFG-001")
        .collect();
    assert!(!lengths.is_empty() && lengths.iter().all(|f| f.severity == ew_checks::Severity::Info));
    assert!(
        !ew_checks::blockers(&report)
            .iter()
            .any(|f| f.rule == "EW-MFG-001")
    );
}

/// EW-LAY-008: with a fill limit of 1 % duct 1 is over it once Route has laid its wires, in words.
#[test]
fn ew_lay_008_reports_a_duct_over_the_fill_limit() {
    let mut s = common::sample_without_ways();
    let set = json!({"member": "workshop.fill_limit", "value": 1});
    run(&mut s, "project.settings.set", set).expect("a limit");
    assert!(
        findings(&s, "EW-LAY-008").is_empty(),
        "nothing is stored before Route"
    );
    let space = s.cabinet_of_folio("902").unwrap();
    run(&mut s, "layout.route", json!({"space": space, "all": true})).expect("Route");
    let f = findings(&s, "EW-LAY-008");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(
        f[0].message().starts_with("Duct 1 (40×60) is ")
            && f[0]
                .message()
                .ends_with("above the limit of 1 %. Use a wider duct or add another one."),
        "{}",
        f[0].message()
    );
}

/// EW-LAY-007 on a part of one's own: -101G1 given a power supply part made here that keeps 100 mm free below it and
/// 10 mm in front: duct 1, 75 mm below it, is 25 mm too close; its own rail is not judged; the placement reaches
/// 127.5 mm from the plate (7.5 of rail, 110 deep, 10 in front). A device of an unknown footprint keeps no zone.
#[test]
fn ew_lay_007_reports_a_duct_inside_a_parts_free_room() {
    use ew_schema::{LibDocument, Record};
    let (project, mut records, mut lib) = common::sample_records();
    let psu = lib
        .iter()
        .find_map(|d| match d {
            LibDocument::Part(c) if c.item.part_number.as_str() == "EW-GEN-PSU-1" => Some(c.clone()),
            _ => None,
        })
        .expect("the starter power supply");
    let mut own = psu.clone();
    own.id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x0057_0001));
    own.item_id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x0057_0002));
    own.item.part_number = "MY-PSU-24".parse().unwrap();
    let mech = own.item.mech.get_or_insert_with(Default::default);
    mech.clearance = Some(ew_schema::Clearance {
        bottom: ew_units::Nm::from_mm(100),
        front: ew_units::Nm::from_mm(10),
        ..Default::default()
    });
    lib.push(LibDocument::Part(own.clone()));
    for r in &mut records {
        match r {
            Record::Device(d) if d.parts.iter().any(|u| u.part.copy == psu.id) => {
                for u in &mut d.parts {
                    u.part.copy = own.id;
                }
            }
            Record::Placement(p) if p.part.as_ref().is_some_and(|u| u.copy == psu.id) => {
                if let Some(u) = &mut p.part {
                    u.copy = own.id;
                }
            }
            _ => {}
        }
    }
    let s = common::session_of(project, records, lib);
    let f = findings(&s, "EW-LAY-007");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(
        f[0].message()
            .ends_with("-101G1 needs 100 mm free below it, but duct 1 is 75 mm from it, 25 mm too close"),
        "{}",
        f[0].message()
    );
    let q = s.query();
    let placement = q
        .table::<ew_schema::Placement>()
        .iter()
        .find(|(_, p)| ew_derive::short_tag(&q, p.device) == "-101G1")
        .map(|(id, _)| id)
        .unwrap();
    assert_eq!(
        ew_derive::layout::reach(&q, placement),
        Some(ew_units::Nm(127_500_000))
    );
}

/// EW-LAY-006's closed door on a cabinet part of one's own: the sample's enclosure given a copy made here with 100 mm
/// between the plate and the door. -101G1, 117.5 mm deep with its rail, reaches the closed door; a device of the plate
/// and one of the door that stand in front of each other and together take more than 100 mm meet. Properties of
/// -101G1 say what it takes and the room; with the sample's own 200 mm nothing reaches the door.
#[test]
fn ew_lay_006_reports_what_the_closed_door_meets() {
    use ew_schema::{LibDocument, Record};
    let s = common::sample();
    assert!(
        !findings(&s, "EW-LAY-006")
            .iter()
            .any(|f| f.discriminator.starts_with("door_")),
        "the sample's door closes"
    );
    let reaches = |s: &Session, tag: &str| {
        let q = s.query();
        let placement = q
            .table::<ew_schema::Placement>()
            .iter()
            .find(|(_, p)| ew_derive::short_tag(&q, p.device) == tag)
            .map(|(id, _)| id.as_uuid())
            .unwrap();
        drop(q);
        let sheet = s.property_sheet(&[placement]);
        sheet
            .sections
            .iter()
            .flat_map(|sec| &sec.rows)
            .find(|r| r.key.ends_with(".reaches"))
            .map(|r| match &r.value {
                ew_api::output::RowValue::One { text, .. } => text.clone(),
                _ => String::new(),
            })
            .unwrap_or_default()
    };
    assert_eq!(
        reaches(&s, "-101G1"),
        "117.5 mm from the plate, the closed door is at 200 mm"
    );

    let (project, mut records, mut lib) = common::sample_records();
    let enc = lib
        .iter()
        .find_map(|d| match d {
            LibDocument::Part(c) if c.item.part_number.as_str() == "EW-GEN-ENC-1" => Some(c.clone()),
            _ => None,
        })
        .expect("the starter enclosure");
    let mut own = enc.clone();
    own.id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x0057_0011));
    own.item_id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x0057_0012));
    own.item.part_number = "MY-CAB-600".parse().unwrap();
    own.item
        .sections
        .enclosure
        .as_mut()
        .expect("an enclosure section")
        .usable_depth = Some(ew_units::Nm::from_mm(100));
    lib.push(LibDocument::Part(own.clone()));
    // The cabinet set with it: its own size is taken from it on open, as a project without one takes it.
    for r in &mut records {
        match r {
            Record::Device(d) => {
                for u in &mut d.parts {
                    if u.part.copy == enc.id {
                        u.part.copy = own.id;
                    }
                }
            }
            Record::Enclosure(e) => e.section = None,
            _ => {}
        }
    }
    // The same project writing a decimal comma: the finding's lengths take its mark.
    let mut with_comma = project.clone();
    with_comma.settings.formatting.decimal_separator = Some(ew_schema::DecimalSeparator::Comma);
    let with_comma = common::session_of(with_comma, records.clone(), lib.clone());
    let s = common::session_of(project, records, lib);
    let f = findings(&s, "EW-LAY-006");
    let reach: Vec<String> = f
        .iter()
        .filter(|f| f.discriminator == "door_reach")
        .map(|f| f.message())
        .collect();
    assert!(
        reach.iter().any(
            |m| m.ends_with("-101G1 extends 117.5 mm from the plate, but the closed door is 100 mm away")
        ),
        "{reach:#?}"
    );
    assert!(
        f.iter().any(|f| f.discriminator == "door_meet"
            && f.message()
                .contains(" in the door touch when the door is closed. They need ")
            && f.message()
                .ends_with(" but there is 100 mm between the plate and the door.")),
        "{f:#?}"
    );
    assert_eq!(
        reaches(&s, "-101G1"),
        "117.5 mm from the plate, the closed door is at 100 mm"
    );
    assert!(
        findings(&with_comma, "EW-LAY-006")
            .iter()
            .any(|f| f.discriminator == "door_reach"
                && f.message()
                    .ends_with("-101G1 extends 117,5 mm from the plate, but the closed door is 100 mm away")),
        "a project's decimal comma"
    );
}

/// A field wire runs from +CAB to +FLD (102.9, its lamp moved to +FLD); a layout space for +FLD (a second cabinet)
/// leaves it made on site in every place that tells it (doc 13 §2.1): the wire list's Length from, the package's count,
/// Route's card on 902 and EW-MFG-001, which does not count it.
#[test]
fn a_wire_between_two_cabinets_is_made_on_site_in_every_place() {
    use ew_api::output::{RowExport, row_export};
    let mut s = common::sample_with_field_wires(true);
    let says = |s: &mut Session| {
        let q = s.query();
        let list = row_export(&q, &RowExport::Kind("wire_list".to_owned()), None)
            .expect("the wire list")
            .csv;
        drop(q);
        let row = list
            .lines()
            .find(|l| l.starts_with("data,102.9,"))
            .expect("102.9's row")
            .to_owned();
        let site = s
            .package_plan(&ew_api::PackageAsk::default())
            .without_length
            .into_iter()
            .find(|n| n.why == ew_api::NoLengthWhy::Site)
            .is_some_and(|n| n.numbers.iter().any(|x| x == "102.9"));
        let (card, _) = s.cabinet_route("902", false).unwrap().expect("a plan");
        let on_card = card.site.iter().any(|w| w.number == "102.9");
        let counted = findings(s, "EW-MFG-001")
            .iter()
            .any(|f| f.targets.iter().any(|t| t.id.as_uuid() == wire(s, "102.9")));
        (row.contains(",site,"), site, on_card, counted)
    };
    assert_eq!(says(&mut s), (true, true, true, false), "one cabinet");
    let field = s
        .query()
        .structure_nodes()
        .iter()
        .find(|(_, n)| n.code.as_str() == "FLD")
        .map(|(id, _)| id.as_uuid())
        .expect("+FLD");
    run(&mut s, "layout.space.create", json!({"location": field})).expect("a cabinet in +FLD");
    assert_eq!(says(&mut s), (true, true, true, false), "two cabinets");
}

/// An unfinished wire of the cabinet stands on Route's card under Without a way with its reason (doc 12-3d §8.2), never
/// under Made on site: 101.8 once its -103F1 has no location; a wire whose interruption point lost its partner.
#[test]
fn routes_card_names_an_unfinished_wire_without_a_way() {
    use ew_schema::{FunctionKind, Record, Slot};
    let s = common::sample();
    let q = s.query();
    let f1 = q
        .devices()
        .iter()
        .find(|(d, _)| ew_derive::short_tag(&q, *d) == "-103F1")
        .map(|(d, _)| d)
        .expect("-103F1");
    drop(q);
    // The sample with one change to its records, and the rows of Route's card on 902 without a way.
    let card_of = |change: &dyn Fn(&mut Record) -> bool| {
        let (project, mut records, lib) = common::sample_records();
        let mut changed = false;
        for r in &mut records {
            changed |= change(r);
        }
        assert!(changed, "the sample has what the change needs");
        let mut s = common::session_of(project, records, lib);
        s.cabinet_route("902", false).unwrap().expect("a plan").0
    };
    let words =
        |w: &ew_api::cabinet_route::CardWire| w.reason.as_ref().map(|(_, t)| t.english()).unwrap_or_default();
    let card = card_of(&|r| match r {
        Record::Device(d) if d.id == f1 => {
            d.structure.location = Some(Slot::None);
            true
        }
        _ => false,
    });
    let w = card
        .without
        .iter()
        .find(|w| w.ends == "-101Q1:2 → -103F1:1")
        .expect("-101Q1:2 → -103F1:1 without a way");
    assert_eq!(w.reason_key(), Some("no_location"));
    assert!(
        words(w).contains("-103F1:1 is on a device without a location"),
        "{}",
        words(w)
    );
    assert!(!card.site.iter().any(|x| x.wire == w.wire), "not made on site");
    // The first interruption point of the sample renamed: its wires end open.
    let once = std::cell::Cell::new(false);
    let card = card_of(&|r| match r {
        Record::Function(f) if !once.get() => match &mut f.kind {
            FunctionKind::Ip(ip) if ip.external.is_none() => {
                ip.name = ew_mltext::Ident::from_input("LOOSE").expect("a name");
                once.set(true);
                true
            }
            _ => false,
        },
        _ => false,
    });
    let open = card
        .without
        .iter()
        .find(|w| w.reason_key() == Some("open_end"))
        .expect("a wire with an open end");
    assert!(
        words(open).contains("interruption point LOOSE is open"),
        "{}",
        words(open)
    );
    assert!(!card.site.iter().any(|x| x.wire == open.wire), "not made on site");
}

/// A wire with a typed length that Route lays no way is under Entered manually with the reason, whatever the reason: it
/// has its length. 101.8 typed 600 mm, its -103F1 without a location.
#[test]
fn a_typed_wire_without_a_way_is_listed_as_entered_manually() {
    use ew_schema::{Record, Slot};
    let s = common::sample();
    let q = s.query();
    let f1 = q
        .devices()
        .iter()
        .find(|(d, _)| ew_derive::short_tag(&q, *d) == "-103F1")
        .map(|(d, _)| d)
        .expect("-103F1");
    drop(q);
    let w = wire(&s, "101.8");
    let (project, mut records, lib) = common::sample_records();
    let mut changed = (false, false);
    for r in &mut records {
        match r {
            Record::Device(d) if d.id == f1 => {
                d.structure.location = Some(Slot::None);
                changed.0 = true;
            }
            Record::Connection(c) if c.id.as_uuid() == w => {
                c.overrides.length = Some(ew_units::Nm::from_mm(600));
                changed.1 = true;
            }
            _ => {}
        }
    }
    assert_eq!(changed, (true, true), "the sample has -103F1 and 101.8");
    let mut s = common::session_of(project, records, lib);
    let card = s.cabinet_route("902", false).unwrap().expect("a plan").0;
    let row = (card.typed.iter())
        .find(|x| x.number == "101.8")
        .expect("101.8 under Entered manually");
    assert_eq!(row.reason_key(), Some("no_location"));
    assert!(!card.without.iter().any(|x| x.number == "101.8"));
    let words = card.typed_words().expect("counted in a sentence");
    let words = (words.home()).map_or_else(|| words.english(), |c| c.text_for(&words, None));
    assert!(
        words.ends_with(" of +CAB keeps its entered length and has no route."),
        "{words}"
    );
    // Its sentence does not ask for the length it has.
    for row in card.typed.iter().filter(|r| r.reason.is_some()) {
        let reason = row.reason.as_ref().map(|(_, t)| t.english()).unwrap_or_default();
        assert!(
            !reason.contains("enter the length") && !reason.contains("Enter the length"),
            "{reason}"
        );
    }
}

/// A routed wire its cabinet no longer routes has no way read anywhere (doc 12-3d §8.5): re-wired to a field device, to
/// an external point, or become a core, 101.8 has no length (made on site, or its cable's), its duct no longer counts
/// it, and Route's next run removes its record in its one undo step, its card counting it.
#[test]
fn a_wire_the_cabinet_no_longer_routes_keeps_no_way() {
    use ew_schema::{ConnectionKind, Endpoint, Record};
    let s = common::sample();
    let carrier = wire(&s, "101.8");
    let q = s.query();
    let id = ew_ids::Id::<ew_schema::Connection>::from_uuid(carrier);
    let route = ew_ids::v5::route_id::<_, ew_schema::CommittedRoute>(id);
    assert!(
        q.table::<ew_schema::CommittedRoute>().contains(route),
        "the sample lays 101.8"
    );
    let duct = q
        .table::<ew_schema::Carrier>()
        .iter()
        .find(|(_, c)| c.kind == ew_schema::CarrierKind::Duct)
        .map(|(c, _)| c)
        .unwrap();
    let in_duct = |q: &ew_derive::Q| {
        q.get::<ew_derive::layout::DuctFill>(duct)
            .as_ref()
            .as_ref()
            .is_some_and(|f| f.wires.contains(&id))
    };
    assert!(in_duct(&q));
    // A field device's pin, an external point (the end of -101W1's core at ext. L1), and a core of -101W1.
    let field = q
        .functions()
        .iter()
        .find(|(_, f)| f.device.is_some_and(|d| ew_derive::short_tag(&q, d) == "-104B1"))
        .map(|(f, _)| Endpoint::Cp(f, 0))
        .expect("-104B1");
    let records = q.get::<ew_derive::WireRecordSet>(());
    let core_wire = records
        .iter()
        .find(|r| r.wire.core.is_some() && r.wire.ends.iter().any(|e| e.kind == ew_derive::EndKind::External))
        .expect("a core of -101W1 from an external point");
    let external = core_wire
        .wire
        .ends
        .iter()
        .find(|e| e.kind == ew_derive::EndKind::External)
        .map(|e| Endpoint::Cp(e.cp.function, e.cp.idx))
        .expect("ext. L1");
    let conductor = core_wire.wire.core.expect("a core");
    drop(records);
    drop(q);
    let changed = |change: &dyn Fn(&mut ew_schema::Connection)| {
        let (project, mut records, lib) = common::sample_records();
        for r in &mut records {
            if let Record::Connection(c) = r
                && c.id == id
            {
                change(c);
            }
        }
        common::session_of(project, records, lib)
    };
    for (what, mut s) in [
        ("field", changed(&|c| c.b = field.clone())),
        ("external", changed(&|c| c.b = external.clone())),
        ("core", changed(&|c| c.kind = ConnectionKind::Core(conductor))),
    ] {
        let q = s.query();
        let r = q
            .get::<ew_derive::WireRecordSet>(())
            .iter()
            .find(|r| r.wire.id == id)
            .cloned()
            .expect("101.8");
        assert!(
            !matches!(
                r.length,
                ew_derive::WireLength::Routed { .. } | ew_derive::WireLength::Stale { .. }
            ),
            "{what}: {:?}",
            r.length
        );
        assert_eq!(
            ew_derive::layout::route_status(&q, &r.wire),
            ew_derive::layout::RouteStatus::None,
            "{what}"
        );
        assert!(!in_duct(&q), "{what}: the duct no longer counts it");
        drop(q);
        let (card, preview) = s.cabinet_route("902", false).unwrap().expect("a plan");
        assert!(card.gone > 0, "{what}: the card counts the leftover");
        let before = s.history().cursor();
        s.commit(preview).expect("Apply");
        assert_eq!(s.history().cursor(), before + 1, "{what}: one undo step");
        assert!(
            !s.query().table::<ew_schema::CommittedRoute>().contains(route),
            "{what}: Route removed the leftover"
        );
    }
}

/// A wire's every stretch selected (one row of the Connections table) reads as that wire (doc 12-3d §12.5): headed by
/// its number and its ends, its Length the routed length with the sentence that makes it under the row, its Way row with
/// the way told along its course; on 902 its way carries its chip and the device in the door it leaves for.
#[test]
fn a_wire_selected_with_its_every_stretch_reads_as_that_wire() {
    let s = common::sample();
    let q = s.query();
    let r = q
        .get::<ew_derive::WireRecordSet>(())
        .iter()
        .find(|r| r.number.as_deref() == Some("104.3"))
        .cloned()
        .expect("104.3");
    drop(q);
    assert!(
        r.wire.constituents.len() > 1,
        "104.3 has stretches of its own and a shared one"
    );
    let ids: Vec<Uuid> = r.wire.constituents.iter().map(|c| c.as_uuid()).collect();
    let sheet = s.property_sheet(&ids);
    assert_eq!(sheet.header.title, "104.3 · -104E1:X2 → -104A1-A1:M");
    let row = |key: &str| {
        sheet
            .sections
            .iter()
            .flat_map(|sec| &sec.rows)
            .find(|row| row.key == key)
            .cloned()
            .unwrap_or_else(|| panic!("no row {key}"))
    };
    let length = row("connection/derived.length");
    let length_value = ew_derive::WireLength::value(r.length).expect("a routed length");
    assert!(
        matches!(&length.value, ew_api::output::RowValue::One { json, .. } if json.as_i64() == Some(length_value.0)),
        "{length:?}"
    );
    assert!(
        length
            .note
            .as_ref()
            .map(ew_api::Text::english)
            .is_some_and(|n| n.starts_with("Routed: ") && n.contains("door loop")),
        "{:?}",
        length.note
    );
    // Its number is the wire's, not one per stretch (a shared stretch carries another wire's number).
    assert!(
        matches!(&row("connection/derived.number").value,
            ew_api::output::RowValue::One { text, .. } if text == "104.3"),
        "{:?}",
        row("connection/derived.number").value
    );
    let way = row("connection/derived.way");
    assert!(
        way.note
            .as_ref()
            .map(ew_api::Text::english)
            .is_some_and(|n| n.starts_with("From -104E1:X2, across the hinge onto the plate, into duct 1")),
        "{:?}",
        way.note
    );
    let shown = s.ways_at("902", &ids);
    assert!(
        shown.iter().any(|w| w
            .chip
            .as_ref()
            .is_some_and(|(_, n, l)| n == "104.3" && *l == Some(length_value))
            && w.door.as_ref().is_some_and(|(_, tag)| tag == "-104E1")),
        "{shown:?}"
    );
}

/// A way whose end's pin is gone since Route laid it (a contact changed from NO to NC gives the wire another function's
/// pin) names that end by the pin the wire ends at now in its Way row, never by nothing ("From , across the hinge").
#[test]
fn a_way_whose_pin_is_gone_names_the_pin_the_wire_ends_at() {
    let s = common::sample();
    let q = s.query();
    let r = q
        .get::<ew_derive::WireRecordSet>(())
        .iter()
        .find(|r| r.number.as_deref() == Some("104.3"))
        .cloned()
        .expect("104.3");
    drop(q);
    let (project, mut records, lib) = common::sample_records();
    let gone: ew_ids::Id<ew_schema::Function> = ew_ids::Id::from_uuid(Uuid::from_u128(0x9e0e));
    let way = records
        .iter_mut()
        .find_map(|rec| match rec {
            ew_schema::Record::CommittedRoute(w) if w.wire == r.wire.id => Some(w),
            _ => None,
        })
        .expect("104.3's stored way");
    way.ends[0].cp.0 = gone;
    let s = common::session_of(project, records, lib);
    let ids: Vec<Uuid> = r.wire.constituents.iter().map(|c| c.as_uuid()).collect();
    let sheet = s.property_sheet(&ids);
    let note = sheet
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .find(|row| row.key == "connection/derived.way")
        .and_then(|row| row.note.as_ref())
        .map(ew_api::Text::english);
    assert!(
        note.as_deref()
            .is_some_and(|n| n.starts_with("From -104E1:X2, across the hinge onto the plate")),
        "{note:?}"
    );
}

/// A device's pins stand on its primary part's placement whatever the placements' IDs, so a copy of the project lays
/// the same ways: -101Q1's door coupling handle, placed in the door, given an ID smaller than its switch's on the plate,
/// and the switch's function still takes the plate's placement, not the door's; so too when the handle's placement
/// names no part (a placement without a part comes after the one that names the primary part).
#[test]
fn a_device_s_pins_take_its_primary_part_s_placement_whatever_the_ids() {
    use ew_schema::{Placement, Record};
    let s = common::sample();
    let q = s.query();
    let q1 = q
        .devices()
        .iter()
        .find(|(d, _)| ew_derive::short_tag(&q, *d) == "-101Q1")
        .map(|(d, _)| d)
        .expect("-101Q1");
    let device = q.devices().get(q1).expect("-101Q1").clone();
    let primary = ew_derive::layout::primary_part(&q, &device)
        .expect("a primary part")
        .copy;
    let function = q.idx().functions_of_device(q1).next().expect("a function");
    drop(q);
    for without_part in [false, true] {
        let (project, mut records, lib) = common::sample_records();
        let mut moved = false;
        for r in &mut records {
            if let Record::Placement(p) = r
                && p.device == q1
                && p.function.is_none()
                && p.part.as_ref().is_some_and(|u| u.copy != primary)
            {
                p.id = ew_ids::Id::from_uuid(Uuid::from_u128(1));
                if without_part {
                    p.part = None;
                }
                moved = true;
            }
        }
        assert!(moved, "-101Q1's handle is placed");
        let s = common::session_of(project, records, lib);
        let q = s.query();
        let at = ew_derive::layout::placement_of_function(&q, function).expect("placed");
        let part = q
            .table::<Placement>()
            .get(at)
            .and_then(|p| p.part.as_ref())
            .map(|u| u.copy);
        assert_eq!(
            part,
            Some(primary),
            "the switch's placement (handle without a part: {without_part})"
        );
        assert!(
            !ew_derive::layout::in_door(&q, function),
            "not the handle's in the door"
        );
    }
}

/// A part added to the sample's routed main switch -101Q1 (its body on a rail, its handle in the door) moves none of
/// its pins: the ways Route laid for its wires still hold, and the added part's pins stand on the body's edges without
/// moving its own.
#[test]
fn a_part_added_to_a_routed_device_moves_none_of_its_pins() {
    let (project, records, lib) = common::sample_records();
    let mut s = common::session_of(project, records, lib);
    let switch = Uuid::parse_str("019b76da-a825-7000-8000-000000000025").expect("the switch's ID");
    let status_at_switch = |s: &Session| -> Vec<ew_derive::layout::RouteStatus> {
        let q = s.query();
        let mut out = Vec::new();
        for r in q.get::<ew_derive::WireRecordSet>(()).iter() {
            let at_switch = r.wire.ends.iter().any(|e| {
                q.functions()
                    .get(e.cp.function)
                    .is_some_and(|f| f.device.map(|d| d.as_uuid()) == Some(switch))
            });
            if at_switch {
                out.push(ew_derive::layout::route_status(&q, &r.wire));
            }
        }
        out
    };
    let before = status_at_switch(&s);
    assert!(
        !before.is_empty()
            && before
                .iter()
                .all(|r| matches!(r, ew_derive::layout::RouteStatus::Holds { .. })),
        "{before:?}"
    );
    // A part with functions of its own: the sample's relay part.
    let relay = {
        let q = s.query();
        q.parts()
            .iter()
            .filter(|(_, c)| c.item.function_template.len() > 1)
            .map(|(id, _)| id.as_uuid())
            .min()
            .expect("a part with a template")
    };
    run(
        &mut s,
        "part.assign",
        json!({"devices": [switch.to_string()], "part": relay.to_string()}),
    )
    .expect("Add part…");
    assert_eq!(status_at_switch(&s), before, "every way still holds");
}

/// A wire whose way is stored under a connection that is no longer its carrier (a project moved to another page before
/// the way followed its wire): Route lays it again, and its preview has one line for the wire, its new way. It named the
/// wire twice, the second time as unfinished. The card counts no way as gone.
#[test]
fn a_wire_laid_again_under_another_carrier_is_one_line_of_the_preview() {
    let (project, mut records, lib) = common::sample_records();
    // A wire of two connections or more with a way: the way named by the one that is not its carrier, 5 mm longer.
    let s = common::sample();
    let (number, carrier, other) = (s.query().get::<ew_derive::WireRecordSet>(()).iter())
        .find_map(|r| {
            let other = r.wire.own.iter().find(|c| **c != r.wire.id)?;
            let way: ew_ids::Id<ew_schema::CommittedRoute> = ew_ids::v5::route_id(r.wire.id);
            s.query().table::<ew_schema::CommittedRoute>().get(way)?;
            Some((r.number.clone()?, r.wire.id, *other))
        })
        .expect("a wire of two connections with a way");
    for r in &mut records {
        if let ew_schema::Record::CommittedRoute(r) = r
            && r.wire == carrier
        {
            (r.id, r.wire) = (ew_ids::v5::route_id(other), other);
            r.run = ew_units::Nm(r.run.0 + 5_000_000);
        }
    }
    let mut s = common::session_of(project, records, lib);
    let (card, preview) = s.cabinet_route("902", false).unwrap().expect("a plan");
    assert_eq!((card.gone, card.lengths.len()), (0, 1), "{:?}", card.gone_wires);
    let lines: Vec<String> = (s.preview_entities(&preview).iter())
        .filter_map(|e| e.words.as_ref().map(|w| w.english()))
        .collect();
    let [line] = &lines[..] else { panic!("{lines:?}") };
    assert!(
        line.starts_with(&format!("{number}: a way ")),
        "{number} / {line}"
    );
    assert!(line.contains("(was "), "{line}");
}

/// A wire every connection of which another wire shares (the middle wire of a four-arm chain junction) has no
/// connection of its own (`length_can_be_typed == false`): selected with all its constituents as in the Connections
/// table, its Length row is read-only (no Edit/Override/Reset action) and its note does not ask to enter a length.
#[test]
fn a_wire_without_own_connections_has_a_read_only_length_row() {
    use ew_api::output::RowAction;
    use ew_schema::{Connection, ConnectionKind, Endpoint, Junction, JunctionStyle, JunctionWiring, Record};
    let s = common::sample_without_ways();
    let q = s.query();
    let page = q.pages().iter().next().expect("a page").0;
    // Four distinct device CPs on cabinet devices that we wire into a fresh four-arm chain junction.
    let mut cps: Vec<Endpoint> = Vec::new();
    for e in (q.get::<ew_derive::WireRecordSet>(()).iter())
        .flat_map(|r| r.wire.ends)
        .filter(|e| e.kind == ew_derive::EndKind::Device)
    {
        let ep = Endpoint::Cp(e.cp.function, e.cp.idx);
        if !cps.contains(&ep) {
            cps.push(ep);
            if cps.len() == 4 {
                break;
            }
        }
    }
    assert_eq!(cps.len(), 4);
    drop(q);
    let (project, mut records, lib) = common::sample_records();
    // Clear existing connections and routes so the four-arm chain stands alone on those four CPs.
    records.retain(|r| {
        !matches!(
            r,
            Record::Connection(_) | Record::Junction(_) | Record::CommittedRoute(_) | Record::Bond(_)
        )
    });
    let jid = ew_ids::Id::<Junction>::from_uuid(Uuid::from_u128(0x9000_0001));
    let cids: Vec<ew_ids::Id<Connection>> = (1u128..=4)
        .map(|i| ew_ids::Id::<Connection>::from_uuid(Uuid::from_u128(0x9000_0010 + i)))
        .collect();
    records.push(Record::Junction(Junction {
        id: jid,
        v: 1,
        page,
        at: ew_units::Pt2::default(),
        wiring: Some(JunctionWiring::Chain),
        sequence: cids.clone(),
        style: JunctionStyle::Dot,
        source_ref: None,
        fitting: None,
        extra: Default::default(),
    }));
    for (cid, cp) in cids.into_iter().zip(cps) {
        records.push(Record::Connection(Connection {
            id: cid,
            v: 1,
            page: Some(page),
            a: cp,
            b: Endpoint::Junction(jid),
            kind: ConnectionKind::Wire,
            route: Vec::new(),
            overrides: Default::default(),
            number: Default::default(),
            source_ref: None,
            computed: false,
            extra: Default::default(),
        }));
    }
    let s = common::session_of(project, records, lib);
    let q = s.query();
    let shared = q
        .get::<ew_derive::WireRecordSet>(())
        .iter()
        .find(|r| !ew_derive::text::length_can_be_typed(r))
        .cloned()
        .expect("the middle wire of the four-arm chain has no own connection");
    drop(q);
    let ids: Vec<Uuid> = shared.wire.constituents.iter().map(|c| c.as_uuid()).collect();
    let sheet = s.property_sheet(&ids);
    let length = sheet
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .find(|r| r.key == "connection/derived.length")
        .expect("a Length row");
    assert!(
        !length
            .actions
            .iter()
            .any(|a| matches!(a, RowAction::Edit | RowAction::Override | RowAction::Reset)),
        "expected read-only Length row for wire with empty own(): {length:?}"
    );
    assert!(!length.route.is_editable(), "{length:?}");
    let note = length
        .note
        .as_ref()
        .map(ew_api::Text::english)
        .unwrap_or_default();
    assert!(!note.to_ascii_lowercase().contains("enter"), "{note}");
}

/// A pin whose way to its duct is blocked by another device's footprint lands in `card.without` with
/// `reason_key() == Some("blocked")` and names the blocking device in both English and Dutch.
#[test]
fn a_blocked_pin_reports_the_blocked_reason_on_routes_card() {
    use ew_schema::Record;
    let s = common::sample();
    let q = s.query();
    let w101_8 = q
        .get::<ew_derive::WireRecordSet>(())
        .iter()
        .find(|r| r.number.as_deref() == Some("101.8"))
        .cloned()
        .expect("101.8");
    // Find -101Q1's end of 101.8 and its pin spot on the mounting plate.
    let (q1_dev, q1_cp) = w101_8
        .wire
        .ends
        .iter()
        .find_map(|e| {
            let d = q.functions().get(e.cp.function)?.device?;
            (ew_derive::short_tag(&q, d) == "-101Q1").then_some((d, (e.cp.function, e.cp.idx)))
        })
        .expect("-101Q1 end of 101.8");
    let (plate, footprint, spot) = q
        .idx()
        .placements_of_device(q1_dev)
        .find_map(|pl| {
            let spots = q.get::<ew_derive::layout::PinSpots>(pl);
            let spots = spots.as_ref().as_ref()?;
            let s = spots.spot(q1_cp)?.clone();
            Some((spots.surface, spots.footprint, s))
        })
        .expect("-101Q1 pin spot on the plate");
    let cab = serde_json::to_value(&q.devices().get(q1_dev).expect("-101Q1").structure).expect("structure");
    drop(q);
    let (project, mut records, lib) = common::sample_records();
    records.retain(|r| !matches!(r, Record::CommittedRoute(_)));
    // Place unparted 20 × 20 mm devices on both sides of the pin along its axis so neither its straight entry nor a
    // back-across-the-front entry can reach a duct without crossing another device.
    let sides = [
        (
            0x9000_0b01u128,
            0x9000_0b02u128,
            98u32,
            footprint.min().y.0 - 15_000_000,
        ),
        (
            0x9000_0b03u128,
            0x9000_0b04u128,
            99u32,
            footprint.max().y.0 + 15_000_000,
        ),
    ];
    for (dev_n, pl_n, counter, by) in sides {
        let blocker = Uuid::from_u128(dev_n).to_string();
        let blocker_pl = Uuid::from_u128(pl_n).to_string();
        records.push(
            serde_json::from_value::<Record>(json!({
                "$k": "device",
                "id": blocker,
                "tag": {"letter": "B", "counter": counter},
                "structure": cab,
            }))
            .expect("blocker device"),
        );
        records.push(
            serde_json::from_value::<Record>(json!({
                "$k": "placement",
                "id": blocker_pl,
                "device": blocker,
                "carrier": {"surface": plate.to_string()},
                "pose": {"t": [spot.at.x.0, by, 0], "q": [1_000_000_000, 0, 0, 0]},
            }))
            .expect("blocker placement"),
        );
    }
    let mut s = common::session_of(project, records, lib);
    let card = s.cabinet_route("902", false).unwrap().expect("a plan").0;
    let row = card
        .without
        .iter()
        .find(|w| w.number == "101.8")
        .unwrap_or_else(|| panic!("101.8 not in card.without: {:?}", card.without));
    assert_eq!(row.reason_key(), Some("blocked"), "{row:?}");
    let (_, reason) = row.reason.as_ref().expect("a reason");
    let en = reason.english();
    assert!(
        en.starts_with("another device stands between -101Q1:")
            && en.ends_with(" and the duct. Move that device or the duct, or enter the length."),
        "{en}"
    );
    let nl = ew_derive::catalogue().text_or_english(reason, "nl-NL");
    assert!(
        nl.starts_with("tussen -101Q1:")
            && nl.ends_with(
                " en de kabelgoot zit een ander apparaat. Verplaats dat apparaat of de kabelgoot, of voer de lengte in."
            ),
        "{nl}"
    );
}

/// Removing the old stored way of a typed wire Route finds no way for touches only wires Route tried in that cabinet:
/// routing a selection that omits the wire leaves its old way alone, routing another cabinet leaves it alone, and Undo
/// of Route brings the removed old way and EW-LAY-011 back.
#[test]
fn removing_old_typed_ways_respects_selection_cabinet_and_undo() {
    let mut s = common::sample();
    let space = s.cabinet_of_folio("902").expect("+CAB");
    let w = wire(&s, "101.8");
    let other = wire(&s, "101.1");
    let route_id = ew_ids::v5::route_id::<_, ew_schema::CommittedRoute>(
        ew_ids::Id::<ew_schema::Connection>::from_uuid(w),
    );
    let stored = |s: &Session| {
        s.query()
            .table::<ew_schema::CommittedRoute>()
            .get(route_id)
            .cloned()
    };
    let before = stored(&s).expect("101.8 has a stored way");
    let f1_pl = {
        let q = s.query();
        let f1 = tagged(&s, "-103F1");
        q.idx().placements_of_device(f1).next().expect("-103F1 placed")
    };
    // Give 101.8 a typed length and take -103F1 off the plate so 101.8's old way is stale and Route finds none.
    run(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [w.to_string()], "path": "overrides.length", "value": 600_000_000}),
    )
    .expect("typed");
    run(&mut s, "layout.remove", json!({"placement": f1_pl.as_uuid()})).expect("unplaced -103F1");
    assert!(names(&s, "EW-LAY-011", w));
    assert_eq!(stored(&s), Some(before.clone()));

    // 1. Routing a selection that excludes 101.8 leaves 101.8's old way untouched.
    run(
        &mut s,
        "layout.route",
        json!({"space": space, "wires": [other.to_string()]}),
    )
    .expect("route another wire");
    assert_eq!(
        stored(&s),
        Some(before.clone()),
        "outside selection keeps its old way"
    );

    // 2. Routing another cabinet (+FLD) leaves +CAB's stale typed wire untouched.
    let field = {
        let q = s.query();
        q.structure_nodes()
            .iter()
            .find(|(_, n)| n.code.as_str() == "FLD")
            .map(|(id, _)| id.as_uuid())
            .expect("+FLD")
    };
    run(&mut s, "layout.space.create", json!({"location": field})).expect("second cabinet");
    let other_space = {
        let q = s.query();
        q.table::<ew_schema::LayoutSpace>()
            .iter()
            .find(|(id, _)| id.as_uuid() != space)
            .map(|(id, _)| id.as_uuid())
            .expect("the second space")
    };
    run(&mut s, "layout.route", json!({"space": other_space})).expect("route other cabinet");
    assert_eq!(
        stored(&s),
        Some(before.clone()),
        "routing another cabinet keeps +CAB's old way"
    );

    // 3. Routing +CAB removes 101.8's old way, and Undo restores the exact record and EW-LAY-011.
    run(&mut s, "layout.route", json!({"space": space})).expect("route +CAB");
    assert!(stored(&s).is_none(), "old way removed");
    assert!(!names(&s, "EW-LAY-011", w), "EW-LAY-011 quiet");
    s.undo(&ew_api::Origin::Gui).expect("Undo Route");
    assert_eq!(stored(&s), Some(before), "Undo restores the exact old way");
    assert!(names(&s, "EW-LAY-011", w), "EW-LAY-011 returns on Undo");
}
