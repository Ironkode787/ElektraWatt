// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cut pasted in the same project is the move (doc 06 §3.6): what a drag or Move to page… keeps of a device, Ctrl+X
//! and Ctrl+V keep.

use crate::common;

use std::collections::BTreeSet;

use common::{Tmp, done, tables};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

/// The ID of the device that `name` (`tag:-102F1`, `-X1021:8`) names, and the ID of its symbol on the page shown.
fn device_and_symbol(s: &mut ShellModel, name: &str) -> (ew_api::output::Uuid, ew_api::output::Uuid) {
    done(s, "select.set", json!({"refs": [name]}));
    let device = s.selection().items[0].0;
    let rep = (tables(s).reps.iter())
        .find(|r| r.device == Some(device))
        .unwrap_or_else(|| panic!("{name} is drawn here"))
        .id;
    (device, rep)
}

/// Cuts the symbols `ids` of the page shown.
fn cut(s: &mut ShellModel, ids: &[ew_api::output::Uuid]) {
    done(s, "select.set", json!({"ids": ids}));
    done(s, "edit.cut", json!({}));
}

/// Pastes the clipboard on folio `folio` with its anchor where it was, and applies the card a move to another page shows.
fn paste_on(s: &mut ShellModel, folio: &str) {
    done(s, "pages.open", json!({"folio": folio}));
    done(s, "edit.paste_in_place", json!({}));
    if s.property_grid().card().is_some() {
        done(s, "preview.apply", json!({}));
    }
}

/// The project as saved, read again.
fn saved(s: &mut ShellModel, dir: &std::path::Path) -> ew_api::Session {
    done(s, "file.save", json!({}));
    ew_api::Session::open_read_only(dir, "test")
        .expect("the saved project")
        .0
}

/// A typed tag and the place in the cabinet go with the cut device.
#[test]
fn a_cut_and_paste_keeps_a_typed_tag_and_the_place_in_the_cabinet() {
    let tmp = Tmp::new("cut-move-tag-place");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (device, rep) = device_and_symbol(&mut s, "tag:-102F1");
    done(
        &mut s,
        "props.set",
        json!({"row": "device/tag.frozen", "value": "F77"}),
    );
    cut(&mut s, &[rep]);
    paste_on(&mut s, "101");
    let now = saved(&mut s, &tmp.sample_copy());
    assert_eq!(
        now.device_tag(device).as_deref(),
        Some("F77"),
        "the same device, its typed tag"
    );
    done(&mut s, "pages.open", json!({"folio": "902"}));
    let placed = s.panel_tables().expect("the panel page");
    assert!(
        placed.placements.iter().any(|p| p.tag == "F77"),
        "it keeps its place in the cabinet"
    );
    s.shutdown();
}

/// A declared bond on a wire both of whose ends are cut goes with them.
#[test]
fn a_cut_and_paste_keeps_a_declared_bond() {
    let tmp = Tmp::new("cut-move-bond");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (_, terminal) = device_and_symbol(&mut s, "-X1021:8");
    let t = tables(&s);
    let function = |rep: ew_api::output::Uuid| {
        t.reps
            .iter()
            .find(|r| r.id == rep)
            .expect("rep")
            .functions
            .clone()
    };
    let mine = function(terminal);
    let at = |e: &ew_api::output::TableEnd| match e {
        ew_api::output::TableEnd::Cp { function, .. } => Some(*function),
        ew_api::output::TableEnd::Junction { .. } => None,
    };
    // The wire of the bond: from the terminal to the earth mark.
    let mark = (t.connections.iter())
        .filter_map(|c| match (at(&c.a), at(&c.b)) {
            (Some(a), Some(b)) if mine.contains(&a) && !mine.contains(&b) => Some(b),
            (Some(a), Some(b)) if mine.contains(&b) && !mine.contains(&a) => Some(a),
            _ => None,
        })
        .find_map(|f| {
            t.reps
                .iter()
                .find(|r| r.functions.contains(&f) && r.device.is_none())
        })
        .expect("the earth mark")
        .id;
    let before: Vec<_> = {
        let now = saved(&mut s, &tmp.sample_copy());
        now.query().bonds().iter().map(|(_, b)| b.id).collect()
    };
    assert_eq!(before.len(), 1, "the sample's one bond");
    cut(&mut s, &[terminal, mark]);
    paste_on(&mut s, "101");
    let now = saved(&mut s, &tmp.sample_copy());
    let after: Vec<_> = now.query().bonds().iter().map(|(_, b)| b.id).collect();
    assert_eq!(after, before, "the bond is kept");
    s.shutdown();
}

