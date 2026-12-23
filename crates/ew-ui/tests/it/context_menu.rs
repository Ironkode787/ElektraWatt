// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The canvas's right-click menu is the quick way to what fits the thing under the pointer, each
//! test by the pointer on a copy of the sample: a terminal adds a terminal and opens its strip's editor; a wire offers
//! its route, marker, potential, cable and wire numbers, two wires a cable; a coil its free contacts and a contact its
//! coil; an interruption point its partner; the title block its fields; Shift+F10 opens the menu at the selection.

use crate::support;

use egui::{Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_ui::visual::{Driver, Input};
use ew_viewmodel::canvas::{pick, rect_centre};
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::ew_api::output::TableRep;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Dialog, Outcome};
use serde_json::json;
use support::{Tmp, dispatch, on_sample, screen, settle, wait_for_page};

use crate::wires_and_cables::{
    click, key, new_project, page_pixel, pixel_map, place_relay, starting_with, tables,
};

/// A window point on `id` (a symbol's or a wire's ID) where the canvas picks it and no link is: a third of the way
/// along a wire's segment (a selected wire's handles stand at the middles), else its rectangle's middle.
pub(crate) fn point_on(h: &Harness<'_, App>, id: &str) -> Pos2 {
    let c = h.state().shell().canvas().unwrap();
    let page = std::sync::Arc::clone(c.page());
    // The longest segment first: a short lead at a port lies within reach of the port's symbol.
    let mut segments: Vec<(i64, _)> = page
        .tables
        .connections
        .iter()
        .filter(|w| w.id.to_string() == id)
        .flat_map(|w| {
            w.polyline
                .windows(2)
                .map(|s| {
                    let length = (s[1].0 - s[0].0).abs() + (s[1].1 - s[0].1).abs();
                    let at = page
                        .snapper
                        .page_to_sheet(((2 * s[0].0 + s[1].0) / 3, (2 * s[0].1 + s[1].1) / 3));
                    (length, at)
                })
                .collect::<Vec<_>>()
        })
        .collect();
    segments.sort_by_key(|(length, _)| std::cmp::Reverse(*length));
    let segments = segments.into_iter().map(|(_, at)| at);
    let centres = page
        .entities
        .iter()
        .filter(|(e, _)| e.0.to_string() == id)
        .map(|(_, r)| rect_centre(*r));
    let at = segments
        .chain(centres)
        .find(|p| {
            c.link_at(*p).is_none()
                && pick(&page.entities, Some(*p), 0.0).is_some_and(|(e, _)| e.0.to_string() == id)
        })
        .expect("a point that picks it");
    screen(h, at)
}

/// A right click at `at`.
fn right_click(h: &mut Harness<'static, App>, at: Pos2) {
    crate::tools::right_click(h, at);
}

/// The first symbol of the page on show whose menu (as the window opens it over it) holds an entry for which `want`
/// holds; its ID.
fn rep_whose_menu(h: &mut Harness<'static, App>, want: &dyn Fn(&str, &str) -> bool) -> Option<String> {
    let ids: Vec<String> = h
        .state()
        .shell()
        .canvas()?
        .page()
        .tables
        .reps
        .iter()
        .map(|r| r.id.to_string())
        .collect();
    let found = ids.into_iter().find(|id| {
        dispatch(h, "select.set", json!({ "ids": [id] }));
        canvas_menu(h.state().shell(), MenuSpot::Object, None)
            .iter()
            .any(|i| i.enabled && want(i.id, &i.label))
    });
    dispatch(h, "select.set", json!({ "ids": [] }));
    found
}

/// The first page of the sample in page order with a symbol whose menu holds an entry `want` takes, left on show; the
/// symbol's ID.
fn find_rep(h: &mut Harness<'static, App>, want: &dyn Fn(&str, &str) -> bool) -> String {
    let folios: Vec<String> = h.state().shell().page_labels().to_vec();
    for folio in folios {
        dispatch(h, "page.goto", json!({ "folio": folio }));
        settle(h);
        wait_for_page(h);
        if let Some(id) = rep_whose_menu(h, want) {
            settle(h);
            return id;
        }
    }
    panic!("no symbol of the sample has such an entry");
}

/// The entry of the menu opened at `at` whose label holds `label`: of the widgets so named, the one whose left edge
/// is nearest the point (the menu opens there; Properties may name the same command).
fn entry<'h>(h: &'h Harness<'_, App>, at: Pos2, label: &'h str) -> egui_kittest::Node<'h> {
    h.query_all_by_label_contains(label)
        .min_by(|a, b| {
            let d =
                |n: &egui_kittest::Node<'_>| (n.rect().left() - at.x).abs() + (n.rect().top() - at.y).abs();
            d(a).total_cmp(&d(b))
        })
        .unwrap_or_else(|| panic!("{label} in the menu"))
}

