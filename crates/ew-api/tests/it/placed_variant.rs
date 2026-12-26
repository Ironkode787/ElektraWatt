// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A placement names the variant of its part (doc 07 §5.11.1): `bus.place_ports`, `valve.set_positions` and
//! `valve.set_occupancy` give it to the device they make, refuse one the part does not have, and without the member do
//! what they did before it, so that an older command log replays unchanged.

use ew_api::{CmdLog, Session};
use ew_ids::{Id, Uuid};
use ew_schema::Device;
use serde_json::{Value, json};

use crate::common::{first_page, library_part};
use crate::valve_count::{notices, own_terminal, place, project, run, valve_copies};

/// The starter part `starter` as a part of the person's own of the number `number`, with the variants `24v` and `230v`
/// of the numbers `<number>-24` and `<number>-230`: its copy ID and its document.
fn own(s: &Session, starter: &str, number: &str, item: u128) -> (Uuid, Value) {
    let starter = Id::from_uuid(library_part(s, starter));
    let copy = (s.library_parts().into_iter())
        .find(|c| c.id == starter)
        .expect("the starter part");
    let mut doc = serde_json::to_value(ew_schema::LibDocument::Part(copy)).expect("JSON");
    let library = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d01);
    let item = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d10 + item);
    let id: Id<ew_schema::Part> = ew_ids::v5::lib_copy_id(library, item);
    doc["id"] = json!(id.to_string());
    doc["library_id"] = json!(library.to_string());
    doc["item_id"] = json!(item.to_string());
    doc["part_number"] = json!(number);
    doc["variants"] = json!([
        {"key": "230v", "name": {"en-GB": "230 V"}, "part_number": format!("{number}-230")},
        {"key": "24v", "name": {"en-GB": "24 V"}, "part_number": format!("{number}-24")},
    ]);
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    (id.as_uuid(), doc)
}

/// The number each device of a part `number` is ordered by, in order.
fn ordered(s: &Session, number: &str) -> Vec<String> {
    let q = s.query();
    let mut out: Vec<String> = (q.devices().iter())
        .filter_map(|(_, d)| {
            let own = d.own_part()?;
            let copy = q.parts().get(own.part.copy)?;
            let variant = own.part.variant.as_ref().map(ew_api::symbols::Ident::as_str);
            let printed = copy.item.with_variant(variant).part_number.as_str().to_owned();
            (copy.item.part_number.as_str() == number).then_some(printed)
        })
        .collect();
    out.sort();
    out
}

/// A terminal drawn as its positions, and the copies of two valve parts of one's own, `VLV-A` and `VLV-B`, with them.
fn terminal(seed: u64) -> (Session, Uuid, [Uuid; 2], Vec<Value>) {
    let mut s = project(seed);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let starter = library_part(&s, "EW-GEN-VLV-3");
    let mut copies = valve_copies(&s, t, starter);
    copies.retain(|c| c["id"] != json!(starter.to_string()));
    let (a, a_doc) = own(&s, "EW-GEN-VLV-3", "VLV-A", 1);
    let (b, b_doc) = own(&s, "EW-GEN-VLV-3", "VLV-B", 2);
    copies.extend([a_doc, b_doc]);
    (s, t, [a, b], copies)
}

