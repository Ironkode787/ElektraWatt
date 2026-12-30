// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The revision label format (doc 15 §5.2, FR-REV-002): the three forms' order and next label,
//! and the `revision_label` project setting (absent means `v_major_minor`).

use ew_schema::{LabelFormat, ProjectSettings, Revision};
use proptest::prelude::*;
use serde_json::{Value, json};

fn next(format: &LabelFormat, label: &str) -> Option<String> {
    format.next(label).map(|l| l.as_str().to_owned())
}

/// After V2.0 is V3.0, after 02 is 03, after H is J (I and O are skipped), with the carries of each form.
#[test]
fn the_next_label_bumps_the_major_part() {
    let v = LabelFormat::VMajorMinor;
    assert_eq!(next(&v, "V2.0").as_deref(), Some("V3.0"));
    assert_eq!(next(&v, "V2.3").as_deref(), Some("V3.0"));
    assert_eq!(next(&v, "V9.0").as_deref(), Some("V10.0"));
    let n = LabelFormat::TwoDigit;
    assert_eq!(next(&n, "02").as_deref(), Some("03"));
    assert_eq!(next(&n, "09").as_deref(), Some("10"));
    assert_eq!(next(&n, "99").as_deref(), Some("100"));
    let a = LabelFormat::Letter;
    assert_eq!(next(&a, "H").as_deref(), Some("J"));
    assert_eq!(next(&a, "N").as_deref(), Some("P"));
    assert_eq!(next(&a, "Z").as_deref(), Some("AA"));
    assert_eq!(next(&a, "AZ").as_deref(), Some("BA"));
    assert_eq!(next(&a, "ZZ").as_deref(), Some("AAA"));
}

/// Labels outside the format have no order and no next label: "2" under `V{major}.{minor}` (doc 15 §5.2), leading
/// zeros, a lower-case letter, I and O, a one-digit number under `{nn}`.
#[test]
fn labels_out_of_the_format_have_no_order() {
    for (format, label) in [
        (LabelFormat::VMajorMinor, "2"),
        (LabelFormat::VMajorMinor, "V2"),
        (LabelFormat::VMajorMinor, "v2.0"),
        (LabelFormat::VMajorMinor, "V02.0"),
        (LabelFormat::VMajorMinor, "V2.00"),
        (LabelFormat::VMajorMinor, "V2.0.1"),
        (LabelFormat::VMajorMinor, "V.0"),
        (LabelFormat::TwoDigit, "2"),
        (LabelFormat::TwoDigit, "002"),
        (LabelFormat::TwoDigit, "0x"),
        (LabelFormat::Letter, ""),
        (LabelFormat::Letter, "I"),
        (LabelFormat::Letter, "O"),
        (LabelFormat::Letter, "a"),
        (LabelFormat::Letter, "A1"),
        (LabelFormat::Unknown(json!("roman")), "IV"),
    ] {
        assert!(format.order_key(label).is_none(), "{format:?} ordered {label:?}");
        assert!(
            format.next(label).is_none(),
            "{format:?} proposed after {label:?}"
        );
    }
}

/// The natural order of each form: numeric parts compare as numbers, and longer letter labels follow shorter ones.
#[test]
fn the_order_is_natural_within_the_format() {
    let key = |f: &LabelFormat, l: &str| f.order_key(l).expect(l);
    let v = LabelFormat::VMajorMinor;
    assert!(key(&v, "V2.0") < key(&v, "V2.1"));
    assert!(key(&v, "V2.9") < key(&v, "V10.0"));
    let n = LabelFormat::TwoDigit;
    assert!(key(&n, "09") < key(&n, "10"));
    assert!(key(&n, "99") < key(&n, "100"));
    let a = LabelFormat::Letter;
    assert!(key(&a, "H") < key(&a, "J"));
    assert!(key(&a, "Z") < key(&a, "AA"));
}

