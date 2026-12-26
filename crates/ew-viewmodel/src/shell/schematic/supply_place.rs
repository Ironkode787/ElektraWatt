// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Supply… (`supply.place`): the Draw tab's button for what comes in, whatever it is. Its form is What comes in here
//! ([`super::supply_form`]); Place floats the marks as one group on the pointer ([`SupplyTool`]), and the click places
//! them with their origin, their group and their potentials in one undo step. Escape while they float returns to the form
//! with what was typed.

use serde_json::{Map, Value};

use super::State;
use crate::shell::forms::SUPPLY_PLACE;
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Dialog, Mode, Outcome};
use crate::tools::supply_place::SupplyTool;

impl Area<State> {
    /// `supply.place {system?, names?, voltage?, conductors?, location?, device?}` (see the module documentation). In the
    /// window without a field its form opens; otherwise the Supply tool floats the marks. With terminals or interruption
    /// points selected it is Supply comes in here… on them (doc 08 §14.3 rule 5), unless one has no room for a mark.
    pub(crate) fn act_supply_place(&mut self, p: &Map<String, Value>) -> Outcome {
        let open = matches!(&self.dialog, Some(Dialog::Form(f)) if f.action == SUPPLY_PLACE);
        if !open && self.supply_ends().is_ok() {
            return self.act_supply_in(p);
        }
        self.float_supply(p)
    }

    /// The form of the marks that float, then the marks on the pointer.
    pub(super) fn float_supply(&mut self, p: &Map<String, Value>) -> Outcome {
        let form = match self.supply_form_given(SUPPLY_PLACE, &[], p) {
            Ok(Some(form)) => form,
            Ok(None) => return Outcome::Done,
            Err(out) => return out,
        };
        let names = match self.supply_form_names(&form) {
            Ok(names) => names,
            Err(why) => {
                let message = crate::shell::tools::rejected_words(&why);
                return self.form_failed(SUPPLY_PLACE, message);
            }
        };
        let (shape, target, copies) = match self.ip_forms() {
            Ok(f) => f,
            Err(out) => return out,
        };
        self.dialog = None;
        let spacing = self.terminal_spacing();
        self.activate_tool(Box::new(SupplyTool::new(
            names,
            target.unwrap_or(shape),
            spacing,
            copies,
        )));
        self.state_mut().floating_supply = Some(form);
        Outcome::Done
    }

    /// The Supply tool's click at `at` (page nm): its marks placed where the ghost stands them, and Select takes over.
    pub(in crate::shell) fn supply_place_from_tool(&mut self, at: (i64, i64)) -> Outcome {
        let placed = self
            .with_tool(|t, cx| {
                let tool = t.as_any_mut()?.downcast_mut::<SupplyTool>()?;
                Some((
                    tool.marks(at, cx),
                    tool.shape().copy.to_string(),
                    tool.copies().to_vec(),
                ))
            })
            .flatten();
        let (Some((places, symbol, copies)), Some(form)) = (placed, self.state().floating_supply.clone())
        else {
            return Outcome::Done;
        };
        let out = self.take_floating_supply(&form, places, &symbol, copies);
        if out == Outcome::Done {
            self.state_mut().floating_supply = None;
            let _ = run_handler!(self, "tool.select", &Map::new());
        }
        out
    }

    /// The form whose supply marks float, with what was typed in it.
    pub(in crate::shell) fn floating_supply(&self) -> Option<crate::shell::FormDialog> {
        let form = self.state().floating_supply.as_ref();
        form.filter(|_| self.tools.tool.name() == "supply").cloned()
    }

    /// Escape while the supply marks float: back to the form with what was typed. `false` where none float.
    pub(in crate::shell) fn supply_form_back(&mut self) -> bool {
        if self.mode != Mode::Gui || self.tools.tool.name() != "supply" {
            return false;
        }
        let Some(form) = self.state_mut().floating_supply.take() else {
            return false;
        };
        let _ = run_handler!(self, "tool.select", &Map::new());
        let _ = self.return_dialog(Dialog::Form(form));
        true
    }
}
