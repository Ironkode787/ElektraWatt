// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Recording, bless and replay.
//!
//! The UI script is the replay artefact: a run's `steps.uiscript` (prelude, the agent's steps, the epilogue) replayed
//! through the built binary reproduces the run's outcomes and its `page.describe` epilogue. **R1** every step's action,
//! outcome and reason equal `outcomes.jsonl`; **R2** the epilogue's page texts equal `epilogue.txt` byte for byte; **R3**
//! when the run's own `transcript.jsonl` is at hand the normalised transcripts are compared and the differing lines are
//! counted, as a report and not as a failure (a reviewed vocabulary change alters describe text without changing what the
//! agent could do). R1 and R2 decide. A raw UUID in a replayed line is a product defect and fails the replay, naming the
//! line.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use super::normalise::{Normaliser, absolute_path_in, find_uuid_line, first_uuid};
use super::run::{Run, RunJson, Turn, is_selftest, read_script, script_header, step_line};
use super::score::{Score, score_json, score_markdown, score_run};

/// The folder of the committed recordings.
pub fn recordings_dir(root: &Path) -> PathBuf {
    root.join("tools/blind/recordings")
}

/// `outcomes.jsonl` from the lines of a transcript (after its header): `step`, `action`, `outcome`, `reason` per step;
/// in a visual run `step`, `input` and `dispatched` per input and `frame` and `dispatched` per frame (visual spec
/// §5.3), with `closed` once the application has closed.
pub fn outcomes_jsonl(transcript: &[String]) -> Result<String> {
    let mut out = String::new();
    for line in transcript {
        let v: Value =
            serde_json::from_str(line).with_context(|| format!("not a transcript line: {line}"))?;
        let mut o = if v.get("input").is_some() {
            json!({"step": v["step"], "input": v["input"], "dispatched": v["dispatched"]})
        } else if v.get("frame").is_some() {
            json!({"frame": v["frame"], "dispatched": v["dispatched"]})
        } else {
            json!({
                "step": v["step"],
                "action": v["action"],
                "outcome": v["outcome"],
                "reason": v["reason"],
            })
        };
        if let Some(closed) = v.get("closed") {
            o["closed"] = closed.clone();
        }
        out.push_str(&format!("{o}\n"));
    }
    Ok(out)
}

