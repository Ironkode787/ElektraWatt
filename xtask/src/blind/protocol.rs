// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The protocol: a turn is one `do` call followed by exactly one note; the harness forwards the
//! steps in order and stops at the first step that is not done; `look` calls are free within a cap; a step that fails
//! twice in a row is marked broken; the quit rules end a run on low scores; caps are counts, never wall time.
//!
//! Every function here works on a run folder through a [`Backend`] and returns the text the command prints. The state of
//! the protocol is derived from `turns.jsonl` at each call, so the harness process itself keeps none.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use anyhow::Result;
use serde_json::Value;

use super::filter::{Reference, StepIn, check_step};
use super::run::{
    Kind, NotDone, Run, RunJson, Turn, append, canonical, selection_digest, step_line, write_atomic,
};
use super::session::{Backend, Diverged, Lost, Sent, Step};
use super::stop::CHECKER_HEADINGS;

/// The headings of the fixed hand-back, in order.
pub const HANDBACK_HEADINGS: [&str; 7] = [
    "1. Keep or drop",
    "2. Where it lost me",
    "3. What the tool is",
    "4. Broken",
    "5. The drawing set against the design language",
    "6. Flow chart",
    "7. Good",
];

/// The headings of the play-tester's hand-back of a visual run, in order (visual spec §7.5).
pub const PLAYTEST_HEADINGS: [&str; 8] = [
    "1. Keep or drop",
    "2. Where it lost me",
    "3. What the tool is",
    "4. Broken",
    "5. My design against the brief",
    "6. Flow chart",
    "7. Good",
    "8. What I could not read",
];

/// The longest a note's free text may be (characters, after the two scores).
pub const NOTE_MAX: usize = 1200;

/// The most `look` calls between two `do` calls.
pub const LOOKS_PER_TURN: u32 = 3;

/// What the protocol knows after the turns so far.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct State {
    /// `do` calls so far.
    pub turns: u32,
    /// The turn that still needs its note.
    pub pending_note: Option<u32>,
    /// `look` calls since the last `do`.
    pub looks_since_do: u32,
    /// The first step that was not done in the last `do`.
    pub prev_not_done: Option<NotDone>,
    /// The keys of the steps marked broken.
    pub broken: BTreeSet<String>,
    /// How many of the last notes in a row had a patience of 2 or less.
    pub low_patience: u32,
    /// How many of the last notes in a row had a flow of 2 or less.
    pub low_flow: u32,
    /// The steps sent by the `do` calls so far (the number of the next is one more).
    pub do_steps: usize,
}

/// Derives the state from the turn lines.
pub fn derive_state(turns: &[Turn]) -> State {
    let mut st = State::default();
    for t in turns {
        match t.kind.as_str() {
            "do" => {
                st.turns = t.turn.unwrap_or(st.turns + 1);
                st.pending_note = Some(st.turns);
                st.looks_since_do = 0;
                st.do_steps += t.steps.map_or(0, |[a, b]| (b + 1).saturating_sub(a) as usize);
                st.prev_not_done.clone_from(&t.first_not_done);
                if let Some(b) = &t.broken {
                    st.broken.insert(b.step_key());
                }
            }
            "look" => st.looks_since_do += 1,
            "note" => {
                st.pending_note = None;
                st.low_patience = if t.patience.is_some_and(|p| p <= 2) {
                    st.low_patience + 1
                } else {
                    0
                };
                st.low_flow = if t.flow.is_some_and(|f| f <= 2) {
                    st.low_flow + 1
                } else {
                    0
                };
            }
            _ => {}
        }
    }
    st
}

fn state_path(run: &Run) -> std::path::PathBuf {
    run.path(".harness/last_state.json")
}

