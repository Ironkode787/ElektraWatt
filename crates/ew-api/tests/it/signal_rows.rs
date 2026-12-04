// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Signal group of Properties (doc 10-window "Following a signal"): the sample's traced input from -104B1 shows
//! the same way, Channel, Wire, Terminal, Cable core, Device, from each of its stations, the selected one plain.

use crate::common;

use ew_api::Session;
use ew_api::output::{RowValue, Uuid};

/// The Signal rows of the Properties of `targets`: (row key, text, whether it is a link), in order.
fn signal(s: &Session, targets: &[Uuid]) -> Vec<(String, String, bool)> {
    let sheet = s.property_sheet(targets);
    sheet
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .filter(|r| r.key.contains("/derived.signal."))
        .map(|r| {
            let text = match &r.value {
                RowValue::One { text, .. } => text.clone(),
                _ => String::new(),
            };
            let link = matches!(r.ty.inner(), ew_api::output::FieldType::Link { .. });
            (r.key.clone(), text, link)
        })
        .collect()
}

#[test]
fn a_traced_signal_shows_its_way_from_each_station() {
    let s = common::sample();
    let q = s.query();
    let ways = ew_derive::signal_ways(&q);
    // The way through a terminal and a cable core: the sensor's input on 104.
    let (channel, way) = ways
        .iter()
        .find(|(_, w)| {
            w.iter()
                .any(|x| matches!(x, ew_derive::WayStation::Terminal { .. }))
                && w.iter().any(|x| matches!(x, ew_derive::WayStation::Core { .. }))
        })
        .map(|(c, w)| (*c, w.clone()))
        .expect("a traced signal through a terminal and a core");
    let device_of = |pin: &ew_derive::CpRef| q.functions().get(pin.function).and_then(|f| f.device).unwrap();
    let mut from: Vec<Uuid> = vec![channel.as_uuid()];
    for station in &way {
        match station {
            ew_derive::WayStation::Terminal { pin } | ew_derive::WayStation::Device { pin } => {
                from.push(device_of(pin).as_uuid());
            }
            ew_derive::WayStation::Wire { wire, .. } | ew_derive::WayStation::Core { wire, .. } => {
                from.push(wire.as_uuid());
            }
            ew_derive::WayStation::Channel { .. } => {}
        }
    }
    drop(q);
    let words = |rows: &[(String, String, bool)]| -> Vec<String> {
        rows.iter()
            .map(|(k, t, _)| format!("{} {t}", k.rsplit("derived.signal.").next().unwrap()))
            .collect()
    };
    let first = signal(&s, &[from[0]]);
    assert_eq!(
        words(&first),
        [
            "channel I0.1 · -104A1-A1:2",
            "wire 104.5",
            "terminal -X1041:2/a",
            "cable_core -104W1 BK",
            "device -104B1:14"
        ],
        "{first:?}"
    );
    // From every station the same way, the row of what is selected plain and every other a link.
    for (k, target) in from.iter().enumerate() {
        let rows = signal(&s, &[*target]);
        assert_eq!(words(&rows), words(&first), "from station {k}");
        assert_eq!(
            rows.iter().filter(|r| !r.2).count(),
            1,
            "one plain row from station {k}: {rows:?}"
        );
        assert!(!rows[k].2, "the selected station {k} is plain: {rows:?}");
    }
}
