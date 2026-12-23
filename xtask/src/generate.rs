// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `gen [--check | --all]`: every generated file of the repository, written by one command in one order.
//!
//! **Stages.** The three kinds of step that cost a build (the workspace-hack crate, the tests that write the
//! reference, the tests that write a committed file) are stages: `gen` skips one whose inputs and outputs are as its
//! last run left them (`stages.rs`: what its inputs are and how they are found), and says for each stage in one line
//! whether it ran and why. `--all` runs every stage. A test of [`REFERENCE`] reads nothing of the repository at run
//! time: what it writes comes from the code alone. A test of [`BLESSED`] names what it reads at run time, which the
//! build does not include, in its `data`. The other steps (the book, the icons, the lint list, the QET
//! symbols) read the tree directly, build nothing and take seconds: they run every time. What checks generated
//! files (`--check`, `rules`, the `docs-gen` step of `check`) never skips.
//!
//! Two kinds of output:
//! - **The reference** (`target/reference/`, never committed): what the product's registries say about themselves
//!   as JSON, for the user guide's reference pages. xtask may not link the product (it is permissive, the product
//!   GPL), so each registry's own crate has a test that writes its file when `EW_REFERENCE_DIR` is set, and
//!   [`reference`] runs those tests.
//! - **Committed files** that a generator writes from data in the tree: the workspace-hack crate, the book's
//!   contents and reference pages, the icon table, the lint list, the QET symbol edition, the format's schemas,
//!   the identifier sets' tables and the sample project's folder. `--check` compares the ones that need no build.
//!   The guide's translation catalogue is not among them: `cargo xtask book-po` makes it, when the guide is
//!   translated and before a release.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use anyhow::{Context, Result};

use crate::repo::{git_output, nul_paths};

mod stages;
use stages::{Stage, Stages};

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
    // Not here: the guide's translation catalogue (`cargo xtask book-po`). It is made when the guide is translated
    // and before a release, not with every change of a page: made here, every change of a page rewrote the
    // template and the translations in every branch, and they met at every merge.
];

/// A test that writes a committed file from data of the tree when its variable is set, and otherwise fails while it
/// differs. Comparing needs a build, so `--check` leaves these to the tests themselves.
struct Blessed {
    /// The variable that makes it write.
    var: &'static str,
    package: &'static str,
    /// The arguments that choose the test target and the test.
    args: &'static [&'static str],
    /// What it reads at run time that the build does not include (a folder of the repository, or a file), found in the
    /// test; the files of its package are inputs already.
    data: &'static [&'static str],
    /// What it writes.
    outputs: &'static [&'static str],
}

/// The tests that write a committed file.
const BLESSED: &[Blessed] = &[
    // The project format's JSON Schemas, `schemas/<format>/`, from the record types.
    Blessed {
        var: "EW_SCHEMA_BLESS",
        package: "ew-schema",
        args: &[
            "--test",
            "it",
            "schemas::committed_schemas_match_the_generated_ones",
        ],
        data: &[],
        outputs: &["schemas"],
    },
    // The identifier sets' tables, `crates/ew-rds/src/sets/data.rs`, from `crates/ew-rds/data/identifier-sets.toml`.
    Blessed {
        var: "EW_RDS_BLESS",
        package: "ew-rds",
        args: &[
            "--test",
            "identifier_sets",
            "generated_tables_match_the_data_file",
        ],
        data: &[],
        outputs: &["crates/ew-rds/src/sets/data.rs"],
    },
    // The sample project's folder, `fixtures/sample/sample.ew`, from its UI script `sample.uiscript` (`SCRIPT`).
    Blessed {
        var: "EW_BLESS",
        package: "ew-viewmodel",
        args: &[
            "--test",
            "it",
            "sample::the_committed_sample_is_what_its_script_makes",
        ],
        data: &["fixtures/sample"],
        outputs: &["fixtures/sample/sample.ew"],
    },
];

/// `gen-maps`: the action map and the crate map under `target/map/`, read from the source. Not committed.
pub(crate) fn maps(root: &Path) -> Result<bool> {
    crate::action_map::write(root)?;
    crate::crate_map::write(root)?;
    println!(
        "gen-maps: wrote {} and {}",
        crate::action_map::OUTPUT,
        crate::crate_map::OUTPUT
    );
    Ok(true)
}

/// `gen [--check | --all]`.
pub(crate) fn command(args: &[String], root: &Path) -> Result<bool> {
    match args {
        [] => run(root, false, false),
        [flag] if flag == "--check" => run(root, true, false),
        [flag] if flag == "--all" => run(root, false, true),
        _ => crate::usage("gen takes only --check or --all"),
    }
}

