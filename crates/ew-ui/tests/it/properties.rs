// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The property grid in the window without rendering (acceptance checks PG5, PG9 and the window half
//! of PG11): a wire chosen through `select.set`, its chips, its colour through the editor, undo; the property-grid
//! entry from the keyboard alone (override the description of folio 101, see the finding, reset, undo), the exact
//! counts of the window host, and the accessible-name walker after every step.

use crate::support;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::properties::{Provenance, RowValue, find_row};
use ew_viewmodel::shell::{Focus, Outcome};
use serde_json::json;
use support::{Tmp, dispatch, settle};

/// The device `tag` lettered K: EW-RDS-003 warns of K for a breaker or a contactor (the sample letters its contactor Q
/// for that), the warning the tests of the header's chips read (the sample is clean but for infos on its tubes and its
/// enclosure).
fn lettered_k(h: &mut Harness<'_, App>, tag: &str) {
    dispatch(
        h,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": format!("tag:{tag}")}],
            "path": "tag.letter", "value": "K"}}),
    );
    settle(h);
}

fn press(h: &mut Harness<'_, App>, key: Key) {
    h.key_press(key);
    settle(h);
}

/// The value text and the provenance chip's text of row `key` of the grid's sheet.
fn row(h: &Harness<'_, App>, key: &str) -> (String, String) {
    let sheet = h.state().shell().property_grid().sheet().expect("a sheet");
    let (_, r) = find_row(sheet, key).unwrap_or_else(|| panic!("no row {key}"));
    let text = match &r.value {
        RowValue::One { text, .. } => text.clone(),
        other => format!("{other:?}"),
    };
    (text, ew_viewmodel::properties::chip_text(&r.provenance))
}

/// Moves the grid's row cursor with the arrow keys until it is on `key` (bounded).
fn row_to(h: &mut Harness<'_, App>, key: &str) {
    press(h, Key::Home);
    for _ in 0..200 {
        if h.state().shell().properties_row().as_deref() == Some(key) {
            return;
        }
        press(h, Key::ArrowDown);
    }
    panic!("the row cursor did not reach {key}");
}

/// Types `text` into the grid's open field (select all first).
fn type_into_field(h: &mut Harness<'_, App>, label: &str, text: &str) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    settle(h);
    let field = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("the field {label}"));
    field.type_text(text);
    settle(h);
}

/// A wire's Wire marker check box has a visible effect. A click on it commits
/// the tick as one undo step (that the ticked wire then prints its marker, whatever it states itself, is
/// `a_ticked_wire_always_prints_a_marker` of `ew-api`).
#[test]
fn a_click_on_the_wire_marker_check_box_ticks_the_wire() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    let w = support::wire_between(&h, "-102F1:2", "-X1021:1/a");
    dispatch(&mut h, "select.set", json!({"ids": [w]}));
    dispatch(&mut h, "props.show", json!({"on": true}));
    settle(&mut h);
    let key = "connection/overrides.show_marker";
    let ticked = |h: &Harness<'_, App>| {
        let sheet = h.state().shell().property_grid().sheet().expect("a sheet");
        let (_, r) = find_row(sheet, key).unwrap_or_else(|| panic!("no row {key}"));
        matches!(&r.value, RowValue::One { json, .. } if json == &json!(true))
    };
    assert!(!ticked(&h));
    let rev = h.state().shell().revision();
    let marker = |h: &Harness<'_, App>| {
        h.get_all_by_role(egui::Role::CheckBox)
            .filter(|n| {
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.contains("Wire annotation"))
            })
            .count()
    };
    assert_eq!(marker(&h), 1, "one Wire marker check box");
    // The wire's sheet runs on into its potential's definition: the box is brought into view first.
    for scroll in [true, false] {
        let node = h
            .get_all_by_role(egui::Role::CheckBox)
            .find(|n| {
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.contains("Wire annotation"))
            })
            .expect("the Wire marker check box");
        if scroll {
            node.scroll_to_me();
        } else {
            node.click();
        }
        settle(&mut h);
    }
    assert!(ticked(&h));
    assert_eq!(h.state().shell().revision(), rev.map(|r| r + 1));
    dispatch(&mut h, "edit.undo", json!({}));
    settle(&mut h);
    assert!(!ticked(&h));
    h.state_mut().shell_mut().shutdown();
}

/// The wire 102.1 of the sample's 24 V circuit (from the breaker -102F1 to the strip -X1021) chosen through `select.set`, its derived chips, its colour through the
/// editor, and undo.
#[test]
fn a_wires_colour_through_the_editor_and_undo() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    // The wire through `select.set` (the canvas picks by geometry, and the centre of a wire's
    // rectangle need not lie on the wire).
    let w = support::wire_between(&h, "-102F1:2", "-X1021:1/a");
    dispatch(&mut h, "select.set", json!({"ids": [w]}));
    settle(&mut h);
    let selected: Vec<String> = h
        .state()
        .shell()
        .selection()
        .items
        .iter()
        .map(|e| e.0.to_string())
        .collect();
    assert_eq!(selected, [w]);
    // The colour's chip of PG2 (its cross-section's: `ew-viewmodel`'s `a_wire_override_and_its_reset`).
    assert_eq!(
        row(&h, "connection/derived.colour"),
        (
            "DBU".to_owned(),
            "computed · potential 24V/102F1:2 · colour profile “DBU/WH 24 V”".to_owned()
        )
    );
    // The row's group names it with its value and chip.
    assert!(
        h.get_all_by_role(egui::Role::Group)
            .any(|n| n.accesskit_node().label().as_deref() == Some("Colour")),
        "the colour row is a named group"
    );
    // E on the canvas focuses the grid; the colour row; Enter opens its override editor; BU; Enter commits.
    press(&mut h, Key::E);
    assert_eq!(h.state().shell().focus(), Some(Focus::Properties));
    row_to(&mut h, "connection/derived.colour");
    press(&mut h, Key::Enter);
    assert!(
        h.state().shell().property_grid().edit().is_some(),
        "the editor is open"
    );
    // The colour editor: a combo of the IEC codes and the project's company codes, filtered by the typed text; Down
    // highlights the first, Enter chooses it.
    assert!(
        h.get_all_by_role(egui::Role::ListBox).next().is_some(),
        "the colour editor lists its options"
    );
    type_into_field(&mut h, "Colour", "BU");
    let options: Vec<String> = h
        .get_all_by_role(egui::Role::ListBoxOption)
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    assert_eq!(options.first().map(String::as_str), Some("BU"), "{options:?}");
    assert!(options.iter().all(|o| o.contains("BU")), "{options:?}");
    press(&mut h, Key::ArrowDown);
    // The highlighted option alone is selected for AccessKit.
    let selected: Vec<Option<bool>> = h
        .get_all_by_role(egui::Role::ListBoxOption)
        .map(|n| n.accesskit_node().is_selected())
        .collect();
    let mut expected = vec![Some(false); selected.len()];
    expected[0] = Some(true);
    assert_eq!(selected, expected);
    press(&mut h, Key::Enter);
    assert_eq!(
        row(&h, "connection/derived.colour"),
        ("BU".to_owned(), "overridden · override (CDP)".to_owned())
    );
    // Undo: derived DBU again.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    let (text, prov) = row(&h, "connection/derived.colour");
    assert_eq!(text, "DBU");
    assert!(prov.starts_with("computed"), "{prov}");
}

#[test]
fn the_description_override_from_the_keyboard() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    // An empty selection shows the page on show.
    let sheet = h.state().shell().property_grid().sheet().expect("a sheet");
    assert_eq!(sheet.sections[0].kind, "page");
    assert_eq!(
        row(&h, "page/derived.description"),
        (
            "Conveyor drive with a pneumatic clamp".to_owned(),
            "inherited · project description".to_owned()
        )
    );
    // F6 to the grid, the description row, Enter (Override), the new text, Enter.
    while h.state().shell().focus() != Some(Focus::Properties) {
        press(&mut h, Key::F6);
    }
    row_to(&mut h, "page/derived.description");
    press(&mut h, Key::Enter);
    type_into_field(&mut h, "Description", "Control Cabinet Expansion");
    press(&mut h, Key::Enter);
    assert_eq!(
        row(&h, "page/derived.description"),
        (
            "Control Cabinet Expansion".to_owned(),
            "overridden · override · project description is “Conveyor drive with a pneumatic clamp”"
                .to_owned()
        )
    );
    let findings = &h.state().shell().property_grid().sheet().unwrap().header.findings;
    assert!(
        findings
            .iter()
            .any(|f| f.rule == "EW-CORE-023" && f.severity.name() == "info"),
        "{findings:?}"
    );
    assert!(
        h.query_all_by_label_contains("EW-CORE-023").next().is_some(),
        "the header shows the finding"
    );
    // Reset through the row's actions (Shift+F10, Down to `reset`, Enter): the override and the finding go.
    h.key_press_modifiers(Modifiers::SHIFT, Key::F10);
    settle(&mut h);
    let actions: Vec<String> = {
        let sheet = h.state().shell().property_grid().sheet().unwrap();
        find_row(sheet, "page/derived.description")
            .unwrap()
            .1
            .actions
            .iter()
            .map(|a| a.word().to_owned())
            .collect()
    };
    let reset = actions
        .iter()
        .position(|a| a == "reset")
        .expect("reset is offered");
    for _ in 0..reset {
        press(&mut h, Key::ArrowDown);
    }
    press(&mut h, Key::Enter);
    let (text, prov) = row(&h, "page/derived.description");
    assert_eq!(text, "Conveyor drive with a pneumatic clamp");
    assert!(prov.starts_with("inherited"), "{prov}");
    assert!(
        !h.state()
            .shell()
            .property_grid()
            .sheet()
            .unwrap()
            .header
            .findings
            .iter()
            .any(|f| f.rule == "EW-CORE-023")
    );
    // Each one undo step: undo brings the override back, undo again the project's description.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(row(&h, "page/derived.description").0, "Control Cabinet Expansion");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(
        row(&h, "page/derived.description").0,
        "Conveyor drive with a pneumatic clamp"
    );
}

