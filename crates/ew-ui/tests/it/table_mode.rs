// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Table mode in the window and the navigator group's menu: the platform's copy and paste events in a navigator's table
//! run `table.copy` and `table.paste` (the TSV goes to the system clipboard), the table card in the navigator's pane
//! with its Drop buttons and Apply, and the left dock's "All tabs" menu that reaches every navigator tab hidden behind
//! the tab strip's overflow; the accessible-name walker after every step (`settle`).

use crate::support;

use egui::OutputCommand;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::layout::PaneKind;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::ShellModel;
use serde_json::json;
use support::{Tmp, done, settle};

/// The window on a writable copy of the sample.
fn window(tmp: &Tmp) -> Harness<'static, App> {
    support::on_sample_first_page(tmp)
}

/// The Terminal strips navigator in table mode, filtered to the strip -X1021, sorted by Terminal, with the focus.
fn strips_table(h: &mut Harness<'static, App>) {
    let shell = h.state_mut().shell_mut();
    done(shell, "navigator.show", json!({"kind": "strips"}));
    done(shell, "navigator.table", json!({"kind": "strips"}));
    done(
        shell,
        "navigator.filter",
        json!({"kind": "strips", "text": "strip:-X1021"}),
    );
    let by = shell
        .nav(NavKind::Strips)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.columns
                .iter()
                .find(|c| c.label == "Terminal")
                .map(|c| c.key.clone())
        })
        .unwrap();
    done(shell, "navigator.sort", json!({"kind": "strips", "by": by}));
    done(shell, "ui.focus", json!({"area": "navigator", "kind": "strips"}));
    settle(h);
}

/// In the window: with the Terminal strips table focused, the platform's copy event (Ctrl+C) runs `table.copy`
/// and hands the TSV to the system clipboard; its paste event (Ctrl+V) runs `table.paste` with the system clipboard's
/// text: pasted back onto the same row it changes nothing; a read-only cell opens the table card in the pane, whose
/// Drop button ends the gesture.
#[test]
fn copy_and_paste_events_run_the_table_actions() {
    let tmp = Tmp::new();
    let mut h = window(&tmp);
    strips_table(&mut h);
    h.event(egui::Event::Copy);
    h.step();
    let copied = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
        .expect("the frame hands the TSV to the system clipboard");
    // The Pos column after the key column.
    assert!(
        copied.starts_with("Strip\tPos\tTerminal\tFunction text\t"),
        "{copied}"
    );
    assert_eq!(copied.lines().count(), 2, "the header and the cursor row");
    settle(&mut h);
    let rev = h.state().shell().revision();
    h.event(egui::Event::Paste(copied));
    settle(&mut h);
    assert_eq!(h.state().shell().revision(), rev, "the same text changes nothing");
    assert!(h.state().shell().property_grid().card().is_none());
    // A read-only cell: the card in the pane, Drop ends the gesture.
    h.event(egui::Event::Paste("X".into()));
    settle(&mut h);
    let gesture = h
        .state()
        .shell()
        .table_gesture()
        .cloned()
        .expect("the table card");
    assert_eq!(gesture.blocking(), 1);
    // No cell can be applied: Apply is disabled (its reason is the tooltip), Cancel and Leave out stay.
    let applies: Vec<_> = h.query_all_by_label("Apply").collect();
    assert!(!applies.is_empty(), "the card's Apply");
    for a in applies {
        assert!(a.accesskit_node().is_disabled(), "Apply with nothing to apply");
    }
    h.query_all_by_label("Leave out")
        .next()
        .expect("Leave out")
        .click();
    settle(&mut h);
    assert!(h.state().shell().table_gesture().is_none());
    assert_eq!(h.state().shell().revision(), rev);
    h.state_mut().shell_mut().shutdown();
}

/// What the table card draws for its blocked cell, "row · column · text · reason": the labels of the frame that hold the
/// dot between the words and name the Strip column in either language.
fn table_card_lines(h: &Harness<'static, App>) -> Vec<String> {
    h.root()
        .children_recursive()
        .filter_map(|n| {
            let n = n.accesskit_node();
            n.label().or_else(|| n.value())
        })
        .filter(|l| l.contains(" · ") && (l.contains("Strip") || l.contains("Klemmenstrook")))
        .collect()
}

