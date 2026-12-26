// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part taken out of My parts (doc 07 §2.5): Parts of a part of My parts offers Remove from my
//! parts library; the next project no longer offers the part, and the project that uses it keeps its copy, which its
//! device keeps and the toast names.

use crate::common::{Tmp, cursor, done, grid_point, refused, toast};

use ew_viewmodel::dialogs::{DialogAnswer, spec};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::ew_api::parts::Lives;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::{Value, json};

/// A shell in the window's mode with the libraries `tiers`, on a new project `name` from the built-in template with a
/// schematic page 101 shown.
fn project(tmp: &Tmp, tiers: LibraryTiers, name: &str) -> ShellModel {
    let config = tmp.config().with_libraries(Some(tiers));
    let mut s = ShellModel::new(Mode::Gui, config);
    done(
        &mut s,
        "file.new",
        json!({"dir": tmp.0.join(name), "template": "builtin"}),
    );
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Cards"}),
    );
    s
}

/// The part numbers the device browser of the page shown lists, opened for it.
fn offered(s: &mut ShellModel) -> Vec<String> {
    done(s, "tool.place", json!({}));
    let numbers = s
        .picker()
        .expect("the device browser")
        .catalogue
        .parts
        .iter()
        .map(|p| p.part_number.clone())
        .collect();
    done(s, "ui.dismiss", json!({}));
    numbers
}

/// Where the open part lives, by its heading and by its row of the list.
#[track_caller]
fn lives(s: &ShellModel) -> Lives {
    let place = s.parts_place().expect("Parts");
    let open = place.sheet.as_ref().expect("a part is open");
    let row = place.found.iter().find(|f| f.copy == open.sheet.copy);
    assert_eq!(
        row.map(|f| &f.lives),
        Some(&open.lives),
        "its row and its heading"
    );
    open.lives.clone()
}

/// A starter part the project took in and no device uses is taken out of the project by Remove; the starter still offers
/// it, and Undo brings the copy back.
#[test]
fn a_starter_part_nothing_uses_is_removed_from_the_project() {
    let tmp = Tmp::new("starter-copy-remove");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = project(&tmp, mine, "p.ew");
    let held = |s: &ShellModel| {
        let world = s.world_for_tests().expect("a project");
        ew_commands::rows::model_lines(&world.model)
            .expect("every record has a JSON form")
            .iter()
            .any(|(_, line)| line.contains("\"part_number\":\"EW-GEN-RLY-1\""))
    };
    done(&mut s, "parts.open", json!({"part": "EW-GEN-RLY-1"}));
    assert!(!held(&s));
    assert_eq!(refused(&mut s, "parts.remove", json!({})), "reason-part-not-own");
    done(&mut s, "parts.back", json!({}));
    // Placed, and the device deleted again: the copy stays, unused.
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-RLY-1"}));
    let p = grid_point(&s, (20, 20));
    cursor(&mut s, p);
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "parts.open", json!({"part": "EW-GEN-RLY-1"}));
    assert_eq!(
        refused(&mut s, "parts.remove", json!({})),
        "reason-part-remove-used"
    );
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "edit.select_all", json!({}));
    done(&mut s, "edit.delete_selection", json!({}));
    assert!(held(&s), "the copy stays");
    done(&mut s, "parts.open", json!({"part": "EW-GEN-RLY-1"}));
    done(&mut s, "parts.remove", json!({}));
    assert!(!held(&s), "taken out of the project");
    assert!(
        toast(&s).contains("its library. Undo restores it"),
        "{}",
        toast(&s)
    );
    done(&mut s, "edit.undo", json!({}));
    assert!(held(&s));
    s.shutdown();
}

