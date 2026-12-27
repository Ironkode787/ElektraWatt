// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Incoming supply (doc 08 §14.2, §14.3, §14.5): the one form on terminals and on the pointer, the marks each at its
//! own terminal whatever side the terminal faces, their potentials in the same undo step, and the notice of a missing
//! supply. The strips are drawn in a new project, from the starter library.

use crate::common;

use common::{Tmp, at, canvas, cursor, done, form, grid_point, refused, select_ids, tables, toast};
use ew_api::output::{TableConnection, TableRep};
use ew_viewmodel::properties::{Provenance, RowValue, find_row};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use ew_viewmodel::tools::{Anchor, OverlayItem};
use serde_json::{Value, json};

fn project(tmp: &Tmp) -> ShellModel {
    tmp.new_project_in(Mode::Gui, &[("101", "multi_line", "Supply")])
}

/// Draws a strip of one terminal per name of `names`, the first at grid index `at`, the next `step` on, each turned
/// `turns` quarters.
pub(crate) fn strip(s: &mut ShellModel, names: &[&str], at: (i64, i64), step: (i64, i64), turns: usize) {
    strip_tagged(s, "-?X?", names, at, step, turns);
}

/// [`strip`] in a project whose new strip bears the tag `new` until its first terminal stands.
fn strip_tagged(
    s: &mut ShellModel,
    new: &str,
    names: &[&str],
    at: (i64, i64),
    step: (i64, i64),
    turns: usize,
) {
    done(s, "strip.new", json!({"letter": "X"}));
    let tag = |s: &ShellModel, p: (i64, i64)| {
        let all = tables(s);
        let tag = all.reps.iter().find(|r| r.terminal && r.pos == p).and_then(|r| {
            let cp = all.cps.iter().find(|c| c.rep == r.id)?;
            cp.label.split(':').next().map(str::to_owned)
        });
        tag.unwrap_or_default()
    };
    let mut strip = new.to_owned();
    for (i, name) in names.iter().enumerate() {
        let p = grid_point(s, (at.0 + step.0 * i as i64, at.1 + step.1 * i as i64));
        cursor(s, p);
        done(s, "tool.place", json!({}));
        done(
            s,
            "place.pick",
            json!({"designation": name, "strip": strip, "part": "EW-GEN-TRM-1"}),
        );
        for _ in 0..turns {
            done(s, "tool.rotate_cw", json!({}));
        }
        done(s, "canvas.activate", json!({"alt": true}));
        done(s, "ui.dismiss", json!({}));
        strip = tag(s, p);
    }
    done(s, "tool.select", json!({}));
}

/// The next row of terminals, and with it the arrows of a supply, `steps` grid steps apart.
pub(crate) fn spaced(s: &mut ShellModel, steps: &str) {
    done(
        s,
        "tool.place_terminal",
        json!({"strip": "new", "spacing": steps}),
    );
    done(s, "tool.select", json!({}));
}

/// Wires the pins `pins`, each with the next.
pub(crate) fn wire(s: &mut ShellModel, pins: &[&str]) {
    done(s, "tool.wire", json!({}));
    for pin in pins {
        done(s, "cursor.set", json!({ "pin": pin }));
        done(s, "canvas.activate", json!({}));
    }
    done(s, "tool.select", json!({}));
}

pub(crate) fn terminals(s: &ShellModel) -> Vec<TableRep> {
    tables(s).reps.iter().filter(|r| r.terminal).cloned().collect()
}

pub(crate) fn select(s: &mut ShellModel, reps: &[TableRep]) {
    let ids: Vec<String> = reps.iter().map(|r| r.id.to_string()).collect();
    select_ids(s, &ids);
}

/// The marks of the page with the wire of each, by their name.
pub(crate) fn marks(s: &ShellModel) -> Vec<(TableRep, Option<TableConnection>)> {
    let t = tables(s);
    t.reps
        .iter()
        .filter(|r| r.ip.as_ref().is_some_and(|ip| ip.external))
        .map(|r| {
            let cp = t.cps.iter().find(|c| c.rep == r.id).expect("a mark's pin");
            let wire = t.connections.iter().find(|c| cp.connections.contains(&c.id));
            (r.clone(), wire.cloned())
        })
        .collect()
}

pub(crate) fn name(r: &TableRep) -> String {
    r.ip.as_ref().map(|ip| ip.name.clone()).unwrap_or_default()
}

/// The form's rows: what each stands at, then its cells.
pub(crate) fn rows(s: &ShellModel) -> Vec<Vec<String>> {
    let table = form(s).table.expect("the conductors");
    (table.rows.iter())
        .map(|r| std::iter::once(r.key.clone()).chain(r.cells.clone()).collect())
        .collect()
}

