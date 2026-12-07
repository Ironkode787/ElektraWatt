// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Through the shell on copies of the sample: the property grid's groups, the status bar's fields,
//! the default workspace and an older workspace file, the rail model and `rail.show`,
//! `props.show_advanced`, and the History focus.

use crate::common;

use std::collections::BTreeSet;

use common::{Tmp, done, refused};
use ew_viewmodel::layout::{Layout, LayoutNode, PaneKind, SplitDir};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::properties::{RowGroup, groups, is_advanced, row_label};
use ew_viewmodel::rail::{RailTarget, rail};
use ew_viewmodel::shell::{Focus, Mode, ShellModel};
use ew_viewmodel::status::{StatusKind, Tone, bar};
use serde_json::json;

/// DK3: for a page, a device, a terminal and a connection, no two rows of a section share a label; Main is the first
/// group; the Advanced rows stay out until `props.show_advanced {on: true}` (the window's half, no chip on an
/// authored row and no edit button, is `ew-ui`'s `docks` test).
#[test]
fn the_groups_labels_and_advanced_rows() {
    let tmp = Tmp::new("docks-dk3");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    let mut seen_advanced = 0;
    for (folio, select) in [
        ("101", json!({"refs": []})),
        ("101", json!({"refs": ["tag:-101F1"]})),
        ("102", json!({"refs": ["tag:-X1021:1"]})),
        ("103", json!({"refs": ["wire:-X1031:SH/b -> -103M1:PE"]})),
    ] {
        done(&mut shell, "page.goto", json!({ "folio": folio }));
        done(&mut shell, "select.set", select.clone());
        let Some(sheet) = shell.properties().sheet() else {
            continue;
        };
        for section in &sheet.sections {
            let mut labels = BTreeSet::new();
            for row in &section.rows {
                let label = row_label(section, row);
                assert!(
                    labels.insert(label.clone()),
                    "{select}: two rows of {} are labelled {label}",
                    section.kind
                );
            }
            let hidden = groups(section, false);
            assert!(
                hidden
                    .iter()
                    .all(|(_, rows)| rows.iter().all(|r| !is_advanced(r))),
                "{select}: an Advanced row without show_advanced"
            );
            let shown = groups(section, true);
            seen_advanced += shown
                .iter()
                .flat_map(|(_, rows)| rows.iter())
                .filter(|r| is_advanced(r))
                .count();
            if let Some((first, rows)) = hidden.first()
                && !rows.is_empty()
            {
                assert_eq!(*first, RowGroup::Main, "{select}: Main first");
            }
        }
    }
    assert!(seen_advanced > 0, "the sample has Advanced rows");
    // The toggle is a setting and a menu check.
    assert!(!shell.properties_show_advanced());
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    assert!(shell.properties_show_advanced());
    done(&mut shell, "props.show_advanced", json!({}));
    assert!(!shell.properties_show_advanced(), "no `on` toggles");
}

/// DK4: the status bar's fields in the order with "Ready" at the left, no page or language field; the findings only
/// while Messages is open and as one field; the renderer in the warning tone with its tooltip on the CPU.
#[test]
fn the_status_bar_fields() {
    let tmp = Tmp::new("docks-dk4");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    // A selection drawn on the canvas (a selection that draws nothing there is not counted).
    let (_, p) = common::entity_points(shell.canvas().unwrap())[0];
    common::click(&mut shell, p, json!({}));
    let fields = bar(&shell, false);
    assert_eq!(fields[0].kind, StatusKind::State);
    assert_eq!(fields[0].text, "Ready");
    let kinds: Vec<StatusKind> = fields.iter().map(|f| f.kind).collect();
    let mut sorted = kinds.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(kinds, sorted, "D12's order, each field once");
    assert!(kinds.contains(&StatusKind::Selection));
    assert!(!kinds.contains(&StatusKind::Findings), "Messages is closed");
    assert!(
        fields.iter().all(|f| !f.text.contains(" of ")),
        "no page field: {fields:?}"
    );
    let renderer = fields
        .iter()
        .find(|f| f.kind == StatusKind::Renderer)
        .expect("the renderer");
    if !renderer.text.starts_with("GPU") {
        assert_eq!(renderer.tone, Tone::Warning);
        assert!(!renderer.tip.is_empty());
    }
    let save = fields.iter().find(|f| f.kind == StatusKind::Save).unwrap();
    assert_eq!((save.text.as_str(), save.tone), ("Saved", Tone::Success));
    done(&mut shell, "messages.show", json!({"on": true}));
    let findings: Vec<_> = bar(&shell, false)
        .into_iter()
        .filter(|f| f.kind == StatusKind::Findings)
        .collect();
    assert!(findings.len() <= 1, "one field: {findings:?}");
    let describe = ew_viewmodel::describe::describe(&shell);
    let line = describe
        .lines()
        .find(|l| l.starts_with("status bar: "))
        .expect("the status bar line");
    assert!(line.starts_with("status bar: Ready | "), "{line}");
}

