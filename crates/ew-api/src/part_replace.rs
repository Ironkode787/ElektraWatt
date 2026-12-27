// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Another part for a device (doc 07 §5.11, doc 12 §3.5): what a choice of the part dialog would change, planned on a
//! throwaway engine as [`Session::update_from_library`] is, so that the dialog shows it beside the list before anything
//! is chosen: the values that differ now and then, what moves on the layout or leaves it, the wires whose size or colour
//! follows another value (the command's own notices, with their reason), the wires whose ways no longer hold where
//! items move, and the parts list's lines.

use std::collections::BTreeSet;

use ew_commands::commands::{AssignPart, OnRail};
use ew_commands::normalise::LEVEL_NOTICE;
use ew_derive::layout::{
    CabinetWire, PinSpots, Quarter, RailOccupancy, RouteStatus, cabinet_wires, route_status,
};
use ew_ids::Id;
use ew_schema::{CarrierRef, Connection, Device, Enclosure, Kind, LayoutSpace, MountingSurface, Placement};

use ew_commands::commands::{AssignModeParam, TakeOff};
use ew_schema::{PartRef, PartUse};
use std::collections::BTreeMap;

use crate::part_offers::{PartPick, PartTarget};
use crate::{AnyCommand, Session};

/// A device's part use named whole: its part copy and its added-part number (none: the device's own use).
pub type PartUseKey = (ew_ids::Uuid, Option<u16>);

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
    /// The symbol its main function is drawn with now, by its name ("Miniature circuit breaker, 1 pole").
    pub now: crate::Text,
    /// The symbol its new part draws it with, by its name.
    pub then: crate::Text,
    /// Whether the pages draw it so after the change (its function follows the new part, doc 07 §5.11); else they still
    /// draw it as now, and the command's notice says why.
    pub anew: bool,
    /// Whether the pages keep the drawing an import brought (doc 07 §3.3.1).
    pub keeps: bool,
    /// Where that drawing's points are printed under other names than the file's: the names the lists print, then the
    /// file's, each as a sentence lists them.
    pub numbers: Option<(crate::TextArg, crate::TextArg)>,
}

/// The keys of `part.assign`'s notices that say why the rail cannot make room for a wider part (its end, a locked item).
const RAIL_NOTICE: &str = "notice-part-rail-";

/// What a change does to terminals' levels, which follow their parts (normaliser `terminal_levels`): its notices that
/// say which levels a terminal gains with their numbers, or which go. The one reading every preview of a part change
/// says it by: Replace's What follows and the question before Save and Update; the table's card shows the notices
/// themselves.
pub(crate) fn level_notices(notices: &[crate::Text]) -> impl Iterator<Item = crate::Text> + '_ {
    (notices.iter())
        .filter(|n| n.key().starts_with(LEVEL_NOTICE))
        .cloned()
}

/// The keys of `part.assign`'s notices of a part added to a device: that it is the device's now, and how its pins are
/// named (one pin or several).
const ADD_NOTICES: [&str; 3] = [
    "notice-part-added",
    "notice-pins-named-one",
    "notice-pins-named-many",
];

/// What a choice of another part changes ([`Session::replace_plan`]).
#[derive(Clone, Debug)]
pub struct ReplacePlan {
    /// The command the choice sends (`part.assign`, its `on_rail` as asked).
    pub command: AnyCommand,
    /// The values that differ now and then.
    pub values: Vec<ValueChange>,
    /// What the device is drawn as now and then, where it differs, read from the preview the command makes.
    pub drawn: Option<DrawnChange>,
    /// The items of the devices' rails whose place on their rail changes, each by how far along it (nm), in placement
    /// order ([`moved_along`] says what a place is). A replaced device is among them only where it is pushed; one that
    /// grows where it stands is not.
    pub moves: Vec<(Id<Device>, i128)>,
    /// The devices whose own placement leaves its rail or its face, in placement order.
    pub leaving: Vec<Id<Device>>,
    /// Every placement of the devices the change takes away, each with whether it stood for an added part taken off
    /// (`true`: the device keeps its own place) or for the device's own place.
    pub gone: Vec<(Id<Placement>, bool)>,
    /// What happens on the layout, one sentence each, worded from [`ReplacePlan::moves`] and
    /// [`ReplacePlan::leaving`]: what moves by how much, what leaves its rail, a face's placement that keeps its corner;
    /// where none of those, whose pins stand elsewhere on them, else that nothing moves; for a cabinet each of its sizes
    /// that changes ([`crate::output::EnclosurePartPlan::size_lines`]).
    pub layout: Vec<crate::Text>,
    /// Where the rail cannot make room, by how much the part is wider and why, one sentence per device: what the rail
    /// has free after it, or the locked item in the way (the command's own notice); then each overlap and each thing
    /// past its rail's end that the layout check reports after the change and not before ([`layout_faults`]: also
    /// where nothing is pushed, a device turned on its rail that grows over its neighbour, a strip that grows past its
    /// rail's end). Faults the layout check then reports (EW-LAY-010, EW-LAY-006), so the dialog marks them.
    pub rail: Vec<crate::Text>,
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
    /// The added parts of the devices that the change does not replace, one row per part with its Take off box
    /// ([`AddedRow`]), in device order.
    pub added: Vec<AddedRow>,
    /// Every kind of thing the change does, each with its count, as the list the dialog keeps in view beside the button
    /// that applies it: the change itself ("-190K1 gets RLY-24"), then a clause a line ("1 added part is removed", "3
    /// items move on the layout", "2 wires change size or colour"), made from the lines of the members above
    /// ([`lead_counts`]), so that no section says something the lead is silent about.
    pub lead: Vec<LeadClause>,
}

/// What a clause of the lead speaks for (doc 07 §5.11): one kind of line of one section of what follows, in the card's
/// order: the part's own change, Added parts, On the layout, Wires, Lists.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum LeadKind {
    /// The devices that get the part.
    Gives,
    /// The values that differ now and then.
    Values,
    /// The line that says the device is drawn anew, or still as before.
    Drawn,
    /// The added parts Apply takes off.
    TakenOff,
    /// The added parts that stay.
    Stays,
    /// The things that move along their rails, as the line names them.
    Moves,
    /// The placements that leave their rail or their face, a line each.
    Leaves,
    /// The terminals whose levels follow the part, a line each.
    Levels,
    /// The devices whose pins stand elsewhere on them.
    Pins,
    /// The sizes of a cabinet that change, its own and its surfaces', a line each.
    Sizes,
    /// The marked lines of where the rail cannot make room, an overlap, a thing past its rail's end.
    Faults,
    /// The wires that take another size or colour, as the lines name them.
    Restyled,
    /// The wires whose way no longer holds until Route.
    Ways,
    /// The command's other lines under Wires.
    Notes,
    /// The parts list's lines that go, come or change.
    Rows,
    /// The line that says the wire metres are approximate until Route.
    Lengths,
}

/// A clause of the lead ([`ReplacePlan::lead`]): its kind, how many things its section's lines name, whether those
/// lines carry the warning mark, which the lead then carries too, and its words.
#[derive(Clone, Debug)]
pub struct LeadClause {
    /// What it speaks for.
    pub kind: LeadKind,
    /// How many things the lines of its kind name.
    pub count: usize,
    /// Whether the section marks those lines as a warning.
    pub marked: bool,
    /// The clause in words, a line of its own, the count first.
    pub words: crate::Text,
}

/// What tells the rows of the added parts apart ([`AddedRow`]): the added part's copy, and the part replaced that names
/// it under Goes with it (each device by its own), `None` for the devices whose part replaced does not name it.
pub type AddedKey = (ew_ids::Uuid, Option<ew_ids::Uuid>);