/// The project saved and read again.
pub(crate) fn saved(tmp: &Tmp, s: &mut ShellModel) -> ew_api::Session {
    done(s, "file.save", json!({}));
    let (session, _) =
        ew_api::Session::open_read_only(&tmp.0.join("new.ew"), "test").expect("the saved project");
    session
}

/// The definitions of the project: name, type and voltage.
pub(crate) fn potentials(tmp: &Tmp, s: &mut ShellModel) -> Vec<(String, String, String)> {
    let session = saved(tmp, s);
    let q = session.query();
    let mut out: Vec<_> = (q.potential_defs().iter())
        .map(|(_, d)| {
            let kind = serde_json::to_value(&d.ptype).expect("a type");
            (
                d.name.to_string(),
                kind.as_str().unwrap_or_default().to_owned(),
                d.voltage.map(|v| v.to_string()).unwrap_or_default(),
            )
        })
        .collect();
    out.sort();
    out
}

pub(crate) fn own(rows: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    (rows.iter())
        .map(|(a, b, c)| ((*a).to_owned(), (*b).to_owned(), (*c).to_owned()))
        .collect()
}

const FIVE: [&str; 5] = ["L1", "L2", "L3", "N", "PE"];

/// The form on five terminals: filled before a person types, five marks in one group and five potentials in one undo
/// step; the undo leaves the project as it was. The form again shows them and places none.
#[test]
fn five_terminals_take_five_marks_and_their_potentials_in_one_step() {
    let tmp = Tmp::new("supply-five");
    let mut s = project(&tmp);
    strip(&mut s, &FIVE, (20, 20), (4, 0), 0);
    let all = terminals(&s);
    select(&mut s, &all);
    let before = tables(&s);
    done(&mut s, "ip.supply_in", json!({}));
    let shown = form(&s);
    let field = |n: &str| shown.fields.iter().find(|f| f.name == n).map(|f| f.value.clone());
    assert_eq!(field("system").as_deref(), Some("supply_3p"));
    assert_eq!(field("voltage").as_deref(), Some("400 V AC"));
    let cells: Vec<Vec<String>> = rows(&s).into_iter().map(|r| r[1..].to_vec()).collect();
    assert_eq!(
        cells,
        [
            ["L1", "l1", "400 V AC"],
            ["L2", "l2", "400 V AC"],
            ["L3", "l3", "400 V AC"],
            ["N", "n", ""],
            ["PE", "pe", ""],
        ]
    );
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "nothing is asked after it");
    let made = marks(&s);
    assert_eq!(made.len(), 5);
    let session = saved(&tmp, &mut s);
    let groups: std::collections::BTreeSet<_> = (made.iter())
        .map(|(r, _)| {
            let mut group = session.supply_group(r.functions[0]);
            group.push(r.functions[0]);
            group.sort();
            group
        })
        .collect();
    assert_eq!(groups.len(), 1, "one group");
    let defined = own(&[
        ("L1", "l1", "400"),
        ("L2", "l2", "400"),
        ("L3", "l3", "400"),
        ("N", "n", ""),
        ("PE", "pe", ""),
    ]);
    assert_eq!(potentials(&tmp, &mut s), defined);
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(*tables(&s), *before, "one undo takes it all back");
    assert!(potentials(&tmp, &mut s).is_empty());
    done(&mut s, "edit.redo", json!({}));
    // On terminals that have their mark the form shows what is there and changes it: L1 at 230 V, no second mark.
    select(&mut s, &all);
    done(&mut s, "ip.supply_in", json!({}));
    assert_eq!(rows(&s)[0][1..], ["L1", "l1", "400 V AC"]);
    s.set_form_table_cell(0, Some(2), "230 V AC");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert_eq!(marks(&s).len(), 5, "no second mark");
    assert_eq!(potentials(&tmp, &mut s)[0], own(&[("L1", "l1", "230")])[0]);
    s.shutdown();
}

