// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A copy and its paste keep what the copied records held (FT-2553): every record a step after a paste would make anew
//! with defaults comes with the copy. On each schematic page of the sample, copied whole and pasted on a new page: a
//! station's own module with its part use (the valve terminal -201K1 reading a module part a person imported, as the
//! row's -201K1 read DO-1, pasted as a station that read VTM-1), a station's role, every card's module, every channel
//! with what a person set on it, and the device links between the copied devices.

use std::collections::BTreeMap;

use crate::common;

use ew_api::{AnyCommand, Session};
use ew_derive::Q;
use ew_ids::{Id, Uuid};
use ew_schema::{Channel, Device, DeviceLink, Endpoint, Page, PageType};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) -> ew_api::Receipt {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Everything page `p` draws but its interruption points, whose sources a paste would give twice: its symbols, wires,
/// junctions, items and boxes.
fn content(q: &Q, p: Id<Page>) -> Vec<Uuid> {
    let ip = |f: &Id<ew_schema::Function>| {
        q.functions()
            .get(*f)
            .is_some_and(|f| matches!(f.kind, ew_schema::FunctionKind::Ip(_)))
    };
    q.idx()
        .reps_by_page(p)
        .filter(|r| q.reps().get(*r).is_some_and(|r| !r.functions.iter().any(ip)))
        .map(|r| r.as_uuid())
        .chain(q.idx().connections_by_page(p).map(|c| c.as_uuid()))
        .chain(q.idx().junctions_by_page(p).map(|j| j.as_uuid()))
        .chain(
            q.page_items()
                .iter()
                .filter(|(_, i)| i.page == p)
                .map(|(i, _)| i.as_uuid()),
        )
        .chain(
            q.structure_boxes()
                .iter()
                .filter(|(_, b)| b.page == p)
                .map(|(b, _)| b.as_uuid()),
        )
        .collect()
}

/// The devices page `p` draws, by the position and symbol of each representation that draws one.
fn drawn(q: &Q, p: Id<Page>) -> BTreeMap<(i64, i64, Uuid), Id<Device>> {
    q.idx()
        .reps_by_page(p)
        .filter_map(|r| q.reps().get(r))
        .filter_map(|r| {
            let d = r.functions.iter().find_map(|f| q.functions().get(*f)?.device)?;
            Some(((r.pos.x.0, r.pos.y.0, r.symbol.as_uuid()), d))
        })
        .collect()
}

/// A channel as a paste keeps it: every member but its ID, its module, its binding and its target (compared apart) and
/// its own symbol and manual address, which a paste clears as it clears a frozen tag.
fn kept_of(c: &Channel) -> Value {
    let mut v = serde_json::to_value(c).expect("a channel");
    let o = v.as_object_mut().expect("an object");
    for member in ["id", "module", "binding", "target", "symbol", "address"] {
        o.remove(member);
    }
    v
}

#[test]
fn a_paste_keeps_what_every_module_station_channel_and_link_held() {
    let mut s = common::sample();
    // The row's case on a part a person added: -201K1's own module reads the imported Festo module part.
    common::import_test_parts(&mut s);
    let module_part = common::part_copy(&s, "533361");
    common::add_part_use(&mut s, "-201K1", module_part, "1");
    let k1 = s.resolve_reference("tag:-201K1").expect("-201K1");
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [k1.to_string()], "path": "plc_module.part_use", "value": 1}),
    );
    // What a person sets on a card's channel: a comment, a state and its own symbol.
    let channel = {
        let q = s.query();
        let card = q
            .devices()
            .iter()
            .find(|(_, d)| d.aspects.plc_module.as_ref().is_some_and(|m| !m.integrated))
            .map(|(id, _)| id)
            .expect("a card of -104A1");
        q.table::<Channel>()
            .iter()
            .find(|(_, c)| c.module == card && c.number == 0)
            .map(|(id, _)| id.as_uuid())
            .expect("the card's channel 0")
    };
    for (path, value) in [
        ("comment", json!({"en-GB": "Start button"})),
        ("state", json!("reserved")),
        ("symbol", json!("Start_PB")),
    ] {
        run(
            &mut s,
            "fields.set",
            json!({"kind": "channel", "targets": [channel.to_string()], "path": path, "value": value}),
        );
    }
    let pages: Vec<(Id<Page>, PageType)> = s
        .query()
        .pages()
        .iter()
        .filter(|(_, p)| matches!(p.kind, PageType::MultiLine | PageType::BusTopology))
        .map(|(id, p)| (id, p.kind.clone()))
        .collect();
    let mut compared = 0;
    for (page, kind) in pages {
        let ids = content(&s.query(), page);
        let Ok(copied) = s.copy_fragment(&ids) else {
            continue;
        };
        let fragment = ew_api::window::parse_fragment(&copied.text)
            .expect("reads")
            .params;
        let made = run(
            &mut s,
            "page.create",
            json!({"kind": serde_json::to_value(&kind).unwrap(), "after": page.to_string()}),
        );
        let target = made.outcome.primary.expect("the new page").1.as_uuid();
        let cmd = AnyCommand {
            name: "edit.paste".into(),
            params: json!({"page": target.to_string(), "at": fragment["anchor"], "fragment": fragment}),
        };
        let preview = s.preview(&cmd).unwrap_or_else(|e| panic!("{page}: {e}"));
        s.commit(preview).unwrap_or_else(|e| panic!("{page}: {e}"));
        let q = s.query();
        let (from, to) = (drawn(&q, page), drawn(&q, Id::from_uuid(target)));
        let mut copy_of: BTreeMap<Id<Device>, Id<Device>> = BTreeMap::new();
        for (at, d) in &from {
            copy_of.insert(
                *d,
                *to.get(at).unwrap_or_else(|| panic!("{page}: a copy at {at:?}")),
            );
        }
        let channels = |d: Id<Device>| -> BTreeMap<u16, Channel> {
            q.table::<Channel>()
                .iter()
                .filter(|(_, c)| c.module == d)
                .map(|(_, c)| (c.number, (**c).clone()))
                .collect()
        };
        for (d, c) in &copy_of {
            let (dev, copy) = (q.devices().get(*d).unwrap(), q.devices().get(*c).unwrap());
            let tag = ew_derive::short_tag(&q, *d);
            assert_eq!(copy.aspects.plc_module, dev.aspects.plc_module, "{tag}'s module");
            assert_eq!(
                copy.aspects.plc_station.as_ref().map(|s| &s.role),
                dev.aspects.plc_station.as_ref().map(|s| &s.role),
                "{tag}'s station"
            );
            let (mine, theirs) = (channels(*d), channels(*c));
            assert_eq!(
                theirs.keys().collect::<Vec<_>>(),
                mine.keys().collect::<Vec<_>>(),
                "{tag}'s channels"
            );
            for (n, ch) in &mine {
                let pasted = &theirs[n];
                assert_eq!(kept_of(pasted), kept_of(ch), "{tag} channel {n}");
                assert_eq!(
                    pasted.symbol, None,
                    "{tag} channel {n}: a paste takes the derived symbol"
                );
                // A binding to a pin or coil the copy holds is the copy's; one to a coil it does not hold is cleared.
                let bound_in_copy = match &ch.binding {
                    Some(Endpoint::Cp(f, _)) => q
                        .functions()
                        .get(*f)
                        .and_then(|f| f.device)
                        .is_some_and(|b| copy_of.contains_key(&b)),
                    _ => false,
                };
                assert_eq!(
                    pasted.binding.is_some(),
                    bound_in_copy,
                    "{tag} channel {n}'s binding"
                );
                // A target the copy holds (a device drawn on the page) is the copy's; a sensor plugged in from
                // another page stays plugged into the original's input alone.
                let target_in_copy = ch
                    .target
                    .and_then(|f| q.functions().get(f).and_then(|f| f.device))
                    .is_some_and(|t| copy_of.contains_key(&t));
                assert_eq!(
                    pasted.target.is_some(),
                    target_in_copy,
                    "{tag} channel {n}'s target"
                );
            }
            compared += usize::from(!mine.is_empty() || dev.aspects.plc_module.is_some());
        }
        for (_, l) in q.table::<DeviceLink>().iter() {
            if let (Some(a), Some(b)) = (copy_of.get(&l.from), copy_of.get(&l.to)) {
                assert!(
                    q.table::<DeviceLink>()
                        .iter()
                        .any(|(_, m)| m.from == *a && m.to == *b && m.kind == l.kind),
                    "{page}: the link from {} to {}",
                    ew_derive::short_tag(&q, l.from),
                    ew_derive::short_tag(&q, l.to)
                );
            }
        }
    }
    assert!(compared > 0, "the sample's modules were compared");
    // The row's case itself: the copies of -201K1 read the imported module part.
    let q = s.query();
    let copies: Vec<&Device> = q
        .devices()
        .iter()
        .map(|(_, d)| &**d)
        .filter(|d| d.id.as_uuid() != k1 && d.parts.iter().any(|u| u.part.copy.as_uuid() == module_part))
        .collect();
    assert!(!copies.is_empty(), "-201K1 was copied");
    for d in copies {
        assert_eq!(d.aspects.plc_module.as_ref().and_then(|m| m.part_use), Some(1));
        assert!(d.aspects.plc_station.is_some(), "a station again");
    }
}
