// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a list names a device (doc 09 §3.6), over every kind and the rework list: a page leaves out the location its
//! heading prints and no other, a CSV and an Excel file leave out none, and so no two rows name two devices alike. The
//! project is the sample with a second location that its lists reach into and two breakers of one typed tag, one in each.

use std::collections::BTreeMap;
use std::path::Path;

use ew_derive::{PageRef, Q};
use ew_ids::{Id, Uuid};
use ew_model::Model;
use ew_reports::render::{RenderOptions, render};
use ew_reports::table::Table;
use ew_reports::{Cell, Registry, RowSet, kinds, page_head, project_rows};
use ew_schema::{Device, LibDocument, Project, Record, ReportBlock, ReportKind};
use serde_json::{Value, json};

/// The tag the two breakers share.
const SHARED: &str = "F9";

pub(crate) type Records = (Project, Vec<Value>, Vec<LibDocument>);

/// The sample's records as the format reads them.
pub(crate) fn sample() -> Records {
    use ew_format::{Limits, MANIFEST, Manifest};
    let read = |p: &str| std::fs::read(Path::new(ew_testdir::SAMPLE).join(p)).expect("a file of the sample");
    let limits = Limits::default();
    let manifest = Manifest::parse(&read(MANIFEST), &limits).expect("a manifest");
    let files = (manifest.files.keys().map(|p| (p.clone(), read(p.as_str())))).collect();
    let loaded = ew_format::load(Some(&manifest), &files, &limits);
    let values = (loaded.records.iter())
        .map(|r| serde_json::to_value(r).expect("a record"))
        .collect();
    (loaded.project.expect("a project"), values, loaded.lib)
}

pub(crate) fn model((project, records, lib): &Records) -> Model {
    let records: Vec<Record> = (records.iter())
        .map(|r| serde_json::from_value(r.clone()).expect("a record"))
        .collect();
    Model::from_records(project.clone(), records, lib.clone()).expect("a valid model")
}

pub(crate) fn device(m: &Model, tag: &str) -> String {
    let q = Q::new(m);
    (q.devices().ids())
        .find(|d| ew_derive::short_tag(&q, *d) == tag)
        .unwrap_or_else(|| panic!("no {tag}"))
        .to_string()
}

pub(crate) fn record<'a>(records: &'a mut Records, id: &str) -> &'a mut Value {
    (records.1.iter_mut())
        .find(|r| r["id"] == *id)
        .expect("the record")
}

/// The sample with the field reached into by every trade: a strip, the air's source and a breaker stand there too, and
/// that breaker and one of the cabinet have the typed tag [`SHARED`].
fn two_locations() -> Records {
    let mut records = sample();
    let m = model(&records);
    let field = (Q::new(&m).structure_nodes().iter())
        .find(|(_, n)| n.code.as_str() == "FLD")
        .map(|(id, _)| id.to_string())
        .expect("the field");
    for tag in ["-X1041", "-201X1", "-101F1"] {
        record(&mut records, &device(&m, tag))["structure"] = json!({"location": field});
    }
    for tag in ["-101F1", "-102F1"] {
        record(&mut records, &device(&m, tag))["tag"]["frozen"] = json!({"text": SHARED});
    }
    records
}

/// The devices of the project by their short tags, each with its location.
fn places(q: &Q) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for d in q.devices().ids() {
        let tag = q.get::<ew_derive::DeviceTag>(d);
        let Some(t) = tag.as_ref() else { continue };
        let named = ew_derive::list_tag(q, d, None, &ew_derive::ResolvedStructure::default());
        if let Some(place) = named.strip_suffix(&t.short()).filter(|p| !p.is_empty()) {
            out.entry(t.short()).or_default().push(place.to_owned());
        }
    }
    out
}

/// The tags in `text` that stand without a location of their device; `omitted` is the one the heading prints.
fn bare(text: &str, places: &BTreeMap<String, Vec<String>>, omitted: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    for (tag, of) in places {
        for (at, _) in text.match_indices(tag.as_str()) {
            let (before, after) = (&text[..at], &text[at + tag.len()..]);
            let told = of.iter().any(|p| before.ends_with(p.as_str()));
            // A part of another word: "-X104" in "-X1041", a page's field "104-F9".
            let whole = !after.starts_with(char::is_alphanumeric) && !before.ends_with(char::is_alphanumeric);
            let read_from_the_heading = omitted.is_some_and(|o| of.iter().any(|p| p == o));
            if whole && !told && !read_from_the_heading {
                out.push(format!("{tag} in {text:?}"));
            }
        }
    }
    out
}