/// Each mark stands at its own terminal: it points right, its wire starts at its tip and has one corner at most, and no
/// wire crosses another mark's name or arrow, with short names and with long ones, whatever side the strip faces.
#[test]
fn marks_stand_at_their_terminals_whatever_side_they_face() {
    for (tag, turns) in [("up", 0), ("right", 1), ("down", 2), ("left", 3)] {
        for long in [false, true] {
            let tmp = Tmp::new(&format!("supply-face-{tag}-{long}"));
            let mut s = project(&tmp);
            let step = if turns % 2 == 0 { (4, 0) } else { (0, 4) };
            strip(&mut s, &["L1", "L2", "L3"], (40, 24), step, turns);
            let all = terminals(&s);
            select(&mut s, &all);
            let names: Vec<Value> = ["L1", "L2", "L3"]
                .iter()
                .map(|n| json!({ "name": if long { format!("{n}-WORKSHOP") } else { (*n).to_owned() } }))
                .collect();
            done(&mut s, "ip.supply_in", json!({ "conductors": names }));
            let t = tables(&s);
            let made = marks(&s);
            assert_eq!(made.len(), 3, "{tag}");
            // What each mark takes: its symbol, and the room of its name left of the arrow (1.4 mm a character).
            let boxes: Vec<[i64; 4]> = (made.iter())
                .map(|(r, _)| {
                    let tip = t.cps.iter().find(|c| c.rep == r.id).unwrap().at;
                    let room = 1_400_000 * name(r).len() as i64 + 2_600_000;
                    [tip.0 - room, tip.1 - 1_200_000, tip.0, tip.1 + 1_200_000]
                })
                .collect();
            for (i, (mark, wire)) in made.iter().enumerate() {
                let wire = wire.as_ref().expect("joined to its terminal");
                let tip = t.cps.iter().find(|c| c.rep == mark.id).unwrap().at;
                assert!(
                    wire.polyline.first() == Some(&tip) || wire.polyline.last() == Some(&tip),
                    "{tag}: the wire starts at the tip"
                );
                assert!(
                    wire.polyline.len() <= 3,
                    "{tag}: one corner at most: {:?}",
                    wire.polyline
                );
                for (j, b) in boxes.iter().enumerate().filter(|(j, _)| *j != i) {
                    for leg in wire.polyline.windows(2) {
                        let (lo, hi) = (
                            (leg[0].0.min(leg[1].0), leg[0].1.min(leg[1].1)),
                            (leg[0].0.max(leg[1].0), leg[0].1.max(leg[1].1)),
                        );
                        let clear = hi.0 <= b[0] || lo.0 >= b[2] || hi.1 <= b[1] || lo.1 >= b[3];
                        assert!(clear, "{tag} long={long}: wire {i} crosses mark {j}");
                    }
                    let mine = boxes[i];
                    let apart = mine[2] <= b[0] || b[2] <= mine[0] || mine[3] <= b[1] || b[3] <= mine[1];
                    assert!(apart, "{tag} long={long}: marks {i} and {j} overlap");
                }
            }
            s.shutdown();
        }
    }
}

/// A terminal with a wire on both sides has no room for a mark: refused in words before anything is placed, whether it
/// is selected on the page or by its record, as in Terminal strips.
#[test]
fn a_terminal_wired_on_both_sides_is_refused() {
    let tmp = Tmp::new("supply-both");
    let mut s = project(&tmp);
    strip(&mut s, &["1", "2", "3"], (20, 20), (0, 8), 0);
    let mut all = terminals(&s);
    all.sort_by_key(|r| r.pos.1);
    let pin = |s: &ShellModel, r: &TableRep, low: bool| {
        let t = tables(s);
        let cps = t.cps.iter().filter(|c| c.rep == r.id);
        let cp = if low {
            cps.max_by_key(|c| c.at.1)
        } else {
            cps.min_by_key(|c| c.at.1)
        };
        cp.unwrap().label.clone()
    };
    for (a, b) in [(0, 1), (1, 2)] {
        let ends = [pin(&s, &all[a], true), pin(&s, &all[b], false)];
        wire(&mut s, &[&ends[0], &ends[1]]);
    }
    for selected in [all[1].id.to_string(), all[1].functions[0].to_string()] {
        select_ids(&mut s, &[selected]);
        let rev = s.revision();
        let reason = refused(&mut s, "ip.supply_in", json!({}));
        assert_eq!(reason, "reason-supply-both-sides");
        assert_eq!(s.revision(), rev);
    }
    s.shutdown();
}

/// Own names tell their conductors: the 0V row holds the voltage of its circuit, a name that is no conductor's word
/// leaves its conductor open, and a name the person changed is read again unless he set the row himself.
#[test]
fn own_names_fill_the_rows_and_what_is_typed_stays() {
    let tmp = Tmp::new("supply-own");
    let mut s = project(&tmp);
    done(&mut s, "supply.place", json!({}));
    s.set_form_field("system", "supply_own");
    s.set_form_field("names", "24V, 0V, FEED");
    assert_eq!(
        rows(&s),
        [
            ["24V", "l_plus", "24 V DC"],
            ["0V", "m", "24 V DC"],
            ["FEED", "", ""],
        ]
    );
    s.set_form_table_cell(2, None, "L1");
    s.set_form_field("voltage", "230 V AC");
    assert_eq!(rows(&s)[2], ["L1", "l1", "230 V AC"]);
    assert_eq!(rows(&s)[0], ["24V", "l_plus", "24 V DC"], "its own voltage");
    s.set_form_table_cell(2, Some(1), "");
    s.set_form_table_cell(2, None, "L2");
    assert_eq!(rows(&s)[2], ["L2", "l1", ""], "a row he set is his");
    // Another system brings its names and its voltage.
    s.set_form_field("system", "supply_dc");
    assert_eq!(rows(&s), [["24V", "l_plus", "24 V DC"], ["0V", "m", "24 V DC"]]);
    s.shutdown();
}

