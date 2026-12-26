// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A drawn potential is named, typed and given its voltage in the Potentials table:
//! on a copy of the sample whose 7 potential definitions are deleted (every potential is
//! then known only at its connection points, as on a freshly drawn folio), the Name cell of a row defines its
//! potential with the typed name at the row's CP in one undo step, alone or with Type and Voltage typed in the same
//! gesture; a Type alone names it by its word, and a Voltage alone refuses where nobody named it. The same potential is
//! named, typed and given its voltage in Properties, from Potential… or its row (doc 08 §14.4). Once L,
//! N, +24V and 0V are named and typed, the profile colours them BK, BU, DBU and WH and the wire markers of folios 101
//! and 102 read "2.5 BK BU" and "0.75 DBU WH WH". The class, colour and cross-section of such a row stay
//! read-only, a gesture over two such rows is refused per cell, and a defined row's Voltage sets `env.ac_dc` too.

use crate::common;

use common::{Tmp, done, failed, undefined};
use ew_api::output::PageTables;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Outcome, ShellModel};
use serde_json::json;

/// The column key of the Potentials column labelled `label`.
fn col(shell: &ShellModel, label: &str) -> String {
    let t = shell
        .nav(NavKind::Potentials)
        .and_then(|n| n.table())
        .expect("a table");
    t.columns
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("no column {label}"))
        .key
        .clone()
}

/// The Potentials row named `name`: (key, record kind, the cell of the column labelled `label`).
fn row(shell: &ShellModel, name: &str, label: &str) -> (String, String, String) {
    let t = shell.nav(NavKind::Potentials).and_then(|n| n.table()).unwrap();
    let c = t.columns.iter().position(|c| c.label == label).unwrap();
    let n = t
        .nodes
        .iter()
        .find(|n| n.role == NavRole::Potential && n.label == name)
        .unwrap_or_else(|| panic!("no potential {name}"));
    (
        n.key.clone(),
        n.kinds.first().cloned().unwrap_or_default(),
        n.cells[c].clone(),
    )
}

/// The name of the potential the page text prints at CP `cp` of `folio`.
fn potential_at(shell: &mut ShellModel, folio: &str, cp: &str) -> String {
    done(shell, "page.describe", json!({ "folio": folio }));
    let text = shell.take_page_text().expect("the page text");
    let head = format!("    cp \"{cp}\" ");
    let line = text
        .lines()
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("no cp {cp} on {folio}:\n{text}"));
    line.rsplit_once("potential \"")
        .map(|(_, n)| n.trim_end_matches('"').to_owned())
        .unwrap_or_else(|| panic!("no potential at {cp}: {line}"))
}

/// Types `text` into the cell (row named `name`, column labelled `label`) and commits it.
fn type_cell(shell: &mut ShellModel, name: &str, label: &str, text: &str) {
    let (key, _, _) = row(shell, name, label);
    let column = col(shell, label);
    done(
        shell,
        "table.edit",
        json!({"kind": "potentials", "row": key, "column": column}),
    );
    done(shell, "table.input", json!({"kind": "potentials", "text": text}));
    let out = shell.dispatch("table.commit", &json!({"kind": "potentials"}));
    assert_eq!(out, Outcome::Done, "{name} {label} {text}");
}

/// Pastes one row of `cells` (column label, text) into the row named `name`, from the leftmost of the columns: the
/// columns must be adjacent in the table's order (the paste fills them left to right).
fn paste_row(shell: &mut ShellModel, name: &str, cells: &[(&str, &str)]) {
    let labels: Vec<String> = {
        let t = shell.nav(NavKind::Potentials).and_then(|n| n.table()).unwrap();
        t.columns.iter().map(|c| c.label.clone()).collect()
    };
    let mut at: Vec<(usize, &str)> = cells
        .iter()
        .map(|(l, t)| {
            let i = labels
                .iter()
                .position(|x| x == l)
                .unwrap_or_else(|| panic!("no column {l}"));
            (i, *t)
        })
        .collect();
    at.sort_unstable();
    assert!(
        at.windows(2).all(|w| w[1].0 == w[0].0 + 1),
        "the columns {cells:?} are adjacent in {labels:?}"
    );
    let (key, _, _) = row(shell, name, &labels[at[0].0]);
    let first = col(shell, &labels[at[0].0]);
    done(shell, "table.cell", json!({"row": key, "column": first}));
    let text: Vec<&str> = at.iter().map(|(_, t)| *t).collect();
    done(
        shell,
        "table.paste",
        json!({"text": format!("{}\n", text.join("\t"))}),
    );
}

