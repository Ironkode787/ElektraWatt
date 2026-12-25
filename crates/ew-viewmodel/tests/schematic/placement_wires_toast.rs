// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A placement says which wires it made, and how to place without them, and that toast stays up while the next
//! placements come.
//! On a page of a new project of the test's own.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::key;
use ew_viewmodel::shell::{Outcome, ShellModel};
use serde_json::json;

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

/// A drop that lands a pin exactly on another part's free pin joined nothing and covered the pin's number. It is set one
/// grid step back and gets its line; where another part stands in the way, or with Alt, it stays where it was put and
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
        (second.pos.1 - below - step).abs() <= 1,
        "one step off: {:?}",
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
    assert!(
        toasts(&s)
            .iter()
            .any(|(t, _)| t.contains("pin 13 stands on -101K3:14 and is not connected to it")),
        "{:?}",
        toasts(&s)
    );
    s.shutdown();
}
