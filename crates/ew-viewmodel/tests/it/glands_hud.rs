// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The HUD of a panel page counts the cables' glands that wait (doc 12 §3.9): on the bottom's page with its button
//! Place cable glands, on the plate's with Bottom; a page of a door or a wall never says the plate's first steps (the
//! location sentence the bottom's page said with its glands placed).

use crate::common;

use common::{Tmp, at, done};
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu, hud};
use ew_viewmodel::shell::Mode;
use serde_json::json;

const MM: i128 = 1_000_000;

#[test]
fn the_hud_counts_the_glands_that_wait_and_offers_their_page_or_their_placing() {
    let tmp = Tmp::new("glands-hud");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    let h = hud(&s);
    assert!(
        !h.prompt.contains("location"),
        "the bottom's page with its glands placed: {}",
        h.prompt
    );
    assert!(h.buttons.is_empty(), "{:?}", h.buttons);

    // A gland hole selected alone: its context menu offers Keep it as a hole beside Take off the bottom.
    let one = s.panel_tables().expect("905's tables").features[0].id;
    done(&mut s, "select.set", json!({"ids": [one.to_string()]}));
    let menu: Vec<String> = canvas_menu(&s, MenuSpot::Object, None)
        .into_iter()
        .map(|i| i.label)
        .collect();
    assert!(menu.iter().any(|l| l == "Keep it as a hole"), "{menu:?}");
    // A gland is taken off as a device is: it waits again (doc 12-3d §12.6).
    assert!(menu.iter().any(|l| l == "Take off the bottom"), "{menu:?}");
    done(&mut s, "select.set", json!({"ids": []}));

    // The two glands taken off the bottom wait again: a band around the row at 80 and 115 mm, 125 mm up (the bottom's
    // datum is its frame's corner), then Delete.
    let t = s.panel_tables().expect("905's tables");
    let sheet = |u: i128, v: i128| {
        s.canvas()
            .unwrap()
            .page()
            .snapper
            .page_to_sheet(t.to_page((u * MM, v * MM)))
    };
    let (from, to) = (sheet(50, 155), sheet(145, 95));
    done(&mut s, "canvas.press", at(from, json!({})));
    done(&mut s, "canvas.pointer", at(to, json!({})));
    done(&mut s, "canvas.release", at(to, json!({})));
    assert_eq!(s.selection().items.len(), 2, "the two glands");
    done(&mut s, "edit.delete_selection", json!({}));
    let h = hud(&s);
    assert_eq!(h.prompt, "2 still to place on this bottom");
    let place: Vec<_> = h.buttons.iter().map(|b| (b.label.as_str(), b.action)).collect();
    assert_eq!(
        place,
        [
            ("Place next I", "layout.place_next"),
            ("Place cable glands", "layout.glands_place")
        ]
    );
    done(&mut s, "page.goto", json!({"folio": "902"}));
    let h = hud(&s);
    assert_eq!(h.prompt, "2 glands to place");
    assert_eq!(h.buttons[0].label, "Bottom");
    assert_eq!(h.buttons[0].action, "layout.surface_page");
    // No gland waits for a door, which takes none: its page points to the bottom too.
    done(&mut s, "page.goto", json!({"folio": "904"}));
    let h = hud(&s);
    assert_eq!(h.prompt, "2 glands to place");
    assert_eq!(h.buttons[0].label, "Bottom");

    // EW-LAY-018's Place on the bottom, a window action, goes to the bottom's page without a card.
    done(&mut s, "messages.show", json!({"on": true}));
    let key = s
        .nav(ew_viewmodel::navigators::NavKind::Messages)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| {
                    n.role == ew_viewmodel::navigators::NavRole::Finding
                        && n.cells[1] == "EW-LAY-018"
                        && n.cells[3].ends_with("-101W1")
                })
                .map(|n| n.key.clone())
        })
        .expect("EW-LAY-018 on -101W1");
    done(&mut s, "messages.fix", json!({"key": key}));
    assert_eq!(s.current_folio(), Some("905"));
    assert!(s.property_grid().card().is_none());

    // The button places them in a row on the bottom.
    done(&mut s, "layout.glands_place", json!({}));
    let h = hud(&s);
    assert!(!h.prompt.contains("glands to place"), "{}", h.prompt);
    s.shutdown();
}

