// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheet of Parts keeps its texts inside its card (doc 16a §6.27): a contactor of eleven pins on one clamp row of
//! Connection points elides the row's pins, so the table, its last column and the line under it stay left of the
//! pictures' column. The window's own path on a new project at 1920 × 1080.

use crate::own_parts::{new_project, press};
use crate::relays_paste_and_ip_wires::key;
use crate::support::Tmp;

use ew_viewmodel::shell::Outcome;
use serde_json::json;

#[test]
fn a_long_row_of_pins_keeps_connection_points_inside_the_card() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&key("Shift+I"));
    d.settle();
    press(&mut d, "New part…");
    press(&mut d, "Device with symbols");
    let pieces = [
        ("ew.fn.coil", "A1, A2"),
        ("ew.fn.contact-no", "1/L1, 2/T1, 3/L2, 4/T2, 5/L3, 6/T3"),
        ("ew.fn.contact-no", "13, 14"),
        ("ew.fn.contact-nc", "21, 22"),
    ];
    for (i, (what, pins)) in pieces.into_iter().enumerate() {
        let s = d.shell_mut();
        assert_eq!(
            s.dispatch("parts.row", &json!({"table": "pieces"})),
            Outcome::Done
        );
        for (field, value) in [("what", what), ("pins", pins)] {
            let set = json!({"field": format!("pieces[{i}].{field}"), "value": value});
            assert_eq!(s.dispatch("parts.field", &set), Outcome::Done, "{set}");
        }
    }
    d.settle();
    press(&mut d, "Connection points section");
    let labels = d.labels();
    let x = |prefix: &str| {
        labels
            .iter()
            .find(|(l, _)| l.starts_with(prefix))
            .map(|(_, at)| at.0)
            .unwrap_or_else(|| panic!("no widget {prefix}…"))
    };
    // Wired at, the table's last choice, ends where Mounts on, the fields' right column, ends: their right edges meet
    // where their centres are no more than the half width of the table's choice (70 px) apart.
    let (wired, mounts) = (x("Wired at "), x("Mounts on"));
    assert!(
        wired <= mounts + 70,
        "the last column stands in the card: {wired} against {mounts}"
    );
}

/// At 1920 × 1080 Connection points keeps its last column, Wired at, inside the card in English and in Dutch, whose
/// heads and All row are the longer: it ends where the fields' right column (Mounts on) ends, as a head wraps to its
/// column; as in the test above, their centres no more than the half width of the
/// table's choice (70 px) apart. Before, the Dutch table ran past the card and cut Bedraad aan.
#[test]
fn connection_points_keeps_its_last_column_in_the_card_in_dutch_too() {
    use crate::support::{Scripted, dispatch, harness, settle};
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    let tmp = Tmp::new();
    for (language, wired, mounts, every) in [
        ("en", "Wired at", "Mounts on", "All 4 pins"),
        ("nl", "Bedraad aan", "Montage op", "Alle 4 aansluitingen"),
    ] {
        let mut h = harness(&tmp, Scripted::default(), None);
        settle(&mut h);
        dispatch(
            &mut h,
            "file.new",
            json!({"dir": tmp.0.join(format!("{language}.ew")), "template": "builtin"}),
        );
        dispatch(&mut h, "view.language", json!({"value": language}));
        dispatch(&mut h, "parts.open", json!({}));
        dispatch(&mut h, "parts.new", json!({"start": "device"}));
        let pieces = [("ew.fn.coil", "A1, A2"), ("ew.fn.contact-no", "13, 14")];
        for (i, (what, pins)) in pieces.into_iter().enumerate() {
            dispatch(&mut h, "parts.row", json!({"table": "pieces"}));
            for (field, value) in [("what", what), ("pins", pins)] {
                dispatch(
                    &mut h,
                    "parts.field",
                    json!({"field": format!("pieces[{i}].{field}"), "value": value}),
                );
            }
        }
        settle(&mut h);
        settle(&mut h);
        let combos = |label: &str| -> Vec<egui::Rect> {
            (h.query_all_by_label_contains(label))
                .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::ComboBox)
                .map(|n| n.rect())
                .collect()
        };
        let edge = (combos(mounts).iter())
            .map(|r| r.center().x)
            .fold(f32::MIN, f32::max);
        let cells = combos(wired);
        assert!(cells.len() >= 2, "{language}: the All row's and a piece's");
        for r in &cells {
            assert!(
                r.center().x <= edge + 70.0,
                "{language}: {wired} {r:?} past {mounts}, its centre at {edge}"
            );
        }
        // The All row wraps between its words, never inside one ("aansluiti / ngen").
        let all = (crate::support::texts(&h).into_iter())
            .find(|t| t.galley.text() == every)
            .unwrap_or_else(|| panic!("{language}: the All row"));
        let rows: Vec<String> = (all.galley.rows.iter())
            .map(|r| r.glyphs.iter().map(|g| g.chr).collect())
            .collect();
        for row in &rows[..rows.len() - 1] {
            assert!(
                row.ends_with(char::is_whitespace),
                "{language}: the All row wraps inside a word: {rows:?}"
            );
        }
        h.state_mut().shell_mut().shutdown();
    }
}