/// DK5: the default workspace is the (Pages over Properties at the left, 233 ‰; the page view 767 ‰), its file is
/// deterministic and reads back equal; a workspace file written before the package loads with its panes in place.
#[test]
fn the_default_workspace_and_an_older_file() {
    let layout = Layout::schematic();
    assert_eq!(
        layout.root,
        LayoutNode::Split {
            dir: SplitDir::Horizontal,
            children: vec![
                (
                    233,
                    LayoutNode::Split {
                        dir: SplitDir::Vertical,
                        children: vec![
                            (500, LayoutNode::Pane(PaneKind::Pages)),
                            (500, LayoutNode::Pane(PaneKind::Properties)),
                        ],
                    }
                ),
                (767, LayoutNode::Pane(PaneKind::PageView)),
            ],
        }
    );
    let a = layout.to_json("Schematic");
    assert_eq!(a, Layout::schematic().to_json("Schematic"), "deterministic bytes");
    assert_eq!(Layout::parse(&a).unwrap().1, layout);
    // The layout before part 3: Pages | Page view | Properties side by side.
    let older = Layout {
        root: LayoutNode::Split {
            dir: SplitDir::Horizontal,
            children: vec![
                (200, LayoutNode::Pane(PaneKind::Pages)),
                (600, LayoutNode::Pane(PaneKind::PageView)),
                (200, LayoutNode::Pane(PaneKind::Properties)),
            ],
        },
    };
    let tmp = Tmp::new("docks-dk5");
    let dir = tmp.0.join("config/workspaces");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Schematic.json"), older.to_json("Schematic")).unwrap();
    let shell = tmp.sample_shell("101");
    assert_eq!(shell.layout(), &older, "the older file keeps its panes in place");
}

/// DK1's model half: the rail's entries in the mockup's order with Ctrl+1 to Ctrl+9, History at the foot, the right
/// rail's two palettes; `rail.show` shows a navigator in the group and collapses the column on its own entry.
#[test]
fn the_rail_model_and_rail_show() {
    let tmp = Tmp::new("docks-dk1");
    let mut shell = tmp.sample_shell("101");
    let model = rail(&shell);
    let words: Vec<&str> = model.left.iter().map(|b| b.word).collect();
    assert_eq!(words[..3], ["project", "strips", "cables"]);
    assert_eq!(model.left[0].shortcut, "Ctrl+1");
    assert_eq!(model.left[8].shortcut, "Ctrl+9");
    assert!(model.left[9].shortcut.is_empty());
    assert!(model.left[0].active, "Project shows Pages");
    // Macros and Libraries are rail entries; `rail.show` shows their navigators.
    for (word, kind, label) in [
        ("macros", NavKind::Macros, "Macros"),
        ("libraries", NavKind::Libraries, "Libraries"),
    ] {
        let b = model.left.iter().find(|b| b.word == word).expect(word);
        assert_eq!(b.label, label);
        assert_eq!(b.target, RailTarget::Pane(PaneKind::Navigator(kind)));
    }
    assert_eq!(model.foot.word, "history");
    assert_eq!(model.right.len(), 2);
    assert!(matches!(model.right[0].target, RailTarget::Action(_)));
    done(&mut shell, "rail.show", json!({"pane": "libraries"}));
    assert_eq!(
        shell.layout().shown_in_place_of(PaneKind::Pages),
        Some(PaneKind::Navigator(NavKind::Libraries))
    );
    assert!(
        rail(&shell)
            .left
            .iter()
            .any(|b| b.word == "libraries" && b.active)
    );
    // `rail.entry` (Ctrl+3) is what a click on the third entry does.
    done(&mut shell, "rail.entry", json!({"n": 3}));
    assert_eq!(
        shell.layout().shown_in_place_of(PaneKind::Pages),
        Some(PaneKind::Navigator(NavKind::Cables))
    );
    assert!(rail(&shell).left[2].active);
    assert_eq!(shell.focus(), Some(Focus::Navigator(NavKind::Cables)));
    done(&mut shell, "rail.show", json!({"pane": "cables"}));
    assert!(shell.rail_collapsed(), "a click on the shown entry collapses");
    assert!(rail(&shell).collapsed);
    done(&mut shell, "rail.show", json!({"pane": "devices"}));
    assert!(!shell.rail_collapsed());
    assert_eq!(
        shell.layout().shown_in_place_of(PaneKind::Pages),
        Some(PaneKind::Navigator(NavKind::Devices))
    );
    assert_eq!(
        refused(
            &mut shell,
            "rail.show",
            json!({"side": "right", "pane": "symbols"})
        ),
        "reason-rail-no-palettes"
    );
    let describe = ew_viewmodel::describe::describe(&shell);
    assert!(describe.contains("rail left \"Project\" (shown)"), "{describe}");
}

