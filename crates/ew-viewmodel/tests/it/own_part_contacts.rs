// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The contacts of a part are its pieces (doc 07 §2.5): Check project counts the contacts its sheet shows, never those
//! of the starter part it came from.

use crate::common::{Tmp, cursor, done, grid_point, tables};
use crate::parts_placed_as_made::{field, place, project, reps, sheet};
use ew_viewmodel::command_bar::navigator_row_menu;
use ew_viewmodel::ew_api::{self, Session};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::ShellModel;
use serde_json::json;

const STARTER: &str = "EW-GEN-CON-1";

/// What Check project says of the devices' contacts (EW-CORE-045) in the project saved in `tmp`, in words.
fn found(s: &mut ShellModel, tmp: &Tmp) -> Vec<String> {
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.0.join("p.ew"), "test").expect("the project");
    let report = session.check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online);
    (report.findings.iter())
        .filter(|f| f.rule == "EW-CORE-045")
        .map(|f| f.message().to_string())
        .collect()
}

/// How a person comes to a contactor of his own.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Like,
    Own,
    Empty,
}

/// Adds a piece `what` with the pins `pins` on the open sheet.
fn piece(s: &mut ShellModel, what: &str, pins: &str) {
    let held = sheet(s).pieces.len();
    done(s, "parts.row", json!({"table": "pieces"}));
    field(s, &format!("pieces[{held}].what"), what);
    field(s, &format!("pieces[{held}].pins"), pins);
}

/// A contactor of one's own (a coil, four NO) by `way`, with `more` added on its sheet and, `less`, its last contact
/// taken off before; saved to My parts.
fn make(s: &mut ShellModel, way: Way, number: &str, less: bool, more: &[(&str, &str)]) {
    match way {
        Way::Like => {
            done(s, "parts.open", json!({"part": STARTER}));
            done(s, "parts.new", json!({"like": true}));
        }
        Way::Own => {
            done(s, "parts.open", json!({"part": STARTER}));
            done(s, "parts.own", json!({}));
        }
        Way::Empty => done(s, "parts.new", json!({"start": "device"})),
    }
    field(s, "manufacturer", "Walk");
    field(s, "part_number", number);
    if way == Way::Empty {
        piece(s, "ew.fn.coil", "A1, A2");
        for pins in ["1, 2", "3, 4", "5, 6", "13, 14"] {
            piece(s, "ew.fn.contact-no", pins);
        }
    }
    if less {
        let last = sheet(s).pieces.len() - 1;
        done(s, "parts.row", json!({"table": "pieces", "remove": last}));
    }
    for (what, pins) in more {
        piece(s, what, pins);
    }
    done(s, "parts.save", json!({}));
    done(s, "parts.back", json!({}));
}

const NO: (&str, &str) = ("ew.fn.contact-no", "23, 24");
const NC: (&str, &str) = ("ew.fn.contact-nc", "31, 32");

/// Draws `count` contacts `symbol` on the device `tag`, a click each from grid point `k` to the right: its undrawn ones
/// first, then more.
fn draw(s: &mut ShellModel, tag: &str, symbol: &str, count: i64, k: (i64, i64)) {
    for i in 0..count {
        done(s, "place.pick", json!({"symbol": symbol, "device": tag}));
        let p = grid_point(s, (k.0 + 4 * i, k.1));
        cursor(s, p);
        done(s, "canvas.activate", json!({"alt": true}));
        done(s, "ui.dismiss", json!({}));
    }
}

/// Places part `number` at grid point `k` and gives the tag of the new device, whatever letter its part gives it.
fn placed(s: &mut ShellModel, number: &str, k: (i64, i64)) -> String {
    let before: Vec<_> = tables(s).reps.iter().map(|r| r.id).collect();
    place(s, "the Place tool", number, Some(0), k, false).expect("placed");
    let tables = tables(s);
    let new = (tables.reps.iter())
        .find(|r| !before.contains(&r.id))
        .expect("a new symbol");
    let label = (tables.cps.iter())
        .find(|c| c.rep == new.id)
        .expect("a pin")
        .label
        .clone();
    label.split(':').next().unwrap_or_default().to_owned()
}

