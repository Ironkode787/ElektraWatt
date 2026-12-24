// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which clamp a supply joins and where a terminal's potential is read (doc 08 §14.3 rules 4 and 6, §14.4 rule 3): on a
//! block of two levels each level is its own, a block turns to its supply whole, terminals that are joined already hold
//! one conductor, and Potential… reads the clamp that is wired.

use crate::common;

use std::collections::BTreeSet;

use common::{Tmp, at, cursor, done, form, grid_point, select_ids, tables, toast};
use ew_api::output::{TableCp, TableRep};
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

fn project(tmp: &Tmp) -> ShellModel {
    tmp.new_project_in(Mode::Gui, &[("101", "multi_line", "Supply")])
}

/// A strip of `count` terminals of `levels` levels, its first symbol at the grid index `to`.
fn strip(s: &mut ShellModel, count: usize, levels: u8, to: (i64, i64)) {
    done(
        s,
        "tool.place_terminal",
        json!({"strip": "new", "levels": levels.to_string(), "count": count.to_string()}),
    );
    let p = grid_point(s, to);
    common::click(s, p, json!({"alt": true}));
    done(s, "tool.select", json!({}));
    select_ids(s, &[]);
}

/// The page's terminal symbols, left to right.
fn terminals(s: &ShellModel) -> Vec<TableRep> {
    let mut reps: Vec<_> = tables(s).reps.iter().filter(|r| r.terminal).cloned().collect();
    reps.sort_by_key(|r| (r.pos.0, r.pos.1));
    reps
}

/// The clamps the symbol `rep` draws, the upper first.
fn clamps(s: &ShellModel, rep: &TableRep) -> Vec<TableCp> {
    let mut cps: Vec<_> = tables(s)
        .cps
        .iter()
        .filter(|c| c.rep == rep.id)
        .cloned()
        .collect();
    cps.sort_by_key(|c| (c.at.1, c.at.0));
    cps
}

fn select(s: &mut ShellModel, reps: &[&TableRep]) {
    let ids: Vec<String> = reps.iter().map(|r| r.id.to_string()).collect();
    select_ids(s, &ids);
}

/// The name of the supply mark wired to each terminal symbol, left to right; empty for none.
fn marks_at(s: &ShellModel) -> Vec<String> {
    let t = tables(s);
    let mark = |w| {
        let of = |r: &&TableRep| {
            r.ip.as_ref().is_some_and(|ip| ip.external)
                && t.cps.iter().any(|c| c.rep == r.id && c.connections.contains(&w))
        };
        t.reps.iter().find(of)?.ip.as_ref().map(|ip| ip.name.clone())
    };
    (terminals(s).iter())
        .map(|r| {
            let wires = clamps(s, r).into_iter().flat_map(|c| c.connections);
            wires.filter_map(mark).collect::<Vec<_>>().join("+")
        })
        .collect()
}

/// What each row of the form stands at: the terminal's number, or the form's word for none.
fn stands(s: &ShellModel) -> Vec<String> {
    let table = form(s).table.expect("the conductors");
    let number = |key: &str| key.rsplit(':').next().unwrap_or_default().to_owned();
    table.rows.iter().map(|r| number(&r.key)).collect()
}

/// Draws a wire through the pins `pins`.
fn wire(s: &mut ShellModel, pins: &[&str]) {
    done(s, "tool.wire", json!({}));
    for pin in pins {
        done(s, "cursor.set", json!({ "pin": pin }));
        done(s, "canvas.activate", json!({}));
    }
    done(s, "tool.select", json!({}));
}

/// A breaker of the starter part `part` below the strip.
fn breaker(s: &mut ShellModel, part: &str) {
    let p = grid_point(s, (20, 36));
    cursor(s, p);
    done(s, "tool.place", json!({}));
    done(s, "place.pick", json!({ "part": part }));
    done(s, "canvas.activate", json!({"alt": true}));
    done(s, "tool.select", json!({}));
}

