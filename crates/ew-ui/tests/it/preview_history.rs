// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the window: Renumber devices… opens its dialog, OK opens the `bulk` card in the Preview tab with the tag changes
//! of two breakers set out of order and Apply commits it; the property grid's card is a one-line chip while the tab
//! shows it; the history panel lists the steps with Undo to here and Show changes; each followed by the accessible-name
//! walker.

use crate::support;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::Dialog;
use serde_json::json;
use support::{Scripted, Tmp, dispatch, harness, settle};

/// Whether a node shows `text` as its name or (a label) as its value.
fn has_text(h: &Harness<'_, App>, text: &str) -> bool {
    h.root().children_recursive().any(|n| {
        let n = n.accesskit_node();
        n.label().as_deref() == Some(text) || n.value().as_deref() == Some(text)
    })
}

fn group_named(h: &Harness<'_, App>, name: &str) -> bool {
    h.get_all_by_role(egui::Role::Group)
        .any(|n| n.accesskit_node().label().as_deref() == Some(name))
}

/// The page-based numbering with the breakers -101F1 and -103F1 counted 9: the sample's tags are numbered as that
/// scheme numbers them, so Renumber devices… that closes the gaps has these two to give back their 1.
fn two_breakers_out_of_order(h: &mut Harness<'_, App>) {
    support::page_based_numbering(h);
    dispatch(
        h,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device",
            "targets": [{"ref": "tag:-101F1"}, {"ref": "tag:-103F1"}], "path": "tag.counter", "value": 9}}),
    );
    settle(h);
}

/// The name of the Preview tab's list header that starts with `lead` ("Cross-references ("): its count is what the change gives.
fn list_header(h: &Harness<'_, App>, lead: &str) -> String {
    h.query_all_by_label_contains(lead)
        .filter_map(|n| n.accesskit_node().label())
        .find(|l| l.starts_with(lead))
        .unwrap_or_else(|| panic!("the list {lead}…"))
}

/// The Preview tab's Apply (the Pages pane's strip has one too).
fn preview_apply<'h>(h: &'h Harness<'_, App>) -> egui_kittest::Node<'h> {
    let pane = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Preview"))
        .expect("the Preview tab")
        .rect();
    h.get_all_by_label("Apply")
        .find(|n| pane.contains_rect(n.rect()))
        .expect("the Preview tab's Apply")
}

#[test]
fn renumber_devices_through_the_dialog_and_the_preview_tab() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    two_breakers_out_of_order(&mut h);
    dispatch(&mut h, "devices.renumber", json!({}));
    settle(&mut h);
    // The dialog's title (the command bar's Arrange group shows a button of that name too).
    assert!(
        support::off_chrome(&h, "Renumber devices").is_some(),
        "the dialog's title"
    );
    h.state_mut().shell_mut().set_form_field("include_frozen", "true");
    h.state_mut()
        .shell_mut()
        .set_form_field("only_nonconforming", "false");
    settle(&mut h);
    support::off_chrome(&h, "Renumber")
        .expect("the dialog's Renumber")
        .click();
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none());
    assert!(group_named(&h, "Preview"), "the Preview tab");
    assert!(has_text(&h, "Preview: Renumber · as of rev 2"), "the header");
    // The two breakers, the push buttons of 102, which the sample's script placed the lower one first, and the cables
    // -101W1 and -103W1 with the earth studs -101W2 and -103W2, each stud placed later than its page's cable but first in
    // position order (column first): -102S2 stands above -102S1, so closing the gaps swaps each pair. Three pages.
    assert!(has_text(&h, "8 items · 8 tags · 3 pages"));
    assert!(
        has_text(&h, "-101F9 → -101F1"),
        "the first tag change, virtualised rows"
    );
    assert!(h.query_by_label("Tags (8)").is_some());
    let before = h.state().shell().can_undo();
    preview_apply(&h).click();
    settle(&mut h);
    assert!(h.state().shell().property_grid().card().is_none());
    assert!(h.state().shell().can_undo() || before);
    // The tab the card opened closes with it; no empty tab takes the canvas's height.
    assert!(!h.state().shell().preview_shown());
    assert!(!group_named(&h, "Preview"), "the Preview tab closed");
    assert!(!has_text(&h, "No preview is open"));
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_grids_card_is_a_chip_while_the_tab_shows_it() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    dispatch(
        &mut h,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    dispatch(&mut h, "props.show", json!({"on": true}));
    dispatch(
        &mut h,
        "props.set",
        json!({"row": "device/tag.counter", "value": "9"}),
    );
    settle(&mut h);
    assert!(group_named(&h, "Preview"));
    let chip = h
        .root()
        .children_recursive()
        .filter_map(|n| n.accesskit_node().value())
        .find(|l| l.starts_with("Preview open: "));
    assert!(chip.is_some(), "the chip");
    assert!(h.query_by_label("Show").is_some(), "the chip's Show");
    // Cancel from the chip's own button: the first Cancel is the chip's or the tab's, either ends the card.
    h.get_all_by_label("Cancel").next().unwrap().click();
    settle(&mut h);
    assert!(h.state().shell().property_grid().card().is_none());
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_history_panel_lists_the_steps_with_undo_to_here_and_show_changes() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    for text in ["one", "two"] {
        support::set_function_text(&mut h, text);
    }
    dispatch(&mut h, "history.show", json!({}));
    settle(&mut h);
    assert!(group_named(&h, "History"), "the panel");
    assert!(has_text(&h, "2 steps · cursor at 2"));
    assert_eq!(h.get_all_by_label("Undo to here").count(), 2);
    // Show changes of the newest entry (the first row): a window with the record.
    h.get_all_by_label("Show changes").next().unwrap().click();
    settle(&mut h);
    assert!(h.query_by_label("Changes of step 2").is_some());
    assert!(has_text(&h, "Changed device -101F1 (function text)"));
    h.get_by_label("Close").click();
    settle(&mut h);
    assert!(h.state().shell().history_pane().changes().is_none());
    // Undo to here on the oldest entry (the last row): one step undone.
    h.get_all_by_label("Undo to here").last().unwrap().click();
    settle(&mut h);
    assert_eq!(h.state().shell().history_pane().view().unwrap().cursor, 1);
    assert!(has_text(&h, "2 steps · cursor at 1"));
    assert!(!matches!(
        h.state().shell().dialog(),
        Some(Dialog::ConfirmPurge { .. })
    ));
    h.state_mut().shell_mut().shutdown();
}