/// A card cut and pasted keeps its slot.
#[test]
fn a_cut_and_paste_keeps_a_card_s_slot() {
    let tmp = Tmp::new("cut-move-card-slot");
    let mut s = common::new_project(&tmp);
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(&mut s, "plc.rack_rename", json!({"text": "-1A1"}));
    done(&mut s, "plc.rack_create", json!({}));
    // Three input cards, each placed by one click on a page of its own: none has a setting of its own.
    let mut placed = Vec::new();
    for folio in ["101", "102", "103"] {
        if folio != "101" {
            let page = json!({"folio": folio, "type": "multi_line", "title": "Cards"});
            done(&mut s, "page.new", page);
        }
        done(&mut s, "pages.open", json!({"folio": folio}));
        done(&mut s, "place.pick", json!({"part": "EW-GEN-DI-1"}));
        let at = common::grid_point(&s, (10, 10));
        common::click_at(&mut s, at);
        done(&mut s, "tool.select", json!({}));
        if s.station_tab().is_some() {
            done(&mut s, "ui.dismiss", json!({}));
        }
        placed.push(tables(&s).reps.first().expect("a placed card").clone());
    }
    let slot_of = |s: &mut ShellModel, device: ew_api::output::Uuid| {
        done(s, "plc.rack_editor", json!({"station": "tag:-1A1"}));
        let rows = s.shown_rack().expect("the rack").rows;
        let slot = rows
            .iter()
            .find(|r| r.module == Some(device))
            .expect("the card")
            .slot;
        done(s, "pages.open", json!({"folio": "102"}));
        slot
    };
    let middle = placed[1].device.expect("a card");
    let before = slot_of(&mut s, middle);
    cut(&mut s, &[placed[1].id]);
    done(&mut s, "edit.paste_clip", json!({}));
    let at = common::grid_point(&s, (30, 10));
    common::click_at(&mut s, at);
    assert_eq!(
        tables(&s)
            .reps
            .iter()
            .filter(|r| r.device == Some(middle))
            .count(),
        1,
        "the same card"
    );
    assert_eq!(slot_of(&mut s, middle), before, "in its slot");
    s.shutdown();
}

/// A copy takes no core of the original's cable, however the original changed meanwhile.
#[test]
fn a_copy_pasted_after_a_wire_of_the_original_was_deleted_takes_no_core() {
    let tmp = Tmp::new("cut-move-copy-core");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let ids: Vec<_> = ["tag:-104B1", "tag:-X1041:1", "tag:-X1041:2"]
        .iter()
        .map(|name| device_and_symbol(&mut s, name).1)
        .collect();
    let t = tables(&s);
    let mine: Vec<_> = (t.reps.iter())
        .filter(|r| ids.contains(&r.id))
        .flat_map(|r| r.functions.clone())
        .collect();
    let ours = |e: &ew_api::output::TableEnd| matches!(e, ew_api::output::TableEnd::Cp { function, .. } if mine.contains(function));
    let core = (t.connections.iter())
        .find(|c| c.kind == "core" && ours(&c.a) && ours(&c.b))
        .expect("a core of -104W1 between the copied symbols")
        .id;
    done(&mut s, "select.set", json!({"ids": ids}));
    done(&mut s, "edit.copy", json!({}));
    done(&mut s, "select.set", json!({"ids": [core.to_string()]}));
    done(&mut s, "edit.delete_selection", json!({}));
    done(&mut s, "pages.open", json!({"folio": "101"}));
    let before: Vec<_> = tables(&s).connections.iter().map(|c| c.id).collect();
    done(&mut s, "edit.paste_in_place", json!({}));
    let pasted: Vec<_> = (tables(&s).connections.iter())
        .filter(|c| !before.contains(&c.id))
        .map(|c| (c.id == core, c.kind.clone()))
        .collect();
    assert!(!pasted.is_empty(), "the copy's wires");
    assert!(
        pasted.iter().all(|(original, kind)| !original && kind == "wire"),
        "new wires, no core of the original's cable: {pasted:?}"
    );
    s.shutdown();
}

