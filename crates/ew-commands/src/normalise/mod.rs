// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normalisers (ARCH §5.2 step 2; the registry is doc 06 §3.2): deterministic passes that add ops to the
//! transaction of the command that ran.
//!
//! The spine subset, in registry order within one pass ([`order`]):
//!
//! | # | ID | Effect |
//! |---|---|---|
//! | 0a | `page_slots` | Doc 03 §5 rule 5: a page of the transaction, or of a section of it, drops a structure slot that names the node its section gives, and a `none` where the section gives no node or the page has no section; no page changes the nodes it stands in |
//! | 14a⁰ | `part_numbers` | Doc 12 §2.3, EW-INV-027: a device that is new or changed gives each part use without a number whose copy an earlier use without a number holds the lowest free added-part number, in the order of the uses, whichever command made it; it runs before every normaliser that reads a device's parts |
//! | 1 | `valve_functions` | N-FL-1: a device that is new or whose parts changed and that has a valve part (a fluid section with solenoids) gets the valve function and one coil function per coil entry of the part's template; a coil function of an old part is removed, its channel unbound; the valve function is never replaced |
//! | 0 | `plc_aspects` | N0: a device that gains a part with a PLC section and carries neither PLC aspect gets `plc_module` or `plc_station` from the section's role (a station whose part maps solenoids to valve positions is a valve terminal); the first station creates the configuration project `PLC<n>`, a module without a station is attached to the project's only station that is no valve terminal, and so are the modules that waited for one when the first station arrives |