#[test]
fn the_window_fetches_a_sheet_once_per_key() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    let calls = |h: &Harness<'_, App>| h.state().shell().session_calls();
    let n = calls(&h).property_sheet;
    // Frames without a change: no sheet.
    for _ in 0..5 {
        h.run_ok();
    }
    assert_eq!(calls(&h).property_sheet, n);
    // A selection change: one.
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    settle(&mut h);
    assert_eq!(calls(&h).property_sheet, n + 1);
    // Row moves and category toggles from the keyboard: none.
    dispatch(&mut h, "props.focus", json!({}));
    settle(&mut h);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::ArrowLeft);
    press(&mut h, Key::ArrowRight);
    assert_eq!(calls(&h).property_sheet, n + 1);
    // A direct commit in the window: one preview, one commit, then one sheet.
    let before = calls(&h);
    dispatch(
        &mut h,
        "props.set",
        json!({"row": "device/function_text", "value": "24 V distribution"}),
    );
    settle(&mut h);
    let after = calls(&h);
    assert_eq!(after.preview_with, before.preview_with + 1);
    assert_eq!(after.commit, before.commit + 1);
    assert_eq!(after.run_script, before.run_script);
    assert_eq!(after.execute_with, before.execute_with);
    assert_eq!(after.property_sheet, before.property_sheet + 1);
    // The toast of a multi-target commit leaves after the window's 8 seconds, never the model's.
    dispatch(
        &mut h,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    dispatch(
        &mut h,
        "props.set",
        json!({"row": "device/function_text", "value": "Spare"}),
    );
    settle(&mut h);
    assert!(h.state().shell().toast().is_some());
    assert!(support::off_chrome(&h, "Undo").is_some(), "the toast's Undo");
}

/// The checkbox of a boolean row from the keyboard: Space on the focused row sets the other value; undo
/// restores it.
#[test]
fn a_boolean_row_is_a_checkbox() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-X1021:1"]}));
    settle(&mut h);
    assert!(
        h.get_all_by_role(egui::Role::CheckBox)
            .any(|n| n.accesskit_node().label().as_deref() == Some("Rail bonded")),
        "the boolean row is a named checkbox"
    );
    dispatch(&mut h, "props.focus", json!({}));
    settle(&mut h);
    row_to(&mut h, "device/terminal.rail_bonded");
    let before = row(&h, "device/terminal.rail_bonded").0;
    press(&mut h, Key::Space);
    let after = row(&h, "device/terminal.rail_bonded").0;
    assert_ne!(before, after);
    assert_eq!(after, if before == "yes" { "no" } else { "yes" });
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(row(&h, "device/terminal.rail_bonded").0, before);
}

/// An option of a choice editor picked with the mouse: the click on `BU` in the colour list chooses it,
/// although the field loses the focus to the click.
#[test]
fn a_choice_editor_option_is_picked_with_the_mouse() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    // At 1920 by 1080 Properties is the lower half of the left column and the colour row sits in its
    // lower half, so the option list opens over the row, inside the window and above the status bar.
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    let w = support::wire_between(&h, "-102F1:2", "-X1021:1/a");
    dispatch(&mut h, "select.set", json!({ "ids": [w] }));
    settle(&mut h);
    dispatch(&mut h, "props.focus", json!({}));
    settle(&mut h);
    row_to(&mut h, "connection/derived.colour");
    press(&mut h, Key::Enter);
    // "B" alone is no colour: a commit of the field instead of the click would fail.
    assert_options_inside_the_window(&h);
    type_into_field(&mut h, "Colour", "B");
    assert_options_inside_the_window(&h);
    let before = h.state().shell().recorded_commands().len();
    h.get_all_by_role(egui::Role::ListBoxOption)
        .find(|n| n.accesskit_node().label().as_deref() == Some("BU"))
        .expect("the option BU")
        .click();
    settle(&mut h);
    settle(&mut h);
    assert_eq!(
        h.state().shell().recorded_commands().len(),
        before + 1,
        "one commit: {:?}",
        h.state().shell().property_grid().error()
    );
    assert_eq!(
        row(&h, "connection/derived.colour"),
        ("BU".to_owned(), "overridden · override (CDP)".to_owned())
    );
}

/// The option list of the open choice editor lies inside the window and above the status bar, and every option the
/// list shows (its rectangle meets the list's) lies inside the list: no option is cut off under the status bar.
fn assert_options_inside_the_window(h: &Harness<'_, App>) {
    let window = h.ctx.content_rect();
    // The status bar's top: `size.status` above the frame's bottom (the harness frames the app with 8 px).
    let tokens = ew_ui::theme::current(&h.ctx);
    let status_top = window.shrink(8.0).bottom() - tokens.size_status;
    let ready = h.get_by_role_and_label(egui::Role::Label, "Ready").rect();
    assert!(ready.top() >= status_top - 0.5, "{ready:?} under {status_top}");
    let list = h
        .get_all_by_role(egui::Role::ListBox)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Options of Colour"))
        .expect("the colour options")
        .rect();
    assert!(window.contains_rect(list), "{list:?} in {window:?}");
    assert!(list.bottom() <= status_top + 0.5, "{list:?} above {status_top}");
    let options: Vec<egui::Rect> = h
        .get_all_by_role(egui::Role::ListBoxOption)
        .map(|n| n.rect())
        .filter(|r| r.intersect(list).height() > 0.5)
        .collect();
    assert!(!options.is_empty(), "the list shows options");
    for r in &options {
        assert!(list.expand(0.5).contains_rect(*r), "{r:?} inside {list:?}");
        assert!(
            window.contains_rect(*r) && r.bottom() <= status_top + 0.5,
            "{r:?}"
        );
    }
}

/// The texts the last frame painted, with where each starts.
fn painted_texts(h: &Harness<'_, App>) -> Vec<(String, egui::Pos2)> {
    support::texts(h)
        .iter()
        .map(|t| (t.galley.text().to_owned(), t.pos))
        .collect()
}

/// The Parts row opens the part dialog (G-PP run, finding 1; doc 07 §5.11): Enter on the main switch -101Q1's Parts
/// row, emptied, opens the dialog's list, the typed number narrows it, a click on `EW-GEN-SW-3` and Enter commit one
/// part use of quantity 1 in one command, and the row reads `EW-GEN-SW-3 × 1`.
#[test]
fn the_parts_row_chooses_a_part_copy_with_the_mouse() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101Q1"]}));
    dispatch(&mut h, "props.set", json!({"row": "device/parts", "value": ""}));
    settle(&mut h);
    dispatch(&mut h, "props.focus", json!({}));
    settle(&mut h);
    row_to(&mut h, "device/parts");
    press(&mut h, Key::Enter);
    settle(&mut h);
    assert!(
        matches!(
            h.state().shell().dialog(),
            Some(ew_viewmodel::shell::Dialog::Parts(PartsDialog::PartChoose(_)))
        ),
        "the part dialog"
    );
    dispatch(&mut h, "part.search", json!({"text": "EW-GEN-SW-3"}));
    settle(&mut h);
    let before = h.state().shell().recorded_commands().len();
    h.get_all_by_role(egui::Role::ListBoxOption)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with("EW-GEN-SW-3 (Generic)"))
        })
        .expect("the offer EW-GEN-SW-3")
        .click();
    settle(&mut h);
    press(&mut h, Key::Enter);
    settle(&mut h);
    settle(&mut h);
    assert_eq!(
        h.state().shell().recorded_commands().len(),
        before + 1,
        "one commit: {:?}",
        h.state().shell().property_grid().error()
    );
    assert_eq!(row(&h, "device/parts").0, "EW-GEN-SW-3 × 1");
}