/// The texts of a wire marker placed over the wires of the page shown whose end labels are `ends` (in that order).
fn marker_text(shell: &mut ShellModel, folio: &str, ends: &[(&str, &str)]) -> String {
    done(shell, "page.goto", json!({ "folio": folio }));
    let page = shell.canvas().unwrap().page();
    let wires = ew_viewmodel::describe::page_wires(page);
    let ids: Vec<String> = ends
        .iter()
        .map(|(a, b)| {
            wires
                .iter()
                .find(|(_, x, y)| x == a && y == b)
                .unwrap_or_else(|| panic!("no wire {a} -> {b}"))
                .0
                .0
                .to_string()
        })
        .collect();
    let page_id = page.tables.page.to_string();
    let markers = |shell: &ShellModel| -> Vec<(ew_api::output::Uuid, Option<String>)> {
        let tables = &shell.canvas().unwrap().page().tables;
        tables
            .items
            .iter()
            .filter(|i| i.kind == "wire_marker")
            .map(|i| (i.id, i.text.clone()))
            .collect()
    };
    let before = markers(shell);
    done(
        shell,
        "command.run",
        json!({"cmd": "marker.place", "params": {"page": page_id, "connections": ids, "at": [60_000_000, 40_000_000]}}),
    );
    // The new marker's text (the page may hold markers of its own).
    let texts: Vec<String> = markers(shell)
        .into_iter()
        .filter(|m| !before.contains(m))
        .filter_map(|(_, t)| t)
        .collect();
    assert_eq!(texts.len(), 1, "{texts:?}");
    done(shell, "edit.undo", json!({}));
    texts[0].clone()
}

/// The `invalid "…"` lines of the open preview card with this reason.
fn invalid_lines(shell: &ShellModel, reason: &str) -> usize {
    let tail = format!("invalid \"{reason}\"");
    shell.describe().lines().filter(|l| l.ends_with(&tail)).count()
}

const W4_W5: [(&str, &str); 2] = [("-101F1:2", "-101G1:L"), ("-101F1:4", "-101G1:N")];
/// The 24 V wire into -102F1 and two 0 V wires of folio 102, as its page text names their ends.
const W20_TO_W23: [(&str, &str); 3] = [
    ("24V", "-102F1:1"),
    ("0V", "-X1021:5/b"),
    ("-102Q1:A2", "-X1021:6/a"),
];

