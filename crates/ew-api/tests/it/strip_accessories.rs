// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A strip's accessories (doc 12 §3.4, doc 16 §5.2): its end brackets chosen on their rows, whatever stores the choice;
//! an end bracket added by hand before 0.4.5; and the four pieces a person adds at a terminal.
//!
//! - `a_bracket_chosen_on_a_declared_or_an_undeclared_strip_counts_alike`: a choice where the terminals declare a
//!   bracket, an entry where they do not; the parts list, the assembly list and the legend count it as the rail gives.
//! - `an_older_hand_added_bracket_decides_the_part_and_has_no_row`: the entry 0.4.0's Add accessory wrote.
//! - `each_piece_added_after_terminal_3_stands_there_widens_the_strip_and_counts_once`.

use crate::common::{self, run_cmd};

use ew_api::Session;
use ew_api::output::{NavKind, NavRole, StripEdit};
use ew_derive::{BomMode, BomRows};
use ew_ids::{Id, Uuid};
use ew_schema::Device;
use serde_json::json;

fn strip(s: &Session, tag: &str) -> Uuid {
    s.resolve_reference(&format!("tag:{tag}")).expect("the strip")
}

/// The held copy numbered `number`.
fn copy_numbered(s: &Session, number: &str) -> Uuid {
    s.query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("no copy {number}"))
}

/// The quantities of part copy `part` in the parts list and the assembly list, and summed over every legend.
fn counts(s: &Session, part: Uuid) -> (f64, f64, f64) {
    let q = s.query();
    let bom = |mode| -> f64 {
        q.get::<BomRows>(mode)
            .iter()
            .filter(|r| r.key.part.as_uuid() == part)
            .map(|r| r.qty.to_string().parse::<f64>().expect("a number"))
            .sum()
    };
    let mut legend = 0.0;
    for (surface, _) in q.table::<ew_schema::MountingSurface>().iter() {
        for r in ew_derive::layout::layout_legend(&q, surface) {
            let row_part = match &r.item {
                ew_derive::layout::LegendItem::Accessory(p) => Some(p.copy.as_uuid()),
                ew_derive::layout::LegendItem::Placement(_) => r.part.as_ref().map(|p| p.copy.as_uuid()),
                _ => None,
            };
            if row_part == Some(part) {
                legend += r
                    .qty
                    .map_or(0.0, |d| d.to_string().parse::<f64>().expect("a number"));
            }
        }
    }
    (bom(BomMode::Component), bom(BomMode::Assembly), legend)
}

/// The end brackets the rail gives strip `strip` (k + 1 a run, shared at a joint).
fn brackets(s: &Session, strip: Uuid) -> usize {
    ew_derive::bracket_count(&s.query(), Id::from_uuid(strip))
}

/// The terminals of `strip`.
fn terminals(s: &Session, strip: Uuid) -> Vec<String> {
    let q = s.query();
    q.devices()
        .iter()
        .filter(|(_, d)| {
            d.aspects
                .terminal
                .as_ref()
                .is_some_and(|t| t.strip.as_uuid() == strip)
        })
        .map(|(id, _)| id.as_uuid().to_string())
        .collect()
}

/// Gives every terminal of `strip` a terminal part of one's own that declares no accessory.
fn undeclared(s: &mut Session, strip: Uuid) {
    let mut d = s
        .start_sheet(ew_api::parts::start_named("terminal").expect("a start"))
        .expect("a sheet");
    d.to_library = false;
    for (f, v) in [("manufacturer", "Example"), ("part_number", "OWN-TB-1")] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    let made = s.new_part_command(&d).expect("saved");
    let preview = s.preview(&made.command).expect("a preview");
    s.commit(preview).expect("the part is held");
    let copy = copy_numbered(s, "OWN-TB-1");
    let targets = terminals(s, strip);
    run_cmd(
        s,
        "fields.set",
        json!({"kind": "device", "targets": targets, "path": "parts",
            "value": [{"part": {"copy": copy}, "qty": "1"}]}),
    );
}

