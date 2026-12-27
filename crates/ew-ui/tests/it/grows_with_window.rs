// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Doc 16a §2, the extra space of a larger window goes to the work: the Choose part dialog, the Device-from-part
//! picker, the command palette and the dialogs that hold a list grow with the window. Each is measured at the main
//! resolution (1920 by 1080) and at its extension (2560 by 1440): wider at the extension, a share of the window there,
//! and never narrower than at 1920.

use crate::support;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use serde_json::json;
use support::{Tmp, dispatch, settle};

fn on_sample(tmp: &Tmp, size: egui::Vec2) -> Harness<'static, App> {
    support::on_sample_sized(tmp, "s.ew", None, size)
}

/// Device from part on folio 101.
fn open_part_picker(h: &mut Harness<'_, App>) {
    dispatch(h, "page.goto", json!({"folio": "101"}));
    dispatch(h, "tool.place_part", json!({}));
}

/// The width of the text field with the placeholder `hint`.
fn field_width(h: &Harness<'_, App>, hint: &str) -> f32 {
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().data().placeholder() == Some(hint))
        .unwrap_or_else(|| panic!("the field {hint}"))
        .rect()
        .width()
}

/// The main resolution and its extension (doc 16a §2).
const SIZES: [egui::Vec2; 2] = [egui::Vec2::new(1920.0, 1080.0), egui::Vec2::new(2560.0, 1440.0)];

/// Measures `measure` after `open` at the main resolution and at its extension.
fn at_both_sizes(
    open: impl Fn(&mut Harness<'_, App>),
    measure: impl Fn(&Harness<'_, App>) -> f32,
) -> (f32, f32) {
    let mut out = Vec::new();
    for size in SIZES {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, size);
        open(&mut h);
        settle(&mut h);
        settle(&mut h);
        settle(&mut h);
        out.push(measure(&h));
        h.state_mut().shell_mut().shutdown();
    }
    (out[0], out[1])
}

fn assert_grows(what: &str, main: f32, extension: f32) {
    assert!(
        extension > main,
        "{what}: {extension} at 2560 against {main} at 1920"
    );
    assert!(
        extension >= 0.3 * 2560.0,
        "{what}: {extension} is no share of the 2560-wide window"
    );
}

#[test]
fn the_choose_part_dialog_grows_with_the_window() {
    let (main, extension) = at_both_sizes(
        |h| {
            dispatch(h, "select.set", json!({"refs": ["tag:-101F1"]}));
            dispatch(h, "part.choose", json!({"use": 0}));
        },
        |h| {
            h.get_by_role_and_label(egui::Role::ListBox, "Parts")
                .rect()
                .width()
        },
    );
    assert_grows("the part list", main, extension);
}

#[test]
fn the_part_picker_grows_with_the_window() {
    let (main, extension) = at_both_sizes(
        |h| {
            open_part_picker(h);
        },
        |h| field_width(h, "Search names, part numbers and keywords"),
    );
    assert_grows("the picker's filter", main, extension);
}

/// Device from part keeps its width while the filter narrows its rows, and its window stays
/// inside the app's window with `space.6` free on each side (its content inside `space.5` margins), at both sizes.
#[test]
fn the_part_picker_keeps_its_width_and_stays_inside_the_window() {
    for size in SIZES {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, size);
        open_part_picker(&mut h);
        settle(&mut h);
        settle(&mut h);
        let hint = "Search names, part numbers and keywords";
        let field = |h: &Harness<'_, App>| {
            h.get_all_by_role(egui::Role::TextInput)
                .find(|n| n.accesskit_node().data().placeholder() == Some(hint))
                .expect("the filter field")
                .rect()
        };
        let open = field(&h);
        let t = ew_ui::theme::current(&h.ctx);
        assert!(
            open.left() - t.space_5 >= t.space_6 - 0.5
                && open.right() + t.space_5 <= size.x - t.space_6 + 0.5,
            "the picker's content {open:?} in a window {size:?}"
        );
        dispatch(&mut h, "picker.filter", json!({"text": "533356"}));
        settle(&mut h);
        settle(&mut h);
        let filtered = field(&h);
        assert!(
            (filtered.width() - open.width()).abs() < 0.5,
            "{} after the filter against {} at open",
            filtered.width(),
            open.width()
        );
        h.state_mut().shell_mut().shutdown();
    }
}

