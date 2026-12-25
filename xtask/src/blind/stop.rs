// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `stop`: the epilogue, the product's exit, the exports of the copied `ew`
//! and the report.
//!
//! The epilogue is part of `steps.uiscript`: `page.describe` for every folio of the run, `file.save` only when the
//! project is dirty (recorded, so that the scoring can see that the agent did not save), and `app.quit`. Then `stop`
//! scores the run (`score.json`, part 2, [`super::score`]) and writes `out/report.md` with the score, the protocol's
//! counts and observations.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Result, bail};
use serde_json::{Value, json};

use super::run::{Run, Turn, append, sha256_hex, step_line};
use super::score::{ExportFacts, score_markdown, score_run};
use super::session::{Backend, Sent, Step};

/// The headings of the checker's audit.
pub const CHECKER_HEADINGS: [&str; 5] = [
    "1. Verdict per folio",
    "2. Misses against the task sheet",
    "3. Findings worth fixing",
    "4. What a reviewer would mark up",
    "5. Confidence",
];

/// The epilogue's steps for a drafter run: describe every folio, save when dirty, quit.
pub fn epilogue_steps(folios: &[String], dirty: bool, check: bool) -> Vec<Step> {
    let mut steps = Vec::new();
    if !check {
        for f in folios {
            steps.push(Step {
                action: "page.describe".to_owned(),
                params: json!({ "folio": f }),
            });
        }
        if dirty {
            steps.push(Step {
                action: "file.save".to_owned(),
                params: json!({}),
            });
        }
    }
    steps.push(Step {
        action: "app.quit".to_owned(),
        params: json!({"discard": true}),
    });
    steps
}

/// Whether the project was dirty after the last transcript line (`None` without one). In a visual run the last line
/// with a state counts (a frame line has none); an application that has closed has no project open (`None`).
fn last_dirty(run: &Run, visual: bool) -> Option<bool> {
    let lines = run.transcript().ok()?;
    if !visual {
        let line = lines.into_iter().rev().find(|l| !l.is_empty())?;
        let v: Value = serde_json::from_str(&line).ok()?;
        return v["state"]["dirty"].as_bool();
    }
    for line in lines.iter().rev() {
        let v: Value = serde_json::from_str(line).ok()?;
        if v["closed"].as_bool() == Some(true) {
            return None;
        }
        if let Some(d) = v["state"]["dirty"].as_bool() {
            return Some(d);
        }
    }
    None
}

/// The wires and the potentials of a project for the checker (`report connections`, visual spec §6.2): a fixed `ew sql`
/// over the wire and potential views, as two CSV sections.
const WIRES_SQL: &str = "SELECT seq, number, kind, from_tag, from_cp, to_tag, to_cp, potential_name, csa, csa_unit, colour, pages FROM api_v1_wire ORDER BY seq";
const POTENTIALS_SQL: &str = "SELECT name, aliases, ptype, voltage, ac_dc, circuit_class, protected_by_tag, member_count, pages FROM api_v1_potential ORDER BY name";
/// The authored pages of a project in page order.
const FOLIOS_SQL: &str = "SELECT folio FROM api_v1_page WHERE generated = 0 ORDER BY physical_index";

/// The project that was open in the session when it ended, as a path from the run folder: the folder under `work/`
/// named by the last transcript state that names a project (a state gives the folder's name, never its path), found
/// breadth first; `work/project`, the prelude's, when no state names one or no such project is there. A person who
/// made and saved a project of another name had the prelude's empty project exported as the run's result.
fn session_project(run: &Run) -> String {
    let prelude = "work/project".to_owned();
    let name = run.transcript().ok().and_then(|lines| {
        lines.iter().rev().find_map(|l| {
            let v: Value = serde_json::from_str(l).ok()?;
            v["state"]["project"].as_str().map(str::to_owned)
        })
    });
    let Some(name) = name else {
        return prelude;
    };
    let mut queue = std::collections::VecDeque::from(["work".to_owned()]);
    while let Some(rel) = queue.pop_front() {
        let Ok(entries) = std::fs::read_dir(run.path(&rel)) else {
            continue;
        };
        let mut dirs: Vec<String> = entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        dirs.sort();
        for dir in dirs {
            let child = format!("{rel}/{dir}");
            if dir == name && run.path(&format!("{child}/manifest.json")).is_file() {
                return child;
            }
            queue.push_back(child);
        }
    }
    prelude
}

