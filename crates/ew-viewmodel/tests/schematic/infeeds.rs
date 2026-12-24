// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An infeed is not a potential (doc 08 §14.1): one conductor comes in at as many places as it does, each with its own
//! origin, and another conductor is refused where it would meet it, by the form and by the tool in the same words. Each
//! test bears the number of its rule. The strips are drawn in a new project, from the starter library.

use crate::common;
use crate::supply_form::{marks, name, own, potentials, rows, saved, select, strip, terminals, wire};

use common::{Tmp, at, cursor, done, form, grid_point, select_ids, tables, toast};
use ew_api::output::{TableCp, TableRep};
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use ew_viewmodel::tools::{MarkerKind, OverlayItem};
use serde_json::{Value, json};

/// Pages 101 and 102, the first on show.
pub(crate) fn project(tmp: &Tmp) -> ShellModel {
    let pages = [("101", "multi_line", "Supply"), ("102", "multi_line", "UPS")];
    let mut s = tmp.new_project_in(Mode::Gui, &pages);
    goto(&mut s, "101");
    s
}

pub(crate) fn goto(s: &mut ShellModel, folio: &str) {
    done(s, "page.goto", json!({ "folio": folio }));
}

/// The clamps the terminal symbol `rep` draws, the upper first.
pub(crate) fn clamps(s: &ShellModel, rep: &TableRep) -> Vec<TableCp> {
    let mut cps: Vec<_> = tables(s)
        .cps
        .iter()
        .filter(|c| c.rep == rep.id)
        .cloned()
        .collect();
    cps.sort_by_key(|c| (c.at.1, c.at.0));
    cps
}

/// The terminals that stand in the grid row `y`, left to right.
fn row(s: &ShellModel, y: i64) -> Vec<TableRep> {
    let y = grid_point(s, (0, y)).1;
    let mut reps: Vec<_> = terminals(s).into_iter().filter(|r| r.pos.1 == y).collect();
    reps.sort_by_key(|r| r.pos.0);
    reps
}

/// An interruption point `name` dropped on the pin `pin`, of the direction `direction`.
pub(crate) fn point(s: &mut ShellModel, name: &str, pin: &TableCp, direction: &str) {
    done(s, "tool.ip", json!({}));
    done(s, "ip.name", json!({ "text": name }));
    done(s, "tool.ip_direction", json!({ "direction": direction }));
    on_pin(s, pin);
    done(s, "canvas.activate", json!({}));
    done(s, "tool.select", json!({}));
}

/// Moves the armed Interruption tool so that its point's pin lies on `pin`.
fn on_pin(s: &mut ShellModel, pin: &TableCp) {
    cursor(s, pin.at);
    let ghost = common::canvas(s)["ghost"].clone();
    let pos = (
        ghost["at_nm"][0].as_i64().expect("a place"),
        ghost["at_nm"][1].as_i64().expect("a place"),
    );
    let overlay = s.tool_overlay();
    let own = (overlay.items.iter()).find_map(|i| match i {
        OverlayItem::Marker {
            at,
            kind: MarkerKind::Cp,
        } => Some(*at),
        _ => None,
    });
    let own = s
        .canvas()
        .unwrap()
        .page()
        .snapper
        .sheet_to_page(own.expect("its pin"));
    cursor(s, (pin.at.0 - own.0 + pos.0, pin.at.1 - own.1 + pos.1));
}

/// The Supply tool with `params`, then a click on the page point `p`: what the click gives.
pub(crate) fn float(s: &mut ShellModel, params: Value, p: (i64, i64)) -> Outcome {
    select_ids(s, &[]);
    done(s, "supply.place", params);
    let p = s.canvas().unwrap().page().snapper.page_to_sheet(p);
    done(s, "canvas.pointer", at(p, json!({})));
    s.dispatch("canvas.press", &at(p, json!({})))
}

/// The marks off the pointer, and the form they went back to closed.
fn put_away(s: &mut ShellModel) {
    done(s, "ui.dismiss", json!({}));
    done(s, "ui.dismiss", json!({}));
}

/// Each mark of the page: its name and its origin as the drawing prints it, by its name.
pub(crate) fn origins(s: &mut ShellModel) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (rep, _) in marks(s) {
        select(s, std::slice::from_ref(&rep));
        let (place, device) = (
            shown(s, "function/derived.supply_place"),
            shown(s, "function/derived.supply_device"),
        );
        out.push((name(&rep), format!("+{place} / {device}")));
    }
    out.sort();
    select_ids(s, &[]);
    out
}

