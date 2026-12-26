// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The usability rounds' additions to a run: hints on request and the proxy questionnaire.
//!
//! **Hints.** A task's `hints.toml` holds one to three hints, graded from where to look to what to do, in the user's
//! words. `start` copies it into `.harness/hints.toml`; `hint <run>` prints the next one and records it in
//! `turns.jsonl` as a turn line of kind `hint`, which the score counts as an assist. A hint opens no turn and needs no
//! note; it is allowed in a visual run.
//!
//! **The questionnaire.** `questionnaire <run> -` takes the ten answers `Q<n> <1-5>` of part A and the four lines
//! `B<n> <choice> <one sentence>` of part B on standard input and writes `questionnaire.json` with the PQ figure: SUS's
//! arithmetic on part A (an odd item scores its answer minus 1, an even item 5 minus its answer, the sum times 2.5, so
//! 0 to 100). The figure is reported without a threshold and is never a SUS score. In a round task (`rounds` in
//! `task.toml`) the hand-back waits for it.

use std::collections::BTreeMap;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::run::{Run, Turn, write_atomic};

/// One hint of `hints.toml`.
#[derive(Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Hint {
    /// The hint, in the user's words.
    pub text: String,
}

/// `hints.toml`.
#[derive(Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct Hints {
    /// The hints in order, from where to look to what to do.
    #[serde(default)]
    pub hint: Vec<Hint>,
}

/// Every hint was given.
pub const NO_MORE_HINTS: &str = "harness: no more hints for this task";
/// A task without hints, or a check run.
pub const NO_HINTS: &str = "harness: this task has no hints";
/// K4.
pub const FILED: &str = "questionnaire filed";
/// K5.
pub const FORM: &str = "harness: the questionnaire has the answers Q1 to Q10, each 1 to 5, and B1 to B4, each one of its choices with a sentence";
/// K6.
pub const FILED_ALREADY: &str = "harness: the questionnaire is filed";

/// The choices of part B's questions B1 to B4.
pub const CHOICES: [&[&str]; 4] = [
    &["connect", "ask", "never", "not-seen"],
    &["keep", "choose", "off", "not-seen"],
    &["yes", "partly", "no", "not-seen"],
    &["yes", "partly", "no", "not-seen"],
];

/// The `$schema` of `questionnaire.json`.
pub const QUESTIONNAIRE_SCHEMA: &str = "ew.blindquestionnaire/1";

/// A round task's hand-back before the questionnaire.
pub fn handback_first(run: &Run, id: &str) -> String {
    format!(
        "harness: file the questionnaire before the hand-back ({} questionnaire {id} -)",
        run.blind_command()
    )
}

/// `hint <run>`: the next hint (K1), or why there is none (K2, K3); a hint given is a turn line of kind `hint`.
///
/// # Errors
///
/// A failure of the run folder, or a `hints.toml` that does not parse.
pub fn hint(run: &Run) -> Result<String> {
    let rj = run.load()?;
    if let Some(end) = &rj.end {
        return Ok(super::protocol::ended(end));
    }
    let path = run.path(".harness/hints.toml");
    let hints: Hints = if rj.kind == "check" || !path.is_file() {
        Hints::default()
    } else {
        super::score::read_toml(&path)?
    };
    if hints.hint.is_empty() {
        return Ok(format!("{NO_HINTS}\n"));
    }
    let given = run.turns()?.iter().filter(|t| t.kind == "hint").count();
    let Some(next) = hints.hint.get(given) else {
        return Ok(format!("{NO_MORE_HINTS}\n"));
    };
    let n = u32::try_from(given + 1).unwrap_or(u32::MAX);
    run.push_turn(Turn {
        kind: "hint".to_owned(),
        hint: Some(n),
        ..Turn::default()
    })?;
    Ok(format!(
        "hint {n} of {}: {}\n",
        hints.hint.len(),
        next.text.trim()
    ))
}

/// One answer of part B.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Choice {
    /// One of the question's [`CHOICES`].
    pub choice: String,
    /// The persona's sentence.
    pub sentence: String,
}

