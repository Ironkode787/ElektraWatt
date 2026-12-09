// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! New medium… hands the medium's members to the command unread: a Code or a Name it refuses reads as the command
//! words it, in either language, and never as a refusal of the pressure.

use crate::common::{Tmp, done, form};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

fn refused(s: &mut ShellModel, params: serde_json::Value) -> String {
    match s.dispatch("fluid.medium_new", &params) {
        Outcome::Failed { message } => message,
        other => panic!("refused: {other:?}"),
    }
}

/// A Code that is not in normal form is the command's refusal of the Code, under the fields, in both languages; the
/// pressure typed is not blamed.
#[test]
fn a_medium_code_that_does_not_read_is_refused_as_the_command_refuses_it() {
    let tmp = Tmp::new("medium-code-refusal");
    let mut s = tmp.new_project_in(Mode::Gui, &[]);
    done(&mut s, "fluid.medium_new", json!({}));
    let typed = json!({"name": "Air", "p_nom": "6", "code": "E\u{301}"});
    let en = refused(&mut s, typed.clone());
    assert_eq!(
        en,
        "Edit medium: Code: the reader says: text is not in Unicode Normalization Form C"
    );
    assert_eq!(form(&s).error.as_deref(), Some(en.as_str()));
    assert!(strings::set_locale("nl"));
    let nl = refused(&mut s, typed);
    assert!(strings::set_locale("en"));
    assert_eq!(
        nl,
        "Medium bewerken: Code: ongeldige invoer: de lezer meldt: text is not in Unicode Normalization Form C"
    );
    assert_eq!(form(&s).error.as_deref(), Some(nl.as_str()));
}

/// A Name that is not in normal form is the command's refusal of the Name.
#[test]
fn a_medium_name_that_does_not_read_is_refused_as_the_command_refuses_it() {
    let tmp = Tmp::new("medium-name-refusal");
    let mut s = tmp.new_project_in(Mode::Gui, &[]);
    done(&mut s, "fluid.medium_new", json!({}));
    let en = refused(&mut s, json!({"name": "Cafe\u{301}", "p_nom": "6"}));
    assert!(en.starts_with("Edit medium: Name"), "{en}");
}
