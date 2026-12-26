// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The commands of an end that goes into another part's port (doc 11 §2.8 rules 13 and 15): `fluid.tube.screw_in`
//! (`ScrewIn`) and `rep.turn_round` (`TurnRound`).

use std::collections::BTreeSet;

use ew_derive::{CpRef, Joint, NoTurn, Q, could_be_joint, line_port, port_to_port, turnable};
use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_model::EndpointKey;
use ew_schema::{
    Connection, ConnectionKind, Device, Endpoint, Function, FunctionKind, Kind, LengthSource, LibCopy,
    NumberSpec, Page, Part, Representation,
};
use ew_units::Orient2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;

/// The kind a fluid line drawn from `a` to `b` is stored with, and the joint it is (doc 11 §2.8 rule 11): a line that
/// is a joint stores no tube part, so that the tube chosen in the Tube tool does not make a tube of it. A length, a
/// size or a number the caller gives does.
pub(super) fn drawn_kind(
    tx: &mut TxBuilder<'_>,
    line: &Connection,
) -> Result<(ConnectionKind, Option<Joint>), CmdError> {
    let ConnectionKind::Fluid(fluid) = &line.kind else {
        return Ok((line.kind.clone(), None));
    };
    let mut bare = fluid.clone();
    bare.tube.part = None;
    let bare = Connection {
        kind: ConnectionKind::Fluid(bare),
        ..line.clone()
    };
    let joint = ew_derive::port_mounted(&Q::new(tx.planning_model()?), &bare);
    Ok(match joint {
        Some(_) => (bare.kind, joint),
        None => (line.kind.clone(), None),
    })
}

/// Records the notice of a joint just drawn (rule 11): "-201R1 is screwed into port A of -201M1: no tube.", with the
/// tags the devices have once the step is numbered.
pub(super) fn say_joint(tx: &mut TxBuilder<'_>, joint: Joint) -> Result<(), CmdError> {
    let q = Q::new(tx.planning_model()?);
    let port = ew_derive::port_name(&q, joint.port);
    let (Some(goes), Some(on)) = (
        ew_derive::port_device(&q, joint.end),
        ew_derive::port_device(&q, joint.port),
    ) else {
        return Ok(());
    };
    tx.notice_named(move |tx| {
        let device = |d: Id<Device>| crate::words::device(tx, d);
        Some(ew_derive::joint_words(
            joint.pushed,
            device(goes),
            port.clone(),
            device(on),
        ))
    });
    Ok(())
}

/// Takes the fittings of `ends` (a line and whether its end a) off and says which, in one notice (rules 13 and 15): the
/// command that calls it made an end that takes none of them.
fn take_fittings_off(tx: &mut TxBuilder<'_>, ends: &[(Id<Connection>, bool)]) -> Result<(), CmdError> {
    let mut taken = Vec::new();
    for (id, at_a) in ends {
        let line = tx.require::<Connection>(*id)?;
        let ConnectionKind::Fluid(fluid) = &line.kind else {
            continue;
        };
        let (fitting, end) = if *at_a {
            (&fluid.fitting_a, &line.a)
        } else {
            (&fluid.fitting_b, &line.b)
        };
        let Some(part) = fitting else {
            continue;
        };
        let number = (tx.get::<LibCopy<Part>>(part.copy))
            .map_or_else(String::new, |p| p.item.part_number.as_str().to_owned());
        let q = Q::new(tx.planning_model()?);
        let at = EndpointKey::of(end)
            .and_then(CpRef::of)
            .map_or_else(String::new, |at| ew_derive::cp_label(&q, at));
        taken.push(text!("notice-fitting-at", number, at));
        tx.update::<Connection>(*id, |c| {
            if let ConnectionKind::Fluid(line) = &mut c.kind {
                *(if *at_a {
                    &mut line.fitting_a
                } else {
                    &mut line.fitting_b
                }) = None;
            }
        })?;
    }
    if !taken.is_empty() {
        let list = crate::words::and_list(taken.into_iter().map(TextArg::from).collect());
        tx.notice(text!("notice-fittings-taken-off", list));
    }
    Ok(())
}

