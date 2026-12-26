// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The text styles a project prints with: the program's own, the project's over them (ADR-0032). That the member is
//! read, kept and refused is `typed_members`.

use ew_schema::{ProjectSettings, TextWeight, effective_text_styles};
use ew_units::Nm;

#[test]
fn a_project_s_styles_stand_over_the_program_s() {
    let none = effective_text_styles(&ProjectSettings::default());
    assert_eq!(none.len(), ew_schema::BUILTIN_TEXT_STYLES.len());

    let settings: ProjectSettings = serde_json::from_str(
        r#"{"text_styles":{"marker":{"size":1852083,"weight":"black"},"note.big":{"size":6000000,"weight":"bold"}}}"#,
    )
    .unwrap();
    let rows = effective_text_styles(&settings);
    let get = |k: &str| rows.iter().find(|r| r.key.as_str() == k).unwrap();
    assert_eq!(get("marker").em, Nm(1_852_083));
    assert_eq!(
        get("marker").weight,
        TextWeight::Regular,
        "an unknown weight reads as absent"
    );
    assert_eq!(get("note.big").weight, TextWeight::Bold);
}
