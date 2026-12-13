// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The clipboard glue of the window without rendering: on the canvas, the platform's
//! copy event runs `edit.copy` and the fragment goes to egui's `copy_text`; the paste event runs `edit.paste_clip`
//! with the system clipboard's text and arms the paste tool; Ctrl+D duplicates; Escape ends the tool. Keyboard and
//! clipboard events only.

use crate::support;
use ew_viewmodel::key;

use std::sync::Arc;

use egui::{Key, Modifiers, OutputCommand};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::clipboard::ClipKind;
use ew_viewmodel::ew_api::output::PageTables;
use ew_viewmodel::shell::{Focus, SessionCalls};
use ew_viewmodel::strings;
use ew_viewmodel::tools::Selection;
use serde_json::json;
use support::{Tmp, dispatch, on_sample, settle};

/// Selects -102F1's representation on folio 102.
fn select_102f1(h: &mut Harness<'_, App>) {
    dispatch(h, "select.set", json!({"refs": ["tag:-102F1"]}));
    let shell = h.state().shell();
    let dev = shell.selection().items[0].0;
    let rep = shell
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.device == Some(dev))
        .unwrap()
        .id
        .to_string();
    dispatch(h, "select.set", json!({ "ids": [rep] }));
}

#[test]
fn copy_and_paste_events_reach_the_clipboard_actions_on_the_canvas() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    select_102f1(&mut h);
    assert!(matches!(h.state().shell().focus(), Some(Focus::Canvas(_))));
    // The platform's copy event (Ctrl+C under winit): the fragment to the shell's clipboard and to `copy_text`.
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
        .expect("the frame hands the fragment to the system clipboard");
    assert!(copied.starts_with("#ew-fragment v1\n"));
    assert_eq!(h.state().shell().clipboard().text(), Some(copied.as_str()));
    settle(&mut h);
    // The paste event (Ctrl+V) with the system clipboard's text arms the paste tool.
    h.event(egui::Event::Paste(copied.clone()));
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "paste");
    // Escape ends it; nothing is committed.
    let rev = h.state().shell().revision();
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "select");
    assert_eq!(h.state().shell().revision(), rev);
    // Plain text from another application is refused quietly.
    h.event(egui::Event::Paste("hello".into()));
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "select");
    // Ctrl+D duplicates the selection: the paste tool floats a copy, the clipboard keeps the text.
    select_102f1(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "paste");
    assert_eq!(h.state().shell().clipboard().text(), Some("hello"));
    // Enter pastes at the ghost.
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(h.state().shell().revision(), rev.map(|r| r + 1));
    assert_eq!(h.state().shell().tool().name(), "select");
    assert_eq!(h.state().shell().selection().items.len(), 1);
}

/// A re-test: a page opened from the page list keeps the keyboard in the list; Ctrl+V there pastes onto that page
/// (it did nothing and said nothing), and the block hangs on the pointer saying what it holds in words.
#[test]
fn ctrl_v_with_the_page_list_focused_pastes_onto_the_page() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    select_102f1(&mut h);
    h.event(egui::Event::Copy);
    settle(&mut h);
    let copied = h.state().shell().clipboard().text().expect("copied").to_owned();
    dispatch(&mut h, "select.set", json!({ "ids": [] }));
    let pages = Some(Focus::Navigator(ew_viewmodel::navigators::NavKind::Pages));
    for _ in 0..8 {
        if h.state().shell().focus() == pages {
            break;
        }
        h.key_press(Key::F6);
        settle(&mut h);
    }
    assert_eq!(h.state().shell().focus(), pages);
    h.event(egui::Event::Paste(copied));
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "paste");
    let prompt = ew_viewmodel::command_bar::hud(h.state().shell()).prompt;
    assert!(prompt.starts_with("Paste 1 symbol"), "{prompt}");
}

/// A click on the command bar's search field leaves the keyboard where it was: with the page list focused, the
/// palette opens over it and the list keeps the keys, so a command found there runs where it ran before the click (the
/// click gave the page the keys first, and a command that needs its navigator focused was refused).
#[test]
fn a_click_on_the_command_search_leaves_the_focus_where_it_was() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    let pages = Some(Focus::Navigator(ew_viewmodel::navigators::NavKind::Pages));
    for _ in 0..8 {
        if h.state().shell().focus() == pages {
            break;
        }
        h.key_press(Key::F6);
        settle(&mut h);
    }
    assert_eq!(h.state().shell().focus(), pages);
    h.get_all_by_role(egui::Role::SearchInput)
        .next()
        .expect("the command search")
        .click();
    settle(&mut h);
    settle(&mut h);
    assert!(h.state().shell().palette().is_some(), "the palette opens");
    assert_eq!(h.state().shell().focus(), pages);
}

/// A focused text field keeps egui's own copy and paste: the gate `ctx.text_edit_focused()` in `route_keys` leaves
/// the platform's paste and copy events to the field, so no tool is armed and the shell's clipboard is not written.
#[test]
fn text_fields_keep_their_own_copy_and_paste() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    settle(&mut h);
    assert_eq!(h.state().shell().focus(), Some(Focus::Find));
    let rev = h.state().shell().revision();
    assert_eq!(h.state().shell().clipboard().text(), None);
    h.event(egui::Event::Paste("x".into()));
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "select");
    assert_eq!(h.state().shell().revision(), rev);
    assert!(h.state().shell().find_state().text().contains('x'));
    h.event(egui::Event::Copy);
    settle(&mut h);
    assert_eq!(h.state().shell().clipboard().text(), None);
}

