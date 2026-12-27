// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Surface… (doc 12 §3.8) on the sample's layout 902: it opens the chooser of -UC1's faces with their sizes and pages;
//! choosing the left side makes its record, a page after the plate's 902 with the side's view and its legend (a page
//! block that prints its first page when the side holds something), in one undo step; Surface… of the door goes to its
//! page 904.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::shell::{Dialog, Mode, Outcome};
use serde_json::json;

#[test]
fn a_face_gets_its_page_and_legend_in_one_undo_step() {
    let tmp = Tmp::new("surface-page");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    done(&mut s, "layout.surface_page", json!({}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("the chooser: {:?}", s.dialog())
    };
    let words: Vec<&str> = form.fields[0].options.iter().map(|(_, w)| w.as_str()).collect();
    assert!(
        words
            .iter()
            .any(|w| w.starts_with("Mounting plate") && w.ends_with("page 902")),
        "{words:?}"
    );
    assert!(
        words.iter().any(
            |w| w.starts_with("Door \u{b7} 600 \u{d7} 800 mm \u{b7} hinged left") && w.ends_with("page 904")
        ),
        "{words:?}"
    );
    // The first face without a page is chosen first.
    let left = form.fields[0].value.clone();
    assert!(left.ends_with("/left"), "{left}");
    done(&mut s, "ui.dismiss", json!({}));
    let pages = s.page_rows().len();
    done(&mut s, "layout.surface_page", json!({"surface": left}));
    let folio = s.current_folio().expect("the side's page").to_owned();
    assert!(
        !["902", "904", "905"].contains(&folio.as_str()),
        "a new page: {folio}"
    );
    assert_eq!(s.legend_offer(), ew_api::output::LegendOffer::Paged, "its legend");
    // The empty side's legend lists nothing yet: the Pages list shows its place, which does not print.
    assert_eq!(
        s.page_rows().len(),
        pages + 2,
        "the empty side's layout page and its legend's place"
    );
    let legend = s
        .page_rows()
        .iter()
        .find(|r| r.generated && r.folio.starts_with(&format!("{folio}.")));
    assert_eq!(
        legend.map(|r| r.printed),
        Some(false),
        "the legend row is not printed"
    );
    // Surface… of the door goes to its page.
    done(&mut s, "layout.surface_page", json!({"surface": "door"}));
    assert_eq!(s.current_folio(), Some("904"));
    // One undo takes back the side, its page and its legend.
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.page_rows().len(), pages);
    done(&mut s, "layout.surface_page", json!({}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("the chooser: {:?}", s.dialog())
    };
    assert!(
        form.fields[0].options.iter().any(|(v, _)| *v == left),
        "no side record is left"
    );
    assert_eq!(s.submit_form(), Outcome::Done, "the chooser draws the left side");
    s.shutdown();
}

/// The text of row `key` of the window's Properties sheet.
fn row_text(s: &ew_viewmodel::shell::ShellModel, key: &str) -> String {
    let sheet = s.property_grid().sheet().expect("a sheet");
    let row = sheet
        .sections
        .iter()
        .flat_map(|x| &x.rows)
        .find(|r| r.key == key)
        .unwrap_or_else(|| panic!("no row {key}"));
    ew_viewmodel::properties::value_text(row)
}

/// In a Dutch window Properties names the door in Dutch: the header of the selected door, and the Carrier row of a lamp
/// placed in it; the lamp's front reads by its measure, in no language (architecture §18).
#[test]
fn properties_name_the_door_in_the_window_s_language() {
    let tmp = Tmp::new("door-words");
    let mut s = tmp.sample_in(Mode::Gui, true, "904");
    assert!(ew_viewmodel::strings::set_locale("nl"));
    let t = s.panel_tables().expect("904's tables");
    let lamp = t
        .placements
        .iter()
        .find(|p| p.tag == "-102E1")
        .expect("-102E1 in the door")
        .id;
    done(&mut s, "select.set", json!({"ids": [t.surface.to_string()]}));
    let sheet = s.property_grid().sheet().expect("a sheet");
    assert_eq!(sheet.header.title, "-UC1 deur");
    done(&mut s, "select.set", json!({"ids": [lamp.to_string()]}));
    assert_eq!(row_text(&s, "placement/derived.carrier"), "-UC1 deur");
    assert_eq!(row_text(&s, "placement/derived.front"), "\u{d8} 30 mm");
    assert!(ew_viewmodel::strings::set_locale("en"));
    s.shutdown();
}

/// The page Surface… puts on show takes the keys: I, which its hint gives for Place next, went to the page list, which
/// said "There is no navigator row".
#[test]
fn a_faces_page_takes_the_keys_from_the_list() {
    let tmp = Tmp::new("surface-page-keys");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    done(&mut s, "navigator.show", json!({"kind": "pages"}));
    let out = s.dispatch("navigator.jump", &json!({"kind": "pages", "prefix": "§"}));
    assert!(matches!(out, Outcome::Refused { .. }), "{out:?}");
    assert_eq!(
        s.tool_notice().as_deref(),
        Some("No row of this list starts with “§”. To use the key on the page, click the page first.")
    );
    done(&mut s, "layout.surface_page", json!({"surface": "door"}));
    assert_eq!(s.shortcut_action("tool.place").0, "layout.place_next");
    done(&mut s, "navigator.show", json!({"kind": "pages"}));
    done(&mut s, "layout.surface_page", json!({"surface": "left"}));
    assert_eq!(s.shortcut_action("tool.place").0, "layout.place_next");
    s.shutdown();
}

/// A Dutch window writes a fixing hole's chip and a duct's share of its size in the project's decimal mark.
#[test]
fn a_hole_s_chip_and_a_duct_s_share_take_the_project_s_decimal_mark() {
    use ew_viewmodel::ew_api::output::Provenance;
    let tmp = Tmp::new("hole-chip");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    assert!(ew_viewmodel::strings::set_locale("nl"));
    let tables = s.panel_tables().expect("902's tables");
    let carrier = |label: &str| {
        let c = tables.carriers.iter().find(|c| c.label.english() == label);
        c.unwrap_or_else(|| panic!("no {label}")).id.to_string()
    };
    let (rail, duct) = (carrier("Rail 1"), carrier("Duct 1"));
    for (separator, other) in [("point", ','), ("comma", '.')] {
        let languages = json!({"source": "en-GB", "decimal_separator": separator});
        done(
            &mut s,
            "command.run",
            json!({"cmd": "project.settings.set", "params": {"member": "languages", "value": languages}}),
        );
        done(&mut s, "select.set", json!({"ids": [rail]}));
        let sheet = s.property_grid().sheet().expect("a sheet");
        let chips: Vec<String> = sheet
            .sections
            .iter()
            .flat_map(|x| &x.rows)
            .filter_map(|r| match &r.provenance {
                Provenance::Derived { via } => Some(ew_viewmodel::strings::render(via)),
                _ => None,
            })
            .filter(|t| t.contains('\u{d8}'))
            .collect();
        assert!(!chips.is_empty(), "{separator}: no chip");
        assert!(chips.iter().all(|c| !c.contains(other)), "{separator}: {chips:?}");
        done(&mut s, "select.set", json!({"ids": [duct]}));
        let area = row_text(&s, "carrier/derived.inner_area");
        assert!(!area.contains(other), "{separator}: {area}");
    }
}
