// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a toast stands in Parts (doc 16a §6.10), at 1920 × 1080 and at 2560 × 1440: at the window's bottom right,
//! never over the place's Save. Nothing is put over the pictures while a part is open (doc 07 §5.4).

use crate::support::{Scripted, Tmp, dispatch, harness_with, settle};

use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A terminal of his own that the project holds, given a rail and saved in one step, nothing waiting; Export writes
/// the part and says so in a toast, which does not cover Save.
#[test]
fn a_toast_in_parts_does_not_cover_save() {
    let tmp = Tmp::new();
    let tiers = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut shell = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(tiers)));
    let project = json!({"dir": tmp.0.join("p.ew"), "template": "builtin"});
    assert_eq!(
        shell.dispatch("file.new", &project),
        ew_viewmodel::shell::Outcome::Done
    );
    let mut h = harness_with(shell, Scripted::default(), None);
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "SM-TB-25-2L")] {
        dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
    }
    dispatch(&mut h, "parts.save", json!({}));
    dispatch(
        &mut h,
        "parts.field",
        json!({"field": "mech.mount_kind", "value": "ts35x7_5"}),
    );
    dispatch(&mut h, "parts.save", json!({}));
    assert!(
        h.state().shell().property_grid().card().is_none(),
        "nothing waits"
    );
    let table = tmp.0.join("table.csv");
    dispatch(&mut h, "parts.export", json!({"path": table.to_string_lossy()}));
    for size in [egui::Vec2::new(1920.0, 1080.0), egui::Vec2::new(2560.0, 1440.0)] {
        h.set_size(size);
        settle(&mut h);
        let apply = h
            .get_all_by_role_and_label(egui::Role::Button, "Save")
            .last()
            .expect("Save")
            .rect();
        let toasts: Vec<egui::Rect> = h
            .get_all_by_role(egui::Role::Group)
            .filter(|n| n.accesskit_node().label().as_deref() == Some("Notification"))
            .map(|n| n.rect())
            .collect();
        assert_eq!(toasts.len(), 1, "Export's toast at {size:?}");
        assert!(
            !toasts[0].intersects(apply),
            "at {size:?} the toast {:?} covers Save {apply:?}",
            toasts[0]
        );
    }
    h.state_mut().shell_mut().shutdown();
}
