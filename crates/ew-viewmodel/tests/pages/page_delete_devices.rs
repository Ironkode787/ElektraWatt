// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deleting a page: the card names the devices whose every symbol stands on it and offers to delete them with it, off
//! by default.

use crate::common::{Tmp, cursor, describe_line, done, grid_point, own_of, tables};
use ew_viewmodel::navigator::RowKind;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A new project whose page 102 draws two breakers of a part of the person's own, which no other page draws.
fn two_own_devices(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.new_project_in(
        Mode::Gui,
        &[("101", "multi_line", "Power"), ("102", "multi_line", "Control")],
    );
    own_of(&mut s, "EW-GEN-MCB-3", "MY-MCB");
    done(&mut s, "page.goto", json!({"folio": "102"}));
    for at in [(20, 20), (40, 20)] {
        let p = grid_point(&s, at);
        cursor(&mut s, p);
        done(&mut s, "tool.place", json!({}));
        done(&mut s, "place.pick", json!({"part": "MY-MCB"}));
        done(&mut s, "canvas.activate", json!({"alt": true}));
        done(&mut s, "tool.select", json!({}));
    }
    s
}

/// Delete on the row of page `folio` in the Pages list.
fn delete_page(s: &mut ShellModel, folio: &str) {
    done(s, "navigator.show", json!({"kind": "pages"}));
    let rows = s.page_rows();
    let row = s
        .navigator_rows()
        .into_iter()
        .find(|r| matches!(r.kind, RowKind::Page(i) if rows[i].folio == folio))
        .expect("the page's row");
    done(s, "pages.row", json!({"key": row.key}));
    done(s, "navigator.delete", json!({"kind": "pages"}));
}

/// The pages and the devices of the project as it is, saved and read again.
fn held(tmp: &Tmp, s: &mut ShellModel) -> (usize, usize) {
    done(s, "file.save", json!({}));
    let (session, _) =
        ew_api::Session::open_read_only(&tmp.0.join("new.ew"), "test").expect("the saved project");
    let q = session.query();
    (q.pages().iter().count(), q.devices().iter().count())
}

#[test]
fn the_card_names_the_devices_drawn_nowhere_else_and_deletes_them_when_ticked() {
    let tmp = Tmp::new("page-delete-devices");
    let mut s = two_own_devices(&tmp);
    let tags: std::collections::BTreeSet<String> = tables(&s)
        .cps
        .iter()
        .filter_map(|c| c.label.split_once(':').map(|(tag, _)| tag.to_owned()))
        .collect();
    assert_eq!(tags.len(), 2, "{tags:?}");
    let before = held(&tmp, &mut s);
    done(&mut s, "page.goto", json!({"folio": "101"}));

    // Off by default: the page goes, its devices stay.
    delete_page(&mut s, "102");
    let line = describe_line(&s, "  only here").expect("the card names the devices");
    for tag in &tags {
        assert!(line.contains(tag.as_str()), "{line}");
    }
    assert!(line.ends_with("delete off"), "{line}");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(held(&tmp, &mut s), (before.0 - 1, before.1));
    done(&mut s, "edit.undo", json!({}));

    // Ticked: the page and its devices go, and one undo takes both back.
    delete_page(&mut s, "102");
    done(&mut s, "navigator.delete", json!({"delete_devices": true}));
    let line = describe_line(&s, "  only here").expect("the card again");
    assert!(line.ends_with("delete on"), "{line}");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(held(&tmp, &mut s), (before.0 - 1, before.1 - tags.len()));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(held(&tmp, &mut s), before);
    s.shutdown();
}
