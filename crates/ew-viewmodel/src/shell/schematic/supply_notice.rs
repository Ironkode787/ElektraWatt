// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The notice of a missing supply (doc 08 §14.5 rule 2): one line above the canvas tool bar while the project has no
//! supply mark and a protective device no supply reaches, with Supply… (`supply.unfed`) and a cross that hides it for the
//! project until the program closes. It is read once per revision, never per frame.

use ew_api::output::Uuid;

use super::State;
use crate::shell::Outcome;
use crate::shell::whole::Area;
use crate::strings;
use crate::{count_key, key};

impl Area<State> {
    fn supply_notice_project(&self) -> Option<Uuid> {
        Some(self.project_session()?.query().project().id.as_uuid())
    }

    /// The notice's words, while it stands.
    pub fn supply_notice(&self) -> Option<String> {
        let session = self.project_session()?;
        let project = self.supply_notice_project()?;
        if self.state().supply_notice_closed.contains(&project) {
            return None;
        }
        let now = (project, self.revision()?);
        let kept = self.state().supply_notice.borrow().clone();
        let unfed = match kept {
            Some((at, unfed)) if at == now => unfed,
            _ => {
                let unfed = session.supply_missing();
                *self.state().supply_notice.borrow_mut() = Some((now, unfed.clone()));
                unfed
            }
        };
        let (device, more) = unfed?;
        Some(if more == 0 {
            strings::format(key!("supply-notice"), &[&device])
        } else {
            strings::format_counted(count_key!("supply-notice-more"), more, &[&device])
        })
    }

    /// `supply.hide_notice`: the notice's cross.
    pub(crate) fn act_hide_supply_notice(&mut self) -> Outcome {
        if let Some(project) = self.supply_notice_project() {
            self.state_mut().supply_notice_closed.insert(project);
        }
        Outcome::Done
    }
}