fn device(s: &Session, strip: Uuid) -> Device {
    Device::clone(s.query().devices().get(Id::from_uuid(strip)).expect("the strip"))
}

/// The texts of the rows of `strip` in the strips table: (key, label, its cells joined).
fn rows(s: &Session, tag: &str) -> Vec<(String, String, String)> {
    let t = s.navigator_table(NavKind::Strips);
    let parent = t
        .nodes
        .iter()
        .position(|n| n.role == NavRole::Strip && n.label == tag)
        .expect("the strip row");
    t.nodes
        .iter()
        .filter(|n| n.parent == Some(u32::try_from(parent).unwrap()))
        .map(|n| (n.key.clone(), n.label.clone(), n.cells.join("|")))
        .collect()
}

/// Rule 1: TBD chosen on -X1021's End bracket row writes a choice of the declared bracket where its terminals declare
/// one, and the strip's bracket entry where they declare none; either way the parts list, the assembly list and the
/// legend count TBD as often as the rail gives the strip brackets.
#[test]
fn a_bracket_chosen_on_a_declared_or_an_undeclared_strip_counts_alike() {
    for declared in [true, false] {
        let mut s = common::sample();
        common::import_test_parts(&mut s);
        let x = strip(&s, "-X1021");
        if !declared {
            undeclared(&mut s, x);
        }
        let q = s.query();
        let of = ew_derive::declared_bracket(&q, &device(&s, x)).map(|d| d.of.as_uuid());
        drop(q);
        assert_eq!(of.is_some(), declared, "declared: {declared}");
        let tbd = common::part_copy(&s, "TBD end bracket");
        assert_eq!(counts(&s, tbd), (0.0, 0.0, 0.0), "TBD is no one's yet");
        let cmd = s
            .strip_edit(&StripEdit::Choice {
                strip: x,
                of: of.unwrap_or_default(),
                part: Some(format!("id:{tbd}")),
            })
            .expect("a choice");
        let path = if declared {
            "accessory_choices"
        } else {
            "strip.accessories"
        };
        assert!(
            cmd.params.to_string().contains(path),
            "{declared}: {}",
            cmd.params
        );
        s.execute(&cmd).expect("the choice commits");
        let k = brackets(&s, x) as f64;
        assert!(k >= 2.0, "{declared}: {k}");
        let (parts, assembly, legend) = counts(&s, tbd);
        assert_eq!((parts, assembly), (k, k), "declared: {declared}");
        assert_eq!(legend, k, "declared: {declared}: the strip is placed on 902");
        // The two End bracket rows read TBD, chosen for the strip.
        let chosen: Vec<_> = rows(&s, "-X1021")
            .into_iter()
            .filter(|(_, label, cells)| label == "End bracket" && cells.contains("chosen for -X1021"))
            .collect();
        assert_eq!(chosen.len(), 2, "declared: {declared}: {chosen:?}");
        // The parts list's Counted from says so too: it said "with EW-GEN-TRM-1" for the part the terminals declare.
        let csv = ew_api::output::row_export(
            &s.query(),
            &ew_api::output::RowExport::Kind("parts_summary".to_owned()),
            None,
        )
        .expect("the parts list")
        .csv;
        let row = (csv.lines())
            .find(|l| l.starts_with("data,") && l.contains(",TBD,") && l.contains("-X1021"))
            .unwrap_or_else(|| panic!("TBD's row: {csv}"));
        assert!(
            row.contains("chosen for +CAB-X1021, per rail group: 1 strip + 1 group"),
            "declared: {declared}: {row}"
        );
    }
}