fn last_state(run: &Run) -> Value {
    std::fs::read_to_string(state_path(run))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// One `do` step's line: `<n> <action> <outcome>[ <reason>[: <sentence>]][ "<message>"]`, then (G-PP triage
/// row 10) `  preview: <card summary>; Apply or Cancel` when the step leaves a preview card open.
fn step_text(n: usize, sent: &Sent) -> String {
    let action = sent.value["action"].as_str().unwrap_or("?");
    let mut line = format!("{n} {action} {}", sent.outcome());
    if let Some(r) = sent.value["reason"].as_str() {
        let _ = write!(line, " {r}");
        if let Some(t) = sent.value["reason_text"].as_str() {
            let _ = write!(line, ": {t}");
        }
    }
    if let Some(m) = sent.value["message"].as_str() {
        let _ = write!(line, " {}", Value::from(m));
    }
    if let Some(p) = sent.value["pending"].as_str() {
        let _ = write!(line, "\n  preview: {p}; Apply or Cancel");
    }
    line
}

/// The lines of the members of `state` (and of `state.canvas`) that differ from `before`, compact JSON.
fn state_diff(before: &Value, after: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let Some(a) = after.as_object() else { return out };
    for (k, v) in a {
        let was = before.get(k);
        if was == Some(v) {
            continue;
        }
        if k == "canvas"
            && let (Some(Value::Object(old)), Value::Object(new)) = (was, v)
        {
            for (ck, cv) in new {
                if old.get(ck) != Some(cv) {
                    out.push(format!("  canvas.{ck}: {cv}"));
                }
            }
            continue;
        }
        out.push(format!("  {k}: {v}"));
    }
    out
}

/// What the end of a run is called in the message of a refused call.
pub(super) fn ended(end: &str) -> String {
    format!("harness: the run has ended ({end})\n")
}

pub(super) fn lost_message(run: &Run) -> String {
    let id = run.load().map_or_else(|_| String::new(), |j| j.run);
    format!("harness: session lost, run {} resume {id}\n", run.blind_command())
}

/// Marks the run lost in `run.json` (a keeper that does not answer).
pub(super) fn mark_lost(run: &Run) {
    let _ = run.update(|j| {
        if j.end.is_none() {
            j.end = Some("lost".to_owned());
        }
    });
}

/// Applies the caps to `run.json`: a counter that reached its cap ends the run.
pub(super) fn apply_caps(j: &mut RunJson, force: bool) {
    let (c, k) = (j.counts, j.caps);
    if j.end.is_none()
        && (force
            || c.turns >= k.turns
            || c.steps >= k.steps
            || c.looks >= k.looks
            || c.refusals >= k.refusals)
    {
        j.end = Some("cap".to_owned());
    }
}

/// `do`: sends 1 to 20 steps in order, stopping at the first that is refused by the harness or not done.
///
/// # Errors
///
/// A failure of the run folder or of the product that is not a lost session.
pub fn do_steps(
    run: &Run,
    reference: &Reference,
    backend: &mut dyn Backend,
    steps: &[StepIn],
) -> Result<String> {
    let rj = run.load()?;
    if let Some(end) = &rj.end {
        return Ok(ended(end));
    }
    let st = derive_state(&run.turns()?);
    if let Some(n) = st.pending_note {
        return Ok(format!("harness: note required for turn {n}\n"));
    }
    let kind = Kind::parse(&rj.kind)?;
    let turn_no = st.turns + 1;
    let before = run.steps()?.len();
    let mut out = String::new();
    let mut sent_count = 0u32;
    let mut first_not_done: Option<NotDone> = None;
    let mut refusal: Option<String> = None;
    let mut cap_hit = false;
    let mut lost = false;
    let mut diverged: Option<Diverged> = None;
    let mut shown = last_state(run);
    let mut folio: Option<String> = None;
    for (i, s) in steps.iter().enumerate() {
        // The agent's steps are numbered from 1 over its `do` calls (a look's step does not count).
        let number = st.do_steps + i + 1;
        let stopped = first_not_done.is_some() || refusal.is_some() || cap_hit || lost || diverged.is_some();
        if stopped {
            let _ = writeln!(out, "{number} {} skipped", s.action);
            continue;
        }
        // The selection the step acts on is part of "the same step".
        let selection = selection_digest(&shown);
        if let Err(text) = check_step(reference, kind, s, &st.broken, selection.as_deref()) {
            let _ = writeln!(out, "{text}");
            refusal = Some(text);
            continue;
        }
        if rj.counts.steps + sent_count >= rj.caps.steps {
            cap_hit = true;
            let _ = writeln!(out, "{number} {} skipped", s.action);
            continue;
        }
        let step = Step {
            action: s.action.clone(),
            params: s.params_value(),
        };
        let sent = match backend.execute(&step) {
            Ok(sent) => sent,
            Err(e) => {
                if e.downcast_ref::<Lost>().is_some() {
                    lost = true;
                    let _ = writeln!(out, "{number} {} skipped", s.action);
                    continue;
                }
                if let Some(d) = e.downcast_ref::<Diverged>() {
                    diverged = Some(Diverged {
                        step: d.step,
                        what: d.what.clone(),
                    });
                    continue;
                }
                return Err(e);
            }
        };
        append(
            &run.path("steps.uiscript"),
            &format!("{}\n", step_line(&step.action, &step.params)),
        )?;
        append(&run.path("transcript.jsonl"), &format!("{}\n", sent.raw))?;
        sent_count += 1;
        let _ = writeln!(out, "{}", step_text(number, &sent));
        let state = sent.value.get("state").cloned().unwrap_or(Value::Null);
        for l in state_diff(&shown, &state) {
            let _ = writeln!(out, "{l}");
        }
        folio = state["page"].as_str().map(str::to_owned);
        shown = state;
        if sent.outcome() != "done" {
            first_not_done = Some(NotDone {
                action: step.action.clone(),
                params: canonical(&step.params),
                outcome: sent.outcome().to_owned(),
                reason: sent.reason(),
                selection: selection.clone(),
            });
        }
    }
    let ended_call = backend.end_call();
    std::fs::write(state_path(run), shown.to_string())?;
    if let Some(d) = diverged {
        let _ = run.update(|j| {
            j.end = Some("diverged".to_owned());
            j.diverged_at = Some(d.step);
        });
        let _ = writeln!(
            out,
            "harness: the replay differs at step {} ({}); the run is over",
            d.step, d.what
        );
        return Ok(out);
    }
    if lost && sent_count == 0 {
        // Nothing reached the product: no turn.
        mark_lost(run);
        out.push_str(&lost_message(run));
        return Ok(out);
    }
    ended_call?;
    // The broken rule: the same step failed the same way in this turn and in the one before.
    let broken = first_not_done
        .clone()
        .filter(|nd| st.prev_not_done.as_ref() == Some(nd));
    if let Some(b) = &broken {
        append(
            &run.path("drafter.md"),
            &format!(
                "broken: {} {} {} {}\n\n",
                b.action,
                b.params,
                b.outcome,
                b.reason.as_deref().unwrap_or("")
            ),
        )?;
    }
    let range = (sent_count > 0).then(|| {
        let first = u32::try_from(before + 1).unwrap_or(u32::MAX);
        [first, first + sent_count - 1]
    });
    run.push_turn(Turn {
        kind: "do".to_owned(),
        turn: Some(turn_no),
        steps: range,
        folio,
        refusal: refusal.clone(),
        first_not_done: first_not_done.clone(),
        broken: broken.clone(),
        ..Turn::default()
    })?;
    run.update(|j| {
        j.counts.turns += 1;
        j.counts.steps += sent_count;
        if refusal.is_some() {
            j.counts.refusals += 1;
        }
        match first_not_done.as_ref().map(|n| n.outcome.as_str()) {
            Some("refused") => j.counts.refused += 1,
            Some("failed") => j.counts.failed += 1,
            _ => {}
        }
        if broken.is_some() {
            j.counts.broken += 1;
        }
        apply_caps(j, cap_hit);
    })?;
    if lost {
        mark_lost(run);
        out.push_str(&lost_message(run));
    }
    Ok(out)
}

/// What `look` shows.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LookOpts {
    /// The sections to show (none: all but the menus).
    pub sections: Vec<String>,
    /// Only the lines added or removed since the previous look of the same sections.
    pub diff: bool,
    /// Include the menu lines.
    pub menus: bool,
    /// `--page [<folio>]`: the page description instead of the interface (`Some(None)`: the page on show).
    pub page: Option<Option<String>>,
}

