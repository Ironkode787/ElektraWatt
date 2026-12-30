// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The contacts of a part are its pieces (doc 07 §2.5): Check project counts the contacts its sheet shows, never those
//! of the starter part it came from.

use crate::common::{Tmp, cursor, done, grid_point, tables};
use crate::parts_placed_as_made::{field, place, project, sheet};
use ew_viewmodel::ew_api::{self, Session};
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
/// drawn beyond the pieces is reported with the count of the pieces and by its pins.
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
    let ending = |end: &str| too_many.iter().filter(|m| m.ends_with(end)).count();
    let counted = ending("Its parts have 5 NO, 1 NC and 0 changeover.");
    let named = ending("that its parts do not have.");
    assert_eq!(
        (too_many.len(), counted, named),
        (2 * ways.len(), ways.len(), ways.len()),
        "{too_many:#?}"
    );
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
        said.len() == 2 && (said.iter()).any(|m| m.ends_with("Its parts have 3 NO, 0 NC and 0 changeover.")),
        "{said:#?}"
    );
    s.shutdown();
}