/// Each device record of the saved project (its part, its typed tag and its place among them) with the tag it prints.
fn devices(p: &ew_api::Session) -> Vec<(String, Option<String>)> {
    let q = p.query();
    (q.devices().iter())
        .map(|(id, d)| (format!("{d:?}"), p.device_tag(id.as_uuid())))
        .collect()
}

/// The page tables' symbols and wires: each symbol's ID and place, each wire's ID and ends.
fn drawn(s: &ShellModel) -> (Vec<String>, Vec<String>) {
    let t = tables(s);
    let mut reps: Vec<String> = t.reps.iter().map(|r| format!("{} {:?}", r.id, r.pos)).collect();
    let mut wires: Vec<String> = (t.connections.iter())
        .map(|c| format!("{} {:?} {:?}", c.id, c.a, c.b))
        .collect();
    reps.sort();
    wires.sort();
    (reps, wires)
}

/// Hangs the clipboard on the pointer and clicks at (`x`, `y`) mm of the sheet.
fn paste_at(s: &mut ShellModel, x: f64, y: f64) {
    done(s, "edit.paste_clip", json!({}));
    let at = json!({"x_mm": x, "y_mm": y});
    done(s, "canvas.pointer", at.clone());
    done(s, "canvas.dwell", json!({"ms": 100}));
    done(s, "canvas.press", at);
}

fn toast(s: &ShellModel) -> String {
    s.toast().map(|t| t.text.clone()).unwrap_or_default()
}

/// On the page cut from, the paste is the drag: the symbol and the wire cut with it are the same ones, the wires to
/// what stayed follow, and one Undo takes it back, a second one finds nothing of the cut to undo.
#[test]
fn a_paste_on_the_page_cut_from_moves_the_symbol_and_its_wires_follow() {
    let tmp = Tmp::new("cut-move-same-page");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (_, rep) = device_and_symbol(&mut s, "tag:-102F1");
    let wire = (tables(&s).cps.iter())
        .find(|c| c.rep == rep && !c.connections.is_empty())
        .expect("a wired pin")
        .connections[0];
    let (before_devices, before) = (devices(&saved(&mut s, &tmp.sample_copy())), drawn(&s));
    let steps = s.revision();
    cut(&mut s, &[rep, wire]);
    assert_eq!(s.revision(), steps, "a cut changes nothing");
    assert_eq!(drawn(&s), before);
    assert!(!s.cut_rects(0).is_empty(), "outlined until pasted");
    assert_eq!(toast(&s), "1 symbol cut. It moves when you paste.");
    paste_at(&mut s, 210.0, 120.0);
    let after = drawn(&s);
    assert_ne!(after.0, before.0, "the symbol moved");
    let ids = |v: &[String]| {
        v.iter()
            .map(|w| w.split(' ').next().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&after.0), ids(&before.0), "the same symbols");
    assert_eq!(after.1, before.1, "every wire still joins what it joined");
    assert!(s.cut_rects(0).is_empty());
    assert_eq!(devices(&saved(&mut s, &tmp.sample_copy())), before_devices);
    assert!(
        toast(&s).starts_with("Moved 1 symbol to page 102."),
        "{}",
        toast(&s)
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(drawn(&s), before, "one step");
    s.shutdown();
}

/// On another page the move's card shows first, the wires to what stays becoming pairs of interruption points; the
/// terminal keeps its strip, its number and its bridges.
#[test]
fn a_paste_on_another_page_shows_the_card_and_keeps_the_terminal_and_its_bridges() {
    let tmp = Tmp::new("cut-move-other-page");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    // The first terminal with a wire to something on the page.
    let mut wired = None;
    for n in 1..=8 {
        let (device, rep) = device_and_symbol(&mut s, &format!("-X1021:{n}"));
        if (tables(&s).cps.iter()).any(|c| c.rep == rep && !c.connections.is_empty()) {
            wired = Some((device, rep));
            break;
        }
    }
    let (device, rep) = wired.expect("a wired terminal");
    done(
        &mut s,
        "page.new",
        json!({"folio": "110", "type": "multi_line", "title": "Spare"}),
    );
    done(&mut s, "pages.open", json!({"folio": "102"}));
    let state = |p: &ew_api::Session| {
        let q = p.query();
        let terminal = q
            .devices()
            .get(ew_api::output::Id::from_uuid(device))
            .map(|d| format!("{:?}", d.aspects.terminal));
        let bridges: Vec<String> = (q.connections().iter())
            .filter(|(_, c)| format!("{:?}", c.kind).starts_with("Bridge"))
            .map(|(id, c)| format!("{id:?} {:?} {:?}", c.a, c.b))
            .collect();
        (terminal, bridges)
    };
    let before = state(&saved(&mut s, &tmp.sample_copy()));
    assert!(!before.1.is_empty(), "the strip's bridges");
    let points = |s: &ShellModel| tables(s).reps.iter().filter(|r| r.ip.is_some()).count();
    let points_before = points(&s);
    cut(&mut s, &[rep]);
    done(&mut s, "pages.open", json!({"folio": "110"}));
    done(&mut s, "edit.paste_clip", json!({}));
    let at = json!({"x_mm": 150.0, "y_mm": 100.0});
    done(&mut s, "canvas.pointer", at.clone());
    done(&mut s, "canvas.dwell", json!({"ms": 100}));
    let labels: Vec<String> = s.tool_overlay().labels().map(str::to_owned).collect();
    assert!(
        labels.iter().any(|l| l == "Move 1 symbol"),
        "the ghost names the move, and leaves the wires to the card: {labels:?}"
    );
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "edit.paste_in_place", json!({}));
    assert!(
        s.property_grid().card().is_some(),
        "the card says the pairs first"
    );
    done(&mut s, "preview.apply", json!({}));
    assert!(toast(&s).starts_with("Moved 1 terminal of "), "{}", toast(&s));
    assert!(
        s.preview_state().is_none(),
        "the ghost's preview went with the ghost"
    );
    assert!(tables(&s).reps.iter().any(|r| r.id == rep), "the same symbol");
    assert!(points(&s) > 0, "a pair's end here");
    assert_eq!(state(&saved(&mut s, &tmp.sample_copy())), before);
    done(&mut s, "pages.open", json!({"folio": "102"}));
    assert!(points(&s) > points_before, "and the other where it was cut");
    s.shutdown();
}

