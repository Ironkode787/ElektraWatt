// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A placement says which wires it made, and how to place without them, and that toast stays up while the next
//! placements come.
//! On a page of a new project of the test's own.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::key;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Outcome, ShellModel};
use serde_json::json;

/// A millimetre of the page, in nanometres.
const MM: i64 = 1_000_000;

/// The texts of the visible toasts, oldest first.
fn toasts(s: &ShellModel) -> Vec<(String, &'static str)> {
    s.notifications()
        .visible()
        .iter()
        .map(|n| (n.text.clone(), n.key))
        .collect()
}

/// Places a normally open contact at `cell`, without wires when `alt`.
fn contact(s: &mut ShellModel, cell: &str, alt: bool) {
    done(s, "tool.place", json!({}));
    done(
        s,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"}),
    );
    done(s, "nav.goto", json!({ "text": cell }));
    done(s, "canvas.activate", json!({ "alt": alt }));
    done(s, "ui.dismiss", json!({}));
}

#[test]
fn a_placement_names_its_wires_and_its_toast_stays_up() {
    let tmp = Tmp::new("placement-wires");
    let mut s = common::new_project(&tmp);
    contact(&mut s, "101-C4", true);
    contact(&mut s, "101-E4", false);
    let wired: Vec<String> = toasts(&s)
        .into_iter()
        .filter(|(_, k)| *k == "wired")
        .map(|(t, _)| t)
        .collect();
    assert_eq!(
        wired,
        [
            "Placed -101K2 at 101-E4 and connected -101K2:13 to -101K1:14. Alt+Click or Ctrl+Enter places without \
             connecting. Wire 101.1 is this project's first. Its number is not shown on the pages: wire numbers are off \
             in this project."
        ],
        "the project's first wire ends the placement's toast"
    );
    // A placement without wires leaves it up.
    contact(&mut s, "101-C8", true);
    assert!(
        toasts(&s)
            .iter()
            .any(|(t, _)| t.contains("connected -101K2:13 to -101K1:14")),
        "{:?}",
        toasts(&s)
    );
    // In Dutch.
    done(&mut s, "view.language", json!({"value": "nl"}));
    contact(&mut s, "101-E8", false);
    assert!(
        toasts(&s).iter().any(|(t, _)| t.ends_with(
            "-101K4 geplaatst op 101-E8 en -101K4:13 verbonden met -101K3:14. Alt+klik of Ctrl+Enter plaatst zonder te \
             verbinden."
        )),
        "{:?}",
        toasts(&s)
    );
    s.shutdown();
}

/// A contact of a part's device says the pin the page prints on it, its whole name, never the symbol's own designation:
/// a contactor's main contact (its pins 1 and 2) said "connected 13", its auxiliary contact's.
#[test]
fn a_placement_names_its_pin_as_the_page_prints_it() {
    let tmp = Tmp::new("placement-wires-pin");
    let mut s = common::new_project(&tmp);
    contact(&mut s, "101-C4", true);
    done(&mut s, "tool.place", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-CON-1", "template": 1, "letter": "K"}),
    );
    done(&mut s, "nav.goto", json!({ "text": "101-E4" }));
    done(&mut s, "canvas.activate", json!({}));
    let wired: Vec<String> = toasts(&s)
        .into_iter()
        .filter(|(_, k)| *k == "wired")
        .map(|(t, _)| t)
        .collect();
    assert_eq!(wired.len(), 1, "{wired:?}");
    assert!(
        wired[0].contains("and connected -101K2:1 to -101K1:14."),
        "{wired:?}"
    );
    s.shutdown();
}

