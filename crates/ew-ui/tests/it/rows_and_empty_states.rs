// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Messages and History rows in the design language and the empty
//! states of Messages, Find, History and the navigators, in the window without rendering.

use crate::support;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};
use support::{Scripted, Tmp, dispatch, harness, harness_with, settle, wait_for_page};

/// The names of the nodes of `role` (a `Label` node carries its text as its value).
fn labels(h: &Harness<'_, App>, role: egui::Role) -> Vec<String> {
    h.get_all_by_role(role)
        .filter_map(|n| {
            let n = n.accesskit_node();
            n.label().or_else(|| n.value())
        })
        .collect()
}

/// Whether a `Group` node is named `name` (an empty state).
fn group_named(h: &Harness<'_, App>, name: &str) -> bool {
    labels(h, egui::Role::Group).iter().any(|l| l == name)
}

/// A copy of the sample in the window at 1920 × 1080, on folio 101.
fn on_sample(tmp: &Tmp, read_only: bool) -> Harness<'static, App> {
    let dir = tmp.sample("s.ew");
    let mut shell = ShellModel::new(Mode::Gui, tmp.config());
    assert_eq!(
        shell.dispatch(
            "file.open",
            &json!({"dir": dir.to_string_lossy(), "read_only": read_only}),
        ),
        Outcome::Done
    );
    let mut h = harness_with(shell, Scripted::default(), None);
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    wait_for_page(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    settle(&mut h);
    h
}

/// Places an unpaired interruption point named `name` on the shown page: an open completeness finding there, pending
/// while that page is the editing page.
fn place_ip(h: &mut Harness<'_, App>, name: &str) {
    dispatch(h, "tool.ip", json!({}));
    let (x, y) = {
        let shell = h.state().shell();
        let sn = &shell.canvas().unwrap().page().snapper;
        sn.page_to_sheet((sn.page_of_index(60), sn.page_of_index(3)))
    };
    dispatch(
        h,
        "cursor.set",
        json!({"x_mm": x as f64 / 1e6, "y_mm": y as f64 / 1e6}),
    );
    dispatch(h, "ip.name", json!({ "text": name }));
    for _ in 0..3 {
        let state: Value =
            serde_json::from_str(&ew_viewmodel::script::state_json(h.state().shell())).unwrap();
        if state["canvas"]["ghost"]["direction"] == "target" {
            break;
        }
        dispatch(h, "tool.ip_direction", json!({}));
    }
    dispatch(h, "canvas.activate", json!({}));
    dispatch(h, "ui.dismiss", json!({}));
    settle(h);
}

/// The key of the first shown Messages row of `role` whose badges hold `badge` (any badge when `None`).
fn row_key(h: &Harness<'_, App>, role: NavRole, badge: Option<&str>) -> Option<String> {
    let shell = h.state().shell();
    let table = shell.nav(NavKind::Messages)?.table()?;
    table
        .nodes
        .iter()
        .find(|n| n.role == role && badge.is_none_or(|b| n.badges.iter().any(|x| x == b)))
        .map(|n| n.key.clone())
}

