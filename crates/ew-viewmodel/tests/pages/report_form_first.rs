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
    // The kinds stand under the headings a draughtsman knows, the lists first.
    let f = form(&s);
    assert_eq!(
        s.form_option_heading(&f, "kind", "parts_list").as_deref(),
        Some("Lists")
    );
    assert_eq!(
        s.form_option_heading(&f, "kind", "cable_overview_diagrams")
            .as_deref(),
        Some("Terminals and cables")
    );
    assert_eq!(
        s.form_option_heading(&f, "kind", "parts_summary"),
        None,
        "under Lists"
    );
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
fn wizard_reports_divider_and_context_menus() {
    let tmp = Tmp::new("wizard-reports");
    let mut s = tmp.sample_in(Mode::Gui, true, "100");
    // Title block fields… opens cleanly on a section divider page (100) and edits section title.
    assert_eq!(s.current_folio(), Some("100"));
    done(&mut s, "page.title_block", json!({}));
    let tb_form = form(&s);
    assert_eq!(tb_form.action, "page.title_block");
    done(&mut s, "ui.dismiss", json!({}));

    // navigator.open on a section header toggles expand/collapse cleanly without error.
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

    // Pages tree menu on section header offers Project properties….
    let front_row = s
        .shown_rows(ew_viewmodel::navigators::NavKind::Pages)
        .into_iter()
        .find(|r| r.key == "s:front")
        .unwrap();
    let tree_menu = ew_viewmodel::command_bar::pages_tree_menu(&s, &front_row);
    assert!(tree_menu.iter().any(|i| i.id == "props.project"));

    // The sample holds the wire colour and size table the company standard gives it; asked for, for any place, the
    // action makes no second table but goes to the one there is and says where it is.
    done(
        &mut s,
        "report_block.wire_standard",
        json!({ "place": "page", "folio": "955" }),
    );
    assert_eq!(common::toast(&s), "The wire colour and size table is on page 3.");
    assert!(!s.page_labels().iter().any(|l| l == "955"));

    // Report blocks navigator row context menu offers Open, Rename…, Edit columns…, Export list…, Delete, Properties.
    done(&mut s, "navigator.show", json!({ "kind": "blocks" }));
    let blocks_rows = s.shown_rows(ew_viewmodel::navigators::NavKind::Blocks);
    let bk = blocks_rows
        .iter()
        .find(|r| r.role == "report_block")
        .map(|r| r.key.clone())
        .expect("a report_block row in Blocks navigator");
    let nav = s.nav(ew_viewmodel::navigators::NavKind::Blocks).unwrap();
    let node = nav.node_of(&bk).unwrap().1.clone();
    let menu =
        ew_viewmodel::command_bar::navigator_row_menu(&s, ew_viewmodel::navigators::NavKind::Blocks, &node);
    for id in [
        "navigator.rename",
        "report_block.columns",
        "lists.export",
        "navigator.delete",
        "props.focus",
    ] {
        assert!(menu.iter().any(|i| i.id == id), "missing {id} in {menu:?}");
    }
    // Rename opens the row it is chosen on, not the cursor's row.
    let rename = menu.iter().find(|i| i.id == "navigator.rename").expect("Rename");
    done(&mut s, "navigator.rename", rename.params.clone());
    assert_eq!(s.nav_rename().map(|r| r.key.clone()), Some(bk.clone()));

    // Cables navigator row menu offers cable.delete, which deletes the cable and keeps its wires.
    done(&mut s, "navigator.show", json!({ "kind": "cables" }));
    let cables_rows = s.shown_rows(ew_viewmodel::navigators::NavKind::Cables);
    let ck = cables_rows
        .iter()
        .find(|r| r.role == "cable")
        .map(|r| r.key.clone())
        .expect("a cable row in Cables navigator");
    let nav = s.nav(ew_viewmodel::navigators::NavKind::Cables).unwrap();
    let node = nav.node_of(&ck).unwrap().1.clone();
    let menu =
        ew_viewmodel::command_bar::navigator_row_menu(&s, ew_viewmodel::navigators::NavKind::Cables, &node);
    let del = menu
        .iter()
        .find(|i| i.id == "cable.delete")
        .expect("cable.delete in menu");
    assert!(del.enabled, "cable.delete enabled: {:?}", del.reason);
    done(&mut s, "cable.delete", del.params.clone());
}