/// `ui.focus {area: history}` while the panel is shown, and F6 reaches it.
#[test]
fn the_history_focus() {
    let tmp = Tmp::new("docks-ft519");
    let mut shell: ShellModel = tmp.sample_shell("101");
    assert!(matches!(
        shell.dispatch("ui.focus", &json!({"area": "history"})),
        ew_viewmodel::shell::Outcome::Failed { .. }
    ));
    done(&mut shell, "history.show", json!({}));
    done(&mut shell, "ui.focus", json!({"area": "history"}));
    assert_eq!(shell.focus(), Some(Focus::History));
    done(&mut shell, "ui.focus", json!({"area": "navigator"}));
    for _ in 0..12 {
        if shell.focus() == Some(Focus::History) {
            break;
        }
        done(&mut shell, "ui.focus_next", json!({}));
    }
    assert_eq!(shell.focus(), Some(Focus::History));
}

/// Doc 16a §6.8: the filter field stands while the open categories hold more than twelve rows; `props.filter`
/// keeps the rows whose label or value contains its text (case-folded), the row cursor moves among them, and a filter
/// whose field is not on show hides nothing.
#[test]
fn props_filter_keeps_the_matching_rows_while_its_field_is_on_show() {
    use ew_viewmodel::properties::{groups, row_matches, visible_rows};
    let tmp = Tmp::new("docks-ft541");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    let open = |shell: &ShellModel| {
        let sheet = shell.properties().sheet().unwrap();
        visible_rows(sheet, &shell.properties_collapsed(), false, "").len()
    };
    let n = open(&shell);
    let sheet = shell.properties().sheet().unwrap().clone();
    // Measure the full unfiltered non-advanced row count (with all non-More groups expanded) before restoring defaults.
    for (group, _) in groups(&sheet.sections[0], false)
        .into_iter()
        .filter(|(g, _)| *g != ew_viewmodel::properties::RowGroup::More)
    {
        done(
            &mut shell,
            "props.category",
            json!({"category": group.word(), "expanded": true}),
        );
    }
    let unfiltered = open(&shell);
    for (group, _) in groups(&sheet.sections[0], false) {
        let key = ew_viewmodel::properties::group_key("device", group);
        let want_open = !ew_viewmodel::properties::is_default_collapsed(&key);
        done(
            &mut shell,
            "props.category",
            json!({"category": group.word(), "expanded": want_open}),
        );
    }
    assert!(
        shell.properties_filter_shown(),
        "-101F1 shows filter for all non-advanced rows"
    );
    done(&mut shell, "props.filter", json!({"text": "TAG"}));
    assert_eq!(shell.properties_filter(), "TAG");
    let kept = visible_rows(&sheet, &shell.properties_collapsed(), false, "TAG");
    assert!(
        !kept.is_empty() && kept.len() < unfiltered,
        "{} of {unfiltered} rows kept",
        kept.len()
    );
    let kept_paths: Vec<&str> = kept.iter().map(|r| r.row.path.as_str()).collect();
    assert!(
        kept_paths.contains(&"tag") && kept_paths.contains(&"tag.letter"),
        "matching Tag rows kept: {kept_paths:?}"
    );
    assert!(
        !kept_paths.contains(&"function_text") && !kept_paths.contains(&"description"),
        "non-matching rows hidden by filter: {kept_paths:?}"
    );
    // A kept row matches, case-folded, or stands over or under a row that does (a group's head keeps its rows).
    let matching: Vec<&str> = kept
        .iter()
        .filter(|r| row_matches(r.section, r.row, "tag"))
        .map(|r| r.row.path.as_str())
        .collect();
    assert!(!matching.is_empty(), "case-folded match");
    for r in &kept {
        let p = r.row.path.as_str();
        assert!(
            matching
                .iter()
                .any(|m| *m == p || p.starts_with(&format!("{m}.")) || m.starts_with(&format!("{p}."))),
            "{p}: a match, or a row over or under one"
        );
    }
    // The cursor moves among the kept rows only.
    done(&mut shell, "props.row", json!({"to": "last"}));
    assert_eq!(
        shell.properties_row().as_deref(),
        Some(kept.last().unwrap().row.key.as_str())
    );
    // Even with every category collapsed, filter_shown remains true so collapsed Tier-2 rows remain searchable.
    for (group, _) in groups(&sheet.sections[0], false) {
        done(
            &mut shell,
            "props.category",
            json!({"category": group.word(), "expanded": false}),
        );
    }
    assert!(shell.properties_filter_shown());
    assert_eq!(shell.properties_filter(), "TAG");
    // On a small sheet (<= FILTER_ROWS total non-advanced rows, e.g. mixed-kind selection), the filter hides and preserves its text.
    done(
        &mut shell,
        "select.set",
        json!({"refs": ["tag:-101F1", "folio:101"]}),
    );
    done(&mut shell, "props.filter", json!({"text": "TAG"}));
    assert!(!shell.properties_filter_shown());
    assert_eq!(shell.properties_filter(), "");
    assert_eq!(shell.properties().filter(), "TAG", "the field keeps its text");
    // Back on -101F1, restore the initial open categories.
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    for (group, _) in groups(&sheet.sections[0], false) {
        let key = ew_viewmodel::properties::group_key("device", group);
        let want_open = !ew_viewmodel::properties::is_default_collapsed(&key);
        done(
            &mut shell,
            "props.category",
            json!({"category": group.word(), "expanded": want_open}),
        );
    }
    done(&mut shell, "props.filter", json!({"text": ""}));
    assert_eq!(open(&shell), n);
}