/// The ends of the lines at function `f` whose fitting does not go there (rule 15), each as its line and whether its
/// end a: one that does not go with the port its end is at, and every one of a line that is a joint without them.
fn fittings_astray(q: &Q, f: Id<Function>) -> Vec<(Id<Connection>, bool)> {
    let mut lines: Vec<Id<Connection>> = (q.get::<ew_derive::FunctionCps>(f).iter())
        .flat_map(|c| q.idx().connections_at_cp(f, c.idx).collect::<Vec<_>>())
        .collect();
    lines.sort();
    lines.dedup();
    let mut out = Vec::new();
    for id in lines {
        let Some(line) = q.connections().get(id) else {
            continue;
        };
        let ConnectionKind::Fluid(fluid) = &line.kind else {
            continue;
        };
        let joint = !ew_derive::own_tube(line) && could_be_joint(q, line).is_some();
        for (at_a, end, fitting) in [
            (true, &line.a, &fluid.fitting_a),
            (false, &line.b, &fluid.fitting_b),
        ] {
            let astray = || {
                let part = q.parts().get(fitting.as_ref()?.copy)?;
                let (at, port) = line_port(q, EndpointKey::of(end)?)?;
                let fitting = ew_derive::fitting_data(&part.item)?;
                Some(at.function == f && ew_derive::fitting_misfit(fitting, &port).is_some())
            };
            if fitting.is_some() && (joint || astray() == Some(true)) {
                out.push((id, at_a));
            }
        }
    }
    out
}

/// Tube `c` in words: its number, else its two ends.
fn tube_words(tx: &TxBuilder<'_>, q: &Q, c: &Connection) -> TextArg {
    let tag = ew_derive::tube_tag(q, c.id);
    if tag.is_empty() {
        super::fluid::line_words(tx, c).into()
    } else {
        tag.into()
    }
}

/// Why fluid line `c` cannot be screwed in (rule 13), on `q`; `None` where it can.
fn no_joint(tx: &TxBuilder<'_>, q: &Q, c: &Connection) -> Option<Text> {
    if could_be_joint(q, c).is_some() {
        return None;
    }
    let ends: Vec<Option<_>> = [&c.a, &c.b]
        .map(|e| line_port(q, EndpointKey::of(e)?))
        .into_iter()
        .collect();
    if !ends.iter().flatten().any(|(_, end)| end.goes_in()) {
        return Some(text!("refusal-screw-in-neither", tube_words(tx, q, c)));
    }
    if let Some([a, b]) = port_to_port(q, c) {
        return Some(ew_derive::both_go_in(q, &a, &b));
    }
    let over = |e: &Endpoint| {
        matches!(e, Endpoint::Cp(f, _)
            if (q.functions().get(*f)).is_some_and(|f| matches!(f.kind, FunctionKind::Ip(_))))
    };
    Some(if over(&c.a) || over(&c.b) {
        text!("refusal-screw-in-two-pages", tube_words(tx, q, c))
    } else {
        text!("refusal-screw-in-not-port-to-port", tube_words(tx, q, c))
    })
}

/// `fluid.tube.screw_in` (`ScrewIn`, doc 11 §2.8 rule 13, Screw it in): makes tubes joints, each one end that goes into
/// the port at the other: clears the line's tube part and sizes, its length, a number of its own and its fittings,
/// which a notice names.
///
/// Refused, whole and in words: no line; a connection that is no fluid line; a line of whose ends neither goes in, or
/// both; one that runs through an interruption point, or not from a port of one device to a port of another.
/// Interactive, one undo step. Outcome: the first line.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScrewIn {
    /// The lines.
    #[schemars(with = "Vec<UuidS>")]
    pub lines: Vec<Id<Connection>>,
}

