// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keep in my parts moves all that names the part (doc 07 §5.8): on a second computer that has none of the project's
//! libraries, a part only in the project is kept, and what a strip leaves off or chose otherwise, what a cabinet and
//! another part name and what is placed stay as they were. The parts list, the strip and My parts are read after each.

use crate::common::{cursor, done, grid_point, strip_at, toast};
use crate::part_in_place::{Second, goes_with, has, made};
use crate::parts_placed_as_made::{field, in_my_parts, place, sheet};
use ew_viewmodel::ew_api::output::{RowExport, row_export};
use ew_viewmodel::ew_api::parts::Lives;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Outcome, ShellModel};
use serde_json::{Value, json};

/// The strip of the project's terminals.
const STRIP: &str = "-1X1";

/// A second terminal part that names the end plate, its terminal beside the first on the same strip.
fn second_terminal(s: &mut ShellModel) {
    made(
        s,
        "terminal",
        "WALK-TB2",
        &goes_with("WALK-EP", "strip", "end_plate"),
    );
    done(s, "parts.back", json!({}));
    done(s, "page.goto", json!({"folio": "1"}));
    place(s, "Terminal\u{2026}", "WALK-TB2", None, (48, 20), false).expect("its terminal");
}

/// The strip's End plate row in the strips table: its part and whether it is left off.
fn plate(p: &mut Second) -> (String, bool) {
    let (key, part, off) = plate_row(p);
    strip_at(&mut p.s, &key);
    (part, off)
}

fn plate_row(p: &mut Second) -> (String, String, bool) {
    done(&mut p.s, "strip.edit", json!({ "strip": STRIP }));
    let n = p.s.nav(NavKind::Strips).expect("the strips navigator");
    let t = n.table().expect("its table");
    let part = (t.columns.iter().position(|c| c.key == "part")).expect("Part");
    let rows: Vec<_> = (n.visible().iter())
        .map(|r| &t.nodes[r.node as usize])
        .filter(|n| n.key.contains("/derived:") && n.label == "End plate")
        .map(|n| (n.key.clone(), n.cells[part].clone(), !n.badges.is_empty()))
        .collect();
    assert_eq!(rows.len(), 1, "one end plate: {rows:?}");
    rows[0].clone()
}

/// Every record of the project as its row.
fn records(p: &mut Second) -> Vec<String> {
    let lines = ew_commands::rows::model_lines(&p.saved().world().model).expect("the rows");
    lines.into_iter().map(|(_, row)| row).collect()
}

/// Leave off on the strip's End plate row.
fn left_off(p: &mut Second) {
    plate(p);
    done(&mut p.s, "strip.take_off", json!({}));
    assert!(plate(p).1, "left off");
    assert!(!list(p).contains("WALK-EP,"), "{}", list(p));
}

/// The project's parts list.
fn list(p: &mut Second) -> String {
    let kind = RowExport::Kind("parts_summary".to_owned());
    let list = row_export(&p.saved().query(), &kind, None);
    list.expect("the parts list").csv
}

/// Keep in my parts on the part `part`, and what the toast says.
fn keep(p: &mut Second, part: &str) -> String {
    done(&mut p.s, "parts.open", json!({ "part": part }));
    done(&mut p.s, "parts.keep", json!({}));
    let said = toast(&p.s);
    done(&mut p.s, "parts.back", json!({}));
    said
}

/// [`keep`], which changes neither the parts list nor the strip's end plate.
fn kept(p: &mut Second, part: &str) -> String {
    let before = (list(p), plate(p));
    let said = keep(p, part);
    assert_eq!((list(p), plate(p)), before, "after Keep on {part}");
    said
}

/// The rows of part `number` in Parts, by where each lives and whether My parts has it too.
fn rows(p: &mut Second, number: &str) -> Vec<(Lives, bool)> {
    done(&mut p.s, "parts.open", json!({}));
    done(&mut p.s, "parts.find", json!({"text": number, "scope": "all"}));
    let rows = (p.s.parts_place().expect("Parts").found.iter())
        .filter(|f| f.offer.part_number == number)
        .map(|f| (f.lives.clone(), f.mine_too))
        .collect();
    done(&mut p.s, "parts.find", json!({"text": "", "scope": "all"}));
    done(&mut p.s, "parts.back", json!({}));
    rows
}

