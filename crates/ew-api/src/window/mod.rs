// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What only the window shows and edits through the session: the clipboard, find and replace, the history panel's
//! rows, the edit-cable table's core swap and the PLC navigator's drop. The command line does not use it, and
//! [`crate::output`] never names it.

// The Cable form of a bus line: its cable and its plugs.
mod bus_cable;
// The edit-cable table's gestures.
mod cable_edit;
// The Cable form: the selected wires as a cable's cores.
mod cable_form;
pub(crate) mod clipboard;
mod find;
// A part's data at a glance.
mod part_card;
// The history panel's rows.
mod history;
// What a PLC channel dropped on a field device can do.
mod plc_bind;
// Wire colours as a person types them.
mod typed;

pub use bus_cable::{BusCableForm, BusLineEnd, BusPartOffer, PlugChoice};
pub use cable_form::{CableFit, CableForm, CableRefused, CableTypeOffer, TypeCore};
pub(crate) use cable_form::{numbered_cores, written_cores};
pub use clipboard::{
    CopiedFragment, CopyError, FRAGMENT_HEADER, FragmentError, ParsedFragment, parse_fragment,
    parse_fragment_with, paste_counts,
};
pub use ew_derive::{CableShort, CorePlace};
pub use find::{FindError, FindField, FindHit, FindQuery, FindResults};
pub use history::{ARRANGE_STEP, DRAWING_STEP, FIELD_STEP, HistoryRow, HistoryView, SETTINGS_STEP};
pub use part_card::{CardDocument, PartCard, PartSize};
pub use plc_bind::OffCardBind;
pub(crate) use plc_bind::channel_words;
pub use typed::{UnknownColour, wire_colour};
pub(crate) use typed::{colour_names, entry_codes};