//! | 3 | `channel_instantiation` | N1: a module whose part uses changed has its `plc_module.part_use` follow the use it named (cleared, with a notice, where that use left); a new module, or a device that gained the `plc_module` aspect or changed its parts, gets the channels of its part data with v5 IDs and the part's channel kind (doc 10 §3.3; surplus channels stay until `plc.set_module_part` removes them after its preview) |
//! | 3a | `sensor_marks` | N-FL-6: a new `senses` link draws its sensor's mark at its actuator's main representation, or moves it there from another page; the marks of an actuator whose main representation the transaction changed follow it by the same distance, or to their derived place when it turned, was exchanged or changed page (doc 11 §3.4 rules 3 and 4) |
//! | 3b | `lost_mounts` | A sensor that loses its mount and stays keeps the place it stood in: the structure it took from its actuator becomes its own slots, where it differs from its page's (doc 11 §3.4 rule 14) |
//! | 4 | `online_numbering` | Gives a placed numbered device without a counter the next free counter of its page scope, and a device whose page-based tag collides (after a move of its main representation) the next free one (FR-NUM-007, FR-NUM-029) |
//! | 7 | `connection_split` | A new representation whose two CPs lie on one segment of a connection's route splits that connection (FR-CON-008, doc 06 §5.3) |
//! | 8 | `junction_cleanup` | A junction left with two connections dissolves into one; with one, it is removed together with that connection; with none, it is removed (CI-04) |
//! | 8a | `own_values` | A transaction that changed the wiring puts every wire's own values (doc 13 §2.3) back with its wire, from the states before and after: a wire with the same two clamps keeps its values; a wire cut or joined keeps what divides and each end with its clamp, but no typed length; each value stands once, where the wire reads it; the way the layout stored for a wire with the same two clamps is named by its carrier now |
//! | 12 | `wire_numbering` | A transaction that changed the wiring or brought a wire to another page stores each wire's number on its carrier (doc 08 §5.3): a wire keeps its number through edits, a cut keeps it on the From part, a join keeps a number of one's own else the lower, a wire that arrives keeps its counter where free, and a new wire takes one above the highest counter of its page |
//! | 12a⁰ | `tube_values` | N-FL-7: a tube's own values (its typed length, its tube, its line kind, a number of one's own, the fittings at its ends) follow the tube over its lines, from the tubes before and after: a value changed on one line is the tube's, a line that goes leaves them to the lines that stay, a joined tube has the sum of typed lengths only, a cut one none; what goes is said (doc 11 §4.2) |
//! | 12a | `tube_tags` | N-FL-5: under the line-tag scheme `page_counter`, a fluid line of the transaction without a counter, or with one another fluid line of its page holds, gets the lowest free counter of its page; without a scheme a new fluid line has none. A tube drawn again between the connection points of one of the last released revision gets its number back, and that revision's numbers go to no other tube (doc 11 §4.2) |
//! | 12b | `port_opening` | N-FL-8: a fluid line of the transaction takes the plug or silencer off each closed port it joins, with a notice (doc 11 §8.4 rule 11) |
//! | 13 | `solenoid_binding` | N2: a valve added to or moved within a module whose part has a solenoid-position map, or a new channel of such a module, binds the declared coil to the channel the map assigns when both are free (doc 10 §3.3, FR-PLC-051) |
//! | 14 | `module_pin_binding` | N3: a new unbound channel of a module whose part has a channel → pin map binds the module pin (doc 10 §3.3) |
//! | 14a | `bus_ports` | N5: a device that is new or whose bus part (the first part use with a `bus` section with ports) changed, or a bus-port function new to or moved onto a device with a bus part, gives the part's uncarried ports to the device's port-less bus-port functions in list and ID order: address `not_applicable` for a passive port, else `tbd`, no nets; it never rewrites a port, and a carried port that disagrees with the part gives a notice |
//! | 14a' | `stale_choices` | Doc 07 §3.3 rule 8: a device whose parts changed (or that is new) drops the accessory choices whose accessory none of its parts names any more, and so does the strip of a terminal whose parts changed, for its terminals' parts: every way of changing a device's parts (`part.assign`, `fields.set` of `parts` from the Parts row or the strip editor's Part cell) passes it |
//! | 14a''' | `part_placements` | Doc 07 §3.3, §5.11, FR-LAY-007: a device whose parts changed has its placements follow them, whichever command changed them: where one copy left and one joined, a placement that named the one names the other; on a rail a part the rail no longer takes is unplaced, a changed footprint keeps its edge towards the rail's start, and a wider one pushes the items after it as a growing strip does (several changed on one rail in the rail's order, an item between two pushed by the first and pushing the second), with a notice where the rail cannot make room (by how much it grew, and what the rail has free after it or the locked item in the way, judged in rail order on the rail as it stood) |
//! | 14a''''' | `terminal_levels` | Doc 08 §6.3: a terminal that was there before and whose parts' levels changed (another part, or its copy changed) has its levels follow them: more levels are numbered on above every number its strip uses (`number_levels`, the rule `terminal.insert` numbers a block by), fewer drop those above, refused where one that goes has a wire on it; a notice says it |
//! | 14a'''' | `part_functions` | Doc 07 §5.11: a device whose part is replaced by one drawn otherwise is drawn as its new part draws it, whichever command replaced it: a function the old part drew takes its piece of the new one (`ew_derive::pieces_after`) with that piece's FnDef, what is attached at a pin of the same name stays there, and its symbols are exchanged for those that draw the new FnDef; one with no piece left goes where it is neither drawn nor wired, else it stays as drawn with its pins, with a notice; a wired pin the new part lacks, or no symbol to draw it with, keeps it as it was, with a notice; a replacement of the same FnDef, or a changed copy, that would leave something on no pin is refused; a pin name the program gave goes when the function's part names its pins otherwise than before, and what would then print the same is numbered on |
//! | 14a''''' | `cable_cores` | Doc 08 §7.2: a cable that was there before and whose own part is another, or whose part's cores changed, takes that part's cores (a renamed core keeps its wires at its place), whichever command made the change; refused where a part has too few cores for the cable's wires; a notice per cable says it |
//! | 14a'' | `stale_hole_choices` | Doc 12 §2.2: a placement whose realised part has other holes (its placement, its device or its part's copy changed) drops its hole choices that answer its pattern by index, a carrier whose path's pieces have other lengths drops its choices; a placement's choice that names its part's hole stays |
//! | 14b | `bus_nets` | N6: a new or changed `Bus` line between two ports of one bus system puts them in one logical net: the net one of them names, else a new net named for the bus system with the master or controller port as its master; it never changes a net a port names |
//! | 16 | `drives_link` | N-FL-4: a new fluid line whose fluid net holds a valve's working port and the consumer port of exactly one other device outside the valve's parent chain links the valve to that device (`drives`), unless the valve has a `drives` link |
//! | 18 (doc 06) | `ip_form` | An interruption point drawn with one of EW's arrow forms whose direction changed takes the twin form of its new direction, unturned; a project without the twin refuses the change |
//! | 18a | `bound_texts` | A text of a symbol (`of`, doc 06 §3.8) that the transaction did not change takes the displacement and the page of its representation when the transaction moved it |
//! | 18b | `bond_wires` | A bond whose wire ran between its two ends before the transaction and no longer does after it (a split, an end moved or reconnected, a join) is removed, with a notice that says so; a re-routed wire keeps it |
//! | 18c | `kept_texts` | A symbol the transaction draws another way (turned, mirrored, its variant, symbol or outline changed, its symbol's drawing or its page's grid changed), or that is new on a page that was there before, loses the places the program kept for its texts, which are placed anew; a symbol on a page the transaction makes keeps them (doc 06a §5.5 rule 4) |
//! | 18 | `revision_ensure_open` | `revision.ensure_open`: a content edit in a project with a released revision and no open one adds the open revision with the next label and the ID `v5(latest released, "next")` (doc 15 §5.3) |
//!
//! A pass runs every normaliser in order; a normaliser whose input another one creates later in the same
//! pass sees it in the next pass. The pipeline runs passes until one changes nothing. [`MAX_PASSES`]
//! counts **productive** passes: up to three passes may change something, then a confirming pass
//! must change nothing; a fourth productive pass is non-convergence, a bug
//! ([`crate::CmdError::Internal`]). Every normaliser breaks ties by ID and is idempotent on its own
//! output.