/// Part of a device moves alone, its other symbols untouched; a free text, a box and a cable's mark go along.
#[test]
fn a_part_of_a_device_moves_with_the_text_and_the_cable_mark_cut_with_it() {
    let tmp = Tmp::new("cut-move-part");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let ids: Vec<_> = ["tag:-104B1", "tag:-X1041:1", "tag:-X1041:2"]
        .iter()
        .map(|name| device_and_symbol(&mut s, name).1)
        .collect();
    let mark = (tables(&s).items.iter())
        .find(|i| i.kind == "wire_marker")
        .expect("the cable's mark")
        .id;
    let page = tables(&s).page.to_string();
    done(
        &mut s,
        "command.run",
        json!({"cmd": "item.place", "params": {
            "page": page, "kind": {"free_text": {"text": "goes along", "at": [100_000_000, 100_000_000]}}
        }}),
    );
    let text = (tables(&s).items.iter())
        .find(|i| i.text.as_deref() == Some("goes along"))
        .expect("the text")
        .id;
    let corner = |x: i64, y: i64| json!([x * 1_000_000, y * 1_000_000]);
    done(
        &mut s,
        "command.run",
        json!({"cmd": "box.structure", "params": {
            "page": page, "style": "dotted", "caption": "Spare", "assigns": {},
            "outline": [corner(50, 40), corner(70, 40), corner(70, 60), corner(50, 60)]
        }}),
    );
    let boxed = tables(&s).structure_boxes.first().expect("the box").id;
    let cores = |s: &ShellModel| tables(s).connections.iter().filter(|c| c.kind == "core").count();
    let had = cores(&s);
    let mut all = ids.clone();
    all.extend([mark, text, boxed]);
    // Move to page…'s preview lead counts non-symbol items moving alongside symbols.
    done(&mut s, "select.set", json!({"ids": [ids[0], text, boxed]}));
    done(&mut s, "edit.move_to_page", json!({"page": "101"}));
    let lead = s.preview_summary().expect("move preview card");
    assert!(
        lead.starts_with("Moves 1 symbol and 2 other items to page 101"),
        "{lead}"
    );
    done(&mut s, "preview.cancel", json!({}));
    cut(&mut s, &all);
    done(
        &mut s,
        "page.new",
        json!({"folio": "110", "type": "multi_line", "title": "Spare"}),
    );
    paste_on(&mut s, "110");
    let t = tables(&s);
    for id in &ids {
        assert!(t.reps.iter().any(|r| r.id == *id), "the same symbol on 110");
    }
    assert!(t.items.iter().any(|i| i.id == text), "the text went along");
    assert!(t.structure_boxes.iter().any(|b| b.id == boxed), "and the box");
    assert!(
        t.items.iter().any(|i| i.kind == "wire_marker") && cores(&s) > 0 && cores(&s) <= had,
        "the cores went as cores, marked"
    );
    s.shutdown();
}