/// What a list prints: its rows, each with its ID and the texts of its cells by column.
pub(crate) type Printed = Vec<(String, Vec<(String, String)>)>;

pub(crate) fn printed(q: &Q, set: &RowSet, options: &RenderOptions) -> Printed {
    let row = |r: &ew_reports::Row| {
        let cells = (set.columns.iter().zip(&r.cells))
            .map(|(c, cell)| (c.key.clone(), render(q, cell, options)))
            .collect();
        (r.id.to_string(), cells)
    };
    set.rows.iter().map(row).collect()
}

/// The columns that name no device in the list's own way (doc 09 §3.6): a marker's text as it is printed on it, the name
/// of a potential, a designation in full.
fn own_words(kind: &str, column: &str) -> bool {
    matches!(
        (kind, column),
        ("labels", "text_1" | "text_2" | "text_3")
            | ("assembly_list", "marker")
            | (_, "from_marker" | "to_marker" | "potential")
            | ("device_list", "tag")
            | ("structure_overview", "designation")
    )
}

/// Every built-in list of the project `q` with its rows; the terminal diagram of every strip.
fn lists(q: &Q) -> Vec<(&'static str, RowSet)> {
    let mut out = Vec::new();
    for name in Registry::builtin().names() {
        let kind: ReportKind = serde_json::from_value(json!(name)).expect("a kind");
        if kind == ReportKind::TerminalDiagram {
            let strips = q.devices().iter().filter(|(_, d)| d.aspects.strip.is_some());
            out.extend(
                strips.filter_map(|(id, _)| Some((name, project_rows(q, &kind, Some(id.as_uuid()))?))),
            );
        } else {
            out.extend(project_rows(q, &kind, None).map(|set| (name, set)));
        }
    }
    out
}

/// The location that the heading of a list of the whole project prints: its one cabinet's.
const HEADING: &str = "+CAB";

/// Adds to `wrong` what the rows of `set` name otherwise than the list's page and its two files should.
fn named(q: &Q, kind: &str, set: &RowSet, wrong: &mut Vec<String>) {
    let mut places = places(q);
    // The cabinet itself, which the lists that tell one from another name beside its location (`enclosure_tag`).
    places.remove("-UC1");
    let page = PageRef::Generated {
        block: Id::from_uuid(Uuid::nil()),
        index: 0,
    };
    let on_page = printed(
        q,
        set,
        &RenderOptions {
            page: Some(page),
            ..RenderOptions::default()
        },
    );
    let csv = printed(q, set, &RenderOptions::default());
    let excel = Table::from_rowset(q, set, kind, kind, None);
    for (what, rows) in [("page", &on_page), ("CSV", &csv)] {
        let mut devices: BTreeMap<&str, Id<Device>> = BTreeMap::new();
        for (row, (_, texts)) in set.rows.iter().zip(rows) {
            for (cell, (_, text)) in row.cells.iter().zip(texts) {
                if let Cell::Tag(d) = cell
                    && devices.insert(text, *d).is_some_and(|other| other != *d)
                {
                    wrong.push(format!("{kind} {what}: two devices {text:?}"));
                }
            }
        }
    }
    for (i, ((id, page), (_, csv))) in on_page.iter().zip(&csv).enumerate() {
        for (n, ((column, page), (_, csv))) in page.iter().zip(csv).enumerate() {
            if own_words(kind, column) {
                continue;
            }
            let said = |what: &str, found: Vec<String>| {
                found
                    .into_iter()
                    .map(|f| format!("{kind} {column} {what}: {f}"))
                    .collect::<Vec<_>>()
            };
            wrong.extend(said("on its page", bare(page, &places, Some(HEADING))));
            wrong.extend(said("in its CSV", bare(csv, &places, None)));
            wrong.extend(said(
                "in Excel",
                bare(excel.rows[i].cells[n].text(), &places, None),
            ));
            if *page != csv.replace(&format!("{HEADING}-"), "-") {
                wrong.push(format!(
                    "{kind} {column} of {id}: the page {page:?}, the CSV {csv:?}"
                ));
            }
        }
    }
}

