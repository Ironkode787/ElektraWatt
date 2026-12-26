// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edit frame on a copy of the sample (doc 09 §3.9, the journey's steps 2 to 4): a cell's text and what it shows, a
//! cell split one above the other, a field of the project's own and one of each page made from the cells; the first
//! change makes the starter title block the project's own; Title block fields… then lists the page's field first and
//! writes it in one step. Use the frames of a template… refuses a template's notice that does not read as the command
//! refuses it.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

/// The index of the title block's cell whose printed text starts with `start`.
fn cell(s: &ShellModel, start: &str) -> usize {
    let facts = s.frame_facts().expect("the frame of page 101");
    facts
        .cells
        .iter()
        .find(|c| c.printed.starts_with(start))
        .unwrap_or_else(|| panic!("a cell printing {start}: {:?}", facts.cells))
        .index
}

/// The text page 101 prints in the cell `index`.
fn printed(s: &ShellModel, index: usize) -> String {
    let facts = s.frame_facts().expect("the frame");
    facts
        .cells
        .iter()
        .find(|c| c.index == index)
        .expect("the cell")
        .printed
        .clone()
}

#[test]
fn the_journey_changes_the_title_block_on_the_page_and_its_fields_are_typed_in_title_block_fields() {
    let tmp = Tmp::new("frame-edit-journey");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "frame.edit", json!({}));
    assert_eq!(s.tool().name(), "frame");
    assert!(
        !s.frame_facts().expect("the frame").block_local,
        "the starter's block"
    );

    // J2: "End user: …" becomes "Customer:", showing the customer's name.
    let end_user = cell(&s, "End user");
    done(&mut s, "frame.choose", json!({"cells": [end_user]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "frame/cell.text", "value": "Customer:"}),
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "frame/cell.shows", "value": "party.customer.name"}),
    );
    let facts = s.frame_facts().expect("the frame");
    assert!(
        facts.block_local,
        "the first change makes the block the project's own"
    );
    assert!(
        printed(&s, end_user).starts_with("Customer:"),
        "{}",
        printed(&s, end_user)
    );

    // J3: the empty notice cell split one above the other; the upper half prints a field of the whole project.
    let notice = facts
        .cells
        .iter()
        .find(|c| c.value.as_deref() == Some("{project.notice}"))
        .expect("the notice cell")
        .index;
    done(&mut s, "frame.choose", json!({"cells": [notice]}));
    done(&mut s, "frame.split", json!({"dir": "one_above"}));
    done(&mut s, "frame.choose", json!({"cells": [notice]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "frame/cell.text", "value": "Order:"}),
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "frame/cell.shows", "value": "new_field"}),
    );
    done(
        &mut s,
        "field.new",
        json!({"name": "Order number", "for": "whole_project", "value": "0001"}),
    );
    assert_eq!(printed(&s, notice), "Order: 0001");

    // J4: the lower half prints a field of each page, its value this page's.
    done(&mut s, "frame.choose", json!({"cells": [notice + 1]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "frame/cell.shows", "value": "new_field"}),
    );
    done(
        &mut s,
        "field.new",
        json!({"name": "Customer sheet", "for": "each_page", "value": "C-101"}),
    );
    assert_eq!(printed(&s, notice + 1), "Customer sheet: C-101");
    done(&mut s, "frame.edit", json!({}));
    assert_eq!(s.tool().name(), "select", "Done ends the tool");

    // Title block fields… lists the page's field first and writes it in one step.
    done(&mut s, "page.title_block", json!({}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("the form: {:?}", s.dialog())
    };
    assert_eq!(form.fields[0].name, "page.prop.customer_sheet");
    assert_eq!(form.fields[0].label.as_deref(), Some("Customer sheet"));
    assert_eq!(form.fields[0].value, "C-101");
    let _ = s.dispatch("ui.dismiss", &json!({}));
    let before = s.revision();
    done(
        &mut s,
        "page.title_block",
        json!({"page.prop.customer_sheet": "C-102"}),
    );
    assert_eq!(s.revision(), before.map(|r| r + 1), "one step");
    assert_eq!(printed(&s, notice + 1), "Customer sheet: C-102");
}

