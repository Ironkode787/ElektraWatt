// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Route on the sample's panel page 902 through the shell (doc 12 §12.5): on the routed sample nothing is due; a turned
//! strip says its ways no longer hold with the offer Route; Route opens the cabinet's card in the Preview tab with the
//! canvas's ways and the duct's chip, the tick plans every wire again, Apply stores the ways in one undo step with its
//! toast; on a schematic page Route routes the drawing as before.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::command_bar::hud;
use ew_viewmodel::shell::CardOrigin;
use ew_viewmodel::shell::cabinet::dialogs::CabinetOrigin;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

fn cabinet_card(shell: &ShellModel) -> Option<ew_viewmodel::shell::cabinet::CabinetCard> {
    shell.property_grid().card().and_then(|c| match &c.origin {
        CardOrigin::Cabinet(CabinetOrigin::Route(c)) => Some(c.as_ref().clone()),
        _ => None,
    })
}

fn toasts(shell: &ShellModel) -> Vec<String> {
    shell
        .notifications()
        .visible()
        .iter()
        .map(|n| n.text.clone())
        .collect()
}

/// -103F1 moved to +FLD: its wires are made on site, so Route lays nothing, yet their stored ways go with its next run.
/// Route opens the card, whose lead says how many ways it removes, and Apply removes them in one step with its toast;
/// after it nothing is due again.
#[test]
fn route_that_lays_nothing_removes_the_ways_of_wires_the_cabinet_no_longer_lays() {
    let tmp = Tmp::new("vm-cabinet-gone");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the sample");
    let f1 = session.resolve_reference("tag:-103F1").expect("-103F1");
    let fld = session
        .query()
        .structure_nodes()
        .iter()
        .find(|(_, n)| n.code.as_str() == "FLD")
        .map(|(id, _)| id.as_uuid())
        .expect("+FLD");
    drop(session);
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [f1.to_string()],
            "path": "structure.location", "value": fld.to_string()}}),
    );
    done(&mut shell, "layout.route", json!({}));
    let card = cabinet_card(&shell).expect("the card");
    assert!(
        !card.route.all && card.route.lengths.is_empty() && card.route.gone > 0,
        "{:?}",
        card.route
    );
    let lead = ew_viewmodel::strings::render(&card.lead);
    assert!(
        lead.starts_with("Route: cabinet +CAB. ")
            && lead.contains(" of wires that are no longer in this cabinet are removed. "),
        "{lead}"
    );
    let before = shell.revision();
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(shell.revision(), before.map(|r| r + 1), "one step");
    assert!(
        toasts(&shell)
            .iter()
            .any(|t| t.starts_with("Removed ") && t.ends_with(" wires that are no longer laid in +CAB.")),
        "{:?}",
        toasts(&shell)
    );
    done(&mut shell, "layout.route", json!({}));
    assert!(
        toasts(&shell)
            .iter()
            .any(|t| t == "All wires of +CAB are routed."),
        "{:?}",
        toasts(&shell)
    );
}