/// The History header starts `space.4` inside the pane, as the Messages header does.
/// With one step the History dock is as high as its one row needs, at 1920 × 1080 and at 2560 × 1440,
/// and the row reads in words: the field it set and its origin, not `fields.set` and `script ui-script`.
#[test]
fn a_short_history_is_a_short_dock_in_words_with_its_header_inset() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    support::set_function_text(&mut h, "one");
    dispatch(&mut h, "history.show", json!({}));
    settle(&mut h);
    let t = ew_ui::theme::current(&h.ctx);
    let pane = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("History"))
        .expect("the History panel")
        .rect();
    let header = h.get_by_label("1 step · cursor at 1").rect();
    assert!(
        (header.left() - pane.left() - t.space_4).abs() < 0.5,
        "the header at {header:?} in {pane:?}"
    );
    for size in [egui::vec2(1920.0, 1080.0), egui::vec2(2560.0, 1440.0)] {
        h.set_size(size);
        settle(&mut h);
        settle(&mut h);
        let t = ew_ui::theme::current(&h.ctx);
        let pane = h
            .get_all_by_role(egui::Role::Group)
            .find(|n| n.accesskit_node().label().as_deref() == Some("History"))
            .expect("the History panel")
            .rect();
        let row = h
            .get_all_by_role(egui::Role::Group)
            .find(|n| {
                n.accesskit_node().label().as_deref() == Some("1  Set Function text  (from ui-script)  101")
            })
            .unwrap_or_else(|| {
                let names: Vec<String> = h
                    .get_all_by_role(egui::Role::Group)
                    .filter_map(|n| n.accesskit_node().label())
                    .collect();
                panic!("{size:?}: the step's row in words among {names:?}")
            })
            .rect();
        assert!(
            pane.expand(0.5).contains_rect(row),
            "{size:?}: {row:?} in {pane:?}"
        );
        // The row ends the list: below it at most the dock's gutter, not an empty half dock.
        assert!(
            pane.bottom() - row.bottom() <= t.space_4 + 1.0,
            "{size:?}: {row:?} ends {pane:?}"
        );
    }
    h.state_mut().shell_mut().shutdown();
}

