// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A refusal of Parts' sheet is said at the sheet's foot alone (doc 07 §5.4; one fact in one place, doc 16a P3): never
//! in the banner as well, and in no toast. Every path that puts a refusal at the foot is run as the window runs an
//! act (`run_said`): a new part's Save, a part's number that exists, the front's outline from a file that holds no
//! line, and a value typed into the sheet of many parts.

use crate::common::{Tmp, done};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

/// A shell in the window's mode on a new project, the person's user folder (My parts) under `tmp`.
fn project(tmp: &Tmp) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
    done(
        &mut s,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    s
}

/// What the sheet says at its foot, if it says anything.
fn foot(s: &ShellModel) -> Option<String> {
    let place = s.parts_place()?;
    match place.many.as_deref() {
        Some(many) => many.error_words(),
        None => place.sheet.as_ref()?.foot_message(),
    }
}

/// `action` run as the window runs an act, which the sheet refuses: its foot says why, and nothing else does (no
/// banner, no toast newer than the one before it).
#[track_caller]
fn refused_at_the_foot_alone(s: &mut ShellModel, action: &'static str, params: Value, what: &str) -> Outcome {
    let toast = s.toast().map(|t| t.serial);
    let out = s.run_said(Some(action), |s| s.dispatch(action, &params), |_| false);
    assert_ne!(out, Outcome::Done, "{what}");
    assert!(foot(s).is_some(), "{what}: the foot says why");
    assert_eq!(s.banner(), None, "{what}: no banner as well");
    assert_eq!(s.toast().map(|t| t.serial), toast, "{what}: no toast as well");
    out
}

#[test]
fn a_saves_refusal_stands_at_the_foot_alone() {
    let tmp = Tmp::new("sheet-foot-save");
    let mut s = project(&tmp);
    done(&mut s, "parts.open", json!({}));
    // A device with a maker and no number.
    done(&mut s, "parts.new", json!({"start": "device"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "manufacturer", "value": "Example"}),
    );
    refused_at_the_foot_alone(&mut s, "parts.save", json!({}), "no part number");
    // The part made once, then a second with its maker and number.
    done(
        &mut s,
        "parts.field",
        json!({"field": "part_number", "value": "CON-18-24"}),
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.new", json!({"start": "device"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "CON-18-24")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    refused_at_the_foot_alone(&mut s, "parts.save", json!({}), "a number that exists");
}

#[test]
fn an_outlines_refusal_stands_at_the_foot_alone() {
    let tmp = Tmp::new("sheet-foot-outline");
    let mut s = project(&tmp);
    let none = tmp.0.join("none.dxf");
    std::fs::write(&none, "0\nEOF\n").unwrap();
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.new", json!({"start": "door"}));
    let out = refused_at_the_foot_alone(
        &mut s,
        "parts.outline",
        json!({"path": none.to_string_lossy()}),
        "an outline without a line",
    );
    assert!(matches!(out, Outcome::Failed { .. }), "{out:?}");
}

#[test]
fn a_value_typed_into_many_parts_is_refused_at_the_foot_alone() {
    let tmp = Tmp::new("sheet-foot-many");
    let mut s = project(&tmp);
    done(&mut s, "parts.open", json!({}));
    for number in ["FT-4", "FT-6"] {
        done(&mut s, "parts.new", json!({"start": "terminal"}));
        for (field, value) in [("manufacturer", "Example"), ("part_number", number)] {
            done(&mut s, "parts.field", json!({"field": field, "value": value}));
        }
        done(&mut s, "parts.save", json!({}));
    }
    done(&mut s, "parts.find", json!({"text": "", "scope": "project"}));
    let rows: Vec<String> = ["FT-4", "FT-6"]
        .iter()
        .map(|n| {
            s.parts_place()
                .and_then(|p| p.found.iter().find(|f| f.offer.part_number == *n))
                .map(ew_viewmodel::ew_api::parts::PartFound::param)
                .unwrap_or_else(|| panic!("{n} in the list"))
        })
        .collect();
    done(&mut s, "parts.open", json!({"part": rows[0]}));
    done(&mut s, "parts.open", json!({"part": rows[1], "add": true}));
    let out = refused_at_the_foot_alone(
        &mut s,
        "parts.field",
        json!({"field": "mech.width", "value": "wide"}),
        "a text that does not read",
    );
    assert!(matches!(out, Outcome::Failed { .. }), "{out:?}");
}