/// The next label after a set of labels: after the greatest label in the format, labels out of it passed over; the
/// first label when none is in the format; nothing for a format of a newer build.
#[test]
fn the_next_label_after_existing_labels() {
    let after = |f: &LabelFormat, labels: &[&str]| {
        f.next_after(labels.iter().copied())
            .map(|l| l.as_str().to_owned())
    };
    let v = LabelFormat::VMajorMinor;
    assert_eq!(after(&v, &["V1.0", "V2.0", "2", "V1.5"]).as_deref(), Some("V3.0"));
    assert_eq!(after(&v, &["V10.0", "V9.0"]).as_deref(), Some("V11.0"));
    assert_eq!(after(&v, &[]).as_deref(), Some("V1.0"));
    assert_eq!(after(&v, &["Rev 7"]).as_deref(), Some("V1.0"));
    assert_eq!(after(&LabelFormat::TwoDigit, &[]).as_deref(), Some("01"));
    assert_eq!(after(&LabelFormat::Letter, &["Y", "Z"]).as_deref(), Some("AA"));
    assert_eq!(after(&LabelFormat::Unknown(json!("roman")), &["V1.0"]), None);
}

/// Table test of `LabelFormat::order_revisions` and `LabelFormat::next_after` across all three formats:
/// only labels of the form, "Draft" first and then the first formatted label, a free label between two of
/// the form, two free labels, and a free label last.
#[test]
fn order_revisions_and_next_after_table() {
    let rev = |n: u128, label: &str, date: Option<&str>| -> Revision {
        let mut obj = json!({
            "id": ew_ids::Uuid::from_u128(n).hyphenated().to_string(),
            "label": label,
            "state": "released",
        });
        if let Some(d) = date {
            obj["date"] = json!(d);
        }
        serde_json::from_value(obj).unwrap()
    };
    struct Case {
        format: LabelFormat,
        name: &'static str,
        input: &'static [(u128, &'static str, Option<&'static str>)],
        expected_order: &'static [&'static str],
        expected_next: &'static str,
    }
    let case = |format, name, input, expected_order, expected_next| Case {
        format,
        name,
        input,
        expected_order,
        expected_next,
    };
    let cases = [
        // VMajorMinor
        case(
            LabelFormat::VMajorMinor,
            "v: only labels of the form",
            &[(1, "V10.0", None), (2, "V2.0", None), (3, "V1.0", None)],
            &["V1.0", "V2.0", "V10.0"],
            "V11.0",
        ),
        case(
            LabelFormat::VMajorMinor,
            "v: Draft first then V1.0",
            &[(1, "Draft", Some("2026-01-01")), (2, "V1.0", Some("2026-01-02"))],
            &["Draft", "V1.0"],
            "V2.0",
        ),
        case(
            LabelFormat::VMajorMinor,
            "v: free label between two of the form",
            &[
                (1, "V1.0", Some("2026-01-01")),
                (2, "Interim", Some("2026-01-02")),
                (3, "V2.0", Some("2026-01-03")),
            ],
            &["V1.0", "Interim", "V2.0"],
            "V3.0",
        ),
        case(
            LabelFormat::VMajorMinor,
            "v: two free labels",
            &[
                (1, "Review", Some("2026-01-01")),
                (2, "Draft", Some("2026-01-02")),
            ],
            &["Review", "Draft"],
            "V1.0",
        ),
        case(
            LabelFormat::VMajorMinor,
            "v: free label last",
            &[
                (1, "V1.0", Some("2026-01-01")),
                (2, "V2.0", Some("2026-01-02")),
                (3, "Draft", Some("2026-01-03")),
            ],
            &["V1.0", "V2.0", "Draft"],
            "V3.0",
        ),
        // TwoDigit
        case(
            LabelFormat::TwoDigit,
            "nn: only labels of the form",
            &[(1, "10", None), (2, "02", None), (3, "01", None)],
            &["01", "02", "10"],
            "11",
        ),
        case(
            LabelFormat::TwoDigit,
            "nn: Draft first then 01",
            &[(1, "Draft", Some("2026-01-01")), (2, "01", Some("2026-01-02"))],
            &["Draft", "01"],
            "02",
        ),
        case(
            LabelFormat::TwoDigit,
            "nn: free label between two of the form",
            &[
                (1, "01", Some("2026-01-01")),
                (2, "Interim", Some("2026-01-02")),
                (3, "02", Some("2026-01-03")),
            ],
            &["01", "Interim", "02"],
            "03",
        ),
        case(
            LabelFormat::TwoDigit,
            "nn: two free labels",
            &[
                (1, "Review", Some("2026-01-01")),
                (2, "Draft", Some("2026-01-02")),
            ],
            &["Review", "Draft"],
            "01",
        ),
        case(
            LabelFormat::TwoDigit,
            "nn: free label last",
            &[
                (1, "01", Some("2026-01-01")),
                (2, "02", Some("2026-01-02")),
                (3, "Draft", Some("2026-01-03")),
            ],
            &["01", "02", "Draft"],
            "03",
        ),
        // Letter
        case(
            LabelFormat::Letter,
            "letter: only labels of the form",
            &[(1, "AA", None), (2, "Z", None), (3, "Y", None)],
            &["Y", "Z", "AA"],
            "AB",
        ),
        case(
            LabelFormat::Letter,
            "letter: Draft first then A",
            &[(1, "Draft", Some("2026-01-01")), (2, "A", Some("2026-01-02"))],
            &["Draft", "A"],
            "B",
        ),
        case(
            LabelFormat::Letter,
            "letter: free label between two of the form",
            &[
                (1, "A", Some("2026-01-01")),
                (2, "Interim", Some("2026-01-02")),
                (3, "B", Some("2026-01-03")),
            ],
            &["A", "Interim", "B"],
            "C",
        ),
        case(
            LabelFormat::Letter,
            "letter: two free labels",
            &[
                (1, "Review", Some("2026-01-01")),
                (2, "Draft", Some("2026-01-02")),
            ],
            &["Review", "Draft"],
            "A",
        ),
        case(
            LabelFormat::Letter,
            "letter: free label last",
            &[
                (1, "A", Some("2026-01-01")),
                (2, "B", Some("2026-01-02")),
                (3, "Draft", Some("2026-01-03")),
            ],
            &["A", "B", "Draft"],
            "C",
        ),
    ];
    for c in &cases {
        let revs: Vec<Revision> = c.input.iter().map(|(n, l, d)| rev(*n, l, *d)).collect();
        let ordered: Vec<&str> = c
            .format
            .order_revisions(revs.iter())
            .into_iter()
            .map(|r| r.label.as_str())
            .collect();
        assert_eq!(ordered, c.expected_order, "order_revisions failed for {}", c.name);
        let next = c
            .format
            .next_after(revs.iter().map(|r| r.label.as_str()))
            .map(|l| l.as_str().to_owned());
        assert_eq!(
            next.as_deref(),
            Some(c.expected_next),
            "next_after failed for {}",
            c.name
        );
    }
    // Single "Draft" alone proposes each format's first label.
    for (format, first) in [
        (LabelFormat::VMajorMinor, "V1.0"),
        (LabelFormat::TwoDigit, "01"),
        (LabelFormat::Letter, "A"),
    ] {
        assert_eq!(
            format
                .next_after(["Draft"])
                .as_ref()
                .map(ew_mltext::Ident::as_str),
            Some(first)
        );
    }
}