/// An added part of the devices whose part is replaced (doc 07 §5.11): a row of the preview with its Take off box. An
/// added part belongs to its device, not to its part, so it stays unless the person takes it off; the box starts
/// ticked only where the replaced part names it under Goes with it and the new part does not. A device where a
/// function of it is drawn or wired keeps it whatever the box says.
#[derive(Clone, Debug)]
pub struct AddedRow {
    /// The row's key ([`AddedKey`]), which the choices of [`Session::replace_plan`] name.
    pub key: AddedKey,
    /// Its part number as the lists print it.
    pub number: String,
    /// Whether its box is ticked: as the person chose, else as it starts.
    pub off: bool,
    /// Whether the box can be ticked: a device has it that can lose it.
    pub can: bool,
    /// Each device that has it, with its added-part number.
    pub uses: Vec<(ew_ids::Uuid, u16)>,
    /// Those the change takes off (`part.assign`'s `take_off`): every use while the box is ticked, but those held.
    pub taken: Vec<(ew_ids::Uuid, u16)>,
    /// What Apply does with it ("AUX-11 stays on -400K1."; "AUX-11 is taken off with its NO contact 23-24, which is not
    /// drawn."; "AUX-11 on 3 devices: 2 of 3 taken off.").
    pub line: crate::Text,
    /// Why it stands as it does: whether the new part names it under Goes with it, and the old one.
    pub why: Option<crate::Text>,
    /// Why a device keeps it whatever the box says, the first device's reason ("-401K1's NO contact 23-24 is drawn at
    /// 105-C3. Delete that symbol first."), then how many more.
    pub held: Vec<crate::Text>,
}

/// What a command does on the layout around some devices or strips ([`Session::layout_plan`]): the one answer of
/// Replace's dialog ([`ReplacePlan`]) for a command that is no part choice of a device, such as a strip edit that makes
/// the strip longer or shorter (an accessory added, taken off or given another part, a terminal inserted).
#[derive(Clone, Debug)]
pub struct LayoutPlan {
    /// As [`ReplacePlan::moves`].
    pub moves: Vec<(Id<Device>, i128)>,
    /// As [`ReplacePlan::leaving`].
    pub leaving: Vec<Id<Device>>,
    /// As [`ReplacePlan::layout`].
    pub layout: Vec<crate::Text>,
    /// As [`ReplacePlan::rail`].
    pub rail: Vec<crate::Text>,
    /// As [`ReplacePlan::stale`].
    pub stale: Vec<Id<Connection>>,
    /// As [`ReplacePlan::bom`]: an accessory's or an end bracket's other part is a line of the parts list.
    pub bom: (Vec<crate::Text>, Vec<crate::Text>, Vec<crate::Text>),
}

impl LayoutPlan {
    /// What it does, one sentence each, for a step that has no card to say it before: what moves or leaves its place,
    /// each overlap and thing past its rail's end, and how many ways no longer hold; nothing where nothing follows (no
    /// "Nothing on the layout moves").
    pub fn sentences(&self) -> Vec<crate::Text> {
        (self.layout.iter())
            .filter(|t| t.key() != "replace-layout-same")
            .chain(&self.rail)
            .cloned()
            .chain(self.ways())
            .collect()
    }

    /// That the wire metres of the lists are approximate until Route, where ways no longer hold ([`ReplacePlan::lengths`]).
    pub fn lengths(&self) -> Option<crate::Text> {
        (!self.stale.is_empty()).then(|| text!("replace-lengths-approximate"))
    }

    /// How many wires' ways no longer hold until Route, in the words of EW-LAY-011, as Replace says it among the wires;
    /// `None` where every way holds.
    pub fn ways(&self) -> Option<crate::Text> {
        (!self.stale.is_empty())
            .then(|| crate::package::counted(key!("replace-ways-stale"), self.stale.len()))
    }
}

/// What adding a part to devices does ([`Session::add_plan`]), read from the preview `part.assign` mode `append`
/// makes: the right side of Add part… (doc 07 §5.11).
#[derive(Clone, Debug)]
pub struct AddPlan {
    /// The part number of the first device's own part, which it keeps; `None` for a device without one.
    pub own: Option<String>,
    /// The added part's number.
    pub number: String,
    /// The kinds of the added part's functions that wait to be placed on the first device (`NO contact`).
    pub waiting: Vec<crate::Text>,
    /// How the new pins are named where their names are taken (the command's notice).
    pub notices: Vec<crate::Text>,
}

impl Session {
    /// What adding `pick` to `devices` would do ([`AddPlan`]); `None` where the command refuses it or the devices are
    /// none.
    pub fn add_plan(&self, devices: &[ew_ids::Uuid], pick: &PartPick) -> Option<AddPlan> {
        let first: Id<Device> = Id::from_uuid(*devices.first()?);
        let target = PartTarget::Devices {
            devices: devices.to_vec(),
            mode: crate::AssignMode::Append,
        };
        let command = self.part_pick_command(&target, pick).ok()?;
        let mut engine = ew_commands::Engine::new(
            self.world().model.clone(),
            ew_commands::EngineOptions {
                prevent: Some(Box::new(crate::ShippedPrevent)),
                ..ew_commands::EngineOptions::default()
            },
        );
        let preview = engine.preview(&command).ok()?;
        let q = self.query();
        let after = self.query_over(preview.candidate());
        let device = q.devices().get(first)?;
        let own = (device.own_part())
            .and_then(|u| ew_derive::printed_part(&q, &u.part))
            .map(|c| c.item.part_number.as_str().to_owned());
        let before: BTreeSet<u16> = device.parts.iter().filter_map(|u| u.added).collect();
        let new_use = (after.devices().get(first)?.parts.iter())
            .find(|u| u.added.is_some_and(|n| !before.contains(&n)))?;
        let number = ew_derive::printed_part(&after, &new_use.part)?
            .item
            .part_number
            .as_str()
            .to_owned();
        let mut made: Vec<Id<ew_schema::Function>> = (after.idx().functions_of_device(first))
            .filter(|f| {
                after
                    .functions()
                    .get(*f)
                    .is_some_and(|x| x.added == new_use.added)
            })
            .collect();
        made.sort();
        let waiting = (made.iter())
            .filter_map(|f| after.functions().get(*f))
            .map(|f| {
                crate::output::navigators::function_kind_short(&after, f)
                    .unwrap_or_else(|| crate::output::navigators::function_kind_text(&after, f))
            })
            .collect();
        let notices = (preview.outcome().notices.iter())
            .filter(|n| ADD_NOTICES[1..].contains(&n.key()))
            .cloned()
            .collect();
        Some(AddPlan {
            own,
            number,
            waiting,
            notices,
        })
    }

    /// The added-part numbers of `device`'s part uses (`PartUse.added`), in their order; empty for a missing device.
    pub fn added_numbers(&self, device: ew_ids::Uuid) -> Vec<u16> {
        let q = self.query();
        q.devices()
            .get(Id::from_uuid(device))
            .map(|d| d.parts.iter().filter_map(|u| u.added).collect())
            .unwrap_or_default()
    }

    /// The added part a function belongs to (`Function.added`); `None` for a function of its device's own parts or a
    /// missing function.
    pub fn function_added(&self, function: ew_ids::Uuid) -> Option<u16> {
        self.query().functions().get(Id::from_uuid(function))?.added
    }

    /// The added part use the function belongs to (an auxiliary block's contact), as its index in `Device.parts` and its
    /// part copy; `None` for a function of its device's own parts, one whose number no use carries, or a missing
    /// function.
    pub fn added_use_of(&self, function: ew_ids::Uuid) -> Option<(usize, ew_ids::Uuid)> {
        let q = self.query();
        let f = q.functions().get(Id::from_uuid(function))?;
        let n = f.added?;
        let d = q.devices().get(f.device?)?;
        let i = d.parts.iter().position(|u| u.added == Some(n))?;
        Some((i, d.parts[i].part.copy.as_uuid()))
    }

    /// The device a placement places and the part use it stands for ([`PartUseKey`])
    /// ([`ew_derive::layout::realisation`]; none for the device's own place without a part): what Replace part… acts on
    /// where a placement is selected on a layout page (doc 07 §5.11). `None` for an ID that is no placement.
    pub fn placement_part(&self, placement: ew_ids::Uuid) -> Option<(ew_ids::Uuid, Option<PartUseKey>)> {
        let q = self.query();
        let p = q.table::<Placement>().get(Id::from_uuid(placement))?;
        let device = q.devices().get(p.device)?;
        let stands = ew_derive::layout::realisation(&q, device, p);
        let used = (stands.part).map(|r| (r.copy.as_uuid(), stands.added));
        Some((p.device.as_uuid(), used))
    }

    /// The part number of the held copy `copy`; `None` for a copy the project does not hold.
    pub fn held_part_number(&self, copy: ew_ids::Uuid) -> Option<String> {
        let q = self.query();
        let part = q.parts().get(Id::from_uuid(copy))?;
        Some(part.item.part_number.as_str().to_owned())
    }

