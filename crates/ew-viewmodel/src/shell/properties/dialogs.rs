// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! properties' card (ADR-0035 amendment 5, decision 4): the card properties alone opens, held by
//! `CardOrigin::Properties`, with what the whole's match reads of it, its transcript word. properties opens no dialog
//! of its own: its forms are the frame's `Dialog::Form`.

/// A card that properties alone opens.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PropertiesCardOrigin {
    /// An edit of the property grid.
    Properties,
}

impl PropertiesCardOrigin {
    /// The transcript's word (`properties`).
    pub(in crate::shell) fn word(&self) -> &'static str {
        match self {
            PropertiesCardOrigin::Properties => "properties",
        }
    }
}
