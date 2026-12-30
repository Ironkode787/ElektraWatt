// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Delete on a page (`edit.delete_selection`) and the devices it leaves undrawn: a device that loses its last
//! representation goes with it in the same command unless it holds more than the drawing, a device no page draws is
//! deleted itself, one drawn only on other pages is refused, and the toast names the devices that stay without a
//! symbol.
//!
//! Not here: Cut (`shell/clipboard.rs`), which removes nothing; the toast's sentence about the devices left without a
//! symbol is made after the commit in `shell/schematic/editing.rs`.

use std::sync::Arc;

use ew_api::commands::{DeleteSelection, KindName, TargetRef};
use ew_api::output::ThingKind;
use ew_api::output::{Id, PageTables, Uuid};
use ew_dl::EntityRef;
use serde_json::{Map, Value, json};

use super::Outcome;
use crate::key;
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::shell::whole::run_handler;
use crate::tools::{CanvasEvent, EntityKind, ResultNote, selection_kinds, transform};

/// The wires on the page tables `t` drawn to a connection point of the representations `reps` (whose drawing symbol
/// is one of them) that the selection `drawn` does not name, in page-table order: once the symbols go such a wire would
/// be drawn on no page, so the delete takes it with it.
fn wires_at(t: &PageTables, reps: &[EntityRef], drawn: &crate::tools::Selection) -> Vec<EntityRef> {
    let mut wires: Vec<EntityRef> = Vec::new();
    for c in t.cps.iter().filter(|c| reps.contains(&EntityRef(c.rep))) {
        for w in &c.connections {
            let w = EntityRef(*w);
            if !drawn.items.contains(&w) && !wires.contains(&w) {
                wires.push(w);
            }
        }
    }
    wires
}

/// The result note of a delete of the representations `reps`: the names of the interruption points among them, in
/// page-table order, the wires `wires` it takes with them, `unplaced`, the devices it leaves without a symbol,
/// `undrawn`, the terminals it leaves drawn nowhere, and `cables`, those it may leave connecting nothing; `None` when none
/// applies.
fn delete_note(
    reps: &[EntityRef],
    t: &PageTables,
    wires: Vec<EntityRef>,
    unplaced: Vec<(EntityRef, String, bool)>,
    undrawn: Vec<EntityRef>,
    cables: Vec<(EntityRef, String)>,
) -> Option<ResultNote> {
    let ips: Vec<&ew_api::output::TableRep> = t
        .reps
        .iter()
        .filter(|r| r.ip.is_some() && reps.contains(&EntityRef(r.id)))
        .collect();
    if ips.is_empty() && unplaced.is_empty() && wires.is_empty() && undrawn.is_empty() && cables.is_empty() {
        return None;
    }
    // An interruption point's wires are its own sentence; the others are counted apart.
    let at_ips: Vec<EntityRef> = ips.iter().map(|r| EntityRef(r.id)).collect();
    let ip_wires: Vec<EntityRef> = wires
        .iter()
        .copied()
        .filter(|w| {
            t.cps
                .iter()
                .any(|c| at_ips.contains(&EntityRef(c.rep)) && c.connections.contains(&w.0))
        })
        .collect();
    let others: Vec<EntityRef> = wires.into_iter().filter(|w| !ip_wires.contains(w)).collect();
    Some(ResultNote::Deleted {
        names: ips
            .iter()
            .filter_map(|r| r.ip.as_ref().map(|ip| ip.name.clone()))
            .collect(),
        wires: ip_wires,
        others,
        unplaced,
        undrawn,
        cables,
        removed: None,
    })
}

impl Whole {
    /// Whether Delete on the schematic page shown has something of the selection to act on, as
    /// [`Self::act_delete_selection`] resolves it: what the page draws of it, a device no page draws (deleted itself),
    /// or a device or a function another page draws (refused with its own reason). A page chosen in the page list has
    /// none, so Edit ▸ Delete is not offered for it.
    pub(crate) fn delete_has_target(&self) -> bool {
        if self.selection_drawn_here() {
            return true;
        }
        let Some(page) = self.canvas().map(|c| Arc::clone(c.page())) else {
            return false;
        };
        let (unused, elsewhere) = self.undrawn_devices(&self.copy_targets(), &page.tables);
        !unused.is_empty() || elsewhere
    }
}