/// Both commands: a valve made there has the variant named, one that has the part takes another variant and keeps the
/// one it has where none is named, and one that takes another part has the variant named, else its own numbers, also
/// where the other part has a variant of the same key. The notice names the number ordered. A variant the part does
/// not have is refused and nothing changes.
#[test]
fn a_valve_put_on_a_position_has_the_variant_named() {
    for (seed, one_row) in [(2301, false), (2302, true)] {
        let (mut s, t, [a, b], copies) = terminal(seed);
        let set = |s: &mut Session, part: Uuid, variant: Option<&str>| {
            let mut valve = json!({"state": "used", "part": part.to_string()});
            if let Some(v) = variant {
                valve["part_variant"] = json!(v);
            }
            let holds = json!({"valve": valve});
            if one_row {
                let params =
                    json!({"module": t.to_string(), "position": 1, "occupancy": holds, "copies": copies});
                run(s, "valve.set_occupancy", params)
            } else {
                let rows = json!([{"position": 1, "holds": holds}]);
                let params = json!({"terminal": t.to_string(), "rows": rows, "copies": copies});
                run(s, "valve.set_positions", params)
            }
        };
        set(&mut s, a, Some("48v")).expect_err("no such variant");
        assert_eq!(ordered(&s, "VLV-A"), Vec::<String>::new());
        set(&mut s, a, Some("24v")).expect("made");
        assert_eq!(ordered(&s, "VLV-A"), ["VLV-A-24"]);
        set(&mut s, a, None).expect("as it is");
        assert_eq!(ordered(&s, "VLV-A"), ["VLV-A-24"], "kept");
        let said = set(&mut s, a, Some("230v")).expect("the other variant");
        assert_eq!(ordered(&s, "VLV-A"), ["VLV-A-230"]);
        if !one_row {
            let said = notices(&said).join("\n");
            assert!(said.contains("VLV-A-24") && said.contains("VLV-A-230"), "{said}");
        }
        set(&mut s, a, Some("48v")).expect_err("no such variant");
        assert_eq!(ordered(&s, "VLV-A"), ["VLV-A-230"]);
        // The terminal's one-row form takes no other part in place.
        if one_row {
            continue;
        }
        set(&mut s, b, Some("48v")).expect_err("no such variant");
        assert_eq!(ordered(&s, "VLV-A"), ["VLV-A-230"]);
        set(&mut s, b, None).expect("another part");
        assert_eq!(ordered(&s, "VLV-B"), ["VLV-B"]);
        set(&mut s, a, Some("24v")).expect("another part with its variant");
        assert_eq!(ordered(&s, "VLV-A"), ["VLV-A-24"]);
        assert_eq!(ordered(&s, "VLV-B"), Vec::<String>::new());
    }
}

/// Replacing a valve that carries a variant by another part's own numbers (without `part_variant`) emits the position
/// change alone and no variant-lost notice, even where the new part has no variant of that key.
#[test]
fn replacing_a_valve_with_another_parts_own_numbers_emits_no_variant_lost_notice() {
    let (mut s, t, [a, _], mut copies) = terminal(2305);
    let starter = library_part(&s, "EW-GEN-VLV-3");
    let starter_copy = (s.library_parts().into_iter())
        .find(|c| c.id.as_uuid() == starter)
        .expect("the starter valve");
    copies.push(serde_json::to_value(ew_schema::LibDocument::Part(starter_copy)).expect("JSON"));
    let set = |s: &mut Session, part: Uuid, variant: Option<&str>| {
        let mut valve = json!({"state": "used", "part": part.to_string()});
        if let Some(v) = variant {
            valve["part_variant"] = json!(v);
        }
        let rows = json!([{"position": 1, "holds": {"valve": valve}}]);
        run(
            s,
            "valve.set_positions",
            json!({"terminal": t.to_string(), "rows": rows, "copies": copies}),
        )
    };
    set(&mut s, a, Some("24v")).expect("made with variant");
    assert_eq!(ordered(&s, "VLV-A"), ["VLV-A-24"]);
    let out = set(&mut s, starter, None).expect("replaced with starter's own numbers");
    assert_eq!(ordered(&s, "VLV-A"), Vec::<String>::new());
    assert_eq!(ordered(&s, "EW-GEN-VLV-3"), ["EW-GEN-VLV-3"]);
    let said = notices(&out);
    assert_eq!(
        said.len(),
        1,
        "only the position change notice, no variant-lost notice: {said:?}"
    );
    assert!(
        said[0].contains("VLV-A-24") && said[0].contains("EW-GEN-VLV-3"),
        "{said:?}"
    );
}

