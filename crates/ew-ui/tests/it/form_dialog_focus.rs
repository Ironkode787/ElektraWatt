// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fixes in the form dialogs and the strip editor:
//!
//! - F1 (doc 16a §6.12): every form dialog the shell opens, listed from `ew-viewmodel`'s source, takes its first focus
//!   on its first text field, else on its Primary, which shows its focus ring; Enter on a fresh form submits it or is
//!   refused with its reason in the form, and never toggles a check box.
//! - F2: the strip editor opens a strip without a tag yet by its ID, never by a filter built from
//!   its placeholder tag, and no text of the window holds that tag.

use crate::support;

use std::collections::BTreeSet;
use std::path::Path;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_testdir::{RELEASE_MIN, copy_dir};
use ew_ui::app::App;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use ew_viewmodel::strings;
use serde_json::{Value, json};
use support::{Scripted, Tmp, dispatch, harness, on_sample, settle, wait_for_page};

const VIEWMODEL_SRC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ew-viewmodel/src");
/// The date the window passes to a revision action.
const DATE: &str = "2026-10-30";

/// Every `.rs` file under `dir`, recursively, with its text.
fn sources(dir: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(Result::unwrap).collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for e in entries {
        let path = e.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(std::fs::read_to_string(&path).unwrap());
        }
    }
}

/// The string the `const NAME: &str = "…";` nearest above line `at` of `lines` gives `name` (a function's own
/// `const ACTION` shadows another function's), else one anywhere in the file.
fn const_value(lines: &[&str], at: usize, name: &str) -> Option<String> {
    let value = |l: &&str| -> Option<String> {
        let rest = l.split_once(&format!("const {name}: &str = \""))?.1;
        Some(rest.split_once('"')?.0.to_owned())
    };
    lines[..at]
        .iter()
        .rev()
        .find_map(value)
        .or_else(|| lines.iter().find_map(value))
}

/// The action an `action` expression at line `at` names: a string literal or a `const` of the same file.
fn action_of(lines: &[&str], at: usize, expr: &str) -> Option<String> {
    let expr = expr.trim().trim_end_matches([',', ')']).trim();
    if let Some(lit) = expr.strip_prefix('"') {
        return Some(lit.trim_end_matches('"').to_owned());
    }
    (!expr.is_empty() && expr.chars().all(|c| c.is_ascii_uppercase() || c == '_'))
        .then(|| const_value(lines, at, expr))
        .flatten()
}

/// The actions of every form dialog `ew-viewmodel` opens, read from its source: each `FormDialog { action: … }`, each
/// creation `Spec { action: … }` (whose `dialog` builds the form) and each `open_revision_form(<action>, …)`.
pub(crate) fn form_actions() -> BTreeSet<String> {
    let mut texts = Vec::new();
    sources(Path::new(VIEWMODEL_SRC), &mut texts);
    let mut out = BTreeSet::new();
    for text in &texts {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        for (i, line) in lines.iter().enumerate() {
            let builds =
                (line.ends_with("FormDialog {") && !line.contains("struct ") && !line.contains("fn "))
                    || line.ends_with("= Spec {");
            if builds {
                // `action` is the struct's first field; `action: self.action` and `action,` are the shared builders,
                // whose actions the specs and the callers give.
                if let Some(expr) = lines.get(i + 1).and_then(|l| l.strip_prefix("action: "))
                    && let Some(a) = action_of(&lines, i, expr)
                {
                    out.insert(a);
                }
            }
            if let Some(rest) = line.strip_prefix("self.open_revision_form(") {
                let expr = if rest.is_empty() { lines[i + 1] } else { rest };
                if let Some(a) = action_of(&lines, i, expr) {
                    out.insert(a);
                }
            }
        }
    }
    out
}

fn goto(h: &mut Harness<'_, App>, folio: &str) {
    dispatch(h, "page.goto", json!({ "folio": folio }));
    settle(h);
    wait_for_page(h);
    settle(h);
}

/// The window's shell on its own: opens `dir`, runs `actions`, shuts down.
fn person(tmp: &Tmp, dir: &Path, actions: &[(&str, Value)]) {
    let mut s = ShellModel::new(Mode::Gui, tmp.config());
    for (action, params) in
        std::iter::once(&("file.open", json!({ "dir": dir.to_string_lossy() }))).chain(actions)
    {
        assert_eq!(s.dispatch(action, params), Outcome::Done, "{action} {params}");
    }
    s.shutdown();
}