/// The journey's step 5: a click on the rulers' row chooses them; How many, First and the rows' count typed in
/// Properties open the Columns and rows card, whose preview lists the cross-references that move; Apply writes them in
/// one step, and page 101 then counts 10 columns from 1 and 6 rows.
#[test]
fn columns_and_rows_are_set_in_properties_and_applied_from_their_card() {
    let tmp = Tmp::new("frame-edit-rulers");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "frame.edit", json!({}));
    done(&mut s, "frame.choose", json!({"rulers": true}));
    done(
        &mut s,
        "props.set",
        json!({"row": "frame/columns.count", "value": "10"}),
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "frame/columns.first", "value": "1"}),
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "frame/rows.count", "value": "6"}),
    );
    assert!(s.property_grid().card().is_some(), "the card waits for Apply");
    let refused = common::failed(
        &mut s,
        "props.set",
        json!({"row": "frame/rows.first", "value": "7"}),
    );
    assert_eq!(refused, "Type a letter, such as A.");
    done(&mut s, "preview.apply", json!({}));
    let facts = s.frame_facts().expect("the frame");
    let columns = facts.columns.clone().expect("columns");
    let rows = facts.rows.clone().expect("rows");
    assert_eq!(
        (
            columns.count,
            columns.first.as_str(),
            rows.count,
            rows.first.as_str()
        ),
        (10, "1", 6, "A")
    );
}

/// The groups of the frame's Properties with the labels of their rows, in display order.
fn frame_groups(s: &ShellModel) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for block in s.properties_layout() {
        match block {
            ew_viewmodel::properties::Block::Topic(t) => out.push((t.title, Vec::new())),
            ew_viewmodel::properties::Block::Rows { rows, .. } => {
                if let Some((_, labels)) = out.last_mut() {
                    labels.extend(
                        rows.iter()
                            .map(|v| ew_viewmodel::properties::row_label(v.section, v.row)),
                    );
                }
            }
            _ => {}
        }
    }
    out
}

/// The rulers' rows stand under Columns, along the top, Rows, along the left and Both, each labelled with its short
/// word; a cell's rows under Cell, the frame's under Frame: no row of the frame waits under Other.
#[test]
fn the_frames_rows_stand_in_the_sections_the_design_draws() {
    let tmp = Tmp::new("frame-edit-sections");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "frame.edit", json!({}));
    let titles = |g: &[(String, Vec<String>)]| g.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&frame_groups(&s)), ["Frame"]);
    done(&mut s, "frame.choose", json!({"rulers": true}));
    let groups = frame_groups(&s);
    assert_eq!(
        titles(&groups),
        ["Columns, along the top", "Rows, along the left", "Both"]
    );
    assert_eq!(groups[0].1, ["How many", "Counted with", "First"]);
    assert_eq!(groups[1].1, ["How many", "Counted with", "First", "Skip I and O"]);
    let end_user = cell(&s, "End user");
    done(&mut s, "frame.choose", json!({"cells": [end_user]}));
    assert_eq!(titles(&frame_groups(&s)), ["Cell"]);
}

/// A double click on a chosen cell opens its text in the free-text editor: Enter writes what was typed, in one step;
/// Esc leaves the cell as it was.
#[test]
fn a_double_click_types_a_cells_text_in_the_free_text_editor() {
    let tmp = Tmp::new("frame-edit-typing");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "frame.edit", json!({}));
    let end_user = cell(&s, "End user");
    done(&mut s, "frame.choose", json!({"cells": [end_user]}));
    done(&mut s, "tool.finish", json!({}));
    assert_eq!(s.tool().state(), "editing");
    let cell_ed = s.frame_cell_editor().expect("the structured cell editor");
    assert!(cell_ed.caption.starts_with("End user"), "{}", cell_ed.caption);
    let _ = s.dispatch("ui.dismiss", &json!({}));
    assert_eq!(s.tool().state(), "cell", "Esc keeps the cell and the tool");
    assert!(printed(&s, end_user).starts_with("End user"));

    done(&mut s, "tool.finish", json!({}));
    done(&mut s, "text.input", json!({"text": "Client:"}));
    let before = s.revision();
    done(&mut s, "tool.finish", json!({}));
    assert_eq!(s.revision(), before.map(|r| r + 1), "one step");
    assert!(
        printed(&s, end_user).starts_with("Client:"),
        "{}",
        printed(&s, end_user)
    );
    assert_eq!(s.tool().state(), "cell");
}

/// The text of the frame's row `key` in the open sheet.
fn frame_row(s: &ShellModel, key: &str) -> String {
    let sheet = s.property_grid().sheet().expect("the frame's sheet");
    let row = sheet
        .sections
        .iter()
        .flat_map(|sec| sec.rows.iter())
        .find(|r| r.key == format!("frame/{key}"))
        .unwrap_or_else(|| panic!("no row {key}"));
    ew_viewmodel::properties::value_text(row)
}

