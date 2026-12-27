// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The message panel in the window without rendering (acceptance check MS5 and the window half of
//! MS1 and MS4): View ▸ Messages docks the pane at the bottom with its header line and rows, and no disclaimer line
//! under them; Waive… asks for neither a reason nor an author; the finding rows
//! are tree items named `<label>, finding, <severity>[, fix][, pending]`; F8 and Shift+F8 walk the findings from the
//! keyboard; the detail block names the cursor's rule and its Rule page link opens the rule's page in the browser; a
//! new unpaired interruption point on the editing page is a pending row; the accessible-name walker after every step.
//! Not here: what a finding row's menu offers (`ew-viewmodel`'s `waive.rs`).

use crate::support;

use egui::Modifiers;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::ew_api::output::TableEnd;
use ew_viewmodel::navigators::{NavKind, NavNode, NavRole};
use ew_viewmodel::shell::{Focus, Mode, Resources, ShellModel};
use serde_json::{Value, json};
use support::{Scripted, Tmp, dispatch, harness_with, settle, wait_for_page};

/// The motor cable -103W1's length taken away: EW-CORE-033 ("Cable without length", a warning) stands on it. The
/// sample is clean but for infos; a test that needs a warning makes one.
fn a_cable_without_length(h: &mut Harness<'_, App>) {
    dispatch(
        h,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-103W1"}],
            "path": "cable.length", "value": null}}),
    );
    settle(h);
}

/// Folio 102's description overridden: EW-CORE-023 stands on the page, with its quick fix.
fn an_overridden_description(h: &mut Harness<'_, App>) {
    let page = h
        .state()
        .shell()
        .page_rows()
        .iter()
        .find(|r| r.folio == "102")
        .map(|r| r.id.to_string())
        .expect("folio 102");
    dispatch(
        h,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [page],
            "path": "description_override", "value": "Overridden"}}),
    );
    settle(h);
}

/// Every placement of the panel page 902 deleted: an EW-LAY-001 ("Unplaced device") for each of the cabinet's
/// devices, a list longer than the dock shows.
fn every_device_unplaced(h: &mut Harness<'_, App>) {
    dispatch(h, "page.goto", json!({"folio": "902"}));
    wait_for_page(h);
    let ids: Vec<String> = h
        .state()
        .shell()
        .panel_tables()
        .expect("the panel page")
        .placements
        .iter()
        .map(|p| p.id.to_string())
        .collect();
    dispatch(h, "select.set", json!({ "ids": ids }));
    dispatch(h, "edit.delete_selection", json!({}));
    settle(h);
}

/// A copy of the sample in the window, with an installed user guide that holds the rule pages.
fn on_sample(tmp: &Tmp, platform: Scripted) -> Harness<'static, App> {
    let docs = tmp.0.join("docs");
    std::fs::create_dir_all(docs.join("reference/rules")).unwrap();
    std::fs::write(docs.join("reference/rules/ew-core-033.html"), "<html></html>").unwrap();
    let config = tmp.config().with_resources(Resources {
        sample_dir: None,
        content_dir: None,
        docs_dir: Some(docs),
        notices_file: None,
        privacy_file: None,
    });
    let dir = tmp.sample("s.ew");
    let mut h = harness_with(ShellModel::new(Mode::Gui, config), platform, Some(dir));
    settle(&mut h);
    wait_for_page(&mut h);
    settle(&mut h);
    h
}

fn table_nodes(h: &Harness<'_, App>) -> Vec<NavNode> {
    h.state()
        .shell()
        .nav(NavKind::Messages)
        .and_then(|n| n.table())
        .map(|t| t.nodes.clone())
        .expect("the Messages pane with its table")
}

/// The finding row of rule `rule` whose subject ends with `subject`.
fn finding(h: &Harness<'_, App>, rule: &str, subject: &str) -> NavNode {
    table_nodes(h)
        .into_iter()
        .find(|n| n.role == NavRole::Finding && n.cells[1] == rule && n.cells[3].ends_with(subject))
        .unwrap_or_else(|| panic!("no {rule} finding on {subject}"))
}

/// The accessible name of the tree item whose name starts with `label`.
fn item_name(h: &Harness<'_, App>, label: &str) -> String {
    h.get_all_by_role(egui::Role::TreeItem)
        .filter_map(|n| n.accesskit_node().label())
        .find(|l| l.starts_with(label))
        .unwrap_or_else(|| panic!("no tree item {label}"))
}

/// The top of the status bar (its renderer field, "CPU", the lowest node of that name), the foot of the docked pane.
pub(crate) fn status_top(h: &Harness<'_, App>) -> f32 {
    h.query_all_by_label("CPU")
        .map(|n| n.rect().top())
        .reduce(f32::max)
        .expect("the status bar's renderer field")
}

/// Places an interruption point named `name` with direction `target` near the top right of the shown page.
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
    let rev = h.state().shell().revision();
    dispatch(h, "canvas.activate", json!({}));
    assert_eq!(h.state().shell().revision(), rev.map(|r| r + 1), "one IP placed");
    dispatch(h, "ui.dismiss", json!({}));
    settle(h);
}

