// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A form hands its text to the command unread: a title the command refuses is shown under the fields of the New page
//! form, which stays open on it, as the command's own refusal in the window's language.

use crate::common::{Tmp, done, form};
use ew_viewmodel::shell::{Mode, Outcome};
use ew_viewmodel::strings;
use serde_json::json;

/// A title that is not in normal form (an `e` and its combining acute) is refused by `page.create`, and the refusal
/// stands under the fields of the open form, not only in a banner.
#[test]
fn a_new_page_with_a_title_that_is_not_normalised_is_refused_under_the_fields() {
    let tmp = Tmp::new("new-page-refusal");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut s, "page.new", json!({}));
    s.set_form_field("title", "Cafe\u{301}");
    let Outcome::Failed { message } = s.submit_form() else {
        panic!("the title is refused");
    };
    assert_eq!(
        message,
        "Create page: Title: the reader says: text is not in Unicode Normalization Form C"
    );
    assert_eq!(
        form(&s).error.as_deref(),
        Some(message.as_str()),
        "the red line under the fields"
    );
    assert!(strings::set_locale("nl"));
    let nl = s.submit_form();
    assert!(strings::set_locale("en"));
    let Outcome::Failed { message: nl } = nl else {
        panic!("refused again");
    };
    assert_eq!(
        nl,
        "Pagina maken: Titel: ongeldige invoer: de lezer meldt: text is not in Unicode Normalization Form C"
    );
    assert_eq!(form(&s).error.as_deref(), Some(nl.as_str()));
}