/// J32 (doc 16a §6.8, the mockup's `.prow` and `.psec`): on folio 101's page sheet at 1920 by 1080 every property
/// label is painted at the left edge of its 96-px label column (not centred), the group headings read as written
/// ("Main", not "MAIN"), the inherited Description shows its one-word chip ("inherited", no glyph) in its row, and
/// no painted text carries the old glyph chips ("^ inherited", "= authored", "f derived").
#[test]
fn property_rows_are_left_aligned_with_one_word_chips() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    let tokens = ew_ui::theme::current(&h.ctx);
    let texts = painted_texts(&h);
    for label in ["Number", "Section", "Description", "Title"] {
        let column = h
            .get_all_by_role(egui::Role::Button)
            .find(|n| {
                n.accesskit_node().label().as_deref() == Some(label)
                    // The column scales with the panel; it gives way to a value down to half of
                    // `size.property_label`.
                    && n.rect().width() >= tokens.size_property_label / 2.0 - 0.5
            })
            .unwrap_or_else(|| panic!("the label {label}"))
            .rect();
        let (_, at) = texts
            .iter()
            .find(|(t, p)| t == label && column.expand(1.0).contains(*p))
            .unwrap_or_else(|| panic!("the painted label {label} in {column:?}"));
        assert!(
            (at.x - column.left()).abs() < 0.5,
            "{label} starts at {} in the column {column:?}",
            at.x
        );
    }
    // The column fits the widest label of every row the sheet can show (its indent included), never under
    // `size.property_label`, never over its cap's share of the row; a longer label wraps.
    let number = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Number"))
        .expect("the Number row")
        .rect();
    let column = h
        .get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Number") && number.contains_rect(n.rect()))
        .expect("the Number label")
        .rect();
    let row_width = number.width();
    // The widest label of every row the sheet can show, a closed topic's too, whole and by its widest word, with its
    // indent: `space.3` per level below the shallowest row of its topic (at most six; the Key rows are not indented).
    let (need, word) = {
        use ew_viewmodel::properties::{Block, row_label};
        let shell = h.state().shell();
        let font = ew_ui::theme::font(&tokens.type_small);
        let width = |text: &str| {
            h.ctx.fonts_mut(|f| {
                f.layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::WHITE)
                    .size()
                    .x
            })
        };
        let (mut need, mut word) = (0.0_f32, 0.0_f32);
        for block in shell.properties_layout_open() {
            let Block::Rows { rows, base, .. } = block else {
                continue;
            };
            for v in rows {
                let depth = tokens.space_3 * f32::from(v.row.depth.saturating_sub(base)).min(6.0);
                let label = row_label(v.section, v.row);
                need = need.max(depth + width(&label));
                word = label
                    .split_whitespace()
                    .map(|w| depth + width(w))
                    .fold(word, f32::max);
            }
        }
        (need, word)
    };
    // The column then gives way to the widest value it can make whole (or its first word), never
    // under half of `size.property_label`.
    let expected = ew_ui::properties::label_column(&tokens, row_width, (need, word), &[]);
    assert!(
        column.width() <= expected + 0.5 && column.width() >= tokens.size_property_label / 2.0 - 0.5,
        "the label column {} against the rule's {expected} (widest label {need}, row {row_width})",
        column.width()
    );
    let painted: Vec<&str> = texts.iter().map(|(t, _)| t.as_str()).collect();
    assert!(painted.contains(&"Structure"), "a topic's title: {painted:?}");
    assert!(!painted.contains(&"STRUCTURE"), "{painted:?}");
    let description = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Description"))
        .expect("the Description row")
        .rect();
    assert!(
        texts
            .iter()
            .any(|(t, p)| t == "inherited" && description.contains(*p)),
        "the one-word chip in {description:?}"
    );
    assert!(
        !painted
            .iter()
            .any(|t| t.starts_with("^ ") || t.starts_with("= ") || t.starts_with("f ")),
        "{painted:?}"
    );
}

/// A row whose link stands for its value, a strip's Accessories ("2 end brackets · 1 end plate", doc 16 §5.2), paints
/// the link alone: the dash of a value not set stood before it.
#[test]
fn a_link_that_stands_for_its_value_has_no_dash_before_it() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-X1021"]}));
    settle(&mut h);
    let row = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Accessories"))
        .expect("the Accessories row")
        .rect();
    let texts: Vec<String> = (painted_texts(&h).into_iter())
        .filter(|(_, p)| row.contains(*p))
        .map(|(t, _)| t)
        .collect();
    assert!(
        texts.iter().any(|t| t.ends_with("1 end plate")),
        "the link: {texts:?}"
    );
    assert!(!texts.iter().any(|t| t == "—"), "{texts:?}");
}

/// The header's "N Warnings" chip is a button: a click opens Messages filtered to the record by
/// its title, through the existing `messages.show` and `navigator.filter`.
#[test]
fn a_finding_chip_opens_messages_filtered_to_the_record() {
    use ew_viewmodel::navigators::NavKind;
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    // The breaker -101F1 lettered K, one representation: F8 selects it alone.
    lettered_k(&mut h, "-101F1");
    dispatch(&mut h, "messages.next", json!({}));
    settle(&mut h);
    // Close the pane F8 opened, so the click must open it.
    dispatch(&mut h, "messages.show", json!({"on": false}));
    settle(&mut h);
    settle(&mut h);
    let header = h
        .state()
        .shell()
        .property_grid()
        .sheet()
        .expect("a sheet")
        .header
        .clone();
    assert!(!header.findings.is_empty());
    let chip = h
        .get_all_by_role(egui::accesskit::Role::Button)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.contains(" Warning") || l.contains(" Error") || l.contains(" Info"))
                && n.accesskit_node().label().is_some_and(|l| l.contains(": EW-"))
        })
        .expect("a finding chip");
    let r = chip.accesskit_node().raw_bounds().expect("bounds");
    let at = egui::pos2(((r.x0 + r.x1) / 2.0) as f32, ((r.y0 + r.y1) / 2.0) as f32);
    let _ = support::sent(&mut h);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(&mut h);
    settle(&mut h);
    let calls = support::sent(&mut h);
    assert!(
        calls.contains(&(
            "navigator.filter".to_owned(),
            json!({"kind": "messages", "text": header.title})
        )),
        "{calls:?}"
    );
    let nav = h
        .state()
        .shell()
        .nav(NavKind::Messages)
        .expect("Messages is open");
    assert_eq!(nav.filter, header.title);
    // The filter keeps the record's findings: every one of the header's rules has a row.
    let shown: Vec<String> = h
        .state()
        .shell()
        .shown_rows(NavKind::Messages)
        .iter()
        .map(|r| r.key.clone())
        .collect();
    assert!(
        shown.iter().any(|k| k.contains("/finding:")),
        "the record's findings are listed: {shown:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// The severity word of a finding chip.
fn severity_word(severity: &str) -> &'static str {
    match severity {
        "error" => "Error",
        "warning" => "Warning",
        _ => "Info",
    }
}

/// Doc 16a §6.8, §6.13, §6.16: the header's findings are severity chips, one named `Label` node per severity
/// ("<n> <Word(s)>: <rule>: <message>; …") with each rule and message in the tooltip, no "[severity] rule
/// message" text; the row's
/// actions are a popup menu anchored on its "…" button, whose items choose and which Escape closes.
#[test]
fn header_severity_chips_and_the_actions_menu_on_the_dots_button() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    // The breaker -101F1 lettered K, one representation: F8 selects it alone.
    lettered_k(&mut h, "-101F1");
    // The first finding, its object selected, so the grid shows its sheet with the finding in the header.
    dispatch(&mut h, "messages.next", json!({}));
    settle(&mut h);
    settle(&mut h);
    let findings = h
        .state()
        .shell()
        .property_grid()
        .sheet()
        .expect("a sheet")
        .header
        .findings
        .clone();
    assert!(
        !findings.is_empty(),
        "the finding's object has findings in the header"
    );
    let painted: Vec<String> = painted_texts(&h).into_iter().map(|(t, _)| t).collect();
    // One chip per severity with its count, also for one finding ("1 Warning").
    for severity in ["error", "warning", "info"] {
        let of: Vec<_> = findings
            .iter()
            .filter(|f| match severity {
                "error" | "warning" => f.severity.name() == severity,
                _ => f.severity.name() != "error" && f.severity.name() != "warning",
            })
            .collect();
        if of.is_empty() {
            continue;
        }
        let word = match (severity, of.len()) {
            (s, 1) => format!("1 {}", severity_word(s)),
            ("error", n) => format!("{n} Errors"),
            ("warning", n) => format!("{n} Warnings"),
            (_, n) => format!("{n} Infos"),
        };
        let lines: Vec<String> = of.iter().map(|f| format!("{}: {}", f.rule, f.message)).collect();
        let name = format!("{word}: {}", lines.join("; "));
        let chip = h
            .query_by_label(&name)
            .unwrap_or_else(|| panic!("the chip {name}"));
        // The chip is a button (it opens Messages filtered to the record).
        assert_eq!(
            chip.accesskit_node().role(),
            egui::accesskit::Role::Button,
            "{name}"
        );
        assert!(
            painted.contains(&word),
            "the chip paints its count and word: {painted:?}"
        );
        assert!(
            !painted.iter().any(|t| t.starts_with(&format!("[{severity}]"))),
            "no bracketed finding text: {painted:?}"
        );
        // The tooltip: every rule and message.
        chip.hover();
        h.run_steps(40);
        let tip = lines.join("\n");
        assert!(h.query_by_label(&tip).is_some(), "the tooltip {tip}");
    }
    // The actions menu: the cursor on a row with actions, its "…" button, the popup below or above it.
    let sheet = h.state().shell().property_grid().sheet().unwrap().clone();
    let (section, prow) = sheet
        .sections
        .iter()
        .flat_map(|s| s.rows.iter().map(move |r| (s, r)))
        .find(|(s, r)| {
            !r.actions.is_empty()
                && ew_viewmodel::properties::place_of(&sheet, &r.key)
                    == Some(ew_viewmodel::properties::Place::Key)
                && !ew_viewmodel::properties::is_header(s, r)
        })
        .expect("a Key row with actions");
    let label = ew_viewmodel::properties::row_label(section, prow);
    dispatch(&mut h, "ui.focus", json!({"area": "properties"}));
    dispatch(&mut h, "props.row", json!({ "to": prow.key }));
    dispatch(&mut h, "props.row_menu", json!({}));
    settle(&mut h);
    settle(&mut h);
    let dots = h
        .get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some(format!("Actions of {label}").as_str()))
        .expect("the row's … button")
        .rect();
    let items: Vec<(String, egui::Rect)> = h
        .get_all_by_role(egui::Role::MenuItem)
        .filter_map(|n| n.accesskit_node().label().map(|l| (l, n.rect())))
        .collect();
    // The row's actions, then Make variable.
    let words: Vec<&str> = h
        .state()
        .shell()
        .row_menu(&prow.key)
        .into_iter()
        .map(ew_viewmodel::properties::menu_label)
        .collect();
    assert_eq!(words.last().copied(), Some("Make variable"), "{words:?}");
    assert_eq!(
        items.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(),
        words,
        "one menu item per action, then Make variable"
    );
    let top = items.iter().map(|(_, r)| r.top()).fold(f32::INFINITY, f32::min);
    let bottom = items
        .iter()
        .map(|(_, r)| r.bottom())
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        (top >= dots.bottom() - 0.5 && top <= dots.bottom() + 16.0)
            || (bottom <= dots.top() + 0.5 && bottom >= dots.top() - 16.0),
        "the menu {top}..{bottom} is anchored on the button {dots:?}"
    );
    // Escape closes it.
    press(&mut h, Key::Escape);
    settle(&mut h);
    assert!(
        h.state().shell().property_grid().popup().is_none(),
        "Escape closes the menu"
    );
    assert_eq!(h.query_all_by_role(egui::Role::MenuItem).count(), 0);
    // Doc 16a §6.8: a right-click on the row opens the same menu.
    let row_at = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some(label.as_str()))
        .expect("the row's group")
        .rect()
        .left_center()
        + egui::vec2(8.0, 0.0);
    h.input_mut().events.push(egui::Event::PointerMoved(row_at));
    h.run_ok();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: row_at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    settle(&mut h);
    settle(&mut h);
    assert!(
        matches!(
            h.state().shell().property_grid().popup(),
            Some(ew_viewmodel::properties::Popup::Actions { row, .. }) if *row == prow.key
        ),
        "a right-click opens the row's actions menu"
    );
    assert_eq!(
        h.query_all_by_role(egui::Role::MenuItem).count(),
        words.len(),
        "the same items as the … button's"
    );
    press(&mut h, Key::Escape);
    settle(&mut h);
    assert!(h.state().shell().property_grid().popup().is_none());
    // A click on an item chooses it: Edit (or the first action) opens the editor or writes.
    dispatch(&mut h, "props.row_menu", json!({}));
    settle(&mut h);
    settle(&mut h);
    h.get_all_by_role(egui::Role::MenuItem)
        .find(|n| n.accesskit_node().label().as_deref() == Some(words[0]))
        .expect("the first item")
        .click();
    settle(&mut h);
    settle(&mut h);
    assert!(
        h.state().shell().property_grid().popup().is_none(),
        "a choice closes the menu"
    );
    if prow.actions[0] == ew_viewmodel::properties::RowAction::Edit {
        assert!(
            h.state().shell().property_grid().edit().is_some(),
            "Edit opens the editor"
        );
    }
}

