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

/// A Code with a control character is the command's refusal of the Code, under the fields, in both languages; the
/// pressure typed is not blamed. (One typed in a decomposed form is taken composed, FT-2543.)
#[test]
fn a_medium_code_that_does_not_read_is_refused_as_the_command_refuses_it() {
    let tmp = Tmp::new("medium-code-refusal");
    let mut s = tmp.new_project_in(Mode::Gui, &[]);
    done(&mut s, "fluid.medium_new", json!({}));
    let typed = json!({"name": "Air", "p_nom": "6", "code": "E\tX"});
    let en = refused(&mut s, typed.clone());
    assert_eq!(en, "Edit medium: Code: identifier contains a control character");
    assert_eq!(
        form(&s)
            .error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .as_deref(),
        Some(en.as_str())
    );
    assert!(strings::set_locale("nl"));
    let nl = refused(&mut s, typed);
    assert_eq!(nl, "Medium bewerken: Code: de identificatie bevat een stuurteken");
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

/// The form reads a pressure as the Medium table does: with its unit after the number, a lone decimal point or comma.
#[test]
fn a_new_medium_takes_a_pressure_typed_with_its_unit() {
    let tmp = Tmp::new("medium-pressure-unit");
    let mut s = tmp.new_project_in(Mode::Gui, &[]);
    for (name, typed) in [("Air", "6 bar"), ("Water", "3bar"), ("Oil", ",5"), ("Gas", "6,0")] {
        done(&mut s, "fluid.medium_new", json!({"name": name, "p_nom": typed}));
    }
    let refused = refused(&mut s, json!({"name": "Steam", "p_nom": "0.6 MPa"}));
    assert!(refused.contains("bar"), "{refused}");
}

/// A Name that does not read is refused at the Name, under the fields; one typed in a decomposed form is taken composed
/// (FT-2543).
#[test]
fn a_medium_name_that_does_not_read_is_refused_under_the_fields() {
    let tmp = Tmp::new("medium-name-refusal");
    let mut s = tmp.new_project_in(Mode::Gui, &[]);
    done(&mut s, "fluid.medium_new", json!({}));
    let en = refused(&mut s, json!({"name": "", "p_nom": "6"}));
    assert!(en.starts_with("Name"), "{en}");
    assert_eq!(
        form(&s)
            .error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .as_deref(),
        Some(en.as_str())
    );
    assert_eq!(
        s.dispatch("fluid.medium_new", &json!({"name": "Cafe\u{301}", "p_nom": "6"})),
        Outcome::Done
    );
}
