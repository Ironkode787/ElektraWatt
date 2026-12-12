// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window tells the shell where egui's own traversal landed with `ui.focus` and the parameters of the pane
//! (`Focus::params`): each pane's parameters give the keyboard to that pane and to no other, so that the shell's focus
//! and egui's stay one.

use crate::common::{Tmp, done};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Focus, Mode};

#[test]
fn the_params_of_a_pane_s_focus_give_the_keyboard_to_that_pane() {
    let tmp = Tmp::new("focus-params");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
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
