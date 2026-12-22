// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! By the window's own path: clicks, drags and keys.

use crate::support::Tmp;

use egui::{Modifiers, PointerButton};
use ew_ui::visual::{Driver, Input, parse_chord};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::script::state_json;
use ew_viewmodel::shell::Outcome;
use serde_json::{Value, json};

pub(crate) fn click(at: (i64, i64)) -> Input {
    Input::Click {
        at,
        button: PointerButton::Primary,
        mods: Modifiers::NONE,
    }
}

pub(crate) fn key(chord: &str) -> Input {
    let (key, mods) = parse_chord(chord).unwrap();
    Input::Key { key, mods, repeat: 1 }
}

pub(crate) fn typed(text: &str) -> Input {
    Input::Type {
        text: text.to_owned(),
    }
}

pub(crate) fn state(d: &mut Driver) -> Value {
    serde_json::from_str(&state_json(d.shell_mut())).unwrap()
}

/// The centre of the first widget whose accessible name starts with `prefix`.
pub(crate) fn starting_with(d: &Driver, prefix: &str) -> (i64, i64) {
    d.labels()
        .into_iter()
        .find(|(l, _)| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no widget named {prefix:?}"))
        .1
}

/// A driver over a new project from the built-in template, on its first page.
pub(crate) fn new_project(tmp: &Tmp) -> Driver {
    crate::support::driver_on_new_project(tmp, tmp.config())
}

/// The tags of the Devices navigator's device rows (its labels start with the tag).
fn devices(d: &mut Driver) -> Vec<String> {
    let _ = d
        .shell_mut()
        .dispatch("navigator.show", &json!({"kind": "devices"}));
    d.settle();
    let t = d
        .shell_mut()
        .nav(NavKind::Devices)
        .unwrap()
        .table()
        .unwrap()
        .clone();
    let mut tags: Vec<String> = t
        .nodes
        .iter()
        .filter(|n| n.role == NavRole::Device)
        .map(|n| n.label.clone())
        .collect();
    tags.sort();
    tags
}

/// Places the relay of the device browser's Relays (its coil, the part's main function) at `at`, then Escape.
pub(crate) fn place_relay(d: &mut Driver, at: (i64, i64)) {
    d.input(&click(d.find("Device").unwrap()));
    d.settle();
    d.input(&typed("relay"));
    d.settle();
    d.input(&Input::DoubleClick {
        at: starting_with(d, "Relay with four"),
        mods: Modifiers::NONE,
    });
    d.input(&Input::Hover { at });
    d.settle();
    d.input(&click(at));
    d.settle();
    d.input(&key("escape"));
    d.settle();
}

/// The window pixel of the middle of the symbol placed at the window pixel `at` (the entity rectangle nearest the
/// sheet point there): a click on its body selects it at any zoom.
fn body_at(d: &mut Driver, at: (i64, i64)) -> (i64, i64) {
    let pixel = pixel_map(d);
    d.input(&Input::Hover { at });
    d.settle();
    let p = state(d)["canvas"]["pointer_nm"].clone();
    let p = (p[0].as_i64().unwrap(), p[1].as_i64().unwrap());
    let c = d.shell_mut().canvas().unwrap();
    let r = c
        .page()
        .entities
        .iter()
        .map(|(_, r)| *r)
        .min_by_key(|r| {
            let m = ((r.min().x.0 + r.max().x.0) / 2, (r.min().y.0 + r.max().y.0) / 2);
            (m.0 - p.0).abs() + (m.1 - p.1).abs()
        })
        .expect("a symbol");
    pixel(((r.min().x.0 + r.max().x.0) / 2, (r.min().y.0 + r.max().y.0) / 2))
}

/// The window pixel of a sheet point, from two pointer positions the canvas reports.
pub(crate) fn pixel_map(d: &mut Driver) -> impl Fn((i64, i64)) -> (i64, i64) + use<> {
    let probe = |d: &mut Driver, at: (i64, i64)| {
        d.input(&Input::Hover { at });
        d.settle();
        let p = state(d)["canvas"]["pointer_nm"].clone();
        (p[0].as_i64().unwrap(), p[1].as_i64().unwrap())
    };
    let (f0, f1) = ((700, 400), (1000, 700));
    let (s0, s1) = (probe(d, f0), probe(d, f1));
    move |sheet: (i64, i64)| {
        (
            f0.0 + (sheet.0 - s0.0) * (f1.0 - f0.0) / (s1.0 - s0.0),
            f0.1 + (sheet.1 - s0.1) * (f1.1 - f0.1) / (s1.1 - s0.1),
        )
    }
}

/// The window pixel of a page point.
pub(crate) fn page_pixel(
    d: &mut Driver,
    pixel: &impl Fn((i64, i64)) -> (i64, i64),
    p: (i64, i64),
) -> (i64, i64) {
    pixel(d.shell_mut().canvas().unwrap().page().snapper.page_to_sheet(p))
}

/// The page point of the connection point labelled `label` on the page shown.
pub(crate) fn cp_at(d: &mut Driver, label: &str) -> (i64, i64) {
    let tables = std::sync::Arc::clone(&d.shell_mut().canvas().unwrap().page().tables);
    tables
        .cps
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("no connection point {label}"))
        .at
}