/// The sections of a `ui.describe` text: a top-level line (no indent) with the indented lines under it, named by the
/// line's first token.
pub fn sections(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        if line.starts_with(' ')
            && let Some(last) = out.last_mut()
        {
            last.1.push(line.to_owned());
        } else {
            let name = line.split(' ').next().unwrap_or("").to_owned();
            out.push((name, vec![line.to_owned()]));
        }
    }
    out
}

/// Whether the section `name` is asked for by `want` (`title:` and `title` name the same section).
fn wanted(name: &str, want: &str) -> bool {
    name == want || name.trim_end_matches(':') == want.trim_end_matches(':')
}

/// The lines added (`+`) and removed (`-`) between `old` and `new`, by a longest common subsequence.
pub fn line_diff(old: &[String], new: &[String]) -> Vec<String> {
    let (n, m) = (old.len(), new.len());
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if old[i] == new[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < n || j < m {
        if i < n && j < m && old[i] == new[j] {
            i += 1;
            j += 1;
        } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
            out.push(format!("+ {}", new[j]));
            j += 1;
        } else {
            out.push(format!("- {}", old[i]));
            i += 1;
        }
    }
    out
}

/// `look`: sends `ui.describe` (or `page.describe` with `--page`) and prints the sections asked for.
///
/// # Errors
///
/// A failure of the run folder or of the product that is not a lost session.
pub fn look(run: &Run, backend: &mut dyn Backend, opts: &LookOpts) -> Result<String> {
    let rj = run.load()?;
    if let Some(end) = &rj.end {
        return Ok(ended(end));
    }
    let st = derive_state(&run.turns()?);
    let refuse = |why: &str| -> Result<String> {
        run.push_turn(Turn {
            kind: "look".to_owned(),
            refusal: Some(why.to_owned()),
            ..Turn::default()
        })?;
        run.update(|j| {
            j.counts.refusals += 1;
            apply_caps(j, false);
        })?;
        Ok(format!("{why}\n"))
    };
    if st.looks_since_do >= LOOKS_PER_TURN {
        return refuse("harness: look cap per turn");
    }
    let (action, params) = match &opts.page {
        Some(folio) => (
            "page.describe",
            folio
                .as_ref()
                .map_or_else(|| serde_json::json!({}), |f| serde_json::json!({ "folio": f })),
        ),
        None => ("ui.describe", serde_json::json!({})),
    };
    let step = Step {
        action: action.to_owned(),
        params,
    };
    let sent = match backend.execute(&step) {
        Ok(s) => s,
        Err(e) if e.downcast_ref::<Lost>().is_some() => {
            mark_lost(run);
            return Ok(lost_message(run));
        }
        Err(e) => return Err(e),
    };
    let before = run.steps()?.len();
    append(
        &run.path("steps.uiscript"),
        &format!("{}\n", step_line(&step.action, &step.params)),
    )?;
    append(&run.path("transcript.jsonl"), &format!("{}\n", sent.raw))?;
    backend.end_call()?;
    let state = sent.value.get("state").cloned().unwrap_or(Value::Null);
    std::fs::write(state_path(run), state.to_string())?;
    let n = u32::try_from(before + 1).unwrap_or(u32::MAX);
    run.push_turn(Turn {
        kind: "look".to_owned(),
        steps: Some([n, n]),
        folio: state["page"].as_str().map(str::to_owned),
        ..Turn::default()
    })?;
    run.update(|j| {
        j.counts.looks += 1;
        apply_caps(j, false);
    })?;
    let Some(text) = sent.describe().map(str::to_owned) else {
        return Ok(format!(
            "harness: {action} was {} {}\n",
            sent.outcome(),
            sent.reason().unwrap_or_default()
        ));
    };
    // The lines shown: a page text whole, the interface's sections as asked.
    let (key, shown): (String, Vec<String>) = if opts.page.is_some() {
        (
            format!("page-{}", opts.page.clone().flatten().unwrap_or_default()),
            text.lines().map(str::to_owned).collect(),
        )
    } else {
        let mut lines = Vec::new();
        for (name, body) in sections(&text) {
            let asked = if opts.sections.is_empty() {
                true
            } else {
                opts.sections.iter().any(|w| wanted(&name, w))
            };
            let is_menu = name == "menu";
            if asked && (opts.menus || !is_menu || opts.sections.iter().any(|w| wanted("menu", w))) {
                lines.extend(body);
            }
        }
        let key = if opts.sections.is_empty() {
            "all".to_owned()
        } else {
            format!(
                "sections-{}",
                opts.sections
                    .join("-")
                    .replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_")
            )
        };
        (key, lines)
    };
    let store = run.path(&format!(
        ".harness/looks/{}{}.txt",
        key,
        if opts.menus { "-menus" } else { "" }
    ));
    let previous: Option<Vec<String>> = std::fs::read_to_string(&store)
        .ok()
        .map(|t| t.lines().map(str::to_owned).collect());
    std::fs::create_dir_all(run.path(".harness/looks"))?;
    write_atomic(&store, &format!("{}\n", shown.join("\n")))?;
    let mut out = String::new();
    match (opts.diff, previous) {
        (true, Some(old)) => {
            let d = line_diff(&old, &shown);
            if d.is_empty() {
                out.push_str("(no change since the last look)\n");
            }
            for l in d {
                let _ = writeln!(out, "{l}");
            }
        }
        _ => {
            for l in &shown {
                let _ = writeln!(out, "{l}");
            }
        }
    }
    Ok(out)
}