/// L, N, 24 V and 0 V of folios drawn without definitions print BK, BU,
/// DBU and WH by the project's profile once they are named and typed in the Potentials table. Naming a row is one
/// step, a `potential.define` at the CP with the typed name; Type and Voltage of the now defined row set its
/// definition (`fields.set`, `fields.set_many` with the current); the markers read "2.5 BK BU" and "0.75 DBU WH WH".
#[test]
fn named_and_typed_drawn_potentials_colour_their_wires() {
    let tmp = Tmp::new("potdef-colours");
    let mut shell = undefined(&tmp);
    let l = potential_at(&mut shell, "101", "-101G1:L");
    let n = potential_at(&mut shell, "101", "-101G1:N");
    let plus = potential_at(&mut shell, "102", "-102F1:1");
    let zero = potential_at(&mut shell, "102", "-X1021:5/b");
    let before_101 = marker_text(&mut shell, "101", &W4_W5);
    let before_102 = marker_text(&mut shell, "102", &W20_TO_W23);
    // The pins' roles type L and N already, and an N of unknown voltage is of the mains class as L is; both
    // are behind the 16 A breaker -101F1, which their class's 1.5 mm² does not carry.
    assert_eq!(before_101, "2.5 BK BU");
    // The pins of the power supply -101G1 type 24 V and 0 V, and its output voltage is known.
    // The 0 V is the size of its largest feeder, behind the 16 A of -102F1; -102F1:1 stands before that breaker.
    assert_eq!(before_102, "0.75/2.5 DBU WH WH");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    for name in [&l, &n, &plus, &zero] {
        assert_eq!(
            row(&shell, name, "Type").1,
            "cp",
            "{name} is known only at its CPs"
        );
    }

    for (shown, typed, ptype, voltage) in [
        (&l, "L", None, Some("230 V AC")),
        // The nets of L and N carry their types L and N already.
        (&n, "N", None, Some("230 V AC")),
        // The output voltage of -101G1 is theirs without a word.
        (&plus, "24V", None, None),
        (&zero, "0V", None, None),
    ] {
        // The name defines the potential: one step, at the row's CP, with the typed name.
        let steps = shell.recorded_commands().len();
        type_cell(&mut shell, shown, "Potential", typed);
        assert_eq!(shell.recorded_commands().len(), steps + 1, "{typed}: one step");
        let last = shell.recorded_commands().last().unwrap();
        assert_eq!(last.cmd, "potential.define", "{typed}");
        assert_eq!(last.params["name"], typed, "{}", last.params);
        assert!(last.params["at"]["cp"]["function"].is_string(), "{}", last.params);
        assert!(last.params.get("ptype").is_none(), "{}", last.params);
        let (_, kind, _) = row(&shell, typed, "Type");
        assert_eq!(kind, "potential_def", "{typed} is defined now");
        // Type and Voltage set the definition as on any defined row.
        if let Some(ptype) = ptype {
            type_cell(&mut shell, typed, "Type", ptype);
            let last = shell.recorded_commands().last().unwrap();
            assert_eq!(last.cmd, "fields.set", "{typed}: {}", last.params);
            assert_eq!(row(&shell, typed, "Type").2, ptype, "{typed}");
        }
        if let Some(voltage) = voltage {
            type_cell(&mut shell, typed, "Voltage", voltage);
            let last = shell.recorded_commands().last().unwrap();
            assert_eq!(last.cmd, "fields.set_many", "{typed}: {}", last.params);
            assert_eq!(row(&shell, typed, "Voltage").2, voltage, "{typed}");
        } else {
            assert_eq!(row(&shell, typed, "Voltage").2, "24 V DC", "{typed}");
        }
    }
    for (name, colour) in [("L", "BK"), ("N", "BU"), ("24V", "DBU"), ("0V", "WH")] {
        assert_eq!(row(&shell, name, "Colour").2, colour, "{name}");
    }
    assert_eq!(marker_text(&mut shell, "101", &W4_W5), "2.5 BK BU");
    assert_eq!(marker_text(&mut shell, "102", &W20_TO_W23), "0.75/2.5 DBU WH WH");
    shell.shutdown();
}

/// P1-4: Name and Type pasted in one gesture on an undefined row give one `potential.define` with both (and Voltage
/// with its current when pasted too); Undo takes the definition back.
#[test]
fn name_and_type_in_one_gesture_are_one_potential_define() {
    let tmp = Tmp::new("potdef-paste");
    let mut shell = undefined(&tmp);
    let l = potential_at(&mut shell, "101", "-101G1:L");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));

    let steps = shell.recorded_commands().len();
    paste_row(&mut shell, &l, &[("Potential", "L"), ("Type", "L")]);
    assert_eq!(shell.recorded_commands().len(), steps + 1, "one step");
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "potential.define");
    assert_eq!(last.params["name"], "L", "{}", last.params);
    assert_eq!(last.params["ptype"], "l", "{}", last.params);
    assert_eq!(row(&shell, "L", "Type").1, "potential_def");
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(row(&shell, &l, "Type").1, "cp", "Undo takes the definition back");
    shell.shutdown();
}