/// Doc 16a §6.8: the header's filter icon puts "Filter properties" in place of the fact line, so it costs no height
/// while unused; typing keeps the rows whose label or value contains the text, a closed topic's too, and only those
/// are painted; Escape clears and closes it; Ctrl+F in the pane opens it again; a filter without hits says so with
/// Clear filter.
#[test]
fn the_properties_filter_stands_in_the_header() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    let field = |h: &Harness<'_, App>| {
        h.get_all_by_role(egui::Role::TextInput)
            .find(|n| n.accesskit_node().label().as_deref() == Some("Filter properties"))
            .map(|n| n.rect())
    };
    let row_names = |h: &Harness<'_, App>| -> Vec<String> {
        h.state()
            .shell()
            .properties_rows()
            .iter()
            .map(|r| ew_viewmodel::properties::row_label(r.section, r.row))
            .collect()
    };
    dispatch(&mut h, "props.project", json!({}));
    settle(&mut h);
    settle(&mut h);
    assert!(field(&h).is_none(), "no field until it is asked for");
    let all = row_names(&h);
    assert!(!all.iter().any(|l| l == "Size profile"), "Standards is closed");
    h.get_by_role_and_label(egui::Role::Button, "Filter properties (Ctrl+F)")
        .click();
    settle(&mut h);
    settle(&mut h);
    let at = field(&h).expect("the field").center();
    assert!(
        h.get_all_by_role(egui::Role::TextInput)
            .find(|n| n.rect().center() == at)
            .unwrap()
            .accesskit_node()
            .is_focused(),
        "the field has the keyboard focus"
    );
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.rect().center() == at)
        .unwrap()
        .click();
    settle(&mut h);
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.rect().center() == at)
        .unwrap()
        .type_text("Size profile");
    settle(&mut h);
    settle(&mut h);
    assert_eq!(h.state().shell().property_grid().filter(), "Size profile");
    let kept = row_names(&h);
    assert!(
        kept.contains(&"Size profile".to_owned()),
        "found in the closed Standards: {kept:?}"
    );
    assert!(kept.len() < all.len(), "the filter hides rows: {kept:?}");
    // The painted rows are the kept rows.
    let painted_rows: Vec<String> = h
        .get_all_by_role(egui::Role::Group)
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| all.contains(l))
        .collect();
    for l in &painted_rows {
        assert!(kept.contains(l), "the painted row {l} matches");
    }
    // Escape clears and closes it.
    h.key_press(Key::Escape);
    settle(&mut h);
    settle(&mut h);
    assert_eq!(h.state().shell().property_grid().filter(), "");
    assert!(field(&h).is_none(), "the field closed");
    assert_eq!(row_names(&h), all, "every row again");
    // Ctrl+F in the pane opens it again.
    dispatch(&mut h, "ui.focus", json!({"area": "properties"}));
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    settle(&mut h);
    settle(&mut h);
    assert!(field(&h).is_some(), "Ctrl+F opens the field");
    // A filter without hits: the empty state and Clear filter.
    dispatch(&mut h, "props.filter", json!({"text": "zzzz-no-such-row"}));
    settle(&mut h);
    settle(&mut h);
    assert!(
        h.query_all_by_label("Nothing matches “zzzz-no-such-row”")
            .next()
            .is_some(),
        "the empty state names the filter"
    );
    h.get_by_role_and_label(egui::Role::Button, "Clear filter")
        .click();
    settle(&mut h);
    settle(&mut h);
    assert_eq!(h.state().shell().property_grid().filter(), "");
    assert_eq!(row_names(&h), all, "every row again");
}

/// M33 (G-PP row 6, FR-NUM-029): the refused tag-letter edit of the lamp -102E1 to F (102 has -102F1) shows "Use
/// -102F2" under the field; a click commits it in one step and -102F2 is the device's tag.
#[test]
fn a_refused_letter_edit_offers_use_tag_as_a_button() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-102E1"]}));
    dispatch(&mut h, "props.show_advanced", json!({"on": true}));
    let out = h
        .state_mut()
        .shell_mut()
        .dispatch("props.set", &json!({"row": "device/tag.letter", "value": "F"}));
    assert!(matches!(out, Outcome::Failed { .. }), "{out:?}");
    settle(&mut h);
    let before = h.state().shell().recorded_commands().len();
    h.get_by_label("Use -102F2").scroll_to_me();
    settle(&mut h);
    h.get_by_label("Use -102F2").click();
    settle(&mut h);
    settle(&mut h);
    assert_eq!(
        h.state().shell().recorded_commands().len(),
        before + 1,
        "{:?} {:?} {:?}",
        h.state().shell().property_grid().error(),
        h.state().shell().property_grid().tag_proposal(),
        h.state().shell().toast().map(|t| t.text.clone())
    );
    let last = h.state().shell().recorded_commands().last().unwrap().clone();
    assert_eq!(last.cmd, "fields.set_many");
    assert!(h.state().shell().property_grid().tag_proposal().is_none());
    assert_eq!(
        h.state_mut()
            .shell_mut()
            .dispatch("select.set", &json!({"refs": ["tag:-102F2"]})),
        Outcome::Done
    );
}

/// The Tag field opened on its value starts with the whole text selected, so typing replaces
/// it instead of appending ("-101K2-101K1"); a field opened by typing keeps what was typed and appends to it.
#[test]
fn typing_into_an_opened_field_replaces_its_text() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-102Q1"]}));
    settle(&mut h);
    dispatch(&mut h, "props.edit", json!({"row": "device/derived.tag"}));
    settle(&mut h);
    let opened = h
        .state()
        .shell()
        .property_grid()
        .edit()
        .expect("an editor")
        .clone();
    assert_eq!(opened.initial.as_deref(), Some(opened.buffer.as_str()));
    assert!(!opened.buffer.is_empty(), "it opens on the stored value");
    let field = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.is_focused())
        .expect("the focused field");
    field.type_text("-102Q7");
    settle(&mut h);
    let edit = h
        .state()
        .shell()
        .property_grid()
        .edit()
        .expect("still editing")
        .clone();
    assert_eq!(edit.buffer, "-102Q7", "typing replaced {:?}", opened.buffer);
    // Opened by typing (the first character starts the editor): the next characters follow it.
    dispatch(&mut h, "props.cancel", json!({}));
    settle(&mut h);
    dispatch(&mut h, "props.input", json!({"text": "-"}));
    settle(&mut h);
    let field = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.is_focused())
        .expect("the focused field");
    field.type_text("102Q8");
    settle(&mut h);
    let edit = h
        .state()
        .shell()
        .property_grid()
        .edit()
        .expect("still editing")
        .clone();
    assert_eq!(edit.buffer, "-102Q8");
}

/// At 1920 by 1080 the page's warning chip keeps its count and word ("1 Warning",
/// not the icon alone) beside the title, and the chip stands inside the pane's gutter (its right edge with the
/// filter field's), never clipped by the pane's edge. Folio 102 with its contactor lettered K, whose findings are then
/// a warning only (one chip): the sample letters it Q, as EW-RDS-003 warns of K.
#[test]
fn the_header_chip_keeps_its_word_and_stays_inside_the_pane() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    lettered_k(&mut h, "-102Q1");
    settle(&mut h);
    // The page's chip counts the warnings of what it draws, as Messages filtered to the page lists them.
    let (chip, words) = h
        .get_all_by_role(egui::Role::Button)
        .find_map(|n| {
            let label = n.accesskit_node().label()?;
            let (words, _) = label.split_once(": ")?;
            let (count, word) = words.split_once(' ')?;
            (count.parse::<usize>().is_ok() && word.starts_with("Warning"))
                .then(|| (n.rect(), words.to_owned()))
        })
        .expect("the page's warning chip");
    let tokens = ew_ui::theme::current(&h.ctx);
    let word = h.ctx.fonts_mut(|f| {
        f.layout_no_wrap(
            words,
            ew_ui::theme::font(&tokens.type_caption),
            egui::Color32::WHITE,
        )
        .size()
        .x
    });
    assert!(chip.width() > word, "the chip {chip:?} shows only its icon");
    let filter = h
        .get_by_role_and_label(egui::Role::Button, "Filter properties (Ctrl+F)")
        .rect();
    assert!(
        chip.right() <= filter.left() + 0.5,
        "the chip {chip:?} over the filter icon {filter:?}"
    );
}