/// The frame's lengths read as every Properties row writes one: the shortest millimetres with the project's
/// decimal separator, never "297.0" with a point in a project that writes a comma.
#[test]
fn the_frames_lengths_read_as_every_length_of_properties() {
    let tmp = Tmp::new("frame-edit-lengths");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "frame.edit", json!({}));
    let paper = frame_row(&s, "frame.paper");
    assert!(paper.ends_with(" mm") && !paper.contains(".0 "), "{paper}");
    done(&mut s, "frame.choose", json!({"rulers": true}));
    let height = frame_row(&s, "both.block_height");
    assert!(
        !height.ends_with(".0") && height.parse::<f64>().is_ok(),
        "{height}"
    );
    s.shutdown();
    let file = tmp.sample_copy().join("project.jsonl");
    let jsonl = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        jsonl.replace(
            "\"decimal_separator\":\"point\"",
            "\"decimal_separator\":\"comma\"",
        ),
    )
    .unwrap();
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "frame.edit", json!({}));
    done(&mut s, "frame.choose", json!({"rulers": true}));
    let height = frame_row(&s, "both.block_height");
    assert!(!height.contains('.'), "{height}");
    s.shutdown();
}

/// Whether every number in `text` has at most two decimals.
fn at_most_two_decimals(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .filter_map(|n| n.split_once('.'))
        .all(|(_, frac)| frac.len() <= 2)
}

/// A cell a split made reads its size to the hundredth of a millimetre, not to the nanometre; the title block's height
/// set to the micrometre reads so too, and its editor left as shown writes nothing.
#[test]
fn a_frames_lengths_show_two_decimals_and_an_untouched_editor_writes_nothing() {
    let tmp = Tmp::new("frame-edit-hundredths");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "frame.edit", json!({}));
    let end_user = cell(&s, "End user");
    done(&mut s, "frame.choose", json!({"cells": [end_user]}));
    done(&mut s, "frame.split", json!({"dir": "side_by_side"}));
    done(&mut s, "frame.split", json!({"dir": "side_by_side"}));
    done(&mut s, "frame.choose", json!({"cells": [end_user]}));
    let facts = s.frame_facts().expect("the frame");
    let width = facts
        .cells
        .iter()
        .find(|c| c.index == end_user)
        .expect("the cell")
        .size
        .0;
    assert_ne!(width % 10_000, 0, "the split leaves more than two decimals");
    let size = frame_row(&s, "cell.size_mm");
    assert!(at_most_two_decimals(&size), "{size}");

    // The block made lower by 0.483333 mm, a height to the micrometre (a higher block would cover drawing).
    done(&mut s, "frame.choose", json!({"rulers": true}));
    let height: f64 = frame_row(&s, "both.block_height").parse().expect("a number");
    let lower = height - 0.483_333;
    done(
        &mut s,
        "props.set",
        json!({"row": "frame/both.block_height", "value": format!("{lower:.6}")}),
    );
    done(&mut s, "preview.apply", json!({}));
    let shown = format!("{lower:.2}");
    assert_eq!(frame_row(&s, "both.block_height"), shown);
    let before = s.revision();
    done(&mut s, "props.edit", json!({"row": "frame/both.block_height"}));
    done(&mut s, "props.commit", json!({}));
    assert!(s.property_grid().card().is_none(), "no card opens");
    assert_eq!(s.revision(), before, "nothing written");
    assert_eq!(frame_row(&s, "both.block_height"), shown);
}