/// A name with a V alone is direct current up to 60 V and a phase above it; a name that says DC keeps saying it.
#[test]
fn a_name_of_a_mains_voltage_is_read_as_alternating_current() {
    let tmp = Tmp::new("supply-mains");
    let mut s = project(&tmp);
    done(&mut s, "supply.place", json!({}));
    s.set_form_field("system", "supply_own");
    s.set_form_field("names", "230V, 400V, 60V, 110VDC");
    assert_eq!(
        rows(&s),
        [
            ["230V", "l", "230 V AC"],
            ["400V", "l", "400 V AC"],
            ["60V", "l_plus", "60 V DC"],
            ["110VDC", "l_plus", "110 V DC"],
        ]
    );
    s.shutdown();
}

/// A pole of a direct current alone (0 V, the only conductor of a supply that comes in on another page) starts with a
/// direct voltage, by the terminal's designation, by Names and by a name typed in the row; beside a phase or with a
/// voltage typed the form's stays.
#[test]
fn a_pole_alone_starts_with_a_direct_voltage() {
    let tmp = Tmp::new("supply-pole");
    let mut s = project(&tmp);
    strip(&mut s, &["0V", "1"], (20, 20), (4, 0), 0);
    let ends = terminals(&s);
    select(&mut s, &ends[..1]);
    done(&mut s, "ip.supply_in", json!({}));
    assert_eq!(field(&s, "voltage"), "24 V DC");
    assert_eq!(rows(&s)[0][1..], ["0V", "m", "24 V DC"]);
    done(&mut s, "ui.dismiss", json!({}));
    select(&mut s, &ends[1..]);
    done(&mut s, "ip.supply_in", json!({}));
    s.set_form_table_cell(0, Some(0), "0V");
    assert_eq!(rows(&s)[0][1..], ["0V", "m", "24 V DC"]);
    done(&mut s, "ui.dismiss", json!({}));

    select_ids(&mut s, &[]);
    done(&mut s, "supply.place", json!({}));
    s.set_form_field("system", "supply_own");
    s.set_form_field("names", "0V");
    assert_eq!(field(&s, "voltage"), "24 V DC");
    assert_eq!(rows(&s), [["0V", "m", "24 V DC"]]);
    s.set_form_field("names", "0V, 48V");
    assert_eq!(rows(&s), [["0V", "m", "48 V DC"], ["48V", "l_plus", "48 V DC"]]);
    s.set_form_field("names", "0V, L1");
    assert_eq!(field(&s, "voltage"), "400 V AC");
    assert_eq!(rows(&s)[1], ["L1", "l1", "400 V AC"]);
    s.set_form_field("voltage", "12 V DC");
    s.set_form_field("names", "0V");
    assert_eq!(field(&s, "voltage"), "12 V DC", "typed");
    s.shutdown();
}

/// A voltage that does not read is refused by its row, the form stays open and nothing is placed.
#[test]
fn a_voltage_that_does_not_read_keeps_the_form() {
    let tmp = Tmp::new("supply-refused");
    let mut s = project(&tmp);
    done(&mut s, "supply.place", json!({}));
    s.set_form_table_cell(0, Some(1), "lots");
    assert_ne!(s.submit_form(), Outcome::Done);
    let error = form(&s)
        .error
        .as_ref()
        .and_then(ew_viewmodel::strings::Kept::words);
    assert_eq!(
        error.as_deref(),
        Some("L1: “lots” is not a voltage. Type a number and V, such as 24 V DC.")
    );
    assert!(marks(&s).is_empty());
    s.shutdown();
}