/// MS5 (FR-UI-025, FR-UI-041; §7.3): the pane from the View menu, its named rows, its header and no disclaimer, the keyboard
/// walk, the detail block with the Rule page link, and a pending row.
#[test]
fn the_pane_in_the_window_named_rows_keyboard_detail_and_pending() {
    let tmp = Tmp::new();
    let platform = Scripted::default();
    let opened = platform.opened.clone();
    let mut h = on_sample(&tmp, platform);
    // With the controls and rows at their token sizes (28 points) the docked pane of a 700-point
    // window has no room left for a row below its header; 800 points (the height of the snapshots' window) does.
    h.set_size(egui::Vec2::new(1000.0, 800.0));
    a_cable_without_length(&mut h);
    support::crossing_tubes(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    dispatch(&mut h, "view.zoom_actual", json!({}));
    settle(&mut h);
    // The Table toggles before the Messages pane opens (it adds none: it has no table mode).
    let toggles = h.query_all_by_label("Table").count();
    // View ▸ Messages docks the pane at the bottom and focuses it.
    support::open_menu(&mut h, &["Check"]);
    settle(&mut h);
    support::menu_node(&h, "Messages").click();
    settle(&mut h);
    settle(&mut h);
    let shell = h.state().shell();
    assert!(shell.navigator_open(NavKind::Messages));
    assert_eq!(shell.focus(), Some(Focus::Navigator(NavKind::Messages)));
    assert!(
        h.query_by_label("Messages navigator").is_some(),
        "the Tree is named"
    );
    assert_eq!(
        h.query_all_by_label("Table").count(),
        toggles,
        "the Messages pane has no Table toggle"
    );
    let counts = shell.messages_counts().unwrap();
    let header = format!(
        "Drafting · E {} · W {} · I {} · waived {} · {} not counted yet",
        counts.errors, counts.warnings, counts.infos, counts.waived, counts.pending
    );
    assert!(h.query_by_label(&header).is_some(), "the header line {header}");
    // No line about engineering verification under the rows (the owner, 2026-11-12: About keeps the one line).
    assert!(
        !h.query_all_by_role(egui::Role::Label)
            .filter_map(|n| n.accesskit_node().label())
            .any(|l| l.contains("engineering verification")),
        "the pane has no disclaimer"
    );
    // Every finding row on show is a tree item named `<label>, finding, <severity>…`.
    let items: Vec<String> = h
        .get_all_by_role(egui::Role::TreeItem)
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| l.contains(", finding, "))
        .collect();
    assert!(!items.is_empty(), "finding rows are painted");
    for name in &items {
        let tail = name.rsplit(", finding, ").next().unwrap();
        let severity = tail.split(", ").next().unwrap();
        assert!(["error", "warning", "info"].contains(&severity), "{name}");
    }
    // F8 from the keyboard goes to the first finding, Shift+F8 twice wraps to the last.
    let order: Vec<String> = h
        .state()
        .shell()
        .shown_rows(NavKind::Messages)
        .iter()
        .filter(|r| r.role == "finding")
        .map(|r| r.key.clone())
        .collect();
    assert!(order.len() >= 2);
    h.key_press(egui::Key::F8);
    settle(&mut h);
    assert_eq!(
        h.state().shell().nav_cursor(NavKind::Messages).as_deref(),
        Some(order[0].as_str())
    );
    h.key_press(egui::Key::F8);
    settle(&mut h);
    assert_eq!(
        h.state().shell().nav_cursor(NavKind::Messages).as_deref(),
        Some(order[1].as_str())
    );
    h.key_press_modifiers(Modifiers::SHIFT, egui::Key::F8);
    settle(&mut h);
    h.key_press_modifiers(Modifiers::SHIFT, egui::Key::F8);
    settle(&mut h);
    assert_eq!(
        h.state().shell().nav_cursor(NavKind::Messages).as_deref(),
        order.last().map(String::as_str)
    );
    // EF-08: a warning row named with its severity; the detail block names its rule; the Rule page link opens the
    // rule's page of the installed user guide.
    let ef08 = finding(&h, "EW-CORE-033", "-103W1");
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "key": ef08.key}),
    );
    settle(&mut h);
    settle(&mut h);
    let name = item_name(&h, &ef08.label);
    assert!(
        name.starts_with(&format!("{}, finding, warning", ef08.label)),
        "{name}"
    );
    assert!(!name.ends_with(", pending"), "{name}");
    let title = ew_viewmodel::ew_api::checks::rule("EW-CORE-033")
        .unwrap()
        .meta()
        .title();
    assert!(
        h.query_by_label(&format!("EW-CORE-033 {title}")).is_some(),
        "the detail block names the rule"
    );
    // The detail block keeps to its pane: in this short window it scrolls, it never spills under the status bar.
    h.get_by_label("Rule page").scroll_to_me();
    settle(&mut h);
    let status_top = h
        .query_all_by_label("saved")
        .map(|n| n.rect().top())
        .fold(f32::INFINITY, f32::min);
    let link = h.get_by_label("Rule page").rect();
    assert!(
        link.bottom() <= status_top,
        "{link:?} above the status bar at {status_top}"
    );
    h.get_by_label("Rule page").click();
    settle(&mut h);
    let urls = opened.borrow().clone();
    assert!(
        urls.last()
            .is_some_and(|u| u.ends_with("reference/rules/ew-core-033.html")),
        "{urls:?}"
    );
    // A new unpaired interruption point on 101 is a pending row: named `…, error, not counted yet`.
    place_ip(&mut h, "MSGTEST");
    let row = finding(&h, "EW-CORE-051", "MSGTEST");
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "key": row.key}),
    );
    settle(&mut h);
    settle(&mut h);
    let name = item_name(&h, &row.label);
    assert!(name.ends_with(", finding, error, not counted yet"), "{name}");
    let shown = h
        .state()
        .shell()
        .shown_rows(NavKind::Messages)
        .into_iter()
        .find(|r| r.key == row.key)
        .unwrap();
    assert!(
        shown
            .finding
            .is_some_and(|f| f.pending && f.severity.name() == "error")
    );
    h.state_mut().shell_mut().shutdown();
}

