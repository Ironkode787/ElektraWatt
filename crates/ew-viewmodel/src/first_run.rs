// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The first-run flow (UX/UI doc 16 section 9.1, FR-UI-030): language, what the user
//! comes from, the privacy choice and the appearance; its last step ends with Done, and the start page, on its first
//! start, asks what to do first. Every step can be skipped; Help, First-run setup runs it again. The flow works offline
//! and opens no connection (NFR-PRIV-01).
//!
//! The answers are settings (`language`, `comes_from`, `update_check`, `theme`, `ui_scale`) written as they are
//! given; the flow itself holds only the step. The keymap preset follows the second answer: KiCad users get the
//! KiCad-like preset, everyone else the EW preset (doc 16 section 9.1, step 2).

use crate::key;
use crate::strings::Key;

/// A step of the first-run flow.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum FirstRunStep {
    /// 1 Language.
    Language,
    /// 2 What the user comes from.
    Origin,
    /// 3 Privacy: the update check.
    Privacy,
    /// 4 Appearance: theme and scale.
    Appearance,
}

impl FirstRunStep {
    /// Every step in order.
    pub const ALL: [FirstRunStep; 4] = [
        FirstRunStep::Language,
        FirstRunStep::Origin,
        FirstRunStep::Privacy,
        FirstRunStep::Appearance,
    ];

    /// The 0-based position.
    pub fn index(self) -> usize {
        FirstRunStep::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    /// The step at a 0-based position.
    pub fn from_index(index: usize) -> Option<FirstRunStep> {
        FirstRunStep::ALL.get(index).copied()
    }

    /// The key of the step's title.
    pub fn title_key(self) -> Key<'static> {
        match self {
            FirstRunStep::Language => key!("firstrun-step-language"),
            FirstRunStep::Origin => key!("firstrun-step-origin"),
            FirstRunStep::Privacy => key!("firstrun-step-privacy"),
            FirstRunStep::Appearance => key!("firstrun-step-appearance"),
        }
    }
}

/// The state of the flow while it is open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FirstRun {
    /// The step on show.
    pub step: FirstRunStep,
}

/// The footer's buttons on `step`, in their order, with the action each runs: Back after the first step, Skip and
/// Next before the last, Done on the last, which ends the flow on the start page (the screen and the fit test read
/// this one list; its last button is the Primary).
pub fn footer(step: FirstRunStep) -> Vec<(Key<'static>, &'static str)> {
    let mut out = Vec::new();
    if step != FirstRunStep::Language {
        out.push((key!("firstrun-back"), "first_run.back"));
    }
    if step == FirstRunStep::Appearance {
        out.push((key!("firstrun-done"), "first_run.finish"));
    } else {
        out.push((key!("firstrun-skip"), "first_run.next"));
        out.push((key!("firstrun-next"), "first_run.next"));
    }
    out
}

/// The keymap preset that goes with an answer to "I come from".
pub fn keymap_for_origin(origin: &str) -> &'static str {
    if origin == "kicad" { "kicad" } else { "ew" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strings;

    #[test]
    fn steps_have_titles_and_round_trip_their_index() {
        for (i, s) in FirstRunStep::ALL.iter().enumerate() {
            assert_eq!(s.index(), i);
            assert_eq!(FirstRunStep::from_index(i), Some(*s));
            assert!(strings::lookup(s.title_key().as_str()).is_some());
        }
        assert_eq!(FirstRunStep::from_index(FirstRunStep::ALL.len()), None);
    }

    #[test]
    fn kicad_users_get_the_kicad_preset_and_others_the_ew_preset() {
        assert_eq!(keymap_for_origin("kicad"), "kicad");
        for o in ["eplan", "qet", "other", ""] {
            assert_eq!(keymap_for_origin(o), "ew");
        }
    }

    /// The last step ends the flow with Done; the others go on.
    #[test]
    fn the_last_step_ends_with_done() {
        let last = FirstRunStep::ALL[FirstRunStep::ALL.len() - 1];
        assert_eq!(
            footer(last).last(),
            Some(&(key!("firstrun-done"), "first_run.finish"))
        );
        for step in &FirstRunStep::ALL[..FirstRunStep::ALL.len() - 1] {
            assert_eq!(
                footer(*step).last(),
                Some(&(key!("firstrun-next"), "first_run.next"))
            );
        }
    }
}