/// A voltage typed alone on a potential nobody named refuses in the cell, with no card over the table, and creates
/// nothing; a type alone names it by its word; a voltage alone on a potential that prints an interruption point's name
/// defines it under that name (doc 08 §14.4 rules 4 and 5).
#[test]
fn a_type_names_the_potential_and_a_voltage_alone_refuses() {
    let tmp = Tmp::new("potdef-unnamed");
    let mut shell = undefined(&tmp);
    let l = potential_at(&mut shell, "101", "-101G1:L");
    let feed = potential_at(&mut shell, "102", "-102F1:1");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    let (key, kind, _) = row(&shell, &l, "Type");
    assert_eq!(kind, "cp");
    let voltage = col(&shell, "Voltage");
    let steps = shell.recorded_commands().len();
    let refusal = "Give this potential a name or a type first, such as 24V or L+.";
    done(
        &mut shell,
        "table.edit",
        json!({"kind": "potentials", "row": key, "column": voltage}),
    );
    done(
        &mut shell,
        "table.input",
        json!({"kind": "potentials", "text": "230 V AC"}),
    );
    assert_eq!(
        failed(&mut shell, "table.commit", json!({"kind": "potentials"})),
        refusal
    );
    assert!(shell.property_grid().card().is_none(), "no card over the table");
    let mode = shell
        .nav(NavKind::Potentials)
        .and_then(|n| n.table_mode())
        .unwrap();
    assert!(mode.edit().is_some(), "the cell keeps what was typed");
    assert_eq!(shell.recorded_commands().len(), steps, "nothing commits");
    done(&mut shell, "ui.dismiss", json!({}));

    type_cell(&mut shell, &l, "Type", "L");
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "potential.define", "{}", last.params);
    assert_eq!(last.params["name"], "L", "{}", last.params);
    assert_eq!(row(&shell, "L", "Type").1, "potential_def");

    assert_eq!(feed, "24V", "the page's 24V arrow names it");
    assert_eq!(row(&shell, &feed, "Type").1, "cp");
    type_cell(&mut shell, &feed, "Voltage", "48 V DC");
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "potential.define", "{}", last.params);
    assert_eq!(last.params["name"], "24V", "{}", last.params);
    assert_eq!(row(&shell, "24V", "Voltage").2, "48 V DC");
    // So does a cross-section, the one thing the row's wires may ask for.
    done(&mut shell, "edit.undo", json!({}));
    type_cell(&mut shell, &feed, "mm²", "2.5");
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "potential.define", "{}", last.params);
    assert_eq!(last.params["name"], "24V", "{}", last.params);
    assert_eq!(last.params["props"], json!({"csa": "2.5"}), "{}", last.params);
    shell.shutdown();
}

/// The other definition cells of a row nobody named ask for its name too; a gesture over two undefined rows is
/// refused per cell.
#[test]
fn the_other_cells_ask_for_a_name_and_one_row_per_gesture() {
    let tmp = Tmp::new("potdef-rules");
    let mut shell = undefined(&tmp);
    let l = potential_at(&mut shell, "101", "-101G1:L");
    let n = potential_at(&mut shell, "101", "-101G1:N");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));

    let (key, _, _) = row(&shell, &l, "Type");
    let steps = shell.recorded_commands().len();
    for (label, text) in [("Class", "control"), ("Colour", "BK")] {
        let column = col(&shell, label);
        done(
            &mut shell,
            "table.edit",
            json!({"kind": "potentials", "row": key, "column": column}),
        );
        done(
            &mut shell,
            "table.input",
            json!({"kind": "potentials", "text": text}),
        );
        let why = failed(&mut shell, "table.commit", json!({"kind": "potentials"}));
        assert_eq!(
            why,
            "Give this potential a name or a type first, such as 24V or L+."
        );
        done(&mut shell, "ui.dismiss", json!({}));
    }
    assert_eq!(shell.recorded_commands().len(), steps);

    // Two undefined rows named in one gesture: each defining cell is invalid, nothing commits.
    let (k1, _, _) = row(&shell, &l, "Type");
    let (k2, _, _) = row(&shell, &n, "Type");
    let name = col(&shell, "Potential");
    let steps = shell.recorded_commands().len();
    done(
        &mut shell,
        "table.set",
        json!({"kind": "potentials", "rows": [k1, k2], "column": name, "value": "P"}),
    );
    assert_eq!(
        invalid_lines(
            &shell,
            "a potential without a definition can only be defined on its own row"
        ),
        2,
        "{}",
        shell.describe()
    );
    assert_eq!(shell.recorded_commands().len(), steps, "nothing commits");
    failed(&mut shell, "preview.apply", json!({}));
    done(&mut shell, "preview.cancel", json!({}));
    assert_eq!(shell.recorded_commands().len(), steps);
    shell.shutdown();
}

