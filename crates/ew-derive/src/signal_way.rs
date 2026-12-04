// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The way of a traced signal (doc 10-window "Following a signal", doc 10 §3.5): from a channel's pin on its card
//! through its wires, the terminals it passes and its cable cores to the pin of the device it ends at. A query of
//! what is drawn, nothing stored.

use std::collections::{BTreeMap, VecDeque};

use ew_ids::Id;
use ew_schema::{Channel, Conductor, Connection, Device};

use crate::{CpRef, PlcRows, Q, WireRecordSet, stations};

/// One station of a signal's way, in the order of the way from the card.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum WayStation {
    /// The channel at its pin on its card.
    Channel {
        /// The channel.
        channel: Id<Channel>,
        /// Its pin.
        pin: CpRef,
        /// Its address as printed (`I0.1`), empty without one.
        address: String,
    },
    /// A wire, by its carrier connection, with its printed number.
    Wire {
        /// The wire's carrier connection.
        wire: Id<Connection>,
        /// Its printed number, `None` without one.
        number: Option<String>,
    },
    /// A terminal the signal passes, at the clamp it enters by.
    Terminal {
        /// The clamp.
        pin: CpRef,
    },
    /// A cable's core.
    Core {
        /// The core's carrier connection.
        wire: Id<Connection>,
        /// The core.
        core: Id<Conductor>,
    },
    /// The device the signal ends at, at its pin.
    Device {
        /// The pin.
        pin: CpRef,
    },
}

/// The way of every traced channel whose pin and target pin a chain of wires and passed terminals joins, by channel.
pub fn signal_ways(q: &Q) -> BTreeMap<Id<Channel>, Vec<WayStation>> {
    let records = q.get::<WireRecordSet>(());
    // The wires at each CP: (the record's index, the CP at its other end).
    let mut at: BTreeMap<CpRef, Vec<(usize, CpRef)>> = BTreeMap::new();
    for (i, r) in records.iter().enumerate() {
        let [a, b] = r.wire.ends;
        at.entry(a.cp).or_default().push((i, b.cp));
        at.entry(b.cp).or_default().push((i, a.cp));
    }
    let mut out = BTreeMap::new();
    for station in stations(q) {
        for row in q.get::<PlcRows>(station).iter() {
            let (Some(start), Some(end)) = (row.cp, row.target_pin) else {
                continue;
            };
            // A channel bound to a coil of its own card (a valve terminal's) is Channel and Device: an empty walk.
            let Some(steps) = walk(q, &at, start, end, &row.passed) else {
                continue;
            };
            let mut way = vec![WayStation::Channel {
                channel: row.channel,
                pin: start,
                address: crate::channel_address(&row.address)
                    .unwrap_or_default()
                    .to_owned(),
            }];
            for step in steps {
                way.push(match step {
                    Step::Wire(i) => {
                        let r = &records[i];
                        match r.wire.core {
                            Some(core) => WayStation::Core {
                                wire: r.wire.id,
                                core,
                            },
                            None => WayStation::Wire {
                                wire: r.wire.id,
                                number: r.number.clone(),
                            },
                        }
                    }
                    Step::Through(pin) => WayStation::Terminal { pin },
                });
            }
            way.push(WayStation::Device { pin: end });
            out.insert(row.channel, way);
        }
    }
    out
}

/// The ways a thing lies on (doc 10-window "Following a signal"): a channel's, a passed terminal's or the target
/// device's (`device`), or a wire's or a core's by a connection of it (`connection`).
pub fn ways_of(
    q: &Q,
    device: Option<Id<Device>>,
    connection: Option<Id<Connection>>,
    channel: Option<Id<Channel>>,
) -> Vec<Vec<WayStation>> {
    let records = q.get::<WireRecordSet>(());
    let device_of = |pin: &CpRef| q.functions().get(pin.function).and_then(|f| f.device);
    let carries = |wire: &Id<Connection>| {
        connection.is_some_and(|c| {
            records
                .iter()
                .find(|r| r.wire.id == *wire)
                .is_some_and(|r| r.wire.constituents.contains(&c))
        })
    };
    signal_ways(q)
        .into_values()
        .filter(|way| {
            way.iter().any(|s| match s {
                WayStation::Channel { channel: c, .. } => channel == Some(*c),
                WayStation::Terminal { pin } | WayStation::Device { pin } => {
                    device.is_some() && device_of(pin) == device
                }
                WayStation::Wire { wire, .. } | WayStation::Core { wire, .. } => carries(wire),
            })
        })
        .collect()
}

/// A step of a walk: along a wire record, or through a terminal from one clamp to another.
enum Step {
    Wire(usize),
    Through(CpRef),
}

/// The shortest walk from `start` to `end` along wires and through the terminals `passed` (from one clamp of a
/// terminal to another of its function), as its steps; `None` where none joins them.
fn walk(
    q: &Q,
    at: &BTreeMap<CpRef, Vec<(usize, CpRef)>>,
    start: CpRef,
    end: CpRef,
    passed: &[CpRef],
) -> Option<Vec<Step>> {
    let through: Vec<_> = passed.iter().map(|p| p.function).collect();
    let mut came: BTreeMap<CpRef, (CpRef, Option<usize>)> = BTreeMap::from([(start, (start, None))]);
    let mut queue = VecDeque::from([start]);
    while let Some(cp) = queue.pop_front() {
        if cp == end {
            break;
        }
        let mut next: Vec<(CpRef, Option<usize>)> = at
            .get(&cp)
            .into_iter()
            .flatten()
            .map(|(i, o)| (*o, Some(*i)))
            .collect();
        if through.contains(&cp.function) {
            next.extend(
                q.get::<crate::FunctionCps>(cp.function)
                    .iter()
                    .filter(|c| c.idx != cp.idx)
                    .map(|c| {
                        (
                            CpRef {
                                function: cp.function,
                                idx: c.idx,
                            },
                            None,
                        )
                    }),
            );
        }
        for (n, by) in next {
            if let std::collections::btree_map::Entry::Vacant(e) = came.entry(n) {
                e.insert((cp, by));
                queue.push_back(n);
            }
        }
    }
    came.get(&end)?;
    let mut steps = Vec::new();
    let mut cp = end;
    while cp != start {
        let (from, by) = came[&cp];
        steps.push(match by {
            Some(i) => Step::Wire(i),
            None => Step::Through(from),
        });
        cp = from;
    }
    steps.reverse();
    Some(steps)
}
