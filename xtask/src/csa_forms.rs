// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The cross-section rule of `cargo xtask rules` (doc 08 §4.6): a rule compares a wire's size by its area,
//! `Csa::area_mm2`, in whatever unit it was given, so that a size in AWG or kcmil is never passed by. In the non-test
//! source of every package but `ew-schema` (which declares the forms and their area), a line that takes a size apart
//! by its form, `Csa::Mm2(…)`, `Csa::Awg(…)` or `Csa::Kcmil(…)` in a pattern, is a finding, unless a comment
//! `// csa-form: <why>` stands on its line, in the comment lines directly above it or above the `match` whose arm it
//! is: why that place reads the form as
//! written (a size printed as it was given, a form's own check). Making a size, `Csa::Mm2(d)` in an expression, is
//! no finding.
//!
//! The rule is lexical. An occurrence is in a pattern when it stands on a line that starts a `let`, `if let`,
//! `while let` or `&& let`, inside `matches!(`, or when the text after it, on its line or a few lines below, reaches an
//! arm's `=>`, a struct pattern's `..` or a destructuring `} =` before a statement's `;` (a field of a struct pattern
//! on its own line). It errs towards naming: a size made in an arm's body before the next arm's `=>` is named too, and
//! takes a reason or a rewrite.

/// The forms of a cross-section, as a pattern names them.
const FORMS: [&str; 3] = ["Csa::Mm2(", "Csa::Awg(", "Csa::Kcmil("];

/// The package that declares the forms and reads them for their area.
const DECLARES: &str = "ew-schema";

/// How many lines up an arm's `match` is looked for, whose reason covers its arms.
const MATCH_REACH: usize = 8;

/// Whether the occurrence at byte `at` of `lines[i]` stands in a pattern (module documentation).
fn in_pattern(lines: &[&str], i: usize, at: usize) -> bool {
    let line = lines[i];
    // An arm's body on the arm's line is an expression.
    if line[..at].contains("=>") {
        return false;
    }
    let trimmed = line.trim_start();
    if ["let ", "if let ", "} else if let ", "while let ", "&& let "]
        .iter()
        .any(|p| trimmed.starts_with(p))
    {
        // Left of the binding's `=` is its pattern, right of it the value.
        return line.find(" = ").is_none_or(|eq| at < eq);
    }
    line[..at].contains("matches!(") || ends_as_pattern(lines, i, at)
}

/// Whether the text after the occurrence, on its line and the [`MATCH_REACH`] lines below, reaches the end of a
/// pattern (an arm's `=>`, a struct pattern's `..`, a destructuring `} =` or `) =`) before the `;` of a statement: a
/// field of a struct pattern stands on its own line.
fn ends_as_pattern(lines: &[&str], i: usize, at: usize) -> bool {
    let rest = std::iter::once(&lines[i][at..]).chain(lines.iter().skip(i + 1).take(MATCH_REACH).copied());
    for text in rest {
        let code = text.split("//").next().unwrap_or_default();
        let pattern = ["=>", "..", "} =", ") ="]
            .iter()
            .filter_map(|m| code.find(m))
            .min();
        match (pattern, code.find(';')) {
            (Some(p), Some(s)) => return p < s,
            (Some(_), None) => return true,
            (None, Some(_)) => return false,
            (None, None) => {}
        }
    }
    false
}

/// The violations among `files` (path and bytes): each line of non-test package source outside [`DECLARES`] that takes
/// a cross-section apart by its form without a `// csa-form:` reason, by file and line.
pub(crate) fn check(files: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut out = Vec::new();
    for (path, bytes) in files {
        let Some(owner) = crate::reexports::owner(path) else {
            continue;
        };
        if owner == DECLARES {
            continue;
        }
        let text = String::from_utf8_lossy(bytes);
        let lines: Vec<&str> = text.lines().collect();
        let tests = crate::reexports::test_modules(&lines);
        for (i, line) in lines.iter().enumerate() {
            if tests.contains(&i) || line.trim_start().starts_with("//") {
                continue;
            }
            let Some(form) = FORMS
                .iter()
                .find(|f| line.match_indices(*f).any(|(at, _)| in_pattern(&lines, i, at)))
            else {
                continue;
            };
            // The reason stands on the line, above it, or above the `match` whose arm the line is (a few lines up).
            let reason_above = |end: usize| {
                lines[..end]
                    .iter()
                    .rev()
                    .take_while(|l| l.trim_start().starts_with("//"))
                    .any(|l| l.contains("// csa-form:"))
            };
            let head = (i.saturating_sub(MATCH_REACH)..i)
                .rev()
                .find(|j| lines[*j].contains("match ") && lines[*j].trim_end().ends_with('{'));
            if line.contains("// csa-form:") || reason_above(i) || head.is_some_and(reason_above) {
                continue;
            }
            out.push(format!(
                "{path}:{}: `{}…)` takes a cross-section apart by its form: compare it by `Csa::area_mm2`, so that a \
                 size in AWG or kcmil is read too, or say why this place reads the form as written in a \
                 `// csa-form:` comment above it (doc 08 §4.6)",
                i + 1,
                form.trim_end_matches('(')
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::check;

    /// A form taken apart in a pattern is named: a match arm, a `let`, `matches!`, a struct pattern on one line or a
    /// field of one on its own; not a size made in an expression or an arm's body, a line under a `// csa-form:`
    /// reason, the declaring package, a test file or module.
    #[test]
    fn a_size_taken_apart_by_its_form_is_named() {
        let file = |path: &str, text: &str| (path.to_owned(), text.as_bytes().to_vec());
        let files = vec![
            file(
                "crates/ew-a/src/lib.rs",
                "    Some(Csa::Mm2(d)) => Some(*d),\nlet Some(ew_schema::Csa::Mm2(s)) = c else {\n\
                 let made = Csa::Mm2(Dec3(1_500));\n    value: Csa::Mm2(csa), ..\n\
                 matches!(c, Csa::Awg(_))\n    _ => Some(Csa::Mm2(x)),\n\
                 // csa-form: printed as given\n    Csa::Kcmil(d) => format!(\"{d} kcmil\"),\n\
                 \x20   Some(Prov {\n        value: Csa::Mm2(size),\n        ..\n    }) => Some(*size),\n\
                 let p = Prov {\n    value: Csa::Mm2(d),\n    source,\n};\n\
                 #[cfg(test)]\nmod tests {\n    let Some(Csa::Mm2(t)) = c else { return };\n}\n",
            ),
            file("crates/ew-schema/src/value.rs", "    Csa::Mm2(d) => Some(*d),\n"),
            file(
                "crates/ew-a/tests/it.rs",
                "let Some(Csa::Mm2(t)) = c else { return };\n",
            ),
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
                "crates/ew-a/src/lib.rs:4",
                "crates/ew-a/src/lib.rs:5",
                "crates/ew-a/src/lib.rs:10",
            ]
        );
    }
}