/// The record ID of the item of the page shown that `pick` finds, as `select.set` takes it.
fn pick_id(shell: &ShellModel, pick: impl Fn(&PageTables) -> Option<String>) -> String {
    pick(&shell.canvas().unwrap().page().tables).expect("the item")
}

/// Types `text` in the potential's row `path` of the sheet on show.
fn say(shell: &mut ShellModel, path: &str, text: &str) {
    done(
        shell,
        "props.set",
        json!({"row": format!("potential_def/{path}"), "value": text}),
    );
}

/// The text of row `key` of the sheet on show, empty for none.
fn shown(shell: &ShellModel, key: &str) -> String {
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, row) = ew_viewmodel::properties::find_row(sheet, key).unwrap_or_else(|| panic!("no row {key}"));
    match &row.value {
        ew_api::output::RowValue::One { text, .. } => text.clone(),
        _ => String::new(),
    }
}

/// Potential… shows the potential in Properties from each of its surfaces, defined or not (doc 08 §14.4 rule 1): the
/// Draw menu beside Bond on a selected wire, the menu over a junction and the palette on a terminal; the canvas marks
/// its wires, and what is typed there defines it where the person pointed. With no one point selected it is disabled
/// with its reason; a symbol with several connection points does not offer it.
#[test]
fn potential_from_the_menu_the_context_menu_and_the_palette() {
    let tmp = Tmp::new("potdef-action");
    let mut shell = undefined(&tmp);
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));

    // Nothing selected: disabled with its reason, whole.
    done(&mut shell, "page.goto", json!({"folio": "102"}));
    let reason = common::refused(&mut shell, "potential.show", json!({}));
    assert_eq!(
        ew_viewmodel::strings::text(ew_viewmodel::strings::Key::run_time(reason)),
        "Select one wire, junction or terminal"
    );

    // The Draw menu, beside Bond, on a selected wire.
    let draw = ew_viewmodel::actions::menu_model(&shell)
        .into_iter()
        .find(|m| m.menu == ew_viewmodel::actions::Menu::Draw)
        .unwrap();
    let ids: Vec<&str> = draw
        .entries
        .iter()
        .flat_map(|e| e.items())
        .map(|i| i.id)
        .collect();
    let bond = ids.iter().rposition(|i| *i == "bond.draw").expect("Bond");
    assert_eq!(ids.get(bond + 1), Some(&"potential.show"), "{ids:?}");
    // A wire between two pins, so that the potential is picked at its first one.
    let (wire, from) = {
        let tables = &shell.canvas().unwrap().page().tables;
        tables
            .connections
            .iter()
            .find_map(|c| match c.a {
                ew_api::output::TableEnd::Cp { function, idx } if c.kind != "bus" => Some((
                    c.id,
                    json!({"cp": {"function": function.to_string(), "idx": idx}}),
                )),
                _ => None,
            })
            .expect("a wire from a pin")
    };
    done(&mut shell, "select.set", json!({"ids": [wire.to_string()]}));
    done(&mut shell, "potential.show", json!({}));
    assert!(shell.palette().is_none(), "no form");
    assert_eq!(shell.properties_row().as_deref(), Some("potential_def/name"));
    let marked = shell.selected_paths(0).len();
    let on_it = {
        let tables = &shell.canvas().unwrap().page().tables;
        let of = |w| {
            let cp = tables.cps.iter().find(|c| c.connections.contains(&w))?;
            cp.potential.as_ref().map(|p| p.name.clone())
        };
        tables.connections.iter().filter(|c| of(c.id) == of(wire)).count()
    };
    assert!(on_it >= 1);
    assert_eq!(marked, on_it, "the canvas marks its wires");

    let steps = shell.recorded_commands().len();
    say(&mut shell, "name", "FEED-A");
    assert_eq!(shell.recorded_commands().len(), steps + 1, "one step");
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "potential.define");
    assert_eq!(last.params["at"], from, "{}", last.params);
    assert_eq!(row(&shell, "FEED-A", "Type").1, "potential_def");
    // The same place now changes the definition: nobody is told that there is one.
    say(&mut shell, "ptype", "L+");
    say(&mut shell, "voltage", "24 V DC");
    assert_eq!(shown(&shell, "potential_def/ptype"), "L+");
    assert_eq!(shown(&shell, "potential_def/voltage"), "24 V DC");
    let why = failed(
        &mut shell,
        "props.set",
        json!({"row": "potential_def/voltage", "value": "lots"}),
    );
    assert_eq!(
        why,
        "“lots” is not a voltage. Type a number and V, such as 24 V DC."
    );
    let why = failed(
        &mut shell,
        "props.set",
        json!({"row": "potential_def/ptype", "value": "warm"}),
    );
    assert!(why.contains("L1, L2, L3"), "{why}");

    // The canvas context menu over a junction.
    let junction = pick_id(&shell, |t| t.junctions.last().map(|j| j.id.to_string()));
    done(&mut shell, "select.set", json!({"ids": [junction]}));
    let item =
        ew_viewmodel::command_bar::canvas_menu(&shell, ew_viewmodel::command_bar::MenuSpot::Object, None)
            .into_iter()
            .find(|i| i.id == "potential.show")
            .expect("Potential… over a junction");
    assert_eq!(item.label, "Potential…");
    assert!(item.enabled, "{:?}", item.reason);
    done(&mut shell, item.id, item.params);
    say(&mut shell, "name", "FEED-B");
    assert_eq!(row(&shell, "FEED-B", "Type").1, "potential_def");

    // The palette, by "potential", on a terminal.
    done(&mut shell, "page.goto", json!({"folio": "101"}));
    let terminal = pick_id(&shell, |t| {
        t.reps.iter().find(|r| r.terminal).map(|r| r.id.to_string())
    });
    done(&mut shell, "select.set", json!({"ids": [terminal]}));
    done(&mut shell, "tools.palette", json!({}));
    shell.set_palette_query("supply");
    let at = shell
        .palette_entries()
        .iter()
        .position(|e| e.id == "potential.show")
        .expect("found by supply");
    shell.select_palette_entry(at);
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    say(&mut shell, "name", "FEED-C");
    assert_eq!(row(&shell, "FEED-C", "Type").1, "potential_def");

    // Over a symbol with several connection points, not a terminal, the context menu does not offer it.
    let coil = pick_id(&shell, |t| {
        t.reps
            .iter()
            .find(|r| {
                !r.terminal
                    && t.cps
                        .iter()
                        .filter(|c| r.functions.first() == Some(&c.function))
                        .count()
                        > 1
            })
            .map(|r| r.id.to_string())
    });
    done(&mut shell, "select.set", json!({"ids": [coil]}));
    assert!(
        !ew_viewmodel::command_bar::canvas_menu(&shell, ew_viewmodel::command_bar::MenuSpot::Object, None)
            .iter()
            .any(|i| i.id == "potential.show")
    );
    shell.shutdown();
}

