// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A text the sheet of Parts refuses in a cable's section stands in its field (doc 16a §6.5), in view where the person
//! typed it: its border in `color.error`, not only at the foot of the sheet under the core table. The cross-section and
//! the outer diameter of a new cable type, and a PLC part's channels, are the fields that build their own form.

use crate::support::{self, Tmp, dispatch, settle};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;

/// Whether a field's frame is drawn in the error colour round the text field labelled `label`.
fn refused(h: &egui_kittest::Harness<'_, ew_ui::app::App>, label: &str) -> bool {
    let t = ew_ui::theme::current(&h.ctx);
    let field = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("the field {label}"))
        .rect();
    support::shapes(h).iter().any(|(s, _)| {
        matches!(s, egui::Shape::Rect(r)
            if r.stroke.color == t.error.color32() && (r.rect.center() - field.center()).length() < 2.0)
    })
}

#[test]
fn a_refused_cable_text_shows_in_its_field() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "cable"}));
    settle(&mut h);
    assert!(!refused(&h, "Cross-section"), "nothing is refused yet");
    // A cross-section no cable has, and a diameter that is no number.
    for (field, label, text) in [
        ("cable.csa", "Cross-section", "wide"),
        ("cable.diameter", "Outer diameter (mm)", "round"),
    ] {
        dispatch(&mut h, "parts.field", json!({"field": field, "value": text}));
        settle(&mut h);
        assert!(
            refused(&h, label),
            "{label} typed as {text:?} is refused in the field"
        );
    }
    h.state_mut().shell_mut().shutdown();
}
