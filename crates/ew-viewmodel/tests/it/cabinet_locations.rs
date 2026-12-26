// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The walk of doc 12 §5.6: a new project's cabinet and field devices get their locations, each way a person gives
//! them, and the tags and the title block of the wiring page are read at each step. The page never has a location of
//! its own, unless the person types one: it shows the location of the one cabinet whose devices it draws.

use crate::cabinet_layout_walk::{put, ticks, wired};
use crate::common;

use common::{Tmp, done};
use ew_viewmodel::dialogs::{DialogAnswer, spec};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel, TICKED};
use serde_json::json;

/// The walk's project: page 101 without a location draws the breaker -101F1, the relay -101K1 and the strip -101X1 for the
/// cabinet, the motor -101M1 on a cable, and on another the position switch -101B1, a part of the person's own that is
/// not mounted. No location yet.
struct Walk {
    s: ShellModel,
    /// The symbols on page 101 by their device's tag without a location.
    reps: Vec<(&'static str, String)>,
    tmp: Tmp,
}

/// What page 101 prints: its device tags, sorted, and the locations its title block names.
type Printed = (Vec<String>, Vec<String>);

/// The tags of the walk, the field's with `field` before them.
fn tags(cabinet: &str, field: &str) -> Vec<String> {
    let mut out: Vec<String> = [
        (cabinet, "-101F1"),
        (cabinet, "-101K1"),
        (cabinet, "-101X1"),
        (field, "-101M1"),
        (field, "-101B1"),
    ]
    .iter()
    .map(|(at, tag)| format!("{at}{tag}"))
    .collect();
    out.sort();
    out
}

/// The rows of a form in its order, each ticked or not.
fn rows(of: &[(&str, bool)]) -> Vec<(String, bool)> {
    of.iter().map(|(tag, on)| ((*tag).to_owned(), *on)).collect()
}

/// The person's own part `own` of the starter part `starter`, whose Mounts on says `mount`.
fn own_mounted(s: &mut ShellModel, starter: &str, own: &str, mount: &str) {
    common::own_open(s, starter, own);
    let mount = json!({"field": "mech.mount_kind", "value": mount});
    done(s, "parts.field", mount);
    done(s, "parts.save", json!({}));
    done(s, "parts.back", json!({}));
}

impl Walk {
    fn new(tag: &str) -> Walk {
        let tmp = Tmp::new(tag);
        let mut s = ShellModel::new(Mode::Gui, tmp.config());
        common::make_project(&mut s, &tmp.0.join("cab.ew"), &[("101", "multi_line", "Drive")]);
        done(&mut s, "page.goto", json!({"folio": "101"}));
        let breaker = put(&mut s, "EW-GEN-MCB-1", (20, 20));
        let relay = put(&mut s, "EW-GEN-RLY-1", (20, 40));
        done(
            &mut s,
            "tool.place_terminal",
            json!({"strip": "new", "count": "1"}),
        );
        let before: Vec<_> = common::tables(&s).reps.iter().map(|r| r.id).collect();
        let p = common::grid_point(&s, (60, 20));
        common::click_at(&mut s, p);
        done(&mut s, "tool.select", json!({}));
        let terminal = (common::tables(&s).reps.iter())
            .find(|r| !before.contains(&r.id))
            .map(|r| r.id.to_string())
            .expect("the terminal");
        own_mounted(&mut s, "EW-GEN-POS-1", "MY-POS", "none");
        done(&mut s, "page.goto", json!({"folio": "101"}));
        let motor = put(&mut s, "EW-GEN-MOT-1", (60, 60));
        let sensor = put(&mut s, "MY-POS", (20, 70));
        wired(&mut s, (&breaker, &[1]), (&relay, &[0]), false);
        wired(&mut s, (&breaker, &[0]), (&terminal, &[0]), false);
        wired(&mut s, (&breaker, &[0, 1]), (&motor, &[0, 1]), true);
        wired(&mut s, (&relay, &[0, 1]), (&sensor, &[0, 1]), true);
        let reps = vec![
            ("-101F1", breaker),
            ("-101K1", relay),
            ("-101X1", terminal),
            ("-101M1", motor),
            ("-101B1", sensor),
        ];
        Walk { s, reps, tmp }
    }