const DRAWN_NO: &str = "ew.iec.contact-no@qet10";
const DRAWN_NC: &str = "ew.iec.contact-nc@qet10";

/// A contact added on the sheet is the part's, and one taken off is not, whichever way a person came to the part; one
/// drawn beyond the pieces is reported with the count of the pieces.
#[test]
fn check_project_counts_the_contacts_the_sheet_shows() {
    let tmp = Tmp::new("own-contacts");
    let mut s = project(&tmp);
    let ways = [Way::Like, Way::Own, Way::Empty];
    let mut tags = Vec::new();
    for (i, way) in ways.into_iter().enumerate() {
        let (number, x) = (format!("WALK-C{i}"), 10 + 30 * i as i64);
        make(&mut s, way, &number, false, &[NO, NC]);
        let tag = placed(&mut s, &number, (x, 10));
        draw(&mut s, &tag, DRAWN_NO, 5, (x, 20));
        draw(&mut s, &tag, DRAWN_NC, 1, (x + 20, 20));
        tags.push(tag);
    }
    place(&mut s, "the Place tool", STARTER, Some(0), (10, 40), false).expect("the starter");
    assert_eq!(found(&mut s, &tmp), Vec::<String>::new());

    for (i, tag) in tags.iter().enumerate() {
        draw(&mut s, tag, DRAWN_NO, 1, (34 + 30 * i as i64, 20));
    }
    let too_many = found(&mut s, &tmp);
    assert_eq!(too_many.len(), ways.len(), "{too_many:#?}");
    for m in too_many {
        assert!(m.ends_with("Its parts have 5 NO, 1 NC and 0 changeover."), "{m}");
    }
    s.shutdown();
}

#[test]
fn a_contact_taken_off_the_sheet_is_no_more_the_parts() {
    let tmp = Tmp::new("own-contacts-less");
    let mut s = project(&tmp);
    make(&mut s, Way::Like, "WALK-C", true, &[]);
    let tag = placed(&mut s, "WALK-C", (10, 10));
    draw(&mut s, &tag, DRAWN_NO, 4, (10, 20));
    let said = found(&mut s, &tmp);
    assert!(
        said.len() == 1 && said[0].ends_with("Its parts have 3 NO, 0 NC and 0 changeover."),
        "{said:#?}"
    );
    s.shutdown();
}

