// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A form hands its text to the command unread: what the command refuses stands under the fields of the open form, as its
//! own refusal in the window's language; a title typed in a decomposed form is taken composed.

use crate::common::{Tmp, done, form};
use ew_viewmodel::shell::{Mode, Outcome};
use ew_viewmodel::strings;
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

/// A new page refused (a folio in use) is refused under the fields of the open form, which stays open on it, in the
/// window's language.
#[test]
fn a_new_page_refused_is_refused_under_the_fields_in_either_language() {
    let tmp = Tmp::new("new-page-refusal");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut s, "page.new", json!({}));
    s.set_form_field("folio", "102");
    let refused = |s: &mut ew_viewmodel::shell::ShellModel| match s.submit_form() {
        Outcome::Failed { message } => message,
        other => panic!("the folio is refused: {other:?}"),
    };
    let en = refused(&mut s);
    assert!(en.contains("102"), "{en}");
    assert_eq!(
        form(&s)
            .error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .as_deref(),
        Some(en.as_str()),
        "the red line under the fields"
    );
    assert!(strings::set_locale("nl"));
    let nl = refused(&mut s);
    assert!(nl.contains("102") && nl != en, "in Dutch: {nl}");
    assert_eq!(
        form(&s)
            .error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .as_deref(),
        Some(nl.as_str())
    );
    assert!(strings::set_locale("en"));
}
