// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tube workshop in the window (doc 11 §2.4): the Tube tool's card and its list, the first tube's default, a choice
//! made while a tube is drawn, Fluid settings…' numbering and estimates, the tube table's Fitting cells and Propose
//! fittings….

use crate::common;

use common::{Tmp, at, done, failed, tables, toast};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::notifications::NoteTone;
use ew_viewmodel::shell::fluid::dialogs::FluidDialog;
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::json;

/// A new project with its fluid page 201 on show and two flow controls on it (their ports 1 and 2 threaded G1/8):
/// the shell and the ports as page points, the first control's 1 and 2, then the second's.
fn two_controls(tmp: &Tmp) -> (ShellModel, Vec<(i64, i64)>) {
    let mut s = tmp.new_project_in(Mode::Gui, &[("201", "fluid", "Tubes")]);
    done(&mut s, "page.goto", json!({"folio": "201"}));
    for k in [(20, 20), (40, 30)] {
        done(
            &mut s,
            "place.pick",
            json!({"part": "EW-GEN-FCV-1", "template": 0}),
        );
        let sn = &s.canvas().unwrap().page().snapper;
        let q = sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)));
        for a in ["canvas.pointer", "canvas.press", "canvas.release"] {
            done(&mut s, a, at(q, json!({"alt": true})));
        }
        done(&mut s, "tool.select", json!({}));
    }
    let t = tables(&s);
    let mut reps: Vec<_> = t.reps.iter().map(|r| r.id).collect();
    reps.sort_by_key(|id| t.reps.iter().find(|r| r.id == *id).map(|r| r.pos));
    let port = |rep, label: &str| {
        t.cps
            .iter()
            .find(|c| c.rep == rep && c.label.ends_with(label))
            .map(|c| c.at)
            .expect("the port")
    };
    let ports = reps
        .iter()
        .flat_map(|r| [port(*r, ":1"), port(*r, ":2")])
        .collect();
    (s, ports)
}

/// A click of the running tool at page point `p`.
fn click(s: &mut ShellModel, p: (i64, i64)) {
    let q = s.canvas().unwrap().page().snapper.page_to_sheet(p);
    for a in ["canvas.pointer", "canvas.press", "canvas.release"] {
        done(s, a, at(q, json!({})));
    }
}

/// The cells of the tube table's column `key`, in its order.
fn cells(s: &ShellModel, key: &str) -> Vec<String> {
    let table = s
        .nav(NavKind::Tubes)
        .and_then(|n| n.table())
        .expect("the tube table");
    let c = table.columns.iter().position(|c| c.key == key).expect(key);
    table.nodes.iter().map(|n| n.cells[c].clone()).collect()
}

/// Sets the typed length of tube line `line`, in metres.
fn typed(s: &mut ShellModel, line: &str, metres: i64) {
    done(
        s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "connection", "targets": [line],
            "path": "tube_length", "value": metres * 1_000_000_000}}),
    );
}

/// The lines of the page on show that `before` does not hold.
fn drawn_since(s: &ShellModel, before: &[String]) -> Vec<String> {
    let ids = tables(s)
        .connections
        .iter()
        .map(|c| c.id.to_string())
        .collect::<Vec<_>>();
    ids.into_iter().filter(|c| !before.contains(c)).collect()
}

/// The last step took the typed length of a tube, `metres` long, off: said in a toast of its own in the warning tone, the
/// newest, with Undo, and kept in the notifications log.
fn says_the_length_off(s: &ShellModel, metres: i64, after: &str) {
    let visible = s.notifications().visible();
    let lost = visible.last().unwrap_or_else(|| panic!("a toast {after}"));
    assert_eq!(lost.tone(), NoteTone::Warning, "{after}: {lost:?}");
    let words = format!(", {metres} m, holds no longer and is taken off");
    assert!(
        lost.text.starts_with("The typed length of tube 201.") && lost.text.contains(&words),
        "{after}: {}",
        lost.text
    );
    assert!(lost.actions().contains(&"undo"), "{after}: {:?}", lost.actions());
}