/// The Potentials node named `name`.
fn node(shell: &ShellModel, name: &str) -> ew_viewmodel::navigators::NavNode {
    let t = shell.nav(NavKind::Potentials).and_then(|n| n.table()).unwrap();
    t.nodes
        .iter()
        .find(|n| n.role == NavRole::Potential && n.label == name)
        .cloned()
        .unwrap_or_else(|| panic!("no potential {name}"))
}

/// A row of Potentials shows the potential in Properties, not its wires, whether it has a definition or not and
/// whatever page is on show; a voltage typed there on one nobody named refuses as in the table, F2 on the row names it,
/// and the row's menu offers Potential….
#[test]
fn a_row_of_potentials_shows_the_potential() {
    let tmp = Tmp::new("potdef-row");
    let mut shell = undefined(&tmp);
    let l = potential_at(&mut shell, "101", "-101G1:L");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    done(&mut shell, "props.show", json!({"on": true}));
    let undefined = node(&shell, &l);
    for folio in ["101", "103"] {
        done(&mut shell, "page.goto", json!({ "folio": folio }));
        done(
            &mut shell,
            "navigator.select",
            json!({"kind": "potentials", "keys": [undefined.key]}),
        );
        assert_eq!(shown(&shell, "potential_def/name"), l, "{folio}");
        assert_eq!(shell.selection().items.len(), 1, "{folio}: the potential");
    }
    let steps = shell.recorded_commands().len();
    let why = failed(
        &mut shell,
        "props.set",
        json!({"row": "potential_def/voltage", "value": "230 V AC"}),
    );
    assert_eq!(
        why,
        "Give this potential a name or a type first, such as 24V or L+."
    );
    assert_eq!(shell.recorded_commands().len(), steps);
    let menu = ew_viewmodel::command_bar::navigator_row_menu(&shell, NavKind::Potentials, &undefined);
    let items: Vec<(&str, String, bool)> = menu.iter().map(|i| (i.id, i.label.clone(), i.enabled)).collect();
    assert_eq!(items, [("potential.show", "Potential…".to_owned(), true)]);

    say(&mut shell, "name", "FEED-P");
    assert_eq!(shown(&shell, "potential_def/name"), "FEED-P");
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(
        shown(&shell, "potential_def/name"),
        l,
        "Undo takes the definition back"
    );

    done(
        &mut shell,
        "navigator.rename",
        json!({"kind": "potentials", "text": "FEED-R"}),
    );
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "potential.define", "{}", last.params);
    assert_eq!(
        shown(&shell, "potential_def/name"),
        "FEED-R",
        "the sheet stays on it"
    );
    say(&mut shell, "voltage", "230 V AC");
    let defined = node(&shell, "FEED-R");
    assert_eq!(defined.kinds, ["potential_def"]);
    shell.shutdown();
}

