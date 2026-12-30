// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The temporary directory of a test, shared by the tests of every crate: [`Tmp`], which is removed when the test
//! ends, [`copy_dir`], and the paths of the test projects (the sample and the release fixture) and
//! the starter content in the source tree, the comparison of an expected file with its re-bless ([`compare_or_bless`],
//! [`bless`]), the one way to write a generated file or folder that is committed ([`write_changed`], [`write_folder`];
//! `xtask` uses them too), a font file of any size for a project's typeface ([`font_of_size`]) and a PDF of blank pages
//! ([`blank_pdf`]).
//! A helper crate of the tests and of `xtask`, without dependencies, so any crate may take it as
//! a dev-dependency. How each test binary opens the sample (in place, read-only, or a copy) is in its own support.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// The sample project in the source tree, written by `cargo xtask gen` from its UI script
/// (`fixtures/sample/sample.uiscript`; the test `sample` of `ew-viewmodel` checks it). A test that only reads opens it
/// in place, read-only; a test that writes works on a copy ([`Tmp::sample`]).
pub const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/sample/sample.ew");

/// The release fixture in the source tree: one page, two devices, an author and a checker, the open revision V1.0
/// with its author (built and checked by the release tests of `ew-api`). Tests work on a copy.
pub const RELEASE_MIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/release-min");

/// The content tree of the source tree: the starter library and the templates.
pub const CONTENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");

/// The test tables of the source tree: the parts table and the project tables the importers read.
pub const TABLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tables");

/// The data rows of the test table `name` in [`TABLES`]: its lines but the header.
///
/// # Panics
///
/// When the table cannot be read.
pub fn table_rows(name: &str) -> usize {
    let path = Path::new(TABLES).join(name);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    text.lines().skip(1).filter(|l| !l.trim().is_empty()).count()
}

/// What the sample project holds, counted from its files: the totals a test compares a printed one with, so that a
/// change of the sample is not written again in the tests.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SampleFacts {
    /// Its terminals: the devices of kind `terminal`.
    pub terminals: usize,
    /// Its PLC channels.
    pub channels: usize,
}

/// The [`SampleFacts`] of [`SAMPLE`], read from its record files (one record a line, its kind first in `"$k"`).
///
/// # Panics
///
/// When a file of the sample cannot be read.
pub fn sample_facts() -> SampleFacts {
    fn lines(dir: &Path, out: &mut Vec<String>) {
        let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()));
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                lines(&path, out);
            } else if path.extension().is_some_and(|x| x == "jsonl") {
                let text = std::fs::read_to_string(&path)
                    .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
                out.extend(text.lines().map(str::to_owned));
            }
        }
    }
    let mut records = Vec::new();
    lines(Path::new(SAMPLE), &mut records);
    let of = |kind: &str| format!("{{\"$k\":\"{kind}\"");
    SampleFacts {
        terminals: records
            .iter()
            .filter(|r| r.starts_with(&of("device")) && r.contains("\"kind\":\"terminal\""))
            .count(),
        channels: records.iter().filter(|r| r.starts_with(&of("channel"))).count(),
    }
}

/// A PDF of `pages` empty A4 pages, a document made up for a test.
pub fn blank_pdf(pages: usize) -> Vec<u8> {
    sized_pdf(pages, (595, 842))
}

/// [`blank_pdf`] with pages of `w` × `h` points.
pub fn sized_pdf(pages: usize, (w, h): (u32, u32)) -> Vec<u8> {
    let kids: String = (0..pages).map(|i| format!("{} 0 R ", i + 3)).collect();
    let page = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] >>");
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"),
    ];
    objects.extend((0..pages).map(|_| page.clone()));
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let table = out.len();
    let size = objects.len() + 1;
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    let trailer = format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n");
    out.extend_from_slice(trailer.as_bytes());
    out
}

/// A fresh temporary directory ([`fresh_dir`]), removed on drop.
pub struct Tmp(pub PathBuf);

impl Tmp {
    /// A new, empty directory whose name starts with `stem`.
    pub fn new(stem: &str) -> Tmp {
        Tmp(fresh_dir(stem))
    }

    /// The directory.
    pub fn dir(&self) -> &Path {
        &self.0
    }

    /// The path of `name` inside the directory.
    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// A copy of the sample project at `name` inside the directory, made now.
    pub fn sample(&self, name: &str) -> PathBuf {
        let target = self.0.join(name);
        copy_dir(Path::new(SAMPLE), &target);
        target
    }
}