#[test]
fn report_block_rename_preserves_page_placeholder() {
    let tmp = Tmp::new("report-block-rename");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut s, "navigator.show", json!({ "kind": "blocks" }));
    let partlist_key = s
        .shown_rows(ew_viewmodel::navigators::NavKind::Blocks)
        .into_iter()
        .find(|r| r.role == "report_block" && r.label == "Parts Summary")
        .expect("Parts Summary row in Blocks navigator")
        .key;
    // Opening inline rename seeds the editor with the stored title including `{n}`.
    done(
        &mut s,
        "navigator.row",
        json!({ "kind": "blocks", "key": partlist_key }),
    );
    done(&mut s, "navigator.rename", json!({ "kind": "blocks" }));
    let rename = s.nav_rename().expect("inline rename open");
    assert!(
        rename.text.contains("{n}"),
        "rename editor must keep {{n}}: {:?}",
        rename.text
    );
    let updated = rename.text.replace("Parts Summary", "BOM");
    done(
        &mut s,
        "navigator.rename",
        json!({ "kind": "blocks", "text": updated }),
    );
    // Reopening rename confirms `{n}` survived in the stored title, and the navigator label still strips it.
    done(
        &mut s,
        "navigator.row",
        json!({ "kind": "blocks", "key": partlist_key }),
    );
    done(&mut s, "navigator.rename", json!({ "kind": "blocks" }));
    let after = s.nav_rename().expect("inline rename open after commit");
    assert!(
        after.text.contains("{n}"),
        "stored title kept {{n}}: {:?}",
        after.text
    );
    assert!(after.text.contains("BOM"), "{:?}", after.text);
    let row = s
        .shown_rows(ew_viewmodel::navigators::NavKind::Blocks)
        .into_iter()
        .find(|r| r.key == partlist_key)
        .expect("renamed block row");
    assert_eq!(row.label, "BOM");
}