/// A contact no part holds any more and that no page draws (its symbol deleted alone, a wire left on it, then another
/// part) has Delete in its Devices row's menu, which takes it away; a contact its part has, not drawn yet, does not.
#[test]
fn a_left_over_contact_no_page_draws_is_deleted_from_its_devices_row() {
    let tmp = Tmp::new("own-contacts-left");
    let mut s = project(&tmp);
    for (number, contacts) in [("WALK-TWO", &[NO, NC][..]), ("WALK-ONE", &[NO][..])] {
        done(&mut s, "parts.new", json!({"start": "device"}));
        field(&mut s, "manufacturer", "Walk");
        field(&mut s, "part_number", number);
        piece(&mut s, "ew.fn.coil", "A1, A2");
        for (what, pins) in contacts {
            piece(&mut s, what, pins);
        }
        done(&mut s, "parts.save", json!({}));
        done(&mut s, "parts.back", json!({}));
    }
    // WALK-ONE is placed too, so that the project holds it; its contact stays not drawn.
    placed(&mut s, "WALK-ONE", (10, 30));
    let before = reps(&s);
    let tag = placed(&mut s, "WALK-TWO", (10, 10));
    let coil = reps(&s)
        .into_iter()
        .find(|r| !before.contains(r))
        .expect("its coil");
    let before = reps(&s);
    draw(&mut s, &tag, DRAWN_NC, 1, (20, 20));
    let nc = reps(&s)
        .into_iter()
        .find(|r| !before.contains(r))
        .expect("its NC");
    done(&mut s, "file.save", json!({}));
    done(&mut s, "file.close", json!({}));

    let mut store = ew_api::StoreOptions::new("test");
    store.state_dir = Some(tmp.path("state"));
    let dir = tmp.0.join("p.ew");
    let options = ew_api::SessionOptions::default();
    let (mut session, _) = Session::open(&dir, store, options, ew_api::Recovery::Keep).expect("the project");
    let run = |session: &mut Session, name: &str, params: serde_json::Value| {
        let cmd = ew_api::AnyCommand {
            name: name.into(),
            params,
        };
        let plan = session.preview(&cmd);
        plan.and_then(|p| session.commit(p))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    };
    let (contact, main, device, page) = {
        let q = session.query();
        let of = |rep: &str| {
            let (_, r) = (q.reps().iter())
                .find(|(id, _)| id.to_string() == rep)
                .expect("drawn");
            (*r.functions.first().expect("a function"), r.page)
        };
        let ((contact, _), (main, page)) = (of(&nc), of(&coil));
        let device = q
            .functions()
            .get(main)
            .and_then(|f| f.device)
            .expect("its device");
        (contact, main, device, page)
    };
    let wire = json!({"a": {"cp": [contact.to_string(), 1]}, "b": {"cp": [main.to_string(), 0]},
        "page": page.to_string()});
    run(&mut session, "connection.draw", wire);
    let symbol = json!({"targets": [{"kind": "representation", "id": nc}]});
    run(&mut session, "edit.delete", symbol);
    let pick = (session.part_offers(&ew_api::PartOfferQuery {
        text: "WALK-ONE".to_owned(),
        function: Some(main.as_uuid()),
        ..Default::default()
    }))
    .into_iter()
    .find(|o| o.part_number == "WALK-ONE")
    .expect("offered")
    .pick;
    let target = ew_api::PartTarget::Devices {
        devices: vec![device.as_uuid()],
        mode: ew_api::AssignMode::Own,
    };
    let assign = session
        .part_pick_command(&target, &pick)
        .expect("the pick's command");
    run(&mut session, &assign.name, assign.params.clone());
    session.save().expect("saved");
    drop(session);

    done(&mut s, "file.open", json!({"dir": dir}));
    done(&mut s, "navigator.show", json!({"kind": "devices", "on": true}));
    let row = |s: &ShellModel, pins: &str| {
        let table = s
            .nav(NavKind::Devices)
            .and_then(|n| n.table())
            .expect("the Devices tree");
        (table.nodes.iter())
            .find(|n| n.role == NavRole::Function && n.label.contains(pins))
            .cloned()
    };
    let delete_in = |s: &ShellModel, pins: &str| {
        let node = row(s, pins).expect("a row of a contact no page draws");
        navigator_row_menu(s, NavKind::Devices, &node)
            .iter()
            .any(|i| i.id == "navigator.delete" && i.enabled)
    };
    assert!(!delete_in(&s, "23-24"), "its part has it");
    assert!(delete_in(&s, "31-32"), "no part holds it");
    let left = row(&s, "31-32").expect("the row");
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "devices", "keys": [left.key]}),
    );
    done(&mut s, "navigator.delete", json!({"kind": "devices"}));
    done(&mut s, "preview.apply", json!({}));
    assert!(row(&s, "31-32").is_none(), "taken away");
    assert_eq!(found(&mut s, &tmp), Vec::<String>::new());
    s.shutdown();
}