    fn printed(&mut self) -> Printed {
        fn walk(items: &[ew_dl::Item], out: &mut Vec<String>) {
            for item in items {
                match &item.kind {
                    ew_dl::ItemKind::Glyphs(run) => out.push(run.text.clone()),
                    ew_dl::ItemKind::Group(g) => walk(&g.items, out),
                    _ => {}
                }
            }
        }
        self.go("101");
        let mut texts = Vec::new();
        walk(&self.s.canvas().expect("page 101").page().list.items, &mut texts);
        let mut tags: Vec<String> = (texts.iter())
            .filter(|t| {
                t.trim_start_matches('+')
                    .split_once('-')
                    .is_some_and(|(_, d)| d.starts_with("101"))
            })
            .cloned()
            .collect();
        tags.sort();
        tags.dedup();
        texts.retain(|t| t.starts_with('+') && !t.contains('-'));
        (tags, texts)
    }

    fn go(&mut self, folio: &str) {
        done(&mut self.s, "page.goto", json!({ "folio": folio }));
    }

    /// The open form: the words of its location, and its rows with their ticks.
    fn form(&self) -> (String, Vec<(String, bool)>) {
        let form = common::form(&self.s);
        let place = form
            .fields
            .iter()
            .find(|f| f.name == "location")
            .expect("Location");
        let words = (place.options.iter().find(|(v, _)| *v == place.value))
            .map(|(_, w)| w.clone())
            .unwrap_or_default();
        let rows = (form.table.into_iter().flat_map(|t| t.rows))
            .map(|r| (r.key, r.cells[0] == TICKED))
            .collect();
        (words, rows)
    }

    /// Chooses the location `words` in the open form, `New location` with the code `code` typed under it.
    fn choose(&mut self, words: &str, code: &str) {
        let form = common::form(&self.s);
        let place = form
            .fields
            .iter()
            .find(|f| f.name == "location")
            .expect("Location");
        let (value, _) = (place.options.iter().find(|(_, w)| w == words))
            .unwrap_or_else(|| panic!("{words} in {:?}", place.options))
            .clone();
        self.s.set_form_field("location", &value);
        if !code.is_empty() {
            self.s.set_form_field("new_location", code);
        }
    }

    /// Presses the open form's main button.
    fn press(&mut self) {
        let out = match spec(self.s.dialog().expect("a form"), &self.s).primary.answer {
            DialogAnswer::Action(action, params) => self.s.dispatch(action, &params),
            _ => self.s.submit_form(),
        };
        assert_eq!(out, Outcome::Done);
        assert!(self.s.dialog().is_none(), "the form closes");
    }

    /// Create enclosure at a new location `code`, from page 101 and drawn on a new layout page, which is on show then.
    fn enclosure(&mut self, code: &str) {
        self.go("101");
        done(&mut self.s, "layout.enclosure_new", json!({}));
        self.choose("New location", code);
        self.press();
    }

    /// Create enclosure +CAB1, then Give location… as it opens: the walk's second step.
    fn cabinet(&mut self) {
        self.enclosure("CAB1");
        done(&mut self.s, "layout.locate_devices", json!({}));
        self.press();
    }

    /// The bottom of the cabinet on show, from its plate.
    fn bottom(&mut self) {
        done(&mut self.s, "layout.surface_page", json!({"surface": "bottom"}));
    }

    /// Location… on the rows of `tags` in the Devices list.
    fn devices_location(&mut self, tags: &[&str]) {
        done(&mut self.s, "navigator.show", json!({"kind": "devices"}));
        let marked: Vec<String> = (self.s.nav(NavKind::Devices).into_iter())
            .flat_map(|n| n.marked().iter().cloned().collect::<Vec<_>>())
            .collect();
        for key in marked {
            done(
                &mut self.s,
                "navigator.mark",
                json!({"kind": "devices", "key": key}),
            );
        }
        for tag in tags {
            let key = common::row_key(&self.s, NavKind::Devices, NavRole::Device, tag);
            done(
                &mut self.s,
                "navigator.mark",
                json!({"kind": "devices", "key": key}),
            );
        }
        done(&mut self.s, "devices.set_location", json!({}));
    }

    /// Location typed in Properties of the device `tag`.
    fn typed(&mut self, tag: &str, value: &str) -> Outcome {
        self.go("101");
        let rep = self.reps.iter().find(|(t, _)| *t == tag).expect(tag).1.clone();
        common::select_ids(&mut self.s, &[rep]);
        let row = json!({"row": "device/derived.structure.location", "value": value});
        self.s.dispatch("props.set", &row)
    }

