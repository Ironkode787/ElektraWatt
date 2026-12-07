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
                "Goes with it",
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
    press(&mut d, "Goes with it section");
    d.settle();
    let (_, last_y) = d
        .labels()
        .into_iter()
        .rfind(|(l, _)| l == "Goes with it")
        .expect("the last heading visible after clicking its Contents link");
    assert!(
        last_y.1 <= sheet_top.1 + 48,
        "the last heading should scroll to the top of the sheet: last_y={last_y:?}, sheet_top={sheet_top:?}"
    );
    d.shell_mut().shutdown();
}