/// Edit > Paste asks the platform for the system clipboard (`ViewportCommand::RequestPaste`, which eframe answers
/// with a paste event) instead of reusing the shell's last text.
#[test]
fn menu_paste_requests_the_system_clipboard() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    select_102f1(&mut h);
    h.event(egui::Event::Copy);
    settle(&mut h);
    let text = h.state().shell().clipboard().text().unwrap().to_owned();
    support::open_menu(&mut h, &["Edit"]);
    settle(&mut h);
    // Paste, not Paste in place below it.
    h.get_all_by_label_contains("Paste")
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| !l.contains("in place"))
        })
        .expect("Edit ▸ Paste")
        .click();
    h.step();
    assert!(
        h.output().viewport_output.values().any(|v| v
            .commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::RequestPaste))),
        "the frame asks the platform for the clipboard"
    );
    assert_eq!(h.state().shell().tool().name(), "select");
    // The platform's answer.
    h.event(egui::Event::Paste(text));
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "paste");
}

const SENTINEL: &str = "cycle28-clipboard-sentinel";

/// Every state member the lossless Cut guard must preserve; feedback itself is checked separately.
#[derive(Debug, PartialEq, Eq)]
struct CutState {
    revision: Option<u64>,
    recorded: usize,
    selection: Selection,
    tables: Arc<PageTables>,
    clipboard: (Option<String>, Option<ClipKind>, usize),
    announcement: Option<String>,
    calls: SessionCalls,
}

fn cut_state(h: &Harness<'_, App>) -> CutState {
    let shell = h.state().shell();
    CutState {
        revision: shell.revision(),
        recorded: shell.recorded_commands().len(),
        selection: shell.selection().clone(),
        tables: shell.canvas().unwrap().page().tables.clone(),
        clipboard: (
            shell.clipboard().text().map(str::to_owned),
            shell.clipboard().kind().cloned(),
            shell.clipboard().dropped(),
        ),
        announcement: shell.tool_announcement().map(str::to_owned),
        calls: shell.session_calls(),
    }
}

fn prime_clipboard(h: &mut Harness<'_, App>) {
    h.event(egui::Event::Paste(SENTINEL.into()));
    settle(h);
    assert_eq!(h.state().shell().clipboard().text(), Some(SENTINEL));
    assert!(h.state().shell().banner().is_none());
    assert_eq!(h.state().shell().tool().name(), "select");
    // Setup is complete before the action frame whose platform output the test will inspect.
    let _ = h.state_mut().shell_mut().take_clipboard_outbox();
    settle(h);
}

/// A marker alone cannot be cut losslessly because its wire is outside the selection.
fn incomplete_marker(h: &mut Harness<'_, App>) {
    let tables = h.state().shell().canvas().unwrap().page().tables.clone();
    let connection = tables.connections.first().expect("a wire on 101").id;
    dispatch(
        h,
        "command.run",
        json!({"cmd": "marker.place", "params": {
            "page": tables.page.to_string(), "connections": [connection.to_string()], "at": [100_000_000, 100_000_000]
        }}),
    );
    let id = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .items
        .iter()
        .find(|i| i.kind == "wire_marker" && !tables.items.iter().any(|old| old.id == i.id))
        .expect("the newly placed marker")
        .id;
    dispatch(h, "select.set", json!({"ids": [id.to_string()]}));
    settle(h);
    assert!(matches!(h.state().shell().focus(), Some(Focus::Canvas(_))));
    assert_eq!(h.state().shell().selection().items.len(), 1);
    assert_eq!(h.state().shell().selection().items[0].0, id);
    prime_clipboard(h);
}

fn assert_no_copy_output(h: &Harness<'_, App>) {
    assert!(
        !h.output()
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c, OutputCommand::CopyText(_))),
        "Cut must not publish a partial fragment"
    );
}

fn assert_cut_refusal(h: &mut Harness<'_, App>, mut before: CutState) {
    before.calls.copy_fragment += 1;
    settle(h);
    assert_eq!(cut_state(h), before, "only copy preparation may change");
    let reason = strings::text(key!("reason-cut-incomplete-items"));
    assert_eq!(h.state().shell().banner(), Some(reason));
    assert!(
        h.query_all_by_label(reason).next().is_some(),
        "the explanation is accessible"
    );
    settle(h);
    assert_eq!(
        h.state().shell().banner(),
        Some(reason),
        "another ordinary frame keeps the explanation"
    );
    assert!(h.query_all_by_label(reason).next().is_some());
    assert_eq!(cut_state(h), before);
}

#[test]
fn incomplete_cut_clipboard_event_shows_reason_without_changes() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    incomplete_marker(&mut h);
    let before = cut_state(&h);
    h.event(egui::Event::Cut);
    h.step();
    assert_no_copy_output(&h);
    assert_cut_refusal(&mut h, before);
}

#[test]
fn plain_text_paste_refusal_remains_quiet() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    assert!(matches!(h.state().shell().focus(), Some(Focus::Canvas(_))));
    let rev = h.state().shell().revision();
    h.event(egui::Event::Paste("ordinary external text".into()));
    settle(&mut h);
    assert!(h.state().shell().banner().is_none());
    assert_eq!(h.state().shell().tool().name(), "select");
    assert_eq!(h.state().shell().revision(), rev);
}
