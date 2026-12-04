// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Another part for a device (doc 07 §5.11, doc 12 §3.5): what a choice of the part dialog would change, planned on a
//! throwaway engine as [`Session::update_from_library`] is, so that the dialog shows it beside the list before anything
//! is chosen: the values that differ now and then, what moves on the layout or leaves it, the wires whose size or colour
//! follows another value (the command's own notices, with their reason), the wires whose ways no longer hold where
//! items move, and the parts list's lines.

use std::collections::BTreeSet;

use ew_derive::layout::{CabinetWire, RouteStatus, cabinet_wires, route_status};
use ew_ids::Id;
use ew_schema::{CarrierRef, Connection, Device, LayoutSpace, Placement};
use serde_json::Value;

use crate::part_offers::{PartPick, PartTarget};
use crate::{AnyCommand, Session};

/// One value of the part that differs now and then: `data` (what tells parts of a kind apart,
/// [`ew_derive::part_data_text`]), or the declared field `mech.width` or `mech.mount_kind`, each as the file spells it
/// (the window words it).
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
    /// What the part is drawn as now and then ([`Session::drawn_as`]), where it differs.
    pub drawn: Option<(crate::Text, crate::Text)>,
    /// What happens on the layout, one sentence each: what moves by how much, what leaves its rail.
    pub layout: Vec<crate::Text>,
    /// Whether making room moves other items on the rail: the dialog then offers to take the device off its rail
    /// instead.
    pub crowded: bool,
    /// The wires whose size or colour the change gives another value, with the reason (the command's notices); then, where
    /// items move, how many wires' ways no longer hold until Route, in the words of EW-LAY-011.
    pub wires: Vec<crate::Text>,
    /// Where ways no longer hold: that the wire metres of the lists are approximate until Route.
    pub lengths: Option<crate::Text>,
    /// The component parts list's rows that go, come and change, as the part card words them.
    pub bom: (Vec<crate::Text>, Vec<crate::Text>, Vec<crate::Text>),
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
                "data" => ew_derive::part_data_text(&part.item),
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
        let values = ["data", "mech.width", "mech.mount_kind"]
            .into_iter()
            .map(|field| ValueChange {
                field,
                now: value(&q, field),
                then: value(&after, field),
            })
            .filter(|v| v.now != v.then)
            .collect();
        let drawn = |q: &ew_derive::Q| ew_derive::main_part(q, first).and_then(|p| self.drawn_as(q, &p.item));
        let drawn = match (drawn(&q), drawn(&after)) {
            (Some(now), Some(then)) if now != then => Some((now, then)),
            _ => None,
        };
        let (layout, crowded) = layout_changes(&q, &after, devices);
        let mut wires = preview.outcome().notices.clone();
        // The ways a move leaves stale, read from the same preview the command makes.
        let stale = stale_ways(&after).difference(&stale_ways(&q)).count();
        if stale > 0 {
            wires.push(crate::package::counted(key!("replace-ways-stale"), stale));
        }
        Some(ReplacePlan {
            command,
            values,
            drawn,
            layout,
            crowded,
            wires,
            lengths: (stale > 0).then(|| text!("replace-lengths-approximate")),
            bom: crate::part_editor::bom_changes(&q, &after),
        })
    }
}

/// The routed wires of every cabinet of `q` whose stored way no longer holds (doc 12 §8.5, as EW-LAY-011 reads it).
fn stale_ways(q: &ew_derive::Q) -> BTreeSet<Id<Connection>> {
    q.table::<LayoutSpace>()
        .iter()
        .flat_map(|(space, _)| cabinet_wires(q, space))
        .filter(|(r, kind)| {
            *kind == CabinetWire::Routed && matches!(route_status(q, &r.wire), RouteStatus::Stale { .. })
        })
        .map(|(r, _)| r.wire.id)
        .collect()
}

/// What a change from `before` to `after` does on the layout around the `devices`' placements: each other item of their
/// rails that moves, by how much, and each placement of theirs that leaves its rail; and whether other items move.
fn layout_changes(
    before: &ew_derive::Q,
    after: &ew_derive::Q,
    devices: &[ew_ids::Uuid],
) -> (Vec<crate::Text>, bool) {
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
            }
            Some(n) if !ours(p.device) && n.pose.t[0] != p.pose.t[0] => {
                moved.push((tag, i128::from(n.pose.t[0].0) - i128::from(p.pose.t[0].0)));
            }
            _ => {}
        }
    }
    let crowded = !moved.is_empty();
    if crowded {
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
