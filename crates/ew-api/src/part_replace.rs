// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Another part for a device (doc 07 §5.11, doc 12 §3.5): what a choice of the part dialog would change, planned on a
//! throwaway engine as [`Session::update_from_library`] is, so that the dialog shows it beside the list before anything
//! is chosen: the values that differ now and then, what moves on the layout or leaves it, the wires whose size or colour
//! follows another value (the command's own notices, with their reason), and the parts list's lines.

use ew_ids::Id;
use ew_schema::{CarrierRef, Device, Placement};
use serde_json::Value;

use crate::part_offers::{PartPick, PartTarget};
use crate::{AnyCommand, Session};

/// One value of the part that differs now and then, by its declared field (`tech_data`, `mech.width`,
/// `mech.mount_kind`), each as the file spells it (the window words it).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ValueChange {
    /// The declared field.
    pub field: &'static str,
    /// Its value now.
    pub now: String,
    /// Its value then.
    pub then: String,
}

/// What a choice of another part changes ([`Session::replace_plan`]).
#[derive(Clone, Debug)]
pub struct ReplacePlan {
    /// The command the choice sends (`part.assign`, its `on_rail` as asked).
    pub command: AnyCommand,
    /// The values that differ now and then.
    pub values: Vec<ValueChange>,
    /// What happens on the layout, one sentence each: what moves by how much, what leaves its rail.
    pub layout: Vec<crate::Text>,
    /// Whether a placement of the devices is pushed against the rail's end or a locked item, or leaves its rail: the
    /// dialog then offers to take the device off the rail instead.
    pub crowded: bool,
    /// The wires whose size or colour the change gives another value, with the reason (the command's notices).
    pub wires: Vec<crate::Text>,
    /// The component parts list's rows that go, come and change, as the part card words them.
    pub bom: (Vec<String>, Vec<String>, Vec<String>),
}

impl Session {
    /// What choosing `pick` for `target` (devices whose part is replaced) would change, with `unplace` taking the
    /// devices off their rails rather than pushing (`part.assign`'s `on_rail`); `None` where it cannot be planned (another
    /// target, a choice the command refuses).
    pub fn replace_plan(&self, target: &PartTarget, pick: &PartPick, unplace: bool) -> Option<ReplacePlan> {
        let PartTarget::Devices { devices, .. } = target else {
            return None;
        };
        let mut command = self.part_pick_command(target, pick).ok()?;
        if unplace {
            command.params["on_rail"] = Value::String("unplace".to_owned());
        }
        let q = self.query();
        let mut engine = ew_commands::Engine::new(
            self.world().model.clone(),
            ew_commands::EngineOptions {
                prevent: Some(Box::new(crate::ShippedPrevent)),
                ..ew_commands::EngineOptions::default()
            },
        );
        let preview = engine.preview(&command).ok()?;
        let after = self.query_over(preview.candidate());
        let first: Id<Device> = Id::from_uuid(*devices.first()?);
        let value = |q: &ew_derive::Q, path: &str| -> String {
            let Some(part) = ew_derive::main_part(q, first) else {
                return String::new();
            };
            match path {
                "tech_data" => ew_derive::tech_data_text(q, first),
                "mech.width" => (part.item.mech.as_ref())
                    .and_then(|m| m.width)
                    .map(|w| ew_derive::text::mm_with_unit(i128::from(w.0), false))
                    .unwrap_or_default(),
                _ => (part.item.mech.as_ref())
                    .and_then(|m| m.mount_kind.as_ref())
                    .map(crate::part_editor::stored_word)
                    .unwrap_or_default(),
            }
        };
        let values = ["tech_data", "mech.width", "mech.mount_kind"]
            .into_iter()
            .map(|field| ValueChange {
                field,
                now: value(&q, field),
                then: value(&after, field),
            })
            .filter(|v| v.now != v.then)
            .collect();
        let (layout, crowded) = layout_changes(&q, &after, devices);
        let wires = preview.outcome().notices.clone();
        Some(ReplacePlan {
            command,
            values,
            layout,
            crowded,
            wires,
            bom: crate::part_editor::bom_changes(&q, &after),
        })
    }
}

/// What a change from `before` to `after` does on the layout around the `devices`' placements: each other item of their
/// rails that moves, by how much, and each placement of theirs that leaves its rail; and whether one of theirs is
/// crowded (it leaves, or overlaps an item that did not move out of its way).
fn layout_changes(before: &ew_derive::Q, after: &ew_derive::Q, devices: &[ew_ids::Uuid]) -> (Vec<crate::Text>, bool) {
    let ours = |d: Id<Device>| devices.contains(&d.as_uuid());
    let was = before.table::<Placement>();
    let now = after.table::<Placement>();
    let rails: Vec<_> = (was.iter())
        .filter(|(_, p)| ours(p.device))
        .filter_map(|(_, p)| match p.carrier {
            CarrierRef::Carrier(c) => Some(c),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    let mut moved: Vec<(String, i128)> = Vec::new();
    let mut crowded = false;
    for (id, p) in was.iter() {
        let CarrierRef::Carrier(c) = p.carrier else {
            continue;
        };
        if !rails.contains(&c) {
            continue;
        }
        let tag = ew_derive::short_tag(before, p.device);
        match now.get(id) {
            None if ours(p.device) => {
                out.push(text!("replace-leaves-rail", tag));
                crowded = true;
            }
            Some(n) if !ours(p.device) && n.pose.t[0] != p.pose.t[0] => {
                moved.push((tag, i128::from(n.pose.t[0].0) - i128::from(p.pose.t[0].0)));
            }
            _ => {}
        }
    }
    if !moved.is_empty() {
        let by = moved.iter().map(|(_, b)| b.abs()).max().unwrap_or(0);
        let tags: Vec<String> = moved.into_iter().map(|(t, _)| t).collect();
        out.push(text!(
            "replace-moves",
            tags.join(", "),
            ew_derive::text::mm_with_unit(by, false)
        ));
    }
    if out.is_empty() {
        out.push(text!("replace-layout-same"));
    }
    (out, crowded)
}