/// A pin is named as its device names it wherever it is named, its part renaming the symbol's own designation: a
/// contactor's main contact draws the normally open contact (13-14) as its pins 1 and 2. The wire proposal before the
/// click, the toast after it, the page's label and Connections say "1", never "13".
#[test]
fn a_renamed_pin_is_named_as_its_device_names_it_everywhere() {
    let tmp = Tmp::new("placement-wires-renamed");
    let mut s = common::new_project(&tmp);
    contact(&mut s, "101-C4", true);
    done(&mut s, "tool.place", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-CON-1", "template": 1, "letter": "K"}),
    );
    done(&mut s, "nav.goto", json!({ "text": "101-E4" }));
    // The pointer where the cursor stands, as a person points there.
    let cursor = s.canvas().and_then(|c| c.cursor()).expect("the cursor");
    done(&mut s, "canvas.pointer", common::at(cursor, json!({})));
    // The wire proposal the ghost shows (the HUD's, `ui.describe`'s): the pin "1" to -101K1:14.
    let describe = s.describe();
    let proposals: Vec<&str> = describe
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("canvas proposals "))
        .collect();
    assert_eq!(
        proposals,
        ["canvas proposals 1 \"1\" -> \"-101K1:14\""],
        "{describe}"
    );
    done(&mut s, "canvas.activate", json!({}));
    // The toast.
    assert!(
        toasts(&s)
            .iter()
            .any(|(t, _)| t.contains("connected -101K2:1 to -101K1:14.")),
        "{:?}",
        toasts(&s)
    );
    // The page's label of the pin.
    let t = common::tables(&s);
    let labels: Vec<&str> = t
        .cps
        .iter()
        .map(|c| c.label.as_str())
        .filter(|l| l.starts_with("-101K2:"))
        .collect();
    assert!(
        labels.contains(&"-101K2:1") && !labels.contains(&"-101K2:13"),
        "{labels:?}"
    );
    // Messages: the free pin 2 of the placed device, selected, has no wire.
    let describe = s.describe();
    assert!(describe.contains("\"-101K2:2 has no wire."), "{describe}");
    // The pointer's tooltip on that pin, the Select tool armed.
    done(&mut s, "tool.select", json!({}));
    let pin = t.cps.iter().find(|c| c.label == "-101K2:2").expect("pin 2").at;
    let pin = s.canvas().expect("the page").page().snapper.page_to_sheet(pin);
    done(&mut s, "canvas.pointer", common::at(pin, json!({})));
    let tip = s.canvas().and_then(|c| c.hovered_cp_tip()).unwrap_or_default();
    assert!(tip.contains("-101K2:2"), "{tip}");
    // Connections: the wire's row names its ends so.
    done(&mut s, "navigator.show", json!({"kind": "connections"}));
    let rows: Vec<String> = s
        .nav(ew_viewmodel::navigators::NavKind::Connections)
        .and_then(|n| n.table())
        .expect("the Connections table")
        .nodes
        .iter()
        .filter(|n| n.role == ew_viewmodel::navigators::NavRole::Connection)
        .map(|n| format!("{} {}", n.label, n.cells.join(" ")))
        .collect();
    assert!(
        rows.iter()
            .any(|r| r.contains("-101K2:1") && !r.contains("-101K2:13")),
        "{rows:?}"
    );
    s.shutdown();
}

/// A Terminal… row says the wires its terminals made, though it names its last terminal.
#[test]
fn a_terminal_row_names_the_wires_of_its_terminals() {
    let tmp = Tmp::new("placement-wires-row");
    let mut s = common::new_project(&tmp);
    contact(&mut s, "101-C4", true);
    done(&mut s, "tool.place_terminal", json!({"strip": "new", "count": 3}));
    done(&mut s, "nav.goto", json!({ "text": "101-E4" }));
    done(&mut s, "canvas.activate", json!({}));
    let said = toasts(&s);
    assert!(
        said.iter()
            .any(|(t, k)| *k == "wired" && t.contains(" terminal 1 to -101K1:14.") && !t.contains('?')),
        "{said:?}"
    );
    s.shutdown();
}