/// At 1920 × 1080 the renumber card's first tag change is on show in the Preview tab without a click: Tags is the
/// list that carries the change, first and open, below Apply and Cancel.
#[test]
fn the_first_tag_change_is_on_show() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    two_breakers_out_of_order(&mut h);
    dispatch(&mut h, "devices.renumber", json!({}));
    settle(&mut h);
    h.state_mut().shell_mut().set_form_field("include_frozen", "true");
    h.state_mut()
        .shell_mut()
        .set_form_field("only_nonconforming", "false");
    settle(&mut h);
    support::off_chrome(&h, "Renumber")
        .expect("the dialog's Renumber")
        .click();
    settle(&mut h);
    settle(&mut h);
    let pane = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Preview"))
        .expect("the Preview tab")
        .rect();
    let first = h.get_by_label("-101F9 → -101F1").rect();
    assert!(
        pane.expand(1.0).contains_rect(first) && first.bottom() <= 1080.0,
        "the first tag change {first:?} inside the tab {pane:?}"
    );
    let apply = preview_apply(&h).rect();
    assert!(apply.bottom() <= first.top(), "Apply {apply:?} above the lists");
    assert!(h.query_by_label("Tags (8)").is_some());
    h.state_mut().shell_mut().shutdown();
}

/// A lamp moved to another page takes that page's number in its tag, and the Move to page card says so where it is
/// read: the Tags list is open with the old and the new tag ("-102E1 → -103E1"), though the card's notices come
/// first (the list was a closed header under them).
#[test]
fn a_move_to_page_shows_the_tag_that_changes_without_a_click() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-102E1"]}));
    let shell = h.state().shell();
    let dev = shell.selection().items[0].0;
    let rep = shell
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.device == Some(dev))
        .expect("the lamp is drawn here")
        .id
        .to_string();
    dispatch(&mut h, "select.set", json!({ "ids": [rep] }));
    dispatch(&mut h, "edit.move_to_page", json!({"page": "103"}));
    settle(&mut h);
    assert!(group_named(&h, "Preview"), "the Preview tab");
    assert!(
        h.query_by_label("Tags (1)").is_some(),
        "the Tags list has the lamp's tag"
    );
    let change = h.root().children_recursive().any(|n| {
        let n = n.accesskit_node();
        let text = n.label().or_else(|| n.value());
        text.is_some_and(|t| t.starts_with("-102E1 → -103E"))
    });
    assert!(change, "the old and the new tag on show without opening the list");
    h.state_mut().shell_mut().shutdown();
}

/// Move to page… started without its page (a right-click) asks for it in the palette's form, and the form's foot has
/// Back and Show preview: a click on Show preview opens the card as Enter does, so the mouse finishes what it began.
#[test]
fn the_palette_form_s_show_preview_opens_the_card_as_enter_does() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-102E1"]}));
    let shell = h.state().shell();
    let dev = shell.selection().items[0].0;
    let rep = shell
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.device == Some(dev))
        .expect("the lamp is drawn here")
        .id
        .to_string();
    dispatch(&mut h, "select.set", json!({ "ids": [rep] }));
    dispatch(&mut h, "edit.move_to_page", json!({}));
    settle(&mut h);
    assert!(
        h.state().shell().palette().is_some_and(|p| p.form.is_some()),
        "the form asks for the page"
    );
    let primary = h.get_by_label("Show preview").rect();
    assert!(
        h.query_all_by_label("Back")
            .any(|n| n.rect().y_range().contains(primary.center().y)),
        "the form's Back beside Show preview"
    );
    h.get_by_label("Show preview").click();
    settle(&mut h);
    settle(&mut h);
    assert!(h.state().shell().palette().is_none(), "the form is done");
    assert!(group_named(&h, "Preview"), "the Preview tab");
    assert!(h.query_by_label("Tags (1)").is_some(), "the card of the move");
    h.state_mut().shell_mut().shutdown();
}

/// An undone entry offers Redo to here (`history.undo_to` redoes up to it), not Undo to here; the applied
/// entries keep Undo to here. Its row is named `…, undone`.
#[test]
fn an_undone_entry_offers_redo_to_here() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    for text in ["one", "two", "three"] {
        support::set_function_text(&mut h, text);
    }
    dispatch(&mut h, "history.show", json!({}));
    settle(&mut h);
    assert_eq!(h.get_all_by_label("Undo to here").count(), 3);
    assert_eq!(h.query_all_by_label("Redo to here").count(), 0);
    dispatch(&mut h, "history.undo_to", json!({"entry": 1}));
    settle(&mut h);
    assert!(has_text(&h, "3 steps · cursor at 1"));
    // Entries 3 and 2 are undone (the first two rows), entry 1 is applied.
    assert_eq!(h.get_all_by_label("Redo to here").count(), 2);
    assert_eq!(h.get_all_by_label("Undo to here").count(), 1);
    let undone = h
        .get_all_by_role(egui::Role::Group)
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| l.ends_with(", undone"))
        .count();
    assert_eq!(undone, 2, "the undone rows are named so");
    // Redo to here on entry 3 (the first row) redoes both.
    h.get_all_by_label("Redo to here").next().unwrap().click();
    settle(&mut h);
    assert_eq!(h.state().shell().history_pane().view().unwrap().cursor, 3);
    assert_eq!(h.query_all_by_label("Redo to here").count(), 0);
    h.state_mut().shell_mut().shutdown();
}

