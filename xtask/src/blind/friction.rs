// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The friction log (visual spec §7.1): `friction <run> --severity <s> --category <c> --wanted "…"
//! --expected "…" --saw "…" [--frame <name>] [--region <x>,<y>,<w>,<h>] [--workaround "…"]` appends one entry to the
//! run's `friction.jsonl` (`ew.blindfriction/1`), in a text run as in a visual one. The harness fills in the number, the
//! turn, the step and (in a visual run) the newest frame. The log is append-only; it needs no note and opens no turn.
//!
//! The category `missing-feature` ("the product cannot do this", the owner's rule of 2026-10-29) stands beside the six
//! categories of the window: a checker does not count it against the window.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::run::{Run, append};

/// The `$schema` of the header of `friction.jsonl`.
pub const FRICTION_SCHEMA: &str = "ew.blindfriction/1";
/// The most entries of one run.
pub const FRICTION_CAP: usize = 300;
/// The most characters of one text of an entry.
pub const TEXT_MAX: usize = 400;
/// The severities, from the worst.
pub const SEVERITIES: [&str; 4] = ["blocker", "confusing", "annoying", "cosmetic"];
/// The six categories of the window, then `missing-feature`, which is the product's and not the window's.
pub const CATEGORIES: [&str; 7] = [
    "discoverability",
    "feedback",
    "layout-legibility",
    "wording",
    "flow-dead-end",
    "behaviour-bug",
    "missing-feature",
];

/// One entry of `friction.jsonl`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct Entry {
    /// The entry's number, from 1.
    pub n: u32,
    /// The turn it was logged in (0 before the first `do`).
    pub turn: u32,
    /// The steps (a visual run: the inputs) the agent had sent when it logged the entry.
    pub step: u32,
    /// The frame it refers to (default the newest); `null` in a text run.
    pub frame: Option<String>,
    /// A region of that frame in frame pixels, `[x, y, w, h]`.
    pub region: Option<[u32; 4]>,
    /// What the tester wanted to do.
    pub wanted: String,
    /// What it expected.
    pub expected: String,
    /// What it saw or did instead.
    pub saw: String,
    /// `blocker`, `confusing`, `annoying` or `cosmetic`.
    pub severity: String,
    /// One of [`CATEGORIES`].
    pub category: String,
    /// How it got round it, if it did.
    pub workaround: Option<String>,
}

/// What the command line gave.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct FrictionArgs {
    /// `--severity`.
    pub severity: Option<String>,
    /// `--category`.
    pub category: Option<String>,
    /// `--wanted`.
    pub wanted: Option<String>,
    /// `--expected`.
    pub expected: Option<String>,
    /// `--saw`.
    pub saw: Option<String>,
    /// `--frame`.
    pub frame: Option<String>,
    /// `--region`.
    pub region: Option<String>,
    /// `--workaround`.
    pub workaround: Option<String>,
}

/// The entries of `friction.jsonl` after its header.
///
/// # Errors
///
/// A line that is not an entry.
pub fn entries(run: &Run) -> Result<Vec<Entry>> {
    let Ok(text) = std::fs::read_to_string(run.path("friction.jsonl")) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: serde_json::Value = serde_json::from_str(line)?;
        if v.get("$schema").is_none() {
            out.push(serde_json::from_value(v)?);
        }
    }
    Ok(out)
}

/// A `--region` inside the frame of `g` (the run's).
fn region_in(text: &str, g: super::visual::Geometry) -> Option<[u32; 4]> {
    let v: Vec<u32> = text.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    let [x, y, w, h] = v[..] else { return None };
    let (fw, fh) = (g.frame_width() as u32, g.frame_height() as u32);
    let inside = |a: u32, b: u32, max: u32| a.checked_add(b).is_some_and(|end| end <= max);
    (text.split(',').count() == 4 && w > 0 && h > 0 && inside(x, w, fw) && inside(y, h, fh))
        .then_some([x, y, w, h])
}