/// The not-counted chip of the Properties header (whole at 1920 × 1080, the glyph chip in a narrow pane) and the
/// Messages header's "n not counted yet" say what they count in a tooltip, whole; only the chip, a button, says that a
/// click opens them in Messages: the header's count is in Messages and opens nothing.
#[test]
fn the_pending_chips_and_the_messages_header_say_what_they_count() {
    const TIP: &str =
        "Found on the page you are editing, and counted once you leave the page or run Check project.";
    const OPEN: &str = "Click to open them in Messages.";
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, false);
    // Folio 102, whose page draws findings of one other severity only, so that the header has room for whole chips.
    dispatch(&mut h, "page.goto", json!({"folio": "102"}));
    dispatch(&mut h, "messages.show", json!({"on": true}));
    settle(&mut h);
    place_ip(&mut h, "K32PEND");
    settle(&mut h);
    let away = |h: &mut Harness<'_, App>| {
        h.hover_at(egui::Pos2::new(2.0, 2.0));
        h.run_steps(10);
    };
    // The Properties header's chip, whole (1920 wide) and as the glyph chip (a narrow window).
    for (width, glyph) in [(1920.0, false), (600.0, true)] {
        h.set_size(egui::Vec2::new(width, 1080.0));
        settle(&mut h);
        settle(&mut h);
        // The page's chip: the pending findings of what the page draws, as many as the status bar counts.
        let pending = |l: &str| {
            l.split_once(" finding").is_some_and(|(n, rest)| {
                n.parse::<usize>().is_ok()
                    && rest.trim_start_matches('s').starts_with(", not counted yet: EW-")
            })
        };
        let chip = h
            .get_all_by_role(egui::Role::Button)
            .find(|n| n.accesskit_node().label().is_some_and(|l| pending(&l)))
            .unwrap_or_else(|| panic!("the not-counted chip at {width}"));
        let bounds = chip.accesskit_node().raw_bounds().expect("bounds");
        let (w, hgt) = (bounds.x1 - bounds.x0, bounds.y1 - bounds.y0);
        assert_eq!(
            w <= 2.0 * hgt,
            glyph,
            "the glyph chip is the narrow one: {w} by {hgt}"
        );
        // The definition first, then the pending findings, "<rule>: <message>" a line each.
        let findings = chip
            .accesskit_node()
            .label()
            .and_then(|l| l.split_once(": ").map(|(_, f)| f.replace("; EW-", "\nEW-")))
            .expect("the chip names its findings");
        let tip = format!("{TIP} {OPEN}\n{findings}");
        assert!(h.query_by_label(&tip).is_none(), "no tooltip before the hover");
        chip.hover();
        h.run_steps(40);
        assert!(
            h.query_by_label(&tip).is_some(),
            "the not-counted chip's tooltip at {width}: {:?}",
            h.query_all_by_label_contains("Findings")
                .map(|n| n.accesskit_node().label())
                .collect::<Vec<_>>()
        );
        away(&mut h);
        assert!(
            h.query_by_label(&tip).is_none(),
            "the tooltip goes with the pointer"
        );
    }
    // The Messages header's "n not counted yet".
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    settle(&mut h);
    let n = h.state().shell().messages_counts().unwrap().pending;
    assert!(n > 0);
    let text = format!("{n} not counted yet");
    let label = h
        .get_all_by_role(egui::Role::Label)
        .find(|node| node.accesskit_node().value().as_deref() == Some(text.as_str()))
        .unwrap_or_else(|| panic!("the header's {text}"));
    label.hover();
    h.run_steps(40);
    assert!(
        h.query_by_label(TIP).is_some(),
        "the header's {text} has the tooltip"
    );
    h.state_mut().shell_mut().shutdown();
}

