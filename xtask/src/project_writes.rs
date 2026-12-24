// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The project-writes rule of `cargo xtask rules` (doc 16 §4.9.3): only the module of the ways out ([`HOME`]) puts a
//! project into the shell or takes it out, and its functions take the word of `leave_project`, so no way out closes a
//! project without asking about what is not saved. In the shell's other non-test source a write of a field `project`
//! ([`WRITES`], or `take`, `replace` and `swap` of `std::mem` on it) is a finding.
//!
//! The rule is lexical: a write through a `&mut Option<Project>` handed on is not seen.

/// The shell's source, and the one file of it that writes the project.
const SHELL: &str = "crates/ew-viewmodel/src/shell";
const HOME: &str = "crates/ew-viewmodel/src/shell/leave.rs";

/// What writes the field, after the value it is a field of.
const WRITES: [&str; 5] = [
    ".project = ",
    ".project.take(",
    ".project.replace(",
    ".project.insert(",
    ".project.get_or_insert",
];

/// The violations among `files` (path and bytes), each by its file and line.
pub(crate) fn check(files: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut out = Vec::new();
    for (path, bytes) in files {
        if !path.starts_with(SHELL) || path == HOME {
            continue;
        }
        let text = String::from_utf8_lossy(bytes);
        let lines: Vec<&str> = text.lines().collect();
        let tests = crate::reexports::test_modules(&lines);
        for (i, line) in lines.iter().enumerate() {
            if tests.contains(&i) || line.trim_start().starts_with("//") {
                continue;
            }
            let moved = ["take(&mut ", "replace(&mut ", "swap(&mut "].iter().any(|call| {
                line.split(call).skip(1).any(|rest| {
                    let field = rest.split([',', ')']).next().unwrap_or_default();
                    field.trim_end().ends_with(".project")
                })
            });
            if moved || WRITES.iter().any(|w| line.contains(w)) {
                out.push(format!(
                    "{path}:{}: the open project is written outside {HOME}: ask `leave_project`, then `put_project` or \
                     `take_project` with what it returns (doc 16 §4.9.3)",
                    i + 1
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A write of the field is named, by an assignment, a method of the option or `std::mem`; not a read, a longer
    /// name, a comment, a test, the ways out's own file or a file outside the shell.
    #[test]
    fn a_write_of_the_open_project_is_named() {
        let text = "self.project = None;\nlet p = self.project.take();\nstd::mem::take(&mut self.project);\n\
                    std::mem::replace(&mut frame.project, None);\nif let Some(p) = &mut self.project {}\n\
                    self.settings.basic_project = None;\n// self.project = None;\nif self.project == other {}\n\
                    let p = gated_mut(&mut self.project);\n#[cfg(test)]\nmod tests {\n    s.project = None;\n}\n";
        let file = |path: &str| (path.to_owned(), text.as_bytes().to_vec());
        let files = [
            file("crates/ew-viewmodel/src/shell/start/projects.rs"),
            file(HOME),
            file("crates/ew-viewmodel/src/tools/ip.rs"),
        ];
        let found: Vec<String> = check(&files)
            .iter()
            .map(|v| v.split(": ").next().unwrap_or_default().to_owned())
            .collect();
        let at = |n: usize| format!("crates/ew-viewmodel/src/shell/start/projects.rs:{n}");
        assert_eq!(found, [at(1), at(2), at(3), at(4)]);
    }
}
