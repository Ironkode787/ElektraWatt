// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the window: in the Potentials table, a potential
//! known only at its connection points (no definition) has editable Name and Type cells (their AccessKit
//! names do not end ", read-only"); a double click on the Name opens the cell editor, and the typed name defines the
//! potential in one step.

use crate::clicks_and_places::click_on;
use crate::support;

use egui::{Modifiers, PointerButton, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ew_ui::app::App;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::ShellModel;
use serde_json::json;
use support::{Scripted, Tmp, done, harness, settle, wait_for_page};

/// The accessible name of the cell (row `node`, column labelled `label`) of the Potentials table on show.
fn cell_name(shell: &ShellModel, node: u32, label: &str) -> String {
    let n = shell.nav(NavKind::Potentials).unwrap();
    let t = n.table().unwrap();
    let c = t.columns.iter().position(|c| c.label == label).unwrap();
    let rows = n.visible();
    let at = rows
        .iter()
        .position(|r| r.node == node)
        .expect("the row is on show")
        + 1;
    let text = &t.nodes[node as usize].cells[c];
    let head = if text.is_empty() {
        label.to_owned()
    } else {
        format!("{label} {text}")
    };
    format!("{head}, row {at} of {}", rows.len())
}

/// The Potentials table on show. The sample defines its supplies' potentials only (L1 … PE, 24V, 0V): the potentials
/// behind a protective device or a contact are known only at their connection points.
fn potentials_table(shell: &mut ShellModel) {
    done(shell, "navigator.show", json!({"kind": "potentials"}));
    done(shell, "navigator.table", json!({"kind": "potentials"}));
}

#[test]
fn the_type_cell_of_an_undefined_potential_is_editable() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h: Harness<'static, App> = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    wait_for_page(&mut h);
    let shell = h.state_mut().shell_mut();
    potentials_table(shell);
    let (node, label) = {
        let t = shell.nav(NavKind::Potentials).and_then(|n| n.table()).unwrap();
        let i = t
            .nodes
            .iter()
            .position(|n| n.table_row && n.kinds == ["cp"])
            .expect("a potential known only at a CP");
        (u32::try_from(i).unwrap(), t.nodes[i].label.clone())
    };
    done(
        shell,
        "navigator.filter",
        json!({"kind": "potentials", "text": label}),
    );
    done(
        shell,
        "ui.focus",
        json!({"area": "navigator", "kind": "potentials"}),
    );
    settle(&mut h);

    // The pane shows the key column and Type; Voltage is right of the pane (the table scrolls there).
    let shell = h.state().shell();
    let ty = cell_name(shell, node, "Type");
    let name = cell_name(shell, node, "Potential");
    for cell in [&ty, &name] {
        assert!(h.query_by_label(cell).is_some(), "{cell} is editable");
        assert!(
            h.query_by_label(&format!("{cell}, read-only")).is_none(),
            "{cell} is not read-only"
        );
    }

    // The Potential cell is the row's link cell: a click puts the cursor on it and F2 edits it, as every typed cell.
    let at = h.get_by_label(&name).rect().center();
    let open = |h: &mut Harness<'static, App>| {
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_ok();
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        settle(h);
        h.key_press(egui::Key::F2);
        settle(h);
    };
    let edit = |h: &Harness<'static, App>| {
        let mode = h.state().shell().nav(NavKind::Potentials)?.table_mode()?;
        mode.edit().cloned()
    };
    open(&mut h);
    assert_eq!(edit(&h).expect("F2 opens the cell editor").column, "potential");
    let steps = h.state().shell().recorded_commands().len();
    // Enter in the cell nobody typed in closes it and defines nothing.
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(edit(&h).is_none(), "the editor is closed");
    assert_eq!(h.state().shell().recorded_commands().len(), steps);
    open(&mut h);
    let shell = h.state_mut().shell_mut();
    done(
        shell,
        "table.input",
        json!({"kind": "potentials", "text": "24VDC-9"}),
    );
    done(shell, "table.commit", json!({"kind": "potentials"}));
    settle(&mut h);
    assert_eq!(h.state().shell().recorded_commands().len(), steps + 1);
    let last = h.state().shell().recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "potential.define");
    assert_eq!(last.params["name"], "24VDC-9", "{}", last.params);
    h.state_mut().shell_mut().shutdown();
}