/// What the row `key` of Properties shows.
pub(crate) fn shown(s: &ShellModel, key: &str) -> String {
    let sheet = s.property_grid().sheet().expect("a sheet");
    match &find_row(sheet, key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .1
        .value
    {
        RowValue::One { text, .. } => text.clone(),
        _ => String::new(),
    }
}

/// What Fed from of the potential at the clamp `cp` reads.
pub(crate) fn fed_from(s: &mut ShellModel, cp: &TableCp) -> String {
    done(s, "potential.show", json!({ "at": cp.label }));
    shown(s, "potential_def/derived.fed_from")
}

/// The errors of the check, by their rule.
pub(crate) fn errors(tmp: &Tmp, s: &mut ShellModel) -> Vec<String> {
    let session = saved(tmp, s);
    let report = session.check(session.online_scheme(), ew_api::checks::CheckMode::Online);
    let error = |f: &&ew_api::checks::Finding| f.is_open() && f.severity.name() == "error";
    (report.findings.iter())
        .filter(error)
        .map(|f| format!("{}: {} {}", f.rule, f.subject_english(), f.message()))
        .collect()
}

fn ups() -> Value {
    json!({
        "system": "supply_own",
        "conductors": [
            {"name": "L1.2", "conductor": "l1", "voltage": "230 V AC"},
            {"name": "N.2", "conductor": "n"},
            {"name": "PE"},
        ],
        "location": "UPS",
        "device": "-G9",
    })
}

fn three() -> Value {
    json!({"system": "supply_own", "names": "L1, N, PE", "voltage": "230 V AC", "location": "Supply", "device": "-X0"})
}

pub(crate) const X0: &str = "+Supply / -X0";
pub(crate) const G9: &str = "+UPS / -G9";

/// The drawing of the review: L1, N and PE from +Supply / -X0 on the strip of page 101, whose PE runs by an
/// interruption point to the third terminal of the strip of page 102. Page 102 is on show.
fn two_pages(tmp: &Tmp) -> ShellModel {
    let mut s = project(tmp);
    strip(&mut s, &["L1", "N", "PE"], (30, 20), (4, 0), 0);
    let first = row(&s, 20);
    let l1 = clamps(&s, &first[0])[0].at;
    assert_eq!(float(&mut s, three(), l1), Outcome::Done, "{}", toast(&s));
    let pe = clamps(&s, &first[2])
        .into_iter()
        .find(|c| c.connections.is_empty());
    point(&mut s, "PE", &pe.expect("PE's free side"), "source");
    goto(&mut s, "102");
    strip(&mut s, &["1", "2", "PE"], (30, 20), (4, 0), 0);
    let pe = clamps(&s, &row(&s, 20)[2])[1].clone();
    point(&mut s, "PE", &pe, "target");
    s
}

/// The project's definitions of the two supplies.
fn both() -> Vec<(String, String, String)> {
    let mut all = own(&[
        ("L1", "l1", "230"),
        ("N", "n", ""),
        ("PE", "pe", ""),
        ("L1.2", "l1", "230"),
        ("N.2", "n", ""),
    ]);
    all.sort();
    all
}

/// The potential's PE comes in a second time, with its own origin: placed by the tool, said once, nothing of the
/// potential changed, no error of the check; Fed from reads both; one Undo takes it back.
#[test]
fn r1_r5_r12_the_common_earth_of_a_second_supply_comes_in_again() {
    let tmp = Tmp::new("infeeds-r1");
    let mut s = two_pages(&tmp);
    let before = potentials(&tmp, &mut s);
    let page = tables(&s);
    let here = row(&s, 20);
    let first = clamps(&s, &here[0])[0].at;
    assert_eq!(float(&mut s, ups(), first), Outcome::Done, "{}", toast(&s));
    let said = toast(&s);
    assert!(said.starts_with("PE already comes in elsewhere"), "{said}");
    assert!(!said.contains("L1.2") && !said.contains("N.2"), "{said}");
    let got: Vec<_> = origins(&mut s);
    let from = |n: &str| (n.to_owned(), G9.to_owned());
    assert_eq!(got, [from("L1.2"), from("N.2"), from("PE")]);
    assert_eq!(
        before,
        own(&[("L1", "l1", "230"), ("N", "n", ""), ("PE", "pe", "")])
    );
    assert_eq!(potentials(&tmp, &mut s), both(), "PE is as it was");
    assert_eq!(errors(&tmp, &mut s), Vec::<String>::new());
    // R13: the common earth names both, the first drawn first.
    let pe = clamps(&s, &here[2])[1].clone();
    assert_eq!(fed_from(&mut s, &pe), format!("{X0}, {G9}"));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(*tables(&s), *page);
    assert_eq!(potentials(&tmp, &mut s), before);
    done(&mut s, "edit.redo", json!({}));
    assert_eq!(potentials(&tmp, &mut s), both());
    // R10: the first keeps its own.
    goto(&mut s, "101");
    assert!(origins(&mut s).iter().all(|(_, from)| from == X0));
    s.shutdown();
}

/// The same two supplies with both strips on one page, the earths joined by a wire: no terminal is passed over for what
/// its potential holds (R8).
#[test]
fn r8_both_strips_on_one_page_take_all_three() {
    let tmp = Tmp::new("infeeds-r8");
    let mut s = project(&tmp);
    strip(&mut s, &["L1", "N", "PE"], (30, 20), (4, 0), 0);
    strip_below(&mut s);
    let (upper, lower) = (row(&s, 20), row(&s, 40));
    let l1 = clamps(&s, &upper[0])[0].at;
    assert_eq!(float(&mut s, three(), l1), Outcome::Done, "{}", toast(&s));
    let ends = [&clamps(&s, &upper[2])[1], &clamps(&s, &lower[2])[1]].map(|c| c.label.clone());
    wire(&mut s, &[&ends[0], &ends[1]]);
    let first = clamps(&s, &lower[0])[0].at;
    assert_eq!(float(&mut s, ups(), first), Outcome::Done, "{}", toast(&s));
    assert!(!toast(&s).contains("not placed"), "{}", toast(&s));
    assert_eq!(marks(&s).len(), 6);
    assert_eq!(potentials(&tmp, &mut s), both());
    assert_eq!(errors(&tmp, &mut s), Vec::<String>::new());
    s.shutdown();
}

fn strip_below(s: &mut ShellModel) {
    select_ids(s, &[]);
    strip(s, &["1", "2", "PE"], (30, 40), (4, 0), 0);
}

/// A strip drawn as a column takes its conductors downwards from the terminal pointed at (R8).
#[test]
fn r8_a_strip_drawn_as_a_column_takes_all_three() {
    for turns in [0, 1] {
        let tmp = Tmp::new(&format!("infeeds-column-{turns}"));
        let mut s = project(&tmp);
        strip(&mut s, &["1", "2", "3"], (40, 20), (0, 8), turns);
        let mut all = terminals(&s);
        all.sort_by_key(|r| r.pos.1);
        let top = clamps(&s, &all[0])[0].at;
        assert_eq!(float(&mut s, three(), top), Outcome::Done, "{}", toast(&s));
        let made = marks(&s);
        assert_eq!(made.len(), 3, "turned {turns}: {}", toast(&s));
        let mut names: Vec<_> = (made.iter()).map(|(r, _)| (r.pos.1, name(r))).collect();
        names.sort();
        let names: Vec<_> = names.into_iter().map(|(_, n)| n).collect();
        assert_eq!(names, ["L1", "N", "PE"], "turned {turns}");
        assert_eq!(errors(&tmp, &mut s), Vec::<String>::new());
        s.shutdown();
    }
}

/// A place takes one infeed: the form there changes it and places none, and the tool at the other clamp of that terminal
/// is refused.
#[test]
fn r2_a_place_takes_one_infeed() {
    let tmp = Tmp::new("infeeds-r2");
    let mut s = project(&tmp);
    strip(&mut s, &["PE"], (30, 20), (4, 0), 0);
    let all = terminals(&s);
    let pe = json!({"system": "supply_own", "names": "PE"});
    let up = clamps(&s, &all[0])[0].at;
    assert_eq!(float(&mut s, pe.clone(), up), Outcome::Done);
    select(&mut s, &all);
    done(&mut s, "ip.supply_in", json!({}));
    assert_eq!(form(&s).ok_key.as_str(), "dialog-apply");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert_eq!(marks(&s).len(), 1);
    let free = clamps(&s, &all[0]).into_iter().find(|c| c.connections.is_empty());
    let rev = s.revision();
    let _ = float(&mut s, pe, free.expect("the other clamp").at);
    let said = toast(&s);
    assert!(said.starts_with("PE cannot come in at -"), "{said}");
    assert!(said.contains("PE comes in there already"), "{said}");
    assert_eq!(s.revision(), rev);
    s.shutdown();
}

/// Another conductor is refused whole, by the tool and by the form in the same words, before anything is placed: by its
/// name, by its type and by its voltage.
#[test]
fn r4_r6_another_conductor_is_refused_by_both_in_the_same_words() {
    let cases = [
        // What comes in first, and then on the same potential; how the refusal starts.
        (
            "PE",
            "pe",
            "",
            "24V",
            "l_plus",
            "24 V DC",
            Some("24V would come in at "),
        ),
        (
            "L1",
            "l1",
            "230 V AC",
            "L1",
            "l2",
            "230 V AC",
            Some("L1 comes in as L2"),
        ),
        (
            "24V",
            "l_plus",
            "24 V DC",
            "24V",
            "l_plus",
            "48 V DC",
            Some("24V comes in with 48 V DC"),
        ),
        // The common 0 V of two circuits is one conductor, and capitals make no other.
        ("0V", "m", "24 V DC", "0v", "m", "12 V DC", None),
    ];
    for (i, (had, kind, volts, new, new_kind, new_volts, words)) in cases.into_iter().enumerate() {
        let tmp = Tmp::new(&format!("infeeds-r6-{i}"));
        let mut s = project(&tmp);
        strip(&mut s, &["1", "2"], (30, 20), (4, 0), 0);
        let all = row(&s, 20);
        select(&mut s, &all);
        done(&mut s, "strip.bridge", json!({}));
        let conductor = |n: &str, k: &str, v: &str| json!({"system": "supply_own", "conductors": [{"name": n, "conductor": k, "voltage": v}]});
        let first = clamps(&s, &all[0])[0].at;
        assert_eq!(float(&mut s, conductor(had, kind, volts), first), Outcome::Done);
        let had_been = potentials(&tmp, &mut s);
        let second = clamps(&s, &all[1])[0].at;
        let rev = s.revision();
        let _ = float(&mut s, conductor(new, new_kind, new_volts), second);
        let by_tool = toast(&s);
        let Some(words) = words else {
            assert_eq!(marks(&s).len(), 2, "{by_tool}");
            assert_eq!(potentials(&tmp, &mut s), had_been, "nothing it has is changed");
            assert!(
                marks(&s).iter().all(|(r, _)| name(r) == had),
                "as the potential spells it"
            );
            s.shutdown();
            continue;
        };
        assert!(by_tool.starts_with(words), "{by_tool}");
        assert_eq!(s.revision(), rev);
        assert_eq!(s.tool().name(), "supply", "the marks stay on the pointer");
        put_away(&mut s);
        select(&mut s, &all[1..]);
        done(&mut s, "ip.supply_in", json!({}));
        assert_eq!(rows(&s)[0][1], had, "the row shows the potential");
        s.set_form_table_cell(0, Some(0), new);
        s.set_form_table_cell(0, Some(1), new_kind);
        s.set_form_table_cell(0, Some(2), new_volts);
        assert_ne!(s.submit_form(), Outcome::Done);
        let error = form(&s)
            .error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words);
        assert_eq!(error.as_deref(), Some(by_tool.as_str()), "one answer");
        assert_eq!(s.revision(), rev);
        s.shutdown();
    }
}