/// An end bracket a person added by hand before 0.4.5, on a strip whose terminals declare one (the entry 0.4.0's Add
/// accessory wrote, `fields.set` of `strip.accessories`): the entry decides the bracket part (step 4 above step 3) and
/// the two End bracket rows show it; it has no row of its own.
#[test]
fn an_older_hand_added_bracket_decides_the_part_and_has_no_row() {
    let mut s = common::sample();
    common::import_test_parts(&mut s);
    let x = strip(&s, "-X1021");
    let tbd = common::part_copy(&s, "TBD end bracket");
    assert!(
        ew_derive::declared_bracket(&s.query(), &device(&s, x)).is_some(),
        "the sample's terminals declare their bracket"
    );
    run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [x.to_string()], "path": "strip.accessories",
            "value": [{"after_seq": 0, "kind": "end_clamp", "part": {"copy": tbd}}]}),
    );
    let q = s.query();
    let bracket = ew_derive::strip_bracket(&q, &device(&s, x)).expect("a bracket");
    assert_eq!(bracket.part.copy.as_uuid(), tbd);
    assert!(
        matches!(bracket.from, ew_derive::BracketFrom::StripAccessory(_)),
        "{:?}",
        bracket.from
    );
    drop(q);
    let k = brackets(&s, x) as f64;
    assert_eq!(counts(&s, tbd).0, k, "counted as the rail gives");
    let rows = rows(&s, "-X1021");
    assert!(
        !rows.iter().any(|(key, _, _)| key.contains("/accessory:")),
        "no row of its own: {rows:?}"
    );
    let shown = rows
        .iter()
        .filter(|(_, label, cells)| label == "End bracket" && cells.contains("TBD"))
        .count();
    assert_eq!(shown, 2, "{rows:?}");
}

/// Rule 3: each of the four pieces added after terminal 3 of -X1021 (a part of one's own that says it is that kind)
/// stands after it (Pos 3.1), makes the strip as much longer as the piece is wide, so -X1031 right after it on the
/// test rail is pushed by that much, and is counted once more in the parts list, the assembly list and the legend.
#[test]
fn each_piece_added_after_terminal_3_stands_there_widens_the_strip_and_counts_once() {
    let mut widths = Vec::new();
    for (kind, word) in [
        ("end_plate", "End plate"),
        ("partition", "Partition plate"),
        ("cover", "Cover"),
        ("marker", "Marker carrier"),
    ] {
        let (mut s, _) = common::strips_on_a_test_rail();
        let x = strip(&s, "-X1021");
        let plate = own_accessory(&mut s, &format!("OWN-{kind}"), kind);
        let next = |s: &Session| {
            let q = s.query();
            let p = common::placement_of(s, "-X1031");
            q.table::<ew_schema::Placement>().get(p).expect("placed").pose.t[0].0
        };
        let (before, at) = (counts(&s, plate), next(&s));
        let cmd = s
            .strip_edit(&StripEdit::AddAccessory {
                strip: x,
                after_seq: 3,
                kind: kind.into(),
                part: Some(format!("id:{plate}")),
            })
            .expect("compiles");
        s.execute(&cmd).expect("commits");
        let rows = rows(&s, "-X1021");
        let i = rows
            .iter()
            .position(|(_, label, _)| label == word)
            .unwrap_or_else(|| panic!("{kind}: {rows:?}"));
        assert!(rows[i].2.starts_with("-X1021|3.1|"), "{kind}: {:?}", rows[i]);
        assert!(
            rows[i - 1].0.contains("/terminal:") && rows[i - 1].2.starts_with("-X1021|3|"),
            "{kind}: {rows:?}"
        );
        let after = counts(&s, plate);
        assert_eq!(
            (after.0 - before.0, after.1 - before.1, after.2 - before.2),
            (1.0, 1.0, 1.0),
            "{kind}: counted once"
        );
        widths.push(next(&s) - at);
    }
    assert!(widths[0] > 0, "the next strip is pushed: {widths:?}");
    assert!(
        widths.iter().all(|w| *w == widths[0]),
        "by the piece's width: {widths:?}"
    );
}