#[test]
fn route_on_902_opens_the_cabinets_card_and_apply_stores_the_ways() {
    let tmp = Tmp::new("vm-cabinet-route");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    // The wires of the cylinder sensors -201B1 and -201B2 in no cable, so made on site.
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the sample");
    let leads = ["tag:-104W2", "tag:-104W3"].map(|t| session.resolve_reference(t).expect(t).to_string());
    drop(session);
    for lead in leads {
        done(
            &mut shell,
            "command.run",
            json!({"cmd": "cable.delete", "params": {"cable": lead}}),
        );
    }
    assert!(
        !hud(&shell).buttons.iter().any(|b| b.action == "layout.route"),
        "the sample is routed: nothing is due"
    );
    // Route then says so, and its card opens with every wire planned again.
    let before = shell.canvas().unwrap().viewport();
    done(&mut shell, "layout.route", json!({}));
    assert!(
        toasts(&shell)
            .iter()
            .any(|t| t == "All wires of +CAB are routed."),
        "{:?}",
        toasts(&shell)
    );
    let card = cabinet_card(&shell).expect("the card");
    assert!(card.route.all && !card.route.lengths.is_empty());
    // Its groups in three columns: Ducts; Lengths; Typed by hand, Made on site, Without a way and the tick.
    let columns: Vec<Vec<String>> = card
        .columns()
        .0
        .iter()
        .map(|c| c.iter().map(|g| g.heading.clone()).collect())
        .collect();
    assert_eq!(
        columns,
        [
            vec!["Ducts".to_owned()],
            vec!["Lengths".to_owned()],
            vec![
                "Entered manually".to_owned(),
                "Made on site".to_owned(),
                "Without a route".to_owned(),
                String::new()
            ]
        ]
    );
    let groups: Vec<_> = card.columns().groups().cloned().collect();
    // The wire to the earth stud keeps its typed length, longer than the way Route gives (the loop to the stud's ring
    // lug); of the field devices only the cylinder sensors -201B1 and -201B2 are wired without a cable here, and their
    // wires are made on site, each said by its end in +FLD (the other Made on site rows are `ew-api`'s cabinet_route
    // tests).
    let typed = groups[2]
        .rows
        .iter()
        .find(|r| r.cells[0] == "103.8")
        .expect("103.8");
    assert!(
        typed.cells[1].starts_with("keeps 800 mm · Route calculates "),
        "{}",
        typed.cells[1]
    );
    assert!(
        !groups[3].rows.is_empty()
            && (groups[3].rows.iter())
                .all(|r| r.cells[1].starts_with("its end -201B") && r.cells[1].ends_with(" is in +FLD")),
        "{:?}",
        groups[3].rows
    );
    let duct = &groups[0].rows[0];
    assert!(
        duct.cells[2].contains(" wires · fullest piece ")
            && duct.note.as_deref().is_some_and(|n| n.contains("limit 60 %")),
        "{duct:?}"
    );
    assert_eq!(
        groups[5].tick.as_ref().map(|t| t.words.as_str()),
        Some("Route all wires again (all wires are already included)")
    );
    // The canvas shows the cabinet whole while the card is open; the view comes back when it closes.
    assert!(shell.canvas().unwrap().region().is_some(), "the cabinet whole");
    let marks = shell.cabinet_marks(0);
    assert!(
        marks.notes.iter().any(|(_, w)| w.ends_with(" wires to the door")),
        "{marks:?}"
    );
    done(&mut shell, "preview.cancel", json!({}));
    assert!(cabinet_card(&shell).is_none());
    assert!(shell.canvas().unwrap().region().is_none());
    assert_eq!(shell.canvas().unwrap().viewport(), before);

    // -X1031 turned half round on its rail: its wires' ways no longer hold, and the toast offers Route.
    let t = shell.panel_tables().expect("902's tables");
    let fp = t
        .placements
        .iter()
        .find(|p| p.tag == "-X1031")
        .expect("-X1031")
        .footprint;
    let centre = (
        (i128::from(fp.min().x.0) + i128::from(fp.max().x.0)) / 2,
        (i128::from(fp.min().y.0) + i128::from(fp.max().y.0)) / 2,
    );
    let at = shell
        .canvas()
        .unwrap()
        .page()
        .snapper
        .page_to_sheet(t.to_page(centre));
    common::click(&mut shell, at, json!({}));
    assert_eq!(shell.selected_placements(), 1, "a click selects -X1031");
    assert!(
        !shell.selected_ways(0).is_empty(),
        "the selected strip shows the ways of its wires"
    );
    done(&mut shell, "layout.flip", json!({}));
    assert!(
        toasts(&shell)
            .iter()
            .any(|t| t.contains("The routes of ") && t.ends_with(" wires are no longer valid.")),
        "{:?}",
        toasts(&shell)
    );
    assert!(
        shell.selected_ways(0).iter().all(|(_, stale)| *stale),
        "drawn dashed"
    );
    let offered = shell.notifications().visible().iter().any(|n| {
        n.text.starts_with("Turned -X1031. The routes of ")
            && n.label("route") == "Route"
            && !n.label("undo").is_empty()
    });
    assert!(
        offered,
        "the toast says the turn and offers Undo and Route: {:?}",
        toasts(&shell)
    );

    // Route plans the wires whose ways no longer hold: the card, the canvas's ways and the duct's chip.
    done(&mut shell, "layout.route", json!({}));
    let card = cabinet_card(&shell).expect("the cabinet's card");
    let lead = ew_viewmodel::strings::render(&card.lead);
    assert!(lead.starts_with("Route: cabinet +CAB. "), "{lead}");
    // The cylinder sensors' wires are the sample's only ones made on site, as the lead says.
    assert!(
        lead.ends_with(" are routed through the ducts. 6 are made on site. Nothing has changed yet."),
        "{lead}"
    );
    assert!(
        card.columns()
            .groups()
            .any(|g| g.heading == "Lengths" && g.count == Some(g.rows.len())),
        "{card:?}"
    );
    let marks = shell.cabinet_marks(0);
    assert!(
        !marks.ways.is_empty() && marks.chips.iter().any(|(_, w)| w.ends_with(" %")),
        "{marks:?}"
    );
    // A row picked shows its way alone.
    let wire = card.route.lengths[0].wire;
    done(&mut shell, "layout.route_card", json!({"wire": wire.to_string()}));
    let picked = shell.cabinet_marks(0);
    assert_eq!(picked.ways.iter().filter(|(_, p)| *p).count(), 1);
    // The tick plans every wire again.
    done(&mut shell, "layout.route_card", json!({"all": true}));
    assert!(cabinet_card(&shell).is_some_and(|c| c.route.all));
    done(&mut shell, "layout.route_card", json!({"all": false}));

    let before = shell.revision();
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(shell.revision(), before.map(|r| r + 1), "one step");
    assert!(
        toasts(&shell)
            .iter()
            .any(|t| t.starts_with("Routed ") && t.ends_with(" of +CAB.")),
        "{:?}",
        toasts(&shell)
    );
    assert!(
        shell.selected_ways(0).iter().all(|(_, stale)| !*stale),
        "the ways hold again"
    );
}