/// The directory's path, so that a `Tmp` stands where its path is read (`dir.join(..)`, `&dir`).
impl std::ops::Deref for Tmp {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Tmp {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Copies the directory tree `from` to `to`, creating `to` and its parents.
///
/// # Panics
///
/// When a directory cannot be read or created or a file cannot be copied: a test cannot go on without its files.
pub fn copy_dir(from: &Path, to: &Path) {
    let fail =
        |what: &str, path: &Path, e: std::io::Error| -> ! { panic!("cannot {what} {}: {e}", path.display()) };
    if let Err(e) = std::fs::create_dir_all(to) {
        fail("create", to, e);
    }
    let entries = std::fs::read_dir(from).unwrap_or_else(|e| fail("read", from, e));
    for entry in entries {
        let entry = entry.unwrap_or_else(|e| fail("read", from, e));
        let source = entry.path();
        let target = to.join(entry.file_name());
        if source.is_dir() {
            copy_dir(&source, &target);
        } else if let Err(e) = std::fs::copy(&source, &target) {
            fail("copy", &source, e);
        }
    }
}

/// Whether the expected files are rewritten instead of compared: `EW_BLESS=1`, the one switch of the tests that hold
/// an expected file.
// Allowed: the program boundary of a test, read where it is asked; the value never reaches a result.
#[allow(clippy::disallowed_methods)]
#[must_use]
pub fn bless() -> bool {
    std::env::var_os("EW_BLESS").is_some_and(|v| v == "1")
}

/// Whether git sees no difference between a file that holds `held` and one that holds `wanted`: the same bytes, or a
/// text whose lines end with CR LF on this disk and with LF in the repository (`.gitattributes`: `text=auto eol=lf`).
#[must_use]
pub fn same_for_git(held: &[u8], wanted: &[u8]) -> bool {
    let of_line_end = |i: usize| held[i] == b'\r' && held.get(i + 1) == Some(&b'\n');
    held == wanted
        || !wanted.contains(&b'\r')
            && !wanted.contains(&0)
            && (0..held.len())
                .filter(|i| !of_line_end(*i))
                .map(|i| &held[i])
                .eq(wanted)
}

/// Writes `bytes` to the generated file `path` unless it holds them already ([`same_for_git`]), all or nothing;
/// returns whether it wrote. A file written over with what it holds gets a new time, and cargo then builds every crate
/// that reads it again: whatever writes a generated file that is committed writes it here.
///
/// # Errors
///
/// When the file cannot be written; the old one then stays.
pub fn write_changed(path: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<bool> {
    let bytes = bytes.as_ref();
    if std::fs::read(path).is_ok_and(|held| same_for_git(&held, bytes)) {
        return Ok(false);
    }
    replace(path, bytes).map(|()| true)
}

/// Makes the generated folder `dir` hold exactly `files`, by their paths from it (with `/`): what is not among them is
/// removed, with the folders this empties, and each of them goes through [`write_changed`]. A stop on the way leaves
/// whole files, some old and some new: the test that compares the folder says so, and the next run writes the rest.
///
/// # Errors
///
/// When a file cannot be removed or written.
pub fn write_folder(dir: &Path, files: &BTreeMap<String, impl AsRef<[u8]>>) -> std::io::Result<()> {
    fn remove_others(dir: &Path, prefix: &str, keep: &dyn Fn(&str) -> bool) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let rel = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.file_type()?.is_dir() {
                remove_others(&entry.path(), &format!("{rel}/"), keep)?;
                if std::fs::read_dir(entry.path())?.next().is_none() {
                    std::fs::remove_dir(entry.path())?;
                }
            } else if !keep(&rel) {
                std::fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }
    std::fs::create_dir_all(dir)?;
    remove_others(dir, "", &|rel| files.contains_key(rel))?;
    for (rel, bytes) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        write_changed(&path, bytes)?;
    }
    Ok(())
}

/// Writes `bytes` to `path`, all or nothing: a file beside it, renamed over it.
fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".new");
    let new = path.with_file_name(name);
    let written = std::fs::write(&new, bytes).and_then(|()| std::fs::rename(&new, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    written
}

/// Compares `actual` with the expected file `path`, byte for byte; under [`bless`] writes it instead, its folder made
/// first.
///
/// # Panics
///
/// When the file cannot be read or written, or differs: the message names the file and `EW_BLESS=1`, and a text shows
/// both sides.
pub fn compare_or_bless(path: &Path, actual: impl AsRef<[u8]>) {
    let actual = actual.as_ref();
    if bless() {
        if let Some(parent) = path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                panic!("cannot create {}: {e}", parent.display());
            }
        }
        // Byte for byte, line ends too: a label file's CR LF is part of what its test compares.
        if std::fs::read(path).is_ok_and(|held| held == actual) {
            return;
        }
        if let Err(e) = replace(path, actual) {
            panic!("cannot write {}: {e}", path.display());
        }
        return;
    }
    let expected =
        std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e} (EW_BLESS=1 writes it)", path.display()));
    if expected != actual {
        match (std::str::from_utf8(&expected), std::str::from_utf8(actual)) {
            (Ok(expected), Ok(actual)) => {
                assert_eq!(
                    actual,
                    expected,
                    "{} differs (EW_BLESS=1 rewrites it)",
                    path.display()
                );
            }
            _ => panic!("{} differs (EW_BLESS=1 rewrites it)", path.display()),
        }
    }
}