/// A valve's Pneumatics cuts none of its labels, in English and in Dutch, at 1920 × 1080 and at 2560 × 1440: every text
/// of the group outside a choice's box is painted whole. Before, the Dutch Coil current ("Stroomsoort van de spoel")
/// was cut to its label column.
#[test]
fn a_valve_s_pneumatics_cuts_no_label() {
    use crate::support::{Scripted, dispatch, harness, settle, texts};
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    let tmp = Tmp::new();
    for (language, group) in [("en", "Pneumatics"), ("nl", "Pneumatiek")] {
        for size in [egui::Vec2::new(1920.0, 1080.0), egui::Vec2::new(2560.0, 1440.0)] {
            let mut h = harness(&tmp, Scripted::default(), None);
            h.set_size(size);
            settle(&mut h);
            let dir = tmp.0.join(format!("{language}-{}.ew", size.x));
            dispatch(&mut h, "file.new", json!({"dir": dir, "template": "builtin"}));
            dispatch(&mut h, "view.language", json!({"value": language}));
            dispatch(&mut h, "parts.open", json!({}));
            dispatch(&mut h, "parts.new", json!({"start": "valve"}));
            settle(&mut h);
            settle(&mut h);
            let card = h
                .get_all_by_label(group)
                .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Group)
                .map(|n| n.rect())
                .unwrap_or_else(|| panic!("{language} {size:?}: the group {group}"));
            let boxes: Vec<egui::Rect> = (h.root().children_recursive())
                .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::ComboBox)
                .map(|n| n.rect())
                .collect();
            let cut: Vec<String> = (texts(&h).iter())
                .filter(|t| t.galley.elided && card.contains(t.pos))
                .filter(|t| !boxes.iter().any(|b| b.contains(t.pos)))
                .map(|t| t.galley.text().to_owned())
                .collect();
            assert!(cut.is_empty(), "{language} {size:?}: cut {cut:?}");
            h.state_mut().shell_mut().shutdown();
        }
    }
}