    /// The kind word of the held copy `copy` (`end_bracket`, `accessory`), as the part dialog's kind filter takes it;
    /// `None` for a copy the project does not hold.
    pub fn held_part_kind(&self, copy: ew_ids::Uuid) -> Option<String> {
        let q = self.query();
        let part = q.parts().get(Id::from_uuid(copy))?;
        Some(crate::part_offers::kind_word(&part.item.kind))
    }

    /// The copy among `device`'s part uses that prints the part number `number` ([`ew_derive::printed_part`]): the part
    /// of a parts list's row that lists the device (the Parts panel's row of the project window).
    pub fn device_copy_numbered(&self, device: ew_ids::Uuid, number: &str) -> Option<ew_ids::Uuid> {
        let q = self.query();
        let d = q.devices().get(Id::from_uuid(device))?;
        d.parts
            .iter()
            .find(|u| {
                ew_derive::printed_part(&q, &u.part).is_some_and(|p| p.item.part_number.as_str() == number)
            })
            .map(|u| u.part.copy.as_uuid())
    }

    /// Builds the command and added-part rows for [`Session::replace_plan`] and [`Session::replace_refusal`].
    fn replace_command(
        &self,
        target: &PartTarget,
        pick: &PartPick,
        unplace: bool,
        chosen: &BTreeMap<AddedKey, bool>,
    ) -> Option<(
        Option<crate::output::EnclosurePartPlan>,
        AnyCommand,
        Vec<AddedRow>,
    )> {
        let PartTarget::Devices { devices, mode } = target else {
            return None;
        };
        // A cabinet for an enclosure's device: what Replace then does is `layout.enclosure.set_part`, whose own plan
        // says which sizes change. A cabinet that is refused is planned as any part.
        let cabinet = match devices.as_slice() {
            [one] if !matches!(mode, crate::AssignMode::Append) => {
                self.enclosure_part_plan(*one, pick).and_then(Result::ok)
            }
            _ => None,
        };
        let mut command = match &cabinet {
            Some(c) => c.command.clone(),
            None => self.part_pick_command(target, pick).ok()?,
        };
        let q = self.query();
        // A command that cannot be written with `unplace` or with the added parts it takes off cannot be planned.
        let mut added = Vec::new();
        if let Ok(Some(assign)) = command.parse::<AssignPart>() {
            added = self.added_rows(&q, &assign, pick, chosen);
            command = AnyCommand::of(&AssignPart {
                on_rail: if unplace { OnRail::Unplace } else { assign.on_rail },
                take_off: (added.iter())
                    .flat_map(|r| &r.taken)
                    .map(|(device, added)| TakeOff {
                        device: Id::from_uuid(*device),
                        added: *added,
                    })
                    .collect(),
                ..assign
            })
            .ok()?;
        }
        Some((cabinet, command, added))
    }

    /// What choosing `pick` for `target` (devices whose part is replaced) would change, with `unplace` taking the
    /// devices off their rails rather than pushing (`part.assign`'s `on_rail`), and the added parts of the devices taken
    /// off or left as `chosen` says, by their copy (`true` taken off), else as their box starts ([`AddedRow`]); `None`
    /// where it cannot be planned (another target, a choice the command refuses).
    pub fn replace_plan(
        &self,
        target: &PartTarget,
        pick: &PartPick,
        unplace: bool,
        chosen: &BTreeMap<AddedKey, bool>,
    ) -> Option<ReplacePlan> {
        let PartTarget::Devices { devices, mode } = target else {
            return None;
        };
        let (cabinet, command, added) = self.replace_command(target, pick, unplace, chosen)?;
        let q = self.query();
        let preview = self.preview_aside(&command).ok()?;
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
        let notices = &preview.outcome().notices;
        let (moves, leaving, layout, rail) = layout_changes(&q, &after, devices, notices);
        // Taking the device off its rail instead is the choice of a device placed itself: a terminal has no placement
        // of its own, its strip grows and pushes whatever the choice.
        let own_placed = (q.table::<Placement>().iter()).any(|(_, p)| devices.contains(&p.device.as_uuid()));
        let crowded = own_placed && moves.iter().any(|(d, _)| !devices.contains(&d.as_uuid()));
        // The command's other notices are said among the wires. A part added and, where the choice adds one, the names
        // its pins take are said by the add plan ([`Session::add_plan`]), not among them; a placement that goes with an
        // added part by its line on the layout.
        let adds = matches!(mode, crate::AssignMode::Append);
        let by_add_plan = &ADD_NOTICES[..if adds { ADD_NOTICES.len() } else { 1 }];
        let mut wires: Vec<crate::Text> = (notices.iter())
            .filter(|n| !by_add_plan.contains(&n.key()) && !n.key().starts_with(RAIL_NOTICE))
            .filter(|n| n.key() != "notice-part-unplaced")
            .filter(|n| !n.key().starts_with(LEVEL_NOTICE))
            .cloned()
            .collect();
        // A terminal's levels that follow its part are said first among what follows.
        let mut layout: Vec<crate::Text> = level_notices(notices).chain(layout).collect();
        // A cabinet's sizes that change, in the lines of its card, never beside "Nothing on the layout moves".
        let sizes = cabinet.map(|c| c.size_lines()).unwrap_or_default();
        if !sizes.is_empty() {
            layout.retain(|t| t.key() != "replace-layout-same");
            layout.extend(sizes);
        }
        // The ways a move leaves stale, read from the same preview the command makes.
        let stale: Vec<Id<Connection>> = stale_ways(&after).difference(&stale_ways(&q)).copied().collect();
        if !stale.is_empty() {
            wires.push(crate::package::counted(key!("replace-ways-stale"), stale.len()));
        }
        let gone = gone_placements(&q, &after, devices);
        let bom = crate::part_editor::bom_changes(&q, &after);
        let mut plan = ReplacePlan {
            command,
            values,
            drawn,
            moves,
            leaving,
            gone,
            layout,
            rail,
            crowded,
            lengths: (!stale.is_empty()).then(|| text!("replace-lengths-approximate")),
            stale,
            wires,
            bom,
            added,
            lead: Vec::new(),
        };
        // The lead, made from the lines of the sections above.
        let part = (self.offer_part(pick)).map(|p| p.part_number.as_str().to_owned());
        let tag = (devices.len() == 1).then(|| ew_derive::short_tag(&q, first));
        plan.lead = lead_words(&plan, devices.len(), tag, part.unwrap_or_default());
        Some(plan)
    }

    /// Why choosing `pick` for `target` is refused by the command (`part.assign` or a normaliser such as a missing
    /// wired pin on a box in a mixed selection), in words; `None` when the command previews cleanly or cannot be built.
    pub fn replace_refusal(
        &self,
        target: &PartTarget,
        pick: &PartPick,
        unplace: bool,
        chosen: &BTreeMap<AddedKey, bool>,
    ) -> Option<crate::Text> {
        let (_, command, _) = self.replace_command(target, pick, unplace, chosen)?;
        match self.preview_aside(&command) {
            Err(ew_commands::CmdError::Rejected { text, .. }) => Some(*text),
            Err(ew_commands::CmdError::InvalidParams { text, .. }) => Some(*text),
            _ => None,
        }
    }

    /// What `command` would do on the layout around `devices` (a strip's ID for a strip edit), planned on a throwaway
    /// engine as [`Session::replace_plan`] is and read by the same function ([`layout_changes`] with its
    /// [`layout_faults`]); `None` where the command is refused.
    pub fn layout_plan(&self, command: &AnyCommand, devices: &[ew_ids::Uuid]) -> Option<LayoutPlan> {
        let q = self.query();
        let preview = self.preview_aside(command).ok()?;
        let after = self.query_over(preview.candidate());
        let (moves, leaving, layout, rail) = layout_changes(&q, &after, devices, &preview.outcome().notices);
        let stale = stale_ways(&after).difference(&stale_ways(&q)).copied().collect();
        Some(LayoutPlan {
            moves,
            leaving,
            layout,
            rail,
            stale,
            bom: crate::part_editor::bom_changes(&q, &after),
        })
    }

    /// Whether choosing `pick`, the part in use, for `target` again changes anything: the command Replace would commit,
    /// previewed. A cabinet apart from its part takes its sizes again, and a cable that lacks a core of its part takes it.
    pub fn choosing_again_changes(&self, target: &PartTarget, pick: &PartPick) -> bool {
        (self.replace_command(target, pick, false, &BTreeMap::new()))
            .and_then(|(_, command, _)| self.preview_aside(&command).ok())
            // A function told which piece of its part it is, and nothing else, changes nothing a person sees (nor does
            // the open revision normaliser #18 adds for that alone on a released project).
            .is_some_and(|p| {
                (p.diff().changes.iter()).any(|c| c.key.0 != Kind::Revision && c.fields != ["template_entry"])
            })
    }

