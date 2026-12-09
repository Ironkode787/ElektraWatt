// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The mint rule of `cargo xtask rules` (doc 16 §3.11, "The new records' IDs"): a new ID on a path a session takes
//! comes from the session's one source of new IDs, so that a session record's tape holds it and a replay makes it
//! again. In the non-test source of every package but those of [`GENERATORS`], a free-standing mint or the system's
//! source ([`MINTS`]) is a finding, unless a comment `// mint: <why>` stands on its line or in the comment lines
//! directly above it: why the ID is no session's (a temporary file's name, a lock's, a tool beside any session).
//!
//! The rule is lexical: clippy's `disallowed-methods` would resolve the paths, but the reader crates opt out of that
//! lint wholesale (`raw_read.rs`), and the commands, which mint the most, run in one of them.

/// The packages that make new IDs from the system by design: the one generator and the tests' seeded one.
const GENERATORS: [&str; 2] = ["ew-ids", "ew-testids"];

/// What makes a new ID beside a session's source, by its name, called or passed as a function (`.map(Id::new_v7)`); a
/// longer name before one it holds (`try_new_v7` holds `new_v7`).
const MINTS: [&str; 5] = ["try_new_v7", "new_v7", "now_v7", "new_v4", "SystemSource"];

/// The violations among `files` (path and bytes): each line of non-test package source that makes a new ID beside a
/// session's source without a `// mint:` reason, by file and line.
pub(crate) fn check(files: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut out = Vec::new();
    for (path, bytes) in files {
        let Some(owner) = crate::reexports::owner(path) else {
            continue;
        };
        if GENERATORS.contains(&owner) {
            continue;
        }
        let text = String::from_utf8_lossy(bytes);
        let lines: Vec<&str> = text.lines().collect();
        let tests = crate::reexports::test_modules(&lines);
        for (i, line) in lines.iter().enumerate() {
            if tests.contains(&i) || line.trim_start().starts_with("//") {
                continue;
            }
            let Some(mint) = MINTS.iter().find(|m| line.contains(*m)) else {
                continue;
            };
            let comments = lines[..i]
                .iter()
                .rev()
                .take_while(|l| l.trim_start().starts_with("//"));
            if line.contains("// mint:") || comments.into_iter().any(|l| l.contains("// mint:")) {
                continue;
            }
            out.push(format!(
                "{path}:{}: `{}` makes a new ID beside the session's source: mint through it (`Session::ids`, \
                 `TxBuilder::mint`) so that a session record holds the ID, or say why it is no session's in a `// mint:` \
                 comment above it (doc 16 §3.11)",
                i + 1,
                mint
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::check;

    /// A mint beside a session's source is named, called or passed as a function; not in a generator's package, a
    /// test file or module, a comment, or under a `// mint:` reason on its line or in the comment lines above it.
    #[test]
    fn a_mint_without_its_reason_is_named() {
        let file = |path: &str, text: &str| (path.to_owned(), text.as_bytes().to_vec());
        let files = vec![
            file(
                "crates/ew-a/src/lib.rs",
                "let a = Id::<()>::new_v7();\nlet b = Id::try_new_v7()?;\n/// SystemSource in a doc\n\
                 // mint: a lock's name,\n// not a record's\nlet c = Id::new_v7();\n\
                 let d = SystemSource; // mint: a read-only transaction\nlet e = ew_ids::SystemSource;\n\
                 #[cfg(test)]\nmod tests {\n    let f = Id::new_v7();\n}\nlet g = Uuid::new_v4();\n\
                 let k = names.map(Id::<()>::new_v7);\n",
            ),
            file(
                "crates/ew-ids/src/v7.rs",
                "let h = V7Generator::new(SystemSource);\n",
            ),
            file("crates/ew-a/tests/it.rs", "let i = Id::new_v7();\n"),
        ];
        let found: Vec<String> = check(&files)
            .iter()
            .map(|v| v.split(": ").next().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(
            found,
            [
                "crates/ew-a/src/lib.rs:1",
                "crates/ew-a/src/lib.rs:2",
                "crates/ew-a/src/lib.rs:8",
                "crates/ew-a/src/lib.rs:13",
                "crates/ew-a/src/lib.rs:14"
            ]
        );
    }
}