/// The tops of the menu entries opened at `at` named `labels`, in the order given.
fn listed(h: &Harness<'_, App>, at: Pos2, labels: &[&str]) -> Vec<f32> {
    labels.iter().map(|l| entry(h, at, l).rect().top()).collect()
}

/// A right click on a terminal offers Place terminals on a page… and Edit strip above Cut; Edit strip opens the
/// Terminal strips navigator on its strip, and Place terminals on a page… floats the strip's next terminal at the
/// pointer.
#[test]
fn a_terminals_menu_adds_a_terminal_and_edits_its_strip() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    let terminal = find_rep(&mut h, &|id, _| id == "tool.place_terminal");
    let at = point_on(&h, &terminal);
    right_click(&mut h, at);
    let tops = listed(&h, at, &["Place terminals on a page", "Edit strip", "Cut"]);
    assert!(tops[0] < tops[2] && tops[1] < tops[2], "{tops:?}");
    entry(&h, at, "Edit strip").click();
    settle(&mut h);
    assert_eq!(h.state().shell().focused_navigator(), Some(NavKind::Strips));
    let at = point_on(&h, &terminal);
    right_click(&mut h, at);
    entry(&h, at, "Place terminals on a page").click();
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "place", "a terminal floats");
    h.state_mut().shell_mut().shutdown();
}

/// A terminal's menu is as wide as its widest entry: no label wraps onto a second line, and no entry stretches it.
#[test]
fn a_terminals_menu_is_as_wide_as_its_widest_entry() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    let terminal = find_rep(&mut h, &|id, _| id == "tool.place_terminal");
    let at = point_on(&h, &terminal);
    right_click(&mut h, at);
    let rows: Vec<egui::Rect> = [
        "Place terminals on a page",
        "Renumber devices",
        "Name the terminal strip here",
        "Copy",
    ]
    .iter()
    .map(|l| entry(&h, at, l).rect())
    .collect();
    assert!(
        rows.iter().all(|r| (r.height() - rows[0].height()).abs() < 0.5),
        "every label on one line: {rows:?}"
    );
    assert!(rows[0].width() < 360.0, "no wider than its entries: {rows:?}");
}

/// A right click on a wire offers Route, Wire marker, Potential…, Cable… and Show wire numbers on the pages
/// (which prints them); two wires selected offer Make cable from the selection…, which opens the cable's form.
#[test]
fn a_wires_menu_and_two_wires_make_a_cable() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    // A project that prints no wire numbers: the sample, which prints them, with them switched off.
    dispatch(&mut h, "project.wire_numbers", json!({"on": false}));
    settle(&mut h);
    let wires: Vec<String> = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .connections
        .iter()
        .filter(|w| w.kind == "wire")
        .map(|w| w.id.to_string())
        .take(2)
        .collect();
    let first = point_on(&h, &wires[0]);
    right_click(&mut h, first);
    // A wire neither turns nor mirrors: the menu (over the canvas, below the command bar) has no Rotate or Mirror.
    let canvas = h
        .get_all_by_role(egui::Role::Canvas)
        .next()
        .expect("the canvas")
        .rect();
    entry(&h, first, "Route");
    for label in ["Rotate", "Mirror", "Renumber devices"] {
        assert!(
            h.query_all_by_label_contains(label)
                .all(|n| !canvas.contains(n.rect().center())),
            "no {label} on a wire"
        );
    }
    let tops = listed(
        &h,
        first,
        &[
            "Route",
            "Wire annotation",
            "Potential…",
            "Cable…",
            "Show wire numbers on the pages",
            "Cut",
        ],
    );
    assert!(tops[..5].iter().all(|t| *t < tops[5]), "{tops:?}");
    assert!(!h.state().shell().wire_numbers_on());
    entry(&h, first, "Show wire numbers on the pages").click();
    settle(&mut h);
    assert!(h.state().shell().wire_numbers_on(), "the numbers print");
    // A click on the first wire, a Shift+click on the second: both selected, and a right click on the first keeps them.
    for (i, modifiers) in [(0, Modifiers::NONE), (1, Modifiers::SHIFT)] {
        let at = point_on(&h, &wires[i]);
        h.event(egui::Event::PointerMoved(at));
        h.run_ok();
        h.event(egui::Event::ModifiersChanged(modifiers));
        h.run_ok();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            });
            h.run_ok();
        }
        h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
        h.run_ok();
        settle(&mut h);
    }
    assert_eq!(h.state().shell().selection().items.len(), 2);
    let first = point_on(&h, &wires[0]);
    right_click(&mut h, first);
    assert_eq!(h.state().shell().selection().items.len(), 2);
    entry(&h, first, "Make cable from the selection").click();
    settle(&mut h);
    assert!(h.state().shell().dialog().is_some(), "the cable's form");
    h.state_mut().shell_mut().shutdown();
}