/// Only while each thing cut stands where it was cut is the paste its move: a second paste, and a paste after one of
/// the cut symbols was moved, make a copy; after the paste is undone it is the move again. A wire changed meanwhile
/// leaves it a move.
#[test]
fn a_paste_is_the_move_only_while_what_was_cut_stands_where_it_was() {
    let tmp = Tmp::new("cut-move-while-standing");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (device, rep) = device_and_symbol(&mut s, "tag:-102F1");
    // The symbols but the interruption points the move leaves at the wires.
    let count = |s: &ShellModel| tables(s).reps.iter().filter(|r| r.ip.is_none()).count();
    cut(&mut s, &[rep]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "110", "type": "multi_line", "title": "Spare"}),
    );
    paste_on(&mut s, "110");
    assert_eq!(count(&s), 1, "moved");
    paste_at(&mut s, 210.0, 120.0);
    assert_eq!(count(&s), 2, "a second paste is a copy");
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(count(&s), 0, "the move undone");
    paste_on(&mut s, "110");
    assert!(tables(&s).reps.iter().any(|r| r.id == rep), "the move again");
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "pages.open", json!({"folio": "102"}));
    // A wire at it deleted: still the move.
    let wire = (tables(&s).cps.iter())
        .find(|c| c.rep == rep && !c.connections.is_empty())
        .expect("a wired pin")
        .connections[0];
    done(&mut s, "select.set", json!({"ids": [wire.to_string()]}));
    done(&mut s, "edit.delete_selection", json!({}));
    assert!(!s.cut_rects(0).is_empty(), "still outlined");
    // The symbol moved: the cut is gone from the page, and the paste is a copy.
    done(
        &mut s,
        "command.run",
        json!({"cmd": "rep.move", "params": {"reps": [rep.to_string()], "steps": [2, 0]}}),
    );
    assert!(s.cut_rects(0).is_empty(), "the outline went");
    done(&mut s, "pages.open", json!({"folio": "110"}));
    done(&mut s, "edit.paste_in_place", json!({}));
    assert!(
        toast(&s).is_empty() || !toast(&s).starts_with("Moved"),
        "{}",
        toast(&s)
    );
    assert!(
        tables(&s).reps.iter().all(|r| r.device != Some(device)),
        "a new device"
    );
    assert_eq!(count(&s), 1);
    s.shutdown();
}

/// Escape on Select with nothing selected ends a cut, and a cut put back where it was ends too: nothing changes.
#[test]
fn escape_or_a_cut_put_back_ends_the_cut_and_changes_nothing() {
    let tmp = Tmp::new("cut-move-ends");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (_, rep) = device_and_symbol(&mut s, "tag:-102F1");
    let before = (s.revision(), drawn(&s));
    cut(&mut s, &[rep]);
    done(&mut s, "ui.dismiss", json!({}));
    assert!(s.cut_rects(0).is_empty(), "the outline went");
    assert!(s.clipboard().cut().is_none());
    cut(&mut s, &[rep]);
    done(&mut s, "edit.paste_in_place", json!({}));
    assert_eq!((s.revision(), drawn(&s)), before, "nothing changed");
    assert!(s.clipboard().cut().is_none() && s.cut_rects(0).is_empty());
    assert_eq!(s.selection().items.first().map(|e| e.0), Some(rep), "selected");
    s.shutdown();
}

/// A cut pasted into another project is a copy, and the toast says that the originals stay.
#[test]
fn a_cut_pasted_into_another_project_is_a_copy() {
    let tmp = Tmp::new("cut-move-elsewhere");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (_, rep) = device_and_symbol(&mut s, "tag:-102F1");
    let before = drawn(&s);
    cut(&mut s, &[rep]);
    crate::common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Copy"}),
    );
    done(&mut s, "pages.open", json!({"folio": "101"}));
    assert!(s.cut_rects(0).is_empty());
    done(&mut s, "edit.paste_in_place", json!({}));
    assert_eq!(tables(&s).reps.len(), 1);
    assert!(
        toast(&s).ends_with("Pasted as a copy. The originals are still in their project."),
        "{}",
        toast(&s)
    );
    let dir = tmp.sample_copy();
    done(
        &mut s,
        "file.open",
        json!({"dir": dir.to_string_lossy(), "discard": true}),
    );
    done(&mut s, "pages.open", json!({"folio": "102"}));
    assert_eq!(drawn(&s), before, "the originals stay");
    s.shutdown();
}