impl Whole {
    /// `edit.delete_selection` (Delete): `edit.delete` with every entity of the selection the page tables
    /// resolve.
    pub(crate) fn act_delete_selection(&mut self) -> Outcome {
        // In a station's view Delete takes the card under the cursor out of its slot (a valve off its position); a
        // range of a valve terminal's positions it empties, previewed.
        if self
            .station_tab()
            .is_some_and(|t| t.to.is_some() && t.to != t.cursor)
        {
            let empty = Map::from_iter([("op".to_owned(), Value::String("empty".to_owned()))]);
            return run_handler!(self, "plc.rack_positions", &empty);
        }
        if self.station_tab().is_some() {
            let empty = Map::from_iter([("op".to_owned(), Value::String("empty".to_owned()))]);
            return run_handler!(self, "plc.rack_slot", &empty);
        }
        self.cancel_pending_move();
        // A device or a function selected by reference (`select.set` with `tag:…`) is deleted as
        // the representations the page shown draws of it; a device that no page draws (an empty strip,
        // a device never placed) is deleted itself. A device drawn only on other pages is refused, never deleted there.
        let targets = self.copy_targets();
        let Some(page) = self.canvas().map(|c| Arc::clone(c.page())) else {
            return Outcome::refused(key!("reason-nothing-selected"));
        };
        // On a panel page the selected placements, carriers, legends and holes by hand, without the undrawn-device
        // step (a placement's device is never deleted by it).
        if page.panel.is_some() {
            let list: Vec<TargetRef> = crate::tools::page_selection_kinds(&self.tools.selection, &page)
                .into_iter()
                .filter(|(_, k)| {
                    matches!(
                        k,
                        EntityKind::Placement | EntityKind::Carrier | EntityKind::Block | EntityKind::Feature
                    )
                })
                .map(|(e, k)| k.target(e))
                .collect();
            if list.is_empty() {
                return Outcome::refused(key!("reason-nothing-selected"));
            }
            // A device and a cable gland are taken off their face: they wait in Unplaced devices again, which the toast
            // says (doc 12-3d §12.6); a hole of one's own is deleted.
            let taken: Vec<String> = self
                .selected_things()
                .iter()
                .filter(|t| matches!(t.kind, ThingKind::Device | ThingKind::Gland))
                .filter_map(|t| t.of)
                .filter_map(|d| self.project_session()?.device_tag(d.as_uuid()))
                .collect();
            let cmd = DeleteSelection { targets: list };
            let out = self.commit_from_host(&cmd);
            if out == Outcome::Done {
                self.tools.selection.clear();
                self.say_taken_off(&taken);
            }
            return out;
        }
        let mut drawn = crate::tools::Selection::default();
        drawn.apply(&crate::tools::SelectionChange::Replace(
            targets
                .iter()
                .copied()
                .filter(|e| crate::tools::entity_kind(&page.tables, *e).is_some())
                .collect(),
        ));
        let (mut unused, elsewhere) = self.undrawn_devices(&targets, &page.tables);
        let reps: Vec<EntityRef> = selection_kinds(&drawn, &page.tables)
            .into_iter()
            .filter(|(_, k)| *k == EntityKind::Rep)
            .map(|(e, _)| e)
            .collect();
        // The wires drawn to the symbols' pins go with them, so no wire stays drawn on no page.
        let wires = wires_at(&page.tables, &reps, &drawn);
        let mut cmd = transform::delete_command(&drawn, &page);
        let target = |kind, id| TargetRef {
            kind,
            id: Id::from_uuid(id),
        };
        if !unused.is_empty() || !wires.is_empty() {
            let mut targets = cmd.map(|delete| delete.targets).unwrap_or_default();
            targets.extend(unused.iter().map(|e| target(KindName::Device, e.0)));
            targets.extend(wires.iter().map(|w| target(KindName::Connection, w.0)));
            cmd = Some(DeleteSelection { targets });
        }
        // G-PP finding 5: a device that loses its last representation with this delete goes with it in the same
        // command (one undo step), unless it has another function or a terminal role; the run left a phantom `-?G1`
        // with its part in the parts list.
        if let Some(cmd) = &mut cmd {
            for d in self.devices_left_undrawn(&reps, &cmd.targets) {
                if !unused.contains(&d) {
                    unused.push(d);
                    cmd.targets.push(target(KindName::Device, d.0));
                }
            }
        }
        let Some(cmd) = cmd else {
            return Outcome::refused(if elsewhere {
                key!("reason-not-on-page")
            } else {
                key!("reason-nothing-selected")
            });
        };
        // The toast counts the wires the delete takes with the symbols. A device that keeps no symbol but stays in the
        // project (EW-CORE-047) is named, with where it stays; terminals left drawn nowhere are counted, with a way to
        // remove them from the project too.
        let unplaced = self.devices_kept_unplaced(&reps, &unused);
        let undrawn = self.terminals_left_undrawn(&reps);
        let cables = self.cables_of(page.tables.connections.iter().map(|c| c.id));
        // A function that goes with its symbol takes its wires on other pages and on none with it: the toast counts
        // those of all these that are gone.
        let mut taken = wires;
        for w in self.wires_of(&reps, &unused) {
            if !drawn.items.contains(&w) && !taken.contains(&w) {
                taken.push(w);
            }
        }
        let note = delete_note(&reps, &page.tables, taken, unplaced, undrawn, cables);
        let unmounted = self.sensors_unmounted(&page.tables, &reps, &unused);
        let out = self.commit_from_host(&cmd);
        if out == Outcome::Done {
            self.tools.result_note = note;
            if !unmounted.is_empty() {
                let text = crate::strings::format(
                    key!("toast-sensors-unmounted"),
                    &[&crate::strings::and_list(&unmounted)],
                );
                self.notify(text, false);
            }
        }
        out
    }
}