/// The glands that wait are rows of Unplaced devices under Glands; dropped at a sheet point (as the canvas drops a
/// row) the second snaps to the first; the cable's Properties name its gland, proposed from its diameter, and its
/// hole; a gland of the project typed there is chosen.
#[test]
fn unplaced_lists_the_glands_a_drop_places_them_and_the_cable_names_its_gland() {
    let tmp = Tmp::new("glands-drop");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    let t = s.panel_tables().expect("905's tables");
    let sheet = |u: i128, v: i128| {
        s.canvas()
            .unwrap()
            .page()
            .snapper
            .page_to_sheet(t.to_page((u * MM, v * MM)))
    };
    let (from, to, near) = (sheet(50, 155), sheet(145, 95), sheet(112, 131));
    done(&mut s, "canvas.press", at(from, json!({})));
    done(&mut s, "canvas.pointer", at(to, json!({})));
    done(&mut s, "canvas.release", at(to, json!({})));
    done(&mut s, "edit.delete_selection", json!({}));

    done(&mut s, "navigator.show", json!({"kind": "unplaced"}));
    let rows = common::nav_rows(&s, "Unplaced devices");
    for tag in ["Glands", "-101W1", "-103W1"] {
        assert!(rows.iter().any(|r| r.contains(tag)), "{tag}: {rows:?}");
    }

    done(
        &mut s,
        "layout.glands_place",
        json!({"cables": "tag:-101W1", "x": "80", "y": "125"}),
    );
    done(
        &mut s,
        "layout.glands_place",
        at(near, json!({"cables": "tag:-103W1"})),
    );
    assert!(!hud(&s).prompt.contains("glands to place"));

    done(&mut s, "select.set", json!({"refs": ["tag:-103W1"]}));
    let (part, _) = row_value(&s, "device/derived.gland");
    assert_eq!(part, "EW-GEN-GLD-M20");
    let sheet = s.property_grid().sheet().expect("a sheet");
    assert!(
        !sheet
            .sections
            .iter()
            .flat_map(|x| &x.rows)
            .any(|r| r.key == "device/gland"),
        "one Gland row: the stored reference stands behind it"
    );
    let (hole, _) = row_value(&s, "device/derived.gland_hole");
    // The hole stands with its gland, under Cable.
    let place = |key: &str| ew_viewmodel::properties::place_of(sheet, key);
    assert_eq!(
        place("device/derived.gland_hole"),
        Some(ew_viewmodel::properties::Place::Topic("device/cable".to_owned()))
    );
    assert_eq!(place("device/derived.gland_hole"), place("device/derived.gland"));
    done(&mut s, "select.set", json!({"refs": ["tag:-101W1"]}));
    let (first, _) = row_value(&s, "device/derived.gland_hole");
    let number = |h: &str| h.strip_prefix('H').and_then(|n| n.parse::<u32>().ok());
    assert_eq!(
        number(&hole),
        number(&first).map(|n| n + 1),
        "the second of the bottom's row, 35 mm to the right of the first, numbered after it"
    );
    done(&mut s, "select.set", json!({"refs": ["tag:-103W1"]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "device/derived.gland", "value": "EW-GEN-GLD-M32"}),
    );
    assert_eq!(row_value(&s, "device/derived.gland").0, "EW-GEN-GLD-M32");
    s.shutdown();
}

