// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the window: Escape closes every dialog without its action; the toasts stand at
//! the canvas's top right, 300 px wide, newest on top; the palette lists its results with breadcrumbs and
//! key chips; the empty states are named groups and a finished job carries its outcome badge; a
//! stale card shows its "Stale" badge as a node, never a "[stale]" text. Each followed by the accessible-name
//! walker.

use crate::support;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use serde_json::json;
use support::{Scripted, Tmp, dispatch, edit_toast, harness, settle};

fn group_named(h: &Harness<'_, App>, name: &str) -> bool {
    h.get_all_by_role(egui::Role::Group)
        .any(|n| n.accesskit_node().label().as_deref() == Some(name))
}

fn has_text(h: &Harness<'_, App>, text: &str) -> bool {
    h.root().children_recursive().any(|n| {
        let n = n.accesskit_node();
        n.label().as_deref() == Some(text) || n.value().as_deref() == Some(text)
    })
}

/// A refusal shown alone starts as a sentence in the banner above the page and in a toast: a command's words are
/// lower-case, to stand after a title.
#[test]
fn a_refusal_shown_alone_starts_as_a_sentence() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    let (words, sentence) = (
        "the text is not in normal form C",
        "The text is not in normal form C",
    );
    // A step that fails with a command's words: the banner is made as a sentence, and the window shows it as it is.
    let _ = h.state_mut().shell_mut().run_said(
        Some("page.goto"),
        |_| ew_viewmodel::shell::Outcome::Failed {
            message: words.to_owned(),
        },
        |_| false,
    );
    settle(&mut h);
    assert!(has_text(&h, sentence), "the banner: {sentence}");
    assert!(!has_text(&h, words), "the banner in lower case");
    h.state_mut().shell_mut().dismiss_banner();
    h.state_mut().shell_mut().say_refusal(words.to_owned());
    settle(&mut h);
    assert!(has_text(&h, sentence), "the toast: {sentence}");
    assert!(!has_text(&h, words), "the toast in lower case");
    // Beside the buttons of an open dialog.
    let _ = h.state_mut().shell_mut().dispatch("page.goto", &json!({}));
    h.state_mut().shell_mut().say_refusal(words.to_owned());
    settle(&mut h);
    assert!(has_text(&h, sentence), "the dialog's line: {sentence}");
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn escape_closes_every_dialog_without_its_action() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    let rev = h.state().shell().revision();
    for (action, title) in [
        ("help.about", None),
        ("help.shortcuts", Some("Keyboard shortcuts")),
        ("page.goto", Some("Go to page or cell")),
        ("page.new", Some("New page")),
        ("devices.renumber", Some("Renumber devices")),
        ("project.purge_assets", None),
    ] {
        let _ = h.state_mut().shell_mut().dispatch(action, &json!({}));
        settle(&mut h);
        if h.state().shell().dialog().is_none() {
            // Purge with nothing unused says so in a toast instead of a dialog.
            continue;
        }
        if let Some(title) = title {
            assert!(
                h.query_all_by_label(title).next().is_some(),
                "{action}: the title {title}"
            );
        }
        h.key_press(Key::Escape);
        settle(&mut h);
        assert!(h.state().shell().dialog().is_none(), "{action}: Escape closes it");
        assert_eq!(h.state().shell().revision(), rev, "{action}: nothing changed");
    }
    h.state_mut().shell_mut().shutdown();
}

