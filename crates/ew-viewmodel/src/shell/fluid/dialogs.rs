// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! fluid's dialogs (ADR-0035 amendment 5, decision 4): the dialogs fluid alone opens, held by `Dialog::Fluid`, with what
//! the whole's matches read of each: its specification (`dialogs::spec`), its describe lines and its help topic.

use serde_json::json;

use super::State;
use crate::describe::user;
use crate::dialogs::{DialogAnswer, DialogButton, DialogSpec, cancel, close, small};
use crate::key;
use crate::shell::whole::Area;
use crate::strings;

/// A dialog that fluid alone opens.
#[derive(Clone, PartialEq, Debug)]
pub enum FluidDialog {
    /// Propose fittings…' preview (doc 11 §2.4 rule 8, §7): the sentence, one row per group of open ends with the
    /// fitting chosen, the ends not proposed, Apply and Cancel.
    ProposeFittings(Box<ProposeCard>),
}

/// Propose fittings…' preview: the proposal, the fitting chosen per group and its words.
#[derive(Clone, PartialEq, Debug)]
pub struct ProposeCard {
    /// The proposal (`Session::propose_fittings`).
    pub proposal: ew_api::tubes::FittingProposal,
    /// Per row, the part chosen: an index into its offers, `None` for none.
    pub chosen: Vec<Option<usize>>,
    /// The sentences over the rows: how many ends get a fitting and how many closed ports a plug, by group, and which
    /// tubes were looked at where not all were.
    pub sentence: String,
    /// One row per group of open ends, then one per group of tees and one per group of closed ports, in the proposal's
    /// order.
    pub rows: Vec<ProposeRow>,
    /// The Not proposed part: one line per reason an end gets no fitting, its ports and where it is mended.
    pub not_proposed: Vec<String>,
}

/// One group of Propose fittings…' preview in words.
#[derive(Clone, PartialEq, Debug)]
pub struct ProposeRow {
    /// What the ports take: the thread (`G1/8`, "external G1/8"), "tee", or for a plug the push-in size ("push-in 6
    /// mm").
    pub port: String,
    /// The tube size ("6 mm"); "plug" for closed ports.
    pub tube: String,
    /// How many ends or closed ports.
    pub ends: usize,
    /// Whether the row's ports are closed and take a plug.
    pub plug: bool,
    /// Each part that fits, in its order.
    pub offers: Vec<ProposeOffer>,
}

impl ProposeRow {
    /// Why the row has no offers, in words.
    pub fn no_fit(&self) -> &'static str {
        strings::text(if self.plug {
            key!("propose-fittings-no-plug")
        } else {
            key!("propose-fittings-no-fit")
        })
    }
}

/// One part of a row of Propose fittings…' preview.
#[derive(Clone, PartialEq, Debug)]
pub struct ProposeOffer {
    /// Its words ("EW-GEN-FIT-6 · straight · G1/8 for 6 mm").
    pub words: String,
    /// The name of the library it comes from; empty for the project's.
    pub library: String,
    /// Its part number.
    pub number: String,
}

/// A card that fluid alone opens.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FluidCardOrigin {
    /// Drive a cylinder… (`valve.drive`, doc 11 §7.1 rule 15): the Drive card in the Preview tab, with its fields and
    /// its ghost on the page.
    Drive(Box<super::DriveCard>),
}

impl FluidCardOrigin {
    /// The transcript's word (`drive`).
    pub(in crate::shell) fn word(&self) -> &'static str {
        match self {
            FluidCardOrigin::Drive(_) => "drive",
        }
    }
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
                if card.rows.is_empty() {
                    return small(title, vec![card.sentence.clone()], close());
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
            // The sentence, each group with the fitting chosen, then the ends not proposed.
            FluidDialog::ProposeFittings(card) => {
                for line in &spec.body {
                    lines.push(format!("  label \"{}\"", user(line)));
                }
                for (row, chosen) in card.rows.iter().zip(&card.chosen) {
                    let fitting = match chosen.and_then(|i| row.offers.get(i)) {
                        Some(offer) => offer.words.clone(),
                        None if row.offers.is_empty() => row.no_fit().to_owned(),
                        None => strings::choice_text("none"),
                    };
                    lines.push(format!(
                        "  group \"{}\" \"{}\" {} \"{}\"",
                        user(&row.port),
                        user(&row.tube),
                        row.ends,
                        user(&fitting)
                    ));
                }
                if !card.not_proposed.is_empty() {
                    let heading = strings::text(key!("propose-fittings-not-proposed"));
                    lines.push(format!("  label \"{}\"", user(heading)));
                    for line in &card.not_proposed {
                        lines.push(format!("  note \"{}\"", user(line)));
                    }
                }
            }
        }
    }
}