/// A cable's Gland row is a list of the project's gland parts, his own among them and nothing else; the one picked is
/// the cable's, and the row made empty takes the proposal back.
#[test]
fn a_cables_gland_is_picked_from_the_projects_glands() {
    let tmp = Tmp::new("gland-list");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    common::own_of(&mut s, "EW-GEN-GLD-M32", "MY-GLAND-32");
    done(&mut s, "select.set", json!({"refs": ["tag:-103W1"]}));
    done(&mut s, "props.edit", json!({"row": "device/derived.gland"}));
    let offered: Vec<String> = (s.property_grid().choices().expect("a list").items.iter())
        .map(|(t, _)| t.clone())
        .collect();
    for part in ["EW-GEN-GLD-M20", "MY-GLAND-32"] {
        assert!(offered.iter().any(|o| o == part), "{part}: {offered:?}");
    }
    assert!(
        !offered.iter().any(|o| o.contains("CBL")),
        "a cable is no gland: {offered:?}"
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "device/derived.gland", "value": "MY-GLAND-32"}),
    );
    assert_eq!(row_value(&s, "device/derived.gland").0, "MY-GLAND-32");
    done(
        &mut s,
        "props.set",
        json!({"row": "device/derived.gland", "value": ""}),
    );
    assert_eq!(row_value(&s, "device/derived.gland").0, "EW-GEN-GLD-M20");
    s.shutdown();
}

/// The value text and the JSON of row `key` of the window's property sheet.
fn row_value(shell: &ew_viewmodel::shell::ShellModel, key: &str) -> (String, serde_json::Value) {
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let row = sheet
        .sections
        .iter()
        .flat_map(|s| &s.rows)
        .find(|r| r.key == key)
        .unwrap_or_else(|| panic!("no row {key}"));
    let json = match &row.value {
        ew_viewmodel::properties::RowValue::One { json, .. } => json.clone(),
        other => panic!("{key}: {other:?}"),
    };
    (ew_viewmodel::properties::value_text(row), json)
}

/// Select drags a hole by hand on a surface (doc 12 §10.6): its outline follows the pointer on the grid, and its
/// drop moves it in one undo step through `layout.feature.edit`, as typing its X and Y does; a click still selects it.
#[test]
fn select_drags_a_hole_on_its_surface() {
    let tmp = Tmp::new("hole-drag");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    let t = s.panel_tables().expect("905's tables");
    let hole = t.features[0];
    let sheet = |u: i128, v: i128| {
        s.canvas()
            .unwrap()
            .page()
            .snapper
            .page_to_sheet(t.to_page((u, v)))
    };
    let (u, v) = (i128::from(hole.at.0), i128::from(hole.at.1));
    let (from, to) = (sheet(u, v), sheet(u + 20 * MM, v));
    let steps = s.recorded_commands().len();
    done(&mut s, "canvas.press", at(from, json!({})));
    done(&mut s, "canvas.pointer", at(to, json!({})));
    assert!(
        s.tool_overlay()
            .items
            .iter()
            .any(|i| matches!(i, ew_viewmodel::tools::OverlayItem::Ghost { .. })),
        "the hole's outline follows the pointer"
    );
    done(&mut s, "canvas.release", at(to, json!({})));
    assert_eq!(s.recorded_commands().len(), steps + 1, "one undo step");
    let moved = s.panel_tables().expect("905's tables");
    let now = moved.feature(hole.id).expect("the hole").at;
    assert_eq!(
        (i128::from(now.0) - u, i128::from(now.1) - v),
        (20 * MM, 0),
        "moved 20 mm along the surface"
    );
    s.shutdown();
}