#[test]
fn route_on_a_schematic_page_routes_the_drawing() {
    let tmp = Tmp::new("vm-cabinet-route-101");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut shell, "layout.route", json!({}));
    assert!(
        cabinet_card(&shell).is_none(),
        "no cabinet card on a schematic page"
    );
}

/// A row of the Connections table selected beside 902 (doc 12-3d §12.5): the panel page shows the surface whole, the
/// wire's way with its chip and the device in the door it leaves for; the view comes back when the selection goes.
#[test]
fn a_wire_selected_in_the_table_shows_its_way_on_902() {
    let tmp = Tmp::new("vm-cabinet-route-v2");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    let before = shell.canvas().unwrap().viewport();
    done(&mut shell, "navigator.show", json!({"kind": "connections"}));
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "connections", "keys": ["104.3"]}),
    );
    let labels: Vec<String> = shell.selected_way_labels(0).into_iter().map(|(_, w)| w).collect();
    assert!(
        labels
            .iter()
            .any(|w| w.starts_with("104.3 · ") && w.ends_with(" mm"))
            && labels.iter().any(|w| w == "to -104E1 in the door"),
        "{labels:?}"
    );
    assert!(shell.canvas().unwrap().region().is_some(), "the surface whole");
    done(&mut shell, "select.set", json!({"ids": []}));
    assert!(shell.canvas().unwrap().region().is_none());
    assert_eq!(shell.canvas().unwrap().viewport(), before);
}

/// The same row's Properties in the window are headed by the wire, not by its count of stretches.
#[test]
fn a_wire_selected_in_the_table_is_headed_by_its_number_and_ends() {
    let tmp = Tmp::new("vm-cabinet-route-v2-title");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    done(&mut shell, "navigator.show", json!({"kind": "connections"}));
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "connections", "keys": ["104.3"]}),
    );
    let sheet = shell.property_grid().sheet().expect("a sheet");
    assert_eq!(sheet.header.title, "104.3 · -104E1:X2 → -104A1-A1:M");
    // Its section counts the wire, not its stretches.
    let section = &sheet.sections[0];
    assert!(section.targets.len() > 1, "the wire's stretches");
    assert_eq!(
        ew_viewmodel::properties::section_title(sheet, section),
        "Connection (1)"
    );
}