/// The window pixel of the middle of `rep`'s body.
fn body_pixel(d: &mut Driver, pixel: &impl Fn((i64, i64)) -> (i64, i64), rep: &TableRep) -> (i64, i64) {
    let [x0, y0, x1, y1] = rep.body;
    page_pixel(d, pixel, ((x0 + x1) / 2, (y0 + y1) / 2))
}

/// On a new project with a relay placed from the device browser, a right click on its coil offers its free
/// contacts by name; Add contact floats the contact, a click places it; a right click on the contact goes to the coil.
#[test]
fn a_coils_menu_adds_a_contact_and_a_contacts_menu_goes_to_the_coil() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = pixel_map(&mut d);
    place_relay(&mut d, (800, 500));
    let coil = tables(&mut d).reps[0].clone();
    let at = body_pixel(&mut d, &pixel, &coil);
    d.input(&Input::Click {
        at,
        button: PointerButton::Secondary,
        mods: Modifiers::NONE,
    });
    d.settle();
    let add = starting_with(&d, "Add contact ");
    d.input(&click(add));
    d.settle();
    assert_eq!(d.shell_mut().tool().name(), "place", "the contact floats");
    let to = (1100, 500);
    d.input(&Input::Hover { at: to });
    d.settle();
    d.input(&click(to));
    d.settle();
    d.input(&key("escape"));
    d.settle();
    let contact = tables(&mut d)
        .reps
        .iter()
        .find(|r| r.id != coil.id && r.device == coil.device)
        .cloned()
        .expect("the contact is placed on the coil's relay");
    let at = body_pixel(&mut d, &pixel, &contact);
    d.input(&Input::Click {
        at,
        button: PointerButton::Secondary,
        mods: Modifiers::NONE,
    });
    d.settle();
    let go = starting_with(&d, "Go to coil");
    d.input(&click(go));
    d.settle();
    let cursor = d
        .shell_mut()
        .canvas()
        .unwrap()
        .cursor()
        .expect("the cursor at the coil");
    let page = std::sync::Arc::clone(d.shell_mut().canvas().unwrap().page());
    let [x0, y0, x1, y1] = coil.body;
    let (a, b) = (
        page.snapper.page_to_sheet((x0, y0)),
        page.snapper.page_to_sheet((x1, y1)),
    );
    let reach = 10_000_000;
    assert!(
        (a.0.min(b.0) - reach..=a.0.max(b.0) + reach).contains(&cursor.0)
            && (a.1.min(b.1) - reach..=a.1.max(b.1) + reach).contains(&cursor.1),
        "{cursor:?} at the coil {a:?} {b:?}"
    );
    d.shell_mut().shutdown();
}

/// A click selects a coil and a right click on it, the pointer not moved between, gives
/// the coil's menu (its free contacts) and keeps it selected, not the page's menu (the click had cleared the hover the
/// menu read).
#[test]
fn a_right_click_after_a_click_gives_the_items_menu() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = pixel_map(&mut d);
    place_relay(&mut d, (800, 500));
    let coil = tables(&mut d).reps[0].clone();
    let at = body_pixel(&mut d, &pixel, &coil);
    d.input(&click(at));
    d.settle();
    assert_eq!(
        d.shell_mut().selection().items.first().map(|e| e.0),
        Some(coil.id),
        "the click selects the coil"
    );
    d.input(&Input::Click {
        at,
        button: PointerButton::Secondary,
        mods: Modifiers::NONE,
    });
    d.settle();
    starting_with(&d, "Add contact ");
    assert_eq!(
        d.shell_mut().selection().items.first().map(|e| e.0),
        Some(coil.id),
        "the coil stays selected"
    );
    d.shell_mut().shutdown();
}

/// Shift+F10, Shift held through the frame, as a real keyboard holds it.
fn shift_f10(h: &mut Harness<'_, App>) {
    h.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
    h.run_ok();
    for pressed in [true, false] {
        h.event(egui::Event::Key {
            key: egui::Key::F10,
            pressed,
            modifiers: Modifiers::SHIFT,
            repeat: false,
            physical_key: None,
        });
    }
    h.run_ok();
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_ok();
    settle(h);
}