/// Waive… in the detail block opens the prompt, and Enter with its Reason and Author left empty waives the
/// finding: the window asks for neither (the owner wanted no ten-character minimum and both optional).
#[test]
fn waive_from_the_detail_takes_an_empty_reason_and_author() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    a_cable_without_length(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "102"}));
    dispatch(&mut h, "messages.show", json!({"on": true}));
    settle(&mut h);
    let row = finding(&h, "EW-CORE-033", "-103W1");
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "key": row.key}),
    );
    settle(&mut h);
    settle(&mut h);
    h.get_by_label("Waive…").click();
    settle(&mut h);
    let Some(ew_viewmodel::shell::Dialog::Form(form)) = h.state().shell().dialog() else {
        panic!("the Waive prompt: {:?}", h.state().shell().dialog());
    };
    assert!(form.fields.iter().all(|f| f.value.is_empty()), "{form:?}");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let shell = h.state().shell();
    assert!(
        shell.dialog().is_none(),
        "the prompt closed: {:?}",
        shell.dialog()
    );
    let last = shell.recorded_commands().last().expect("a committed step");
    assert_eq!(last.cmd, "check.waive");
    assert!(
        last.params.get("reason").is_none() && last.params.get("author").is_none(),
        "{}",
        last.params
    );
    assert!(shell.messages_detail().expect("the detail").waived);
    h.state_mut().shell_mut().shutdown();
}

/// At 1920 × 1080 the bottom dock holds the Messages pane's header, at least three whole rows, and with a
/// finding selected both its row (of at least two whole rows) and its detail block, above the status bar.
#[test]
fn the_selected_row_and_its_detail_are_both_on_show() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    support::crossing_tubes(&mut h);
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    support::open_menu(&mut h, &["Check"]);
    settle(&mut h);
    support::menu_node(&h, "Messages").click();
    settle(&mut h);
    settle(&mut h);
    let whole = |h: &Harness<'_, App>| -> (egui::Rect, Vec<(String, egui::Rect)>) {
        let list = h.get_by_label("Messages navigator").rect();
        let rows = h
            .get_all_by_role(egui::Role::TreeItem)
            .filter_map(|n| n.accesskit_node().label().map(|l| (l, n.rect())))
            .filter(|(_, r)| list.expand(0.5).contains_rect(*r))
            .collect();
        (list, rows)
    };
    let (list, rows) = whole(&h);
    assert!(rows.len() >= 6, "six whole rows in {list:?}: {rows:?}");
    // A finding further down the list: its row is scrolled into view beside its detail inspector.
    let findings: Vec<(String, String)> = h
        .state()
        .shell()
        .shown_rows(NavKind::Messages)
        .iter()
        .filter(|r| r.role == "finding")
        .map(|r| (r.key.clone(), r.name.clone()))
        .collect();
    let (key, label) = findings[findings.len().min(6) - 1].clone();
    dispatch(&mut h, "navigator.row", json!({"kind": "messages", "key": key}));
    settle(&mut h);
    settle(&mut h);
    let (list, rows) = whole(&h);
    // Beside the right inspector, the virtualised list keeps at least six full rows.
    assert!(rows.len() >= 6, "six whole rows beside the inspector: {rows:?}");
    assert!(
        rows.iter().any(|(l, _)| l.starts_with(&label)),
        "the selected row {label} in {list:?}: {rows:?}"
    );
    let detail_rect = h.get_by_label("Message details").rect();
    let detail = h.state().shell().messages_detail().unwrap();
    let rule = h
        .get_by_label(&format!("{} {}", detail.rule, detail.title))
        .rect();
    assert!(
        rule.left() >= list.right() - 0.5 && rule.bottom() <= 1080.0,
        "the detail {rule:?} beside the rows {list:?}"
    );
    let foot = status_top(&h);
    assert!(
        rule.bottom() <= foot,
        "the detail {rule:?} above the status bar at {foot}"
    );
    // The Rule page link stands inside the right inspector, whole above the status bar.
    let link = h.get_by_label("Rule page").rect();
    assert!(
        link.left() >= list.right() - 0.5 && link.bottom() <= foot + 0.5,
        "the link {link:?} beside the rows {list:?} and above the status bar at {foot}"
    );
    let tokens = ew_ui::theme::current(&h.ctx);
    assert!(
        link.right() <= detail_rect.right() - tokens.space_2,
        "the link {link:?} keeps a gutter from the inspector's right edge {detail_rect:?}"
    );
}

/// The detail beside the rows takes the same share of the pane at 2560 × 1440 as at 1920 × 1080 (doc 16a §2: the
/// larger window uses its room), no widest width stopping it at the larger window.
#[test]
fn the_detail_keeps_its_share_of_the_pane_at_2560() {
    let share = |size: egui::Vec2| {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, Scripted::default());
        a_cable_without_length(&mut h);
        h.set_size(size);
        settle(&mut h);
        support::open_menu(&mut h, &["Check"]);
        settle(&mut h);
        support::menu_node(&h, "Messages").click();
        settle(&mut h);
        let key = h
            .state()
            .shell()
            .shown_rows(NavKind::Messages)
            .iter()
            .find(|r| r.role == "finding")
            .map(|r| r.key.clone())
            .expect("a finding");
        dispatch(&mut h, "navigator.row", json!({"kind": "messages", "key": key}));
        settle(&mut h);
        settle(&mut h);
        let list = h.get_by_label("Messages navigator").rect();
        let splitter = h.get_by_label("Resize message details").rect();
        let detail = h.get_by_label("Message details").rect();
        (detail.right() - splitter.right()) / (detail.right() - list.left())
    };
    let main = share(egui::Vec2::new(1920.0, 1080.0));
    let extension = share(egui::Vec2::new(2560.0, 1440.0));
    assert!(
        (main - extension).abs() < 0.01,
        "the detail's share of the pane: {main} at 1920, {extension} at 2560"
    );
}

