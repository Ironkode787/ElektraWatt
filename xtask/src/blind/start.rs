// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `start`: a run folder outside the repository with the copies the run needs, the composed
//! prompt, the prelude and, unless `--stateless`, a keeper.
//!
//! The agent never needs the repository: the harness, the product binaries, the user guide, the starter content and
//! the reference files are copied into the folder. The sample project is not: `EW_SAMPLE_DIR` points at an empty
//! folder. A usability task's start project is a copy of the sample project made here, never a path to the fixture.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use super::compose::{ComposeIn, REFERENCE_FILES, compose, run_files};
use super::run::{
    Caps, Counts, HARNESS_VERSION, Kind, RUN_SCHEMA, Run, RunJson, Senses, copy_dir, script_header,
    turns_header, valid_run_id,
};
use super::visual::Geometry;

/// The arguments of `start`.
#[derive(Clone, Debug)]
pub struct StartArgs {
    /// `free`, `gate`, `check` or `brief`.
    pub kind: Kind,
    /// `text` (the base specification) or `visual`.
    pub senses: Senses,
    /// The task (`gpp-101-103`, `free`, `selftest`).
    pub task: String,
    /// The drafter's persona.
    pub persona: Option<String>,
    /// For a check run: the drafter run's ID.
    pub of: Option<String>,
    /// The folios the epilogue describes.
    pub folios: Vec<String>,
    /// The run's ID.
    pub run_id: String,
    /// The folder the run folders live in (default `<temp>/ew-blind`).
    pub out: Option<PathBuf>,
    /// The folder of the built binaries (default `target/debug`).
    pub bin: Option<PathBuf>,
    /// Whether the run has no keeper; always true for a check run.
    pub stateless: bool,
    /// `--window` and `--ppp` (a visual run's window size and scale); `None`: the default 1920 × 1080 at 1.
    pub geometry: Option<Geometry>,
    /// `--turns`: the run's turns where the kind's own number is too few for the job (a whole cabinet in a free
    /// run); its steps and looks grow by the same factor. `None`: the kind's caps.
    pub turns: Option<u32>,
}

impl StartArgs {
    /// The run's caps: the kind's, or those scaled to `--turns`.
    fn caps(&self) -> Caps {
        let base = self.kind.caps_for(self.senses);
        match self.turns {
            Some(turns) if turns > 0 && turns != base.turns => {
                let scaled = |n: u32| {
                    u32::try_from(u64::from(n) * u64::from(turns) / u64::from(base.turns)).unwrap_or(u32::MAX)
                };
                Caps {
                    turns,
                    steps: scaled(base.steps),
                    looks: scaled(base.looks),
                    refusals: base.refusals,
                }
            }
            _ => base,
        }
    }
}

/// The folder a run `id` gets under `out`.
pub fn run_dir(out: Option<&Path>, id: &str) -> PathBuf {
    out.map_or_else(|| Run::default_dir(id), |o| o.join(id))
}

/// Whether `dir` lies inside the repository at `root` (even where `dir` does not exist yet).
pub fn inside_repo(root: &Path, dir: &Path) -> bool {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let mut rest = Vec::new();
    let mut at = dir.to_path_buf();
    while !at.exists() {
        match (at.file_name().map(std::ffi::OsStr::to_owned), at.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                at = parent.to_path_buf();
            }
            _ => break,
        }
    }
    let mut full = at.canonicalize().unwrap_or(at);
    for part in rest.iter().rev() {
        full.push(part);
    }
    full.starts_with(&root)
}

fn exe_name(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(from, to).with_context(|| format!("copying {} (build it first)", from.display()))?;
    Ok(())
}

/// Copies the stopped drafter run's project into the check run's `work/project`.
fn seed_from(drafter: &Run, run: &Run) -> Result<()> {
    let project = drafter.path("work/project");
    if !project.is_dir() {
        bail!("run `{}` has no project to check", drafter.dir.display());
    }
    copy_dir(&project, &run.path("work/project"))
}

/// The sample project, relative to the repository root: the start project of a brief (written by `cargo xtask gen`
/// from its script, `fixtures/sample/sample.uiscript`).
pub const SAMPLE_PROJECT_DIR: &str = "fixtures/sample/sample.ew";

/// A start project that cannot be made.
pub fn start_refusal(start: &str, reason: &str) -> String {
    format!("the task's start project {start} could not be made: {reason}")
}

/// Makes the start project `start` (`sample`) in `dest`: a copy of the sample project. A task that starts from
/// less (the 24 V breaker of 102 taken away) makes it in its prelude. The fixture is only read; a failure leaves no
/// `dest`.
///
/// # Errors
///
/// K8 with the reason.
pub fn make_start_project(root: &Path, start: &str, dest: &Path) -> Result<()> {
    let made = (|| -> std::result::Result<(), String> {
        if !super::brief::STARTS.contains(&start) {
            return Err(super::brief::START_VALUES.to_owned());
        }
        let sample = root.join(SAMPLE_PROJECT_DIR);
        if !sample.is_dir() {
            return Err(format!("{SAMPLE_PROJECT_DIR} is missing"));
        }
        copy_dir(&sample, dest).map_err(|e| format!("{e:#}"))
    })();
    if let Err(reason) = made {
        let _ = std::fs::remove_dir_all(dest);
        bail!("{}", start_refusal(start, &reason));
    }
    Ok(())
}