/// `questionnaire.json`, format `ew.blindquestionnaire/1`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Questionnaire {
    /// `ew.blindquestionnaire/1`.
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The run.
    pub run: String,
    /// Part A: `Q1` … `Q10` to the answer, 1 (strongly disagree) to 5 (strongly agree).
    pub a: BTreeMap<String, u8>,
    /// Part B: `B1` … `B4` to the choice and its sentence.
    pub b: BTreeMap<String, Choice>,
    /// The PQ figure, 0 to 100 (SUS's arithmetic on part A; not a SUS score).
    pub pq: f64,
}

/// The PQ figure of part A's ten answers in order (`answers[0]` is Q1): SUS's arithmetic, 0 to 100.
pub fn pq_figure(answers: &[u8; 10]) -> f64 {
    let sum: u32 = answers
        .iter()
        .enumerate()
        .map(|(i, &a)| {
            let a = u32::from(a);
            if i % 2 == 0 { a - 1 } else { 5 - a }
        })
        .sum();
    f64::from(sum) * 2.5
}

/// The questionnaire in `text`, or `None` when the form is not filled: every one of Q1 to Q10 once with 1 to 5, every
/// one of B1 to B4 once with one of its choices and a sentence, and no other line (blank lines aside).
pub fn parse(text: &str) -> Option<([u8; 10], BTreeMap<String, Choice>)> {
    let mut a: [Option<u8>; 10] = [None; 10];
    let mut b: BTreeMap<String, Choice> = BTreeMap::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (key, rest) = line.split_once(char::is_whitespace)?;
        let rest = rest.trim();
        if let Some(n) = key.strip_prefix('Q') {
            let n: usize = n.parse().ok().filter(|n| (1..=10).contains(n))?;
            let v: u8 = rest.parse().ok().filter(|v| (1..=5).contains(v))?;
            if a[n - 1].replace(v).is_some() {
                return None;
            }
        } else {
            let n = key.strip_prefix('B')?;
            let n: usize = n.parse().ok().filter(|n| (1..=4).contains(n))?;
            let (choice, sentence) = rest.split_once(char::is_whitespace)?;
            let sentence = sentence.trim();
            if !CHOICES[n - 1].contains(&choice) || sentence.is_empty() {
                return None;
            }
            let answer = Choice {
                choice: choice.to_owned(),
                sentence: sentence.to_owned(),
            };
            if b.insert(format!("B{n}"), answer).is_some() {
                return None;
            }
        }
    }
    let mut answers = [0u8; 10];
    for (slot, v) in answers.iter_mut().zip(a) {
        *slot = v?;
    }
    (b.len() == 4).then_some((answers, b))
}

