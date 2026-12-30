// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every row of the Parts views carries its accessible name (doc 16 §10.1): the Workshop stock's rows, which a widget
//! laid over each for its drag left unnamed, and the rows of every scope of both shelves. Each view settles through
//! the accessible-name walker.

use crate::support::{self, Tmp, dispatch, settle};
use egui_kittest::kittest::Queryable as _;
use serde_json::json;

#[test]
fn every_row_of_the_parts_views_is_named() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "parts.stock", json!({}));
    settle(&mut h);
    let number = (h.state().shell().parts_place().expect("Parts").found.first())
        .map(|f| f.offer.part_number.clone())
        .expect("a part in the sample's stock");
    assert!(
        h.query_by_label_contains(&number).is_some(),
        "the stock row is named by its part number"
    );
    for shelf in ["parts", "symbols"] {
        for scope in ["all", "project", "mine"] {
            dispatch(&mut h, "parts.find", json!({ "shelf": shelf, "scope": scope }));
            settle(&mut h);
            // The view walked is the one asked for, and on the parts shelf the first row shown is named by its number.
            let place = h.state().shell().parts_place().expect("Parts");
            assert_eq!(
                (place.shelf_symbols, place.scope.word()),
                (shelf == "symbols", scope),
                "the view of {shelf} {scope}"
            );
            let first = (shelf == "parts")
                .then(|| {
                    place
                        .list_groups()
                        .into_iter()
                        .find_map(|(_, rows, _)| rows.first().copied())
                })
                .flatten()
                .map(|i| place.found[i].offer.part_number.clone());
            if let Some(number) = first {
                assert!(
                    h.query_by_label_contains(&number).is_some(),
                    "{shelf} {scope}: the row {number} is named"
                );
            }
        }
    }
    h.state_mut().shell_mut().shutdown();
}

/// Over the list of an empty stock stands Add the generic stock, with the sizes of the wires it adds; it is gone once
/// the stock holds something.
#[test]
fn an_empty_stock_offers_the_generic_stock_with_its_wire_sizes() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "parts.stock", json!({}));
    let parts: Vec<String> = (h.state().shell().parts_place().expect("Parts").found.iter())
        .map(|f| f.param())
        .collect();
    settle(&mut h);
    assert!(h.query_by_label_contains("The stock is empty").is_none());
    for part in parts {
        dispatch(&mut h, "parts.stock", json!({"op": "remove", "part": part}));
    }
    settle(&mut h);
    let empty = "The stock is empty. The lists contain no wires, ferrules, markers or glands. Add your own under a kind, or \
                 add the generic stock. It adds the starter parts after your own: wires of 0.75, 1.5 and 2.5 mm²";
    assert!(h.query_by_label_contains(empty).is_some());
    (h.get_all_by_label("Add the generic stock").next())
        .expect("the button over the list")
        .click();
    settle(&mut h);
    assert!(h.query_by_label_contains("The stock is empty").is_none());
    let found = &h.state().shell().parts_place().expect("Parts").found;
    assert!(!found.is_empty(), "the generic stock is in it");
    h.state_mut().shell_mut().shutdown();
}

/// The named stock row is still dragged to another place and clicked to open its part (doc 07 §5.10): the second
/// row of a kind dropped on the first goes first, and a click on a row opens it.
#[test]
fn a_stock_row_is_dragged_to_another_place_and_clicked_open() {
    use egui::{Event, Modifiers, PointerButton, Pos2};
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "parts.stock", json!({}));
    settle(&mut h);
    let numbers = |h: &egui_kittest::Harness<'_, ew_ui::app::App>| -> Vec<(String, String)> {
        let found = &h.state().shell().parts_place().expect("Parts").found;
        found
            .iter()
            .map(|f| (f.offer.kind.clone(), f.offer.part_number.clone()))
            .collect()
    };
    let before = numbers(&h);
    let (kind, first) = before[0].clone();
    let second = (before.iter().find(|(k, n)| *k == kind && *n != first))
        .map(|(_, n)| n.clone())
        .expect("two parts of one kind in the sample's stock");
    let centre = |h: &egui_kittest::Harness<'_, ew_ui::app::App>, number: &str| {
        let c = h.get_by_label_contains(number).rect().center();
        Pos2::new(c.x, c.y)
    };
    let press = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let (from, to) = (centre(&h, &second), centre(&h, &first));
    h.event(Event::PointerMoved(from));
    h.run_ok();
    h.event(press(from, true));
    h.run_ok();
    for step in 1..=4 {
        h.event(Event::PointerMoved(from + (to - from) * step as f32 / 4.0));
        h.run_ok();
    }
    h.event(press(to, false));
    settle(&mut h);
    let after = numbers(&h);
    let kind_order: Vec<&String> = after.iter().filter(|(k, _)| *k == kind).map(|(_, n)| n).collect();
    assert_eq!(
        kind_order[..2],
        [&second, &first],
        "dropped on the first, it goes first"
    );
    let at = centre(&h, &first);
    h.event(Event::PointerMoved(at));
    h.run_ok();
    h.event(press(at, true));
    h.event(press(at, false));
    settle(&mut h);
    let place = h.state().shell().parts_place().expect("Parts");
    let copy = place
        .found
        .iter()
        .find(|f| f.offer.part_number == first)
        .map(|f| f.copy);
    assert_eq!(
        place.sheet.as_ref().map(|o| o.sheet.copy),
        copy,
        "the click opened its part"
    );
    h.state_mut().shell_mut().shutdown();
}