/// Supply… with no terminal selected floats the marks: Escape goes back to the form with what was typed, a click on the
/// free sheet places a column, and at a terminal's free side each mark stands at a terminal of its own.
#[test]
fn the_marks_float_and_escape_returns_to_the_form() {
    let tmp = Tmp::new("supply-float");
    let mut s = project(&tmp);
    strip(&mut s, &["L", "N", "PE"], (20, 20), (4, 0), 0);
    select_ids(&mut s, &[]);
    done(&mut s, "supply.place", json!({}));
    s.set_form_field("system", "supply_1p");
    s.set_form_field("location", "MCC4");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert_eq!(s.tool().name(), "supply");
    assert_eq!(ew_viewmodel::command_bar::hud(&s).tool_label, "Supply");
    // On the pointer each name stands left of its own arrow, as it prints.
    let at_grid = grid_point(&s, (40, 40));
    cursor(&mut s, at_grid);
    let mut names = Vec::new();
    let mut lefts = std::collections::BTreeSet::new();
    for item in &s.tool_overlay().items {
        if let OverlayItem::Label { at, text, anchor } = item {
            let Anchor::Beyond { towards } = anchor else {
                panic!("{text}: {anchor:?}")
            };
            assert!(towards.0 < at.0 && towards.1 == at.1, "{text}");
            lefts.insert(at.1);
            names.push(text.clone());
        }
    }
    assert_eq!(names, ["L", "N", "PE"]);
    assert_eq!(lefts.len(), 3, "each in its own line");
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.tool().name(), "select");
    let field = |s: &ShellModel, n: &str| form(s).fields.iter().find(|f| f.name == n).unwrap().value.clone();
    assert_eq!(field(&s, "location"), "MCC4");
    assert_eq!(s.submit_form(), Outcome::Done);
    let free = tables(&s)
        .cps
        .iter()
        .filter(|c| c.label.contains(":L"))
        .min_by_key(|c| c.at.1)
        .unwrap()
        .clone();
    let on = s.canvas().unwrap().page().snapper.page_to_sheet(free.at);
    done(&mut s, "canvas.pointer", at(on, json!({})));
    assert_eq!(
        canvas(&s)["ghost"]["joins"].as_array().map(Vec::len),
        Some(3),
        "one at each"
    );
    done(&mut s, "canvas.press", at(on, json!({})));
    let made = marks(&s);
    assert_eq!(made.len(), 3);
    assert!(
        made.iter().all(|(_, wire)| wire.is_some()),
        "each joined to its terminal"
    );
    assert_eq!(s.tool().name(), "select");
    let defined = own(&[("L", "l", "230"), ("N", "n", ""), ("PE", "pe", "")]);
    assert_eq!(potentials(&tmp, &mut s), defined);
    done(&mut s, "edit.undo", json!({}));
    assert!(
        marks(&s).is_empty() && potentials(&tmp, &mut s).is_empty(),
        "one step"
    );
    s.shutdown();
}

/// The notice comes with the first wire on a breaker no supply reaches, its Supply… opens the form on the strip that
/// feeds it, and it goes when the marks stand; its cross hides it for the project. A project without a protective device
/// is never told.
#[test]
fn the_notice_stands_until_a_supply_reaches_the_breaker() {
    let tmp = Tmp::new("supply-notice");
    let mut s = project(&tmp);
    strip(&mut s, &["L1", "L2", "L3"], (20, 20), (4, 0), 0);
    assert_eq!(s.supply_notice(), None);
    let p = grid_point(&s, (20, 34));
    cursor(&mut s, p);
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-MCB-3"}));
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(s.supply_notice(), None, "no wire yet");
    let t = tables(&s);
    let low = t
        .cps
        .iter()
        .filter(|c| c.label.contains(":L1"))
        .max_by_key(|c| c.at.1)
        .unwrap();
    let pole = t.cps.iter().find(|c| c.label.ends_with("F1:1")).unwrap();
    let (low, pole) = (low.label.clone(), pole.label.clone());
    wire(&mut s, &[&low, &pole]);
    let told = s.supply_notice().expect("the notice");
    assert!(
        told.starts_with("-101F1 is not connected to a supply yet"),
        "{told}"
    );
    done(&mut s, "supply.unfed", json!({}));
    let at: Vec<String> = rows(&s).into_iter().map(|r| r[1].clone()).collect();
    assert_eq!(at, ["L1", "L2", "L3"], "the strip's phases with it");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert_eq!(s.supply_notice(), None, "fed");
    // Its output has no wire yet, so no supply is missing there.
    done(&mut s, "potential.show", json!({"at": "-101F1:2"}));
    let sheet = s.property_grid().sheet().expect("the potential");
    let (_, fed) = find_row(sheet, "potential_def/derived.fed_from").expect("Fed from");
    assert!(
        matches!(&fed.value, RowValue::One { text, .. } if text == "nothing yet, no wire is connected to this pin"),
        "{:?}",
        fed.value
    );
    assert!(fed.link.is_none(), "{:?}", fed.link);
    done(&mut s, "edit.undo", json!({}));
    assert!(s.supply_notice().is_some());
    done(&mut s, "supply.hide_notice", json!({}));
    assert_eq!(s.supply_notice(), None, "closed for this project");
    s.shutdown();
}