/// In Dutch the project sheet's label column takes what its labels need up to half the row and gives
/// way to no list's item count ("4 elementen") and to no prose; a label longer than its column wraps at its words onto
/// a second line and its row grows. In a narrow window (1280 × 800, the left column at `size.panel.left`) no label is
/// cut: "Persoonsgegevens" whole on one line, "Personen en organisaties" on two; at 1920 × 1080 both stand on one line.
#[test]
fn the_label_column_gives_way_to_no_count_and_no_prose() {
    for (size, wraps) in [
        (egui::Vec2::new(1280.0, 800.0), true),
        (egui::Vec2::new(1920.0, 1080.0), false),
    ] {
        let tmp = Tmp::new();
        let mut h = support::on_sample(&tmp, "101");
        h.set_size(size);
        dispatch(&mut h, "view.language", json!({ "value": "nl" }));
        settle(&mut h);
        dispatch(&mut h, "props.project", json!({}));
        settle(&mut h);
        // The list of parties waits under the closed More; the filter shows its rows.
        dispatch(&mut h, "props.filter", json!({ "text": "pers" }));
        settle(&mut h);
        settle(&mut h);
        let line = ew_ui::theme::current(&h.ctx).size_control_inline;
        for (label, two) in [("Persoonsgegevens", false), ("Personen en organisaties", wraps)] {
            // Each row's label cell: its width, its height, whether it elided (an elided label's tooltip, its
            // description, starts with the whole label, before the row's explanation), and the row's width.
            let cells: Vec<(f32, f32, bool, f32)> = h
                .get_all_by_role(egui::Role::Group)
                .filter(|g| g.accesskit_node().label().as_deref() == Some(label))
                .filter_map(|g| {
                    let cell = h.get_all_by_role(egui::Role::Button).find(|n| {
                        n.accesskit_node().label().as_deref() == Some(label)
                            && g.rect().contains_rect(n.rect())
                    })?;
                    let elided = cell
                        .accesskit_node()
                        .description()
                        .is_some_and(|d| d.lines().next() == Some(label));
                    Some((
                        cell.rect().width(),
                        cell.rect().height(),
                        elided,
                        g.rect().width(),
                    ))
                })
                .collect();
            assert!(!cells.is_empty(), "the rows {label}");
            for (column, height, elided, row) in cells {
                assert!(!elided, "{label} at {size:?}: cut");
                assert!(
                    column <= row * 0.5 + 0.5,
                    "{label} at {size:?}: the column {column} in a row {row}"
                );
                assert_eq!(
                    height > line + 0.5,
                    two,
                    "{label} at {size:?}: a cell {height} high"
                );
            }
        }
    }
}

/// The label column is the sheet's, decided over every row it can show (doc 16a §6.8): the project's sheet with More
/// closed and with More open has its values at one x, at 1920 × 1080 and 1280 × 800 in both languages, and no label of
/// a row on show is cut (a long one wraps at its words); at 1920 × 1080 the closed sheet's labels stand on one line.
#[test]
fn the_label_column_does_not_move_while_a_topic_opens() {
    for (size, one_line) in [
        (egui::Vec2::new(1920.0, 1080.0), true),
        (egui::Vec2::new(1280.0, 800.0), false),
    ] {
        let tmp = Tmp::new();
        let mut h = support::on_sample(&tmp, "101");
        h.set_size(size);
        dispatch(&mut h, "props.project", json!({}));
        for language in ["en", "nl"] {
            dispatch(&mut h, "view.language", json!({ "value": language }));
            let mut columns = Vec::new();
            for expanded in [false, true] {
                dispatch(
                    &mut h,
                    "props.category",
                    json!({"category": "more", "expanded": expanded}),
                );
                settle(&mut h);
                settle(&mut h);
                let edges = value_edges(&h);
                assert!(
                    edges.len() > 3,
                    "{language} {size:?}: rows with values: {edges:?}"
                );
                let first = edges[0].0;
                assert!(
                    edges.iter().all(|(x, _)| (x - first).abs() < 0.5),
                    "{language} {size:?} More {expanded}: every value at one x: {edges:?}"
                );
                for (_, label) in &edges {
                    let cut = texts_in_row(&h, label)
                        .into_iter()
                        .any(|(text, elided)| elided && text == *label);
                    assert!(
                        !cut,
                        "{language} {size:?} More {expanded}: the label `{label}` is cut"
                    );
                }
                if one_line && !expanded {
                    // The closed sheet fits at 1920 × 1080: nothing in a row is cut, a label stands on one line.
                    for (_, label) in &edges {
                        let cut: Vec<_> = texts_in_row(&h, label).into_iter().filter(|(_, e)| *e).collect();
                        assert!(
                            cut.is_empty(),
                            "{language}: the closed sheet cuts {cut:?} in `{label}`"
                        );
                    }
                    let line = ew_ui::theme::current(&h.ctx).size_control_inline;
                    for (_, label) in &edges {
                        let tall = h
                            .get_all_by_role(egui::Role::Group)
                            .filter(|g| g.accesskit_node().label().as_deref() == Some(label.as_str()))
                            .flat_map(|g| {
                                let row = g.rect();
                                h.get_all_by_role(egui::Role::Button)
                                    .filter(move |n| row.contains_rect(n.rect()))
                                    .filter(|n| n.accesskit_node().label().as_deref() == Some(label.as_str()))
                                    .collect::<Vec<_>>()
                            })
                            .any(|n| n.rect().height() > line + 0.5);
                        assert!(
                            !tall,
                            "{language}: the label `{label}` of the closed sheet is on one line"
                        );
                    }
                }
                columns.push(first);
            }
            assert!(
                (columns[0] - columns[1]).abs() < 0.5,
                "{language} {size:?}: the column moved from {} to {} when More opened",
                columns[0],
                columns[1]
            );
        }
    }
}

/// Doc 16a §6.8: in a narrow window (1280 × 800, the left column at `size.panel.left`) folio 101's prose values (its
/// Description beside its "inherited" chip, its Title) wrap at their words onto further lines, their rows growing,
/// and none is cut; at 1920 × 1080 they stand on one line.
#[test]
fn a_prose_value_wraps_and_is_never_cut() {
    for (size, wraps) in [
        (egui::Vec2::new(1280.0, 800.0), true),
        (egui::Vec2::new(1920.0, 1080.0), false),
    ] {
        let tmp = Tmp::new();
        let mut h = support::on_sample(&tmp, "101");
        // A description of a few words (the sample's own runs past the three lines a prose value takes, the rest cut).
        dispatch(&mut h, "props.project", json!({}));
        dispatch(
            &mut h,
            "props.set",
            json!({"row": "project/master.description", "value": "Conveyor drive with a clamp"}),
        );
        dispatch(&mut h, "select.set", json!({"refs": ["folio:101"]}));
        dispatch(
            &mut h,
            "props.set",
            json!({"row": "page/title", "value": "Main power supply and control"}),
        );
        dispatch(&mut h, "select.set", json!({"refs": ["folio:101"]}));
        h.set_size(size);
        settle(&mut h);
        settle(&mut h);
        let row = ew_ui::theme::current(&h.ctx).size_row;
        for label in ["Description", "Title"] {
            let value = {
                let sheet = h
                    .state()
                    .shell()
                    .property_grid()
                    .sheet()
                    .expect("the page's sheet");
                let r = sheet
                    .sections
                    .iter()
                    .flat_map(|s| s.rows.iter().map(move |r| (s, r)))
                    .find(|(s, r)| ew_viewmodel::properties::row_label(s, r) == label)
                    .map(|(_, r)| r)
                    .expect(label);
                match &r.value {
                    RowValue::One { text, .. } => text.clone(),
                    other => panic!("{label}: {other:?}"),
                }
            };
            let texts = texts_in_row(&h, label);
            assert!(
                texts.contains(&(value.clone(), false)),
                "{label} at {size:?}: {value:?} whole among {texts:?}"
            );
            let height = h
                .get_all_by_role(egui::Role::Group)
                .find(|g| g.accesskit_node().label().as_deref() == Some(label))
                .expect(label)
                .rect()
                .height();
            assert_eq!(
                height > row + 0.5,
                wraps,
                "{label} at {size:?}: a row {height} high"
            );
        }
    }
}

/// A placement's Reaches row ("77.5 mm from the plate; the closed door is 200 mm away") is a sentence the program
/// words: at 1920 × 1080 it wraps at its words and stands whole, never cut in its middle as an identifier is.
#[test]
fn the_reaches_row_wraps_whole() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "902");
    let x1 = h
        .state()
        .shell()
        .panel_tables()
        .expect("902's tables")
        .placements
        .iter()
        .find(|p| p.tag == "-201X1")
        .expect("-201X1")
        .id;
    dispatch(&mut h, "select.set", json!({"ids": [x1.to_string()]}));
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    settle(&mut h);
    let texts = texts_in_row(&h, "Reaches");
    let painted: String = texts
        .iter()
        .map(|(t, _)| t.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(texts.iter().all(|(_, cut)| !cut), "{texts:?}");
    assert!(
        !painted.contains('\u{2026}'),
        "never cut in its middle: {painted}"
    );
    assert!(painted.contains("from the plate"), "{painted}");
}