/// `gen`, `gen --check` and `gen --all` (every stage runs, the reference is emptied first).
fn run(root: &Path, check: bool, all: bool) -> Result<bool> {
    if check {
        return check_own(root);
    }
    let before = unchanged_files(root)?;
    let mut stages = Stages::read(root, all)?;
    let mut built = BTreeSet::new();
    let mut skipped = 0;
    let mut ok = true;

    match hakari_version(root) {
        Some(tool) => {
            let stage = stages.hack_stage(HAKARI_CONFIG, tool)?;
            ok &= staged(&mut stages, root, &stage, (&mut built, &mut skipped), || {
                workspace_hack(root)
            })?;
        }
        None => println!(
            "==> gen: workspace-hack: skipped, cargo-hakari is not installed; ew-hack is left as it is"
        ),
    }

    // The reference's stages are one a package: its tests and what they write.
    let packages: BTreeSet<&str> = REFERENCE.iter().map(|r| r.0).collect();
    let mut reference_stages = Vec::new();
    for package in packages {
        let entries = || REFERENCE.iter().filter(move |r| r.0 == package);
        let tests = entries().map(|(p, args, _)| (*p, target_of(args))).collect();
        let outputs = entries()
            .map(|(_, _, writes)| format!("{REFERENCE_DIR}/{}", writes.trim_end_matches('/')))
            .collect();
        let name = format!("reference: {package}");
        reference_stages.push((stages.test_stage(name, package, tests, &[], outputs)?, package));
    }
    let mut blessed_stages = Vec::new();
    for b in BLESSED {
        let name = format!("blessed: {}", b.package);
        let outputs = b.outputs.iter().map(|o| (*o).to_owned()).collect();
        let tests = vec![(b.package, target_of(b.args))];
        blessed_stages.push((stages.test_stage(name, b.package, tests, b.data, outputs)?, b));
    }

    // Every test the stages that run need, built side by side before the first runs.
    let due: Vec<&Stage> = reference_stages
        .iter()
        .map(|s| &s.0)
        .chain(blessed_stages.iter().map(|s| &s.0))
        .filter(|s| stages.why(s).is_some())
        .collect();
    let tests: Vec<_> = due.iter().flat_map(|s| s.tests.iter().copied()).collect();
    built.extend(due.iter().map(|s| s.name.clone()));
    if !tests.is_empty() {
        stages.absorb(&build_tests(root, &tests, true)?)?;
    }

    if all {
        let dir = root.join(REFERENCE_DIR);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
        }
    }
    for (stage, package) in &reference_stages {
        ok &= staged(&mut stages, root, stage, (&mut built, &mut skipped), || {
            reference_group(root, package)
        })?;
    }
    println!("==> gen: docs-gen: runs every time (no build, seconds)");
    ok &= crate::docs_gen::run(root, false)?;
    stages.wrote();
    for (name, step) in OWN {
        println!("==> gen: {name}: runs every time (no build, seconds)");
        ok &= step(root, false)?;
        stages.wrote();
    }
    for (stage, b) in &blessed_stages {
        ok &= staged(&mut stages, root, stage, (&mut built, &mut skipped), || {
            test_with(root, (b.var, "1".as_ref()), b.package, b.args)
        })?;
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
    let rewritten = rewritten(root, &before)?;
    if !rewritten.is_empty() {
        eprintln!(
            "gen: written over with what they held, so that cargo builds their readers again; write them through \
             `repo::write_atomic` or `ew_testdir::write_changed`:\n  {}",
            rewritten.join("\n  ")
        );
        ok = false;
    }
    if skipped > 0 {
        println!("gen: {skipped} stage(s) skipped as their last run left them; `gen --all` runs them all");
    }
    Ok(ok)
}

/// The committed files that are as HEAD has them, each with its time.
fn unchanged_files(root: &Path) -> Result<BTreeMap<String, Option<SystemTime>>> {
    let list = |args: &[&str]| Ok::<_, anyhow::Error>(nul_paths(&git_output(root, args)?));
    let changed: BTreeSet<String> = list(&["diff", "--name-only", "-z", "HEAD"])?
        .into_iter()
        .collect();
    Ok(list(&["ls-files", "-z"])?
        .into_iter()
        .filter(|p| !changed.contains(p))
        .map(|p| {
            let time = std::fs::metadata(root.join(&p)).and_then(|m| m.modified()).ok();
            (p, time)
        })
        .collect())
}

/// The files of `before` ([`unchanged_files`]) that still are as HEAD has them but have another time.
fn rewritten(root: &Path, before: &BTreeMap<String, Option<SystemTime>>) -> Result<Vec<String>> {
    Ok(unchanged_files(root)?
        .into_iter()
        .filter(|(path, time)| before.get(path).is_some_and(|was| was != time))
        .map(|(path, _)| path)
        .collect())
}

