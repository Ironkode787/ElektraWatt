// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Air consumption tab (doc 11 §5.7 "The window") on a copy of the sample whose air supply -201X1 gives a medium:
//! with a second medium that nothing uses, a filter keeps a supply's row, its leakage row and its unit rows with its
//! rows that match, and drops a supply none of whose rows match whole; a medium that is no compressed air is no supply.

use crate::common::{Tmp, done, refused};

use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A writable copy of the sample on 201 without the medium its script gives the air supply -201X1 (deleted through the
/// session), so that the supply's Medium row is empty and offers the usual media.
fn sample_without_medium(tmp: &Tmp) -> ShellModel {
    use ew_viewmodel::ew_api::output::NavKind as Nav;
    use ew_viewmodel::ew_api::{AnyCommand, Session, StoreOptions};
    let (mut session, _) =
        Session::open_read_only(std::path::Path::new(crate::common::SAMPLE), "test").expect("the sample");
    let media: Vec<String> = (session.navigator_table(Nav::Media).nodes.iter())
        .filter(|n| n.table_row)
        .flat_map(|n| n.records.iter().map(ToString::to_string))
        .collect();
    assert!(!media.is_empty(), "the sample's medium");
    for medium in media {
        session
            .execute(&AnyCommand {
                name: "fluid.medium.edit".into(),
                params: json!({ "medium": medium }),
            })
            .expect("the medium deleted");
    }
    let dir = tmp.0.join("no-medium.ew");
    let mut fresh = Session::new(session.world().model.clone(), Default::default());
    fresh.create(&dir, StoreOptions::new("test")).expect("the copy");
    fresh.close();
    let mut s = tmp.empty_shell(Mode::Headless);
    done(&mut s, "file.open", json!({ "dir": dir.to_string_lossy() }));
    done(&mut s, "page.goto", json!({ "folio": "201" }));
    s
}

/// Air consumption and force opens on its page's columns, Load N among them, but Cylinder (doc 11 §5.7).
#[test]
fn the_tab_opens_on_its_pages_columns() {
    let on = ew_viewmodel::navigators::table::opening_columns(NavKind::Air).expect("an opening set");
    assert!(on.iter().any(|k| k == "load"), "{on:?}");
    for off in ["cylinder", "function", "cylinder_nl", "tubes_nl"] {
        assert!(!on.iter().any(|k| k == off), "{off}: {on:?}");
    }
}

/// The labels of the Air consumption's rows on show, in display order.
fn shown(s: &ShellModel) -> Vec<String> {
    let n = s.nav(NavKind::Air).expect("the Air consumption tab");
    let t = n.table().expect("its rows");
    n.visible()
        .iter()
        .map(|r| t.nodes[r.node as usize].label.clone())
        .collect()
}

#[test]
fn a_filter_keeps_its_supplys_frame_and_drops_a_supply_with_nothing_that_matches() {
    let tmp = Tmp::new("air-filter");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(
        &mut s,
        "fluid.medium_new",
        json!({"name": "Compressed air", "p_nom": "6"}),
    );
    done(
        &mut s,
        "fluid.medium_new",
        json!({"name": "Station 2", "p_nom": "4"}),
    );
    choose_medium(&mut s, "Compressed air");
    // A second air supply carries Station 2, so both supplies appear on Air consumption and force.
    done(&mut s, "select.set", json!({"refs": ["tag:-201X1"]}));
    done(&mut s, "edit.copy", json!({}));
    done(&mut s, "cursor.set", json!({"x_mm": 60, "y_mm": 60}));
    done(&mut s, "edit.paste_clip", json!({}));
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "tool.select", json!({}));
    choose_medium_of(&mut s, "-201X8", "Station 2");
    done(&mut s, "navigator.show", json!({"kind": "air", "on": true}));
    let all = shown(&s);
    assert!(all.iter().any(|l| l == "Station 2"), "{all:?}");
    let leakage = all
        .iter()
        .find(|l| l.starts_with("Leakage"))
        .expect("a leakage row")
        .clone();
    // One cylinder's tag: its supply's row, the cylinder, the supply's leakage and its unit, the supply -201X1 itself
    // (EW-GEN-AIR-1 gives a nominal flow). Station 2 matches nothing and goes whole, All supplies with it.
    done(
        &mut s,
        "navigator.filter",
        json!({"kind": "air", "text": "-201M1"}),
    );
    assert_eq!(
        shown(&s),
        ["Compressed air", "+FLD-201M1", leakage.as_str(), "-201X1"]
    );
    // A supply's own name keeps its frame and none of its cylinders.
    done(
        &mut s,
        "navigator.filter",
        json!({"kind": "air", "text": "Station"}),
    );
    assert_eq!(shown(&s), ["Station 2", leakage.as_str(), "-201X8"]);
}