    /// The preview of `command` on a throwaway engine over the project as it stands, with the shipped prevent rules: what
    /// the plans read, nothing committed.
    fn preview_aside(&self, command: &AnyCommand) -> Result<ew_commands::Preview, ew_commands::CmdError> {
        let mut engine = ew_commands::Engine::new(
            self.world().model.clone(),
            ew_commands::EngineOptions {
                prevent: Some(Box::new(crate::ShippedPrevent)),
                ..ew_commands::EngineOptions::default()
            },
        );
        engine.preview(command)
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

    /// What `device` is drawn as before (`q`) and after a change of its part (`after`), where it differs: the symbol its
    /// main function is drawn with, by its name as Parts shows it ([`crate::part_pieces::symbol_words`]), as the pages
    /// draw it after the change, else, where the pages still draw it as before, the symbol its new part is drawn with and
    /// its old one was not ([`Session::drawn_with`]); `None` where both draw it alike, and for a valve terminal drawn as its positions,
    /// which its box draws whichever terminal part it uses (doc 11 §3.2). A function no named symbol draws is named by
    /// its definition in words. A drawing an import brought stays on the pages, whatever part the device gets (§3.3.1): the
    /// change then says so, and which numbers in it the part prints otherwise ([`ew_derive::imported_numbers`]).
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
            let symbol = (q.idx().reps_of_function(f.id))
                .filter_map(|r| q.reps().get(r))
                .find_map(|r| q.symbols().get(r.symbol))
                .filter(|s| !s.item.name.is_empty())
                .map(|s| crate::part_pieces::symbol_words(&s.item.name));
            let words = match symbol {
                Some(words) => words,
                // A symbol's name is optional in the format (an older project's symbol of one's own, an import's
                // without one): such a function is named by its definition in words, else its key.
                None => {
                    let def = q.table::<ew_schema::LibCopy<ew_schema::FnDef>>().get(f.def)?;
                    let cps: Vec<String> = (q.get::<ew_derive::FunctionCps>(f.id).iter())
                        .map(|c| c.designation.to_string())
                        .collect();
                    crate::output::navigators::kind_text(&def.item, &cps).or_else(|| {
                        def.item
                            .meta
                            .key
                            .as_ref()
                            .map(|k| crate::Text::bare(k.as_str().to_owned()))
                    })?
                }
            };
            Some((f.def, words))
        };
        let (was, now) = main(q)?;
        let (is, then) = main(after)?;
        let main_rep = |q: &ew_derive::Q| {
            let f = (*q.get::<ew_derive::MainFunction>(device))?;
            q.idx().reps_of_function(f).find_map(|r| q.reps().get(r).cloned())
        };
        let (rep, still) = (main_rep(q), main_rep(after));
        let stays = |r: &std::sync::Arc<ew_schema::Representation>| {
            still.as_ref().is_some_and(|s| s.symbol == r.symbol)
        };
        let numbers = ew_derive::imported_numbers(after, device);
        let new_part = was != is
            && rep
                .as_ref()
                .is_some_and(|r| stays(r) && ew_derive::keeps_imported_drawing(after, r));
        if new_part || !numbers.is_empty() && numbers != ew_derive::imported_numbers(q, device) {
            return Some(DrawnChange {
                now,
                then,
                anew: false,
                keeps: true,
                numbers: (!numbers.is_empty()).then(|| {
                    (
                        ew_derive::names_and(numbers.iter().map(|n| n.printed.as_str())),
                        ew_derive::names_and(numbers.iter().map(|n| n.drawn.as_str())),
                    )
                }),
            });
        }
        if was != is && !rep.as_ref().is_some_and(stays) {
            return Some(DrawnChange {
                now,
                then,
                anew: true,
                keeps: false,
                numbers: None,
            });
        }
        if !ew_derive::terminal_parts(after, device).is_empty() {
            return None;
        }
        let part = ew_derive::main_part(after, device)?;
        let then = self.drawn_with(after, &part.item)?;
        // The part was drawn so before as well (of a valve only the coil is placed): nothing to place again.
        let before = ew_derive::main_part(q, device).and_then(|p| self.drawn_with(q, &p.item));
        (then != now && before.as_ref() != Some(&then)).then_some(DrawnChange {
            now,
            then,
            anew: false,
            keeps: false,
            numbers: None,
        })
    }

    /// The symbol part `p` is drawn with, by its name ([`crate::part_pieces::symbol_words`]): the one that draws its main
    /// entry on no page in particular ([`ew_derive::placed_symbol`]); where that has no name (the format leaves it
    /// optional) or there is none, the part by its function in words ([`Session::drawn_as`]).
    fn drawn_with(&self, q: &ew_derive::Q, p: &ew_schema::Part) -> Option<crate::Text> {
        let entry = (p.function_template.iter())
            .find(|t| t.main)
            .or(p.function_template.first())?;
        let def: Id<ew_schema::FnDef> =
            ew_ids::v5::lib_copy_id(entry.fndef.library.as_uuid(), entry.fndef.item.as_uuid());
        let symbols = self.symbols_at_hand(q);
        let kinds = Some(&ew_schema::RepType::PIECE[..]);
        ew_derive::placed_symbol(Some(entry), def, kinds, None, symbols.iter().map(AsRef::as_ref))
            .map(|s| s.item.name.clone())
            .or_else(|| crate::output::starter_function_name(def))
            .filter(|n| !n.is_empty())
            .map(|n| crate::part_pieces::symbol_words(&n))
            .or_else(|| self.drawn_as(q, p))
    }

    /// The rows of the added parts that `assign` (a replacement) leaves on its devices ([`AddedRow`]), one per added
    /// part's copy, in device order: each ticked as `chosen` says, else where the part it replaces on the device names
    /// it under Goes with it and the new part (`pick`) does not; a device that holds it by a drawn or wired function
    /// ([`ew_commands::commands::holding`], the reading `take_off` refuses by) keeps it. None for another mode.
    fn added_rows(
        &self,
        q: &ew_derive::Q,
        assign: &AssignPart,
        pick: &PartPick,
        chosen: &BTreeMap<AddedKey, bool>,
    ) -> Vec<AddedRow> {
        let everywhere = assign.mode == AssignModeParam::ReplaceEverywhere;
        if assign.mode != AssignModeParam::Replace && !everywhere {
            return Vec::new();
        }
        // The uses the step replaces (`part.assign`'s own reading): of `from` with its number, every use of it in
        // `replace_everywhere`, else the device's own use.
        let replaced = |u: &PartUse| match assign.from {
            Some(from) => u.part.copy == from && (everywhere || u.added == assign.added),
            None => u.added.is_none(),
        };
        let new = self.offer_part(pick);
        let names = |p: Option<&ew_schema::Part>, copy: Id<ew_schema::Part>| {
            p.is_some_and(|p| {
                (p.accessories.iter())
                    .any(|a| ew_ids::v5::lib_copy_id(a.part.library.as_uuid(), a.part.item.as_uuid()) == copy)
            })
        };
        // The rows: an added part's uses for which the same is true, each device by its own part replaced: the same
        // copy, and named under Goes with it by the same old part or by none ([`AddedKey`]). The first use's part (its
        // number as printed), the part replaced that names it, every use.
        type Group = (PartRef, Option<Id<ew_schema::Part>>, Vec<(Id<Device>, u16)>);
        let mut groups: Vec<Group> = Vec::new();
        for d in &assign.devices {
            let Some(dev) = q.devices().get(*d) else {
                continue;
            };
            let old = dev.parts.iter().find(|u| replaced(u)).map(|u| u.part.copy);
            let old_part = old.and_then(|o| q.parts().get(o)).map(|c| c.item.clone());
            for u in dev.parts.iter().filter(|u| !replaced(u)) {
                let Some(n) = u.added else {
                    continue;
                };
                let named_by = old.filter(|_| names(old_part.as_ref(), u.part.copy));
                match groups
                    .iter_mut()
                    .find(|(r, by, _)| r.copy == u.part.copy && *by == named_by)
                {
                    Some((.., uses)) => uses.push((*d, n)),
                    None => groups.push((u.part.clone(), named_by, vec![(*d, n)])),
                }
            }
        }
        let model = &self.world().model;
        let number_of =
            |p: Option<&ew_schema::Part>| p.map(|p| p.part_number.as_str().to_owned()).unwrap_or_default();
        let new_number = number_of(new.as_ref());
        // A function of the added part in words: its kind and its pins ("NO contact 23-24").
        let function_words = |f: Id<ew_schema::Function>| -> Option<crate::Text> {
            let func = q.functions().get(f)?;
            let kind = crate::output::navigators::function_kind_short(q, func)
                .unwrap_or_else(|| crate::output::navigators::function_kind_text(q, func));
            let pins: Vec<String> = (q.get::<ew_derive::FunctionCps>(f).iter())
                .map(|c| c.designation.to_string())
                .collect();
            Some(text!("replace-added-function", kind, pins.join("-")))
        };
        let list = |items: Vec<crate::Text>| {
            crate::TextArg::List(ew_l10n::List::new(
                items.into_iter().map(crate::TextArg::Text).collect(),
                ew_derive::text!("part-fields-between"),
                ew_derive::text!("part-fields-and"),
            ))
        };
        let mut rows = Vec::new();
        for (part, named_by, uses) in groups {
            let copy = part.copy;
            let key: AddedKey = (copy.as_uuid(), named_by.map(|o| o.as_uuid()));
            let number = ew_derive::printed_number(q, &part);
            let old_part = named_by.and_then(|o| q.parts().get(o)).map(|c| c.item.clone());
            let (was_named, is_named) = (named_by.is_some(), names(new.as_ref(), copy));
            let off = (chosen.get(&key).copied()).unwrap_or(was_named && !is_named);
            let holds: Vec<_> = (uses.iter())
                .map(|(d, n)| ew_commands::commands::holding(model, *d, *n))
                .collect();
            let free: Vec<(ew_ids::Uuid, u16)> = (uses.iter().zip(&holds))
                .filter(|(_, h)| h.is_none())
                .map(|((d, n), _)| (d.as_uuid(), *n))
                .collect();
            let taken = if off { free.clone() } else { Vec::new() };
            let tag = |d: Id<Device>| ew_derive::short_tag(q, d);
            // The devices that carry it, each once: a device may carry it twice.
            let mut carriers: Vec<Id<Device>> = Vec::new();
            for (d, _) in &uses {
                if !carriers.contains(d) {
                    carriers.push(*d);
                }
            }
            // Where it is, said where a device carries it more than once: the device, or how many.
            let on = match carriers.as_slice() {
                [d] => crate::TextArg::Plain(tag(*d)),
                _ => crate::TextArg::Text(crate::package::counted(
                    key!("replace-added-devices"),
                    carriers.len(),
                )),
            };
            let all = uses.len().to_string();
            let line = match (uses.as_slice(), taken.len()) {
                ([(d, _)], 0) => text!("replace-added-stays", number.clone(), tag(*d)),
                ([(d, n)], _) => {
                    let mut functions: Vec<Id<ew_schema::Function>> = (q.idx().functions_of_device(*d))
                        .filter(|f| q.functions().get(*f).is_some_and(|x| x.added == Some(*n)))
                        .collect();
                    functions.sort();
                    let words: Vec<crate::Text> = functions.into_iter().filter_map(function_words).collect();
                    match words.len() {
                        0 => text!("replace-added-off", number.clone()),
                        1 => text!("replace-added-off-one", number.clone(), list(words)),
                        _ => text!("replace-added-off-many", number.clone(), list(words)),
                    }
                }
                (_, 0) if carriers.len() == uses.len() => {
                    text!("replace-added-many-stays", number.clone(), all)
                }
                (_, k) if carriers.len() == uses.len() && k == uses.len() => {
                    text!("replace-added-many-off", number.clone(), all)
                }
                (_, k) if carriers.len() == uses.len() => {
                    text!("replace-added-many-some", number.clone(), all, k.to_string())
                }
                (_, 0) => text!("replace-added-all-stays", number.clone(), on, all),
                (_, k) if k == uses.len() => text!("replace-added-all-off", number.clone(), on, all),
                (_, k) => text!("replace-added-all-some", number.clone(), on, all, k.to_string()),
            };
            let old_number = number_of(old_part.as_ref());
            let why = match (is_named, was_named, taken.is_empty()) {
                (true, ..) => Some(text!("replace-added-named", new_number.clone())),
                (false, true, false) => {
                    Some(text!("replace-added-came-with", old_number, new_number.clone()))
                }
                (false, true, true) => Some(text!(
                    "replace-added-came-with-check",
                    old_number,
                    new_number.clone()
                )),
                (false, false, true) => Some(text!("replace-added-unnamed", new_number.clone())),
                (false, false, false) => None,
            };
            // Why a device keeps it: the first, then how many more.
            let kept: Vec<(Id<Device>, ew_commands::commands::Hold)> = (uses.iter().zip(holds))
                .filter_map(|((d, _), h)| Some((*d, h?)))
                .collect();
            let mut held: Vec<crate::Text> = (kept.first().into_iter())
                .filter_map(|(d, h)| {
                    let what = function_words(h.function)?;
                    Some(match &h.by {
                        ew_commands::commands::HeldBy::Drawn(place) => {
                            text!("replace-added-held-drawn", tag(*d), what, place.clone())
                        }
                        ew_commands::commands::HeldBy::Wired(on) => {
                            text!("replace-added-held-wired", tag(*d), what, on.clone())
                        }
                    })
                })
                .collect();
            // The other devices that keep it, each once.
            let mut more: Vec<Id<Device>> = Vec::new();
            for (d, _) in kept.iter().skip(1) {
                if Some(*d) != kept.first().map(|(f, _)| *f) && !more.contains(d) {
                    more.push(*d);
                }
            }
            if !more.is_empty() {
                held.push(crate::package::counted(
                    key!("replace-added-held-more"),
                    more.len(),
                ));
            }
            rows.push(AddedRow {
                key,
                number,
                off: off && !free.is_empty(),
                can: !free.is_empty(),
                uses: uses.iter().map(|(d, n)| (d.as_uuid(), *n)).collect(),
                taken,
                line,
                why,
                held,
            });
        }
        rows
    }
}