/// The canvas's (zoom, centre).
fn view(shell: &ShellModel) -> (f64, (i64, i64)) {
    let c = shell.canvas().expect("a canvas");
    (c.zoom(), c.centre())
}

fn messages_shown(shell: &ShellModel) -> bool {
    shell
        .layout()
        .panes()
        .contains(&PaneKind::Navigator(NavKind::Messages))
}

/// With History and Messages tabbed in the bottom dock and History in front, `messages.show` brings Messages to
/// front (it stays in the layout); a second one, Messages now in front, closes it; F8 (`messages.next`,
/// its key read from the keymap) brings it to front too.
#[test]
fn messages_show_and_next_bring_a_hidden_messages_tab_to_front() {
    let tmp = Tmp::new("docks-ft916");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    common::crossing_tubes(&mut shell);
    let messages = PaneKind::Navigator(NavKind::Messages);
    let in_front = |s: &ShellModel| s.layout().shown_in_place_of(messages) == Some(messages);
    done(&mut shell, "messages.show", json!({}));
    done(&mut shell, "history.show", json!({"on": true}));
    assert!(messages_shown(&shell));
    assert_eq!(
        shell.layout().shown_in_place_of(messages),
        Some(PaneKind::History),
        "History in front of Messages"
    );
    done(&mut shell, "messages.show", json!({}));
    assert!(messages_shown(&shell), "still in the layout");
    assert!(in_front(&shell), "Messages in front");
    assert!(shell.layout().panes().contains(&PaneKind::History));
    done(&mut shell, "messages.show", json!({}));
    assert!(!messages_shown(&shell), "in front, the command closes it");
    // The key of `messages.next` from the keymap, as the window dispatches it.
    done(&mut shell, "messages.show", json!({}));
    done(&mut shell, "history.show", json!({"on": true}));
    assert!(!in_front(&shell));
    let meta = ew_viewmodel::actions::find("messages.next").unwrap();
    assert_eq!(shell.shortcut_text(meta), "F8");
    done(&mut shell, meta.id, json!({}));
    assert!(in_front(&shell), "F8 brings Messages to front");
}