/// `epilogue.txt`: the `page.describe` texts of the epilogue, each as `== page.describe <folio> ==` and its text. `lines`
/// are the transcript lines of the whole script (prelude and steps), `prelude` the number of prelude steps and `range`
/// the epilogue's 1-based lines in `steps.uiscript`.
pub fn epilogue_text(steps: &[(String, Value)], lines: &[String], prelude: usize, range: [u32; 2]) -> String {
    let mut out = String::new();
    for k in range[0]..=range[1] {
        let k = k as usize;
        let (Some((action, params)), Some(line)) = (steps.get(k - 1), lines.get(prelude + k - 1)) else {
            continue;
        };
        if action != "page.describe" {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(text) = v["describe"].as_str() {
            let folio = params["folio"].as_str().unwrap_or("");
            out.push_str(&format!("== page.describe {folio} ==\n{text}\n"));
        }
    }
    out
}

/// What a replay needs, from a recording or a stopped run.
#[derive(Clone, Debug)]
pub struct Inputs {
    /// The prelude's steps.
    pub prelude: Vec<(String, Value)>,
    /// The steps after the prelude (the agent's, the looks, the epilogue).
    pub steps: Vec<(String, Value)>,
    /// The expected `outcomes.jsonl` lines, parsed.
    pub outcomes: Vec<Value>,
    /// The expected `epilogue.txt`.
    pub epilogue: String,
    /// The epilogue's range in `steps.uiscript`, if the run had one.
    pub epilogue_range: Option<[u32; 2]>,
    /// The run's own transcript lines, normalised with its folder, when at hand (for R3).
    pub transcript: Option<Vec<String>>,
    /// Why the recording is stale, if it is.
    pub stale: Option<String>,
    /// Whether the run is a visual run (its script has input and frame lines).
    pub visual: bool,
    /// `replay --frames <dir>`: where a visual replay paints its frames (none without).
    pub paint_into: Option<PathBuf>,
    /// A visual run's window size and scale, as its `run.json` records it.
    pub geometry: super::visual::Geometry,
    /// The run's start project (`sample`): the replay makes it as `work/project` first.
    pub start: Option<String>,
    /// The run's task: the replay puts its files into the work folder.
    pub task: String,
}

impl Inputs {
    /// These inputs cut to the prelude and the first `step` steps after it: the steps, the outcomes they are compared
    /// with (counted from the first prelude step, as the transcript is), and no epilogue or transcript of the whole run.
    fn until(&mut self, step: usize) {
        self.steps.truncate(step);
        self.outcomes.truncate(self.prelude.len() + step);
        self.epilogue.clear();
        self.epilogue_range = None;
        self.transcript = None;
    }
}

fn epilogue_range(turns: &[Turn]) -> Option<[u32; 2]> {
    turns
        .iter()
        .rev()
        .find(|t| t.kind == "epilogue")
        .and_then(|t| t.steps)
}

/// Reads the inputs of the replay from `dir`: a recording (with `outcomes.jsonl`) or a stopped run folder.
///
/// # Errors
///
/// A file that is missing or not valid.
pub fn load_inputs(dir: &Path) -> Result<Inputs> {
    let prelude = read_script(&dir.join("prelude.uiscript"))?;
    let steps = read_script(&dir.join("steps.uiscript"))?;
    let turns_text = std::fs::read_to_string(dir.join("turns.jsonl")).context("reading turns.jsonl")?;
    let turns: Vec<Turn> = turns_text
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(serde_json::from_str)
        .collect::<std::result::Result<_, _>>()
        .context("parsing turns.jsonl")?;
    let range = epilogue_range(&turns);
    let rj: RunJson =
        serde_json::from_str(&std::fs::read_to_string(dir.join("run.json")).context("reading run.json")?)
            .context("parsing run.json")?;
    let visual = rj.visual();
    let geometry = super::visual::Geometry::of(&rj);
    let (outcomes, epilogue, transcript) = if dir.join("outcomes.jsonl").is_file() {
        let outcomes = std::fs::read_to_string(dir.join("outcomes.jsonl"))?
            .lines()
            .map(serde_json::from_str)
            .collect::<std::result::Result<Vec<Value>, _>>()?;
        let epilogue = std::fs::read_to_string(dir.join("epilogue.txt"))
            .unwrap_or_default()
            .replace("\r\n", "\n");
        (outcomes, epilogue, None)
    } else {
        let text =
            std::fs::read_to_string(dir.join("transcript.jsonl")).context("reading transcript.jsonl")?;
        let lines: Vec<String> = text.lines().skip(1).map(str::to_owned).collect();
        let outcomes = outcomes_jsonl(&lines)?
            .lines()
            .map(serde_json::from_str)
            .collect::<std::result::Result<Vec<Value>, _>>()?;
        let epilogue = range.map_or_else(String::new, |r| epilogue_text(&steps, &lines, prelude.len(), r));
        // The run's own lines are normalised like the replay's: with this run folder's path.
        let norm = Normaliser::new(dir);
        (
            outcomes,
            epilogue,
            Some(lines.iter().map(|l| norm.text(l)).collect()),
        )
    };
    Ok(Inputs {
        prelude,
        steps,
        outcomes,
        epilogue,
        epilogue_range: range,
        transcript,
        stale: rj.stale,
        visual,
        paint_into: None,
        geometry,
        start: rj.start,
        task: rj.task,
    })
}

/// What one replay found.
#[derive(Clone, Debug, Default)]
pub struct Replayed {
    /// The transcript lines of the replay (after the header), the run folder and the version normalised.
    pub lines: Vec<String>,
    /// R1 failures: a step whose action, outcome or reason differs, or a missing step.
    pub r1: Vec<String>,
    /// R2 failures: the epilogue text differs.
    pub r2: Vec<String>,
    /// A raw UUID in a line: `(line, uuid)`.
    pub uuid: Option<(usize, String)>,
    /// The number of lines that differ from the run's own transcript, when it is at hand.
    pub r3: Option<usize>,
    /// The product's standard output as written, its header line first (for `rescore`).
    pub raw: Vec<String>,
}

impl Replayed {
    /// Whether R1 and R2 hold and no UUID reached the output.
    pub fn ok(&self) -> bool {
        self.r1.is_empty() && self.r2.is_empty() && self.uuid.is_none()
    }

    /// The failures as text.
    pub fn failures(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        out.extend(self.r1.iter().map(|m| format!("R1 {m}")));
        out.extend(self.r2.iter().map(|m| format!("R2 {m}")));
        if let Some((line, uuid)) = &self.uuid {
            out.push(format!(
                "a raw UUID {uuid} reached the output at transcript line {line}: a product defect"
            ));
        }
        out
    }
}

static REPLAYS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A fresh scratch folder for one replay: `<temp>/ew-blind-replay/<token>-<n>`.
fn scratch() -> PathBuf {
    let n = REPLAYS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let token: String = super::keeper::new_token().chars().take(8).collect();
    std::env::temp_dir()
        .join("ew-blind-replay")
        .join(format!("{token}-{n}"))
}

/// Runs the combined script of `inputs` through `elektrawatt` in a fresh folder and compares.
///
/// # Errors
///
/// The product does not start.
pub fn replay_once(root: &Path, exe: &Path, inputs: &Inputs) -> Result<Replayed> {
    let dir = scratch();
    let result = replay_in(root, exe, inputs, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// The product's command line of a replay in `dir`. A visual recording replays through the visual driver at the run's
/// window size and scale (a 1920 recording at 1920): without frames (laid out, never painted) unless asked.
pub fn replay_command(exe: &Path, inputs: &Inputs, dir: &Path) -> Command {
    let mut command = Command::new(exe);
    command
        .args(["--headless", "--script"])
        .arg(dir.join("replay.uiscript"))
        .args(["--keep-going", "--config-dir"])
        .arg(dir.join("config"));
    if inputs.visual {
        command.arg("--visual");
        match &inputs.paint_into {
            Some(frames) => command.arg("--frames").arg(frames),
            None => command.arg("--no-frames"),
        };
        command.args(inputs.geometry.app_args());
    }
    command
}

/// The run of `inputs` played through `elektrawatt` to its step `step` after the prelude, in the folder `at`, which is
/// kept: its project (`work/project`), its script and, for a visual run, its frames (`frames/`), for a builder to look at
/// the state a persona was stuck in. Returns the steps the replay wrote and the text that says where it stands, its
/// last transcript line among it.
///
/// # Errors
///
/// The product does not start.
pub fn replay_until(
    root: &Path,
    exe: &Path,
    mut inputs: Inputs,
    step: usize,
    at: &Path,
) -> Result<(usize, String)> {
    let total = inputs.steps.len();
    inputs.until(step);
    if inputs.visual && inputs.paint_into.is_none() {
        inputs.paint_into = Some(at.join("frames"));
    }
    let replayed = replay_in(root, exe, &inputs, at)?;
    let written = replayed.lines.len().saturating_sub(inputs.prelude.len());
    let mut text = format!(
        "the run at its step {step} of {}: {} (the project in work/project, the script replay.uiscript{})",
        total,
        at.display(),
        if inputs.visual {
            ", the frames in frames/"
        } else {
            ""
        }
    );
    if let Some(last) = replayed.raw.last() {
        text.push_str(&format!("\nits last line: {last}"));
    }
    for problem in &replayed.r1 {
        text.push_str(&format!("\n{problem}"));
    }
    Ok((written, text))
}

/// Runs the combined script of `inputs` through `elektrawatt` in `dir` (its `work` folder the product's) and compares;
/// the folder is kept.
///
/// # Errors
///
/// The product does not start.
pub fn replay_in(root: &Path, exe: &Path, inputs: &Inputs, dir: &Path) -> Result<Replayed> {
    let dir = dir.to_path_buf();
    std::fs::create_dir_all(dir.join("work"))?;
    std::fs::create_dir_all(dir.join("config"))?;
    std::fs::create_dir_all(dir.join("empty-sample"))?;
    std::fs::create_dir_all(dir.join("book"))?;
    super::start::copy_task_files(
        &super::score::task_dir(root, &inputs.task).join("files"),
        &dir.join("work"),
    )?;
    // The start project, from a copy of the sample.
    if let Some(start) = &inputs.start {
        super::start::make_start_project(root, start, &dir.join("work/project"))?;
    }
    let mut script = format!("{}\n", script_header("replay"));
    for (a, p) in inputs.prelude.iter().chain(&inputs.steps) {
        script.push_str(&step_line(a, p));
        script.push('\n');
    }
    std::fs::write(dir.join("replay.uiscript"), script)?;
    let out = replay_command(exe, inputs, &dir)
        .current_dir(dir.join("work"))
        .env("EW_SAMPLE_DIR", dir.join("empty-sample"))
        .env("EW_DOCS_DIR", dir.join("book"))
        .env("EW_CONTENT_DIR", root.join("content"))
        .env_remove("EW_CONFIG_DIR")
        .env_remove("SOURCE_DATE_EPOCH")
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("running {}", exe.display()))?;
    let normaliser = Normaliser::new(&dir);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let raw: Vec<&str> = text.lines().collect();
    let mut result = Replayed {
        raw: raw.iter().map(|l| (*l).to_owned()).collect(),
        ..Replayed::default()
    };
    let body: Vec<&str> = raw.iter().skip(1).copied().collect();
    result.uuid = find_uuid_line(body.iter().copied());
    result.lines = body.iter().map(|l| normaliser.text(l)).collect();
    let expected = &inputs.outcomes;
    if body.len() < expected.len() {
        let err = String::from_utf8_lossy(&out.stderr);
        result.r1.push(format!(
            "the replay wrote {} steps and the recording has {} (stderr: {})",
            body.len(),
            expected.len(),
            err.lines().next().unwrap_or("")
        ));
    }
    for (i, want) in expected.iter().enumerate() {
        let Some(line) = body.get(i) else { break };
        let Ok(got) = serde_json::from_str::<Value>(line) else {
            result.r1.push(format!("step {}: not a transcript line", i + 1));
            continue;
        };
        // R1, and R1v for a visual input or frame line: the inputs' dispatched actions and the frame names.
        for key in [
            "action",
            "outcome",
            "reason",
            "input",
            "dispatched",
            "frame",
            "closed",
        ] {
            if got[key] != want[key] {
                result.r1.push(format!(
                    "step {} ({}): {key} was {} and is now {}",
                    i + 1,
                    want["action"].as_str().unwrap_or("?"),
                    want[key],
                    got[key]
                ));
                break;
            }
        }
    }
    if let Some(range) = inputs.epilogue_range {
        let owned: Vec<String> = body.iter().map(|l| (*l).to_owned()).collect();
        let text = epilogue_text(&inputs.steps, &owned, inputs.prelude.len(), range);
        if text != inputs.epilogue {
            let at = text
                .lines()
                .zip(inputs.epilogue.lines())
                .position(|(a, b)| a != b)
                .map_or_else(
                    || text.lines().count().min(inputs.epilogue.lines().count()) + 1,
                    |i| i + 1,
                );
            result.r2.push(format!(
                "the epilogue's page texts differ from epilogue.txt at its line {at}"
            ));
        }
    } else if !inputs.epilogue.is_empty() {
        result
            .r2
            .push("the recording has an epilogue text and no epilogue".to_owned());
    }
    if let Some(own) = &inputs.transcript {
        let differing = own.iter().zip(&result.lines).filter(|(a, b)| a != b).count()
            + own.len().abs_diff(result.lines.len());
        result.r3 = Some(differing);
    }
    Ok(result)
}

/// The result of `replay [--twice]`.
#[derive(Clone, Debug)]
pub struct ReplayReport {
    /// The first replay.
    pub first: Replayed,
    /// The second (`--twice`), in another fresh folder.
    pub second: Option<Replayed>,
    /// Where the two replays differed: the first differing transcript line, 1-based.
    pub twice_differs_at: Option<usize>,
}

impl ReplayReport {
    /// Whether every check holds.
    pub fn ok(&self) -> bool {
        self.first.ok() && self.second.as_ref().is_none_or(Replayed::ok) && self.twice_differs_at.is_none()
    }
}

/// Replays `inputs` once, or twice in two fresh folders (which catches a derived name that depends on the random IDs of a
/// new project).
///
/// # Errors
///
/// The product does not start.
pub fn replay(root: &Path, exe: &Path, inputs: &Inputs, twice: bool) -> Result<ReplayReport> {
    let first = replay_once(root, exe, inputs)?;
    let (second, differs) = if twice {
        let second = replay_once(root, exe, inputs)?;
        let at = first
            .lines
            .iter()
            .zip(&second.lines)
            .position(|(a, b)| a != b)
            .or_else(|| {
                (first.lines.len() != second.lines.len()).then(|| first.lines.len().min(second.lines.len()))
            })
            .map(|i| i + 1);
        (Some(second), at)
    } else {
        (None, None)
    };
    Ok(ReplayReport {
        first,
        second,
        twice_differs_at: differs,
    })
}

/// The text `replay` prints.
pub fn replay_text(report: &ReplayReport) -> String {
    let mut out = String::new();
    for f in report.first.failures() {
        out.push_str(&format!("FAIL {f}\n"));
    }
    if let Some(s) = &report.second {
        for f in s.failures() {
            out.push_str(&format!("FAIL (second replay) {f}\n"));
        }
    }
    if let Some(at) = report.twice_differs_at {
        out.push_str(&format!("FAIL the two replays differ at transcript line {at}\n"));
    }
    if let Some(n) = report.first.r3 {
        out.push_str(&format!(
            "R3 {n} transcript line(s) differ from the run's own transcript (a report, not a failure)\n"
        ));
    }
    out.push_str(if report.ok() {
        "replay ok: R1 and R2 hold\n"
    } else {
        "replay FAILED\n"
    });
    out
}

/// `bless <run> --as <name> [--replay check|none]`: copies the replay inputs and the evidence into
/// `tools/blind/recordings/<name>/`, normalised (the full transcript is not committed).
///
/// # Errors
///
/// A run that is not stopped, lost or diverged; an absolute path in what would be committed.
pub fn bless(root: &Path, run: &Run, name: &str, replay: &str) -> Result<PathBuf> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        bail!("`{name}` is not a recording name");
    }
    if !matches!(replay, "check" | "none") {
        bail!("--replay is check or none");
    }
    let rj = run.load()?;
    if matches!(rj.end.as_deref(), Some("lost" | "diverged")) {
        bail!(
            "run `{}` ended `{}`: it is not blessed",
            rj.run,
            rj.end.as_deref().unwrap_or("")
        );
    }
    if !run.path("out/report.md").exists() {
        bail!("run `{}` is not stopped (`stop` writes out/report.md)", rj.run);
    }
    let inputs = load_inputs(&run.dir)?;
    let steps_n = inputs.steps.len();
    if replay == "check" && steps_n + inputs.prelude.len() > 100 {
        bail!(
            "a recording with replay = \"check\" has at most 100 steps; this one has {}",
            steps_n + inputs.prelude.len()
        );
    }
    let norm = Normaliser::new(&run.dir);
    // The task's committed prelude, normalised like the run's own prelude, so that the two compare like for like.
    let task_prelude =
        std::fs::read_to_string(root.join(format!("tools/blind/tasks/{}/prelude.uiscript", rj.task)))
            .ok()
            .map(|t| norm.text(&t.replace("\r\n", "\n")));
    let mut files: Vec<(String, String)> = Vec::new();
    let read = |rel: &str| std::fs::read_to_string(run.path(rel)).map(|t| t.replace("\r\n", "\n"));
    for rel in [
        "prompt.md",
        "prelude.uiscript",
        "steps.uiscript",
        "turns.jsonl",
        "drafter.md",
        "handback.md",
        "checker.md",
        "friction.jsonl",
        "out/report.md",
        "out/check.txt",
        "out/bom.csv",
        "out/score.json",
    ] {
        if let Ok(text) = read(rel) {
            files.push((rel.to_owned(), norm.text(&text)));
        }
    }
    files.push(("outcomes.jsonl".to_owned(), outcomes_jsonl(&run.transcript()?)?));
    files.push(("epilogue.txt".to_owned(), norm.text(&inputs.epilogue)));
    // The PDF's digest ties a drafter run's recording to the PDF attached to the release. It is evidence only,
    // never compared, and not reproducible: a new project mints random IDs that reach the PDF. The self-test
    // recording therefore leaves it out, or every bless would change a committed file.
    if !is_selftest(&rj.task)
        && let Ok(pdf) = std::fs::read_to_string(run.path("out/project-t1.pdf.sha256"))
    {
        files.push(("out/project-t1.pdf.sha256".to_owned(), pdf));
    }
    if let Ok(log) = read("record.ewcmd") {
        files.push(("record.ewcmd.txt".to_owned(), alias_uuids(&norm.text(&log))));
    }
    files.push((
        "run.json".to_owned(),
        format!(
            "{}\n",
            serde_json::to_string_pretty(&recorded_run_json(&rj, replay))?
        ),
    ));
    for (rel, text) in &files {
        if let Some(path) = absolute_path_in(text) {
            bail!("{rel} holds an absolute path ({path}): a recording holds none");
        }
        if let Some(msg) = raw_uuid_refusal(rel, text, task_prelude.as_deref()) {
            bail!("{msg}");
        }
    }
    let dest = recordings_dir(root).join(name);
    if dest.exists() {
        std::fs::remove_dir_all(&dest)?;
    }
    for (rel, text) in files {
        let path = dest.join(&rel);
        std::fs::create_dir_all(path.parent().context("a path without a parent")?)?;
        std::fs::write(path, text)?;
    }
    Ok(dest)
}

