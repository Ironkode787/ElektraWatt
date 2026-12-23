// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The stages of `gen` that cost a build, and the record that lets `gen` skip one.
//!
//! A [`Stage`] has **inputs**: the local crates its tests are built from (cargo's own dependency list of the tests'
//! package: [`Stages::closure`]; the package and its dev-dependencies as folders, the rest by what their compile read),
//! the data it names, and what the compiles read outside the folders (the dependency lists of rustc and the
//! `rerun-if-changed` lines of the build scripts, which cargo reports for the build: [`Stages::absorb`]); and
//! **outputs**: the files it writes. The **identity** of a stage's inputs is a
//! SHA-256 of the contents of its files (never a time: a fresh checkout resets those), together with the toolchain
//! and the sources of `xtask` itself, which every stage counts as inputs. After a stage ran, `target/gen-record.json`
//! keeps the identity of its inputs as its work started and of its outputs as its work left them. A stage is skipped only when both are as
//! recorded: an input changed, or an output edited, deleted or added by hand, runs it.
//!
//! Nothing that *checks* generated files uses this: `gen --check`, `rules` and the `docs-gen` step of `check` compare
//! or write every file as before, so that a skip that was wrong shows there.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use anyhow::{Context, Result};
use cargo_metadata::{DependencyKind, Message, Metadata, PackageId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The record, relative to the root.
const RECORD: &str = "target/gen-record.json";

/// What every stage reads beyond its own crates: the files cargo reads for any build.
const CARGO_FILES: [&str; 4] = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo"];

/// A stage of `gen` that is skipped when nothing it depends on changed.
pub(super) struct Stage {
    /// Its name in the record and in what `gen` prints.
    pub name: String,
    /// The paths (a file, or a folder with everything under it) read whole: the crate its tests are in, its
    /// dev-dependencies, the data it names, and the manifests of the other crates.
    inputs: Vec<String>,
    /// The folders of every local crate its tests are built from (see [`Stages::closure`]).
    dirs: Vec<String>,
    /// The tests it builds: package and the arguments that choose the test target.
    pub tests: Vec<(&'static str, &'static [&'static str])>,
    /// The paths (a file, or a folder) it writes; not among its inputs.
    outputs: Vec<String>,
    /// More that its identity counts (the version of the tool it runs).
    text: String,
}

/// Why a stage runs.
pub(super) enum Why {
    All,
    NoRecord,
    InputChanged,
    OutputChanged,
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Why::All => "--all was given",
            Why::NoRecord => "no record of a run on this tree",
            Why::InputChanged => "an input changed since its last run",
            Why::OutputChanged => "an output is not as its last run wrote it",
        })
    }
}

/// What the record keeps of a stage that ran.
#[derive(Serialize, Deserialize)]
struct Entry {
    /// The identity of its inputs after it ran.
    inputs: String,
    /// The identity of its outputs after it ran.
    outputs: String,
    /// What the compile of its crates read, beyond the folders read whole.
    extra: Vec<String>,
}

/// The inputs of a stage as its work starts ([`Stages::start`]), written down when it succeeded.
pub(super) struct Start {
    inputs: String,
    extra: Vec<String>,
}

/// What `gen` knows of the repository to decide its stages.
pub(super) struct Stages<'a> {
    root: &'a Path,
    all: bool,
    metadata: Metadata,
    /// Every file of the repository ([`crate::repo::list_files`]).
    files: Vec<String>,
    /// The folder of each local crate, by its ID, relative to the root.
    dirs: BTreeMap<PackageId, String>,
    /// Every stage's common inputs: the sources of `xtask` and the files cargo reads.
    common: Vec<String>,
    /// `rustc -vV`.
    toolchain: String,
    record: BTreeMap<String, Entry>,
    /// What the compile of each local crate's folder read, from the builds of this run.
    read: BTreeMap<String, BTreeSet<String>>,
    /// The hash of each file read in this run, until something is written.
    hashes: BTreeMap<String, [u8; 32]>,
}