#[test]
fn a_part_removed_from_my_parts_stays_in_the_project_that_uses_it() {
    let tmp = Tmp::new("my-parts-remove");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = project(&tmp, mine.clone(), "p.ew");
    done(&mut s, "parts.new", json!({"start": "module"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "DI-4"),
        ("plc.kind", "di"),
        ("plc.count", "4"),
        ("plc.pin_of", "{n+1}"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    // A device of it on the page.
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "DI-4"}));
    for k in [(20, 20), (32, 28)] {
        let p = grid_point(&s, k);
        cursor(&mut s, p);
        done(&mut s, "canvas.activate", json!({}));
    }
    done(&mut s, "ui.dismiss", json!({}));
    // Parts offers its removal; it asks first, and its Remove takes the part out.
    done(&mut s, "parts.open", json!({"part": "DI-4"}));
    done(&mut s, "parts.remove", json!({}));
    let danger = |s: &ShellModel| {
        let dialog = s.dialog().cloned().expect("a dialog");
        let b = spec(&dialog, s).danger.expect("its danger button");
        let DialogAnswer::Action(action, params) = b.answer else {
            panic!("an action: {:?}", b.answer);
        };
        (b.label, action, params)
    };
    let (label, action, params) = danger(&s);
    assert_eq!((label.as_str(), action), ("Remove", "parts.remove"));
    done(&mut s, action, params);
    assert!(s.dialog().is_none(), "the confirmation gives way");
    let said = toast(&s);
    assert!(
        said.starts_with("Removed DI-4 from your parts library")
            && said.contains("This project keeps its copy for -"),
        "{said}"
    );
    // The project keeps the copy and its device keeps it.
    assert!(offered(&mut s).iter().any(|n| n == "DI-4"), "held by the project");
    let world = s.world_for_tests().expect("a project");
    let lines: Vec<Value> = ew_commands::rows::model_lines(&world.model)
        .expect("every record has a JSON form")
        .into_iter()
        .filter_map(|(_, line)| serde_json::from_str(&line).ok())
        .collect();
    let copy = lines
        .iter()
        .find(|v| v["part_number"] == "DI-4")
        .and_then(|v| v["id"].as_str())
        .expect("the project's copy")
        .to_owned();
    assert!(
        lines.iter().any(|v| v["parts"].to_string().contains(&copy)),
        "the device keeps its part"
    );
    // It is only in this project now, and says so; the project's copy is not removed while a device uses it.
    done(&mut s, "parts.open", json!({"part": "DI-4"}));
    assert_eq!(lives(&s), Lives::OnlyHere);
    assert_eq!(
        refused(&mut s, "parts.remove", json!({})),
        "reason-part-remove-used"
    );
    s.shutdown();
    drop(s);
    // The next project, in the same person's folders, no longer finds it.
    let mut next = project(&tmp, mine, "q.ew");
    let numbers = offered(&mut next);
    assert!(!numbers.iter().any(|n| n == "DI-4"), "{numbers:?}");
    next.shutdown();
}

fn field(s: &mut ShellModel, field: &str, value: &str) {
    done(s, "parts.field", json!({"field": field, "value": value}));
}

/// A terminal FT-9 and the end plate EP-9 it comes with, made in Parts and both taken out of My parts again.
#[track_caller]
fn taken_out(s: &mut ShellModel) {
    for (start, number) in [("accessory", "EP-9"), ("terminal", "FT-9")] {
        done(s, "parts.new", json!({ "start": start }));
        field(s, "manufacturer", "Example");
        field(s, "part_number", number);
        if start == "terminal" {
            done(s, "parts.row", json!({"table": "accessories"}));
            field(s, "accessories[0].part", "EP-9");
            field(s, "accessories[0].qty", "1");
            field(s, "accessories[0].per", "strip");
        }
        done(s, "parts.save", json!({}));
    }
    for number in ["FT-9", "EP-9"] {
        done(s, "parts.open", json!({"part": number}));
        assert_eq!(lives(s), Lives::Mine);
        done(s, "parts.remove", json!({"confirm": true}));
        done(s, "parts.open", json!({"part": number}));
        assert_eq!(lives(s), Lives::OnlyHere, "{number}");
    }
}