/// Puts the files a task gives its tester (its folder `files/`: another program's project, a table of parts) into the
/// run's work folder, where a file dialog finds them; a task without the folder gives none.
///
/// # Errors
///
/// A file that cannot be copied.
pub fn copy_task_files(files: &Path, work: &Path) -> Result<()> {
    if files.is_dir() {
        copy_dir(files, work)?;
    }
    Ok(())
}

/// Puts a check run's copy of the drafter's project back after `work/` was deleted (`resume`, a stateless call): the
/// check prelude opens `project`. A brief run with a start project gets the copy kept in `.harness/start-project`
/// (the run's copy of the harness never reaches the repository), and any run the task's files. A run of another kind
/// needs nothing more.
///
/// # Errors
///
/// The drafter run or its project is gone, or the start project's copy.
pub fn reseed_check_project(run: &Run) -> Result<()> {
    let rj = run.load()?;
    copy_task_files(&run.path(".harness/files"), &run.path("work"))?;
    if rj.start.is_some() {
        return copy_dir(&run.path(".harness/start-project"), &run.path("work/project"));
    }
    if rj.kind != "check" {
        return Ok(());
    }
    let of = rj.of.context("a check run names its drafter")?;
    let drafter = super::run::locate(&of, run.dir.parent(), None)?;
    seed_from(&drafter, run)
}

/// The parts of `start` the tests reach: everything but the keeper. `version` reads `elektrawatt --version`.
///
/// # Errors
///
/// A folder inside the repository, an existing run, a missing binary or file, a drafter run that is not stopped.
pub fn prepare(root: &Path, a: &StartArgs, version: &dyn Fn(&Path) -> Result<String>) -> Result<Run> {
    if !valid_run_id(&a.run_id) {
        bail!("`{}` is not a run ID (letters, digits, `.`, `_`, `-`)", a.run_id);
    }
    let run = Run {
        dir: run_dir(a.out.as_deref(), &a.run_id),
    };
    if inside_repo(root, &run.dir) {
        bail!(
            "the run folder {} is inside the repository: a run lives outside it",
            run.dir.display()
        );
    }
    if run.dir.exists() && std::fs::read_dir(&run.dir)?.next().is_some() {
        bail!("the run folder {} exists and is not empty", run.dir.display());
    }
    if a.kind == Kind::Check && a.of.is_none() {
        bail!("a check run needs `--of <drafter run>`");
    }
    if a.kind != Kind::Check && a.of.is_some() {
        bail!("`--of` belongs to a check run");
    }
    if a.kind == Kind::Brief && !a.task.starts_with("brief-") {
        bail!("a brief run's task is a brief (`brief-<name>`)");
    }
    if a.kind != Kind::Brief && a.task.starts_with("brief-") && a.kind != Kind::Check {
        bail!("the task `{}` is a brief: start it with `--kind brief`", a.task);
    }
    if a.geometry.is_some() && a.senses != Senses::Visual {
        bail!("--window and --ppp need --senses visual");
    }
    // A check run audits a stopped drafter run.
    let drafter = if a.kind == Kind::Check {
        let of = a.of.as_deref().unwrap_or_default();
        let d = super::run::locate(of, a.out.as_deref(), None)?;
        if !d.path("out/report.md").exists() {
            bail!("run `{of}` is not stopped: `stop` it first");
        }
        Some(d)
    } else {
        None
    };
    let folios = run_folios(a, drafter.as_ref())?;
    // A brief's start project and rounds.
    let toml = if a.kind == Kind::Brief {
        super::brief::task_toml(root, &a.task)?
    } else {
        None
    };
    let (start, rounds) = toml.map(|t| (t.start, t.rounds)).unwrap_or_default();
    // Every option is validated here, before anything is created: the composition checks the persona, the task and the
    // kind, and the sources are looked up now.
    let blind = run.blind_command();
    let frames = run.path("frames").display().to_string();
    let inp = compose_input(root, a, &blind, &frames, &folios);
    let composed = compose(&inp)?;
    let files = run_files(&inp, &composed)?;
    let bin = a.bin.clone().unwrap_or_else(|| root.join("target/debug"));
    let own = std::env::current_exe().ok();
    // The copied harness is the build's `xtask` next to the product binaries, else the one that is running.
    let xtask_from = [bin.join(exe_name("xtask")), own.clone().unwrap_or_default()]
        .into_iter()
        .find(|p| p.is_file())
        .context("no xtask binary to copy")?;
    // A refusal part-way removes only the folder this call created, never one that was there before.
    let existed = run.dir.exists();
    let built = populate(
        root,
        a,
        version,
        &run,
        &Inputs {
            bin,
            xtask_from,
            drafter,
            composed,
            files,
            folios,
            start,
            rounds,
        },
    );
    if built.is_err() && !existed {
        let _ = std::fs::remove_dir_all(&run.dir);
    }
    built?;
    Ok(run)
}