/// Doc 16a §6.12: a dialog that asks keeps asking; Cancel is the way out. A click on the backdrop beside a dialog
/// closes none of them, and a form keeps what was typed into it (a stray click on the scrim closed the form with its
/// fields).
#[test]
fn a_click_on_the_backdrop_closes_no_dialog() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    let typed = |h: &Harness<'_, App>| {
        h.get_all_by_role(egui::Role::TextInput)
            .any(|n| n.accesskit_node().value().is_some_and(|v| v.ends_with("x7")))
    };
    for action in ["help.about", "help.shortcuts", "page.new", "devices.renumber"] {
        let _ = h.state_mut().shell_mut().dispatch(action, &json!({}));
        settle(&mut h);
        assert!(h.state().shell().dialog().is_some(), "{action}: its dialog");
        let form = action == "page.new";
        if form {
            // Into the first field, which has the keys.
            h.key_press(Key::End);
            h.event(egui::Event::Text("x7".to_owned()));
            settle(&mut h);
            assert!(typed(&h), "{action}: typed into its first field");
        }
        // Beside the dialog, near the window's bottom left: on the scrim.
        let beside = egui::pos2(8.0, h.ctx.content_rect().bottom() - 8.0);
        h.event(egui::Event::PointerMoved(beside));
        settle(&mut h);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: beside,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            settle(&mut h);
        }
        assert!(
            h.state().shell().dialog().is_some(),
            "{action}: a click beside it closed it"
        );
        assert!(!form || typed(&h), "{action}: what was typed stays");
        h.key_press(Key::Escape);
        settle(&mut h);
        assert!(h.state().shell().dialog().is_none(), "{action}: Escape closes it");
    }
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_toasts_stand_at_the_canvas_top_right_newest_on_top() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    edit_toast(&mut h);
    dispatch(
        &mut h,
        "file.export_pdf",
        json!({ "path": tmp.0.join("a.pdf").to_string_lossy() }),
    );
    support::wait_jobs_and_settle(&mut h);
    let toasts: Vec<egui::Rect> = h
        .get_all_by_role(egui::Role::Group)
        .filter(|n| n.accesskit_node().label().as_deref() == Some("Notification"))
        .map(|n| n.rect())
        .collect();
    assert_eq!(toasts.len(), 2, "two keys, two toasts (at most three)");
    let edit = h.get_by_label("Set function text on 2 devices.").rect();
    let export = h.get_by_label_contains("Exported a.pdf").rect();
    assert!(export.top() < edit.top(), "the newest on top");
    let pane = h.state().command_surface_rects().2.expect("the canvas pane");
    for r in &toasts {
        // 0.22 of the 1920-point window (doc 16a §6.10).
        assert!((r.width() - 422.4).abs() <= 2.0, "422 px wide: {r:?}");
        assert!(
            (pane.right() - 12.0 - r.right()).abs() <= 2.0,
            "12 px from the canvas's right edge: {r:?} in {pane:?}"
        );
        assert!(
            r.top() >= pane.top() + 12.0 - 2.0,
            "under the canvas's top: {r:?}"
        );
    }
    let (upper, lower) = if toasts[0].top() < toasts[1].top() {
        (toasts[0], toasts[1])
    } else {
        (toasts[1], toasts[0])
    };
    assert!(
        (lower.top() - upper.bottom() - 8.0).abs() <= 2.0,
        "space.3 between toasts: {upper:?} {lower:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// Doc 16a §6.12: with the quit prompt open the toast is not a second focus: its layer lies below the modal's
/// (the backdrop dims it); without a dialog it stands in the foreground.
#[test]
fn a_modal_dialog_puts_the_toasts_below_its_backdrop() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    edit_toast(&mut h);
    h.run_ok();
    let toasts = egui::Id::unique("ew-toasts");
    let layer_of = |h: &Harness<'_, App>| {
        h.ctx
            .memory(|m| m.layer_ids().filter(|l| l.id == toasts).last())
            .expect("the toasts' layer")
    };
    assert_eq!(layer_of(&h).order, egui::Order::Foreground);
    let _ = h.state_mut().shell_mut().dispatch("file.close", &json!({}));
    h.run_ok();
    h.run_ok();
    let modal = h
        .ctx
        .memory(|m| m.top_modal_layer())
        .expect("the quit prompt is modal");
    let toast = egui::LayerId::new(egui::Order::Middle, toasts);
    assert!(
        h.ctx.memory(|m| m.areas().is_visible(&toast)),
        "the toast is shown in the middle order"
    );
    let order: Vec<egui::LayerId> = h.ctx.memory(|m| m.layer_ids().collect());
    let at = |l: egui::LayerId| order.iter().position(|o| *o == l);
    assert!(
        at(toast) < at(modal) && !h.ctx.memory(|m| m.is_above_modal_layer(toast)),
        "the toast {toast:?} lies below the modal {modal:?}: {order:?}"
    );
}