/// In Dutch the changed record's line reads in Dutch, its change word, its kind and its field: in
/// Show changes and on the Preview tab's card; the Properties header of two devices reads "2 apparaten"; the Preview
/// tab's title has the action in a sentence after its colon.
#[test]
fn a_changed_records_line_reads_in_dutch() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    dispatch(&mut h, "view.language", json!({ "value": "nl" }));
    support::set_function_text(&mut h, "een");
    dispatch(&mut h, "history.show", json!({}));
    settle(&mut h);
    h.get_all_by_label("Wijzigingen tonen").next().unwrap().click();
    settle(&mut h);
    assert!(has_text(&h, "Gewijzigd apparaat -101F1 (functietekst)"));
    h.get_by_label("Sluiten").click();
    settle(&mut h);
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    dispatch(
        &mut h,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    dispatch(&mut h, "props.show", json!({"on": true}));
    dispatch(
        &mut h,
        "props.set",
        json!({"row": "device/tag.counter", "value": "9"}),
    );
    settle(&mut h);
    // The tag's member by its Properties label ("Kenmerknummering"), and the header of the two devices.
    assert!(has_text(&h, "Gewijzigd apparaat -101F1 (kenmerknummering)"));
    assert!(has_text(&h, "2 apparaten"));
    // The action after the Preview's colon in a sentence, and the revision in words.
    assert!(has_text(&h, "Voorbeeld: eigenschap instellen"));
    assert!(has_text(
        &h,
        "Voorbeeld: eigenschap instellen · stand van revisie 1"
    ));
    h.state_mut().shell_mut().shutdown();
}

/// At 1920 × 1080 the renumber of 201 to 202 previews its Pages list as "201 → 202"; a click on a list's
/// header opens it in place, so the headers below stay where they were (R1's second click hit the header the grown dock
/// had moved under it), and a second click closes it again.
#[test]
fn the_preview_lists_open_in_place_and_name_the_new_folio() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    // Section 2 from 202: its one page, 201, one up, with its tags and the cross-references that print its folio.
    dispatch(&mut h, "pages.renumber", json!({"section": "2", "start": 202}));
    settle(&mut h);
    settle(&mut h);
    let header = |h: &Harness<'_, App>, name: &str| h.get_by_label(name).rect();
    // The Tags list opens first and takes the tab's height (the page's ten page-based tags): closed, the lists below
    // it come into view.
    let tags = list_header(&h, "Tags (");
    h.get_by_label(&tags).click();
    settle(&mut h);
    settle(&mut h);
    // The cross-reference texts of the renumbered page, as many as it prints.
    let xrefs_list = list_header(&h, "Cross-references (");
    let (pages, xrefs) = (header(&h, "Pages (1)"), header(&h, &xrefs_list));
    h.get_by_label("Pages (1)").click();
    settle(&mut h);
    settle(&mut h);
    assert!(h.query_by_label("201 → 202").is_some(), "the page by both folios");
    assert_eq!(header(&h, "Pages (1)"), pages, "Pages stays");
    assert_eq!(header(&h, &xrefs_list), xrefs, "Xrefs stays");
    h.get_by_label("Pages (1)").click();
    settle(&mut h);
    settle(&mut h);
    assert!(h.query_by_label("201 → 202").is_none(), "Pages closes again");
    assert_eq!(header(&h, &xrefs_list), xrefs, "Xrefs stays when Pages closes");
    h.get_by_label(&xrefs_list).click();
    settle(&mut h);
    settle(&mut h);
    assert_eq!(header(&h, &xrefs_list), xrefs, "Xrefs stays when it opens");
    h.state_mut().shell_mut().shutdown();
}