/// Connection points' rows (doc 07 §5.4): a row's fields stand on the line of its pins and what the row is stands on a
/// line of its own under them, across the row. No text stands over a field or wraps inside a word, and the table ends
/// inside its section, in English, Dutch and the pseudo-locale, at 1920 × 1080 and at 2560 × 1440, where it is no wider
/// than at 1920 unless its last choice was cut there. Two parts: a 5/2 valve with its coil, and a device made up of the
/// pieces of the longest words. Before, the coil's words ran over the Clamp field in English, and in Dutch broke inside
/// "magneetventiel" and pushed Wired at past the section.
#[test]
fn connection_points_keeps_its_texts_off_its_fields_and_inside_its_section() {
    use crate::support::{Scripted, dispatch, harness, settle};
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use ew_viewmodel::ew_api::part_pieces::{ConnOf, piece_kinds_ref, piece_pins};
    use ew_viewmodel::{count_key, key, strings};
    type H = egui_kittest::Harness<'static, ew_ui::app::App>;
    let tmp = Tmp::new();
    let sheet = |h: &H| {
        (h.state().shell().parts_place())
            .and_then(|p| p.sheet.as_ref())
            .map(|e| e.sheet.clone())
            .expect("the part's sheet")
    };
    let set = |h: &mut H, field: String, value: &str| {
        dispatch(h, "parts.field", json!({"field": field, "value": value}));
    };
    let mut problems = Vec::new();
    for locale in ["en-GB", "nl-NL", strings::PSEUDO] {
        for part in ["valve", "longest"] {
            let mut h = harness(&tmp, Scripted::default(), None);
            assert!(strings::set_locale(locale), "{locale}");
            settle(&mut h);
            let file = tmp.0.join(format!("{locale}-{part}.ew"));
            dispatch(&mut h, "file.new", json!({"dir": file, "template": "builtin"}));
            dispatch(&mut h, "parts.open", json!({}));
            dispatch(&mut h, "parts.new", json!({"start": "device"}));
            if part == "valve" {
                // The valve's ports have no row; its coil, the piece it brings, has.
                dispatch(&mut h, "parts.row", json!({"table": "pieces"}));
                set(&mut h, "pieces[0].what".into(), "ew.fn.valve-5-2-sol-spring");
                set(&mut h, "pieces[0].pins".into(), "1, 2, 3, 4, 5");
                set(&mut h, "pieces[1].pins".into(), "A1, A2");
            } else {
                // The pieces of the longest words in this language, until three of them have rows: a piece of ports has
                // none.
                let mut kinds: Vec<(String, &str)> = (piece_kinds_ref().iter())
                    .map(|k| (strings::render(&k.words), k.key))
                    .collect();
                kinds.sort_by_key(|(w, _)| std::cmp::Reverse(w.chars().count()));
                for (_, kind) in kinds {
                    let rows = (sheet(&h).connection_groups().iter())
                        .filter(|g| matches!(g.of, ConnOf::Piece(_)))
                        .count();
                    if rows == 3 {
                        break;
                    }
                    dispatch(&mut h, "parts.row", json!({"table": "pieces"}));
                    let i = sheet(&h).pieces.len() - 1;
                    let pins: Vec<String> = (1..=piece_pins(kind).len())
                        .map(|n| format!("K{i}.{n}"))
                        .collect();
                    set(&mut h, format!("pieces[{i}].what"), kind);
                    // Pins for the piece, where it is still there once its kind is chosen.
                    if sheet(&h).pieces.len() > i {
                        set(&mut h, format!("pieces[{i}].pins"), &pins.join(", "));
                    }
                }
            }
            let mut width_at = Vec::new();
            for size in [egui::Vec2::new(1920.0, 1080.0), egui::Vec2::new(2560.0, 1440.0)] {
                h.set_size(size);
                settle(&mut h);
                // The section brought into sight by its contents link: a text out of sight is not painted.
                let link = strings::format(
                    key!("part-section-name"),
                    &[strings::text(key!("part-group-connections"))],
                );
                h.get_by_label(&link).click();
                settle(&mut h);
                settle(&mut h);
                let at = format!("{locale} {part} {}", size.x);
                let rows: usize = (sheet(&h).connection_groups().iter()).map(|g| g.rows.len()).sum();
                let every = strings::format_count(count_key!("parts-connections-all"), rows);
                let texts: Vec<(String, egui::Rect, Vec<String>)> = (crate::support::texts(&h).into_iter())
                    .map(|t| {
                        let lines = (t.galley.rows.iter())
                            .map(|r| r.glyphs.iter().map(|g| g.chr).collect())
                            .collect();
                        let rect = egui::Rect::from_min_size(t.pos, t.galley.size());
                        (t.galley.text().to_owned(), rect, lines)
                    })
                    .collect();
                let all = (texts.iter())
                    .find(|(text, _, _)| *text == every)
                    .map(|(_, r, _)| *r)
                    .unwrap_or_else(|| {
                        let shown: Vec<&String> = texts.iter().map(|(text, _, _)| text).collect();
                        panic!("{at}: the All row {every:?} in {shown:?}")
                    });
                let nodes: Vec<(Role, egui::Rect)> = (h.root().children_recursive())
                    .filter(|n| n.accesskit_node().bounding_box().is_some())
                    .map(|n| (n.accesskit_node().role(), n.rect()))
                    .collect();
                // The section: the group, named by its heading, whose room holds the All row.
                let room = (nodes.iter())
                    .filter(|(role, r)| *role == Role::Group && r.contains(all.center()))
                    .map(|(_, r)| *r)
                    .min_by(|a, b| a.width().total_cmp(&b.width()))
                    .unwrap_or_else(|| panic!("{at}: the section of the All row"));
                let starts_in =
                    |r: &egui::Rect| room.x_range().contains(r.left()) && room.y_range().contains(r.top());
                let fields: Vec<egui::Rect> = (nodes.iter())
                    .filter(|(role, r)| {
                        matches!(role, Role::ComboBox | Role::TextInput | Role::CheckBox) && starts_in(r)
                    })
                    .map(|(_, r)| *r)
                    .collect();
                for f in fields.iter().filter(|f| f.right() > room.right() + 1.0) {
                    problems.push(format!("{at}: a field {f:?} ends past the section {room:?}"));
                }
                for (text, r, lines) in texts.iter().filter(|(_, r, _)| starts_in(r)) {
                    if r.right() > room.right() + 1.0 {
                        problems.push(format!("{at}: {text:?} {r:?} ends past the section {room:?}"));
                    }
                    let over = |f: &&egui::Rect| {
                        let shared = r.intersect(**f);
                        shared.width() > 1.0 && shared.height() > 1.0 && !f.expand(1.0).contains_rect(*r)
                    };
                    if let Some(f) = fields.iter().find(over) {
                        problems.push(format!("{at}: {text:?} {r:?} over the field {f:?}"));
                    }
                    if lines[..lines.len().saturating_sub(1)]
                        .iter()
                        .any(|l| !l.ends_with(|c: char| c.is_whitespace() || c == '-'))
                    {
                        problems.push(format!("{at}: {text:?} wraps inside a word: {lines:?}"));
                    }
                }
                // The table's width, and whether its last choice took what the others left: its text cut.
                let ends = fields.iter().map(|f| f.right()).fold(room.left(), f32::max);
                let cut = (texts.iter()).any(|(_, r, lines)| {
                    lines.iter().any(|l| l.ends_with('\u{2026}'))
                        && fields
                            .iter()
                            .any(|f| f.right() >= ends - 1.0 && f.contains(r.center()))
                });
                width_at.push((ends - room.left(), cut));
            }
            let ((at_1920, cut), (at_2560, _)) = (width_at[0], width_at[1]);
            if !cut && at_2560 > at_1920 + 1.0 {
                problems.push(format!(
                    "{locale} {part}: the table is {at_2560} wide at 2560, {at_1920} at 1920"
                ));
            }
            h.state_mut().shell_mut().shutdown();
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// At 2560 × 1440 the sheet stands in two columns of groups (doc 07 §5.1): every table and button row of a group stays
/// inside the room its group was given, its column or both, never over the group beside it. Each group is a `Group`
/// node of that room; a contactor drawn as pieces, with a part it comes with and a hole, fills the tables.
#[test]
fn every_table_stays_in_its_column_at_2560() {
    use crate::support::{Scripted, dispatch, harness, settle};
    use egui_kittest::kittest::NodeT as _;
    let tmp = Tmp::new();
    let mut h = harness(&tmp, Scripted::default(), None);
    h.set_size(egui::Vec2::new(2560.0, 1440.0));
    settle(&mut h);
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "device"}));
    let pieces = [("ew.fn.coil", "A1, A2"), ("ew.fn.contact-no", "1/L1, 2/T1")];
    for (i, (what, pins)) in pieces.into_iter().enumerate() {
        dispatch(&mut h, "parts.row", json!({"table": "pieces"}));
        for (field, value) in [("what", what), ("pins", pins)] {
            dispatch(
                &mut h,
                "parts.field",
                json!({"field": format!("pieces[{i}].{field}"), "value": value}),
            );
        }
    }
    for table in ["accessories", "mech.holes"] {
        dispatch(&mut h, "parts.row", json!({"table": table}));
    }
    settle(&mut h);
    let nodes: Vec<_> = h
        .root()
        .children_recursive()
        .filter_map(|n| {
            let n = n.accesskit_node();
            Some((n.role(), n.label()?.to_owned(), n.bounding_box()?))
        })
        .collect();
    let groups: Vec<_> = nodes
        .iter()
        .filter(|(role, _, _)| *role == egui::accesskit::Role::Group)
        .filter(|(_, label, _)| {
            [
                "On the schematic",
                "Connection points",
                "Accessories and variants",
                "In the cabinet",
            ]
            .contains(&label.as_str())
        })
        .collect();
    assert_eq!(groups.len(), 4, "the groups are named regions: {groups:?}");
    let mut outside = Vec::new();
    for (_, group, room) in &groups {
        for (role, label, b) in &nodes {
            let starts_in = b.x0 >= room.x0 && b.x0 < room.x1 && b.y0 >= room.y0 && b.y0 < room.y1;
            if *role != egui::accesskit::Role::Group && starts_in && b.x1 > room.x1 + 1.0 {
                outside.push(format!("{label:?} of {group} ends at {} past {}", b.x1, room.x1));
            }
        }
    }
    assert!(outside.is_empty(), "{outside:#?}");
}