/// A contact of -102K1 picked from the device browser's "In this project" must not give a second relay. The
/// part's contact row names the relay it fills, and placing it fills that relay's free contact: one device.
#[test]
fn a_contact_picked_in_the_browser_fills_the_relay_of_the_project() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    place_relay(&mut d, (900, 450));
    assert_eq!(devices(&mut d), ["-1K1"]);
    d.input(&click(d.find("Device").unwrap()));
    d.settle();
    d.input(&click(starting_with(&d, "In this project")));
    d.settle();
    // The part's row, opened to its functions by the keys: Tab to the tree, Tab to the table, Right opens it.
    d.input(&click(starting_with(&d, "Relay with four")));
    d.input(&key("tab"));
    d.input(&key("tab"));
    d.input(&key("arrowright"));
    d.settle();
    let row = d
        .labels()
        .into_iter()
        .find(|(l, _)| l.starts_with("2 of 5"))
        .expect("the part's second function");
    assert!(
        row.0.contains("join -1K1"),
        "the row names the relay it fills: {}",
        row.0
    );
    d.input(&Input::DoubleClick {
        at: row.1,
        mods: Modifiers::NONE,
    });
    d.input(&Input::Hover { at: (1100, 450) });
    d.settle();
    d.input(&click((1100, 450)));
    d.settle();
    d.input(&key("escape"));
    d.settle();
    assert_eq!(devices(&mut d), ["-1K1"], "no second relay");
    d.shell_mut().shutdown();
}

/// Join on a placed contact was refused as "not a contact": J (and the page's right-click menu) on one placed
/// symbol opens the Join chooser, and its row joins the contact to the relay.
#[test]
fn j_on_a_placed_contact_joins_it_to_the_relay() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    place_relay(&mut d, (900, 450));
    // A plain changeover contact: a device of its own.
    d.input(&click(d.find("Symbol").unwrap()));
    d.settle();
    d.input(&typed("changeover"));
    d.settle();
    d.input(&key("enter"));
    let at = (1100, 450);
    d.input(&Input::Hover { at });
    d.settle();
    d.input(&click(at));
    d.settle();
    d.input(&key("escape"));
    d.settle();
    assert_eq!(devices(&mut d), ["-1K1", "-1K2"]);
    // The right-click menu on it, selected, offers Join device….
    d.input(&click(at));
    d.settle();
    d.input(&Input::Click {
        at,
        button: PointerButton::Secondary,
        mods: Modifiers::NONE,
    });
    d.settle();
    d.input(&click(starting_with(&d, "Join device…")));
    d.settle();
    assert!(
        d.shell_mut().chooser().is_some(),
        "the menu's entry opens the Join chooser"
    );
    d.input(&key("escape"));
    d.settle();
    // J opens it too; Enter joins the relay, its first row.
    d.input(&click(at));
    d.settle();
    d.input(&key("j"));
    d.settle();
    let rows = d.shell_mut().chooser().expect("the Join chooser").rows.clone();
    assert_eq!(rows[0].name, "-1K1");
    d.input(&key("enter"));
    d.settle();
    assert_eq!(devices(&mut d), ["-1K1"], "the contact is the relay's");
    d.shell_mut().shutdown();
}