/// A gland's row dragged from Unplaced devices floats the outline of its glands' nuts under the pointer, in the row
/// they are placed in, until the drop places them (the means a device's row has: a tool armed for the drag).
#[test]
fn glands_dragged_from_unplaced_show_their_outline_until_dropped() {
    let tmp = Tmp::new("glands-ghost");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    let t = s.panel_tables().expect("905's tables");
    let sheet = |u: i128, v: i128| {
        s.canvas()
            .unwrap()
            .page()
            .snapper
            .page_to_sheet(t.to_page((u * MM, v * MM)))
    };
    let (from, to, drop) = (sheet(50, 155), sheet(145, 95), sheet(80, 125));
    done(&mut s, "canvas.press", at(from, json!({})));
    done(&mut s, "canvas.pointer", at(to, json!({})));
    done(&mut s, "canvas.release", at(to, json!({})));
    done(&mut s, "edit.delete_selection", json!({}));
    assert_eq!(hud(&s).prompt, "2 still to place on this bottom");
    done(
        &mut s,
        "tool.place_glands",
        json!({"cables": "tag:-101W1,tag:-103W1"}),
    );
    done(&mut s, "canvas.pointer", at(drop, json!({})));
    let outlines = s
        .tool_overlay()
        .items
        .iter()
        .filter(|i| matches!(i, ew_viewmodel::tools::OverlayItem::Polyline { .. }))
        .count();
    assert_eq!(outlines, 2, "each gland's nut under the pointer");
    assert!(
        s.tool_hint().contains("Release"),
        "the drag's hint: {}",
        s.tool_hint()
    );
    done(&mut s, "canvas.release", at(drop, json!({})));
    assert!(!hud(&s).prompt.contains("glands to place"), "{}", hud(&s).prompt);
    assert_eq!(s.tool().name(), "select");
    s.shutdown();
}

/// A single gland dragged near a row of glands placed already floats its outline where its drop puts it (doc 12 §3.9):
/// -103W1's nut stands at the row's end beside -101W1's M20, not at the pointer, and the drop places it there.
#[test]
fn a_single_glands_outline_stands_where_its_drop_snaps_to() {
    let tmp = Tmp::new("gland-snap-ghost");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    let t = s.panel_tables().expect("905's tables");
    let sheet = |u: i128, v: i128| {
        s.canvas()
            .unwrap()
            .page()
            .snapper
            .page_to_sheet(t.to_page((u * MM, v * MM)))
    };
    let (pointer, snapped) = (sheet(116, 131), sheet(112, 125));
    // -103W1's hole stands at (112, 125) mm, 32 mm right of -101W1's M20: it goes, and its gland waits.
    let own = t
        .features
        .iter()
        .find(|f| (i128::from(f.at.0), i128::from(f.at.1)) == (112 * MM, 125 * MM))
        .expect("-103W1's gland hole")
        .id;
    done(&mut s, "select.set", json!({"ids": [own.to_string()]}));
    done(&mut s, "edit.delete_selection", json!({}));
    done(&mut s, "tool.place_glands", json!({"cables": "tag:-103W1"}));
    done(&mut s, "canvas.pointer", at(pointer, json!({})));
    let centre = s
        .tool_overlay()
        .items
        .iter()
        .find_map(|i| match i {
            ew_viewmodel::tools::OverlayItem::Polyline { points, .. } => {
                let corners = &points[..points.len() - 1];
                let n = corners.len() as i64;
                Some((
                    corners.iter().map(|p| p.0).sum::<i64>() / n,
                    corners.iter().map(|p| p.1).sum::<i64>() / n,
                ))
            }
            _ => None,
        })
        .expect("the gland's outline");
    let near = |a: (i64, i64), b: (i64, i64)| (a.0 - b.0).abs() <= 2 && (a.1 - b.1).abs() <= 2;
    assert!(
        near(centre, snapped),
        "the outline at {centre:?}, the drop's place {snapped:?}"
    );
    done(&mut s, "canvas.release", at(pointer, json!({})));
    let placed = s.panel_tables().expect("905's tables");
    assert!(
        placed
            .features
            .iter()
            .any(|f| (i128::from(f.at.0), i128::from(f.at.1)) == (112 * MM, 125 * MM)),
        "placed at the row's end"
    );
    s.shutdown();
}