/// A Route that lays wires and removes stored ways names the removed ways on its card before Apply (doc 12-3d §8.5):
/// -103F1 left without a location makes 101.8 unfinished, and its way goes with Route every wire again; the card says
/// "… ways are removed because the wires are no longer laid in +CAB: … 101.8 …", the toast after Apply says what it routed and how
/// many ways it removed, and Undo brings the way back (the next Route names it again).
#[test]
fn route_names_the_ways_it_removes_also_when_it_lays_other_wires() {
    let tmp = Tmp::new("vm-cabinet-named-gone");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-103F1"}],
            "path": "structure.location", "value": "none"}}),
    );
    let removed = |shell: &ShellModel| {
        let card = cabinet_card(shell).expect("the card");
        card.columns()
            .0
            .iter()
            .flatten()
            .map(|g| g.heading.clone())
            .find(|h| h.contains(" no longer laid in "))
    };
    done(&mut shell, "layout.route", json!({}));
    done(&mut shell, "layout.route_card", json!({"all": true}));
    let card = cabinet_card(&shell).expect("the card");
    assert!(!card.route.lengths.is_empty(), "it lays the cabinet's wires");
    let words = removed(&shell).expect("the card names the ways it removes");
    assert!(words.contains("101.8"), "{words}");
    done(&mut shell, "preview.apply", json!({}));
    assert!(
        toasts(&shell).iter().any(|t| t.starts_with("Routed ")
            && t.contains(" Removed ")
            && t.contains(" no longer laid in ")),
        "{:?}",
        toasts(&shell)
    );
    done(&mut shell, "edit.undo", json!({}));
    done(&mut shell, "layout.route", json!({}));
    let words = removed(&shell).expect("the way is back, so Route removes it again");
    assert!(words.contains("101.8"), "{words}");
    shell.shutdown();
}

/// Route's preview names the wire on every row of a way it removes ("101.8: its way is removed, the wire is
/// unfinished"), never the record's kind ("Removed committed route").
#[test]
fn routes_preview_names_the_wire_on_every_row() {
    let tmp = Tmp::new("vm-cabinet-route-rows");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-103F1"}],
            "path": "structure.location", "value": "none"}}),
    );
    done(&mut shell, "layout.route", json!({}));
    let rows: Vec<[String; 4]> = shell
        .preview_pane()
        .entities()
        .iter()
        .filter(|e| e.kind == "committed_route")
        .map(ew_viewmodel::preview::change_line)
        .collect();
    assert!(!rows.is_empty(), "Route removes the ways of -103F1's wires");
    for r in &rows {
        assert!(
            r[0].is_empty() && r[1].is_empty(),
            "no change word, no kind: {r:?}"
        );
    }
    assert!(
        rows.iter().any(|r| r[2].starts_with("101.8: ")
            && r[2].ends_with(": the way is removed and the wire is unfinished")),
        "{rows:?}"
    );
    shell.shutdown();
}

/// Three wires selected and one length typed: each has it, in one undo step, as the message says.
#[test]
fn a_length_typed_for_three_wires_is_set_on_each() {
    let tmp = Tmp::new("vm-length-of-three");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the sample");
    let numbers = session.wire_numbers();
    drop(session);
    let wires: Vec<String> = ["101.8", "102.8", "103.2"]
        .iter()
        .map(|n| {
            numbers
                .iter()
                .find(|(_, w)| w == n)
                .expect("a wire")
                .0
                .to_string()
        })
        .collect();
    let of_each = |s: &mut ShellModel| -> Vec<String> {
        wires
            .iter()
            .map(|w| {
                common::select_ids(s, std::slice::from_ref(w));
                let sheet = s.property_grid().sheet().expect("a sheet");
                let row = (sheet.sections.iter().flat_map(|x| &x.rows))
                    .find(|r| r.key == "connection/derived.length")
                    .expect("the row");
                ew_viewmodel::properties::value_text(row)
            })
            .collect()
    };
    let before = of_each(&mut s);
    common::select_ids(&mut s, &wires);
    let steps = s.recorded_commands().len();
    done(
        &mut s,
        "props.set",
        json!({"row": "connection/derived.length", "value": "1350"}),
    );
    assert_eq!(s.recorded_commands().len(), steps + 1, "one undo step");
    assert!(
        toasts(&s).iter().any(|t| t.contains("on 3 connections")),
        "{:?}",
        toasts(&s)
    );
    assert_eq!(of_each(&mut s), ["1350 mm"; 3]);
    // A wire whose length was typed by hand offers Edit and Reset (not Override), lets another length be typed over
    // it, and Reset brings back the routed length.
    common::select_ids(&mut s, &wires[..1]);
    assert_eq!(
        s.row_menu("connection/derived.length"),
        [
            ew_viewmodel::properties::RowMenuItem::Action(ew_viewmodel::properties::RowAction::Edit),
            ew_viewmodel::properties::RowMenuItem::Action(ew_viewmodel::properties::RowAction::Reset),
        ]
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "connection/derived.length", "value": "1450"}),
    );
    assert_eq!(of_each(&mut s)[0], "1450 mm");
    common::select_ids(&mut s, &wires[..1]);
    done(
        &mut s,
        "props.action",
        json!({"row": "connection/derived.length", "action": "reset"}),
    );
    assert_eq!(of_each(&mut s)[0], before[0]);
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(of_each(&mut s), before);
    s.shutdown();
}