pub(crate) mod bond_wires;
mod bound_texts;
mod bus_nets;
pub(crate) mod bus_ports;
pub(crate) mod cable_cores;
pub(crate) mod channel_instantiation;
mod connection_split;

mod drives_link;
pub(crate) mod ip_form;
mod junction_cleanup;
mod kept_texts;
mod lost_mounts;
pub(crate) mod module_pin_binding;
mod online_numbering;
mod own_values;
mod page_slots;
pub(crate) mod part_functions;
pub(crate) mod part_numbers;
mod part_placements;
pub(crate) mod plc_aspects;
mod port_opening;
mod revision_ensure_open;
mod sensor_marks;
mod solenoid_binding;
mod stale_choices;
mod stale_hole_choices;
mod steps_on_open;
mod terminal_levels;
mod tube_tags;
mod tube_values;
pub(crate) mod valve_functions;
mod wire_numbering;

pub use bond_wires::BondWires;
pub use bound_texts::BoundTexts;
pub use bus_nets::BusNets;
pub use bus_ports::BusPorts;
pub use cable_cores::CableCores;
pub use channel_instantiation::ChannelInstantiation;
pub(crate) use connection_split::branch_split_plan;
pub use connection_split::{ConnectionSplit, split_connection};

pub use drives_link::DrivesLink;
pub use ip_form::IpForm;
pub use junction_cleanup::JunctionCleanup;
pub use kept_texts::KeptTexts;
pub use lost_mounts::LostMounts;
pub use module_pin_binding::ModulePinBinding;
pub use online_numbering::OnlineNumbering;
pub use own_values::OwnValues;
pub use page_slots::PageSlots;
pub use part_functions::PartFunctions;
pub use part_numbers::PartNumbers;
pub use part_placements::PartPlacements;
pub use plc_aspects::PlcAspects;
pub use port_opening::PortOpening;
pub use revision_ensure_open::RevisionEnsureOpen;
pub use sensor_marks::SensorMarks;
pub use solenoid_binding::SolenoidBinding;
pub use stale_choices::StaleChoices;
pub use stale_hole_choices::StaleHoleChoices;
pub use steps_on_open::steps_on_open;
pub(crate) use terminal_levels::used_on_strip;
pub use terminal_levels::{LEVEL_NOTICE, TerminalLevels, number_levels};
pub use tube_tags::TubeTags;
pub use tube_values::TubeValues;
pub use valve_functions::ValveFunctions;
pub use wire_numbering::{WireNumbering, number_on_open};

use crate::error::CmdError;
use crate::tx::TxBuilder;

/// One normaliser of the registry.
pub trait Normaliser: Send + Sync {
    /// The stable ID (`online_numbering`).
    fn id(&self) -> &'static str;

    /// One run over the transaction; returns whether it changed anything. Must be idempotent: a second
    /// run on its own output changes nothing.
    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError>;
}