impl<'a> Stages<'a> {
    /// Reads what the decisions need; `all` runs every stage.
    pub(super) fn read(root: &'a Path, all: bool) -> Result<Self> {
        let metadata = crate::metadata_all_features(root)?;
        let dirs = metadata
            .packages
            .iter()
            .filter(|p| p.source.is_none())
            .filter_map(|p| {
                let dir = p
                    .manifest_path
                    .parent()?
                    .strip_prefix(&metadata.workspace_root)
                    .ok()?;
                Some((p.id.clone(), dir.as_str().replace('\\', "/")))
            })
            .collect();
        let toolchain = std::process::Command::new("rustc")
            .current_dir(root)
            .arg("-vV")
            .output()
            .context("running `rustc -vV`")?;
        let record = std::fs::read_to_string(root.join(RECORD))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let mut stages = Stages {
            root,
            all,
            metadata,
            files: crate::repo::list_files(root)?,
            dirs,
            common: CARGO_FILES.map(str::to_owned).to_vec(),
            toolchain: String::from_utf8_lossy(&toolchain.stdout).into_owned(),
            record,
            read: BTreeMap::new(),
            hashes: BTreeMap::new(),
        };
        // `xtask` is not built by `gen`, so nothing tells what it compiles from: all of its crates' files count.
        let (whole, compiled) = stages.closure("xtask")?;
        stages.common.extend(whole.into_iter().chain(compiled));
        Ok(stages)
    }