/// The keyboard's menu is a right click's: with the symbol selected and the pointer on one of its pins it offers Rename
/// pin… and Mark not used, and with nothing selected and the pointer over the page it is the page's.
#[test]
fn the_keyboards_menu_is_the_right_clicks() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "104");
    dispatch(&mut h, "ui.focus", json!({"area": "canvas", "group": 0}));
    let page = std::sync::Arc::clone(h.state().shell().canvas().unwrap().page());
    // The menu's entries by their words, without the shortcuts behind them.
    let entries = |h: &Harness<'_, App>, at: Pos2| -> Vec<String> {
        h.get_all_by_role(egui::Role::Button)
            .filter(|n| n.rect().left() >= at.x - 1.0 && n.rect().width() > 100.0)
            .filter_map(|n| n.accesskit_node().label())
            .collect()
    };
    let has = |l: &[String], what: &str| l.iter().any(|e| e.starts_with(what));
    let rows = &page.tables;
    let pin = (rows.cps.iter())
        .find(|c| c.connections.is_empty() && !c.fluid && !c.closed && c.label.contains(':'))
        .expect("a free pin");
    let on_pin = screen(&h, page.snapper.page_to_sheet(pin.at));
    let symbol = rows.reps.iter().find(|r| r.id == pin.rep).expect("its symbol");
    let empty = |p: &(i64, i64)| pick(&page.entities, Some(*p), 10_000_000.0).is_none();
    let paper = (1..30)
        .map(|k| {
            page.snapper
                .page_to_sheet((symbol.body[0] + k * 10_000_000, symbol.body[3] + 20_000_000))
        })
        .find(empty)
        .map(|p| screen(&h, p))
        .expect("empty paper");
    for (selected, at, wanted) in [
        (vec![pin.rep.to_string()], on_pin, &["Rename pin", "Mark -"][..]),
        (Vec::new(), on_pin, &["Rename pin", "Mark -"]),
        (Vec::new(), paper, &["Paste"]),
    ] {
        dispatch(&mut h, "select.set", json!({ "ids": selected }));
        h.hover_at(at);
        settle(&mut h);
        shift_f10(&mut h);
        let by_key = entries(&h, at);
        for w in wanted {
            assert!(has(&by_key, w), "{w} at {at:?} with {selected:?}: {by_key:?}");
        }
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        dispatch(&mut h, "select.set", json!({ "ids": selected }));
        right_click(&mut h, at);
        settle(&mut h);
        assert_eq!(by_key, entries(&h, at), "a right click's entries");
        h.key_press(egui::Key::Escape);
        settle(&mut h);
    }
    h.state_mut().shell_mut().shutdown();
}

/// What the open menu offers is asked of the point it was opened at: the pointer lies over the menu by then. A right
/// click on a pole's tag offers Hide text, which hides it; one on the pole's body the pole's entries without it; one on
/// empty paper the page's. Shift+F10 with the pole selected offers what a right click on it does: Hide text with the
/// pointer on its tag.
#[test]
fn a_right_click_on_a_text_hides_it() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    let page = std::sync::Arc::clone(h.state().shell().canvas().unwrap().page());
    let pole = (page.tables.reps.iter())
        .find(|r| {
            let texts = || page.texts.iter().filter(|t| t.rep == r.id && !t.pin);
            let row = page
                .tables
                .reps
                .iter()
                .filter(|o| o.device == r.device && o.symbol == r.symbol);
            r.device.is_some() && row.count() == 3 && texts().count() > 0
        })
        .expect("the first of three poles")
        .clone();
    let tag = *page
        .texts
        .iter()
        .find(|t| t.rep == pole.id && !t.pin)
        .expect("its tag");
    let (lo, hi) = (tag.rect.min(), tag.rect.max());
    let on_tag = (i64::midpoint(lo.x.0, hi.x.0), i64::midpoint(lo.y.0, hi.y.0));
    let [[left, _], [_, low]] = [[pole.body[0], pole.body[1]], [pole.body[2], pole.body[3]]];
    let paper = screen(&h, page.snapper.page_to_sheet((left - 40_000_000, low)));
    let on_tag = screen(&h, page.snapper.page_to_sheet(on_tag));
    let hides = |h: &Harness<'_, App>| h.query_by_label("Hide text").is_some();

    right_click(&mut h, paper);
    assert!(!hides(&h) && h.query_by_label_contains("Page properties").is_some());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    let body = point_on(&h, &pole.id.to_string());
    right_click(&mut h, body);
    entry(&h, body, "Cut");
    assert!(!hides(&h), "no text lies there");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    dispatch(&mut h, "ui.focus", json!({"area": "canvas", "group": 0}));
    for (pointer, offered) in [(on_tag, true), (paper, false)] {
        h.hover_at(pointer);
        settle(&mut h);
        shift_f10(&mut h);
        assert!(
            h.get_all_by_label_contains("Properties of selection").count() > 0,
            "the pole's menu"
        );
        assert_eq!(hides(&h), offered);
        h.key_press(egui::Key::Escape);
        settle(&mut h);
    }
    right_click(&mut h, on_tag);
    settle(&mut h);
    entry(&h, on_tag, "Hide text").click();
    settle(&mut h);
    let shell = h.state().shell();
    let texts = &shell.canvas().unwrap().page().texts;
    let device = |rep| {
        page.tables
            .reps
            .iter()
            .find(|r| r.id == rep)
            .and_then(|r| r.device)
    };
    let named =
        |t: &&ew_viewmodel::ew_api::output::SlotTextBox| device(t.rep) == pole.device && t.slot == tag.slot;
    assert_eq!(texts.iter().find(named), None, "no pole of the row prints it");
    h.state_mut().shell_mut().shutdown();
}