/// DK10 (doc 16a §6.24): on the sample with an error, infos and a pending completeness finding, every finding row on
/// show is named with its severity word; the pending row carries a "Not counted yet" status badge node; the header is one
/// node named by the as-built sentence; the walker passes.
#[test]
fn messages_rows_badges_and_header() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, false);
    // Infos (the tubes'), and an unpaired point on 102, left for 101, an open error.
    support::crossing_tubes(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "102"}));
    settle(&mut h);
    place_ip(&mut h, "K31OPEN");
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    settle(&mut h);
    dispatch(&mut h, "messages.show", json!({"on": true}));
    settle(&mut h);
    // While findings are pending, one sentence under the header says what pending means.
    let note = "Findings that are not counted yet are on the page you are editing. They are counted when you leave that page or run a check.";
    assert!(h.query_by_label(note).is_none(), "nothing pending yet");
    place_ip(&mut h, "K32PEND");
    settle(&mut h);
    assert!(
        h.query_by_label(note).is_some(),
        "the sentence while findings are pending"
    );
    let shell = h.state().shell();
    let counts = shell.messages_counts().unwrap();
    // The copy reports the one error and infos, no warning: the warning's icon and colour are proved by the
    // unit tests of `messages.rs`.
    assert!(counts.errors > 0 && counts.infos > 0, "{counts:?}");
    assert!(counts.pending > 0, "{counts:?}");
    let header = format!(
        "Drafting · E {} · W {} · I {} · waived {} · {} not counted yet",
        counts.errors, counts.warnings, counts.infos, counts.waived, counts.pending
    );
    let node = h.get_by_label(&header);
    assert_eq!(node.accesskit_node().role(), egui::Role::Label, "the header");
    assert_eq!(node.accesskit_node().value().as_deref(), Some(header.as_str()));
    // The not-counted row: moved into view, its name ends with ", not counted yet" and it shows that badge node.
    let pending = h
        .state()
        .shell()
        .shown_rows(NavKind::Messages)
        .into_iter()
        .find(|r| r.finding.is_some_and(|f| f.pending))
        .expect("a pending row");
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "key": pending.key}),
    );
    settle(&mut h);
    settle(&mut h);
    let items = labels(&h, egui::Role::TreeItem);
    assert!(
        items
            .iter()
            .any(|l| l == &pending.name && l.ends_with(", not counted yet")),
        "{items:?}"
    );
    // The cursor row is scrolled into view above the detail block that opened with it (for a list
    // that was taller the frame before).
    let list = h.get_by_label("Messages navigator").rect();
    let row = h
        .get_all_by_role(egui::Role::TreeItem)
        .find(|n| n.accesskit_node().label().as_deref() == Some(pending.name.as_str()))
        .unwrap()
        .rect();
    assert!(list.expand(0.5).contains_rect(row), "{row:?} inside {list:?}");
    assert!(
        labels(&h, egui::Role::Label)
            .iter()
            .any(|l| l == "Not counted yet"),
        "the not-counted badge node: {:?}",
        h.query_all_by_label_contains("Not counted")
            .map(|n| (n.accesskit_node().role(), n.accesskit_node().label()))
            .collect::<Vec<_>>()
    );
    // Every finding row on show names its severity word; no row paints the word "error" as a bracketed badge.
    let findings: Vec<&String> = items.iter().filter(|l| l.contains(", finding, ")).collect();
    assert!(!findings.is_empty());
    for name in &findings {
        let severity = name
            .rsplit(", finding, ")
            .next()
            .unwrap()
            .split(", ")
            .next()
            .unwrap();
        assert!(["error", "warning", "info"].contains(&severity), "{name}");
    }
    assert!(
        !labels(&h, egui::Role::Label)
            .iter()
            .any(|l| l == "error" || l == "warning"),
        "the severity word is the severity cell, not a badge chip"
    );
    support::assert_accessible(&h);
    h.state_mut().shell_mut().shutdown();
}

/// DK10: Fix… is disabled on a read-only project (doc 16a §6.24, §6.1). The finding with a quick fix is EW-CORE-023
/// of a page description override (the MS3 script's), saved, then reopened read-only.
#[test]
fn fix_is_disabled_on_a_read_only_project() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut shell = ShellModel::new(Mode::Headless, tmp.config());
    for (action, params) in [
        ("file.open", json!({"dir": dir.to_string_lossy()})),
        (
            "command.run",
            json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [{"ref": "folio:102"}],
                "path": "description_override", "value": "Overridden"}}),
        ),
        ("file.save", json!({})),
    ] {
        assert_eq!(shell.dispatch(action, &params), Outcome::Done, "{action}");
    }
    shell.shutdown();
    drop(shell);
    let mut shell = ShellModel::new(Mode::Gui, tmp.config());
    assert_eq!(
        shell.dispatch(
            "file.open",
            &json!({"dir": dir.to_string_lossy(), "read_only": true})
        ),
        Outcome::Done
    );
    let mut h = harness_with(shell, Scripted::default(), None);
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    wait_for_page(&mut h);
    dispatch(&mut h, "messages.show", json!({"on": true}));
    settle(&mut h);
    assert!(
        row_key(&h, NavRole::Finding, Some("fix")).is_some(),
        "a finding with a quick fix"
    );
    // As the MS3 script: the filter to the rule, then the next finding.
    dispatch(
        &mut h,
        "navigator.filter",
        json!({"kind": "messages", "text": "EW-CORE-023"}),
    );
    dispatch(&mut h, "messages.next", json!({}));
    settle(&mut h);
    settle(&mut h);
    let fix = h.get_by_role_and_label(egui::Role::Button, "Apply quick fix…");
    assert!(fix.accesskit_node().is_disabled(), "Fix… disabled");
    // The row's "Fix" badge is a named node.
    assert!(
        labels(&h, egui::Role::Label).iter().any(|l| l == "Fix"),
        "{:?}",
        labels(&h, egui::Role::TreeItem)
    );
    h.state_mut().shell_mut().shutdown();
}