/// In the window, not in the text interface: the table card's line for a cell that cannot be set names the cell's
/// column in the language the window has. A card opened in English reads Dutch after `view.language`, and one opened in
/// Dutch reads Dutch from the start and English after the switch back (the column is a keyed text, worded where the card
/// is drawn).
#[test]
fn the_table_cards_line_reads_in_the_windows_language() {
    let tmp = Tmp::new();
    let mut h = window(&tmp);
    strips_table(&mut h);
    // The card opened in English.
    h.event(egui::Event::Paste("X".into()));
    settle(&mut h);
    assert_eq!(h.state().shell().table_gesture().map(|g| g.blocking()), Some(1));
    let english = table_card_lines(&h);
    assert!(
        english.iter().any(|l| l.contains(" · Strip · ")),
        "the card's line in English: {english:?}"
    );
    // The same card after the switch: its column heading in Dutch, none of the English left.
    support::dispatch(&mut h, "view.language", json!({"value": "nl"}));
    settle(&mut h);
    let dutch = table_card_lines(&h);
    assert!(
        dutch.iter().any(|l| l.contains(" · Klemmenstrook · ")),
        "the open card follows the switch: {dutch:?}"
    );
    assert!(dutch.iter().all(|l| !l.contains(" · Strip · ")), "{dutch:?}");
    // The card dropped and opened again in Dutch: Dutch from the start; back in English, English.
    h.query_all_by_label("Weglaten").next().expect("Weglaten").click();
    settle(&mut h);
    assert!(h.state().shell().table_gesture().is_none());
    h.event(egui::Event::Paste("X".into()));
    settle(&mut h);
    let fresh = table_card_lines(&h);
    assert!(
        fresh.iter().any(|l| l.contains(" · Klemmenstrook · ")),
        "a card opened in Dutch: {fresh:?}"
    );
    support::dispatch(&mut h, "view.language", json!({"value": "en"}));
    settle(&mut h);
    let back = table_card_lines(&h);
    assert!(
        back.iter().any(|l| l.contains(" · Strip · ")),
        "back in English: {back:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// The navigator group draws no tab bar; every navigator is one named rail button away
/// (a click shows it in the group), Ctrl+`<n>` picks the n-th entry, and the Project entry's segmented control switches
/// between Pages and Devices.
#[test]
fn every_tab_of_the_left_dock_is_reachable() {
    let tmp = Tmp::new();
    let mut h = window(&tmp);
    settle(&mut h);
    assert!(
        h.query_by_label("All tabs").is_none(),
        "the navigator group has no tab bar"
    );
    for (title, pane) in [
        ("Terminal strips", PaneKind::Navigator(NavKind::Strips)),
        ("Cables", PaneKind::Navigator(NavKind::Cables)),
        ("Potentials", PaneKind::Navigator(NavKind::Potentials)),
        ("Project structure", PaneKind::Navigator(NavKind::Structure)),
        ("Connections", PaneKind::Navigator(NavKind::Connections)),
        ("PLC", PaneKind::Navigator(NavKind::Plc)),
        ("Interruption points", PaneKind::Navigator(NavKind::Ips)),
        ("Parts", PaneKind::Navigator(NavKind::Parts)),
        ("Report blocks", PaneKind::Navigator(NavKind::Blocks)),
        ("Unplaced devices", PaneKind::Navigator(NavKind::Unplaced)),
        ("Project", PaneKind::Pages),
    ] {
        h.get_by_role_and_label(egui::Role::Button, title).click();
        settle(&mut h);
        assert_eq!(
            h.state().shell().layout().shown_in_place_of(PaneKind::Pages),
            Some(pane),
            "{title}"
        );
    }
    // Ctrl+2 is the second entry (Terminal strips).
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Num2);
    settle(&mut h);
    assert_eq!(
        h.state().shell().layout().shown_in_place_of(PaneKind::Pages),
        Some(PaneKind::Navigator(NavKind::Strips))
    );
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Num1);
    settle(&mut h);
    // The segmented control under the Project header: Pages chosen, Devices one click away.
    h.get_by_role_and_label(egui::Role::Tab, "Devices").click();
    settle(&mut h);
    assert_eq!(
        h.state().dock_active_beside(PaneKind::Pages),
        Some(PaneKind::Navigator(NavKind::Devices))
    );
    h.state_mut().shell_mut().shutdown();
}

/// The key of the Terminal strips row on show whose cell in column `label` is `text`.
fn strips_row(shell: &ShellModel, label: &str, text: &str) -> String {
    let n = shell.nav(NavKind::Strips).expect("the navigator");
    let t = n.table().expect("its table");
    let c = t
        .columns
        .iter()
        .position(|c| c.label == label)
        .expect("the column");
    n.visible()
        .iter()
        .map(|r| &t.nodes[r.node as usize])
        .find(|node| node.cells[c] == text)
        .unwrap_or_else(|| panic!("no row with {label} {text}"))
        .key
        .clone()
}