/// Two cables whose part is his own, made without an outer diameter: no gland waits for them on the bottom, and the
/// bottom's page says why where the glands are looked for (its HUD, Unplaced devices' note), with Edit part… at the
/// diameter; the diameter given, their glands wait again.
#[test]
fn the_bottom_says_why_no_gland_waits_for_cables_of_his_own_without_a_diameter() {
    let tmp = Tmp::new("glands-why");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    // His own cable part, made without an outer diameter.
    common::own_open(&mut s, "EW-GEN-CBL-17", "MY-CBL-NO-OD");
    // Shielded, as -103W1 has a wire on its shield.
    done(
        &mut s,
        "parts.field",
        json!({"field": "cable.shield", "value": "true"}),
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "cable.diameter", "value": ""}),
    );
    done(&mut s, "parts.save", json!({}));
    if s.property_grid().card().is_some() {
        done(&mut s, "preview.apply", json!({}));
    }
    done(&mut s, "parts.back", json!({}));
    // On the two cables that leave the cabinet, their glands taken off the bottom.
    for tag in ["-101W1", "-103W1"] {
        done(&mut s, "select.set", json!({"refs": [format!("tag:{tag}")]}));
        common::give_part(&mut s, "MY-CBL-NO-OD");
    }
    done(&mut s, "page.goto", json!({"folio": "905"}));
    let t = s.panel_tables().expect("905's tables");
    let sheet = |u: i128, v: i128| {
        s.canvas()
            .unwrap()
            .page()
            .snapper
            .page_to_sheet(t.to_page((u * MM, v * MM)))
    };
    let (from, to) = (sheet(50, 155), sheet(145, 95));
    done(&mut s, "canvas.press", at(from, json!({})));
    done(&mut s, "canvas.pointer", at(to, json!({})));
    done(&mut s, "canvas.release", at(to, json!({})));
    done(&mut s, "edit.delete_selection", json!({}));
    let why = "2 cables leaving this cabinet have no outer diameter on their part.";
    let h = hud(&s);
    assert_eq!(h.prompt, why);
    assert_eq!(h.buttons.len(), 1, "{:?}", h.buttons);
    let edit = &h.buttons[0];
    assert_eq!(
        (edit.label.as_str(), edit.action),
        ("Edit part\u{2026}", "parts.open")
    );
    assert_eq!(edit.params["field"], "sections.cable.outer_diameter");
    let note = s.gland_note().expect("Unplaced devices' note");
    assert_eq!(note.summary, why);
    assert_eq!(
        note.each,
        ["-101W1", "-103W1"].map(|t| format!(
            "{t} has no gland because its cable part has no outer diameter. Enter one in Parts (Edit part…)."
        ))
    );
    assert_eq!(note.cure.as_ref(), Some(edit));
    // Edit part… opens his part at the diameter; given, both glands wait.
    let params = edit.params.clone();
    done(&mut s, "parts.open", params);
    done(
        &mut s,
        "parts.field",
        json!({"field": "cable.diameter", "value": "10"}),
    );
    done(&mut s, "parts.save", json!({}));
    if s.property_grid().card().is_some() {
        done(&mut s, "preview.apply", json!({}));
    }
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "page.goto", json!({"folio": "905"}));
    assert_eq!(hud(&s).prompt, "2 still to place on this bottom");
    assert!(s.gland_note().is_none());
    s.shutdown();
}