/// The toast of Delete counts every wire that goes with a left-over contact, on its page, on another or on none, and one
/// Undo brings all back.
#[test]
fn delete_of_a_left_over_contact_counts_its_wires_on_every_page() {
    let tmp = Tmp::new("own-contacts-wires");
    let mut s = project(&tmp);
    for (number, contacts) in [("WALK-TWO", &[NO, NC][..]), ("WALK-ONE", &[NO][..])] {
        done(&mut s, "parts.new", json!({"start": "device"}));
        field(&mut s, "manufacturer", "Walk");
        field(&mut s, "part_number", number);
        piece(&mut s, "ew.fn.coil", "A1, A2");
        for (what, pins) in contacts {
            piece(&mut s, what, pins);
        }
        done(&mut s, "parts.save", json!({}));
        done(&mut s, "parts.back", json!({}));
    }
    placed(&mut s, "WALK-ONE", (10, 30));
    let before = reps(&s);
    let tag = placed(&mut s, "WALK-TWO", (10, 10));
    let coil = (reps(&s).into_iter())
        .find(|r| !before.contains(r))
        .expect("its coil");
    let before = reps(&s);
    draw(&mut s, &tag, DRAWN_NC, 1, (20, 20));
    let nc = (reps(&s).into_iter())
        .find(|r| !before.contains(r))
        .expect("its NC");
    done(
        &mut s,
        "page.new",
        json!({"folio": "2", "type": "multi_line", "title": "Elsewhere"}),
    );
    done(&mut s, "file.save", json!({}));
    done(&mut s, "file.close", json!({}));

    let mut store = ew_api::StoreOptions::new("test");
    store.state_dir = Some(tmp.path("state"));
    let dir = tmp.0.join("p.ew");
    let options = ew_api::SessionOptions::default();
    let (mut session, _) = Session::open(&dir, store, options, ew_api::Recovery::Keep).expect("the project");
    let run = |session: &mut Session, name: &str, params: serde_json::Value| {
        let cmd = ew_api::AnyCommand {
            name: name.into(),
            params,
        };
        let plan = session.preview(&cmd);
        plan.and_then(|p| session.commit(p))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    };
    let (contact, main, device, first, second) = {
        let q = session.query();
        let of = |rep: &str| {
            let (_, r) = (q.reps().iter())
                .find(|(id, _)| id.to_string() == rep)
                .expect("drawn");
            (*r.functions.first().expect("a function"), r.page)
        };
        let ((contact, _), (main, first)) = (of(&nc), of(&coil));
        let device = (q.functions().get(main).and_then(|f| f.device)).expect("its device");
        let second = (q.pages().iter().map(|p| p.0))
            .find(|p| *p != first)
            .expect("the second page");
        (contact, main, device, first, second)
    };
    for (from, to, page) in [(0, 0, Some(first)), (1, 1, Some(second)), (0, 1, None)] {
        let wire = json!({"a": {"cp": [contact.to_string(), from]}, "b": {"cp": [main.to_string(), to]},
            "page": page.map(|p| p.to_string())});
        run(&mut session, "connection.draw", wire);
    }
    let pick = (session.part_offers(&ew_api::PartOfferQuery {
        text: "WALK-ONE".to_owned(),
        function: Some(main.as_uuid()),
        ..Default::default()
    }))
    .into_iter()
    .find(|o| o.part_number == "WALK-ONE")
    .expect("offered")
    .pick;
    let target = ew_api::PartTarget::Devices {
        devices: vec![device.as_uuid()],
        mode: ew_api::AssignMode::Own,
    };
    let assign = session
        .part_pick_command(&target, &pick)
        .expect("the pick's command");
    run(&mut session, &assign.name, assign.params.clone());
    session.save().expect("saved");
    let wires = session.query().connections().iter().count();
    drop(session);

    done(&mut s, "file.open", json!({"dir": dir}));
    done(&mut s, "select.set", json!({"ids": [nc]}));
    done(&mut s, "edit.delete_selection", json!({}));
    assert_eq!(
        s.toast().map(|t| t.text.as_str()),
        Some("3 wires connected to the deleted symbols were also deleted.")
    );
    done(&mut s, "edit.undo", json!({}));
    assert!(reps(&s).contains(&nc), "the contact is back");
    done(&mut s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&dir, "test").expect("the project");
    assert_eq!(
        session.query().connections().iter().count(),
        wires,
        "its wires too"
    );
    s.shutdown();
}