#[test]
fn a_list_names_a_device_by_all_but_what_its_heading_prints() {
    let m = model(&two_locations());
    let q = Q::new(&m);
    let places = places(&q);
    let mut wrong = Vec::new();
    for (kind, set) in lists(&q) {
        named(&q, kind, &set, &mut wrong);
        let block: ReportBlock = serde_json::from_value(
            json!({"id": Uuid::from_u128(1), "source": {"kind": kind}, "form": Uuid::from_u128(2)}),
        )
        .expect("a report block");
        for note in page_head(&q, &block) {
            let found = bare(&note.english(), &places, Some(HEADING));
            wrong.extend(found.into_iter().map(|f| format!("{kind} head: {f}")));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The rework list has one heading for both states, on its page and in its files, and it is written once: a device of the
/// cabinet reads bare in it and any other with its location, so that the two breakers of one tag are two rows to a
/// reader. The changes are of every trade, and the list is read in both directions, for what goes and what comes.
#[test]
fn the_rework_list_names_the_devices_of_both_states_under_one_heading() {
    let base = two_locations();
    let mut now = base.clone();
    let m = model(&base);
    let ids = ["-101F1", "-102F1"].map(|t| device(&model(&sample()), t));
    let parts = ids.clone().map(|id| record(&mut now, &id)["parts"].take());
    for (id, part) in ids.iter().rev().zip(parts) {
        record(&mut now, id)["parts"] = part;
    }
    // The other ends of the wires and of the tubes, one with the next.
    for tube in [true, false] {
        let of_kind: Vec<usize> = (0..now.1.len())
            .filter(|i| now.1[*i]["$k"] == "connection" && now.1[*i]["kind"]["fluid"].is_object() == tube)
            .filter(|i| ["a", "b"].iter().all(|end| now.1[*i][end]["cp"].is_array()))
            .collect();
        for pair in of_kind.chunks_exact(2) {
            let [one, next] = [pair[0], pair[1]].map(|i| (now.1[i]["a"].clone(), now.1[i]["b"].clone()));
            if one.0 != next.1 && next.0 != one.1 {
                now.1[pair[0]]["b"] = next.1;
                now.1[pair[1]]["b"] = one.1;
            }
        }
    }
    let mut new = record(&mut now, &ids[0]).clone();
    new["id"] = json!(Uuid::from_u128(1));
    new["tag"]["frozen"] = json!({"text": "F8"});
    now.1.push(new);
    let after = model(&now);
    let mut wrong = Vec::new();
    for (base, now) in [(&m, &after), (&after, &m)] {
        let (base, now) = (Q::new(base), Q::new(now));
        let set = kinds::rework_rows(&base, &now, &ew_derive::rework(&base, &now));
        let rows = printed(&now, &set, &RenderOptions::default());
        let mut places = places(&now);
        places.remove("-UC1");
        for (id, cells) in &rows {
            for (column, text) in cells.iter().filter(|(c, _)| !own_words("rework", c)) {
                // "marker at -Q1:2: -F1:1 → -F2:1" quotes the marker's own text after the end it is on.
                let text: String = (text.split_inclusive("; "))
                    .map(|part| match part.split_once(": ") {
                        Some((at, _)) if at.starts_with("marker at ") => at,
                        _ => part,
                    })
                    .collect();
                let found = bare(&text, &places, Some(HEADING));
                wrong.extend(found.into_iter().map(|f| format!("{id} {column}: {f}")));
                if text.contains(&format!("{HEADING}-")) {
                    wrong.push(format!("{id} {column}: {text}"));
                }
            }
        }
        let breakers: Vec<String> = (rows.iter())
            .map(|(_, cells)| cells.iter().map(|(_, c)| format!("{c}|")).collect::<String>())
            .filter(|r| r.starts_with("Replace device|") && r.contains(SHARED))
            .collect();
        assert_eq!(breakers.len(), 2, "{breakers:#?}");
        assert!(
            breakers[0].contains("+FLD-F9") != breakers[1].contains("+FLD-F9"),
            "{breakers:#?}"
        );
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The tube list's Location change names an end without a location in words instead of printing an empty side.
#[test]
fn tube_list_names_an_end_without_a_location() {
    let mut recs = sample();
    let fld = recs
        .1
        .iter()
        .find(|r| r["$k"] == "structure_node" && r["aspect"] == "location" && r["code"] == "FLD")
        .map(|r| r["id"].clone())
        .expect("a FLD location in the sample");
    let m = model(&recs);
    let q = Q::new(&m);
    let tube = q
        .get::<ew_derive::TubeRows>(())
        .iter()
        .find(|t| t.from.device.is_some() && t.to.device.is_some())
        .cloned()
        .expect("a tube between two devices in the sample");
    let (from, to) = (
        tube.from.device.expect("from device").as_uuid().to_string(),
        tube.to.device.expect("to device").as_uuid().to_string(),
    );
    drop(q);
    drop(m);
    for r in &mut recs.1 {
        let is_dev = r["$k"] == "device";
        if is_dev && r["id"] == to {
            r["structure"] = json!({"location": fld});
        } else if (is_dev && r["id"] == from) || matches!(r["$k"].as_str(), Some("page" | "folio_section")) {
            let obj = r.as_object_mut().expect("object");
            obj.remove("structure");
            if is_dev {
                obj.remove("parent");
            }
        }
    }
    let m = model(&recs);
    let q = Q::new(&m);
    let set = project_rows(&q, &ReportKind::TubeList, None).expect("tube list rows");
    let rows = printed(&q, &set, &RenderOptions::default());
    let location = rows
        .iter()
        .find_map(|(_, cells)| {
            cells
                .iter()
                .find(|(col, _)| col == "location")
                .map(|(_, v)| v.as_str())
        })
        .expect("a tube row with a location change");
    assert_eq!(location, "no location → +FLD");
    // A placeholder part number ("TBD") renders as "n.t.b." in Dutch across PLC lists and the tube list too.
    let mut tbd = sample();
    for doc in &mut tbd.2 {
        if let ew_schema::LibDocument::Part(copy) = doc
            && matches!(
                copy.item.part_number.as_str(),
                "EX-VTM-8" | "EW-GEN-TUB-6" | "EW-GEN-FIT-6" | "EW-GEN-STP-2"
            )
        {
            copy.item.part_number = "TBD".parse().expect("valid ident");
        }
        if let ew_schema::LibDocument::Part(copy) = doc
            && copy.item.part_number.as_str() == "EW-GEN-CYL-3"
            && let Some(cyl) = copy
                .item
                .sections
                .fluid
                .as_mut()
                .and_then(|f| f.cylinder.as_mut())
        {
            cyl.piston = Some(ew_units::Nm(25_500_000));
            cyl.rod = Some(ew_units::Nm(0));
        }
    }
    let m = model(&tbd);
    let q = Q::new(&m);
    let nl = RenderOptions {
        lang: Some("nl-NL".parse().expect("a language")),
        ..RenderOptions::default()
    };
    for (kind, col) in [
        (ReportKind::PlcOverview, "part"),
        (ReportKind::IoList, "part"),
        (ReportKind::PlcCardList, "part"),
        (ReportKind::TubeList, "part"),
        (ReportKind::TubeList, "fitting_b"),
        (ReportKind::TubeList, "tag"),
    ] {
        let set = project_rows(&q, &kind, None).expect("list rows");
        let vals: Vec<String> = printed(&q, &set, &nl)
            .into_iter()
            .flat_map(|(_, cells)| cells)
            .filter(|(c, _)| c == col)
            .map(|(_, v)| v)
            .collect();
        assert!(
            vals.iter().any(|v| v.contains("n.t.b.")) && vals.iter().all(|v| !v.contains("TBD")),
            "{kind:?}.{col}: {vals:?}"
        );
    }
    // Air consumption formats fractional cylinder dimensions with the project's decimal comma in Dutch.
    let air = project_rows(&q, &ReportKind::AirConsumption, None).expect("air rows");
    let cyls: Vec<String> = printed(&q, &air, &nl)
        .into_iter()
        .flat_map(|(_, cells)| cells)
        .filter(|(c, _)| c == "cylinder")
        .map(|(_, v)| v)
        .collect();
    assert!(
        cyls.iter().any(|v| v.starts_with("25,5 × 100 mm")) && cyls.iter().all(|v| !v.contains("25.5")),
        "air_consumption.cylinder: {cyls:?}"
    );
}