/// A font file of the repository a test may take as a project's typeface (Routed Gothic, OFL-1.1, a bundled file).
pub const FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/RoutedGothic-Regular.ttf"
);

/// [`FONT`] grown to `len` bytes or a little more, still a valid font of the same face: one more table (`zpad`, zeros,
/// which no reader asks for) is appended to the table directory and its data at the end, every other table's offset
/// moved by the directory's new record. A large typeface for a test, of the size of the vendors' text faces, without a
/// vendor's file in the repository.
///
/// # Panics
///
/// When the file cannot be read or its table directory is cut short.
pub fn font_of_size(len: usize) -> Vec<u8> {
    let font = std::fs::read(FONT).expect("the repository's font file");
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let directory = 12 + 16 * tables;
    let mut out = font[..directory].to_vec();
    out[4..6].copy_from_slice(&u16::try_from(tables + 1).expect("few tables").to_be_bytes());
    // Every table's offset moves by the one new record of 16 bytes.
    for t in 0..tables {
        let at = 12 + 16 * t + 8;
        let offset = u32::from_be_bytes(out[at..at + 4].try_into().expect("four bytes")) + 16;
        out[at..at + 4].copy_from_slice(&offset.to_be_bytes());
    }
    let data_end = font.len() + 16;
    let pad_at = data_end.next_multiple_of(4);
    let pad_len = len.saturating_sub(pad_at).max(4);
    out.extend_from_slice(b"zpad");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&u32::try_from(pad_at).expect("a small file").to_be_bytes());
    out.extend_from_slice(&u32::try_from(pad_len).expect("a small file").to_be_bytes());
    out.extend_from_slice(&font[directory..]);
    out.resize(pad_at + pad_len, 0);
    out
}

/// A new, empty directory `<temp>/<stem>-<pid>-<n>` that this call created. A test process that is killed (a cancelled
/// or timed-out run) leaves its directory behind with the project's lock, the journal and the settings in it; a later
/// test process with the same PID (Windows and Linux reuse them) used to adopt it through `create_dir_all`, and opened
/// the project read-only or with a recovery offer, or (with `if !dir.exists()`) never copied the project at all.
/// `create_dir` fails on such a leftover, and the next number is taken instead; the leftover is not touched.
pub fn fresh_dir(stem: &str) -> PathBuf {
    fresh_dir_in(&std::env::temp_dir(), stem, &COUNTER)
}

