// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plc area's state: the fields of the shell that only the files of this folder name.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use ew_api::output::{RackView, Uuid};

use super::station::{StationKey, StationShown};

/// The fields of the shell that only the plc area reads and writes (`ShellModel::plc`).
#[derive(Default)]
pub(in crate::shell) struct State {
    /// The stations' views (their slot checks included), kept for the revision they were made for by station, so the
    /// tabs' titles and the view on show read each once a revision.
    #[allow(clippy::type_complexity)]
    pub(in crate::shell::plc) rack_cache: RefCell<(u64, BTreeMap<Uuid, Option<RackView>>)>,
    /// What the station views on show draw ([`plc::station::StationShown`]), kept for the state each was made for: one
    /// per group of tabs.
    #[allow(clippy::type_complexity)]
    pub(in crate::shell::plc) station_cache: RefCell<Vec<(StationKey, Arc<StationShown>)>>,
}
