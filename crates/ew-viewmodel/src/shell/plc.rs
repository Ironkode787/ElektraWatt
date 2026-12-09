// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plc area: the stations and the PLC exchange.

// The station view (the rack), its edits and drawing a station on pages.
pub mod station;
// The PLC exchange's import and export, the instrument list and the addressing preview.
pub mod plc_exchange;
// The dialogs plc alone opens.
pub mod dialogs;
// plc's entries of the context menu and of a navigator row's menu.
mod menus;
// The fields of the shell that only this area names.
mod state;
pub(crate) use state::State;