/// The clauses of the lead of `plan` for `devices` devices (doc 07 §5.11), each its kind, its count and whether it is
/// marked: each section of what follows, each member of the plan named here so that a member added to it must be given
/// its clause, gives a clause per kind of line it lists, counted from those lines, where it lists any; the marked ones
/// are marked.
fn lead_counts(plan: &ReplacePlan, devices: usize) -> Vec<(LeadKind, usize, bool)> {
    let ReplacePlan {
        command: _,
        values,
        drawn,
        moves,
        // The devices among `gone`, said by its lines.
        leaving: _,
        gone,
        layout,
        rail,
        // A choice the right side offers, not a change.
        crowded: _,
        stale,
        wires,
        lengths,
        bom,
        added,
        lead: _,
    } = plan;
    let mut out = vec![(LeadKind::Gives, devices, false)];
    let mut push = |kind, count, marked| {
        if count > 0 {
            out.push((kind, count, marked));
        }
    };
    // The part's own change: its values, and its drawing, which the section marks.
    push(LeadKind::Values, values.len(), false);
    push(LeadKind::Drawn, usize::from(drawn.is_some()), true);
    // Added parts: those Apply takes off, those that stay, marked where a device keeps one it cannot lose.
    push(
        LeadKind::TakenOff,
        added.iter().map(|r| r.taken.len()).sum(),
        false,
    );
    let held = added.iter().any(|r| !r.held.is_empty());
    push(
        LeadKind::Stays,
        added.iter().map(|r| r.uses.len() - r.taken.len()).sum(),
        held,
    );
    // On the layout: the things its line of moves names (a device once, however many of its placements move), the
    // placements that go (a line each), each line of a terminal's levels, the devices whose pins stand elsewhere, and
    // the marked lines of where the rail cannot make room.
    let named: BTreeSet<Id<Device>> = moves.iter().map(|(d, _)| *d).collect();
    push(LeadKind::Moves, named.len(), false);
    push(LeadKind::Leaves, gone.len(), false);
    push(
        LeadKind::Levels,
        layout
            .iter()
            .filter(|t| t.key().starts_with(LEVEL_NOTICE))
            .count(),
        false,
    );
    let pins = (layout.iter())
        .filter(|t| t.key() == "replace-pins-elsewhere")
        .map(|t| match t.args().first() {
            Some(crate::TextArg::List(tags)) => tags.items.len(),
            _ => 1,
        })
        .sum();
    push(LeadKind::Pins, pins, false);
    let sizes = layout.iter().filter(|t| t.key() == "replace-size").count();
    push(LeadKind::Sizes, sizes, false);
    push(LeadKind::Faults, rail.len(), true);
    // Wires, every line of which the section marks: the wires its lines of another size or colour name, the ways that
    // no longer hold, and the command's other lines.
    push(
        LeadKind::Restyled,
        wires.iter().filter_map(wires_named).sum(),
        true,
    );
    push(LeadKind::Ways, stale.len(), true);
    let notes = (wires.iter())
        .filter(|t| wires_named(t).is_none() && t.key() != "replace-ways-stale")
        .count();
    push(LeadKind::Notes, notes, true);
    // Lists: its rows, and that the wire metres are approximate.
    push(LeadKind::Rows, bom.0.len() + bom.1.len() + bom.2.len(), false);
    push(LeadKind::Lengths, usize::from(lengths.is_some()), false);
    out
}