/// DK11 (doc 16a §6.24): after three commits, a save and one undo, the undone entry's name ends ", undone"; the row
/// actions are named buttons (Redo to here on the undone entry, Undo to here on the others, Show changes); the marker
/// line is a separator row named by its text; Show changes opens "Changes of step n" and Escape closes it.
#[test]
fn history_rows_actions_marker_and_show_changes() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    wait_for_page(&mut h);
    for text in ["one", "two", "three"] {
        support::set_function_text(&mut h, text);
    }
    dispatch(&mut h, "file.save", json!({}));
    dispatch(&mut h, "edit.undo", json!({}));
    dispatch(&mut h, "history.show", json!({}));
    settle(&mut h);
    settle(&mut h);
    let groups = labels(&h, egui::Role::Group);
    let undone: Vec<&String> = groups.iter().filter(|l| l.ends_with(", undone")).collect();
    assert_eq!(undone.len(), 1, "{groups:?}");
    let buttons = labels(&h, egui::Role::Button);
    let count = |name: &str| buttons.iter().filter(|l| *l == name).count();
    assert_eq!(count("Redo to here"), 1, "{buttons:?}");
    assert_eq!(count("Undo to here"), 2, "{buttons:?}");
    assert_eq!(count("Show changes"), 3, "{buttons:?}");
    assert!(
        labels(&h, egui::Role::Splitter).iter().any(|l| l == "Saved"),
        "the marker line is a separator row"
    );
    // Show changes of the newest entry (the undone one, first row).
    h.get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Show changes"))
        .unwrap()
        .click();
    settle(&mut h);
    assert!(h.query_by_label("Changes of step 3").is_some());
    assert!(
        h.get_by_role_and_label(egui::Role::Button, "Close")
            .accesskit_node()
            .role()
            == egui::Role::Button
    );
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(
        h.state().shell().history_pane().changes().is_none(),
        "Escape closes"
    );
    assert!(h.query_by_label("Changes of step 3").is_none());
    support::assert_accessible(&h);
    h.state_mut().shell_mut().shutdown();
}

