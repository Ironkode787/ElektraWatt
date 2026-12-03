// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is drawn over the sheet takes the pointer there (doc 16a §5.5): a click on a floating surface over the canvas
//! (the tool options card, the HUD, the zoom control, a toast) never reaches the sheet, at its edges neither.

use crate::support;

use egui::Key;
use egui_kittest::kittest::{NodeT as _, Queryable};
use support::{Tmp, on_sample, settle};

/// At 1920 × 1080 with the IP tool on 103 and a toast on show, every floating surface over the canvas is walked: a
/// click a point inside each corner of each (where egui's hit test, with its interaction radius, let the canvas have the
/// press) sends no press to the canvas. The walk takes the surfaces the window shows, by egui's layers, and holds the four by membership.
#[test]
fn a_click_on_any_surface_drawn_over_the_sheet_never_reaches_it() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    h.key_press(Key::P);
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "ip");
    let canvas = h
        .get_all_by_role(egui::Role::Canvas)
        .next()
        .expect("the canvas node")
        .rect();
    // A point placed on the sheet: its toast shows.
    let at = canvas.center();
    h.event(egui::Event::PointerMoved(at));
    settle(&mut h);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    settle(&mut h);
    assert!(
        !h.state().shell().notifications().visible().is_empty(),
        "a toast on show"
    );
    // The surfaces over the canvas: the visible layers above it with a rectangle on it, each with the points just
    // inside its corners that are its own (another surface may lie over a corner).
    let (_, hud, pane) = h.state().command_surface_rects();
    let (hud, pane) = (hud.unwrap(), pane.unwrap());
    let surfaces: Vec<(egui::LayerId, egui::Rect, Vec<egui::Pos2>)> = h.ctx.memory(|m| {
        let visible = m.areas().visible_layer_ids();
        m.layer_ids()
            .filter(|l| {
                visible.contains(l) && matches!(l.order, egui::Order::Middle | egui::Order::Foreground)
            })
            .filter_map(|l| m.area_rect(l.id).map(|r| (l, r)))
            .filter(|(_, r)| r.intersects(pane))
            .map(|(l, r)| {
                let inner = r.shrink(1.5);
                let corners = [
                    inner.left_top(),
                    inner.right_top(),
                    inner.left_bottom(),
                    inner.right_bottom(),
                ]
                .into_iter()
                .filter(|p| canvas.contains(*p) && m.layer_id_at(*p) == Some(l))
                .collect();
                (l, r, corners)
            })
            .filter(|(_, _, corners): &(_, _, Vec<_>)| !corners.is_empty())
            .collect()
    });
    // The toasts' area (`ew_ui`'s `notifications::TOASTS_AREA`).
    let toast = egui::Id::unique("ew-toasts");
    let name = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field")
        .rect();
    let zoom_corner = egui::pos2(pane.right() - 20.0, pane.bottom() - 30.0);
    for (what, found) in [
        (
            "the tool options card",
            surfaces.iter().any(|(_, r, _)| r.contains_rect(name)),
        ),
        ("the HUD", surfaces.iter().any(|(_, r, _)| r.intersects(hud))),
        (
            "the zoom control",
            surfaces.iter().any(|(_, r, _)| r.contains(zoom_corner)),
        ),
        ("the toast", surfaces.iter().any(|(l, _, _)| l.id == toast)),
    ] {
        assert!(found, "{what} is walked: {surfaces:?}");
    }
    // The toast first: it fades on the frame clock while the others are walked.
    let mut surfaces = surfaces;
    surfaces.sort_by_key(|(l, _, _)| l.id != toast);
    for (layer, rect, corners) in &surfaces {
        for p in corners {
            h.event(egui::Event::PointerMoved(*p));
            settle(&mut h);
            assert_eq!(
                h.ctx.memory(|m| m.layer_id_at(*p)),
                Some(*layer),
                "{layer:?} stays under the pointer at {p:?}"
            );
            let before = h.state().dispatched().len();
            assert!(before < 256, "the dispatch log keeps the last 256");
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton {
                    pos: *p,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            settle(&mut h);
            let sent = h.state().dispatched();
            let now = h.ctx.memory(|m| (m.layer_id_at(*p), m.area_rect(layer.id)));
            assert!(
                !sent[before..].contains(&"canvas.press"),
                "a click at {p:?} on {layer:?} {rect:?} reached the sheet: {:?}; now {now:?}",
                &sent[before..]
            );
        }
    }
    h.state_mut().shell_mut().shutdown();
}
