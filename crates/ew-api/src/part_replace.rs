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

/// What a device is drawn as before and after a change of its part ([`Session::drawn_change`]).
#[derive(Clone, PartialEq, Debug)]
pub struct DrawnChange {
    /// What its main function is drawn as now ("Circuit breaker 1-2").
    pub now: crate::Text,
    /// What its new part draws it as.
    pub then: crate::Text,
    /// Whether the pages draw it so after the change (its function follows the new part, doc 07 §5.11); else they still
    /// draw it as now, and the command's notice says why.
    pub anew: bool,
}

/// What a choice of another part changes ([`Session::replace_plan`]).
#[derive(Clone, Debug)]
pub struct ReplacePlan {
    /// The command the choice sends (`part.assign`, its `on_rail` as asked).
    pub command: AnyCommand,
    /// The values that differ now and then.
    pub values: Vec<ValueChange>,
    /// What the device is drawn as now and then, where it differs, read from the preview the command makes.
    pub drawn: Option<DrawnChange>,
    /// The other items of the devices' rails that move, each by how much along its rail (nm), in placement order.
    pub moves: Vec<(Id<Device>, i128)>,
    /// The devices whose placement leaves its rail or its face, in placement order.
    pub leaving: Vec<Id<Device>>,
    /// What happens on the layout, one sentence each, worded from [`ReplacePlan::moves`] and
    /// [`ReplacePlan::leaving`]: what moves by how much, what leaves its rail, a face's placement that keeps its corner.
    pub layout: Vec<crate::Text>,
    /// Whether making room moves other items on the rail: the dialog then offers to take the device off its rail
    /// instead.
    pub crowded: bool,
    /// The routed wires whose stored way no longer holds after the change, read from the preview the command makes.
    pub stale: Vec<Id<Connection>>,
    /// The wires whose size or colour the change gives another value, with the reason (the command's notices); then, where
    /// items move, how many wires' ways no longer hold until Route ([`ReplacePlan::stale`]), in the words of EW-LAY-011.
    pub wires: Vec<crate::Text>,
    /// Where ways no longer hold: that the wire metres of the lists are approximate until Route.
    pub lengths: Option<crate::Text>,
    /// The component parts list's rows that go, come and change, as the part card words them.
    pub bom: (Vec<crate::Text>, Vec<crate::Text>, Vec<crate::Text>),
}

impl Session {
    /// The device a placement places and the part copy it realises (its `part`, else the device's primary part,
    /// [`ew_derive::layout::primary_part`]): what Replace part… acts on where a placement is selected on a layout page
    /// (doc 07 §5.11). `None` for an ID that is no placement.
    pub fn placement_part(&self, placement: ew_ids::Uuid) -> Option<(ew_ids::Uuid, Option<ew_ids::Uuid>)> {
        let q = self.query();
        let p = q.table::<Placement>().get(Id::from_uuid(placement))?;
        let device = q.devices().get(p.device)?;
        let copy = (p.part.clone())
            .or_else(|| ew_derive::layout::primary_part(&q, device))
            .map(|r| r.copy.as_uuid());
        Some((p.device.as_uuid(), copy))
    }

    /// The part number of the held copy `copy`; `None` for a copy the project does not hold.
    pub fn held_part_number(&self, copy: ew_ids::Uuid) -> Option<String> {
        let q = self.query();
        let part = q.parts().get(Id::from_uuid(copy))?;
        Some(part.item.part_number.as_str().to_owned())
    }