/// SM25b m4: with the Insert symbol picker open a toast lies below it, in the middle order, while the
/// picker stands in the foreground, so no toast covers the picker's field.
#[test]
fn the_insert_symbol_picker_stands_above_the_toasts() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    edit_toast(&mut h);
    dispatch(&mut h, "tool.place", json!({}));
    h.run_ok();
    h.run_ok();
    assert!(h.state().shell().picker().is_some() && h.state().shell().toast().is_some());
    let visible = |h: &Harness<'_, App>, layer: egui::LayerId| h.ctx.memory(|m| m.areas().is_visible(&layer));
    let toast = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("ew-toasts"));
    let picker = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("place-picker"));
    assert!(visible(&h, toast), "the toast is shown in the middle order");
    assert!(visible(&h, picker), "the picker is shown in the foreground");
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_palette_rows_carry_breadcrumbs_and_key_chips() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    dispatch(&mut h, "tools.palette", json!({}));
    settle(&mut h);
    let entries = h.state().shell().palette_entries();
    assert!(!entries.is_empty());
    assert!(entries.iter().all(|e| !e.breadcrumb.is_empty()));
    // The field has the keyboard focus: type into it.
    h.event(egui::Event::Text("save as".into()));
    settle(&mut h);
    let entries = h.state().shell().palette_entries();
    let save_as = entries.iter().find(|e| e.id == "file.save_as").expect("Save as…");
    assert_eq!(save_as.breadcrumb, "File");
    assert!(
        h.query_by_label_contains("Save as…").is_some(),
        "the row is named by its label"
    );
    h.key_press(Key::Escape);
    settle(&mut h);
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn empty_states_and_the_jobs_outcome_badge() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    dispatch(&mut h, "jobs.show", json!({}));
    settle(&mut h);
    assert!(group_named(&h, "No jobs yet"), "the Jobs pane's empty state");
    dispatch(
        &mut h,
        "file.export_pdf",
        json!({ "path": tmp.0.join("a.pdf").to_string_lossy() }),
    );
    support::wait_jobs_and_settle(&mut h);
    assert!(!group_named(&h, "No jobs yet"));
    assert!(h.query_by_label("Done").is_some(), "the outcome badge");
    dispatch(&mut h, "preview.show", json!({}));
    settle(&mut h);
    assert!(
        group_named(&h, "No preview is open"),
        "the Preview tab's empty state"
    );
    assert!(
        has_text(
            &h,
            "The changes of a renumbering, a quick fix or an import are shown here before you apply them."
        ),
        "its sentence"
    );
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_stale_card_shows_its_badge_and_apply_stays_the_primary() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    dispatch(
        &mut h,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    dispatch(&mut h, "props.show", json!({"on": true}));
    dispatch(
        &mut h,
        "props.set",
        json!({"row": "device/tag.counter", "value": "9"}),
    );
    settle(&mut h);
    assert!(h.state().shell().property_grid().card().is_some());
    assert!(h.query_by_label("Stale").is_none(), "fresh: no badge");
    // An edit elsewhere makes the card stale.
    dispatch(
        &mut h,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-101F1"}],
            "path": "function_text", "value": "x"}}),
    );
    settle(&mut h);
    assert!(
        h.state().shell().property_grid().card().is_some(),
        "the card stays open"
    );
    assert!(
        h.query_all_by_label("Stale").next().is_some(),
        "the Stale badge is a node"
    );
    assert!(
        !h.root()
            .children_recursive()
            .any(|n| n.accesskit_node().label().is_some_and(|l| l.contains("[stale]"))),
        "no [stale] text"
    );
    assert!(h.query_all_by_label("Apply").next().is_some());
    h.state_mut().shell_mut().shutdown();
}