/// The last group of a new part's sheet scrolls to the top when its Contents link is clicked. A new part comes from
/// nowhere yet and has no functions: it has no About, neither its link nor its empty heading.
#[test]
fn clicking_a_late_contents_link_scrolls_its_group_to_the_top() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&key("Shift+I"));
    d.settle();
    press(&mut d, "New part…");
    press(&mut d, "Device with symbols");
    let (_, sheet_top) = d
        .labels()
        .into_iter()
        .find(|(l, _)| l == "On the schematic")
        .expect("first group heading visible at sheet top");
    assert!(
        !d.labels()
            .iter()
            .any(|(l, _)| l == "About section" || l == "About"),
        "a new part has no About"
    );
    press(&mut d, "Accessories and variants section");
    d.settle();
    let (_, last_y) = d
        .labels()
        .into_iter()
        .rfind(|(l, _)| l == "Accessories and variants")
        .expect("the last heading visible after clicking its Contents link");
    assert!(
        last_y.1 <= sheet_top.1 + 48,
        "the last heading should scroll to the top of the sheet: last_y={last_y:?}, sheet_top={sheet_top:?}"
    );
    d.shell_mut().shutdown();
}

/// At a narrow window (1280 × 800 and the 1296 of its real window) the sheet of a starter part reads whole (doc 16a
/// §6.27): no value wraps by the character ("D e v i c e"), the contents list stands above the fields, and the heading's
/// chips and the note's button stand clear of the title and the note's words, as they do at 1920 × 1080.
#[test]
fn a_narrow_sheet_wraps_no_value_by_the_character_and_overlaps_nothing() {
    use crate::support::{self, dispatch, settle};
    use egui_kittest::kittest::Queryable as _;
    let tmp = Tmp::new();
    // Each width, and whether the contents list stands beside the fields there (above them where the card is narrow).
    for (width, beside) in [(1280.0, false), (1296.0, false), (1920.0, true)] {
        let mut h = support::on_sample(&tmp, "101");
        h.set_size(egui::Vec2::new(width, 800.0));
        dispatch(&mut h, "parts.open", json!({"part": "EW-GEN-MCB-4"}));
        settle(&mut h);
        settle(&mut h);
        // A value is one line: the part's number in the heading, in the list and in the field, and its kind.
        for word in ["EW-GEN-MCB-4", "Device"] {
            let wrapped: Vec<_> = support::texts(&h)
                .iter()
                .filter(|t| t.galley.text() == word && t.galley.rows.len() > 1)
                .map(|t| t.galley.rows.len())
                .collect();
            assert!(
                wrapped.is_empty(),
                "{width}: `{word}` wraps over {wrapped:?} lines"
            );
        }
        let rect = |label: &str| h.get_by_label_contains(label).rect();
        let note = rect("A starter part. It cannot be changed here");
        // The bar has the command too: the strip's is the last.
        let own = h.get_all_by_label("Make my own from it").last();
        let own = own.expect("the strip's button").rect();
        assert!(
            !own.intersects(note),
            "{width}: the button {own:?} over the note {note:?}"
        );
        // The heading: the topmost "EW-GEN-MCB-4" right of the list, and the chips' texts, as painted.
        let list = h.get_by_label("List of parts").rect();
        let texts = support::texts(&h);
        let painted = |text: &str| {
            texts
                .iter()
                .filter(|t| t.galley.text() == text && t.pos.x > list.right())
                .map(|t| egui::Rect::from_min_size(t.pos, t.galley.size()))
                .min_by(|a, b| a.top().total_cmp(&b.top()))
                .unwrap_or_else(|| panic!("{width}: `{text}` is painted"))
        };
        let title = painted("EW-GEN-MCB-4");
        for chip in ["Starter part", "-101F1 uses it"] {
            let chip = painted(chip);
            assert!(
                !chip.intersects(title),
                "{width}: the chip {chip:?} over the title {title:?}"
            );
        }
        // The contents list: beside the fields at 1920, above them where the card is narrow.
        let identity = h.get_by_label("Identity section").rect();
        let kind = painted("Kind");
        assert_eq!(
            !beside,
            kind.left() < identity.right(),
            "{width}: the contents list {identity:?}, the fields from {kind:?}"
        );
        h.state_mut().shell_mut().shutdown();
    }
}