/// Deleting the one placed symbol of a relay left "-?K1" with its four unplaced contacts: the relay goes with it.
#[test]
fn deleting_a_relays_one_symbol_leaves_no_empty_relay() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    place_relay(&mut d, (900, 450));
    let coil = body_at(&mut d, (900, 450));
    d.input(&click(coil));
    d.settle();
    d.input(&key("delete"));
    d.settle();
    assert_eq!(devices(&mut d), Vec::<String>::new());
    d.shell_mut().shutdown();
}

/// The Fix badge of the duplicate-designation error did nothing, and its fix renumbered nothing when the keeper's
/// tag was frozen: the badge opens the fix, and Apply gives the other relay a free tag.
#[test]
fn the_fix_badge_of_a_duplicate_tag_renumbers_the_other_device() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    place_relay(&mut d, (900, 450));
    place_relay(&mut d, (1100, 450));
    // The second relay renamed to the first one's tag in Properties.
    let coil = body_at(&mut d, (1100, 450));
    d.input(&click(coil));
    d.settle();
    d.input(&click(d.find("-1K2").unwrap()));
    d.settle();
    d.input(&key("ctrl+a"));
    d.input(&typed("-1K1"));
    d.input(&key("enter"));
    d.settle();
    assert_eq!(devices(&mut d), ["-1K1", "-1K1"]);
    d.input(&Input::Wait { ms: 300 });
    d.input(&click(starting_with(&d, "1 Error")));
    d.settle();
    d.input(&click(d.find("Fix").expect("the finding's Fix badge")));
    d.settle();
    assert!(
        d.shell_mut()
            .property_grid()
            .card()
            .is_some_and(|c| c.changes > 0),
        "the fix's card shows what it changes"
    );
    d.input(&click(d.find("Apply").unwrap()));
    d.settle();
    assert_eq!(devices(&mut d), ["-1K1", "-1K2"]);
    d.shell_mut().shutdown();
}

/// A driver over a copy of the sample on folio 104 (its two lamps -104E1 and -104E2), the page fitted.
fn sample_104(tmp: &Tmp) -> Driver {
    let sample = tmp.sample("s.ew");
    let mut d = Driver::in_folder(tmp.config(), None, tmp.0.clone()).unwrap();
    d.enable_accesskit();
    let opened = d
        .shell_mut()
        .dispatch("file.open", &json!({"dir": sample.to_string_lossy()}));
    assert_eq!(opened, Outcome::Done);
    let _ = d.shell_mut().dispatch("page.goto", &json!({"folio": "104"}));
    let _ = d.shell_mut().dispatch("view.fit_page", &json!({}));
    d.settle();
    d
}

/// A double click anywhere on a Pages row opens its page: beside its name in the indent, near the row's lower edge (a
/// run read it as missing unless it landed on the name; its clicks had landed on the row above).
#[test]
fn a_double_click_anywhere_on_a_pages_row_opens_its_page() {
    let tmp = Tmp::new();
    let mut d = sample_104(&tmp);
    let _ = d
        .shell_mut()
        .dispatch("navigator.show", &json!({"kind": "pages"}));
    d.settle();
    let (_, y) = starting_with(&d, "102 ");
    // In the row's padding left of the name, near its lower edge (rows of `size.row`, 28 px, edge to edge).
    let at = (130, y + 11);
    d.input(&Input::DoubleClick {
        at,
        mods: Modifiers::NONE,
    });
    d.settle();
    assert_eq!(state(&mut d)["page"], "102");
}