/// The lamp of page 102 moved to page 104: nothing moved in the cabinet, so each of its wires keeps the length and the
/// way Route gave it (the move lost both, and the wire list printed no length); one Undo brings back what was.
#[test]
fn a_move_to_another_page_keeps_the_ways_of_the_wires() {
    let tmp = Tmp::new("vm-cabinet-route-move-page");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    let lengths = || {
        let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the sample");
        session
            .wire_numbers()
            .into_iter()
            .filter_map(|(id, number)| {
                let sheet = session.property_sheet(&[id]);
                let row = (sheet.sections.iter().flat_map(|x| &x.rows))
                    .find(|r| r.key == "connection/derived.length")?;
                let ew_api::output::RowValue::One { text, .. } = &row.value else {
                    return None;
                };
                Some((number, text.clone()))
            })
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = lengths();
    assert!(before["102.8"].ends_with("mm"), "{before:?}");
    done(&mut shell, "page.goto", json!({"folio": "102"}));
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the sample");
    let lamp = session.resolve_reference("tag:-102E1").expect("-102E1");
    drop(session);
    let symbols: Vec<String> = (shell.canvas().expect("a page").page().tables.reps.iter())
        .filter(|r| r.device == Some(lamp))
        .map(|r| r.id.to_string())
        .collect();
    common::select_ids(&mut shell, &symbols);
    done(&mut shell, "edit.move_to_page", json!({"page": "104"}));
    done(&mut shell, "preview.apply", json!({}));
    done(&mut shell, "file.save", json!({}));
    assert_eq!(lengths(), before);
    done(&mut shell, "page.goto", json!({"folio": "902"}));
    done(&mut shell, "layout.route", json!({}));
    let ways = (shell.preview_pane().entities().iter())
        .filter(|e| e.kind == "committed_route")
        .count();
    assert_eq!(ways, 0, "Route has nothing to lay");
    shell.shutdown();
}

/// A way Route changes reads its new way and the length it had: -X1031 50 mm along its rail, Route's preview names each
/// changed wire with its new length and "(was … mm)", never the way before the change as if it stayed.
#[test]
fn routes_preview_says_a_changed_way_with_its_old_length() {
    let tmp = Tmp::new("vm-cabinet-route-changed");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the sample");
    let x1031 = session
        .resolve_reference("tag:-X1031")
        .expect("-X1031")
        .to_string();
    drop(session);
    let line = std::fs::read_dir(tmp.sample_copy().join("layout"))
        .expect("the layout")
        .flat_map(|f| {
            let text = std::fs::read_to_string(f.expect("a file").path()).expect("a record file");
            text.lines().map(str::to_owned).collect::<Vec<_>>()
        })
        .find(|l| l.contains("\"$k\":\"placement\"") && l.contains(&format!("\"device\":\"{x1031}\"")))
        .expect("-X1031 placed");
    let record: serde_json::Value = serde_json::from_str(&line).expect("a record");
    let x = record["pose"]["t"][0].as_i64().expect("its place");
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "layout.move", "params": {
            "placement": record["id"],
            "pose": {"t": [x + 50_000_000, 0, 0], "q": [0, 0, 0, 1_000_000_000]},
            "mode": "free",
        }}),
    );
    if shell.property_grid().card().is_some() {
        done(&mut shell, "preview.apply", json!({}));
    }
    done(&mut shell, "layout.route", json!({}));
    let rows: Vec<String> = shell
        .preview_pane()
        .entities()
        .iter()
        .filter(|e| e.kind == "committed_route" && e.change == "changed")
        .map(|e| ew_viewmodel::preview::change_line(e)[2].clone())
        .collect();
    assert!(!rows.is_empty(), "Route changes the ways of -X1031's wires");
    assert!(
        rows.iter()
            .any(|r| r.contains(" mm (was ") && r.ends_with(" mm)")),
        "{rows:?}"
    );
    shell.shutdown();
}