/// An interruption point's menu goes to its partner and offers its direction and Continue on page….
#[test]
fn an_interruption_points_menu_goes_to_its_partner() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    let ip = find_rep(&mut h, &|_, label| label.starts_with("Go to partner "));
    let folio = h.state().shell().current_folio().map(str::to_owned);
    let view = h.state().shell().canvas().unwrap().viewport();
    let at = point_on(&h, &ip);
    right_click(&mut h, at);
    for label in ["Direction: Source", "Direction: Target", "Continue on page"] {
        entry(&h, at, label);
    }
    entry(&h, at, "Go to partner").click();
    settle(&mut h);
    let moved = h.state().shell().current_folio().map(str::to_owned) != folio
        || h.state().shell().canvas().unwrap().viewport() != view;
    assert!(moved, "the partner is shown");
    h.state_mut().shell_mut().shutdown();
}

/// A right click on the title block offers Title block fields… first, which opens its form, then what an
/// empty spot offers (Paste, Page properties, New page…); Shift+F10 opens the menu of the selection at it.
#[test]
fn the_title_blocks_menu_edits_its_fields_and_shift_f10_opens_the_menu() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    let band = {
        let c = h.state().shell().canvas().unwrap();
        let page = std::sync::Arc::clone(c.page());
        // The largest of the frame's bands, in page nm.
        let ticks = ew_viewmodel::ew_api::routing::Ticks::new(page.tables.grid);
        let b = *page
            .draft
            .keep_out
            .iter()
            .max_by_key(|r| i64::from(r.w()) * i64::from(r.h()))
            .expect("a frame band");
        let [x0, y0, x1, y1] = [ticks.nm(b.x0), ticks.nm(b.y0), ticks.nm(b.x1), ticks.nm(b.y1)];
        // A spot of the band where the canvas picks nothing.
        (1..8)
            .flat_map(|i| (1..8).map(move |j| (x0 + (x1 - x0) * i / 8, y0 + (y1 - y0) * j / 8)))
            .map(|p| page.snapper.page_to_sheet(p))
            .find(|p| pick(&page.entities, Some(*p), 0.0).is_none() && c.link_at(*p).is_none())
            .expect("an empty spot of the title block")
    };
    let at = screen(&h, band);
    right_click(&mut h, at);
    let tops = listed(
        &h,
        at,
        &["Title block fields", "Paste", "Page properties", "New page"],
    );
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
    entry(&h, at, "Title block fields").click();
    settle(&mut h);
    assert!(h.state().shell().dialog().is_some(), "the title block's form");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    // Shift+F10 with a symbol selected and the canvas holding the keys.
    let rep = h.state().shell().canvas().unwrap().page().tables.reps[0]
        .id
        .to_string();
    dispatch(&mut h, "select.set", json!({ "ids": [rep] }));
    dispatch(&mut h, "ui.focus", json!({"area": "canvas", "group": 0}));
    settle(&mut h);
    // The menu's entry, not the status bar's F1 line that names it when the pointer stands over it.
    let entry = |h: &Harness<'_, App>| {
        h.get_all_by_role(egui::Role::Button).any(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.contains("Properties of selection"))
        })
    };
    assert!(!entry(&h));
    shift_f10(&mut h);
    assert!(entry(&h), "the menu at the selection");
    h.state_mut().shell_mut().shutdown();
}

/// A right click on a strip's row in the Terminal strips navigator offers Place terminals on a page… and Edit strip, as
/// the strip's terminals do on the page; Edit strip opens the strip editor on it.
#[test]
fn a_strip_rows_menu_edits_the_strip() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "navigator.show", json!({ "kind": "strips" }));
    settle(&mut h);
    let name = h
        .state()
        .shell()
        .shown_rows(NavKind::Strips)
        .into_iter()
        .find(|r| r.role == "strip")
        .map(|r| r.name)
        .expect("a strip row");
    h.get_by_label(&name).click_secondary();
    settle(&mut h);
    assert!(h.query_by_label_contains("Place terminals on a page").is_some());
    h.get_by_label_contains("Edit strip").click();
    settle(&mut h);
    let shell = h.state().shell();
    assert_eq!(shell.focused_navigator(), Some(NavKind::Strips));
    assert!(
        shell.nav(NavKind::Strips).and_then(|n| n.table_mode()).is_some(),
        "the strip editor"
    );
    h.state_mut().shell_mut().shutdown();
}