/// Rule 9: whatever takes a typed length off says so where a person sees it: a tee drawn with the Tube tool, a half of a
/// tube deleted with Del, and a second target placed with the interruption-point tool.
#[test]
fn a_typed_length_taken_off_is_said_in_the_window() {
    let tmp = Tmp::new("tube-length-off");
    let (mut s, ports) = two_controls(&tmp);
    done(&mut s, "tool.fluid_line", json!({"tube": "EW-GEN-TUB-6"}));
    click(&mut s, ports[1]);
    click(&mut s, ports[2]);
    let whole = drawn_since(&s, &[]);
    let [line] = whole.as_slice() else {
        panic!("one tube: {whole:?}")
    };
    typed(&mut s, line, 4);
    let route = tables(&s).connections[0].polyline.clone();
    // The branch leaves the tube in the middle of its longest run, at a grid point.
    let run = route
        .windows(2)
        .max_by_key(|w| (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs())
        .expect("a run");
    let middle = {
        let sn = &s.canvas().unwrap().page().snapper;
        let on_grid = |p: i64| sn.page_of_index(sn.grid_index_of(p));
        (
            on_grid((run[0].0 + run[1].0) / 2),
            on_grid((run[0].1 + run[1].1) / 2),
        )
    };
    done(&mut s, "tool.fluid_line", json!({}));
    click(&mut s, middle);
    click(&mut s, ports[3]);
    assert_eq!(tables(&s).connections.len(), 3, "a tee");
    says_the_length_off(&s, 4, "a tee drawn");
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "ui.dismiss", json!({}));

    // A tube through a pair on the page: Del of one line, then a second target.
    let before = drawn_since(&s, &[]);
    done(&mut s, "tool.ip", json!({}));
    done(&mut s, "ip.name", json!({"text": "P"}));
    let mut points = Vec::new();
    for (k, direction) in [((60, 20), "source"), ((60, 40), "target")] {
        done(&mut s, "tool.ip_direction", json!({ "direction": direction }));
        let sn = &s.canvas().unwrap().page().snapper;
        points.push((sn.page_of_index(k.0), sn.page_of_index(k.1)));
        click(&mut s, points[points.len() - 1]);
    }
    done(&mut s, "tool.fluid_line", json!({}));
    for (a, b) in [(ports[0], points[0]), (points[1], ports[3])] {
        click(&mut s, a);
        click(&mut s, b);
    }
    done(&mut s, "tool.select", json!({}));
    let halves = drawn_since(&s, &before);
    assert_eq!(halves.len(), 2, "{halves:?}");
    typed(&mut s, &halves[0], 7);
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "select.set", json!({"ids": [halves[0]]}));
    done(&mut s, "edit.delete_selection", json!({}));
    says_the_length_off(&s, 7, "a half deleted");
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "ui.dismiss", json!({}));

    done(&mut s, "tool.ip", json!({}));
    done(&mut s, "ip.name", json!({"text": "P"}));
    done(&mut s, "tool.ip_direction", json!({"direction": "target"}));
    let sn = &s.canvas().unwrap().page().snapper;
    let second = (sn.page_of_index(60), sn.page_of_index(60));
    click(&mut s, second);
    says_the_length_off(&s, 7, "a second target");
    done(&mut s, "notifications.show", json!({"on": true}));
    assert!(s.notifications().popup_open());
    s.shutdown();
}