/// The finding's fix and the notice go to the strip of an unfed breaker from a layout page too, where they were refused
/// as if they drew on it; with no such terminal the marks would float over the layout, which is refused in its words.
#[test]
fn the_missing_supply_is_reached_from_a_layout_page() {
    let tmp = Tmp::new("supply-from-layout");
    let mut s = project(&tmp);
    let p = grid_point(&s, (20, 34));
    cursor(&mut s, p);
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-MCB-3"}));
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    let layout = json!({"folio": "900", "type": "panel_layout", "title": "Panel"});
    done(&mut s, "page.new", layout);
    done(&mut s, "page.goto", json!({"folio": "900"}));
    let Outcome::Refused { reason } = s.dispatch("supply.unfed", &json!({})) else {
        panic!("no terminal the supply could come in at");
    };
    assert!(reason.english().contains("layout"), "{}", reason.english());
    done(&mut s, "page.goto", json!({"folio": "101"}));
    strip(&mut s, &["L1"], (20, 20), (4, 0), 0);
    let pins = |s: &ShellModel, end: &str| {
        let of = tables(s)
            .cps
            .iter()
            .filter(|c| c.label.contains(end))
            .cloned()
            .collect::<Vec<_>>();
        of.into_iter().max_by_key(|c| c.at.1).expect("a pin").label
    };
    let (low, pole) = (pins(&s, ":L1"), pins(&s, "F1:1"));
    wire(&mut s, &[&low, &pole]);
    done(&mut s, "page.goto", json!({"folio": "900"}));
    done(&mut s, "supply.unfed", json!({}));
    assert_eq!(rows(&s).len(), 1, "the form on the strip's terminal");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert_eq!(marks(&s).len(), 1, "on its page");
    s.shutdown();
}

/// What the row `path` of the one wire at the pin `pin` shows, and whether it was set by hand.
pub(crate) fn wire_row(s: &mut ShellModel, pin: &str, path: &str) -> (String, bool) {
    let wires: Vec<String> = (tables(s).cps.iter())
        .filter(|c| c.label == pin)
        .flat_map(|c| c.connections.iter().map(ToString::to_string))
        .collect();
    assert_eq!(wires.len(), 1, "one wire at {pin}");
    select_ids(s, &wires);
    let (_, row) = find_row(s.property_grid().sheet().expect("the wire"), path).expect("its row");
    let RowValue::One { text, .. } = &row.value else {
        panic!("{:?}", row.value);
    };
    let by_hand = matches!(row.provenance, Provenance::Overridden { .. });
    (text.clone(), by_hand)
}

/// A supply that becomes known gives its wires the colour profile's colours, and leaves a wire's colour and size that a
/// person set by hand as they were set.
#[test]
fn a_colour_and_a_size_set_by_hand_stay_when_the_supply_becomes_known() {
    const COLOUR: &str = "connection/derived.colour";
    const SIZE: &str = "connection/derived.csa";
    let tmp = Tmp::new("supply-by-hand");
    // The sample's own colour profile says a 24 V DC return is white.
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(
        &mut s,
        "page.new",
        json!({"folio": "190", "type": "multi_line", "section": "1"}),
    );
    done(&mut s, "page.goto", json!({"folio": "190"}));
    strip_tagged(&mut s, "-X??", &["L+", "M"], (20, 20), (4, 0), 0);
    let supply = terminals(&s);
    strip_tagged(&mut s, "-X??", &["1"], (24, 34), (4, 0), 0);
    strip_tagged(&mut s, "-X??", &["1"], (24, 48), (4, 0), 0);
    let pins: Vec<String> = {
        let t = tables(&s);
        let mut at: Vec<_> = (t.cps.iter())
            .filter(|c| c.at.0 == grid_point(&s, (24, 0)).0)
            .map(|c| (c.at.1, c.label.clone()))
            .collect();
        at.sort();
        at.into_iter().map(|(_, label)| label).collect()
    };
    let [_, out, a, b, c, _] = pins.as_slice() else {
        panic!("three terminals, one under the other: {pins:?}");
    };
    wire(&mut s, &[out, a]);
    wire(&mut s, &[b, c]);
    let before = wire_row(&mut s, a, COLOUR);
    assert_eq!(wire_row(&mut s, c, COLOUR), before, "both by the same rule");
    for (row, value) in [(COLOUR, "RD"), (SIZE, "1.5")] {
        done(&mut s, "props.set", json!({"row": row, "value": value}));
    }
    let set = [wire_row(&mut s, c, COLOUR), wire_row(&mut s, c, SIZE)];
    assert!(set.iter().all(|(_, by_hand)| *by_hand), "{set:?}");

    select(&mut s, &supply);
    done(&mut s, "ip.supply_in", json!({"system": "supply_dc"}));
    assert_eq!(s.submit_form(), Outcome::Done);
    let said = toast(&s);
    assert!(
        said.contains(" changed from ") && said.contains(" to WH"),
        "{said}"
    );
    let now = wire_row(&mut s, a, COLOUR);
    assert!(
        now.0.starts_with("WH") && now != before,
        "{before:?} became {now:?}"
    );
    assert_eq!([wire_row(&mut s, c, COLOUR), wire_row(&mut s, c, SIZE)], set);
    s.shutdown();
}

fn field(s: &ShellModel, name: &str) -> String {
    let form = form(s);
    let f = form.fields.iter().find(|f| f.name == name).expect("the field");
    f.value.clone()
}

