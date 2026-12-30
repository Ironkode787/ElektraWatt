// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parts with many parts (doc 07 §5.3): the list holds every one, however many, and lays out the rows a person sees;
//! the rows of the set an import brought are laid out the same way.

use crate::support::{Scripted, Tmp, dispatch, harness, settle, wait_jobs_and_settle};
use egui::{Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use ew_ui::app::App;
use serde_json::json;

/// How many rows of the list are laid out.
fn rows_laid_out(h: &Harness<'_, App>) -> usize {
    h.query_all_by_role(egui::Role::ListItem).count()
}

#[test]
fn more_than_200_parts_are_all_in_the_list_and_only_the_rows_on_screen_are_laid_out() {
    let tmp = Tmp::new();
    let table = tmp.path("list.csv");
    let rows: String = (1..=230)
        .map(|n| {
            let kind = if n <= 80 { "accessory" } else { "device" };
            format!("Acme;ACM-{n:04};{kind}\n")
        })
        .collect();
    std::fs::write(&table, format!("Maker;Part number;Kind\n{rows}")).expect("written");
    let mut h = harness(&tmp, Scripted::default(), None);
    settle(&mut h);
    let project = json!({"dir": tmp.path("p.ew"), "template": "builtin"});
    dispatch(&mut h, "file.new", project);
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.import", json!({"path": table}));
    settle(&mut h);
    let of_the_set = rows_laid_out(&h);
    assert!((1..100).contains(&of_the_set), "{of_the_set} rows of the set");

    dispatch(&mut h, "parts.save", json!({}));
    wait_jobs_and_settle(&mut h);
    dispatch(&mut h, "parts.find", json!({"scope": "mine"}));
    settle(&mut h);
    h.get_by_label("Accessories 80");
    h.get_by_label("Devices 150");
    assert!(h.query_by_label_contains("ACM-0230 Acme").is_none());
    let of_my_parts = rows_laid_out(&h);
    assert!((1..100).contains(&of_my_parts), "{of_my_parts} rows of My parts");

    // To the end of the list, where the last part stands.
    let first = h
        .query_all_by_role(egui::Role::ListItem)
        .next()
        .expect("a row")
        .rect();
    h.hover_at(first.center());
    h.event(egui::Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -100_000.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    for _ in 0..60 {
        h.step();
    }
    settle(&mut h);
    h.get_by_label_contains("ACM-0230 Acme");
    assert!(h.query_by_label_contains("ACM-0001 Acme").is_none());
    h.state_mut().shell_mut().shutdown();
}