/// In a narrow window (1280 × 800, the left column at `size.panel.left`) the Part row's part number stays whole: its
/// Part details link stands under it, in the row.
#[test]
fn the_part_number_stays_whole_and_its_details_link_goes_under_it() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1280.0, 800.0));
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    settle(&mut h);
    settle(&mut h);
    let texts = texts_in_row(&h, "Parts");
    assert!(
        texts.iter().any(|(t, cut)| t.starts_with("EW-GEN-MCB-4") && !cut),
        "the part number whole: {texts:?}"
    );
    let row = h
        .get_all_by_role(egui::Role::Group)
        .find(|g| g.accesskit_node().label().as_deref() == Some("Parts"))
        .expect("the Parts row")
        .rect();
    let number = support::texts(&h)
        .into_iter()
        .find(|t| row.contains(t.pos) && t.galley.text().starts_with("EW-GEN-MCB-4"))
        .map(|t| t.pos.y)
        .expect("the part number");
    let link = h
        .get_all_by_role(egui::Role::Link)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Part details"))
        .expect("the Part details link")
        .rect();
    assert!(
        link.top() > number,
        "under the number: {link:?}, the number at {number}"
    );
}

/// The Part row with two and with three uses of one part (Add part… on -101F1, each use a phrase of the row's words):
/// at 1280 × 800, 1920 × 1080 and 2560 × 1440 nothing in it is cut and every part number stands whole on its line; at
/// 1920 × 1080 every use stands whole on one line, the lines breaking between uses.
#[test]
fn the_part_rows_uses_stand_whole() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    for uses in [2, 3] {
        dispatch(&mut h, "part.choose", json!({"add": true}));
        dispatch(&mut h, "part.pick", json!({"part": "EW-GEN-MCB-4", "add": true}));
        for size in [(1280.0, 800.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            h.set_size(egui::Vec2::new(size.0, size.1));
            settle(&mut h);
            settle(&mut h);
            let sheet = h.state().shell().property_grid().sheet().expect("a sheet");
            let (_, row) = find_row(sheet, "device/parts").expect("the Parts row");
            let words: Vec<String> = row.words.iter().map(ew_viewmodel::strings::render).collect();
            assert_eq!(words.len(), uses, "{words:?}");
            let texts = texts_in_row(&h, "Parts");
            assert!(texts.iter().all(|(_, cut)| !cut), "at {size:?}: {texts:?}");
            let rect = h
                .get_all_by_role(egui::Role::Group)
                .find(|g| g.accesskit_node().label().as_deref() == Some("Parts"))
                .expect("the Parts row")
                .rect();
            let lines: Vec<String> = support::texts(&h)
                .iter()
                .filter(|t| rect.contains(t.pos))
                .flat_map(|t| t.galley.rows.iter().map(|r| r.text()))
                .collect();
            let numbers: usize = lines.iter().map(|l| l.matches("EW-GEN-MCB-4").count()).sum();
            assert_eq!(numbers, uses, "every part number whole at {size:?}: {lines:?}");
            if size.0 == 1920.0 {
                for u in &words {
                    assert!(
                        lines.iter().any(|l| l.contains(u.as_str())),
                        "{u} whole on a line at {size:?}: {lines:?}"
                    );
                }
            }
        }
    }
}

/// The label of a value on more than one line stands at its first line, as it does over the Part row's Part details
/// link: a function text that wraps is not labelled at its middle.
#[test]
fn a_value_on_more_lines_is_labelled_at_its_first_line() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    let long = "Supply of the control circuits in the cabinet and of the door lamps, fused for the sockets beside them";
    dispatch(
        &mut h,
        "props.set",
        json!({"row": "device/function_text", "value": long}),
    );
    settle(&mut h);
    settle(&mut h);
    let row = h
        .get_all_by_role(egui::Role::Group)
        .find(|g| g.accesskit_node().label().as_deref() == Some("Function text"))
        .expect("the Function text row")
        .rect();
    let texts = support::texts(&h);
    let in_row: Vec<_> = texts.iter().filter(|t| row.contains(t.pos)).collect();
    let value = in_row
        .iter()
        .find(|t| t.galley.text().starts_with("Supply of"))
        .expect("the value");
    assert!(
        value.galley.rows.len() > 1,
        "on more lines: {:?}",
        value.galley.text()
    );
    let label = in_row
        .iter()
        .find(|t| t.galley.text() == "Function text")
        .expect("the label");
    let first_line = value.pos.y + value.galley.rows[0].rect().center().y;
    let label_line = label.pos.y + label.galley.size().y / 2.0;
    assert!(
        (label_line - first_line).abs() < 4.0,
        "the label at {label_line}, the first line at {first_line}"
    );
}

/// A value whose chip stands on a line under it (a page's Description, inherited, in the column of 1920 × 1080) is a
/// value on more lines: its label stands at the value's line, not at the middle of the two.
#[test]
fn a_value_with_its_chip_under_it_is_labelled_at_its_line() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    settle(&mut h);
    let row = h
        .get_all_by_role(egui::Role::Group)
        .find(|g| g.accesskit_node().label().as_deref() == Some("Description"))
        .expect("the Description row")
        .rect();
    let texts = support::texts(&h);
    let in_row: Vec<_> = texts.iter().filter(|t| row.contains(t.pos)).collect();
    let value = in_row
        .iter()
        .find(|t| t.galley.text().starts_with("Conveyor drive"))
        .expect("the value");
    let chip = in_row
        .iter()
        .find(|t| t.galley.text() == "inherited")
        .expect("the chip");
    assert!(
        chip.pos.y > value.pos.y + value.galley.size().y,
        "the chip stands under the value in this column"
    );
    let label = in_row
        .iter()
        .find(|t| t.galley.text() == "Description")
        .expect("the label");
    let first_line = value.pos.y + value.galley.rows[0].rect().center().y;
    let label_line = label.pos.y + label.galley.size().y / 2.0;
    assert!(
        (label_line - first_line).abs() < 4.0,
        "the label at {label_line}, the value's line at {first_line}"
    );
}

/// In a narrow window (1280 × 800) the header's fact line leaves out whole facts from the end where they do not fit:
/// the facts it shows are painted whole, and the device's main location, a link, is either whole or not there.
#[test]
fn the_fact_line_leaves_out_whole_facts() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1280.0, 800.0));
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    settle(&mut h);
    settle(&mut h);
    let sheet = h.state().shell().property_grid().sheet().expect("a sheet");
    let face = ew_viewmodel::properties::face_of(sheet);
    let facts: Vec<String> = ew_viewmodel::properties::fact_line(sheet, face)
        .into_iter()
        .map(|f| f.text)
        .collect();
    let location = sheet.header.location.clone().expect("a main location");
    assert!(facts.contains(&location), "{facts:?}");
    // The facts painted on the first one's line (On page's summary prints the location again, lower down).
    let texts = support::texts(&h);
    let line = texts
        .iter()
        .find(|t| t.galley.text() == facts[0])
        .expect("the first fact")
        .pos
        .y;
    let painted: Vec<(String, bool)> = texts
        .iter()
        .filter(|t| (t.pos.y - line).abs() < 1.0 && facts.iter().any(|f| *f == t.galley.text()))
        .map(|t| (t.galley.text().to_owned(), t.galley.elided))
        .collect();
    assert!(
        painted.len() < facts.len() && painted.iter().all(|(_, cut)| !cut),
        "some facts left out, none cut: {painted:?} of {facts:?}"
    );
}

/// What the pane says in place of rows (records that share no field) stands at the rows' side inset, not against the
/// pane's edge.
#[test]
fn the_sentence_in_place_of_rows_has_the_side_inset() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    // A channel and a junction share no field.
    dispatch(
        &mut h,
        "select.set",
        json!({"ids": ["7ee10969-dc73-5e5d-8590-fb7b74e91479", "019b76da-a84c-7000-8000-00000000004c"]}),
    );
    settle(&mut h);
    let pane = h
        .get_all_by_role(egui::Role::Group)
        .find(|g| g.accesskit_node().label().as_deref() == Some("Properties"))
        .expect("the Properties pane")
        .rect();
    let sentence = h.get_by_label_contains("No common fields").rect();
    let inset = ew_ui::theme::current(&h.ctx).space_4;
    assert!(
        sentence.left() >= pane.left() + inset - 0.5,
        "at the side inset: {sentence:?} in {pane:?}"
    );
}

/// The texts painted inside the row whose group is named `label`, each with whether it was cut (elided).
fn texts_in_row(h: &Harness<'_, App>, label: &str) -> Vec<(String, bool)> {
    let rows: Vec<egui::Rect> = h
        .get_all_by_role(egui::Role::Group)
        .filter(|g| g.accesskit_node().label().as_deref() == Some(label))
        .map(|g| g.rect())
        .collect();
    assert!(!rows.is_empty(), "the row {label}");
    support::texts(h)
        .iter()
        .filter(|t| rows.iter().any(|r| r.contains(t.pos)))
        .map(|t| (t.galley.text().to_owned(), t.galley.elided))
        .collect()
}