impl Command for ScrewIn {
    const NAME: &'static str = "fluid.tube.screw_in";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let lines = super::fluid::fluid_lines(tx, &self.lines)?;
        let q = Q::new(tx.base_model());
        for l in &lines {
            if let Some(why) = no_joint(tx, &q, &*tx.require::<Connection>(*l)?) {
                return tx.reject(why);
            }
        }
        let ends: Vec<_> = lines.iter().flat_map(|l| [(*l, true), (*l, false)]).collect();
        take_fittings_off(tx, &ends)?;
        for l in &lines {
            tx.update::<Connection>(*l, |c| {
                if let ConnectionKind::Fluid(line) = &mut c.kind {
                    line.tube = Default::default();
                    line.length = LengthSource::Missing;
                }
                if matches!(c.number, NumberSpec::Frozen(_)) {
                    c.number = NumberSpec::Unassigned;
                }
            })?;
        }
        Ok(Outcome::primary((Kind::Connection, lines[0].cast())))
    }
}

/// `rep.turn_round` (`TurnRound`, doc 11 §2.8 rule 15, Turn it round): a drawn device with two fluid ports turned half
/// round on the middle between them, so that each port stands where the other stood. The line at each port goes over to
/// the other, and with it a medium defined at the port and what closes it: no line moves, and what is set on a tube
/// stays on it. A fitting that does not go on the port that came to its end is taken off, and so are those of a line
/// that is now a joint; a notice names them. A text a person placed stays where it is on the page.
///
/// Refused in words: a symbol without exactly two ports; two ports that do not point away from each other; a device
/// drawn at more than one place, whose other symbol's lines would change ports. Interactive, one undo step. Outcome:
/// the representation.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TurnRound {
    /// The representation.
    #[schemars(with = "UuidS")]
    pub rep: Id<Representation>,
}

impl Command for TurnRound {
    const NAME: &'static str = "rep.turn_round";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let old = tx.require::<Representation>(self.rep)?;
        let (f, [(i, a), (k, b)]) = match turnable(&Q::new(tx.base_model()), &old) {
            Ok(t) => t,
            Err(why) => {
                let name = match old.functions.first().and_then(|f| tx.get::<Function>(*f)?.device) {
                    Some(d) => crate::words::device(tx, d),
                    None => crate::words::symbol(tx, self.rep).into(),
                };
                return tx.reject(match why {
                    NoTurn::Ports => text!("refusal-turn-round-ports", name),
                    NoTurn::Twice => text!("refusal-turn-round-twice", name),
                    NoTurn::Opposite => text!("refusal-turn-round-opposite", name),
                });
            }
        };
        let mut new = (*old).clone();
        new.orient = old.orient.then(Orient2::R180);
        // Half round on the middle of the two ports: a point p goes to a + b − p, the insertion point too.
        let grid = tx.require::<Page>(old.page)?.grid;
        let pos = crate::geometry::sub(a, old.pos).and_then(|d| crate::geometry::placed(grid, b, d));
        let kept = pos
            .ok()
            .map(|p| new.pos = p)
            .and_then(|()| super::device::keep_text_places(tx, &old, &mut new));
        if kept.is_none() {
            return tx.reject(text!(
                "refusal-rep-transform-cp-out-of-range",
                crate::words::symbol(tx, self.rep)
            ));
        }
        tx.put(new);
        let other = |x: u16| match x {
            x if x == i => k,
            x if x == k => i,
            x => x,
        };
        tx.move_cps(&BTreeSet::from([f]), &BTreeSet::new(), &|g, x| (g, other(x)))?;
        // What closes a port stays where it is on the page, as a line does.
        let was = tx.require::<Function>(f)?;
        let closure = |x: u16| was.cp_overrides.get(&x).and_then(|o| o.closure.clone());
        let (at_i, at_k) = (closure(i), closure(k));
        if at_i != at_k {
            super::fluid::set_closures(tx, f, vec![(i, at_k), (k, at_i)])?;
        }
        let astray = fittings_astray(&Q::new(tx.planning_model()?), f);
        take_fittings_off(tx, &astray)?;
        Ok(Outcome::primary((Kind::Representation, self.rep.cast())))
    }
}