/// A drop that lands a pin exactly on another part's free pin joined nothing and covered the pin's number. It is set three
/// grid steps back and gets its line; where another part stands in the way, or with Alt, it stays where it was put and
/// the toast says that the two pins are not connected. A second click there is a twin, as anywhere.
#[test]
fn a_pin_dropped_on_a_free_pin_steps_back_and_is_joined_or_says_it_is_not() {
    let tmp = Tmp::new("placement-pin-on-pin");
    let mut s = common::new_project(&tmp);
    let pick = json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"});
    contact(&mut s, "101-C4", true);
    let tables = |s: &ShellModel| s.canvas().expect("a page").page().tables.clone();
    let t = tables(&s);
    let (rep, pin) = (&t.reps[0], |d: &str| {
        t.cps.iter().find(|c| c.label.ends_with(d)).expect("a pin").at
    });
    let (pos, step) = (rep.pos, t.grid.0 / t.grid.1.max(1));
    let below = pos.1 + pin(":14").1 - pin(":13").1;
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", pick.clone());
    common::click_at(&mut s, (pos.0, below));
    let now = tables(&s);
    assert_eq!(now.connections.len(), 1, "one line");
    let second = now.reps.iter().find(|r| r.id != rep.id).expect("placed");
    assert!(
        (second.pos.1 - below - 3 * step).abs() <= 1,
        "three steps off: {:?}",
        second.pos
    );
    assert_eq!(
        s.dispatch("canvas.activate", &json!({})),
        Outcome::refused(key!("reason-place-stacked"))
    );
    // Its lower pin, and with it the way back, is taken by the next part of the column: the drop stays.
    done(&mut s, "ui.dismiss", json!({}));
    contact(&mut s, "101-C8", true);
    let t = tables(&s);
    let first = t.reps.iter().max_by_key(|r| r.pos.0).expect("a contact").pos;
    let long = below - pos.1;
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", pick);
    for (y, alt, lines) in [(first.1 + 2 * long, true, 1), (first.1 + long, false, 1)] {
        common::cursor(&mut s, (first.0, y));
        done(&mut s, "canvas.activate", json!({ "alt": alt }));
        let now = tables(&s);
        assert!(
            now.reps.iter().any(|r| r.pos == (first.0, y)),
            "it stays where it was put"
        );
        assert_eq!(now.connections.len(), lines, "no line");
    }
    let last = toasts(&s);
    assert!(
        last.iter().any(|(t, _)| t
            .starts_with("-101K3:14 stands on -101K5:13, and the page shows no wire between them.")
            || t.starts_with("-101K5:13 stands on -101K3:14, and the page shows no wire between them.")),
        "{last:?}"
    );
    s.shutdown();
}