#[test]
fn wire_standard_cover_table_fits_a4_portrait_cover_drawing_area() {
    let tmp = Tmp::new("wire-std-a4-portrait");
    let dir = tmp.0.join("a4p.ew");
    let mut s = tmp.empty_shell(Mode::Headless);
    done(&mut s, "file.new", json!({ "dir": dir, "template": "builtin" }));
    // Seed a colour profile and an A4 portrait cover form (210 mm × 297 mm) with a top banner box.
    let colour_profile: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../content/profiles/colour/company.dbu-wh-24v.json"
    ))
    .unwrap();
    done(
        &mut s,
        "command.run",
        json!({
            "cmd": "project.settings.set",
            "params": { "member": "colour_profile", "value": colour_profile }
        }),
    );
    let (cover_page_id, cover_folio) = match s
        .page_rows()
        .iter()
        .find(|r| r.kind == ew_viewmodel::ew_api::symbols::schema::PageType::TitlePage)
    {
        Some(r) => (r.id, r.folio.clone()),
        None => {
            done(
                &mut s,
                "command.run",
                json!({
                    "cmd": "page.create",
                    "params": { "number": 2, "kind": "title_page", "title": "Cover" }
                }),
            );
            let r = s.page_rows().iter().find(|r| r.folio == "2").expect("cover page");
            (r.id, r.folio.clone())
        }
    };
    done(
        &mut s,
        "command.run",
        json!({
            "cmd": "form.make_own",
            "params": {
                "page": cover_page_id.to_string(),
                "forks": ["33333333-2222-4333-8444-555555555555"]
            }
        }),
    );
    done(&mut s, "file.save", json!({}));
    let portrait_cover_id = {
        let (session, _) = ew_viewmodel::ew_api::Session::open_read_only(&dir, "0.0.0-test").unwrap();
        session
            .query()
            .pages()
            .iter()
            .find(|(id, _)| id.as_uuid() == cover_page_id)
            .expect("cover page record")
            .1
            .form
            .expect("cover page own form")
            .to_string()
    };
    let portrait_cover_form = json!({
        "kind": "frame",
        "sheet": { "width": 210_000_000, "height": 297_000_000 },
        "grid": {
            "header_band": { "num": 5_000_000, "den": 1 },
            "columns": { "count": 10, "width": { "num": 20_000_000, "den": 1 } },
            "rows": { "count": 14, "height": { "num": 20_000_000, "den": 1 } },
            "ew.frame.show_grid": false
        },
        "cells": [
            {
                "rect": [[5_000_000, 5_000_000], [205_000_000, 45_000_000]],
                "value": "{project.object}",
                "style": "cover.title",
                "align": "centre",
                "overflow": { "shrink_to_fit": { "min_cap_height": 1_200_000 } }
            }
        ]
    });
    done(
        &mut s,
        "command.run",
        json!({
            "cmd": "form.edit",
            "params": {
                "copy": portrait_cover_id,
                "form": portrait_cover_form,
                "forks": []
            }
        }),
    );
    done(&mut s, "report_block.wire_standard", json!({ "place": "cover" }));
    done(&mut s, "file.save", json!({}));
    let (session, _) = ew_viewmodel::ew_api::Session::open_read_only(&dir, "0.0.0-test").unwrap();
    let facts = session.frame_facts(&cover_folio).expect("cover frame facts");
    let da = facts.drawing_area.expect("drawing area");
    let q = session.query();
    let (_, block) = q
        .report_blocks()
        .iter()
        .find(|(_, b)| {
            b.embedded.is_some() && ew_viewmodel::ew_api::output::block_kind(b) == "profile_tables"
        })
        .expect("embedded profile_tables block");
    let embed = block.embedded.as_ref().unwrap();
    let r = embed.rect.0;
    let x0 = r.min().x.0;
    let y0 = r.min().y.0;
    let x1 = r.max().x.0;
    let y1 = r.max().y.0;
    let note_bottom = y1 + (y1 - y0) / ew_viewmodel::ew_api::output::COVER_ROWS;
    assert!(
        x0 >= da[0] && x1 <= da[2],
        "x {x0}..{x1} outside drawing area {:?}",
        da
    );
    assert!(
        y0 >= da[1] && note_bottom <= da[3],
        "y {y0}..{y1} (note to {note_bottom}) outside drawing area {:?}",
        da
    );
    assert!(
        y0 >= 45_000_000,
        "table must clear the cover title cell (y <= 45 mm), got y0={y0}"
    );
}

#[test]
fn report_preview_for_returns_live_pages_for_reports_and_cover() {
    let tmp = Tmp::new("report-preview-for");
    let s = tmp.sample_in(Mode::Headless, false, "101");
    let (rev1, folio1, res1) = s.report_preview_for("parts_list", false);
    assert!(!folio1.is_empty(), "expected folio for parts_list preview");
    let pages1 = res1.as_ref().as_ref().expect("parts_list preview ok");
    assert_eq!(pages1.pages.len(), 1);
    let (rev2, folio2, _) = s.report_preview_for("parts_list", false);
    assert_eq!(rev1, rev2, "repeated call hits cache");
    assert_eq!(folio1, folio2);

    let (_, cover_folio, cover_res) = s.report_preview_for("profile_tables", true);
    assert_eq!(cover_folio, "1");
    assert_eq!(
        cover_res.as_ref().as_ref().expect("cover preview ok").pages.len(),
        1
    );

    let (_, _, err_res) = s.report_preview_for("", false);
    assert!(err_res.is_err());
}