/// Use the frames of a template… from a template whose company notice does not read (a number): the refusal of
/// `frames.adopt` at its Notice, in the window's language, as the engine words it; nothing is adopted without it.
#[test]
fn a_templates_notice_that_does_not_read_is_refused_as_the_command_refuses_it() {
    let tmp = Tmp::new("frame-adopt-notice");
    let template = tmp.join("template.ew");
    common::copy_dir(std::path::Path::new(common::SAMPLE), &template);
    let file = template.join("project.jsonl");
    let jsonl = std::fs::read_to_string(&file).unwrap();
    let head = "{\"$k\":\"project\",";
    assert!(jsonl.starts_with(head), "the project record first");
    std::fs::write(
        &file,
        jsonl.replacen(head, "{\"$k\":\"project\",\"ew.company\":{\"notice\":42},", 1),
    )
    .unwrap();
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    let rev = s.revision();
    let adopt = json!({"template": template.to_string_lossy()});
    let refused = |s: &mut ShellModel| match s.dispatch("frame.adopt", &adopt) {
        Outcome::Failed { message } => message,
        other => panic!("refused: {other:?}"),
    };
    let en = refused(&mut s);
    assert!(strings::set_locale("nl"));
    let nl = refused(&mut s);
    assert!(strings::set_locale("en"));
    assert!(
        en.starts_with("Use the frames of a company standard: Notice: the whole number “42” stands where"),
        "{en}"
    );
    assert!(
        nl.starts_with(
            "De kaders van een bedrijfsstandaard gebruiken: Mededeling: het gehele getal “42” staat waar"
        ),
        "{nl}"
    );
    assert_eq!(s.revision(), rev, "nothing is adopted");
    s.shutdown();
}

/// A template that does not open is named by its file's name and says why as opening a project says it, in the
/// window's language: a damaged project record by its file and line; no folder, no `Debug` text.
#[test]
fn a_template_that_does_not_open_says_why_as_an_open_does() {
    let tmp = Tmp::new("frame-adopt-damaged");
    let template = tmp.join("standard.ew");
    common::copy_dir(std::path::Path::new(common::SAMPLE), &template);
    let file = template.join("project.jsonl");
    let jsonl = std::fs::read_to_string(&file).unwrap();
    let head = "{\"$k\":\"project\",";
    assert!(jsonl.starts_with(head), "the project record first");
    // The project record's line no longer reads as JSON.
    std::fs::write(&file, jsonl.replacen(head, "{\"$k\":\"project\",,", 1)).unwrap();
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    let adopt = json!({"template": template.to_string_lossy()});
    let failed = |s: &mut ShellModel| match s.dispatch("frame.adopt", &adopt) {
        Outcome::Failed { message } => message,
        other => panic!("failed: {other:?}"),
    };
    let en = failed(&mut s);
    assert!(strings::set_locale("nl"));
    let nl = failed(&mut s);
    assert!(strings::set_locale("en"));
    assert_eq!(
        en,
        "The company standard standard.ew cannot be read: project.jsonl, line 1, is damaged."
    );
    assert_eq!(
        nl,
        "De bedrijfsstandaard standard.ew kan niet worden gelezen: project.jsonl, regel 1, is beschadigd."
    );
    s.shutdown();
}

/// Undo to here or a page change while Edit frame has cells chosen drops the cell choice so Join or Clear neither
/// stops the program on a gone cell index nor acts on a neighbour cell.
#[test]
fn undo_to_here_and_page_change_drop_the_frame_cell_choice() {
    let tmp = Tmp::new("frame-edit-stale-cells");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "page.new", json!({"folio": "150"}));
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "history.show", json!({"on": true}));
    done(&mut s, "frame.edit", json!({}));
    let last = s
        .frame_facts()
        .expect("frame")
        .cells
        .iter()
        .map(|c| c.index)
        .max()
        .expect("cells");
    // Way 1: split the last cell (making index `last + 1`), choose both halves, then Undo to here before the split.
    done(&mut s, "frame.choose", json!({"cells": [last]}));
    done(&mut s, "frame.split", json!({"dir": "side_by_side"}));
    done(&mut s, "frame.choose", json!({"cells": [last, last + 1]}));
    // Undo to entry 1 (before the split): index `last + 1` no longer exists.
    done(&mut s, "history.undo_to", json!({"entry": 1}));
    assert_eq!(
        common::refused(&mut s, "frame.join", json!({})),
        "reason-frame-join-two"
    );
    assert_eq!(s.tool().state(), "idle", "cell choice was dropped by undo_to");

    // Way 2: split the last cell again, choose both halves, switch to another page, and try Join.
    done(&mut s, "frame.choose", json!({"cells": [last]}));
    done(&mut s, "frame.split", json!({"dir": "side_by_side"}));
    done(&mut s, "frame.choose", json!({"cells": [last, last + 1]}));
    done(&mut s, "page.goto", json!({"folio": "150"}));
    assert_eq!(
        common::refused(&mut s, "frame.join", json!({})),
        "reason-frame-join-two"
    );
    assert_eq!(
        s.tool().state(),
        "idle",
        "cell choice was dropped by page change"
    );
    s.shutdown();
}