/// A conductor comes in again on a potential that lacks its type and voltage: those two are written and the name stays
/// (R5, the case of an interruption point named 24V).
#[test]
fn r5_again_writes_what_the_potential_lacks() {
    let tmp = Tmp::new("infeeds-r5");
    let mut s = project(&tmp);
    strip(&mut s, &["1", "2"], (30, 20), (4, 0), 0);
    let all = row(&s, 20);
    let bare =
        json!({"system": "supply_own", "conductors": [{"name": "24V", "conductor": "", "voltage": ""}]});
    let first = clamps(&s, &all[0])[0].at;
    assert_eq!(float(&mut s, bare, first), Outcome::Done, "{}", toast(&s));
    assert!(
        potentials(&tmp, &mut s).is_empty(),
        "a mark's name alone is no definition"
    );
    select(&mut s, &all);
    done(&mut s, "strip.bridge", json!({}));
    let second = clamps(&s, &all[1])[0].at;
    let dc = json!({"system": "supply_own", "conductors": [{"name": "24v", "conductor": "l_plus", "voltage": "24 V DC"}]});
    assert_eq!(float(&mut s, dc, second), Outcome::Done, "{}", toast(&s));
    assert_eq!(potentials(&tmp, &mut s), own(&[("24V", "l_plus", "24")]));
    assert!(marks(&s).iter().all(|(r, _)| name(r) == "24V"));
    s.shutdown();
}