/// The Messages dock closes by the command that opened it (a
/// toggle), by its close control (`view.bottom_dock {on: false}`) and by Escape in the pane; opening and closing it,
/// which shrinks and grows the canvas pane, never changes the zoom or the centre of the fitted page.
#[test]
fn the_messages_dock_closes_and_keeps_the_zoom() {
    let tmp = Tmp::new("docks-fx38d");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    // The host's first size of the pane fits the page to it.
    done(
        &mut shell,
        "view.canvas_resize",
        json!({"width": 1088.0, "height": 760.0}),
    );
    let fitted = view(&shell);
    assert!(shell.canvas().unwrap().is_fitted());
    // The Check tab's Messages: open, the pane 300 points shorter, the view as it was.
    done(&mut shell, "messages.show", json!({}));
    assert!(messages_shown(&shell));
    done(
        &mut shell,
        "view.canvas_resize",
        json!({"width": 1088.0, "height": 460.0}),
    );
    // The view is fitted and untouched, so it fits the shorter pane again.
    assert!(shell.canvas().unwrap().is_fitted());
    assert_ne!(view(&shell), fitted, "the untouched fit refits the shorter pane");
    // The same command again closes it; the pane grows back, the fit is the first one again.
    done(&mut shell, "messages.show", json!({}));
    assert!(
        !messages_shown(&shell),
        "the command that opened the dock closes it"
    );
    done(
        &mut shell,
        "view.canvas_resize",
        json!({"width": 1088.0, "height": 760.0}),
    );
    assert_eq!(view(&shell), fitted, "closing the dock refits the first fit");
    // A view the user zoomed keeps its zoom and centre through the dock.
    done(&mut shell, "view.zoom_in", json!({}));
    let zoomed = view(&shell);
    assert!(!shell.canvas().unwrap().is_fitted());
    done(&mut shell, "messages.show", json!({"on": true}));
    done(
        &mut shell,
        "view.canvas_resize",
        json!({"width": 1088.0, "height": 460.0}),
    );
    assert_eq!(view(&shell), zoomed, "opening the dock keeps a zoomed view");
    done(&mut shell, "messages.show", json!({"on": false}));
    done(
        &mut shell,
        "view.canvas_resize",
        json!({"width": 1088.0, "height": 760.0}),
    );
    assert_eq!(view(&shell), zoomed, "closing the dock keeps a zoomed view");
    done(&mut shell, "view.fit_page", json!({}));
    // The close control.
    done(&mut shell, "messages.show", json!({}));
    done(&mut shell, "view.bottom_dock", json!({"on": false}));
    assert!(!messages_shown(&shell), "the close control closes the dock");
    // Escape with the focus in the pane.
    done(&mut shell, "messages.show", json!({}));
    assert_eq!(shell.focus(), Some(Focus::Navigator(NavKind::Messages)));
    done(&mut shell, "ui.dismiss", json!({}));
    assert!(!messages_shown(&shell), "Escape in the pane closes it");
    assert!(
        matches!(shell.focus(), Some(Focus::Canvas(_))),
        "{:?}",
        shell.focus()
    );
    // `on` still sets it either way.
    done(&mut shell, "messages.show", json!({"on": true}));
    done(&mut shell, "messages.show", json!({"on": true}));
    assert!(messages_shown(&shell));
    done(
        &mut shell,
        "view.canvas_resize",
        json!({"width": 1088.0, "height": 460.0}),
    );
    // After the explicit fit above the view is fitted and untouched: the smaller pane refits it.
    assert!(view(&shell).0 < fitted.0, "the fit to the smaller pane zooms out");
}

/// After Check project with the Messages pane closed, the status bar shows the
/// findings field (its click is `messages.show {on: true}`, `ew-ui`'s `status_bar`), and only while the project is at
/// the checked revision.
#[test]
fn the_findings_field_after_a_check_opens_messages() {
    let tmp = Tmp::new("docks-fx38d-badge");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    common::crossing_tubes(&mut shell);
    let findings = |shell: &ShellModel| {
        bar(shell, false)
            .into_iter()
            .find(|f| f.kind == StatusKind::Findings)
    };
    assert!(!messages_shown(&shell));
    done(&mut shell, "messages.check", json!({}));
    assert!(!messages_shown(&shell), "Check project leaves the pane closed");
    let field = findings(&shell).expect("the findings field after a check");
    done(&mut shell, "messages.show", json!({"on": true}));
    assert_eq!(findings(&shell).map(|f| f.text), Some(field.text), "one count");
    done(&mut shell, "messages.show", json!({"on": false}));
    assert!(findings(&shell).is_some());
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 991, "title": "FX38d"}}),
    );
    assert!(
        findings(&shell).is_none(),
        "a later revision is not the checked one"
    );
}