/// `navigator.row` to a finding under a collapsed group expands the path and scrolls the cursor row into view;
/// a finding out of view is scrolled to as well (the sample with every device unplaced, the window 1920 by 1080; the dock
/// leaves the page view half the window, so a 640-high window shows too few rows).
#[test]
fn navigator_row_into_a_collapsed_group_expands_it_and_scrolls_the_row_into_view() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    every_device_unplaced(&mut h);
    support::open_menu(&mut h, &["Check"]);
    settle(&mut h);
    support::menu_node(&h, "Messages").click();
    settle(&mut h);
    settle(&mut h);
    let on_show = |h: &Harness<'_, App>, label: &str| -> bool {
        let list = h.get_by_label("Messages navigator").rect();
        h.get_all_by_role(egui::Role::TreeItem)
            .filter_map(|n| n.accesskit_node().label().map(|l| (l, n.rect())))
            .any(|(l, r)| l.starts_with(label) && list.expand(0.5).contains_rect(r))
    };
    // The last finding of the tree (every group expanded) and its group.
    let rows = h.state().shell().shown_rows(NavKind::Messages);
    let target = rows
        .iter()
        .rev()
        .find(|r| r.role == "finding" && r.parent.is_some())
        .expect("a finding under a group")
        .clone();
    let group = target.parent.clone().unwrap();
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "to": "first"}),
    );
    dispatch(
        &mut h,
        "navigator.toggle",
        json!({"kind": "messages", "key": group}),
    );
    settle(&mut h);
    settle(&mut h);
    let shown = h.state().shell().shown_rows(NavKind::Messages);
    assert!(
        !shown.iter().any(|r| r.key == target.key),
        "the finding is hidden under its collapsed group"
    );
    assert!(
        !on_show(&h, &target.name),
        "the finding is not on show before the move"
    );
    // The move: the group opens, the cursor is on the finding and its row is scrolled into the list.
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "key": target.key}),
    );
    settle(&mut h);
    settle(&mut h);
    let shell = h.state().shell();
    assert_eq!(
        shell.nav_cursor(NavKind::Messages).as_deref(),
        Some(target.key.as_str())
    );
    let group_row = shell
        .shown_rows(NavKind::Messages)
        .into_iter()
        .find(|r| r.key == group)
        .unwrap();
    assert_eq!(group_row.expanded, Some(true), "the group is expanded again");
    assert!(
        on_show(&h, &target.name),
        "the cursor row {} is on show",
        target.name
    );
    // A finding out of view: back to the first row, then to the last finding by key.
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "to": "first"}),
    );
    settle(&mut h);
    settle(&mut h);
    assert!(
        !on_show(&h, &target.name),
        "the first row's list does not show the last finding"
    );
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "key": target.key}),
    );
    settle(&mut h);
    settle(&mut h);
    assert!(
        on_show(&h, &target.name),
        "the last finding is scrolled into view"
    );
}

/// Doc 16a §5.7, §6.4 (the rest): the Messages dock tab carries a count chip of the open findings (its
/// node's value), and the bottom dock's tab row has one close button that closes every pane of the dock.
#[test]
fn the_dock_tab_counts_the_findings_and_the_close_button_closes_the_dock() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    support::crossing_tubes(&mut h);
    h.set_size(egui::Vec2::new(1000.0, 800.0));
    dispatch(&mut h, "messages.show", json!({"on": true}));
    dispatch(&mut h, "history.show", json!({"on": true}));
    settle(&mut h);
    let c = h.state().shell().messages_counts().unwrap();
    let open = c.errors + c.warnings + c.infos;
    assert!(open > 0, "open findings (the tubes' infos)");
    let tab = h
        .get_all_by_role(egui::Role::Button)
        .find(|n| {
            n.accesskit_node().label().as_deref() == Some("Messages") && n.accesskit_node().value().is_some()
        })
        .expect("the Messages dock tab with its count");
    assert_eq!(tab.accesskit_node().value(), Some(open.to_string()));
    h.get_by_label("Close the bottom dock").click();
    settle(&mut h);
    let shell = h.state().shell();
    assert!(!shell.navigator_open(NavKind::Messages), "Messages closed");
    assert!(!shell.history_shown(), "History closed");
    assert!(h.query_by_label("Close the bottom dock").is_none());
    // Ctrl+J (`view.bottom_dock`) opens the dock again with the same panes, and closes it again.
    dispatch(&mut h, "ui.focus", json!({"area": "canvas"}));
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::J);
    settle(&mut h);
    let shell = h.state().shell();
    assert!(shell.navigator_open(NavKind::Messages), "Messages reopened");
    assert!(shell.history_shown(), "History reopened");
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::J);
    settle(&mut h);
    assert!(!h.state().shell().bottom_dock_shown(), "Ctrl+J closes it");
    // With nothing remembered the dock opens on Messages.
    dispatch(&mut h, "view.bottom_dock", json!({"on": true}));
    dispatch(&mut h, "history.show", json!({"on": false}));
    dispatch(&mut h, "messages.show", json!({"on": false}));
    dispatch(&mut h, "view.bottom_dock", json!({}));
    let shell = h.state().shell();
    assert!(shell.navigator_open(NavKind::Messages) && !shell.history_shown());
}

/// The sample without its bond B1 (0 V and PE merge, EW-POT-001 stands). The
/// finding's message names three member CPs and counts the rest, and in a short dock (300 points; in a window
/// 900 high, as the dock leaves the page view half the window) its detail block scrolls to
/// the message's last line above the status bar instead of cutting it at the pane's edge.
#[test]
fn the_detail_of_a_long_conflict_scrolls_and_names_three_member_cps() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    h.set_size(egui::Vec2::new(1000.0, 900.0));
    dispatch(&mut h, "page.goto", json!({"folio": "103"}));
    dispatch(&mut h, "navigator.show", json!({"kind": "potentials"}));
    let bond = {
        let shell = h.state().shell();
        let t = shell
            .nav(NavKind::Potentials)
            .and_then(|n| n.table())
            .expect("the Potentials table");
        let rows: Vec<_> = t.nodes.iter().filter(|n| n.kinds == ["bond"]).collect();
        assert_eq!(rows.len(), 1, "the sample has the one bond B1");
        rows[0].records[0]
    };
    dispatch(
        &mut h,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [{"kind": "bond", "id": bond.to_string()}]}}),
    );
    dispatch(&mut h, "messages.show", json!({"on": true}));
    dispatch(&mut h, "messages.check", json!({}));
    settle(&mut h);
    let row = table_nodes(&h)
        .into_iter()
        .find(|n| n.role == NavRole::Finding && n.cells[1] == "EW-POT-001")
        .expect("the EW-POT-001 finding");
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "key": row.key}),
    );
    settle(&mut h);
    settle(&mut h);
    let message = h.state().shell().messages_detail().expect("the detail").message;
    // The definitions' conflict and three member connection points, each a sentence with its page; the rest counted.
    assert_eq!(message.matches(" on page ").count(), 4, "{message}");
    assert!(
        message.ends_with(" more connection points are wired the same way."),
        "{message}"
    );
    // Scroll down inside the inspector so the message's last line is brought above the status bar.
    h.get_by_label("How to resolve").scroll_to_me();
    settle(&mut h);
    let foot = status_top(&h);
    let text = h.get_by_label(&message).rect();
    assert!(
        text.bottom() <= foot + 0.5,
        "{text:?} ends above the status bar at {foot}"
    );
}