/// The form on the strip of the second supply: the row at PE shows the potential that is there, says where it comes in
/// already, and is not refilled; its origin goes to its own marks alone, and the form again starts from it.
#[test]
fn r9_r10_the_form_shows_the_potential_and_keeps_its_origin() {
    let tmp = Tmp::new("infeeds-r9");
    let mut s = two_pages(&tmp);
    let all = row(&s, 20);
    select(&mut s, &all);
    done(&mut s, "ip.supply_in", json!({}));
    let cells =
        |s: &ShellModel| -> Vec<Vec<String>> { rows(s).into_iter().map(|r| r[1..].to_vec()).collect() };
    assert_eq!(cells(&s)[0][0], "");
    assert_eq!(cells(&s)[1][0], "");
    assert_eq!(cells(&s)[2], ["PE", "pe", ""]);
    let lines = s.form_table_note(&form(&s), None);
    let said = lines.join("\n");
    for part in ["PE already comes in", ":PE", "page 101", X0] {
        assert!(said.contains(part), "{part}: {said}");
    }
    s.set_form_field("system", "supply_dc");
    assert_eq!(cells(&s)[2], ["PE", "pe", ""], "as it was");
    s.set_form_field("system", "supply_own");
    for (i, (name, kind, volts)) in [("L1.2", "l1", "230 V AC"), ("N.2", "n", "")].iter().enumerate() {
        s.set_form_table_cell(i, Some(0), name);
        s.set_form_table_cell(i, Some(1), kind);
        s.set_form_table_cell(i, Some(2), volts);
    }
    s.set_form_field("location", "UPS");
    s.set_form_field("device", "-G9");
    assert_eq!(s.submit_form(), Outcome::Done, "{:?}", form(&s).error);
    assert_eq!(marks(&s).len(), 3);
    assert_eq!(potentials(&tmp, &mut s), both());
    assert!(origins(&mut s).iter().all(|(_, from)| from == G9));
    select(&mut s, &all);
    done(&mut s, "ip.supply_in", json!({}));
    let field = |n: &str| {
        let f = form(&s);
        f.fields
            .iter()
            .find(|f| f.name == n)
            .expect("the field")
            .value
            .clone()
    };
    assert_eq!(
        (field("location").as_str(), field("device").as_str()),
        ("UPS", "-G9")
    );
    done(&mut s, "ui.dismiss", json!({}));
    goto(&mut s, "101");
    assert!(origins(&mut s).iter().all(|(_, from)| from == X0));
    s.shutdown();
}