/// At 1920 × 1080, in English and in Dutch, a piece's Symbol cell and its remove button stay inside On the schematic
/// however many pins the piece has (doc 16a §6.27): the starter's piece of the most pins and a piece of eight pins wrap
/// their pin cells, and a click on the second piece's × removes it. Before, the × of a valve's piece stood past the
/// sheet's edge and a click on what showed of it landed on the sheet's scroll bar.
#[test]
fn a_piece_of_many_pins_keeps_its_symbol_and_its_remove_button_in_the_card() {
    use crate::support::{Scripted, dispatch, harness, settle};
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use ew_viewmodel::ew_api::part_pieces::{piece_kinds_ref, piece_pins};
    let widest = (piece_kinds_ref().iter())
        .max_by_key(|k| piece_pins(k.key).len())
        .map(|k| k.key)
        .expect("a piece");
    let tmp = Tmp::new();
    for (language, group, symbol) in [
        ("en", "On the schematic", "Symbol of piece"),
        ("nl", "Op het schema", "Symbool van deel"),
    ] {
        let mut h = harness(&tmp, Scripted::default(), None);
        settle(&mut h);
        dispatch(
            &mut h,
            "file.new",
            json!({"dir": tmp.0.join(format!("{language}.ew")), "template": "builtin"}),
        );
        dispatch(&mut h, "view.language", json!({"value": language}));
        dispatch(&mut h, "parts.open", json!({}));
        dispatch(&mut h, "parts.new", json!({"start": "device"}));
        let pieces = [
            (widest, None),
            ("ew.fn.contact-no", Some("1, 2, 3, 4, 5, 6, 7, 8")),
        ];
        for (i, (what, pins)) in pieces.into_iter().enumerate() {
            dispatch(&mut h, "parts.row", json!({"table": "pieces"}));
            let mut fields = vec![("what", what)];
            fields.extend(pins.map(|p| ("pins", p)));
            for (field, value) in fields {
                dispatch(
                    &mut h,
                    "parts.field",
                    json!({"field": format!("pieces[{i}].{field}"), "value": value}),
                );
            }
        }
        settle(&mut h);
        let card = h
            .get_all_by_label(group)
            .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Group)
            .map(|n| n.rect())
            .unwrap_or_else(|| panic!("{language}: the group {group}"));
        let inside = |r: egui::Rect| card.left() <= r.left() && r.right() <= card.right() + 1.0;
        let cells: Vec<egui::Rect> = (h.query_all_by_label_contains(symbol))
            .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::ComboBox)
            .map(|n| n.rect())
            .collect();
        // The × of the pieces: those in the card's rows, wherever they end.
        let removes: Vec<egui::Rect> = (h.query_all_by_label("\u{d7}"))
            .map(|n| n.rect())
            .filter(|r| card.y_range().contains(r.center().y) && r.left() > card.left())
            .collect();
        assert_eq!((cells.len(), removes.len()), (2, 2), "{language}: two pieces");
        for r in cells.iter().chain(&removes) {
            assert!(
                inside(*r),
                "{language}: {r:?} past the card {card:?}: {cells:?} {removes:?}"
            );
        }
        let last = *removes
            .iter()
            .max_by(|a, b| a.top().total_cmp(&b.top()))
            .expect("a ×");
        (h.query_all_by_label("\u{d7}"))
            .find(|n| n.rect() == last)
            .expect("the second piece's ×")
            .click();
        settle(&mut h);
        let left = (h.state().shell().parts_place())
            .and_then(|p| p.sheet.as_ref())
            .map_or(0, |e| e.sheet.pieces.len());
        assert_eq!(left, 1, "{language}: the click removed the second piece");
        h.state_mut().shell_mut().shutdown();
    }
}