/// The project as it is, saved and read again: the names of its definitions, and how many findings of `rule` it has.
fn read(tmp: &Tmp, s: &mut ShellModel, rule: &str) -> (Vec<String>, usize) {
    done(s, "file.save", json!({}));
    let (session, _) =
        ew_api::Session::open_read_only(&tmp.0.join("new.ew"), "test").expect("the saved project");
    let q = session.query();
    let mut names: Vec<String> = q
        .potential_defs()
        .iter()
        .map(|(_, d)| d.name.to_string())
        .collect();
    names.sort();
    let report = session.check(session.online_scheme(), ew_api::checks::CheckMode::Online);
    let of_rule = report.findings.iter().filter(|f| f.rule == rule).count();
    (names, of_rule)
}

/// What the row `key` of Properties shows.
fn shown(s: &ShellModel, key: &str) -> String {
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

/// The sides the marks' wires are on.
fn wired_sides(s: &ShellModel) -> BTreeSet<Option<&'static str>> {
    let t = tables(s);
    (t.cps.iter())
        .filter(|c| c.side.is_some() && !c.connections.is_empty())
        .map(|c| c.side)
        .collect()
}

/// The Supply tool with `params`, then a click on the page point `p` of the drawing.
fn float(s: &mut ShellModel, params: serde_json::Value, p: (i64, i64)) -> Outcome {
    select_ids(s, &[]);
    done(s, "supply.place", params);
    let p = s.canvas().unwrap().page().snapper.page_to_sheet(p);
    s.dispatch("canvas.press", &at(p, json!({})))
}

/// Two blocks of two levels take four conductors, floated on them and by the form with all their symbols selected: one
/// at each level. Each block turns whole, in the same step, so the supply lies on the field's side of every level.
#[test]
fn a_block_of_two_levels_turns_to_the_supply_of_both() {
    let tmp = Tmp::new("supply-levels-turn");
    let mut s = project(&tmp);
    strip(&mut s, 2, 2, (20, 20));
    let before = tables(&s);
    let all = terminals(&s);
    assert_eq!(all.len(), 4);
    let upper = clamps(&s, &all[0])[0].at;
    let four = json!({"system": "supply_own", "names": "L1, L2, L3, PE"});
    assert_eq!(float(&mut s, four.clone(), upper), Outcome::Done);
    assert_eq!(marks_at(&s), ["L1", "L2", "L3", "PE"]);
    assert_eq!(wired_sides(&s), BTreeSet::from([Some("field")]));
    assert_eq!(read(&tmp, &mut s, "EW-TERM-007").1, 0);
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(*tables(&s), *before, "in the same step");

    select(&mut s, &all.iter().collect::<Vec<_>>());
    done(&mut s, "ip.supply_in", four);
    assert_eq!(marks_at(&s), ["L1", "L2", "L3", "PE"]);
    assert_eq!(wired_sides(&s), BTreeSet::from([Some("field")]));
    assert_eq!(read(&tmp, &mut s, "EW-TERM-007").1, 0);
    s.shutdown();
}

/// The form stands on the level that is selected, and on both where both are; a block selected by its record in Terminal
/// strips is both. A level with a supply shows its own.
#[test]
fn the_form_stands_on_the_level_selected() {
    let tmp = Tmp::new("supply-levels-form");
    let mut s = project(&tmp);
    strip(&mut s, 1, 2, (20, 20));
    let all = terminals(&s);
    select(&mut s, &[&all[1]]);
    done(&mut s, "ip.supply_in", json!({}));
    assert_eq!(stands(&s), ["2"]);
    s.set_form_field("system", "supply_own");
    s.set_form_field("names", "24V");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert_eq!(marks_at(&s), ["", "24V"]);
    // The other level is still free, and the form tells the two apart.
    select(&mut s, &[&all[0], &all[1]]);
    done(&mut s, "ip.supply_in", json!({}));
    assert_eq!(stands(&s), ["1", "2"]);
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "edit.undo", json!({}));

    let block = all[0].device.expect("a terminal").to_string();
    for picked in [vec![all[0].id.to_string(), all[1].id.to_string()], vec![block]] {
        select_ids(&mut s, &picked);
        done(&mut s, "ip.supply_in", json!({}));
        s.set_form_field("system", "supply_dc");
        assert_eq!(stands(&s), ["1", "2"], "{picked:?}");
        assert_eq!(s.submit_form(), Outcome::Done);
        assert_eq!(marks_at(&s), ["24V", "0V"]);
        done(&mut s, "edit.undo", json!({}));
    }
    s.shutdown();
}

