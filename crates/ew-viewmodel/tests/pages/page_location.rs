// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A location does not crowd the drawing (a card given the location +CAB1 must not print "+CAB1-102A1-A1" into the
//! next card's tag): on a page without a location of its own whose
//! devices all have one location, the tags leave it out; a device of another location brings it back.

use crate::common;

use common::{Tmp, at, done};
use ew_viewmodel::shell::ShellModel;
use serde_json::json;

/// The texts the page on show prints.
fn texts(shell: &ShellModel) -> Vec<String> {
    use ew_dl::{Item, ItemKind};
    fn walk(items: &[Item], out: &mut Vec<String>) {
        for item in items {
            match &item.kind {
                ItemKind::Glyphs(run) => out.push(run.text.clone()),
                ItemKind::Group(group) => walk(&group.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&shell.canvas().unwrap().page().list.items, &mut out);
    out
}

/// A miniature circuit breaker placed at grid index `k` of the page shown; its representation.
fn mcb_at(s: &mut ShellModel, k: (i64, i64)) -> String {
    let before: Vec<_> = s
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .map(|r| r.id)
        .collect();
    done(s, "place.pick", json!({"symbol": "ew.iec.mcb-1p@qet10"}));
    let sn = &s.canvas().unwrap().page().snapper;
    let p = sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)));
    done(s, "canvas.press", at(p, json!({"alt": true})));
    done(s, "canvas.release", at(p, json!({"alt": true})));
    let _ = s.dispatch("ui.dismiss", &json!({}));
    let _ = s.dispatch("ui.dismiss", &json!({}));
    s.canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find(|r| !before.contains(&r.id))
        .expect("a new symbol")
        .id
        .to_string()
}

/// The location `code` given to each of `reps`' devices, as Properties gives it (its Effective location row).
fn locate(s: &mut ShellModel, reps: &[String], code: &str) {
    for rep in reps {
        done(s, "select.set", json!({"ids": [rep]}));
        done(
            s,
            "props.set",
            json!({"row": "device/derived.structure.location", "value": code}),
        );
    }
}

#[test]
fn a_page_whose_devices_share_a_location_prints_their_tags_without_it() {
    let tmp = Tmp::new("page-location");
    let mut s = common::new_project(&tmp);
    let a = mcb_at(&mut s, (20, 20));
    let b = mcb_at(&mut s, (40, 20));
    for code in ["CAB1", "CAB2"] {
        done(
            &mut s,
            "structure.new",
            json!({"kind": "location", "designation": code}),
        );
    }
    locate(&mut s, &[a, b.clone()], "+CAB1");
    // The title block of the frame names the page's location; the tags leave it out.
    let shown = texts(&s);
    assert!(
        !shown.iter().any(|t| t.contains("+CAB1-")),
        "the shared location is left out: {shown:?}"
    );
    // A device of another location: the page's devices no longer share one, so each tag says its own.
    locate(&mut s, &[b], "+CAB2");
    let shown = texts(&s);
    assert!(
        shown.iter().any(|t| t.contains("+CAB1-")) && shown.iter().any(|t| t.contains("+CAB2-")),
        "{shown:?}"
    );
    s.shutdown();
}

/// The location node the page of folio `folio` names in its Properties, shown with the page; `None` for none.
fn page_location(s: &mut ShellModel, folio: &str) -> Option<String> {
    use ew_viewmodel::ew_api::output::RowValue;
    done(s, "page.goto", json!({"folio": folio}));
    let sheet = s.property_grid().sheet().cloned().expect("the page's Properties");
    match ew_viewmodel::properties::find_row(&sheet, "page/structure.location").map(|(_, r)| &r.value) {
        Some(RowValue::One { json, .. }) => json.as_str().map(str::to_owned),
        _ => None,
    }
}

/// Four persona runs: a field sensor placed on a page made by New page "of +CAB" got no location, as did a card on
/// its page made from the rack, so the layout never saw them. A page made by New page takes the location of the page
/// it is made after, the one open (the devices drawn on it take it from there); a page made after one without a
/// location has none; a card's own page made from the rack takes the location of its station's page.
#[test]
fn a_new_page_takes_the_location_of_the_page_it_is_made_after() {
    let tmp = Tmp::new("new-page-location");
    let mut s = common::new_project(&tmp);
    done(
        &mut s,
        "page.new",
        json!({"folio": "150", "type": "multi_line", "title": "Spare"}),
    );
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "CAB"}),
    );
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(
        &mut s,
        "props.set",
        json!({"row": "page/structure.location", "value": "+CAB"}),
    );
    let cab = page_location(&mut s, "101");
    assert!(cab.is_some(), "101 is at +CAB");
    // Made after 101, open: +CAB.
    done(
        &mut s,
        "page.new",
        json!({"folio": "102", "type": "multi_line", "title": "Field"}),
    );
    assert_eq!(page_location(&mut s, "102"), cab);
    // Made after 150, which has none: none.
    done(&mut s, "page.goto", json!({"folio": "150"}));
    done(
        &mut s,
        "page.new",
        json!({"folio": "151", "type": "multi_line", "title": "More"}),
    );
    assert_eq!(page_location(&mut s, "151"), None);
    // A CPU drawn on 101 with a card in its rack: the card's own page takes 101's location.
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(
        &mut s,
        "tool.black_box",
        json!({"part": "EW-GEN-CPU-1", "template": 0}),
    );
    // Its box by two corners; its view opens beside the page.
    for k in [(10, 10), (16, 18)] {
        let sn = &s.canvas().unwrap().page().snapper;
        let p = sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)));
        done(&mut s, "cursor.set", at(p, json!({})));
        done(&mut s, "canvas.activate", json!({}));
    }
    assert!(s.station_tab().is_some(), "the CPU's view");
    done(&mut s, "plc.rack_add", json!({"slot": 1, "part": "EW-GEN-DI-1"}));
    let before: Vec<String> = s.page_rows().iter().map(|r| r.folio.clone()).collect();
    done(&mut s, "plc.rack_next", json!({"step": "draw"}));
    let made: Vec<String> = s
        .page_rows()
        .iter()
        .map(|r| r.folio.clone())
        .filter(|f| !before.contains(f))
        .collect();
    assert!(!made.is_empty(), "the card's page");
    for folio in made {
        assert_eq!(page_location(&mut s, &folio), cab, "{folio}");
    }
    s.shutdown();
}