/// Chooses the medium whose words start with `words` in the Medium row of the air supply -201X1.
fn choose_medium(s: &mut ShellModel, words: &str) {
    choose_medium_of(s, "-201X1", words);
}

/// Chooses the medium whose words start with `words` in the Medium row of device `tag`.
fn choose_medium_of(s: &mut ShellModel, tag: &str, words: &str) {
    done(s, "select.set", json!({"refs": [format!("tag:{tag}")]}));
    done(s, "props.edit", json!({"row": "device/derived.medium"}));
    let at = s
        .property_grid()
        .choices()
        .expect("the media")
        .items
        .iter()
        .position(|(w, _)| w.starts_with(words))
        .unwrap_or_else(|| panic!("{words} among the choices"));
    done(s, "props.choose", json!({"index": at}));
}

/// A medium that is no compressed air is no supply (doc 11 §5.7 rule 9): the usual Hydraulic oil, 160 bar chosen at
/// the air supply, and a medium made by hand with Kind Hydraulic, have no row, no leakage row and no units in Air
/// consumption, where both were made pneumatic and listed; compressed air chosen there after them is the supply.
#[test]
fn a_medium_that_is_no_compressed_air_is_no_supply() {
    let tmp = Tmp::new("air-no-supply");
    let mut s = sample_without_medium(&tmp);
    choose_medium(&mut s, "Hydraulic oil");
    done(&mut s, "navigator.show", json!({"kind": "air", "on": true}));
    let no_supply = |s: &ShellModel, name: &str| {
        let rows = shown(s);
        assert!(
            !rows.iter().any(|l| l == name || l.starts_with("Leakage")),
            "{rows:?}"
        );
    };
    no_supply(&s, "Hydraulic oil");
    let water = json!({"name": "Koelwater", "p_nom": "3", "discipline": "hydraulic"});
    done(&mut s, "fluid.medium_new", water);
    choose_medium(&mut s, "Koelwater");
    no_supply(&s, "Koelwater");
    done(&mut s, "fluid.medium_new", json!({"preset": "compressed_air"}));
    choose_medium(&mut s, "Compressed air");
    let air = shown(&s);
    assert!(air.iter().any(|l| l == "Compressed air"), "{air:?}");
    assert!(
        !air.iter().any(|l| l == "Hydraulic oil" || l == "Koelwater"),
        "{air:?}"
    );
}

/// Enter in the empty Medium field of an air supply whose list nothing is highlighted in keeps the list open and says
/// that nothing is chosen, where it closed the field and set nothing, silently; Down then Enter takes the first.
#[test]
fn enter_with_nothing_highlighted_keeps_the_list_and_says_nothing_is_chosen() {
    let tmp = Tmp::new("air-nothing-chosen");
    let mut s = sample_without_medium(&tmp);
    done(
        &mut s,
        "fluid.medium_new",
        json!({"name": "Compressed air", "p_nom": "6"}),
    );
    done(&mut s, "select.set", json!({"refs": ["tag:-201X1"]}));
    done(&mut s, "props.edit", json!({"row": "device/derived.medium"}));
    assert_eq!(
        refused(&mut s, "props.choose", json!({})),
        "reason-nothing-chosen"
    );
    assert!(s.property_grid().choices().is_some(), "the list stays open");
    assert!(s.property_grid().edit().is_some(), "the field stays open");
    done(&mut s, "props.choose", json!({"step": 1}));
    done(&mut s, "props.choose", json!({}));
    assert!(s.property_grid().choices().is_none() && s.property_grid().edit().is_none());
}
