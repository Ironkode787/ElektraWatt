// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `gen [--check]`: every generated file of the repository, written by one command in one order.
//!
//! Two kinds of output:
//! - **The reference** (`target/reference/`, never committed): what the product's registries say about themselves
//!   as JSON, for the user guide's reference pages. xtask may not link the product (it is permissive, the product
//!   GPL), so each registry's own crate has a test that writes its file when `EW_REFERENCE_DIR` is set, and
//!   [`reference`] runs those tests.
//! - **Committed files** that a generator writes from data in the tree: the workspace-hack crate, the book's
//!   contents and reference pages, the maps of the actions and the crates (`docs/map/`), the icon table, the lint list, the QET symbol edition, the format's schemas, the identifier sets' tables and the sample project's folder. `--check` compares the
//!   ones that need no build. The guide's translation catalogue is not among them: `cargo xtask book-po` makes it,
//!   when the guide is translated and before a release.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

/// Where the reference is written, relative to the root.
pub(crate) const REFERENCE_DIR: &str = "target/reference";

/// The test that writes `actions.txt`, the persona harness's action list; `check` of the whole workspace runs it
/// alone before the tests.
const ACTIONS_TEST: Reference = (
    "ew-viewmodel",
    &["--test", "it", "blind_reference::the_action_list"],
    "actions.txt",
);