/// A page of another connection grid on which a cut symbol would not stand refuses its move in words.
#[test]
fn a_move_onto_a_grid_the_symbol_does_not_fit_is_refused_in_words() {
    let tmp = Tmp::new("cut-move-grid");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (_, rep) = device_and_symbol(&mut s, "tag:-102F1");
    cut(&mut s, &[rep]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "150", "title": "Fit", "grid": "mm4"}),
    );
    let steps = s.revision();
    done(&mut s, "edit.paste_clip", json!({}));
    let at = json!({"x_mm": 100.0, "y_mm": 100.0});
    done(&mut s, "canvas.pointer", at.clone());
    done(&mut s, "canvas.dwell", json!({"ms": 100}));
    match s.dispatch("canvas.press", &at) {
        Outcome::Failed { message } => {
            assert!(
                message.contains("would not be on the grid of page 150"),
                "{message}"
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(s.revision(), steps, "nothing moved");
    s.shutdown();
}

/// A coil cut from a contactor moves alone: the contacts on the other page keep their symbols and wires. A page link
/// cut with it is the same link on the page it comes to.
#[test]
fn a_coil_and_a_page_link_move_and_the_contacts_stay() {
    let tmp = Tmp::new("cut-move-coil");
    let mut s = tmp.sample_in(Mode::Headless, true, "103");
    let contacts = drawn(&s);
    done(&mut s, "pages.open", json!({"folio": "102"}));
    let (device, coil) = device_and_symbol(&mut s, "tag:-102Q1");
    let link = (tables(&s).reps.iter())
        .find(|r| r.ip.is_some())
        .expect("a page link")
        .id;
    cut(&mut s, &[coil, link]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "110", "type": "multi_line", "title": "Spare"}),
    );
    paste_on(&mut s, "110");
    let reps = &tables(&s).reps;
    assert!(
        reps.iter().any(|r| r.id == coil && r.device == Some(device)),
        "the coil of the same contactor"
    );
    assert!(reps.iter().any(|r| r.id == link && r.ip.is_some()), "the link");
    done(&mut s, "pages.open", json!({"folio": "103"}));
    let now = drawn(&s);
    assert_eq!(now.0.len(), contacts.0.len(), "the contacts stay");
    assert_eq!(now.1.len(), contacts.1.len(), "with their wires");
    s.shutdown();
}