/// The text of the cell in column `label` of row `key`.
fn strips_cell(shell: &ShellModel, key: &str, label: &str) -> String {
    let n = shell.nav(NavKind::Strips).expect("the navigator");
    let t = n.table().expect("its table");
    let c = t
        .columns
        .iter()
        .position(|c| c.label == label)
        .expect("the column");
    t.nodes.iter().find(|x| x.key == key).expect("the row").cells[c].clone()
}

/// In the window: the strip editor on -X1021 is the Terminal strips grid; an
/// accessory row is a row of the grid (its cells named like a terminal row's); with two parts of one number in the
/// project, Add accessory of that number opens the chooser list (a `ListBox` named "Choose the part", its rows `ListBoxOption`s with
/// position and set size), Down and Enter pick the second part (one `fields.set` of `strip.accessories`), and the list
/// closes; the accessible-name walker after every step.
#[test]
fn the_strip_editor_and_its_chooser_list() {
    let tmp = Tmp::new();
    let mut h = window(&tmp);
    // Two end plates of one number by two makers, so that Add accessory of that number has to ask.
    let csv = tmp.0.join("plates.csv");
    std::fs::write(
        &csv,
        "key,manufacturer,part_number,kind,type_designation,description,unit,test_data,tech_data\n\
         ACME end plate,ACME,EP-9,accessory,,End plate,piece,,\n\
         Other end plate,Other,EP-9,accessory,,End plate,piece,,\n",
    )
    .expect("the parts table");
    // Read for the sample's project, as `ew import parts` reads a table into it.
    let (sample, _) =
        ew_viewmodel::ew_api::Session::open_read_only(std::path::Path::new(ew_testdir::SAMPLE), "test")
            .expect("the sample");
    let read = ew_viewmodel::ew_api::import::read_parts_tables(&csv, &sample).expect("the row read");
    {
        let shell = h.state_mut().shell_mut();
        done(
            shell,
            "command.run",
            json!({"cmd": "parts.import", "params": read.params()}),
        );
        done(shell, "strip.edit", json!({"strip": "-X1021"}));
        let k8 = strips_row(shell, "Terminal", "8");
        done(shell, "table.cell", json!({"kind": "strips", "row": k8}));
    }
    settle(&mut h);
    support::assert_accessible(&h);
    // Add accessory: two parts fit, the chooser list opens at the row.
    let rev = h.state().shell().revision();
    done(
        h.state_mut().shell_mut(),
        "strip.add_accessory",
        json!({"kind": "end_plate", "part": "EP-9"}),
    );
    settle(&mut h);
    support::assert_accessible(&h);
    assert_eq!(h.state().shell().revision(), rev, "nothing committed yet");
    let items = h
        .state()
        .shell()
        .nav(NavKind::Strips)
        .and_then(|n| n.table_mode())
        .and_then(|m| m.chooser())
        .expect("the chooser list")
        .items
        .clone();
    assert_eq!(items.len(), 2, "{items:?}");
    let list = h.get_by_label("Choose the part");
    assert_eq!(list.accesskit_node().role(), egui::accesskit::Role::ListBox);
    for (i, (text, _)) in items.iter().enumerate() {
        let option = h.get_by_label(text);
        let node = option.accesskit_node();
        assert_eq!(node.role(), egui::accesskit::Role::ListBoxOption);
        assert_eq!(node.position_in_set(), Some(i + 1));
        assert_eq!(node.size_of_set(), Some(2));
        assert_eq!(
            node.is_selected() == Some(true),
            i == 0,
            "the first row is active"
        );
    }
    // Down, Enter: the second part.
    h.key_press(egui::Key::ArrowDown);
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    support::assert_accessible(&h);
    assert_eq!(h.state().shell().revision(), rev.map(|r| r + 1), "one step");
    let last = h
        .state()
        .shell()
        .recorded_commands()
        .last()
        .expect("the commit")
        .clone();
    assert_eq!(last.cmd, "fields.set", "{}", last.params);
    assert_eq!(last.params["path"], "strip.accessories");
    assert!(h.query_by_label("Choose the part").is_none(), "the list closed");
    let shell = h.state().shell();
    let acc = strips_row(shell, "Pos", "8.1");
    let number = items[1].0.split(" (").next().expect("the part number");
    assert_eq!(strips_cell(shell, &acc, "Part"), number);
    // The accessory row is a row of the grid: its cells are named like a terminal row's.
    assert!(
        h.query_by_label_contains("Pos 8.1, row 10 of 12").is_some(),
        "the accessory row's Pos cell"
    );
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn pages_mode_toggle_and_structure_toolbar_work() {
    let tmp = Tmp::new();
    let mut h = support::on_sample_first_page(&tmp);

    // Pages mode segmented toggle switches Sections -> Flat -> Sections; the pages by structure are the Project
    // structure panel's.
    assert!(h.query_by_role_and_label(egui::Role::Tab, "Structure").is_none());
    h.get_by_role_and_label(egui::Role::Tab, "Flat").click();
    settle(&mut h);
    assert_eq!(
        h.state().shell().navigator().mode,
        ew_viewmodel::navigator::NavMode::Flat
    );
    h.get_by_role_and_label(egui::Role::Tab, "Sections").click();
    settle(&mut h);
    assert_eq!(
        h.state().shell().navigator().mode,
        ew_viewmodel::navigator::NavMode::Section
    );

    // Open Project structure pane and test toolbar buttons.
    h.get_by_role_and_label(egui::Role::Button, "Project structure")
        .click();
    settle(&mut h);
    assert!(!h.state().shell().structure_show_all_aspects());
    h.get_by_role_and_label(egui::Role::Button, "More aspects")
        .click();
    settle(&mut h);
    assert!(h.state().shell().structure_show_all_aspects());
    h.get_by_role_and_label(egui::Role::Button, "+ Function (=)")
        .click();
    settle(&mut h);
    assert!(matches!(
        h.state().shell().dialog(),
        Some(ew_viewmodel::shell::Dialog::Form(f)) if f.action == "structure.new"
    ));
    h.state_mut().shell_mut().shutdown();
}

/// FT-3064: when a cell in a bottom-dock table (Medium) is refused or ambiguous, the Preview tab comes to the front
/// over the table's own tab; the cell's reason, the two readings of an ambiguous number and Leave out stand on the
/// Preview tab where the person is looking.
#[test]
fn a_refused_and_ambiguous_table_cell_shows_its_reason_and_readings_on_the_preview_tab() {
    let tmp = Tmp::new();
    let mut h = window(&tmp);
    let row = {
        let shell = h.state_mut().shell_mut();
        done(shell, "navigator.show", json!({"kind": "media", "on": true}));
        shell
            .nav(NavKind::Media)
            .and_then(|n| n.table())
            .expect("the Medium table")
            .nodes[0]
            .key
            .clone()
    };
    settle(&mut h);
    // 1. An invalid value pasted into a cell: Preview comes to the front over Medium and shows the refusal reason and
    // Leave out.
    {
        let shell = h.state_mut().shell_mut();
        done(
            shell,
            "table.cell",
            json!({"kind": "media", "row": row, "column": "p_nom"}),
        );
        done(shell, "table.paste", json!({"kind": "media", "text": "high"}));
    }
    settle(&mut h);
    assert_eq!(
        h.state().dock_active_beside(PaneKind::Preview),
        Some(PaneKind::Preview),
        "Preview came to the front"
    );
    assert!(
        h.query_by_label_contains("not a pressure").is_some(),
        "the refusal reason is shown on the Preview tab"
    );
    h.query_all_by_label("Leave out")
        .next()
        .expect("Leave out")
        .click();
    settle(&mut h);
    assert!(h.state().shell().table_gesture().is_none());

    // 2. An ambiguous number typed into a cell: Preview comes to the front with both readings; choosing one and Apply
    // commits it.
    {
        let shell = h.state_mut().shell_mut();
        done(
            shell,
            "table.edit",
            json!({"kind": "media", "row": row, "column": "p_nom"}),
        );
        done(shell, "table.input", json!({"kind": "media", "text": "1,500"}));
        done(shell, "table.commit", json!({"kind": "media"}));
    }
    settle(&mut h);
    assert!(
        h.query_by_label("1.5").is_some() && h.query_by_label("1500").is_some(),
        "both readings of an ambiguous number stand on the Preview tab"
    );
    h.get_by_label("1.5").click();
    settle(&mut h);
    assert_eq!(h.state().shell().table_gesture().map(|g| g.blocking()), Some(0));
    h.get_by_label("Apply").click();
    settle(&mut h);
    let shell = h.state().shell();
    assert!(shell.table_gesture().is_none());
    let table = shell.nav(NavKind::Media).and_then(|n| n.table()).unwrap();
    let p_nom = table.columns.iter().position(|c| c.key == "p_nom").unwrap();
    assert_eq!(table.nodes[0].cells[p_nom], "1.5 bar");
    h.state_mut().shell_mut().shutdown();
}