/// A double click on an editable row's label in Properties edits it, as a click on its value does (it chose the row
/// only, and the "…" seemed the only way in).
#[test]
fn a_double_click_on_a_rows_label_edits_it() {
    let tmp = Tmp::new();
    let mut d = sample_104(&tmp);
    let at = d
        .labels()
        .into_iter()
        // The page's Title row in Properties, under the Pages navigator at the left.
        .find(|(l, (x, y))| l == "Title" && *x < 600 && *y > 600)
        .expect("the page's Title row")
        .1;
    d.input(&Input::DoubleClick {
        at,
        mods: Modifiers::NONE,
    });
    d.settle();
    let props = &state(&mut d)["properties"];
    assert_eq!(props["editing"], props["row"], "{props}");
    assert!(!props["editing"].is_null(), "{props}");
}

/// The representation drawing the connection point `label`: its ID text and the centre of its body (page nm).
fn rep_of(d: &mut Driver, label: &str) -> (String, (i64, i64)) {
    let tables = std::sync::Arc::clone(&d.shell_mut().canvas().unwrap().page().tables);
    let cp = tables.cps.iter().find(|c| c.label == label).unwrap();
    let r = tables.reps.iter().find(|r| r.id == cp.rep).unwrap();
    let b = r.body;
    (r.id.to_string(), ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2))
}

/// A drag from the lamp's centre just after the click that selected it did nothing: the drag's press was taken as
/// the double click's second press. It moves the lamp now.
#[test]
fn a_drag_from_a_symbols_centre_right_after_selecting_it_moves_it() {
    let tmp = Tmp::new();
    let mut d = sample_104(&tmp);
    let pixel = pixel_map(&mut d);
    let (id, centre) = rep_of(&mut d, "-104E2:X1");
    let at = page_pixel(&mut d, &pixel, centre);
    let step = page_pixel(&mut d, &pixel, (centre.0 + 8_000_000, centre.1)).0 - at.0;
    d.input(&click(at));
    d.settle();
    assert_eq!(state(&mut d)["canvas"]["selection"], json!([id]));
    d.input(&Input::Drag {
        from: at,
        to: (at.0 + step, at.1),
        button: PointerButton::Primary,
        mods: Modifiers::NONE,
    });
    d.settle();
    assert_ne!(rep_of(&mut d, "-104E2:X1").1, centre, "the lamp moved");
    d.shell_mut().shutdown();
}

/// A paste landed below and right of the click (the fragment hung from its top-left corner): its middle is at the
/// click now, within a grid step.
#[test]
fn a_paste_lands_with_its_middle_at_the_click() {
    let tmp = Tmp::new();
    let mut d = sample_104(&tmp);
    let pixel = pixel_map(&mut d);
    let (_, centre) = rep_of(&mut d, "-104E2:X1");
    let at = page_pixel(&mut d, &pixel, centre);
    d.input(&click(at));
    d.input(&key("ctrl+c"));
    d.input(&key("ctrl+v"));
    let target = (at.0 - 120, at.1 - 120);
    d.input(&Input::Hover { at: target });
    d.settle();
    let p = state(&mut d)["canvas"]["pointer_nm"].clone();
    let snapper = d.shell_mut().canvas().unwrap().page().snapper.clone();
    let clicked = snapper.sheet_to_page((p[0].as_i64().unwrap(), p[1].as_i64().unwrap()));
    let before: Vec<_> = d
        .shell_mut()
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .map(|r| r.id)
        .collect();
    d.input(&click(target));
    d.settle();
    let tables = std::sync::Arc::clone(&d.shell_mut().canvas().unwrap().page().tables);
    let pasted = tables
        .reps
        .iter()
        .find(|r| !before.contains(&r.id))
        .expect("the pasted lamp");
    let b = pasted.body;
    let middle = ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2);
    let step = snapper.page_of_index(1) - snapper.page_of_index(0);
    assert!(
        (middle.0 - clicked.0).abs() <= step && (middle.1 - clicked.1).abs() <= step,
        "{middle:?} at the click {clicked:?}"
    );
    d.shell_mut().shutdown();
}

