// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A form hands its text to the command unread, which reads a person's text composed: a title typed in a decomposed form
//! is taken.

use crate::common::{Tmp, done};
use ew_viewmodel::shell::{Mode, Outcome};
use serde_json::json;

/// A title typed in a decomposed form (an `e` and its combining acute) is taken as the composed text (FT-2543): the form
/// closes and the page bears the composed title.
#[test]
fn a_new_page_with_a_decomposed_title_takes_it_composed() {
    let tmp = Tmp::new("new-page-decomposed");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut s, "page.new", json!({}));
    s.set_form_field("title", "Cafe\u{301}");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(
        s.page_rows().iter().any(|r| r.title == "Caf\u{e9}"),
        "the composed title"
    );
}
