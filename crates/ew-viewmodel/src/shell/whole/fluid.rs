// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid area's face: what it offers the frame and the other areas, one forward each through fluid's lens (ADR-0035
//! amendment 5, decision 6, test 6).

use ew_api::PageType;
use ew_api::output::Uuid;

use super::Whole;
use crate::shell::Outcome;
use crate::shell::fluid;
use crate::strings::Key;
use crate::tools::CellFill;

impl Whole {
    /// fluid's `fluid_page_here`.
    pub(in crate::shell) fn fluid_page_here(&mut self) -> Outcome {
        self.lens_mut::<fluid::State>().fluid_page_here()
    }
    /// fluid's `new_fluid_page`.
    pub(in crate::shell) fn new_fluid_page(&mut self) -> String {
        self.lens_mut::<fluid::State>().new_fluid_page()
    }
    /// fluid's `show_page_of_kind`.
    pub(in crate::shell) fn show_page_of_kind(&mut self, kind: &PageType, none: Key<'static>) -> Outcome {
        self.lens_mut::<fluid::State>().show_page_of_kind(kind, none)
    }
    /// fluid's `fill_cell`.
    pub(in crate::shell) fn fill_cell(&mut self, fill: CellFill, part: Uuid) -> Outcome {
        self.lens_mut::<fluid::State>().fill_cell(fill, part)
    }
}