/// A person's own end bracket part of 8 mm (Parts › End bracket or accessory), chosen on -X1021's End bracket rows in
/// place of the 10 mm one its terminals declare: the strip's bracket is 8 mm wide, and each bracket the layout draws for
/// it is 8 mm long on its rail.
#[test]
fn an_own_end_bracket_of_8_mm_draws_8_mm_on_the_layout() {
    let mut s = common::sample();
    let mut d = s
        .start_sheet(ew_api::parts::start_named("accessory").expect("a start"))
        .expect("a sheet");
    d.to_library = false;
    for (f, v) in [
        ("kind", "end_bracket"),
        ("manufacturer", "Example"),
        ("part_number", "OWN-EB-8"),
        ("mech.width", "8"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    let made = s.new_part_command(&d).expect("saved");
    let preview = s.preview(&made.command).expect("a preview");
    s.commit(preview).expect("the part is held");
    let x = strip(&s, "-X1021");
    // The lengths of the brackets the layout draws for the strip, on its rail.
    let drawn = |s: &Session| -> Vec<i128> {
        let q = s.query();
        let rail = (q.table::<ew_schema::Placement>().iter())
            .find(|(_, p)| p.device.as_uuid() == x)
            .and_then(|(_, p)| match p.carrier {
                ew_schema::CarrierRef::Carrier(c) => Some(c),
                _ => None,
            })
            .expect("-X1021 on a rail");
        let occupancy = q.get::<ew_derive::layout::RailOccupancy>(rail);
        let items = ew_derive::layout::rail_items(&q, rail);
        (ew_derive::layout::brackets(&items).into_iter())
            .filter(|b| occupancy.get(b.item).is_some_and(|o| o.device.as_uuid() == x))
            .map(|b| b.s1 - b.s0)
            .collect()
    };
    let mm = |n: i128| n * 1_000_000;
    let before = drawn(&s);
    assert!(
        !before.is_empty() && before.iter().all(|w| *w == mm(10)),
        "{before:?}"
    );
    let of = ew_derive::declared_bracket(&s.query(), &device(&s, x))
        .expect("declared")
        .of
        .as_uuid();
    let cmd = s
        .strip_edit(&StripEdit::Choice {
            strip: x,
            of,
            part: Some("OWN-EB-8".to_owned()),
        })
        .expect("a choice");
    run_cmd(&mut s, &cmd.name, cmd.params.clone());
    let bracket = ew_derive::strip_bracket(&s.query(), &device(&s, x)).expect("a bracket");
    assert_eq!(bracket.width, mm(8));
    assert_eq!(drawn(&s), vec![mm(8); before.len()]);
}

/// Makes an accessory part of one's own in the project (Parts › End bracket or accessory), numbered `number`, 2.2 mm
/// wide as an end plate, saying it is the strip accessory `kind` (empty: not said); its copy.
fn own_accessory(s: &mut Session, number: &str, kind: &str) -> Uuid {
    let mut d = s
        .start_sheet(ew_api::parts::start_named("accessory").expect("a start"))
        .expect("a sheet");
    d.to_library = false;
    for (f, v) in [
        ("kind", "accessory"),
        ("manufacturer", "Example"),
        ("part_number", number),
        ("accessory_kind", kind),
        ("mech.width", "2.2"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    let made = s.new_part_command(&d).expect("saved");
    let preview = s.preview(&made.command).expect("a preview");
    s.commit(preview).expect("the part is held");
    copy_numbered(s, number)
}

/// What the held copy `part` says it is.
fn said_kind(s: &Session, part: Uuid) -> Option<ew_schema::AccessoryKind> {
    let q = s.query();
    let copy = q.parts().get(Id::from_uuid(part)).expect("held");
    copy.item.accessory_kind.clone()
}

/// Add accessory's Part for an end plate (doc 16 §5.2): the person's own end plate first and the default, the
/// starter's end plate after it, then the accessory part that says no kind (never the default), and never the own
/// cover. For a cover the own cover comes first and the end plate is not offered; Replace part…'s dialog keeps the same
/// rule.
#[test]
fn add_accessory_offers_the_kind_own_first_then_the_starter_then_the_unsaid() {
    let mut s = common::sample();
    let plate = own_accessory(&mut s, "OWN-EP-1", "end_plate");
    let unsaid = own_accessory(&mut s, "OWN-ACC-1", "");
    let cover = own_accessory(&mut s, "OWN-COV-1", "cover");
    let starter = copy_numbered(&s, "EW-GEN-EP-1");
    assert_eq!(said_kind(&s, plate), Some(ew_schema::AccessoryKind::EndPlate));
    assert_eq!(said_kind(&s, unsaid), None);
    let at = |choices: &[ew_api::output::AccessoryPartChoice], part: Uuid| {
        choices.iter().position(|c| c.value == format!("id:{part}"))
    };
    let plates = s.accessory_part_choices("end_plate");
    let (own_at, starter_at, unsaid_at) = (at(&plates, plate), at(&plates, starter), at(&plates, unsaid));
    assert_eq!(own_at, Some(0), "{plates:?}");
    let (starter_at, unsaid_at) = (starter_at.expect("the starter's"), unsaid_at.expect("the unsaid"));
    assert!(
        plates[starter_at].said && !plates[unsaid_at].said && starter_at < unsaid_at,
        "{plates:?}"
    );
    assert!(
        plates.iter().skip_while(|c| c.said).all(|c| !c.said),
        "{plates:?}"
    );
    assert_eq!(
        at(&plates, cover),
        None,
        "a cover is never offered for an end plate"
    );
    let covers = s.accessory_part_choices("cover");
    assert_eq!(at(&covers, cover), Some(0), "{covers:?}");
    assert!(at(&covers, unsaid).is_some_and(|i| !covers[i].said));
    assert_eq!((at(&covers, plate), at(&covers, starter)), (None, None));
    // The default is the own end plate.
    let x = strip(&s, "-X1021");
    let add = |kind: &str, part: Option<String>| StripEdit::AddAccessory {
        strip: x,
        after_seq: 3,
        kind: kind.into(),
        part,
    };
    let cmd = s.strip_edit(&add("end_plate", None)).expect("a default");
    let parts: Vec<&serde_json::Value> = (cmd.params["value"].as_array().expect("the accessories").iter())
        .filter(|a| a["after_seq"] == json!(3))
        .map(|a| &a["part"]["copy"])
        .collect();
    assert_eq!(parts, [&json!(plate)]);
    // Replace part… on a cover row: the same rule in the part dialog.
    let offers = s.part_offers(&ew_api::PartOfferQuery {
        view: ew_api::OfferView::Project,
        kinds: vec!["accessory".into()],
        accessory: Some("cover".into()),
        ..ew_api::PartOfferQuery::default()
    });
    let offered: Vec<(String, bool)> = offers.iter().map(|o| (o.part_number.clone(), o.unsaid)).collect();
    assert_eq!(
        offered.first(),
        Some(&("OWN-COV-1".to_owned(), false)),
        "{offered:?}"
    );
    assert!(offered.contains(&("OWN-ACC-1".to_owned(), true)), "{offered:?}");
    assert!(
        !offered.iter().any(|(n, _)| n == "OWN-EP-1" || n == "EW-GEN-EP-1"),
        "{offered:?}"
    );
}

/// With no part that says it is a partition plate, Add accessory has no default: `strip.add_accessory` without a part
/// is refused in words that never deny the accessory parts Parts holds (en-GB and nl-NL), and the accessory part that
/// says no kind is offered under Kind not given; choosing it takes it and writes no kind into it.
#[test]
fn add_accessory_with_no_part_of_the_kind_asks_for_one() {
    let mut s = common::sample();
    let unsaid = own_accessory(&mut s, "OWN-ACC-1", "");
    let choices = s.accessory_part_choices("partition");
    assert!(
        !choices.is_empty() && choices.iter().all(|c| !c.said),
        "{choices:?}"
    );
    let x = strip(&s, "-X1021");
    let add = |part: Option<String>| StripEdit::AddAccessory {
        strip: x,
        after_seq: 3,
        kind: "partition".into(),
        part,
    };
    let Err(ew_api::output::StripEditError::Invalid(text)) = s.strip_edit(&add(None)) else {
        panic!("refused in words")
    };
    assert_eq!(
        text.english(),
        "No part in Parts is marked as a partition plate. Specify a part, or set the Accessory kind of a part in Parts."
    );
    assert_eq!(
        ew_api::catalogue().text_or_english(&text, "nl-NL"),
        "Geen artikel in Artikelen is als scheidingsplaat aangemerkt. Geef een artikel op, of stel de Soort toebehoren van een artikel in bij Artikelen."
    );
    assert_eq!(
        ew_api::output::accessory_none_text("partition", true, false),
        text
    );
    let cmd = s
        .strip_edit(&add(Some(format!("id:{unsaid}"))))
        .expect("the unsaid part is chosen");
    run_cmd(&mut s, &cmd.name, cmd.params.clone());
    assert_eq!(counts(&s, unsaid).0, 1.0);
    assert_eq!(said_kind(&s, unsaid), None);
}

/// The library document `doc` edited by `edit` as JSON, with the hash of its item as edited.
fn edited(doc: &ew_schema::LibDocument, edit: impl FnOnce(&mut serde_json::Value)) -> ew_schema::LibDocument {
    let mut v = serde_json::to_value(doc).expect("JSON");
    edit(&mut v);
    let parsed = ew_schema::LibDocument::from_value(v.clone()).expect("a part document");
    let hash = ew_format::library_copy_hash(&parsed).expect("a hash");
    v["sha256"] = json!(ew_schema::Sha256(hash).to_string());
    ew_schema::LibDocument::from_value(v).expect("a part document")
}

/// The sample's records as 0.4.5's first candidate saved them, before `Part.accessory_kind`: its copy of the starter's
/// end plate EW-GEN-EP-1 at 0.1.1 says no kind; with it a copy OLD-EP-9 of an end plate of the starter parts' library
/// whose item no library holds. The project record, the records, the copies, and the two copies' IDs.
fn saved_before_the_member() -> (
    ew_schema::Project,
    Vec<ew_schema::Record>,
    Vec<ew_schema::LibDocument>,
    (Uuid, Uuid),
) {
    let (project, records, mut lib) = common::sample_records();
    let at = (lib.iter())
        .position(
            |d| matches!(d, ew_schema::LibDocument::Part(c) if c.item.part_number.as_str() == "EW-GEN-EP-1"),
        )
        .expect("the sample holds the end plate");
    lib[at] = edited(&lib[at], |v| {
        v.as_object_mut().expect("an object").remove("accessory_kind");
        v["version"] = json!("0.1.1");
    });
    let ew_schema::LibDocument::Part(plate) = &lib[at] else {
        panic!("a part")
    };
    let library = plate.library_id.as_uuid();
    let item = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0e09);
    let copy: Id<ew_schema::Part> = ew_ids::v5::lib_copy_id(library, item);
    let unknown = edited(&lib[at], |v| {
        v["id"] = json!(copy.to_string());
        v["item_id"] = json!(item.to_string());
        v["part_number"] = json!("OLD-EP-9");
        v["meta"]["key"] = json!("OLD-EP-9");
    });
    let ids = (plate.id.as_uuid(), copy.as_uuid());
    lib.push(unknown);
    (project, records, lib, ids)
}

/// A project saved before `Part.accessory_kind` opens (the step on open): its copy of the starter's end plate takes
/// the kind its library item says, its hash following its item, and Add accessory of an end plate takes it by itself as
/// 0.4.5's first candidate did, the form's first; the copy whose item no library holds stays unsaid, offered under Kind
/// not said. What the step changes is that copy alone, which the next save writes; a second open changes nothing.
#[test]
fn a_project_saved_before_the_member_gives_its_starter_end_plate_its_kind() {
    let (project, records, lib, (plate, unknown)) = saved_before_the_member();
    let before =
        ew_model::Model::from_records(project.clone(), records.clone(), lib.clone()).expect("the records");
    let s = common::session_of(project, records, lib);
    let item_kind = |library: Uuid, item: Uuid| match s.libraries().resolve(&ew_schema::LibRef {
        library: Id::from_uuid(library),
        item: Id::from_uuid(item),
        version_req: "*".to_owned(),
        extra: ew_schema::Extra::new(),
    }) {
        Ok(ew_schema::LibDocument::Part(p)) => p.item.accessory_kind,
        _ => None,
    };
    let keys = ew_commands::normalise::steps_on_open(before, &item_kind, &|_| None).1;
    let named: Vec<bool> = (keys.iter())
        .map(|k| format!("{k:?}").contains(&plate.to_string()))
        .collect();
    assert_eq!(named, [true], "the end plate's copy alone: {keys:?}");
    assert_eq!(said_kind(&s, plate), Some(ew_schema::AccessoryKind::EndPlate));
    assert_eq!(said_kind(&s, unknown), None, "no library holds its item");
    let q = s.query();
    let copy = q.parts().get(Id::from_uuid(plate)).expect("held");
    assert_eq!(copy.version.as_str(), "0.1.1", "nothing else of it changes");
    let doc = ew_schema::LibDocument::Part((**copy).clone());
    assert_eq!(
        ew_format::library_copy_hash(&doc).map(ew_schema::Sha256),
        Some(copy.sha256)
    );
    let choices = s.accessory_part_choices("end_plate");
    assert_eq!(
        choices.first().map(|c| (c.value.clone(), c.said)),
        Some((format!("id:{plate}"), true))
    );
    assert!(
        choices
            .iter()
            .any(|c| c.value == format!("id:{unknown}") && !c.said),
        "{choices:?}"
    );
    let x = strip(&s, "-X1021");
    let cmd = s
        .strip_edit(&StripEdit::AddAccessory {
            strip: x,
            after_seq: 3,
            kind: "end_plate".into(),
            part: None,
        })
        .expect("a default");
    assert_eq!(cmd.params["value"][0]["part"]["copy"], json!(plate));
    let again = ew_commands::normalise::steps_on_open(s.world().model.clone(), &item_kind, &|_| None).1;
    assert!(again.is_empty(), "a second open changes nothing: {again:?}");
}

/// A part named outright for an accessory that says another kind is refused, the chooser's rule (en-GB and nl-NL): a
/// cover named for an end plate by `strip.add_accessory`, and typed into an end plate row's Part cell; a part that says
/// no kind named outright is taken.
#[test]
fn a_named_part_that_says_another_kind_is_refused() {
    let mut s = common::sample();
    own_accessory(&mut s, "RV-CV-2", "cover");
    let unsaid = own_accessory(&mut s, "OWN-ACC-1", "");
    let x = strip(&s, "-X1021");
    let add = |part: &str| StripEdit::AddAccessory {
        strip: x,
        after_seq: 3,
        kind: "end_plate".into(),
        part: Some(part.to_owned()),
    };
    let refused = |e: Result<ew_api::AnyCommand, ew_api::output::StripEditError>| match e {
        Err(ew_api::output::StripEditError::Invalid(text)) => text,
        other => panic!("refused in words: {other:?}"),
    };
    let text = refused(s.strip_edit(&add("RV-CV-2")));
    assert_eq!(text.english(), "RV-CV-2 is a cover, not an end plate.");
    assert_eq!(
        ew_api::catalogue().text_or_english(&text, "nl-NL"),
        "RV-CV-2 is een afdekking, niet een eindplaat."
    );
    let cmd = s.strip_edit(&add("OWN-ACC-1")).expect("an unsaid part is taken");
    assert_eq!(cmd.params["value"][0]["part"]["copy"], json!(unsaid));
    let cmd = s.strip_edit(&add("EW-GEN-EP-1")).expect("an end plate");
    run_cmd(&mut s, &cmd.name, cmd.params.clone());
    let cell = s.strip_edit(&StripEdit::AccessoryPart {
        strip: x,
        index: 0,
        part: "RV-CV-2".to_owned(),
    });
    assert_eq!(refused(cell).english(), "RV-CV-2 is a cover, not an end plate.");
}