/// Rules 1 to 3: in a project that names no default tube the Tube tool's list opens by itself and its field reads No
/// size; the list holds the libraries' tubes by size, each with its size, material and number; a part picked with
/// Make this the project's default is the default in one undo step with its part embedded, the toast says so and
/// the tool draws with Default from then on.
#[test]
fn the_first_tube_asks_for_the_projects_default() {
    let tmp = Tmp::new("tube-first");
    let (mut s, _) = two_controls(&tmp);
    done(&mut s, "tool.fluid_line", json!({}));
    let card = s.tube_card().expect("the Tube tool's card");
    assert!(card.first, "rule 3: the list opens by itself");
    assert_eq!((card.tube.as_str(), card.chosen.as_str()), ("No size", "none"));
    assert_eq!(card.default, None, "no Default without a default tube");
    assert!(card.held.is_empty(), "{:?}", card.held);
    let numbers: Vec<&str> = card.libraries.iter().map(|e| e.number.as_str()).collect();
    let at = |n: &str| numbers.iter().position(|x| *x == n).expect(n);
    assert!(
        at("EW-GEN-TUB-4") < at("EW-GEN-TUB-6") && at("EW-GEN-TUB-6") < at("EW-GEN-TUB-10"),
        "rule 2: by size: {numbers:?}"
    );
    assert_eq!(
        card.libraries[at("EW-GEN-TUB-4")].words,
        "4/2.5 mm PU \u{b7} EW-GEN-TUB-4"
    );
    let steps = s.recorded_commands().len();
    done(
        &mut s,
        "tool.fluid_line",
        json!({"tube": "EW-GEN-TUB-6", "make_default": true}),
    );
    assert_eq!(
        toast(&s),
        "The project's default tube is EW-GEN-TUB-6 now, 6/4 mm PU: every tube without one of its own takes it."
    );
    assert_eq!(s.recorded_commands().len(), steps + 1, "one undo step");
    let card = s.tube_card().unwrap();
    assert!(!card.first);
    assert_eq!(
        (card.tube.as_str(), card.chosen.as_str()),
        ("Default \u{b7} 6/4 mm PU", "default")
    );
    assert!(
        card.held.iter().any(|e| e.number == "EW-GEN-TUB-6"),
        "the part is the project's now: {:?}",
        card.held
    );
    done(&mut s, "edit.undo", json!({}));
    let card = s.tube_card().unwrap();
    assert!(
        card.held.is_empty() && card.default.is_none(),
        "the undo takes the default and its part back: {card:?}"
    );
}

/// Rule 1: a tube part chosen while a tube is drawn holds from the next tube on, and a library part is embedded with
/// the first tube that takes it.
#[test]
fn a_tube_chosen_while_drawing_holds_from_the_next_tube() {
    let tmp = Tmp::new("tube-next");
    let (mut s, ports) = two_controls(&tmp);
    done(&mut s, "fluid.settings", json!({"tube": "EW-GEN-TUB-6"}));
    done(&mut s, "tool.fluid_line", json!({}));
    click(&mut s, ports[1]);
    done(&mut s, "tool.fluid_line", json!({"tube": "EW-GEN-TUB-4"}));
    click(&mut s, ports[2]);
    let held = |s: &ShellModel| {
        let card = s.tube_card().unwrap();
        card.held.iter().map(|e| e.number.clone()).collect::<Vec<_>>()
    };
    assert_eq!(held(&s), ["EW-GEN-TUB-6"], "the first tube takes the default");
    click(&mut s, ports[0]);
    click(&mut s, ports[3]);
    assert_eq!(
        held(&s),
        ["EW-GEN-TUB-4", "EW-GEN-TUB-6"],
        "embedded with its first tube"
    );
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "navigator.show", json!({"kind": "tubes"}));
    let mut parts = cells(&s, "part");
    parts.sort();
    assert_eq!(parts, ["EW-GEN-TUB-4", "EW-GEN-TUB-6"]);
}

/// Fluid settings…: Numbering Per page numbers the tubes drawn already on Apply and the toast names them; an estimate
/// is counted in the toast; an estimate of no length and a second estimate of one pair are refused in words.
#[test]
fn fluid_settings_number_the_tubes_and_keep_estimates() {
    let tmp = Tmp::new("tube-settings");
    let (mut s, ports) = two_controls(&tmp);
    done(
        &mut s,
        "fluid.settings",
        json!({"tube": "EW-GEN-TUB-6", "line_tags": "none"}),
    );
    done(&mut s, "tool.fluid_line", json!({}));
    for (a, b) in [(1, 2), (0, 3)] {
        click(&mut s, ports[a]);
        click(&mut s, ports[b]);
    }
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "fluid.settings", json!({"line_tags": "page_counter"}));
    assert_eq!(toast(&s), "2 tubes numbered: 201.1 … 201.2.");
    for code in ["CAB", "FLD"] {
        done(
            &mut s,
            "structure.new",
            json!({"kind": "location", "designation": code}),
        );
    }
    let row =
        |to: &str, length: &str| json!({"name": "CAB", "values": {"To location": to, "Length mm": length}});
    done(
        &mut s,
        "fluid.settings",
        json!({"estimates": [row("FLD", "3000")]}),
    );
    assert_eq!(toast(&s), "1 estimate: no tube takes one.");
    assert_eq!(
        failed(&mut s, "fluid.settings", json!({"estimates": [row("FLD", "0")]})),
        "An estimate is a length larger than 0 mm, such as 500."
    );
    let twice = failed(
        &mut s,
        "fluid.settings",
        json!({"estimates": [row("FLD", "3000"), row("FLD", "2000")]}),
    );
    assert_eq!(
        twice,
        "+CAB and +FLD have an estimate already, in row 1: change that one."
    );
}

