// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `compose`: the prompt of a run as the concatenation of its versioned files, deterministically.
//!
//! In this order: the drafter's prompt `tools/blind/BLIND_DRAFTER.md` (the checker's `CHECKER.md` for a check run), the
//! persona, the task sheet and `tools/blind/HELP.md`, each preceded by a line `<!-- file: <path> sha256 <hex> -->`, with
//! `{run}`, `{blind}`, `{kind}` and the cap values substituted. Equal inputs give equal bytes. The self-test task is
//! scripted: its prompt is its task sheet and the help (a scripted agent reads no role).
//!
//! A visual run (visual spec §8) is composed of the play-tester's prompt `PLAYTESTER.md`, the persona,
//! the task sheet and `HELP-VISUAL.md`, with `{frames}` the run's frames folder. A check run of a brief adds the brief's
//! `acceptance.toml` after the task sheet: the checker decides the acceptance list. A brief whose `task.toml` names
//! usability rounds adds `ROUND.md` after the task sheet: the hint command and the questionnaire.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};

use super::run::{Caps, Kind, Senses, sha256_hex};

/// What a prompt is made from.
pub struct ComposeIn<'a> {
    /// The repository root.
    pub root: &'a Path,
    /// The run's kind.
    pub kind: Kind,
    /// The task folder name under `tools/blind/tasks/`.
    pub task: &'a str,
    /// The persona (`qet-veteran`), for a drafter.
    pub persona: Option<&'a str>,
    /// The run's ID.
    pub run_id: &'a str,
    /// What `{blind}` stands for: the copied harness and `blind`.
    pub blind: &'a str,
    /// The caps of the run.
    pub caps: Caps,
    /// The run's senses.
    pub senses: Senses,
    /// What `{frames}` stands for: the run's frames folder.
    pub frames: &'a str,
    /// The folios of the run (`--folios`): the blocks of the task sheet for other folios are left out. Empty: all.
    pub folios: &'a [String],
    /// A visual run's window size and scale: the prompt ends with a line on its picture's size.
    pub geometry: super::visual::Geometry,
}

/// The prompt and the digests of the files it was made from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Composed {
    /// The prompt text.
    pub text: String,
    /// Path (relative to the repository root, `/`) to the SHA-256 of the file's text with `\n` line ends.
    pub files: BTreeMap<String, String>,
}

/// The action list, a file of the reference (`cargo xtask docs-gen` writes it; never committed). A run records its
/// digest under this name; the recordings made before it moved keep the old name, which nothing compares.
pub const ACTIONS: &str = "target/reference/actions.txt";

/// What to say where [`ACTIONS`] is missing.
pub const ACTIONS_MISSING: &str =
    "`cargo xtask docs-gen`, `cargo xtask gen` or `cargo xtask check` of the whole workspace writes it";

/// The reference files the harness copies and the run records.
pub const REFERENCE_FILES: [&str; 1] = [ACTIONS];

/// Leaves out the folio blocks of `body` that are not for `folios` (`--folios`). A block is the lines from
/// `<!-- folio 102 -->` to `<!-- /folio -->`; the marker lines themselves never reach the prompt. With no folios every
/// block stays.
///
/// # Errors
///
/// A block that is not closed, an end marker without a block, or a block inside a block.
pub fn filter_folios(body: &str, folios: &[String]) -> Result<String> {
    let mut out = String::new();
    let mut open: Option<bool> = None;
    for line in body.split_inclusive('\n') {
        let t = line.trim();
        if let Some(folio) = t.strip_prefix("<!-- folio ").and_then(|r| r.strip_suffix(" -->")) {
            if open.is_some() {
                bail!("the task sheet has a folio block inside a folio block");
            }
            open = Some(folios.is_empty() || folios.iter().any(|f| f == folio.trim()));
        } else if t == "<!-- /folio -->" {
            if open.take().is_none() {
                bail!("the task sheet has an end of a folio block without a block");
            }
        } else if open != Some(false) {
            out.push_str(line);
        }
    }
    if open.is_some() {
        bail!("the task sheet has a folio block that is not closed");
    }
    Ok(out)
}

fn read_text(root: &Path, rel: &str) -> Result<String> {
    let text = std::fs::read_to_string(root.join(rel)).with_context(|| {
        if rel == ACTIONS {
            format!("reading {rel}: {ACTIONS_MISSING}")
        } else {
            format!("reading {rel}")
        }
    })?;
    Ok(text.replace("\r\n", "\n"))
}