/// In Device from part the part names are whole at 1920 and at 2560 beside a part number as long as a valve terminal's
/// "32P-VGL-R-…" order code (a part of the test tables imported into the sample): the table uses the space it has.
#[test]
fn part_names_are_whole_in_device_from_part() {
    for size in SIZES {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, size);
        support::import_parts(
            &mut h,
            &tmp,
            &[support::table_part("32P-VGL-R-MAHAHAHAHAHAHUL3LAHU-28MS")],
        );
        open_part_picker(&mut h);
        settle(&mut h);
        settle(&mut h);
        settle(&mut h);
        let texts: Vec<(String, bool)> = support::texts(&h)
            .iter()
            .map(|t| (t.galley.text().to_owned(), t.galley.elided))
            .collect();
        // Each part row's description: the first line of its tooltip.
        let names: Vec<String> = h
            .get_all_by_role(egui::Role::Button)
            .filter_map(|n| {
                let tip = n.accesskit_node().description()?.to_owned();
                (tip.lines().count() > 1).then(|| tip.lines().next().unwrap_or_default().to_owned())
            })
            .collect();
        let painted: Vec<&(String, bool)> = texts.iter().filter(|(t, _)| names.contains(t)).collect();
        assert!(painted.len() >= 5, "part rows at {size:?}: {names:?}");
        assert!(
            texts
                .iter()
                .any(|(t, _)| t == "32P-VGL-R-MAHAHAHAHAHAHUL3LAHU-28MS"),
            "the long order code on show at {size:?}"
        );
        let cut: Vec<&String> = painted.iter().filter(|(_, e)| *e).map(|(t, _)| t).collect();
        assert!(cut.is_empty(), "names cut at {size:?}: {cut:?}");
        h.state_mut().shell_mut().shutdown();
    }
}

/// In Insert device at 1920 × 1080, a valve terminal's positions and inputs stand whole in Ratings in both languages
/// and are not repeated on its detail card.
#[test]
fn valve_terminal_ratings_are_whole_and_not_repeated_on_the_card() {
    for (lang, expected_word) in [("en", "positions"), ("nl", "posities")] {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, SIZES[0]);
        dispatch(&mut h, "view.language", json!({ "value": lang }));
        dispatch(&mut h, "page.goto", json!({ "folio": "201" }));
        open_part_picker(&mut h);
        dispatch(&mut h, "picker.filter", json!({ "text": "EW-GEN-VT" }));
        dispatch(&mut h, "picker.row", json!({ "to": 1 }));
        settle(&mut h);
        settle(&mut h);
        let texts: Vec<(String, bool)> = support::texts(&h)
            .iter()
            .map(|t| (t.galley.text().to_owned(), t.galley.elided))
            .collect();
        let rating_cells: Vec<&(String, bool)> = texts
            .iter()
            .filter(|(t, _)| t.contains(expected_word) && !t.contains("EW-GEN-"))
            .collect();
        assert!(
            rating_cells.len() >= 3,
            "{lang}: valve terminal ratings on show: {rating_cells:?}"
        );
        let cut: Vec<&String> = rating_cells
            .iter()
            .filter(|(_, e)| *e)
            .map(|(t, _)| t)
            .collect();
        assert!(cut.is_empty(), "{lang}: ratings cut: {cut:?}");
        let card_line = texts
            .iter()
            .map(|(t, _)| t.as_str())
            .find(|t| t.starts_with("EW-GEN-VTM-1 \u{b7} "))
            .expect("the detail card's subtitle for EW-GEN-VTM-1");
        assert_eq!(
            card_line.matches(expected_word).count(),
            1,
            "{lang}: detail card repeats terminal summary: {card_line}"
        );
        h.state_mut().shell_mut().shutdown();
    }
}

/// Opens every part of the picker that opens to its functions (`picker.open` on its row).
fn open_every_part(h: &mut Harness<'_, App>) {
    use ew_viewmodel::tools::PickerRow;
    loop {
        let closed = {
            let picker = h.state().shell().picker().expect("the picker");
            picker
                .rows
                .iter()
                .position(|r| matches!(r, PickerRow::Part(p) if picker.opens(*p) && !picker.open.contains(p)))
        };
        let Some(row) = closed else { break };
        dispatch(h, "picker.row", json!({ "to": row }));
        dispatch(h, "picker.open", json!({}));
    }
    settle(h);
    settle(h);
}