/// Runs one `ew sql` over `project` (from the run folder) and returns its CSV, `None` when it fails.
fn sql(run: &Run, project: &str, query: &str) -> Option<String> {
    let ew = run.product_exe("ew");
    let (code, out, _) =
        super::session::run_tool(run, &ew, &["sql", project, query, "--format", "csv"], &run.dir).ok()?;
    (code == Some(0)).then_some(out)
}

/// The folios of the saved project, for a brief's epilogue (a brief has no folios of its own).
fn saved_folios(run: &Run, project: &str) -> Vec<String> {
    sql(run, project, FOLIOS_SQL)
        .map(|csv| {
            csv.lines()
                .skip(1)
                .map(|l| l.trim().trim_matches('"').to_owned())
                .filter(|f| !f.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// What the copied `ew` produced, for the report.
#[derive(Default)]
struct Exports {
    notes: Vec<String>,
    pdf_same: Option<bool>,
    /// The exit code of `ew check` (the JSON run).
    check_exit: Option<i32>,
}

fn run_exports(run: &Run) -> Result<Exports> {
    let mut ex = Exports::default();
    let ew = run.product_exe("ew");
    let project = session_project(run);
    if !ew.is_file() {
        ex.notes
            .push("the copied `ew` is not there: no export was made".to_owned());
        return Ok(ex);
    }
    if !run.path(&project).is_dir() {
        ex.notes.push(format!(
            "the run has no project (`{project}`): no export was made"
        ));
        return Ok(ex);
    }
    let dir = run.dir.clone();
    let mut go = |label: &str, args: &[&str]| -> Result<Option<i32>> {
        let (code, _out, err) = super::session::run_tool(run, &ew, args, &dir)?;
        let mut note = format!("{label}: exit {}", code.map_or("?".to_owned(), |c| c.to_string()));
        if let Some(first) = err.lines().next().filter(|_| code != Some(0)) {
            let _ = write!(note, " ({})", first.trim());
        }
        ex.notes.push(note);
        Ok(code)
    };
    go(
        "ew export pdf --threads 1",
        &[
            "export",
            "pdf",
            &project,
            "--out",
            "out/project-t1.pdf",
            "--threads",
            "1",
        ],
    )?;
    go(
        "ew export pdf --threads 4",
        &[
            "export",
            "pdf",
            &project,
            "--out",
            "out/project-t4.pdf",
            "--threads",
            "4",
        ],
    )?;
    go(
        "ew export bom --mode parts",
        &[
            "export",
            "bom",
            &project,
            "--mode",
            "parts",
            "--format",
            "csv",
            "--out",
            "out/bom.csv",
        ],
    )?;
    go(
        "ew check --format text",
        &["check", &project, "--format", "text", "--out", "out/check.txt"],
    )?;
    ex.check_exit = go(
        "ew check --format json",
        &["check", &project, "--format", "json", "--out", "out/check.json"],
    )?;
    let (a, b) = (run.path("out/project-t1.pdf"), run.path("out/project-t4.pdf"));
    ex.pdf_same = match (std::fs::read(&a), std::fs::read(&b)) {
        (Ok(x), Ok(y)) => Some(x == y),
        _ => None,
    };
    Ok(ex)
}

/// The exports `stop` makes (the two PDFs, the parts list, the check reports) of the project open in the run's session
/// at its end ([`session_project`]), as the facts the score reads (used by `rescore`).
///
/// # Errors
///
/// A product that does not start.
pub fn exports_of(run: &Run) -> Result<ExportFacts> {
    let ex = run_exports(run)?;
    Ok(ExportFacts {
        pdfs_identical: ex.pdf_same,
        ew_check_exit: ex.check_exit,
    })
}

/// The checker's text exports of a stopped run (visual spec §6.2): `out/connections.txt` (the wires and the potentials
/// of the saved project) and `out/pages.txt` (the epilogue's page texts). They are not in a recording.
fn write_checker_exports(run: &Run, range: [usize; 2]) -> Result<()> {
    let project = session_project(run);
    let mut text = String::from("== wires ==\n");
    text.push_str(&sql(run, &project, WIRES_SQL).unwrap_or_else(|| "(no project)\n".to_owned()));
    text.push_str("\n== potentials ==\n");
    text.push_str(&sql(run, &project, POTENTIALS_SQL).unwrap_or_else(|| "(no project)\n".to_owned()));
    std::fs::create_dir_all(run.path("out"))?;
    super::run::write_atomic(&run.path("out/connections.txt"), &text)?;
    let prelude = super::run::read_script(&run.path("prelude.uiscript"))?;
    let pages = super::replay::epilogue_text(
        &run.steps()?,
        &run.transcript()?,
        prelude.len(),
        [
            u32::try_from(range[0]).unwrap_or(u32::MAX),
            u32::try_from(range[1]).unwrap_or(u32::MAX),
        ],
    );
    super::run::write_atomic(&run.path("out/pages.txt"), &pages)
}

/// `stop <run> [--reason <r>]`.
///
/// # Errors
///
/// A missing hand-back (unless the reason is `orchestrator`), a product that fails.
pub fn stop(root: &Path, run: &Run, backend: &mut dyn Backend, reason: &str) -> Result<String> {
    let rj = run.load()?;
    if reason != "orchestrator" && !rj.handed_back {
        bail!(
            "stop needs the hand-back (`handback <run> -`); `--reason orchestrator` ends a run without one"
        );
    }
    if run.path("out/report.md").exists() {
        bail!("run `{}` is already stopped", rj.run);
    }
    let check = rj.kind == "check";
    // A visual run whose application has closed: the epilogue opens the saved project in the driver's fresh shell.
    let closed = rj.end.as_deref() == Some("app-closed");
    let dirty = last_dirty(run, rj.visual());
    let first = run.steps()?.len() + 1;
    let project = session_project(run);
    let mut texts = 0usize;
    let mut send = |step: &Step| -> Result<()> {
        let sent: Sent = backend.execute(step)?;
        append(
            &run.path("steps.uiscript"),
            &format!("{}\n", step_line(&step.action, &step.params)),
        )?;
        append(&run.path("transcript.jsonl"), &format!("{}\n", sent.raw))?;
        if step.action == "page.describe" && sent.describe().is_some() {
            texts += 1;
        }
        Ok(())
    };
    if closed && run.path(&project).is_dir() {
        send(&Step {
            action: "file.open".to_owned(),
            params: json!({"dir": project.strip_prefix("work/").unwrap_or(&project)}),
        })?;
    }
    if rj.kind == "brief" {
        // A brief names no folios: the project is saved first (when dirty) and every authored page is described.
        let steps = epilogue_steps(&[], dirty == Some(true), false);
        let (quit, save) = steps.split_last().map_or((None, &[][..]), |(q, s)| (Some(q), s));
        for step in save {
            send(step)?;
        }
        for folio in saved_folios(run, &project) {
            send(&Step {
                action: "page.describe".to_owned(),
                params: json!({ "folio": folio }),
            })?;
        }
        if let Some(q) = quit {
            send(q)?;
        }
    } else {
        for step in &epilogue_steps(&rj.folios, dirty == Some(true), check) {
            send(step)?;
        }
    }
    let last = run.steps()?.len();
    run.push_turn(Turn {
        kind: "epilogue".to_owned(),
        steps: Some([
            u32::try_from(first).unwrap_or(u32::MAX),
            u32::try_from(last).unwrap_or(u32::MAX),
        ]),
        ..Turn::default()
    })?;
    let code = if rj.stateless {
        backend.end_call()?
    } else {
        backend.finish()?
    };
    let ex = if check {
        Exports::default()
    } else {
        run_exports(run)?
    };
    if !check {
        write_checker_exports(run, [first, last])?;
    }
    let rj = run.update(|j| {
        if reason == "orchestrator" && j.end.is_none() {
            j.end = Some("orchestrator".to_owned());
        }
        j.clean_before_epilogue = dirty.map(|d| !d);
        j.child_exit = code;
    })?;
    // The score: a brief run its acceptance list decided mechanically, any other run only its protocol; a check run
    // has none.
    let scored = if check {
        None
    } else {
        let facts = ExportFacts {
            pdfs_identical: ex.pdf_same,
            ew_check_exit: ex.check_exit,
        };
        Some(score_run(root, run, facts)?)
    };
    let mut md = String::new();
    let _ = writeln!(md, "# Run {}\n", rj.run);
    let _ = writeln!(
        md,
        "kind {}, task {}, end {}\n",
        rj.kind,
        rj.task,
        rj.end.as_deref().unwrap_or("none")
    );
    if let Some(s) = &scored {
        md.push_str(&score_markdown(s));
    }
    let c = rj.counts;
    let _ = writeln!(md, "## Protocol\n");
    let _ = writeln!(
        md,
        "turns {}, steps {}, looks {}, harness refusals {}, refused {}, failed {}, broken {}\n",
        c.turns, c.steps, c.looks, c.refusals, c.refused, c.failed, c.broken
    );
    let _ = writeln!(md, "## Observations\n");
    let _ = writeln!(
        md,
        "- the project was clean after the agent's last step: {}",
        match dirty {
            Some(false) => "yes",
            Some(true) => "no (the epilogue saved it)",
            None => "not known",
        }
    );
    let _ = writeln!(
        md,
        "- the product's exit code: {}",
        code.map_or("not known".to_owned(), |c| c.to_string())
    );
    let _ = writeln!(md, "- page texts of the epilogue: {texts}");
    let _ = writeln!(
        md,
        "- the PDFs of 1 and 4 threads are byte-identical: {}",
        match ex.pdf_same {
            Some(true) => "yes",
            Some(false) => "no",
            None => "not exported",
        }
    );
    for n in &ex.notes {
        let _ = writeln!(md, "- {n}");
    }
    let _ = writeln!(md, "\n## Prelude\n");
    let prelude = super::run::read_script(&run.path("prelude.uiscript"))?;
    let _ = writeln!(md, "{} lines\n", prelude.len());
    let _ = writeln!(md, "## Broken steps\n");
    let drafter = std::fs::read_to_string(run.path("drafter.md")).unwrap_or_default();
    let broken: Vec<&str> = drafter.lines().filter(|l| l.starts_with("broken: ")).collect();
    if broken.is_empty() {
        let _ = writeln!(md, "none");
    }
    for b in broken {
        let _ = writeln!(md, "- {b}");
    }
    let _ = writeln!(md, "\n## Harness refusals\n");
    let refusals: Vec<String> = run.turns()?.into_iter().filter_map(|t| t.refusal).collect();
    if refusals.is_empty() {
        let _ = writeln!(md, "none");
    }
    for r in &refusals {
        let _ = writeln!(md, "- {r}");
    }
    std::fs::create_dir_all(run.path("out"))?;
    super::run::write_atomic(&run.path("out/report.md"), &md)?;
    // The PDF's digest is what a recording keeps (the file itself is not committed).
    if let Ok(pdf) = std::fs::read(run.path("out/project-t1.pdf")) {
        super::run::write_atomic(
            &run.path("out/project-t1.pdf.sha256"),
            &format!("{}\n", sha256_hex(&pdf)),
        )?;
    }
    // A checker's audit goes to the drafter's folder.
    if check
        && let Some(of) = &rj.of
        && let Ok(drafter_run) = super::run::locate(of, run.dir.parent(), None)
        && let Ok(text) = std::fs::read_to_string(run.path("checker.md"))
    {
        super::run::write_atomic(&drafter_run.path("checker.md"), &text)?;
    }
    // The run's own copies of the product served the run and its epilogue; nothing reads them after, and they are
    // most of a run's folder (about 270 MB in a debug build).
    for name in ["elektrawatt", "ew"] {
        let _ = std::fs::remove_file(run.product_exe(name));
    }
    Ok(format!(
        "run `{}` stopped; the report is {}\n",
        rj.run,
        run.path("out/report.md").display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blind::brief::{Acceptance, decide_items};
    use crate::blind::protocol::tests::{Fixture, fixture, handback_text, s};
    use crate::blind::protocol::{HANDBACK_HEADINGS, handback, note};
    use crate::blind::run::Kind;
    use crate::blind::score::{Score, attempt_of, brief_score, evidence_of, read_toml};

    /// The repository root of a test: an empty folder.
    fn repo(f: &Fixture) -> std::path::PathBuf {
        let root = f.tmp.0.join("repo");
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// The score and the report that `stop` wrote.
    fn written(run: &Run) -> (Score, String) {
        let read = |rel: &str| std::fs::read_to_string(run.path(rel)).unwrap();
        (
            serde_json::from_str(&read("out/score.json")).unwrap(),
            read("out/report.md"),
        )
    }

    /// The project `stop` exports is the one open in the session at its end, by the name its last state gives, found
    /// under `work/`: a person's own project saved beside the prelude's, in a folder of its own too; the prelude's when
    /// the state names no project or its name is not found.
    #[test]
    fn stop_takes_the_project_open_in_the_session() {
        let f = fixture(Kind::Free);
        for dir in ["work/project", "work/jobs/Job 7", "work/Other"] {
            std::fs::create_dir_all(f.run.path(dir)).unwrap();
            std::fs::write(f.run.path(&format!("{dir}/manifest.json")), "{}").unwrap();
        }
        for (last, project) in [
            ("\"Job 7\"", "work/jobs/Job 7"),
            ("\"Other\"", "work/Other"),
            ("\"Unsaved\"", "work/project"),
            ("null", "work/project"),
        ] {
            std::fs::write(
                f.run.path("transcript.jsonl"),
                format!(
                    "{{\"$schema\":\"ew.uitranscript/1\",\"version\":\"0\"}}\n\
                     {{\"step\":1,\"state\":{{\"project\":\"project\"}}}}\n\
                     {{\"step\":2,\"state\":{{\"project\":{last}}}}}\n{{\"frame\":\"t0002.png\"}}\n"
                ),
            )
            .unwrap();
            assert_eq!(session_project(&f.run), project, "{last}");
        }
    }

    /// `stop` wants the hand-back, or the orchestrator's word, and works once. It describes the folios, saves a dirty
    /// project, quits, and says so in the report and the score, which hold no path; a check run only quits.
    #[test]
    fn stop_runs_the_epilogue_records_it_and_reports() {
        let epilogue = |dirty, check| {
            let steps = epilogue_steps(&["101".to_owned(), "102".to_owned()], dirty, check);
            steps.iter().map(Step::line).collect::<Vec<_>>()
        };
        let page = |folio: &str| step_line("page.describe", &json!({ "folio": folio }));
        // What the save did not take is thrown away: the product must not ask.
        let quit = step_line("app.quit", &json!({"discard": true}));
        assert_eq!(epilogue(false, false), [page("101"), page("102"), quit.clone()]);
        assert_eq!(epilogue(true, true), [quit]);

        let mut f = fixture(Kind::Free);
        let root = repo(&f);
        f.run.update(|j| j.folios = vec!["101".to_owned()]).unwrap();
        // The fake becomes dirty on `edit.undo`.
        f.run_do(&[s("edit.undo", json!({}))]);
        note(&f.run, "patience 9 flow 9 x").unwrap();
        let early = stop(&root, &f.run, &mut f.backend, "handback").unwrap_err();
        assert!(early.to_string().contains("needs the hand-back"), "{early}");
        handback(&f.run, &handback_text(&HANDBACK_HEADINGS)).unwrap();
        let said = stop(&root, &f.run, &mut f.backend, "handback").unwrap();
        assert!(said.starts_with("run `r1` stopped; the report is "), "{said}");
        let again = stop(&root, &f.run, &mut f.backend, "orchestrator").unwrap_err();
        assert!(again.to_string().contains("already stopped"), "{again}");
        let steps: Vec<String> = f.run.steps().unwrap().into_iter().map(|(a, _)| a).collect();
        assert_eq!(steps, ["edit.undo", "page.describe", "file.save", "app.quit"]);
        let last = f.run.turns().unwrap().pop().unwrap();
        assert_eq!((&*last.kind, last.steps), ("epilogue", Some([2, 4])));
        assert!(
            std::fs::read_to_string(f.run.path("out/pages.txt"))
                .unwrap()
                .contains("page \"101\"")
        );
        let (score, report) = written(&f.run);
        for words in [
            "turns 1, steps 1, looks 0",
            "no (the epilogue saved it)",
            "not exported",
            "holds no oracle",
        ] {
            assert!(report.contains(words), "{words}: {report}");
        }
        assert!(!report.contains(&*f.tmp.0.to_string_lossy()), "{report}");
        assert_eq!(score.protocol.observations.clean_before_epilogue, Some(false));
        assert_eq!(score.protocol.turns_by_folio["101"].turns, 1);
        assert_eq!(score.protocol.end.as_deref(), Some("handback"));

        let mut alone = fixture(Kind::Free);
        stop(&root, &alone.run, &mut alone.backend, "orchestrator").unwrap();
        assert_eq!(alone.run.load().unwrap().end.as_deref(), Some("orchestrator"));
    }

    /// A score holds the facts of its run and of its export: how the program ended, whether the PDFs were identical, what
    /// `ew check` said, the counts, and the `do` turns of each folio (a look is no turn).
    #[test]
    fn a_score_holds_the_facts_of_its_run_and_its_export() {
        let f = fixture(Kind::Free);
        f.run
            .update(|j| {
                (j.child_exit, j.counts.steps) = (Some(3), 7);
                (j.end, j.handed_back) = (Some("handback".to_owned()), true);
                j.folios = vec!["101".to_owned()];
            })
            .unwrap();
        for (kind, folio) in [("do", "101"), ("look", "101"), ("do", "101"), ("do", "102")] {
            f.run
                .push_turn(Turn {
                    kind: kind.to_owned(),
                    folio: Some(folio.to_owned()),
                    ..Turn::default()
                })
                .unwrap();
        }
        let facts = ExportFacts {
            pdfs_identical: Some(true),
            ew_check_exit: Some(1),
        };
        let score = score_run(&repo(&f), &f.run, facts).unwrap();
        let written = std::fs::read_to_string(f.run.path("out/score.json")).unwrap();
        assert_eq!(serde_json::from_str::<Score>(&written).unwrap(), score);
        assert!(written.contains("\"$schema\": \"ew.blindscore/1\""), "{written}");
        assert_eq!(score.run, "r1");
        let p = &score.protocol;
        let o = &p.observations;
        assert_eq!(o.product_exit, Some(3));
        assert_eq!(o.pdfs_identical, Some(true));
        assert_eq!(o.ew_check_exit, Some(1));
        assert_eq!(p.counts.steps, 7);
        assert_eq!(p.folios, ["101"]);
        assert_eq!((p.end.as_deref(), p.handed_back), (Some("handback"), true));
        let turns: Vec<_> = p.turns_by_folio.iter().map(|(f, t)| (&**f, t.turns)).collect();
        assert_eq!(turns, [("101", 2), ("102", 1)]);
        assert!(score_markdown(&score).contains("holds no oracle"));
    }

    /// A brief run's score decides each item with `check-brief`'s code on the same project, so the two
    /// decisions are equal; it gives the attempt and the counts. `stop` writes them into the report.
    #[test]
    fn a_brief_runs_score_decides_its_items_as_check_brief_does() {
        let mut f = fixture(Kind::Brief);
        let root = repo(&f);
        let task = root.join("tools/blind/tasks/brief-ut");
        std::fs::create_dir_all(&task).unwrap();
        std::fs::write(
            task.join("task.toml"),
            "kind = \"brief\"\ngrade = 1\nversion = 1\nturn_budget = 5\nsenses = [\"text\"]\nareas = [\"x\"]\n\
             task_id = \"T8\"\n",
        )
        .unwrap();
        std::fs::write(
            task.join("acceptance.toml"),
            "[[item]]\nid = \"A1\"\nkind = \"hard\"\nwhat = \"a\"\nhow = \"outcomes\"\nactions = [\"nav.follow\", \"edit.undo\"]\n\n\
             [[item]]\nid = \"A2\"\nkind = \"soft\"\nwhat = \"b\"\nhow = \"outcomes\"\nactions = [\"nav.back\"]\n\n\
             [[item]]\nid = \"A3\"\nkind = \"hard\"\nwhat = \"c\"\nhow = \"connections\"\nquery = \"SELECT 1\"\nexpect = \"== 1\"\n",
        )
        .unwrap();
        f.run.update(|j| j.task = "brief-ut".to_owned()).unwrap();
        // Two steps done and one refused, a hint and a friction entry.
        for (step, action, outcome) in [
            (1, "nav.follow", "done"),
            (2, "edit.undo", "done"),
            (3, "nav.back", "refused"),
        ] {
            let line = json!({"step": step, "action": action, "outcome": outcome, "reason": null, "state": {"dirty": false}});
            append(&f.run.path("transcript.jsonl"), &format!("{line}\n")).unwrap();
            append(
                &f.run.path("steps.uiscript"),
                &format!("{}\n", step_line(action, &json!({}))),
            )
            .unwrap();
        }
        f.run
            .push_turn(Turn {
                kind: "hint".to_owned(),
                hint: Some(1),
                ..Turn::default()
            })
            .unwrap();
        let text = |t: &str| Some(t.to_owned());
        let entry = crate::blind::friction::FrictionArgs {
            severity: text("confusing"),
            category: text("wording"),
            wanted: text("w"),
            expected: text("e"),
            saw: text("s"),
            ..Default::default()
        };
        crate::blind::friction::friction(&f.run, &entry).unwrap();

        // An `ew` whose query gives one row.
        let fake = |args: &[&str]| -> Result<(Option<i32>, String)> {
            Ok((Some(0), if args[0] == "sql" { "n\n1\n" } else { "" }.to_owned()))
        };
        let ev = evidence_of(&f.run, ExportFacts::default()).unwrap();
        let b = brief_score(&root, &f.run, &ev, &mut { fake }).unwrap();
        let acceptance: Acceptance = read_toml(&task.join("acceptance.toml")).unwrap();
        let done = ["nav.follow".to_owned(), "edit.undo".to_owned()];
        let check = decide_items(&acceptance, &f.run.path("work"), &done, &mut { fake }).unwrap();
        let met: Vec<bool> = b.items.iter().map(|i| i.met).collect();
        assert_eq!(met, check.iter().map(Result::is_ok).collect::<Vec<_>>());
        assert_eq!(met, [true, false, true]);
        assert_eq!(b.task_id.as_deref(), Some("T8"));
        let c = &b.counts;
        assert_eq!((c.refused, c.failed, c.undo, c.hints), (1, 0, 1, 1));

        // The attempt: an early end or an unmet hard item is not completed; a hint is help.
        let mut unmet = b.items.clone();
        unmet[2].met = false;
        assert_eq!(b.attempt, "with help");
        for (end, items, hints, attempt) in [
            ("handback", &b.items, 0, "unassisted"),
            ("handback", &unmet, 0, "not completed"),
            ("cap", &b.items, 0, "not completed"),
            ("quit", &b.items, 1, "not completed"),
        ] {
            assert_eq!(
                attempt_of(Some(end), items, hints),
                attempt,
                "{end}, {hints} hints"
            );
        }

        // The run has no copied `ew`, so at its stop the query of A3 fails.
        handback(&f.run, &handback_text(&HANDBACK_HEADINGS)).unwrap();
        stop(&root, &f.run, &mut f.backend, "handback").unwrap();
        let (score, report) = written(&f.run);
        let stopped = score.brief.as_ref().unwrap();
        assert_eq!(stopped.attempt, "not completed");
        assert_eq!(
            stopped.items.iter().map(|i| i.met).collect::<Vec<_>>(),
            [true, false, false]
        );
        let section = "\n\n## Score\n\nAttempt: **not completed**\n\n| ID | Kind | Decision |\n|---|---|---|\n\
             | A1 | hard | met |\n\
             | A2 | soft | not met: `nav.back` was not done after the actions before it (in order: nav.back) |\n\
             | A3 | hard | not met: the query fails (exit ?) |\n\n\
             turns 0, steps 0, refused 1, failed 0, undo 1, hints 1; friction annoying 0, blocker 0, confusing 1, \
             cosmetic 0\n\n## Protocol";
        assert!(report.contains(section), "{report}");
    }
}
