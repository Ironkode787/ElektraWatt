// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! schematic's dialogs (ADR-0035 amendment 5, decision 4): the dialog schematic alone opens, held by
//! `Dialog::Schematic`, with what the whole's matches read of it: its specification (`dialogs::spec`), its describe
//! lines and its help topic.

use serde_json::json;

use super::State;
use crate::describe::user;
use crate::dialogs::{DialogAnswer, DialogButton, DialogSpec, cancel, small};
use crate::key;
use crate::shell::whole::Area;
use crate::strings;

/// A dialog that schematic alone opens.
#[derive(Clone, PartialEq, Debug)]
pub enum SchematicDialog {
    /// Which station takes a module placed on a page where none is drawn, in a project of several stations:
    /// a button per station, the last one a module was given to first; Cancel leaves it waiting.
    ChooseStation {
        /// The module.
        card: ew_api::output::Uuid,
        /// Its tag.
        tag: String,
        /// The stations that take modules, with their tags.
        stations: Vec<(ew_api::output::Uuid, String)>,
    },
}

impl SchematicDialog {
    /// The help topic of the dialog (`help::dialog_topic`).
    pub(crate) fn help_topic(&self) -> &'static str {
        match self {
            SchematicDialog::ChooseStation { .. } => "dialog-rack",
        }
    }
}

impl Area<State> {
    /// The specification of schematic's dialog `dialog` (`dialogs::spec`).
    pub(crate) fn dialog_spec(&self, dialog: &SchematicDialog) -> DialogSpec {
        match dialog {
            // Which station takes a module: the last one given a module first (Enter), the others, Cancel.
            SchematicDialog::ChooseStation { card, tag, stations } => {
                let attach = |(station, name): &(ew_api::output::Uuid, String)| {
                    let mut b = DialogButton::new(
                        key!("choose-station-button"),
                        DialogAnswer::Action(
                            "plc.attach_cards",
                            json!({ "station": station.to_string(), "card": card.to_string() }),
                        ),
                    );
                    b.label = strings::format(key!("choose-station-button"), &[name]);
                    b
                };
                let mut ordered = stations.clone();
                if let Some(i) = self
                    .last_station()
                    .and_then(|l| ordered.iter().position(|(s, _)| *s == l))
                {
                    let last = ordered.remove(i);
                    ordered.insert(0, last);
                }
                let mut buttons = ordered.iter().map(attach);
                let primary = buttons
                    .next()
                    .unwrap_or_else(|| DialogButton::new(key!("dialog-close"), DialogAnswer::Dismiss));
                let mut secondary: Vec<DialogButton> = buttons.collect();
                secondary.push(cancel());
                DialogSpec {
                    secondary,
                    ..small(
                        strings::format(key!("choose-station-title"), &[tag]),
                        vec![strings::text(key!("choose-station-text")).to_owned()],
                        primary,
                    )
                }
            }
        }
    }

    /// The describe text's lines of schematic's dialog `dialog` after its title, its specification `spec`.
    pub(crate) fn dialog_lines(&self, dialog: &SchematicDialog, spec: &DialogSpec, lines: &mut Vec<String>) {
        match dialog {
            // The paragraphs.
            SchematicDialog::ChooseStation { .. } => {
                for line in &spec.body {
                    lines.push(format!("  label \"{}\"", user(line)));
                }
            }
        }
    }
}