/// Connection points' All row of a 5/2 valve with its coil reads its coil's two pins alone and writes a value typed
/// there onto them alone (doc 07 §5.14.2): a port takes a tube and no clamp, and has no row of the table. The part saved
/// after it holds the typed Wires on A1 and A2 and nothing on its five ports. Before, the row read "All 7 pins",
/// "mixed" once a pin differed, and wrote the clamp data onto the ports too.
#[test]
fn the_all_row_of_a_valve_writes_its_coils_pins_alone() {
    use crate::support::{Scripted, dispatch, harness, settle};
    use egui_kittest::kittest::Queryable as _;
    let tmp = Tmp::new();
    let mut h = harness(&tmp, Scripted::default(), None);
    settle(&mut h);
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "device"}));
    dispatch(&mut h, "parts.row", json!({"table": "pieces"}));
    let painted = |h: &egui_kittest::Harness<'_, ew_ui::app::App>, text: &str| {
        crate::support::texts(h).iter().any(|t| t.galley.text() == text)
    };
    // The valve's ports named, its coil (the next piece) not yet: no row takes a value, and the table says why.
    for (field, value) in [
        ("manufacturer", "Maker"),
        ("part_number", "VLV-ALL-1"),
        ("pieces[0].what", "ew.fn.valve-5-2-sol-spring"),
        ("pieces[0].pins", "1, 2, 3, 4, 5"),
    ] {
        dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
    }
    settle(&mut h);
    assert!(
        painted(
            &h,
            "The pins of this part are ports, for tubes and not for wires. They are listed under Ports."
        ),
        "the ports alone"
    );
    dispatch(
        &mut h,
        "parts.field",
        json!({"field": "pieces[1].pins", "value": "A1, A2"}),
    );
    settle(&mut h);
    assert!(painted(&h, "All 2 pins"), "the All row counts the coil's pins");
    assert!(!painted(&h, "All 7 pins"));
    // The All row's Wires cell is the first of its name: the coil's row below it names the same pins.
    for typing in [false, true] {
        let cell = (h.get_all_by_label("Wires per clamp A1, A2").next()).expect("the All row's Wires");
        if typing {
            cell.type_text("2");
        } else {
            cell.focus();
        }
        settle(&mut h);
    }
    // Enter takes the value; Save saves the part, and the sheet shows the part saved.
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    dispatch(&mut h, "parts.save", json!({}));
    settle(&mut h);
    let sheet = (h.state().shell().parts_place())
        .and_then(|p| p.sheet.as_ref())
        .map(|e| e.sheet.clone())
        .expect("the saved part's sheet");
    assert_eq!(sheet.text("part_number"), "VLV-ALL-1", "saved");
    let table = (sheet.tables.iter())
        .find(|x| x.path == "cp_pattern")
        .expect("Connection points");
    let wires = (table.columns.iter())
        .position(|(c, _)| *c == "max_conductors")
        .expect("Wires");
    let held: Vec<(&str, &str)> = (table.keys.iter())
        .zip(&table.rows)
        .map(|(k, r)| (k.as_str(), r.get(wires).map_or("", String::as_str)))
        .collect();
    assert_eq!(
        held,
        [
            ("1", ""),
            ("2", ""),
            ("3", ""),
            ("4", ""),
            ("5", ""),
            ("A1", "2"),
            ("A2", "2")
        ],
        "the ports hold no clamp data"
    );
    h.state_mut().shell_mut().shutdown();
}