/// The value of the form's field `name`, and what stands in it in grey.
fn origin_field(s: &ShellModel, name: &str) -> (String, Option<String>) {
    let shown = form(s);
    let field = shown.fields.iter().find(|f| f.name == name);
    (field.expect("the field").value.clone(), shown.placeholder(name))
}

/// The form over the infeeds of two supplies has a row for each, shows a field of the origin in which they differ as
/// differing, and Apply leaves each its own; a field typed goes to all of them and the other stays each its own (R10).
#[test]
fn r10_apply_changes_no_origin_nobody_typed() {
    let tmp = Tmp::new("infeeds-r10");
    let mut s = project(&tmp);
    strip(&mut s, &["L1", "N", "PE"], (30, 20), (4, 0), 0);
    strip(&mut s, &["1", "2", "PE"], (30, 40), (4, 0), 0);
    let (upper, lower) = (row(&s, 20), row(&s, 40));
    let ends = [&clamps(&s, &upper[2])[1], &clamps(&s, &lower[2])[1]].map(|c| c.label.clone());
    wire(&mut s, &[&ends[0], &ends[1]]);
    for (supply, at) in [(three(), &upper[0]), (ups(), &lower[0])] {
        let first = clamps(&s, at)[0].at;
        assert_eq!(float(&mut s, supply, first), Outcome::Done, "{}", toast(&s));
    }
    let stands = (origins(&mut s), potentials(&tmp, &mut s));
    assert_eq!(stands.0.iter().filter(|(_, from)| from == X0).count(), 3);
    assert_eq!(stands.0.iter().filter(|(_, from)| from == G9).count(), 3);
    let marked: Vec<TableRep> = marks(&s).into_iter().map(|(r, _)| r).collect();
    let earths: Vec<TableRep> = marked.iter().filter(|r| name(r) == "PE").cloned().collect();
    let terminals: Vec<TableRep> = upper.iter().chain(&lower).cloned().collect();
    for (picked, count) in [(&earths, 2), (&marked, 6), (&terminals, 6)] {
        select(&mut s, picked);
        done(&mut s, "ip.supply_in", json!({}));
        assert_eq!(rows(&s).len(), count, "a row for each infeed");
        for field in ["location", "device"] {
            let differs = Some("‹varies› (2)".to_owned());
            assert_eq!(origin_field(&s, field), (String::new(), differs));
        }
        let rev = s.revision();
        assert_eq!(s.submit_form(), Outcome::Done, "{:?}", form(&s).error);
        assert_eq!(s.revision(), rev, "applied unchanged it writes nothing");
        assert_eq!((origins(&mut s), potentials(&tmp, &mut s)), stands);
    }
    // One place for both, each with its own device.
    select(&mut s, &earths);
    done(&mut s, "ip.supply_in", json!({}));
    s.set_form_field("location", "Hall");
    assert_eq!(origin_field(&s, "location"), ("Hall".to_owned(), None));
    assert_eq!(s.submit_form(), Outcome::Done, "{:?}", form(&s).error);
    let now = origins(&mut s);
    for (mark, from) in [
        ("PE", "+Hall / -X0"),
        ("PE", "+Hall / -G9"),
        ("L1", X0),
        ("L1.2", G9),
    ] {
        assert!(
            now.contains(&(mark.to_owned(), from.to_owned())),
            "{mark} {from}: {now:?}"
        );
    }
    s.shutdown();
}

