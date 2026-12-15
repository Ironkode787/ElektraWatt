// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Through the shell on copies of the sample: the property grid's labels and Advanced rows, the status bar's fields,
//! the default workspace and an older workspace file, the rail model and `rail.show`,
//! `props.show_advanced`, and the History focus.

use crate::common;

use std::collections::BTreeSet;

use common::{Tmp, done, refused};
use ew_viewmodel::layout::{Layout, LayoutNode, PaneKind, SplitDir};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::properties::{Block, face_of, is_advanced, lay_out, row_label, rows_on_show};
use ew_viewmodel::rail::{RailTarget, rail};
use ew_viewmodel::shell::{Focus, Mode, ShellModel};
use ew_viewmodel::status::{StatusKind, Tone, bar};
use serde_json::json;

/// DK3: for a page, a device, a terminal and a connection, no two rows of a section share a label; the Key rows come
/// first; the Advanced rows stay out until `props.show_advanced {on: true}` (the window's half, no chip on an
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
        let Some(sheet) = shell.property_grid().sheet() else {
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
        }
        let face = face_of(sheet);
        let hidden = lay_out(sheet, face, &BTreeSet::new(), false, "");
        assert!(
            rows_on_show(&hidden).iter().all(|v| !is_advanced(v.row)),
            "{select}: an Advanced row without show_advanced"
        );
        let shown = lay_out(sheet, face, &BTreeSet::new(), true, "");
        seen_advanced += rows_on_show(&shown).iter().filter(|v| is_advanced(v.row)).count();
        assert!(
            matches!(hidden.first(), Some(Block::Rows { topic: None, .. })),
            "{select}: the Key rows first"
        );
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
    assert!(
        !rail(&shell).left.iter().any(|b| b.active),
        "a collapsed column shows no entry's pane"
    );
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