/// `note`: the live note of the last turn: `patience <0-10> flow <0-10>` and at most 1,200 characters of free text.
///
/// # Errors
///
/// A failure of the run folder.
pub fn note(run: &Run, text: &str) -> Result<String> {
    let st = derive_state(&run.turns()?);
    let Some(turn) = st.pending_note else {
        return Ok("harness: no turn waits for a note\n".to_owned());
    };
    let bad = "harness: a note starts with `patience <0-10> flow <0-10>`\n";
    let mut words = text.trim_start().splitn(5, char::is_whitespace);
    let (Some("patience"), Some(p), Some("flow"), Some(f)) =
        (words.next(), words.next(), words.next(), words.next())
    else {
        return Ok(bad.to_owned());
    };
    let score = |s: &str| s.parse::<u8>().ok().filter(|v| *v <= 10);
    let (Some(patience), Some(flow)) = (score(p), score(f)) else {
        return Ok(bad.to_owned());
    };
    let rest = words.next().unwrap_or("").trim();
    if rest.chars().count() > NOTE_MAX {
        return Ok(format!(
            "harness: a note has at most {NOTE_MAX} characters after the scores\n"
        ));
    }
    append(
        &run.path("drafter.md"),
        &format!("## Turn {turn}\npatience {patience} flow {flow}\n{rest}\n\n"),
    )?;
    run.push_turn(Turn {
        kind: "note".to_owned(),
        turn: Some(turn),
        patience: Some(patience),
        flow: Some(flow),
        ..Turn::default()
    })?;
    let st = derive_state(&run.turns()?);
    let mut out = format!("noted turn {turn}\n");
    let quit = if st.low_patience >= 3 {
        Some("patience")
    } else if st.low_flow >= 5 {
        Some("flow")
    } else {
        None
    };
    if let Some(which) = quit {
        let ended = run.update(|j| {
            if j.end.is_none() {
                j.end = Some("quit".to_owned());
            }
        })?;
        if ended.end.as_deref() == Some("quit") {
            let _ = writeln!(
                out,
                "harness: your {which} ran out; the run ends here: file your hand-back"
            );
        }
    }
    Ok(out)
}

/// `handback`: the fixed hand-back with its seven headings, accepted once (in a round task only after the
/// questionnaire, K7); it ends a run that goes on.
///
/// # Errors
///
/// A failure of the run folder.
pub fn handback(run: &Run, text: &str) -> Result<String> {
    let rj = run.load()?;
    if rj.handed_back {
        return Ok("harness: the hand-back is filed\n".to_owned());
    }
    if let Some(end) = &rj.end
        && !matches!(end.as_str(), "quit" | "cap" | "app-closed")
    {
        return Ok(ended(end));
    }
    // A round task's persona answers the questionnaire first.
    if !rj.rounds.is_empty() && !run.path("questionnaire.json").is_file() {
        return Ok(format!("{}\n", super::round::handback_first(run, &rj.run)));
    }
    // A check run files the checker's audit (five headings, `checker.md`); a visual run the play-tester's hand-back
    // (eight headings); the others the drafter's hand-back.
    let check = rj.kind == "check";
    let headings: &[&str] = if check {
        &CHECKER_HEADINGS
    } else if rj.visual() {
        &PLAYTEST_HEADINGS
    } else {
        &HANDBACK_HEADINGS
    };
    let file = if check { "checker.md" } else { "handback.md" };
    let mut from = 0usize;
    let lines: Vec<&str> = text.lines().collect();
    for h in headings {
        let at = lines
            .iter()
            .skip(from)
            .position(|l| l.trim_start_matches(['#', ' ', '*']).starts_with(h));
        match at {
            Some(i) => from += i + 1,
            None => {
                return Ok(format!(
                    "harness: the hand-back needs these headings in order; `{h}` is missing or out of order: {}\n",
                    headings.join(" | ")
                ));
            }
        }
    }
    let mut body = text.trim_end().to_owned();
    body.push('\n');
    write_atomic(&run.path(file), &body)?;
    run.push_turn(Turn {
        kind: "handback".to_owned(),
        ..Turn::default()
    })?;
    run.update(|j| {
        j.handed_back = true;
        if j.end.is_none() {
            j.end = Some("handback".to_owned());
        }
    })?;
    Ok("hand-back filed; the run is over\n".to_owned())
}