/// What `prepare` has validated and computed before it creates the run folder.
struct Inputs {
    bin: PathBuf,
    xtask_from: PathBuf,
    drafter: Option<Run>,
    composed: super::compose::Composed,
    files: BTreeMap<String, String>,
    folios: Vec<String>,
    start: Option<String>,
    rounds: Vec<String>,
}

/// Creates the run folder's content and `run.json` (the part of `prepare` that writes).
fn populate(
    root: &Path,
    a: &StartArgs,
    version: &dyn Fn(&Path) -> Result<String>,
    run: &Run,
    inputs: &Inputs,
) -> Result<()> {
    let Inputs {
        bin,
        xtask_from,
        drafter,
        composed,
        files,
        folios,
        start,
        rounds,
    } = inputs;
    for sub in [
        "bin",
        ".harness/bin",
        ".harness/empty-sample",
        ".harness/reference",
        ".harness/looks",
        "work",
        "config",
        "out",
    ] {
        std::fs::create_dir_all(run.path(sub))?;
    }
    copy_file(xtask_from, &run.harness_exe())?;
    for name in ["elektrawatt", "ew"] {
        copy_file(&bin.join(exe_name(name)), &run.product_exe(name))?;
    }
    // The user guide as the build made it; a run without a built guide has an empty one (the guide is a courtesy).
    let book = root.join("target/book");
    if book.is_dir() {
        copy_dir(&book, &run.path("book"))?;
    } else {
        std::fs::create_dir_all(run.path("book"))?;
    }
    // The starter content (symbols, function definitions, forms) the product looks for next to its executable.
    copy_dir(&root.join("content"), &run.path(".harness/content"))?;
    for rel in REFERENCE_FILES {
        copy_file(
            &root.join(rel),
            &run.path(&format!(
                ".harness/reference/{}",
                rel.rsplit('/').next().unwrap_or(rel)
            )),
        )?;
    }
    copy_file(&root.join("tools/blind/HELP.md"), &run.path(".harness/HELP.md"))?;
    // The start project: made once from a copy of the sample and kept in `.harness/`, where a
    // resume or a stateless call takes it from again; `work/project` is its copy, which the prelude opens.
    if let Some(start) = start {
        make_start_project(root, start, &run.path(".harness/start-project"))?;
        copy_dir(&run.path(".harness/start-project"), &run.path("work/project"))?;
    }
    // The task's files, kept in `.harness/` as the start project is.
    let given = super::score::task_dir(root, &a.task).join("files");
    if a.kind != Kind::Check && given.is_dir() {
        copy_dir(&given, &run.path(".harness/files"))?;
        copy_task_files(&given, &run.path("work"))?;
    }
    // The task's hints, which `hint` gives one at a time; a check run has none.
    let hints = root.join(format!("tools/blind/tasks/{}/hints.toml", a.task));
    if a.kind != Kind::Check && hints.is_file() {
        copy_file(&hints, &run.path(".harness/hints.toml"))?;
    }
    let visual = a.senses == Senses::Visual;
    if visual {
        copy_file(
            &root.join("tools/blind/HELP-VISUAL.md"),
            &run.path(".harness/HELP-VISUAL.md"),
        )?;
        std::fs::create_dir_all(run.path("frames"))?;
    }

    std::fs::write(run.path("prompt.md"), &composed.text)?;

    // The prelude: the task's own, or the harness's for a check run (the drafter's project, opened).
    let prelude = if let Some(drafter) = drafter {
        seed_from(drafter, run)?;
        copy_reports(drafter, run)?;
        format!(
            "{}\n{}\n",
            script_header("check prelude"),
            super::run::step_line("file.open", &serde_json::json!({"dir": "project"}))
        )
    } else {
        let task_prelude = root.join(format!("tools/blind/tasks/{}/prelude.uiscript", a.task));
        if task_prelude.is_file() {
            std::fs::read_to_string(&task_prelude)?.replace("\r\n", "\n")
        } else {
            format!("{}\n", script_header(&format!("{} prelude", a.task)))
        }
    };
    std::fs::write(run.path("prelude.uiscript"), prelude)?;
    // A visual run's steps begin with its start frame (visual spec §3.1 item 4), which the keeper paints after the
    // prelude.
    let start_frame = if visual {
        format!("{}\n", super::visual::start_frame_line())
    } else {
        String::new()
    };
    std::fs::write(
        run.path("steps.uiscript"),
        format!("{}\n{start_frame}", script_header("steps")),
    )?;
    std::fs::write(run.path("turns.jsonl"), format!("{}\n", turns_header()))?;
    std::fs::write(run.path("drafter.md"), "")?;
    let app_version = version(&run.product_exe("elektrawatt"))?;
    let geometry = a.geometry.unwrap_or(Geometry::DEFAULT);
    let json = RunJson {
        schema: RUN_SCHEMA.to_owned(),
        run: a.run_id.clone(),
        kind: a.kind.word().to_owned(),
        task: a.task.clone(),
        persona: a.persona.clone(),
        of: a.of.clone(),
        folios: folios.clone(),
        caps: a.caps(),
        files: files.clone(),
        app_version,
        harness_version: HARNESS_VERSION.to_owned(),
        stateless: a.stateless || a.kind == Kind::Check,
        senses: visual.then(|| a.senses.word().to_owned()),
        ppp: visual.then(|| geometry.ppp()),
        window: visual.then_some(geometry.window),
        counts: Counts::default(),
        end: None,
        handed_back: false,
        diverged_at: None,
        replay: "none".to_owned(),
        stale: None,
        clean_before_epilogue: None,
        child_exit: None,
        start: start.clone(),
        rounds: rounds.clone(),
    };
    run.save(&json)?;
    Ok(())
}