/// The keys always belong to a pane on show (doc 16 §4.4): when the pane that holds them leaves the screen they move
/// at that moment, to the tab clicked or brought forward in its place, else to the page; a pane that shows again later
/// does not take them back. The one exception: a table covered by its own Preview card keeps them for the card's
/// close, with only the window's keys meanwhile (Ctrl+Enter is Apply). Every way a pane leaves the screen, each
/// followed by the palette opened and closed over it: the rail's column by its key and by a click on its entry, each
/// dock's tab by a click (the frame's `set_layout`) and by a command, the table's card and its cancel, a dock closed,
/// a navigator replaced by another, another workspace. A click on another
/// tab left the keys on the hidden table, and the column collapsed left them on the hidden Pages navigator: a Delete,
/// Down or a letter then went nowhere.
///
/// And every way back: a toggle that brings a hidden pane back leaves the keys where they are, so with a selection on
/// the page Delete stays the page's. The column brought back by Ctrl+1 gave Pages the keys, and Delete then asked to
/// delete the whole page; the bottom dock brought back by Ctrl+J gave them to its find pane or its table. A command
/// that names another pane than the one on show still gives it the keys.
#[test]
fn the_keys_follow_the_pane_on_show_whichever_way_one_leaves() {
    use ew_viewmodel::keymap::{Chord, Preset, context_takes, effective};
    use ew_viewmodel::{actions::Context, keymap::key_contexts};
    let tmp = Tmp::new("docks-keys-follow");
    let mut shell = tmp.sample_in(Mode::Headless, true, "201");
    let pages = Focus::Navigator(NavKind::Pages);
    let tubes = Focus::Navigator(NavKind::Tubes);
    let messages = Focus::Navigator(NavKind::Messages);
    let devices = Focus::Navigator(NavKind::Devices);
    let canvas = Focus::Canvas(0);
    // After a route the keyboard is on `focus`, a pane on show whose keys act; the palette opened and closed over it
    // leaves it there.
    let on = |s: &mut ShellModel, focus: Focus, how: &str| {
        for (step, when) in [(None, "after"), (Some(()), "after the palette over")] {
            if step.is_some() {
                done(s, "tools.palette", json!({}));
                done(s, "ui.dismiss", json!({}));
            }
            assert_eq!(s.focus(), Some(focus), "{when} {how}");
            assert!(s.stops().contains(&focus), "{when} {how}: on show");
            assert_eq!(s.key_focus(), Some(focus), "{when} {how}");
        }
    };
    let focus_on = |s: &mut ShellModel, kind: &str| {
        done(s, "ui.focus", json!({"area": "navigator", "kind": kind}));
    };
    let click_tab = |s: &mut ShellModel, pane: PaneKind, at: f64| {
        let layout = s.layout().showing(pane);
        s.set_layout(layout, at);
    };
    // The rail's column: by its key (Ctrl+1 runs `rail.entry`), then by a click on its shown entry (`rail.show`). The
    // column brought back by the same entry leaves the keyboard on the page.
    for (how, action, collapse) in [
        ("Ctrl+1", "rail.entry", json!({"n": 1})),
        ("a click on the entry", "rail.show", json!({"pane": "project"})),
    ] {
        focus_on(&mut shell, "pages");
        on(&mut shell, pages, "Pages focused");
        done(&mut shell, action, collapse.clone());
        assert!(shell.rail_collapsed(), "{how}");
        on(&mut shell, canvas, &format!("the column collapsed by {how}"));
        done(&mut shell, action, collapse);
        assert!(!shell.rail_collapsed(), "{how}");
        on(&mut shell, canvas, &format!("the column back by {how}"));
    }
    // Properties, below Pages in the left column, with the keyboard in it when the column collapses.
    done(&mut shell, "ui.focus", json!({"area": "properties"}));
    on(&mut shell, Focus::Properties, "Properties focused");
    done(&mut shell, "rail.entry", json!({"n": 1}));
    on(&mut shell, canvas, "the column collapsed over Properties");
    done(&mut shell, "rail.entry", json!({"n": 1}));
    on(&mut shell, canvas, "the column back over Properties");
    // A dock's tab by a click: the keyboard goes to the tab clicked.
    done(&mut shell, "messages.show", json!({"on": true}));
    done(&mut shell, "navigator.show", json!({"kind": "tubes"}));
    focus_on(&mut shell, "tubes");
    on(&mut shell, tubes, "the tube table");
    click_tab(&mut shell, PaneKind::Navigator(NavKind::Messages), 1.0);
    on(
        &mut shell,
        messages,
        "the Messages tab clicked over the tube table",
    );
    click_tab(&mut shell, PaneKind::Navigator(NavKind::Tubes), 2.0);
    on(&mut shell, tubes, "the Tubes tab clicked over Messages");
    // A dock's tab by a command: the keyboard goes to the pane it brings forward.
    done(&mut shell, "history.show", json!({"on": true}));
    on(&mut shell, Focus::History, "History shown by its command");
    done(&mut shell, "navigator.show", json!({"kind": "tubes"}));
    on(&mut shell, tubes, "the tube table shown by its command");
    // The table's own card over it: the one pane that keeps the keyboard while hidden, with the window's keys alone.
    done(&mut shell, "table.cell", json!({"kind": "tubes", "step": 1}));
    done(&mut shell, "table.cell", json!({"kind": "tubes", "column": "to"}));
    done(&mut shell, "table.clear", json!({"kind": "tubes"}));
    assert!(shell.preview_shown());
    assert_eq!(shell.focus(), Some(tubes), "the card over the table");
    assert_eq!(shell.key_focus(), None, "the card over the table");
    assert_eq!(
        key_contexts(&shell),
        [Context::Global],
        "only the window's keys: Ctrl+Enter applies"
    );
    done(&mut shell, "preview.cancel", json!({}));
    on(&mut shell, tubes, "the card cancelled");
    // A dock closed: the keyboard goes to the page.
    let closed = shell.layout().without(PaneKind::Navigator(NavKind::Tubes));
    shell.set_layout(closed, 3.0);
    on(&mut shell, canvas, "the table's tab closed");
    // A navigator replaced by another: by its command and by the tabs clicked, the keyboard goes with the one shown.
    focus_on(&mut shell, "pages");
    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    on(&mut shell, devices, "Devices shown by its command over Pages");
    click_tab(&mut shell, PaneKind::Pages, 4.0);
    on(&mut shell, pages, "the Pages tab clicked over Devices");
    click_tab(&mut shell, PaneKind::Navigator(NavKind::Devices), 5.0);
    on(&mut shell, devices, "the Devices tab clicked over Pages");
    // Another workspace, whose layout has no Devices navigator: the keyboard goes to the page.
    done(&mut shell, "view.workspace_load", json!({"name": "Fluid"}));
    assert!(
        !shell
            .layout()
            .panes()
            .contains(&PaneKind::Navigator(NavKind::Devices))
    );
    on(&mut shell, canvas, "the Fluid workspace");

    // The way back. The page holds the keys, with a selection on it; the key a press of Delete runs is the binding of
    // the first context that takes a key press, as the window asks them.
    let key_runs = |s: &ShellModel, key: &str| -> Option<&'static str> {
        let (chord, contexts) = (Chord::parse(key).unwrap(), key_contexts(s));
        effective(Preset::Ew, None)
            .into_iter()
            .filter(|b| b.chord == chord)
            .filter_map(|b| context_takes(&contexts, b.context, b.action).map(|at| (at, b.action)))
            .min_by_key(|(at, _)| *at)
            .map(|(_, action)| action)
    };
    let stays = |s: &mut ShellModel, how: &str| {
        on(s, canvas, how);
        assert!(s.canvas_selected() > 0, "{how}: the selection");
        assert_eq!(key_runs(s, "Delete"), Some("edit.delete_selection"), "{how}");
    };
    done(&mut shell, "view.workspace_load", json!({"name": "Schematic"}));
    let (_, p) = common::entity_points(shell.canvas().unwrap())[0];
    common::click(&mut shell, p, json!({}));
    stays(&mut shell, "the Schematic workspace returned to");
    // The bottom dock with a find pane and a table in it, whose own commands each take the keyboard.
    done(&mut shell, "find.open", json!({}));
    done(&mut shell, "navigator.show", json!({"kind": "tubes"}));
    on(&mut shell, tubes, "the tube table shown by its command");
    done(&mut shell, "ui.focus", json!({"area": "canvas"}));
    // Every toggle, there and back: the column by its key and by a click on its entry, the bottom dock, Properties,
    // History, Jobs, the glossary, a workspace by its button.
    for (how, action, params) in [
        ("Ctrl+1", "rail.entry", json!({"n": 1})),
        (
            "a click on the rail's entry",
            "rail.show",
            json!({"pane": "project"}),
        ),
        ("Ctrl+J", "view.bottom_dock", json!({})),
        ("View, Properties", "props.show", json!({})),
        ("History", "history.show", json!({})),
        ("View, Jobs", "jobs.show", json!({})),
        ("Help, Glossary", "help.glossary", json!({})),
        ("the Fluid workspace's button", "fluid.workspace", json!({})),
    ] {
        for press in ["once", "twice"] {
            done(&mut shell, action, params.clone());
            stays(&mut shell, &format!("{how}, {press}"));
        }
    }
    done(&mut shell, "view.workspace_reset", json!({}));
    stays(&mut shell, "the workspace reset");
    // A panel's button whose navigator the collapsed column holds brings the column back, and no more.
    done(&mut shell, "navigator.show", json!({"kind": "bus"}));
    let bus = Focus::Navigator(NavKind::Bus);
    on(&mut shell, bus, "the Bus navigator shown by its command");
    done(&mut shell, "ui.focus", json!({"area": "canvas"}));
    done(&mut shell, "rail.show", json!({"pane": "bus"}));
    assert!(shell.rail_collapsed());
    done(&mut shell, "bus.panel", json!({}));
    assert!(!shell.rail_collapsed());
    stays(&mut shell, "the Bus panel's button over its collapsed column");
    // An entry of the rail that is not the column's own names another pane, which takes the keyboard: with the column
    // on show, and with it collapsed.
    done(&mut shell, "rail.entry", json!({"n": 3}));
    on(
        &mut shell,
        Focus::Navigator(NavKind::Cables),
        "Ctrl+3 over the Bus navigator",
    );
    done(&mut shell, "rail.entry", json!({"n": 3}));
    on(&mut shell, canvas, "the column collapsed by Ctrl+3");
    done(&mut shell, "rail.entry", json!({"n": 1}));
    on(
        &mut shell,
        pages,
        "Ctrl+1 over the collapsed column that held Cables",
    );
    done(&mut shell, "ui.focus", json!({"area": "canvas"}));
    // The key itself: Delete takes the selection off the page, and asks for no page.
    let rows = shell.page_rows().len();
    stays(&mut shell, "the page focused again");
    let delete = key_runs(&shell, "Delete").unwrap();
    done(&mut shell, delete, json!({}));
    assert_eq!(shell.canvas_selected(), 0, "the selection is deleted");
    assert_eq!(shell.page_rows().len(), rows, "no page is deleted");
    assert!(!shell.preview_shown(), "and no card asks to delete one");
}