/// Review cases for `LabelFormat::order_revisions`: imported dated/undated free labels with hash IDs,
/// mixed formatted and free labels made in order, and Save As where generation resets.
#[test]
fn order_revisions_review_cases() {
    let hash_id = |seed: &str| {
        ew_ids::Uuid::new_v5(&ew_ids::Uuid::NAMESPACE_OID, seed.as_bytes())
            .hyphenated()
            .to_string()
    };
    let rev = |seed: &str,
               label: &str,
               date: Option<&str>,
               released_on: Option<&str>,
               generation: Option<u64>,
               state: &str|
     -> Revision {
        let mut obj = json!({
            "id": hash_id(seed),
            "label": label,
            "state": state,
        });
        if let Some(d) = date {
            obj["date"] = json!(d);
        }
        if released_on.is_some() || generation.is_some() {
            let mut rel = json!({});
            if let Some(d) = released_on {
                rel["released_on"] = json!(d);
            }
            if let Some(g) = generation {
                rel["generation"] = json!(g);
            }
            obj["release"] = rel;
        }
        serde_json::from_value(obj).unwrap()
    };
    let v = LabelFormat::VMajorMinor;
    let labels = |revs: &[Revision]| -> Vec<String> {
        v.order_revisions(revs.iter())
            .into_iter()
            .map(|r| r.label.as_str().to_owned())
            .collect()
    };

    // 1. Imported A, B, C, D with dates under default V format (hash IDs out of order, no release record).
    let abcd_dated = vec![
        rev("imp-A", "A", Some("2025-01-10"), None, None, "released"),
        rev("imp-B", "B", Some("2025-02-10"), None, None, "released"),
        rev("imp-C", "C", Some("2025-03-10"), None, None, "released"),
        rev("imp-D", "D", Some("2025-04-10"), None, None, "released"),
    ];
    assert_eq!(labels(&abcd_dated), ["A", "B", "C", "D"]);

    // 2. Imported "1" to "4" with dates and without dates.
    let one_to_four_dated = vec![
        rev("imp-1", "1", Some("2025-01-01"), None, None, "released"),
        rev("imp-2", "2", Some("2025-02-01"), None, None, "released"),
        rev("imp-3", "3", Some("2025-03-01"), None, None, "released"),
        rev("imp-4", "4", Some("2025-04-01"), None, None, "released"),
    ];
    assert_eq!(labels(&one_to_four_dated), ["1", "2", "3", "4"]);
    let one_to_four_undated = vec![
        rev("imp-4", "4", None, None, None, "released"),
        rev("imp-1", "1", None, None, None, "released"),
        rev("imp-3", "3", None, None, None, "released"),
        rev("imp-2", "2", None, None, None, "released"),
    ];
    assert_eq!(labels(&one_to_four_undated), ["1", "2", "3", "4"]);

    // 3. "Draft, V1.0, As built, V2.0" made in that order (hash IDs out of order).
    let mixed = vec![
        rev("m-draft", "Draft", Some("2025-01-01"), None, None, "released"),
        rev("m-v1", "V1.0", Some("2025-02-01"), None, None, "released"),
        rev(
            "m-asbuilt",
            "As built",
            Some("2025-03-01"),
            None,
            None,
            "released",
        ),
        rev("m-v2", "V2.0", Some("2025-04-01"), None, None, "released"),
    ];
    assert_eq!(labels(&mixed), ["Draft", "V1.0", "As built", "V2.0"]);

    // 4. Import without dates (natural label order decides, not hash IDs).
    let abcd_undated = vec![
        rev("imp-C", "C", None, None, None, "released"),
        rev("imp-A", "A", None, None, None, "released"),
        rev("imp-D", "D", None, None, None, "released"),
        rev("imp-B", "B", None, None, None, "released"),
    ];
    assert_eq!(labels(&abcd_undated), ["A", "B", "C", "D"]);

    // 5. Save As resets generation: V1.0 released at generation 7, Save As, then "As built" released at generation 3.
    let save_as = vec![
        rev(
            "sa-v1",
            "V1.0",
            Some("2026-03-01"),
            Some("2026-03-01"),
            Some(7),
            "released",
        ),
        rev(
            "sa-asbuilt",
            "As built",
            Some("2026-03-02"),
            Some("2026-03-02"),
            Some(3),
            "released",
        ),
    ];
    assert_eq!(labels(&save_as), ["V1.0", "As built"]);

    // 6. Released on one day: the generation says which came last, a free label or one in the format.
    let made = |label, generation| {
        let day = Some("2026-03-01");
        rev(label, label, day, day, Some(generation), "released")
    };
    let one_day = vec![made("As built", 5), made("V1.0", 3), made("Draft", 1)];
    assert_eq!(labels(&one_day), ["Draft", "V1.0", "As built"]);
    // Save As in between: two labels in the format keep the format's order.
    assert_eq!(labels(&[made("V2.0", 3), made("V1.0", 7)]), ["V1.0", "V2.0"]);

    // 7. A historic revision without a date is the newest of the historic ones (as 0.5.5 printed it), and comes
    // before every revision released here.
    let undated = vec![
        rev("u-3", "V3.0", None, None, None, "released"),
        rev("u-1", "V1.0", Some("2025-01-01"), None, None, "released"),
        rev("u-2", "V2.0", Some("2025-02-01"), None, None, "released"),
        rev(
            "u-4",
            "V4.0",
            Some("2026-03-01"),
            Some("2026-03-01"),
            Some(3),
            "released",
        ),
    ];
    assert_eq!(labels(&undated), ["V1.0", "V2.0", "V3.0", "V4.0"]);
}