/// Two interruption points selected at the two sides of one terminal are one row, and both take the origin (R10).
#[test]
fn r10_every_point_selected_takes_the_origin() {
    let tmp = Tmp::new("infeeds-r10-points");
    let mut s = project(&tmp);
    strip(&mut s, &["1"], (30, 20), (4, 0), 0);
    for (side, direction) in clamps(&s, &terminals(&s)[0]).iter().zip(["target", "source"]) {
        point(&mut s, "24V", side, direction);
    }
    let points = |s: &ShellModel| -> Vec<TableRep> {
        let t = tables(s);
        t.reps.iter().filter(|r| r.ip.is_some()).cloned().collect()
    };
    let both = points(&s);
    assert_eq!(both.len(), 2);
    select(&mut s, &both);
    done(&mut s, "ip.supply_in", json!({}));
    assert_eq!(rows(&s).len(), 1);
    s.set_form_field("location", "UPS");
    s.set_form_field("device", "-G9");
    assert_eq!(s.submit_form(), Outcome::Done, "{:?}", form(&s).error);
    let all = origins(&mut s);
    assert!(
        all.len() == 2 && all.iter().all(|(_, from)| from == G9),
        "{all:?}"
    );
    s.shutdown();
}

/// A new supply starts as coming from where the one drawn does, not from the program's word for it (R10).
#[test]
fn r10_a_new_supply_starts_from_the_origin_drawn() {
    let tmp = Tmp::new("infeeds-r10-new");
    let mut s = project(&tmp);
    strip(&mut s, &["1", "2"], (30, 20), (4, 0), 0);
    let first = clamps(&s, &row(&s, 20)[0])[0].at;
    let supply = json!({"system": "supply_own", "names": "L1", "location": "UPS", "device": "-G9"});
    assert_eq!(float(&mut s, supply, first), Outcome::Done, "{}", toast(&s));
    let free = row(&s, 20);
    select(&mut s, &free[1..]);
    done(&mut s, "ip.supply_in", json!({}));
    assert_eq!(origin_field(&s, "location"), ("UPS".to_owned(), None));
    assert_eq!(origin_field(&s, "device"), ("-G9".to_owned(), None));
    s.shutdown();
}