/// E (`props.focus`) with the left column collapsed to its rail brings the column back, so Properties, below Pages in
/// it, shows and has the keys; it left the column collapsed and the keys with the page.
#[test]
fn e_brings_a_collapsed_column_back_with_properties() {
    let tmp = Tmp::new("docks-e-collapsed");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "rail.entry", json!({"n": 1}));
    assert!(shell.rail_collapsed());
    done(&mut shell, "props.focus", json!({}));
    assert!(!shell.rail_collapsed());
    assert_eq!(shell.key_focus(), Some(Focus::Properties));
}

/// The column collapsed and brought back by its own entry (Ctrl+1 twice) comes back as it was: the Devices view it
/// held stays; it came back as Pages.
#[test]
fn the_column_comes_back_as_it_was() {
    let tmp = Tmp::new("docks-column-back");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    let devices = PaneKind::Navigator(NavKind::Devices);
    done(&mut shell, "rail.show", json!({"pane": "devices"}));
    assert!(shell.layout().shown_panes(false).contains(&devices));
    done(&mut shell, "rail.entry", json!({"n": 1}));
    assert!(shell.rail_collapsed());
    done(&mut shell, "rail.entry", json!({"n": 1}));
    assert!(!shell.rail_collapsed());
    assert!(
        shell.layout().shown_panes(false).contains(&devices),
        "{}",
        shell.layout().describe()
    );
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

/// Doc 16a §6.8: `props.filter` keeps the rows whose label or value contains its text (case-folded), with the rows
/// over and under them, in every topic, a closed one too; the row cursor moves among them; an empty filter gives the
/// rows on show back.
#[test]
fn props_filter_keeps_the_matching_rows_in_closed_topics_too() {
    use ew_viewmodel::properties::row_matches;
    let tmp = Tmp::new("docks-ft541");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut shell, "select.set", json!({"refs": ["tag:-101F1"]}));
    let keys = |shell: &ShellModel| -> Vec<String> {
        shell
            .properties_rows()
            .iter()
            .map(|v| v.row.key.clone())
            .collect()
    };
    let before = keys(&shell);
    // The tag's numbering waits under More, closed.
    assert!(!before.iter().any(|k| k == "device/tag.letter"), "{before:?}");
    done(&mut shell, "props.filter", json!({"text": "TAG"}));
    assert_eq!(shell.properties_filter(), "TAG");
    let kept = shell.properties_rows();
    let kept_paths: Vec<&str> = kept.iter().map(|r| r.row.path.as_str()).collect();
    assert!(
        kept_paths.contains(&"tag") && kept_paths.contains(&"tag.letter"),
        "matching Tag rows kept, from the closed More too: {kept_paths:?}"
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
    let last = kept.last().unwrap().row.key.clone();
    done(&mut shell, "props.row", json!({"to": "last"}));
    assert_eq!(shell.properties_row(), Some(last));
    done(&mut shell, "props.filter", json!({"text": ""}));
    assert_eq!(keys(&shell), before);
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

/// Where `point` of the sheet stands in the window: the pane's corner at `origin` plus its way from the pane's top left.
fn window_at(shell: &ShellModel, origin: (f64, f64), point: (i64, i64)) -> (f64, f64) {
    let c = shell.canvas().expect("a canvas");
    let (k, view) = (c.points_per_nm(), c.view_nm());
    (
        origin.0 + (point.0 - view[0]) as f64 * k,
        origin.1 + (point.1 - view[1]) as f64 * k,
    )
}

/// Doc 16a §5.7: a dock closing at the right, Messages closing below and the rail collapsing at the left each keep
/// the zoom and a page point at its place in the window, so the page shows more at that side and nothing on it moves
/// (the view once kept its centre, and the page jumped by half the dock); a fitted view nobody touched refits.
#[test]
fn a_dock_or_the_rail_keeps_the_page_where_it_was_in_the_window() {
    let tmp = Tmp::new("docks-anchor");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let resize = |shell: &mut ShellModel, origin: (f64, f64), size: (f64, f64)| {
        done(
            shell,
            "view.canvas_resize",
            json!({"width": size.0, "height": size.1, "origin_x": origin.0, "origin_y": origin.1}),
        );
    };
    resize(&mut shell, (320.0, 80.0), (1000.0, 700.0));
    let fitted = view(&shell);
    resize(&mut shell, (320.0, 80.0), (1300.0, 700.0));
    assert!(shell.canvas().unwrap().is_fitted());
    assert_ne!(view(&shell), fitted, "the untouched fit refits the wider pane");
    resize(&mut shell, (320.0, 80.0), (1000.0, 700.0));
    done(&mut shell, "view.zoom_in", json!({}));
    let zoom = view(&shell).0;
    let point = shell.canvas().unwrap().centre();
    let at = window_at(&shell, (320.0, 80.0), point);
    for (origin, size, what) in [
        ((320.0, 80.0), (1300.0, 700.0), "the right dock closing"),
        ((320.0, 80.0), (1300.0, 960.0), "Messages closing below"),
        ((48.0, 80.0), (1572.0, 960.0), "the rail collapsing at the left"),
    ] {
        resize(&mut shell, origin, size);
        let now = window_at(&shell, origin, point);
        assert!(
            (now.0 - at.0).abs() < 0.5 && (now.1 - at.1).abs() < 0.5,
            "{what}: the point stood at {at:?}, now at {now:?}"
        );
        assert_eq!(view(&shell).0, zoom, "{what} keeps the zoom");
    }
}

/// The Messages dock closes by the command that opened it (a
/// toggle), by its close control (`view.bottom_dock {on: false}`) and by Escape in the pane; opening and closing it,
/// which shrinks and grows the canvas pane, never changes the zoom of the fitted page, and a zoomed page comes back
/// where it was.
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
    assert_eq!(
        view(&shell).0,
        zoomed.0,
        "opening the dock keeps a zoomed view's zoom"
    );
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