/// Doc 16a §6.23: while the Preview tab's lists are scrolled, a 1-px `color.border.subtle`
/// edge parts the rows passing under the fixed summary line from it; at rest the lists have none.
#[test]
fn the_scrolled_preview_lists_have_an_edge_under_the_summary_line() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    // Section 1 from 102: its five pages each one up, and with them every page-based tag of theirs, the first list,
    // open, longer than the tab.
    dispatch(&mut h, "pages.renumber", json!({"section": "1", "start": 102}));
    settle(&mut h);
    settle(&mut h);
    let tags = list_header(&h, "Tags (");
    let summary = h.state().shell().preview_summary().expect("the summary line");
    let line = h
        .root()
        .children_recursive()
        .find(|n| n.accesskit_node().value().as_deref() == Some(summary.as_str()))
        .expect("the summary line's node")
        .rect();
    let t = ew_ui::theme::current(&h.ctx);
    let subtle = t.border_subtle.color32();
    // The horizontal `border.subtle` lines in the summary line's column, between it and the first list.
    let edges = |h: &Harness<'_, App>| {
        let lines: Vec<[egui::Pos2; 2]> = support::shapes(h)
            .into_iter()
            .filter_map(|(s, _)| match s {
                egui::Shape::LineSegment { points, stroke }
                    if stroke.color == subtle && points[0].y == points[1].y =>
                {
                    Some(points)
                }
                _ => None,
            })
            .collect();
        lines
            .into_iter()
            .filter(|p| {
                p[0].y > line.bottom()
                    && p[0].y < line.bottom() + 2.0 * t.space_2 + t.border_width
                    && p[0].x.min(p[1].x) <= line.left()
            })
            .count()
    };
    assert_eq!(edges(&h), 0, "at rest: no edge");
    h.hover_at(h.get_by_label(&tags).rect().center());
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::Vec2::new(0.0, -120.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    settle(&mut h);
    settle(&mut h);
    assert_eq!(edges(&h), 1, "scrolled: the edge under the summary line");
    h.state_mut().shell_mut().shutdown();
}

/// Move layout's Details say what moves: the line of the devices names whole tags, as many as its row has room for,
/// and how many more, never half a tag; a click shows every one of them and a second shortens it again. The Details
/// have no count of their own, and the Changes count the status bar's waiting changes.
#[test]
fn the_moved_devices_line_names_whole_tags_and_opens_to_every_one() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    dispatch(&mut h, "structure.show", json!({}));
    settle(&mut h);
    let space = h
        .state()
        .shell()
        .nav(NavKind::Structure)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.role == NavRole::LayoutSpace)
                .and_then(|n| n.records.first().copied())
        })
        .map(|u| u.to_string())
        .expect("a layout space in the sample");
    dispatch(
        &mut h,
        "structure.new",
        json!({"kind": "location", "designation": "+CAB2"}),
    );
    dispatch(
        &mut h,
        "structure.move_layout",
        json!({"space": space, "location": "+CAB2"}),
    );
    settle(&mut h);
    settle(&mut h);
    let devices = h
        .state()
        .shell()
        .preview_pane()
        .notices()
        .iter()
        .find(|n| n.words() == "Devices moved")
        .expect("the devices the move takes along")
        .clone();
    let row = |h: &Harness<'_, App>| {
        h.root()
            .children_recursive()
            .filter_map(|n| n.accesskit_node().label())
            .find(|l| l.starts_with("Devices moved: "))
            .expect("the devices' row")
    };
    let shown = row(&h);
    let (named, more) = shown["Devices moved: ".len()..]
        .rsplit_once(" and ")
        .unwrap_or_else(|| panic!("more than the row has room for: {shown}"));
    let named: Vec<&str> = named.split(", ").collect();
    let more: usize = more
        .strip_suffix(" more")
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("how many more: {shown}"));
    assert_eq!(
        named,
        devices.items[..named.len()],
        "whole tags, in order: {shown}"
    );
    assert_eq!(named.len() + more, devices.items.len(), "{shown}");
    h.get_by_label(&shown).click();
    settle(&mut h);
    settle(&mut h);
    assert_eq!(row(&h), devices.text(), "every tag once opened");
    h.get_by_label(&devices.text()).click();
    settle(&mut h);
    settle(&mut h);
    assert_eq!(row(&h), shown, "shortened again");
    assert!(
        h.query_by_label_contains("Details (").is_none(),
        "no count of their own"
    );
    let changes = h
        .state()
        .shell()
        .property_grid()
        .card()
        .expect("the card")
        .changes;
    assert!(
        h.query_by_label(&format!("Changes ({changes})")).is_some(),
        "the Changes count the waiting changes"
    );
    h.state_mut().shell_mut().shutdown();
}