/// The setting: absent means `v_major_minor`, so a project without it (Golden A) reads as before; the three forms
/// round-trip; a form of a newer build is kept verbatim.
#[test]
fn the_label_format_setting_round_trips() {
    let empty: ProjectSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(empty.revision_label, None);
    assert_eq!(empty.revision_label_format(), LabelFormat::VMajorMinor);
    assert_eq!(serde_json::to_string(&empty).unwrap(), "{}");
    for (text, format) in [
        ("v_major_minor", LabelFormat::VMajorMinor),
        ("two_digit", LabelFormat::TwoDigit),
        ("letter", LabelFormat::Letter),
        ("roman", LabelFormat::Unknown(Value::String("roman".into()))),
    ] {
        let line = format!(r#"{{"revision_label":"{text}"}}"#);
        let settings: ProjectSettings = serde_json::from_str(&line).unwrap();
        assert_eq!(settings.revision_label_format(), format);
        assert_eq!(serde_json::to_string(&settings).unwrap(), line);
    }
}

/// The `n`-th label of a form, built independently of the reader: `V{n}.0`, `{n:02}`, and the letters without I and
/// O counted like spreadsheet columns.
fn nth(format: &LabelFormat, n: u64) -> String {
    match format {
        LabelFormat::VMajorMinor => format!("V{n}.0"),
        LabelFormat::TwoDigit => format!("{n:02}"),
        _ => {
            let letters: Vec<char> = ('A'..='Z').filter(|c| *c != 'I' && *c != 'O').collect();
            let mut out = String::new();
            let mut rest = n;
            while rest > 0 {
                out.insert(0, letters[usize::try_from((rest - 1) % 24).unwrap()]);
                rest = (rest - 1) / 24;
            }
            out
        }
    }
}

fn formats() -> impl Strategy<Value = LabelFormat> {
    prop_oneof![
        Just(LabelFormat::VMajorMinor),
        Just(LabelFormat::TwoDigit),
        Just(LabelFormat::Letter),
    ]
}

proptest! {
    /// The proposal is the next label of the form and always follows its predecessor in the format's order.
    #[test]
    fn the_proposal_is_the_successor(format in formats(), n in 1u64..1_000_000) {
        let label = nth(&format, n);
        let proposed = next(&format, &label).expect("a proposal");
        prop_assert_eq!(&proposed, &nth(&format, n + 1));
        prop_assert!(format.order_key(&proposed) > format.order_key(&label));
    }

    /// Order keys agree with the numbers the labels count, so sorting by key sorts labels naturally.
    #[test]
    fn order_keys_follow_the_count(format in formats(), a in 1u64..100_000, b in 1u64..100_000) {
        let (ka, kb) = (format.order_key(&nth(&format, a)), format.order_key(&nth(&format, b)));
        prop_assert_eq!(ka.cmp(&kb), a.cmp(&b));
    }
}