/// A point near the left end of the first tree item whose name starts with `name` (a row's text may be wider than the
/// pane).
fn item_at(h: &Harness<'_, App>, name: &str) -> Pos2 {
    h.get_all_by_role(egui::Role::TreeItem)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(name)))
        .unwrap_or_else(|| panic!("no tree item {name}"))
        .rect()
        .left_center()
        + egui::vec2(12.0, 0.0)
}

/// A right click on a device's row in the Devices navigator selects it and offers what its symbol offers on
/// the page (Choose part…, from the same function), Go to its first placement and
/// Properties of selection; Choose part… opens the part dialog for it and Go to shows its first placement.
#[test]
fn a_device_rows_menu_offers_what_its_symbol_offers_and_goes_to_it() {
    use ew_viewmodel::command_bar::navigator_row_menu;
    use ew_viewmodel::navigators::NavRole;
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "navigator.show", json!({ "kind": "devices" }));
    settle(&mut h);
    // -103F1 is placed on 103, not on the page shown: reveal its row.
    let node = {
        let shell = h.state().shell();
        let t = shell.nav(NavKind::Devices).and_then(|n| n.table()).unwrap();
        t.nodes
            .iter()
            .find(|n| n.role == NavRole::Device && n.label == "-103F1")
            .cloned()
            .expect("the row of -103F1")
    };
    dispatch(
        &mut h,
        "navigator.row",
        json!({ "kind": "devices", "key": node.key }),
    );
    settle(&mut h);
    let at = item_at(&h, "-103F1, device");
    right_click(&mut h, at);
    for label in ["Go to 103-C2", "Replace part…", "Properties of selection"] {
        entry(&h, at, label);
    }
    let shell = h.state().shell();
    assert!(
        shell.nav(NavKind::Devices).unwrap().marked().contains(&node.key),
        "the right click selected the row"
    );
    entry(&h, at, "Replace part…").click();
    settle(&mut h);
    assert!(h.state().shell().dialog().is_some(), "the part dialog");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    let row = navigator_row_menu(h.state().shell(), NavKind::Devices, &node);
    let at = item_at(&h, "-103F1, device");
    right_click(&mut h, at);
    entry(&h, at, "Go to 103-C2").click();
    settle(&mut h);
    wait_for_page(&mut h);
    assert_eq!(h.state().shell().current_folio(), Some("103"));
    // On the page its symbol, selected by Go to, offers the same entries (but Go to and Properties, which the page's
    // general entries hold, and Location…, the Devices list's own for many devices at once).
    let page: Vec<String> = canvas_menu(h.state().shell(), MenuSpot::Object, None)
        .into_iter()
        .map(|i| i.label)
        .collect();
    for item in row
        .iter()
        .filter(|i| i.id != "navigator.open" && i.id != "devices.set_location")
    {
        assert!(page.contains(&item.label), "{} on the page: {page:?}", item.label);
    }
    h.state_mut().shell_mut().shutdown();
}

/// A right click on a cable's row in the Cables navigator offers Cable… and Go to its first wire; Cable…
/// shows that wire's page with the cable's wires selected and opens the cable's form.
#[test]
fn a_cable_rows_menu_opens_the_cable_form() {
    use ew_viewmodel::navigators::NavRole;
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "navigator.show", json!({ "kind": "cables" }));
    settle(&mut h);
    let label = {
        let shell = h.state().shell();
        let t = shell.nav(NavKind::Cables).and_then(|n| n.table()).unwrap();
        t.nodes
            .iter()
            .enumerate()
            .find(|(i, n)| {
                n.role == NavRole::Cable
                    && t.nodes
                        .iter()
                        .any(|c| c.parent == u32::try_from(*i).ok() && c.open.is_some())
            })
            .map(|(_, n)| n.label.clone())
            .expect("a cable with a wire")
    };
    let at = item_at(&h, &format!("{label}, cable"));
    right_click(&mut h, at);
    entry(&h, at, "Go to ");
    entry(&h, at, "Cable…").click();
    settle(&mut h);
    let shell = h.state().shell();
    let Some(Dialog::Form(form)) = shell.dialog() else {
        panic!("the cable's form");
    };
    assert_eq!(form.action, "cable.from_wires");
    // The form lists the cable's wires; those on the page shown are selected.
    let rows = &form.table.as_ref().expect("the wires").rows;
    let selected = shell.selection().items.len();
    assert!(
        selected > 0 && selected <= rows.len(),
        "{selected} of {}",
        rows.len()
    );
    h.state_mut().shell_mut().shutdown();
}