/// `report <run> check|bom|score|connections|pages|pdf`: a file the stop wrote. `connections` (the wires and the
/// potentials), `pages` (the epilogue's page texts) and `pdf` (the path of the harness's PDF) are the checker's (visual
/// spec §6.2): a check run reads them, any other run is refused.
///
/// # Errors
///
/// A failure of the run folder.
pub fn report(run: &Run, which: &str) -> Result<String> {
    // A check run reads the reports of the drafter run it audits, copied into its `reports/` by `start`; any other run
    // reads what its own `stop` wrote into `out/`.
    let rj = run.load()?;
    let check = rj.kind == "check";
    let dir = if check { "reports" } else { "out" };
    let files: &[&str] = match which {
        "check" => &["check.txt"],
        "bom" => &["bom.csv"],
        "score" => &["score.json", "report.md"],
        "connections" | "pages" | "pdf" if !check => {
            return Ok("harness: report connections, pages and pdf are the checker's\n".to_owned());
        }
        "connections" => &["connections.txt"],
        "pages" => &["pages.txt"],
        "pdf" => {
            // The drafter's PDF stays in the drafter's run folder; the checker reads it there, as images.
            let pdf = rj
                .of
                .as_deref()
                .and_then(|of| super::run::locate(of, run.dir.parent(), None).ok())
                .map(|d| d.path("out/project-t1.pdf"));
            return Ok(match pdf {
                Some(p) if p.is_file() => format!("{}\n", p.display()),
                _ => "harness: the drafter's out/project-t1.pdf does not exist\n".to_owned(),
            });
        }
        other => {
            return Ok(format!(
                "harness: report check, bom, score, connections, pages or pdf, not `{other}`\n"
            ));
        }
    };
    let texts: Vec<String> = files
        .iter()
        .filter_map(|f| std::fs::read_to_string(run.path(&format!("{dir}/{f}"))).ok())
        .collect();
    if texts.is_empty() {
        return Ok(format!("harness: {dir}/{} does not exist yet\n", files[0]));
    }
    Ok(texts.join("\n"))
}

#[cfg(test)]
pub mod tests {
    use serde_json::json;

    use super::*;
    use crate::blind::filter::test_reference;
    use crate::blind::run::{Senses, script_header, turns_header};
    use crate::blind::session::{Product, Spawner};
    use crate::blind::testkit::new_run_json;
    use ew_testdir::Tmp;

    /// A backend straight on a fake product.
    pub struct Direct {
        product: Box<dyn Product>,
        pub sent: Vec<String>,
    }

    impl Backend for Direct {
        fn execute(&mut self, step: &Step) -> Result<Sent> {
            self.sent.push(step.action.clone());
            Sent::parse(self.product.send(&step.line())?)
        }
        fn end_call(&mut self) -> Result<Option<i32>> {
            Ok(None)
        }
        fn finish(&mut self) -> Result<Option<i32>> {
            self.product.finish()
        }
    }

    pub struct Fixture {
        pub tmp: Tmp,
        pub run: Run,
        pub backend: Direct,
        pub reference: Reference,
    }

    pub fn fixture(kind: Kind) -> Fixture {
        let tmp = Tmp::new("protocol");
        let run = Run {
            dir: tmp.0.join("run"),
        };
        std::fs::create_dir_all(run.path(".harness")).unwrap();
        for (file, text) in [
            ("turns.jsonl", turns_header()),
            ("steps.uiscript", String::new()),
            ("prelude.uiscript", script_header("p")),
            (
                "transcript.jsonl",
                "{\"$schema\":\"ew.uitranscript/1\",\"version\":\"0\"}".to_owned(),
            ),
        ] {
            std::fs::write(run.path(file), format!("{text}\n")).unwrap();
        }
        run.save(&new_run_json("r1", kind)).unwrap();
        let spawner = crate::blind::session::fake::FakeSpawner::default();
        let (product, _) = spawner.spawn(&run).unwrap();
        Fixture {
            tmp,
            run,
            backend: Direct {
                product,
                sent: Vec::new(),
            },
            reference: test_reference(),
        }
    }

    /// A free run that sees the window's frames.
    pub fn visual_fixture() -> Fixture {
        let f = fixture(Kind::Free);
        f.run
            .update(|j| {
                j.senses = Some("visual".to_owned());
                j.caps = Kind::Free.caps_for(Senses::Visual);
            })
            .unwrap();
        f
    }

    pub fn s(action: &str, params: Value) -> StepIn {
        StepIn {
            action: action.to_owned(),
            params: params.as_object().cloned().unwrap_or_default(),
        }
    }

    impl Fixture {
        pub fn run_do(&mut self, steps: &[StepIn]) -> String {
            do_steps(&self.run, &self.reference, &mut self.backend, steps).unwrap()
        }
        pub fn note(&self, text: &str) -> String {
            note(&self.run, text).unwrap()
        }
        /// A whole turn: one step and its note.
        fn turn(&mut self, step: StepIn, scores: &str) -> String {
            self.run_do(&[step]);
            self.note(scores)
        }
        fn look(&mut self, opts: &LookOpts) -> String {
            look(&self.run, &mut self.backend, opts).unwrap()
        }
        fn end(&self) -> Option<String> {
            self.run.load().unwrap().end
        }
    }