/// A harness on the sample with one toast (an edit's) painted in its first frame; returns the frame time of that frame.
fn one_toast(h: &mut Harness<'_, App>) -> f64 {
    settle(h);
    // The harness draws on the CPU, which reduces motion while the setting is unset.
    dispatch(h, "view.reduce_motion", json!({"on": false}));
    edit_toast(h);
    h.step();
    assert_eq!(h.state().shell().notifications().visible().len(), 1);
    h.ctx.input(|i| i.time)
}

/// One frame at `t` seconds after `shown` on the frame clock; the opacity of the one toast, `None` once it is gone.
fn opacity_at(h: &mut Harness<'_, App>, shown: f64, t: f64) -> Option<f32> {
    h.input_mut().time = Some(shown + t);
    h.step();
    if h.state().shell().notifications().visible().is_empty() {
        return None;
    }
    let opacities = h.state().toast_opacities();
    assert!(opacities.len() <= 1, "{opacities:?}");
    opacities.first().map(|(_, a)| *a)
}

/// "a toast fades out as it fades in (`motion.base`), on the frame clock." The opacity is 0 in the
/// frame that first paints it and 1 at `motion.base`; 1 at the start of the fade out, `motion.base` before the 8 s,
/// half way through it, and the toast is gone at the end.
#[test]
fn a_toast_fades_in_and_out_over_motion_base_on_the_frame_clock() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    let shown = one_toast(&mut h);
    let fade = f64::from(ew_ui::theme::current(&h.ctx).motion_base) / 1000.0;
    assert_eq!(fade, 0.14, "motion.base");
    assert_eq!(h.state().toast_opacities()[0].1, 0.0, "the first frame");
    let near = |a: Option<f32>, want: f32, what: &str| {
        let a = a.unwrap_or_else(|| panic!("{what}: the toast is gone"));
        assert!((a - want).abs() < 1e-3, "{what}: {a}, want {want}");
    };
    near(opacity_at(&mut h, shown, fade / 2.0), 0.5, "half way in");
    near(opacity_at(&mut h, shown, fade), 1.0, "faded in");
    near(opacity_at(&mut h, shown, 4.0), 1.0, "standing");
    near(
        opacity_at(&mut h, shown, 8.0 - fade),
        1.0,
        "the start of the fade out",
    );
    near(opacity_at(&mut h, shown, 8.0 - fade / 2.0), 0.5, "half way out");
    near(
        opacity_at(&mut h, shown, 8.0 - 0.001),
        0.007,
        "the end of the fade out",
    );
    assert_eq!(opacity_at(&mut h, shown, 8.0), None, "gone at 8 s");
    assert_eq!(h.state().shell().notifications().visible().len(), 0);
    h.state_mut().shell_mut().shutdown();
}

/// "Hovering still pauses it." A hovered toast's clock stands still: it is on screen, unfaded, 20 s
/// after it came; once the pointer leaves, its 8 s go on from where they stood.
#[test]
fn hovering_a_toast_pauses_its_fade() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    let shown = one_toast(&mut h);
    assert_eq!(opacity_at(&mut h, shown, 1.0), Some(1.0));
    let toast = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Notification"))
        .expect("the toast's node")
        .rect()
        .center();
    h.input_mut().events.push(egui::Event::PointerMoved(toast));
    for t in [2.0, 7.95, 20.0] {
        assert_eq!(opacity_at(&mut h, shown, t), Some(1.0), "hovered at {t} s");
    }
    // The pointer leaves: 2 s of its life had passed (the frame clock counts from the frame after the pointer came to
    // the frame after it left), the rest runs on.
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(egui::pos2(1.0, 400.0)));
    assert_eq!(opacity_at(&mut h, shown, 25.0), Some(1.0), "2 s of its life");
    assert_eq!(opacity_at(&mut h, shown, 30.0), Some(1.0), "7 s of its life");
    assert_eq!(opacity_at(&mut h, shown, 31.0), None, "8 s of its life are over");
    h.state_mut().shell_mut().shutdown();
}