/// A mark whose wire ends in a T on a terminal's wire is the infeed of that terminal: the form finds it and the tool
/// passes that terminal over (R2).
#[test]
fn r2_an_infeed_that_joins_by_a_t_is_one() {
    let tmp = Tmp::new("infeeds-t");
    let mut s = project(&tmp);
    strip(&mut s, &["1", "2"], (30, 30), (12, 0), 0);
    let all = row(&s, 30);
    let ends: Vec<TableCp> = all.iter().map(|r| clamps(&s, r)[0].clone()).collect();
    wire(&mut s, &[&ends[0].label, &ends[1].label]);
    let t = tables(&s);
    let run = t.connections.iter().find(|c| ends[0].connections.contains(&c.id));
    let path = run.map_or_else(|| t.connections[0].polyline.clone(), |c| c.polyline.clone());
    let (a, b) = path
        .windows(2)
        .map(|w| (w[0], w[1]))
        .find(|(a, b)| a.1 == b.1 && a.0 != b.0)
        .expect("a level part");
    let on = grid_point(&s, (34, 0)).0;
    assert!(a.0.min(b.0) < on && on < a.0.max(b.0), "{path:?}");
    done(&mut s, "tool.ip", json!({}));
    done(&mut s, "ip.name", json!({"text": "L1"}));
    done(&mut s, "tool.ip_direction", json!({"direction": "target"}));
    let above = grid_point(&s, (34, 8));
    cursor(&mut s, above);
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    let mark = marks_of(&s, "L1");
    let pin = tables(&s)
        .cps
        .iter()
        .find(|c| c.rep == mark.id)
        .expect("its pin")
        .at;
    done(&mut s, "tool.wire", json!({}));
    for p in [pin, (on, a.1)] {
        cursor(&mut s, p);
        done(&mut s, "canvas.activate", json!({}));
    }
    done(&mut s, "tool.select", json!({}));
    assert!(!tables(&s).junctions.is_empty(), "a T");
    select(&mut s, &[mark]);
    done(
        &mut s,
        "ip.supply_in",
        json!({"system": "supply_own", "conductors": [{"name": "L1", "conductor": "l1", "voltage": "230 V AC"}]}),
    );
    select(&mut s, &all[..1]);
    done(&mut s, "ip.supply_in", json!({}));
    assert_eq!(
        form(&s).ok_key.as_str(),
        "dialog-apply",
        "it changes the infeed there"
    );
    done(&mut s, "ui.dismiss", json!({}));
    let free = clamps(&s, &all[0])[1].at;
    let same = json!({"system": "supply_own", "names": "L1", "voltage": "230 V AC"});
    assert_eq!(float(&mut s, same, free), Outcome::Done, "{}", toast(&s));
    let wired = |i: usize| !clamps(&s, &all[i])[1].connections.is_empty();
    assert_eq!((wired(0), wired(1)), (false, true), "the run passes it over");
    s.shutdown();
}

/// The interruption point of the page named `named`.
fn marks_of(s: &ShellModel, named: &str) -> TableRep {
    let t = tables(s);
    let is = |r: &&TableRep| r.ip.as_ref().is_some_and(|ip| ip.name == named);
    t.reps.iter().find(is).expect("the point").clone()
}

/// The free pin of a breaker behind L2 is of L2, though no wire reaches it: L1 is refused there before it is placed (R6).
#[test]
fn r6_another_conductor_is_refused_at_a_free_pin_behind_a_breaker() {
    let tmp = Tmp::new("infeeds-r6-pin");
    let mut s = project(&tmp);
    strip(&mut s, &["1"], (20, 16), (4, 0), 0);
    let p = grid_point(&s, (20, 36));
    cursor(&mut s, p);
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-MCB-3"}));
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    let ends = clamps(&s, &terminals(&s)[0]);
    wire(&mut s, &[&ends[1].label, "-101F1:3"]);
    let phase = |n: &str| json!({"system": "supply_own", "conductors": [{"name": n, "conductor": n.to_lowercase(), "voltage": "230 V AC"}]});
    assert_eq!(
        float(&mut s, phase("L2"), ends[0].at),
        Outcome::Done,
        "{}",
        toast(&s)
    );
    let rev = s.revision();
    let free = tables(&s)
        .cps
        .iter()
        .find(|c| c.label == "-101F1:4")
        .expect("the pin")
        .at;
    let _ = float(&mut s, phase("L1"), free);
    assert!(toast(&s).starts_with("L1 comes in as L1, but"), "{}", toast(&s));
    assert_eq!(s.revision(), rev);
    s.shutdown();
}

/// A new name typed over the infeed of a potential that comes in twice reaches the definition and both marks, in one
/// step.
#[test]
fn r11_a_new_name_reaches_every_mark_that_bore_the_old_one() {
    let tmp = Tmp::new("infeeds-r11");
    let mut s = two_pages(&tmp);
    let all = row(&s, 20);
    let first = clamps(&s, &all[0])[0].at;
    assert_eq!(float(&mut s, ups(), first), Outcome::Done, "{}", toast(&s));
    let before = potentials(&tmp, &mut s);
    select(&mut s, &all[2..]);
    done(&mut s, "ip.supply_in", json!({}));
    s.set_form_table_cell(0, Some(0), "PE1");
    assert_eq!(s.submit_form(), Outcome::Done, "{:?}", form(&s).error);
    let names = |s: &ShellModel| -> Vec<String> { marks(s).iter().map(|(r, _)| name(r)).collect() };
    assert!(names(&s).contains(&"PE1".to_owned()) && !names(&s).contains(&"PE".to_owned()));
    let after = potentials(&tmp, &mut s);
    assert!(after.contains(&own(&[("PE1", "pe", "")])[0]), "{after:?}");
    assert_eq!(after.len(), before.len());
    goto(&mut s, "101");
    assert!(names(&s).contains(&"PE1".to_owned()) && !names(&s).contains(&"PE".to_owned()));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(potentials(&tmp, &mut s), before);
    goto(&mut s, "101");
    assert!(names(&s).contains(&"PE".to_owned()));
    s.shutdown();
}