/// The form's Voltage reaches its rows also after it was emptied, and by every letter; a row a person set keeps what he
/// set, N and PE stay without one, and a voltage that no row takes is said.
#[test]
fn the_voltage_reaches_its_rows_through_an_empty_field() {
    let tmp = Tmp::new("supply-voltage");
    let mut s = project(&tmp);
    done(&mut s, "supply.place", json!({}));
    let volts = |s: &ShellModel| -> Vec<String> { rows(s).into_iter().map(|r| r[2].clone()).collect() };
    s.set_form_table_cell(2, Some(1), "110 V AC");
    let mut typed = "400 V AC".to_owned();
    while typed.pop().is_some() {
        s.set_form_field("voltage", &typed);
    }
    for c in "230 V AC".chars() {
        typed.push(c);
        s.set_form_field("voltage", &typed);
    }
    assert_eq!(volts(&s), ["230 V AC", "230 V AC", "110 V AC", "", ""]);
    let untaken = "This voltage does not apply to any conductor below. Enter it in the row of the conductor.";
    assert_ne!(form(&s).note("voltage"), Some(untaken));
    // A phase the person emptied stays empty.
    s.set_form_table_cell(1, Some(1), "");
    s.set_form_field("voltage", "");
    s.set_form_field("voltage", "24 V DC");
    assert_eq!(
        volts(&s),
        ["", "", "110 V AC", "", ""],
        "no phase has a direct voltage"
    );
    assert_eq!(form(&s).note("voltage"), Some(untaken));
    s.set_form_field("voltage", "400 V AC");
    assert_eq!(volts(&s), ["400 V AC", "", "110 V AC", "", ""]);
    s.shutdown();
}

/// On marks that stand the form's Voltage is what they hold, and another one typed there reaches them.
#[test]
fn the_voltage_starts_from_what_the_marks_hold() {
    let tmp = Tmp::new("supply-voltage-held");
    let mut s = project(&tmp);
    strip(&mut s, &FIVE, (20, 20), (4, 0), 0);
    let all = terminals(&s);
    select(&mut s, &all);
    done(&mut s, "ip.supply_in", json!({"voltage": "230 V AC"}));
    assert_eq!(potentials(&tmp, &mut s)[0], own(&[("L1", "l1", "230")])[0]);
    done(&mut s, "ip.supply_in", json!({}));
    assert_eq!(field(&s, "voltage"), "230 V AC");
    s.set_form_field("voltage", "110 V AC");
    assert_eq!(s.submit_form(), Outcome::Done);
    let volts: Vec<String> = potentials(&tmp, &mut s).into_iter().map(|p| p.2).collect();
    assert_eq!(volts, ["110", "110", "110", "", ""]);
    done(&mut s, "edit.undo", json!({}));
    assert!(toast(&s).starts_with("Undone: Change supply"), "{}", toast(&s));
    s.shutdown();
}

/// The supply comes in on the field side of a strip nothing is wired to yet: its terminals turn to the marks' wires, as
/// they do to a wire drawn by hand, in the same step.
#[test]
fn a_new_strip_turns_its_field_side_to_the_supply() {
    let tmp = Tmp::new("supply-turn");
    let mut s = project(&tmp);
    strip(&mut s, &FIVE, (20, 20), (4, 0), 0);
    let all = terminals(&s);
    let before = tables(&s);
    let turned_wrong = |s: &mut ShellModel| {
        let session = saved(&tmp, s);
        let report = session.check(session.online_scheme(), ew_api::checks::CheckMode::Online);
        (report.findings.iter())
            .filter(|f| f.rule == "EW-TERM-007")
            .count()
    };
    select(&mut s, &all);
    done(&mut s, "ip.supply_in", json!({"system": "supply_3p"}));
    assert_eq!(turned_wrong(&mut s), 0);
    let t = tables(&s);
    let clamps: std::collections::BTreeSet<_> = (t.cps.iter())
        .filter(|c| c.side.is_some() && !c.connections.is_empty())
        .map(|c| c.side)
        .collect();
    assert_eq!(clamps.len(), 1, "every mark at the same side: {clamps:?}");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(*tables(&s), *before, "in the same step");
    assert!(toast(&s).starts_with("Undone: Place supply"), "{}", toast(&s));
    // The marks that float do the same.
    done(&mut s, "tool.select", json!({}));
    select_ids(&mut s, &[]);
    done(&mut s, "supply.place", json!({"system": "supply_3p"}));
    let first = free_side(&s, ":L1");
    done(&mut s, "canvas.press", at(first, json!({})));
    assert_eq!(marks(&s).len(), 5);
    assert_eq!(turned_wrong(&mut s), 0);
    s.shutdown();
}