/// Doc 16a §6.10, "hovering or focusing one pauses it": a toast whose Dismiss button holds the keyboard
/// focus is paused for as long as it holds it, the pointer away from it. Also while the shell's focus is on
/// the canvas, a toast's Dismiss button that takes the keyboard focus keeps it (the canvas does not take it back each
/// frame).
#[test]
fn a_toast_that_holds_the_keyboard_focus_is_paused() {
    for leave_canvas in [true, false] {
        let tmp = Tmp::new();
        let dir = tmp.sample("s.ew");
        let mut h = harness(&tmp, Scripted::default(), Some(dir));
        let shown = one_toast(&mut h);
        assert_eq!(opacity_at(&mut h, shown, 1.0), Some(1.0));
        let toast = h
            .get_all_by_role(egui::Role::Group)
            .find(|n| n.accesskit_node().label().as_deref() == Some("Notification"))
            .expect("the toast's node")
            .rect();
        let dismiss_of = |h: &Harness<'_, App>| {
            h.get_all_by_role(egui::Role::Button)
                .find(|n| {
                    n.accesskit_node().label().as_deref() == Some("Dismiss") && toast.contains_rect(n.rect())
                })
                .map(|n| n.accesskit_node().is_focused())
        };
        if leave_canvas {
            // The window's focus leaves the canvas (which takes the keyboard focus back while it has it).
            dispatch(&mut h, "ui.focus", json!({"area": "commandbar"}));
            h.step();
        } else {
            assert_eq!(
                h.state().shell().focus(),
                Some(ew_viewmodel::shell::Focus::Canvas(0)),
                "the canvas has the shell's focus"
            );
        }
        h.get_all_by_role(egui::Role::Button)
            .find(|n| {
                n.accesskit_node().label().as_deref() == Some("Dismiss") && toast.contains_rect(n.rect())
            })
            .expect("the toast's Dismiss button")
            .focus();
        h.step();
        for t in [2.0, 7.95, 20.0] {
            assert_eq!(
                opacity_at(&mut h, shown, t),
                Some(1.0),
                "focused at {t} s (shell focus left the canvas: {leave_canvas})"
            );
            if !leave_canvas {
                let focused = h.ctx.memory(|m| m.focused());
                assert_eq!(
                    dismiss_of(&h),
                    Some(true),
                    "the Dismiss button keeps the focus at {t} s ({focused:?})"
                );
            }
        }
        h.state_mut().shell_mut().shutdown();
    }
}

/// While a toast shows, every key typed into the page navigator's filter field lands there; the
/// canvas's check for a toast that holds the focus does not take it.
#[test]
fn typing_in_a_navigator_filter_while_a_toast_shows_keeps_every_key() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    let shown = one_toast(&mut h);
    // The page navigator's filter field is the top one of the left column (the Properties filter is below it).
    h.get_all_by_role(egui::Role::TextInput)
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("the page navigator's filter field")
        .click();
    h.step();
    for (i, key) in ["1", "0", "2"].into_iter().enumerate() {
        h.event(egui::Event::Text(key.to_owned()));
        assert_eq!(
            opacity_at(&mut h, shown, 1.0 + i as f64),
            Some(1.0),
            "the toast shows"
        );
        h.step();
    }
    assert_eq!(h.state().shell().navigator().filter, "102");
    h.state_mut().shell_mut().shutdown();
}

/// Doc 16a §6.10: a toast of one long text (no title and line) wraps up to four rows and is cut with
/// an ellipsis; its whole text is the tooltip under the pointer.
#[test]
fn a_long_toast_is_cut_at_four_rows_with_its_whole_text_in_the_tooltip() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    dispatch(&mut h, "view.reduce_motion", json!({"on": false}));
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    // A new strip's toast is one long sentence, its tag inside.
    dispatch(
        &mut h,
        "strip.new",
        json!({"tag": format!("-X{}", "9".repeat(120))}),
    );
    settle(&mut h);
    let whole = {
        let visible = h.state().shell().notifications().visible();
        let n = visible.last().expect("a toast");
        assert!(n.lines().1.is_none(), "one text: {}", n.text);
        n.text.clone()
    };
    let toast = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Notification"))
        .expect("the toast's node")
        .rect();
    h.hover_at(toast.center());
    let start = h.ctx.input(|i| i.time);
    let mut tip = false;
    for i in 0..40 {
        h.input_mut().time = Some(start + f64::from(i) * 0.05);
        h.step();
        tip |= h
            .get_all_by_role(egui::Role::Label)
            .filter(|n| n.accesskit_node().value().as_deref() == Some(whole.as_str()))
            .any(|n| !toast.contains_rect(n.rect()));
    }
    assert!(tip, "the whole text in the tooltip: {whole}");
    h.state_mut().shell_mut().shutdown();
}