/// `bus.place_ports` of a new CPU of one's own on a new bus page, with the variant `variant`.
fn bus_station(s: &mut Session, variant: Option<&str>) -> Result<(), String> {
    let after = first_page(s).to_string();
    let page = run(s, "page.create", json!({"kind": "bus_topology", "after": after}))?;
    let page = page.outcome.primary.expect("the page").1.as_uuid();
    let starter = library_part(s, "EW-GEN-CPU-2");
    let key = "ew.gen.bus@qet10";
    let mut copies = s
        .starter_embed_part(starter, key)
        .expect("the closure")
        .map(|c| c.copies)
        .unwrap_or_default();
    copies.retain(|c| c["id"] != json!(starter.to_string()));
    let (cpu, doc) = own(s, "EW-GEN-CPU-2", "CPU-OWN", 3);
    let item: ew_schema::Part = serde_json::from_value(doc.clone()).expect("a part");
    let ports: Vec<Uuid> = (ew_api::output::part_interfaces(&item).iter())
        .map(|i| i.fndef)
        .collect();
    copies.push(doc);
    copies.extend(s.port_fndef_copies(&ports));
    let symbol = s.starter_symbol_copy(key).expect("the bus symbol");
    let at = (s.query().pages().get(Id::from_uuid(page)))
        .and_then(|p| p.grid.at(20))
        .expect("a point of the grid")
        .0;
    let mut target = json!({"part": cpu.to_string(), "letter": "A"});
    if let Some(v) = variant {
        target["part_variant"] = json!(v);
    }
    let params = json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [at, at],
        "target": {"from_part": target}, "copies": copies});
    run(s, "bus.place_ports", params).map(|_| ())
}

#[test]
fn a_station_placed_by_its_bus_symbol_has_the_variant_named() {
    let mut s = project(2303);
    bus_station(&mut s, Some("24v")).expect("placed");
    assert_eq!(ordered(&s, "CPU-OWN"), ["CPU-OWN-24"]);
    bus_station(&mut s, Some("48v")).expect_err("no such variant");
    assert_eq!(ordered(&s, "CPU-OWN"), ["CPU-OWN-24"]);
    bus_station(&mut s, None).expect("placed");
    assert_eq!(ordered(&s, "CPU-OWN"), ["CPU-OWN", "CPU-OWN-24"]);
}

/// A command log of an earlier version, whose lines name no variant: a valve made has its part's own numbers, one that
/// has the part keeps the variant Properties gave it, and one that takes another part has that part's own numbers.
#[test]
fn an_older_command_log_replays_as_it_did() {
    let (mut s, t, [a, b], copies) = terminal(2304);
    let replay = |s: &mut Session, part: Uuid| {
        let line = json!({"cmd": "valve.set_positions", "params": {"terminal": t.to_string(), "copies": copies,
            "rows": [{"position": 1, "holds": {"valve": {"state": "used", "part": part.to_string()}}}]}});
        let text = format!("{}\n{line}\n", json!({"$schema": ew_api::CMDLOG_SCHEMA}));
        s.run_script(&CmdLog::parse(&text).expect("a log"), "kept.ewcmd")
            .expect("the log replays");
    };
    replay(&mut s, a);
    assert_eq!(ordered(&s, "VLV-A"), ["VLV-A"]);
    let valve = (s.query().devices().iter())
        .find(|(_, d)| d.own_part().is_some_and(|u| u.part.copy.as_uuid() == a))
        .map(|(id, _)| id)
        .expect("the valve");
    let mut uses =
        serde_json::to_value(&s.query().devices().get(valve).expect("the valve").parts).expect("uses");
    uses[0]["part"]["variant"] = json!("24v");
    let id: Id<Device> = valve;
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [id.to_string()], "path": "parts", "value": uses}),
    )
    .expect("the Variant row");
    replay(&mut s, a);
    assert_eq!(ordered(&s, "VLV-A"), ["VLV-A-24"]);
    replay(&mut s, b);
    assert_eq!(ordered(&s, "VLV-B"), ["VLV-B"]);
}