/// CP5 (doc 16a §6.17): on a new project, History, Messages, Find and a navigator without rows show their empty
/// states as named groups; a filter without hits says so with Clear filter, which clears it.
#[test]
fn the_empty_states_of_messages_find_history_and_the_navigators() {
    let tmp = Tmp::new();
    let dir = tmp.0.join("blank.ew");
    let mut shell = ShellModel::new(Mode::Gui, tmp.config());
    assert_eq!(
        shell.dispatch(
            "file.new",
            &json!({"dir": dir.to_string_lossy(), "template": "builtin"}),
        ),
        Outcome::Done
    );
    let mut h = harness_with(shell, Scripted::default(), None);
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    wait_for_page(&mut h);
    // History before any edit.
    dispatch(&mut h, "history.show", json!({}));
    settle(&mut h);
    assert!(group_named(&h, "Nothing to undo yet"), "History's empty state");
    dispatch(&mut h, "history.show", json!({"on": false}));
    // A filter without hits in the Pages navigator, cleared by its button.
    dispatch(&mut h, "pages.filter", json!({"text": "k32nomatch"}));
    settle(&mut h);
    settle(&mut h);
    assert!(
        group_named(&h, "Nothing matches “k32nomatch”"),
        "{:?} {:?}",
        labels(&h, egui::Role::Group),
        h.state().shell().shown_rows(NavKind::Pages)
    );
    let clear = h
        .get_all_by_role(egui::Role::Button)
        .filter(|n| n.accesskit_node().label().as_deref() == Some("Clear filter"))
        .count();
    assert!(clear >= 1, "Clear filter");
    h.get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Clear filter"))
        .unwrap()
        .click();
    settle(&mut h);
    settle(&mut h);
    assert!(h.state().shell().navigator().filter.is_empty(), "cleared");
    // A navigator without rows: the Devices navigator of a new project.
    dispatch(&mut h, "navigator.show", json!({"kind": "devices"}));
    settle(&mut h);
    settle(&mut h);
    assert!(
        group_named(&h, "No devices yet"),
        "{:?}",
        labels(&h, egui::Role::Group)
    );
    // Messages without findings.
    dispatch(&mut h, "messages.show", json!({"on": true}));
    settle(&mut h);
    settle(&mut h);
    assert_eq!(
        h.state().shell().messages_counts(),
        Some(Default::default()),
        "a new project has no findings"
    );
    assert!(group_named(&h, "No findings"), "Messages' empty state");
    // Find before a search and after one without hits.
    dispatch(&mut h, "find.open", json!({}));
    settle(&mut h);
    assert!(group_named(&h, "Find in the project"), "Find's start state");
    dispatch(&mut h, "find.text", json!({"text": "zzqqk32"}));
    dispatch(&mut h, "find.run", json!({}));
    settle(&mut h);
    assert!(
        group_named(&h, "Nothing matches “zzqqk32”"),
        "Find's empty result"
    );
    // It says so once, with the next step, and a screen reader hears it.
    assert!(h.query_by_label("No results").is_none());
    assert!(
        h.query_by_label("Try other words, or search more fields and folios.")
            .is_some()
    );
    assert!(
        h.get_all_by_label("Nothing matches “zzqqk32”")
            .any(|n| n.accesskit_node().live() == egui::accesskit::Live::Polite),
        "the empty state is a live region"
    );
    support::assert_accessible(&h);
    h.state_mut().shell_mut().shutdown();
}

/// DK6: a window's geometry recorded in the shell is written at the end of the window and read by the next
/// start; a run that recorded none leaves no `[window]` table.
#[test]
fn the_window_geometry_survives_a_restart() {
    use ew_viewmodel::window::WindowGeometry;
    let tmp = Tmp::new();
    let mut shell = ShellModel::new(Mode::Gui, tmp.config());
    assert_eq!(shell.settings().window, None);
    shell.shutdown();
    let mut shell = ShellModel::new(Mode::Gui, tmp.config());
    assert_eq!(shell.settings().window, None, "nothing recorded, nothing written");
    let g = WindowGeometry {
        x: 120.0,
        y: 64.0,
        width: 1440.0,
        height: 900.0,
        maximized: true,
    };
    shell.set_window(g);
    shell.shutdown();
    let shell = ShellModel::new(Mode::Gui, tmp.config());
    assert_eq!(shell.settings().window, Some(g));
    let builder = ew_ui::window_memory::restore(egui::ViewportBuilder::default(), shell.settings().window);
    assert_eq!(builder.inner_size, Some(egui::vec2(1440.0, 900.0)));
    assert_eq!(builder.position, Some(egui::pos2(120.0, 64.0)));
    // The builder never maximises; the first frame places the window, then maximises it (`first_frame`).
    assert_eq!(builder.maximized, None);
}
