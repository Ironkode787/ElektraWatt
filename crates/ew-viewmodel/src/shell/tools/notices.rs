// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the notices of a commit become: the work it lost in a toast of its own, what is said after any action, and the
//! rest for the toasts that say them.

use super::rejected_words;
use crate::key;
use crate::notifications::{Note, NoteTone};
use crate::shell::whole::Whole;
use crate::strings;

/// The most things the toast of lost work names before it counts the rest ([`Whole::say_lost`]).
const LOST_FEW: usize = 3;

/// The most pins on one point the toast names before it counts the rest ([`Whole::say_aside`]): a breaker's four poles.
const PINS_FEW: usize = 4;

/// Show all, which opens the log, on a toast that counts some of what it says (`cut`) where the log names each.
fn show_all(cut: bool) -> Option<crate::notifications::Offer> {
    cut.then(|| {
        crate::notifications::Offer::steps(
            "show_all",
            key!("note-action-show-all"),
            crate::notifications::Validity::Always,
            vec![("notifications.show", serde_json::json!({ "on": true }))],
        )
    })
}

impl Whole {
    /// Keeps the notices of the command just committed, whatever ran it: the work it lost ([`ew_api::lost_work`]) for
    /// its own toast at the end of the action ([`Self::say_lost`]; a later commit of the action, a fitted paste's
    /// routes, keeps it), the texts that stepped aside, the pins set on one point and the pages a move left worse for theirs
    /// ([`Self::say_aside`]), the rest in the window's words for the toasts that say them.
    pub(in crate::shell) fn took_notices(&mut self, notices: &[ew_api::Text]) {
        let aside = |n: &ew_api::Text| ew_api::output::said_after_any_edit(n) || ew_api::left_worse(n);
        for n in notices.iter().filter(|n| aside(n)) {
            if !self.tools.commit_aside.contains(n) {
                self.tools.commit_aside.push(n.clone());
            }
        }
        let (lost, said): (Vec<&ew_api::Text>, Vec<&ew_api::Text>) = (notices.iter())
            .filter(|n| !aside(n))
            .partition(|n| ew_api::lost_work(n));
        for lost in lost {
            if !self.tools.commit_lost.contains(lost) {
                self.tools.commit_lost.push(lost.clone());
            }
        }
        self.tools.commit_notices = said.into_iter().map(rejected_words).collect();
    }

    /// The texts of a symbol the person did not touch that stepped aside for what the action drew, the pins it set on one
    /// point (the first few, and how many more: Check project names each), the new faults of the pages it moved
    /// symbols from and to, and the cables that took the cores of their part (the toast says the first and counts the
    /// others, the log holds each), as a toast of its own beneath the action's own toasts, whatever the action
    /// was (doc 06a §5.5 rule 9, §6.1 rule 7), with Undo of the step.
    pub(in crate::shell) fn say_aside(&mut self) {
        let mut aside = std::mem::take(&mut self.tools.commit_aside);
        if aside.is_empty() {
            return;
        }
        // What asks for work leads.
        aside.sort_by_key(|n| (!ew_api::left_worse(n), !ew_api::output::pins_on_one_point(n)));
        let mut pins = 0;
        aside.retain(|n| {
            pins += usize::from(ew_api::output::pins_on_one_point(n));
            pins <= PINS_FEW || !ew_api::output::pins_on_one_point(n)
        });
        let mut said: Vec<String> = (aside.iter())
            .map(|n| strings::sentence(&rejected_words(n)))
            .collect();
        if pins > PINS_FEW {
            said.push(strings::format_counted(
                crate::count_key!("toast-more-pins-on-one-point"),
                pins - PINS_FEW,
                &[],
            ));
        }
        let mut cables = 0;
        let mut brief: Vec<String> = Vec::new();
        for (i, words) in said.iter().enumerate() {
            let cored = aside.get(i).is_some_and(ew_api::output::takes_cores);
            cables += usize::from(cored);
            if !cored || cables == 1 {
                brief.push(words.clone());
            }
        }
        if cables > 1 {
            brief.push(strings::format_counted(
                crate::count_key!("toast-more-cables-cored"),
                cables - 1,
                &[],
            ));
        }
        let (whole, brief) = (said.join(" "), brief.join(" "));
        let show_all = show_all(cables > 1);
        let undo = self.undo_offer();
        self.notes.push_beneath(
            Note::new("texts-aside", whole)
                .briefly(brief)
                .toned(NoteTone::Info)
                .offering([show_all, undo]),
        );
    }

    /// The work the action lost (what a paste, duplicate, macro or copy of pages left unbound, what a tube could not
    /// keep), as a toast of its own in the warning tone, said last so that it stands above what the action made and is
    /// read first: the first few things and how many more, with Show all opening the log, which holds them all; with
    /// Undo of the step.
    pub(in crate::shell) fn say_lost(&mut self) {
        let lost = std::mem::take(&mut self.tools.commit_lost);
        if lost.is_empty() {
            return;
        }
        let more = |n: usize| -> ew_api::TextArg {
            strings::keyed(key!("note-list-more"), vec![n.to_string().into()]).into()
        };
        let sentences = |lost: &[ew_api::Text]| -> Vec<String> {
            let words = lost.iter().map(|l| strings::sentence(&rejected_words(l)));
            words.collect()
        };
        let whole = sentences(&lost).join(" ");
        let few: Vec<ew_api::Text> = lost
            .iter()
            .take(LOST_FEW)
            .map(|l| l.with_lists_cut(LOST_FEW, &more))
            .collect();
        let mut brief = sentences(&few);
        if lost.len() > LOST_FEW {
            let rest = (lost.len() - LOST_FEW).to_string();
            brief.push(strings::sentence(&strings::format(
                key!("note-list-more"),
                &[&rest],
            )));
        }
        let brief = brief.join(" ");
        let show_all = show_all(brief != whole);
        let undo = self.undo_offer();
        self.notes.push(
            Note::new("lost", whole)
                .briefly(brief)
                .toned(NoteTone::Warning)
                .offering([show_all, undo]),
        );
    }
}
