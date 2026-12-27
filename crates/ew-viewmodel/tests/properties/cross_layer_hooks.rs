// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Integration tests for cross-layer hooks in `ew-viewmodel`:
//! - `libraries.update` preview notices carry each copy's summary under its name, and `UpdatePlan.device_tags`.
//! - `layout.glands_place` refusal explains the exact `GlandDiagnostics` reason.
//! - `package.export` produces a package through `package_job_with_plan`.
//! - `project/[ew.company].notice` and `project/party.panel_builder.name` round-trip via `props.edit`.
//! - Structured company-standard editors preserve unknown additive members and extra rules.

use std::path::Path;

use crate::common::{self, Tmp, done, user_library};
use ew_viewmodel::key;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::{Mode, Outcome, ShellConfig, ShellModel};
use serde_json::json;

#[test]
fn libraries_update_preview_includes_diff_summary_and_device_tags() {
    let tmp = Tmp::new("lib-update-preview");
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

    let notices: Vec<String> = shell.preview_pane().notices().iter().map(|n| n.words()).collect();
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
    let tmp = Tmp::new("glands-diag");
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
    let tmp = Tmp::new("package-plan");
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
    let tmp = Tmp::new("company-props");
    let mut shell = tmp.sample_in(Mode::Gui, true, "101");

    done(&mut shell, "props.show", json!({ "on": true }));
    done(&mut shell, "props.project", json!({}));
    done(
        &mut shell,
        "props.edit",
        json!({ "row": "project/[ew.company].notice" }),
    );
    done(
        &mut shell,
        "props.input",
        json!({ "text": "Confidential drawing" }),
    );
    done(&mut shell, "props.commit", json!({}));
    if shell.property_grid().card().is_some() {
        done(&mut shell, "preview.apply", json!({}));
    }

    done(
        &mut shell,
        "props.edit",
        json!({ "row": "project/derived.company_name" }),
    );
    done(&mut shell, "props.input", json!({ "text": "Control Panels BV" }));
    done(&mut shell, "props.commit", json!({}));

    let sheet = shell.property_grid().sheet().expect("a sheet");
    let row_text = |k: &str| {
        let (_, row) = find_row(sheet, k).unwrap_or_else(|| panic!("no row {k}"));
        match &row.value {
            RowValue::One { text, .. } => text.clone(),
            other => format!("{other:?}"),
        }
    };
    assert_eq!(row_text("project/[ew.company].notice"), "Confidential drawing");
    assert_eq!(row_text("project/derived.company_name"), "Control Panels BV");
}

fn project_row_json(shell: &mut ShellModel, key: &str) -> serde_json::Value {
    done(shell, "props.show", json!({ "on": true }));
    done(shell, "props.project", json!({}));
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, key).unwrap_or_else(|| panic!("no row {key}"));
    match &row.value {
        RowValue::One { json, .. } => json.clone(),
        RowValue::Absent => serde_json::Value::Null,
        other => panic!("unexpected row value for {key}: {other:?}"),
    }
}