/// A toast whose text is whole shows no tooltip under the pointer (it would only repeat
/// the text); its accessible name stays "Notification".
#[test]
fn a_toast_with_its_whole_text_shows_no_tooltip() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    let shown = one_toast(&mut h);
    assert_eq!(opacity_at(&mut h, shown, 1.0), Some(1.0));
    let text = "Set function text on 2 devices.";
    let toast = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Notification"))
        .expect("the toast's node")
        .rect();
    // Two seconds on the frame clock under a still pointer (a tooltip waits half a second).
    h.hover_at(toast.center());
    for i in 0..40 {
        h.input_mut().time = Some(shown + 1.0 + f64::from(i) * 0.05);
        h.step();
        let labels = h
            .get_all_by_role(egui::Role::Label)
            .filter(|n| n.accesskit_node().value().as_deref() == Some(text))
            .count();
        assert_eq!(labels, 1, "the toast's own text only");
    }
    h.state_mut().shell_mut().shutdown();
}

/// A toast that appears under a pointer that does not move fades on time (the hover pauses a toast
/// only after the pointer moved onto it); once the pointer moves onto it, it is paused and stays paused while the
/// pointer is still.
#[test]
fn a_toast_under_a_still_pointer_fades_on_time() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    settle(&mut h);
    // The pointer comes to rest where the toasts will stand: under the canvas's top right.
    let pane = h.state().command_surface_rects().2.expect("the canvas pane");
    let tokens = ew_ui::theme::current(&h.ctx);
    let rest = egui::pos2(
        pane.right() - tokens.space_4 - 50.0,
        pane.top() + tokens.size_dock_tab_bar + tokens.space_4 + 20.0,
    );
    h.input_mut().events.push(egui::Event::PointerMoved(rest));
    h.step();
    dispatch(
        &mut h,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    dispatch(
        &mut h,
        "props.set",
        json!({"row": "device/function_text", "value": "Spare"}),
    );
    h.step();
    assert_eq!(h.state().shell().notifications().visible().len(), 1);
    let shown = h.ctx.input(|i| i.time);
    assert_eq!(opacity_at(&mut h, shown, 1.0), Some(1.0), "standing");
    let toast = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Notification"))
        .expect("the toast's node")
        .rect();
    assert!(
        toast.contains(rest),
        "the toast {toast:?} stands under the pointer at {rest:?}"
    );
    assert_eq!(opacity_at(&mut h, shown, 4.0), Some(1.0), "standing");
    assert_eq!(
        opacity_at(&mut h, shown, 8.0),
        None,
        "gone at 8 s under a still pointer"
    );
    h.state_mut().shell_mut().shutdown();
}

/// As drawn: at 1920 × 1080, a click on the greyed Symbol button of a panel layout page shows a toast whose title
/// stands whole on one row (its text runs as drawn), never cut with an ellipsis.
#[test]
fn a_greyed_commands_toast_title_stands_whole() {
    const TITLE: &str = "A panel layout page has no symbols or wires";
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = support::harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    support::wait_for_page(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "902"}));
    settle(&mut h);
    h.get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Symbol"))
        .expect("the Symbol button")
        .click();
    settle(&mut h);
    // The title's label carries the toast's whole text as its live value; its galley's rows are the rows as drawn
    // (the toast's labels are not selectable, so they hold no text runs).
    let whole = format!(
        "{TITLE}. Drag a device from Unplaced devices on the left rail onto the plate, or choose Auto-fill rail."
    );
    assert!(
        h.get_all_by_role(egui::Role::Label)
            .any(|n| n.accesskit_node().value().as_deref() == Some(whole.as_str())),
        "the toast's title"
    );
    let galleys: Vec<_> = support::texts(&h).into_iter().map(|t| t.galley).collect();
    let title = galleys
        .iter()
        .find(|g| g.text() == TITLE)
        .expect("the title as drawn");
    let rows: Vec<String> = title
        .rows
        .iter()
        .map(|r| r.glyphs.iter().map(|g| g.chr).collect())
        .collect();
    assert_eq!(rows.len(), 1, "one row: {rows:?}");
    assert!(!title.elided, "whole, uncut: {rows:?}");
    h.state_mut().shell_mut().shutdown();
}

