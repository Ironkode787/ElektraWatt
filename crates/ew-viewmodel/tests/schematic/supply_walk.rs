// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every supply that comes in, by every way to place it, as the first infeed and as a second one beside a supply that
//! stands (doc 08 §14.1): each cell of the walk is one project. The systems are the form's own list, so a new one is
//! walked unasked.

use crate::common;
use crate::infeeds::{G9, X0, clamps, errors, fed_from, float, goto, origins, point, project};
use crate::supply_form::{marks, name, potentials, rows, select, strip, wire};

use common::{Tmp, cursor, done, form, grid_point, select_ids, tables, toast};
use ew_api::output::{TableCp, TableRep};
use ew_viewmodel::properties::find_row;
use ew_viewmodel::shell::{Outcome, ShellModel};
use serde_json::{Value, json};

/// Where the conductors come in, and by what.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    /// A strip drawn in a row: by the tool, then by the form on its terminals, which must agree.
    Row,
    /// The same on a strip drawn as a column.
    Column,
    /// The tool at a lower pin of a device: the first conductor joins it, the others stand under it.
    Pin,
    /// The form on interruption points that stand at a strip.
    Points,
    /// The form from the link of Fed from, one conductor at a time.
    Link,
}

/// How the second supply's place is joined to the first's.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Join {
    /// The common conductor runs by an interruption point to another page.
    OtherPage,
    /// By a wire on the same page.
    SamePage,
    /// Not at all.
    Not,
}

/// The systems the form offers, with the names each brings; the own names are typed.
fn systems() -> Vec<(String, Vec<String>)> {
    let tmp = Tmp::new("walk-systems");
    let mut s = project(&tmp);
    done(&mut s, "supply.place", json!({}));
    let offered: Vec<String> = {
        let shown = form(&s);
        let system = shown
            .fields
            .iter()
            .find(|f| f.name == "system")
            .expect("Supply system");
        system.choices.iter().map(|c| (*c).to_owned()).collect()
    };
    let mut out = Vec::new();
    for system in offered {
        s.set_form_field("system", &system);
        if rows(&s).iter().all(|r| r[0].is_empty()) || system == "supply_own" {
            s.set_form_field("names", "24VAC, N, FE");
        }
        out.push((system, rows(&s).into_iter().map(|r| r[0].clone()).collect()));
    }
    s.shutdown();
    out
}

/// A place for as many conductors as there are `names`: its symbols, in their order.
fn place(s: &mut ShellModel, way: Way, names: &[String], y: i64) -> Vec<TableRep> {
    select_ids(s, &[]);
    let had: Vec<_> = tables(s).reps.iter().map(|r| r.id).collect();
    let numbers: Vec<String> = (1..=names.len()).map(|n| n.to_string()).collect();
    let numbers: Vec<&str> = numbers.iter().map(String::as_str).collect();
    match way {
        Way::Pin => {
            let p = grid_point(s, (20, y));
            cursor(s, p);
            done(s, "tool.place", json!({}));
            done(s, "place.pick", json!({"part": "EW-GEN-MCB-3"}));
            done(s, "canvas.activate", json!({"alt": true}));
            done(s, "tool.select", json!({}));
        }
        Way::Column => strip(s, &numbers, (60, 8), (0, 8), 1),
        _ => strip(s, &numbers, (16, y), (4, 0), 0),
    }
    let mut new: Vec<TableRep> = tables(s)
        .reps
        .iter()
        .filter(|r| !had.contains(&r.id) && r.ip.is_none())
        .cloned()
        .collect();
    new.sort_by_key(|r| (r.pos.1, r.pos.0));
    new
}

/// The clamp the `i`th conductor comes in at.
fn inlet(s: &ShellModel, way: Way, at: &[TableRep], i: usize) -> TableCp {
    match way {
        Way::Pin => clamps(s, &at[0])[3].clone(),
        _ => clamps(s, &at[i])[0].clone(),
    }
}

/// The clamp that leads on from there: a terminal's other one.
fn outlet(s: &ShellModel, way: Way, at: &[TableRep], i: usize) -> TableCp {
    match way {
        Way::Pin => clamps(s, &at[0])[3].clone(),
        _ => clamps(s, &at[i])[1].clone(),
    }
}

