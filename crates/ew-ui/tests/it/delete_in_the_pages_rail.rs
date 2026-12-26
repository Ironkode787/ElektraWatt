// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Delete with the keyboard in the Pages rail takes a page only where the person chose its row there; the open page's
//! row, on which the cursor rests by itself, is no choice, and Delete is then the drawing's.

use crate::pneumatics_from_nothing::click_at;
use crate::relays_paste_and_ip_wires::{key, state};
use crate::support::{Tmp, driver_on_sample};

use egui::{Modifiers, PointerButton};
use ew_ui::visual::{Driver, Input};
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Focus, Outcome};
use serde_json::json;

/// Clicks the uppermost long line of the page shown (a card's pane may cover the lower part): its wire.
fn click_a_wire(d: &mut Driver) -> Uuid {
    let tables = std::sync::Arc::clone(&d.shell_mut().canvas().unwrap().page().tables);
    let (id, at) = (tables.connections.iter())
        .flat_map(|c| c.polyline.windows(2).map(|w| (c.id, w[0], w[1])))
        .filter(|(_, a, b)| a.1 == b.1 && (a.0 - b.0).abs() > 40_000_000)
        .min_by_key(|(_, a, _)| a.1)
        .map(|(id, a, b)| (id, (a.0.midpoint(b.0), a.1)))
        .expect("a wire");
    let at = d.shell_mut().canvas().unwrap().page().snapper.page_to_sheet(at);
    // The window pixel of it, from two pointer positions the canvas reports.
    let mut probe = |px: (i64, i64)| {
        d.input(&Input::Hover { at: px });
        d.settle();
        let p = state(d)["canvas"]["pointer_nm"].clone();
        (p[0].as_i64().unwrap(), p[1].as_i64().unwrap())
    };
    let (f0, f1) = ((700, 300), (1300, 500));
    let (s0, s1) = (probe(f0), probe(f1));
    let px = (
        f0.0 + (at.0 - s0.0) * (f1.0 - f0.0) / (s1.0 - s0.0),
        f0.1 + (at.1 - s0.1) * (f1.1 - f0.1) / (s1.1 - s0.1),
    );
    click_at(d, px);
    let chosen: Vec<Uuid> = d.shell_mut().selection().items.iter().map(|e| e.0).collect();
    assert_eq!(chosen, [id], "the click selects the wire");
    id
}

/// The wire `id` is on the page shown.
fn drawn(d: &mut Driver, id: Uuid) -> bool {
    let tables = std::sync::Arc::clone(&d.shell_mut().canvas().unwrap().page().tables);
    tables.connections.iter().any(|c| c.id == id)
}

/// Chooses the Pages row of the page `folio` with Ctrl+click (a plain click opens the page, which takes the keys).
fn choose_page(d: &mut Driver, folio: &str) {
    let name = (d.shell_mut().shown_rows(NavKind::Pages).into_iter())
        .find(|r| r.label.split(' ').next() == Some(folio))
        .map(|r| r.name)
        .expect("the page's row");
    let at = d.find(&name).expect("the row on show");
    d.input(&Input::Click {
        at,
        button: PointerButton::Primary,
        mods: Modifiers::COMMAND,
    });
    d.settle();
}

fn delete(d: &mut Driver) {
    d.input(&key("delete"));
    d.settle();
}

fn card(d: &mut Driver) -> bool {
    d.shell_mut().property_grid().card().is_some()
}

#[test]
fn delete_in_pages_takes_a_chosen_row_and_else_what_the_drawing_shows_selected() {
    let tmp = Tmp::new();
    let mut d = driver_on_sample(&tmp, "101");
    // A wire selected, then the rail's Project entry: the wire goes, no page is offered.
    let _ = d.shell_mut().dispatch("rail.show", &json!({"pane": "cables"}));
    d.settle();
    let wire = click_a_wire(&mut d);
    let shown = d.shell_mut().dispatch("rail.show", &json!({"pane": "project"}));
    assert_eq!(shown, Outcome::Done);
    d.settle();
    assert_eq!(d.shell_mut().focus(), Some(Focus::Navigator(NavKind::Pages)));
    delete(&mut d);
    assert!(!card(&mut d), "no page is offered");
    assert!(!drawn(&mut d, wire), "the wire is deleted");
    assert!(d.shell_mut().page_rows().iter().any(|r| r.folio == "101"));

    // A row clicked there is chosen: its page is offered. The card goes with the choice.
    choose_page(&mut d, "102");
    delete(&mut d);
    assert!(card(&mut d), "the chosen page is offered");
    let wire = click_a_wire(&mut d);
    assert!(!card(&mut d), "another thing chosen: the page's card is gone");

    // The room below the rows chooses nothing: the wire stays selected and is what Delete takes.
    let _ = d.shell_mut().dispatch("pages.filter", &json!({"text": "102"}));
    d.settle();
    let below = |d: &mut Driver| {
        let last = d
            .shell_mut()
            .shown_rows(NavKind::Pages)
            .last()
            .unwrap()
            .name
            .clone();
        let at = d.find(&last).unwrap();
        (at.0, at.1 + 60)
    };
    let at = below(&mut d);
    click_at(&mut d, at);
    assert_eq!(d.shell_mut().focus(), Some(Focus::Navigator(NavKind::Pages)));
    delete(&mut d);
    assert!(!card(&mut d) && !drawn(&mut d, wire), "the wire is deleted");

    // Nor does it keep an earlier choice.
    choose_page(&mut d, "102");
    delete(&mut d);
    assert!(card(&mut d));
    let at = below(&mut d);
    click_at(&mut d, at);
    assert!(!card(&mut d), "the card goes with the row");
    let rev = d.shell_mut().revision();
    delete(&mut d);
    assert!(!card(&mut d), "nothing is chosen");
    assert_eq!(d.shell_mut().revision(), rev);
    d.shell_mut().shutdown();
}
