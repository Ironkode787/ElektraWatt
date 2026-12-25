// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `api-guard`: the guard of the published file-format surface (ADR-0011 amendments 6 and 10).
//!
//! Each format folder `schemas/<f>/` is compared with every final release tag (`v<X.Y.Z>`, no `-rc`) whose tree holds
//! `schemas/<f>/index.json` and whose version is not above the working tree's `[workspace.package].version`; without one
//! the format is not released and the guard prints `format <f>: not released; nothing to compare`. A release below the
//! tree's version that the tree has notes of (`docs/release-notes/<X.Y.Z>.md`) and the clone has no tag of fails the
//! guard before anything is compared. The items are `index.json`, `<kind>` (a schema file or an index entry) and
//! `<kind> <path>` (a property path through `properties` as `a.b` and through `items` as `a[]`, from the top level and
//! from each `$defs` entry by its name). Description texts are not compared.
//!
//! Against any of them, **breaking**, each with its own line, and each fails but a declared removal: a schema file or a
//! kind removed; a property or a `$defs` definition removed; a property newly required, or its type changed, unless the
//! new one allows any value or has the old one as a branch; the `default` of a property that a file may leave out
//! added, removed or changed; an `enum` value, a `const` or a `oneOf`/`anyOf` branch removed; a
//! constraint keyword of a node (`format`, `minimum`, `exclusiveMinimum`, `maximum`, `exclusiveMaximum`, `minLength`,
//! `maxLength`, `minItems`, `maxItems`, `pattern`, `additionalProperties`, `uniqueItems`, `minProperties`,
//! `maxProperties`, `propertyNames`) added, removed or changed, also on a `oneOf`/`anyOf` branch (the item
//! `<kind> <path>|<branch>`), and an `enum` or `const` given to a node that had none; a kind's `file`, `rank`, `v` or
//! `schema` changed (a reserved kind that gains them is additive), or the index's `format`; any file of
//! `fixtures/format/<f>/<project>/` changed, added or removed since the oldest of them (the
//! `<project>.expected/` folders may change). The walk also enters `prefixItems` (`a[0]`), a map's value schema
//! (`additionalProperties` as a schema, `a{}`) and its key schema (`propertyNames`, `a{key}`), and sees through a
//! `$defs` definition renamed with its content unchanged.
//!
//! Two changes pass only when `docs/release-notes/unreleased.md` gains their line. A **new value** or branch of a node
//! a release holds: `- format-variant: <kind> <path> <value>` (the reviewer checks the type's `Unknown(Value)` arm,
//! ADR-0011 amendment 1). A **removed** property or definition, with all below it: `- format-removed: <kind> <path>:
//! <what brings an older project over>` (amendment 10); the line passes no other breaking change of that path, and none
//! of a path that stays, and the removal prints as `declared`. This line check
//! compares with the **newest** of those tags, since a release's cut empties the notes: what that release lacked
//! already, its own notes declared. The cut moves the lines to
//! the notes of the release, `docs/release-notes/<X.Y.Z>.md`, so the guard reads that file of the working tree's
//! version beside the unreleased notes, and a candidate passes before its final tag exists; a missing line is asked
//! for in that file once it exists. A new optional property and a new kind's schema are additive.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use serde_json::Value;

/// The release notes of the next release.
const RELEASE_NOTES: &str = "docs/release-notes/unreleased.md";
/// The release notes, one file `<X.Y.Z>.md` per release: they name the releases the tree knows.
const RELEASE_NOTES_DIR: &str = "docs/release-notes";
/// The published schemas of the file format, one folder per format.
const SCHEMAS_DIR: &str = "schemas";
/// The frozen copies of each released format's projects (ADR-0011 amendment 6).
const FIXTURES_DIR: &str = "fixtures/format";
/// The sixth surface's name.
const FORMAT_SURFACE: &str = "format";
/// What the guard says of a schema file, a property or a definition that is gone.
const REMOVED: &str = "removed";
/// The classes of a change, as its line and the summary print them.
const BREAKING: &str = "breaking";
/// A removal whose line the release notes hold: it passes.
const DECLARED: &str = "declared";
const ADDITIVE: &str = "additive";
/// The nesting depth up to which property paths are followed (a bound on hostile input).
const MAX_DEPTH: usize = 32;

/// The snapshot files of one side: path relative to the root to its text (LF line ends).
type Files = BTreeMap<String, String>;

/// One classified change.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Change {
    /// [`BREAKING`], [`DECLARED`] or [`ADDITIVE`].
    class: &'static str,
    surface: &'static str,
    item: String,
    what: String,
}

impl Change {
    fn line(&self) -> String {
        format!("{}: {} {}: {}", self.class, self.surface, self.item, self.what)
    }
}

/// What the guard found: the lines it prints and the failure lines (empty when it passes).
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Report {
    /// One line per change, then the summary.
    pub lines: Vec<String>,
    /// The failure text, one line per element; empty when the guard passes.
    pub failure: Vec<String>,
}

// ---------------------------------------------------------------------------------------------------------
// Entry points

/// `api-guard`. Each format is compared with its own release tags.
pub(crate) fn run(args: &[String], root: &Path) -> Result<bool> {
    if !args.is_empty() {
        bail!("usage: cargo xtask api-guard");
    }
    let report = guard(root)?;
    for line in &report.lines {
        println!("{line}");
    }
    for line in &report.failure {
        eprintln!("{line}");
    }
    Ok(report.failure.is_empty())
}

/// The guard of the working tree at `root` against the release tags.
fn guard(root: &Path) -> Result<Report> {
    let read = |path: &str| {
        std::fs::read_to_string(root.join(path))
            .unwrap_or_default()
            .replace("\r\n", "\n")
    };
    // The unreleased notes, and the notes of the working tree's own version: a release's cut moves the lines there,
    // so a missing line belongs in that file once it exists.
    let tree = tree_version(root);
    let tags = final_tags(root)?;
    let missing = untagged_releases(root, tree, &tags)?;
    if !missing.is_empty() {
        return Ok(Report {
            lines: Vec::new(),
            failure: missing,
        });
    }
    let mut notes_after = read(RELEASE_NOTES);
    let mut notes_file = RELEASE_NOTES.to_owned();
    let mut untagged = None;
    if let Some((x, y, z)) = tree {
        let own = format!("{RELEASE_NOTES_DIR}/{x}.{y}.{z}.md");
        notes_after.push('\n');
        notes_after.push_str(&read(&own));
        if root.join(&own).is_file() {
            notes_file = own;
            untagged = (!tags.contains(&format!("v{x}.{y}.{z}"))).then(|| {
                format!("v{x}.{y}.{z} has no tag here: taken as the release being cut, not compared")
            });
        }
    }
    let format = format_guard(root, tree, tags, (&notes_after, &notes_file))?;
    let mut lines: Vec<String> = format.changes.iter().map(Change::line).collect();
    let [breaking, declared, additive] = [BREAKING, DECLARED, ADDITIVE]
        .map(|class| format.changes.iter().filter(|c| c.class == class).count());
    lines.push(format!(
        "api-guard: {breaking} breaking, {declared} declared, {additive} additive"
    ));
    let summary = lines.len() - 1;
    lines.splice(summary..summary, format.notes.into_iter().chain(untagged));
    Ok(Report {
        lines,
        failure: format.failure,
    })
}

// ---------------------------------------------------------------------------------------------------------
// Reading the snapshots