/// Supply… of the notice stands on both levels of the block that feeds a breaker of two poles.
#[test]
fn a_missing_supply_names_both_levels_of_a_block() {
    let tmp = Tmp::new("supply-levels-notice");
    let mut s = project(&tmp);
    strip(&mut s, 2, 2, (20, 20));
    breaker(&mut s, "EW-GEN-MCB-3");
    let all = terminals(&s);
    for (i, pin) in [(2, "1"), (3, "3")] {
        let low = clamps(&s, &all[i]).last().expect("a clamp").label.clone();
        wire(&mut s, &[&low, &format!("-101F1:{pin}")]);
    }
    assert!(s.supply_notice().is_some());
    done(&mut s, "supply.unfed", json!({}));
    assert_eq!(
        stands(&s),
        ["3", "4"],
        "the levels of the second block, and not the first"
    );
    s.shutdown();
}

/// Terminals 1 to 3 on one bridge and 4 to 6 on another take 24 V and 0 V each on one of its own, and the bridge keeps no
/// terminal from turning. The same where two terminals are wired to one pin. A conductor for which no potential is left
/// is named.
#[test]
fn joined_terminals_take_one_conductor() {
    let tmp = Tmp::new("supply-levels-bridge");
    let mut s = project(&tmp);
    strip(&mut s, 6, 1, (20, 20));
    let all = terminals(&s);
    for three in [&all[..3], &all[3..]] {
        select(&mut s, &three.iter().collect::<Vec<_>>());
        done(&mut s, "strip.bridge", json!({}));
    }
    let upper = clamps(&s, &all[0])[0].at;
    let dc = json!({"system": "supply_dc"});
    assert_eq!(float(&mut s, dc.clone(), upper), Outcome::Done);
    assert_eq!(marks_at(&s), ["24V", "", "", "0V", "", ""]);
    assert_eq!(wired_sides(&s), BTreeSet::from([Some("field")]));
    let (names, wrong) = read(&tmp, &mut s, "EW-TERM-007");
    assert_eq!((names, wrong), (vec!["0V".to_owned(), "24V".to_owned()], 0));
    done(&mut s, "edit.undo", json!({}));
    let three = json!({"system": "supply_own", "names": "L1, L2, L3"});
    assert_eq!(float(&mut s, three, upper), Outcome::Done);
    assert_eq!(marks_at(&s), ["L1", "", "", "L2", "", ""]);
    assert!(toast(&s).contains("L3 is not placed"), "{}", toast(&s));
    s.shutdown();

    let tmp = Tmp::new("supply-levels-pin");
    let mut s = project(&tmp);
    strip(&mut s, 3, 1, (20, 20));
    breaker(&mut s, "EW-GEN-MCB-3");
    let all = terminals(&s);
    for rep in &all[..2] {
        let low = clamps(&s, rep).last().expect("a clamp").label.clone();
        wire(&mut s, &[&low, "-101F1:1"]);
    }
    let upper = clamps(&s, &all[0])[0].at;
    assert_eq!(float(&mut s, dc, upper), Outcome::Done);
    assert_eq!(marks_at(&s), ["24V", "", "0V"]);
    s.shutdown();
}