#[test]
fn standard_editors_preserve_unknown_members_and_extra_rules() {
    let tmp = Tmp::new("std-editors-preserve");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");

    // Seed custom size_profile, colour_profile, and numbering with extra rows/schemes/unknown members.
    let custom_size = json!({
        "key": "custom.size",
        "rows": [
            { "class": "control", "csa": "0.5" },
            { "class": "mains", "csa": "2.5" },
            { "class": "analogue", "csa": "0.34" }
        ],
        "pe_class": "pe",
        "future_size_flag": 42
    });
    let custom_colour = json!({
        "key": "custom.colour",
        "name": "Custom Colour",
        "rows": [],
        "future_colour_meta": true
    });
    let custom_numbering = json!({
        "default": "custom-scheme",
        "child_separator": ".",
        "future_num_flag": "keep",
        "schemes": [
            {
                "key": "first-unused",
                "name": "First",
                "format": "{letter}{page}{counter}",
                "rules": []
            },
            {
                "key": "custom-scheme",
                "name": "Custom",
                "format": "{page}{letter}{counter}",
                "rules": [
                    { "select": { "aspect": "cable" }, "format": "{page}{letter}{counter}" },
                    { "select": { "aspect": "strip" }, "format": "{letter}{page}{counter}" }
                ]
            }
        ]
    });
    for (member, value) in [
        ("size_profile", custom_size),
        ("colour_profile", custom_colour),
        ("numbering", custom_numbering),
    ] {
        done(
            &mut shell,
            "command.run",
            json!({ "cmd": "project.settings.set", "params": { "member": member, "value": value } }),
        );
    }

    // 1) Size profile: empty params pre-populate from current settings; apply preserves analogue row & unknown field.
    done(&mut shell, "project.size_profile", json!({}));
    let ew_viewmodel::shell::Dialog::Form(form) = shell.dialog().expect("size form") else {
        panic!("expected form");
    };
    assert_eq!(form.fields[0].value, "sample");
    assert_eq!(form.fields[1].value, "0.5");
    assert_eq!(form.fields[2].value, "2.5");
    done(
        &mut shell,
        "project.size_profile",
        json!({ "profile": "sample", "csa_control": ".75", "csa_mains": "4,0 mm2" }),
    );
    // The value is the edit's whole effect: set at once, no card.
    assert!(shell.property_grid().card().is_none());
    let size_after = project_row_json(&mut shell, "project/settings.size_profile");
    assert_eq!(size_after["future_size_flag"], 42);
    assert_eq!(size_after["pe_class"], "pe");
    let rows = size_after["rows"].as_array().unwrap();
    assert!(
        rows.iter()
            .any(|r| r["class"] == "analogue" && r["csa"] == "0.34")
    );
    assert!(rows.iter().any(|r| r["class"] == "control" && r["csa"] == "0.75"));
    assert!(rows.iter().any(|r| r["class"] == "mains" && r["csa"] == "4"));

    // A comma project's form writes the kept points as commas.
    let comma = json!({ "source": "en-GB", "decimal_separator": "comma" });
    done(
        &mut shell,
        "command.run",
        json!({ "cmd": "project.settings.set", "params": { "member": "languages", "value": comma } }),
    );
    done(&mut shell, "project.size_profile", json!({}));
    let ew_viewmodel::shell::Dialog::Form(form) = shell.dialog().expect("size form") else {
        panic!("expected form");
    };
    assert_eq!(form.fields[1].value, "0,75");
    done(&mut shell, "ui.dismiss", json!({}));

    // Size profile default option clears to null.
    done(
        &mut shell,
        "project.size_profile",
        json!({ "profile": "default" }),
    );
    assert!(project_row_json(&mut shell, "project/settings.size_profile").is_null());

    // 2) Colour profile: custom profile is preserved when opened and applied; switching preserves unknown top-level key.
    done(&mut shell, "project.colour_profile", json!({}));
    let ew_viewmodel::shell::Dialog::Form(form) = shell.dialog().expect("colour form") else {
        panic!("expected form");
    };
    assert_eq!(form.fields[0].value, "custom");
    done(
        &mut shell,
        "project.colour_profile",
        json!({ "profile": "custom" }),
    );
    let col_same = project_row_json(&mut shell, "project/settings.colour_profile");
    assert_eq!(col_same["key"], "custom.colour");
    done(
        &mut shell,
        "project.colour_profile",
        json!({ "profile": "en60204-machine" }),
    );
    let col_switched = project_row_json(&mut shell, "project/settings.colour_profile");
    assert_eq!(col_switched["future_colour_meta"], true);

    // 3) Numbering: locates default scheme & strip rule, preserves other scheme, cable rule, and unknown keys.
    done(&mut shell, "project.numbering", json!({}));
    let ew_viewmodel::shell::Dialog::Form(form) = shell.dialog().expect("numbering form") else {
        panic!("expected form");
    };
    assert_eq!(form.fields[0].value, "{page}{letter}{counter}");
    assert_eq!(form.fields[1].value, "{letter}{page}{counter}");
    done(
        &mut shell,
        "project.numbering",
        json!({ "device_format": "{letter}{page}{counter}", "strip_format": "{page}{letter}{counter}" }),
    );
    // The format renames devices: the card shows them first.
    done(&mut shell, "preview.apply", json!({}));
    let num_after = project_row_json(&mut shell, "project/settings.numbering");
    assert_eq!(num_after["default"], "custom-scheme");
    assert_eq!(num_after["child_separator"], ".");
    assert_eq!(num_after["future_num_flag"], "keep");
    let schemes = num_after["schemes"].as_array().unwrap();
    assert_eq!(schemes.len(), 2);
    assert_eq!(schemes[0]["key"], "first-unused");
    assert_eq!(schemes[1]["format"], "{letter}{page}{counter}");
    let rules = schemes[1]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0]["select"]["aspect"], "cable");
    assert_eq!(rules[1]["format"], "{page}{letter}{counter}");
}