#[test]
fn report_kind_hover_tooltips_exist_in_english_and_dutch() {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            ew_viewmodel::strings::set_locale("en");
        }
    }
    let _restore = Restore;
    let tmp = Tmp::new("report-kind-tips");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut s, "report_block.new", json!({}));
    let dlg = form(&s).clone();
    let kinds: Vec<String> = dlg.fields[0].options.iter().map(|(k, _)| k.clone()).collect();
    assert!(!kinds.is_empty());
    for lang in ["en", "nl"] {
        assert!(ew_viewmodel::strings::set_locale(lang));
        for kind in &kinds {
            let tip = s
                .form_choice_tip(&dlg, "kind", kind)
                .unwrap_or_else(|| panic!("missing {lang} tooltip for report kind {kind}"));
            assert!(!tip.trim().is_empty(), "{lang} empty tooltip for {kind}");
            assert!(
                !tip.contains("gives it rows") && !tip.contains("geeft het rijen"),
                "{lang} {kind} tooltip still says what gives it rows: {tip}"
            );
        }
    }
}

/// A blank project (no colour or size profile) keeps Wire colours and sizes on show; pressed, the toast says there is
/// no profile yet and offers Project properties, where the profiles are set.
#[test]
fn wire_standard_without_a_profile_offers_the_way_to_set_one() {
    let tmp = Tmp::new("wire-std-no-profile");
    let mut s = tmp.empty_shell(Mode::Gui);
    common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    let meta = ew_viewmodel::actions::find("report_block.wire_standard").expect("registered");
    assert_eq!((meta.enabled)(&s), Ok(()));
    assert_eq!(
        common::refused(&mut s, "report_block.wire_standard", json!({})),
        "reason-no-wire-profile"
    );
    let toast = s.toast().cloned().expect("a toast");
    assert_eq!(toast.actions(), ["project_properties"]);
    assert_eq!(toast.label("project_properties"), "Project properties");
    assert_eq!(
        toast.tone(),
        ew_viewmodel::notifications::NoteTone::Warning,
        "a refusal, not a success"
    );
    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "project_properties"}),
    );
}

#[test]
fn wire_standard_offers_the_cover_only_where_there_is_one_and_the_project_holds_one_table() {
    let tmp = Tmp::new("wire-std-dialog-options");
    let dir = tmp.0.join("proj.ew");
    let mut s = tmp.empty_shell(Mode::Gui);
    done(&mut s, "file.new", json!({ "dir": dir, "template": "builtin" }));
    let colour_profile: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../content/profiles/colour/company.dbu-wh-24v.json"
    ))
    .unwrap();
    done(
        &mut s,
        "command.run",
        json!({
            "cmd": "project.settings.set",
            "params": { "member": "colour_profile", "value": colour_profile }
        }),
    );
    // Without any cover page, only "page" is offered and selected by default.
    done(&mut s, "report_block.wire_standard", json!({}));
    let dlg = form(&s);
    let place = dlg
        .fields
        .iter()
        .find(|f| f.name == "place")
        .expect("place field");
    assert_eq!(
        place.options.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
        ["page"]
    );
    assert_eq!(place.value, "page");
    done(&mut s, "ui.dismiss", json!({}));

    // Add a cover page -> now "cover" and "page" are offered, defaulting to "cover".
    done(
        &mut s,
        "command.run",
        json!({
            "cmd": "page.create",
            "params": { "number": 2, "kind": "title_page", "title": "Cover" }
        }),
    );
    done(&mut s, "report_block.wire_standard", json!({}));
    let dlg = form(&s);
    let place = dlg
        .fields
        .iter()
        .find(|f| f.name == "place")
        .expect("place field");
    assert_eq!(
        place.options.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
        ["cover", "page"]
    );
    assert_eq!(place.value, "cover");
    done(&mut s, "ui.dismiss", json!({}));

    // The table on a page of its own at folio 950 -> a single page 950, no 950.1.
    done(
        &mut s,
        "report_block.wire_standard",
        json!({ "place": "page", "folio": "950" }),
    );
    let labels = s.page_labels();
    assert!(labels.iter().any(|l| l == "950"), "{labels:?}");
    assert!(!labels.iter().any(|l| l == "950.1"), "{labels:?}");

    // Asked again, the action opens no dialog for a second table: it goes to page 950 and says so.
    done(&mut s, "page.goto", json!({ "folio": "1" }));
    done(&mut s, "report_block.wire_standard", json!({}));
    assert_eq!(s.current_folio(), Some("950"));
    assert_eq!(
        common::toast(&s),
        "The wire colour and size table is on page 950."
    );
}