/// A type on show that only the pin's role gives counts as typed when a person confirms it, with Enter, from the list or
/// typed again: the potential is defined, and the voltage it refused is taken then (doc 08 §14.4 rule 3). A field that
/// is only opened and left writes nothing.
#[test]
fn a_type_on_show_confirmed_defines_the_potential() {
    let tmp = Tmp::new("potdef-confirm");
    let mut shell = undefined(&tmp);
    let n = potential_at(&mut shell, "101", "-101G1:N");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    let key = node(&shell, &n).key;
    done(&mut shell, "props.show", json!({"on": true}));
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "potentials", "keys": [key]}),
    );
    let ptype = "potential_def/ptype";
    assert_eq!(shown(&shell, ptype), "N", "by the pin's role");
    let steps = shell.recorded_commands().len();
    let volts = json!({"row": "potential_def/voltage", "value": "0 V AC"});
    failed(&mut shell, "props.set", volts.clone());
    done(&mut shell, "props.cancel", json!({}));
    for (row, params) in [
        (ptype, json!({})),
        ("potential_def/name", json!({"confirm": true})),
    ] {
        done(&mut shell, "props.edit", json!({ "row": row }));
        done(&mut shell, "props.commit", params);
        assert_eq!(
            shell.recorded_commands().len(),
            steps,
            "{row}: only opened and left"
        );
    }
    for how in ["enter", "typed", "list", "set"] {
        done(&mut shell, "props.edit", json!({ "row": ptype }));
        match how {
            "enter" => done(&mut shell, "props.commit", json!({"confirm": true})),
            "typed" => {
                done(&mut shell, "props.input", json!({"text": "N"}));
                done(&mut shell, "props.commit", json!({}));
            }
            "list" => {
                let choices = shell.property_grid().choices().expect("the types");
                let at = choices.items.iter().position(|(_, v)| *v == json!("n"));
                done(&mut shell, "props.choose", json!({"index": at.expect("N")}));
            }
            _ => say(&mut shell, "ptype", "N"),
        }
        let last = shell.recorded_commands().last().unwrap();
        assert_eq!(last.cmd, "potential.define", "{how}: {}", last.params);
        assert_eq!(last.params["ptype"], "n", "{how}: {}", last.params);
        if how != "set" {
            done(&mut shell, "edit.undo", json!({}));
        }
    }
    done(&mut shell, "props.set", volts);
    assert_eq!(shown(&shell, "potential_def/voltage"), "0 V AC");
    shell.shutdown();
}

