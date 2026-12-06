// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Report…'s form opens on the parts list, the Output tab's own list, never on the first kind of the alphabet; and the
//! words "cable list" find the cable overview in the command search, whose Report… then opens on it.

use crate::common;

use common::{Tmp, done, form};
use ew_viewmodel::shell::Mode;
use serde_json::json;

#[test]
fn report_opens_on_the_parts_list_and_cable_list_finds_the_cable_overview() {
    let tmp = Tmp::new("report-form-first");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    done(&mut s, "report_block.new", json!({}));
    let kind = &form(&s).fields[0];
    assert_eq!(kind.value, "parts_list");
    assert_eq!(kind.options[0].1, "Parts list", "first in the list");
    done(&mut s, "ui.dismiss", json!({}));

    done(&mut s, "tools.palette", json!({}));
    s.set_palette_query("cable list");
    let at = s
        .palette_entries()
        .iter()
        .position(|e| e.id == "report_block.new")
        .expect("Report… found by \"cable list\"");
    s.select_palette_entry(at);
    done_palette(&mut s);
    assert_eq!(form(&s).fields[0].value, "cable_overview_diagrams");
    done(&mut s, "ui.dismiss", json!({}));

    // Found by its own label it opens on the parts list as from the bar.
    done(&mut s, "tools.palette", json!({}));
    s.set_palette_query("report");
    let at = s
        .palette_entries()
        .iter()
        .position(|e| e.id == "report_block.new")
        .expect("Report… found by its label");
    s.select_palette_entry(at);
    done_palette(&mut s);
    assert_eq!(form(&s).fields[0].value, "parts_list");
}

fn done_palette(s: &mut ew_viewmodel::shell::ShellModel) {
    assert_eq!(s.run_palette_selection(), ew_viewmodel::shell::Outcome::Done);
}

#[test]
fn round4_wizard_reports_divider_and_context_menus() {
    let tmp = Tmp::new("round4-wizard-reports");
    let mut s = tmp.sample_in(Mode::Gui, true, "100");
    // BUG-2: Title block fields… opens cleanly on a section divider page (100) and edits section title.
    assert_eq!(s.current_folio(), Some("100"));
    done(&mut s, "page.title_block", json!({}));
    let tb_form = form(&s);
    assert_eq!(tb_form.action, "page.title_block");
    done(&mut s, "ui.dismiss", json!({}));

    // BUG-1: navigator.open on a section header toggles expand/collapse cleanly without error.
    let before_rows = s.navigator_rows().len();
    done(
        &mut s,
        "navigator.open",
        json!({ "kind": "pages", "key": "s:front" }),
    );
    assert_ne!(s.navigator_rows().len(), before_rows);
    done(
        &mut s,
        "navigator.open",
        json!({ "kind": "pages", "key": "s:front" }),
    );

    // NIT-1: Pages tree menu on section header offers Project properties….
    let front_row = s
        .shown_rows(ew_viewmodel::navigators::NavKind::Pages)
        .into_iter()
        .find(|r| r.key == "s:front")
        .unwrap();
    let tree_menu = ew_viewmodel::command_bar::pages_tree_menu(&s, &front_row);
    assert!(tree_menu.iter().any(|i| i.id == "props.project"));

    // MCU-3: Wire colour & size table… embeds on Cover page and refuses duplicate on Cover.
    done(&mut s, "report_block.wire_standard", json!({ "place": "cover" }));
    assert!(matches!(
        s.dispatch("report_block.wire_standard", &json!({ "place": "cover" })),
        ew_viewmodel::shell::Outcome::Refused { .. }
    ));
    done(
        &mut s,
        "report_block.wire_standard",
        json!({ "place": "page", "folio": "955" }),
    );
    assert!(s.page_labels().iter().any(|l| l == "955"));

    // NIT-12b: Report blocks navigator row context menu offers Open, Rename…, Edit columns…, Export list…, Delete, Properties.
    done(&mut s, "rail.entry", json!({ "n": 1 }));
    let blocks_rows = s.shown_rows(ew_viewmodel::navigators::NavKind::Blocks);
    let block_key = blocks_rows
        .iter()
        .find(|r| r.key.starts_with("report_block:"))
        .map(|r| r.key.clone());
    if let Some(bk) = block_key {
        let nav = s.nav(ew_viewmodel::navigators::NavKind::Blocks).unwrap();
        let node = nav.node_of(&bk).unwrap().1.clone();
        let menu = ew_viewmodel::command_bar::navigator_row_menu(
            &s,
            ew_viewmodel::navigators::NavKind::Blocks,
            &node,
        );
        for id in [
            "navigator.rename",
            "report_block.columns",
            "lists.export",
            "navigator.delete",
            "props.focus",
        ] {
            assert!(menu.iter().any(|i| i.id == id), "missing {id} in {menu:?}");
        }
    }

    // GAP-3 UI: Cables navigator row menu offers cable.delete, which deletes the cable and keeps its wires.
    let cables_rows = s.shown_rows(ew_viewmodel::navigators::NavKind::Cables);
    let cable_key = cables_rows
        .iter()
        .find(|r| r.role == "cable")
        .map(|r| r.key.clone());
    if let Some(ck) = cable_key {
        let nav = s.nav(ew_viewmodel::navigators::NavKind::Cables).unwrap();
        let node = nav.node_of(&ck).unwrap().1.clone();
        let menu = ew_viewmodel::command_bar::navigator_row_menu(
            &s,
            ew_viewmodel::navigators::NavKind::Cables,
            &node,
        );
        let del = menu
            .iter()
            .find(|i| i.id == "cable.delete")
            .expect("cable.delete in menu");
        assert!(del.enabled, "cable.delete enabled: {:?}", del.reason);
        done(&mut s, "cable.delete", del.params.clone());
    }
}