/// A right click on a page's row in the Pages tree opens the page and offers what the Page tab offers for it;
/// Title block fields… opens that page's form.
#[test]
fn a_page_rows_menu_edits_the_pages_title_block() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    let title = h
        .state()
        .shell()
        .page_rows()
        .iter()
        .find(|r| r.folio == "103")
        .map(|r| r.title.clone())
        .unwrap();
    let at = item_at(&h, &format!("103 {title}, page"));
    right_click(&mut h, at);
    wait_for_page(&mut h);
    assert_eq!(h.state().shell().current_folio(), Some("103"), "the page opened");
    for label in [
        "Open page in a new tab",
        "Page properties",
        "New page…",
        "Delete page",
    ] {
        entry(&h, at, label);
    }
    entry(&h, at, "Title block fields…").click();
    settle(&mut h);
    assert!(h.state().shell().dialog().is_some(), "the title block's form");
    h.state_mut().shell_mut().shutdown();
}

/// On a new project with a relay placed, its row in the Devices navigator offers its free contacts by name,
/// which float the contact; Join device… is offered on a contact that another relay can take, never on a coil that no
/// other device can take; a symbol's menu offers Rotate.
#[test]
fn a_relay_rows_menu_adds_a_contact_and_join_is_offered_where_it_can_join() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let pixel = pixel_map(&mut d);
    place_relay(&mut d, (800, 500));
    let coil = tables(&mut d).reps[0].clone();
    let device = coil.device.unwrap();
    let at = body_pixel(&mut d, &pixel, &coil);
    d.input(&Input::Click {
        at,
        button: PointerButton::Secondary,
        mods: Modifiers::NONE,
    });
    d.settle();
    // In the menu beside the pointer, below the command bar.
    assert!(
        d.labels()
            .iter()
            .any(|(l, p)| l.starts_with("Rotate clockwise") && p.0 > at.0 - 10 && p.1 > 200),
        "a symbol's menu offers Rotate"
    );
    starting_with(&d, "Add contact ");
    assert!(
        !d.labels().iter().any(|(l, _)| l.starts_with("Join device")),
        "no Join device… on a coil no other device can take"
    );
    d.input(&key("escape"));
    d.settle();
    // The relay's row in the Project pane's Devices list: its free contacts.
    d.input(&click(d.find("Devices").expect("the Devices tab")));
    d.settle();
    let shell = d.shell_mut();
    let (row_key, row_label) = shell
        .nav(NavKind::Devices)
        .and_then(|n| n.table())
        .and_then(|t| t.nodes.iter().find(|n| n.records.first() == Some(&device)))
        .map(|n| (n.key.clone(), n.label.clone()))
        .expect("the relay's row");
    assert_eq!(
        shell.dispatch("navigator.row", &json!({ "kind": "devices", "key": row_key })),
        Outcome::Done
    );
    d.settle();
    let row = starting_with(&d, &format!("{row_label}, device"));
    d.input(&Input::Click {
        at: row,
        button: PointerButton::Secondary,
        mods: Modifiers::NONE,
    });
    d.settle();
    d.input(&click(starting_with(&d, "Add contact ")));
    d.settle();
    assert_eq!(d.shell_mut().tool().name(), "place", "the contact floats");
    let to = (1100, 500);
    d.input(&Input::Hover { at: to });
    d.settle();
    d.input(&click(to));
    d.settle();
    d.input(&key("escape"));
    d.settle();
    // A second relay: the contact can join it.
    place_relay(&mut d, (800, 650));
    let contact = tables(&mut d)
        .reps
        .iter()
        .find(|r| r.id != coil.id && r.device == coil.device)
        .cloned()
        .expect("the contact is placed");
    let at = body_pixel(&mut d, &pixel, &contact);
    d.input(&Input::Click {
        at,
        button: PointerButton::Secondary,
        mods: Modifiers::NONE,
    });
    d.settle();
    starting_with(&d, "Join device");
    d.shell_mut().shutdown();
}

