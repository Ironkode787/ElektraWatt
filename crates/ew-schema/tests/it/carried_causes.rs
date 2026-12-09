// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! No type of ours refuses inside its own `Deserialize` (or `Serialize`) with a message alone. A type that does is read
//! by serde's `custom` as the reader's words and told so to a person ("the reader says: …"): the error of such a type
//! is kept for the one place that asks (`ew_schema::refused_cause`), through the `refuse` of its crate or `raise`.
//!
//! The walk reads the sources of the crates that hold our value types and finds every use of serde's `custom` (a call,
//! a function passed on, an import): each is the carrier itself or a message about the reader's own protocol, listed
//! here with its reason. A new one fails the walk until the type keeps its error (or is listed with its reason), and so
//! does a derived `try_from` or `from`, whose error serde turns into a message where nobody can see it.

use std::path::{Path, PathBuf};

/// The crates that hold the value types the format and the window read: their `src` folders are walked.
const CRATES: [&str; 5] = ["ew-ids", "ew-mltext", "ew-rds", "ew-schema", "ew-units"];

/// Every call of serde's `custom` that is no type refusing with a message: the carriers (`refuse`, `raise`) and what the
/// reader says of its own protocol, each as often as it is called. (file below `crates/`, the call as written, why)
const OWNED: [(&str, &str, &str); 10] = [
    (
        "ew-ids/src/id.rs",
        "E::custom(self)",
        "the carrier `ParseIdError::refuse`",
    ),
    (
        "ew-mltext/src/error.rs",
        "E::custom(self)",
        "the carrier `TextError::refuse`",
    ),
    (
        "ew-rds/src/aspect.rs",
        "E::custom(self)",
        "the carrier `UnknownAspect::refuse`",
    ),
    (
        "ew-rds/src/error.rs",
        "E::custom(self)",
        "the carrier `RdsError::refuse`",
    ),
    (
        "ew-schema/src/error.rs",
        "E::custom(self)",
        "the carrier `ValueCause::refuse`",
    ),
    ("ew-schema/src/track.rs", "E::custom(&err)", "the carrier `raise`"),
    (
        "ew-schema/src/track.rs",
        "E::custom(&err)",
        "the carrier `raise_write`",
    ),
    (
        "ew-schema/src/track.rs",
        "de::Error::custom(\"value requested before its key\")",
        "the strict reader's own protocol: a map access asked for a value before its key, which no file can cause",
    ),
    (
        "ew-units/src/error.rs",
        "E::custom(self)",
        "the carrier `UnitsError::refuse`",
    ),
    (
        "ew-units/src/error.rs",
        "E::custom(self)",
        "the carrier `UnitsError::refuse_write`",
    ),
];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a source folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every use of `custom` on `line` other than a definition (`fn custom<T>`), as written from the path it is named by:
/// a call with its arguments (`E::custom(self)`, a bare `custom(…)`), a function passed on (`.map_err(E::custom)`) or
/// imported (`use …::custom`) by its path alone.
fn uses_of_custom(line: &str) -> Vec<String> {
    let in_path = |c: char| c.is_alphanumeric() || c == ':' || c == '_';
    let in_name = |c: char| c.is_alphanumeric() || c == '_';
    let mut uses = Vec::new();
    for (at, _) in line.match_indices("custom") {
        let after = at + "custom".len();
        let whole_word = !line[..at].ends_with(in_name) && !line[after..].starts_with(in_name);
        if !whole_word || line[..at].trim_end().ends_with("fn") {
            continue;
        }
        let start = line[..at].rfind(|c: char| !in_path(c)).map_or(0, |i| i + 1);
        let end = if line[after..].starts_with('(') {
            line[after..].find(')').map_or(line.len(), |i| after + i + 1)
        } else {
            after
        };
        uses.push(line[start..end].to_owned());
    }
    uses
}

/// The walk sees `custom` in every form it is written in, and not in its definition or in a longer name.
#[test]
fn the_walk_sees_custom_in_every_form() {
    for (line, uses) in [
        (
            "return Err(E::custom(\"a bare refusal\"));",
            vec!["E::custom(\"a bare refusal\")"],
        ),
        ("s.parse().map_err(E::custom)", vec!["E::custom"]),
        (
            "Err(serde::de::Error::custom(e))",
            vec!["serde::de::Error::custom(e)"],
        ),
        ("use serde::de::Error::custom;", vec!["serde::de::Error::custom"]),
        ("Err(custom(e))", vec!["custom(e)"]),
        ("v.map(D::Error::custom).collect()", vec!["D::Error::custom"]),
        ("fn custom<T: fmt::Display>(msg: T) -> TrackError {", vec![]),
        ("let customer = custom_rule(x);", vec![]),
    ] {
        assert_eq!(uses_of_custom(line), uses, "{line}");
    }
}

#[test]
fn every_call_of_custom_in_a_crate_with_our_types_is_a_carrier_or_the_readers_own() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found: Vec<(String, String)> = Vec::new();
    let mut derived: Vec<String> = Vec::new();
    for krate in CRATES {
        let src = root.join(krate).join("src");
        let mut files = Vec::new();
        sources(&src, &mut files);
        for file in files {
            let below = file
                .strip_prefix(&src)
                .expect("below src")
                .to_string_lossy()
                .replace('\\', "/");
            let name = format!("{krate}/src/{below}");
            let text = std::fs::read_to_string(&file).expect("a source file");
            for line in text.lines().map(str::trim).filter(|l| !l.starts_with("//")) {
                found.extend(uses_of_custom(line).into_iter().map(|call| (name.clone(), call)));
                if line.contains("try_from =") || line.contains("serde(from =") {
                    derived.push(format!("{name}: {line}"));
                }
            }
        }
    }
    assert!(
        derived.is_empty(),
        "a derived `try_from` or `from` makes serde turn the error of its conversion into a message: write the \
         `Deserialize` by hand and keep the error ({derived:?})"
    );
    let mut listed: Vec<(String, String)> = OWNED
        .iter()
        .map(|(file, call, _)| ((*file).to_owned(), (*call).to_owned()))
        .collect();
    found.sort();
    listed.sort();
    assert_eq!(
        found, listed,
        "a type of ours refuses with serde's `custom`, so that its error reaches a person as the reader's words: keep \
         the error (`refuse` of its crate, `raise` of `ew-schema`) or, if it is a message about the reader's own \
         protocol, list it in `OWNED` with its reason"
    );
}