/// The mark at each place: its name; empty for none.
fn marks_at(s: &ShellModel, way: Way, at: &[TableRep], n: usize) -> Vec<String> {
    let made = marks(s);
    (0..if way == Way::Pin { 1 } else { n })
        .map(|i| {
            let ends = match way {
                Way::Pin => vec![inlet(s, way, at, 0)],
                _ => clamps(s, &at[i]),
            };
            let wires: Vec<_> = ends.into_iter().flat_map(|c| c.connections).collect();
            let here = made
                .iter()
                .filter(|(_, w)| w.as_ref().is_some_and(|w| wires.contains(&w.id)));
            here.map(|(r, _)| name(r)).collect::<Vec<_>>().join("+")
        })
        .collect()
}

/// The form on `at`, filled with `system` and `names`, from `origin`, and placed; the lines that stood under its rows.
fn by_form(s: &mut ShellModel, at: &[TableRep], act: &Act<'_>) -> Vec<String> {
    select(s, at);
    done(s, "ip.supply_in", json!({}));
    fill(s, act)
}

/// What comes in, and from where.
struct Act<'a> {
    system: &'a str,
    names: &'a [String],
    origin: (&'a str, &'a str),
    /// The page of its place.
    page: &'a str,
}

impl Act<'_> {
    fn params(&self) -> Value {
        let mut p = json!({"system": self.system, "location": self.origin.0, "device": self.origin.1});
        if self.system == "supply_own" {
            p["names"] = json!(self.names.join(", "));
        }
        p
    }
}

fn fill(s: &mut ShellModel, act: &Act<'_>) -> Vec<String> {
    s.set_form_field("system", act.system);
    if act.system == "supply_own" {
        // A row that shows a potential keeps it; the names are the others'.
        s.set_form_field("names", &act.names.join(", "));
    }
    s.set_form_field("location", act.origin.0);
    s.set_form_field("device", act.origin.1);
    let lines = s.form_table_note(&form(s), None);
    assert_eq!(s.submit_form(), Outcome::Done, "{:?}", form(s).error);
    lines
}

/// The state an act leaves, to compare two of them and what Undo and Redo give: the marks at the places, each potential,
/// the origins of the page.
type Left = (Vec<String>, Vec<(String, String, String)>, Vec<(String, String)>);

fn left(tmp: &Tmp, s: &mut ShellModel, way: Way, at: &[TableRep], n: usize) -> Left {
    (marks_at(s, way, at, n), potentials(tmp, s), origins(s))
}

/// Brings `act` in at `at` by `way`: how many undo steps it took, and what the program said of it.
fn bring(
    tmp: &Tmp,
    s: &mut ShellModel,
    way: Way,
    at: &[TableRep],
    act: &Act<'_>,
    cell: &str,
) -> (usize, String) {
    match way {
        Way::Row | Way::Column => {
            let lines = by_form(s, at, act);
            let by_the_form = (left(tmp, s, way, at, act.names.len()), toast(s));
            done(s, "edit.undo", json!({}));
            let first = inlet(s, way, at, 0).at;
            assert_eq!(
                float(s, act.params(), first),
                Outcome::Done,
                "{cell}: {}",
                toast(s)
            );
            let by_the_tool = left(tmp, s, way, at, act.names.len());
            assert_eq!(by_the_tool, by_the_form.0, "{cell}: the tool and the form agree");
            // What the form says before Place the tool says after it.
            let said = toast(s);
            for line in &lines {
                let borne = line.contains("not connected to th");
                assert_eq!(said.contains(line.as_str()), borne, "{cell}: {line}\n{said}");
            }
            (1, said)
        }
        Way::Pin => {
            let first = inlet(s, way, at, 0).at;
            assert_eq!(
                float(s, act.params(), first),
                Outcome::Done,
                "{cell}: {}",
                toast(s)
            );
            (1, toast(s))
        }
        Way::Points => {
            let t = tables(s);
            let mut points: Vec<TableRep> = Vec::new();
            for terminal in &at[..act.names.len()] {
                let wires = clamps(s, terminal)[0].connections.clone();
                let of = |r: &&TableRep| {
                    r.ip.is_some()
                        && t.cps
                            .iter()
                            .any(|c| c.rep == r.id && c.connections.iter().any(|w| wires.contains(w)))
                };
                points.push(t.reps.iter().find(of).expect("the point").clone());
            }
            let lines = by_form(s, &points, act);
            (1, format!("{} {}", lines.join(" "), toast(s)))
        }
        Way::Link => {
            let mut said = String::new();
            let mut steps = 0;
            for (i, name) in act.names.iter().enumerate() {
                let at = inlet(s, way, at, i);
                done(s, "potential.show", json!({"at": at.label}));
                let sheet = s.property_grid().sheet().expect("the potential");
                let (_, fed) = find_row(sheet, "potential_def/derived.fed_from").expect("Fed from");
                let link = fed
                    .link
                    .clone()
                    .unwrap_or_else(|| panic!("{cell}: no link at {name}"));
                for (action, params) in link.actions {
                    done(s, action, params);
                }
                if form(s).ok_key.as_str() == "dialog-apply" {
                    // It comes in already: the link leads there, and nothing is added.
                    assert_eq!(rows(s)[0][1], *name, "{cell}");
                    done(s, "ui.dismiss", json!({}));
                    goto(s, act.page);
                    continue;
                }
                assert_eq!(rows(s).len(), 1, "{cell}: this potential alone");
                let one = [name.clone()];
                said.extend(fill(
                    s,
                    &Act {
                        system: "supply_own",
                        names: &one,
                        ..*act
                    },
                ));
                steps += 1;
            }
            (steps, said)
        }
    }
}