fn compose_input<'a>(
    root: &'a Path,
    a: &'a StartArgs,
    blind: &'a str,
    frames: &'a str,
    folios: &'a [String],
) -> ComposeIn<'a> {
    ComposeIn {
        root,
        kind: a.kind,
        task: &a.task,
        persona: a.persona.as_deref(),
        run_id: &a.run_id,
        blind,
        caps: a.caps(),
        senses: a.senses,
        frames,
        folios,
        geometry: a.geometry.unwrap_or(Geometry::DEFAULT),
    }
}

/// The folios of a run: those given with `--folios`; else, for a check run, the drafter's; else none (the sheet is
/// shown whole).
///
/// # Errors
///
/// A drafter run that cannot be read.
pub fn run_folios(a: &StartArgs, drafter: Option<&Run>) -> Result<Vec<String>> {
    if !a.folios.is_empty() {
        return Ok(a.folios.clone());
    }
    if let Some(d) = drafter {
        return Ok(d.load()?.folios);
    }
    Ok(Vec::new())
}

/// Copies the drafter run's reports (`out/check.txt`, `bom.csv`, `score.json`, `report.md`) into the check run's
/// `reports/`: what `report <run> check|bom|score` of the check run prints. The drafter's notes and hand-back stay
/// where they are.
fn copy_reports(drafter: &Run, run: &Run) -> Result<()> {
    std::fs::create_dir_all(run.path("reports"))?;
    for name in [
        "check.txt",
        "bom.csv",
        "score.json",
        "report.md",
        "connections.txt",
        "pages.txt",
    ] {
        let from = drafter.path(&format!("out/{name}"));
        if from.is_file() {
            std::fs::copy(&from, run.path(&format!("reports/{name}")))
                .with_context(|| format!("copying {}", from.display()))?;
        }
    }
    Ok(())
}

/// Reads `elektrawatt --version` of the copied binary: the text after the program's name.
///
/// # Errors
///
/// The program does not run or prints nothing.
pub fn read_version(exe: &Path) -> Result<String> {
    let out = std::process::Command::new(exe)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .output()
        .with_context(|| format!("running {} --version", exe.display()))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let v = text.trim().strip_prefix("elektrawatt ").unwrap_or(text.trim());
    if v.is_empty() {
        bail!("{} --version printed nothing", exe.display());
    }
    Ok(v.to_owned())
}

/// Whether the copied product can paint a frame here: it runs the visual driver over an empty script with a frames
/// folder, which ends at once with exit 0, or with exit 2 when the host has no offscreen adapter.
fn has_offscreen_adapter(run: &Run) -> bool {
    let script = run.path(".harness/probe.uiscript");
    if std::fs::write(&script, format!("{}\n", script_header("probe"))).is_err() {
        return false;
    }
    let probe = run.path(".harness/probe");
    let ok = std::process::Command::new(run.product_exe("elektrawatt"))
        .args(["--headless", "--visual", "--script"])
        .arg(&script)
        .arg("--frames")
        .arg(&probe)
        .arg("--config-dir")
        .arg(&probe)
        .args(
            run.load()
                .map(|j| Geometry::of(&j).app_args())
                .unwrap_or_default(),
        )
        .current_dir(run.path(".harness"))
        .env("EW_CONTENT_DIR", run.path(".harness/content"))
        .stdin(std::process::Stdio::null())
        .output()
        .is_ok_and(|o| o.status.success());
    let _ = std::fs::remove_file(&script);
    let _ = std::fs::remove_dir_all(&probe);
    ok
}

/// The refusal of the `blind start` subcommand when the user guide is not built.
pub const NO_BOOK: &str =
    "the user guide is not built: run `mdbook build docs/book` first, or pass --no-book to start without it";

/// The `blind start` subcommand's refusal of a run without the built user guide (`target/book/index.html`), unless
/// `--no-book` (`no_book`) asks for today's empty book folder. [`start`] and the self-tests do not ask.
pub fn book_refusal(root: &Path, no_book: bool) -> Option<&'static str> {
    (!no_book && !root.join("target/book/index.html").is_file()).then_some(NO_BOOK)
}