/// `friction`: checks the entry and appends it; returns what the command prints.
///
/// # Errors
///
/// A failure of the run folder.
pub fn friction(run: &Run, a: &FrictionArgs) -> Result<String> {
    let refuse = |t: &str| Ok(format!("{t}\n"));
    let rj = run.load()?;
    if rj.handed_back {
        return refuse("harness: the hand-back is filed");
    }
    let (Some(severity), Some(category), Some(wanted), Some(expected), Some(saw)) =
        (&a.severity, &a.category, &a.wanted, &a.expected, &a.saw)
    else {
        return refuse("harness: friction needs severity, category, wanted, expected and saw");
    };
    if [wanted, expected, saw].iter().any(|t| t.trim().is_empty()) {
        return refuse("harness: friction needs severity, category, wanted, expected and saw");
    }
    if !SEVERITIES.contains(&severity.as_str()) {
        return refuse(&format!("harness: unknown severity {severity}"));
    }
    if !CATEGORIES.contains(&category.as_str()) {
        return refuse(&format!("harness: unknown category {category}"));
    }
    let texts = [Some(wanted), Some(expected), Some(saw), a.workaround.as_ref()];
    if texts.iter().flatten().any(|t| t.chars().count() > TEXT_MAX) {
        return refuse(&format!(
            "harness: a friction text has at most {TEXT_MAX} characters"
        ));
    }
    let so_far = entries(run)?;
    if so_far.len() >= FRICTION_CAP {
        return refuse("harness: friction cap");
    }
    let turns = run.turns()?;
    let turn = super::protocol::derive_state(&turns).turns;
    let visual = rj.visual();
    if !visual && (a.frame.is_some() || a.region.is_some()) {
        return refuse("harness: a text run has no frames; the step is the reference");
    }
    let frame = if visual {
        let known: Vec<&str> = turns.iter().filter_map(|t| t.frame.as_deref()).collect();
        match &a.frame {
            Some(f) => {
                let name = if f.ends_with(".png") {
                    f.clone()
                } else {
                    format!("{f}.png")
                };
                let name = name.trim_start_matches("frames/").to_owned();
                if name != "t0000.png" && !known.contains(&name.as_str()) {
                    return refuse(&format!("harness: no frame {f} in this run"));
                }
                Some(name)
            }
            // The newest turn's frame, never a look's or a zoom's: a region is in the pixels of a normal frame.
            None => Some(
                turns
                    .iter()
                    .filter(|t| t.kind == "do")
                    .filter_map(|t| t.frame.as_deref())
                    .next_back()
                    .map_or_else(|| "t0000.png".to_owned(), str::to_owned),
            ),
        }
    } else {
        None
    };
    let region = match &a.region {
        None => None,
        Some(r) => match region_in(r, super::visual::Geometry::of(&rj)) {
            Some(r) => Some(r),
            None => {
                return refuse("harness: --region is x,y,w,h in frame pixels inside the frame");
            }
        },
    };
    let entry = Entry {
        n: u32::try_from(so_far.len() + 1).unwrap_or(u32::MAX),
        turn,
        step: rj.counts.steps,
        frame,
        region,
        wanted: wanted.trim().to_owned(),
        expected: expected.trim().to_owned(),
        saw: saw.trim().to_owned(),
        severity: severity.clone(),
        category: category.clone(),
        workaround: a.workaround.as_ref().map(|w| w.trim().to_owned()),
    };
    let path = run.path("friction.jsonl");
    if !path.is_file() {
        append(&path, &format!("{{\"$schema\":\"{FRICTION_SCHEMA}\"}}\n"))?;
    }
    append(&path, &format!("{}\n", serde_json::to_string(&entry)?))?;
    Ok(format!("friction {} logged\n", entry.n))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::blind::protocol::tests::{fixture, s, visual_fixture};
    use crate::blind::run::Kind;
    use crate::blind::visual::{do_inputs, look};

    /// An entry of the friction log is numbered and names the turn, the step and the frame it was made at: the newest
    /// turn's frame, or the one named. An entry that is not whole, or names what the run does not have, is refused and
    /// not logged.
    #[test]
    fn a_friction_entry_names_its_turn_step_and_frame_or_is_refused() {
        let whole = FrictionArgs {
            severity: Some("blocker".to_owned()),
            category: Some("missing-feature".to_owned()),
            wanted: Some("place a contact".to_owned()),
            expected: Some("a contact on the page".to_owned()),
            saw: Some("nothing happened".to_owned()),
            ..FrictionArgs::default()
        };
        let mut f = visual_fixture();
        // Before the first turn: turn 0, the start frame.
        assert_eq!(friction(&f.run, &whole).unwrap(), "friction 1 logged\n");
        let click = json!({"input": "click", "x": 100, "y": 50})
            .as_object()
            .cloned()
            .unwrap();
        do_inputs(&f.run, &mut f.backend, &[click]).unwrap();
        // A zoom is newer, but the frame is the turn's: a region is in a normal frame's pixels.
        look(&f.run, &mut f.backend, Some([0, 0, 100, 100])).unwrap();
        let with = |change: &dyn Fn(&mut FrictionArgs)| {
            let mut a = whole.clone();
            change(&mut a);
            a
        };
        let region = |r: &'static str| with(&move |a| a.region = Some(r.to_owned()));
        friction(&f.run, &region("10,20,30,40")).unwrap();
        let named = |a: &mut FrictionArgs| {
            a.frame = Some("frames/t0000.png".to_owned());
            a.workaround = Some(" used the menu ".to_owned());
        };
        friction(&f.run, &with(&named)).unwrap();
        let last = entries(&f.run).unwrap().pop().unwrap();
        assert_eq!(last.workaround.as_deref(), Some("used the menu"));
        let log = std::fs::read_to_string(f.run.path("friction.jsonl")).unwrap();
        assert!(log.starts_with("{\"$schema\":\"ew.blindfriction/1\"}\n"), "{log}");
        let logged: Vec<_> = entries(&f.run)
            .unwrap()
            .into_iter()
            .map(|e| (e.n, e.turn, e.step, e.frame.unwrap(), e.region))
            .collect();
        assert_eq!(
            logged,
            [
                (1, 0, 0, "t0000.png".to_owned(), None),
                (2, 1, 1, "t0001.png".to_owned(), Some([10, 20, 30, 40])),
                (3, 1, 1, "t0000.png".to_owned(), None),
            ]
        );
        let refused = |run: &Run, entry: &FrictionArgs, words: &str| {
            let said = friction(run, entry).unwrap();
            assert!(
                said.starts_with("harness: ") && said.contains(words),
                "{words}: {said}"
            );
        };
        refused(&f.run, &with(&|a| a.saw = None), "friction needs");
        refused(
            &f.run,
            &with(&|a| a.saw = Some("  ".to_owned())),
            "friction needs",
        );
        refused(
            &f.run,
            &with(&|a| a.severity = Some("fatal".to_owned())),
            "unknown severity",
        );
        refused(
            &f.run,
            &with(&|a| a.category = Some("colour".to_owned())),
            "unknown category",
        );
        refused(
            &f.run,
            &with(&|a| a.workaround = Some("w".repeat(TEXT_MAX + 1))),
            "at most",
        );
        refused(
            &f.run,
            &with(&|a| a.frame = Some("t0009".to_owned())),
            "no frame t0009",
        );
        for bad in ["1900,0,100,10", "0,0,0,10", "1,2,3", "a,b,c,d"] {
            refused(&f.run, &region(bad), "--region");
        }
        assert_eq!(entries(&f.run).unwrap().len(), 3, "nothing refused is logged");
        // The region lies in the run's own frame, which a larger window makes larger.
        f.run.update(|j| j.window = Some([2560, 1440])).unwrap();
        let logged = friction(&f.run, &region("2500,1300,20,100")).unwrap();
        assert_eq!(logged, "friction 4 logged\n");
        // The cap, and nothing after the hand-back.
        let filler = serde_json::to_string(&Entry::default()).unwrap();
        append(
            &f.run.path("friction.jsonl"),
            &format!("{filler}\n").repeat(FRICTION_CAP),
        )
        .unwrap();
        refused(&f.run, &whole, "friction cap");
        f.run.update(|j| j.handed_back = true).unwrap();
        refused(&f.run, &whole, "the hand-back is filed");

        // A text run has no frames, and an entry is no note: the turn's own is still owed.
        let mut t = fixture(Kind::Free);
        refused(
            &t.run,
            &with(&|a| a.frame = Some("t0001".to_owned())),
            "no frames",
        );
        let log = t.run.path("friction.jsonl");
        assert!(!log.exists(), "a refused first entry starts no log");
        t.run_do(&[s("help.about", json!({}))]);
        friction(&t.run, &whole).unwrap();
        assert_eq!(entries(&t.run).unwrap()[0].frame, None);
        assert!(
            t.run_do(&[s("help.about", json!({}))])
                .starts_with("harness: note required")
        );
    }
}