    /// The copy among `device`'s part uses whose part number is `number`: the part of a parts list's row that lists the
    /// device (the Parts panel's row of the project window).
    pub fn device_copy_numbered(&self, device: ew_ids::Uuid, number: &str) -> Option<ew_ids::Uuid> {
        let q = self.query();
        let d = q.devices().get(Id::from_uuid(device))?;
        d.parts
            .iter()
            .map(|u| u.part.copy)
            .find(|c| {
                q.parts()
                    .get(*c)
                    .is_some_and(|p| p.item.part_number.as_str() == number)
            })
            .map(|c| c.as_uuid())
    }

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
        let drawn = self.drawn_change(&q, &after, first);
        let (moves, leaving, layout) = layout_changes(&q, &after, devices);
        let crowded = !moves.is_empty();
        let mut wires = preview.outcome().notices.clone();
        // The ways a move leaves stale, read from the same preview the command makes.
        let stale: Vec<Id<Connection>> = stale_ways(&after).difference(&stale_ways(&q)).copied().collect();
        if !stale.is_empty() {
            wires.push(crate::package::counted(key!("replace-ways-stale"), stale.len()));
        }
        Some(ReplacePlan {
            command,
            values,
            drawn,
            moves,
            leaving,
            layout,
            crowded,
            lengths: (!stale.is_empty()).then(|| text!("replace-lengths-approximate")),
            stale,
            wires,
            bom: crate::part_editor::bom_changes(&q, &after),
        })
    }

    /// What each of `devices` is drawn as before (`q`) and after the change `preview` makes (`after`), where it differs
    /// ([`Session::drawn_change`]), and the command's notices that say why one is still drawn as before.
    pub(crate) fn drawn_changes(
        &self,
        q: &ew_derive::Q,
        after: &ew_derive::Q,
        preview: &ew_commands::Preview,
        devices: &[Id<Device>],
    ) -> (Vec<(Id<Device>, DrawnChange)>, Vec<crate::Text>) {
        let drawn = (devices.iter())
            .filter_map(|d| self.drawn_change(q, after, *d).map(|c| (*d, c)))
            .collect();
        let kept = (preview.outcome().notices.iter())
            .filter(|n| n.key().starts_with("notice-part-drawing-kept"))
            .cloned()
            .collect();
        (drawn, kept)
    }

    /// What `device` is drawn as before (`q`) and after a change of its part (`after`), where it differs: its main
    /// function's definition in words, as the pages draw it after the change, else, where the pages still draw it as
    /// before, what its new part draws it as ([`Session::drawn_as`]); `None` where both draw it alike.
    pub(crate) fn drawn_change(
        &self,
        q: &ew_derive::Q,
        after: &ew_derive::Q,
        device: Id<Device>,
    ) -> Option<DrawnChange> {
        let main = |q: &ew_derive::Q| -> Option<(Id<ew_schema::FnDef>, crate::Text)> {
            let f = (q.idx().functions_of_device(device))
                .filter_map(|f| q.functions().get(f))
                .find(|f| f.role == ew_schema::FnRole::Main)?;
            let def = q.table::<ew_schema::LibCopy<ew_schema::FnDef>>().get(f.def)?;
            let cps: Vec<String> = (q.get::<ew_derive::FunctionCps>(f.id).iter())
                .map(|c| c.designation.to_string())
                .collect();
            let words = crate::output::navigators::kind_text(&def.item, &cps).or_else(|| {
                def.item
                    .meta
                    .key
                    .as_ref()
                    .map(|k| crate::Text::bare(k.as_str().to_owned()))
            })?;
            Some((f.def, words))
        };
        let (was, now) = main(q)?;
        let (is, then) = main(after)?;
        if was != is {
            return Some(DrawnChange {
                now,
                then,
                anew: true,
            });
        }
        let part = ew_derive::main_part(after, device)?;
        let then = self.drawn_as(after, &part.item)?;
        (then != now).then_some(DrawnChange {
            now,
            then,
            anew: false,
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

/// The other items that move with how far, the devices that leave their place, and those in words.
type LayoutChanges = (Vec<(Id<Device>, i128)>, Vec<Id<Device>>, Vec<crate::Text>);

/// What a change from `before` to `after` does on the layout around the `devices`' placements: each other item of their
/// rails that moves, by how much; each device of theirs whose placement leaves its rail or its face; and those in
/// words, with a placement on a face itself (a door, a side) that keeps its place said by the face.
fn layout_changes(before: &ew_derive::Q, after: &ew_derive::Q, devices: &[ew_ids::Uuid]) -> LayoutChanges {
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
    let mut moved: Vec<(Id<Device>, i128)> = Vec::new();
    let mut leaving: Vec<Id<Device>> = Vec::new();
    // A placement of theirs on a face itself: it keeps its corner, said by the face a person looks at.
    for (id, p) in was.iter().filter(|(_, p)| ours(p.device)) {
        if let CarrierRef::Surface(face) = p.carrier {
            let tag = ew_derive::short_tag(before, p.device);
            if now.get(id).is_some() {
                out.push(text!(
                    "replace-keeps-face",
                    tag,
                    ew_derive::text::surface_words(before, face)
                ));
            } else {
                leaving.push(p.device);
                out.push(text!(
                    "replace-leaves-face",
                    tag,
                    ew_derive::text::surface_words(before, face)
                ));
            }
        }
    }
    for (id, p) in was.iter() {
        let CarrierRef::Carrier(c) = p.carrier else {
            continue;
        };
        if !rails.contains(&c) {
            continue;
        }
        match now.get(id) {
            None if ours(p.device) => {
                leaving.push(p.device);
                out.push(text!(
                    "replace-leaves-rail",
                    ew_derive::short_tag(before, p.device)
                ));
            }
            Some(n) if !ours(p.device) && n.pose.t[0] != p.pose.t[0] => {
                moved.push((p.device, i128::from(n.pose.t[0].0) - i128::from(p.pose.t[0].0)));
            }
            _ => {}
        }
    }
    if !moved.is_empty() {
        let by = moved.iter().map(|(_, b)| b.abs()).max().unwrap_or(0);
        let tags: Vec<String> = moved
            .iter()
            .map(|(d, _)| ew_derive::short_tag(before, *d))
            .collect();
        out.push(text!(
            "replace-moves",
            tags.join(", "),
            ew_derive::text::mm_with_unit(by, false)
        ));
    }
    if out.is_empty() {
        out.push(text!("replace-layout-same"));
    }
    (moved, leaving, out)
}