/// `questionnaire <run> -`: files the questionnaire once (K4), refuses a form not filled (K5) and a second filing (K6).
///
/// # Errors
///
/// A failure of the run folder.
pub fn questionnaire(run: &Run, text: &str) -> Result<String> {
    let rj = run.load()?;
    let path = run.path("questionnaire.json");
    if path.is_file() {
        return Ok(format!("{FILED_ALREADY}\n"));
    }
    let Some((answers, b)) = parse(text) else {
        return Ok(format!("{FORM}\n"));
    };
    let q = Questionnaire {
        schema: QUESTIONNAIRE_SCHEMA.to_owned(),
        run: rj.run,
        a: answers
            .iter()
            .enumerate()
            .map(|(i, &v)| (format!("Q{}", i + 1), v))
            .collect(),
        b,
        pq: pq_figure(&answers),
    };
    let mut json = serde_json::to_string_pretty(&q)?;
    json.push('\n');
    write_atomic(&path, &json)?;
    Ok(format!("{FILED}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blind::run::Kind;
    use crate::blind::testkit::{new_run_json, test_run};
    use ew_testdir::Tmp;

    /// `hint` gives the hints in order and records each as a turn line that owes no note; a run without hints, a check
    /// run and an ended run get none, and nothing is recorded.
    #[test]
    fn hints_come_in_order_and_are_recorded() {
        let tmp = Tmp::new("round-hint");
        let run = test_run(&tmp);
        let none = |words: &str| {
            let before = run.turns().unwrap().len();
            let said = hint(&run).unwrap();
            assert!(
                said.starts_with("harness: ") && said.contains(words),
                "{words}: {said}"
            );
            assert_eq!(run.turns().unwrap().len(), before, "{words}");
        };
        none("has no hints");
        std::fs::write(
            run.path(".harness/hints.toml"),
            "[[hint]]\ntext = \"Look 1.\"\n[[hint]]\ntext = \"Look 2.\"\n",
        )
        .unwrap();
        run.save(&new_run_json("r1", Kind::Check)).unwrap();
        none("has no hints");
        run.save(&new_run_json("r1", Kind::Free)).unwrap();
        assert_eq!(hint(&run).unwrap(), "hint 1 of 2: Look 1.\n");
        run.update(|j| j.senses = Some("visual".to_owned())).unwrap();
        assert_eq!(hint(&run).unwrap(), "hint 2 of 2: Look 2.\n");
        none("no more hints");
        let turns = run.turns().unwrap();
        assert_eq!(
            turns.iter().map(|t| (t.n, t.hint)).collect::<Vec<_>>(),
            [(1, Some(1)), (2, Some(2))]
        );
        assert_eq!(crate::blind::protocol::derive_state(&turns).pending_note, None);
        run.update(|j| j.end = Some("handback".to_owned())).unwrap();
        none("the run has ended");
    }

    /// A questionnaire is filed whole and once, with its figure (the arithmetic of the System Usability Scale). The form
    /// is the example of `ROUND.md`, so that the prompt and the parser agree.
    #[test]
    fn the_questionnaire_is_filed_once_and_whole() {
        for (answers, figure) in [
            ([5, 1, 5, 1, 5, 1, 5, 1, 5, 1], 100.0),
            ([4, 2, 4, 2, 4, 2, 4, 2, 4, 2], 75.0),
            ([3; 10], 50.0),
            ([1, 5, 1, 5, 1, 5, 1, 5, 1, 5], 0.0),
        ] {
            assert_eq!(pq_figure(&answers), figure, "{answers:?}");
        }
        let text = std::fs::read_to_string(crate::workspace_root().join("tools/blind/ROUND.md"))
            .unwrap()
            .replace("\r\n", "\n");
        let (_, rest) = text.split_once("For example:\n\n```\n").unwrap();
        let (form, _) = rest.split_once("```").unwrap();
        let line = |key: &str| form.lines().find(|l| l.starts_with(key)).unwrap();
        let tmp = Tmp::new("round-q");
        let run = test_run(&tmp);
        for (fault, bad) in [
            ("nothing", String::new()),
            ("an answer missing", form.replace(line("Q10 "), "")),
            ("an answer out of range", form.replace(line("Q3 "), "Q3 6")),
            ("an answer in words", form.replace(line("Q3 "), "Q3 four")),
            ("an answer twice", form.replace(line("Q10 "), "Q1 2")),
            ("no such choice", form.replace(line("B1 "), "B1 maybe It did.")),
            ("a choice without a sentence", form.replace(line("B4 "), "B4 no")),
            ("no such question", format!("{form}B5 yes Extra.\n")),
            ("a remark", format!("{form}And a remark.\n")),
        ] {
            assert_eq!(questionnaire(&run, &bad).unwrap(), format!("{FORM}\n"), "{fault}");
        }
        assert!(!run.path("questionnaire.json").exists());
        assert_eq!(questionnaire(&run, form).unwrap(), format!("{FILED}\n"));
        let filed = std::fs::read_to_string(run.path("questionnaire.json")).unwrap();
        let q: Questionnaire = serde_json::from_str(&filed).unwrap();
        assert_eq!((&*q.schema, &*q.run), ("ew.blindquestionnaire/1", "r1"));
        for (key, answer) in &q.a {
            assert_eq!(line(&format!("{key} ")), format!("{key} {answer}"));
        }
        for (key, Choice { choice, sentence }) in &q.b {
            assert_eq!(line(key), format!("{key} {choice} {sentence}"));
        }
        assert_eq!((q.a.len(), q.b.len()), (10, 4));
        assert_eq!(q.pq, pq_figure(&parse(form).unwrap().0));
        assert_eq!(questionnaire(&run, form).unwrap(), format!("{FILED_ALREADY}\n"));
    }
}