/// Doc 11 §7: a tube's Tube length that is not typed shows its estimate, with the chip "estimate" naming its two
/// locations; a length typed there replaces it, the estimate's own length too, and clearing it brings the estimate back.
#[test]
fn a_tubes_properties_show_its_estimate_until_one_is_typed() {
    use ew_viewmodel::properties::{RowValue, chip_text, chip_word, find_row};
    let tmp = Tmp::new("tube-estimate-row");
    let (mut s, ports) = two_controls(&tmp);
    done(&mut s, "fluid.settings", json!({"tube": "EW-GEN-TUB-6"}));
    done(&mut s, "tool.fluid_line", json!({}));
    click(&mut s, ports[1]);
    click(&mut s, ports[2]);
    done(&mut s, "tool.select", json!({}));
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "CAB"}),
    );
    let devices: Vec<String> = tables(&s)
        .reps
        .iter()
        .filter_map(|r| r.device)
        .map(|d| d.to_string())
        .collect();
    for d in devices {
        done(&mut s, "select.set", json!({"ids": [d]}));
        done(
            &mut s,
            "props.set",
            json!({"row": "device/derived.structure.location", "value": "+CAB"}),
        );
    }
    let within = json!({"name": "CAB", "values": {"To location": "CAB", "Length mm": "500"}});
    done(&mut s, "fluid.settings", json!({"estimates": [within]}));
    let tube = tables(&s)
        .connections
        .iter()
        .find(|c| c.kind == "fluid")
        .map(|c| c.id.to_string())
        .expect("the tube");
    let length = |s: &mut ShellModel| {
        done(s, "select.set", json!({"ids": [tube.clone()]}));
        let sheet = s.property_grid().sheet().expect("the tube's sheet");
        let (_, row) = find_row(sheet, "connection/tube_length").expect("Tube length");
        let text = match &row.value {
            RowValue::One { text, .. } => text.clone(),
            _ => String::new(),
        };
        (
            text,
            chip_word(&row.provenance).to_owned(),
            chip_text(&row.provenance),
        )
    };
    let (text, word, chip) = length(&mut s);
    assert!(text.starts_with("500"), "the estimate: {text}");
    assert_eq!(word, "estimate");
    assert!(
        chip.contains("+CAB \u{2192} +CAB, Fluid settings\u{2026}"),
        "{chip}"
    );
    let set = |value: &str| json!({"row": "connection/tube_length", "value": value});
    done(&mut s, "props.set", set("800"));
    let (text, word, _) = length(&mut s);
    assert!(text.starts_with("800") && word.is_empty(), "typed: {text} {word}");
    done(&mut s, "props.set", set(""));
    let (text, word, _) = length(&mut s);
    assert!(
        text.starts_with("500") && word == "estimate",
        "back: {text} {word}"
    );
    // The estimate's own length, typed, is typed: the tube is measured, no longer estimated.
    done(&mut s, "props.set", set("500"));
    let (text, word, _) = length(&mut s);
    assert!(
        text.starts_with("500") && word.is_empty(),
        "typed as estimated: {text} {word}"
    );
}