    fn new_location(&mut self, code: &str) {
        let params = json!({"kind": "location", "designation": code});
        done(&mut self.s, "structure.new", params);
    }

    /// One Undo brings page 101 back to `before`, its title block with it.
    fn undone(&mut self, before: &Printed) {
        done(&mut self.s, "edit.undo", json!({}));
        assert_eq!(self.printed(), *before, "one Undo");
    }
}

fn located(at: &str) -> Vec<String> {
    vec![at.to_owned()]
}

/// Step one: no location in the project, every tag short, and Create enclosure proposes one.
#[test]
fn a_project_without_a_location_prints_short_and_proposes_a_new_one() {
    let mut w = Walk::new("loc-none");
    assert_eq!(w.printed(), (tags("", ""), vec![]));
    done(&mut w.s, "layout.enclosure_new", json!({}));
    let form = common::form(&w.s);
    let code = form.fields.iter().find(|f| f.name == "new_location");
    assert_eq!(code.map(|f| f.value.as_str()), Some("CAB1"));
    assert_eq!(w.form().0, "New location");
}

/// Step two: Give location… opens at the cabinet's, its devices ticked; the two of the field are listed, the one whose
/// part is not mounted too. The tags stay as they were and the title block names the cabinet.
#[test]
fn give_location_opens_at_the_cabinets_with_its_devices_ticked() {
    let mut w = Walk::new("loc-cabinet");
    w.enclosure("CAB1");
    let before = w.printed();
    w.go("102");
    done(&mut w.s, "layout.locate_devices", json!({}));
    let want = rows(&[
        ("-101B1", false),
        ("-101F1", true),
        ("-101K1", true),
        ("-101M1", false),
        ("-101X1", true),
    ]);
    assert_eq!(w.form(), ("+CAB1".to_owned(), want));
    // Another location turns the ticks to the devices outside, the cabinet's turns them back.
    w.choose("New location", "");
    let ticked = |w: &Walk| -> Vec<String> {
        let rows = w.form().1.into_iter();
        rows.filter(|(_, on)| *on).map(|(tag, _)| tag).collect()
    };
    assert_eq!(ticked(&w), ["-101B1", "-101M1"]);
    w.choose("+CAB1", "");
    assert_eq!(ticked(&w), ["-101F1", "-101K1", "-101X1"]);
    w.press();
    assert!(
        common::toast(&w.s).contains("Unplaced devices"),
        "{}",
        common::toast(&w.s)
    );
    assert_eq!(w.printed(), (tags("", ""), located("+CAB1")));
    w.undone(&before);
}

/// Step three: the bottom, which no cable leaves yet, has Give location… for the two left over; it opens at a new
/// location, and with FIELD typed the cabinet's tags stay short.
#[test]
fn the_bottoms_button_gives_the_field_a_new_location() {
    let mut w = Walk::new("loc-bottom");
    w.cabinet();
    let before = w.printed();
    w.go("102");
    w.bottom();
    let note = w.s.gland_note().expect("why no gland waits");
    assert!(
        note.summary.starts_with("No cable leaves this cabinet.")
            && note
                .summary
                .ends_with("Set the location of the devices outside the cabinet."),
        "{}",
        note.summary
    );
    let cure = note.cure.expect("The button");
    done(&mut w.s, cure.action, cure.params);
    let want = rows(&[("-101B1", true), ("-101M1", true)]);
    assert_eq!(w.form(), ("New location".to_owned(), want));
    // Without a code it asks for one and stays open.
    let Outcome::Failed { message } = w.s.submit_form() else {
        panic!("no code typed")
    };
    assert_eq!(message, "Enter the code of the new location");
    w.s.set_form_field("new_location", "=F1");
    assert!(matches!(w.s.submit_form(), Outcome::Failed { .. }), "a function");
    w.s.set_form_field("new_location", "FIELD");
    w.press();
    let toast = common::toast(&w.s);
    assert!(toast.contains("+FIELD") && !toast.contains("Unplaced"), "{toast}");
    let note = w.s.gland_note();
    assert!(
        note.is_none_or(|n| !n.summary.contains("No cable leaves")),
        "the cables leave the cabinet"
    );
    assert_eq!(w.printed(), (tags("", "+FIELD"), located("+CAB1")));
    w.undone(&before);
    done(&mut w.s, "layout.enclosure_new", json!({}));
    let offered = common::form(&w.s).fields.swap_remove(0).options;
    assert!(
        !offered.iter().any(|(_, w)| w == "+FIELD"),
        "the location too: {offered:?}"
    );
}

/// Step four: a location typed in Properties that the project does not have is refused with the place to make it; made
/// there it is taken, and the tags of the cabinet stay short after the first of the two as after the second.
#[test]
fn a_location_typed_in_properties_is_made_in_project_structure_first() {
    let mut w = Walk::new("loc-typed");
    w.cabinet();
    let Outcome::Failed { message } = w.typed("-101M1", "+FIELD") else {
        panic!("+FIELD is not in the project")
    };
    assert!(
        message.contains("Create it in Project structure first"),
        "{message}"
    );
    w.new_location("FIELD");
    let before = w.printed();
    assert_eq!(w.typed("-101M1", "+FIELD"), Outcome::Done);
    let (printed, title) = w.printed();
    let want = ["+FIELD-101M1", "-101B1", "-101F1", "-101K1", "-101X1"];
    assert_eq!(
        (printed, title),
        (want.map(str::to_owned).to_vec(), located("+CAB1"))
    );
    w.undone(&before);
    assert_eq!(w.typed("-101M1", "+FIELD"), Outcome::Done);
    assert_eq!(w.typed("-101B1", "+FIELD"), Outcome::Done);
    assert_eq!(w.printed(), (tags("", "+FIELD"), located("+CAB1")));
}

/// Step five: Location… on the rows of the Devices list makes the location too, in the same step; also in a project
/// that has none.
#[test]
fn location_on_the_devices_rows_makes_a_new_location() {
    let mut w = Walk::new("loc-rows");
    w.cabinet();
    let before = w.printed();
    w.devices_location(&["-101M1", "-101B1"]);
    w.choose("New location", "FIELD");
    w.press();
    assert_eq!(w.printed(), (tags("", "+FIELD"), located("+CAB1")));
    w.undone(&before);
    // The code of a location that is there is that location, not a second one.
    w.devices_location(&["-101M1", "-101B1"]);
    w.choose("New location", "CAB1");
    w.press();
    assert_eq!(w.printed(), (tags("", ""), located("+CAB1")));
    // A project without a location: the form opens at a new one, where it was refused.
    let mut w = Walk::new("loc-rows-none");
    let before = w.printed();
    w.devices_location(&["-101M1"]);
    assert_eq!(w.form().0, "New location");
    w.choose("New location", "FIELD");
    w.press();
    let (printed, title) = w.printed();
    assert!(!printed.iter().any(|t| t.starts_with('+')), "{printed:?}");
    assert_eq!(title, located("+FIELD"), "the only location drawn");
    w.undone(&before);
}

/// Location… starts at the first location that is no supply's, and at a new one where only a supply's is there.
#[test]
fn location_on_the_devices_rows_never_starts_at_a_supplys() {
    let mut w = Walk::new("loc-rows-supply");
    done(&mut w.s, "tool.ip", json!({}));
    done(&mut w.s, "ip.name", json!({"text": "L1"}));
    let p = common::grid_point(&w.s, (90, 40));
    common::click_at(&mut w.s, p);
    done(&mut w.s, "tool.select", json!({}));
    let point = (common::tables(&w.s).reps.iter())
        .find(|r| r.ip.is_some())
        .map(|r| r.id.to_string());
    common::select_ids(&mut w.s, &[point.expect("the point")]);
    done(
        &mut w.s,
        "ip.supply_in",
        json!({"location": "Supply", "device": "-X0"}),
    );
    for (made, starts) in [(None, "New location"), (Some("ZONE"), "+ZONE")] {
        if let Some(code) = made {
            w.new_location(code);
        }
        w.devices_location(&["-101M1"]);
        assert_eq!(w.form().0, starts);
        done(&mut w.s, "ui.dismiss", json!({}));
    }
}

/// Step six: Auto-fill rail… starts with the cabinet's devices ticked and gives them its location with the fill.
#[test]
fn auto_fill_rail_leaves_the_field_unticked_and_the_tags_short() {
    let mut w = Walk::new("loc-fill");
    w.enclosure("CAB1");
    done(&mut w.s, "tool.rail_draw", json!({}));
    for (u, v) in [(60, 300), (460, 300)] {
        crate::cabinet_layout_walk::click_mm(&mut w.s, u, v);
    }
    done(&mut w.s, "tool.select", json!({}));
    let before = w.printed();
    w.go("102");
    done(&mut w.s, "layout.auto_fill_rail", json!({}));
    let ticked: Vec<String> = (common::form(&w.s).table.expect("the devices").rows.into_iter())
        .filter(|r| r.cells[0] == TICKED)
        .map(|r| r.key)
        .collect();
    assert_eq!(ticked, ["-101F1", "-101K1", "-101X1"]);
    w.press();
    assert_eq!(w.s.panel_tables().expect("the plate").placements.len(), 3);
    assert_eq!(w.printed(), (tags("", ""), located("+CAB1")));
    w.undone(&before);
}

/// Step eight: a relay drawn later changes no other tag, and Give location… and EW-CORE-086 name it.
#[test]
fn a_device_drawn_later_changes_no_other_tag() {
    let mut w = Walk::new("loc-later");
    w.cabinet();
    w.new_location("FIELD");
    assert_eq!(w.typed("-101M1", "+FIELD"), Outcome::Done);
    assert_eq!(w.typed("-101B1", "+FIELD"), Outcome::Done);
    put(&mut w.s, "EW-GEN-RLY-1", (90, 40));
    let mut want = tags("", "+FIELD");
    want.push("-101K2".to_owned());
    want.sort();
    assert_eq!(w.printed(), (want, located("+CAB1")));
    w.go("102");
    assert_eq!(
        ticks(&mut w.s, "layout.locate_devices"),
        rows(&[("-101K2", true)])
    );
    done(&mut w.s, "file.save", json!({}));
    let (session, _) = ew_api::Session::open_read_only(&w.tmp.0.join("cab.ew"), "test").expect("saved");
    let report = session.check(session.online_scheme(), ew_api::checks::CheckMode::Online);
    let named = (report.findings.iter()).any(|f| f.rule == "EW-CORE-086" && f.message().contains("-101K2"));
    assert!(named, "EW-CORE-086 names -101K2");
}

/// Step nine: a device of a location that is no cabinet prints it alone; once that is a cabinet too, the page draws two
/// and every tag says where it stands.
#[test]
fn a_page_of_two_cabinets_prints_every_location() {
    let mut w = Walk::new("loc-two");
    w.cabinet();
    w.new_location("CAB2");
    assert_eq!(w.typed("-101K1", "+CAB2"), Outcome::Done);
    let want = ["+CAB2-101K1", "-101B1", "-101F1", "-101M1", "-101X1"];
    assert_eq!(w.printed(), (want.map(str::to_owned).to_vec(), located("+CAB1")));
    w.go("101");
    done(&mut w.s, "layout.enclosure_new", json!({}));
    w.choose("+CAB2", "");
    w.press();
    let want = ["+CAB1-101F1", "+CAB1-101X1", "+CAB2-101K1", "-101B1", "-101M1"];
    assert_eq!(w.printed(), (want.map(str::to_owned).to_vec(), vec![]));
}

/// Step ten: the location a person types for the page goes first, and a device without one takes it.
#[test]
fn the_location_typed_for_the_page_goes_first() {
    let mut w = Walk::new("loc-page");
    w.cabinet();
    w.new_location("FIELD");
    let before = w.printed();
    common::select_ids(&mut w.s, &[]);
    let row = json!({"row": "page/structure.location", "value": "+FIELD"});
    done(&mut w.s, "props.set", row);
    assert_eq!(w.printed(), (tags("+CAB1", ""), located("+FIELD")));
    w.undone(&before);
}

/// Step eleven: before a cabinet says which of two locations is the cabinet's, both print.
#[test]
fn two_locations_both_print_until_one_has_its_enclosure() {
    let mut w = Walk::new("loc-before");
    w.new_location("CAB1");
    w.new_location("FIELD");
    for (tag, at) in [
        ("-101F1", "+CAB1"),
        ("-101K1", "+CAB1"),
        ("-101M1", "+FIELD"),
        ("-101B1", "+FIELD"),
    ] {
        assert_eq!(w.typed(tag, at), Outcome::Done);
    }
    // The strip has its location through the Devices list, where its row is.
    w.devices_location(&["-101X1"]);
    w.choose("+CAB1", "");
    w.press();
    assert_eq!(w.printed(), (tags("+CAB1", "+FIELD"), vec![]));
    done(&mut w.s, "layout.enclosure_new", json!({}));
    assert_eq!(w.form().0, "+CAB1", "the location most devices have");
    w.press();
    assert_eq!(w.printed(), (tags("", "+FIELD"), located("+CAB1")));
}

/// The door of a cabinet is in it: a page that draws both, and the field, shows the cabinet's own location.
#[test]
fn a_door_below_the_cabinet_prints_its_own_part_alone() {
    let mut w = Walk::new("loc-door");
    w.cabinet();
    done(
        &mut w.s,
        "structure.new",
        json!({"kind": "location", "designation": "DOOR", "parent": "+CAB1"}),
    );
    w.new_location("FIELD");
    assert_eq!(w.typed("-101K1", "+CAB1+DOOR"), Outcome::Done);
    assert_eq!(w.typed("-101M1", "+FIELD"), Outcome::Done);
    let (printed, title) = w.printed();
    assert!(printed.iter().any(|t| t == "-101F1"), "{printed:?}");
    assert_eq!(title, located("+CAB1"));
}

/// What a part declares goes before what kind of device it is: a fan and a door sensor of the person's own that go in a
/// cut-out start in the cabinet, on wires of their own.
#[test]
fn a_fan_and_a_door_sensor_in_a_cut_out_start_in_the_cabinet() {
    let mut w = Walk::new("loc-fan");
    for (starter, own) in [("EW-GEN-MOT-1", "MY-FAN"), ("EW-GEN-POS-1", "MY-DOOR")] {
        own_mounted(&mut w.s, starter, own, "door_cutout");
    }
    w.go("101");
    let fan = put(&mut w.s, "MY-FAN", (90, 60));
    let door = put(&mut w.s, "MY-DOOR", (90, 20));
    let breaker = w.reps[0].1.clone();
    for part in [&fan, &door] {
        wired(&mut w.s, (&breaker, &[0, 1]), (part, &[0, 1]), false);
    }
    w.enclosure("CAB1");
    let want = rows(&[
        ("-101B1", false),
        ("-101B2", true),
        ("-101F1", true),
        ("-101K1", true),
        ("-101M1", false),
        ("-101M2", true),
        ("-101X1", true),
    ]);
    assert_eq!(ticks(&mut w.s, "layout.locate_devices"), want);
}

/// Create enclosure… proposes the location the program knows: on a page that shows an enclosure that one's, whatever
/// the devices have; else the one location with an enclosure, before one that comes first in the project. With two and
/// no device in either it proposes none and names them; a device's location decides again.
#[test]
fn create_enclosure_asks_only_between_two_enclosures() {
    let mut w = Walk::new("loc-which");
    let proposed = |w: &mut Walk, folio: &str| {
        w.go(folio);
        done(&mut w.s, "layout.enclosure_new", json!({}));
        let note = w.s.form_note(&common::form(&w.s), "location");
        let why = spec(w.s.dialog().expect("the form"), &w.s).primary.disabled;
        let words = w.form().0;
        done(&mut w.s, "ui.dismiss", json!({}));
        (words, note, why)
    };
    w.enclosure("CAB1");
    let first = w.s.current_folio().expect("its page").to_owned();
    w.new_location("AREA");
    assert_eq!(proposed(&mut w, "101"), ("+CAB1".to_owned(), None, None));
    w.enclosure("CAB2");
    let second = w.s.current_folio().expect("its page").to_owned();
    let (words, note, why) = proposed(&mut w, "101");
    assert_eq!((words.as_str(), why.as_deref()), ("", Some("Choose a location")));
    assert_eq!(
        note.as_deref(),
        Some("Choose a location. These have an enclosure: +CAB1, +CAB2.")
    );
    assert_eq!(w.typed("-101F1", "+CAB2"), Outcome::Done);
    assert_eq!(proposed(&mut w, "101").0, "+CAB2", "the devices' location");
    assert_eq!(proposed(&mut w, &first).0, "+CAB1", "the enclosure on the page");
    assert_eq!(proposed(&mut w, &second).0, "+CAB2");
}

/// A project on disk whose page without a location draws the cabinet's devices beside the field's: opened, the page
/// prints the cabinet's tags short and names it, and nothing is written on the page.
#[test]
fn a_mixed_page_opened_from_disk_shows_its_cabinet() {
    let mut w = Walk::new("loc-disk");
    w.cabinet();
    w.new_location("FIELD");
    for tag in ["-101M1", "-101B1"] {
        assert_eq!(w.typed(tag, "+FIELD"), Outcome::Done);
    }
    done(&mut w.s, "file.save", json!({}));
    w.s.shutdown();
    w.s = ShellModel::new(Mode::Gui, w.tmp.config());
    let dir = w.tmp.0.join("cab.ew");
    done(&mut w.s, "file.open", json!({"dir": dir.to_string_lossy()}));
    assert_eq!(w.printed(), (tags("", "+FIELD"), located("+CAB1")));
    assert!(!w.s.is_dirty(), "opening writes nothing");
}

/// Create enclosure's note naming locations with an enclosure leaves out supply locations, as its proposal does.
#[test]
fn create_enclosure_names_no_supply_location_among_enclosures() {
    let mut w = Walk::new("loc-supply-encl");
    done(&mut w.s, "tool.ip", json!({}));
    done(&mut w.s, "ip.name", json!({"text": "L1"}));
    let p = common::grid_point(&w.s, (90, 40));
    common::click_at(&mut w.s, p);
    done(&mut w.s, "tool.select", json!({}));
    let point = (common::tables(&w.s).reps.iter())
        .find(|r| r.ip.is_some())
        .map(|r| r.id.to_string());
    common::select_ids(&mut w.s, &[point.expect("the point")]);
    done(
        &mut w.s,
        "ip.supply_in",
        json!({"location": "Supply", "device": "-X0"}),
    );
    w.go("101");
    done(&mut w.s, "layout.enclosure_new", json!({}));
    w.choose("+Supply", "");
    w.press();
    w.enclosure("CAB1");
    w.enclosure("CAB2");
    w.go("101");
    done(&mut w.s, "layout.enclosure_new", json!({}));
    let note = w.s.form_note(&common::form(&w.s), "location");
    assert_eq!(
        note.as_deref(),
        Some("Choose a location. These have an enclosure: +CAB1, +CAB2.")
    );
}

/// Create enclosure proposes the location the page prints (typed or derived) before the one most devices have:
/// on a wiring page that prints +CAB1 while +FIELD holds more devices it proposes +CAB1, whereas on a layout page
/// that prints no location it still proposes the devices' location (+FIELD).
#[test]
fn create_enclosure_proposes_the_pages_printed_location_before_the_devices() {
    let mut w = Walk::new("loc-printed-before-most");
    w.enclosure("CAB1");
    w.new_location("FIELD");
    // 2 devices in +CAB1 (-101F1, -101K1) and 3 devices in +FIELD (-101M1, -101B1, -101M2).
    w.go("101");
    let extra_motor = put(&mut w.s, "EW-GEN-MOT-1", (90, 60));
    w.reps.push(("-101M2", extra_motor));
    for (tag, at) in [
        ("-101F1", "+CAB1"),
        ("-101K1", "+CAB1"),
        ("-101M1", "+FIELD"),
        ("-101B1", "+FIELD"),
        ("-101M2", "+FIELD"),
    ] {
        assert_eq!(w.typed(tag, at), Outcome::Done);
    }
    let before = w.printed();
    assert_eq!(before.1, located("+CAB1"), "page 101 prints +CAB1");

    // On page 101: Create enclosure proposes +CAB1 (the location the page prints), not +FIELD.
    done(&mut w.s, "layout.enclosure_new", json!({}));
    assert_eq!(w.form().0, "+CAB1");
    w.press();
    assert_eq!(
        w.printed(),
        before,
        "accepting leaves page 101's title block and tags unchanged"
    );

    // On an empty panel layout page (prints no location): Create enclosure still proposes the devices' (+FIELD).
    done(
        &mut w.s,
        "page.new",
        json!({"folio": "900", "type": "panel_layout", "title": "Empty layout"}),
    );
    w.go("900");
    done(&mut w.s, "layout.enclosure_new", json!({}));
    assert_eq!(w.form().0, "+FIELD");
}