impl Frame {
    /// The tags of the sensors whose marks are among the representations `reps` of the page tables `t` and whose
    /// actuator goes with the devices `deleted` while they stay, wired elsewhere (doc 11 §3.4 rule 5): mounted on nothing
    /// after the delete.
    fn sensors_unmounted(&self, t: &PageTables, reps: &[EntityRef], deleted: &[EntityRef]) -> Vec<String> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let mut out: Vec<String> = Vec::new();
        for r in t.reps.iter().filter(|r| reps.contains(&EntityRef(r.id))) {
            let Some(facts) = r.device.and_then(|d| session.sensor_facts(d)) else {
                continue;
            };
            let goes = |d: Uuid| deleted.contains(&EntityRef(d));
            if goes(facts.actuator) && !goes(facts.sensor) && !out.contains(&facts.tag) {
                out.push(facts.tag);
            }
        }
        out
    }

    /// The devices of the representations `reps` that the delete of `targets` takes with them, in ID order: those it
    /// leaves without a drawing ([`ew_api::Session::left_undrawn`]). A device is kept (its functions stay unplaced, and
    /// EW-CORE-047 reports it) when it has a terminal or strip role, child devices, or a cable, assembly or PLC aspect,
    /// or when one of its functions carries intent beyond the deleted drawing: a
    /// potential definition or a bond at one of its CPs, or a connection that is page-less or drawn on a page other
    /// than the deleted representations' pages. Deleting the device would drop or cascade that intent unseen.
    fn devices_left_undrawn(&self, reps: &[EntityRef], targets: &[TargetRef]) -> Vec<EntityRef> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let q = project.session.query();
        let idx = q.idx();
        let deleted: std::collections::BTreeSet<_> =
            reps.iter().filter_map(|e| e.0.to_string().parse().ok()).collect();
        let mut functions = std::collections::BTreeSet::new();
        for r in &deleted {
            if let Some(rep) = q.reps().get(*r) {
                functions.extend(rep.functions.iter().copied());
            }
        }
        let devices: std::collections::BTreeSet<_> = functions
            .iter()
            .filter_map(|f| q.functions().get(*f).and_then(|f| f.device))
            .collect();
        let left = project.session.left_undrawn(targets);
        let pages: std::collections::BTreeSet<_> = deleted
            .iter()
            .filter_map(|r| q.reps().get(*r).map(|r| r.page))
            .collect();
        let carries_intent = |f| {
            q.potential_defs().iter().any(|(_, p)| p.at.function() == Some(f))
                || q.bonds()
                    .iter()
                    .any(|(_, b)| b.a.function() == Some(f) || b.b.function() == Some(f))
                || idx.connected_cps_of_function(f).iter().any(|(_, cs)| {
                    cs.iter().any(|c| {
                        q.connections()
                            .get(*c)
                            .is_some_and(|c| c.page.is_none_or(|p| !pages.contains(&p)))
                    })
                })
        };
        let mut out = Vec::new();
        for id in devices {
            let Some(d) = q.devices().get(id) else {
                continue;
            };
            let a = &d.aspects;
            // A PLC module whose aspect holds no setting (what normaliser N0 gives a card's device) is no other
            // role: the card goes with its last symbol, its channels with it (the model's delete policy), so a card
            // deleted to be drawn again leaves no `-?A1` behind. A station, or a module with a slot, a start, a part
            // use or an integrated I/O, stays.
            let set_module = a
                .plc_module
                .as_ref()
                .is_some_and(|m| serde_json::to_value(m).map_or(true, |v| v != json!({})));
            if a.terminal.is_some()
                || a.strip.is_some()
                || a.cable.is_some()
                || a.assembly.is_some()
                || a.plc_station.is_some()
                || set_module
                || q.devices().iter().any(|(_, c)| c.parent == Some(id))
            {
                continue;
            }
            // A function no representation draws (a part's other contacts) is no other role (a relay
            // placed by one contact and deleted left `-?K2` with its four unplaced contacts).
            if left.contains(&id.as_uuid()) && !idx.functions_of_device(id).any(carries_intent) {
                out.push(EntityRef(id.as_uuid()));
            }
        }
        out
    }

    /// Every wire at a point of a function that the symbols `reps` draw or a device of `devices` has, on any page or
    /// none.
    fn wires_of(&self, reps: &[EntityRef], devices: &[EntityRef]) -> Vec<EntityRef> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let q = project.session.query();
        let idx = q.idx();
        let drawn = reps
            .iter()
            .filter_map(|e| q.reps().get(e.0.to_string().parse().ok()?));
        let mut functions: std::collections::BTreeSet<_> =
            drawn.flat_map(|r| r.functions.iter().copied()).collect();
        for d in devices.iter().filter_map(|e| e.0.to_string().parse().ok()) {
            functions.extend(idx.functions_of_device(d));
        }
        (functions.into_iter())
            .flat_map(|f| {
                let points = idx.connected_cps_of_function(f);
                points
                    .iter()
                    .flat_map(|(_, wires)| wires.iter())
                    .map(|w| EntityRef(w.as_uuid()))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The devices that deleting the representations `reps` leaves without any representation while the delete keeps
    /// them (not in `deleted`, the devices the same command deletes), in ID order: each as the device, its tag and whether
    /// it has a part. Terminals and strips are left out (a terminal stays in its strip).
    fn devices_kept_unplaced(
        &self,
        reps: &[EntityRef],
        deleted: &[EntityRef],
    ) -> Vec<(EntityRef, String, bool)> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let q = project.session.query();
        let idx = q.idx();
        let gone: std::collections::BTreeSet<_> =
            reps.iter().filter_map(|e| e.0.to_string().parse().ok()).collect();
        let devices: std::collections::BTreeSet<_> = gone
            .iter()
            .filter_map(|r| q.reps().get(*r))
            .flat_map(|r| r.functions.iter().copied())
            .filter_map(|f| q.functions().get(f).and_then(|f| f.device))
            .collect();
        devices
            .into_iter()
            .filter(|d| !deleted.contains(&EntityRef(d.as_uuid())))
            .filter_map(|d| {
                let dev = q.devices().get(d)?;
                if dev.aspects.terminal.is_some() || dev.aspects.strip.is_some() {
                    return None;
                }
                let left = idx
                    .functions_of_device(d)
                    .any(|f| idx.reps_of_function(f).any(|r| !gone.contains(&r)));
                if left {
                    return None;
                }
                let tag = project.session.device_tag(d.as_uuid())?;
                Some((EntityRef(d.as_uuid()), tag, !dev.parts.is_empty()))
            })
            .collect()
    }

    /// The terminals that deleting the representations `reps` leaves drawn by no symbol of the project, in ID order:
    /// they stay in their strip and in the lists (doc 06 §3.4), and the toast offers to remove them from the project.
    fn terminals_left_undrawn(&self, reps: &[EntityRef]) -> Vec<EntityRef> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let q = project.session.query();
        let idx = q.idx();
        let gone: std::collections::BTreeSet<_> =
            reps.iter().filter_map(|e| e.0.to_string().parse().ok()).collect();
        let devices: std::collections::BTreeSet<_> = gone
            .iter()
            .filter_map(|r| q.reps().get(*r))
            .flat_map(|r| r.functions.iter().copied())
            .filter_map(|f| q.functions().get(f).and_then(|f| f.device))
            .filter(|d| q.devices().get(*d).is_some_and(|d| d.aspects.terminal.is_some()))
            .collect();
        devices
            .into_iter()
            .filter(|d| {
                idx.functions_of_device(*d)
                    .all(|f| idx.reps_of_function(f).all(|r| gone.contains(&r)))
            })
            .map(|d| EntityRef(d.as_uuid()))
            .collect()
    }

    /// The cables that the connections `connections` are cores or bus lines of, in ID order, each with its tag: those a
    /// delete of some of them may leave connecting nothing (doc 08 §7.8).
    pub(super) fn cables_of(&self, connections: impl Iterator<Item = Uuid>) -> Vec<(EntityRef, String)> {
        let Some(session) = self.project_session() else {
            return Vec::new();
        };
        let cables: std::collections::BTreeSet<Uuid> =
            connections.filter_map(|c| session.connection_cable(c)).collect();
        (cables.into_iter())
            .filter_map(|c| Some((EntityRef(c), session.device_tag(c)?)))
            .collect()
    }

    /// Of `targets`, the entities the page tables do not hold: the devices no representation of the project draws
    /// (and no terminal names as its strip), in target order; and whether any other target is a device or a function
    /// that some other page draws.
    fn undrawn_devices(
        &self,
        targets: &[EntityRef],
        tables: &ew_api::output::PageTables,
    ) -> (Vec<EntityRef>, bool) {
        let mut unused = Vec::new();
        let mut elsewhere = false;
        let Some(project) = &self.project else {
            return (unused, elsewhere);
        };
        let q = project.session.query();
        for e in targets {
            if crate::tools::entity_kind(tables, *e).is_some() {
                continue;
            }
            let Ok(device_id) = e.0.to_string().parse() else {
                continue;
            };
            let Some(device) = q.devices().get(device_id) else {
                // A function drawn on another page (a device's own functions are handled through the device).
                elsewhere |= q
                    .reps()
                    .iter()
                    .any(|(_, r)| r.functions.iter().any(|f| f.as_uuid() == e.0));
                continue;
            };
            let functions: Vec<_> = q
                .functions()
                .iter()
                .filter(|(_, f)| f.device == Some(device.id))
                .map(|(_, f)| f.id)
                .collect();
            let drawn = q
                .reps()
                .iter()
                .any(|(_, r)| r.functions.iter().any(|f| functions.contains(f)));
            if drawn {
                elsewhere = true;
            } else if !q
                .devices()
                .iter()
                .any(|(_, d)| d.aspects.terminal.as_ref().is_some_and(|t| t.strip == device.id))
            {
                unused.push(*e);
            }
        }
        (unused, elsewhere)
    }
}

impl Whole {
    /// Cancels a pending keyboard move or drag before Delete acts on the selection (Delete deletes; the move is
    /// a gesture not yet committed, so it goes first).
    fn cancel_pending_move(&mut self) {
        if matches!(self.tools.tool.state(), "moving" | "dragging") {
            let _ = self.with_tool(|t, cx| t.on_event(&CanvasEvent::Escape, cx));
            self.tools.overlay = crate::tools::Overlay::default();
            self.tools.preview = None;
        }
    }
}