/// [`fresh_dir`] under `parent` with the numbers of `counter`. `parent` is created first when it does not exist yet
/// (`CARGO_TARGET_TMPDIR` of a test run from a nextest archive on a fresh machine has no `target/tmp`); only the leaf
/// must be new.
pub fn fresh_dir_in(parent: &Path, stem: &str, counter: &AtomicU32) -> PathBuf {
    if let Err(e) = std::fs::create_dir_all(parent) {
        panic!(
            "cannot create the parent of the test directories {}: {e}",
            parent.display()
        );
    }
    loop {
        let n = counter.fetch_add(1, Ordering::Relaxed);
        let dir = parent.join(format!("{stem}-{}-{n}", std::process::id()));
        match std::fs::create_dir(&dir) {
            Ok(()) => return dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("cannot create the test directory {}: {e}", dir.display()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicU32;

    use super::{BTreeMap, Tmp, copy_dir, fresh_dir, fresh_dir_in, write_changed, write_folder};

    /// A tree is copied with its subdirectories, and the temporary directory is gone when its `Tmp` is dropped.
    #[test]
    fn a_tree_is_copied_and_the_directory_is_removed_on_drop() {
        let tmp = Tmp::new("ew-testdir-copy");
        let dir = tmp.dir().to_path_buf();
        std::fs::create_dir_all(tmp.path("a").join("sub")).unwrap();
        std::fs::write(tmp.path("a").join("sub").join("f.txt"), "x").unwrap();
        copy_dir(&tmp.path("a"), &tmp.path("b").join("c"));
        assert_eq!(
            std::fs::read_to_string(tmp.path("b").join("c").join("sub").join("f.txt")).unwrap(),
            "x"
        );
        drop(tmp);
        assert!(!dir.exists());
    }

    /// A file that holds the bytes keeps its time; another content and a file that is not there are written, and nothing
    /// is left beside them.
    #[test]
    fn a_file_is_written_only_when_its_content_changes() {
        let tmp = Tmp::new("ew-testdir-write");
        let path = tmp.path("f.txt");
        assert!(write_changed(&path, "one").unwrap());
        let old = std::time::SystemTime::UNIX_EPOCH;
        let time = || std::fs::metadata(&path).unwrap().modified().unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(old).unwrap();
        drop(file);
        assert!(!write_changed(&path, "one").unwrap());
        assert_eq!(time(), old, "the same content leaves the file alone");
        assert!(write_changed(&path, "two").unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
        assert_ne!(time(), old);
        assert_eq!(std::fs::read_dir(tmp.dir()).unwrap().count(), 1);
    }

    /// A text whose lines end with CR LF on this disk is what git has with LF, so it stays; a text that must have CR LF,
    /// a lone CR and bytes that are no text are compared as they are.
    #[test]
    fn a_text_with_the_other_line_ends_is_left_alone() {
        let tmp = Tmp::new("ew-testdir-lines");
        let path = tmp.path("f.txt");
        for (held, wanted, writes) in [
            ("a\r\nb\r\n", "a\nb\n", false),
            ("a\r\nb\n", "a\nb\n", false),
            ("a\r\nb\r\n", "a\nc\n", true),
            ("a\nb\n", "a\r\nb\r\n", true),
            ("a\rb\n", "ab\n", true),
            ("\0\r\n", "\0\n", true),
        ] {
            std::fs::write(&path, held).unwrap();
            assert_eq!(
                write_changed(&path, wanted).unwrap(),
                writes,
                "{held:?} to {wanted:?}"
            );
            let now = std::fs::read_to_string(&path).unwrap();
            assert_eq!(now, if writes { wanted } else { held });
        }
    }

    /// A folder written again holds exactly what is made: the changed file and the new one are written, the one no
    /// longer made goes with its folder, and the file that stays the same keeps its time.
    #[test]
    fn a_folder_is_written_file_by_file() {
        let tmp = Tmp::new("ew-testdir-folder");
        let dir = tmp.path("made");
        let files = |list: &[(&str, &str)]| -> BTreeMap<String, String> {
            list.iter()
                .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
                .collect()
        };
        write_folder(
            &dir,
            &files(&[("same", "1"), ("sub/changes", "1"), ("old/goes", "1")]),
        )
        .unwrap();
        let same = std::fs::File::options()
            .write(true)
            .open(dir.join("same"))
            .unwrap();
        same.set_modified(std::time::SystemTime::UNIX_EPOCH).unwrap();
        drop(same);
        write_folder(
            &dir,
            &files(&[("same", "1"), ("sub/changes", "2"), ("new/comes", "1")]),
        )
        .unwrap();
        let time = std::fs::metadata(dir.join("same")).unwrap().modified().unwrap();
        assert_eq!(time, std::time::SystemTime::UNIX_EPOCH);
        assert_eq!(std::fs::read_to_string(dir.join("sub/changes")).unwrap(), "2");
        assert_eq!(std::fs::read_to_string(dir.join("new/comes")).unwrap(), "1");
        assert!(!dir.join("old").exists());
    }

    /// A new directory is empty and stands in a parent that is made for it (`target/tmp` of a run from a nextest archive);
    /// one a killed run of the same PID left (its settings, its project lock) is passed over and left as it was.
    #[test]
    fn a_fresh_directory_is_new_and_empty() {
        let root = fresh_dir("ew-fresh-dir");
        let parent = root.join("target").join("tmp");
        let empty = |dir: &std::path::Path| std::fs::read_dir(dir).unwrap().next().is_none();
        let left = fresh_dir_in(&parent, "t", &AtomicU32::new(0));
        assert_eq!(left.parent(), Some(parent.as_path()));
        assert!(empty(&left));
        std::fs::write(left.join("settings.toml"), "canvas_backend = \"cpu\"\n").unwrap();
        let counter = AtomicU32::new(0);
        let dir = fresh_dir_in(&parent, "t", &counter);
        assert_ne!(dir, left);
        assert!(empty(&dir));
        assert!(left.join("settings.toml").is_file());
        assert!(![left, dir].contains(&fresh_dir_in(&parent, "t", &counter)));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
