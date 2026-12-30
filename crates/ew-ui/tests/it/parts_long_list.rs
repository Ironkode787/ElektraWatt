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

/// Scrolls the list under `at` all the way to its end.
fn scroll_to_end(h: &mut Harness<'_, App>, at: egui::Pos2) {
    h.hover_at(at);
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
    settle(h);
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

    // Tab walks past the bottom edge of the import list and scrolls focused rows into view.
    let set_beyond = of_the_set + 5;
    let set_target = format!("ACM-{set_beyond:04} Acme");
    assert!(h.query_by_label_contains(&set_target).is_none());
    h.get_by_label_contains("ACM-0001 Acme").focus();
    settle(&mut h);
    for _ in 0..set_beyond + 2 {
        h.key_press(egui::Key::Tab);
        h.step();
        h.step();
    }
    settle(&mut h);
    assert!(
        h.query_by_label_contains(&set_target).is_some(),
        "Tab scrolled {set_target} into view in the import set"
    );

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
    scroll_to_end(&mut h, first.center());
    h.get_by_label_contains("ACM-0230 Acme");
    assert!(h.query_by_label_contains("ACM-0001 Acme").is_none());

    // Under Incomplete (3-line rows), only visible rows are laid out and scrolling reaches the last part.
    dispatch(&mut h, "parts.find", json!({"scope": "mine", "lacking": true}));
    settle(&mut h);
    let of_incomplete = rows_laid_out(&h);
    assert!(
        (1..100).contains(&of_incomplete),
        "{of_incomplete} rows under Incomplete"
    );
    // Pick a middle laid-out row so the pointer is inside the ScrollArea rather than on the off-screen top buffer row.
    let mid_incomplete = h
        .query_all_by_role(egui::Role::ListItem)
        .nth(of_incomplete / 2)
        .expect("a visible incomplete row")
        .rect();
    scroll_to_end(&mut h, mid_incomplete.center());
    h.get_by_label_contains("ACM-0230 Acme");
    assert!(h.query_by_label_contains("ACM-0001 Acme").is_none());

    // Symbols shelf (>100 starter symbols): only visible rows are laid out, Tab scrolls past the edge, and
    // scrolling reaches the last symbol.
    dispatch(&mut h, "parts.find", json!({"shelf": "symbols", "scope": "all"}));
    settle(&mut h);
    let symbol_labels: Vec<String> = {
        let syms = &h.state().shell().parts_place().expect("parts").symbols;
        let (recent, rest): (Vec<_>, Vec<_>) = syms.iter().partition(|s| s.recent);
        recent
            .into_iter()
            .chain(rest)
            .map(|s| format!("{}, {}", s.name, s.what))
            .collect()
    };
    assert!(symbol_labels.len() > 100, "{} symbols", symbol_labels.len());
    let first_sym = symbol_labels.first().expect("first symbol").clone();
    let last_sym = symbol_labels.last().expect("last symbol").clone();
    assert!(
        h.query_all_by_label(&last_sym).next().is_none(),
        "last symbol {last_sym:?} should start off screen"
    );
    let first_off = symbol_labels
        .iter()
        .position(|l| h.query_all_by_label(l).next().is_none())
        .expect("an off-screen symbol");
    let sym_target_idx = (first_off + 4).min(symbol_labels.len() - 1);
    let sym_target = symbol_labels[sym_target_idx].clone();
    assert!(h.query_all_by_label(&sym_target).next().is_none());
    h.query_all_by_label(&first_sym)
        .next()
        .expect("first symbol laid out")
        .focus();
    settle(&mut h);
    for _ in 0..sym_target_idx + 2 {
        h.key_press(egui::Key::Tab);
        h.step();
        h.step();
    }
    settle(&mut h);
    let reached = h
        .query_all_by_label(&sym_target)
        .next()
        .unwrap_or_else(|| panic!("Tab scrolled {sym_target:?} into view on Symbols shelf"))
        .rect();
    scroll_to_end(&mut h, reached.center());
    assert!(
        h.query_all_by_label(&last_sym).next().is_some(),
        "scrolling reached last symbol {last_sym:?}"
    );
    assert!(
        h.query_all_by_label(&first_sym).next().is_none(),
        "first symbol {first_sym:?} scrolled off screen"
    );

    h.state_mut().shell_mut().shutdown();
}