/// In a narrow window (1280 × 800, the left column at `size.panel.left`) in Dutch an identifier stays whole beside
/// its chip, on the cursor row too: a placed terminal's derived Tag ("-X1031:71" beside "afgeleid") and two devices'
/// mixed Tag ("‹verschilt› (2)" beside "verschilt"); the label column yields to them, its labels whole or cut, never
/// the value.
#[test]
fn an_identifier_stays_whole_beside_its_chip_in_a_narrow_column() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "103");
    h.set_size(egui::Vec2::new(1280.0, 800.0));
    dispatch(&mut h, "view.language", json!({ "value": "nl" }));
    settle(&mut h);
    dispatch(
        &mut h,
        "place.pick",
        json!({"symbol": "ew.iec.terminal@qet10", "strip": "-X1031", "terminal_designation": "71"}),
    );
    dispatch(&mut h, "cursor.set", json!({"x_mm": 158.75, "y_mm": 74.083}));
    dispatch(&mut h, "canvas.activate_alt", json!({}));
    dispatch(&mut h, "tool.select", json!({}));
    settle(&mut h);
    settle(&mut h);
    let (tag, provenance) = row(&h, "device/derived.tag");
    assert_eq!(tag, "-X1031:71");
    assert!(
        provenance != ew_viewmodel::properties::chip_text(&Provenance::Authored),
        "a chip stands by the tag: {provenance}"
    );
    dispatch(&mut h, "props.focus", json!({}));
    settle(&mut h);
    row_to(&mut h, "device/derived.tag");
    settle(&mut h);
    assert_eq!(
        texts_in_row(&h, "Kenmerk"),
        [
            ("Kenmerk".to_owned(), false),
            ("berekend".to_owned(), false),
            ("-X1031:71".to_owned(), false)
        ]
    );
    // Opening More makes Tag letter ("Kenmerkletter") visible beside Tag in the narrow column.
    dispatch(
        &mut h,
        "props.category",
        json!({"category": "more", "kind": "device", "expanded": true}),
    );
    settle(&mut h);
    // The column is the sheet's: the cut label does not widen it, every value starts at one x.
    let edges = value_edges(&h);
    assert!(edges.len() > 3, "rows with values: {edges:?}");
    assert!(
        edges.iter().all(|(x, _)| (x - edges[0].0).abs() < 0.5),
        "every value at one x: {edges:?}"
    );
    // A label whose word is longer than the column left is cut on one line, its whole text in
    // its tooltip (the label button's description): doc 16a, the label column gives way to an identifier.
    let line = ew_ui::theme::current(&h.ctx).size_control_inline;
    let cut = h
        .get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Kenmerkletter"))
        .expect("the label Kenmerkletter");
    // The whole label first, then the row's explanation.
    assert_eq!(
        cut.accesskit_node()
            .description()
            .as_deref()
            .and_then(|d| d.lines().next()),
        Some("Kenmerkletter")
    );
    assert!(cut.rect().height() <= line + 0.5, "one line: {:?}", cut.rect());
    assert!(
        texts_in_row(&h, "Kenmerkletter").contains(&("Kenmerkletter".to_owned(), true)),
        "cut with an ellipsis"
    );
    dispatch(&mut h, "select.set", json!({"refs": ["-102S1", "-102S2"]}));
    settle(&mut h);
    settle(&mut h);
    assert_eq!(
        texts_in_row(&h, "Kenmerk"),
        [
            ("Kenmerk".to_owned(), false),
            ("verschilt".to_owned(), false),
            ("‹verschilt› (2)".to_owned(), false)
        ]
    );
}

/// At 1920 × 1080 in Dutch the position row of -102F1's representation is whole: its grid
/// cell and its millimetres with one decimal ("102-B1 · x 29.1 y 26.5 mm": where the sample's script places it, 38.5 and
/// 36.1 mm on the sheet, in the coordinates of the page's drawing area).
#[test]
fn the_position_row_is_whole() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "view.language", json!({ "value": "nl" }));
    settle(&mut h);
    let rep = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.symbol_key == "ew.iec.mcb-1p@qet10")
        .expect("-102F1's MCB")
        .id;
    dispatch(&mut h, "select.set", json!({"ids": [rep.to_string()]}));
    dispatch(&mut h, "props.filter", json!({"text": "Pos"}));
    settle(&mut h);
    settle(&mut h);
    let rows = texts_in_row(&h, "Positie");
    assert!(
        rows.contains(&("102-B1 · x 29.1 y 26.5 mm".to_owned(), false)),
        "{rows:?}"
    );
}

/// At 1920 × 1080 in Dutch a one-word prose value ("Hoofdschakelaarkast", no digit) takes
/// nothing from the labels: the label column keeps at least `size.property_label`.
#[test]
fn a_one_word_prose_value_takes_nothing_from_the_labels() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "view.language", json!({ "value": "nl" }));
    support::set_function_text(&mut h, "Hoofdschakelaarkast");
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    // The row alone, so that no identifier of another row narrows the column.
    dispatch(&mut h, "props.filter", json!({"text": "Functietekst"}));
    settle(&mut h);
    settle(&mut h);
    let least = ew_ui::theme::current(&h.ctx).size_property_label;
    let column = h
        .get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Functietekst"))
        .expect("the label Functietekst")
        .rect()
        .width();
    assert!(column >= least - 0.5, "the label column {column}");
    h.state_mut().shell_mut().shutdown();
}

/// Brings the row `key` into view: the row cursor moved there scrolls it in.
fn bring(h: &mut Harness<'_, App>, key: &str) {
    dispatch(h, "props.row", json!({ "to": key }));
    settle(h);
    settle(h);
}

/// A click on the value of the row labelled `label` on show, as a person clicks it.
fn click_value(h: &mut Harness<'_, App>, label: &str) {
    let rect = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("the row {label}"))
        .rect();
    // Left of the row's "…" button, which stands before a list's chevron.
    let pos = egui::pos2(rect.right() - 90.0, rect.center().y);
    h.event(egui::Event::PointerMoved(pos));
    settle(h);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(h);
}

/// Types `text` as a person types at the window's frame rate (its first two characters in one frame, then one a
/// frame), then Enter.
fn type_and_enter(h: &mut Harness<'_, App>, text: &str) {
    for (k, c) in text.chars().enumerate() {
        h.event(egui::Event::Text(c.to_string()));
        if k > 0 {
            h.step();
        }
    }
    settle(h);
    press(h, Key::Enter);
}

/// After the project's Created date and Enter, a click on a read-only
/// row below it and "24 V DC" typed went into the date row (the click had not moved the row cursor) and lost a
/// character. Enter commits and ends the edit for every kind of row (text, number, date, choice), the next row takes
/// what is typed for it whole, and a click on a read-only row moves the cursor there: what is typed then is refused,
/// never written into the row before.
#[test]
fn enter_ends_each_edit_and_the_next_row_takes_what_is_typed() {
    use ew_viewmodel::shell::{Mode, ShellModel};
    let tmp = Tmp::new();
    let shell = ShellModel::new(Mode::Gui, tmp.config_with_resources());
    let mut h = support::harness_with(shell, support::Scripted::default(), None);
    settle(&mut h);
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    dispatch(
        &mut h,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Power"}),
    );
    dispatch(&mut h, "props.show", json!({"on": true}));
    settle(&mut h);
    // The page: a text row, then a choice row; the project: a text row, a number row, a date row.
    let rows = [
        ("page/title", "Title", "Supply 24 V DC"),
        ("page/kind", "Kind", "Single-line"),
        ("project/people.author", "Author", "A. Smith"),
        ("project/master.manufacturing_year", "Manufacturing year", "2026"),
        ("project/master.created", "Created", "18-11-2026"),
    ];
    for (key, label, typed) in rows {
        if key == "project/people.author" {
            dispatch(&mut h, "props.project", json!({}));
            settle(&mut h);
        }
        bring(&mut h, key);
        click_value(&mut h, label);
        type_and_enter(&mut h, typed);
        assert!(
            h.state().shell().property_grid().edit().is_none(),
            "{label}: Enter ends the edit"
        );
        assert_eq!(row(&h, key).0, typed, "{label}");
    }
    // Typed on the cursor row without a click: the first character opens the field and none after it is lost.
    bring(&mut h, "project/people.author");
    type_and_enter(&mut h, "B. Jones");
    assert_eq!(row(&h, "project/people.author").0, "B. Jones");
    // The date row and a read-only row below it on show, the cursor on the date row as Enter left it: a click on the
    // read-only row moves the cursor there, and what is typed is not written into the date row.
    bring(&mut h, "project/master.created");
    bring(&mut h, "project/derivation_profile");
    click_value(&mut h, "Derivation profile");
    assert_eq!(
        h.state().shell().properties_row().as_deref(),
        Some("project/derivation_profile")
    );
    type_and_enter(&mut h, "24 V DC");
    assert!(h.state().shell().property_grid().edit().is_none());
    assert_eq!(row(&h, "project/master.created").0, "18-11-2026");
    h.state_mut().shell_mut().shutdown();
}