/// The row with a context menu, in the window `h` on a copy of the sample: the Potentials table
/// filtered to the first row with a point to define its potential at; the accessible name of its
/// Potential cell and the point (the census opens its menu too).
pub(crate) fn a_row_to_define(
    h: &mut Harness<'static, App>,
) -> (String, (impl std::fmt::Display + use<>, u16)) {
    let shell = h.state_mut().shell_mut();
    potentials_table(shell);
    let (node, label, at) = {
        let t = shell.nav(NavKind::Potentials).and_then(|n| n.table()).unwrap();
        let i = t
            .nodes
            .iter()
            .position(|n| n.table_row && n.define_at.is_some())
            .expect("a potential with a point to define it at");
        (
            u32::try_from(i).unwrap(),
            t.nodes[i].label.clone(),
            t.nodes[i].define_at.clone().map(|d| (d.function, d.idx)).unwrap(),
        )
    };
    done(
        shell,
        "navigator.filter",
        json!({"kind": "potentials", "text": label}),
    );
    settle(h);
    (cell_name(h.state().shell(), node, "Potential"), at)
}

/// A right click on a Potentials row picks its potential and offers Potential…, which puts the cursor on its Name in
/// Properties; the name typed there defines it at the row's point, and Voltage shows an example under its field
/// (doc 08 §14.4 rules 1 and 6).
#[test]
fn a_potentials_row_is_named_in_properties() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h: Harness<'static, App> = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    wait_for_page(&mut h);
    let (name, at) = a_row_to_define(&mut h);
    h.get_by_label(&name).click_secondary();
    settle(&mut h);
    h.get_by_label("Potential…").click();
    settle(&mut h);
    let shell = h.state().shell();
    assert_eq!(shell.properties_row().as_deref(), Some("potential_def/name"));
    let steps = shell.recorded_commands().len();
    done(
        h.state_mut().shell_mut(),
        "props.set",
        json!({"row": "potential_def/name", "value": "FEED-W"}),
    );
    settle(&mut h);
    let shell = h.state().shell();
    assert_eq!(shell.recorded_commands().len(), steps + 1);
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "potential.define");
    assert_eq!(
        last.params["at"],
        json!({"cp": {"function": at.0.to_string(), "idx": at.1}})
    );
    let example = "Such as 230 V AC or 24 V DC.";
    assert!(h.query_by_label(example).is_none(), "the cursor is on Name");
    done(
        h.state_mut().shell_mut(),
        "props.edit",
        json!({"row": "potential_def/voltage"}),
    );
    settle(&mut h);
    assert!(h.query_by_label(example).is_some());
    done(h.state_mut().shell_mut(), "props.cancel", json!({}));
    done(
        h.state_mut().shell_mut(),
        "props.set",
        json!({"row": "potential_def/ptype", "value": "L2"}),
    );
    done(
        h.state_mut().shell_mut(),
        "props.edit",
        json!({"row": "potential_def/voltage"}),
    );
    settle(&mut h);
    assert!(
        h.query_by_label("Between the phases, such as 400 V AC.")
            .is_some()
    );
    h.state_mut().shell_mut().shutdown();
}

/// Escape in a context menu closes the menu and nothing else: the selection stays, as Escape in the
/// app menu does.
#[test]
fn escape_in_a_context_menu_keeps_the_selection() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h: Harness<'static, App> = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    wait_for_page(&mut h);
    // A potential known only at its points: its row offers Potential….
    let (name, _) = a_row_to_define(&mut h);
    done(
        h.state_mut().shell_mut(),
        "select.set",
        json!({"refs": ["-102F1"]}),
    );
    settle(&mut h);
    h.get_by_label(&name).click_secondary();
    settle(&mut h);
    assert!(h.query_by_label("Potential…").is_some(), "the context menu");
    let selected = h.state().shell().selection().items.clone();
    assert!(!selected.is_empty());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label("Potential…").is_none(), "the menu closed");
    assert_eq!(
        h.state().shell().selection().items,
        selected,
        "the selection stays"
    );
    h.state_mut().shell_mut().shutdown();
}

/// Save in the bar, clicked while a potential's name is being typed in Properties, saves the name typed (doc 16a §6.8).
#[test]
fn save_takes_the_potentials_name_its_click_left() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h: Harness<'static, App> = harness(&tmp, Scripted::default(), Some(dir.clone()));
    settle(&mut h);
    wait_for_page(&mut h);
    let (name, _) = a_row_to_define(&mut h);
    h.get_by_label(&name).click_secondary();
    settle(&mut h);
    h.get_by_label("Potential…").click();
    settle(&mut h);
    done(
        h.state_mut().shell_mut(),
        "props.edit",
        json!({"row": "potential_def/name"}),
    );
    settle(&mut h);
    for c in "FEED-W".chars() {
        h.event(egui::Event::Text(c.to_string()));
        settle(&mut h);
    }
    click_on(&mut h, Role::Button, "Save");
    settle(&mut h);
    let shell = h.state_mut().shell_mut();
    assert!(!shell.is_dirty(), "saved with what was typed");
    let (saved, _) = ew_viewmodel::ew_api::Session::open_read_only(&dir, "test").expect("the saved project");
    let q = saved.query();
    assert!(
        q.potential_defs()
            .iter()
            .any(|(_, d)| d.name.to_string() == "FEED-W")
    );
    shell.shutdown();
}