/// A tube's number is the wire's row: it shows the number the page prints, a number typed there is the tube's own, with
/// the chip of a number of one's own and the line that says how to give it back, and the field emptied numbers the tube
/// again. Renumber wires…, which numbers no tube, is not in its menu.
#[test]
fn a_tubes_number_is_typed_and_given_back_in_its_row() {
    use ew_viewmodel::ew_api::output::RowValue;
    use ew_viewmodel::properties::{RowMenuItem, chip_word, find_row, row_label};
    const ROW: &str = "connection/derived.number";
    let tmp = Tmp::new("tube-number-row");
    let (mut s, ports) = two_controls(&tmp);
    done(&mut s, "tool.fluid_line", json!({"tube": "EW-GEN-TUB-6"}));
    click(&mut s, ports[1]);
    click(&mut s, ports[2]);
    done(&mut s, "tool.select", json!({}));
    let tube = drawn_since(&s, &[]).remove(0);
    done(&mut s, "props.show", json!({"on": true}));
    let row = |s: &mut ShellModel| {
        done(s, "select.set", json!({"ids": [tube.clone()]}));
        let sheet = s.property_grid().sheet().expect("the tube's sheet");
        let (section, row) = find_row(sheet, ROW).expect("Tube number");
        assert_eq!(row_label(section, row), "Tube number");
        let text = match &row.value {
            RowValue::One { text, .. } => text.clone(),
            _ => String::new(),
        };
        let note = row.note.as_ref().map(|n| n.english()).unwrap_or_default();
        (text, chip_word(&row.provenance).to_owned(), note)
    };
    let given = ("201.1".to_owned(), String::new(), String::new());
    assert_eq!(row(&mut s), given);
    assert!(
        !s.row_menu(ROW).contains(&RowMenuItem::RenumberWires),
        "{:?}",
        s.row_menu(ROW)
    );
    let set = |value: &str| json!({"row": ROW, "value": value});
    done(&mut s, "props.set", set("A1"));
    let (text, chip, note) = row(&mut s);
    assert_eq!((text.as_str(), chip.as_str()), ("A1", "frozen"));
    assert!(note.contains("Empty the field"), "{note}");
    done(&mut s, "navigator.show", json!({"kind": "tubes"}));
    assert_eq!(cells(&s, "tag"), ["A1"], "the lists say what the row says");
    done(&mut s, "props.set", set(""));
    assert_eq!(row(&mut s), given, "numbered again");
}

/// The tube table opens on the columns a person works in, in their order, so that Source, the fittings and the location
/// change stand on screen at 1920 × 1080; the ends' roles, Line, Material, Colour and the page stay under Columns.
#[test]
fn the_tube_table_opens_on_the_workshops_columns() {
    let tmp = Tmp::new("tube-columns");
    let (mut s, _) = two_controls(&tmp);
    done(&mut s, "navigator.show", json!({"kind": "tubes"}));
    let shown = |s: &ShellModel| -> Vec<String> {
        let n = s.nav(NavKind::Tubes).expect("the tube table");
        let (table, mode) = (n.table().expect("its rows"), n.table_mode().expect("its columns"));
        (mode.shown_columns(table).into_iter())
            .map(|i| table.columns[i].key.clone())
            .collect()
    };
    assert_eq!(
        shown(&s),
        [
            "tag",
            "from",
            "to",
            "medium",
            "part",
            "size",
            "length",
            "length_source",
            "fitting_a",
            "fitting_b",
            "location"
        ]
    );
    done(
        &mut s,
        "table.columns",
        json!({"kind": "tubes", "show": ["colour"]}),
    );
    assert!(shown(&s).iter().any(|k| k == "colour"), "{:?}", shown(&s));
}