/// With an EW-LAY-001 finding selected (-101F1 unplaced), the detail block holds its message whole, wrapped
/// to the pane's width, between the list and the status bar, and the list keeps at least two whole rows; at 1920 × 1080
/// and at 2560 × 1440 (doc 16a §2). The detail is as tall as its content, the list above it keeps at least two rows (was three), and only a
/// still taller detail scrolls; never an ellipsis, a clipped line or a fixed pixel cap.
#[test]
fn the_lay_001_detail_shows_its_message_whole_at_the_floor_and_at_1920() {
    for (w, hgt) in [(1920.0, 1080.0), (2560.0, 1440.0)] {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, Scripted::default());
        h.set_size(egui::Vec2::new(w, hgt));
        support::crossing_tubes(&mut h);
        support::unplace(&mut h, "-101F1");
        dispatch(&mut h, "messages.show", json!({"on": true}));
        settle(&mut h);
        let row = table_nodes(&h)
            .into_iter()
            .find(|n| n.role == NavRole::Finding && n.cells[1] == "EW-LAY-001")
            .expect("the EW-LAY-001 finding of -101F1");
        dispatch(
            &mut h,
            "navigator.row",
            json!({"kind": "messages", "key": row.key}),
        );
        settle(&mut h);
        settle(&mut h);
        settle(&mut h);
        let list = h.get_by_label("Messages navigator").rect();
        let detail_rect = h.get_by_label("Message details").rect();
        let rows = h
            .get_all_by_role(egui::Role::TreeItem)
            .filter(|n| list.expand(0.5).contains_rect(n.rect()))
            .count();
        assert!(
            rows >= 6,
            "{w}×{hgt}: six whole rows beside the inspector in {list:?}, {rows} shown"
        );
        let message = h.state().shell().messages_detail().expect("the detail").message;
        let text = h.get_by_label(&message).rect();
        let foot = status_top(&h);
        assert!(
            text.left() >= list.right() - 0.5 && text.bottom() <= foot + 0.5,
            "{w}×{hgt}: the message {text:?} whole beside the rows {list:?} and above the status bar at {foot}"
        );
        assert!(
            text.right() <= detail_rect.right() + 0.5,
            "{w}×{hgt}: the message {text:?} wrapped inside the inspector {detail_rect:?}"
        );
        h.state_mut().shell_mut().shutdown();
    }
}

/// The texts the last frame painted, each with its galley's rectangle and whether it was cut with an ellipsis.
fn painted_texts(h: &Harness<'_, App>) -> Vec<(String, egui::Rect, bool)> {
    support::texts(h)
        .iter()
        .map(|t| {
            (
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
                t.galley.elided,
            )
        })
        .collect()
}

/// The sample's folio 104 with the first two junctions of its 0V rail joined by a wire and both wiring orders listing
/// that wire first: each junction takes it for its feed, so EW-POT-011 stands on 0V (at a junction of the 0V net).
fn ambiguous_junction_feed(h: &mut Harness<'_, App>) {
    dispatch(h, "page.goto", json!({"folio": "104"}));
    settle(h);
    let page = h
        .state()
        .shell()
        .page_rows()
        .iter()
        .find(|r| r.folio == "104")
        .expect("folio 104")
        .id;
    let junctions: Vec<_> = {
        let tables = &h.state().shell().canvas().unwrap().page().tables;
        let on_0v = |wire: &ew_viewmodel::ew_api::output::Uuid| {
            tables
                .cps
                .iter()
                .any(|p| p.connections.contains(wire) && p.potential.as_ref().is_some_and(|p| p.name == "0V"))
        };
        tables
            .junctions
            .iter()
            .filter(|j| j.sequence.iter().any(on_0v))
            .map(|j| j.id)
            .take(2)
            .collect()
    };
    let [j1, j2] = junctions[..] else {
        panic!("folio 104 has junctions on its 0V rail: {junctions:?}")
    };
    fn junction(id: impl ToString) -> Value {
        json!({"junction": {"junction": id.to_string()}})
    }
    dispatch(
        h,
        "command.run",
        json!({"cmd": "connection.draw", "params": {"page": page.to_string(), "a": junction(j1), "b": junction(j2)}}),
    );
    settle(h);
    let tables = h.state().shell().canvas().unwrap().page().tables.clone();
    let link = tables
        .connections
        .iter()
        .find(|c| {
            matches!(
                (c.a, c.b),
                (TableEnd::Junction { id: a }, TableEnd::Junction { id: b }) if (a, b) == (j1, j2) || (a, b) == (j2, j1)
            )
        })
        .expect("the wire between the junctions")
        .id;
    for j in [j1, j2] {
        let mut sequence: Vec<String> = tables
            .junctions
            .iter()
            .find(|x| x.id == j)
            .expect("the junction")
            .sequence
            .iter()
            .filter(|c| **c != link)
            .map(ToString::to_string)
            .collect();
        sequence.insert(0, link.to_string());
        dispatch(
            h,
            "command.run",
            json!({"cmd": "junction.edit", "params": {"junction": j.to_string(), "sequence": sequence}}),
        );
    }
    settle(h);
}

