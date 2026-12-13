// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window tells the shell where egui's own traversal landed with `ui.focus` and the parameters of the pane
//! (`Focus::params`): each pane's parameters give the keyboard to that pane and to no other, so that the shell's focus
//! and egui's stay one.

use crate::common::{Tmp, done};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Focus, Mode};
use serde_json::json;

#[test]
fn the_params_of_a_pane_s_focus_give_the_keyboard_to_that_pane() {
    let tmp = Tmp::new("focus-params");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    // The find pane on show: a pane that is not is no focus.
    done(&mut s, "find.open", json!({}));
    for focus in [
        Focus::CommandBar,
        Focus::Rail,
        Focus::StatusBar,
        Focus::Properties,
        Focus::Find,
        Focus::Navigator(NavKind::Pages),
        Focus::Canvas(0),
    ] {
        done(&mut s, "ui.focus", focus.params());
        assert_eq!(s.focus(), Some(focus), "{focus:?}");
    }
    s.shutdown();
}

/// Every stop's word names it, and the list of screens holds each screen once, at the place it says.
#[test]
fn the_stops_and_the_screens_are_listed_whole() {
    use ew_viewmodel::shell::{Screen, Stop};
    for stop in Stop::ALL {
        assert_eq!(Stop::from_word(stop.word()), Some(stop), "{stop:?}");
        assert_eq!(Focus::Stop(stop).params()["stop"], stop.word());
    }
    for (i, screen) in Screen::ALL.into_iter().enumerate() {
        assert_eq!(screen.place(), i, "{screen:?} stands where it says");
    }
}

/// F6's stops of the screen on show are declared once ([`ew_viewmodel::shell::Whole::stops`]): the command bar first
/// and the status bar last on every screen, none twice, and the project screen's the panes its layout shows.
#[test]
fn a_screens_stops_are_the_panes_it_has() {
    let tmp = Tmp::new("focus-stops");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    let stops = s.stops();
    assert_eq!(stops.first(), Some(&Focus::CommandBar));
    assert!(stops.contains(&Focus::StatusBar) && stops.contains(&Focus::Properties));
    for (i, stop) in stops.iter().enumerate() {
        assert!(!stops[i + 1..].contains(stop), "{stop:?} twice: {stops:?}");
    }
    // A navigator behind another tab is no stop; with the left column collapsed to its rail neither are its panes.
    done(&mut s, "navigator.show", json!({"kind": "devices"}));
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    let stops = s.stops();
    let navigators = stops.iter().filter(|f| matches!(f, Focus::Navigator(_))).count();
    assert!(navigators >= 1, "{stops:?}");
    assert!(
        !(stops.contains(&Focus::Navigator(NavKind::Devices))
            && stops.contains(&Focus::Navigator(NavKind::Strips))),
        "one tab of the group shows: {stops:?}"
    );
}

/// F6 on Parts goes to its panes and no other, from a focus that is a pane of the page behind it: the list first, then
/// the sheet, then the status bar, the command bar and the list again; Shift+F6 goes the other way, and none of it
/// touches the layout of the page behind.
#[test]
fn f6_on_parts_goes_to_its_list_then_its_sheet() {
    use ew_viewmodel::shell::Stop;
    let tmp = Tmp::new("focus-parts");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "parts.open", json!({}));
    let layout = s.layout().clone();
    let mut visited = Vec::new();
    for _ in 0..4 {
        done(&mut s, "ui.focus_next", json!({}));
        visited.push(s.focus().expect("a focus"));
    }
    assert_eq!(
        visited,
        [
            Focus::Stop(Stop::PartsList),
            Focus::Stop(Stop::PartsSheet),
            Focus::StatusBar,
            Focus::CommandBar
        ]
    );
    done(&mut s, "ui.focus_previous", json!({}));
    assert_eq!(s.focus(), Some(Focus::StatusBar));
    assert_eq!(*s.layout(), layout, "F6 changed no layout");
}