/// Rule 8 and the Fitting cells: Propose fittings… previews every open tube end by thread and tube size with the
/// fitting that wins, Apply sets them all in one undo step and its toast counts them; afterwards nothing is left to
/// propose; the Fitting cell's list offers the fits first, then None.
#[test]
fn propose_fittings_sets_every_open_end_in_one_step() {
    let tmp = Tmp::new("tube-propose");
    let (mut s, ports) = two_controls(&tmp);
    done(&mut s, "fluid.settings", json!({"tube": "EW-GEN-TUB-6"}));
    done(&mut s, "tool.fluid_line", json!({}));
    click(&mut s, ports[1]);
    click(&mut s, ports[2]);
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "navigator.show", json!({"kind": "tubes"}));
    done(&mut s, "fluid.propose_fittings", json!({}));
    let Some(Dialog::Fluid(FluidDialog::ProposeFittings(card))) = s.dialog() else {
        panic!("the preview: {:?}", s.dialog());
    };
    assert_eq!(card.sentence, "2 tube ends get a fitting: 2 × G1/8 for 6 mm.");
    let words = &card.rows[0].offers[card.chosen[0].expect("a fit")].words;
    assert!(
        words.ends_with("straight \u{b7} G1/8 for 6 mm"),
        "straight first: {words}"
    );
    let number = words.split(" \u{b7} ").next().unwrap().to_owned();
    let steps = s.recorded_commands().len();
    done(&mut s, "fluid.propose_fittings", json!({"apply": true}));
    assert_eq!(toast(&s), "2 fittings set.");
    assert_eq!(s.recorded_commands().len(), steps + 1, "one undo step");
    assert_eq!(
        (cells(&s, "fitting_a"), cells(&s, "fitting_b")),
        (vec![number.clone()], vec![number.clone()])
    );
    done(&mut s, "fluid.propose_fittings", json!({}));
    let Some(Dialog::Fluid(FluidDialog::ProposeFittings(card))) = s.dialog() else {
        panic!("the preview");
    };
    assert_eq!(
        card.sentence,
        "Every tube end has its fitting, or its port takes the tube itself, and every closed port has its plug."
    );
    // Nothing to apply, so nothing to cancel.
    let spec = ew_viewmodel::dialogs::spec(s.dialog().expect("the preview"), &s);
    assert_eq!(spec.primary.label, "Close");
    assert!(spec.secondary.is_empty());
    assert!(matches!(
        s.dispatch("fluid.propose_fittings", &json!({"apply": true})),
        Outcome::Refused { .. }
    ));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(cells(&s, "fitting_a"), [""]);
    // The Fitting cell: the fits, then None.
    done(&mut s, "navigator.table", json!({"kind": "tubes"}));
    let row = s
        .nav(NavKind::Tubes)
        .and_then(|n| n.table())
        .map(|t| t.nodes[0].key.clone())
        .unwrap();
    done(
        &mut s,
        "table.edit",
        json!({"kind": "tubes", "row": row, "column": "fitting_a"}),
    );
    let offers = s.fitting_cell_offers();
    assert_eq!(offers.first().map(|(n, _)| n.as_str()), Some(number.as_str()));
    assert_eq!(
        offers.last().map(|(n, w)| (n.as_str(), w.as_str())),
        Some(("", "None"))
    );
    done(&mut s, "table.input", json!({"kind": "tubes", "text": number}));
    done(&mut s, "table.commit", json!({"kind": "tubes"}));
    assert_eq!(cells(&s, "fitting_a"), [number]);
}

/// The one mark a click leaves goes along with the cell cursor: the rows a table's commands act on are the marked ones,
/// so a mark left behind on the first row sent them there after Enter had walked down the column. Several marked rows
/// stay marked.
#[test]
fn the_mark_of_a_click_goes_with_the_cell_cursor() {
    let tmp = Tmp::new("tube-mark-follows");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut s, "navigator.show", json!({"kind": "tubes"}));
    done(&mut s, "navigator.table", json!({"kind": "tubes", "on": true}));
    let keys: Vec<String> = (s.nav(NavKind::Tubes).and_then(|n| n.table()).unwrap().nodes.iter())
        .map(|n| n.key.clone())
        .take(4)
        .collect();
    let acted = |s: &ShellModel| -> Vec<String> {
        let nav = s.nav(NavKind::Tubes).unwrap();
        let table = nav.table().unwrap();
        (ew_viewmodel::navigators::table::gesture_rows(nav).into_iter())
            .map(|i| table.nodes[i as usize].key.clone())
            .collect()
    };
    done(&mut s, "navigator.select", json!({"kind": "tubes", "keys": [keys[0]]}));
    done(&mut s, "table.cell", json!({"kind": "tubes", "column": "length"}));
    assert_eq!(acted(&s), [keys[0].clone()]);
    // Typed and Enter: the cursor goes down.
    done(&mut s, "table.edit", json!({"kind": "tubes"}));
    done(&mut s, "table.input", json!({"kind": "tubes", "text": "1234"}));
    done(&mut s, "table.commit", json!({"kind": "tubes", "down": true}));
    assert_eq!(acted(&s), [keys[1].clone()]);
    done(&mut s, "table.cell", json!({"kind": "tubes", "step": 1}));
    assert_eq!(acted(&s), [keys[2].clone()]);
    let two = json!({"kind": "tubes", "keys": [keys[0], keys[2]]});
    done(&mut s, "navigator.select", two);
    done(&mut s, "table.cell", json!({"kind": "tubes", "step": 1}));
    assert_eq!(acted(&s), [keys[0].clone(), keys[2].clone()], "chosen rows stay");
    s.shutdown();
}

