// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The start area: the projects, the wizard and the imports.

// The dialogs this area alone opens, held by `Dialog::Start`.
pub mod dialogs;
// File ▸ Import… of a DXF, a DWG or a PDF.
pub(in crate::shell) mod drawing_import;
// File ▸ Import… of EPLAN data: an EDZ, a parts XML, a report spreadsheet.
pub(in crate::shell) mod eplan_import;
// External change, cloud folders, .ewz, the upgrade, the merge driver
pub(crate) mod external;
// The sections of the describe text that read this area alone.
mod menus;
pub(in crate::shell) mod onboarding;
pub(in crate::shell) mod projects;
// The start page's model: the recent projects, the folders not found, what new projects start from.
pub(in crate::shell) mod recent;
/// The start-up offer after a crash.
pub mod startup;
pub(in crate::shell) mod templates;
// The fields of the shell that only this area names.
mod state;
pub(crate) use state::State;