/// Every non-checkable entry in every context menu across navigators, canvas spots, connection points,
/// `SELECTION_GROUPS`, `PASTE`, `part_menu`, and `station_tools` resolves to a valid `IconId`.
#[test]
fn every_context_menu_entry_has_a_valid_icon() {
    use ew_ui::icons::IconId;
    use ew_viewmodel::actions::{ActionItem, MenuEntry, find, station_tools};
    use ew_viewmodel::command_bar::{
        PASTE, SELECTION_GROUPS, Tab, command_bar_of, navigator_row_menu, pages_tree_menu,
    };

    let mut missing: Vec<String> = Vec::new();
    let resolve = |item: &ActionItem| -> Option<IconId> {
        item.icon
            .or_else(|| find(item.id).and_then(|m| m.icon))
            .and_then(IconId::from_key)
    };
    let mut check = |where_: &str, items: &[ActionItem]| {
        for item in items {
            if item.checked {
                continue;
            }
            if resolve(item).is_none() {
                missing.push(format!(
                    "{where_}: action `{}` ({:?}) has no valid IconId (item.icon={:?}, meta.icon={:?})",
                    item.id,
                    item.label,
                    item.icon,
                    find(item.id).and_then(|m| m.icon),
                ));
            }
        }
    };

    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");

    // 1. Every NavKind row menu (+ Pages tree menu).
    for kind in NavKind::ALL {
        let _ = h
            .state_mut()
            .shell_mut()
            .dispatch("navigator.show", &json!({ "kind": kind.word(), "on": true }));
        let nodes = h
            .state()
            .shell()
            .nav(kind)
            .and_then(|n| n.table())
            .map(|t| t.nodes.clone())
            .unwrap_or_default();
        for node in &nodes {
            let items = navigator_row_menu(h.state().shell(), kind, node);
            check(&format!("navigator {:?} row {}", kind, node.key), &items);
        }
    }
    let tree_rows = h.state().shell().shown_rows(NavKind::Pages);
    for row in &tree_rows {
        let items = pages_tree_menu(h.state().shell(), row);
        check(&format!("pages_tree_menu {}", row.key), &items);
    }

    // 2. Canvas spot menus, object menus across all pages, and CP menus.
    let folios: Vec<String> = h.state().shell().page_labels().to_vec();
    for folio in &folios {
        dispatch(&mut h, "page.goto", json!({ "folio": folio }));
        dispatch(&mut h, "select.set", json!({ "ids": [] }));
        for spot in [MenuSpot::Sheet, MenuSpot::Frame] {
            let items = canvas_menu(h.state().shell(), spot, None);
            check(&format!("canvas {folio} {spot:?}"), &items);
        }
        let page = h.state().shell().canvas().unwrap().page().clone();
        let entity_ids: Vec<(String, Option<(i64, i64)>)> = page
            .tables
            .reps
            .iter()
            .map(|r| {
                let pt = page
                    .snapper
                    .page_to_sheet(((r.body[0] + r.body[2]) / 2, (r.body[1] + r.body[3]) / 2));
                (r.id.to_string(), Some(pt))
            })
            .chain(page.tables.connections.iter().map(|c| (c.id.to_string(), None)))
            .chain(page.tables.junctions.iter().map(|j| (j.id.to_string(), None)))
            .collect();
        for (id, at) in entity_ids {
            dispatch(&mut h, "select.set", json!({ "ids": [id] }));
            let items = canvas_menu(h.state().shell(), MenuSpot::Object, at);
            check(&format!("canvas {folio} object {id}"), &items);
        }
        for cp in &page.tables.cps {
            let items = h.state().shell().cp_menu(cp.id);
            check(&format!("cp_menu {folio} {}", cp.label), &items);
        }
        dispatch(&mut h, "select.set", json!({ "ids": [] }));
    }

    // 3. SELECTION_GROUPS and PASTE.
    let bar = command_bar_of(h.state().shell(), Tab::Draw);
    for g in bar.groups.iter().filter(|g| SELECTION_GROUPS.contains(&g.group)) {
        for b in &g.buttons {
            assert!(
                (!b.icon.is_empty())
                    .then_some(b.icon)
                    .and_then(IconId::from_key)
                    .is_some(),
                "SELECTION_GROUPS button `{}` has no valid IconId ({:?})",
                b.id,
                b.icon,
            );
            if let ew_viewmodel::command_bar::ButtonKind::Split(variants) = &b.kind {
                check(&format!("SELECTION_GROUPS split {}", b.id), variants);
            }
        }
    }
    for id in PASTE {
        let item = find(id).and_then(|m| m.icon).and_then(IconId::from_key);
        assert!(item.is_some(), "PASTE action `{id}` has no valid IconId");
    }

    // 4. station_tools menu.
    for (short, entry) in station_tools(h.state().shell()) {
        match entry {
            MenuEntry::Item(i) => check(&format!("station_tools {short}"), &[i]),
            MenuEntry::Submenu { items, .. } => check(&format!("station_tools submenu {short}"), &items),
            _ => {}
        }
    }

    // 5. part_menu in Parts place.
    dispatch(&mut h, "parts.open", json!({}));
    let first_part = h
        .state()
        .shell()
        .parts_place()
        .and_then(|p| p.found.first())
        .map(|r| r.param());
    assert!(first_part.is_some(), "sample has at least one part in Parts");
    if let Some(param) = first_part {
        dispatch(&mut h, "parts.open", json!({ "part": param }));
        let menu = h.state().shell().part_menu().expect("part_menu");
        check("part_menu.items", &menu.items);
        check("part_menu.used_by", &menu.used_by);
    }

    h.state_mut().shell_mut().shutdown();
    assert!(
        missing.is_empty(),
        "context menu entries without icons:\n{}",
        missing.join("\n")
    );
}