/// The toast of a bond removed with its wire stands whole at 1920 × 1080, in English and in Dutch. Its sentence was cut
/// after the fourth row, before it said the rest.
#[test]
fn the_toast_of_a_removed_bond_stands_whole() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    support::wait_for_page(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "102"}));
    settle(&mut h);
    for (language, check) in [("en", "Check project"), ("nl", "Project controleren")] {
        dispatch(&mut h, "view.language", json!({"value": language}));
        dispatch(&mut h, "select.set", json!({"refs": ["wire:-X1021:8/b -> PE"]}));
        dispatch(&mut h, "edit.delete_selection", json!({}));
        settle(&mut h);
        let galleys: Vec<_> = support::texts(&h).into_iter().map(|t| t.galley).collect();
        let title: Vec<_> = galleys.iter().filter(|g| g.text().contains("PE:1")).collect();
        let body: Vec<_> = galleys.iter().filter(|g| g.text().contains(check)).collect();
        assert!(!title.is_empty(), "{language}: the toast's title");
        assert!(!body.is_empty(), "{language}: the toast's body");
        for g in title.into_iter().chain(body) {
            assert!(!g.elided, "{language}, cut: {}", g.text());
        }
        dispatch(&mut h, "edit.undo", json!({}));
        settle(&mut h);
    }
    dispatch(&mut h, "view.language", json!({"value": "en"}));
    h.state_mut().shell_mut().shutdown();
}

/// A persona run: toasts that stayed covered the sheet (Delete's stayed, as a warning, until the next command
/// committed). A toast's tone says what happened: the Delete's toast, with its Undo, goes at 8 s as any other, and the
/// notifications list of the status bar's bell keeps it, its Undo usable there.
#[test]
fn a_toast_with_an_offer_goes_at_8_s_and_its_offer_stays_usable_in_the_list() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    dispatch(&mut h, "view.reduce_motion", json!({"on": false}));
    dispatch(&mut h, "page.goto", json!({"folio": "102"}));
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-102E1"]}));
    dispatch(&mut h, "edit.delete_selection", json!({}));
    h.step();
    let shown = h.ctx.input(|i| i.time);
    let said = h.state().shell().toast().cloned().expect("the delete's toast");
    assert!(said.text.contains("deleted"), "{}", said.text);
    assert_eq!(said.tone(), ew_viewmodel::notifications::NoteTone::Success);
    assert!(opacity_at(&mut h, shown, 4.0).is_some(), "on show");
    assert_eq!(opacity_at(&mut h, shown, 8.0), None, "gone at 8 s");
    dispatch(&mut h, "notifications.show", json!({"on": true}));
    settle(&mut h);
    let entry = h
        .root()
        .children_recursive()
        .find(|n| {
            let n = n.accesskit_node();
            [n.label(), n.value()]
                .into_iter()
                .flatten()
                .any(|t| t == said.text)
        })
        .expect("the delete in the list")
        .rect();
    // Its Undo, the link under it, still usable.
    let undo = h
        .get_all_by_role(egui::Role::Button)
        .filter(|n| n.accesskit_node().label().as_deref() == Some("Undo"))
        .filter(|n| !n.accesskit_node().is_disabled())
        .find(|n| (n.rect().top() - entry.bottom()).abs() < 40.0)
        .expect("the list's Undo of the delete");
    undo.click();
    settle(&mut h);
    assert!(h.state().shell().can_redo(), "the delete undone from the list");
    h.state_mut().shell_mut().shutdown();
}