/// The findings chip of two selected lamps opened Messages filtered on "2 devices", which matches nothing: with
/// several records selected it opens Messages without a filter.
#[test]
fn the_findings_chip_of_two_symbols_opens_messages_unfiltered() {
    let tmp = Tmp::new();
    let mut d = sample_104(&tmp);
    let pixel = pixel_map(&mut d);
    let (_, e1) = rep_of(&mut d, "-104E1:X1");
    let (_, e2) = rep_of(&mut d, "-104E2:X1");
    let (a, b) = (page_pixel(&mut d, &pixel, e1), page_pixel(&mut d, &pixel, e2));
    // The two lamps lettered K, so each has a warning (EW-RDS-003): the sample's lamps have no finding.
    let lettered_k = json!({"cmd": "fields.set", "params": {"kind": "device",
        "targets": [{"ref": "tag:-104E1"}, {"ref": "tag:-104E2"}], "path": "tag.letter", "value": "K"}});
    assert_eq!(d.shell_mut().dispatch("command.run", &lettered_k), Outcome::Done);
    d.settle();
    d.input(&click(a));
    d.settle();
    d.input(&Input::Click {
        at: b,
        button: PointerButton::Primary,
        mods: Modifiers::SHIFT,
    });
    d.settle();
    assert_eq!(
        state(&mut d)["canvas"]["selection"].as_array().map(Vec::len),
        Some(2)
    );
    let chip = d
        .labels()
        .into_iter()
        .find(|(l, _)| l.contains("Warning"))
        .expect("the findings chip")
        .1;
    d.input(&click(chip));
    d.settle();
    let filter = d.shell_mut().nav(NavKind::Messages).map(|n| n.filter.clone());
    assert_eq!(filter.as_deref(), Some(""));
    d.shell_mut().shutdown();
}

/// After a wire ended on a wire, the pointer rests on the junction it made, and the bar read "This junction already
/// joins three wires" as if the wire were refused. The hint is the Wire tool's own until the next wire starts.
#[test]
fn a_wire_ended_on_a_wire_leaves_no_refusal_in_the_bar() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    for at in [(800, 400), (1000, 400), (900, 550)] {
        place_relay(&mut d, at);
    }
    let pixel = pixel_map(&mut d);
    let (a, b, c) = (
        cp_at(&mut d, "-1K1:A2"),
        cp_at(&mut d, "-1K2:A2"),
        cp_at(&mut d, "-1K3:A1"),
    );
    d.input(&click(d.find("Wire").unwrap()));
    d.settle();
    for p in [a, b] {
        let at = page_pixel(&mut d, &pixel, p);
        d.input(&Input::Hover { at });
        d.input(&click(at));
        d.settle();
    }
    let tables = std::sync::Arc::clone(&d.shell_mut().canvas().unwrap().page().tables);
    let wire = tables
        .connections
        .last()
        .expect("the first wire")
        .polyline
        .clone();
    // The second wire from -1K3:A1 up onto the middle of the first wire's longest segment.
    let (p, q) = wire
        .windows(2)
        .map(|s| (s[0], s[1]))
        .max_by_key(|(p, q)| (p.0 - q.0).abs() + (p.1 - q.1).abs())
        .expect("a segment");
    let on = ((p.0 + q.0) / 2, (p.1 + q.1) / 2);
    for at in [page_pixel(&mut d, &pixel, c), page_pixel(&mut d, &pixel, on)] {
        d.input(&Input::Hover { at });
        d.input(&click(at));
        d.settle();
    }
    let joined = d.shell_mut().canvas().unwrap().page().tables.junctions.len();
    assert!(joined > 0, "the wire ended on a wire at a junction");
    assert!(
        !d.shell_mut().tool_hint().contains("three wires"),
        "{}",
        d.shell_mut().tool_hint()
    );
    d.shell_mut().shutdown();
}

/// A click on an outgoing interruption point's arrow snapped to the grid beside it (its connection point is a grid
/// step behind the tip), so no wire reached it: the arrow ends the wire on its connection point.
#[test]
fn a_click_on_an_interruption_points_arrow_ends_the_wire_on_it() {
    wire_to_the_arrow(0);
}