/// Doc 11 §8.4 rules 7 to 10 on ports closed before their plug was made: the ports close without a part and the toast
/// says why; Propose fittings…, with one row marked by a click, takes every closed port, with the plugs that fit first
/// and a plug of one's own, and sets them in one step; with several tubes marked it takes those alone and says so.
#[test]
fn propose_fittings_gives_the_closed_ports_their_plugs() {
    let tmp = Tmp::new("tube-propose-plugs");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    // The ports of one spare valve, closed as a project made before has them.
    let ports: Vec<_> = (tables(&s).cps.iter())
        .filter(|c| c.closed && c.label.contains("-201K1-Q3:"))
        .map(|c| (c.function, c.idx))
        .collect();
    assert_eq!(ports.len(), 2, "both working ports");
    for (function, idx) in ports {
        let plug = json!({"function": function.to_string(), "idx": idx, "closure": {"kind": "plug"}});
        done(&mut s, "command.run", json!({"cmd": "fluid.port.close", "params": plug}));
    }
    done(&mut s, "navigator.show", json!({"kind": "tubes"}));
    let keys: Vec<String> = (s.nav(NavKind::Tubes).and_then(|n| n.table()).unwrap().nodes.iter())
        .map(|n| n.key.clone())
        .take(2)
        .collect();
    done(&mut s, "navigator.select", json!({"kind": "tubes", "keys": keys}));
    done(&mut s, "fluid.propose_fittings", json!({}));
    let Some(Dialog::Fluid(FluidDialog::ProposeFittings(card))) = s.dialog() else {
        panic!("the preview: {:?}", s.dialog());
    };
    assert!(card.sentence.contains("Only the 2 marked tubes"), "{}", card.sentence);
    assert!(card.rows.iter().all(|r| !r.plug));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "navigator.select", json!({"kind": "tubes", "keys": [keys[0]]}));
    done(&mut s, "fluid.propose_fittings", json!({}));
    let Some(Dialog::Fluid(FluidDialog::ProposeFittings(card))) = s.dialog() else {
        panic!("the preview: {:?}", s.dialog());
    };
    assert!(
        (card.sentence).contains("2 closed ports get a plug: 2 × plug for a 6 mm push-in port."),
        "{}",
        card.sentence
    );
    let at = card.rows.iter().position(|r| r.plug).expect("the plugs' row");
    assert_eq!(card.rows[at].offers[0].number, "EW-GEN-STP-2");
    for i in (0..at).map(|i| i + 1) {
        done(&mut s, "fluid.propose_fittings", json!({"group": i, "part": ""}));
    }
    let steps = s.recorded_commands().len();
    done(&mut s, "fluid.propose_fittings", json!({"apply": true}));
    assert_eq!(toast(&s), "2 plugs set.");
    assert_eq!(s.recorded_commands().len(), steps + 1, "one undo step");
    done(&mut s, "fluid.propose_fittings", json!({}));
    let Some(Dialog::Fluid(FluidDialog::ProposeFittings(card))) = s.dialog() else {
        panic!("the preview: {:?}", s.dialog());
    };
    assert!(card.rows.iter().all(|r| !r.plug), "each has its plug now");
    s.shutdown();
}