/// One cell: `names` come in at a first place, then the same at a second one whose conductor `common` is joined to the
/// first's as `join` says.
fn cell(way: Way, (system, names): &(String, Vec<String>), join: Join, common: usize) {
    let cell = format!("{way:?} {system} {join:?} {}", names[common]);
    let tmp = Tmp::new(&format!("walk-{way:?}-{system}-{join:?}-{common}"));
    let mut s = project(&tmp);
    let n = names.len();
    let points = |s: &mut ShellModel, at: &[TableRep]| {
        for (i, name) in names.iter().enumerate().filter(|_| way == Way::Points) {
            let clamp = clamps(s, &at[i])[0].clone();
            point(s, name, &clamp, "target");
        }
    };
    // The first supply, on a bare project.
    let first = place(&mut s, if way == Way::Column { Way::Row } else { way }, names, 12);
    let first_way = if way == Way::Column { Way::Row } else { way };
    points(&mut s, &first);
    let bare = potentials(&tmp, &mut s);
    let one = Act {
        system,
        names,
        origin: ("Supply", "-X0"),
        page: "101",
    };
    let (steps, said) = bring(&tmp, &mut s, first_way, &first, &one, &cell);
    assert!(!said.contains("already"), "{cell}: {said}");
    let shown = if way == Way::Pin { &names[..1] } else { &names[..] };
    assert_eq!(marks_at(&s, first_way, &first, n), shown, "{cell}");
    assert!(origins(&mut s).iter().all(|(_, from)| from == X0), "{cell}");
    for i in 0..shown.len() {
        let at = inlet(&s, first_way, &first, i);
        assert_eq!(fed_from(&mut s, &at), X0, "{cell}");
    }
    assert_eq!(errors(&tmp, &mut s), Vec::<String>::new(), "{cell}");
    let stands = potentials(&tmp, &mut s);
    for _ in 0..steps {
        done(&mut s, "edit.undo", json!({}));
    }
    assert_eq!(potentials(&tmp, &mut s), bare, "{cell}: undone");
    for _ in 0..steps {
        done(&mut s, "edit.redo", json!({}));
    }
    assert_eq!(potentials(&tmp, &mut s), stands, "{cell}: done again");

    // The second beside it.
    let lead = outlet(&s, first_way, &first, common);
    if join == Join::OtherPage {
        point(&mut s, &names[common], &lead, "source");
    }
    if join != Join::SamePage {
        goto(&mut s, "102");
    }
    let second = place(&mut s, way, names, 38);
    if join == Join::OtherPage {
        let to = outlet(&s, way, &second, common);
        point(&mut s, &names[common], &to, "target");
    }
    // A pin takes one connection: a supply comes in at one that nothing joins yet, and the join follows below.
    let before = way != Way::Pin;
    if join == Join::SamePage && before {
        let to = outlet(&s, way, &second, common).label;
        wire(&mut s, &[&lead.label, &to]);
    }
    points(&mut s, &second);
    let joined = before && join != Join::Not;
    let page = tables(&s);
    let two = Act {
        system,
        names,
        origin: ("UPS", "-G9"),
        page: if join == Join::SamePage { "101" } else { "102" },
    };
    let (steps, said) = bring(&tmp, &mut s, way, &second, &two, &cell);
    let here: Vec<&str> = (shown.iter().enumerate())
        // The link of a conductor that comes in already leads to that infeed, and brings in no other.
        .map(|(i, n)| {
            if way == Way::Link && joined && i == common {
                ""
            } else {
                n.as_str()
            }
        })
        .collect();
    assert_eq!(marks_at(&s, way, &second, n), here, "{cell}");
    assert_eq!(
        said.contains(&format!("{} already comes in", names[common])),
        joined && way != Way::Link,
        "{cell}: {said}"
    );
    assert!(
        said.contains("not connected to th"),
        "{cell}: the other names are borne: {said}"
    );
    let after = potentials(&tmp, &mut s);
    let made = here.iter().filter(|n| !n.is_empty()).count();
    let again = usize::from(joined && way != Way::Link);
    // A mark that joins no pin has no potential of its own to define.
    if way != Way::Pin {
        assert_eq!(after.len(), stands.len() + made - again, "{cell}: {after:?}");
    }
    for d in &stands {
        assert!(after.contains(d), "{cell}: {d:?} is as it was");
    }
    for (i, name) in shown.iter().enumerate() {
        let at = inlet(&s, way, &second, i);
        let both = joined && i == common;
        let want = match (both, way) {
            (true, Way::Link) => X0.to_owned(),
            (true, _) => format!("{X0}, {G9}"),
            (false, _) => G9.to_owned(),
        };
        assert_eq!(fed_from(&mut s, &at), want, "{cell}: {}", name);
    }
    assert_eq!(errors(&tmp, &mut s), Vec::<String>::new(), "{cell}");
    for _ in 0..steps {
        done(&mut s, "edit.undo", json!({}));
    }
    assert_eq!(*tables(&s), *page, "{cell}: undone");
    assert_eq!(potentials(&tmp, &mut s), stands, "{cell}: undone");
    for _ in 0..steps {
        done(&mut s, "edit.redo", json!({}));
    }
    assert_eq!(potentials(&tmp, &mut s), after, "{cell}: done again");
    if join == Join::SamePage && !before {
        let to = outlet(&s, way, &second, common);
        wire(&mut s, &[&lead.label, &to.label]);
        assert_eq!(fed_from(&mut s, &to), format!("{X0}, {G9}"), "{cell}: joined");
        assert_eq!(errors(&tmp, &mut s), Vec::<String>::new(), "{cell}: joined");
    }
    // Each infeed keeps its own origin.
    if join != Join::SamePage {
        assert!(origins(&mut s).iter().all(|(_, from)| from == G9), "{cell}");
        goto(&mut s, "101");
        assert!(origins(&mut s).iter().all(|(_, from)| from == X0), "{cell}");
    }
    s.shutdown();
}