/// A click two pixels beyond the arrow's tip, in line with a wire coming to it, placed a bend and the wire went on:
/// the arrow counts with the snap's reach around it, as a connection point does.
#[test]
fn a_click_just_beyond_the_arrows_tip_ends_the_wire_on_it_too() {
    wire_to_the_arrow(2);
}

/// A wire from a coil to an outgoing interruption point, ended by a click `beyond` pixels right of the arrow's tip:
/// it ends on the point's connection point.
fn wire_to_the_arrow(beyond: i64) {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    // Near the canvas's centre, so the three zoom steps below keep both in view.
    place_relay(&mut d, (1200, 670));
    // An outgoing point named L1, placed by the pointer.
    d.input(&click(d.find("Interruption").unwrap()));
    d.settle();
    d.input(&click(d.find("Interruption point name").unwrap()));
    d.input(&key("ctrl+a"));
    d.input(&typed("L1"));
    d.input(&key("enter"));
    d.input(&Input::Hover { at: (1200, 570) });
    d.settle();
    d.input(&click((1200, 570)));
    d.settle();
    d.input(&key("escape"));
    d.settle();
    let tables = std::sync::Arc::clone(&d.shell_mut().canvas().unwrap().page().tables);
    let ip = tables
        .reps
        .iter()
        .find(|r| r.ip.is_some())
        .expect("the point")
        .clone();
    // Zoomed in: the connection point is then beyond the snap's reach from the tip.
    for _ in 0..3 {
        d.input(&click(d.find("Zoom in").unwrap()));
        d.settle();
    }
    let pixel = pixel_map(&mut d);
    let coil = cp_at(&mut d, "-1K1:A1");
    d.input(&click(d.find("Wire").unwrap()));
    d.settle();
    // From the coil to the arrow's tip, its insertion point.
    for (p, dx) in [(coil, 0), (ip.pos, beyond)] {
        let at = page_pixel(&mut d, &pixel, p);
        let at = (at.0 + dx, at.1);
        d.input(&Input::Hover { at });
        d.input(&click(at));
        d.settle();
    }
    let tables = std::sync::Arc::clone(&d.shell_mut().canvas().unwrap().page().tables);
    let cp = tables
        .cps
        .iter()
        .find(|c| c.rep == ip.id)
        .expect("the point's connection point");
    assert_eq!(cp.connections.len(), 1, "the wire ends on the point");
    d.shell_mut().shutdown();
}

// ---------------------------------------------------------------------------------------------------------
// Interruption points for a newcomer

/// The interruption points of the page shown: each one's name, direction and insertion point (page nm).
fn points(d: &mut Driver) -> Vec<(String, String, (i64, i64))> {
    let tables = std::sync::Arc::clone(&d.shell_mut().canvas().unwrap().page().tables);
    tables
        .reps
        .iter()
        .filter_map(|r| {
            r.ip.as_ref().map(|ip| {
                (
                    ip.name.clone(),
                    ew_viewmodel::ew_api::output::ip_direction_word(&ip.direction),
                    r.pos,
                )
            })
        })
        .collect()
}

/// The direction the tool's ghost shows.
fn ghost_direction(d: &mut Driver) -> String {
    match d.shell_mut().tool_ghost() {
        Some(ew_viewmodel::tools::Ghost::Ip { direction, .. }) => direction.to_owned(),
        other => panic!("no interruption point ghost: {other:?}"),
    }
}