/// Two marks that would stand on one potential are refused in words, and so is a mark on a potential another conductor
/// already comes in on: nothing is placed.
#[test]
fn two_conductors_never_come_in_on_one_potential() {
    let tmp = Tmp::new("supply-levels-refused");
    let mut s = project(&tmp);
    // Two terminals one under the other, two steps apart as the marks are, facing left and right.
    done(&mut s, "strip.new", json!({"letter": "X"}));
    let mut tag = "-?X?".to_owned();
    for (i, name) in ["1", "2"].iter().enumerate() {
        let p = grid_point(&s, (30, 20 + 2 * i as i64));
        cursor(&mut s, p);
        done(&mut s, "tool.place", json!({}));
        done(
            &mut s,
            "place.pick",
            json!({"designation": name, "strip": tag, "part": "EW-GEN-TRM-1"}),
        );
        done(&mut s, "tool.rotate_cw", json!({}));
        done(&mut s, "canvas.activate", json!({"alt": true}));
        done(&mut s, "ui.dismiss", json!({}));
        let label = tables(&s)
            .cps
            .iter()
            .find(|c| c.side.is_some())
            .map(|c| c.label.clone());
        tag = label
            .and_then(|l| l.split(':').next().map(str::to_owned))
            .expect("a tag");
    }
    done(&mut s, "tool.select", json!({}));
    let mut all = terminals(&s);
    all.sort_by_key(|r| r.pos.1);
    let left = |s: &ShellModel, rep: &TableRep| {
        let cps = clamps(s, rep);
        cps.into_iter().min_by_key(|c| c.at.0).expect("a clamp").at
    };
    // A supply on the left of the first; then one more clicked at that wired side is a column, its second mark at the
    // left of the second terminal, which a bridge joins to the first.
    select(&mut s, &[&all[0], &all[1]]);
    done(&mut s, "strip.bridge", json!({}));
    let first = left(&s, &all[0]);
    let one = json!({"system": "supply_own", "names": "24V"});
    assert_eq!(float(&mut s, one, first), Outcome::Done);
    let rev = s.revision();
    let dc = json!({"system": "supply_dc"});
    let _ = float(&mut s, dc.clone(), first);
    assert!(
        toast(&s).starts_with("24V and 0V would stand on one potential:")
            && toast(&s).contains("joined already"),
        "{}",
        toast(&s)
    );
    assert_eq!(s.revision(), rev, "nothing is placed");
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    // Another conductor at the second terminal's free side: the bridge brings the first supply there.
    let second = left(&s, &all[1]);
    let other = json!({"system": "supply_own", "names": "48V"});
    let _ = float(&mut s, other, second);
    assert!(toast(&s).starts_with("48V would come in at"), "{}", toast(&s));
    assert!(toast(&s).contains("which is on 24V"), "{}", toast(&s));
    assert_eq!(s.revision(), rev, "nothing is placed");
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    // The same one comes in there once more, beside the one that stands.
    assert_eq!(
        float(&mut s, json!({"system": "supply_own", "names": "24V"}), second),
        Outcome::Done
    );
    assert_eq!(marks_at(&s), ["24V", "24V"]);
    s.shutdown();
}