const MINE: (Lives, bool) = (Lives::Mine, false);
const HERE: (Lives, bool) = (Lives::OnlyHere, false);

/// The strip's choice of the end plate `other` where its terminals name WALK-EP, set by a script.
fn chosen(p: &mut Second, other: &str) {
    let (of, other) = (p.copies("WALK-EP")[0].0.clone(), p.copies(other)[0].0.clone());
    let strip = (p.saved().query().devices().iter())
        .find(|(_, d)| d.aspects.strip.is_some())
        .map(|(id, _)| id.to_string())
        .expect("the strip");
    done(
        &mut p.s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [strip], "path": "accessory_choices",
               "value": [{"of": of, "part": {"copy": other}}]}}),
    );
}

/// Keep on a device's own part that stands in the cabinet: its placement names the kept copy, as the device does.
#[test]
fn a_placed_devices_part_is_kept_where_it_stands() {
    let mut p = Second::with("kept-placed", |s| {
        let coil = [
            ("+pieces", ""),
            ("pieces[0].what", "ew.fn.coil"),
            ("pieces[0].pins", "A1, A2"),
            ("mech.width", "20"),
            ("mech.height", "60"),
            ("mech.mount_kind", "screw"),
        ];
        made(s, "device", "WALK-R9", &coil);
        done(s, "parts.back", json!({}));
        done(s, "page.goto", json!({"folio": "1"}));
        place(s, "the Place tool", "WALK-R9", None, (60, 20), false).expect("its coil");
    });
    let came = p.copies("WALK-R9")[0].0.clone();
    let device = {
        let session = p.saved();
        let q = session.query();
        let device = (q.devices().iter())
            .find(|(_, d)| d.parts.iter().any(|u| u.part.copy.to_string() == came))
            .map(|(id, _)| id.to_string());
        device.expect("the device")
    };
    done(&mut p.s, "page.goto", json!({"folio": "301"}));
    let surface = p.s.panel_tables().expect("the plate on folio 301").surface;
    done(
        &mut p.s,
        "command.run",
        json!({"cmd": "layout.place", "params": {"device": device, "carrier": {"surface": surface},
               "pose": {"t": [100_000_000, 100_000_000, 0], "q": [1_000_000_000, 0, 0, 0]}}}),
    );
    kept(&mut p, "WALK-R9");
    let now = p
        .copies("WALK-R9")
        .iter()
        .map(|(id, ..)| id.clone())
        .find(|id| *id != came);
    let now = now.expect("the kept copy");
    let placed: Vec<String> = (records(&mut p).into_iter())
        .filter(|row| row.contains(&format!("\"device\":\"{device}\"")) && row.contains("\"pose\""))
        .collect();
    assert_eq!(placed.len(), 1);
    assert!(placed[0].contains(&now), "{}", placed[0]);
    p.s.shutdown();
}

/// The end plate left off on the strip stays off when the terminal's part is kept, and the plate's own.
#[test]
fn an_end_plate_left_off_stays_off() {
    for number in ["WALK-TB", "WALK-EP"] {
        let mut p = Second::new(&format!("kept-off-{number}"));
        left_off(&mut p);
        let said = kept(&mut p, number);
        assert!(plate(&mut p).1, "still off after Keep on {number}");
        assert_eq!(
            said,
            match number {
                "WALK-TB" => "Saved WALK-TB in My parts together with Walk WALK-EP.",
                _ => "Saved WALK-EP in My parts.",
            }
        );
        assert_eq!(rows(&mut p, "WALK-EP"), [MINE]);
        p.s.shutdown();
    }
}