/// Composes the prompt.
///
/// # Errors
///
/// A file of the prompt that does not exist.
pub fn compose(inp: &ComposeIn) -> Result<Composed> {
    let mut rels: Vec<String> = Vec::new();
    let visual = inp.senses == Senses::Visual;
    if visual && inp.kind == Kind::Check {
        bail!("a check run reads the exports: it is a text run");
    }
    let selftest = super::run::is_selftest(inp.task);
    if !selftest {
        rels.push(match inp.kind {
            Kind::Check => "tools/blind/CHECKER.md".to_owned(),
            _ if visual => "tools/blind/PLAYTESTER.md".to_owned(),
            _ => "tools/blind/BLIND_DRAFTER.md".to_owned(),
        });
        if let Some(p) = inp.persona {
            if inp.kind == Kind::Check {
                bail!("a check run has no persona");
            }
            if p.is_empty() || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                bail!("`{p}` is not a persona name");
            }
            rels.push(format!("tools/blind/personas/{p}.md"));
        }
    }
    if inp.task.is_empty() || !inp.task.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        bail!("`{}` is not a task name", inp.task);
    }
    rels.push(format!("tools/blind/tasks/{}/task.md", inp.task));
    if inp.kind == Kind::Check
        && inp
            .root
            .join(format!("tools/blind/tasks/{}/acceptance.toml", inp.task))
            .is_file()
    {
        rels.push(format!("tools/blind/tasks/{}/acceptance.toml", inp.task));
    }
    // A round task's persona reads the round prompt after the task sheet: the hints and the questionnaire.
    if inp.kind == Kind::Brief
        && super::brief::task_toml(inp.root, inp.task)?.is_some_and(|t| !t.rounds.is_empty())
    {
        rels.push("tools/blind/ROUND.md".to_owned());
    }
    rels.push(if visual {
        "tools/blind/HELP-VISUAL.md".to_owned()
    } else {
        "tools/blind/HELP.md".to_owned()
    });
    let mut text = String::new();
    let mut files = BTreeMap::new();
    for rel in rels {
        let body = read_text(inp.root, &rel)?;
        let sha = sha256_hex(body.as_bytes());
        let body = if rel.ends_with("/task.md") {
            filter_folios(&body, inp.folios).with_context(|| rel.clone())?
        } else {
            body
        };
        let body = body
            .replace("{run}", inp.run_id)
            .replace("{blind}", inp.blind)
            .replace("{kind}", inp.kind.word())
            .replace("{turns}", &inp.caps.turns.to_string())
            .replace("{steps}", &inp.caps.steps.to_string())
            .replace("{looks}", &inp.caps.looks.to_string())
            .replace("{refusals}", &inp.caps.refusals.to_string())
            .replace("{frames}", inp.frames);
        // A self-test's prompt names its files without digests: it is committed with the recording, and the digest
        // of a file that many changes touch would only make merge conflicts (its `run.json` keeps none either).
        if selftest {
            text.push_str(&format!("<!-- file: {rel} -->\n"));
        } else {
            text.push_str(&format!("<!-- file: {rel} sha256 {sha} -->\n"));
        }
        text.push_str(body.trim_end_matches('\n'));
        if rel.ends_with("/HELP-VISUAL.md") {
            text.push_str("\n\n");
            text.push_str(&inp.geometry.prompt_line());
        }
        text.push_str("\n\n");
        files.insert(rel, sha);
    }
    Ok(Composed { text, files })
}

