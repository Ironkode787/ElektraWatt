// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replace in the station view gives a card another part of its own as Parts does (`part.assign`): its added parts
//! stay, and so does a bus line at its port.

use crate::common::{Tmp, click_at, done, grid_point, new_project, tables, toast};
use ew_viewmodel::ew_api::output::{RowValue, Uuid};
use ew_viewmodel::ew_api::{NewProjectKind, ProjectTemplate, Session, SessionOptions};
use ew_viewmodel::shell::ShellModel;
use serde_json::{Value, json};

/// A part of one's own saved in Parts, `number`, made as `start` says with `rows`; its copy.
fn own_part(s: &mut ShellModel, start: Value, number: &str, rows: &[(&str, &str)]) -> String {
    done(s, "parts.new", start);
    for (field, value) in [("manufacturer", "Example"), ("part_number", number)] {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    if !rows.is_empty() {
        done(s, "parts.row", json!({"table": "bus"}));
    }
    for (field, value) in rows {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    saved(s)
}

/// The part on show saved, its copy, and back on the page.
fn saved(s: &mut ShellModel) -> String {
    done(s, "parts.save", json!({}));
    let copy = s
        .parts_place()
        .expect("Parts")
        .sheet
        .as_ref()
        .expect("the part")
        .sheet
        .copy
        .to_string();
    done(s, "parts.back", json!({}));
    copy
}

/// A card of one's own like EW-GEN-DI-1, `number`, a PROFINET device; its copy.
fn own_card(s: &mut ShellModel, number: &str) -> String {
    done(s, "parts.open", json!({"part": "EW-GEN-DI-1"}));
    let rows = [
        ("bus.0.interface", "X1"),
        ("bus.0.bus", "profinet"),
        ("bus.0.role", "device"),
    ];
    own_part(s, json!({"like": true}), number, &rows)
}

/// A card like [`own_card`] with the variant of the rows `variant`; its copy.
fn own_variant_card(s: &mut ShellModel, number: &str, variant: &[(&str, &str, &str)]) -> String {
    done(s, "parts.open", json!({"part": "EW-GEN-DI-1"}));
    done(s, "parts.new", json!({"like": true}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", number)] {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    if let Some((table, ..)) = variant.first() {
        done(s, "parts.row", json!({"table": table}));
    }
    for (table, column, value) in variant {
        let field = format!("{table}[0].{column}");
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    saved(s)
}

/// The part uses of `card` as the property grid holds them.
fn part_rows(s: &mut ShellModel, card: Uuid) -> Vec<Value> {
    done(s, "select.set", json!({"ids": [card.to_string()]}));
    let sheet = s.property_grid().sheet().expect("a sheet");
    let row = (sheet.sections.iter())
        .flat_map(|section| &section.rows)
        .find(|r| r.ty.is_part_uses())
        .expect("the Part rows");
    let RowValue::One { json, .. } = &row.value else {
        panic!("{:?}", row.value);
    };
    json.as_array().expect("the uses").clone()
}

/// The variant of the own part of `card`.
fn variant_of(s: &mut ShellModel, card: Uuid) -> Option<String> {
    part_rows(s, card)[0]["part"]["variant"]
        .as_str()
        .map(str::to_owned)
}

/// The part uses of `card`: each its part's copy and added number.
fn uses(s: &mut ShellModel, card: Uuid) -> Vec<(String, Option<u64>)> {
    (part_rows(s, card).iter())
        .map(|u| {
            (
                u["part"]["copy"].as_str().expect("a copy").to_owned(),
                u["added"].as_u64(),
            )
        })
        .collect()
}

#[test]
fn a_card_replaced_in_the_rack_keeps_its_added_part_and_its_bus_line() {
    let tmp = Tmp::new("card-replace");
    let mut s = new_project(&tmp);
    let page = json!({"folio": "102", "type": "bus_topology", "title": "Network"});
    done(&mut s, "page.new", page);
    own_card(&mut s, "DI-A");
    let other = own_card(&mut s, "DI-B");
    let accessory = own_part(&mut s, json!({"start": "accessory"}), "ACC-1", &[]);

    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-2"}));
    done(&mut s, "plc.rack_create", json!({}));
    done(&mut s, "plc.rack_add", json!({"part": "DI-A"}));
    let station = s.station_tab().and_then(|t| t.station).expect("the station");
    let card = (s.station_shown().expect("the rack").rack.rows.iter())
        .find_map(|r| r.module.filter(|m| *m != station))
        .expect("the card");
    let params = json!({"devices": [card], "part": accessory, "mode": "append"});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "part.assign", "params": params}),
    );

    // A bus line from the station's PROFINET port to the card's.
    done(&mut s, "page.goto", json!({"folio": "102"}));
    // The bus symbol's copy and its library documents, as an empty project takes them.
    let (kind, options) = (NewProjectKind::Schematic, SessionOptions::default());
    let api = Session::new_project(ProjectTemplate::Builtin, kind, options).expect("a new project");
    let symbol = api.starter_symbol_copy("ew.gen.bus").expect("the bus symbol");
    let mut copies = api
        .starter_embed("ew.gen.bus")
        .map_or_else(Vec::new, |c| c.copies);
    // The bus ports' function definition, which a PROFINET port symbol brings with it.
    let port = api
        .starter_embed("ew.bus.pn-port@qet10")
        .expect("the port symbol")
        .copies;
    let more: Vec<Value> = port
        .into_iter()
        .filter(|d| d["$k"] == "fndef" && !copies.contains(d))
        .collect();
    copies.extend(more);
    let folio = s
        .page_rows()
        .iter()
        .find(|p| p.folio == "102")
        .expect("page 102")
        .id;
    for (device, k) in [(station, 10), (card, 40)] {
        let params = json!({
            "page": folio, "symbol": symbol, "pos": grid_point(&s, (k, 10)), "copies": copies,
            "target": {"device": {"device": device}},
        });
        done(
            &mut s,
            "command.run",
            json!({"cmd": "bus.place_ports", "params": params}),
        );
    }
    done(&mut s, "page.goto", json!({"folio": "102"}));
    // From the left: the head's DP socket, its X1 socket, and the card's X1.
    let mut sockets: Vec<(i64, i64)> = tables(&s).cps.iter().map(|c| c.at).collect();
    sockets.sort();
    assert_eq!(sockets.len(), 3, "{sockets:?}");
    done(&mut s, "tool.wire", json!({}));
    for at in [sockets[1], sockets[2]] {
        click_at(&mut s, at);
    }
    done(&mut s, "ui.dismiss", json!({}));
    let line = |s: &ShellModel| -> Vec<Vec<(i64, i64)>> {
        tables(s).connections.iter().map(|c| c.polyline.clone()).collect()
    };
    let before = line(&s);
    assert_eq!(before.len(), 1, "the bus line");

    done(&mut s, "plc.rack_editor", json!({"station": station.to_string()}));
    done(
        &mut s,
        "plc.rack_slot",
        json!({"op": "replace", "slot": 1, "part": "DI-B"}),
    );
    assert_eq!(uses(&mut s, card), [(other, None), (accessory, Some(1))]);
    done(&mut s, "page.goto", json!({"folio": "102"}));
    assert_eq!(line(&s), before, "the bus line stays at its ports");
}

#[test]
fn a_card_replaced_in_the_rack_keeps_its_variant_or_says_it_went() {
    let tmp = Tmp::new("card-replace-variant");
    let mut s = new_project(&tmp);
    let blue = [("variants", "key", "BU"), ("variants", "name", "Blue")];
    let first = own_variant_card(&mut s, "DI-A", &blue);
    own_variant_card(&mut s, "DI-B", &blue);
    own_variant_card(&mut s, "DI-C", &[]);
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-2"}));
    done(&mut s, "plc.rack_create", json!({}));
    done(&mut s, "plc.rack_add", json!({"part": "DI-A"}));
    let station = s.station_tab().and_then(|t| t.station).expect("the station");
    let card = (s.station_shown().expect("the rack").rack.rows.iter())
        .find_map(|r| r.module.filter(|m| *m != station))
        .expect("the card");
    let params = json!({"devices": [card], "part": first, "mode": "replace", "variant": "BU"});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "part.assign", "params": params}),
    );
    done(&mut s, "plc.rack_editor", json!({"station": station.to_string()}));
    let replace = |s: &mut ShellModel, part: &str| {
        done(
            s,
            "plc.rack_slot",
            json!({"op": "replace", "slot": 1, "part": part}),
        );
    };
    replace(&mut s, "DI-B");
    assert_eq!(variant_of(&mut s, card).as_deref(), Some("BU"));
    done(&mut s, "plc.rack_editor", json!({"station": station.to_string()}));
    replace(&mut s, "DI-C");
    let said = toast(&s);
    assert!(said.contains("has no variant BU"), "{said}");
}
