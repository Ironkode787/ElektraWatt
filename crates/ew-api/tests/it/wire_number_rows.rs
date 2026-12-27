// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a wire's number is where a person reads it (doc 08 §5.2, §5.3), on the sample: a frozen
//! number in Properties' title and Number row, in the SQL view and in the wire list; the number typed in its row; and
//! a wire the per-potential scheme gives no code titled in words.

use ew_api::Session;
use ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_api::sql::Profile;
use ew_derive::WireNumbers;
use ew_ids::Uuid;
use ew_mltext::Ident;
use ew_schema::{NumberSpec, Record};
use serde_json::{Value, json};

/// The carrier of the sample's wire printed `number`.
fn wire(s: &Session, number: &str) -> Uuid {
    s.query()
        .get::<WireNumbers>(())
        .wires
        .iter()
        .find(|w| w.number.as_ref().is_some_and(|n| n.label == number))
        .map(|w| w.wire.as_uuid())
        .unwrap_or_else(|| panic!("no wire {number}"))
}

/// The sample with `edit` applied to its records before the session is built.
fn sample_with(edit: impl FnOnce(&mut ew_schema::Project, &mut Vec<Record>)) -> Session {
    let (mut project, mut records, lib) = crate::common::sample_records();
    edit(&mut project, &mut records);
    crate::common::session_of(project, records, lib)
}