/// The digests of every file the run depends on: the composed ones, every file of the task folder and the reference
/// files.
///
/// # Errors
///
/// A file that cannot be read.
pub fn run_files(inp: &ComposeIn, composed: &Composed) -> Result<BTreeMap<String, String>> {
    let mut files = composed.files.clone();
    fn walk(root: &Path, rel: &str, out: &mut BTreeMap<String, String>) -> Result<()> {
        let dir = root.join(rel);
        if !dir.is_dir() {
            return Ok(());
        }
        let mut entries: Vec<_> = std::fs::read_dir(&dir)?.collect::<std::io::Result<_>>()?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            let child = format!("{rel}/{name}");
            if e.file_type()?.is_dir() {
                walk(root, &child, out)?;
            } else {
                let body = read_text(root, &child)?;
                out.insert(child, sha256_hex(body.as_bytes()));
            }
        }
        Ok(())
    }
    walk(inp.root, &format!("tools/blind/tasks/{}", inp.task), &mut files)?;
    for rel in REFERENCE_FILES {
        let body = read_text(inp.root, rel)?;
        files.insert(rel.to_owned(), sha256_hex(body.as_bytes()));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_testdir::Tmp;

    fn input<'a>(root: &'a Path, kind: Kind, task: &'a str, persona: Option<&'a str>) -> ComposeIn<'a> {
        ComposeIn {
            root,
            kind,
            task,
            persona,
            run_id: "job-r1",
            blind: "/r/bin/xtask blind",
            caps: kind.caps(),
            senses: Senses::Text,
            frames: "/r/frames",
            folios: &[],
            geometry: crate::blind::visual::Geometry::DEFAULT,
        }
    }

    /// The files of a composed prompt, in order, by their path under `tools/blind`.
    fn files_of(c: &Composed) -> Vec<&str> {
        c.text
            .lines()
            .filter_map(|l| l.strip_prefix("<!-- file: tools/blind/"))
            .map(|l| l.split(' ').next().unwrap())
            .collect()
    }

    /// A prompt is its files in order, and no file of another role: the role, the persona, the sheet, a round's
    /// questions and the help of the run's senses. A prompt wrong here spoils every run made from it.
    #[test]
    fn a_prompt_is_its_files_in_order_and_none_of_another_role() {
        let tmp = Tmp::new("compose");
        let brief = |rounds: &str| {
            format!(
                "kind = \"brief\"\ngrade = 1\nversion = 1\nturn_budget = 5\nsenses = [\"text\"]\nareas = [\"x\"]\n\
                 rounds = [{rounds}]\n"
            )
        };
        let sheet = "Intro.\r\n<!-- folio 101 -->\nOne.\n<!-- /folio -->\n<!-- folio 102 -->\nTwo.\n<!-- /folio -->\nEnd.\n";
        for (rel, text) in [
            (
                "BLIND_DRAFTER.md",
                "You draw {run}, a {kind} run: {turns} turns, {steps} steps, {looks} looks, {refusals} refusals. Call \
                 {blind} help.\n",
            ),
            ("PLAYTESTER.md", "You play.\n"),
            ("CHECKER.md", "You check: {steps} steps, {looks} looks.\n"),
            ("ROUND.md", "Ask.\n"),
            ("HELP.md", "Help.\n"),
            ("HELP-VISUAL.md", "Look.\n"),
            ("personas/veteran.md", "A veteran.\n"),
            ("tasks/job/task.md", sheet),
            ("tasks/selftest/task.md", "Selftest.\n"),
            ("tasks/brief-r/task.md", "A brief.\n"),
            ("tasks/brief-r/task.toml", &brief("\"R0\"")),
            ("tasks/brief-r/acceptance.toml", "# The items.\n"),
            ("tasks/brief-n/task.md", "A brief.\n"),
            ("tasks/brief-n/task.toml", &brief("")),
        ] {
            let path = tmp.0.join("tools/blind").join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let (text, visual, veteran) = (Senses::Text, Senses::Visual, Some("veteran"));
        #[rustfmt::skip]
        let rows = [
            ("a free run", Kind::Free, text, "job", veteran, &["BLIND_DRAFTER.md", "personas/veteran.md", "tasks/job/task.md", "HELP.md"][..]),
            ("a brief", Kind::Brief, text, "brief-n", None, &["BLIND_DRAFTER.md", "tasks/brief-n/task.md", "HELP.md"]),
            ("a round's brief", Kind::Brief, text, "brief-r", None, &["BLIND_DRAFTER.md", "tasks/brief-r/task.md", "ROUND.md", "HELP.md"]),
            ("a round's visual brief", Kind::Brief, visual, "brief-r", None, &["PLAYTESTER.md", "tasks/brief-r/task.md", "ROUND.md", "HELP-VISUAL.md"]),
            ("a check of a round's brief", Kind::Check, text, "brief-r", None, &["CHECKER.md", "tasks/brief-r/task.md", "tasks/brief-r/acceptance.toml", "HELP.md"]),
            ("the self-test", Kind::Free, text, "selftest", None, &["tasks/selftest/task.md", "HELP.md"]),
        ];
        for (run, kind, senses, task, persona, files) in rows {
            let mut inp = input(&tmp.0, kind, task, persona);
            inp.senses = senses;
            let c = compose(&inp).unwrap();
            assert_eq!(files_of(&c), files, "{run}");
            assert_eq!(c.files.len(), files.len(), "{run}");
            assert!(!c.text.contains("<!-- folio"), "{run}: {}", c.text);
            // Every run but the self-test, whose prompt is committed, names each file with its digest.
            for (rel, sha) in &c.files {
                let named = c.text.contains(&format!("file: {rel} sha256 {sha} -->"));
                assert_eq!(named, task != "selftest", "{run}: {rel}");
            }
        }
        // The placeholders are filled, and a checkout with CRLF line ends gives the same prompt.
        let whole = compose(&input(&tmp.0, Kind::Free, "job", None)).unwrap().text;
        assert!(
            whole.contains(
                "You draw job-r1, a free run: 300 turns, 800 steps, 400 looks, 50 refusals. Call /r/bin/xtask blind \
                 help."
            ),
            "{whole}"
        );
        let check = compose(&input(&tmp.0, Kind::Check, "job", None)).unwrap().text;
        assert!(check.contains("You check: 600 steps, 600 looks."), "{check}");
        assert!(
            whole.contains("Intro.\nOne.\nTwo.\nEnd.") && !whole.contains('\r'),
            "{whole}"
        );
        // `--folios` leaves the sheet's blocks of other folios out.
        for (folios, left) in [
            (&["102"][..], "Intro.\nTwo.\nEnd."),
            (&["102", "101"], "Intro.\nOne.\nTwo.\nEnd."),
            (&["103"], "Intro.\nEnd."),
        ] {
            let folios: Vec<String> = folios.iter().map(|f| (*f).to_owned()).collect();
            let job = ComposeIn {
                folios: &folios,
                ..input(&tmp.0, Kind::Free, "job", None)
            };
            let text = compose(&job).unwrap().text;
            assert!(text.contains(left), "{folios:?}: {text}");
        }
        for bad in [
            "<!-- folio 1 -->\nx\n",
            "x\n<!-- /folio -->\n",
            "<!-- folio 1 -->\n<!-- folio 2 -->\n",
        ] {
            assert!(filter_folios(bad, &[]).is_err(), "{bad:?}");
        }
        // A checker with a persona, and names that climb out of their folder.
        for (kind, task, persona) in [
            (Kind::Check, "job", veteran),
            (Kind::Free, "../x", None),
            (Kind::Free, "job", Some("../../x")),
            (Kind::Free, "nothing", None),
        ] {
            assert!(
                compose(&input(&tmp.0, kind, task, persona)).is_err(),
                "{task} {persona:?}"
            );
        }
        // The repository's own prompts compose, and say how long a message stays and that one that left is no fault.
        let root = crate::workspace_root();
        for (senses, stays) in [(text, "no clock"), (visual, "about eight seconds")] {
            let mut own = input(&root, Kind::Free, "free", Some("first-timer"));
            own.senses = senses;
            let prompt = compose(&own).unwrap().text;
            for words in [stays, "no fault to log"] {
                assert!(prompt.contains(words), "{senses:?}: {words}");
            }
        }
    }

    /// A run records the digest of every file it was made from, so that a recording made from older ones is known: the
    /// prompt's files, the task's folder whole, and the reference. The digest is of the text with `\n` line ends.
    #[test]
    fn a_run_records_the_digest_of_every_file_it_depends_on() {
        let tmp = Tmp::new("compose-digests");
        let files = [
            ("tools/blind/BLIND_DRAFTER.md", "You draw.\r\n"),
            ("tools/blind/HELP.md", "Help.\n"),
            ("tools/blind/tasks/job/files/parts.csv", "a;b\n"),
            ("tools/blind/tasks/job/task.md", "The job.\n"),
            (ACTIONS, "a View\n"),
        ];
        for (rel, text) in files {
            let path = tmp.0.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let inp = input(&tmp.0, Kind::Free, "job", None);
        let digest =
            |(rel, text): (&str, &str)| (rel.to_owned(), sha256_hex(text.replace("\r\n", "\n").as_bytes()));
        assert_eq!(
            run_files(&inp, &compose(&inp).unwrap()).unwrap(),
            BTreeMap::from(files.map(digest))
        );
    }
}
