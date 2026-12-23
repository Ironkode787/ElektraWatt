// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The arms of an end that goes into another part's port (doc 11 §2.8): a column whose flow controls screw into the
//! cylinder, a tube of its own at such an end, and the two commands that put one right.

use super::*;

/// A length of its own for a tube, in nanometres (300 mm).
const TUBE: i64 = 300_000_000;

/// `valve.drive` for each valve of the sample that can drive one more column, with a flow control of the starter whose
/// port says External thread, as the Drive card composes it with its library documents.
fn columns() -> &'static [Value] {
    static COLUMNS: OnceLock<Vec<Value>> = OnceLock::new();
    COLUMNS.get_or_init(|| {
        let mut session = crate::command_fuzz::open_session_with(1, ew_api::MemoMode::On);
        let part = |number: &str| {
            let offers = session.drive_offers("en");
            let offer = offers.iter().find(|o| o.words.ends_with(number));
            offer
                .map(|o| ew_ids::Id::from_uuid(o.part))
                .expect("a starter part")
        };
        let choice = ew_api::commands::DriveValve {
            actuator: Some(part("EW-GEN-CYL-1")),
            speed: ew_api::commands::SpeedParam::FlowControls,
            speed_part: Some(part("EW-GEN-FCV-2")),
            ..Default::default()
        };
        let mut valves: Vec<ew_ids::Id<ew_schema::Device>> = session.query().devices().ids().collect();
        valves
            .retain(|v| session.is_drive_valve(v.as_uuid()) && session.drive_blocker(v.as_uuid()).is_none());
        (valves.into_iter())
            .filter_map(|valve| {
                let cmd = session.drive_command(ew_api::commands::DriveValve {
                    valve: Some(valve),
                    ..choice.clone()
                });
                Some(cmd.ok()?.params)
            })
            .collect()
    })
}

/// `valve.drive`: a cylinder with a flow control screwed into each port, drawn from a free valve; in words: a valve that
/// drives one already.
pub(super) fn valve_drive(_: &Live, rng: &mut SplitMix64) -> Option<Step> {
    Some(Step::cmd("valve.drive", rng.pick(columns())?.clone()))
}

/// `fluid.tube.screw_in`: a tube with one end that goes into the port at the other made a joint; refused: a line that
/// does not exist; in words: a joint, a line none of whose ends goes in.
pub(super) fn fluid_tube_screw_in(live: &Live, rng: &mut SplitMix64) -> Option<Step> {
    let cmd = |line: Value| Step::cmd("fluid.tube.screw_in", json!({"lines": [line]}));
    match rng.below(6) {
        0 => Some(cmd(json!(rng.uuid())).refuse()),
        1 => Some(cmd(rng.pick(&live.connections)?.clone())),
        2 => Some(cmd(rng.pick(&live.joints)?.clone())),
        _ => Some(cmd(rng.pick(&live.screwable)?.clone())),
    }
}

/// `rep.turn_round`: a device with two ports that point away from each other turned round; refused: a representation
/// that does not exist; in words: any other device.
pub(super) fn rep_turn_round(live: &Live, rng: &mut SplitMix64) -> Option<Step> {
    let cmd = |rep: Value| Step::cmd("rep.turn_round", json!({"rep": rep}));
    match rng.below(6) {
        0 => Some(cmd(json!(rng.uuid())).refuse()),
        1 => Some(cmd(rng.pick(&live.reps)?.clone())),
        _ => Some(cmd(rng.pick(&live.turnable)?.clone())),
    }
}

/// A joint given a length, so that it is a tube of its own.
pub(super) fn setup_tube_at_an_end(live: &Live, rng: &mut SplitMix64) -> Option<Step> {
    let line = rng.pick(&live.joints)?;
    Some(Step::cmd(
        "fluid.length.set",
        json!({"lines": [line], "length": TUBE}),
    ))
}