    /// A hand-back with `headings`.
    pub fn handback_text(headings: &[&str]) -> String {
        headings.iter().map(|h| format!("## {h}\nx\n")).collect()
    }

    /// A step that does nothing worth a word.
    fn about() -> StepIn {
        s("help.about", json!({}))
    }

    /// A turn is a `do` and its note: no second `do` before the note, no note without a turn, and a note has its two
    /// scores first. The agent's steps are numbered over its turns; a look's own step does not count.
    #[test]
    fn a_turn_needs_its_note_before_the_next_do() {
        let mut f = fixture(Kind::Free);
        assert!(
            f.note("patience 9 flow 8 x")
                .starts_with("harness: no turn waits")
        );
        f.look(&LookOpts::default());
        let out = f.run_do(&[about()]);
        assert!(out.starts_with("1 help.about done"), "{out}");
        assert!(
            f.run_do(&[about()])
                .starts_with("harness: note required for turn 1")
        );
        assert_eq!(
            f.backend.sent,
            ["ui.describe", "help.about"],
            "the refused call sent nothing"
        );
        for bad in [
            "flow 3 patience 4 x",
            "patience 11 flow 3 x",
            "patience nine flow 3",
            "patience 5",
            "patience -1 flow 3",
            &format!("patience 5 flow 5 {}", "x".repeat(NOTE_MAX + 1)),
        ] {
            assert!(f.note(bad).starts_with("harness: a note "), "{bad}");
        }
        f.note("patience 9 flow 8 it opened the dialog");
        let out = f.run_do(&[s("ui.dismiss", json!({}))]);
        assert!(out.starts_with("2 ui.dismiss done"), "{out}");
        assert_eq!(
            std::fs::read_to_string(f.run.path("drafter.md")).unwrap(),
            "## Turn 1\npatience 9 flow 8\nit opened the dialog\n\n"
        );
        let longest = format!("patience 0 flow 10 {}", "x".repeat(NOTE_MAX));
        assert_eq!(f.note(&longest), "noted turn 2\n", "each bound is inside");
        let counts = f.run.load().unwrap().counts;
        assert_eq!((counts.turns, counts.steps, counts.looks), (2, 2, 1));
        assert_eq!(f.run.steps().unwrap().len(), 3);
        assert_eq!(f.run.transcript().unwrap().len(), 3);
    }

    /// A batch stops at the first step that the product or the harness refuses: a step the harness refuses is not sent,
    /// and the steps after either are `skipped`. A step done prints what it changed, a refused one the product's
    /// sentence, an open preview its card.
    #[test]
    fn a_batch_stops_at_the_first_step_that_is_not_done() {
        #[rustfmt::skip]
        let rows = [
            ("edit.redo", "2 edit.redo refused reason-nothing-to-redo", 2, (2, 1, 0)),
            ("command.run", "harness: command.run is not available", 1, (1, 0, 1)),
        ];
        for (second, said, sent, counted) in rows {
            let mut f = fixture(Kind::Free);
            let out = f.run_do(&[about(), s(second, json!({})), s("ui.dismiss", json!({})), about()]);
            let lines: Vec<&str> = out.lines().filter(|l| !l.starts_with("  ")).collect();
            assert_eq!(lines.len(), 4, "{out}");
            assert!(
                lines[0] == "1 help.about done" && lines[1].starts_with(said),
                "{out}"
            );
            assert_eq!(lines[2..], ["3 ui.dismiss skipped", "4 help.about skipped"]);
            assert_eq!(f.backend.sent, ["help.about", second][..sent]);
            assert_eq!(f.run.steps().unwrap().len(), sent, "{second}");
            let counts = f.run.load().unwrap().counts;
            assert_eq!(
                (counts.steps, counts.refused, counts.refusals),
                counted,
                "{second}"
            );
            let turn = f.run.turns().unwrap().remove(0);
            assert_eq!(turn.steps, Some([1, counted.0]), "{second}");
            let not_done = turn.first_not_done.map(|step| step.action);
            assert_eq!(not_done.as_deref(), (sent == 2).then_some(second));
            let refusal = turn.refusal.unwrap_or_default();
            assert_eq!(refusal.starts_with(said), sent == 1, "{second}: {refusal}");
        }
        let mut f = fixture(Kind::Free);
        let out = f.run_do(&[about(), s("edit.undo", json!({}))]);
        let (_, changed) = out.split_once("2 edit.undo done\n").unwrap();
        assert_eq!(changed, "  canvas.zoom: 102\n  dirty: true\n");
        for (line, text) in [
            (
                r#"{"action":"bridge.place","outcome":"refused","reason":"reason-x","reason_text":"Select two."}"#,
                "1 bridge.place refused reason-x: Select two.",
            ),
            (
                r#"{"action":"props.set","outcome":"done","reason":null,"pending":"4 devices"}"#,
                "1 props.set done\n  preview: 4 devices; Apply or Cancel",
            ),
            (
                r#"{"action":"file.open","outcome":"failed","reason":null,"message":"It failed."}"#,
                "1 file.open failed \"It failed.\"",
            ),
        ] {
            assert_eq!(step_text(1, &Sent::parse(line.to_owned()).unwrap()), text);
        }
    }