/// A cable without its gland says why in its Gland row, whatever the reason, and the bottom says it of each such
/// cable also while other glands wait: -101W1 on his own cable part without a diameter beside -103W1, whose gland
/// waits; -105W1, which leaves no cabinet, says so under its empty Gland row.
#[test]
fn a_cable_without_its_gland_says_why_also_while_others_wait() {
    let tmp = Tmp::new("glands-why-each");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    common::own_open(&mut s, "EW-GEN-CBL-17", "MY-CBL-NO-OD");
    // Shielded, as -103W1 has a wire on its shield.
    done(
        &mut s,
        "parts.field",
        json!({"field": "cable.shield", "value": "true"}),
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "cable.diameter", "value": ""}),
    );
    done(&mut s, "parts.save", json!({}));
    if s.property_grid().card().is_some() {
        done(&mut s, "preview.apply", json!({}));
    }
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "select.set", json!({"refs": ["tag:-101W1"]}));
    common::give_part(&mut s, "MY-CBL-NO-OD");
    let lacks =
        "-101W1 has no gland because its cable part has no outer diameter. Enter one in Parts (Edit part…).";
    assert_eq!(row_note(&s, "device/derived.gland"), Some(lacks.to_owned()));
    // The bottom's glands taken off: -103W1's waits, -101W1's cannot.
    done(&mut s, "page.goto", json!({"folio": "905"}));
    let t = s.panel_tables().expect("905's tables");
    let sheet = |u: i128, v: i128| {
        s.canvas()
            .unwrap()
            .page()
            .snapper
            .page_to_sheet(t.to_page((u * MM, v * MM)))
    };
    let (from, to) = (sheet(50, 155), sheet(145, 95));
    done(&mut s, "canvas.press", at(from, json!({})));
    done(&mut s, "canvas.pointer", at(to, json!({})));
    done(&mut s, "canvas.release", at(to, json!({})));
    done(&mut s, "edit.delete_selection", json!({}));
    assert_eq!(
        hud(&s).prompt,
        "1 still to place on this bottom \u{b7} 1 cable leaving this cabinet has no outer diameter on its part."
    );
    assert_eq!(s.gland_note().expect("the note").each, [lacks]);
    // A cable that leaves no cabinet says why under its empty Gland row.
    done(&mut s, "select.set", json!({"refs": ["tag:-105W1"]}));
    let why = row_note(&s, "device/derived.gland").expect("-105W1's Gland row says why");
    assert_eq!(why, "-105W1 has no end in a cabinet and needs no gland.");
    s.shutdown();
}

/// The line under row `key` of the window's property sheet.
fn row_note(shell: &ew_viewmodel::shell::ShellModel, key: &str) -> Option<String> {
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let row = sheet
        .sections
        .iter()
        .flat_map(|s| &s.rows)
        .find(|r| r.key == key)
        .unwrap_or_else(|| panic!("no row {key}"));
    row.note.as_ref().map(ew_viewmodel::strings::render)
}

/// A cable's gland placed by keys takes a typed measure (doc 12-3d §12.7 item 5), on the card every placing tool has:
/// Place next floats -103W1's gland, the tool options card names it with its Centre X and Centre Y from the bottom's
/// datum, the measures typed there move it, unsnapped by the row of glands beside it, and Enter places it there.
#[test]
fn a_gland_placed_by_keys_takes_its_centre_typed_on_the_card() {
    let tmp = Tmp::new("gland-keys");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    let t = s.panel_tables().expect("905's tables");
    let own = t
        .features
        .iter()
        .find(|f| (i128::from(f.at.0), i128::from(f.at.1)) == (112 * MM, 125 * MM))
        .expect("-103W1's gland hole")
        .id;
    done(&mut s, "select.set", json!({"ids": [own.to_string()]}));
    done(&mut s, "edit.delete_selection", json!({}));
    done(&mut s, "layout.place_next", json!({}));
    assert_eq!(s.tool().name(), "gland_place");
    // Nothing is held: the hint speaks of Enter and the card, not of a release.
    let hint = s.tool_hint();
    assert!(
        hint.contains("Enter") && hint.contains("card") && !hint.contains("Release"),
        "{hint}"
    );
    let card = s.layout_place_card().expect("the card's place");
    assert_eq!(card.label, "-103W1");
    let fields: Vec<&str> = card.fields.iter().map(|f| f.0).collect();
    assert_eq!(fields, ["x", "y"]);
    done(&mut s, "layout.measure", json!({"field": "x", "text": "116"}));
    done(&mut s, "layout.measure", json!({"field": "y", "text": "131"}));
    let card = s.layout_place_card().expect("the card's place");
    assert_eq!((card.fields[0].2.as_str(), card.error), ("116", None));
    done(&mut s, "canvas.activate", json!({}));
    let placed = s.panel_tables().expect("905's tables");
    let want = t.from_measured((116 * MM, 131 * MM));
    assert!(
        placed
            .features
            .iter()
            .any(|f| (i128::from(f.at.0), i128::from(f.at.1)) == want),
        "placed where it was typed, not at the row's end"
    );
    s.shutdown();
}