/// Checks, as [`check_form`] does, every form of `listed` that `checked` lacks and that opens here from no parameters;
/// a form that needs a stage (a selection, a finding, another project) is left to the test's own steps.
fn check_plain_forms(h: &mut Harness<'_, App>, listed: &BTreeSet<String>, checked: &mut BTreeSet<String>) {
    let home = h.state().shell().current_folio().map(str::to_owned);
    for action in listed {
        if checked.contains(action) {
            continue;
        }
        let _ = h.state_mut().shell_mut().dispatch(action, &json!({}));
        let opened =
            matches!(h.state().shell().dialog(), Some(Dialog::Form(f)) if f.action == action.as_str());
        // A form that opened is drawn and walked once, by `check_form`; what another action shows is walked here.
        if !opened {
            settle(h);
        }
        let shell = h.state_mut().shell_mut();
        for _ in 0..3 {
            let _ = shell.dispatch("ui.dismiss", &Value::Null);
        }
        if opened {
            checked.insert(check_form(h, action, json!({})));
            // A form that makes a report page (such as report_block.new) switches the window there; return to the
            // drawing page so later drawing-tool forms (such as tool.place_terminal) are still checked.
            if let Some(folio) = home.as_deref()
                && h.state().shell().current_folio() != Some(folio)
            {
                goto(h, folio);
            }
        } else {
            settle(h);
        }
    }
}

/// Opens the form of `action` with `params` and checks it: the first focus is the first text field, else
/// the Primary; Enter submits it or is refused with its reason in the form, and toggles no check box. Closes what it
/// left open (the form, a card). Returns the action, for the tally.
#[track_caller]
fn check_form(h: &mut Harness<'_, App>, action: &str, params: Value) -> String {
    let bare = params == json!({});
    dispatch(h, action, params);
    settle(h);
    let Some(Dialog::Form(form)) = h.state().shell().dialog().cloned() else {
        panic!("{action}: no form: {:?}", h.state().shell().dialog());
    };
    assert_eq!(form.action, action);
    // An action that asks when it is given nothing says so with "…" (doc 16a §8 item 8).
    if let (true, Some(meta)) = (bare, ew_viewmodel::actions::find(action)) {
        let label = meta.label();
        assert!(
            label.ends_with('…'),
            "{action} asks with a form, so its label \"{label}\" ends with …"
        );
    }
    let primary = ew_viewmodel::dialogs::spec(&Dialog::Form(form.clone()), h.state().shell())
        .primary
        .label;
    match form.fields.iter().find(|f| form.shows(&f.name) && f.is_text()) {
        Some(first) => {
            let label = strings::text(first.label_key);
            assert!(h.ctx.text_edit_focused(), "{action}: a text field has the focus");
            let focused = h
                .get_all_by_role(egui::Role::TextInput)
                .find(|n| n.accesskit_node().is_focused())
                .unwrap_or_else(|| panic!("{action}: no focused text field"));
            assert_eq!(
                focused.accesskit_node().label().as_deref(),
                Some(label),
                "{action}: the first text field has the first focus"
            );
        }
        None => {
            let node = support::off_chrome(h, &primary).unwrap_or_else(|| panic!("{action}: {primary}"));
            assert!(
                node.accesskit_node().is_focused(),
                "{action}: the Primary {primary} has the first focus"
            );
        }
    }
    let toggles = |f: &ew_viewmodel::shell::FormDialog| -> Vec<String> {
        f.fields
            .iter()
            .filter(|x| x.is_toggle())
            .map(|x| x.value.clone())
            .collect()
    };
    let unsaved = h.state().shell().is_dirty();
    h.key_press(Key::Enter);
    settle(h);
    if let Some(Dialog::Form(after)) = h.state().shell().dialog()
        && after.action == action
    {
        // A release refused for unsaved changes offers Save and continue: Enter saves and opens it again.
        let saved = unsaved && !h.state().shell().is_dirty();
        assert!(
            saved
                || after
                    .error
                    .as_ref()
                    .and_then(ew_viewmodel::strings::Kept::words)
                    .is_some_and(|e| !e.is_empty()),
            "{action}: Enter neither submitted the form nor said why"
        );
        assert_eq!(toggles(after), toggles(&form), "{action}: no check box toggled");
        // The refusal's line above the footer leaves the focus where it was: the Primary pressed keeps it.
        if !saved && !form.fields.iter().any(|f| form.shows(&f.name) && f.is_text()) {
            assert!(
                support::off_chrome(h, &primary).is_some_and(|n| n.accesskit_node().is_focused()),
                "{action}: the Primary {primary} keeps the focus after the refusal"
            );
        }
    }
    let shell = h.state_mut().shell_mut();
    while shell.dialog().is_some() {
        assert_eq!(shell.dispatch("ui.dismiss", &Value::Null), Outcome::Done);
    }
    if shell.property_grid().card().is_some() {
        let _ = shell.dispatch("preview.cancel", &json!({}));
    }
    settle(h);
    action.to_owned()
}