/// A tube end at a port that takes the tube itself needs no fitting and says so in its Fitting cell, so that nothing
/// needed does not read as a fitting forgotten (the sample's bulkhead fittings are push-in). An end that wants a
/// fitting stays empty: the Fitting cell test above, and the sample's silencers, whose fitting Propose fittings… leaves
/// to a person.
#[test]
fn a_push_in_port_says_in_its_fitting_cell_that_it_needs_none() {
    let tmp = Tmp::new("tube-push-in");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut s, "navigator.show", json!({"kind": "tubes"}));
    // The sample's ends: every end at a port has its fitting or the words, or the proposal says why it proposes none.
    let ends = |side: &str| cells(&s, side);
    let (from, to) = (ends("from"), ends("to"));
    let (a, b) = (ends("fitting_a"), ends("fitting_b"));
    let rows: Vec<(&String, &String)> = from.iter().zip(&a).chain(to.iter().zip(&b)).collect();
    assert!(
        rows.iter().any(|(_, f)| *f == "push-in port"),
        "the bulkhead fittings' ends say it"
    );
    assert!(
        rows.iter().any(|(_, f)| f.starts_with("EW-")),
        "a fitted end keeps its number"
    );
    let blank: Vec<&String> = (rows.iter())
        .filter(|(e, f)| f.is_empty() && *e != "tee")
        .map(|(e, _)| *e)
        .collect();
    done(&mut s, "fluid.propose_fittings", json!({}));
    let Some(Dialog::Fluid(FluidDialog::ProposeFittings(card))) = s.dialog() else {
        panic!("the preview: {:?}", s.dialog());
    };
    let unsaid: Vec<_> = (blank.iter())
        .filter(|e| !card.not_proposed.iter().any(|line| line.contains(e.as_str())))
        .collect();
    assert!(unsaid.is_empty(), "a blank end is never unsaid: {unsaid:?}");
}

/// The words of a push-in port's Fitting cell are no part number: in a file read back, in any language the table is
/// written in, they read as no fitting and take off the one set there.
#[test]
fn a_fitting_cell_reads_the_push_in_words_of_a_file_as_no_fitting() {
    let tmp = Tmp::new("tube-push-in-words");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut s, "navigator.show", json!({"kind": "tubes"}));
    done(&mut s, "navigator.table", json!({"kind": "tubes", "on": true}));
    done(&mut s, "ui.focus", json!({"area": "navigator", "kind": "tubes"}));
    let at = (cells(&s, "fitting_a").iter())
        .position(|c| c == "push-in port")
        .expect("a tube from a push-in port");
    let tag = cells(&s, "tag")[at].clone();
    let row = s.nav(NavKind::Tubes).and_then(|n| n.table()).unwrap().nodes[at]
        .key
        .clone();
    let number = "EW-GEN-FIT-6";
    for words in ["push-in port", "steekaansluiting"] {
        done(
            &mut s,
            "table.edit",
            json!({"kind": "tubes", "row": row, "column": "fitting_a"}),
        );
        done(&mut s, "table.input", json!({"kind": "tubes", "text": number}));
        done(&mut s, "table.commit", json!({"kind": "tubes"}));
        assert_eq!(cells(&s, "fitting_a")[at], number);
        let file = tmp.0.join(format!("{words}.csv"));
        let path = file.to_str().unwrap();
        done(
            &mut s,
            "navigator.export_table",
            json!({"path": path, "preset": "excel-en"}),
        );
        let lines: Vec<String> = (std::fs::read_to_string(&file).unwrap().split_inclusive('\n'))
            .map(|l| match l.contains(&format!(",{tag},")) {
                true => l.replacen(number, words, 1),
                false => l.to_owned(),
            })
            .collect();
        std::fs::write(&file, lines.concat()).unwrap();
        done(&mut s, "navigator.import_table", json!({"path": path}));
        let card = s.describe();
        assert!(
            card.contains(".csv\" changed 1 kept 0 conflicts 0 refused 0 "),
            "{card}"
        );
        done(&mut s, "preview.apply", json!({}));
        assert_eq!(cells(&s, "fitting_a")[at], "push-in port", "{words}");
    }
    s.shutdown();
}

/// Rule 8 on the sample, whose ports its starter parts describe: the bulkhead fittings take the tube themselves (push-in
/// 6 mm), the valve terminal's supply and exhausts are threaded, so their ends are proposed, and Not proposed names the
/// two silencers alone, which screw into a port themselves: the sample has no fitting at them.
#[test]
fn propose_fittings_on_the_sample_leaves_no_port_without_its_data() {
    let tmp = Tmp::new("tube-propose-sample");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut s, "fluid.propose_fittings", json!({}));
    let Some(Dialog::Fluid(FluidDialog::ProposeFittings(card))) = s.dialog() else {
        panic!("the preview: {:?}", s.dialog());
    };
    assert_eq!(
        card.not_proposed,
        [
            "-201X2:1, -201X3:1: they screw into a port themselves; draw each on its port, or choose their fittings in \
             the Tube table."
        ]
    );
}
