// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EW-IMP findings (doc 14 §2.5): the entries an importer recorded in the project's import runs, read back as
//! findings of their codes. How an entry and a live finding on the same records make one row is tested beside the
//! code, in `src/rules/imp.rs`.

use crate::common;

use common::{Fx, release_findings_of, us};
use ew_checks::Severity;
use serde_json::json;

const DEVICE: u128 = 0x301;
const LINEAGE: u128 = 0x900;
const LAST: u128 = 0x901;
const EARLIER: u128 = 0x902;

/// An import run `n` of the lineage with `entries`.
fn run(n: u128, entries: serde_json::Value) -> serde_json::Value {
    json!({
        "$k": "import_run", "id": us(n), "lineage": us(LINEAGE), "importer": "qet", "importer_version": "0.1.0",
        "source": {"name": "plant.qet", "sha256": format!("sha256:{}", "ab".repeat(32)), "size": 12,
                   "format": "qet-project"},
        "mode": "lenient", "entries": entries,
    })
}

/// Each entry of a lineage's last run is one finding of its code at its severity, its subject the entry's place (its
/// folio and cell, else its file); EW-IMP-103 on a device whose tag is still frozen carries the fix that unfreezes
/// it. An earlier run of the lineage is not read.
#[test]
fn the_entries_of_a_lineage_s_last_run_are_findings_of_their_codes() {
    let mut fx = Fx::base();
    fx.device(DEVICE, "K", Some(1));
    fx.rec_mut(&us(DEVICE))["tag"]["frozen"] = json!({"text": "K1", "sign": "hidden"});
    fx.push(json!({
        "$k": "import_lineage", "id": us(LINEAGE), "importer": "qet", "source_name": "plant",
        "anchor": {"fixed": "plant"}, "namespace": us(0xF000), "last_run": us(LAST),
    }));
    fx.push(run(
        LAST,
        json!([
            {"code": "EW-IMP-103", "severity": "error", "message": "label kept as a frozen tag",
             "location": {"file": "plant.qet", "folio": "101", "cell": "B2"},
             "targets": [{"kind": "device", "id": us(DEVICE)}]},
            {"code": "EW-IMP-006", "severity": "warning", "message": "font substituted",
             "location": {"file": "plant.qet"}},
        ]),
    ));
    fx.push(run(
        EARLIER,
        json!([{"code": "EW-IMP-006", "severity": "info", "message": "font substituted"}]),
    ));
    let m = fx.build();
    let kept = release_findings_of(&m, "EW-IMP-103");
    assert_eq!(kept.len(), 1, "{kept:#?}");
    assert_eq!(
        (kept[0].severity, kept[0].subject_english().as_str()),
        (Severity::Error, "folio 101, B2")
    );
    assert_eq!(
        kept[0].fix.as_ref().map(|f| f.label.to_string()).as_deref(),
        Some("Unfreeze the tag")
    );
    let font = release_findings_of(&m, "EW-IMP-006");
    assert_eq!(font.len(), 1, "the last run only: {font:#?}");
    assert_eq!(
        (font[0].severity, font[0].subject_english().as_str()),
        (Severity::Warning, "plant.qet")
    );
}

/// An entry stores what it says as a message kind with its arguments, and its finding reads in the language asked
/// for, a value of the source as it is; an entry an older build stored as a sentence shows that sentence as it was
/// stored, in either language.
#[test]
fn an_entry_is_worded_by_its_kind_and_an_older_one_shows_its_sentence() {
    let mut fx = Fx::base();
    fx.push(json!({
        "$k": "import_lineage", "id": us(LINEAGE), "importer": "qet", "source_name": "plant",
        "anchor": {"fixed": "plant"}, "namespace": us(0xF000), "last_run": us(LAST),
    }));
    fx.push(run(
        LAST,
        json!([
            {"code": "EW-IMP-004", "severity": "info", "kind": "qet-element-unsupported",
             "args": {"name": "wibble"}, "location": {"file": "plant.qet"}},
            {"code": "EW-IMP-006", "severity": "warning", "message": "font substituted",
             "location": {"file": "plant.qet"}},
            {"code": "EW-IMP-008", "severity": "warning", "kind": "tables-colour-foreign",
             "args": {"column": "colour", "alias": "BR", "code": "BN"}, "location": {"file": "conductors.csv"},
             "fix": {"kind": "tables-fix-use-colours", "args": {"codes": "BN"}, "command": "fields.set",
                     "params": {}}},
            {"code": "EW-IMP-007", "severity": "info", "message": "kept as foreign text",
             "location": {"file": "plant.qet"},
             "fix": {"label": "use BN", "command": "fields.set", "params": {}}},
        ]),
    ));
    let m = fx.build();
    let said = |code: &str, lang: &str| {
        let found = release_findings_of(&m, code);
        ew_checks::messages::render(&found[0], lang)
    };
    assert_eq!(
        said("EW-IMP-004", "en-GB"),
        "unsupported element <wibble> dropped"
    );
    assert_eq!(
        said("EW-IMP-004", "nl-NL"),
        "niet-ondersteund element <wibble> weggelaten"
    );
    for lang in ["en-GB", "nl-NL"] {
        assert_eq!(said("EW-IMP-006", lang), "font substituted", "{lang}");
    }
    // The label of a quick fix is a kind too; an older run's label shows as it was stored.
    let label = |code: &str, lang: &str| {
        let found = release_findings_of(&m, code);
        ew_checks::messages::fix_label(found[0].fix.as_ref().expect("a quick fix"), lang)
    };
    assert_eq!(label("EW-IMP-008", "en-GB"), "use BN");
    assert_eq!(label("EW-IMP-008", "nl-NL"), "gebruik BN");
    for lang in ["en-GB", "nl-NL"] {
        assert_eq!(label("EW-IMP-007", lang), "use BN", "{lang}");
    }
}
