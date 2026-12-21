// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Drive card keeps its controls inside the card (doc 11 §7.1 rule 15, doc 16a §6.27): a list shows a long part's
//! words cut after a whole word with "…" and whole in its tooltip, so a column never widens past its room. On a copy of
//! the sample's spare valve, with a cylinder and a flow control of the project's own whose descriptions are very long.

use crate::support::{MAIN, Tmp, dispatch, on_sample_sized, settle, texts};

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT as _;
use ew_viewmodel::shell::CardOrigin;
use ew_viewmodel::shell::fluid::dialogs::FluidCardOrigin;
use ew_viewmodel::{key, strings};
use serde_json::json;

/// A description far longer than a list's room, with words to cut after.
const LONG: &str = "Compact double-acting cylinder with magnetic piston, adjustable cushioning at both ends and \
                    a through piston rod for the left-hand clamping station";

/// A valve terminal's tag far longer than the sample's, which the Details name with its valve's: its counter made long.
const COUNTER: &str = "123456789";
const TERMINAL: &str = "-201K123456789";

/// At 1920 × 1080 and 2560 × 1440, in English, Dutch and the pseudo-locale, with the long parts chosen and a long valve
/// tag: no control of the card ends right of its header's last button, and no text outside a list's box is cut; the
/// lists' own words are cut, whole in their tooltips; the Details' lines wrap inside the card, never past its header's
/// last button. Before, the Actuator list took its whole text's width, the right column ran past the card and Speed's
/// tiles were cut.
#[test]
fn the_drive_card_keeps_long_parts_inside_its_lists() {
    let tmp = Tmp::new();
    let mut problems = Vec::new();
    for (run, locale) in ["en-GB", "nl-NL", strings::PSEUDO].into_iter().enumerate() {
        for (big, size) in [MAIN, egui::Vec2::new(2560.0, 1440.0)].into_iter().enumerate() {
            let name = format!("{locale}-{}.ew", size.x);
            let mut h = on_sample_sized(&tmp, &name, Some("201"), size);
            assert!(strings::set_locale(locale), "{locale}");
            // Each run its own numbers: My parts keeps what an earlier run saved.
            // The flow control's number long enough that the Details' line naming it wraps at 1920 × 1080.
            let (cylinder, flow) = (
                format!("CY-LONG-{run}{big}"),
                format!("FC-LONG-ORDER-CODE-FOR-THE-LEFT-HAND-CLAMPING-STATION-AT-THE-INFEED-{run}{big}"),
            );
            for (start, number) in [("cylinder", cylinder.as_str()), ("flow", flow.as_str())] {
                dispatch(&mut h, "parts.new", json!({ "start": start }));
                for (field, value) in [
                    ("manufacturer", "Example"),
                    ("part_number", number),
                    ("description", LONG),
                ] {
                    dispatch(&mut h, "parts.field", json!({ "field": field, "value": value }));
                }
                dispatch(&mut h, "parts.save", json!({}));
                dispatch(&mut h, "parts.back", json!({}));
            }
            dispatch(&mut h, "select.set", json!({ "refs": ["tag:-201K1"] }));
            let counter = json!({ "row": "device/tag.counter", "value": COUNTER });
            dispatch(&mut h, "props.set", counter);
            dispatch(&mut h, "preview.apply", json!({}));
            let spare = json!({ "terminal": format!("tag:{TERMINAL}"), "position": 3 });
            dispatch(&mut h, "fluid.drive", spare);
            dispatch(
                &mut h,
                "fluid.drive_set",
                json!({ "speed": "flow_controls", "sensors": "both" }),
            );
            let offers = match h.state().shell().property_grid().card().map(|c| &c.origin) {
                Some(CardOrigin::Fluid(FluidCardOrigin::Drive(d))) => d.offers.clone(),
                other => panic!("{locale}: no Drive card: {other:?}"),
            };
            let copy = |number: &str| {
                (offers.iter().find(|o| o.words.ends_with(number)))
                    .map(|o| o.part.to_string())
                    .unwrap_or_else(|| panic!("{locale}: {number} offered"))
            };
            let chosen = json!({ "actuator": copy(&cylinder), "speed_part": copy(&flow) });
            dispatch(&mut h, "fluid.drive_set", chosen);
            settle(&mut h);
            settle(&mut h);
            let at = format!("{locale} {size:?}");
            let nodes = |label: &str| -> Vec<egui::Rect> {
                (h.root().children_recursive())
                    .filter(|n| (n.accesskit_node().label()).is_some_and(|l| l.starts_with(label)))
                    .map(|n| n.rect())
                    .collect()
            };
            // The card: from its Position list down to the Details under it (the status bar's Notifications where the
            // pane ends first), as far right as its header's last button (Next position, right of Apply and Cancel).
            let right = (nodes(strings::text(key!("card-cancel"))).iter())
                .chain(nodes(strings::text(key!("drive-next"))).iter())
                .fold(f32::MIN, |r, n| r.max(n.right()));
            let status = strings::format(key!("status-notifications"), &[""]);
            let status = status.split(' ').next().unwrap_or_default();
            let bottom = (nodes(strings::text(key!("preview-notices"))).iter())
                .chain(nodes(status).iter())
                .fold(f32::MAX, |b, n| b.min(n.top()));
            let lists: Vec<egui::Rect> = (h.root().children_recursive())
                .filter(|n| n.accesskit_node().role() == Role::ComboBox)
                .map(|n| n.rect())
                .filter(|r| r.top() < bottom)
                .collect();
            let top = lists.iter().fold(f32::MAX, |t, l| t.min(l.top()));
            assert!(
                right > 0.0 && bottom < f32::MAX && top < bottom,
                "{at}: the card's edges"
            );
            let within = |r: egui::Rect| r.top() >= top && r.top() < bottom;
            for n in h.root().children_recursive() {
                let role = n.accesskit_node().role();
                let control = matches!(
                    role,
                    Role::ComboBox | Role::Button | Role::TextInput | Role::RadioButton | Role::Tab
                );
                if control && within(n.rect()) && n.rect().right() > right + 0.5 {
                    let label = n.accesskit_node().label();
                    problems.push(format!("{at}: {role:?} {label:?} past the card at {right}"));
                }
            }
            let card = texts(&h);
            let card: Vec<_> = (card.iter())
                .filter(|t| t.pos.y >= top && t.pos.y < bottom)
                .collect();
            let cut: Vec<String> = (card.iter())
                .filter(|t| t.galley.elided && !lists.iter().any(|b| b.contains(t.pos)))
                .map(|t| t.galley.text().to_owned())
                .collect();
            if !cut.is_empty() {
                problems.push(format!("{at}: cut {cut:?}"));
            }
            if !(card.iter())
                .any(|t| lists.iter().any(|b| b.contains(t.pos)) && t.galley.text().ends_with('…'))
            {
                problems.push(format!("{at}: no list cut its long words"));
            }
            // The Details, under their header down to the status bar (the pseudo-locale's taller card leaves them below
            // it): every line inside the card, whole; at 1920 × 1080 in English and Dutch the valve's long tag among
            // them and the line naming the parts wrapped.
            let details = (nodes(strings::text(key!("preview-notices"))).iter())
                .fold(f32::MAX, |b, n| b.min(n.bottom()));
            let end = (nodes(status).iter()).fold(f32::MAX, |b, n| b.min(n.top()));
            let said: Vec<_> = (texts(&h).into_iter())
                .filter(|t| t.pos.y >= details && t.pos.y < end)
                .collect();
            for t in &said {
                if t.galley.elided || t.pos.x + t.galley.size().x > right + 0.5 {
                    problems.push(format!(
                        "{at}: Details {:?} past the card at {right}",
                        t.galley.text()
                    ));
                }
            }
            let named = said.iter().any(|t| t.galley.text().contains(TERMINAL));
            let wrapped = said.iter().any(|t| t.galley.rows.len() > 1);
            if locale != strings::PSEUDO && big == 0 && !(named && wrapped) {
                problems.push(format!(
                    "{at}: Details naming {TERMINAL} {named}, wrapped {wrapped}"
                ));
            }
            h.state_mut().shell_mut().shutdown();
        }
    }
    assert!(strings::set_locale("en-GB"));
    assert!(problems.is_empty(), "{problems:#?}");
}