/// The sheet of a kind asks what the kind has: a fitting is not asked its Accessory kind, which an accessory of a strip
/// is; a sensor whose cable is moulded on has no Connection points, and its pieces do not name them.
#[test]
fn a_fitting_and_a_sensor_with_its_cable_moulded_on_are_asked_what_they_have() {
    use crate::support::{Scripted, dispatch, harness, settle};
    let tmp = Tmp::new();
    let mut h = harness(&tmp, Scripted::default(), None);
    settle(&mut h);
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("kinds.ew"), "template": "builtin"}),
    );
    dispatch(&mut h, "parts.open", json!({}));
    for (start, moulded, word, asked) in [
        ("fitting", false, "Accessory kind", false),
        ("accessory", false, "Accessory kind", true),
        ("sensor", true, "Connection points", false),
        ("sensor", false, "Connection points", true),
    ] {
        dispatch(&mut h, "parts.new", json!({"start": start}));
        if moulded {
            let set = json!({"field": "sections.lead.moulded", "value": "true"});
            dispatch(&mut h, "parts.field", set);
        }
        settle(&mut h);
        settle(&mut h);
        let shown = (crate::support::texts(&h).iter()).any(|t| t.galley.text().contains(word));
        assert_eq!(shown, asked, "{start}: {word}");
        dispatch(&mut h, "parts.discard", json!({}));
    }
    h.state_mut().shell_mut().shutdown();
}