/// What a cut brings to another page is not drawn there for the first time: a terminal whose sides a person swapped
/// keeps its wire on that side, and no card is said to join its station. The toast says what moved, and what moved is
/// selected, a text alone too.
#[test]
fn a_paste_on_another_page_draws_nothing_for_the_first_time_and_selects_what_moved() {
    let tmp = Tmp::new("cut-move-no-first");
    let mut s = common::new_project(&tmp);
    let page = json!({"folio": "102", "type": "multi_line", "title": "Next"});
    done(&mut s, "page.new", page);
    done(&mut s, "pages.open", json!({"folio": "101"}));
    // A terminal wired to a button, its sides then swapped.
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "count": "1"}),
    );
    let at = common::grid_point(&s, (10, 10));
    common::click(&mut s, at, json!({"alt": true}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-PB-1"}));
    let at = common::grid_point(&s, (30, 10));
    common::click(&mut s, at, json!({"alt": true}));
    done(&mut s, "tool.wire", json!({}));
    let drawn_here = tables(&s).reps.clone();
    let terminal = drawn_here.iter().find(|r| r.terminal).expect("the terminal").id;
    let button = drawn_here.iter().find(|r| !r.terminal).expect("the button").id;
    for rep in [terminal, button] {
        let pin = (tables(&s).cps.iter()).find(|c| c.rep == rep).expect("a pin").at;
        let at = s.canvas().unwrap().page().snapper.page_to_sheet(pin);
        common::click(&mut s, at, json!({}));
    }
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "select.set", json!({"ids": [terminal]}));
    done(&mut s, "terminal.swap_sides", json!({}));
    let wired_side = |s: &ShellModel| {
        (tables(s).cps.iter())
            .find(|c| c.rep == terminal && !c.connections.is_empty())
            .expect("the wired clamp")
            .side
    };
    let side = wired_side(&s);
    // A card of a station.
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(&mut s, "plc.rack_create", json!({}));
    done(&mut s, "pages.open", json!({"folio": "101"}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-DI-1"}));
    let at = common::grid_point(&s, (10, 30));
    common::click_at(&mut s, at);
    done(&mut s, "tool.select", json!({}));
    let card = (tables(&s).reps.iter())
        .find(|r| r.id != terminal && r.id != button)
        .expect("the card")
        .id;
    let all = [terminal, button, card];
    cut(&mut s, &all);
    paste_on(&mut s, "102");
    assert_eq!(wired_side(&s), side, "the terminal keeps its sides");
    let selected = |s: &ShellModel| s.selection().items.iter().map(|e| e.0).collect::<BTreeSet<_>>();
    assert_eq!(selected(&s), BTreeSet::from(all));
    assert!(
        toast(&s).starts_with("Moved 3 symbols to page 102."),
        "{}",
        toast(&s)
    );
    // A text alone.
    let page = tables(&s).page.to_string();
    let text = json!({"free_text": {"text": "alone", "at": [100_000_000, 100_000_000]}});
    let params = json!({"page": page, "kind": text});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "item.place", "params": params}),
    );
    let text = tables(&s).items.first().expect("the text").id;
    cut(&mut s, &[text]);
    paste_on(&mut s, "101");
    assert_eq!(selected(&s), BTreeSet::from([text]));
    assert_eq!(toast(&s), "Moved 1 other item to page 101.");
    let shown = s.notifications().visible();
    assert!(
        shown.iter().all(|n| !n.text.contains("when you paste")),
        "in the cut's place"
    );
    s.shutdown();
}

/// A wire cut with both its ends keeps its counter on the page it comes to (doc 08 §5.3).
#[test]
fn a_wire_between_two_cut_symbols_keeps_its_counter() {
    let tmp = Tmp::new("cut-move-counter");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (_, stop) = device_and_symbol(&mut s, "tag:-102S2");
    let (_, start) = device_and_symbol(&mut s, "tag:-102S1");
    let on = |s: &mut ShellModel, folio: &str| -> BTreeSet<String> {
        let numbers = saved(s, &tmp.sample_copy()).wire_numbers();
        let of_page = |n: String| n.strip_prefix(&format!("{folio}.")).map(str::to_owned);
        numbers.into_iter().filter_map(|(_, n)| of_page(n)).collect()
    };
    let before = on(&mut s, "102");
    let page = json!({"folio": "110", "type": "multi_line", "title": "Spare"});
    cut(&mut s, &[stop, start]);
    done(&mut s, "page.new", page);
    paste_on(&mut s, "110");
    let (left, there) = (on(&mut s, "102"), on(&mut s, "110"));
    assert!(
        !there.is_empty() && !there.contains("1"),
        "no numbering anew: {there:?}"
    );
    assert_eq!(&left | &there, before, "each wire has the counter it had");
    s.shutdown();
}

/// Copy, Delete and paste is no move: the paste makes a new terminal, and the deleted one stays in its strip.
#[test]
fn a_copy_pasted_after_its_original_was_deleted_makes_a_new_device() {
    let tmp = Tmp::new("cut-move-copy-delete");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (device, rep) = device_and_symbol(&mut s, "-X1021:3");
    done(&mut s, "select.set", json!({"ids": [rep.to_string()]}));
    done(&mut s, "edit.copy", json!({}));
    done(&mut s, "edit.delete_selection", json!({}));
    paste_at(&mut s, 210.0, 120.0);
    let pasted = (tables(&s).reps.iter())
        .find(|r| r.ip.is_none() && r.id != rep && r.device.is_some_and(|d| d != device))
        .is_some();
    assert!(pasted, "a symbol of a new device");
    assert!(tables(&s).reps.iter().all(|r| r.device != Some(device)));
    let p = saved(&mut s, &tmp.sample_copy());
    let kept = p
        .query()
        .devices()
        .get(ew_api::output::Id::from_uuid(device))
        .is_some();
    assert!(kept, "the deleted terminal stays in its strip");
    s.shutdown();
}