/// The card's lead is one text: the wires that get a way, and a clause for the wires made on site only where there
/// are any, its words chosen by that second count (none, one, more), in both languages.
#[test]
fn the_lead_names_the_wires_made_on_site_only_where_there_are_any() {
    use ew_viewmodel::{count_key, strings};
    let lead = |lays: usize, site: usize| {
        strings::format_counts(count_key!("cabinet-route-lead"), &[lays, site], &["+CAB"])
    };
    assert_eq!(
        lead(3, 0),
        "Route: cabinet +CAB. 3 wires are routed through the ducts. Nothing has changed yet."
    );
    assert_eq!(
        lead(1, 1),
        "Route: cabinet +CAB. 1 wire is routed through the ducts. 1 is made on site. Nothing has changed yet."
    );
    assert_eq!(
        lead(3, 2),
        "Route: cabinet +CAB. 3 wires are routed through the ducts. 2 are made on site. Nothing has changed yet."
    );
    assert!(strings::set_locale("nl"));
    let (none, two) = (lead(1, 0), lead(3, 2));
    assert!(strings::set_locale("en"));
    assert_eq!(
        none,
        "Routeren: kast +CAB. 1 draad wordt door de kabelgoot geleid. Er is nog niets veranderd."
    );
    assert_eq!(
        two,
        "Routeren: kast +CAB. 3 draden worden door de kabelgoot geleid. 2 worden ter plaatse gemaakt. Er is nog niets veranderd."
    );
}

/// The toast of a step of the layout that leaves ways no longer holding, with Undo and Route.
fn says_stale_ways(shell: &ShellModel, start: &str) -> bool {
    shell.notifications().visible().iter().any(|n| {
        n.text.starts_with(start)
            && n.text.contains(" are no longer valid")
            && n.label("route") == "Route"
            && !n.label("undo").is_empty()
    })
}

/// The door lamps -104E1 and -104E2 share a wire whose way runs straight between them. -104E1 moved by a typed Centre
/// x in Properties: that way no longer holds and is drawn dashed where it was laid while a lamp at its end is
/// selected, and the toast says so with Undo and Route, as the arrows and the turn keys do; so does -104E2 dragged.
#[test]
fn a_move_typed_in_properties_or_dragged_says_the_ways_it_leaves() {
    let tmp = Tmp::new("vm-cabinet-typed-move");
    let mut shell = tmp.sample_in(Mode::Headless, true, "904");
    let lamp = |shell: &ShellModel, tag: &str| {
        shell
            .panel_tables()
            .expect("904's tables")
            .placements
            .iter()
            .find(|p| p.tag == tag)
            .unwrap_or_else(|| panic!("{tag}"))
            .clone()
    };
    let e1 = lamp(&shell, "-104E1").id;
    done(&mut shell, "select.set", json!({"ids": [e1.to_string()]}));
    assert!(
        !shell.selected_ways(0).is_empty() && shell.selected_ways(0).iter().all(|(_, stale)| !*stale),
        "{:?}",
        shell.selected_ways(0)
    );
    done(
        &mut shell,
        "props.set",
        json!({"row": "placement/derived.centre_x", "value": "160"}),
    );
    let ways = shell.selected_ways(0);
    assert!(
        !ways.is_empty() && ways.iter().any(|(_, stale)| *stale),
        "{ways:?}"
    );
    assert!(
        says_stale_ways(&shell, "Moved -104E1. The route"),
        "{:?}",
        toasts(&shell)
    );

    done(&mut shell, "edit.undo", json!({}));
    let t = shell.panel_tables().expect("904's tables");
    let before = lamp(&shell, "-104E2");
    let fp = before.footprint;
    let centre = (
        (i128::from(fp.min().x.0) + i128::from(fp.max().x.0)) / 2,
        (i128::from(fp.min().y.0) + i128::from(fp.max().y.0)) / 2,
    );
    let sheet = |p| shell.canvas().unwrap().page().snapper.page_to_sheet(t.to_page(p));
    let (from, to) = (sheet(centre), sheet((centre.0, centre.1 - 100_000_000)));
    done(&mut shell, "canvas.press", common::at(from, json!({})));
    done(&mut shell, "canvas.pointer", common::at(to, json!({})));
    done(&mut shell, "canvas.release", common::at(to, json!({})));
    assert_ne!(lamp(&shell, "-104E2").pose, before.pose, "-104E2 is dragged");
    assert!(says_stale_ways(&shell, "The route"), "{:?}", toasts(&shell));
    shell.shutdown();
}