/// The systems a change walks by each way: in turn, so that the five ways take all of them between them.
fn walk(way: Way) {
    let turn = |(i, system)| (i % 5 == way as usize).then_some(system);
    for system in systems().into_iter().enumerate().filter_map(turn) {
        walk_one(way, &system);
    }
}

fn walk_one(way: Way, system: &(String, Vec<String>)) {
    let returns = |n: &String| matches!(n.as_str(), "PE" | "N" | "0V" | "FE");
    let commons: Vec<usize> = match way {
        Way::Pin => vec![0],
        _ => (0..system.1.len()).filter(|i| returns(&system.1[*i])).collect(),
    };
    // A pin that a mark stands at takes no interruption point beside it.
    let joins = [Join::OtherPage, Join::SamePage];
    for join in joins
        .into_iter()
        .filter(|j| way != Way::Pin || *j == Join::SamePage)
    {
        for common in &commons {
            cell(way, system, join, *common);
        }
    }
    cell(way, system, Join::Not, commons[0]);
}

/// The walk of each way: a system in turn with every change, all of them in the deep run.
macro_rules! walks {
    ($($name:ident: $way:ident),*) => { $(mod $name {
        #[test]
        fn a_system_in_turn() {
            super::walk(super::Way::$way);
        }

        #[test]
        #[ignore = "deep run: every system, a minute and a half"]
        fn every_system() {
            super::systems().iter().for_each(|s| super::walk_one(super::Way::$way, s));
        }
    })* };
}

walks!(strip_in_a_row: Row, strip_as_a_column: Column, pin: Pin, points: Points, link_of_fed_from: Link);