/// An opened part's function rows keep their text inside the row, and each row's tooltip is the function in words
/// ("1 of 5 Coil A1-A2 main"), never a FnDef key.
#[test]
fn a_parts_function_rows_stay_inside_the_row_and_read_in_words() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, SIZES[0]);
    open_part_picker(&mut h);
    open_every_part(&mut h);
    // Each painted text, its rectangle.
    let texts: Vec<(String, egui::Rect)> = support::texts(&h)
        .iter()
        .map(|t| (t.galley.text().to_owned(), t.visual_bounding_rect()))
        .collect();
    // The function rows: their tooltip is "<n> of <m> <function>".
    let rows: Vec<(egui::Rect, String)> = h
        .get_all_by_role(egui::Role::Button)
        .filter_map(|n| {
            let tip = n.accesskit_node().description()?.to_owned();
            let mut words = tip.split(' ');
            let numbered = words.next()?.parse::<usize>().is_ok() && words.next()? == "of";
            numbered.then(|| (n.rect(), tip))
        })
        .collect();
    assert!(!rows.is_empty(), "function rows");
    for (row, tip) in &rows {
        assert!(!tip.contains("ew.fn."), "{tip:?} in words");
        for (text, at) in texts
            .iter()
            .filter(|(text, at)| row.contains(at.left_center()) && text == tip)
        {
            assert!(
                at.right() <= row.right() + 0.5,
                "{text:?} at {at:?} inside the row {row:?}"
            );
        }
    }
    h.state_mut().shell_mut().shutdown();
}

/// The labels of the nodes AccessKit is told are selected, the command tab on show and the browser's tree node left
/// out.
fn selected_labels(h: &Harness<'_, App>) -> Vec<String> {
    h.root()
        .children_recursive()
        .filter(|n| {
            n.accesskit_node().is_selected() == Some(true)
                && !matches!(n.accesskit_node().role(), egui::Role::Tab | egui::Role::TreeItem)
        })
        .map(|n| n.accesskit_node().label().unwrap_or_default())
        .collect()
}

/// The palette and the part picker tell AccessKit which row is selected, the cursor's
/// row alone.
#[test]
fn the_palette_and_the_picker_mark_their_selected_row() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, SIZES[0]);
    dispatch(&mut h, "tools.palette", json!({}));
    h.state_mut().shell_mut().set_palette_query("save");
    settle(&mut h);
    let entries = h.state().shell().palette_entries();
    let at = h.state().shell().palette().unwrap().selected;
    assert_eq!(selected_labels(&h), [entries[at].label.clone()]);
    dispatch(&mut h, "ui.dismiss", json!({}));
    settle(&mut h);
    open_part_picker(&mut h);
    dispatch(&mut h, "picker.filter", json!({"text": "switch"}));
    settle(&mut h);
    settle(&mut h);
    let first = selected_labels(&h);
    assert_eq!(first.len(), 1, "{first:?}");
    dispatch(&mut h, "picker.row", json!({"to": 1}));
    settle(&mut h);
    let second = selected_labels(&h);
    assert_eq!(second.len(), 1, "{second:?}");
    assert_ne!(first, second, "the cursor's row moved");
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_command_palette_grows_with_the_window() {
    let (main, extension) = at_both_sizes(
        |h| dispatch(h, "tools.palette", json!({})),
        |h| field_width(h, "Type a command…"),
    );
    assert_grows("the palette's field", main, extension);
}

/// Wider at 2560 than at 1920, never narrower than `base` (its token width) and within the window.
fn assert_grows_from(what: &str, base: f32, main: f32, extension: f32) {
    assert!(
        extension > main,
        "{what}: {extension} at 2560 against {main} at 1920"
    );
    assert!(
        main >= base - 0.5 && extension >= base - 0.5,
        "{what}: {main} and {extension} keep the token width {base}"
    );
    assert!(extension <= 2560.0, "{what}: {extension} within the window");
}

fn tokens() -> ew_ui::theme::Tokens {
    ew_ui::theme::tokens(ew_ui::theme::Theme::Light, ew_ui::theme::Density::Comfortable)
}

/// The command search grows with the window from `size.search.width`, staying at the tab row's right
/// end; at 2560 it is wider than at 1920, never capped beside the tab row's empty middle.
#[test]
fn the_command_search_grows_with_the_window() {
    let t = tokens();
    let measure = |h: &Harness<'_, App>| {
        let r = h.get_by_role(egui::Role::SearchInput).rect();
        let window = h.ctx.content_rect().width();
        assert!(
            r.right() <= window && window - r.right() <= t.space_5 + 0.5,
            "the search stays at the right end: {r:?}"
        );
        r.width()
    };
    let (main, extension) = at_both_sizes(|_| {}, measure);
    assert_grows_from("the command search", t.size_search_width, main, extension);
}