/// Another end plate chosen on the strip stays the strip's.
#[test]
fn an_end_plate_chosen_otherwise_stays_chosen() {
    let mut p = Second::new("kept-chosen");
    chosen(&mut p, "WALK-EP2");
    kept(&mut p, "WALK-TB");
    assert_eq!(plate(&mut p).0, "WALK-EP2");
    has(&p.listed("WALK-EP2"), "WALK-EP2");
    assert!(!list(&mut p).contains("WALK-EP,"));
    p.s.shutdown();
}

/// Two terminals of one strip name the end plate and one of their parts is kept: one end plate and one row, and a
/// correction of the plate reaches both; the other terminal's part is still only in this project.
#[test]
fn two_terminals_with_one_end_plate_go_on_sharing_it() {
    let mut p = Second::with("kept-shared", second_terminal);
    p.correct("WALK-EP", "O-1");
    done(&mut p.s, "parts.back", json!({}));
    kept(&mut p, "WALK-TB");
    has(&p.listed("WALK-EP"), "O-1");
    assert_eq!(in_my_parts(&p.here.0)["WALK-EP"]["order_number"], "O-1");
    assert_eq!(rows(&mut p, "WALK-EP"), [MINE]);
    assert_eq!(rows(&mut p, "WALK-TB2"), [HERE]);
    p.correct("WALK-EP", "O-2");
    done(&mut p.s, "parts.back", json!({}));
    has(&p.listed("WALK-EP"), "O-2");
    p.s.shutdown();
}

/// A correction of the end plate names the strip that has it: before a Keep, and after a Keep of the plate alone, where
/// it reaches the parts list.
#[test]
fn an_end_plate_kept_alone_is_corrected_in_the_parts_list() {
    let mut p = Second::new("kept-plate");
    p.correct("WALK-EP", "O-1");
    assert_eq!(
        toast(&p.s),
        format!("WALK-EP is saved in this project. {STRIP} uses it.")
    );
    done(&mut p.s, "parts.back", json!({}));
    kept(&mut p, "WALK-EP");
    p.correct("WALK-EP", "O-2");
    assert_eq!(
        toast(&p.s),
        format!("WALK-EP is saved in My parts. It is also updated in this project, where {STRIP} uses it.")
    );
    done(&mut p.s, "parts.back", json!({}));
    has(&p.listed("WALK-EP"), "O-2");
    assert_eq!(rows(&mut p, "WALK-EP"), [MINE]);
    done(&mut p.s, "parts.open", json!({"part": "WALK-EP"}));
    done(&mut p.s, "parts.remove", json!({"confirm": true}));
    assert!(toast(&p.s).contains(STRIP), "{}", toast(&p.s));
    p.s.shutdown();
}

/// Keep on the cabinet, or on its plate alone and a correction then: the cabinet's field names the plate, and a cabinet
/// placed afterwards has it as corrected.
#[test]
fn a_cabinet_goes_on_naming_its_mounting_plate() {
    for number in ["WALK-CAB", "WALK-MP"] {
        let mut p = Second::new(&format!("kept-cabinet-{number}"));
        kept(&mut p, number);
        p.correct("WALK-MP", "O-2");
        done(&mut p.s, "parts.open", json!({"part": "WALK-CAB"}));
        assert!(
            sheet(&p.s).text("sections.enclosure.plate").contains("WALK-MP"),
            "{}",
            sheet(&p.s).text("sections.enclosure.plate")
        );
        done(&mut p.s, "parts.back", json!({}));
        p.cabinet_replaced();
        has(&p.listed("WALK-MP"), "O-2");
        assert_eq!(rows(&mut p, "WALK-MP"), [MINE]);
        p.s.shutdown();
    }
}