/// FT-3053: cutting an image alone moves it on the first paste; a second paste (which would be a copy) says that an
/// image is not copied, in the words Copy uses, instead of failing with a technical empty-fragment error.
#[test]
fn a_second_paste_of_a_cut_image_says_that_an_image_is_not_copied() {
    const SVG: &[u8] =
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 10"><rect width="40" height="10" fill="#123456"/></svg>"##;
    const SVG_HASH: &str = "sha256:ec57251790a327f9afde596a256f674c950610537531d4ed0b07bb248882a5d1";

    let tmp = Tmp::new("cut-image-second-paste");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    for logo in [ew_api::base64_encode(SVG), String::new()] {
        done(
            &mut s,
            "command.run",
            json!({"cmd": "project.company.set", "params": {"logo": logo}}),
        );
    }
    let page = tables(&s).page.to_string();
    done(
        &mut s,
        "command.run",
        json!({"cmd": "item.place", "params": {
            "page": page,
            "kind": {"image": {"asset": SVG_HASH, "rect": [[40_000_000, 40_000_000], [80_000_000, 50_000_000]]}}
        }}),
    );
    let image = tables(&s)
        .items
        .iter()
        .find(|i| i.kind == "image")
        .expect("the placed image")
        .id;
    cut(&mut s, &[image]);
    // First paste moves the image.
    paste_at(&mut s, 160.0, 100.0);
    assert!(tables(&s).items.iter().any(|i| i.id == image), "moved");
    // Second paste is a copy; an image is not copied, so Paste refuses in Copy's words.
    match s.dispatch("edit.paste_clip", &json!({})) {
        Outcome::Refused { reason } => {
            assert_eq!(ew_viewmodel::strings::render(&reason), "Not copied: 1 image.");
        }
        other => panic!("expected refusal, got {other:?}"),
    }
    assert_eq!(s.tool().name(), "select", "no empty paste tool armed");
    // Duplicate on an image alone says the same words.
    done(&mut s, "select.set", json!({"ids": [image.to_string()]}));
    match s.dispatch("edit.duplicate", &json!({})) {
        Outcome::Refused { reason } => {
            assert_eq!(ew_viewmodel::strings::render(&reason), "Not copied: 1 image.");
        }
        other => panic!("expected refusal, got {other:?}"),
    }
    s.shutdown();
}

/// FT-3052: pasting a cut onto another page shows only the tag changes on the ghost and on the card, not a
/// cross-reference entry for each new interruption point.
#[test]
fn a_cut_pasted_on_another_page_shows_tag_changes_only_on_ghost_and_card() {
    let tmp = Tmp::new("cut-other-page-tags-only");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (_, rep) = device_and_symbol(&mut s, "tag:-102F1");
    done(
        &mut s,
        "page.new",
        json!({"folio": "110", "type": "multi_line", "title": "Spare"}),
    );
    done(&mut s, "pages.open", json!({"folio": "102"}));
    cut(&mut s, &[rep]);
    done(&mut s, "pages.open", json!({"folio": "110"}));
    done(&mut s, "edit.paste_clip", json!({}));
    let at = json!({"x_mm": 150.0, "y_mm": 100.0});
    done(&mut s, "canvas.pointer", at.clone());
    done(&mut s, "canvas.dwell", json!({"ms": 100}));
    let ghost_preview = s.preview_state().expect("ghost dwell preview");
    assert!(
        ghost_preview
            .derived
            .tags
            .iter()
            .any(|t| t.before == "-102F1" && t.after == "-110F1"),
        "tag change on ghost: {:?}",
        ghost_preview.derived.tags
    );
    assert!(
        ghost_preview.derived.xrefs.is_empty(),
        "no new interruption point xrefs on ghost: {:?}",
        ghost_preview.derived.xrefs
    );
    done(&mut s, "canvas.press", at);
    assert!(s.property_grid().card().is_some(), "move card opens");
    assert!(
        s.preview_pane()
            .tags()
            .iter()
            .any(|(before, after)| before == "-102F1" && after == "-110F1"),
        "tag change on card: {:?}",
        s.preview_pane().tags()
    );
    assert!(
        s.preview_pane().xrefs().is_empty(),
        "no new interruption point xrefs on card: {:?}",
        s.preview_pane().xrefs()
    );
    s.shutdown();
}