/// The registry order within one pass: the IDs of [`registry`], in its order.
pub fn order() -> Vec<&'static str> {
    registry().iter().map(|n| n.id()).collect()
}

/// The maximum number of productive passes (passes that change something); one confirming pass follows.
pub const MAX_PASSES: usize = 3;

/// The normalisers in registry order.
pub fn registry() -> Vec<Box<dyn Normaliser>> {
    vec![
        Box::new(PageSlots),
        Box::new(PartNumbers),
        Box::new(ValveFunctions),
        Box::new(PlcAspects),
        Box::new(ChannelInstantiation),
        Box::new(SensorMarks),
        Box::new(LostMounts),
        Box::new(OnlineNumbering),
        Box::new(ConnectionSplit),
        Box::new(JunctionCleanup),
        Box::new(OwnValues),
        Box::new(WireNumbering),
        Box::new(TubeValues),
        Box::new(TubeTags),
        Box::new(PortOpening),
        Box::new(SolenoidBinding),
        Box::new(ModulePinBinding),
        Box::new(BusPorts),
        Box::new(StaleChoices),
        Box::new(PartPlacements),
        Box::new(TerminalLevels),
        Box::new(PartFunctions),
        Box::new(CableCores),
        Box::new(StaleHoleChoices),
        Box::new(BusNets),
        Box::new(DrivesLink),
        Box::new(IpForm),
        Box::new(BoundTexts),
        Box::new(BondWires),
        Box::new(KeptTexts),
        Box::new(RevisionEnsureOpen),
    ]
}

/// Runs passes of `normalisers` until one changes nothing; returns the number of passes run, the
/// confirming one included (1 when the command's output was already normal, at most
/// `MAX_PASSES + 1`).
pub fn normalise(tx: &mut TxBuilder<'_>, normalisers: &[Box<dyn Normaliser>]) -> Result<usize, CmdError> {
    let command = tx.source();
    let mut productive = 0;
    let result = loop {
        let mut changed = false;
        for n in normalisers {
            tx.set_source(n.id());
            match n.run(tx) {
                Ok(c) => changed |= c,
                Err(e) => {
                    tx.set_source(command);
                    return Err(e);
                }
            }
        }
        if !changed {
            break Ok(productive + 1);
        }
        productive += 1;
        if productive > MAX_PASSES {
            break Err(CmdError::internal(format!(
                "normalisers did not converge: {productive} passes after `{command}` changed something \
                 (at most {MAX_PASSES} may)"
            )));
        }
    };
    tx.set_source(command);
    result
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A normaliser that reports a change on its first `productive` runs, then none.
    struct Flaky {
        productive: usize,
        runs: AtomicUsize,
    }

    impl Normaliser for Flaky {
        fn id(&self) -> &'static str {
            "flaky"
        }

        fn run(&self, _tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
            Ok(self.runs.fetch_add(1, Ordering::Relaxed) < self.productive)
        }
    }

    fn passes(productive: usize) -> Result<usize, CmdError> {
        let project = serde_json::from_str(
            r#"{"id":"7f0c2a91-5d3e-7b48-9a61-0e2f4c8d1b37","derivation_profile":"2027.1"}"#,
        )
        .expect("project");
        let model = ew_model::Model::new(project);
        let mut ids = ew_ids::SystemSource;
        let mut tx = TxBuilder::new(&model, &mut ids);
        tx.set_source("test.command");
        let normalisers: Vec<Box<dyn Normaliser>> = vec![Box::new(Flaky {
            productive,
            runs: AtomicUsize::new(0),
        })];
        let result = normalise(&mut tx, &normalisers);
        assert_eq!(tx.source(), "test.command", "the command's source is restored");
        result
    }

    /// `MAX_PASSES` counts productive passes; one confirming pass follows them.
    #[test]
    fn max_passes_counts_productive_passes_and_one_confirming_pass() {
        assert_eq!(passes(0).expect("normal"), 1);
        assert_eq!(passes(1).expect("one productive pass"), 2);
        assert_eq!(
            passes(MAX_PASSES).expect("three productive passes"),
            MAX_PASSES + 1
        );
        let err = passes(MAX_PASSES + 1).expect_err("a fourth productive pass is non-convergence");
        assert!(matches!(err, CmdError::Internal { .. }), "{err:?}");
    }
}
