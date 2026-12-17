// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! fluid's dialogs (ADR-0035 amendment 5, decision 4): the dialogs fluid alone opens, held by `Dialog::Fluid`, with what
//! the whole's matches read of each: its specification (`dialogs::spec`), its describe lines and its help topic.

use serde_json::json;

use super::State;
use crate::describe::user;
use crate::dialogs::{DialogAnswer, DialogButton, DialogSpec, cancel, small};
use crate::key;
use crate::shell::whole::Area;
use crate::strings;

/// A dialog that fluid alone opens.
#[derive(Clone, PartialEq, Debug)]
pub enum FluidDialog {
    /// Propose fittings…' preview (doc 11 §2.4 rule 8, §7): the sentence, one row per group of open ends with the
    /// fitting chosen, Apply and Cancel.
    ProposeFittings(Box<ProposeCard>),
}

/// Propose fittings…' preview: the proposal, the fitting chosen per group and its words.
#[derive(Clone, PartialEq, Debug)]
pub struct ProposeCard {
    /// The proposal (`Session::propose_fittings`).
    pub proposal: ew_api::tubes::FittingProposal,
    /// Per group, the fitting chosen: an index into its offers, `None` for none.
    pub chosen: Vec<Option<usize>>,
    /// The sentence over the groups: how many ends get a fitting, by group, and the ports listed.
    pub sentence: String,
    /// One row per group, in the proposal's order.
    pub rows: Vec<ProposeRow>,
}

/// One group of Propose fittings…' preview in words.
#[derive(Clone, PartialEq, Debug)]
pub struct ProposeRow {
    /// The ports' thread (`G1/8`).
    pub thread: String,
    /// The tube size ("6 mm").
    pub tube: String,
    /// How many ends.
    pub ends: usize,
    /// Each fitting that fits, in its order: its words ("EW-GEN-FIT-6 · straight · G1/8 for 6 mm") and the name of the
    /// library it comes from (empty for the project's).
    pub offers: Vec<(String, String)>,
}

impl FluidDialog {
    /// The help topic of the dialog (`help::dialog_topic`): the fluid guide.
    pub(crate) fn help_topic(&self) -> &'static str {
        match self {
            FluidDialog::ProposeFittings(_) => "guide-fluid",
        }
    }
}

impl Area<State> {
    /// The specification of fluid's dialog `dialog` (`dialogs::spec`).
    pub(crate) fn dialog_spec(&self, dialog: &FluidDialog) -> DialogSpec {
        match dialog {
            // The preview: its sentence, its rows the dialog's own content; Apply (Enter) or Cancel, with no open end
            // only Close.
            FluidDialog::ProposeFittings(card) => {
                let title = strings::text(key!("propose-fittings-title")).to_owned();
                if card.proposal.groups.is_empty() {
                    return small(title, vec![card.sentence.clone()], cancel());
                }
                DialogSpec {
                    secondary: vec![cancel()],
                    form: true,
                    ..small(
                        title,
                        vec![card.sentence.clone()],
                        DialogButton::new(
                            key!("dialog-apply"),
                            DialogAnswer::Action("fluid.propose_fittings", json!({ "apply": true })),
                        ),
                    )
                }
            }
        }
    }

    /// The describe text's lines of fluid's dialog `dialog` after its title, its specification `spec`.
    pub(crate) fn dialog_lines(&self, dialog: &FluidDialog, spec: &DialogSpec, lines: &mut Vec<String>) {
        match dialog {
            // The sentence, then each group with the fitting chosen.
            FluidDialog::ProposeFittings(card) => {
                for line in &spec.body {
                    lines.push(format!("  label \"{}\"", user(line)));
                }
                for (row, chosen) in card.rows.iter().zip(&card.chosen) {
                    let fitting = match chosen.and_then(|i| row.offers.get(i)) {
                        Some((words, _)) => words.clone(),
                        None if row.offers.is_empty() => {
                            strings::text(key!("propose-fittings-no-fit")).to_owned()
                        }
                        None => strings::choice_text("none"),
                    };
                    lines.push(format!(
                        "  group \"{}\" \"{}\" {} \"{}\"",
                        user(&row.thread),
                        user(&row.tube),
                        row.ends,
                        user(&fitting)
                    ));
                }
            }
        }
    }
}