/// A part named as another's alternative and as its component: the other names the kept part, with its number as
/// corrected afterwards.
#[test]
fn an_alternative_and_a_component_go_on_naming_the_part() {
    let mut p = Second::new("kept-named");
    let (other, _, mut item) = p.copies("WALK-CAB")[0].clone();
    let plate = p.copies("WALK-MP")[0].0.clone();
    let named = |p: &mut Second, number: &str| -> Value {
        let session = p.saved();
        let q = session.query();
        let (_, c) = (q.parts().iter())
            .find(|(id, c)| c.item.part_number.as_str() == number && id.to_string() != plate)
            .or_else(|| {
                q.parts()
                    .iter()
                    .find(|(_, c)| c.item.part_number.as_str() == number)
            })
            .expect("the part");
        json!({"library": c.library_id.to_string(), "item": c.item_id.to_string()})
    };
    let mut at = named(&mut p, "WALK-MP");
    at["version_req"] = json!("*");
    item["alternatives"] = json!([{"kind": "equivalent", "part": at}]);
    item["configured"] = json!({"order_code": "WALK", "components": [{"part": at, "qty": "1"}]});
    done(
        &mut p.s,
        "command.run",
        json!({"cmd": "part.edit_copy", "params": {"copy": other, "part": item}}),
    );
    if p.s.property_grid().card().is_some() {
        done(&mut p.s, "preview.apply", json!({}));
    }
    kept(&mut p, "WALK-MP");
    done(&mut p.s, "parts.open", json!({"part": "WALK-MP"}));
    field(&mut p.s, "part_number", "WALK-MP9");
    assert_eq!(p.s.dispatch("parts.save", &json!({})), Outcome::Done);
    done(&mut p.s, "parts.back", json!({}));
    let kept = named(&mut p, "WALK-MP9");
    let now = p.copies("WALK-CAB")[0].2.clone();
    for r in [
        &now["alternatives"][0]["part"],
        &now["configured"]["components"][0]["part"],
        &now["sections"]["enclosure"]["plate"],
    ] {
        assert_eq!(
            (&r["library"], &r["item"]),
            (&kept["library"], &kept["item"]),
            "{now}"
        );
    }
    p.s.shutdown();
}

/// Keep, Undo and Keep again: after the Undo the project's records are as before the Keep, then as after the first; My
/// parts has each part once. The end plate corrected between them is kept as corrected.
#[test]
fn a_keep_taken_back_is_made_again() {
    for corrected in [false, true] {
        let mut p = Second::with(&format!("kept-again-{corrected}"), second_terminal);
        left_off(&mut p);
        let before = records(&mut p);
        kept(&mut p, "WALK-TB");
        let after = records(&mut p);
        done(&mut p.s, "edit.undo", json!({}));
        assert_eq!(records(&mut p), before, "Undo");
        if corrected {
            let copy = p.copies("WALK-EP")[0].0.clone();
            p.correct(&format!("id:{copy}"), "O-1");
            done(&mut p.s, "parts.back", json!({}));
        }
        let copy = p.copies("WALK-TB")[0].0.clone();
        keep(&mut p, &format!("id:{copy}"));
        assert!(plate(&mut p).1, "still off");
        let mine = in_my_parts(&p.here.0);
        assert!(mine.contains_key("WALK-TB") && mine.contains_key("WALK-EP"));
        if corrected {
            assert_eq!(mine["WALK-EP"]["order_number"], "O-1");
            plate(&mut p);
            done(&mut p.s, "strip.take_again", json!({}));
            has(&p.listed("WALK-EP"), "O-1");
        } else {
            assert_eq!(records(&mut p), after, "Keep again");
        }
        assert_eq!(rows(&mut p, "WALK-EP"), [MINE]);
        p.s.shutdown();
    }
}