/// Every form dialog of the shell, listed from the source, takes its first focus on its first text field,
/// else on its Primary (doc 16a §6.12), and Enter on the fresh form submits it or is refused with its reason,
/// toggling no check box. Renumber devices… (no text field, two check boxes) opened on "Include frozen
/// tags" before: the first Enter toggled it, silently.
#[test]
fn every_form_dialog_focuses_its_first_text_field_or_its_primary() {
    let listed = form_actions();
    for known in ["devices.renumber", "page.new", "revision.approve", "macros.save"] {
        assert!(
            listed.contains(known),
            "the source scan finds {known}: {listed:?}"
        );
    }
    let mut checked = BTreeSet::new();
    let tmp = Tmp::new();

    // The sample: the creation, renumber, macro and waiver forms, then the layout set-up forms on the panel page.
    let mut h = on_sample(&tmp, "102");
    // A finding to waive.
    support::crossing_tubes(&mut h);
    // Save as macro… of what is selected: the wires of folio 102.
    let tables = &h.state().shell().canvas().expect("folio 102").page().tables;
    let ids: Vec<String> = tables.connections.iter().map(|c| c.id.to_string()).collect();
    assert!(!ids.is_empty(), "{} reps, {} wires", tables.reps.len(), ids.len());
    dispatch(&mut h, "select.set", json!({ "ids": ids }));
    checked.insert(check_form(&mut h, "macros.save", json!({})));
    dispatch(&mut h, "select.set", json!({ "ids": [] }));
    dispatch(&mut h, "messages.show", json!({ "on": true }));
    settle(&mut h);
    let finding = h
        .state()
        .shell()
        .nav(NavKind::Messages)
        .and_then(|n| n.table())
        .and_then(|t| t.nodes.iter().find(|n| n.role == NavRole::Finding).cloned())
        .expect("a finding");
    dispatch(
        &mut h,
        "navigator.row",
        json!({ "kind": "messages", "key": finding.key }),
    );
    checked.insert(check_form(&mut h, "messages.waive", json!({})));
    dispatch(&mut h, "messages.show", json!({ "on": false }));
    // New terminal strip…'s form opens by its own parameter (bare, the action makes a strip).
    checked.insert(check_form(&mut h, "strip.new", json!({ "dialog": true })));
    // Spacing… with two terminals of one row selected (folio 102's -X1021).
    goto(&mut h, "102");
    let tables = &h.state().shell().canvas().expect("folio 102").page().tables;
    let first = tables.reps.iter().find(|r| r.terminal).expect("a terminal");
    let row: Vec<String> = tables
        .reps
        .iter()
        .filter(|r| r.terminal && r.pos.1 == first.pos.1)
        .take(2)
        .map(|r| r.id.to_string())
        .collect();
    dispatch(&mut h, "select.set", json!({ "ids": row }));
    checked.insert(check_form(&mut h, "terminals.spacing", json!({})));
    dispatch(&mut h, "select.set", json!({ "ids": row }));
    checked.insert(check_form(&mut h, "terminal.to_strip", json!({})));
    dispatch(&mut h, "select.set", json!({ "ids": [] }));
    // Add accessory… in the strip editor on -X1021 (its cursor on the first row).
    dispatch(&mut h, "strip.edit", json!({ "strip": "-X1021" }));
    settle(&mut h);
    checked.insert(check_form(&mut h, "strip.add_accessory", json!({})));
    // Wire colours and sizes… asks only in a project with a profile and no table yet: the sample's table (page 3) goes
    // first, as a person deletes it on its row of the Blocks navigator.
    dispatch(&mut h, "navigator.show", json!({"kind": "blocks"}));
    let table = h
        .state()
        .shell()
        .nav(NavKind::Blocks)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.role == NavRole::ReportBlock && n.cells[2] == "3")
                .map(|n| n.key.clone())
        })
        .expect("the sample's wire colour and size table");
    dispatch(
        &mut h,
        "navigator.select",
        json!({"kind": "blocks", "keys": [table]}),
    );
    dispatch(&mut h, "navigator.delete", json!({"kind": "blocks"}));
    dispatch(&mut h, "preview.apply", json!({}));
    checked.insert(check_form(&mut h, "report_block.wire_standard", json!({})));
    goto(&mut h, "102");
    // Every form that opens here from no parameters (New page…, New section…, the renumber forms, New cable…): the
    // source's forms are walked, so a new plain form needs no line in this test.
    check_plain_forms(&mut h, &listed, &mut checked);
    // Edit section… of the sample's first section.
    checked.insert(check_form(&mut h, "section.edit", json!({ "number": 1 })));
    // Connect cores… and Cable… with a wire of the page selected.
    goto(&mut h, "102");
    let wire = h
        .state()
        .shell()
        .canvas()
        .expect("folio 102")
        .page()
        .tables
        .connections[0]
        .id
        .to_string();
    dispatch(&mut h, "select.set", json!({ "ids": [wire] }));
    checked.insert(check_form(&mut h, "cable.connect_cores", json!({})));
    // Cable… with the same wire selected.
    checked.insert(check_form(&mut h, "cable.from_wires", json!({})));
    // A bus line's Cable form, on the sample's PROFIBUS line of folio 105.
    goto(&mut h, "105");
    let line = h
        .state()
        .shell()
        .canvas()
        .expect("folio 105")
        .page()
        .tables
        .connections
        .iter()
        .find(|c| c.kind == "bus")
        .expect("the PROFIBUS line")
        .id
        .to_string();
    dispatch(&mut h, "select.set", json!({ "ids": [line] }));
    checked.insert(check_form(&mut h, "bus.cable", json!({})));
    goto(&mut h, "102");
    dispatch(&mut h, "select.set", json!({ "ids": [wire] }));
    // Mark incoming supply… with an interruption point of folio 103 selected.
    goto(&mut h, "103");
    let point = h
        .state()
        .shell()
        .canvas()
        .expect("folio 103")
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.ip.as_ref().is_some_and(|ip| !ip.external))
        .expect("an interruption point")
        .id
        .to_string();
    dispatch(&mut h, "select.set", json!({ "ids": [point] }));
    checked.insert(check_form(&mut h, "ip.supply_in", json!({})));
    // The PLC navigator rows' settings forms, each for its row's record.
    dispatch(&mut h, "rail.show", json!({"pane": "plc"}));
    settle(&mut h);
    let record = |h: &Harness<'_, App>, role: NavRole| {
        h.state()
            .shell()
            .nav(NavKind::Plc)
            .and_then(|n| n.table())
            .and_then(|t| {
                t.nodes
                    .iter()
                    .find(|n| n.role == role)
                    .map(|n| n.records[0].to_string())
            })
            .expect("a PLC row")
    };
    for (action, param, role) in [
        ("plc.symbol_policy", "config", NavRole::ConfigProject),
        ("plc.module_safety", "module", NavRole::Module),
        ("plc.channel_settings", "channel", NavRole::Channel),
    ] {
        let id = record(&h, role);
        checked.insert(check_form(&mut h, action, json!({ param: id })));
    }
    // Fluid ▸ Valve terminal… on a fluid page while a terminal made as a station is drawn on none.
    dispatch(&mut h, "plc.new_station", json!({}));
    dispatch(&mut h, "plc.rack_set", json!({"head": "EW-GEN-VTM-1"}));
    dispatch(&mut h, "plc.rack_create", json!({}));
    dispatch(&mut h, "ui.dismiss", json!({}));
    goto(&mut h, "201");
    checked.insert(check_form(&mut h, "fluid.valve_terminal", json!({})));
    dispatch(&mut h, "ui.dismiss", json!({}));
    // Add sensors… on -201M1 (Enter adds its two), then Draw on an electrical page… of the first and Plug into an
    // input… of the second, from the Actuator table row's menu; the sample's own two sensors of -201M1 deleted first.
    dispatch(
        &mut h,
        "select.set",
        json!({"refs": ["tag:-201B1", "tag:-201B2"]}),
    );
    let own: Vec<String> = (h.state().shell().selection().items.iter())
        .map(|i| i.0.to_string())
        .collect();
    dispatch(&mut h, "fluid.delete_sensor", json!({ "sensors": own }));
    dispatch(&mut h, "navigator.show", json!({"kind": "actuators"}));
    let actuator_row = |h: &Harness<'_, App>| {
        h.state()
            .shell()
            .nav(NavKind::Actuators)
            .and_then(|n| n.table())
            .and_then(|t| t.nodes.iter().find(|n| n.label == "+FLD-201M1").cloned())
            .expect("the row of -201M1")
    };
    let m1 = actuator_row(&h).records[0].to_string();
    checked.insert(check_form(
        &mut h,
        "fluid.add_sensors",
        json!({ "actuators": [m1] }),
    ));
    let menu = ew_viewmodel::command_bar::navigator_row_menu(
        h.state().shell(),
        NavKind::Actuators,
        &actuator_row(&h),
    );
    let sensors = (menu.iter())
        .find(|i| i.id == "fluid.draw_sensor")
        .map(|i| i.params["sensors"].clone())
        .expect("Draw on an electrical page… of -201M1's sensors");
    checked.insert(check_form(
        &mut h,
        "fluid.draw_sensor",
        json!({ "sensors": [sensors[0]] }),
    ));
    dispatch(&mut h, "tool.select", json!({}));
    goto(&mut h, "201");
    checked.insert(check_form(
        &mut h,
        "fluid.plug_sensor",
        json!({ "sensors": [sensors[1]] }),
    ));
    // Draw the plug… and Draw solenoid 14… from the fluid page: the page they are drawn on is asked, for a
    // multipin terminal and a stand-alone valve placed on a new fluid page, by their menus' entries.
    dispatch(
        &mut h,
        "page.new",
        json!({"folio": "995", "type": "fluid", "title": "Fluid"}),
    );
    goto(&mut h, "995");
    for (part, at) in [("EW-GEN-VTP-1", (40.0, 40.0)), ("EW-GEN-VLV-1", (40.0, 120.0))] {
        dispatch(&mut h, "place.pick", json!({ "part": part, "template": 0 }));
        let at = json!({ "x_mm": at.0, "y_mm": at.1 });
        dispatch(&mut h, "canvas.press", at.clone());
        dispatch(&mut h, "canvas.release", at);
        dispatch(&mut h, "ui.dismiss", json!({}));
        dispatch(&mut h, "ui.dismiss", json!({}));
        settle(&mut h);
    }
    let reps: Vec<String> = (h.state().shell().canvas().expect("folio 995").page().tables.reps)
        .iter()
        .map(|r| r.id.to_string())
        .collect();
    for action in ["fluid.draw_plug", "fluid.draw_solenoid"] {
        // The form's primary draws on the page it names: back to the fluid page each time.
        let _ = h.state_mut().shell_mut().dispatch("ui.dismiss", &json!({}));
        goto(&mut h, "995");
        let params = reps
            .iter()
            .find_map(|rep| {
                dispatch(&mut h, "select.set", json!({ "ids": [rep] }));
                let menu = ew_viewmodel::command_bar::canvas_menu(
                    h.state().shell(),
                    ew_viewmodel::command_bar::MenuSpot::Object,
                    None,
                );
                menu.into_iter().find(|i| i.id == action).map(|i| i.params)
            })
            .unwrap_or_else(|| panic!("{action} on a symbol of folio 995"));
        checked.insert(check_form(&mut h, action, params));
        let _ = h.state_mut().shell_mut().dispatch("ui.dismiss", &json!({}));
    }
    dispatch(&mut h, "select.set", json!({ "ids": [] }));
    // Put a station on this page… on a bus page while a station with a bus interface is drawn on none.
    dispatch(&mut h, "plc.new_station", json!({}));
    dispatch(
        &mut h,
        "plc.rack_set",
        json!({"kind": "cpu", "head": "EW-GEN-CPU-2"}),
    );
    dispatch(&mut h, "plc.rack_create", json!({}));
    dispatch(&mut h, "ui.dismiss", json!({}));
    dispatch(
        &mut h,
        "page.new",
        json!({"folio": "990", "type": "bus_topology", "title": "Bus"}),
    );
    goto(&mut h, "990");
    checked.insert(check_form(&mut h, "bus.put_station", json!({})));
    dispatch(&mut h, "ui.dismiss", json!({}));
    dispatch(&mut h, "navigator.show", json!({"kind": "devices"}));
    settle(&mut h);
    let device = h
        .state()
        .shell()
        .nav(NavKind::Devices)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.role == NavRole::Device)
                .map(|n| n.key.clone())
        })
        .expect("a device row");
    // Set location… on a layout page offers the devices drawn without a location: a push-button on a page made
    // without one (`page.create` gives what it is given; New page would take the open page's +CAB).
    dispatch(
        &mut h,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 989, "kind": "multi_line", "title": "Field"}}),
    );
    goto(&mut h, "989");
    dispatch(
        &mut h,
        "place.pick",
        json!({ "part": "EW-GEN-PB-1", "template": 0 }),
    );
    let at = json!({ "x_mm": 40.0, "y_mm": 40.0 });
    dispatch(&mut h, "canvas.press", at.clone());
    dispatch(&mut h, "canvas.release", at);
    dispatch(&mut h, "ui.dismiss", json!({}));
    dispatch(&mut h, "ui.dismiss", json!({}));
    settle(&mut h);
    let func = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find_map(|r| r.functions.first().copied())
        .expect("a placed function")
        .to_string();
    checked.insert(check_form(
        &mut h,
        "cp.rename",
        json!({ "function": func, "idx": 0 }),
    ));
    // Create enclosure on a page that does not draw the location's enclosure: 902 draws it, so nothing is left to do.
    goto(&mut h, "101");
    checked.insert(check_form(&mut h, "layout.enclosure_new", json!({})));
    goto(&mut h, "902");
    for action in [
        "layout.auto_fill_rail",
        "layout.feature_add",
        "layout.locate_devices",
    ] {
        checked.insert(check_form(&mut h, action, json!({})));
    }
    // Location… on a marked Devices row.
    dispatch(
        &mut h,
        "navigator.mark",
        json!({"kind": "devices", "key": device}),
    );
    checked.insert(check_form(&mut h, "devices.set_location", json!({})));
    // List columns… and Custom rows… on a page of a list.
    dispatch(&mut h, "ui.dismiss", json!({}));
    goto(&mut h, "903");
    for action in ["report_block.columns", "report_block.rows"] {
        checked.insert(check_form(&mut h, action, json!({})));
        dispatch(&mut h, "ui.dismiss", json!({}));
    }
    // A field of the project's own: its Rename….
    dispatch(&mut h, "field.new", json!({"name": "Order number"}));
    checked.insert(check_form(&mut h, "field.rename", json!({"key": "order_number"})));
    dispatch(&mut h, "ui.dismiss", json!({}));
    // Use the frames of a template…: a template in the list (a copy of the release fixture).
    let template = tmp.0.join("template");
    copy_dir(Path::new(RELEASE_MIN), &template);
    dispatch(
        &mut h,
        "templates.add",
        json!({"dir": template.to_string_lossy()}),
    );
    dispatch(&mut h, "ui.dismiss", json!({}));
    checked.insert(check_form(&mut h, "frame.adopt", json!({})));
    dispatch(&mut h, "ui.dismiss", json!({}));
    // The company standard's forms, whose value Enter sets at once.
    for action in [
        "project.size_profile",
        "project.colour_profile",
        "project.numbering",
    ] {
        checked.insert(check_form(&mut h, action, json!({})));
    }
    // Project structure dialogs (merge, delete, move_layout).
    dispatch(&mut h, "structure.show", json!({}));
    settle(&mut h);
    let space_id = h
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
        json!({ "kind": "location", "designation": "+TMP1" }),
    );
    dispatch(
        &mut h,
        "structure.new",
        json!({ "kind": "location", "designation": "+TMP2" }),
    );
    checked.insert(check_form(&mut h, "structure.merge", json!({ "from": "+TMP1" })));
    checked.insert(check_form(&mut h, "structure.delete", json!({ "node": "+TMP2" })));
    checked.insert(check_form(
        &mut h,
        "structure.move_layout",
        json!({ "space": space_id }),
    ));
    h.state_mut().shell_mut().shutdown();
    drop(h);

    // The tutorial's QElectroTech file, imported: What it is… of one of its elements.
    let qet = tmp.0.join("lamp-circuit.qet");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/book/src/tutorials/files/lamp-circuit.qet"
        ),
        &qet,
    )
    .unwrap();
    let dir = tmp.0.join("lamp-circuit.ew");
    let mut s = ShellModel::new(Mode::Gui, tmp.config());
    let from = json!({ "file": qet.to_string_lossy(), "dir": dir.to_string_lossy() });
    assert_eq!(s.dispatch("file.import_qet", &from), Outcome::Done);
    assert!(s.wait_jobs().is_empty());
    let create = json!({ "confirm": true });
    assert_eq!(s.dispatch("file.import_qet_apply", &create), Outcome::Done);
    s.shutdown();
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    wait_for_page(&mut h);
    let reps: Vec<String> = {
        let canvas = h.state().shell().canvas().expect("the imported page");
        let reps = canvas.page().tables.reps.iter().filter(|r| r.device.is_some());
        reps.map(|r| r.id.to_string()).collect()
    };
    for rep in reps {
        dispatch(&mut h, "select.set", json!({ "ids": [rep] }));
        if h.state().shell().element_link().is_some() {
            checked.insert(check_form(&mut h, "symbol.set_function", json!({})));
            break;
        }
    }
    h.state_mut().shell_mut().shutdown();
    drop(h);

    // The release fixture (one open revision V1.0): Approve, Release (blocked), Set author; then, released by the
    // person at the window, Withdraw.
    let dir = tmp.0.join("release-min");
    copy_dir(Path::new(RELEASE_MIN), &dir);
    let mut h = harness(&tmp, Scripted::default(), Some(dir.clone()));
    settle(&mut h);
    for action in ["revision.approve", "revision.release", "revision.set_author"] {
        checked.insert(check_form(&mut h, action, json!({})));
    }
    dispatch(
        &mut h,
        "revision.approve",
        json!({ "role": "checker", "typed": "V1.0", "date": DATE, "confirm": true }),
    );
    dispatch(
        &mut h,
        "revision.release",
        json!({ "typed": "V1.0", "date": DATE, "confirm": true }),
    );
    settle(&mut h);
    checked.insert(check_form(&mut h, "revision.withdraw", json!({})));
    h.state_mut().shell_mut().shutdown();
    drop(h);

    // An incomplete release beside a fresh copy: the archive of a released copy, offered when the project opens.
    let fresh = tmp.0.join("fresh").join("release-min");
    let other = tmp.0.join("other").join("release-min");
    copy_dir(Path::new(RELEASE_MIN), &fresh);
    let approve = json!({ "role": "checker", "typed": "V1.0", "date": DATE, "confirm": true });
    person(&tmp, &fresh, &[("revision.approve", approve)]);
    copy_dir(&fresh, &other);
    let release = json!({ "typed": "V1.0", "date": DATE, "confirm": true });
    person(&tmp, &other, &[("revision.release", release)]);
    let archive = |d: &Path| {
        d.parent()
            .unwrap()
            .join("release-min.ew-archive")
            .join("V1.0.ewarchive")
    };
    std::fs::create_dir_all(archive(&fresh).parent().unwrap()).unwrap();
    std::fs::copy(archive(&other), archive(&fresh)).unwrap();
    let mut h = harness(&tmp, Scripted::default(), Some(fresh));
    settle(&mut h);
    assert!(
        matches!(h.state().shell().dialog(), Some(Dialog::Form(f)) if f.action == "revision.incomplete"),
        "the incomplete release is offered at open"
    );
    // Offered at open: the check opens it again through its action.
    h.state_mut().shell_mut().dispatch("ui.dismiss", &Value::Null);
    settle(&mut h);
    checked.insert(check_form(&mut h, "revision.incomplete", json!({})));
    h.state_mut().shell_mut().shutdown();

    // This is the census of the creation forms.
    assert_eq!(
        crate::census::form_problems(&checked, &listed),
        Vec::<String>::new(),
        "every form dialog of the source is checked"
    );
}