/// Where every cable that leaves the cabinet is pre-assembled no gland waits, and the bottom's page says why and where
/// one is chosen (doc 12 §3.9).
#[test]
fn the_hud_says_that_pre_assembled_cables_are_asked_no_gland() {
    let tmp = Tmp::new("glands-pre-assembled");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    let holes: Vec<String> = (s.panel_tables().expect("905's tables").features.iter())
        .map(|f| f.id.to_string())
        .collect();
    done(&mut s, "select.set", json!({"ids": holes}));
    done(&mut s, "edit.delete_selection", json!({}));
    assert!(hud(&s).prompt.ends_with("still to place on this bottom"));
    for tag in ["-101W1", "-103W1", "-104W1"] {
        done(&mut s, "select.set", json!({"refs": [format!("tag:{tag}")]}));
        done(
            &mut s,
            "props.set",
            json!({"row": "device/cable.pre_assembled", "value": "true"}),
        );
    }
    done(&mut s, "page.goto", json!({"folio": "905"}));
    let h = hud(&s);
    assert_eq!(
        h.prompt,
        "The cables that leave +CAB are pre-assembled and do not need a gland. If a cable does need one, choose it under Gland in the cable's Properties."
    );
    assert!(h.buttons.is_empty(), "{:?}", h.buttons);
    s.shutdown();
}

/// Place cable glands without a place puts them where they make no finding of their own (doc 12 §3.9): on a bottom with
/// a wide edge margin the first keeps it, a second call goes on beside it, and the check has no hole too close. The
/// row started 40 mm in from the corner, whatever the margin, and the second call on the first gland.
#[test]
fn glands_placed_without_a_place_keep_the_edge_margin_and_go_on_beside_each_other() {
    let tmp = Tmp::new("glands-margin");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    let holes: Vec<String> = (s.panel_tables().expect("905's tables").features.iter())
        .map(|f| f.id.to_string())
        .collect();
    done(&mut s, "select.set", json!({"ids": holes}));
    done(&mut s, "edit.delete_selection", json!({}));
    let bottom = s.panel_tables().expect("905's tables").surface;
    done(
        &mut s,
        "command.run",
        json!({"cmd": "layout.surface.edit", "params": {"surface": bottom.to_string(), "edge_margin": 45 * MM}}),
    );
    for tag in ["-101W1", "-103W1"] {
        done(
            &mut s,
            "layout.glands_place",
            json!({"cables": format!("tag:{tag}")}),
        );
    }
    done(&mut s, "messages.check", json!({}));
    done(&mut s, "messages.show", json!({"on": true}));
    let findings: Vec<Vec<String>> = s
        .nav(ew_viewmodel::navigators::NavKind::Messages)
        .and_then(|n| n.table())
        .expect("the Messages table")
        .nodes
        .iter()
        .filter(|n| n.role == ew_viewmodel::navigators::NavRole::Finding)
        .map(|n| n.cells.clone())
        .collect();
    assert!(!findings.is_empty(), "the check ran");
    let close: Vec<_> = findings.iter().filter(|c| c[1] == "EW-LAY-012").collect();
    assert!(close.is_empty(), "{close:?}");
    s.shutdown();
}