    /// A step that fails the same way in two turns running, on the same selection, is broken and refused from then on.
    /// Another turn between them, other parameters or another selection make it another step.
    #[test]
    fn the_same_failure_twice_in_a_row_marks_the_step_broken() {
        let fail = |dir: &str| s("file.open", json!({ "dir": dir }));
        let fine = "patience 6 flow 6 x";
        for (case, between, broken) in [
            ("nothing between", None, 1),
            ("another turn between", Some(vec![about()]), 0),
            ("another failure between", Some(vec![fail("other")]), 0),
        ] {
            let mut f = fixture(Kind::Free);
            f.turn(fail("missing"), fine);
            if let Some(steps) = between {
                f.run_do(&steps);
                f.note(fine);
            }
            f.turn(fail("missing"), fine);
            assert_eq!(f.run.load().unwrap().counts.broken, broken, "{case}");
            let log = std::fs::read_to_string(f.run.path("drafter.md")).unwrap();
            let said = "broken: file.open {\"dir\":\"missing\"} failed It failed.\n";
            assert_eq!(log.contains(said), broken == 1, "{case}: {log}");
            let again = f.run_do(&[fail("missing")]);
            assert_eq!(
                again.starts_with("harness: marked broken"),
                broken == 1,
                "{case}: {again}"
            );
        }
        let mut f = fixture(Kind::Free);
        f.turn(fail("missing"), fine);
        f.run_do(&[s("select.set", json!({"refs": ["-X1"]})), fail("missing")]);
        f.note(fine);
        assert_eq!(f.run.load().unwrap().counts.broken, 0, "the selection changed");
        f.turn(fail("missing"), fine);
        assert_eq!(f.run.load().unwrap().counts.broken, 1, "the selection stayed");
        let selected: Vec<bool> = f
            .run
            .turns()
            .unwrap()
            .into_iter()
            .filter_map(|t| t.first_not_done.map(|step| step.selection.is_some()))
            .collect();
        assert_eq!(selected, [false, true, true], "a turn records its selection");
    }

    /// Three notes in a row with patience 2 or less, or five with flow 2 or less, end the run; the hand-back is still
    /// taken and the first cause stays.
    #[test]
    fn the_quit_rules_end_the_run_at_the_third_and_the_fifth_low_note() {
        #[rustfmt::skip]
        let rows = [
            ("patience", &["patience 2 flow 9 x"; 3][..], true),
            ("flow", &["patience 9 flow 1 x"; 5], true),
            ("two low notes", &["patience 0 flow 9 x"; 2], false),
            ("four low flows", &["patience 9 flow 0 x"; 4], false),
            (
                "a good note between",
                &["patience 1 flow 9 x", "patience 2 flow 9 x", "patience 8 flow 9 x", "patience 1 flow 9 x", "patience 2 flow 9 x"],
                false,
            ),
        ];
        for (case, notes, ends) in rows {
            let mut f = fixture(Kind::Free);
            for (i, text) in notes.iter().enumerate() {
                let said = f.turn(about(), text);
                let last = i + 1 == notes.len();
                assert_eq!(said.contains("the run ends here"), ends && last, "{case}: {said}");
            }
            assert_eq!(f.end().as_deref(), ends.then_some("quit"), "{case}");
            if ends {
                assert!(
                    f.run_do(&[about()]).starts_with("harness: the run has ended"),
                    "{case}"
                );
                handback(&f.run, &handback_text(&HANDBACK_HEADINGS)).unwrap();
                assert!(f.run.load().unwrap().handed_back, "{case}");
                assert_eq!(f.end().as_deref(), Some("quit"), "{case}");
            }
        }
    }

    /// A counter that reaches its cap ends the run, and a batch is cut at the cap of the steps. A session that is gone
    /// ends it `lost`, without a turn that would want a note.
    #[test]
    fn each_cap_ends_the_run() {
        let fine = "patience 9 flow 9 x";
        let mut turns = fixture(Kind::Free);
        turns.run.update(|j| j.caps.turns = 2).unwrap();
        turns.turn(about(), fine);
        assert_eq!(turns.end(), None);
        assert!(
            turns.turn(about(), fine).starts_with("noted"),
            "the last turn's note is taken"
        );

        let mut steps = fixture(Kind::Free);
        steps.run.update(|j| j.caps.steps = 2).unwrap();
        let out = steps.run_do(&[about(), about(), about()]);
        assert!(out.contains("3 help.about skipped"), "{out}");
        assert_eq!(steps.backend.sent.len(), 2);

        let mut refusals = fixture(Kind::Free);
        refusals.run.update(|j| j.caps.refusals = 2).unwrap();
        for _ in 0..2 {
            assert_eq!(refusals.end(), None);
            refusals.turn(s("no.such.action", json!({})), fine);
        }

        let mut looks = fixture(Kind::Free);
        looks.run.update(|j| j.caps.looks = 2).unwrap();
        for _ in 0..2 {
            assert_eq!(looks.end(), None);
            looks.look(&LookOpts::default());
        }
        for (cap, mut f) in [
            ("turns", turns),
            ("steps", steps),
            ("refusals", refusals),
            ("looks", looks),
        ] {
            assert_eq!(f.end().as_deref(), Some("cap"), "{cap}");
            let said = f.look(&LookOpts::default());
            assert_eq!(said, "harness: the run has ended (cap)\n", "{cap}");
        }

        let mut gone = fixture(Kind::Free);
        gone.turn(s("app.quit", json!({})), fine);
        let out = gone.run_do(&[about()]);
        assert!(
            out.contains("harness: session lost") && out.contains(" resume r1"),
            "{out}"
        );
        assert_eq!(gone.end().as_deref(), Some("lost"));
        assert_eq!(derive_state(&gone.run.turns().unwrap()).pending_note, None);
    }