/// The one value of the Number row of `wire`'s sheet.
fn number_row(s: &Session, wire: Uuid) -> String {
    let sheet = s.property_sheet(&[wire]);
    let row = sheet
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .find(|r| r.path == "number")
        .expect("a Number row");
    match &row.value {
        ew_api::output::RowValue::One { text, .. } => text.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_frozen_number_prints_in_properties_the_sql_view_and_the_wire_list() {
    let w = wire(&crate::common::sample(), "102.1");
    let s = sample_with(|_, records| {
        for r in records.iter_mut() {
            if let Record::Connection(c) = r
                && c.id.as_uuid() == w
            {
                c.number = NumberSpec::Frozen(Ident::from_input("6A03").unwrap());
            }
        }
    });
    assert_eq!(s.property_sheet(&[w]).header.title, "6A03");
    assert_eq!(number_row(&s, w), "6A03");
    let report = s.check(&PRE_DELIVERY, CheckMode::Release);
    let p = s.sql_projection(Some(&report)).expect("the projection builds");
    let reader = p.reader(Profile::EW_SQL).unwrap();
    let rows = reader
        .query(&format!("SELECT number FROM api_v1_wire WHERE id = '{w}'"))
        .unwrap();
    assert_eq!(rows.rows[0][0].text(), "6A03");
    let list = ew_api::output::row_export(&s.query(), &ew_api::output::RowExport::Wires, None)
        .expect("the wire list derives");
    assert!(
        list.csv.lines().any(|l| l.split(',').any(|cell| cell == "6A03")),
        "the wire list prints the frozen number: {}",
        list.csv
    );
}

#[test]
fn the_number_row_takes_a_typed_number() {
    let s = crate::common::sample();
    let value = |text: &str| s.parse_field_input("connection", "number", text).unwrap().value;
    assert_eq!(value("6A03"), json!({"frozen": "6A03"}));
    assert_eq!(value(" \"6A03\" "), json!({"frozen": "6A03"}));
    assert_eq!(value(""), Value::Null, "empty unfreezes");
    // The object form is no way to type it: what is typed is the number, as typed.
    assert_eq!(
        value(r#"{"frozen": "7A03"}"#),
        json!({"frozen": r#"{"frozen": "7A03"}"#})
    );
    assert!(s.parse_field_input("connection", "number", "6\tA03").is_err());
}

/// What is printed on a wire does not follow a PLC channel (doc 08 §3.5 step 2a): under the numbering by potential and
/// under the marking by potential, the wire of a signal nobody named prints the name built from its supply, or nothing,
/// while the lists call the signal by its address; a card addressed anew changes no number and no marker.
#[test]
fn a_wire_prints_no_channel_s_address() {
    let mut s = sample_with(|project, _| {
        (project.settings.extra).insert("drawing".to_owned(), json!({"wire_numbering": "per_potential"}));
        project.settings.workshop.marking = ew_schema::Marking::Potential;
    });
    // Per wire: its number, its two markers, and the address its signal reads by.
    let printed = |s: &Session| -> Vec<(Option<String>, String, Option<String>)> {
        let q = s.query();
        (q.get::<ew_derive::WireRecordSet>(()).iter())
            .map(|r| {
                let address = r.wire.potentials.iter().find_map(|p| {
                    let name = &q.get::<ew_derive::PotentialNameOf>(*p).name;
                    matches!(name.source, ew_derive::NameSource::Channel(_)).then(|| name.text.clone())
                });
                let markers = format!("{:?} {:?}", r.ends[0].marker, r.ends[1].marker);
                (r.number.clone(), markers, address)
            })
            .collect()
    };
    let before = printed(&s);
    let signals: Vec<_> = before.iter().filter(|(.., a)| a.is_some()).collect();
    for (number, markers, address) in &signals {
        let address = address.as_deref().expect("a signal of a channel");
        assert_ne!(number.as_deref(), Some(address));
        assert!(!markers.contains(&format!("{address:?}")), "{address}: {markers}");
    }
    // The sensor's output behind its supply, as the wire was printed before a signal read by its channel.
    let sensor = (signals.iter())
        .find(|(n, ..)| n.as_deref() == Some("24V/104B1:14"))
        .unwrap_or_else(|| panic!("{signals:?}"));
    assert!(sensor.1.contains("24V/104B1:14"), "{sensor:?}");
    assert!(
        signals.iter().any(|(n, ..)| n.is_none()),
        "a signal without a supply has no number"
    );

    let q = s.query();
    let station = (q.devices().iter())
        .find(|(id, _)| {
            (q.table::<ew_schema::Channel>().iter())
                .any(|(_, c)| c.module == *id && c.kind == ew_schema::ChannelKind::Di)
        })
        .map(|(id, _)| id)
        .expect("an input card");
    drop(q);
    let spec = (s.parse_field_input("device", "plc_module.start.input", "I80"))
        .expect("an address")
        .value;
    crate::common::run_cmd(
        &mut s,
        "plc.set_start",
        json!({"modules": [station.to_string()], "dir": "input", "spec": spec}),
    );
    let after = printed(&s);
    let of = |rows: &[(Option<String>, String, Option<String>)]| -> Vec<(Option<String>, String)> {
        rows.iter().map(|(n, m, _)| (n.clone(), m.clone())).collect()
    };
    let addresses = |rows: &[(Option<String>, String, Option<String>)]| -> Vec<Option<String>> {
        rows.iter().map(|(.., a)| a.clone()).collect()
    };
    assert_ne!(
        addresses(&after),
        addresses(&before),
        "the card reads by its new addresses"
    );
    assert_eq!(of(&after), of(&before));
}

#[test]
fn a_wire_without_a_number_is_titled_in_words() {
    let s = sample_with(|project, _| {
        project
            .settings
            .extra
            .insert("drawing".to_owned(), json!({"wire_numbering": "per_potential"}));
    });
    let numbers = s.query().get::<WireNumbers>(());
    let bare = numbers
        .wires
        .iter()
        .find(|w| {
            w.number.is_none()
                && s.query()
                    .connections()
                    .get(w.wire)
                    .is_some_and(|c| c.page.is_some() && c.kind == ew_schema::ConnectionKind::Wire)
        })
        .expect("a drawn wire whose potential the sample does not name");
    assert_eq!(
        s.property_sheet(&[bare.wire.as_uuid()]).header.title,
        ew_api::output::UNNUMBERED_WIRE
    );
    // A cable core has no wire number either, yet it is titled by its cable and core (same as its Conductor).
    let (core_conn, core_id) = s
        .query()
        .connections()
        .iter()
        .find_map(|(id, c)| match c.kind {
            ew_schema::ConnectionKind::Core(core) => Some((id, core)),
            _ => None,
        })
        .expect("a cable core connection in the sample");
    let expected = s.property_sheet(&[core_id.as_uuid()]).header.title;
    assert_ne!(expected, ew_api::output::UNNUMBERED_WIRE);
    assert_eq!(s.property_sheet(&[core_conn.as_uuid()]).header.title, expected);
}

#[test]
fn every_numbered_wire_prints_its_number_at_least_once_on_its_page() {
    use ew_derive::{WireRecordSet, connection_number, cp_label, drawn_path};
    use ew_schema::Page;
    use std::collections::{BTreeMap, BTreeSet};

    let s = crate::common::sample();
    let q = s.query();
    let page_104: ew_ids::Id<Page> = q
        .pages()
        .iter()
        .find(|(_, p)| p.folio.number == 104)
        .map(|(id, _)| id)
        .expect("folio 104");

    // Collect every wire number shown on page 104 (splitting comma-separated shared labels).
    let mut shown_on_104: BTreeSet<String> = BTreeSet::new();
    let mut conn_labels_on_104: Vec<(Vec<(i64, i64)>, String)> = Vec::new();
    for cid in q.idx().connections_by_page(page_104) {
        if let Some(label) = connection_number(&q, cid) {
            for part in label.split(", ") {
                shown_on_104.insert(part.to_owned());
            }
            if let Some(c) = q.connections().get(cid)
                && let Some(pts) = drawn_path(&q, c, page_104)
            {
                let mut coords: Vec<(i64, i64)> = pts.iter().map(|p| (p.x.0, p.y.0)).collect();
                if coords.first() > coords.last() {
                    coords.reverse();
                }
                conn_labels_on_104.push((coords, label));
            }
        }
    }
    conn_labels_on_104.sort_by(|a, b| a.0.cmp(&b.0));

    // Find the two shared wires on page 104 by their endpoints (never pinning wire numbers or IDs).
    let has_end =
        |w: &ew_derive::PhysicalWire, target: &str| w.ends.iter().any(|e| cp_label(&q, e.cp) == target);
    let records = q.get::<WireRecordSet>(());
    for (a_end, b_end) in [("-104A1:L+", "-201K1:L+"), ("-104A1:M", "-201K1:M")] {
        let rec = records
            .iter()
            .find(|r| {
                (has_end(&r.wire, a_end) && has_end(&r.wire, b_end))
                    || (has_end(&r.wire, b_end) && has_end(&r.wire, a_end))
            })
            .unwrap_or_else(|| panic!("wire between {a_end} and {b_end}"));
        let num = rec
            .number
            .as_deref()
            .expect("target shared wire has a wire number");
        assert!(
            shown_on_104.contains(num),
            "wire {num} ({a_end} -> {b_end}) must be printed on page 104, saw {shown_on_104:?}"
        );
    }

    // Every numbered wire that has a non-zero drawn stretch on a page must appear on that page.
    let numbers = q.get::<WireNumbers>(());
    for (pid, page) in q.pages().iter() {
        let mut printed_on_page: BTreeSet<String> = BTreeSet::new();
        let mut page_conns: BTreeSet<ew_ids::Id<ew_schema::Connection>> = BTreeSet::new();
        for cid in q.idx().connections_by_page(pid) {
            if let Some(label) = connection_number(&q, cid) {
                for part in label.split(", ") {
                    printed_on_page.insert(part.to_owned());
                }
            }
            if let Some(c) = q.connections().get(cid)
                && let Some(pts) = drawn_path(&q, c, pid)
                && pts.windows(2).any(|w| w[0] != w[1])
            {
                page_conns.insert(cid);
            }
        }
        for rec in records.iter() {
            if rec.wire.constituents.iter().any(|c| page_conns.contains(c))
                && let Some(n) = numbers.number(rec.wire.id)
            {
                assert!(
                    printed_on_page.contains(&n.label),
                    "wire {} on folio {} has a stretch there but is nowhere in {printed_on_page:?}",
                    n.label,
                    page.folio.number
                );
            }
        }
    }

    // Copy page 104 (with page 201 so -201K1's channel bindings stay closed) and verify the stretch labels match
    // by geometry (UUID-independent).
    let (project, rec_list, lib) = crate::common::sample_records();
    let mut s_copy = crate::common::session_of(project, rec_list, lib);
    let page_201: ew_ids::Id<Page> = q
        .pages()
        .iter()
        .find(|(_, p)| p.folio.number == 201)
        .map(|(id, _)| id)
        .expect("folio 201");
    let plan = s_copy
        .copy_pages(&ew_api::PageCopySpec {
            pages: vec![page_104.as_uuid(), page_201.as_uuid()],
            folios: ew_api::CopyFolios::Offset(10),
            structure: Vec::new(),
            rename: Vec::new(),
        })
        .expect("page.copy plan");
    let preview = s_copy.preview(&plan.command).expect("page.copy preview");
    s_copy.commit(preview).expect("page.copy commit");
    let qc = s_copy.query();
    let copied_page = qc
        .pages()
        .iter()
        .find(|(_, p)| p.folio.number == 114)
        .map(|(id, _)| id)
        .expect("copied folio 114");
    let mut conn_labels_on_copy: Vec<(Vec<(i64, i64)>, usize)> = Vec::new();
    let mut map_by_coords: BTreeMap<Vec<(i64, i64)>, String> = BTreeMap::new();
    for cid in qc.idx().connections_by_page(copied_page) {
        if let Some(label) = connection_number(&qc, cid)
            && let Some(c) = qc.connections().get(cid)
            && let Some(pts) = drawn_path(&qc, c, copied_page)
        {
            let mut coords: Vec<(i64, i64)> = pts.iter().map(|p| (p.x.0, p.y.0)).collect();
            if coords.first() > coords.last() {
                coords.reverse();
            }
            let count = label.split(", ").count();
            conn_labels_on_copy.push((coords.clone(), count));
            map_by_coords.insert(coords, label);
        }
    }
    conn_labels_on_copy.sort_by(|a, b| a.0.cmp(&b.0));
    let orig_counts: Vec<(Vec<(i64, i64)>, usize)> = conn_labels_on_104
        .iter()
        .map(|(pts, l)| (pts.clone(), l.split(", ").count()))
        .collect();
    assert_eq!(
        orig_counts, conn_labels_on_copy,
        "same stretch assignments on copied page: orig={conn_labels_on_104:?} copy={map_by_coords:?}"
    );
}

#[test]
fn valve_island_has_its_24v_and_0v_supply_wired_and_routed() {
    use ew_derive::{PotentialNameOf, WireLength, WireRecordSet, cp_label};

    let s = crate::common::sample();
    let q = s.query();
    let records = q.get::<WireRecordSet>(());
    for (cp, potential) in [("-201K1:L+", "24V"), ("-201K1:M", "0V")] {
        let rec = records
            .iter()
            .find(|r| r.wire.ends.iter().any(|e| cp_label(&q, e.cp) == cp))
            .unwrap_or_else(|| panic!("wire landing on {cp}"));
        assert!(
            matches!(rec.length, WireLength::Routed { .. }),
            "wire at {cp} is routed on the panel layout, got {:?}",
            rec.length
        );
        let pot_names: Vec<String> = rec
            .wire
            .potentials
            .iter()
            .map(|p| q.get::<PotentialNameOf>(*p).name.text.clone())
            .collect();
        assert!(
            pot_names.iter().any(|n| n == potential),
            "wire at {cp} carries potential {potential}, got {pot_names:?}"
        );
    }
}