/// Every AccessKit label and value of the window's last frame.
fn texts(h: &Harness<'_, App>) -> Vec<String> {
    h.root()
        .children_recursive()
        .flat_map(|n| [n.accesskit_node().label(), n.accesskit_node().value()])
        .flatten()
        .collect()
}

/// Edit ▸ Strip editor on a new strip without a terminal opens the table on that strip
/// by its ID: no filter text, its own rows (none, so the empty state "No terminals yet"), while the sample's other strips
/// have rows. No text of the window and no line of `ui.describe` holds the placeholder tag, in English or in Dutch; the
/// describe header names the strip in words. Before, the filter `strip:-?x?` showed with "Nothing matches".
#[test]
fn the_strip_editor_opens_a_strip_without_a_tag_by_its_id() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "strip.new", json!({}));
    dispatch(&mut h, "navigator.show", json!({ "kind": "strips" }));
    settle(&mut h);
    let key = h
        .state()
        .shell()
        .nav(NavKind::Strips)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.role == NavRole::Strip && n.label.contains('?'))
                .map(|n| n.key.clone())
        })
        .expect("the new strip's row");
    dispatch(&mut h, "navigator.row", json!({ "kind": "strips", "key": key }));
    dispatch(&mut h, "strip.edit", json!({}));
    settle(&mut h);
    for (language, header, empty, chip) in [
        (
            "en",
            "navigator \"Terminal strips\" kind strips view tree table sort \"Order\" ascending filter \"\" strip \"New \
             terminal strip \u{b7} no tag yet\" rows 0 showing 0 to 0",
            "No terminals yet",
            "Strip: New terminal strip \u{b7} no tag yet",
        ),
        (
            "nl",
            "navigator \"Klemmenstroken\" kind strips view tree table sort \"Order\" ascending filter \"\" strip \
             \"Nieuwe klemmenstrook \u{b7} nog geen kenmerk\" rows 0 showing 0 to 0",
            "Nog geen klemmen",
            "Strook: Nieuwe klemmenstrook \u{b7} nog geen kenmerk",
        ),
    ] {
        dispatch(&mut h, "view.language", json!({ "value": language }));
        settle(&mut h);
        settle(&mut h);
        let shell = h.state().shell();
        let nav = shell.nav(NavKind::Strips).expect("the strip editor");
        assert_eq!(nav.filter, "", "{language}: no filter text");
        assert!(nav.visible().is_empty(), "{language}: the strip's own rows, none");
        let describe = shell.describe();
        let line = describe
            .lines()
            .find(|l| l.contains(" kind strips "))
            .expect("the strip editor's header");
        assert_eq!(line, header, "{language}");
        let placeholder = |t: &str| {
            let t = t.to_lowercase();
            t.contains("?x?") || t.contains("x??")
        };
        assert!(!placeholder(&describe), "{language}: {describe}");
        // The scope shows in words in the filter row.
        assert!(
            h.query_all_by_label(chip).next().is_some(),
            "{language}: the filter row says {chip}"
        );
        assert!(
            h.query_all_by_label(empty).next().is_some(),
            "{language}: the empty state says {empty}"
        );
        let tagged: Vec<String> = texts(&h).into_iter().filter(|t| placeholder(t)).collect();
        assert!(tagged.is_empty(), "{language}: {tagged:?}");
    }
    // The sample's strips have rows, the editor showed the new strip alone. The scope's Clear ends it, and
    // so does Escape on the empty filter.
    let scoped = |h: &Harness<'_, App>| {
        let nav = h.state().shell().nav(NavKind::Strips).expect("the strip editor");
        (nav.scope_label().is_some(), nav.visible().is_empty())
    };
    dispatch(&mut h, "view.language", json!({ "value": "en" }));
    settle(&mut h);
    assert_eq!(scoped(&h), (true, true));
    support::off_chrome(&h, "Show every strip")
        .expect("the scope's Clear")
        .click();
    settle(&mut h);
    assert_eq!(scoped(&h), (false, false), "Clear: every strip's rows again");
    let chip = "Strip: New terminal strip \u{b7} no tag yet";
    assert!(h.query_all_by_label(chip).next().is_none());
    // Back to the tree, where the strip's row is, and the editor on it again.
    dispatch(
        &mut h,
        "navigator.table",
        json!({ "kind": "strips", "on": false }),
    );
    dispatch(&mut h, "navigator.row", json!({ "kind": "strips", "key": key }));
    dispatch(&mut h, "strip.edit", json!({}));
    dispatch(
        &mut h,
        "ui.focus",
        json!({ "area": "navigator", "kind": "strips" }),
    );
    settle(&mut h);
    assert_eq!(scoped(&h), (true, true));
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(scoped(&h), (false, false), "Escape on the empty filter");
    h.state_mut().shell_mut().shutdown();
}