/// At the main resolution the project's whole face stands in the pane with no scrolling: every row it lays out, every
/// topic line and Show advanced lie inside the pane.
#[test]
fn the_project_face_fits_the_pane_at_the_main_resolution() {
    use ew_viewmodel::properties::Block;
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "props.project", json!({}));
    settle(&mut h);
    settle(&mut h);
    let pane = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Properties"))
        .expect("the Properties pane")
        .rect();
    let mut names: Vec<(egui::Role, String)> = Vec::new();
    for block in h.state().shell().properties_layout() {
        match block {
            Block::Rows { rows, .. } => names.extend(rows.iter().map(|v| {
                (
                    egui::Role::Group,
                    ew_viewmodel::properties::row_label(v.section, v.row),
                )
            })),
            Block::Topic(t) => names.push((egui::Role::Button, t.title.clone())),
            _ => {}
        }
    }
    assert!(!names.is_empty());
    // The pane's own node of that name (the command bar has a Supply too).
    let in_column = |r: egui::Rect| r.left() >= pane.left() - 1.0 && r.right() <= pane.right() + 1.0;
    for (role, name) in &names {
        let at = h
            .get_all_by_role(*role)
            .filter(|n| n.accesskit_node().label().as_deref() == Some(name.as_str()))
            .map(|n| n.rect())
            .find(|r| in_column(*r))
            .unwrap_or_else(|| panic!("{name} drawn"));
        assert!(
            pane.expand(1.0).contains_rect(at),
            "{name} {at:?} inside {pane:?}"
        );
    }
    let advanced = h
        .get_all_by_role(egui::Role::Button)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with("Show advanced"))
        })
        .expect("Show advanced")
        .rect();
    assert!(
        pane.expand(1.0).contains_rect(advanced),
        "{advanced:?} inside {pane:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// At the main resolution a symbol's sheet needs no scrolling: its last Key row and every topic line lie inside the
/// pane. A read-only value cell draws no hover border, where an editable one does.
#[test]
fn a_symbols_key_rows_and_topics_fit_the_pane_and_read_only_values_have_no_border() {
    use ew_viewmodel::properties::Block;
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    let rep = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.symbol_key == "ew.iec.mcb-2p@qet10")
        .map(|r| r.id.to_string())
        .expect("-101F1's symbol");
    dispatch(&mut h, "select.set", json!({ "ids": [rep] }));
    settle(&mut h);
    let pane = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Properties"))
        .expect("the Properties pane")
        .rect();
    let layout = h.state().shell().properties_layout();
    let last_key = layout
        .iter()
        .find_map(|b| match b {
            Block::Rows {
                rows, topic: None, ..
            } => rows
                .last()
                .map(|v| ew_viewmodel::properties::row_label(v.section, v.row)),
            _ => None,
        })
        .expect("Key rows");
    let topics: Vec<String> = layout
        .iter()
        .filter_map(|b| match b {
            Block::Topic(t) => Some(t.title.clone()),
            _ => None,
        })
        .collect();
    drop(layout);
    assert!(!topics.is_empty());
    let row = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some(last_key.as_str()))
        .unwrap_or_else(|| panic!("the row {last_key}"))
        .rect();
    assert!(
        pane.expand(1.0).contains_rect(row),
        "{last_key} {row:?} inside {pane:?}"
    );
    for title in &topics {
        let line = h.get_by_role_and_label(egui::Role::Button, title).rect();
        assert!(
            pane.expand(1.0).contains_rect(line),
            "{title} {line:?} inside {pane:?}"
        );
    }
    // A hover border: a stroked rectangle of the value cell's size under the pointer.
    let bordered = |h: &mut Harness<'_, App>, row: &str| {
        let group = h
            .get_all_by_role(egui::Role::Group)
            .find(|n| n.accesskit_node().label().as_deref() == Some(row))
            .unwrap_or_else(|| panic!("the row {row}"))
            .rect();
        let cell = h
            .get_all_by_role(egui::Role::Label)
            .chain(h.get_all_by_role(egui::Role::Button))
            .map(|n| n.rect())
            .filter(|r| group.contains_rect(*r) && r.left() > group.left() + 100.0)
            .max_by(|a, b| a.width().total_cmp(&b.width()))
            .expect("the value cell");
        h.hover_at(cell.center());
        h.run();
        let t = ew_ui::theme::current(&h.ctx);
        support::shapes(h).iter().any(|(s, _)| {
            matches!(s, egui::Shape::Rect(r)
                if r.stroke.color == t.border_control.color32() && (r.rect.width() - cell.width()).abs() < 1.0)
        })
    };
    assert!(
        bordered(&mut h, "Function text"),
        "an editable value takes a hover border"
    );
    dispatch(
        &mut h,
        "props.category",
        json!({"category": "on_page", "expanded": true}),
    );
    settle(&mut h);
    assert!(!bordered(&mut h, "Page"), "a read-only value has none");
}

/// No word of a label is cut where no identifier takes the room, at 1920 × 1080 in both languages: for every field the
/// catalogues have, at the deepest indent a row gets (six levels), the indent and the label's widest word fit in the
/// label column the window lays out with no value beside it (`label_column`, the function the rows use, in the width a
/// row of the pane really has; a word has up to half the row). Beside an identifier the labels give way and a word may
/// be cut, its whole label in the tooltip (doc 16a §6.8).
#[test]
fn every_label_word_fits_the_column_at_the_deepest_indent() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    let t = ew_ui::theme::current(&h.ctx);
    let row = h
        .get_all_by_role(egui::Role::Group)
        .filter(|g| g.accesskit_node().description().is_some())
        .map(|g| g.rect().width())
        .fold(0.0_f32, f32::max);
    assert!(row > 300.0, "a row of the pane: {row}");
    let indent = t.space_3 * 6.0;
    let mut worst = 0.0_f32;
    for language in ["en", "nl"] {
        dispatch(&mut h, "view.language", json!({ "value": language }));
        for kind in ew_viewmodel::ew_api::output::catalogue_kinds().map(|k| k.name()) {
            for field in ew_viewmodel::ew_api::output::field_catalogue(kind)
                .iter()
                .flat_map(|c| c.iter())
            {
                let label = ew_viewmodel::strings::field_label(kind, &field.path);
                for word in label.split_whitespace() {
                    let width = h.ctx.fonts_mut(|f| {
                        f.layout_no_wrap(
                            word.to_owned(),
                            ew_ui::theme::font(&t.type_small),
                            egui::Color32::WHITE,
                        )
                        .size()
                        .x
                    });
                    worst = worst.max(width);
                    // The sheet's widest label is this one at the deepest indent: that is the column's need; no
                    // value stands beside it.
                    let need = indent + width;
                    let column = ew_ui::properties::label_column(&t, row, (need, need), &[]);
                    assert!(
                        indent + width <= column,
                        "{language}: {kind} {}: `{word}` is {width} wide in a column of {column} (indent {indent})",
                        field.path
                    );
                }
            }
        }
    }
    assert!(worst > 0.0);
}

/// Where each row of the sheet with a value ends its label column (the value starts after it), with the row's label.
fn value_edges(h: &Harness<'_, App>) -> Vec<(f32, String)> {
    let buttons: Vec<egui::Rect> = h.get_all_by_role(egui::Role::Button).map(|b| b.rect()).collect();
    let mut edges = Vec::new();
    for group in h.get_all_by_role(egui::Role::Group) {
        // A row's description is "value; chip"; a row with no value has no value to line up.
        let Some(description) = group.accesskit_node().description() else {
            continue;
        };
        if description.starts_with(';') || group.rect().width() < 100.0 {
            continue;
        }
        let rect = group.rect();
        let label = buttons
            .iter()
            .filter(|b| rect.contains_rect(**b) && b.width() > 20.0)
            .min_by(|a, b| a.left().total_cmp(&b.left()));
        if let Some(label) = label {
            edges.push((
                label.right(),
                group.accesskit_node().label().unwrap_or_default().to_string(),
            ));
        }
    }
    edges
}

/// Every value on a sheet starts at one x, however deep its row is indented: the label column is the sheet's, decided
/// once, and a member row's indent comes out of it (doc 16a §6.8). The sheets with a value beside a deep label are
/// here: a bus line's plugs and -201K1's Dutch rows.
#[test]
fn every_value_on_a_sheet_starts_at_one_x() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    let bus_line = json!({ "ids": ["019b76da-a97d-7000-8000-00000000017d"] });
    for language in ["en", "nl"] {
        dispatch(&mut h, "view.language", json!({ "value": language }));
        for (selection, kind) in [
            (json!({ "refs": ["-101Q1"] }), "device"),
            (json!({ "refs": ["-102S1", "-102S2"] }), "device"),
            (json!({ "refs": ["-201K1"] }), "device"),
            (bus_line.clone(), "connection"),
        ] {
            dispatch(&mut h, "select.set", selection.clone());
            dispatch(
                &mut h,
                "props.category",
                json!({"category": "more", "kind": kind, "expanded": true}),
            );
            dispatch(&mut h, "props.show_advanced", json!({"on": true}));
            settle(&mut h);
            settle(&mut h);
            let edges = value_edges(&h);
            assert!(
                edges.len() > 3,
                "{language} {selection}: rows with values: {edges:?}"
            );
            let first = edges[0].0;
            for (x, name) in &edges {
                assert!(
                    (x - first).abs() < 0.5,
                    "{language} {selection}: `{name}` has its value at {x}, others at {first}"
                );
            }
        }
    }
}

/// A group that is set is a heading over its members' values and shows no dash beside them: a wire's Flags reads "—"
/// while nothing is set and nothing once its Shielded is (doc 16a §6.8).
#[test]
fn a_set_group_shows_no_dash_beside_its_members() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(
        &mut h,
        "select.set",
        json!({"ids": ["019b76da-a83f-7000-8000-00000000003f"]}),
    );
    dispatch(
        &mut h,
        "props.category",
        json!({"category": "more", "expanded": true}),
    );
    let flags = "connection/overrides.flags";
    let dash = |h: &mut Harness<'_, App>| -> bool {
        dispatch(h, "props.row", json!({ "to": flags }));
        settle(h);
        settle(h);
        let row = h
            .get_all_by_role(egui::Role::Group)
            .find(|g| g.accesskit_node().label().as_deref() == Some("Flags"))
            .expect("the Flags row")
            .rect();
        painted_texts(h)
            .iter()
            .any(|(t, at)| t == "—" && row.contains(*at))
    };
    assert!(dash(&mut h), "Flags not set reads a dash");
    dispatch(
        &mut h,
        "props.set",
        json!({"row": "connection/overrides.flags.shielded", "value": "yes"}),
    );
    assert!(!dash(&mut h), "Flags set reads none");
}