/// Right after Place on a new strip the bare clamp of a terminal has the potential of its wired one: the Interruption
/// tool proposes its name.
#[test]
fn r14_a_bare_clamp_proposes_the_name_of_its_potential() {
    let tmp = Tmp::new("infeeds-r14");
    let mut s = project(&tmp);
    strip(&mut s, &["1", "2"], (30, 20), (4, 0), 0);
    let all = row(&s, 20);
    let first = clamps(&s, &all[0])[0].at;
    assert_eq!(
        float(&mut s, json!({"system": "supply_dc"}), first),
        Outcome::Done
    );
    let bare = clamps(&s, &all[0])
        .into_iter()
        .find(|c| c.connections.is_empty())
        .expect("a bare clamp");
    assert_eq!(bare.potential.as_ref().map(|p| p.name.as_str()), Some("24V"));
    done(&mut s, "tool.ip", json!({}));
    on_pin(&mut s, &bare);
    let proposed = common::canvas(&s)["ghost"]["name"].clone();
    assert!(
        proposed.as_str().is_some_and(|n| n.starts_with("24V")),
        "{proposed}"
    );
    s.shutdown();
}

/// Names join nothing: the same three on a strip nothing joins to the first are placed and said, before Place under the
/// form's rows and after the tool's click.
#[test]
fn r22_a_name_borne_elsewhere_is_placed_and_said() {
    let tmp = Tmp::new("infeeds-r22");
    let mut s = project(&tmp);
    strip(&mut s, &["L1", "N", "PE"], (30, 20), (4, 0), 0);
    let first = clamps(&s, &row(&s, 20)[0])[0].at;
    assert_eq!(float(&mut s, three(), first), Outcome::Done, "{}", toast(&s));
    goto(&mut s, "102");
    strip(&mut s, &["L1", "N", "PE"], (30, 20), (4, 0), 0);
    let all = row(&s, 20);
    select(&mut s, &all);
    let first = clamps(&s, &all[0])[0].at;
    assert_eq!(float(&mut s, three(), first), Outcome::Done, "{}", toast(&s));
    let said = toast(&s);
    assert!(
        said.contains("Other potentials are named L1, N and PE already"),
        "{said}"
    );
    assert!(said.contains("page 101"), "{said}");
    assert_eq!(marks(&s).len(), 3);
    assert_eq!(potentials(&tmp, &mut s).len(), 6, "two potentials of each name");
    done(&mut s, "edit.undo", json!({}));
    select(&mut s, &all);
    done(&mut s, "ip.supply_in", json!({}));
    let lines = s.form_table_note(&form(&s), None).join("\n");
    assert!(
        lines.contains("Other potentials are named L1, N and PE already"),
        "{lines}"
    );
    s.shutdown();
}

/// The link at Fed from of a fed potential opens the form on its infeed, the one at the place the potential was picked at
/// where that has one (§14.4 rule 7).
#[test]
fn the_link_of_fed_from_opens_the_infeed() {
    let tmp = Tmp::new("infeeds-link");
    let mut s = two_pages(&tmp);
    let all = row(&s, 20);
    let pe = clamps(&s, &all[2])[1].clone();
    let follow = |s: &mut ShellModel| {
        done(s, "potential.show", json!({ "at": pe.label }));
        let sheet = s.property_grid().sheet().expect("the potential");
        let (_, fed) = find_row(sheet, "potential_def/derived.fed_from").expect("Fed from");
        for (action, params) in fed.link.clone().expect("its link").actions {
            done(s, action, params);
        }
        assert_eq!(rows(s)[0][1..], ["PE", "pe", ""]);
    };
    follow(&mut s);
    assert_eq!(origin_field(&s, "device").0, "-X0");
    assert_eq!(form(&s).ok_key.as_str(), "dialog-apply");
    done(&mut s, "ui.dismiss", json!({}));
    // Picked where a second infeed of it stands, the link leads to that one.
    goto(&mut s, "102");
    let first = clamps(&s, &all[0])[0].at;
    assert_eq!(float(&mut s, ups(), first), Outcome::Done, "{}", toast(&s));
    follow(&mut s);
    assert_eq!(origin_field(&s, "device").0, "-G9");
    s.shutdown();
}
