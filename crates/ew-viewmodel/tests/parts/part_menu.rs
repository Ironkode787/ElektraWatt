// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part's right-click menu in the list of Parts (doc 07 §5.3): what the toolbar offers for the part, enabled as its
//! buttons are with their reasons, and Show where it is used, the devices of the open project that use it.

use crate::common::{Tmp, cursor, done, grid_point};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

#[test]
fn a_parts_menu_offers_the_toolbar_and_where_it_is_used() {
    let tmp = Tmp::new("part-menu");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Headless, tmp.config().with_libraries(Some(mine)));
    crate::common::make_project(&mut s, &tmp.0.join("p.ew"), &[("101", "multi_line", "Control")]);
    // A starter push button, placed once.
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "tool.place", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-PB-1", "letter": "S"}),
    );
    let p = grid_point(&s, (20, 20));
    cursor(&mut s, p);
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "parts.open", json!({"part": "EW-GEN-PB-1"}));
    let menu = s.part_menu().expect("the open part's menu");
    let ids: Vec<&str> = menu.items.iter().map(|i| i.id).collect();
    assert_eq!(
        ids,
        [
            "parts.new",
            "parts.own",
            "parts.keep",
            "part.replace",
            "part.add_to",
            "parts.remove"
        ]
    );
    for item in menu.items.iter().filter(|i| i.id != "parts.new") {
        // As the toolbar's button: greyed with the button's reason, in its words.
        let button = ew_viewmodel::actions::find(item.id)
            .and_then(|m| m.enabled_now(&s).err())
            .map(|t| ew_viewmodel::strings::render(&t));
        assert_eq!(item.reason, button, "{}", item.label);
        assert_eq!(item.enabled, button.is_none(), "{}", item.label);
    }
    let own = menu
        .items
        .iter()
        .find(|i| i.id == "parts.own")
        .expect("Make my own");
    assert!(own.enabled, "a starter part is made one's own");
    assert_eq!(menu.unused, None);
    assert_eq!(menu.used_by.len(), 1, "the push button placed");
    let show = &menu.used_by[0];
    assert!(show.label.starts_with('-'), "a device's tag: {}", show.label);
    assert_eq!(s.dispatch(show.id, &show.params), Outcome::Done);
    assert!(s.parts_place().is_none(), "the project's window shows the device");
    // A part no device uses (a locknut of the stock the project holds) says so.
    done(&mut s, "parts.open", json!({"part": "EW-GEN-LKN-M20"}));
    let menu = s.part_menu().expect("the open part's menu");
    assert!(menu.used_by.is_empty());
    assert_eq!(menu.unused.as_deref(), Some("No device in this project uses it."));
}

/// `parts.open` with a part that is not there says so, never a parameter's inside name nor "select a device with a
/// part" while one is selected: an ID that does not read as one, which it quotes, and the ID of a record that is no
/// part (a page's here; a device's alias resolves to its ID the same way), which no message shows.
#[test]
fn opening_a_part_by_an_id_that_is_no_parts_says_so() {
    let tmp = Tmp::new("part-open-no-id");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    let failed = |s: &mut ShellModel, part: &str| match s.dispatch("parts.open", &json!({"part": part})) {
        Outcome::Failed { message } => message,
        other => panic!("{other:?}"),
    };
    assert_eq!(failed(&mut s, "id:xyz"), "There is no part with the ID “xyz”");
    let page = crate::common::page_id(&s, "101");
    assert_eq!(
        failed(&mut s, &page),
        "The project and the libraries have no part with that ID"
    );
}