/// The parts import's mapping card's width (its area).
fn mapping_card(h: &Harness<'_, App>) -> f32 {
    h.ctx
        .memory(|m| m.area_rect(egui::Id::unique("parts-map-card")))
        .expect("the mapping card")
        .width()
}

/// Opens the EPLAN report's mapping card on the report at `path`.
fn open_mapping(path: &std::path::Path) -> impl Fn(&mut Harness<'_, App>) + '_ {
    move |h| {
        let file = path.to_string_lossy().into_owned();
        dispatch(h, "file.import_eplan", json!({ "file": file, "how": "map" }));
        assert!(h.state().shell().parts_map().is_some(), "the mapping card");
    }
}

/// The EPLAN report's column mapping card is a form that grows with the window when its samples need the room (a
/// report with a long description): wider at 2560 than at 1920. A report of short values keeps the form width at both
/// sizes, so it is not stretched.
#[test]
fn the_report_mapping_card_grows_with_the_window() {
    let csv_dir = Tmp::new();
    let csv = csv_dir.0.join("long.csv");
    let long = "Miniature circuit breaker 1P+N characteristic C 10 A 6 kA with auxiliary contact and a long \
                catalogue text that no form at 1920 can show whole";
    let head = "Terminal strip,Terminal,Level,Part number,Description";
    std::fs::write(&csv, format!("{head}\n-X1,1,1,A1,{long}\n")).unwrap();
    let (main, extension) = at_both_sizes(open_mapping(&csv), mapping_card);
    assert_grows_from("the mapping card", tokens().size_dialog_form, main, extension);
    let short = csv_dir.0.join("short.csv");
    std::fs::write(&short, format!("{head}\n-X1,1,1,A1,Terminal\n")).unwrap();
    let (main, extension) = at_both_sizes(open_mapping(&short), mapping_card);
    assert!(
        (main - extension).abs() < 0.5 && main < tokens().size_dialog_form + 0.5,
        "a report of short values keeps the form width: {main} and {extension}"
    );
}

/// The print pre-dialog is 0.65 of the window: 1248 at 1920 and 1664 at 2560.
#[test]
fn the_print_dialog_grows_with_the_window() {
    let (main, extension) = at_both_sizes(
        |h| dispatch(h, "file.print", json!({"range": "current"})),
        |h| {
            h.ctx
                .memory(|m| m.area_rect(egui::Id::unique("ew-dialog")))
                .expect("the print dialog")
                .width()
        },
    );
    assert!((main - 0.65 * 1920.0).abs() < 1.0, "{main} at 1920");
    assert!((extension - 0.65 * 2560.0).abs() < 1.0, "{extension} at 2560");
    assert_grows_from("the print dialog", tokens().size_dialog_preview, main, extension);
}

/// A page title long enough that its change line needs more than `size.dialog.small`.
const LONG_TITLE: &str =
    "Power Supply 1 - Main Current with a deliberately long title that no small dialog can hold on one line";

/// The history's Show changes popup grows with the window when its lines need the room (a short
/// list keeps the small width; past the grown width a line elides).
#[test]
fn the_show_changes_popup_grows_with_the_window() {
    let (main, extension) = at_both_sizes(
        |h| {
            dispatch(
                h,
                "command.run",
                json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [{"ref": "folio:101"}],
                    "path": "title", "value": LONG_TITLE}}),
            );
            dispatch(h, "history.show", json!({}));
            dispatch(h, "history.changes", json!({"entry": 1}));
        },
        |h| {
            h.ctx
                .memory(|m| m.area_rect(egui::Id::unique("history-changes")))
                .expect("the Show changes popup")
                .width()
        },
    );
    // The window's area is its content: the dialog width less the `space.5` padding on either side.
    let t = tokens();
    assert_grows_from(
        "Show changes",
        t.size_dialog_small - 2.0 * t.space_5,
        main,
        extension,
    );
}