/// Runs `body`, the work of `stage`, unless its inputs and outputs are as its last run left them; says which in one
/// line, and writes the run down when it succeeded. A run that wrote a file over with what it held is not written
/// down, so that the next `gen` runs it again and says it again ([`rewritten`]). `built` holds the stages whose tests are built already; `skipped`
/// counts the stages skipped, for the last line of `gen`.
fn staged(
    stages: &mut Stages,
    root: &Path,
    stage: &Stage,
    (built, skipped): (&mut BTreeSet<String>, &mut usize),
    body: impl FnOnce() -> Result<bool>,
) -> Result<bool> {
    let Some(why) = stages.why(stage) else {
        *skipped += 1;
        println!(
            "==> gen: {}: skipped, its inputs and outputs are as its last run left them",
            stage.name
        );
        return Ok(true);
    };
    println!("==> gen: {}: running, {why}", stage.name);
    if !stage.tests.is_empty() && built.insert(stage.name.clone()) {
        stages.absorb(&build_tests(root, &stage.tests, true)?)?;
    }
    let start = stages.start(stage);
    let before = unchanged_files(root)?;
    let ok = body()?;
    stages.wrote();
    if !rewritten(root, &before)?.is_empty() {
        stages.forget(stage)?;
    } else if ok {
        stages.done(stage, start)?;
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
    let tests: Vec<_> = REFERENCE
        .iter()
        .map(|(p, args, _)| (*p, target_of(args)))
        .collect();
    build_tests(root, &tests, false)?;
    for test in REFERENCE {
        if !reference_test(root, &dir, test)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Writes what the tests of one package of [`REFERENCE`] write, over what there is: a folder they write is emptied
/// first (before the first test: two tests of a package may write into one folder).
fn reference_group(root: &Path, package: &str) -> Result<bool> {
    let dir: PathBuf = root.join(REFERENCE_DIR);
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    for test in REFERENCE.iter().filter(|r| r.0 == package && r.2.ends_with('/')) {
        let _ = std::fs::remove_dir_all(dir.join(test.2));
    }
    for test in REFERENCE.iter().filter(|r| r.0 == package) {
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

/// The arguments that choose the test target of a test's arguments: `--test <name>` or `--lib`.
fn target_of(args: &'static [&'static str]) -> &'static [&'static str] {
    if args[0] == "--test" {
        &args[..2]
    } else {
        &args[..1]
    }
}

/// Builds the test binaries of `tests` (package and test target) before the runs, one cargo invocation per kind of test
/// target (`--test it`, `--lib`) with every package that has a test of that kind, so that they compile and link side by
/// side. The runs that follow then find them built: run one after the other on a tree that changed, each waited for its
/// own crate's compile and link in turn, which was most of the time `gen` took. Only the targets named are built: a
/// crate's unit tests compile the whole crate once more, and the release's guide build has no cache. A failure here is
/// left to the runs, which report it against their package. With `json`, what cargo says of the build (its artifacts
/// and its build scripts' runs, as JSON lines) is returned for [`Stages::absorb`].
fn build_tests(root: &Path, tests: &[(&str, &[&str])], json: bool) -> Result<Vec<u8>> {
    let mut by_target: BTreeMap<&[&str], Vec<&str>> = BTreeMap::new();
    for (package, target) in tests {
        let packages = by_target.entry(target).or_default();
        if !packages.contains(package) {
            packages.push(package);
        }
    }
    let mut messages = Vec::new();
    for (target, packages) in by_target {
        let mut command = Command::new(crate::cargo());
        command
            .current_dir(root)
            .args(["test", "--quiet", "--no-run", "--all-features"]);
        if json {
            command.arg("--message-format=json-render-diagnostics");
        }
        for package in packages {
            command.args(["-p", package]);
        }
        let out = command
            .args(target)
            .stderr(std::process::Stdio::inherit())
            .output()
            .context("building the tests")?;
        messages.extend(out.stdout);
    }
    Ok(messages)
}

/// The configuration of cargo-hakari, which names the workspace-hack crate.
const HAKARI_CONFIG: &str = ".config/hakari.toml";

/// The version of cargo-hakari; `None` where it is not installed (a stale hack only costs build time).
fn hakari_version(root: &Path) -> Option<String> {
    let out = Command::new(crate::cargo())
        .current_dir(root)
        .args(["hakari", "--version"])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The workspace-hack crate `ew-hack` (`.config/hakari.toml`), which gives every `-p` build the same features of the
/// third-party crates, so that changing the package set rebuilds none of them.
fn workspace_hack(root: &Path) -> Result<bool> {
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

    /// A committed file written over with what it held is named; one with another content, one that differed already and
    /// one left alone are not.
    #[test]
    fn a_file_written_over_with_what_it_held_is_named() {
        let repo = crate::repo::Scratch::new("gen-rewritten");
        for name in ["same.txt", "other.txt", "edited.txt", "alone.txt"] {
            repo.write(name, "held\n");
        }
        repo.commit("files");
        repo.write("edited.txt", "by hand\n");
        let before = unchanged_files(&repo.dir.0).unwrap();
        repo.write("other.txt", "new\n");
        for name in ["same.txt", "edited.txt"] {
            let file = std::fs::File::options()
                .write(true)
                .open(repo.dir.0.join(name))
                .unwrap();
            file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        }
        assert_eq!(rewritten(&repo.dir.0, &before).unwrap(), ["same.txt"]);
    }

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