/// How many wires a line of another size or colour names (`notice-part-wires`, `notice-rating-wires`, and the cores
/// `notice-part-cores` says change theirs): each wire number of its list and the number of its "and 3 more"; `None` for
/// another line.
pub fn wires_named(t: &crate::Text) -> Option<usize> {
    fn count(arg: &crate::TextArg) -> usize {
        match arg {
            crate::TextArg::Plain(s) => usize::from(!s.is_empty()),
            crate::TextArg::Text(t) if t.key() == "notice-part-wires-more" => match t.args().first() {
                Some(crate::TextArg::Plain(n)) => n.parse().unwrap_or(0),
                _ => 0,
            },
            // The words that join the list: its items are their arguments.
            crate::TextArg::Text(t) => t.args().iter().map(count).sum(),
            crate::TextArg::List(l) => l.items.iter().map(count).sum(),
            _ => 0,
        }
    }
    /// The cores of the clauses that say another size or colour, among the joined clauses of a cable's line.
    fn resized(arg: &crate::TextArg) -> usize {
        match arg {
            crate::TextArg::Text(t) if t.key().starts_with("notice-part-cores-changed") => {
                t.args().first().map_or(0, count)
            }
            crate::TextArg::Text(t) => t.args().iter().map(resized).sum(),
            _ => 0,
        }
    }
    match t.key() {
        "notice-part-wires" | "notice-rating-wires" => Some(t.args().first().map_or(0, count)),
        "notice-part-cores" => t.args().get(1).map(resized).filter(|n| *n > 0),
        _ => None,
    }
}

/// The lead of `plan` ([`lead_counts`]) in words, a line per clause, the count first ("-190K1 gets RLY-24", "1 added
/// part is taken off", "2 wires change size or colour"): the `devices` devices, by the tag where it is one (`tag`), get
/// the part by its number.
fn lead_words(plan: &ReplacePlan, devices: usize, tag: Option<String>, part: String) -> Vec<LeadClause> {
    let counts = lead_counts(plan, devices);
    let words = |kind: LeadKind, n: usize| -> crate::Text {
        let counted = |key| crate::package::counted(key, n);
        match kind {
            LeadKind::Gives => match &tag {
                Some(tag) => text!("replace-lead-gives-one", tag.clone(), part.clone()),
                None => counted(key!("replace-lead-gives")).with("part", part.clone()),
            },
            LeadKind::Values => counted(key!("replace-lead-values")),
            LeadKind::Drawn if plan.drawn.as_ref().is_some_and(|d| d.anew) => {
                text!("replace-lead-drawn-anew")
            }
            LeadKind::Drawn => text!("replace-lead-drawn-kept"),
            LeadKind::TakenOff => counted(key!("replace-lead-takes-off")),
            LeadKind::Stays => counted(key!("replace-lead-stays")),
            LeadKind::Moves => counted(key!("replace-lead-moves")),
            LeadKind::Leaves => counted(key!("replace-lead-leaves")),
            LeadKind::Levels => counted(key!("replace-lead-levels")),
            LeadKind::Pins => counted(key!("replace-lead-pins")),
            LeadKind::Sizes => counted(key!("replace-lead-sizes")),
            LeadKind::Faults => counted(key!("replace-lead-faults")),
            LeadKind::Restyled => counted(key!("replace-lead-wires")),
            LeadKind::Ways => counted(key!("replace-lead-ways")),
            LeadKind::Notes => counted(key!("replace-lead-notes")),
            LeadKind::Rows => counted(key!("replace-lead-rows")),
            LeadKind::Lengths => text!("replace-lead-lengths"),
        }
    };
    (counts.into_iter())
        .map(|(kind, count, marked)| LeadClause {
            kind,
            count,
            marked,
            words: words(kind, count),
        })
        .collect()
}

