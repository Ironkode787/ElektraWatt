// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether the door closes is said (doc 12 §7), from the closed-door check's own judgement: the sample's door, every
//! device behind it with its depth, is judged whole and the check says it closes; a device in the door without a depth
//! (his own pilot lamp, made here without one) is not judged, and the door's page says so with how many and Edit part…
//! on it.

use crate::common::{Tmp, at, done, own_of, own_open};

use ew_viewmodel::command_bar::hud;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// How many devices the door's page says the check did not judge, from its words ("… for 7 devices …").
fn unjudged(s: &ShellModel) -> usize {
    let prompt = hud(s).prompt;
    let rest = prompt
        .strip_prefix("The closed door is not judged for ")
        .unwrap_or_else(|| panic!("{prompt}"));
    rest.split(' ')
        .next()
        .and_then(|n| n.parse().ok())
        .expect("a count")
}

#[test]
fn the_door_says_whether_it_closes() {
    let tmp = Tmp::new("door-closes");
    let mut s = tmp.sample_in(Mode::Gui, true, "904");
    done(&mut s, "select.set", json!({"ids": []}));
    done(&mut s, "messages.check", json!({}));
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    // A pass that cannot be read as a fault, with the least room the check found.
    let (_, clear) = toast
        .split_once("The door of -UC1 closes clear: what stands behind it keeps at least ")
        .unwrap_or_else(|| panic!("{toast}"));
    assert!(clear.ends_with(" mm from the closed door."), "{toast}");

    // His own pilot lamp, made without a depth, on a new device of the cabinet placed in its door.
    own_of(&mut s, "EW-GEN-LMP-1", "PL-NO-DEPTH");
    done(&mut s, "parts.open", json!({"part": "PL-NO-DEPTH"}));
    done(&mut s, "parts.field", json!({"field": "mech.depth", "value": ""}));
    done(&mut s, "parts.save", json!({}));
    if s.property_grid().card().is_some() {
        done(&mut s, "preview.apply", json!({}));
    }
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "page.goto", json!({"folio": "102"}));
    done(&mut s, "cursor.set", json!({"x_mm": 200.0, "y_mm": 80.0}));
    done(&mut s, "tool.place", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "PL-NO-DEPTH", "letter": "H"}),
    );
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "page.goto", json!({"folio": "904"}));
    let tables = s.panel_tables().expect("904");
    let lamp = tables
        .unplaced
        .iter()
        .find(|u| u.part_number.as_deref() == Some("PL-NO-DEPTH"))
        .expect("the new lamp waits for the door")
        .device;
    let middle = {
        let c = s.canvas().expect("the door's page");
        let (w, h) = c.sheet();
        (w / 2, h / 2)
    };
    done(&mut s, "tool.place_layout", json!({"device": lamp.to_string()}));
    done(&mut s, "canvas.pointer", at(middle, json!({})));
    done(&mut s, "canvas.release", at(middle, json!({})));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "select.set", json!({"ids": []}));
    assert_eq!(unjudged(&s), 1, "his lamp is not judged: it has no depth");
    let edit = hud(&s)
        .buttons
        .into_iter()
        .find(|b| b.action == "parts.open")
        .expect("Edit part… on it");
    assert_eq!(edit.label, "Edit part\u{2026}");
    assert_eq!(edit.params["field"], "mech.depth");

    // The field cabinet's door, with nothing behind it: judged whole and clear, the check says it closes.
    done(
        &mut s,
        "page.new",
        json!({"folio": "980", "type": "panel_layout", "title": "Field"}),
    );
    done(&mut s, "page.goto", json!({"folio": "980"}));
    done(&mut s, "select.set", json!({"ids": []}));
    done(&mut s, "props.set", json!({"row": "page/scale", "value": "1:10"}));
    done(
        &mut s,
        "layout.enclosure_new",
        json!({"location": "+FLD", "part": "EW-GEN-ENC-1"}),
    );
    done(&mut s, "layout.surface_page", json!({"surface": "door"}));
    done(&mut s, "messages.check", json!({}));
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        toast.ends_with("closes clear: nothing behind it reaches the closed door."),
        "{toast}"
    );
    s.shutdown();
}

/// The door's page of a cabinet set without a depth to its door (doc 12 §2.8, §7) says what the cabinet lacks and the
/// way to it, read from the cabinet's own size: his cabinet, made without that depth, given to -UC1: the cabinet and
/// its part lack it, so Edit part… then Change its cabinet…; the part given the depth and saved: the cabinet still
/// lacks it, so the door is still not judged, and only Change its cabinet… leads on; Change its cabinet… to that part:
/// the door is judged.
#[test]
fn a_cabinet_set_without_its_door_depth_says_so_and_change_its_cabinet_mends_it() {
    use crate::common::{give_part, save_asked};
    let tmp = Tmp::new("door-no-room");
    let mut s = tmp.sample_in(Mode::Gui, true, "904");
    own_open(&mut s, "EW-GEN-ENC-1", "CAB-NO-ROOM");
    done(
        &mut s,
        "parts.field",
        json!({"field": "sections.enclosure.usable_depth", "value": ""}),
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "select.set", json!({"refs": ["tag:-UC1"]}));
    give_part(&mut s, "CAB-NO-ROOM");
    done(&mut s, "preview.apply", json!({}));
    let door = |s: &mut ShellModel| {
        done(s, "page.goto", json!({"folio": "904"}));
        done(s, "select.set", json!({"ids": []}));
        let h = hud(s);
        let ways: Vec<(String, String)> = (h.buttons.iter())
            .map(|b| (b.label.clone(), b.action.to_owned()))
            .collect();
        (h.prompt, ways, h.buttons)
    };
    let (said, ways, _) = door(&mut s);
    assert_eq!(
        said,
        "The closed door of -UC1 is not judged: neither the cabinet nor its part has a depth between the plate and the \
         door. Give the part that depth, then Change its cabinet\u{2026}"
    );
    assert_eq!(
        ways,
        [
            ("Edit part\u{2026}".to_owned(), "parts.open".to_owned()),
            (
                "Change its cabinet\u{2026}".to_owned(),
                "layout.enclosure_new".to_owned()
            ),
        ]
    );

    // The part mended, the cabinet not changed: still not judged, and the sentence says why.
    done(&mut s, "parts.open", json!({"part": "CAB-NO-ROOM"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "sections.enclosure.usable_depth", "value": "200"}),
    );
    save_asked(&mut s);
    done(&mut s, "parts.back", json!({}));
    let (said, ways, buttons) = door(&mut s);
    assert_eq!(
        said,
        "The closed door of -UC1 is not judged: the cabinet was set without a depth between the plate and the door"
    );
    assert_eq!(
        ways,
        [(
            "Change its cabinet\u{2026}".to_owned(),
            "layout.enclosure_new".to_owned()
        )]
    );

    // Its way: Change its cabinet… to the part as it is now; the door is judged.
    let change = buttons.into_iter().next().expect("Change its cabinet…");
    done(&mut s, change.action, change.params.clone());
    done(&mut s, "part.pick", json!({"part": "CAB-NO-ROOM"}));
    done(&mut s, "preview.apply", json!({}));
    let (said, ..) = door(&mut s);
    assert!(!said.contains("is not judged"), "{said}");
    done(&mut s, "messages.check", json!({}));
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(toast.contains("The door of -UC1 closes clear"), "{toast}");
    s.shutdown();
}