/// EW-POT-011's message is cut at the panel's edge. The finding's list
/// row keeps one line (a cut row has an ellipsis and its whole text in its tooltip). The detail block shows the rule's title and the message whole, wrapped to the pane's width
/// and between the list and the status bar, at 1920 × 1080 and at 2560 × 1440.
#[test]
fn the_pot_011_detail_shows_its_title_and_message_whole_at_the_floor_and_at_1920() {
    const TITLE: &str = "EW-POT-011 Junction feed ambiguous";
    for (w, hgt) in [(1920.0, 1080.0), (2560.0, 1440.0)] {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, Scripted::default());
        h.set_size(egui::Vec2::new(w, hgt));
        settle(&mut h);
        ambiguous_junction_feed(&mut h);
        dispatch(&mut h, "messages.show", json!({"on": true}));
        dispatch(&mut h, "messages.check", json!({}));
        settle(&mut h);
        let row = table_nodes(&h)
            .into_iter()
            .find(|n| n.role == NavRole::Finding && n.cells[1] == "EW-POT-011")
            .expect("an EW-POT-011 finding on the joined junctions");
        // The potential once, first, so the row shows the message alone (it leads with its subject); then which
        // junction, where, and its wires.
        let message = row.label.clone();
        assert!(
            message.starts_with("0V: it is unclear which wire feeds the junction at ")
                && message.contains(" on folio 10")
                && message.contains(" (wires ")
                && message.ends_with("). Draw one wire to it from the supply side.")
                && message.matches("0V").count() == 1,
            "{w}×{hgt}: {message}"
        );
        dispatch(
            &mut h,
            "navigator.row",
            json!({"kind": "messages", "key": row.key}),
        );
        settle(&mut h);
        settle(&mut h);
        settle(&mut h);
        let detail = h.state().shell().messages_detail().expect("the detail");
        assert_eq!(
            (
                format!("{} {}", detail.rule, detail.title),
                detail.message.as_str()
            ),
            (TITLE.to_owned(), message.as_str()),
            "{w}×{hgt}"
        );
        let list = h.get_by_label("Messages navigator").rect();
        let detail_rect = h.get_by_label("Message details").rect();
        let foot = status_top(&h);
        let painted = painted_texts(&h);
        // The right inspector: the title and the message, each painted whole (no ellipsis), inside the inspector
        // beside the list and above the status bar.
        for text in [TITLE, message.as_str()] {
            let shown: Vec<_> = painted
                .iter()
                .filter(|(t, r, _)| t == text && r.left() >= list.right() - 0.5)
                .collect();
            let [(_, rect, elided)] = shown[..] else {
                panic!("{w}×{hgt}: {text:?} painted once in the inspector: {shown:?}")
            };
            assert!(!elided, "{w}×{hgt}: {text:?} is not cut");
            assert!(
                rect.right() <= detail_rect.right() + 0.5 && rect.bottom() <= foot + 0.5,
                "{w}×{hgt}: {text:?} {rect:?} inside the inspector {detail_rect:?} above the status bar at {foot}"
            );
        }
        // The list row keeps one line (elided at 1920 where the 60% left pane is narrower, whole at 2560).
        let cut = painted
            .iter()
            .filter(|(t, r, _)| t == &row.label && r.right() <= list.right() + 0.5)
            .map(|(_, _, elided)| *elided)
            .collect::<Vec<_>>();
        assert_eq!(
            cut,
            [w < 2000.0],
            "{w}×{hgt}: the row {:?} is painted once (elided at 1920, whole at 2560)",
            row.label
        );
        h.state_mut().shell_mut().shutdown();
    }
}

/// The quick-fix card's strip in the Messages pane counts its records, tags and cross-reference
/// texts in words, in en-GB and in nl-NL (it read "1, 0, 0"), a count of none left out.
#[test]
fn the_quick_fix_card_counts_in_words_in_english_and_dutch() {
    use ew_viewmodel::{key, strings};
    for (lang, line) in [
        ("en", "Preview open: Quick fix EW-CORE-023 · 1 change"),
        ("nl", "Voorbeeld open: Snelle oplossing EW-CORE-023 · 1 wijziging"),
    ] {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, Scripted::default());
        dispatch(&mut h, "view.language", json!({ "value": lang }));
        dispatch(&mut h, "page.goto", json!({"folio": "102"}));
        an_overridden_description(&mut h);
        dispatch(&mut h, "messages.show", json!({"on": true}));
        settle(&mut h);
        let fix = table_nodes(&h)
            .into_iter()
            .find(|n| {
                n.role == NavRole::Finding
                    && n.cells[1] == "EW-CORE-023"
                    && n.badges.iter().any(|b| b == "fix")
            })
            .expect("EW-CORE-023's finding with a fix");
        dispatch(&mut h, "messages.fix", json!({"key": fix.key}));
        settle(&mut h);
        h.get_by_role_and_label(egui::Role::Button, strings::text(key!("nav-title-messages")))
            .click();
        settle(&mut h);
        settle(&mut h);
        let shown = h
            .root()
            .children_recursive()
            .any(|n| n.accesskit_node().value().as_deref() == Some(line));
        assert!(shown, "{lang}: the strip reads {line:?}");
        h.state_mut().shell_mut().shutdown();
    }
}