/// A person chooses Interruption on the Draw tab and types the name at once: "24V", Enter, then clicks where the
/// point goes. The letters went to the canvas and were lost, Enter placed a point named IP at the grid cursor, and
/// the click placed its target. The name box takes the keys when the tool is chosen from the bar: one point, named
/// as typed, a source.
#[test]
fn the_name_typed_right_after_choosing_the_tool_is_the_points_name() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&click(d.find("Interruption").unwrap()));
    d.settle();
    d.input(&typed("24V"));
    d.input(&key("enter"));
    d.settle();
    assert_eq!(points(&mut d), [], "Enter ends the name; it places nothing");
    d.input(&Input::Hover { at: (930, 520) });
    d.settle();
    d.input(&click((930, 520)));
    d.settle();
    let placed = points(&mut d);
    assert_eq!(placed.len(), 1, "{placed:?}");
    assert_eq!((placed[0].0.as_str(), placed[0].1.as_str()), ("24V", "source"));
    d.shell_mut().shutdown();
}

/// D turns a point's direction between source and target, to and fro: the bar names the one D gives, and D gives
/// it. (After target came undirected, so D on a point the tool had already made a target gave an arrow that takes
/// its wire at the tail.) A new name typed after a target, in the middle of the page, starts with its source.
#[test]
fn d_turns_source_and_target_to_and_fro_and_a_new_name_starts_with_its_source() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&click(d.find("Interruption").unwrap()));
    d.settle();
    d.input(&typed("24V"));
    d.input(&key("enter"));
    d.input(&Input::Hover { at: (930, 520) });
    d.settle();
    d.input(&click((930, 520)));
    d.settle();
    // The name stays after its source: the next point of it is its target, in the middle of the page too.
    d.input(&Input::Hover { at: (930, 420) });
    d.settle();
    assert_eq!(ghost_direction(&mut d), "target");
    d.input(&click((930, 420)));
    d.settle();
    // Another name, typed into the box: nobody feeds it yet, so the point offered is its source, though the last
    // point placed was a target.
    d.input(&click(d.find("Interruption point name").unwrap()));
    d.input(&key("ctrl+a"));
    d.input(&typed("0V"));
    d.input(&key("enter"));
    d.input(&Input::Hover { at: (1030, 620) });
    d.settle();
    assert_eq!(ghost_direction(&mut d), "source");
    // D gives the other direction, and D again gives this one back.
    d.input(&key("d"));
    d.settle();
    assert_eq!(ghost_direction(&mut d), "target");
    d.input(&key("d"));
    d.settle();
    assert_eq!(ghost_direction(&mut d), "source");
    d.shell_mut().shutdown();
}

/// Two points two grid steps apart print their names and references over each other, and a click on such an arrow
/// follows the reference lying on it. The tool keeps the texts' room: a point nearer than 10 mm to another is
/// not placed, with the reason and the way round it, and Alt places it anyway.
#[test]
fn a_point_too_close_to_another_is_not_placed_and_says_why() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&click(d.find("Interruption").unwrap()));
    d.settle();
    d.input(&Input::Hover { at: (930, 520) });
    d.settle();
    d.input(&click((930, 520)));
    d.settle();
    let first = points(&mut d);
    assert_eq!(first.len(), 1, "{first:?}");
    // 8 mm below the first: two steps of the 4 mm grid.
    let pixel = pixel_map(&mut d);
    let below = page_pixel(&mut d, &pixel, (first[0].2.0, first[0].2.1 + 8_000_000));
    d.input(&Input::Hover { at: below });
    d.settle();
    d.input(&click(below));
    d.settle();
    assert_eq!(points(&mut d).len(), 1, "the second point is not placed");
    let said = d.shell_mut().toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        said.contains("too close to the interruption point") && said.contains("hold Alt"),
        "{said:?}"
    );
    // 12 mm below is clear of the first point's texts.
    let clear = page_pixel(&mut d, &pixel, (first[0].2.0, first[0].2.1 + 12_000_000));
    d.input(&Input::Hover { at: clear });
    d.settle();
    d.input(&click(clear));
    d.settle();
    assert_eq!(points(&mut d).len(), 2);
    // Alt places a point in the texts' room after all.
    d.input(&Input::Hover { at: below });
    d.settle();
    d.input(&Input::Click {
        at: below,
        button: PointerButton::Primary,
        mods: Modifiers::ALT,
    });
    d.settle();
    assert_eq!(points(&mut d).len(), 3);
    d.shell_mut().shutdown();
}