/// A terminal and the end plate it comes with, both taken out of My parts: they read only in this project, are corrected
/// there, and Keep in my parts on the terminal brings both back as the project has them. The next project finds them;
/// what is kept is a part of My parts again, which a Save changes there.
#[test]
fn a_part_taken_out_of_my_parts_is_kept_again() {
    let tmp = Tmp::new("my-parts-remove-keep");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = project(&tmp, mine.clone(), "p.ew");
    taken_out(&mut s);
    // Corrected in this project alone.
    field(&mut s, "order_number", "O-1");
    done(&mut s, "parts.save", json!({}));
    assert_eq!(lives(&s), Lives::OnlyHere);
    done(&mut s, "parts.open", json!({"part": "FT-9"}));
    done(&mut s, "parts.keep", json!({}));
    assert_eq!(toast(&s), "Saved FT-9 in My parts together with Example EP-9.");
    assert_eq!(lives(&s), Lives::Mine);
    done(&mut s, "parts.open", json!({"part": "EP-9"}));
    assert_eq!(lives(&s), Lives::Mine);
    field(&mut s, "order_number", "O-2");
    done(&mut s, "parts.save", json!({}));
    assert!(toast(&s).contains("is saved in My parts"), "{}", toast(&s));
    s.shutdown();
    let mut next = project(&tmp, mine, "q.ew");
    for (number, order) in [("FT-9", ""), ("EP-9", "O-2")] {
        done(&mut next, "parts.open", json!({"part": number}));
        let place = next.parts_place().expect("Parts");
        let open = place.sheet.as_ref().expect("the part");
        assert_eq!(open.lives, Lives::Mine, "{number}");
        assert_eq!(open.sheet.text("order_number"), order, "{number}");
    }
    next.shutdown();
}

/// The same two selected together and given a value: Save brings both back to My parts with it, in either order, and
/// the project has it too.
#[test]
fn parts_taken_out_of_my_parts_come_back_with_a_save_of_several() {
    for order in [["FT-9", "EP-9"], ["EP-9", "FT-9"]] {
        let tmp = Tmp::new("my-parts-remove-several");
        let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
        let mut s = project(&tmp, mine.clone(), "p.ew");
        taken_out(&mut s);
        done(&mut s, "parts.find", json!({"text": "-9", "scope": "all"}));
        let row = |s: &ShellModel, number: &str| {
            let found = &s.parts_place().expect("Parts").found;
            let row = found.iter().find(|f| f.offer.part_number == number);
            row.expect("its row").param()
        };
        let rows = order.map(|number| row(&s, number));
        done(&mut s, "parts.open", json!({"part": rows[0]}));
        done(&mut s, "parts.open", json!({"part": rows[1], "add": true}));
        field(&mut s, "description", "From the field");
        done(&mut s, "parts.save", json!({}));
        for number in order {
            done(&mut s, "parts.open", json!({"part": number}));
            assert_eq!(lives(&s), Lives::Mine, "{number}");
        }
        let world = s.world_for_tests().expect("a project");
        let lines = ew_commands::rows::model_lines(&world.model).expect("every record has a JSON form");
        for number in order {
            let part = format!("\"part_number\":\"{number}\"");
            let held = (lines.iter()).find(|(_, l)| l.contains(&part));
            assert!(
                held.is_some_and(|(_, l)| l.contains("From the field")),
                "{number}"
            );
        }
        s.shutdown();
        let mut next = project(&tmp, mine, "q.ew");
        for number in order {
            done(&mut next, "parts.open", json!({"part": number}));
            let open = next
                .parts_place()
                .and_then(|p| p.sheet.as_ref())
                .expect("the part");
            assert_eq!(open.sheet.text("description"), "From the field", "{number}");
        }
        next.shutdown();
    }
}