/// Typed into the open palette, as a person types: with the CPU selected on its page, Ctrl+K, "rack" one key at a time
/// and Enter open the CPU's Rack… (its name starts with what was typed); Enter ran Rotate clockwise, which only holds
/// the letters, while Rack… stood last, greyed "use its menu".
#[test]
fn rack_typed_into_the_palette_and_enter_open_the_selected_station_s_rack() {
    use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "104");
    let reps: Vec<String> = (h
        .state()
        .shell()
        .canvas()
        .expect("page 104")
        .page()
        .tables
        .reps
        .iter())
    .filter(|r| r.device.is_some())
    .map(|r| r.id.to_string())
    .collect();
    let station = reps.into_iter().find(|rep| {
        dispatch(&mut h, "select.set", json!({ "ids": [rep] }));
        canvas_menu(h.state().shell(), MenuSpot::Object, None)
            .iter()
            .any(|i| i.id == "plc.rack_editor")
    });
    assert!(station.is_some(), "the CPU's symbol on 104");
    settle(&mut h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::K);
    settle(&mut h);
    assert!(h.state().shell().palette().is_some(), "Ctrl+K opened the palette");
    for key in "station view".chars() {
        h.event(egui::Event::Text(key.to_string()));
        h.run_ok();
    }
    settle(&mut h);
    let first = h
        .state()
        .shell()
        .palette_entries()
        .into_iter()
        .next()
        .expect("an entry");
    assert_eq!((first.id.as_str(), first.enabled), ("plc.rack_editor", true));
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(h.state().shell().palette().is_none(), "Enter ran the entry");
    assert_eq!(
        h.state().shell().station_page_folio(),
        Some("104"),
        "the station's view, over its page"
    );
    h.state_mut().shell_mut().shutdown();
}

/// Package… shows a finding whole: what its marker holds and what its texts need stand in the dialog without
/// scrolling, over the note under the findings. The dialog grows with its content, so the list has its own height.
#[test]
fn the_package_dialog_shows_a_finding_whole() {
    let tmp = Tmp::new();
    let mut h = support::on_sample_sized(&tmp, "p.ew", Some("101"), support::MAIN);
    for (action, params) in [
        ("parts.open", json!({"part": "EW-GEN-MRK-6"})),
        ("parts.stock", json!({"op": "remove"})),
        ("parts.back", json!({})),
        ("package.export", json!({})),
    ] {
        assert_eq!(
            h.state_mut().shell_mut().dispatch(action, &params),
            ew_viewmodel::shell::Outcome::Done,
            "{action}"
        );
        h.run_ok();
    }
    h.run_ok();
    let finding = (h.get_all_by_label_contains("which has 1 line of 4 characters"))
        .find(|n| n.accesskit_node().role() == egui::Role::Label)
        .expect("the finding's words")
        .rect();
    let note = h
        .get_by_label_contains("The same check runs at the release")
        .rect();
    assert!(finding.bottom() < note.top(), "{finding:?} over {note:?}");
}

/// The Package dialog's File line, too long for its room, is cut in its middle: the file's name stays readable.
#[test]
fn the_package_dialogs_file_keeps_its_name() {
    let tmp = Tmp::new();
    let mut h = support::on_sample_sized(&tmp, "p.ew", Some("101"), support::MAIN);
    let path = tmp
        .0
        .join("a folder of a very long name ".repeat(6).trim())
        .join("V1.0.zip");
    for (action, params) in [
        ("package.export", json!({})),
        ("package.file", json!({"path": path.to_string_lossy()})),
    ] {
        let done = h.state_mut().shell_mut().dispatch(action, &params);
        assert_eq!(done, ew_viewmodel::shell::Outcome::Done, "{action}");
        h.run_ok();
    }
    let line = h.get_by_label_contains("V1.0.zip");
    let said = line.accesskit_node().value().unwrap_or_default();
    assert!(said.contains('…') && said.ends_with("V1.0.zip"), "{said}");
}
