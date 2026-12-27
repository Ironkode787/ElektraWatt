// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The name typed in Tool options (`ip.name`) names the next interruption
//! point, on the IP tool's click and on the Wire tool's P, which takes it after a switch of tools; a placed point
//! takes it, so the one after is proposed again.

use crate::common;

use common::{Tmp, at, done, tables, toast};
use ew_api::output::PageTables;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A headless shell with a writable copy of the sample on `folio`, at actual size.
fn shell(tmp: &Tmp, folio: &str) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Headless, true, folio);
    done(&mut s, "view.zoom_actual", json!({}));
    s
}

/// The page point of grid index `k`.
fn grid_point(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    let sn = &s.canvas().unwrap().page().snapper;
    (sn.page_of_index(k.0), sn.page_of_index(k.1))
}

fn index_of(s: &ShellModel, p: (i64, i64)) -> (i64, i64) {
    let sn = &s.canvas().unwrap().page().snapper;
    (sn.grid_index_of(p.0), sn.grid_index_of(p.1))
}

fn cursor(s: &mut ShellModel, p: (i64, i64)) {
    let q = s.canvas().unwrap().page().snapper.page_to_sheet(p);
    done(s, "cursor.set", at(q, json!({})));
}

/// The names of the interruption points of the page on show that `before` does not hold.
fn new_ip_names(before: &PageTables, s: &ShellModel) -> Vec<String> {
    tables(s)
        .reps
        .iter()
        .filter(|r| !before.reps.iter().any(|b| b.id == r.id))
        .filter_map(|r| r.ip.as_ref().map(|ip| ip.name.clone()))
        .collect()
}

/// Starts a wire at the CP `label` and moves the grid cursor `steps` steps down from it (an empty grid point).
fn route_down_from(s: &mut ShellModel, label: &str, steps: i64) {
    let start = tables(s)
        .cps
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("{label}"))
        .clone();
    done(s, "tool.wire", json!({}));
    cursor(s, start.at);
    done(s, "canvas.activate", json!({}));
    assert_eq!(s.tool().state(), "routing");
    let k = index_of(s, start.at);
    let end = grid_point(s, (k.0, k.1 + steps));
    cursor(s, end);
}

#[test]
fn a_name_typed_with_the_ip_tool_names_the_end_of_the_next_wire_ended_with_p() {
    let tmp = Tmp::new("typed-p");
    let mut s = shell(&tmp, "102");
    done(&mut s, "tool.ip", json!({}));
    done(&mut s, "ip.name", json!({"text": "0V"}));
    let before = tables(&s);
    route_down_from(&mut s, "-X1021:2/b", 6);
    done(&mut s, "tool.ip", json!({}));
    assert_eq!(new_ip_names(&before, &s), vec!["0V".to_owned()]);
    // The name is taken: the next wire's end is proposed again (from its start's potential or the last name's
    // series), never the typed name unchanged a second time on the same page.
    let before = tables(&s);
    route_down_from(&mut s, "-X1021:3/b", 4);
    done(&mut s, "tool.ip", json!({}));
    let names = new_ip_names(&before, &s);
    assert_eq!(names.len(), 1);
    assert_ne!(names[0], "0V");
}

/// A wire ended with P says what became of its point, as the IP tool's click does: a name in use pairs with its partner
/// and says where that one is, and a name the program proposed instead says why.
#[test]
fn a_wire_ended_in_a_name_in_use_says_its_partner_or_its_other_name() {
    let tmp = Tmp::new("typed-p-partner");
    let mut s = shell(&tmp, "102");
    done(&mut s, "tool.ip", json!({}));
    done(&mut s, "ip.name", json!({"text": "N1"}));
    done(&mut s, "tool.ip_direction", json!({"direction": "source"}));
    let free = grid_point(&s, (46, 40));
    cursor(&mut s, free);
    done(&mut s, "canvas.activate", json!({}));
    // The typed name names the next point too: the source has one now, so the wire's end is its target.
    route_down_from(&mut s, "-X1021:2/b", 6);
    done(&mut s, "tool.ip", json!({}));
    let said = toast(&s);
    assert!(
        said.starts_with("N1 at ") && said.contains(" continues from "),
        "{said}"
    );
    // P took the typed name: the next end takes the last one, finds it in use and says so. That its point has no source
    // yet is no error of the wire, as it is none of the tool's click.
    route_down_from(&mut s, "-X1021:3/b", 4);
    done(&mut s, "tool.ip", json!({}));
    let said = toast(&s);
    assert!(
        said.starts_with("N1 is in use, so this point is N1-1.") && said.contains(" has no source yet"),
        "{said}"
    );
    assert!(!said.contains("The wire causes an error"), "{said}");
    // An error that the wire does bring (24 V on 0V) stands in one toast with where the point's partner is, partner
    // first so a long error never cuts the partner's place off the toast.
    done(&mut s, "tool.ip", json!({}));
    done(&mut s, "ip.name", json!({"text": "0V"}));
    route_down_from(&mut s, "-X1021:4/b", 4);
    done(&mut s, "tool.ip", json!({}));
    let said = toast(&s);
    assert!(
        said.starts_with("0V at ")
            && said.contains(" continues from ")
            && said.contains(" The wire causes an error: "),
        "{said}"
    );
    assert_eq!(
        s.toast().expect("a toast").tone(),
        ew_viewmodel::notifications::NoteTone::Error
    );
}

/// A name typed with the IP tool names the point its click places, across a switch of tools; `ip.name` with an empty or blank text cancels the typed name, across a switch of tools too, so the
/// point the next click places takes its automatic name; a missing `text` still fails.
#[test]
fn a_typed_name_names_the_point_its_click_places_until_an_empty_or_blank_name_cancels_it() {
    for (erased, placed) in [(None, "0V"), (Some(""), "IP"), (Some("  "), "IP")] {
        let tmp = Tmp::new("typed-click");
        let mut s = shell(&tmp, "102");
        done(&mut s, "tool.ip", json!({}));
        done(&mut s, "ip.name", json!({"text": "0V"}));
        if let Some(erased) = erased {
            done(&mut s, "ip.name", json!({ "text": erased }));
        }
        done(&mut s, "tool.wire", json!({}));
        done(&mut s, "tool.ip", json!({}));
        let before = tables(&s);
        let p = grid_point(&s, (46, 40));
        cursor(&mut s, p);
        done(&mut s, "canvas.activate", json!({}));
        assert_eq!(new_ip_names(&before, &s), vec![placed.to_owned()], "{erased:?}");
    }
    let tmp = Tmp::new("typed-missing");
    let mut s = shell(&tmp, "102");
    done(&mut s, "tool.ip", json!({}));
    assert!(
        matches!(
            s.dispatch("ip.name", &json!({})),
            ew_viewmodel::shell::Outcome::Failed { .. }
        ),
        "a missing text fails"
    );
}
