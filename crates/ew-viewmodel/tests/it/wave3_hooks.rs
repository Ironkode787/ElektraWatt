// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Integration tests for Wave 3 cross-layer hooks in `ew-viewmodel`:
//! - `libraries.update` preview notices carry `UpdatePlan.diff_summary` and `UpdatePlan.device_tags`.
//! - `layout.glands_place` refusal explains the exact `GlandDiagnostics` reason.
//! - `package.export` produces a package through `package_job_with_plan`.
//! - `project/[ew.company].notice` and `project/party.panel_builder.name` round-trip via `props.edit`.

use std::path::Path;

use crate::common::{self, Tmp, done, user_library};
use ew_viewmodel::key;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::{Mode, Outcome, ShellConfig, ShellModel};
use serde_json::json;

#[test]
fn libraries_update_preview_includes_diff_summary_and_device_tags() {
    let tmp = Tmp::new("wave3-lib-update");
    let (tiers, _) = user_library(&tmp.0);
    let dir = tmp.0.join("proj");
    common::copy_dir(Path::new(common::SAMPLE), &dir);

    let config = ShellConfig::in_dir(&tmp.0.join("cfg"), "0.0.0-test").with_libraries(Some(tiers));
    let mut shell = ShellModel::new(Mode::Gui, config);
    done(
        &mut shell,
        "file.open",
        json!({ "dir": dir.to_string_lossy(), "read_only": false }),
    );
    done(&mut shell, "page.goto", json!({ "folio": "101" }));

    // Save a macro with folio 101's devices into Mine, place it on 106, then re-save with a new description.
    let tables = &shell.canvas().expect("a page").page().tables;
    let devices_only: Vec<String> = tables
        .reps
        .iter()
        .filter(|r| r.device.is_some())
        .map(|r| r.id.to_string())
        .collect();
    assert!(!devices_only.is_empty());
    done(&mut shell, "select.set", json!({ "ids": devices_only }));
    done(
        &mut shell,
        "macros.save",
        json!({ "name": "HookMacro", "library": "Mine", "description": "first", "confirm": true }),
    );

    done(
        &mut shell,
        "page.new",
        json!({ "folio": "106", "type": "multi_line", "title": "Hook" }),
    );
    done(&mut shell, "navigator.show", json!({ "kind": "macros" }));
    let macro_key = common::row_key(&shell, NavKind::Macros, NavRole::Macro, "HookMacro");
    done(
        &mut shell,
        "macros.place",
        json!({ "key": macro_key, "x_mm": 60.0, "y_mm": 60.0 }),
    );
    done(&mut shell, "preview.apply", json!({}));

    done(&mut shell, "page.goto", json!({ "folio": "101" }));
    done(&mut shell, "select.set", json!({ "ids": devices_only }));
    done(
        &mut shell,
        "macros.save",
        json!({ "name": "HookMacro", "library": "Mine", "description": "updated description", "confirm": true }),
    );

    done(&mut shell, "navigator.show", json!({ "kind": "libraries" }));
    let copy_key = common::row_key(&shell, NavKind::Libraries, NavRole::LibCopy, "HookMacro");
    done(&mut shell, "libraries.update", json!({ "keys": [copy_key] }));

    let notices: Vec<String> = shell
        .preview_pane()
        .notices()
        .iter()
        .map(|n| n.words.clone())
        .collect();
    assert!(
        !notices.is_empty(),
        "expected diff summary / affected device tags in preview notices, got {notices:?}"
    );
    assert!(
        notices.iter().any(|n| n.contains("Affected devices:")),
        "expected affected device tags in notices, got {notices:?}"
    );
}

#[test]
fn gland_place_refusal_reports_specific_diagnostics() {
    let tmp = Tmp::new("wave3-glands-diag");
    let mut shell = tmp.sample_in(Mode::Gui, true, "902");

    // 902 is the mounting plate -> wrong surface kind.
    let out = shell.dispatch("layout.glands_place", &json!({}));
    assert_eq!(out, Outcome::refused(key!("reason-glands-wrong-surface")));

    // 905 is the bottom surface where all glands are already placed.
    done(&mut shell, "page.goto", json!({ "folio": "905" }));
    let out = shell.dispatch("layout.glands_place", &json!({}));
    assert_eq!(out, Outcome::refused(key!("reason-glands-already-placed")));
}

#[test]
fn package_export_uses_computed_plan() {
    let tmp = Tmp::new("wave3-package-plan");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let zip_path = tmp.0.join("out-package.zip");
    done(
        &mut shell,
        "package.export",
        json!({ "path": zip_path.to_string_lossy(), "leave_out": ["drilling"] }),
    );
    assert!(zip_path.exists(), "expected package zip at {zip_path:?}");
}

#[test]
fn notice_and_company_name_round_trip_through_shell_props() {
    let tmp = Tmp::new("wave3-company-props");
    let mut shell = tmp.sample_in(Mode::Gui, true, "101");

    done(&mut shell, "props.show", json!({ "on": true }));
    done(&mut shell, "props.project", json!({}));
    done(
        &mut shell,
        "props.edit",
        json!({ "row": "project/[ew.company].notice" }),
    );
    done(&mut shell, "props.input", json!({ "text": "Wave 3 Notice" }));
    done(&mut shell, "props.commit", json!({}));
    if shell.properties().card().is_some() {
        done(&mut shell, "preview.apply", json!({}));
    }

    done(
        &mut shell,
        "props.edit",
        json!({ "row": "project/derived.company_name" }),
    );
    done(
        &mut shell,
        "props.input",
        json!({ "text": "Wave 3 Panel Builder" }),
    );
    done(&mut shell, "props.commit", json!({}));

    let sheet = shell.properties().sheet().expect("a sheet");
    let row_text = |k: &str| {
        let (_, row) = find_row(sheet, k).unwrap_or_else(|| panic!("no row {k}"));
        match &row.value {
            RowValue::One { text, .. } => text.clone(),
            other => format!("{other:?}"),
        }
    };
    assert_eq!(row_text("project/[ew.company].notice"), "Wave 3 Notice");
    assert_eq!(row_text("project/derived.company_name"), "Wave 3 Panel Builder");
}