/// Save of a part of My parts that now names the end plate keeps the plate with it: the strip that left it off still
/// does, and one copy of it is in use.
#[test]
fn a_save_that_keeps_the_end_plate_leaves_it_off() {
    let mut p = Second::new("kept-by-save");
    left_off(&mut p);
    made(&mut p.s, "terminal", "WALK-OWN", &[]);
    done(&mut p.s, "parts.open", json!({"part": "WALK-OWN"}));
    for (name, value) in goes_with("WALK-EP", "strip", "end_plate") {
        match name.strip_prefix('+') {
            Some(table) => done(&mut p.s, "parts.row", json!({ "table": table })),
            None => field(&mut p.s, name, value),
        }
    }
    assert_eq!(
        p.s.dispatch("parts.save", &json!({"confirm": true})),
        Outcome::Done
    );
    done(&mut p.s, "parts.back", json!({}));
    assert!(in_my_parts(&p.here.0).contains_key("WALK-EP"), "kept with it");
    assert!(plate(&mut p).1, "still off");
    assert!(!list(&mut p).contains("WALK-EP,"));
    assert_eq!(rows(&mut p, "WALK-EP"), [MINE]);
    assert_eq!(rows(&mut p, "WALK-TB"), [HERE]);
    p.s.shutdown();
}

/// A terminal copied before the Keep and pasted after it has the part as it was: a row of its own that says My parts has
/// it too, and Keep on it makes it one again.
#[test]
fn a_part_pasted_back_is_a_row_until_it_is_kept() {
    let mut p = Second::new("kept-pasted");
    done(&mut p.s, "page.goto", json!({"folio": "1"}));
    done(
        &mut p.s,
        "select.set",
        json!({"refs": [format!("tag:{STRIP}:1")]}),
    );
    done(&mut p.s, "edit.copy", json!({}));
    let text = p.s.clipboard().text().expect("the terminal").to_owned();
    kept(&mut p, "WALK-TB");
    assert_eq!(rows(&mut p, "WALK-TB"), [MINE]);
    done(&mut p.s, "page.goto", json!({"folio": "1"}));
    // The copy left behind names the kept end plate, so the paste asks which of the two it takes.
    let asked = p.s.dispatch("edit.paste_clip", &json!({ "text": text }));
    assert!(matches!(asked, Outcome::Refused { .. }), "{asked:?}");
    done(&mut p.s, "paste.resolve", json!({"choice": "adapt"}));
    let at = grid_point(&p.s, (60, 30));
    cursor(&mut p.s, at);
    done(&mut p.s, "canvas.activate", json!({}));
    done(&mut p.s, "tool.select", json!({}));
    let mut now = rows(&mut p, "WALK-TB");
    now.sort_by_key(|(l, _)| *l == Lives::OnlyHere);
    assert_eq!(now, [MINE, (Lives::OnlyHere, true)]);
    done(&mut p.s, "parts.open", json!({}));
    done(&mut p.s, "parts.find", json!({"text": "WALK-TB", "scope": "all"}));
    let copy = (p.s.parts_place().expect("Parts").found.iter())
        .find(|f| f.lives == Lives::OnlyHere && f.offer.part_number == "WALK-TB")
        .map(|f| f.copy)
        .expect("its row");
    keep(&mut p, &format!("id:{copy}"));
    assert_eq!(rows(&mut p, "WALK-TB"), [MINE]);
    assert_eq!(rows(&mut p, "WALK-EP"), [MINE]);
    p.s.shutdown();
}

/// A part whose maker and number My parts holds as another part is not kept beside it, also where the project has
/// another record of the maker than My parts; the refusal is about My parts, so a correction in the project is saved.
#[test]
fn a_part_my_parts_has_as_another_is_not_kept_and_still_corrected() {
    let mut p = Second::new("kept-other");
    p.elsewhere(|s| made(s, "accessory", "WALK-EP", &[("order_number", "OWN")]));
    let own = in_my_parts(&p.here.0);
    let copy = p.copies("WALK-EP")[0].0.clone();
    done(&mut p.s, "parts.open", json!({"part": format!("id:{copy}")}));
    let refused = p.s.dispatch("parts.keep", &json!({}));
    assert!(matches!(refused, Outcome::Failed { .. }), "{refused:?}");
    assert_eq!(in_my_parts(&p.here.0), own, "My parts as it was");
    field(&mut p.s, "order_number", "O-1");
    assert_eq!(p.s.dispatch("parts.save", &json!({})), Outcome::Done);
    assert!(p.listed("WALK-EP").contains("O-1"));
    p.s.shutdown();
}
