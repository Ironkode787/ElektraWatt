// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part has a size that can be typed (F23): the sheet's Size and mounting, for a new part and a saved one.
//! The window's own path on a new project.

use crate::own_parts::{fill, new_project, press, records};
use crate::relays_paste_and_ip_wires::key;
use crate::support::Tmp;

use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

/// The owner met no way to give a part its footprint. A new part is typed with its width, height, depth, its mounting
/// on a rail and its clearance above; a length that is no length is refused in words at its field. Saved, the project's
/// part has the size the layout draws from; edited again, its width is changed and the change shows as the part's
/// update card, as every other part change does.
#[test]
fn a_new_part_takes_its_size_and_a_saved_one_changes_it_in_one_step() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&key("Shift+I"));
    d.settle();
    press(&mut d, "New part…");
    press(&mut d, "Device with symbols");
    fill(&mut d, "Maker", "Acme");
    fill(&mut d, "Part number", "RL-22");
    fill(&mut d, "Description", "Interface relay, 1 changeover");
    press(&mut d, "In the cabinet section");
    fill(&mut d, "Width", "six");
    assert!(
        d.texts()
            .iter()
            .any(|t| t.starts_with("Width: \u{201c}six\u{201d} is not a length")
                || t.starts_with("Width: \"six\" is not a length")),
        "a wrong width is refused in words in the form's foot, naming its field"
    );
    for _ in 0..3 {
        d.input(&key("Backspace"));
    }
    fill(&mut d, "Width", "6,2");
    fill(&mut d, "Height", "90");
    fill(&mut d, "Depth", "70");
    // Below the fold of the editor's scrolled body: the action the fields send.
    for (field, value) in [("mech.clearance.top", "10"), ("mech.mount_kind", "ts35x7_5")] {
        let set = json!({"field": field, "value": value});
        assert_eq!(d.shell_mut().dispatch("parts.field", &set), Outcome::Done);
    }
    d.settle();
    press(&mut d, "Save");
    assert!(d.shell_mut().dialog().is_none(), "Save closes the editor");
    let part = records(&mut d)
        .into_iter()
        .find(|v| v["part_number"] == "RL-22")
        .expect("the project holds the new part");
    assert_eq!(
        part["mech"],
        json!({"width": 6_200_000, "height": 90_000_000, "depth": 70_000_000, "mount_kind": "ts35x7_5",
            "clearance": {"top": 10_000_000}}),
    );
    // Edited again: Save changes the width at once (no device draws the part).
    let copy = part["id"].as_str().expect("the copy's ID").to_owned();
    let edit = json!({"part": format!("id:{copy}")});
    assert_eq!(d.shell_mut().dispatch("parts.open", &edit), Outcome::Done);
    d.settle();
    let text = match d.shell_mut().parts_place().and_then(|p| p.sheet.as_ref()) {
        Some(e) => e.sheet.text("mech.width").to_owned(),
        None => panic!("a part open in Parts"),
    };
    assert_eq!(text, "6.2", "the editor shows the saved width");
    let width = json!({"field": "mech.width", "value": "12"});
    assert_eq!(d.shell_mut().dispatch("parts.field", &width), Outcome::Done);
    assert_eq!(d.shell_mut().dispatch("parts.save", &json!({})), Outcome::Done);
    d.settle();
    assert!(d.shell_mut().property_grid().card().is_none(), "nothing waits");
    let saved = d
        .shell_mut()
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .map(|e| (e.changed, e.sheet.text("mech.width").to_owned()));
    assert_eq!(
        saved,
        Some((false, "12".to_owned())),
        "the size changed in one step"
    );
}

/// The maker typed into a new part shows under its heading without moving the fields under it (the next click hit the
/// wrong field), and the room kept free round a rail part has its five sides, in front among them.
#[test]
fn the_maker_typed_moves_no_field_and_every_side_kept_free_has_its_field() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&key("Shift+I"));
    d.settle();
    press(&mut d, "New part…");
    press(&mut d, "Device with symbols");
    let at = |d: &ew_ui::visual::Driver, name: &str| {
        d.labels()
            .into_iter()
            .rfind(|(l, _)| l == name)
            .unwrap_or_else(|| panic!("no widget named {name:?}"))
            .1
    };
    let before = at(&d, "Part number");
    fill(&mut d, "Maker", "Acme");
    assert_eq!(at(&d, "Part number"), before, "the maker moves no field");
    press(&mut d, "In the cabinet section");
    for side in ["above", "below", "left", "right", "in front"] {
        let name = format!("Keep free {side}");
        assert!(d.labels().iter().any(|(l, _)| *l == name), "a field for {name}");
    }
}

/// At 1920 × 1080 a field's message of a new part, said under the sheet, moves no field.
#[test]
fn a_message_of_a_new_part_moves_no_field() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&key("Shift+I"));
    d.settle();
    press(&mut d, "New part…");
    press(&mut d, "Device with symbols");
    let at = |d: &ew_ui::visual::Driver, name: &str| {
        d.labels()
            .into_iter()
            .rfind(|(l, _)| l == name)
            .unwrap_or_else(|| panic!("no widget named {name:?}"))
            .1
    };
    fill(&mut d, "Maker", "Acme");
    press(&mut d, "In the cabinet section");
    let before = at(&d, "Width");
    fill(&mut d, "Width", "six");
    assert!(
        d.texts().iter().any(|t| t.starts_with("Width: ")),
        "the foot names the field"
    );
    assert_eq!(at(&d, "Width"), before, "the message moves no field");
}

/// The sizes written at a part's front drawing say their unit once, where a field holds it typed with its number.
#[test]
fn a_size_typed_with_its_unit_is_drawn_with_one_unit() {
    let tmp = Tmp::new();
    let mut shell = ShellModel::new(Mode::Gui, tmp.config());
    let dir = tmp.0.join("proj.ew");
    let params = json!({"dir": dir.to_string_lossy(), "template": "builtin"});
    assert_eq!(shell.dispatch("file.new", &params), Outcome::Done);
    let mut h = crate::support::harness_with(shell, crate::support::Scripted::default(), None);
    crate::support::dispatch(&mut h, "parts.open", json!({}));
    crate::support::dispatch(&mut h, "parts.new", json!({"start": "device"}));
    for (field, value) in [("mech.width", "35 mm"), ("mech.height", "90 mm"), ("mech.depth", "70 mm")] {
        crate::support::dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
    }
    crate::support::settle(&mut h);
    let drawn: Vec<String> = crate::support::texts(&h)
        .iter()
        .map(|t| t.galley.text().to_owned())
        .collect();
    assert!(drawn.iter().any(|t| t == "35 mm"), "{drawn:?}");
    assert!(drawn.iter().any(|t| t == "90 mm"), "{drawn:?}");
}