/// The upper side of the terminal whose label holds `label`, on the sheet.
fn free_side(s: &ShellModel, label: &str) -> (i64, i64) {
    let t = tables(s);
    let side = (t.cps.iter())
        .filter(|c| c.label.contains(label) && c.side.is_some())
        .min_by_key(|c| c.at.1)
        .expect("the terminal");
    s.canvas().unwrap().page().snapper.page_to_sheet(side.at)
}

/// Five conductors on a strip of three: three marks, each at a terminal of its own, and the two without one are named;
/// the form says it before. A column whose marks would stand at both sides of one terminal is refused.
#[test]
fn two_marks_never_join_one_terminal() {
    let tmp = Tmp::new("supply-few");
    let mut s = project(&tmp);
    strip(&mut s, &["1", "2", "3"], (20, 20), (4, 0), 0);
    let all = terminals(&s);
    let joined = |s: &ShellModel| -> Vec<Vec<String>> {
        let t = tables(s);
        let ends = |r: &TableRep| -> Vec<_> {
            let cps = t.cps.iter().filter(|c| c.rep == r.id);
            cps.flat_map(|c| c.connections.clone()).collect()
        };
        let made = marks(s);
        (terminals(s).iter())
            .map(|r| {
                let mut at: Vec<String> = (made.iter())
                    .filter(|(m, _)| ends(m).iter().any(|w| ends(r).contains(w)))
                    .map(|(m, _)| name(m))
                    .collect();
                at.sort();
                at
            })
            .collect()
    };
    let three = [["L1"], ["L2"], ["L3"]];
    let left = "N and PE are not placed. There is no free terminal for them.";
    spaced(&mut s, "2");
    select_ids(&mut s, &[]);
    done(&mut s, "supply.place", json!({"system": "supply_3p"}));
    let first = free_side(&s, ":1");
    done(&mut s, "canvas.pointer", at(first, json!({})));
    done(&mut s, "canvas.press", at(first, json!({})));
    let mut at_each = joined(&s);
    at_each.sort();
    assert_eq!(at_each, three);
    assert!(marks(&s).len() == 3 && toast(&s).contains(left), "{}", toast(&s));
    // Again at the wired side: the first mark on it would leave the second the other side of that terminal, two grid
    // steps on.
    done(&mut s, "supply.place", json!({"system": "supply_3p"}));
    let rev = s.revision();
    let wired = free_side(&s, ":1");
    let _ = s.dispatch("canvas.press", &at(wired, json!({})));
    assert!(toast(&s).contains("would both be at"), "{}", toast(&s));
    assert_eq!(s.revision(), rev);
    assert_eq!(marks(&s).len(), 3);
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "edit.undo", json!({}));
    assert!(marks(&s).is_empty());
    // The form on the three terminals shows which conductors have none.
    select(&mut s, &all);
    done(&mut s, "ip.supply_in", json!({}));
    s.set_form_field("system", "supply_3p");
    let stands: Vec<(bool, String)> = rows(&s)
        .into_iter()
        .map(|r| (r[0] == "not placed", r[1].clone()))
        .collect();
    let shown: Vec<(bool, &str)> = stands.iter().map(|(n, t)| (*n, t.as_str())).collect();
    assert_eq!(
        shown,
        [
            (false, "L1"),
            (false, "L2"),
            (false, "L3"),
            (true, "N"),
            (true, "PE")
        ]
    );
    assert_eq!(s.submit_form(), Outcome::Done);
    let mut at_each = joined(&s);
    at_each.sort();
    assert_eq!(at_each, three);
    assert!(toast(&s).contains(left), "{}", toast(&s));
    s.shutdown();
}

/// Supply… with terminals selected opens the form on them; where one of them has no room for a mark the marks float, as
/// the words of that refusal say.
#[test]
fn supply_with_terminals_selected_opens_on_them() {
    let tmp = Tmp::new("supply-selected");
    let mut s = project(&tmp);
    strip(&mut s, &["1", "2", "3"], (20, 20), (0, 8), 0);
    let mut all = terminals(&s);
    all.sort_by_key(|r| r.pos.1);
    select(&mut s, &all[..1]);
    done(&mut s, "supply.place", json!({}));
    assert_eq!(form(&s).action, "ip.supply_in");
    assert_eq!(rows(&s).len(), 1);
    done(&mut s, "ui.dismiss", json!({}));
    for pair in [[0, 1], [1, 2]] {
        let t = tables(&s);
        let side = |i: usize, low: bool| {
            let mut cps: Vec<_> = t.cps.iter().filter(|c| c.rep == all[i].id).collect();
            cps.sort_by_key(|c| c.at.1);
            cps[if low { cps.len() - 1 } else { 0 }].label.clone()
        };
        let ends = [side(pair[0], true), side(pair[1], false)];
        wire(&mut s, &[&ends[0], &ends[1]]);
    }
    select(&mut s, &all[1..2]);
    done(&mut s, "supply.place", json!({}));
    assert_eq!(form(&s).action, "supply.place");
    s.shutdown();
}