/// The `run.json` a recording keeps of the run `rj`, blessed with `replay`: not stale. A self-test recording keeps no
/// digests (no `files`): its replay (R1, R2) is the evidence, and the digests of the
/// reference and task files, which many changes re-bless, only made merge conflicts. A persona or check recording
/// keeps both: they mark a recording made under older references.
fn recorded_run_json(rj: &RunJson, replay: &str) -> RunJson {
    let mut recorded = rj.clone();
    recorded.replay = replay.to_owned();
    recorded.stale = None;
    if is_selftest(&rj.task) {
        recorded.files.clear();
    }
    recorded
}

/// `rescore <recording> [--bin <dir>] [--write]`: scores a committed recording again through the harness's own
/// scoring path. The recording is replayed into a scratch run folder (R1 and R2 must hold), the run's exports are made
/// with the built `ew` as `stop` makes them, and [`score_run`] scores the folder. With `write` the recording's `out/score.json` and the score section of its `out/report.md` are replaced.
/// Returns the new score.
///
/// # Errors
///
/// A recording that does not load, a replay that fails R1 or R2, a binary that is not built.
pub fn rescore(root: &Path, bin: &Path, name: &str, write: bool) -> Result<Score> {
    let rec = recordings_dir(root).join(name);
    let inputs = load_inputs(&rec)?;
    if let Some(stale) = &inputs.stale {
        bail!("recording `{name}` is stale ({stale}): it is not re-scored");
    }
    let exe = |n: &str| bin.join(format!("{n}{}", std::env::consts::EXE_SUFFIX));
    for n in ["elektrawatt", "ew"] {
        if !exe(n).is_file() {
            bail!(
                "{} is not built (cargo build -p elektrawatt -p ew)",
                exe(n).display()
            );
        }
    }
    let dir = std::env::temp_dir().join("ew-blind-rescore").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    let result = (|| -> Result<Score> {
        std::fs::create_dir_all(dir.join(".harness/bin"))?;
        std::fs::create_dir_all(dir.join(".harness/empty-sample"))?;
        for rel in ["run.json", "prelude.uiscript", "steps.uiscript", "turns.jsonl"] {
            std::fs::copy(rec.join(rel), dir.join(rel)).with_context(|| format!("copying {rel}"))?;
        }
        std::fs::copy(
            exe("ew"),
            dir.join(format!(".harness/bin/ew{}", std::env::consts::EXE_SUFFIX)),
        )?;
        super::run::copy_dir(&root.join("content"), &dir.join(".harness/content"))?;
        let replayed = replay_in(root, &exe("elektrawatt"), &inputs, &dir)?;
        if !replayed.ok() {
            bail!("the replay of `{name}` fails: {}", replayed.failures().join("; "));
        }
        let mut transcript = replayed.raw.join("\n");
        transcript.push('\n');
        std::fs::write(dir.join("transcript.jsonl"), transcript)?;
        let run = Run { dir: dir.clone() };
        std::fs::create_dir_all(run.path("out"))?;
        let facts = super::stop::exports_of(&run)?;
        let score = score_run(root, &run, facts)?;
        if write {
            let norm = Normaliser::new(&dir);
            let json = norm.text(&score_json(&score)?);
            if let Some(path) = absolute_path_in(&json) {
                bail!("the new score holds an absolute path ({path})");
            }
            std::fs::write(rec.join("out/score.json"), json)?;
            let report_path = rec.join("out/report.md");
            let report = std::fs::read_to_string(&report_path)
                .context("reading out/report.md")?
                .replace("\r\n", "\n");
            std::fs::write(&report_path, with_score_section(&report, &score_markdown(&score)))?;
        }
        Ok(score)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// `report` with its `## Score` section (up to the next `## ` heading) replaced by `section`; a report without one gets
/// it after its first paragraph.
pub fn with_score_section(report: &str, section: &str) -> String {
    let Some(start) = report.find("## Score\n") else {
        return match report.find("\n\n") {
            Some(i) => format!("{}{section}{}", &report[..i + 2], &report[i + 2..]),
            None => format!("{report}\n{section}"),
        };
    };
    let end = report[start + 1..]
        .find("\n## ")
        .map_or(report.len(), |i| start + 1 + i + 1);
    format!("{}{section}{}", &report[..start], &report[end..])
}

/// The refusal for a file that holds a raw UUID where none may be, or `None`. The agent's `steps.uiscript` holds none. The
/// `prelude.uiscript` may hold the fixed IDs of part copies (its `library.embed` line), but only when it is the
/// task's committed prelude: `start` copies that file verbatim, so the run's prelude equals it.
fn raw_uuid_refusal(rel: &str, text: &str, task_prelude: Option<&str>) -> Option<String> {
    first_uuid(text)?;
    match rel {
        "steps.uiscript" => Some(format!("{rel} holds a raw UUID: the agent's steps carry none")),
        "prelude.uiscript" if task_prelude == Some(text) => None,
        "prelude.uiscript" => Some(format!(
            "{rel} holds a raw UUID and is not the task's committed prelude"
        )),
        _ => None,
    }
}

/// Replaces every UUID of `text` by `@n`, numbered in order of first appearance (the command log, which `--record`
/// writes with the real IDs, is evidence only).
pub fn alias_uuids(text: &str) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut out = String::new();
    let mut rest = text;
    while let Some(uuid) = first_uuid(rest) {
        let at = rest.find(uuid).unwrap_or(0);
        let n = match seen.iter().position(|s| s == uuid) {
            Some(i) => i + 1,
            None => {
                seen.push(uuid.to_owned());
                seen.len()
            }
        };
        out.push_str(&rest[..at]);
        out.push_str(&format!("@{n}"));
        rest = &rest[at + uuid.len()..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blind::run::FRAME_LINE;
    use crate::blind::testkit::test_run;
    use crate::blind::visual::Geometry;

    const A: &str = "0197a1b2-c3d4-7e5f-8a6b-7c8d9e0f1a2b";
    const B: &str = "0197a1b2-c3d4-7e5f-8a6b-7c8d9e0f1a2c";

    /// A recording is committed: the run folder's path, the program's version, the IDs of the command log and a
    /// self-test's digests do not reach it, and a path left in any of its files refuses the bless. What is recorded
    /// replays: the outcomes, the page texts and the window's size, whole or up to a step.
    #[test]
    fn a_recording_holds_no_path_and_no_id_of_the_run() {
        let tmp = ew_testdir::Tmp::new("bless");
        let root = tmp.0.join("repo");
        let run = test_run(&tmp);
        let g = Geometry::parse(Some("2560x1440"), Some("1")).unwrap();
        run.update(|j| {
            j.senses = Some("visual".to_owned());
            (j.window, j.ppp) = (Some(g.window), Some(g.ppp()));
            j.files = [("tools/blind/HELP.md".to_owned(), "ab".to_owned())].into();
            j.stale = Some("old".to_owned());
        })
        .unwrap();
        run.push_turn(Turn {
            kind: "epilogue".to_owned(),
            steps: Some([3, 3]),
            ..Turn::default()
        })
        .unwrap();
        let dir = run.dir.to_string_lossy().into_owned();
        let lines = |of: &[Value]| of.iter().map(|v| format!("{v}\n")).collect::<String>();
        let script = [
            step_line("edit.redo", &json!({})),
            step_line(FRAME_LINE, &json!({"frame": "t0001.png"})),
            step_line("page.describe", &json!({"folio": "101"})),
        ];
        std::fs::create_dir_all(run.path("out")).unwrap();
        #[rustfmt::skip]
        let rows = [
            ("steps.uiscript", format!("{}\n{}\n", script_header("s"), script.join("\n"))),
            (
                "transcript.jsonl",
                lines(&[
                    json!({"$schema": "ew.uitranscript/1", "version": "0.0.0"}),
                    json!({"step": 1, "action": "file.new", "outcome": "done", "reason": null}),
                    json!({"step": 2, "action": "edit.redo", "outcome": "refused", "reason": "reason-x", "message": dir}),
                    json!({"frame": "t0001.png", "sha256": "ab", "dispatched": []}),
                    json!({"step": 3, "action": "page.describe", "outcome": "done", "reason": null, "describe": "page \"101\"\nsecond"}),
                ]),
            ),
            ("out/report.md", format!("wrote {dir} and {}\n", dir.replace('\\', "/"))),
            ("record.ewcmd", lines(&[json!({"id": A}), json!({"id": B, "ref": A})])),
            // Nothing here is a path.
            ("drafter.md", "-X1031:11/a at 101-B2, a:b, out/project.pdf, ew.iec.mcb@qet10\n".to_owned()),
        ];
        for (rel, text) in rows {
            std::fs::write(run.path(rel), text).unwrap();
        }
        let dest = bless(&root, &run, "r", "check").unwrap();
        let recorded = |rel: &str| std::fs::read_to_string(dest.join(rel)).unwrap();
        assert_eq!(recorded("out/report.md"), "wrote «run» and «run»\n");
        assert_eq!(
            recorded("record.ewcmd.txt"),
            "{\"id\":\"@1\"}\n{\"id\":\"@2\",\"ref\":\"@1\"}\n"
        );
        assert_eq!(
            recorded("epilogue.txt"),
            "== page.describe 101 ==\npage \"101\"\nsecond\n"
        );
        let json: Value = serde_json::from_str(&recorded("run.json")).unwrap();
        assert_eq!((json.get("files"), &json["stale"]), (None, &Value::Null));
        let mut inputs = load_inputs(&dest).unwrap();
        assert_eq!(
            inputs.outcomes,
            [
                json!({"step": 1, "action": "file.new", "outcome": "done", "reason": null}),
                json!({"step": 2, "action": "edit.redo", "outcome": "refused", "reason": "reason-x"}),
                json!({"frame": "t0001.png", "dispatched": []}),
                json!({"step": 3, "action": "page.describe", "outcome": "done", "reason": null}),
            ]
        );
        let command = replay_command(Path::new("elektrawatt"), &inputs, Path::new("d"));
        let args: Vec<_> = command.get_args().collect();
        assert!(
            args.ends_with(
                &["--visual", "--no-frames", "--window", "2560x1440", "--ppp", "1"].map(AsRef::as_ref)
            ),
            "{args:?}"
        );
        // Up to its step 1: the prelude's outcome and that step's, and no page text of the whole run.
        inputs.until(1);
        assert_eq!((inputs.steps.len(), inputs.outcomes.len()), (1, 2));
        assert!(inputs.epilogue.is_empty() && inputs.epilogue_range.is_none());

        // A folder with a drive letter, on every system: each spelling of it, and the letter in either case.
        let drive = Normaliser::new(Path::new("C:\\Temp\\ew-blind\\r1"));
        for path in [
            "C:\\Temp\\ew-blind\\r1",
            "C:/Temp/ew-blind/r1",
            "C:\\\\Temp\\\\ew-blind\\\\r1",
            "\\\\?\\C:\\Temp\\ew-blind\\r1",
        ] {
            for path in [path.to_owned(), path.replace("C:", "c:")] {
                let text = drive.text(&format!("{{\"message\":\"wrote {path}\"}}"));
                assert!(
                    text.contains("«run»") && !text.contains("ew-blind"),
                    "{path}: {text}"
                );
            }
        }
        // The product's lines are compared without the version of their header, and only of the header.
        let norm = Normaliser::new(&run.dir);
        assert!(
            norm.text("{\"$schema\":\"ew.uitranscript/1\",\"version\":\"0.0.0\"}")
                .contains("«version»")
        );
        assert!(norm.text("{\"step\":1,\"version\":\"0.0.0\"}").contains("0.0.0"));

        for path in [
            "C:\\Users\\x\\r1",
            "see c:/work/x",
            "\\\\?\\D:\\a",
            "/home/me/run",
            "/tmp/ew-blind/r1/work",
            "/Users/me/x",
            "{\"p\":\"D:\\\\x\"}",
        ] {
            std::fs::write(run.path("handback.md"), path).unwrap();
            let refusal = bless(&root, &run, "r", "check").unwrap_err().to_string();
            assert!(
                refusal.contains("handback.md holds an absolute path"),
                "{path}: {refusal}"
            );
        }
    }

    /// What a replay compares of a visual run: each input with what it dispatched, each frame's name without its digest,
    /// and that the application closed.
    #[test]
    fn the_outcomes_of_a_visual_run_hold_its_inputs_and_its_end() {
        let key = |chord: &str| json!({"input": "key", "chord": chord});
        let undo = json!([{"action": "edit.undo", "outcome": "done", "reason": null}]);
        let transcript = [
            json!({"frame": "t0000.png", "sha256": "ab", "dispatched": []}),
            json!({"step": 1, "input": key("ctrl+z"), "dispatched": undo, "state": {"dirty": true}}),
            json!({"step": 2, "input": key("alt+f4"), "dispatched": [], "closed": true}),
        ];
        let kept = [
            json!({"frame": "t0000.png", "dispatched": []}),
            json!({"step": 1, "input": key("ctrl+z"), "dispatched": undo}),
            json!({"step": 2, "input": key("alt+f4"), "dispatched": [], "closed": true}),
        ];
        let text = outcomes_jsonl(&transcript.map(|line| line.to_string())).unwrap();
        let outcomes: Vec<Value> = text.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(outcomes, kept);
    }

    /// A recording keeps the digests of the files its run was made from, so that a stale one is noticed, and how it is
    /// replayed; only a self-test's keeps no digests.
    #[test]
    fn a_recording_keeps_its_digests_unless_it_is_a_self_test() {
        let mut rj = crate::blind::testkit::new_run_json("r", crate::blind::run::Kind::Free);
        rj.files = [("tools/blind/HELP.md".to_owned(), "ab".to_owned())].into();
        let digests = rj.files.clone();
        for (task, kept) in [
            ("job", digests),
            ("selftest", Default::default()),
            ("selftest-visual", Default::default()),
        ] {
            rj.task = task.to_owned();
            let recorded = recorded_run_json(&rj, "check");
            assert_eq!(recorded.files, kept, "{task}");
            assert_eq!(recorded.replay, "check");
            let text = serde_json::to_string(&recorded).unwrap();
            assert!(text.contains("\"$schema\":\"ew.blindrun/1\""), "{text}");
            assert_eq!(
                serde_json::from_str::<RunJson>(&text).unwrap(),
                recorded,
                "{task}"
            );
        }
    }

    /// `rescore --write` puts the new score in the place of the report's old one and touches nothing else; a report
    /// without one gets it after its first paragraph.
    #[test]
    fn the_score_section_of_a_report_is_replaced_in_place() {
        for (case, report, rescored) in [
            (
                "between two sections",
                "# Run r\n\nkind free\n\n## Score\n\nold\n\n## Protocol\n\nturns 1\n",
                "# Run r\n\nkind free\n\n## Score\n\nnew\n\n## Protocol\n\nturns 1\n",
            ),
            (
                "the last section",
                "# Run r\n\n## Score\n\nold\n",
                "# Run r\n\n## Score\n\nnew\n\n",
            ),
            (
                "none yet",
                "# Run r\n\n## Protocol\n",
                "# Run r\n\n## Score\n\nnew\n\n## Protocol\n",
            ),
        ] {
            let text = with_score_section(report, "## Score\n\nnew\n\n");
            assert_eq!(text, rescored, "{case}");
        }
    }

    /// The agent's steps carry no ID; the prelude may, where it is the task's committed one; a report may.
    #[test]
    fn a_raw_uuid_is_refused_except_in_the_tasks_own_prelude() {
        let (with_id, other) = (
            format!("library.embed \"{A}\"\n"),
            format!("library.embed \"{B}\"\n"),
        );
        let no_id = with_id.replace("0197", "g197");
        let short = with_id.replace("2b\"", "2\"");
        let (agents, not_the_tasks) = ("the agent's steps carry none", "not the task's committed prelude");
        for (file, text, committed, refused) in [
            ("steps.uiscript", &*with_id, None, Some(agents)),
            ("steps.uiscript", "step \"open\"\n", None, None),
            // No ID: a letter that is no hexadecimal digit, a digit too few, an alias.
            ("steps.uiscript", &no_id, None, None),
            ("steps.uiscript", &short, None, None),
            ("steps.uiscript", "id:@3 ew.iec.mcb-1pn@qet10\n", None, None),
            ("prelude.uiscript", &with_id, Some(&*with_id), None),
            ("prelude.uiscript", &with_id, Some(&*other), Some(not_the_tasks)),
            ("prelude.uiscript", &with_id, None, Some(not_the_tasks)),
            ("prelude.uiscript", "step \"open\"\n", None, None),
            ("out/report.md", &with_id, None, None),
        ] {
            let refusal = raw_uuid_refusal(file, text, committed);
            assert_eq!(
                refusal.is_some(),
                refused.is_some(),
                "{file} {text} {committed:?}"
            );
            assert!(refusal.unwrap_or_default().contains(refused.unwrap_or_default()));
        }
        // The transcript has none at all: the first line that holds one is named.
        let line = |lines: &[&str]| crate::blind::normalise::find_uuid_line(lines.iter().copied());
        assert_eq!(line(&["a", "b", &format!("x{A}y")]), Some((3, A.to_owned())));
        assert_eq!(line(&["a", "@1"]), None);
    }

    /// A replay fails for each thing that differs and names it; without one it holds.
    #[test]
    fn a_replay_report_names_every_failure() {
        let report = |first: Replayed, second: Option<Replayed>, differs: Option<usize>| ReplayReport {
            first,
            second,
            twice_differs_at: differs,
        };
        let good = Replayed::default;
        let bad = Replayed {
            r1: vec!["step 3: outcome".to_owned()],
            r2: vec!["the page texts".to_owned()],
            uuid: Some((7, A.to_owned())),
            ..good()
        };
        #[rustfmt::skip]
        let rows = [
            (report(good(), Some(good()), None), &[][..]),
            (report(bad.clone(), None, None), &["R1 step 3", "R2 the page texts", "transcript line 7"]),
            (report(good(), Some(bad), None), &["(second replay) R1 step 3"]),
            (report(good(), Some(good()), Some(4)), &["differ at transcript line 4"]),
        ];
        for (r, named) in rows {
            let text = replay_text(&r);
            assert_eq!(r.ok(), named.is_empty(), "{text}");
            assert!(
                text.ends_with(if r.ok() { "R1 and R2 hold\n" } else { "FAILED\n" }),
                "{text}"
            );
            for words in named {
                assert!(text.contains(words), "{words}: {text}");
            }
        }
    }
}
