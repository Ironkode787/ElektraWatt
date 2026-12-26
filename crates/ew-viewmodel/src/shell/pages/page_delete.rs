// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Delete on rows of the Pages list and of every other navigator, as its card (`navigator.delete`): one `edit.delete`,
//! and for pages that draw devices no other page draws, their names and the tick that deletes them too.
//!
//! Not here: what a delete takes with a PLC card drawn over pages (`shell/card_pages.rs`).

use ew_api::commands::{DeletePages, KindName, TargetRef};
use ew_api::output::{Id, Uuid};

use super::State;
use crate::key;
use crate::properties::PageDeleteCard;
use crate::shell::whole::Area;
use crate::shell::{CardOrigin, Outcome};

impl Area<State> {
    /// The card of a delete of the records `targets`, which `edit.delete` commits (`Frame::card_delete`). A delete of
    /// pages that draw devices no other page draws names them on it, and deletes them too where `delete_devices`.
    pub(in crate::shell) fn preview_delete(
        &mut self,
        targets: Vec<TargetRef>,
        delete_devices: bool,
    ) -> Outcome {
        let devices = self.drawn_only_on(&targets);
        let mut all = targets.clone();
        if delete_devices {
            all.extend(devices.iter().map(|(device, _)| TargetRef {
                kind: KindName::Device,
                id: Id::from_uuid(*device),
            }));
        }
        let (delete, rows) = self.card_delete(all);
        let origin = CardOrigin::Bulk {
            rows,
            lead: None,
            made: None,
            title: None,
        };
        let out = self.preview_host_card_as(&delete, key!("reason-nav-delete"), origin);
        if out == Outcome::Done
            && !devices.is_empty()
            && let Some(card) = &mut self.property_grid.card
        {
            card.page_delete = Some(Box::new(PageDeleteCard {
                targets,
                devices,
                delete_devices,
            }));
        }
        out
    }

    /// `navigator.delete {delete_devices}`: the tick of the open card of a delete of pages.
    pub(in crate::shell) fn tick_page_delete(&mut self, delete_devices: bool) -> Outcome {
        let card = self.property_grid.card.as_ref();
        let Some(delete) = card.and_then(|c| c.page_delete.as_ref()) else {
            return Outcome::refused(key!("reason-no-card"));
        };
        let targets = delete.targets.clone();
        self.preview_delete(targets, delete_devices)
    }

    /// The devices a delete of the pages among `targets` leaves without a symbol on any page, by ID and tag: those
    /// `page.delete` removes with `delete_devices`, a strip it empties among them.
    fn drawn_only_on(&mut self, targets: &[TargetRef]) -> Vec<(Uuid, String)> {
        let pages: Vec<_> = (targets.iter())
            .filter(|t| t.kind == KindName::Page)
            .map(|t| t.id.cast())
            .collect();
        let Some(project) = self.project.as_mut().filter(|_| !pages.is_empty()) else {
            return Vec::new();
        };
        let delete = DeletePages {
            pages,
            delete_devices: true,
        };
        // A delete the project refuses is refused in words by the card's own preview.
        let Ok(preview) = project.session.preview(&delete) else {
            return Vec::new();
        };
        (project.session.preview_entities(&preview).into_iter())
            .filter(|e| e.change == "removed" && e.kind == "device")
            .map(|e| (e.id, e.label))
            .collect()
    }
}