/// At 1920 × 1080 no row of the sample's Pages tree on show is cut (each button is as wide as its whole
/// title), and the left column is wider than `size.panel.left`.
#[test]
fn no_pages_row_is_cut_at_1920() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "page.goto", json!({"folio": "101"}));
    settle(&mut h);
    settle(&mut h);
    let labels: Vec<(String, bool)> = h
        .state()
        .shell()
        .shown_rows(ew_viewmodel::navigators::NavKind::Pages)
        .into_iter()
        .map(|r| (r.label, r.current))
        .collect();
    let tree = h.get_by_label("Page navigator");
    assert!(
        tree.rect().width() >= tokens().size_panel_left + 100.0,
        "the pane grew: {:?}",
        tree.rect()
    );
    let rows: Vec<(String, f32)> = tree
        .get_all_by_role(egui::Role::TreeItem)
        .map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect().width()))
        .collect();
    let font = egui::TextStyle::Body.resolve(&h.ctx.global_style());
    let strong = ew_ui::theme::font(&tokens().type_body_strong);
    let mut checked = 0;
    for (label, current) in &labels {
        let Some((_, width)) = rows.iter().find(|(n, _)| n.starts_with(label.as_str())) else {
            continue;
        };
        // The current page is in `type.body.strong`.
        let f = if *current { strong.clone() } else { font.clone() };
        let full = h.ctx.fonts_mut(|x| {
            x.layout_no_wrap(label.clone(), f, egui::Color32::default())
                .size()
                .x
        });
        assert!(*width >= full - 0.5, "row {label} is cut: {width} < {full}");
        checked += 1;
    }
    assert!(
        labels.iter().any(|(l, _)| l.starts_with("100 ")) && checked >= 5,
        "rows checked: {checked} of {labels:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// The Pages table's Title is re-filled when its pane grows: after a resize from a smaller window (1280 by 800,
/// where the left column is narrower) to 1920 it is wider.
#[test]
fn the_pages_table_title_refills_on_a_resize() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, egui::Vec2::new(1280.0, 800.0));
    dispatch(&mut h, "navigator.table", json!({"kind": "pages", "on": true}));
    settle(&mut h);
    settle(&mut h);
    let title = |h: &Harness<'_, App>| h.get_by_label_contains("Sort by Title").rect().width();
    let floor = title(&h);
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    for _ in 0..4 {
        settle(&mut h);
    }
    let typical = title(&h);
    assert!(
        typical > floor + 1.0,
        "Title {typical} at 1920 against {floor} at 1280"
    );
    h.state_mut().shell_mut().shutdown();
}

/// In a wide window the strip editor's grid shows its side columns without scrolling sideways: at 1920 the
/// left column grows past its default width (`size.panel.left_max`, 480) by what the grid lacks, so the header
/// "Sort by Side 2 (clamp b)" ends inside the grid.
#[test]
fn the_strip_editor_shows_its_side_columns_at_1920() {
    let grid = |h: &Harness<'_, App>| {
        h.get_all_by_role(egui::Role::Table)
            .map(|n| n.rect())
            .max_by(|a, b| a.width().total_cmp(&b.width()))
            .expect("the strip editor's grid")
    };
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, SIZES[0]);
    dispatch(&mut h, "strip.edit", json!({"strip": "-X1031"}));
    for _ in 0..4 {
        settle(&mut h);
    }
    let width = grid(&h).width();
    assert!(width > 480.0, "the grid is {width} wide at 1920");
    let side2 = h.get_by_label_contains("Sort by Side 2").rect();
    assert!(side2.right() <= grid(&h).right(), "{side2:?} in {:?}", grid(&h));
    h.state_mut().shell_mut().shutdown();
}

/// At 1920 the Libraries table shows its last column, State, without scrolling sideways: the left
/// column grows by what the table lacks.
#[test]
fn the_libraries_table_shows_its_state_column_at_1920() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "navigator.show", json!({"kind": "libraries"}));
    dispatch(
        &mut h,
        "navigator.table",
        json!({"kind": "libraries", "on": true}),
    );
    for _ in 0..4 {
        settle(&mut h);
    }
    let grid = h
        .get_all_by_role(egui::Role::Table)
        .map(|n| n.rect())
        .max_by(|a, b| a.width().total_cmp(&b.width()))
        .expect("the Libraries table");
    let state = h.get_by_label_contains("Sort by State").rect();
    assert!(state.right() <= grid.right(), "{state:?} in {grid:?}");
    h.state_mut().shell_mut().shutdown();
}

/// The strip editor's grid asks for a repaint only while what its columns lack changes: at 1920 and at 2560, once
/// the left column has grown, the window comes to rest after the first frames instead of repainting every frame.
#[test]
fn the_strip_editor_comes_to_rest() {
    for size in SIZES {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, size);
        dispatch(&mut h, "strip.edit", json!({"strip": "-X1031"}));
        for _ in 0..4 {
            h.run_ok();
        }
        assert!(
            h.run_ok().is_some(),
            "at {size:?} the window repaints every frame"
        );
        h.state_mut().shell_mut().shutdown();
    }
}
