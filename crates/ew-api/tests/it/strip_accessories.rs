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

/// Rule 3: each of the four pieces added after terminal 3 of -X1021 stands after it (Pos 3.1), makes the strip as
/// much longer as the piece is wide, so -X1031 right after it on the test rail is pushed by that much, and is counted
/// once more in the parts list, the assembly list and the legend.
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
        let plate = copy_numbered(&s, "EW-GEN-EP-1");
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
            .filter(|b| {
                occupancy.get(b.item).is_some_and(|o| o.device.as_uuid() == x)
            })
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