/// What a change of the parts the `devices` use leaves of their added parts (doc 07 §5.4): each added part that a
/// device's own part names under Goes with it before the change and no longer after, with how many devices carry it.
/// The change takes none off (Replace part… on a device does), so Save's question and the update card say they stay.
pub(crate) fn added_kept(
    before: &ew_derive::Q,
    after: &ew_derive::Q,
    devices: &[Id<Device>],
) -> Vec<crate::Text> {
    let names = |q: &ew_derive::Q, copy: Id<ew_schema::Part>| -> Vec<Id<ew_schema::Part>> {
        (q.parts().get(copy).iter())
            .flat_map(|p| p.item.accessories.iter())
            .map(|a| ew_ids::v5::lib_copy_id(a.part.library.as_uuid(), a.part.item.as_uuid()))
            .collect()
    };
    // Each added part with the part that no longer names it and the devices that carry it.
    let mut kept: Vec<(PartRef, Id<ew_schema::Part>, Vec<Id<Device>>)> = Vec::new();
    for d in devices {
        let (Some(was), Some(now)) = (before.devices().get(*d), after.devices().get(*d)) else {
            continue;
        };
        let own = |x: &Device| x.parts.iter().find(|u| u.added.is_none()).map(|u| u.part.copy);
        let (Some(old), Some(new)) = (own(was), own(now)) else {
            continue;
        };
        let still = names(after, new);
        let dropped: Vec<Id<ew_schema::Part>> = (names(before, old).into_iter())
            .filter(|c| !still.contains(c))
            .collect();
        for block in now
            .parts
            .iter()
            .filter(|u| u.added.is_some() && dropped.contains(&u.part.copy))
        {
            match kept
                .iter_mut()
                .find(|(b, by, _)| b.copy == block.part.copy && *by == new)
            {
                Some((.., on)) if on.contains(d) => {}
                Some((.., on)) => on.push(*d),
                None => kept.push((block.part.clone(), new, vec![*d])),
            }
        }
    }
    (kept.into_iter())
        .map(|(block, by, on)| {
            let part = after
                .parts()
                .get(by)
                .map(|p| p.item.part_number.as_str().to_owned())
                .unwrap_or_default();
            crate::package::counted(key!("part-added-kept"), on.len())
                .with("block", ew_derive::printed_number(after, &block))
                .with("part", part)
        })
        .collect()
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

/// The items that move with how far, the devices that leave their place, those in words, and where the rail cannot
/// make room.
type LayoutChanges = (
    Vec<(Id<Device>, i128)>,
    Vec<Id<Device>>,
    Vec<crate::Text>,
    Vec<crate::Text>,
);

/// What moves on the layout, the one answer Replace's dialog and Save's and Update's question give (doc 07 §5.4,
/// §5.11): what a change from `before` to `after`, whose command gave the notices `notices`, does around the `devices`'
/// placements. Each item of their rails whose place on its rail changes, by how far ([`moved_along`]: the devices' own
/// among them where they are pushed, never for growing where they stand); each device of theirs whose placement leaves
/// its rail or its face; those in words, the distance the largest of the moves named,
/// with a placement on a face itself (a door, a side) that keeps its place said by the face; and where the rail cannot
/// make room (the command's own notices) or the change leaves an overlap or a thing past its rail's end
/// ([`layout_faults`]), when it is never "nothing moves"; nor is it where nothing else is said but the devices' pins
/// stand elsewhere on them ([`pins_elsewhere`]), which it then says. A terminal stands on the plate through its
/// strip: the placement of its strip is its place, so the others on that rail are those it moves.
fn layout_changes(
    before: &ew_derive::Q,
    after: &ew_derive::Q,
    devices: &[ew_ids::Uuid],
    notices: &[crate::Text],
) -> LayoutChanges {
    let homes: Vec<Id<Device>> = devices
        .iter()
        .map(|d| {
            let d = Id::from_uuid(*d);
            (before.devices().get(d))
                .and_then(|x| x.aspects.terminal.as_ref().map(|t| t.strip))
                .unwrap_or(d)
        })
        .collect();
    let at_home = |d: Id<Device>| homes.contains(&d);
    let was = before.table::<Placement>();
    let now = after.table::<Placement>();
    let rails: Vec<_> = (was.iter())
        .filter(|(_, p)| at_home(p.device))
        .filter_map(|(_, p)| match p.carrier {
            CarrierRef::Carrier(c) => Some(c),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    let mut moved: Vec<(Id<Device>, i128)> = Vec::new();
    let mut leaving: Vec<Id<Device>> = Vec::new();
    // Whether the device's own placement goes too: an added part's that goes then goes with it, and the device does not
    // stay where it stands.
    let own_goes = |d: Id<Device>| {
        (was.iter())
            .any(|(id, p)| p.device == d && now.get(id).is_none() && added_part_of(before, p).is_none())
    };
    // A placement of theirs on a face itself: it keeps its corner, said by the face a person looks at. One that goes is
    // read per placement: an added part's own goes with the added part taken off, the device stays where it stands
    // unless its own goes as well.
    for (id, p) in was.iter().filter(|(_, p)| at_home(p.device)) {
        if let CarrierRef::Surface(face) = p.carrier {
            let tag = ew_derive::short_tag(before, p.device);
            let face = ew_derive::text::surface_words(before, face);
            if now.get(id).is_some() {
                out.push(text!("replace-keeps-face", tag, face));
            } else if let Some(block) = added_part_of(before, p) {
                out.push(if own_goes(p.device) {
                    text!("replace-block-leaves-face-too", block, tag, face)
                } else {
                    text!("replace-block-leaves-face", block, tag, face)
                });
            } else {
                leaving.push(p.device);
                out.push(text!("replace-leaves-face", tag, face));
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
            None if at_home(p.device) => match added_part_of(before, p) {
                // An added part's own placement goes with it: the device keeps its own, unless that goes too.
                Some(block) => out.push(if own_goes(p.device) {
                    text!(
                        "replace-block-leaves-rail-too",
                        block,
                        ew_derive::short_tag(before, p.device)
                    )
                } else {
                    text!(
                        "replace-block-leaves-rail",
                        block,
                        ew_derive::short_tag(before, p.device)
                    )
                }),
                None => {
                    leaving.push(p.device);
                    out.push(text!(
                        "replace-leaves-rail",
                        ew_derive::short_tag(before, p.device)
                    ));
                }
            },
            Some(n) => {
                let by = moved_along(before, after, id, p, n);
                if by != 0 {
                    moved.push((p.device, by));
                }
            }
            None => {}
        }
    }
    if !moved.is_empty() {
        let by = moved.iter().map(|(_, b)| b.abs()).max().unwrap_or(0);
        // A device is named once, however many placements of its own move (its added parts' beside its own).
        let mut tags: Vec<String> = Vec::new();
        for (d, _) in &moved {
            let tag = ew_derive::short_tag(before, *d);
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        out.push(text!(
            "replace-moves",
            tags.join(", "),
            // How far items of the project move: a length of the project, in its mark.
            format!("{} mm", crate::output::layout_edit::mm_text(before, by))
        ));
    }
    let mut rail: Vec<crate::Text> = (notices.iter())
        .filter(|n| n.key().starts_with(RAIL_NOTICE))
        .cloned()
        .collect();
    rail.extend(layout_faults(before, after, &homes));
    // Where the rail cannot make room, or a thing that grew where it stands overlaps another or passes its rail's
    // end: never "nothing moves". Nor where a device keeps its place but its pins stand elsewhere on it (its levels
    // share its width, a deeper part raises them), which leaves the ways laid to them stale.
    if out.is_empty() && rail.is_empty() {
        let placements: Vec<Id<Placement>> = (was.iter())
            .filter(|(_, p)| at_home(p.device))
            .map(|(id, _)| id)
            .collect();
        let pins = pins_elsewhere(before, after, &placements, devices);
        // The tags as a list, so that the lead counts them ([`lead_counts`]).
        let comma = || ew_derive::text!("part-fields-between");
        out.push(if pins.is_empty() {
            text!("replace-layout-same")
        } else {
            text!(
                "replace-pins-elsewhere",
                crate::TextArg::List(ew_l10n::List::new(
                    pins.into_iter().map(crate::TextArg::Plain).collect(),
                    comma(),
                    comma(),
                ))
            )
        });
    }
    (moved, leaving, out, rail)
}

/// The added part that the placement `p` stands for, by its number as the lists print it; `None` for the device's own
/// place ([`ew_derive::layout::realised_use`]).
fn added_part_of(q: &ew_derive::Q, p: &Placement) -> Option<String> {
    let device = q.devices().get(p.device)?;
    let used = ew_derive::layout::realised_use(q, device, p)?;
    used.added.map(|_| ew_derive::printed_number(q, &used.part))
}

/// The placements of the `devices` themselves that a change from `before` to `after` takes away, each
/// with whether it stood for an added part (`true`) or for the device's own place: what [`layout_changes`] words.
fn gone_placements(
    before: &ew_derive::Q,
    after: &ew_derive::Q,
    devices: &[ew_ids::Uuid],
) -> Vec<(Id<Placement>, bool)> {
    let now = after.table::<Placement>();
    (before.table::<Placement>().iter())
        .filter(|(id, p)| now.get(*id).is_none() && devices.contains(&p.device.as_uuid()))
        .map(|(id, p)| (id, added_part_of(before, p).is_some()))
        .collect()
}

/// The tags of the `devices` whose pins on the `placements` stand elsewhere or at another height after the change
/// ([`PinSpots`]), in placement and pin order, each once.
fn pins_elsewhere(
    before: &ew_derive::Q,
    after: &ew_derive::Q,
    placements: &[Id<Placement>],
    devices: &[ew_ids::Uuid],
) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for id in placements {
        let (was, now) = (before.get::<PinSpots>(*id), after.get::<PinSpots>(*id));
        let (Some(was), Some(now)) = (&*was, &*now) else {
            continue;
        };
        for pin in &was.spots {
            let elsewhere = now.spot(pin.cp).is_some_and(|n| (n.at, n.h) != (pin.at, pin.h));
            let device = (before.functions().get(pin.cp.0)).and_then(|f| f.device);
            if let Some(d) = device.filter(|d| elsewhere && devices.contains(&d.as_uuid())) {
                let tag = ew_derive::short_tag(before, d);
                if !tags.contains(&tag) {
                    tags.push(tag);
                }
            }
        }
    }
    tags
}

/// The overlaps and the things past their rail's end that the change leaves: the findings of the layout check's rules
/// for them (EW-LAY-006, EW-LAY-010) on the model `after` that the model `before` does not have, in the dialog's
/// words. The rules' own findings are read ([`ew_checks::CheckOf`]), so what is said is what the next check reports,
/// whatever grew and however it stands: a device pushed past its rail's end, one that grows where it stands because
/// it is turned or its size was not known, an added part's own placement, a strip whose terminals grow, a part on a
/// plate or a door that keeps its corner. Two devices that overlap ("-102F1 overlaps -X1021", one of `homes` first)
/// and a thing past its rail's end, itself, its clip point or a strip's end bracket ("-X1031 stands past the end of
/// rail 3"), are each said once. Any other new finding of the two rules (an end bracket over its neighbour, a thing
/// outside its plate, a duct, the closed door) names its thing as the check does ("The check then reports
/// +CAB-X1031"), unless a sentence before it names every device it is about: nothing the check then reports goes
/// unnamed.
fn layout_faults(before: &ew_derive::Q, after: &ew_derive::Q, homes: &[Id<Device>]) -> Vec<crate::Text> {
    use ew_checks::rules::layout::{CARRIER_INCOMPATIBLE, COLLISION};
    let new: Vec<ew_checks::Finding> = [&COLLISION, &CARRIER_INCOMPATIBLE]
        .into_iter()
        .flat_map(|rule| {
            let key = (rule.id, ew_checks::Scope::Project);
            let was = before.get::<ew_checks::CheckOf>(key);
            let now = after.get::<ew_checks::CheckOf>(key);
            (now.iter().filter(|f| !was.contains(f)).cloned()).collect::<Vec<_>>()
        })
        .collect();
    let tag = |d: &Id<Device>| ew_derive::short_tag(after, *d);
    let mut out: Vec<crate::Text> = Vec::new();
    let mut named: Vec<Id<Device>> = Vec::new();
    let mut rest: Vec<(Vec<Id<Device>>, crate::TextArg)> = Vec::new();
    for f in &new {
        let form = f.text.named().iter().find_map(|(name, value)| match value {
            crate::TextArg::Plain(form) if *name == "form" => Some(form.as_str()),
            _ => None,
        });
        let of = |kind: Kind| (f.targets.iter()).filter(move |t| t.kind == kind).map(|t| t.id);
        let mut devices: Vec<Id<Device>> = of(Kind::Device).map(|id| id.cast()).collect();
        // The thing that changed is named first.
        devices.sort_by_key(|d| !homes.contains(d));
        // The rail of the finding's placement, by its label in a sentence ("rail 3").
        let rail = || {
            let placement = of(Kind::Placement).next()?;
            let CarrierRef::Carrier(c) = after.table::<Placement>().get(placement.cast())?.carrier else {
                return None;
            };
            ew_derive::layout::carrier_label(after, c).map(ew_derive::text::carrier_in_sentence)
        };
        // The thing by its placement: an added part placed by itself is not its device.
        let placements: Vec<_> = of(Kind::Placement)
            .filter_map(|p| after.table::<Placement>().get(p.cast()))
            .collect();
        let placed = |a: &Id<Device>, skip: usize| {
            let tag = crate::TextArg::Plain(tag(a));
            placements
                .iter()
                .filter(|pl| pl.device == *a)
                .nth(skip)
                .map_or(tag.clone(), |pl| {
                    ew_derive::layout::placement_words(after, pl, tag)
                })
        };
        let said = match (form, devices.as_slice()) {
            (Some("placements" | "unknown_size"), [a, b]) => Some(text!(
                "replace-overlaps",
                placed(a, 0),
                placed(b, usize::from(a == b))
            )),
            (Some("overflow" | "off_rail" | "bracket_outside"), [a]) => {
                rail().map(|rail| text!("replace-past-end", placed(a, 0), rail))
            }
            // A strip's end bracket over its neighbour: the strip, and what it overlaps as the check names it.
            (Some("bracket_overlap"), [a]) => (f.text.named().iter())
                .find(|(name, _)| *name == "other")
                .map(|(_, other)| text!("replace-bracket-overlaps", tag(a), other.clone())),
            _ => None,
        };
        match said {
            Some(said) => {
                named.extend(&devices);
                if !out.contains(&said) {
                    out.push(said);
                }
            }
            None => rest.push((devices, f.subject.clone())),
        }
    }
    for (devices, subject) in rest {
        if devices.is_empty() || devices.iter().any(|d| !named.contains(d)) {
            let said = text!("replace-check-reports", subject);
            if !out.contains(&said) {
                out.push(said);
            }
        }
    }
    out
}

/// How far the placement `id` moved along its rail from `before` (`was`) to `after` (`now`), in nanometres: the change
/// of the place it stands at, which is the point a part of another size leaves where it is (doc 12 §3.5), so that a
/// thing that only grows or shrinks there has not moved. Upright on its rail (turned 0°) with a known size, that point
/// is its edge towards the rail's start: of a device placed itself and of an added part's own placement, whose clip
/// point shifts with the width while the edge stays, and of a strip as a whole, which is clipped on at that end and
/// through which its terminals stand. Turned, or of a size unknown before or after, a placement keeps its clip point
/// (the pose; a strip turned 180° its other end, from which it grows towards the rail's start), and that is compared.
fn moved_along(
    before: &ew_derive::Q,
    after: &ew_derive::Q,
    id: Id<Placement>,
    was: &Placement,
    now: &Placement,
) -> i128 {
    let edge = |q: &ew_derive::Q, p: &Placement| -> Option<i128> {
        let CarrierRef::Carrier(c) = p.carrier else {
            return None;
        };
        if Quarter::of(p.pose.q) != Some(Quarter::NONE) {
            return None;
        }
        (q.get::<RailOccupancy>(c).iter())
            .find(|o| o.placement == id && !o.unknown)
            .map(|o| o.s0)
    };
    match (edge(before, was), edge(after, now)) {
        (Some(a), Some(b)) => b - a,
        _ => i128::from(now.pose.t[0].0) - i128::from(was.pose.t[0].0),
    }
}

/// What a change of the part copies the `devices` use does in the cabinet (doc 07 §5.4), read from the preview its
/// command makes, as Save's and Update's question say it beside Replace's: where the size or mounting of a part a
/// device uses changes (its main part, an added part, a terminal's), what moves or leaves its place and where the rail
/// cannot make room, as Replace says it ([`layout_changes`]), and each cabinet that stays as it is where its or its
/// plate's part changes its section; whether anything on the layout moves, leaves its place or does not fit, and
/// whether a cabinet stays apart from its part, for each of which Save asks first. Before those, the levels a terminal
/// gains or loses with its part ([`level_notices`]), for which Save asks first too (they count as moving). Nothing
/// where no part's size, mounting, section or levels change.
pub(crate) fn cabinet_changes(
    before: &ew_derive::Q,
    after: &ew_derive::Q,
    notices: &[crate::Text],
    devices: &[Id<Device>],
) -> (Vec<crate::Text>, Vec<crate::Text>, bool, bool) {
    // The size and mounting of every part a device uses: its main part, each added part, which a placement of its own
    // may stand for on a rail, and a terminal's, which its strip takes.
    let mech = |q: &ew_derive::Q, d: Id<Device>| -> Option<Vec<Option<ew_schema::MechData>>> {
        let dev = q.devices().get(d)?;
        Some(
            (dev.parts.iter())
                .map(|u| q.parts().get(u.part.copy).and_then(|p| p.item.mech.clone()))
                .collect(),
        )
    };
    // A cabinet keeps the sizes it was set with (doc 12 §2.8): where the cabinet or plate section of a part its device
    // or its plate's device uses changes, it stays as it is, which the question says, with the way to the new sizes.
    let sections = |q: &ew_derive::Q, d: Id<Device>| {
        q.devices().get(d).map(|dev| {
            (dev.parts.iter())
                .map(|u| {
                    let p = q.parts().get(u.part.copy)?;
                    Some((
                        p.item.sections.enclosure.clone(),
                        p.item.sections.mounting_plate.clone(),
                    ))
                })
                .collect::<Vec<_>>()
        })
    };
    let resized: Vec<Id<Device>> = (devices.iter().copied())
        .filter(|d| sections(before, *d) != sections(after, *d))
        .collect();
    let plates = before.table::<MountingSurface>();
    // The cabinet's part or its plate's: either leaves the cabinet as it is, its body and its surfaces.
    let kept: Vec<crate::Text> = (before.table::<Enclosure>().iter())
        .filter(|(id, e)| {
            resized.contains(&e.device)
                || (plates.iter())
                    .any(|(_, s)| s.enclosure == *id && s.device.is_some_and(|d| resized.contains(&d)))
        })
        .map(|(_, e)| text!("part-cabinet-keeps", ew_derive::short_tag(before, e.device)))
        .collect();
    let keeps = !kept.is_empty();
    // A terminal's levels that follow its part, said first, and asked about before Save.
    let levels: Vec<crate::Text> = level_notices(notices).collect();
    if devices.iter().all(|d| mech(before, *d) == mech(after, *d)) {
        let changes = !levels.is_empty();
        return (
            levels.into_iter().chain(kept).collect(),
            Vec::new(),
            changes,
            keeps,
        );
    }
    let ids: Vec<ew_ids::Uuid> = devices.iter().map(|d| d.as_uuid()).collect();
    let (moves, leaving, layout, rail) = layout_changes(before, after, &ids, notices);
    let changes = !moves.is_empty() || !leaving.is_empty() || !rail.is_empty() || !levels.is_empty();
    // The levels first, then what moves, then the cabinets that keep their sizes.
    (
        levels.into_iter().chain(layout).chain(kept).collect(),
        rail,
        changes,
        keeps,
    )
}