/// Potential… on a terminal right after Place shows the supply that stands on its other clamp, named there or by the
/// clamp itself; what is typed changes that potential and makes no second. On a block it is the level's own.
#[test]
fn potential_reads_the_clamp_that_is_wired() {
    let tmp = Tmp::new("supply-levels-potential");
    let mut s = project(&tmp);
    strip(&mut s, 1, 2, (20, 20));
    let all = terminals(&s);
    select(&mut s, &[&all[0], &all[1]]);
    done(&mut s, "ip.supply_in", json!({"system": "supply_dc"}));
    let show = |s: &mut ShellModel, rep: &TableRep| {
        select(s, &[rep]);
        done(s, "potential.show", json!({}));
        let fed = shown(s, "potential_def/derived.fed_from");
        (shown(s, "potential_def/name"), fed == "nothing")
    };
    assert_eq!(show(&mut s, &all[0]), ("24V".to_owned(), false));
    assert_eq!(show(&mut s, &all[1]), ("0V".to_owned(), false));
    for clamp in clamps(&s, &all[1]) {
        done(&mut s, "potential.show", json!({"at": clamp.label}));
        assert_eq!(shown(&s, "potential_def/name"), "0V", "{}", clamp.label);
    }
    done(
        &mut s,
        "props.set",
        json!({"row": "potential_def/name", "value": "M"}),
    );
    assert_eq!(read(&tmp, &mut s, "EW-POT-017").0, ["24V", "M"]);
    s.shutdown();

    // Wired by hand on one side alone, whichever that is: the name typed on the terminal stands on that potential.
    let tmp = Tmp::new("supply-levels-hand");
    let mut s = project(&tmp);
    strip(&mut s, 2, 1, (20, 20));
    breaker(&mut s, "EW-GEN-MCB-3");
    let all = terminals(&s);
    let low = |s: &ShellModel, i: usize| clamps(s, &all[i]).last().expect("a clamp").label.clone();
    let (a, b) = (low(&s, 0), low(&s, 1));
    wire(&mut s, &[&a, "-101F1:1"]);
    select(&mut s, &[&all[0]]);
    done(&mut s, "potential.show", json!({}));
    done(
        &mut s,
        "props.set",
        json!({"row": "potential_def/name", "value": "L1"}),
    );
    done(&mut s, "potential.show", json!({"at": "-101F1:1"}));
    assert_eq!(shown(&s, "potential_def/name"), "L1");
    // The other side wired later finds it too.
    let high = |s: &ShellModel, i: usize| clamps(s, &all[i])[0].label.clone();
    let up = high(&s, 0);
    wire(&mut s, &[&up, &b]);
    select(&mut s, &[&all[1]]);
    done(&mut s, "potential.show", json!({}));
    assert_eq!(shown(&s, "potential_def/name"), "L1");
    assert_eq!(read(&tmp, &mut s, "EW-POT-017"), (vec!["L1".to_owned()], 0));
    s.shutdown();
}

/// Every clamp of a terminal reads the potential of its place (doc 08 §14.1, R14): clamps of one node read one
/// potential, whichever of them has the wire, on a wired, a bridged and a bare level, of one, two and three levels; and
/// the clamp's tooltip names it.
#[test]
fn r14_a_clamp_reads_the_potential_of_its_node() {
    for levels in 1..=3 {
        let tmp = Tmp::new(&format!("supply-levels-node-{levels}"));
        let mut s = project(&tmp);
        strip(&mut s, 4, levels, (20, 20));
        // The first level of each terminal.
        let all: Vec<_> = terminals(&s).into_iter().step_by(usize::from(levels)).collect();
        // The first terminal is wired, the second and the third are bridged and the third is wired, the fourth is bare.
        select(&mut s, &[&all[1], &all[2]]);
        done(&mut s, "strip.bridge", json!({}));
        for (i, name) in [(0, "L1"), (2, "24V")] {
            let supply = json!({"system": "supply_own", "names": name});
            let at = clamps(&s, &all[i])[0].at;
            assert_eq!(float(&mut s, supply, at), Outcome::Done, "{}", toast(&s));
        }
        let read = |i: usize| -> Vec<Option<String>> {
            let of = clamps(&s, &all[i]).into_iter();
            of.map(|c| c.potential.map(|p| p.name)).collect()
        };
        let named = |i: usize, name: &str| {
            let all = read(i);
            assert!(
                !all.is_empty() && all.iter().all(|n| n.as_deref() == Some(name)),
                "{levels}: {i}: {all:?}"
            );
        };
        named(0, "L1");
        named(1, "24V");
        named(2, "24V");
        assert!(
            read(3).iter().all(Option::is_none),
            "{levels}: a bare level has none"
        );
        let t = tables(&s);
        for (a, b) in t.cps.iter().flat_map(|a| t.cps.iter().map(move |b| (a, b))) {
            let id = |c: &TableCp| c.potential.as_ref().map(|p| p.name.clone());
            if a.node == b.node {
                assert_eq!(id(a), id(b), "{levels}: {} and {}", a.label, b.label);
            }
        }
        let page = s.canvas().expect("a page").page();
        for c in clamps(&s, &all[1]) {
            let on = page.cps.iter().find(|p| p.label == c.label).expect("drawn");
            let tip = ew_viewmodel::canvas::cp_tip(page, on);
            assert!(tip.contains("24V"), "{levels}: {tip}");
        }
        s.shutdown();
    }
}
