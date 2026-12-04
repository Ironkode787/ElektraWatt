// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Signal group of Properties (doc 10-window "Following a signal"): the sample's traced input from -104B1 shows
//! the same way, Channel, Wire, Terminal, Cable core, Device, from each of its stations, the selected one plain.

use crate::common;

use ew_api::Session;
use ew_api::output::{RowValue, Uuid};
use serde_json::json;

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

/// A device that ends several traced signals shows each way under its own heading, "Signal <address>", in the order of
/// the channels' addresses whatever the IDs, each way's rows under it with the selected device plain.
#[test]
fn a_device_that_ends_several_signals_shows_each_in_address_order() {
    // The sample's sensor that ends a traced signal takes a second one: a channel of the same card that no wire leaves,
    // wired to the pin the first ends at.
    let mut s = common::sample();
    let (a, b) = {
        let q = s.query();
        let ways = ew_derive::signal_ways(&q);
        let wired = |pin: &ew_derive::CpRef| {
            q.idx()
                .connected_cps_of_function(pin.function)
                .iter()
                .any(|(i, c)| *i == pin.idx && !c.is_empty())
        };
        // The sensor's way through a terminal and a cable core: its channel's module and the pin it ends at.
        let (channel, end) = ways
            .iter()
            .find(|(_, w)| w.iter().any(|x| matches!(x, ew_derive::WayStation::Core { .. })))
            .and_then(|(c, w)| match w.last() {
                Some(ew_derive::WayStation::Device { pin }) => Some((*c, *pin)),
                _ => None,
            })
            .expect("a traced signal through a cable core");
        let rows: Vec<ew_derive::PlcRow> = ew_derive::stations(&q)
            .into_iter()
            .flat_map(|st| {
                q.get::<ew_derive::PlcRows>(st)
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .collect();
        let module = rows
            .iter()
            .find(|r| r.channel == channel)
            .expect("its row")
            .module;
        let free_channel = rows
            .iter()
            .filter(|r| r.module == module)
            .find_map(|r| r.cp.filter(|cp| r.target_pin.is_none() && !wired(cp)))
            .expect("a channel of the module no wire leaves");
        let free_pin = end;
        (free_channel, free_pin)
    };
    let page = s
        .query()
        .idx()
        .reps_of_function(a.function)
        .find_map(|r| s.query().reps().get(r).map(|x| x.page))
        .expect("the channel's page");
    let end = |c: ew_derive::CpRef| json!({"cp": {"function": c.function.to_string(), "idx": c.idx}});
    s.execute(&ew_api::AnyCommand {
        name: "connection.draw".into(),
        params: json!({"a": end(a), "b": end(b), "page": page.to_string()}),
    })
    .expect("the second signal wired");
    let q = s.query();
    let mut ends: std::collections::BTreeMap<Uuid, Vec<String>> = std::collections::BTreeMap::new();
    for way in ew_derive::signal_ways(&q).values() {
        let (
            Some(ew_derive::WayStation::Channel { address, .. }),
            Some(ew_derive::WayStation::Device { pin }),
        ) = (way.first(), way.last())
        else {
            continue;
        };
        if let Some(d) = q.functions().get(pin.function).and_then(|f| f.device) {
            ends.entry(d.as_uuid()).or_default().push(address.clone());
        }
    }
    drop(q);
    let (device, mut addresses) = ends
        .into_iter()
        .find(|(_, a)| a.len() > 1)
        .expect("a device of the sample that ends two traced signals");
    addresses.sort_by_cached_key(|a| ew_mltext::natural_key(a));
    let sheet = s.property_sheet(&[device]);
    let rows: Vec<&ew_api::output::PropRow> = sheet
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .filter(|r| r.key.contains("/derived.signal"))
        .collect();
    let headings: Vec<String> = rows
        .iter()
        .filter(|r| r.depth == 0)
        .map(|r| match &r.value {
            RowValue::One { json, .. } => json["address"].as_str().unwrap_or_default().to_owned(),
            _ => String::new(),
        })
        .collect();
    assert_eq!(headings, addresses, "one heading per signal, in address order");
    for k in 0..addresses.len() {
        let under: Vec<_> = rows
            .iter()
            .filter(|r| r.key.contains(&format!("/derived.signal[{k}].")))
            .collect();
        assert!(under.iter().all(|r| r.depth == 1), "{under:?}");
        let plain = under
            .iter()
            .filter(|r| !matches!(r.ty.inner(), ew_api::output::FieldType::Link { .. }))
            .count();
        assert_eq!(plain, 1, "the selected device plain in way {k}: {under:?}");
    }
}