    /// A look shows what it is asked for: the interface without its menus, some sections, the page, or only what changed
    /// since the same look before. Three are free between two turns.
    #[test]
    fn a_look_shows_what_it_is_asked_for_three_times_a_turn() {
        let of = |sections: &[&str]| LookOpts {
            sections: sections.iter().map(|s| (*s).to_owned()).collect(),
            ..LookOpts::default()
        };
        let changed = LookOpts {
            diff: true,
            ..of(&["title:", "status"])
        };
        let menus = LookOpts {
            menus: true,
            ..LookOpts::default()
        };
        let page = LookOpts {
            page: Some(Some("102".to_owned())),
            ..LookOpts::default()
        };
        let mut f = fixture(Kind::Free);
        for (opts, shown) in [
            (
                &LookOpts::default(),
                "title: Fake\npage \"101\"\n  label \"x\"\nstatus bar: ready\n",
            ),
            (
                &menus,
                "title: Fake\nmenu File\n  item \"New\" enabled\npage \"101\"\n  label \"x\"\nstatus bar: ready\n",
            ),
            (
                &of(&["title", "page"]),
                "title: Fake\npage \"101\"\n  label \"x\"\n",
            ),
            (
                &page,
                "page \"102\" \"Title\" reps 1 connections 0 junctions 0\n  rep \"S1\" cell \"101-B2\"\n",
            ),
            (&changed, "title: Fake\nstatus bar: ready\n"),
            (&changed, "(no change since the last look)\n"),
        ] {
            if f.run.load().unwrap().counts.looks == LOOKS_PER_TURN {
                let refused = f.look(opts);
                assert!(refused.starts_with("harness: look cap per turn"), "{refused}");
                f.turn(about(), "patience 9 flow 9 x");
            }
            assert_eq!(f.look(opts), shown, "{opts:?}");
        }
        assert_eq!(
            f.run.load().unwrap().counts.steps,
            1,
            "a look is no step of the agent's"
        );
        let lines = |text: &str| text.chars().map(String::from).collect::<Vec<_>>();
        assert_eq!(line_diff(&lines("abcd"), &lines("acde")), ["- b", "+ e"]);
        assert_eq!(line_diff(&[], &lines("ab")), ["+ a", "+ b"]);
    }

    /// A hand-back has the headings of its run's kind in order and is filed once; in a round task it waits for the
    /// questionnaire. It ends the run.
    #[test]
    fn a_handback_has_its_headings_in_order_and_is_filed_once() {
        for (kind, senses, headings, file) in [
            (Kind::Free, None, &HANDBACK_HEADINGS[..], "handback.md"),
            (Kind::Free, Some("visual"), &PLAYTEST_HEADINGS, "handback.md"),
            (Kind::Check, None, &CHECKER_HEADINGS, "checker.md"),
        ] {
            let f = fixture(kind);
            f.run.update(|j| j.senses = senses.map(str::to_owned)).unwrap();
            let mut swapped = headings.to_vec();
            swapped.swap(2, 3);
            for bad in [&headings[..headings.len() - 1], &headings[1..], &swapped] {
                let said = handback(&f.run, &handback_text(bad)).unwrap();
                assert!(said.contains("missing or out of order"), "{file}: {said}");
            }
            assert_eq!(f.end(), None, "{file}");
            let said = handback(&f.run, &handback_text(headings)).unwrap();
            assert_eq!(said, "hand-back filed; the run is over\n", "{file}");
            assert_eq!(f.end().as_deref(), Some("handback"), "{file}");
            assert_eq!(
                std::fs::read_to_string(f.run.path(file)).unwrap(),
                handback_text(headings)
            );
            let again = handback(&f.run, &handback_text(headings)).unwrap();
            assert!(again.starts_with("harness: the hand-back is filed"), "{again}");
        }
        let round = fixture(Kind::Brief);
        round.run.update(|j| j.rounds = vec!["R0".to_owned()]).unwrap();
        let text = handback_text(&HANDBACK_HEADINGS);
        let said = handback(&round.run, &text).unwrap();
        assert!(said.starts_with("harness: file the questionnaire"), "{said}");
        assert!(!round.run.load().unwrap().handed_back && !round.run.path("handback.md").exists());
        std::fs::write(round.run.path("questionnaire.json"), "{}\n").unwrap();
        handback(&round.run, &text).unwrap();
        assert!(round.run.load().unwrap().handed_back);
    }

    /// The hand-back is still taken after a cap or the closed application ended the run, which keeps that end; a run
    /// whose session is gone takes none.
    #[test]
    fn an_ended_run_takes_its_handback_unless_its_session_is_gone() {
        for (end, taken) in [
            ("cap", true),
            ("app-closed", true),
            ("lost", false),
            ("diverged", false),
        ] {
            let f = fixture(Kind::Free);
            f.run.update(|j| j.end = Some(end.to_owned())).unwrap();
            handback(&f.run, &handback_text(&HANDBACK_HEADINGS)).unwrap();
            assert_eq!(f.run.load().unwrap().handed_back, taken, "{end}");
            assert_eq!(f.end().as_deref(), Some(end));
        }
    }
}