/// Enter on a check box a form's Tab reached neither submits the form nor toggles the box, and the box
/// keeps the focus; Space still toggles it.
#[test]
fn enter_on_a_forms_check_box_does_nothing() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "devices.renumber", json!({}));
    settle(&mut h);
    let value = |h: &Harness<'_, App>| match h.state().shell().dialog() {
        Some(Dialog::Form(f)) => {
            assert_eq!(f.action, "devices.renumber");
            assert_eq!(f.error, None, "nothing submitted");
            f.fields
                .iter()
                .find(|x| x.name == "include_frozen")
                .map(|x| x.value.clone())
                .expect("Include frozen tags")
        }
        other => panic!("the form stays open: {other:?}"),
    };
    let label = strings::text(ew_viewmodel::key!("form-include-frozen"));
    let focused = |h: &Harness<'_, App>| {
        h.get_all_by_role(egui::Role::CheckBox)
            .any(|n| n.accesskit_node().is_focused() && n.accesskit_node().label().as_deref() == Some(label))
    };
    let mut tabs = 0;
    while !focused(&h) {
        tabs += 1;
        assert!(tabs <= 12, "Tab reaches Include frozen tags");
        h.key_press(Key::Tab);
        settle(&mut h);
    }
    let before = value(&h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(value(&h), before, "Enter toggles nothing");
    assert!(focused(&h), "the check box keeps the focus");
    h.key_press(Key::Space);
    settle(&mut h);
    assert_ne!(value(&h), before, "Space toggles it");
    h.state_mut().shell_mut().shutdown();
}