/// Under a fix the card says what it does: Remove override shows a preview, Make a cable of them… opens the Cable form.
#[test]
fn the_card_says_whether_a_fix_previews_or_opens_a_form() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    an_overridden_description(&mut h);
    // A sensor's lead taken away: its wires are loose (EW-CORE-034).
    dispatch(
        &mut h,
        "command.run",
        json!({"cmd": "cable.delete", "params": {"cable": {"ref": "tag:-104W2"}}}),
    );
    dispatch(&mut h, "messages.show", json!({"on": true}));
    settle(&mut h);
    for (lang, preview, opens) in [
        (
            "en",
            "Previews changes before applying.",
            "Opens the place where you can complete the fix.",
        ),
        (
            "nl",
            "Toont een voorbeeld voordat de wijzigingen worden toegepast.",
            "Opent de plek waar u de oplossing kunt voltooien.",
        ),
    ] {
        dispatch(&mut h, "view.language", json!({ "value": lang }));
        settle(&mut h);
        for (rule, said, unsaid) in [("EW-CORE-023", preview, opens), ("EW-CORE-034", opens, preview)] {
            let row = finding(&h, rule, "");
            dispatch(
                &mut h,
                "navigator.row",
                json!({"kind": "messages", "key": row.key}),
            );
            settle(&mut h);
            settle(&mut h);
            let painted = painted_texts(&h);
            let shows = |text: &str| painted.iter().any(|(t, _, _)| t == text);
            assert!(shows(said) && !shows(unsaid), "{lang}, {rule}: {said:?}");
        }
    }
    h.state_mut().shell_mut().shutdown();
}

/// In nl-NL a finding row with a quick fix still paints its Fix status badge (`badge-fix`, "Oplossen"):
/// the window paints the badge from its code, the row's text carries the Dutch word.
#[test]
fn a_finding_keeps_its_fix_badge_in_dutch() {
    use ew_viewmodel::{key, strings};
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    dispatch(&mut h, "view.language", json!({ "value": "nl" }));
    an_overridden_description(&mut h);
    dispatch(&mut h, "messages.show", json!({"on": true}));
    settle(&mut h);
    let fixable = table_nodes(&h)
        .into_iter()
        .find(|n| n.role == NavRole::Finding && n.badges.iter().any(|b| b == "fix"))
        .expect("a finding with a quick fix");
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "key": fixable.key}),
    );
    settle(&mut h);
    let row = h
        .state()
        .shell()
        .shown_rows(NavKind::Messages)
        .into_iter()
        .find(|r| r.key == fixable.key)
        .expect("the row on show");
    assert!(
        row.badge_codes.iter().any(|c| c == "fix"),
        "{:?}",
        row.badge_codes
    );
    assert!(row.text.ends_with(" [oplossing]"), "{}", row.text);
    assert_eq!(strings::text(key!("badge-fix")), "Oplossen");
    assert!(
        h.query_all_by_label("Oplossen").count() >= 1,
        "the Fix status badge is painted"
    );
}

/// Doc 16a §6.24: a group or rule row's count stands `space.2` after its name, at 1920 as at 2560, not
/// at the row's far end.
#[test]
fn a_group_rows_count_follows_its_name() {
    for size in [egui::Vec2::new(1920.0, 1080.0), egui::Vec2::new(2560.0, 1440.0)] {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, Scripted::default());
        support::crossing_tubes(&mut h);
        h.set_size(size);
        dispatch(&mut h, "navigator.show", json!({"kind": "messages"}));
        settle(&mut h);
        settle(&mut h);
        let t = ew_ui::theme::current(&h.ctx);
        let row = h
            .state()
            .shell()
            .shown_rows(NavKind::Messages)
            .into_iter()
            .find(|r| r.finding.is_none() && r.badges.iter().any(|b| b.parse::<usize>().is_ok()))
            .expect("a group row with a count");
        let count = row
            .badges
            .iter()
            .find(|b| b.parse::<usize>().is_ok())
            .unwrap()
            .clone();
        let texts = painted_texts(&h);
        let (_, name, _) = texts
            .iter()
            .find(|(s, _, _)| *s == row.label)
            .unwrap_or_else(|| panic!("{} painted", row.label));
        let (_, badge, _) = texts
            .iter()
            // On the name's row and right of it: a value of another pane can stand at the same height.
            .filter(|(s, r, _)| {
                *s == count && (r.center().y - name.center().y).abs() < 4.0 && r.left() >= name.right()
            })
            .min_by(|a, b| a.1.left().total_cmp(&b.1.left()))
            .expect("its count painted on its row");
        // The badge is `size.badge` wide at least, its number centred in it; the name's button keeps its padding.
        let inner = ((badge.width() + 2.0 * t.space_icon).max(t.size_badge) - badge.width()) / 2.0;
        let gap = badge.left() - name.right();
        assert!(
            (gap - (t.space_2 + inner)).abs() < 1.0,
            "{size:?}: {} then {count}, {gap} points apart",
            row.label
        );
        h.state_mut().shell_mut().shutdown();
    }
}

/// A persona run: a red "First use of widget ID" over the last rows of Messages. A valve with its two exhausts open
/// gives EW-FL-008 two findings of one fingerprint, and their two rows took one key, which the window takes a row's
/// identity from. Each row has a key of its own, the window draws the two without an ID clash (the settles' check),
/// and each says its own port.
#[test]
fn two_findings_of_one_fingerprint_are_two_rows_of_their_own() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    dispatch(&mut h, "page.goto", json!({"folio": "201"}));
    dispatch(&mut h, "cursor.set", json!({"x_mm": 250.0, "y_mm": 100.0}));
    dispatch(&mut h, "tool.place", json!({}));
    dispatch(&mut h, "place.pick", json!({"part": "EW-GEN-VLV-1"}));
    dispatch(&mut h, "canvas.activate", json!({"alt": true}));
    dispatch(&mut h, "ui.dismiss", json!({}));
    dispatch(&mut h, "messages.check", json!({}));
    dispatch(&mut h, "messages.show", json!({"on": true}));
    dispatch(
        &mut h,
        "navigator.filter",
        json!({"kind": "messages", "text": "exhaust"}),
    );
    settle(&mut h);
    let rows: Vec<(String, String)> = h
        .state()
        .shell()
        .shown_rows(NavKind::Messages)
        .into_iter()
        .filter(|r| r.role == "finding")
        .map(|r| (r.key, r.label))
        .collect();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_ne!(rows[0].0, rows[1].0, "a key each");
    assert_ne!(rows[0].1, rows[1].1, "a port each");
}