/// `start`: for a brief, the proof that the current build can complete it (`check-brief`); then the folder, and, unless
/// `--stateless`, the keeper. A visual run needs an offscreen adapter.
///
/// # Errors
///
/// See [`prepare`]; a brief that is not runnable; no offscreen adapter; the keeper's failure.
pub fn start(root: &Path, a: &StartArgs) -> Result<Run> {
    if a.kind == Kind::Brief {
        let bin = a.bin.clone().unwrap_or_else(|| root.join("target/debug"));
        let c = super::brief::check_brief(root, &a.task, &bin)?;
        if !c.runnable() {
            bail!(
                "harness: the brief `{}` is not runnable on this build:\n{}",
                a.task,
                c.problems.join("\n")
            );
        }
    }
    let run = prepare(root, a, &read_version)?;
    if a.senses == Senses::Visual && !has_offscreen_adapter(&run) {
        let _ = std::fs::remove_dir_all(&run.dir);
        bail!("{}", super::visual::NO_ADAPTER);
    }
    if !(a.stateless || a.kind == Kind::Check) {
        super::keeper::spawn_keeper(&run, false, super::keeper::DEFAULT_IDLE_MINUTES)?;
    }
    Ok(run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blind::testkit::{check_pair, test_run};
    use ew_testdir::Tmp;

    fn write(root: &Path, files: &[(&str, &str)]) {
        for (rel, text) in files {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
    }

    /// A repository of a test: the sample, content, tools/blind with one brief, and a `target/debug` of dummy binaries.
    fn fake_repo(tmp: &Tmp) -> PathBuf {
        let root = tmp.0.join("repo");
        write(
            &root,
            &[
                ("fixtures/sample/sample.ew/project.json", "{}\n"),
                ("content/symbols/x.json", "{}\n"),
                ("tools/blind/HELP.md", "Help {blind}\n"),
                ("tools/blind/HELP-VISUAL.md", "Help visual {blind}\n"),
                ("tools/blind/CHECKER.md", "You check {run}.\n"),
                ("tools/blind/BLIND_DRAFTER.md", "Draft {run}.\n"),
                ("tools/blind/PLAYTESTER.md", "Play {run}.\n"),
                ("tools/blind/ROUND.md", "Ask with {blind} hint {run}.\n"),
                ("tools/blind/tasks/job/task.md", "The job.\n"),
                ("tools/blind/tasks/brief-ut/task.md", "Do it.\n"),
                (
                    "tools/blind/tasks/brief-ut/task.toml",
                    "kind = \"brief\"\ngrade = 1\nversion = 1\nturn_budget = 5\nsenses = [\"text\"]\nareas = [\"x\"]\n\
                     start = \"sample\"\nrounds = [\"R0\"]\n",
                ),
                (
                    "tools/blind/tasks/brief-ut/prelude.uiscript",
                    "{\"$schema\":\"ew.uiscript/1\",\"label\":\"p\"}\n{\"action\":\"file.open\",\"params\":{\"dir\":\"project\"}}\n",
                ),
                (
                    "tools/blind/tasks/brief-ut/hints.toml",
                    "[[hint]]\ntext = \"Look.\"\n",
                ),
                ("tools/blind/tasks/brief-ut/files/parts.csv", "a;b\n"),
                (
                    crate::blind::compose::ACTIONS,
                    "a View \"x\" menu none shortcut none context global params \"\"\n",
                ),
            ],
        );
        for name in ["xtask", "elektrawatt", "ew"] {
            write(&root, &[(&format!("target/debug/{}", exe_name(name)), "binary")]);
        }
        root
    }

    fn args(tmp: &Tmp, id: &str) -> StartArgs {
        StartArgs {
            turns: None,
            kind: Kind::Free,
            senses: Senses::Text,
            task: "job".to_owned(),
            persona: None,
            of: None,
            folios: vec!["101".to_owned()],
            run_id: id.to_owned(),
            out: Some(tmp.0.join("runs")),
            bin: None,
            stateless: false,
            geometry: None,
        }
    }

    fn made(root: &Path, a: &StartArgs) -> Result<Run> {
        prepare(root, a, &|_| Ok("0.0.0".to_owned()))
    }

    /// A drafter run `d1` as `stop` leaves it, with a project.
    fn stopped_drafter(root: &Path, tmp: &Tmp) -> Run {
        let run = made(root, &args(tmp, "d1")).unwrap();
        write(
            &run.dir,
            &[
                ("work/project/marker.txt", "the drafter's project"),
                ("out/report.md", "# Run d1\n"),
                ("out/score.json", "{\"outcome\":\"pass\"}\n"),
                ("out/check.txt", "no findings\n"),
                ("out/bom.csv", "row,Qty\n"),
                ("out/connections.txt", "== wires ==\n"),
                ("out/pages.txt", "== page.describe 101 ==\n"),
                ("out/project-t1.pdf", "pdf"),
                ("drafter.md", "## Turn 1\nsecret notes\n"),
                ("handback.md", "secret opinion\n"),
            ],
        );
        run
    }

    /// The arguments of a check run of `d1`.
    fn check_args(tmp: &Tmp, id: &str) -> StartArgs {
        StartArgs {
            kind: Kind::Check,
            of: Some("d1".to_owned()),
            folios: Vec::new(),
            ..args(tmp, id)
        }
    }

    /// A run lives outside the repository in a folder of its own, under a plain name.
    #[test]
    fn a_folder_inside_the_repository_or_an_existing_run_is_refused() {
        let tmp = Tmp::new("start-refuse");
        let root = fake_repo(&tmp);
        let mut a = args(&tmp, "r1");
        a.out = Some(root.join("runs"));
        let e = made(&root, &a).unwrap_err().to_string();
        assert!(e.contains("inside the repository"), "{e}");
        assert!(inside_repo(&root, &root.join("a/b/c")) && !inside_repo(&root, &tmp.0.join("elsewhere")));
        made(&root, &args(&tmp, "r2")).unwrap();
        let e = made(&root, &args(&tmp, "r2")).unwrap_err().to_string();
        assert!(e.contains("not empty"), "{e}");
        for bad in ["", "../x", ".hidden", "a b", "a/b", "a\\b", "..", &"x".repeat(65)] {
            let e = made(&root, &args(&tmp, bad)).unwrap_err().to_string();
            assert!(e.contains("is not a run ID"), "{bad:?}: {e}");
        }
        made(&root, &args(&tmp, "Job-2.a_b")).unwrap();
    }

    /// The command `blind start` refuses a run while the guide is not built, before it makes a folder, unless it is told
    /// to go without; a run made without the guide has an empty one.
    #[test]
    fn the_start_command_wants_the_built_guide() {
        let tmp = Tmp::new("start-book");
        let root = fake_repo(&tmp);
        let out = tmp.0.join("runs");
        let out_arg = out.to_str().unwrap();
        #[rustfmt::skip]
        let line = ["start", "--kind", "free", "--task", "job", "--run", "b1", "--out", out_arg, "--stateless"];
        let refusal = super::super::run(&line.map(str::to_owned), &root).unwrap_err();
        assert_eq!(refusal.to_string(), NO_BOOK);
        assert!(!out.join("b1").exists());
        assert_eq!(book_refusal(&root, true), None, "--no-book");
        let run = made(&root, &args(&tmp, "b2")).unwrap();
        assert_eq!(std::fs::read_dir(run.path("book")).unwrap().count(), 0);
        write(&root, &[("target/book/index.html", "<html></html>\n")]);
        assert_eq!(book_refusal(&root, false), None);
    }

    /// A check run audits a stopped drafter run: it reads that run's reports and its folios, and nothing of its notes or
    /// its hand-back; it has no keeper whatever the flag says. A drafter reads its own reports, not the checker's.
    #[test]
    fn a_check_run_reads_the_drafters_reports_and_not_its_notes() {
        use crate::blind::protocol::report;
        let tmp = Tmp::new("start-reports");
        let root = fake_repo(&tmp);
        let drafter = stopped_drafter(&root, &tmp);
        let check = made(&root, &check_args(&tmp, "c1")).unwrap();
        let rj = check.load().unwrap();
        assert!(rj.stateless && !drafter.load().unwrap().stateless);
        assert_eq!(rj.folios, ["101"], "the drafter's folios");
        let mut own = check_args(&tmp, "c2");
        own.folios = vec!["102".to_owned()];
        assert_eq!(made(&root, &own).unwrap().load().unwrap().folios, ["102"]);
        let pdf = format!("{}\n", drafter.path("out/project-t1.pdf").display());
        let checkers = "are the checker's";
        for (which, checker_reads, drafter_reads) in [
            ("check", "no findings\n", "no findings\n"),
            ("bom", "row,Qty\n", "row,Qty\n"),
            ("score", "{\"outcome\":\"pass\"}\n\n# Run d1\n", "# Run d1"),
            ("connections", "== wires ==\n", checkers),
            ("pages", "== page.describe 101 ==\n", checkers),
            ("pdf", &pdf, checkers),
            (
                "nonsense",
                "harness: report check, bom",
                "harness: report check, bom",
            ),
        ] {
            for (run, reads) in [(&check, checker_reads), (&drafter, drafter_reads)] {
                let said = report(run, which).unwrap();
                assert!(said.contains(reads), "{which}: {said}");
            }
        }
        assert!(!check.path("reports/project-t1.pdf").exists());
        std::fs::remove_file(drafter.path("out/check.txt")).unwrap();
        assert!(report(&drafter, "check").unwrap().contains("does not exist yet"));
        std::fs::remove_file(drafter.path("out/project-t1.pdf")).unwrap();
        assert_eq!(
            report(&check, "pdf").unwrap(),
            "harness: the drafter's out/project-t1.pdf does not exist\n"
        );
        // No file of the check run's folder holds a word of the drafter's notes.
        let mut folders = vec![check.dir.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if let Ok(text) = std::fs::read_to_string(&path) {
                    assert!(!text.contains("secret"), "{}", path.display());
                }
            }
        }
    }

    /// A check run's project is a copy of the drafter's in `work/`: it comes back after `work/` was deleted, and `resume`
    /// puts it back in a clean `work/`.
    #[test]
    fn a_check_runs_project_is_put_back() {
        let tmp = Tmp::new("start-reseed");
        let (drafter, check) = check_pair(&tmp);
        reseed_check_project(&check).unwrap();
        assert!(check.path("work/project/marker.txt").is_file());
        write(
            &check.dir,
            &[("work/project/marker.txt", "changed"), ("work/leftover.txt", "x")],
        );
        // There is no copied harness in the fixture, so the keeper cannot start: the folder is what is checked.
        assert!(super::super::resume(&check).is_err());
        assert_eq!(
            std::fs::read_to_string(check.path("work/project/marker.txt")).unwrap(),
            "the drafter's project"
        );
        assert!(!check.path("work/leftover.txt").exists());
        // A run of another kind needs nothing; a drafter that is gone is an error.
        let plain_tmp = Tmp::new("start-reseed-plain");
        let plain = test_run(&plain_tmp);
        reseed_check_project(&plain).unwrap();
        assert!(!plain.path("work/project").exists());
        std::fs::remove_dir_all(&drafter.dir).unwrap();
        assert!(reseed_check_project(&check).is_err());
    }

    /// A refused `start` leaves no run folder behind, also where it fails part-way, and the same name then starts. A
    /// folder that was there before stays.
    #[test]
    fn a_refused_start_leaves_no_run_folder() {
        let tmp = Tmp::new("start-refused-clean");
        let root = fake_repo(&tmp);
        let early = made(&root, &check_args(&tmp, "early")).unwrap_err().to_string();
        assert!(early.contains("d1"), "no drafter run yet: {early}");
        made(&root, &args(&tmp, "d1")).unwrap();
        let early = made(&root, &check_args(&tmp, "early")).unwrap_err().to_string();
        assert!(early.contains("is not stopped"), "{early}");
        std::fs::remove_dir_all(tmp.0.join("runs/d1")).unwrap();
        stopped_drafter(&root, &tmp);
        let geometry = Geometry::parse(Some("2560x1440"), Some("1")).ok();
        #[rustfmt::skip]
        let rows = [
            ("r1", StartArgs { persona: Some("x".to_owned()), ..check_args(&tmp, "r1") }, "has no persona"),
            ("r2", StartArgs { of: None, ..check_args(&tmp, "r2") }, "needs `--of"),
            ("r3", StartArgs { persona: Some("nobody".to_owned()), ..args(&tmp, "r3") }, "personas/nobody.md"),
            ("r4", StartArgs { geometry, ..args(&tmp, "r4") }, "need --senses visual"),
        ];
        for (id, a, words) in rows {
            let e = format!("{:#}", made(&root, &a).unwrap_err());
            assert!(e.contains(words), "{id}: {e}");
            assert!(!tmp.0.join("runs").join(id).exists(), "{id}");
        }
        // Part-way: the program's version cannot be read, and the sample of a brief is missing.
        let a = args(&tmp, "r5");
        assert!(prepare(&root, &a, &|_| anyhow::bail!("no version")).is_err());
        assert!(!tmp.0.join("runs/r5").exists());
        made(&root, &a).unwrap();
        std::fs::remove_dir_all(root.join("fixtures/sample/sample.ew")).unwrap();
        let brief = StartArgs {
            kind: Kind::Brief,
            task: "brief-ut".to_owned(),
            ..args(&tmp, "r6")
        };
        let e = made(&root, &brief).unwrap_err().to_string();
        assert_eq!(
            e,
            "the task's start project sample could not be made: fixtures/sample/sample.ew is missing"
        );
        assert!(!tmp.0.join("runs/r6").exists());
        std::fs::create_dir_all(tmp.0.join("runs/r6")).unwrap();
        assert!(made(&root, &brief).is_err());
        assert!(tmp.0.join("runs/r6").is_dir(), "it was there before");
    }

    /// A task starts on a project that the harness knows; for another one nothing is made.
    #[test]
    fn a_start_project_that_the_harness_does_not_know_is_refused() {
        let tmp = Tmp::new("start-project");
        let root = fake_repo(&tmp);
        let dest = tmp.0.join("dest");
        let e = make_start_project(&root, "golden-a", &dest)
            .unwrap_err()
            .to_string();
        assert_eq!(
            e,
            "the task's start project golden-a could not be made: task.toml: `start` is `sample`"
        );
        assert!(!dest.exists());
        make_start_project(&root, "sample", &dest).unwrap();
        assert!(dest.join("project.json").is_file());
    }

    /// A started run holds its copies of the harness, the product and the texts, no time and no name; a brief's run holds
    /// its start project, its files, its hints and its rounds, and a replay gets the project and the files too. A visual
    /// run records its window and passes it to the program.
    #[test]
    fn a_started_run_holds_its_copies_and_its_tasks_project_and_files() {
        let tmp = Tmp::new("start");
        let root = fake_repo(&tmp);
        write(&root, &[("target/book/index.html", "<html></html>\n")]);
        let mut a = args(&tmp, "u1");
        a.kind = Kind::Brief;
        a.task = "brief-ut".to_owned();
        a.turns = Some(a.caps().turns * 2);
        let run = made(&root, &a).unwrap();
        let read =
            |p: PathBuf| std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        for (rel, text) in [
            ("work/project/project.json", "{}\n"),
            ("work/parts.csv", "a;b\n"),
            (".harness/hints.toml", "[[hint]]\ntext = \"Look.\"\n"),
            (".harness/content/symbols/x.json", "{}\n"),
            (".harness/HELP.md", "Help {blind}\n"),
            (
                ".harness/reference/actions.txt",
                "a View \"x\" menu none shortcut none context global params \"\"\n",
            ),
            ("book/index.html", "<html></html>\n"),
            ("drafter.md", ""),
        ] {
            assert_eq!(read(run.path(rel)), text, "{rel}");
        }
        for folder in ["config", "out"] {
            assert!(run.path(folder).is_dir(), "{folder}");
        }
        assert!(!run.path("frames").exists(), "a text run has no frames");
        let prompt = read(run.path("prompt.md"));
        let asks = format!("Ask with {} hint u1.", run.blind_command());
        assert!(prompt.contains(&asks), "{asks}: {prompt}");
        for exe in [
            run.harness_exe(),
            run.product_exe("elektrawatt"),
            run.product_exe("ew"),
        ] {
            assert!(exe.is_file(), "{}", exe.display());
        }
        assert!(
            std::fs::read_dir(run.path(".harness/empty-sample"))
                .unwrap()
                .next()
                .is_none()
        );
        let rj = run.load().unwrap();
        assert_eq!((rj.start.as_deref(), &*rj.app_version), (Some("sample"), "0.0.0"));
        assert_eq!(rj.rounds, ["R0"]);
        assert_eq!(
            rj.files.get("tools/blind/HELP.md"),
            Some(&crate::blind::run::sha256_hex(b"Help {blind}\n")),
            "a run records the digests of its files"
        );
        let base = Kind::Brief.caps();
        assert_eq!(
            (rj.caps.turns, rj.caps.steps, rj.caps.looks),
            (base.turns * 2, base.steps * 2, base.looks * 2)
        );
        assert_eq!(rj.caps.refusals, base.refusals);
        a.turns = Some(0);
        assert_eq!(a.caps(), base, "no turns asked for");
        for rel in ["run.json", "turns.jsonl", "steps.uiscript", "prelude.uiscript"] {
            let text = read(run.path(rel));
            for word in ["host", "user", "timestamp", "\"date\"", "\"pid\""] {
                assert!(!text.contains(word), "{rel}: {word}");
            }
        }
        // Both come back as they were given after `work/` was deleted.
        write(
            &run.dir,
            &[
                ("work/project/project.json", "changed"),
                ("work/parts.csv", "changed"),
            ],
        );
        std::fs::remove_dir_all(run.path("work")).unwrap();
        reseed_check_project(&run).unwrap();
        assert_eq!(read(run.path("work/project/project.json")), "{}\n");
        assert_eq!(read(run.path("work/parts.csv")), "a;b\n");
        // A replay makes them before its product starts, which here is not there.
        write(&run.dir, &[("transcript.jsonl", "{}\n")]);
        let inputs = crate::blind::replay::load_inputs(&run.dir).unwrap();
        let replayed = tmp.0.join("replay");
        assert!(crate::blind::replay::replay_in(&root, &tmp.0.join("nothing"), &inputs, &replayed).is_err());
        assert_eq!(read(replayed.join("work/project/project.json")), "{}\n");
        assert_eq!(read(replayed.join("work/parts.csv")), "a;b\n");

        for (id, geometry, window, flags, picture) in [
            (
                "v1",
                None,
                [1920, 1080],
                &[][..],
                "This run's picture is 1920 × 1108 pixels: `x` from 0 to 1919, `y` from 0 to 1107;",
            ),
            (
                "v2",
                Geometry::parse(Some("2560x1440"), Some("1")).ok(),
                [2560, 1440],
                &["--window", "2560x1440", "--ppp", "1"],
                "This run's picture is 2560 × 1468 pixels: `x` from 0 to 2559, `y` from 0 to 1467;",
            ),
        ] {
            let mut a = args(&tmp, id);
            (a.senses, a.geometry, a.folios) = (Senses::Visual, geometry, Vec::new());
            let run = made(&root, &a).unwrap();
            let rj = run.load().unwrap();
            assert_eq!((rj.window, rj.ppp), (Some(window), Some(1.0)), "{id}");
            assert_eq!((rj.folios.len(), rj.start), (0, None), "{id} was given neither");
            assert!(!run.path("work/project").exists(), "{id}");
            let command = super::super::session::ProcessProduct::command(&run, "record.ewcmd");
            let argv: Vec<_> = command.get_args().map(|s| s.to_string_lossy()).collect();
            assert!(argv.iter().any(|x| x == "--visual"), "{argv:?}");
            assert_eq!(
                argv.iter().any(|x| x == "--window"),
                !flags.is_empty(),
                "{argv:?}"
            );
            assert!(
                flags.is_empty() || argv.windows(4).any(|w| w == flags),
                "{argv:?}"
            );
            let prompt = read(run.path("prompt.md"));
            assert!(prompt.contains(picture), "{id}: {prompt}");
            assert!(run.path("frames").is_dir() && run.path("work").is_dir(), "{id}");
            assert_eq!(read(run.path(".harness/HELP-VISUAL.md")), "Help visual {blind}\n");
        }
    }
}