/// The text of each of `paths` at the commit `rev` (LF line ends), read by one `git cat-file --batch`.
fn read_blobs(root: &Path, rev: &str, paths: &[&str]) -> Result<Files> {
    if paths.is_empty() {
        return Ok(Files::new());
    }
    let mut child = Command::new("git")
        .args(["cat-file", "--batch"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("starting `git cat-file --batch`")?;
    let input: String = paths.iter().map(|p| format!("{rev}:{p}\n")).collect();
    let mut stdin = child.stdin.take().context("the stdin of `git cat-file`")?;
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child
        .wait_with_output()
        .context("running `git cat-file --batch`")?;
    writer
        .join()
        .map_err(|_| anyhow::anyhow!("writing to `git cat-file --batch` panicked"))?
        .context("writing to `git cat-file --batch`")?;
    if !output.status.success() {
        bail!(
            "`git cat-file --batch` failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let mut files = Files::new();
    let mut rest: &[u8] = &output.stdout;
    for &path in paths {
        let end = rest
            .iter()
            .position(|b| *b == b'\n')
            .with_context(|| format!("`git cat-file` printed no header for {rev}:{path}"))?;
        let header = String::from_utf8_lossy(&rest[..end]).into_owned();
        rest = &rest[end + 1..];
        let size: usize = match header.split(' ').collect::<Vec<_>>()[..] {
            [_, "blob", size] => size
                .parse()
                .with_context(|| format!("`git cat-file` header `{header}`"))?,
            _ => bail!("`git cat-file` could not read {rev}:{path}: {header}"),
        };
        if rest.len() < size + 1 {
            bail!("`git cat-file` printed {rev}:{path} truncated");
        }
        let text =
            String::from_utf8(rest[..size].to_vec()).with_context(|| format!("{rev}:{path} is not UTF-8"))?;
        files.insert(path.to_owned(), text.replace("\r\n", "\n"));
        rest = &rest[size + 1..];
    }
    Ok(files)
}

// ---------------------------------------------------------------------------------------------------------
// Classification

/// A compact JSON text of a value.
fn compact(v: Option<&Value>) -> String {
    v.map_or_else(|| "nothing".to_owned(), Value::to_string)
}

fn push(
    out: &mut Vec<Change>,
    class: &'static str,
    surface: &'static str,
    item: impl Into<String>,
    what: impl Into<String>,
) {
    out.push(Change {
        class,
        surface,
        item: item.into(),
        what: what.into(),
    });
}

fn type_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|i| i.as_str().map_or_else(|| i.to_string(), str::to_owned))
            .collect::<Vec<_>>()
            .join(" or "),
        other => compact(other),
    }
}

/// The path that holds `path`: `a.b` → `a`, `a[]` → `a`, `a` → `""`.
fn parent(path: &str) -> &str {
    if let Some(p) = path.strip_suffix("[]") {
        return p;
    }
    path.rsplit_once('.').map_or("", |(p, _)| p)
}

// ---------------------------------------------------------------------------------------------------------
// The format surface

/// The guard's lines and failures of the `format` surface.
#[derive(Default)]
struct FormatReport {
    /// One classified change per item, as the other surfaces'.
    changes: Vec<Change>,
    /// A format that is not released: "nothing to compare".
    notes: Vec<String>,
    /// The failures, one line each.
    failure: Vec<String>,
}

/// The `format` surface: each format folder `schemas/<f>/` of the working tree or of a release, against every final
/// release tag whose tree holds `schemas/<f>/index.json` and whose version is not above the working tree's, with `notes`
/// the working tree's release notes and the file a missing line belongs in. Without such a tag the format is not
/// released and nothing is compared.
fn format_guard(
    root: &Path,
    tree: Option<(u64, u64, u64)>,
    tags: Vec<String>,
    notes: (&str, &str),
) -> Result<FormatReport> {
    let mut out = FormatReport::default();
    let mut releases: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for tag in tags {
        if tree.is_some_and(|v| tag_version(&tag).is_some_and(|t| t > v)) {
            continue;
        }
        let listed = crate::repo::git(root, &["ls-tree", "-r", "--name-only", &tag, "--", SCHEMAS_DIR])?;
        for f in listed.lines().filter_map(|p| {
            p.strip_prefix(SCHEMAS_DIR)?
                .strip_prefix('/')?
                .strip_suffix("/index.json")
        }) {
            releases.entry(f.to_owned()).or_default().push(tag.clone());
        }
    }
    let mut formats: BTreeSet<String> = releases.keys().cloned().collect();
    if let Ok(entries) = std::fs::read_dir(root.join(SCHEMAS_DIR)) {
        for entry in entries.flatten() {
            if entry.path().join("index.json").is_file() {
                formats.insert(entry.file_name().to_string_lossy().into_owned());
            }
        }
    }
    for f in formats {
        match releases.get(&f) {
            None => out
                .notes
                .push(format!("format {f}: not released; nothing to compare")),
            Some(tags) => compare_format(root, &f, tags, notes, &mut out)?,
        }
    }
    Ok(out)
}

/// The final release tags `v<X.Y.Z>` (no `-rc` or other suffix), oldest version first.
fn final_tags(root: &Path) -> Result<Vec<String>> {
    let listed = crate::repo::git(root, &["tag", "--list", "v*"])?;
    let mut tags: Vec<((u64, u64, u64), String)> = listed
        .lines()
        .filter_map(|t| Some((tag_version(t)?, t.to_owned())))
        .collect();
    tags.sort();
    Ok(tags.into_iter().map(|(_, t)| t).collect())
}

/// One failure per release that the tree has notes of (`docs/release-notes/<X.Y.Z>.md`), below its version `tree`, and
/// that has no tag among `tags`: the format cannot be compared with it. The tree's own version may be the release being
/// cut, whose tag comes last.
fn untagged_releases(root: &Path, tree: Option<(u64, u64, u64)>, tags: &[String]) -> Result<Vec<String>> {
    let mut releases = BTreeSet::new();
    match std::fs::read_dir(root.join(RELEASE_NOTES_DIR)) {
        Ok(entries) => {
            for entry in entries {
                let name = entry
                    .with_context(|| format!("reading {RELEASE_NOTES_DIR}"))?
                    .file_name();
                releases.extend(name.to_str().and_then(|n| version_of(n.strip_suffix(".md")?)));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e).with_context(|| format!("reading {RELEASE_NOTES_DIR}")),
    }
    Ok(releases
        .into_iter()
        .filter(|v| tree.is_none_or(|t| *v < t))
        .map(|(x, y, z)| (format!("v{x}.{y}.{z}"), format!("{RELEASE_NOTES_DIR}/{x}.{y}.{z}.md")))
        .filter(|(tag, _)| !tags.contains(tag))
        .map(|(tag, file)| {
            format!(
                "the release tag {tag} is missing in this clone ({file} names the release), so the format cannot be \
                 compared with it: run `git fetch --tags`"
            )
        })
        .collect())
}

/// The version of a final release tag `v<X.Y.Z>`; `None` for any other name.
fn tag_version(tag: &str) -> Option<(u64, u64, u64)> {
    version_of(tag.strip_prefix('v')?)
}

/// `X.Y.Z` as numbers; `None` for anything else (a pre-release suffix included).
fn version_of(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.split('.');
    let mut number = || -> Option<u64> {
        let p = parts.next()?;
        (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse().ok())?
    };
    let version = (number()?, number()?, number()?);
    parts.next().is_none().then_some(version)
}

/// The working tree's `[workspace.package].version` from its `Cargo.toml`; `None` without one that reads.
fn tree_version(root: &Path) -> Option<(u64, u64, u64)> {
    let text = std::fs::read_to_string(root.join("Cargo.toml")).ok()?;
    let doc: toml::Table = toml::from_str(&text).ok()?;
    let version = doc.get("workspace")?.get("package")?.get("version")?.as_str()?;
    version_of(version)
}

/// The schemas of the format folder `dir` and the release notes at `tag`.
fn format_blobs(root: &Path, dir: &str, tag: &str) -> Result<(Files, String)> {
    let listed = crate::repo::git(root, &["ls-tree", "-r", "--name-only", tag, "--", dir])?;
    let paths: Vec<&str> = listed
        .lines()
        .filter(|p| {
            p.strip_prefix(dir)
                .and_then(|rest| rest.strip_prefix('/'))
                .is_some_and(|name| !name.contains('/') && name.ends_with(".json"))
        })
        .chain([RELEASE_NOTES])
        .collect();
    let mut blobs = read_blobs(root, tag, &paths)?;
    let notes = blobs.remove(RELEASE_NOTES).unwrap_or_default();
    Ok((blobs, notes))
}

/// What changed in a format between one release and the working tree.
struct Since {
    /// Each change: whether it breaks, its item and what changed.
    changes: Vec<(bool, String, String)>,
    /// The new values of nodes that release holds, each `<kind> <path>` and the value.
    variants: Vec<(String, String)>,
    /// The unreleased notes as that release holds them.
    notes: String,
}

/// The index and every schema of the format `f` of the working tree against those of the release `tag`.
fn changes_since(root: &Path, f: &str, tag: &str) -> Result<Since> {
    let dir = format!("{SCHEMAS_DIR}/{f}");
    let (before, notes) = format_blobs(root, &dir, tag)?;
    let json = |text: &str, path: &str, side: &str| -> Result<Value> {
        serde_json::from_str(text).with_context(|| format!("parsing {path} of {side}"))
    };
    let (mut changes, mut variants) = (Vec::new(), Vec::new());
    for (path, text) in &before {
        let name = &path[dir.len() + 1..];
        let item = name.strip_suffix(".schema.json").unwrap_or(name);
        let after = match std::fs::read_to_string(root.join(path)) {
            Ok(after) => after,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                changes.push((true, item.to_owned(), REMOVED.to_owned()));
                continue;
            }
            Err(e) => return Err(e).with_context(|| format!("reading {path}")),
        };
        let (b, a) = (json(text, path, tag)?, json(&after, path, "the working tree")?);
        if name == "index.json" {
            index_changes(&b, &a, &mut changes);
        } else {
            node_changes(item, &b, &a, &mut changes, &mut variants);
        }
    }
    let new: BTreeSet<String> = std::fs::read_dir(root.join(&dir))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json") && !before.contains_key(&format!("{dir}/{name}")))
        .collect();
    for name in new {
        let item = name.strip_suffix(".schema.json").unwrap_or(&name).to_owned();
        changes.push((false, item, "added".to_owned()));
    }
    Ok(Since {
        changes,
        variants,
        notes,
    })
}

/// The format `f` of the working tree against its release `tags`, oldest first: the index and every schema against
/// each, a change named once, with the oldest release it is a change from; a new value and a removal's line against the
/// newest and its notes, a missing line named with the file it belongs in (`notes_file`); the frozen fixture against
/// the oldest.
fn compare_format(
    root: &Path,
    f: &str,
    tags: &[String],
    (notes_after, notes_file): (&str, &str),
    out: &mut FormatReport,
) -> Result<()> {
    let mut changes: Vec<(&str, (bool, String, String))> = Vec::new();
    let mut named = BTreeSet::new();
    let mut newest = None;
    for tag in tags {
        let since = changes_since(root, f, tag)?;
        for change in &since.changes {
            if named.insert(change.clone()) {
                changes.push((tag, change.clone()));
            }
        }
        newest = Some((tag, since));
    }
    let (Some(oldest), Some((line_tag, since_line))) = (tags.first(), newest) else {
        return Ok(());
    };
    let gained: BTreeSet<&str> = since_line.notes.lines().collect();
    let added: Vec<&str> = notes_after.lines().filter(|l| !gained.contains(l)).collect();
    // The removals that need their line now; an earlier one had it in the notes of the release that made it.
    let undeclared: BTreeSet<String> = {
        let now = removed_nodes(&since_line.changes);
        // A line speaks for the removed node it names and for what is below it.
        let declared: Vec<&str> = (added.iter())
            .filter_map(|l| l.strip_prefix("- format-removed: ")?.split_once(": "))
            .filter(|(item, how)| now.contains(*item) && !how.trim().is_empty())
            .map(|(item, _)| item)
            .collect();
        let covered = |item: &str| {
            (declared.iter())
                .filter_map(|d| item.strip_prefix(d))
                .any(|below| below.is_empty() || below.starts_with(['.', '[', '{']))
        };
        now.iter().filter(|item| !covered(item)).cloned().collect()
    };
    for (tag, (breaking, item, what)) in changes {
        let removal = what == REMOVED && item.contains(' ');
        let class = match (breaking, removal && !undeclared.contains(&item)) {
            (false, _) => ADDITIVE,
            (true, true) => DECLARED,
            (true, false) => BREAKING,
        };
        if class == BREAKING {
            let ending = if removal {
                format!(
                    "it, or what holds it, needs the line \"- format-removed: <kind> <path>: <what brings an older \
                     project over>\" in {notes_file} (ADR-0011 amendment 10)"
                )
            } else {
                "a released format changes only additively (ADR-0011 amendment 6)".to_owned()
            };
            out.failure
                .push(format!("format {f}: {item}: {what} since {tag}; {ending}"));
        }
        push(
            &mut out.changes,
            class,
            FORMAT_SURFACE,
            format!("{f} {item}"),
            what,
        );
    }
    for (item, value) in since_line.variants {
        let line = format!("- format-variant: {item} {value}");
        let covered = added.iter().any(|l| {
            l.trim_end()
                .strip_prefix(&line)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        });
        if !covered {
            out.failure.push(format!(
                "format {f}: {item}: the new value {value} since {line_tag} needs the line \"{line}\" in {notes_file}"
            ));
        }
    }
    // The frozen copy: every byte of `fixtures/format/<f>/<project>/`, its `.expected` folders aside.
    let fixtures = format!("{FIXTURES_DIR}/{f}");
    let diff = crate::repo::git(
        root,
        &["diff", "--name-only", "--no-renames", oldest, "--", &fixtures],
    )?;
    let new = crate::repo::git(
        root,
        &["ls-files", "--others", "--exclude-standard", "--", &fixtures],
    )?;
    let changed: BTreeSet<&str> = diff.lines().chain(new.lines()).collect();
    for path in changed {
        let below = path
            .strip_prefix(fixtures.as_str())
            .and_then(|r| r.strip_prefix('/'));
        if below.is_some_and(|b| !b.split('/').next().is_some_and(|p| p.ends_with(".expected"))) {
            push(
                &mut out.changes,
                BREAKING,
                FORMAT_SURFACE,
                format!("{f} {path}"),
                "changed",
            );
            out.failure.push(format!(
                "format {f}: {path} changed since {oldest}; a released format's fixture never changes"
            ));
        }
    }
    Ok(())
}

/// The properties and definitions removed among `changes`, each `<kind> <path>`: a removed schema file is its kind
/// alone, and no line declares it.
fn removed_nodes(changes: &[(bool, String, String)]) -> BTreeSet<String> {
    (changes.iter())
        .filter(|(_, item, what)| what == REMOVED && item.contains(' '))
        .map(|(_, item, _)| item.clone())
        .collect()
}

/// The changes of the format's `index.json`: its `format`, and each kind's `file`, `rank`, `v` and `schema` break (but a
/// reserved kind that gains its `v` and schema, as a new kind's schema, and a changed `status`); a kind removed breaks,
/// a kind added does not.
fn index_changes(before: &Value, after: &Value, out: &mut Vec<(bool, String, String)>) {
    if before.get("format") != after.get("format") {
        out.push((
            true,
            "index.json".to_owned(),
            format!(
                "format changed from {} to {}",
                compact(before.get("format")),
                compact(after.get("format"))
            ),
        ));
    }
    let kinds = |v: &Value| -> BTreeMap<String, Value> {
        v.get("kinds")
            .and_then(Value::as_array)
            .map(|ks| {
                ks.iter()
                    .map(|k| {
                        (
                            k.get("kind").and_then(Value::as_str).unwrap_or("").to_owned(),
                            k.clone(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let (b, a) = (kinds(before), kinds(after));
    for (kind, k) in &b {
        let Some(nk) = a.get(kind) else {
            out.push((true, kind.clone(), "removed from index.json".to_owned()));
            continue;
        };
        for key in ["file", "rank", "v", "schema", "status"] {
            let (old, new) = (k.get(key), nk.get(key));
            if old != new {
                let breaking = match key {
                    "file" | "rank" => true,
                    "status" => false,
                    _ => !old.is_none_or(Value::is_null),
                };
                out.push((
                    breaking,
                    kind.clone(),
                    format!("{key} changed from {} to {}", compact(old), compact(new)),
                ));
            }
        }
    }
    for kind in a.keys().filter(|k| !b.contains_key(*k)) {
        out.push((false, kind.clone(), "added to index.json".to_owned()));
    }
}

/// One node of a format schema: its type, whether it is required, its values (`enum` values, `const`, and the `oneOf`
/// and `anyOf` branches), its constraint keywords and whether it has an `enum` or a `const`.
#[derive(Default)]
struct FormatNode {
    ty: Option<String>,
    required: bool,
    values: BTreeSet<String>,
    constraints: BTreeMap<&'static str, String>,
    enumerated: Option<&'static str>,
    /// A `oneOf` or `anyOf` branch's own constraints, at `<path>|<branch>`: the branch itself is the
    /// node's value, so only its constraints are compared here.
    branch: bool,
    /// Its schema as [`schema_form`] gives it; `None` for a branch's constraints.
    form: Option<Value>,
    /// What a file that leaves it out reads, where the schema says so (`default`).
    default: Option<String>,
}

impl FormatNode {
    /// Whether any value is allowed here: a schema that says nothing.
    fn allows_any(&self) -> bool {
        (self.form.as_ref())
            .is_some_and(|f| *f == Value::Bool(true) || f.as_object().is_some_and(|m| m.is_empty()))
    }

    /// Whether every value of `old` is one here: any value is, or one of the branches is `old`'s own schema.
    fn accepts(&self, old: &FormatNode) -> bool {
        self.allows_any()
            || ["oneOf", "anyOf"]
                .iter()
                .filter_map(|key| self.form.as_ref()?.get(key)?.as_array())
                .flatten()
                .any(|branch| Some(branch) == old.form.as_ref())
    }

    /// Its type in words: the type itself, the branches of a union, or any value.
    fn type_word(&self) -> String {
        match &self.ty {
            Some(ty) => ty.clone(),
            None if self.allows_any() => "any value".to_owned(),
            None if self.values.is_empty() => compact(self.form.as_ref()),
            None => self.values.iter().cloned().collect::<Vec<_>>().join(" or "),
        }
    }
}

/// `schema` without what says nothing of the values it allows (the texts, `default` and `examples`), at every depth.
fn schema_form(schema: &Value) -> Value {
    match schema {
        Value::Object(map) => (map.iter())
            .filter(|(key, _)| !["title", "description", "default", "examples"].contains(&key.as_str()))
            .map(|(key, v)| {
                // The keys below `properties` are the members' names, whatever they are called.
                let v = match v.as_object().filter(|_| key == "properties") {
                    Some(members) => (members.iter())
                        .map(|(name, member)| (name.clone(), schema_form(member)))
                        .collect(),
                    None => schema_form(v),
                };
                (key.clone(), v)
            })
            .collect(),
        Value::Array(items) => items.iter().map(schema_form).collect(),
        other => other.clone(),
    }
}

/// The constraint keywords the format guard compares: any change to one breaks.
const CONSTRAINTS: [&str; 15] = [
    "format",
    "minimum",
    "exclusiveMinimum",
    "maximum",
    "exclusiveMaximum",
    "minLength",
    "maxLength",
    "minItems",
    "maxItems",
    "pattern",
    "additionalProperties",
    "uniqueItems",
    "minProperties",
    "maxProperties",
    "propertyNames",
];

/// Notes the [`CONSTRAINTS`] keywords of `node` in `entry`, a schema as `a schema` (its content is walked).
fn note_constraints(node: &Value, entry: &mut FormatNode) {
    for key in CONSTRAINTS {
        if let Some(v) = node.get(key) {
            let word = if v.is_object() {
                "a schema".to_owned()
            } else {
                compact(Some(v))
            };
            entry.constraints.insert(key, word);
        }
    }
}

/// `before` with each `$defs` definition that `after` holds under a new name, its content unchanged, renamed to that
/// name, every local `$ref` to it with it: a rename alone is no change.
fn renamed_defs(before: &Value, after: &Value) -> Value {
    fn rewrite(v: &mut Value, renames: &BTreeMap<String, String>) {
        match v {
            Value::Object(map) => {
                if let Some(Value::String(r)) = map.get_mut("$ref")
                    && let Some(new) = r.strip_prefix("#/$defs/").and_then(|n| renames.get(n))
                {
                    *r = format!("#/$defs/{new}");
                }
                map.values_mut().for_each(|child| rewrite(child, renames));
            }
            Value::Array(items) => items.iter_mut().for_each(|i| rewrite(i, renames)),
            _ => {}
        }
    }
    let mut out = before.clone();
    let (Some(old), Some(new)) = (
        before.get("$defs").and_then(Value::as_object),
        after.get("$defs").and_then(Value::as_object),
    ) else {
        return out;
    };
    let renames: BTreeMap<String, String> = old
        .iter()
        .filter(|(name, _)| !new.contains_key(*name))
        .filter_map(|(name, def)| {
            new.iter()
                .find(|(n, d)| !old.contains_key(*n) && *d == def)
                .map(|(n, _)| (name.clone(), n.clone()))
        })
        .collect();
    if renames.is_empty() {
        return out;
    }
    if let Some(defs) = out.get_mut("$defs").and_then(Value::as_object_mut) {
        for (from, to) in &renames {
            if let Some(def) = defs.remove(from) {
                defs.insert(to.clone(), def);
            }
        }
    }
    rewrite(&mut out, &renames);
    out
}

/// The nodes of a format schema by property path (`a.b`, `a[]`, from the top level `""` and from each `$defs` entry
/// by its name), as the other surfaces name them.
fn format_nodes(schema: &Value) -> BTreeMap<String, FormatNode> {
    let mut nodes = BTreeMap::new();
    format_walk(schema, "", &mut nodes, 0);
    if let Some(defs) = schema.get("$defs").and_then(Value::as_object) {
        for (name, def) in defs {
            format_walk(def, name, &mut nodes, 0);
        }
    }
    nodes
}

/// A value as the guard names it: a string bare, anything else as JSON.
fn value_word(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

/// A `oneOf` or `anyOf` branch as the guard names it: its `const`, the definition its `$ref` names, `{<members>}` for an
/// object, else its type.
fn branch_word(b: &Value) -> String {
    if let Some(c) = b.get("const") {
        return value_word(c);
    }
    if let Some(r) = b.get("$ref").and_then(Value::as_str) {
        return r.rsplit('/').next().unwrap_or(r).to_owned();
    }
    if let Some(props) = b.get("properties").and_then(Value::as_object) {
        return format!("{{{}}}", props.keys().cloned().collect::<Vec<_>>().join(","));
    }
    match b.get("type") {
        Some(t) => type_text(Some(t)),
        None => compact(Some(b)),
    }
}

fn format_walk(node: &Value, path: &str, nodes: &mut BTreeMap<String, FormatNode>, depth: usize) {
    if depth >= MAX_DEPTH {
        return;
    }
    let entry = nodes.entry(path.to_owned()).or_default();
    entry.form.get_or_insert_with(|| schema_form(node));
    if entry.default.is_none() {
        entry.default = node.get("default").map(Value::to_string);
    }
    if entry.ty.is_none() {
        entry.ty = match (node.get("type"), node.get("$ref").and_then(Value::as_str)) {
            (Some(t), _) => Some(type_text(Some(t))),
            (None, Some(r)) => Some(r.rsplit('/').next().unwrap_or(r).to_owned()),
            (None, None) => None,
        };
    }
    if let Some(values) = node.get("enum").and_then(Value::as_array) {
        entry.values.extend(values.iter().map(value_word));
        entry.enumerated = Some("enum");
    }
    if let Some(c) = node.get("const") {
        entry.values.insert(value_word(c));
        entry.enumerated.get_or_insert("const");
    }
    note_constraints(node, entry);
    for key in ["oneOf", "anyOf"] {
        if let Some(branches) = node.get(key).and_then(Value::as_array) {
            nodes
                .entry(path.to_owned())
                .or_default()
                .values
                .extend(branches.iter().map(branch_word));
            // The members of an object branch are the node's own; its constraints are its own item.
            for b in branches.iter().filter(|b| b.get("const").is_none()) {
                let branch = nodes.entry(format!("{path}|{}", branch_word(b))).or_default();
                branch.branch = true;
                note_constraints(b, branch);
                format_members(b, path, nodes, depth + 1);
            }
        }
    }
    format_members(node, path, nodes, depth);
}

/// The `properties`, `items`, `prefixItems` (`a[0]`), a map's value schema (`additionalProperties` as a schema, `a{}`)
/// and its key schema (`propertyNames`, `a{key}`) of `node` at `path`.
fn format_members(node: &Value, path: &str, nodes: &mut BTreeMap<String, FormatNode>, depth: usize) {
    if let Some(props) = node.get("properties").and_then(Value::as_object) {
        let required: BTreeSet<&str> = node
            .get("required")
            .and_then(Value::as_array)
            .map(|r| r.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        for (name, prop) in props {
            let child = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}.{name}")
            };
            format_walk(prop, &child, nodes, depth + 1);
            if required.contains(name.as_str()) {
                nodes.entry(child).or_default().required = true;
            }
        }
    }
    if let Some(items) = node
        .get("items")
        .filter(|i| i.is_object() || **i == Value::Bool(true))
    {
        format_walk(items, &format!("{path}[]"), nodes, depth + 1);
    }
    if let Some(prefix) = node.get("prefixItems").and_then(Value::as_array) {
        for (i, item) in prefix.iter().enumerate() {
            format_walk(item, &format!("{path}[{i}]"), nodes, depth + 1);
        }
    }
    if let Some(values) = node.get("additionalProperties").filter(|v| v.is_object()) {
        format_walk(values, &format!("{path}{{}}"), nodes, depth + 1);
    }
    if let Some(names) = node.get("propertyNames").filter(|v| v.is_object()) {
        format_walk(names, &format!("{path}{{key}}"), nodes, depth + 1);
    }
}

/// The changes of one schema of kind `kind`: a node removed, retyped or newly required breaks, a value removed breaks;
/// a new value of a node that both sides hold is additive and goes into `variants` (it needs its release-note line).
fn node_changes(
    kind: &str,
    before: &Value,
    after: &Value,
    out: &mut Vec<(bool, String, String)>,
    variants: &mut Vec<(String, String)>,
) {
    let (b, a) = (format_nodes(&renamed_defs(before, after)), format_nodes(after));
    let item = |path: &str| {
        if path.is_empty() {
            kind.to_owned()
        } else {
            format!("{kind} {path}")
        }
    };
    for (path, node) in &b {
        let Some(new) = a.get(path) else {
            // A branch removed is its node's value removed, reported there.
            if !node.branch {
                out.push((true, item(path), REMOVED.to_owned()));
            }
            continue;
        };
        let retyped = match (&node.ty, &new.ty) {
            (Some(ty), Some(new_ty)) => ty != new_ty,
            // A first `enum` or `const` and a removed branch are reported below.
            (Some(_), None) => new.enumerated.is_none() && !new.accepts(node),
            (None, Some(_)) => node.values.is_empty(),
            (None, None) => node.allows_any() && !new.allows_any() && new.enumerated.is_none(),
        };
        if retyped || (node.ty.is_some() && new.allows_any()) {
            let what = format!("type changed from {} to {}", node.type_word(), new.type_word());
            out.push((retyped, item(path), what));
        }
        match (node.required, new.required) {
            (false, true) => out.push((true, item(path), "newly required".to_owned())),
            (true, false) => out.push((false, item(path), "no longer required".to_owned())),
            _ => {}
        }
        // An older file that leaves the member out reads another value; one that had to hold it never does.
        match (&node.default, &new.default) {
            (Some(old), Some(now)) if old != now => {
                out.push((true, item(path), format!("default changed from {old} to {now}")));
            }
            (Some(old), None) => out.push((true, item(path), format!("default {old} removed"))),
            (None, Some(now)) => out.push((!node.required, item(path), format!("default {now} added"))),
            _ => {}
        }
        // A constraint added, removed or changed, and a first `enum` or `const`, break either old files
        // or old readers.
        let keys: BTreeSet<&str> = node
            .constraints
            .keys()
            .chain(new.constraints.keys())
            .copied()
            .collect();
        for key in keys {
            let what = match (node.constraints.get(key), new.constraints.get(key)) {
                (Some(old), Some(now)) if old == now => continue,
                (Some(old), Some(now)) => format!("{key} changed from {old} to {now}"),
                (None, Some(now)) => format!("{key} {now} added"),
                (Some(old), None) => format!("{key} {old} removed"),
                (None, None) => continue,
            };
            out.push((true, item(path), what));
        }
        if let (None, Some(kind)) = (node.enumerated, new.enumerated) {
            out.push((true, item(path), format!("{kind} added")));
            continue;
        }
        for value in node.values.difference(&new.values) {
            out.push((true, item(path), format!("value {value} removed")));
        }
        for value in new.values.difference(&node.values) {
            out.push((false, item(path), format!("value {value} added")));
            variants.push((item(path), value.clone()));
        }
    }
    // A member required by a new object branch alone (the tag of a new externally tagged variant, `{underlay}`) is
    // that variant's, which old files never hold: the variant is the new value reported above.
    let of_new_branch = |path: &str| {
        let (at, name) = (parent(path), path.rsplit('.').next().unwrap_or(path));
        a.iter().any(|(k, n)| {
            n.branch
                && !b.contains_key(k)
                && k.strip_prefix(at)
                    .and_then(|r| r.strip_prefix("|{"))
                    .and_then(|r| r.strip_suffix('}'))
                    .is_some_and(|members| members.split(',').any(|m| m == name))
        })
    };
    for (path, node) in a.iter().filter(|(p, n)| !b.contains_key(*p) && !n.branch) {
        if node.required && b.contains_key(parent(path)) && !of_new_branch(path) {
            out.push((true, item(path), "added as required".to_owned()));
        } else {
            out.push((false, item(path), "added".to_owned()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A new externally tagged variant is its enum's new value, additive; its tag is required by its own branch only.
    /// A member a branch both sides hold newly requires still breaks.
    #[test]
    fn a_new_externally_tagged_variant_is_additive() {
        let kind = |branches: Value| json!({"$defs": {"Kind": {"oneOf": branches}}});
        let tagged =
            |tag: &str| json!({"type": "object", "properties": {tag: {"type": "object"}}, "required": [tag]});
        let before = kind(json!([tagged("graphic")]));
        let after = kind(json!([tagged("graphic"), tagged("underlay")]));
        let (mut out, mut variants) = (Vec::new(), Vec::new());
        node_changes("page_item", &before, &after, &mut out, &mut variants);
        assert!(out.iter().all(|(breaking, _, _)| !breaking), "{out:?}");
        assert_eq!(variants, [("page_item Kind".to_owned(), "{underlay}".to_owned())]);
        let widened = |required: Value| {
            kind(json!([{"type": "object", "properties": {"graphic": {}, "fill": {}}, "required": required}]))
        };
        let mut out = Vec::new();
        node_changes(
            "page_item",
            &widened(json!(["graphic"])),
            &widened(json!(["graphic", "fill"])),
            &mut out,
            &mut Vec::new(),
        );
        assert!(
            out.iter()
                .any(|(breaking, _, what)| *breaking && what == "newly required"),
            "{out:?}"
        );
    }

    use crate::repo::Scratch;

    impl Scratch {
        fn write_json(&self, rel: &str, value: &Value) {
            self.write(
                rel,
                &format!("{}\n", serde_json::to_string_pretty(value).unwrap()),
            );
        }

        fn remove_file(&self, rel: &str) {
            std::fs::remove_file(self.dir.join(rel)).unwrap();
        }
    }

    const NOTES_WITHOUT: &str = "# Unreleased changes\n";

    /// The released format of the `format` tests: an index of three kinds (one reserved), two schemas, and the frozen
    /// copy of a project with its expected folder.
    fn format_state(s: &Scratch) {
        s.write_json(
            "schemas/0.1/index.json",
            &json!({"format": "0.1", "kinds": [
                {"file": "devices.jsonl", "kind": "device", "rank": 30, "schema": "device.schema.json",
                    "status": "implemented", "v": 1},
                {"file": "project.jsonl", "kind": "medium", "rank": 14, "schema": null, "status": "reserved", "v": null},
                {"file": "pins.jsonl", "kind": "pin", "rank": 31, "schema": "pin.schema.json", "status": "implemented",
                    "v": 1}
            ]}),
        );
        s.write_json("schemas/0.1/device.schema.json", &device_schema(|_| {}));
        s.write_json(
            "schemas/0.1/pin.schema.json",
            &json!({"type": "object", "properties": {"n": {"type": "integer"}}}),
        );
        s.write(
            "fixtures/format/0.1/p.ew/manifest.json",
            "{\"format\": \"0.1\"}\n",
        );
        s.write(
            "fixtures/format/0.1/p.ew.expected/manifest.json",
            "{\"format\": \"0.1\"}\n",
        );
        s.write(RELEASE_NOTES, NOTES_WITHOUT);
    }

    /// The device schema of [`format_state`], changed by `edit`.
    fn device_schema(edit: impl FnOnce(&mut Value)) -> Value {
        let mut schema = json!({"type": "object", "required": ["tag"],
            "properties": {"tag": {"type": "string"}, "note": {"type": "string"}, "side": {"$ref": "#/$defs/Side"},
                "mode": {"type": "string", "enum": ["a", "b"]}},
            "$defs": {"Side": {"oneOf": [{"const": "left", "type": "string"}, {"const": "right", "type": "string"},
                {"type": "object", "properties": {"at": {"type": "integer"}}, "required": ["at"]}]}}});
        edit(&mut schema);
        schema
    }

    /// The guard of the second commit of `s` against its first, `base`.
    fn format_report(s: &Scratch) -> Report {
        s.commit("change");
        guard(&s.dir).unwrap()
    }

    /// Without a final release tag (a candidate's `-rc` tag is none) the format is not released:
    /// the guard says so and passes, whatever changed.
    #[test]
    fn a_format_without_a_release_tag_is_not_compared() {
        let s = Scratch::new("format-unreleased");
        format_state(&s);
        s.commit("base");
        s.git(&["tag", "v0.1.0-rc.1"]);
        s.remove_file("schemas/0.1/pin.schema.json");
        s.write("fixtures/format/0.1/p.ew/manifest.json", "{}\n");
        let report = format_report(&s);
        assert_eq!(
            report,
            Report {
                lines: vec![
                    "format 0.1: not released; nothing to compare".to_owned(),
                    "api-guard: 0 breaking, 0 declared, 0 additive".to_owned(),
                ],
                failure: vec![],
            }
        );
    }

    /// Every release below the tree's version that the tree has notes of needs its tag: one the clone lacks fails with
    /// its name, and so does a clone without any. The release being cut has none yet, and a later one is not asked for.
    #[test]
    fn a_release_without_its_tag_fails() {
        let rows: [(&str, &str, &[&str], &[&str]); 5] = [
            ("all", "0.3.0", &["v0.1.0", "v0.2.0"], &[]),
            ("one-missing", "0.3.0", &["v0.1.0"], &["v0.2.0"]),
            ("candidate-only", "0.3.0", &["v0.1.0", "v0.2.0-rc.1"], &["v0.2.0"]),
            ("none", "0.3.0", &[], &["v0.1.0", "v0.2.0"]),
            ("older-tree", "0.2.0", &["v0.1.0"], &[]),
        ];
        let mut wrong = Vec::new();
        for (name, version, tags, missing) in rows {
            let s = Scratch::new(&format!("format-tags-{name}"));
            format_state(&s);
            for release in ["0.1.0", "0.2.0", "0.3.0"] {
                s.write(&format!("docs/release-notes/{release}.md"), "# Notes\n");
            }
            s.write(
                "Cargo.toml",
                &format!("[workspace.package]\nversion = \"{version}\"\n"),
            );
            s.commit("base");
            for tag in tags {
                s.git(&["tag", tag]);
            }
            let failure = guard(&s.dir).unwrap().failure;
            let named = failure.len() == missing.len()
                && (failure.iter().zip(missing)).all(|(line, tag)| {
                    line.contains(&format!(" {tag} ")) && line.contains("`git fetch --tags`")
                });
            if !named {
                wrong.push(format!("{name}: {failure:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Against the release tag `v0.1.0` each breaking change of the list fails with S5, a new value
    /// without its `- format-variant:` line with S6 (with it, it passes), a changed fixture with S7; a new optional
    /// property, a reserved kind's new schema and a changed expected folder pass. A change is named with
    /// the oldest final tag it is a change from; the line check reads the newest.
    #[test]
    fn a_released_format_changes_only_additively() {
        let s = Scratch::new("format-released");
        format_state(&s);
        s.commit("base");
        s.git(&["tag", "v0.1.0-rc.1"]);
        s.git(&["tag", "v0.1.0"]);
        s.write("README.md", "later\n");
        s.commit("later");
        s.git(&["tag", "v0.2.0"]);
        s.write_json(
            "schemas/0.1/index.json",
            &json!({"format": "0.2", "kinds": [
                {"file": "devices.jsonl", "kind": "device", "rank": 32, "schema": "device.schema.json",
                    "status": "implemented", "v": 1},
                {"file": "project.jsonl", "kind": "medium", "rank": 14, "schema": "medium.schema.json",
                    "status": "implemented", "v": 1}
            ]}),
        );
        s.write_json("schemas/0.1/medium.schema.json", &json!({"type": "object"}));
        s.remove_file("schemas/0.1/pin.schema.json");
        s.write_json(
            "schemas/0.1/device.schema.json",
            &device_schema(|d| {
                let props = d["properties"].as_object_mut().unwrap();
                props.remove("note");
                props.insert("tag".to_owned(), json!({"type": "integer"}));
                props.insert("mode".to_owned(), json!({"type": "string", "enum": ["a", "c"]}));
                props.insert("extra".to_owned(), json!({"type": "string"}));
                props.insert("level".to_owned(), json!({"type": "integer"}));
                d["required"] = json!(["tag", "level"]);
                d["$defs"]["Side"]["oneOf"][1] = json!({"const": "up", "type": "string"});
            }),
        );
        s.write(
            "fixtures/format/0.1/p.ew/manifest.json",
            "{\"format\": \"0.2\"}\n",
        );
        s.write(
            "fixtures/format/0.1/p.ew.expected/manifest.json",
            "{\"format\": \"0.2\"}\n",
        );
        s.write(
            RELEASE_NOTES,
            "# Unreleased changes\n\n- format-variant: device Side up (a new side)\n",
        );
        let report = format_report(&s);
        let lines = [
            "breaking: format 0.1 device Side: value right removed",
            "additive: format 0.1 device Side: value up added",
            "breaking: format 0.1 device mode: value b removed",
            "additive: format 0.1 device mode: value c added",
            "breaking: format 0.1 device note: removed",
            "breaking: format 0.1 device tag: type changed from string to integer",
            "additive: format 0.1 device extra: added",
            "breaking: format 0.1 device level: added as required",
            "breaking: format 0.1 index.json: format changed from \"0.1\" to \"0.2\"",
            "breaking: format 0.1 device: rank changed from 30 to 32",
            "additive: format 0.1 medium: v changed from null to 1",
            "additive: format 0.1 medium: schema changed from null to \"medium.schema.json\"",
            "additive: format 0.1 medium: status changed from \"reserved\" to \"implemented\"",
            "breaking: format 0.1 pin: removed from index.json",
            "breaking: format 0.1 pin: removed",
            "additive: format 0.1 medium: added",
            "breaking: format 0.1 fixtures/format/0.1/p.ew/manifest.json: changed",
            "api-guard: 10 breaking, 0 declared, 7 additive",
        ];
        let s5 = |item: &str, what: &str| {
            format!(
                "format 0.1: {item}: {what} since v0.1.0; a released format changes only additively (ADR-0011 amendment 6)"
            )
        };
        assert_eq!(
            report,
            Report {
                lines: lines.map(str::to_owned).to_vec(),
                failure: vec![
                    s5("device Side", "value right removed"),
                    s5("device mode", "value b removed"),
                    undeclared("note"),
                    s5("device tag", "type changed from string to integer"),
                    s5("device level", "added as required"),
                    s5("index.json", "format changed from \"0.1\" to \"0.2\""),
                    s5("device", "rank changed from 30 to 32"),
                    s5("pin", "removed from index.json"),
                    s5("pin", "removed"),
                    "format 0.1: device mode: the new value c since v0.2.0 needs the line \"- format-variant: device \
                     mode c\" in docs/release-notes/unreleased.md"
                        .to_owned(),
                    "format 0.1: fixtures/format/0.1/p.ew/manifest.json changed since v0.1.0; a released format's \
                     fixture never changes"
                        .to_owned(),
                ],
            }
        );
    }

    /// A new value with its line, a new optional property and a changed expected folder pass.
    #[test]
    fn a_new_value_with_its_line_and_a_new_optional_property_pass() {
        let s = Scratch::new("format-additive");
        format_state(&s);
        s.commit("base");
        s.git(&["tag", "v0.1.0"]);
        s.write_json(
            "schemas/0.1/device.schema.json",
            &device_schema(|d| {
                let props = d["properties"].as_object_mut().unwrap();
                props.insert(
                    "mode".to_owned(),
                    json!({"type": "string", "enum": ["a", "b", "c"]}),
                );
                props.insert("extra".to_owned(), json!({"type": "string"}));
            }),
        );
        s.write("fixtures/format/0.1/p.ew.expected/manifest.json", "{}\n");
        s.write(
            RELEASE_NOTES,
            "# Unreleased changes\n\n- format-variant: device mode c (FT-0, a third mode)\n",
        );
        let report = format_report(&s);
        assert_eq!(
            report,
            Report {
                lines: [
                    "additive: format 0.1 device mode: value c added",
                    "additive: format 0.1 device extra: added",
                    "api-guard: 0 breaking, 0 declared, 2 additive",
                ]
                .map(str::to_owned)
                .to_vec(),
                failure: vec![],
            }
        );
    }

    /// The schema `edit` makes of the released one, with `line` in the unreleased notes: what the guard says.
    fn with_line(name: &str, edit: impl Fn(&mut Value), line: &str) -> (Scratch, Report) {
        let s = Scratch::new(name);
        format_state(&s);
        s.commit("base");
        s.git(&["tag", "v0.1.0"]);
        s.write_json("schemas/0.1/device.schema.json", &device_schema(edit));
        s.write(RELEASE_NOTES, &format!("{NOTES_WITHOUT}\n{line}\n"));
        let report = format_report(&s);
        (s, report)
    }

    /// The property `side` and its definition `Side`, a union with a member of its own, taken out.
    fn without_side(d: &mut Value) {
        d["properties"].as_object_mut().unwrap().remove("side");
        d["$defs"].as_object_mut().unwrap().remove("Side");
    }

    /// The failure of the removed `item` of the kind `device` that no line declares.
    fn undeclared(item: &str) -> String {
        format!(
            "format 0.1: device {item}: removed since v0.1.0; it, or what holds it, needs the line \"- \
             format-removed: <kind> <path>: <what brings an older project over>\" in {RELEASE_NOTES} (ADR-0011 \
             amendment 10)"
        )
    }

    const SIDE_GONE: &str = "- format-removed: device side: read and left out\n\
         - format-removed: device Side: gone with `side`";

    /// A property and a definition whose removal is declared pass, the definition's members with it, and the report
    /// names each as declared, not as breaking. The release that carries the lines empties the notes: the removal passes after it too.
    #[test]
    fn a_declared_removal_passes() {
        let (s, report) = with_line("format-removed", without_side, SIDE_GONE);
        assert_eq!(report.failure, Vec::<String>::new());
        for item in ["side", "Side", "Side.at"] {
            let line = format!("declared: format 0.1 device {item}: removed");
            assert!(report.lines.contains(&line), "{item}: {:?}", report.lines);
        }
        let summary = report.lines.last().map(String::as_str);
        assert_eq!(summary, Some("api-guard: 0 breaking, 3 declared, 0 additive"));
        s.git(&["tag", "v0.2.0"]);
        s.write(RELEASE_NOTES, NOTES_WITHOUT);
        assert_eq!(format_report(&s).failure, Vec::<String>::new());
    }

    /// The same removal fails without its lines, with the line of the property alone, with one that does not say what
    /// brings an older project over, and with one that names a member below the definition.
    #[test]
    fn an_undeclared_removal_fails() {
        for (name, line, fails) in [
            ("none", "", &["Side", "Side.at", "side"][..]),
            (
                "one",
                "- format-removed: device side: read and left out",
                &["Side", "Side.at"],
            ),
            (
                "no-reason",
                "- format-removed: device side",
                &["Side", "Side.at", "side"],
            ),
            (
                "below",
                "- format-removed: device Side.at: left out",
                &["Side", "side"],
            ),
        ] {
            let (_s, report) = with_line(&format!("format-removed-{name}"), without_side, line);
            let expected: Vec<String> = fails.iter().map(|item| undeclared(item)).collect();
            assert_eq!(report.failure, expected, "{name}");
        }
    }

    /// A `format-removed` line passes nothing but a removal: a changed type, a new required member, a changed
    /// constraint, a value taken from a property that stays, and a changed frozen copy fail beside their lines.
    #[test]
    fn a_line_for_a_removal_passes_no_other_change() {
        type Edit = fn(&mut Value);
        let edits: [(&str, &str, Edit); 4] = [
            ("type", "device note", |d| {
                d["properties"]["note"]["type"] = json!("integer");
            }),
            ("required", "device note", |d| {
                d["required"] = json!(["tag", "note"]);
            }),
            ("constraint", "device note", |d| {
                d["properties"]["note"]["maxLength"] = json!(40);
            }),
            ("value", "device mode", |d| {
                d["properties"]["mode"]["enum"] = json!(["a"]);
            }),
        ];
        for (name, item, edit) in edits {
            let line =
                format!("- format-removed: {item}: read and left out\n- format-removed: {item} b: the same");
            let (_s, report) = with_line(&format!("format-stays-{name}"), edit, &line);
            assert_eq!(report.failure.len(), 1, "{name}: {:?}", report.failure);
            assert!(report.failure[0].contains(item), "{name}: {:?}", report.failure);
        }
        let file = "fixtures/format/0.1/p.ew/manifest.json";
        let line = format!("- format-removed: {file}: read and left out");
        let (s, _) = with_line("format-stays-fixture", |_| {}, &line);
        s.write(file, "{}\n");
        assert_eq!(format_report(&s).failure.len(), 1);
    }

    /// What a release after the first wrote is guarded as the first's is: a member, a definition and a kind that
    /// `v0.2.0` added and the tree takes away or changes each fail, naming the release, with `v0.3.0` tagged between.
    /// The removal passes with its line; what only a release above the tree's version holds is not asked for.
    #[test]
    fn what_a_later_release_added_is_guarded_too() {
        type Edit = fn(&Scratch, &mut Value);
        fn drop_cable(s: &Scratch) {
            s.remove_file("schemas/0.1/cable.schema.json");
            let mut idx: Value =
                serde_json::from_str(&std::fs::read_to_string(s.dir.join("schemas/0.1/index.json")).unwrap())
                    .unwrap();
            idx["kinds"]
                .as_array_mut()
                .unwrap()
                .retain(|k| k["kind"] != "cable");
            s.write_json("schemas/0.1/index.json", &idx);
        }
        let gone = "- format-removed: device extra: read and left out";
        let rows: [(&str, &str, &str, Edit, &[&str]); 20] = [
            ("kept", "0.4.0", "", |_, _| {}, &[]),
            (
                "member-removed",
                "0.4.0",
                "",
                |_, d| {
                    d["properties"].as_object_mut().unwrap().remove("extra");
                },
                &["device extra: removed since v0.2.0"],
            ),
            (
                "member-removed-declared",
                "0.4.0",
                gone,
                |_, d| {
                    d["properties"].as_object_mut().unwrap().remove("extra");
                },
                &[],
            ),
            (
                "member-retyped",
                "0.4.0",
                "",
                |_, d| {
                    d["properties"]["extra"]["type"] = json!("integer");
                },
                &["device extra: type changed from string to integer since v0.2.0"],
            ),
            (
                "member-required",
                "0.4.0",
                "",
                |_, d| {
                    d["required"] = json!(["tag", "extra"]);
                },
                &[
                    "device extra: added as required since v0.1.0",
                    "device extra: newly required since v0.2.0",
                ],
            ),
            (
                "def-removed",
                "0.4.0",
                "",
                |_, d| {
                    d["$defs"].as_object_mut().unwrap().remove("Grade");
                },
                &["device Grade: removed since v0.2.0"],
            ),
            (
                "value-removed",
                "0.4.0",
                "",
                |_, d| {
                    d["$defs"]["Grade"]["enum"] = json!(["fine"]);
                },
                &["device Grade: value coarse removed since v0.2.0"],
            ),
            (
                "kind-removed",
                "0.4.0",
                "",
                |s, _| {
                    drop_cable(s);
                },
                &[
                    "cable: removed since v0.2.0",
                    "cable: removed from index.json since v0.2.0",
                ],
            ),
            (
                "member-to-union",
                "0.4.0",
                "- format-variant: device extra integer\n- format-variant: device extra null",
                |_, d| {
                    d["properties"]["extra"] = json!({"anyOf": [{"type": "integer"}, {"type": "null"}]});
                },
                &["device extra: type changed from string to integer or null since v0.2.0"],
            ),
            (
                "member-to-tighter-union",
                "0.4.0",
                "- format-variant: device extra string\n- format-variant: device extra null",
                |_, d| {
                    d["properties"]["extra"] =
                        json!({"anyOf": [{"type": "string", "maxLength": 4}, {"type": "null"}]});
                },
                &["device extra: type changed from string to null or string since v0.2.0"],
            ),
            (
                "member-widened",
                "0.4.0",
                "- format-variant: device extra string\n- format-variant: device extra null",
                |_, d| {
                    d["properties"]["extra"] =
                        json!({"anyOf": [{"type": "string", "description": "A name."}, {"type": "null"}]});
                },
                &[],
            ),
            (
                "member-untyped",
                "0.4.0",
                "",
                |_, d| d["properties"]["extra"] = json!({"description": "Any value."}),
                &[],
            ),
            (
                "untyped-typed",
                "0.4.0",
                "",
                |_, d| d["properties"]["any"] = json!({"type": "integer"}),
                &["device any: type changed from any value to integer since v0.2.0"],
            ),
            (
                "untyped-to-union",
                "0.4.0",
                "- format-variant: device any integer\n- format-variant: device any null",
                |_, d| d["properties"]["any"] = json!({"anyOf": [{"type": "integer"}, {"type": "null"}]}),
                &["device any: type changed from any value to integer or null since v0.2.0"],
            ),
            (
                "untyped-items-typed",
                "0.4.0",
                "",
                |_, d| d["properties"]["list"]["items"] = json!({"type": "integer"}),
                &["device list[]: type changed from any value to integer since v0.2.0"],
            ),
            (
                "default-changed",
                "0.4.0",
                "",
                |_, d| d["properties"]["way"]["default"] = json!(["x"]),
                &["device way: default changed from [] to [\"x\"] since v0.2.0"],
            ),
            (
                "default-removed",
                "0.4.0",
                "",
                |_, d| {
                    d["properties"]["way"].as_object_mut().unwrap().remove("default");
                },
                &["device way: default [] removed since v0.2.0"],
            ),
            (
                "default-added",
                "0.4.0",
                "",
                |_, d| d["properties"]["extra"]["default"] = json!("x"),
                &["device extra: default \"x\" added since v0.2.0"],
            ),
            (
                "required-to-default",
                "0.4.0",
                "",
                |_, d| {
                    d["required"] = json!([]);
                    d["properties"]["tag"]["default"] = json!("x");
                },
                &[],
            ),
            (
                "older-tree",
                "0.1.1",
                "",
                |s, d| {
                    drop_cable(s);
                    *d = device_schema(|_| {});
                },
                &[],
            ),
        ];
        let mut wrong = Vec::new();
        for (name, version, line, edit, fails) in rows {
            let s = Scratch::new(&format!("format-later-{name}"));
            format_state(&s);
            s.commit("base");
            s.git(&["tag", "v0.1.0"]);
            let mut schema = device_schema(|d| {
                d["properties"]["extra"] = json!({"type": "string"});
                d["properties"]["any"] = json!({"description": "Any value."});
                d["properties"]["way"] = json!({"type": "array", "default": []});
                d["properties"]["list"] = json!({"type": "array", "items": true});
                d["$defs"]["Grade"] = json!({"type": "string", "enum": ["fine", "coarse"]});
            });
            s.write_json("schemas/0.1/device.schema.json", &schema);
            s.write_json("schemas/0.1/cable.schema.json", &json!({"type": "object"}));
            let mut idx: Value =
                serde_json::from_str(&std::fs::read_to_string(s.dir.join("schemas/0.1/index.json")).unwrap())
                    .unwrap();
            idx["kinds"].as_array_mut().unwrap().push(json!({
                "file": "cables.jsonl", "kind": "cable", "rank": 32, "schema": "cable.schema.json",
                "status": "implemented", "v": 1
            }));
            s.write_json("schemas/0.1/index.json", &idx);
            s.commit("0.2.0");
            s.git(&["tag", "v0.2.0"]);
            s.write("README.md", "later\n");
            s.commit("0.3.0");
            s.git(&["tag", "v0.3.0"]);
            s.write(
                "Cargo.toml",
                &format!("[workspace.package]\nversion = \"{version}\"\n"),
            );
            edit(&s, &mut schema);
            s.write_json("schemas/0.1/device.schema.json", &schema);
            s.write(RELEASE_NOTES, &format!("{NOTES_WITHOUT}\n{line}\n"));
            let failure = format_report(&s).failure;
            let named = failure.len() == fails.len()
                && (failure.iter().zip(fails))
                    .all(|(found, item)| found.starts_with(&format!("format 0.1: {item}; ")));
            if !named {
                wrong.push(format!("{name}: {failure:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The line check reads the newest final tag not above the tree's version. A value added
    /// between `v0.1.0` and `v0.2.0` with its line, the notes emptied after the second promote, passes; one added after
    /// `v0.2.0` without its line fails with S6 naming `v0.2.0`. At version 0.1.1 (a `v0.1.1` cut on the release
    /// branch) the line base is `v0.1.0`, and both values need their lines.
    #[test]
    fn the_line_check_reads_the_newest_release_not_above_the_tree() {
        let s = Scratch::new("format-line-base");
        format_state(&s);
        s.write("Cargo.toml", "[workspace.package]\nversion = \"0.1.0\"\n");
        s.commit("base");
        s.git(&["tag", "v0.1.0"]);
        let modes = |values: Value| {
            device_schema(|d| {
                d["properties"]["mode"] = json!({"type": "string", "enum": values});
            })
        };
        s.write_json("schemas/0.1/device.schema.json", &modes(json!(["a", "b", "c"])));
        s.write(
            RELEASE_NOTES,
            "# Unreleased changes\n\n- format-variant: device mode c (a third mode)\n",
        );
        s.write("Cargo.toml", "[workspace.package]\nversion = \"0.2.0\"\n");
        s.commit("0.2.0");
        s.git(&["tag", "v0.2.0"]);
        // The promote empties the notes to their head (step 9).
        s.write(RELEASE_NOTES, NOTES_WITHOUT);
        s.write_json(
            "schemas/0.1/device.schema.json",
            &modes(json!(["a", "b", "c", "d"])),
        );
        let s6 = |value: &str, tag: &str, file: &str| {
            format!(
                "format 0.1: device mode: the new value {value} since {tag} needs the line \"- format-variant: \
                 device mode {value}\" in docs/release-notes/{file}"
            )
        };
        let report = format_report(&s);
        assert_eq!(report.failure, [s6("d", "v0.2.0", "unreleased.md")]);
        // A release's cut moves the line to the notes of the tree's version: a candidate of 0.2.1 passes with it there,
        // and without it is asked for it there.
        s.write("Cargo.toml", "[workspace.package]\nversion = \"0.2.1\"\n");
        s.write("docs/release-notes/0.2.1.md", "# 0.2.1\n");
        assert_eq!(format_report(&s).failure, [s6("d", "v0.2.0", "0.2.1.md")]);
        s.write(
            "docs/release-notes/0.2.1.md",
            "# 0.2.1\n\n- format-variant: device mode d (a fourth mode)\n",
        );
        assert!(format_report(&s).failure.is_empty());
        std::fs::remove_file(s.dir.join("docs/release-notes/0.2.1.md")).unwrap();
        s.write("Cargo.toml", "[workspace.package]\nversion = \"0.1.1\"\n");
        let report = format_report(&s);
        assert_eq!(
            report.failure,
            [
                s6("c", "v0.1.0", "unreleased.md"),
                s6("d", "v0.1.0", "unreleased.md")
            ]
        );
    }

    /// A constraint added to a property, to a `prefixItems` item and to a map's value schema,
    /// and a first `enum`, each fail with S5; a `$defs` definition renamed with its content unchanged is no change.
    #[test]
    fn a_released_format_keeps_its_constraints() {
        let s = Scratch::new("format-constraints");
        format_state(&s);
        let with = |edit: &dyn Fn(&mut Value)| {
            device_schema(|d| {
                let props = d["properties"].as_object_mut().unwrap();
                props.insert(
                    "pos".to_owned(),
                    json!({"type": "array", "prefixItems": [{"type": "integer"}, {"type": "integer"}]}),
                );
                props.insert(
                    "labels".to_owned(),
                    json!({"type": "object", "additionalProperties": {"type": "string"}}),
                );
                edit(d);
            })
        };
        s.write_json("schemas/0.1/device.schema.json", &with(&|_| {}));
        s.commit("base");
        s.git(&["tag", "v0.1.0"]);
        s.write_json(
            "schemas/0.1/device.schema.json",
            &with(&|d| {
                d["properties"]["note"]["maxLength"] = json!(40);
                d["properties"]["tag"]["enum"] = json!(["x"]);
                d["properties"]["pos"]["prefixItems"][1]["minimum"] = json!(0);
                d["properties"]["labels"]["additionalProperties"]["pattern"] = json!("^[a-z]+$");
                let side = d["$defs"].as_object_mut().unwrap().remove("Side").unwrap();
                d["$defs"]["Edge"] = side;
                d["properties"]["side"] = json!({"$ref": "#/$defs/Edge"});
            }),
        );
        let report = format_report(&s);
        let changes = [
            ("device labels{}", "pattern \"^[a-z]+$\" added"),
            ("device note", "maxLength 40 added"),
            ("device pos[1]", "minimum 0 added"),
            ("device tag", "enum added"),
        ];
        let mut lines: Vec<String> = changes
            .iter()
            .map(|(item, what)| format!("breaking: format 0.1 {item}: {what}"))
            .collect();
        lines.push("api-guard: 4 breaking, 0 declared, 0 additive".to_owned());
        assert_eq!(
            report,
            Report {
                lines,
                failure: changes
                    .iter()
                    .map(|(item, what)| {
                        format!(
                            "format 0.1: {item}: {what} since v0.1.0; a released format changes only additively \
                             (ADR-0011 amendment 6)"
                        )
                    })
                    .collect(),
            }
        );
    }

    /// A constraint of a `oneOf` branch (`additionalProperties`), of an `anyOf`
    /// branch (`minProperties` changed, `maxProperties` added) and of a map's key schema (`propertyNames`' `pattern`)
    /// each fail with S5 under its own item.
    #[test]
    fn a_released_format_keeps_its_branch_and_key_constraints() {
        let s = Scratch::new("format-branch-constraints");
        format_state(&s);
        let with = |edit: &dyn Fn(&mut Value)| {
            device_schema(|d| {
                d["$defs"]["Text"] = json!({"anyOf": [{"type": "string"}, {"type": "object",
                    "additionalProperties": {"type": "string"}, "minProperties": 1,
                    "propertyNames": {"pattern": "^[a-z]+$"}}]});
                d["properties"]["label"] = json!({"$ref": "#/$defs/Text"});
                edit(d);
            })
        };
        s.write_json("schemas/0.1/device.schema.json", &with(&|_| {}));
        s.commit("base");
        s.git(&["tag", "v0.1.0"]);
        s.write_json(
            "schemas/0.1/device.schema.json",
            &with(&|d| {
                d["$defs"]["Side"]["oneOf"][2]["additionalProperties"] = json!(false);
                let object = &mut d["$defs"]["Text"]["anyOf"][1];
                object["minProperties"] = json!(2);
                object["maxProperties"] = json!(9);
                object["propertyNames"]["pattern"] = json!("^[a-z]{2}$");
            }),
        );
        let report = format_report(&s);
        let changes = [
            ("device Side|{at}", "additionalProperties false added"),
            (
                "device Text{key}",
                "pattern changed from \"^[a-z]+$\" to \"^[a-z]{2}$\"",
            ),
            ("device Text|object", "maxProperties 9 added"),
            ("device Text|object", "minProperties changed from 1 to 2"),
        ];
        let mut lines: Vec<String> = changes
            .iter()
            .map(|(item, what)| format!("breaking: format 0.1 {item}: {what}"))
            .collect();
        lines.push("api-guard: 4 breaking, 0 declared, 0 additive".to_owned());
        assert_eq!(
            report,
            Report {
                lines,
                failure: changes
                    .iter()
                    .map(|(item, what)| {
                        format!(
                            "format 0.1: {item}: {what} since v0.1.0; a released format changes only additively \
                             (ADR-0011 amendment 6)"
                        )
                    })
                    .collect(),
            }
        );
    }
}