/// Glands placed one by one on a bottom with room for one inside its margin never share a place: the second goes on
/// beside the first over the margin, says so, and the check reports it; the hole table has a hole for each. It went on
/// the first gland, in one hole for two cables that nothing reported.
#[test]
fn a_gland_on_a_full_face_goes_beside_the_last_and_says_so() {
    let tmp = Tmp::new("glands-full");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    let holes: Vec<String> = (s.panel_tables().expect("905's tables").features.iter())
        .map(|f| f.id.to_string())
        .collect();
    done(&mut s, "select.set", json!({"ids": holes}));
    done(&mut s, "edit.delete_selection", json!({}));
    let bottom = s.panel_tables().expect("905's tables").surface;
    // An empty face too small for a gland says it is too small, not to move glands on it.
    done(
        &mut s,
        "command.run",
        json!({"cmd": "layout.surface.edit", "params": {"surface": bottom.to_string(), "width": 10 * MM, "height": 10 * MM}}),
    );
    assert_eq!(
        s.dispatch("layout.glands_place", &json!({"cables": "tag:-101W1"})),
        ew_viewmodel::shell::Outcome::Refused {
            reason: ew_viewmodel::key!("reason-gland-face-too-small").into(),
        }
    );
    done(
        &mut s,
        "command.run",
        json!({"cmd": "layout.surface.edit", "params": {"surface": bottom.to_string(), "width": 130 * MM, "height": 100 * MM}}),
    );
    done(&mut s, "layout.glands_place", json!({"cables": "tag:-101W1"}));
    done(&mut s, "layout.glands_place", json!({"cables": "tag:-103W1"}));
    let said = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(said.contains("This face is full"), "{said}");
    let t = s.panel_tables().expect("905's tables");
    let [a, b] = [&t.features[0], &t.features[1]].map(|f| (i128::from(f.at.0), i128::from(f.at.1)));
    assert!(
        (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2) > (20 * MM).pow(2),
        "{a:?} {b:?}"
    );
    // One put on the other by a person: two holes still, and the check says it.
    done(&mut s, "edit.undo", json!({}));
    let measured = |v: i128| (v as f64 / MM as f64).to_string();
    done(
        &mut s,
        "layout.glands_place",
        json!({"cables": "tag:-103W1", "x": measured(a.0), "y": measured(a.1)}),
    );
    done(&mut s, "messages.check", json!({}));
    done(&mut s, "messages.show", json!({"on": true}));
    let close = (s
        .nav(ew_viewmodel::navigators::NavKind::Messages)
        .and_then(|n| n.table())
        .expect("the Messages table")
        .nodes
        .iter())
    .filter(|n| n.role == ew_viewmodel::navigators::NavRole::Finding && n.cells[1] == "EW-LAY-012")
    .any(|n| {
        n.cells
            .iter()
            .any(|c| c.contains("-101W1") && c.contains("-103W1"))
    });
    assert!(close, "the check names both glands");
    s.shutdown();
}

/// A gland dropped on a face goes to whole millimetres of the layout grid from the face's datum, which the drill reads;
/// its outline floats there before the drop.
#[test]
fn a_gland_dropped_goes_to_the_layout_grid() {
    let tmp = Tmp::new("gland-grid");
    let mut s = tmp.sample_in(Mode::Gui, true, "905");
    let t = s.panel_tables().expect("905's tables");
    let own = t
        .features
        .iter()
        .find(|f| (i128::from(f.at.0), i128::from(f.at.1)) == (112 * MM, 125 * MM))
        .expect("-103W1's gland hole")
        .id;
    done(&mut s, "select.set", json!({"ids": [own.to_string()]}));
    done(&mut s, "edit.delete_selection", json!({}));
    let drop = s
        .canvas()
        .expect("the page")
        .page()
        .snapper
        .page_to_sheet(t.to_page((300_400_000, 59_600_000)));
    done(&mut s, "tool.place_glands", json!({"cables": "tag:-103W1"}));
    done(&mut s, "canvas.pointer", at(drop, json!({})));
    let card = s.layout_place_card().expect("the card's place");
    assert_eq!(
        (card.fields[0].2.as_str(), card.fields[1].2.as_str()),
        ("300", "60")
    );
    done(&mut s, "canvas.release", at(drop, json!({})));
    let placed = s.panel_tables().expect("905's tables");
    assert!(
        placed
            .features
            .iter()
            .any(|f| (i128::from(f.at.0), i128::from(f.at.1)) == (300 * MM, 60 * MM)),
        "{:?}",
        placed.features.iter().map(|f| f.at).collect::<Vec<_>>()
    );
    s.shutdown();
}