/// Typed wires Route finds no way for: -103F1's wires given 600 mm and -103F1 taken off the plate. Their rows under
/// Entered manually say why beside the length they keep, the card names the old ways Apply removes, and the toast
/// counts them, after Apply and on Route again, where it would else say that every wire is routed.
#[test]
fn typed_wires_without_a_way_say_why_on_the_card_and_are_counted_in_the_toast() {
    let tmp = Tmp::new("vm-cabinet-typed");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    // The card with every wire, the sample having nothing due, names -103F1's wires.
    done(&mut shell, "layout.route", json!({}));
    let wires: Vec<String> = (cabinet_card(&shell).expect("the card").route.lengths.iter())
        .filter(|w| w.ends.contains("-103F1:"))
        .map(|w| w.wire.to_string())
        .collect();
    assert!(!wires.is_empty());
    done(&mut shell, "preview.cancel", json!({}));
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the sample");
    let f1 = session.resolve_reference("tag:-103F1").expect("-103F1");
    let placement = session
        .query()
        .idx()
        .placements_of_device(serde_json::from_value(json!(f1.to_string())).expect("its ID"))
        .next()
        .expect("-103F1 placed");
    drop(session);
    for (cmd, params) in [
        (
            "fields.set",
            json!({"kind": "connection", "targets": wires, "path": "overrides.length", "value": 600_000_000}),
        ),
        ("layout.remove", json!({"placement": placement.as_uuid()})),
    ] {
        done(&mut shell, "command.run", json!({"cmd": cmd, "params": params}));
    }

    done(&mut shell, "layout.route", json!({}));
    let card = cabinet_card(&shell).expect("the card");
    let groups: Vec<_> = card.columns().groups().cloned().collect();
    let typed = (groups.iter().find(|g| g.heading == "Entered manually")).expect("Entered manually");
    assert!(
        (typed.rows.iter())
            .any(|r| { r.cells[1].starts_with("keeps 600 mm · no route: -103F1 is not placed.") }),
        "{:?}",
        typed.rows
    );
    assert!(
        (groups.iter()).any(|g| g.heading.contains(" no longer valid") && g.heading.contains(" removed: ")),
        "{:?}",
        groups.iter().map(|g| &g.heading).collect::<Vec<_>>()
    );
    // The card only removes old ways: its lead says so and counts no wire as routed.
    let lead = ew_viewmodel::strings::render(&card.lead);
    assert!(lead.contains(" removed.") && !lead.contains("routed"), "{lead}");
    let counted = |shell: &ShellModel| {
        (toasts(shell).iter())
            .filter(|t| t.contains(" of +CAB keep") && t.ends_with(" no route."))
            .count()
    };
    let all_routed = |shell: &ShellModel| {
        (toasts(shell).iter())
            .filter(|t| *t == "All wires of +CAB are routed.")
            .count()
    };
    let routed_before = all_routed(&shell);
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(counted(&shell), 1, "{:?}", toasts(&shell));
    // Nothing is due now: Route says the same of them, not that every wire is routed.
    done(&mut shell, "layout.route", json!({}));
    assert!(
        counted(&shell) >= 1 && all_routed(&shell) <= routed_before,
        "{:?}",
        toasts(&shell)
    );
    assert!(cabinet_card(&shell).expect("the card").route.all);
}