/// A type that is no conductor's word (Signal) defines the potential under the name it prints, in Properties and in the
/// table, where it was refused for want of a name; so does that name typed again. Of several wires, one without a
/// definition, Type says why it does not open.
#[test]
fn a_signal_is_defined_under_the_name_it_prints() {
    let tmp = Tmp::new("potdef-signal");
    let mut shell = undefined(&tmp);
    let name = potential_at(&mut shell, "102", "-102F1:2");
    done(&mut shell, "page.goto", json!({"folio": "102"}));
    let wires: Vec<String> = {
        let t = &shell.canvas().unwrap().page().tables;
        let of = |pin: &str| {
            t.cps
                .iter()
                .find(|c| c.label == pin)
                .and_then(|c| c.connections.first())
        };
        ["-102F1:2", "-102F1:1"]
            .map(|p| of(p).expect("a wire").to_string())
            .into()
    };
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "select.set", json!({ "ids": wires }));
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, row_) = ew_viewmodel::properties::find_row(sheet, "potential_def/ptype").expect("Type");
    let note = row_.note.as_ref().expect("why it does not open").english();
    assert!(note.contains("no definition yet"), "{note}");

    done(&mut shell, "select.set", json!({"ids": [&wires[0]]}));
    for (path, text) in [("ptype", "signal"), ("name", &name)] {
        say(&mut shell, path, text);
        let last = shell.recorded_commands().last().unwrap().clone();
        assert_eq!(
            (last.cmd.as_str(), &last.params["name"]),
            ("potential.define", &json!(name))
        );
        assert_eq!(shown(&shell, "potential_def/name"), name);
        done(&mut shell, "edit.undo", json!({}));
    }
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    type_cell(&mut shell, &name, "Type", "signal");
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.params["name"], name, "{}", last.params);
    assert_eq!(row(&shell, &name, "Type").1, "potential_def");
    shell.shutdown();
}

/// A change of a potential that changes its wires' colour says so once, with the count (doc 08 §14.4 rule 9): the 0V of
/// the sample's power supply is white at 24 V DC by the profile, and another colour at a voltage the profile has no row
/// for; clearing that voltage gives the power supply's 24 V DC back, which says so too.
#[test]
fn a_changed_voltage_says_what_the_wires_became() {
    let tmp = Tmp::new("potdef-wires");
    let mut shell = undefined(&tmp);
    let zero = potential_at(&mut shell, "102", "-X1021:5/b");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    let key = node(&shell, &zero).key;
    done(&mut shell, "props.show", json!({"on": true}));
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "potentials", "keys": [key]}),
    );
    say(&mut shell, "name", "0V");
    let toasts = |shell: &ShellModel| -> Vec<String> {
        let shown = shell.notifications();
        shown.visible().iter().map(|n| n.text.clone()).collect()
    };
    let before = toasts(&shell);
    say(&mut shell, "voltage", "230 V AC");
    let said: Vec<String> = toasts(&shell)
        .into_iter()
        .filter(|t| !before.contains(t))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("0V: "), "{said:?}");
    assert!(said[0].contains("wires changed from"), "{said:?}");
    assert!(said[0].contains("WH"), "{said:?}");
    // What feeds it is the power supply as it is, whatever voltage is typed.
    let fed = shown(&shell, "potential_def/derived.fed_from");
    assert!(fed.ends_with("output 24 V DC"), "{fed}");
    say(&mut shell, "voltage", "");
    let back: Vec<String> = toasts(&shell)
        .into_iter()
        .filter(|t| !before.contains(t) && !said.contains(t))
        .collect();
    assert_eq!(back.len(), 1, "{back:?}");
    assert!(back[0].contains("WH."), "{back:?}");
    shell.shutdown();
}