/// A double click on a row of Messages does what Enter and F8 do: a finding on a page opens its place there; one that
/// no page draws (a cable made but not drawn, without its length) opens where it is mended, its record selected and
/// Properties with the keys. Every navigator's row has one rule for it.
#[test]
fn a_double_click_on_a_finding_goes_to_what_it_names() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    wait_for_page(&mut h);
    a_cable_without_length(&mut h);
    dispatch(&mut h, "cable.new", json!({"part": "EW-GEN-CBL-17"}));
    settle(&mut h);
    dispatch(&mut h, "messages.show", json!({"on": true}));
    settle(&mut h);
    settle(&mut h);
    // The row brought into view, then double-clicked.
    let double_click = |h: &mut Harness<'_, App>, row: &NavNode| {
        dispatch(h, "navigator.row", json!({"kind": "messages", "key": row.key}));
        settle(h);
        settle(h);
        let at = h
            .get_all_by_role(egui::Role::TreeItem)
            .find(|n| {
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.starts_with(&row.label))
            })
            .unwrap_or_else(|| panic!("the row {}", row.label))
            .rect()
            .center();
        crate::bus_navigator::double_click(h, at);
        settle(h);
    };
    // On a page: the cable -103W1's page, the cable selected.
    let drawn = finding(&h, "EW-CORE-033", "-103W1");
    let page = drawn.open.as_ref().expect("its page").page;
    double_click(&mut h, &drawn);
    let shell = h.state().shell();
    let folio = shell
        .page_rows()
        .iter()
        .find(|r| r.id == page)
        .map(|r| r.folio.clone());
    assert_eq!(shell.current_folio().map(str::to_owned), folio);
    // Drawn nowhere: the new cable selected, Properties with the keys.
    let nowhere = table_nodes(&h)
        .into_iter()
        .find(|n| n.role == NavRole::Finding && n.cells[1] == "EW-CORE-033" && n.open.is_none())
        .expect("the new cable's finding, on no page");
    double_click(&mut h, &nowhere);
    let shell = h.state().shell();
    let selected: Vec<String> = shell.selection().items.iter().map(|e| e.0.to_string()).collect();
    assert!(
        nowhere.records.iter().any(|r| selected.contains(&r.to_string())),
        "{selected:?} holds {:?}",
        nowhere.records
    );
    assert_eq!(shell.focus(), Some(Focus::Properties));
    h.state_mut().shell_mut().shutdown();
}

/// Interactive severity filter pills isolate a severity on the first click, combine with a second pill on the next
/// click, and restore all findings when the last active pill is clicked again.
#[test]
fn severity_filter_pills_isolate_combine_and_reset() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    a_cable_without_length(&mut h);
    support::crossing_tubes(&mut h);
    dispatch(&mut h, "messages.show", json!({"on": true}));
    settle(&mut h);
    let counts = h.state().shell().messages_counts().expect("counts");
    assert!(counts.warnings > 0 && counts.infos > 0);
    let total_findings = h
        .state()
        .shell()
        .shown_rows(NavKind::Messages)
        .iter()
        .filter(|r| r.role == "finding")
        .count();
    let warnings_pill = h
        .get_all_by_role(egui::Role::Button)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.ends_with("Warning") || l.ends_with("Warnings"))
        })
        .expect("Warnings filter pill");
    warnings_pill.click();
    settle(&mut h);
    let rows = h.state().shell().shown_rows(NavKind::Messages);
    assert!(
        rows.iter()
            .filter(|r| r.role == "finding")
            .all(|r| r.finding.is_some_and(|f| f.severity.name() == "warning")),
        "only warnings shown"
    );
    let infos_pill = h
        .get_all_by_role(egui::Role::Button)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.ends_with("Info") || l.ends_with("Infos"))
        })
        .expect("Infos filter pill");
    infos_pill.click();
    settle(&mut h);
    let combined = h
        .state()
        .shell()
        .shown_rows(NavKind::Messages)
        .iter()
        .filter(|r| r.role == "finding")
        .count();
    assert_eq!(combined, counts.warnings + counts.infos);
    h.get_by_role_and_label(egui::Role::Button, "All").click();
    settle(&mut h);
    let restored = h
        .state()
        .shell()
        .shown_rows(NavKind::Messages)
        .iter()
        .filter(|r| r.role == "finding")
        .count();
    assert_eq!(restored, total_findings);
    h.state_mut().shell_mut().shutdown();
}

/// Clicking Go to in the right inspector jumps to the finding's target, and clicking a row's Fix pill stages the
/// quick-fix card inside the right inspector without shrinking the visible list below six rows at 1920×1080.
#[test]
fn inspector_goto_and_row_fix_pill_keep_list_scannable() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, Scripted::default());
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    support::crossing_tubes(&mut h);
    an_overridden_description(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    wait_for_page(&mut h);
    dispatch(&mut h, "messages.show", json!({"on": true}));
    settle(&mut h);
    let fix = finding(&h, "EW-CORE-023", "102");
    dispatch(
        &mut h,
        "navigator.row",
        json!({"kind": "messages", "key": fix.key}),
    );
    settle(&mut h);
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Button, "Go to").click();
    settle(&mut h);
    assert_eq!(h.state().shell().current_folio(), Some("102"));
    h.get_by_role_and_label(egui::Role::Button, "Fix").click();
    settle(&mut h);
    settle(&mut h);
    assert!(
        h.state().shell().property_grid().card().is_some(),
        "quick fix card staged"
    );
    h.get_by_role_and_label(
        egui::Role::Button,
        ew_viewmodel::strings::text(ew_viewmodel::key!("nav-title-messages")),
    )
    .click();
    settle(&mut h);
    settle(&mut h);
    let list = h.get_by_label("Messages navigator").rect();
    let rows = h
        .get_all_by_role(egui::Role::TreeItem)
        .filter(|n| list.expand(0.5).contains_rect(n.rect()))
        .count();
    assert!(rows >= 6, "at least 6 rows visible with staged fix: {rows}");
    h.state_mut().shell_mut().shutdown();
}
