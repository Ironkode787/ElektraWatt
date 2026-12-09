// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The word of a macro variable's type, which the window shows where a variable's type is named.

use ew_viewmodel::shell::parts::var_type_word;
use ew_viewmodel::strings::set_locale;

/// A macro variable's type reads in the UI language: "process tag", in Dutch "proceskenmerk".
#[test]
fn a_macro_variable_type_reads_in_the_ui_language() {
    assert_eq!(var_type_word("process_tag"), "process tag");
    assert!(set_locale("nl"));
    assert_eq!(var_type_word("process_tag"), "proceskenmerk");
    assert_eq!(var_type_word("tag_counter"), "kenmerkteller");
    assert!(set_locale("en"));
}

/// A representation's text slots, the last type the format added, reads in words in either language; a type of a
/// newer format reads as its key with spaces.
#[test]
fn a_text_slots_variable_reads_in_words() {
    assert_eq!(var_type_word("text_slots"), "text slots");
    assert!(set_locale("nl"));
    assert_eq!(var_type_word("text_slots"), "tekstvakken");
    assert_eq!(var_type_word("cable_core"), "cable core");
    assert!(set_locale("en"));
}
