// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! plc's dialogs (ADR-0035 amendment 5, decision 4): the dialogs plc alone opens, held by `Dialog::Plc`, with what the
//! whole's matches read of each: its specification (`dialogs::spec`), its describe lines and its help topic.

use serde_json::json;

use super::State;
use super::plc_exchange::PlcImportCard;
use crate::describe::user;
use crate::dialogs::{DialogAnswer, DialogButton, DialogSpec, cancel, small};
use crate::key;
use crate::shell::whole::Area;
use crate::strings;

/// A dialog that plc alone opens.
#[derive(Clone, PartialEq, Debug)]
pub enum PlcDialog {
    /// The PLC import's preview (doc 10 §4.4, §6): the changes, conflicts, removed and parked objects of an exchange
    /// file against a configuration project, by tab, with the choices of its conflicts and parked objects; Apply or
    /// Cancel.
    PlcImport(Box<PlcImportCard>),
}

impl PlcDialog {
    /// The help topic of the dialog (`help::dialog_topic`).
    pub(crate) fn help_topic(&self) -> &'static str {
        match self {
            PlcDialog::PlcImport(_) => "dialog-plc-import",
        }
    }
}

impl Area<State> {
    /// The specification of plc's dialog `dialog` (`dialogs::spec`).
    pub(crate) fn dialog_spec(&self, dialog: &PlcDialog) -> DialogSpec {
        match dialog {
            // The PLC import's preview: its tabs are the dialog's own content; Apply (Enter) or Cancel.
            PlcDialog::PlcImport(card) => DialogSpec {
                secondary: vec![cancel()],
                form: true,
                ..small(
                    strings::format(key!("plc-import-title"), &[&card.file]),
                    std::iter::once(strings::format(
                        key!("plc-import-summary"),
                        &[
                            &card.changes.len().to_string(),
                            &card.conflicts.len().to_string(),
                            &card.removed.len().to_string(),
                            &card.parking.len().to_string(),
                        ],
                    ))
                    .chain(card.said.iter().map(strings::render))
                    .collect(),
                    DialogButton::new(
                        key!("dialog-apply"),
                        DialogAnswer::Action("plc.import_apply", json!({})),
                    ),
                )
            },
        }
    }

    /// The describe text's lines of plc's dialog `dialog` after its title, its specification `spec`.
    pub(crate) fn dialog_lines(&self, dialog: &PlcDialog, spec: &DialogSpec, lines: &mut Vec<String>) {
        match dialog {
            // The PLC import's preview: its summary, the tab on show and its rows with their states and choices.
            PlcDialog::PlcImport(card) => plc_import_dialog_lines(card, spec, lines),
        }
    }
}

/// The lines of the PLC import's card.
fn plc_import_dialog_lines(
    card: &crate::shell::plc::plc_exchange::PlcImportCard,
    spec: &crate::dialogs::DialogSpec,
    lines: &mut Vec<String>,
) {
    for line in &spec.body {
        lines.push(format!("  label \"{}\"", user(line)));
    }
    lines.push(format!("  tab {}", card.tab.word()));
    for c in card.changes.iter().chain(&card.conflicts) {
        let choice = card.choices.get(&c.id).map_or(c.default, String::as_str);
        lines.push(format!(
            "  change \"{}\" \"{}\" \"{}\" {} {choice}",
            user(&crate::shell::text_words(&c.text)),
            user(&c.ours),
            user(&c.theirs),
            c.state.word()
        ));
    }
    for r in &card.removed {
        lines.push(format!("  removed \"{}\"", user(&crate::shell::text_words(r))));
    }
    for p in &card.parking {
        let choice = card.choices.get(&p.id).map(String::as_str).unwrap_or("default");
        lines.push(format!(
            "  parked \"{}\" {choice}",
            user(&crate::shell::text_words(&p.text))
        ));
    }
}