#[test]
fn title_block_clears_notice_and_folds_undo() {
    let tmp = Tmp::new("tb-clear-notice");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");

    // Set multilingual notice first (sample project's source language is "en").
    done(
        &mut shell,
        "command.run",
        json!({
            "cmd": "project.company.set",
            "params": { "notice": { "en": "English notice", "nl": "Nederlandse melding" } }
        }),
    );

    // Clear notice and change description together via Title block fields…
    done(
        &mut shell,
        "page.title_block",
        json!({ "project.notice": "", "project.description": "Updated desc" }),
    );
    assert_eq!(
        project_row_json(&mut shell, "project/[ew.company].notice"),
        json!({ "nl": "Nederlandse melding" })
    );

    // Single undo step reverts both description and notice.
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(
        project_row_json(&mut shell, "project/[ew.company].notice"),
        json!({ "en": "English notice", "nl": "Nederlandse melding" })
    );
    assert_ne!(
        project_row_json(&mut shell, "project/master.description"),
        json!("Updated desc")
    );
}

#[test]
fn notice_and_company_name_preserve_other_languages_and_shift_enter() {
    let tmp = Tmp::new("mltext-notice-company");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");

    done(
        &mut shell,
        "command.run",
        json!({
            "cmd": "project.company.set",
            "params": {
                "notice": { "en": "EN1", "nl": "NL1" },
                "name": { "en": "Builder EN", "nl": "Bouwer NL" }
            }
        }),
    );

    done(&mut shell, "props.show", json!({ "on": true }));
    done(&mut shell, "props.project", json!({}));

    // Plain-text edit on Notice preserves nl.
    done(
        &mut shell,
        "props.edit",
        json!({ "row": "project/[ew.company].notice" }),
    );
    done(&mut shell, "props.input", json!({ "text": "EN2" }));
    done(&mut shell, "props.commit", json!({}));
    if shell.property_grid().card().is_some() {
        done(&mut shell, "preview.apply", json!({}));
    }
    assert_eq!(
        project_row_json(&mut shell, "project/[ew.company].notice"),
        json!({ "en": "EN2", "nl": "NL1" })
    );

    // Shift+Enter popup commit (JSON MlText object) on Company name stores structured MlText, not stringified JSON.
    done(
        &mut shell,
        "props.set",
        json!({
            "row": "project/derived.company_name",
            "value": json!({ "en": "Builder EN2", "nl": "Bouwer NL2" }).to_string()
        }),
    );
    assert_eq!(
        project_row_json(&mut shell, "project/derived.company_name"),
        json!({ "en": "Builder EN2", "nl": "Bouwer NL2" })
    );

    // Shift+Enter popup commit on Notice and Clear action clearing all languages.
    done(
        &mut shell,
        "props.set",
        json!({
            "row": "project/[ew.company].notice",
            "value": json!({ "en": "EN3", "nl": "NL3" }).to_string()
        }),
    );
    if shell.property_grid().card().is_some() {
        done(&mut shell, "preview.apply", json!({}));
    }
    assert_eq!(
        project_row_json(&mut shell, "project/[ew.company].notice"),
        json!({ "en": "EN3", "nl": "NL3" })
    );
    done(
        &mut shell,
        "props.action",
        json!({ "row": "project/[ew.company].notice", "action": "clear" }),
    );
    if shell.property_grid().card().is_some() {
        done(&mut shell, "preview.apply", json!({}));
    }
    assert!(project_row_json(&mut shell, "project/[ew.company].notice").is_null());
}