/// A read-only starter part whose piece is a pinned starter symbol (not in `piece_kinds_ref`, such as the AC-to-DC
/// power supply) shows its kind's name in `Function` rather than a dash or "Choose a function", in both languages.
#[test]
fn read_only_starter_symbol_piece_shows_its_kind_name() {
    use crate::support::{Scripted, dispatch, harness, settle};
    let tmp = Tmp::new();
    for (lang, expected, choose) in [
        ("en", "Power supply, AC to DC", "Choose a function"),
        ("nl", "Voeding, AC naar DC", "Kies een functie"),
    ] {
        let mut h = harness(&tmp, Scripted::default(), None);
        settle(&mut h);
        dispatch(
            &mut h,
            "file.new",
            json!({"dir": tmp.0.join(format!("psu-{lang}.ew")), "template": "builtin"}),
        );
        dispatch(&mut h, "view.language", json!({"value": lang}));
        dispatch(&mut h, "parts.open", json!({"part": "EW-GEN-PSU-1"}));
        settle(&mut h);
        settle(&mut h);
        let items: Vec<(String, egui::Pos2)> = crate::support::texts(&h)
            .iter()
            .map(|t| (t.galley.text().to_owned(), t.pos))
            .collect();
        let pins_y = items
            .iter()
            .find(|(t, _)| t == "L, N, PE, +1, +2, -1, -2")
            .map(|(_, p)| p.y)
            .expect("the power supply's pins row");
        let on_piece_row: Vec<&str> = items
            .iter()
            .filter(|(_, p)| (p.y - pins_y).abs() < 6.0)
            .map(|(t, _)| t.as_str())
            .collect();
        assert!(
            on_piece_row.contains(&expected),
            "{lang}: expected piece kind {expected:?} on the piece row, got {on_piece_row:?}"
        );
        assert!(
            !items.iter().any(|(t, _)| t == choose),
            "{lang}: read-only piece must not show {choose:?}"
        );
        h.state_mut().shell_mut().shutdown();
    }
}