/// A test that writes part of the reference: its package, the arguments that choose its test target and the test,
/// and what it writes under [`REFERENCE_DIR`] (a file, or a folder `<name>/` it writes files into).
type Reference = (&'static str, &'static [&'static str], &'static str);

/// The tests that write the reference.
const REFERENCE: &[Reference] = &[
    // One parameter schema per command and index.json.
    ("ew-commands", &["--test", "it", "schemas::"], "commands/"),
    ("ew-checks", &["--test", "it", "catalogue::"], "rules.json"),
    (
        "ew-viewmodel",
        &["--test", "it", "keymaps::the_keymap_sheet"],
        "keymap-sheet.json",
    ),
    (
        "ew-viewmodel",
        &["--test", "it", "help_reference::the_properties_reference"],
        "properties.json",
    ),
    (
        "ew-derive",
        &["--lib", "part_fields::tests::the_part_fields_reference"],
        "part-fields.json",
    ),
    ACTIONS_TEST,
    // cli.json and results/index.json (each result with its subcommand).
    (
        "ew",
        &["--lib", "catalogue::tests::the_cli_reference"],
        "cli.json",
    ),
    // One schema per `--json` result, beside the index.
    (
        "ew",
        &["--test", "it", "conventions::the_result_schemas"],
        "results/",
    ),
    (
        "ew-sqlview",
        &["--test", "it", "api_v1::the_api_v1_reference"],
        "api_v1.json",
    ),
    (
        "ew-api",
        &["--test", "it", "queries::the_query_list"],
        "queries.json",
    ),
];

/// A generator of xtask: `(root, check) -> up to date or written`.
type Own = fn(&Path, bool) -> Result<bool>;

/// The generators of xtask that write a committed file from data in the tree, in their order.
const OWN: &[(&str, Own)] = &[
    ("gen-maps", maps),
    ("gen-icons", crate::icons::run),
    // The rule `raw-read` compares the list; here it is only written.
    ("lint-list", |root, check| {
        if check {
            Ok(true)
        } else {
            crate::raw_read::run(root, true)
        }
    }),
    ("symbols-qet10", crate::symbols::run),
    // Comparing needs a build: each test of [`BLESSED`] compares its files itself; here they are only written.
    ("blessed", blessed),
    // Not here: the guide's translation catalogue (`cargo xtask book-po`). It is made when the guide is translated
    // and before a release, not with every change of a page: made here, every change of a page rewrote the
    // template and the translations in every branch, and they met at every merge.
];

/// The tests that write a committed file from data of the tree when their variable is set, and otherwise fail while
/// it differs: the variable, the package, then the arguments that choose the test target and the test.
const BLESSED: &[(&str, &str, &[&str])] = &[
    // The project format's JSON Schemas, `schemas/<format>/`, from the record types.
    (
        "EW_SCHEMA_BLESS",
        "ew-schema",
        &[
            "--test",
            "it",
            "schemas::committed_schemas_match_the_generated_ones",
        ],
    ),
    // The identifier sets' tables, `crates/ew-rds/src/sets/data.rs`, from `data/identifier-sets.toml`.
    (
        "EW_RDS_BLESS",
        "ew-rds",
        &[
            "--test",
            "identifier_sets",
            "generated_tables_match_the_data_file",
        ],
    ),
    // The sample project's folder, `fixtures/sample/sample.ew`, from its UI script.
    (
        "EW_BLESS",
        "ew-viewmodel",
        &[
            "--test",
            "it",
            "sample::the_committed_sample_is_what_its_script_makes",
        ],
    ),
];

/// `blessed`: runs each test of [`BLESSED`] with its variable set, which writes its files. In check mode they are up
/// to date by definition: comparing needs a build, and each test compares its files.
fn blessed(root: &Path, check: bool) -> Result<bool> {
    if check {
        return Ok(true);
    }
    let mut ok = true;
    for (var, package, args) in BLESSED {
        ok &= test_with(root, (var, "1".as_ref()), package, args)?;
    }
    Ok(ok)
}

/// `gen-maps [--check]`: the action map and the crate map under `docs/map/`, read from the source.
pub(crate) fn maps(root: &Path, check: bool) -> Result<bool> {
    if !check {
        crate::action_map::write(root)?;
        crate::crate_map::write(root)?;
        println!(
            "gen-maps: wrote {} and {}",
            crate::action_map::OUTPUT,
            crate::crate_map::OUTPUT
        );
        return Ok(true);
    }
    let mut problems = crate::action_map::violations(root)?;
    problems.extend(crate::crate_map::violations(root)?);
    if problems.is_empty() {
        println!("gen-maps: ok");
    }
    for p in &problems {
        eprintln!("  - {p}");
    }
    Ok(problems.is_empty())
}

/// `gen [--check]`.
pub(crate) fn run(root: &Path, check: bool) -> Result<bool> {
    if check {
        return check_own(root);
    }
    println!("==> gen: workspace-hack");
    let mut ok = workspace_hack(root)?;
    println!("==> gen: reference");
    ok &= reference(root)?;
    println!("==> gen: docs-gen");
    ok &= crate::docs_gen::run(root, false)?;
    for (name, step) in OWN {
        println!("==> gen: {name}");
        ok &= step(root, false)?;
    }
    let changed = crate::repo::git(root, &["status", "--porcelain"])?;
    if changed.trim().is_empty() {
        println!("gen: nothing changed");
    } else {
        println!(
            "gen: the working tree now differs from HEAD in:\n{}",
            changed.trim_end()
        );
    }
    Ok(ok)
}

/// The generators of xtask in check mode: `true` when every file they write is up to date. The book's contents are
/// left out: comparing them needs the reference, and so a build; `check` of the whole workspace compares them
/// (`docs-gen --check`).
pub(crate) fn check_own(root: &Path) -> Result<bool> {
    let mut ok = true;
    for (name, step) in OWN {
        if !step(root, true)? {
            eprintln!("gen: {name} is stale; run `cargo xtask gen`");
            ok = false;
        }
    }
    Ok(ok)
}

/// Writes the reference under [`REFERENCE_DIR`]: runs each test of [`REFERENCE`] with `EW_REFERENCE_DIR` set. Plain
/// `cargo test`, so that it also runs where nextest is not installed (the release's book build).
pub(crate) fn reference(root: &Path) -> Result<bool> {
    let dir: PathBuf = root.join(REFERENCE_DIR);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    build_reference_tests(root)?;
    for test in REFERENCE {
        if !reference_test(root, &dir, test)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Writes `actions.txt` alone, over the one there is: the harness's replay of its briefs reads it.
pub(crate) fn write_actions(root: &Path) -> Result<bool> {
    let dir: PathBuf = root.join(REFERENCE_DIR);
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    reference_test(root, &dir, &ACTIONS_TEST)
}

/// Runs one test of [`REFERENCE`] with `EW_REFERENCE_DIR` set to `dir`; `false` when it fails or when it wrote
/// nothing where it writes: a renamed or moved test that its filter no longer chooses passes `cargo test`, and the
/// filter may still match its module's other tests. A file it writes is removed first; a folder must gain a file.
fn reference_test(root: &Path, dir: &Path, (package, args, writes): &Reference) -> Result<bool> {
    let target = dir.join(writes);
    let before = if writes.ends_with('/') {
        files_in(&target)
    } else {
        let _ = std::fs::remove_file(&target);
        0
    };
    if !test_with(root, ("EW_REFERENCE_DIR", dir.as_os_str()), package, args)? {
        return Ok(false);
    }
    let written = if writes.ends_with('/') {
        files_in(&target) > before
    } else {
        target.is_file()
    };
    if !written {
        eprintln!(
            "gen: the test of {package} ({}) wrote no {writes}; was the test renamed or moved?",
            args.join(" ")
        );
    }
    Ok(written)
}

/// The number of files in the folder `dir`, 0 when there is none.
fn files_in(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .count()
}

/// Runs the test that `args` choose in `package` (plain `cargo test`) with the environment variable `env` set; `false`
/// when it fails or when its filter matches no test (which `cargo test` passes). A test of the reference is also held
/// to what it writes ([`reference_test`]): its filter may match its module's other tests.
fn test_with(root: &Path, env: (&str, &std::ffi::OsStr), package: &str, args: &[&str]) -> Result<bool> {
    let (target, test) = args.split_at(2);
    let out = Command::new(crate::cargo())
        .current_dir(root)
        .env(env.0, env.1)
        .args(["test", "--quiet", "--all-features", "-p", package])
        .args(target)
        .arg("--")
        .args(test)
        .stderr(std::process::Stdio::inherit())
        .output()
        .with_context(|| format!("running the test of {package}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    print!("{stdout}");
    if !out.status.success() {
        eprintln!("gen: the test of {package} ({}) FAILED", args.join(" "));
        return Ok(false);
    }
    if tests_run(&stdout) == 0 {
        eprintln!(
            "gen: the filter of {package} ({}) matches no test; was the test renamed?",
            args.join(" ")
        );
        return Ok(false);
    }
    Ok(true)
}

/// The number of tests a `cargo test` run says it ran: the sum of its `running <n> test(s)` lines.
fn tests_run(stdout: &str) -> usize {
    stdout
        .lines()
        .filter_map(|l| {
            l.strip_prefix("running ")?
                .split(' ')
                .next()?
                .parse::<usize>()
                .ok()
        })
        .sum()
}

/// Builds the test binaries of [`REFERENCE`] before the runs, one cargo invocation per kind of test target (`--test
/// it`, `--lib`) with every package that has a test of that kind, so that they compile and link side by side. The
/// runs that follow then find them built: run one after the other on a tree that changed, each waited for its own
/// crate's compile and link in turn, which was most of the time `gen` took. Only the targets [`REFERENCE`] names are
/// built: a crate's unit tests compile the whole crate once more, and the release's guide build has no cache. A
/// failure here is left to the runs, which report it against their package.
fn build_reference_tests(root: &Path) -> Result<()> {
    let mut by_target: std::collections::BTreeMap<&[&str], Vec<&str>> = std::collections::BTreeMap::new();
    for (package, args, _) in REFERENCE {
        let target = if args[0] == "--test" {
            &args[..2]
        } else {
            &args[..1]
        };
        let packages = by_target.entry(target).or_default();
        if !packages.contains(package) {
            packages.push(package);
        }
    }
    for (target, packages) in by_target {
        let mut command = Command::new(crate::cargo());
        command
            .current_dir(root)
            .args(["test", "--quiet", "--no-run", "--all-features"]);
        for package in packages {
            command.args(["-p", package]);
        }
        command
            .args(target)
            .status()
            .context("building the reference tests")?;
    }
    Ok(())
}

/// The workspace-hack crate `ew-hack` (`.config/hakari.toml`), which gives every `-p` build the same features of the
/// third-party crates, so that changing the package set rebuilds none of them. Skipped with a note where
/// cargo-hakari is not installed: a stale hack only costs build time.
fn workspace_hack(root: &Path) -> Result<bool> {
    let installed = Command::new(crate::cargo())
        .current_dir(root)
        .args(["hakari", "--version"])
        .output()
        .is_ok_and(|o| o.status.success());
    if !installed {
        println!("gen: cargo-hakari is not installed; ew-hack is left as it is");
        return Ok(true);
    }
    for args in [
        &["hakari", "generate"][..],
        &["hakari", "manage-deps", "--yes"][..],
    ] {
        let status = Command::new(crate::cargo())
            .current_dir(root)
            .args(args)
            .status()
            .with_context(|| format!("running cargo {}", args.join(" ")))?;
        if !status.success() {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reference test's filter that matches nothing leaves `cargo test` green with `running 0 tests`, which `gen`
    /// takes for a failure; a filter that matches counts its tests.
    #[test]
    fn a_filter_that_matches_no_test_runs_none() {
        let none = "\nrunning 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 253 filtered out\n";
        let one = "\nrunning 1 test\n.\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 252 filtered out\n";
        assert_eq!(tests_run(none), 0);
        assert_eq!(tests_run(one), 1);
    }
}