    /// The folders of the local crates that `package`'s tests are built from, by cargo's resolve with every feature:
    /// those read whole, and those only compiled. The package and its own dev-dependencies are read whole: its tests
    /// run, and read files of the repository at run time. The crates below them are normal or build dependencies
    /// whose code runs inside the product, which has no repository to read, so what they are compiled from is all
    /// they bring (`absorb`: the files rustc and the build scripts read).
    fn closure(&self, package: &str) -> Result<(Vec<String>, Vec<String>)> {
        let resolve = self
            .metadata
            .resolve
            .as_ref()
            .context("cargo metadata has no resolve")?;
        let nodes: BTreeMap<&PackageId, _> = resolve.nodes.iter().map(|n| (&n.id, n)).collect();
        let start = self
            .metadata
            .packages
            .iter()
            .find(|p| p.name.as_str() == package && p.source.is_none())
            .with_context(|| format!("no local package `{package}`"))?;
        let mut whole: BTreeSet<&PackageId> = BTreeSet::from([&start.id]);
        let mut seen: BTreeSet<&PackageId> = BTreeSet::new();
        let mut stack = vec![(&start.id, true)];
        while let Some((id, is_start)) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            for dep in &nodes[id].deps {
                if is_start
                    && dep
                        .dep_kinds
                        .iter()
                        .any(|k| k.kind == DependencyKind::Development)
                {
                    whole.insert(&dep.pkg);
                }
                if is_start
                    || dep
                        .dep_kinds
                        .iter()
                        .any(|k| k.kind != DependencyKind::Development)
                {
                    stack.push((&dep.pkg, false));
                }
            }
        }
        let dirs = |ids: Vec<&PackageId>| -> Vec<String> {
            let mut dirs: Vec<String> = ids.iter().filter_map(|id| self.dirs.get(*id).cloned()).collect();
            dirs.sort();
            dirs
        };
        let compiled = seen.iter().filter(|id| !whole.contains(**id)).copied().collect();
        Ok((dirs(whole.into_iter().collect()), dirs(compiled)))
    }

    /// The stage that builds and runs `tests` of `package`, reading `data` besides what the build reads and writing
    /// `outputs`.
    pub(super) fn test_stage(
        &self,
        name: String,
        package: &'static str,
        tests: Vec<(&'static str, &'static [&'static str])>,
        data: &[&str],
        outputs: Vec<String>,
    ) -> Result<Stage> {
        let (whole, compiled) = self.closure(package)?;
        let manifests = compiled.iter().map(|d| format!("{d}/Cargo.toml"));
        let inputs = whole
            .iter()
            .cloned()
            .chain(data.iter().map(|d| (*d).to_owned()))
            .chain(manifests)
            .collect();
        Ok(Stage {
            name,
            inputs,
            dirs: whole.into_iter().chain(compiled).collect(),
            tests,
            outputs,
            text: String::new(),
        })
    }

    /// The stage that writes the workspace-hack crate (the package `config` names): it reads every manifest of the
    /// workspace and `config`, and `tool` is the version of cargo-hakari.
    pub(super) fn hack_stage(&self, config: &str, tool: String) -> Result<Stage> {
        let text =
            std::fs::read_to_string(self.root.join(config)).with_context(|| format!("reading {config}"))?;
        let table: toml::Table = text.parse().with_context(|| format!("parsing {config}"))?;
        let hack = table
            .get("hakari-package")
            .and_then(toml::Value::as_str)
            .with_context(|| format!("{config} names no `hakari-package`"))?;
        let outputs = self
            .metadata
            .packages
            .iter()
            .filter(|p| p.name.as_str() == hack)
            .filter_map(|p| self.dirs.get(&p.id).cloned())
            .collect();
        let manifests = self.metadata.workspace_packages().into_iter().filter_map(|p| {
            let path = p.manifest_path.strip_prefix(&self.metadata.workspace_root).ok()?;
            Some(path.as_str().replace('\\', "/"))
        });
        Ok(Stage {
            name: "workspace-hack".to_owned(),
            inputs: manifests.chain([config.to_owned()]).collect(),
            dirs: Vec::new(),
            tests: Vec::new(),
            outputs,
            text: tool,
        })
    }

    /// Why `stage` must run; `None` when it is skipped.
    pub(super) fn why(&mut self, stage: &Stage) -> Option<Why> {
        if self.all {
            return Some(Why::All);
        }
        let Some((inputs, outputs, extra)) = self
            .record
            .get(&stage.name)
            .map(|e| (&e.inputs, &e.outputs, &e.extra))
        else {
            return Some(Why::NoRecord);
        };
        let (inputs, outputs, extra) = (inputs.clone(), outputs.clone(), extra.clone());
        if self.inputs_identity(stage, &extra) != inputs {
            Some(Why::InputChanged)
        } else if self.outputs_identity(stage) != outputs {
            Some(Why::OutputChanged)
        } else {
            None
        }
    }

    /// What `stage` starts from, taken after its build and before its work: the files the compile of its crates read
    /// beyond its paths, and the identity of every input. An input edited while the work runs then differs at the
    /// next run, which runs the stage again.
    pub(super) fn start(&mut self, stage: &Stage) -> Start {
        let mut extra: BTreeSet<String> = BTreeSet::new();
        for dir in &stage.dirs {
            extra.extend(self.read.get(dir).into_iter().flatten().cloned());
        }
        // What lies under an input read whole or under an output is counted already or not an input.
        extra.retain(|p| !stage.inputs.iter().chain(&stage.outputs).any(|d| under(p, d)));
        let extra: Vec<String> = extra.into_iter().collect();
        Start {
            inputs: self.inputs_identity(stage, &extra),
            extra,
        }
    }

    /// Writes down that `stage` ran from `start`: that identity of its inputs, and the identity of its outputs as they
    /// are now.
    pub(super) fn done(&mut self, stage: &Stage, start: Start) -> Result<()> {
        let entry = Entry {
            inputs: start.inputs,
            outputs: self.outputs_identity(stage),
            extra: start.extra,
        };
        self.record.insert(stage.name.clone(), entry);
        self.save()
    }

    /// Takes `stage` out of the record: the next `gen` runs it whatever its inputs and outputs are.
    pub(super) fn forget(&mut self, stage: &Stage) -> Result<()> {
        self.record.remove(&stage.name);
        self.save()
    }

    fn save(&self) -> Result<()> {
        let text = serde_json::to_string_pretty(&self.record).context("writing the record of gen")?;
        crate::repo::write_atomic(&self.root.join(RECORD), &text)
    }

    /// Says that something was written: the hashes of the files are read again.
    pub(super) fn wrote(&mut self) {
        self.hashes.clear();
    }

    /// The identity of `stage`'s inputs: the toolchain, and the contents of every file of its paths, of `extra` and
    /// of the common inputs, except the stage's own outputs.
    fn inputs_identity(&mut self, stage: &Stage, extra: &[String]) -> String {
        let paths: Vec<&String> = self.common.iter().chain(&stage.inputs).chain(extra).collect();
        let files: Vec<String> = self
            .files
            .iter()
            .filter(|f| paths.iter().any(|p| under(f, p)) && !stage.outputs.iter().any(|o| under(f, o)))
            .cloned()
            .collect();
        let mut sha = Sha256::new();
        sha.update(&self.toolchain);
        sha.update(&stage.text);
        for file in files {
            sha.update(&file);
            sha.update(self.hash(&file));
        }
        hex(&sha.finalize())
    }

    /// The identity of `stage`'s outputs: the contents of their files as they are on disk (not only those the
    /// repository lists: the reference is not committed), and which output is missing.
    fn outputs_identity(&self, stage: &Stage) -> String {
        let mut sha = Sha256::new();
        for output in &stage.outputs {
            let mut files = Vec::new();
            walk(self.root, output, &mut files);
            if files.is_empty() {
                sha.update(format!("missing {output}"));
            }
            for file in files {
                sha.update(&file);
                sha.update(Sha256::digest(
                    std::fs::read(self.root.join(&file)).unwrap_or_default(),
                ));
            }
        }
        hex(&sha.finalize())
    }

    /// The hash of the file `path`; zeros for one that cannot be read.
    fn hash(&mut self, path: &str) -> [u8; 32] {
        let root = self.root;
        *self
            .hashes
            .entry(path.to_owned())
            .or_insert_with(|| Sha256::digest(std::fs::read(root.join(path)).unwrap_or_default()).into())
    }

    /// Takes in what cargo said of a build (`--message-format=json`): for each local crate, the files its compile read
    /// outside its folder.
    pub(super) fn absorb(&mut self, stdout: &[u8]) -> Result<()> {
        let root = self.root.to_string_lossy().replace('\\', "/");
        for message in Message::parse_stream(stdout) {
            let (id, listed) = match message.context("reading cargo's messages")? {
                Message::CompilerArtifact(a) if self.dirs.contains_key(&a.package_id) => {
                    // rustc writes `<crate>-<hash>.d` beside each artifact (the file of a library has `lib` before).
                    let dep_infos = a.filenames.iter().filter_map(|f| {
                        let stem = f.file_stem()?;
                        let plain = f.with_file_name(format!("{stem}.d"));
                        let lib = f.with_file_name(format!("{}.d", stem.strip_prefix("lib").unwrap_or(stem)));
                        [plain, lib].into_iter().find(|p| p.is_file())
                    });
                    let mut listed = Vec::new();
                    for info in dep_infos {
                        let text =
                            std::fs::read_to_string(&info).with_context(|| format!("reading {info}"))?;
                        // `<output>: <file> <file> ...` on the first line; the files follow again below, one a line.
                        let first = text.lines().next().unwrap_or_default();
                        let files = first.split_once(": ").map_or("", |(_, files)| files);
                        listed.extend(files.split(' ').filter(|f| !f.is_empty()).map(str::to_owned));
                    }
                    (a.package_id, listed)
                }
                Message::BuildScriptExecuted(b) => {
                    // The build script's output file lies beside its `out` folder; its `rerun-if-changed` lines name
                    // what it read (relative to the crate's folder). Without one, cargo watches the whole folder.
                    let output = b.out_dir.parent().map(|p| p.join("output"));
                    let text = output
                        .and_then(|o| std::fs::read_to_string(o).ok())
                        .unwrap_or_default();
                    let dir = self.dirs.get(&b.package_id).cloned().unwrap_or_default();
                    let mut listed: Vec<String> = text
                        .lines()
                        .filter_map(|l| {
                            l.strip_prefix("cargo:rerun-if-changed=")
                                .or_else(|| l.strip_prefix("cargo::rerun-if-changed="))
                        })
                        .map(|p| {
                            if is_absolute(p) {
                                p.to_owned()
                            } else {
                                format!("{root}/{dir}/{p}")
                            }
                        })
                        .collect();
                    if listed.is_empty() {
                        listed.push(format!("{root}/{dir}"));
                    }
                    (b.package_id, listed)
                }
                _ => continue,
            };
            let Some(dir) = self.dirs.get(&id) else { continue };
            let read = self.read.entry(dir.clone()).or_default();
            read.extend(listed.iter().filter_map(|p| inside(&root, p)));
        }
        Ok(())
    }
}

/// Whether the repository-relative `path` is `folder` or lies under it.
fn under(path: &str, folder: &str) -> bool {
    path == folder
        || path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn is_absolute(path: &str) -> bool {
    path.starts_with('/') || path.starts_with('\\') || path.as_bytes().get(1) == Some(&b':')
}

/// `raw`, a path of a dependency list as rustc or a build script wrote it, relative to the repository at `root`
/// (with `/`): `None` for one outside it or in `target/`.
fn inside(root: &str, raw: &str) -> Option<String> {
    let raw = raw.replace('\\', "/");
    let rel = match raw.strip_prefix(root).and_then(|r| r.strip_prefix('/')) {
        Some(rel) => rel,
        None if is_absolute(&raw) => return None,
        None => &raw,
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in rel.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    let path = parts.join("/");
    (!path.is_empty() && !under(&path, "target")).then_some(path)
}

/// The files at `rel` under `root` (the file itself, or every file under the folder), as `/`-paths from the root, in
/// order.
fn walk(root: &Path, rel: &str, out: &mut Vec<String>) {
    let path = root.join(rel);
    if path.is_file() {
        out.push(rel.to_owned());
    } else if let Ok(entries) = std::fs::read_dir(&path) {
        let mut names: Vec<String> = entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        for name in names {
            walk(root, &format!("{rel}/{name}"), out);
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A path of a dependency list reads as one of the repository, whatever the separators and the way it climbs:
    /// the includes of the crates name `../../../content/...`, and a build script names its paths absolute.
    #[test]
    fn a_dependency_list_path_is_made_relative_to_the_repository() {
        let root = "C:/work/ew";
        assert_eq!(
            inside(root, r"crates\ew-api\src\output\..\..\..\..\schemas\page.json").as_deref(),
            Some("schemas/page.json")
        );
        assert_eq!(
            inside(root, "C:/work/ew/crates/ew-library/../../content/forms").as_deref(),
            Some("content/forms")
        );
        assert_eq!(inside(root, r"C:\Users\x\.cargo\registry\src\a.rs"), None);
        assert_eq!(inside(root, "target/debug/build/x/out/a.rs"), None);
        assert_eq!(inside(root, "../outside.txt"), None);
    }

    /// An input edited while the stage's work runs runs the stage again next time: the record keeps the inputs as the
    /// work started, not as it ended. A stage taken out of the record runs again too.
    #[test]
    fn an_input_edited_during_the_work_runs_the_stage_again() {
        let root = std::env::temp_dir().join(format!("ew-xtask-gen-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("target")).unwrap();
        std::fs::write(root.join("in.txt"), "before").unwrap();
        std::fs::write(root.join("out.txt"), "made").unwrap();
        let metadata: Metadata = serde_json::from_value(serde_json::json!({
            "packages": [], "workspace_members": [], "resolve": null, "version": 1,
            "workspace_root": root, "target_directory": root.join("target"),
        }))
        .unwrap();
        let mut stages = Stages {
            root: &root,
            all: false,
            metadata,
            files: vec!["in.txt".to_owned(), "out.txt".to_owned()],
            dirs: BTreeMap::new(),
            common: Vec::new(),
            toolchain: String::new(),
            record: BTreeMap::new(),
            read: BTreeMap::new(),
            hashes: BTreeMap::new(),
        };
        let stage = Stage {
            name: "s".to_owned(),
            inputs: vec!["in.txt".to_owned()],
            dirs: Vec::new(),
            tests: Vec::new(),
            outputs: vec!["out.txt".to_owned()],
            text: String::new(),
        };
        let start = stages.start(&stage);
        std::fs::write(root.join("in.txt"), "edited while it ran").unwrap();
        stages.wrote();
        stages.done(&stage, start).unwrap();
        let why = stages.why(&stage);
        let start = stages.start(&stage);
        stages.done(&stage, start).unwrap();
        let recorded = stages.why(&stage);
        stages.forget(&stage).unwrap();
        let forgotten = stages.why(&stage);
        std::fs::remove_dir_all(&root).unwrap();
        assert!(matches!(why, Some(Why::InputChanged)));
        assert!(recorded.is_none());
        assert!(matches!(forgotten, Some(Why::NoRecord)));
    }

    /// A folder holds what is under it and not what only starts with its name.
    #[test]
    fn under_is_by_whole_names() {
        assert!(under("crates/ew-rds/src/lib.rs", "crates/ew-rds"));
        assert!(under("NOTICE", "NOTICE"));
        assert!(!under("crates/ew-rds-extra/src/lib.rs", "crates/ew-rds"));
    }
}
