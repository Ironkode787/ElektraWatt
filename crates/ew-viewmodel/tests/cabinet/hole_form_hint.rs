// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Add hole here…'s Size says its unit and an example for the kind chosen, under the field.

use crate::common::{Tmp, done, form};

use ew_viewmodel::shell::Mode;
use serde_json::json;

#[test]
fn the_size_of_a_hole_says_its_unit_and_an_example() {
    let tmp = Tmp::new("hole-hint");
    let mut s = tmp.sample_in(Mode::Gui, true, "904");
    done(&mut s, "layout.feature_add", json!({}));
    assert_eq!(
        form(&s).note("size"),
        Some("A screw from M3 to M8, such as M6"),
        "a fixing first"
    );
    s.set_form_field("kind", "round");
    assert_eq!(
        form(&s).note("size"),
        Some("A diameter in millimetres, such as 8.5")
    );
    s.shutdown();
}

/// The holes are named as a fitter names them: a round cut-out (a push-button's 22 mm) and a rectangular cut-out (a
/// filter fan's opening), not a "Cut-out" beside a "Rectangle"; X and Y say they are the centre's, in the form and in
/// a hole's Properties; a fitting on the bottom says how deep it reaches inside, not "Behind door".
#[test]
fn the_holes_are_named_as_a_fitter_names_them() {
    let tmp = Tmp::new("hole-words");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    done(&mut s, "layout.feature_add", json!({}));
    let f = form(&s);
    let kind = f.fields.iter().find(|x| x.name == "kind").expect("Kind");
    let words: Vec<&str> = kind.options.iter().map(|(_, w)| w.as_str()).collect();
    assert!(
        words.contains(&"Round cut-out") && words.contains(&"Rectangular cut-out"),
        "{words:?}"
    );
    let label = |name: &str| {
        let field = f.fields.iter().find(|x| x.name == name).expect(name);
        ew_viewmodel::strings::text(field.label_key).to_owned()
    };
    assert_eq!(
        (label("x"), label("y")),
        ("Centre X".to_owned(), "Centre Y".to_owned())
    );
    // One word for the one measure: a hole's and a device's Centre X in Properties read as the form's.
    assert_eq!(
        ew_viewmodel::strings::field_label("surface_feature", "derived.centre_x"),
        "Centre X"
    );
    assert_eq!(
        ew_viewmodel::strings::field_label("placement", "derived.centre_x"),
        "Centre X"
    );
    done(&mut s, "ui.dismiss", json!({}));
    // A bulkhead fitting of the bottom.
    let fitting = s
        .panel_tables()
        .expect("905's tables")
        .placements
        .iter()
        .find(|p| p.tag.starts_with("-201X"))
        .expect("a fitting on the bottom")
        .id;
    done(&mut s, "select.set", json!({"ids": [fitting.to_string()]}));
    let sheet = s.property_grid().sheet().expect("a sheet");
    let keys: Vec<&str> = sheet
        .sections
        .iter()
        .flat_map(|x| &x.rows)
        .map(|r| r.key.as_str())
        .collect();
    assert!(keys.contains(&"placement/derived.inside_depth"), "{keys:?}");
    assert!(!keys.contains(&"placement/derived.behind_door"), "{keys:?}");
    assert_eq!(
        ew_viewmodel::strings::field_label("placement", "derived.inside_depth"),
        "Inside depth"
    );
    s.shutdown();
}
