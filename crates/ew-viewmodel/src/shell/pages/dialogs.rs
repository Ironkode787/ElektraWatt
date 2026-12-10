// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! pages' dialog and its card (ADR-0035 amendment 5, decision 4): the dialog pages alone opens, held by
//! `Dialog::Pages`, and the card it alone opens, held by `CardOrigin::Pages`, with what the whole's matches read of
//! each: the specification of the dialog (`dialogs::spec`), its describe lines and its help topic, and the card's
//! transcript word, lead and notice lines.

use serde_json::json;

use super::State;
use super::text_styles::{TextStylesDialog, face_words, group_words};
use crate::describe::user;
use crate::dialogs::{DialogAnswer, DialogButton, DialogSpec, close, small};
use crate::key;
use crate::shell::whole::Area;
use crate::strings::{self, Key};

/// A dialog that pages alone opens.
#[derive(Clone, PartialEq, Debug)]
pub enum PagesDialog {
    /// Project ▸ Text styles… (`text_styles.open`): the project's text styles by what they print, each with its height,
    /// typeface, bold and a sample; Standard sizes, Reset all, Close.
    TextStyles(Box<TextStylesDialog>),
}

impl PagesDialog {
    /// The help topic of the dialog (`help::dialog_topic`).
    pub(crate) fn help_topic(&self) -> &'static str {
        match self {
            PagesDialog::TextStyles(_) => "text-styles",
        }
    }
}

/// A card that pages alone opens.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PagesCardOrigin {
    /// Page ▸ Copy pages… (`page.copy`, doc 06 §3.6): the card in the Preview tab with its lead line and what the copy
    /// leaves out or continues, one line each in the tab's notices; Apply commits the one `page.copy`.
    PageCopy {
        /// "Copy 3 pages: 101, 102, 103"
        lead: ew_api::Text,
        /// The devices drawn also on pages not copied, the frozen tags cleared, the names whose points continue.
        rows: Vec<ew_api::Text>,
        /// The bus devices of the copy, whose copies need a bus line and an address of their own (the toast after Apply
        /// says so too).
        bus: Vec<String>,
    },
}

impl PagesCardOrigin {
    /// The transcript's word (`page-copy`).
    pub(in crate::shell) fn word(&self) -> &'static str {
        match self {
            PagesCardOrigin::PageCopy { .. } => "page-copy",
        }
    }

    /// The lead of the card, which the Preview tab's summary line says.
    pub(in crate::shell) fn lead(&self) -> &ew_api::Text {
        match self {
            PagesCardOrigin::PageCopy { lead, .. } => lead,
        }
    }

    /// What the card says first in the Preview tab's notices, one line each.
    pub(in crate::shell) fn rows(&self) -> &[ew_api::Text] {
        match self {
            PagesCardOrigin::PageCopy { rows, .. } => rows,
        }
    }
}

impl Area<State> {
    /// The specification of pages' dialog `dialog` (`dialogs::spec`).
    pub(crate) fn dialog_spec(&self, dialog: &PagesDialog) -> DialogSpec {
        match dialog {
            PagesDialog::TextStyles(_) => text_styles_spec(self),
        }
    }

    /// The describe text's lines of pages' dialog `dialog` after its title and its specification.
    pub(crate) fn dialog_lines(&self, dialog: &PagesDialog, lines: &mut Vec<String>) {
        match dialog {
            // Text styles: each style by its group and name with its height, typeface, bold and the note of a small one;
            // the style it opened at, and the line after a change.
            PagesDialog::TextStyles(d) => text_styles_dialog_lines(self, d, lines),
        }
    }
}

/// Text styles: Standard sizes and Reset all beside Close; the table is the dialog's own.
fn text_styles_spec(model: &Area<State>) -> DialogSpec {
    let writable = model.is_writable();
    let act = |key: Key<'_>, action: &'static str| DialogButton {
        disabled: (!writable).then(|| strings::text(key!("reason-read-only")).to_owned()),
        ..DialogButton::new(key, DialogAnswer::Action(action, json!({})))
    };
    DialogSpec {
        form: true,
        secondary: vec![
            act(key!("text-styles-standard"), "text_styles.standard"),
            act(key!("text-styles-reset-all"), "text_styles.reset"),
        ],
        ..small(
            strings::text(key!("text-styles-title")).to_owned(),
            vec![strings::text(key!("text-styles-text")).to_owned()],
            close(),
        )
    }
}

/// The lines of the Text styles dialog.
fn text_styles_dialog_lines(model: &Area<State>, d: &TextStylesDialog, lines: &mut Vec<String>) {
    for row in model.text_style_rows() {
        lines.push(format!(
            "  style \"{}\"{} {}: {} mm, {}{}{}",
            user(&row.name),
            if d.focus.as_deref() == Some(row.key.as_str()) {
                " (opened at)"
            } else {
                ""
            },
            group_words(row.group),
            row.height,
            face_words(&row.face),
            if row.bold { ", bold" } else { "" },
            row.small.as_ref().map(|s| format!(" ({s})")).unwrap_or_default(),
        ));
    }
    if let Some(note) = &d.note {
        lines.push(format!("  note \"{}\"", user(note)));
    }
}