/// The row steps back as one, and each terminal gets its line; or it stays, and each pair is named once, under its own
/// terminal: by the ghost before the click and by the notice after it.
#[test]
fn a_row_of_terminals_dropped_on_the_poles_of_a_breaker_gets_every_line_or_names_every_pair() {
    // Where the first terminal is clicked (poles left of pole 2), with Alt, the poles a terminal then stands on.
    for (left, alt, hit) in [
        (0, false, vec!["2", "4", "6"]),
        (2, false, vec!["2"]),
        (0, true, vec!["2", "4", "6"]),
        (1, true, vec!["2", "4"]),
    ] {
        let case = format!("{left} poles to the left, alt {alt}");
        let tmp = Tmp::new("placement-row-on-poles");
        let mut s = common::new_project(&tmp);
        done(&mut s, "tool.place", json!({}));
        done(
            &mut s,
            "place.pick",
            json!({"symbol": "ew.iec.mcb-3p@qet10", "letter": "F"}),
        );
        done(&mut s, "nav.goto", json!({ "text": "101-C6" }));
        done(&mut s, "canvas.activate", json!({ "alt": true }));
        done(&mut s, "ui.dismiss", json!({}));
        let t = common::tables(&s);
        let pole = |d: &str| {
            let of = |c: &&ew_viewmodel::ew_api::output::TableCp| c.label.ends_with(&format!(":{d}"));
            t.cps.iter().find(of).expect("a pole").at
        };
        let (apart, step) = (pole("4").0 - pole("2").0, t.grid.0 / t.grid.1.max(1));
        let row = json!({"strip": "new", "from": "L1, L2, L3", "spacing": (apart + step / 2) / step});
        // How far a terminal stands below its upper clamp, from a row laid clear of the breaker.
        done(&mut s, "tool.place_terminal", row.clone());
        done(&mut s, "nav.goto", json!({ "text": "101-A2" }));
        done(&mut s, "canvas.activate", json!({ "alt": true }));
        let laid = common::tables(&s);
        let one = laid.reps.iter().find(|r| r.terminal).expect("a terminal");
        let clamps = laid.cps.iter().filter(|c| c.rep == one.id).map(|c| c.at.1);
        let down = one.pos.1 - clamps.min().expect("a clamp");
        done(&mut s, "edit.undo", json!({}));
        done(&mut s, "tool.place_terminal", row);
        let first = (pole("2").0 - left * apart, pole("2").1 + down);
        let sheet = common::sheet(&s, first);
        done(&mut s, "canvas.pointer", common::at(sheet, json!({ "alt": alt })));
        let ghost: String = (s.tool_overlay().items.iter())
            .filter_map(|i| match i {
                ew_viewmodel::tools::OverlayItem::Label { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        common::click(&mut s, sheet, json!({ "alt": alt }));
        let now = common::tables(&s);
        let lines = if alt { 0 } else { hit.len() };
        assert_eq!(now.connections.len(), lines, "{case}: {:?}", toasts(&s));
        let said: Vec<String> = toasts(&s).into_iter().map(|(t, _)| t).collect();
        let said = said.join(" ");
        for (i, name) in ["L1", "L2", "L3"].iter().enumerate() {
            let on = i64::try_from(i).expect("few") - left;
            let pole = usize::try_from(on).ok().and_then(|i| ["2", "4", "6"].get(i));
            let named = pole.is_some_and(|p| {
                let (a, b) = (format!(":{name}"), format!("-101F1:{p}"));
                said.split(". ").any(|s| {
                    s.contains(&a) && s.contains(&b) && s.contains("the page shows no wire between them")
                })
            });
            assert_eq!(named, alt && pole.is_some(), "{case}, {name}: {said}");
            let shown = pole.is_some_and(|p| ghost.contains(&format!("terminal {name} on -101F1:{p}")));
            assert_eq!(shown, named, "{case}, {name}: {ghost}");
        }
        s.shutdown();
    }
}

/// A three-pole part dropped pin on pin on another one hangs on three wires long enough for their numbers, of six
/// characters here: the check reports none of them.
#[test]
fn the_wires_of_a_three_pole_part_dropped_on_another_hold_their_numbers() {
    for (above, below) in [
        ("ew.iec.mcb-3p@qet10", "ew.iec.mcb-3p@qet10"),
        ("ew.iec.switch-3p-manual@qet10", "ew.iec.motor-3ph@qet10"),
    ] {
        let tmp = Tmp::new("placement-three-poles");
        let mut s = common::new_project(&tmp);
        if !s.wire_numbers_on() {
            done(&mut s, "project.wire_numbers", json!({}));
        }
        done(
            &mut s,
            "page.new",
            json!({"folio": "1010", "title": "Poles", "type": "multi_line"}),
        );
        done(&mut s, "page.goto", json!({"folio": "1010"}));
        let mut place = |symbol: &str, at: Option<(i64, i64)>| {
            done(&mut s, "tool.place", json!({}));
            done(&mut s, "place.pick", json!({"symbol": symbol, "letter": "Q"}));
            match at {
                Some(at) => common::click_at(&mut s, at),
                None => {
                    done(&mut s, "nav.goto", json!({"text": "1010-C6"}));
                    done(&mut s, "canvas.activate", json!({"alt": true}));
                }
            }
            done(&mut s, "ui.dismiss", json!({}));
            common::tables(&s)
        };
        let t = place(above, None);
        let lowest = t.cps.iter().map(|c| c.at.1).max().expect("a pin");
        let first = (t.cps.iter().filter(|c| c.at.1 == lowest).map(|c| c.at))
            .min()
            .expect("a pole");
        // How far the first upper pin of the part stands from its insertion point, from one laid clear of the poles.
        let away = place(
            below,
            Some((first.0 + (first.0 - t.reps[0].pos.0) + 120 * MM, first.1)),
        );
        let laid = away.reps.iter().find(|r| r.id != t.reps[0].id).expect("laid");
        let pin = away
            .cps
            .iter()
            .filter(|c| c.rep == laid.id)
            .map(|c| (c.at.1, c.at.0))
            .min()
            .expect("a pin");
        let now = place(
            below,
            Some((first.0 + laid.pos.0 - pin.1, first.1 + laid.pos.1 - pin.0)),
        );
        assert_eq!(now.connections.len(), 3, "{below}: {:?}", toasts(&s));
        let step = now.grid.0 / now.grid.1.max(1);
        for w in &now.connections {
            let (a, b) = (w.polyline[0], w.polyline[w.polyline.len() - 1]);
            assert!(
                ((a.1 - b.1).abs() - 3 * step).abs() <= 3,
                "{below}: three steps, {a:?} to {b:?}"
            );
        }
        done(&mut s, "messages.show", json!({"on": true}));
        done(&mut s, "messages.check", json!({}));
        let messages = s
            .nav(NavKind::Messages)
            .and_then(|n| n.table())
            .expect("the Messages table");
        let said: Vec<&String> = (messages.nodes.iter())
            .filter(|n| {
                ["EW-CORE-075", "EW-CORE-076"]
                    .iter()
                    .any(|r| n.cells.iter().any(|c| c == r))
            })
            .map(|n| &n.label)
            .filter(|l| l.contains("1010."))
            .collect();
        assert!(said.is_empty(), "{below}: {said:?}");
        s.shutdown();
    }
}
