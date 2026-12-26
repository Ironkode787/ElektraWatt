// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is placed is the part and the variant chosen (doc 07 §5.11.1): the variant chosen in the device browser stands
//! at the pointer and in the order list whatever window or tool stands between the choice and the click, for a starter
//! part and for a part and a variant of one's own.

use crate::common::{Tmp, click_at, done, failed, grid_point, refused, tables, toast};
use crate::parts_placed_as_made::{field, project_in};
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::ew_api::Session;
use ew_viewmodel::ew_api::output::{RowExport, Uuid, row_export};
use ew_viewmodel::shell::{Dialog, Mode, ShellModel};
use ew_viewmodel::tools::{OverlayItem, PickerMode, PickerRow};
use serde_json::json;

const TERMINAL: &str = "EW-GEN-TRM-1";
const BLUE: &str = "EW-GEN-TRM-1-BU";

/// The window on a new project with the page 101 of `kind` in front.
fn window(tmp: &Tmp, kind: &str) -> ShellModel {
    let mut s = project_in(tmp, Mode::Gui);
    page(&mut s, "101", kind);
    s
}

fn page(s: &mut ShellModel, folio: &str, kind: &str) {
    done(
        s,
        "page.new",
        json!({"folio": folio, "type": kind, "title": "Page"}),
    );
    done(s, "page.goto", json!({ "folio": folio }));
}

/// My own part `number`, made from the starter part `from`, with the variants `variants`: (key, name, number).
fn own(s: &mut ShellModel, from: &str, number: &str, variants: &[(&str, &str, &str)]) {
    done(s, "parts.open", json!({ "part": from }));
    done(s, "parts.own", json!({}));
    field(s, "manufacturer", "Walk");
    field(s, "part_number", number);
    for (i, (key, name, of)) in variants.iter().enumerate() {
        done(s, "parts.row", json!({"table": "variants"}));
        for (member, value) in [("key", key), ("name", name), ("part_number", of)] {
            field(s, &format!("variants[{i}].{member}"), value);
        }
    }
    done(s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "{number} saved: {:?}", s.dialog());
    while s.parts_place().is_some() {
        done(s, "parts.back", json!({}));
    }
}

/// The device browser on the row of part `number`.
fn browse(s: &mut ShellModel, number: &str) {
    done(s, "tool.place_part", json!({}));
    to_row(s, number);
}

fn to_row(s: &mut ShellModel, number: &str) {
    done(s, "picker.filter", json!({ "text": number }));
    let p = s.picker().expect("the browser");
    let row = (p.rows.iter())
        .position(|r| matches!(r, PickerRow::Part(i) if p.catalogue.parts[*i].part_number == number))
        .unwrap_or_else(|| panic!("no row {number}"));
    done(s, "picker.row", json!({ "to": row }));
}

/// Part `number` with the variant `variant` chosen in the device browser, and Place.
fn choose(s: &mut ShellModel, number: &str, variant: &str) {
    browse(s, number);
    done(s, "place.variant", json!({ "variant": variant }));
    done(s, "picker.choose", json!({}));
}

/// A click at grid point `k` of the page.
fn click(s: &mut ShellModel, k: (i64, i64)) {
    let p = grid_point(s, k);
    click_at(s, p);
}

/// What the armed tool says at the pointer at grid point `k`.
fn label(s: &mut ShellModel, k: (i64, i64)) -> String {
    let p = grid_point(s, k);
    crate::common::cursor(s, p);
    shown(s)
}

fn shown(s: &ShellModel) -> String {
    (s.tool_overlay().items.iter())
        .find_map(|i| match i {
            OverlayItem::Label { text, .. } => Some(text.clone()),
            _ => None,
        })
        .expect("the label at the pointer")
}

/// The order list of the project: how many of each part number starting with `start`, by number.
fn ordered(s: &mut ShellModel, tmp: &Tmp, start: &str) -> Vec<(String, String)> {
    done(s, "file.save", json!({}));
    let sample = tmp.sample_copy();
    let dir = if sample.exists() {
        sample
    } else {
        tmp.0.join("p.ew")
    };
    let (session, _) = Session::open_read_only(&dir, "test").expect("the project");
    let csv = row_export(&session.query(), &RowExport::Kind("order_list".to_owned()), None)
        .expect("the order list")
        .csv;
    let mut rows = csv.lines().map(cells);
    let head = rows.next().expect("its header");
    let column = |name: &str| {
        (head.iter().position(|h| h == name)).unwrap_or_else(|| panic!("no column {name}: {csv}"))
    };
    let (number, qty) = (column("Part number"), column("Qty"));
    let mut out: Vec<(String, String)> = rows
        .filter(|r| r.get(number).is_some_and(|n| n.starts_with(start)))
        .map(|r| (r[number].clone(), r[qty].clone()))
        .collect();
    out.sort();
    out
}

/// The cells of a CSV line; a comma inside quotes parts none.
fn cells(line: &str) -> Vec<String> {
    let mut quoted = false;
    line.split(|c: char| {
        quoted ^= c == '"';
        c == ',' && !quoted
    })
    .map(|c| c.trim_matches('"').to_owned())
    .collect()
}

fn lines(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    (expected.iter())
        .map(|(n, q)| ((*n).to_owned(), (*q).to_owned()))
        .collect()
}

/// The terminal without a strip in the project goes on a new one, with one through the strip chooser: blue both times,
/// at the pointer and in the order list, and blue again at the second click.
#[test]
fn a_blue_terminal_is_blue_on_a_new_strip_and_through_the_strip_chooser() {
    let tmp = Tmp::new("variant-terminal");
    let mut s = window(&tmp, "multi_line");
    choose(&mut s, TERMINAL, "Blue");
    assert_eq!(
        toast(&s),
        "The terminal goes on a new terminal strip: click where it is to stand."
    );
    assert_eq!(
        label(&mut s, (20, 20)),
        "terminal 1 on the new strip (no tag yet) \u{b7} Blue"
    );
    click(&mut s, (20, 20));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(ordered(&mut s, &tmp, TERMINAL), lines(&[(BLUE, "1")]));

    choose(&mut s, TERMINAL, "Blue");
    let chooser = s.picker().expect("the strip chooser");
    assert_eq!(chooser.mode, PickerMode::Strip);
    let strip = chooser.catalogue.strips[0].tag.clone();
    done(&mut s, "picker.choose", json!({}));
    assert_eq!(
        label(&mut s, (30, 20)),
        format!("terminal 2 on {strip} \u{b7} Blue")
    );
    click(&mut s, (30, 20));
    assert_eq!(
        label(&mut s, (34, 20)),
        format!("terminal 3 on {strip} \u{b7} Blue")
    );
    click(&mut s, (34, 20));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(ordered(&mut s, &tmp, TERMINAL), lines(&[(BLUE, "3")]));

    // Opened again, the browser starts at the own numbers.
    browse(&mut s, TERMINAL);
    done(&mut s, "picker.choose", json!({}));
    done(&mut s, "picker.choose", json!({}));
    assert_eq!(label(&mut s, (40, 20)), format!("terminal 4 on {strip}"));
    click(&mut s, (40, 20));
    done(&mut s, "tool.select", json!({}));
    let both = lines(&[(TERMINAL, "1"), (BLUE, "3")]);
    assert_eq!(ordered(&mut s, &tmp, TERMINAL), both);
    s.shutdown();
}

/// A project whose pages print Dutch names the variant in Dutch at the pointer, as its Properties and lists do.
#[test]
fn a_dutch_project_names_the_variant_chosen_in_dutch() {
    let tmp = Tmp::new("variant-dutch");
    let mut s = window(&tmp, "multi_line");
    let params = json!({"member": "languages", "value": {"source": "nl-NL"}});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "project.settings.set", "params": params}),
    );
    choose(&mut s, TERMINAL, "BU");
    let at_pointer = label(&mut s, (20, 20));
    assert!(at_pointer.ends_with(" \u{b7} Blauw"), "{at_pointer}");
    click(&mut s, (20, 20));
    done(&mut s, "tool.select", json!({}));
    s.shutdown();
}

/// A part without a function template, placed by a terminal's symbol, is still the part placed after the strip chooser.
#[test]
fn a_part_placed_by_a_terminal_symbol_is_kept_through_the_strip_chooser() {
    let tmp = Tmp::new("variant-bare");
    let mut s = tmp.sample_in(Mode::Headless, true, "103");
    crate::common::import_parts(
        &mut s,
        &tmp,
        "BARE-1,Generic,BARE-1,accessory,,A bare part,piece,,,,,,,,,,,\n",
    );
    browse(&mut s, "BARE-1");
    done(&mut s, "picker.choose", json!({}));
    let p = s.picker().expect("its symbols");
    let row = (p.rows.iter())
        .position(|r| matches!(r, PickerRow::Symbol(i) if p.catalogue.symbols[*i].terminal))
        .expect("a terminal symbol");
    done(&mut s, "picker.row", json!({ "to": row }));
    done(&mut s, "picker.choose", json!({}));
    assert_eq!(s.picker().map(|p| p.mode), Some(PickerMode::Strip));
    done(&mut s, "picker.choose", json!({}));
    done(&mut s, "cursor.set", json!({"x_mm": 250.0, "y_mm": 170.0}));
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(ordered(&mut s, &tmp, "BARE-1"), lines(&[("BARE-1", "1")]));
    s.shutdown();
}

const CPU: (&str, &str) = ("EW-GEN-CPU-2", "CPU-OWN");
const CPU_VARIANTS: [(&str, &str, &str); 2] =
    [("230v", "230 V", "CPU-OWN-230"), ("24v", "24 V", "CPU-OWN-24")];

/// A CPU of one's own with a variant of one's own, drawn as a box on an electrical page.
#[test]
fn a_box_of_ones_own_part_has_the_variant_chosen() {
    let tmp = Tmp::new("variant-box");
    let mut s = window(&tmp, "multi_line");
    own(&mut s, CPU.0, CPU.1, &CPU_VARIANTS);
    choose(&mut s, CPU.1, "24 V");
    assert!(
        toast(&s).starts_with("CPU-OWN has no symbol of its own and is drawn as a box"),
        "{}",
        toast(&s)
    );
    let at_pointer = label(&mut s, (10, 10));
    assert!(
        at_pointer.starts_with("new device CPU-OWN \u{b7} 24 V"),
        "{at_pointer}"
    );
    click(&mut s, (10, 10));
    // One click, one box; the browser opened again starts at the own numbers.
    assert_eq!(s.tool().name(), "select");
    // A station's rack opened beside the page: back to the page.
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(ordered(&mut s, &tmp, CPU.1), lines(&[("CPU-OWN-24", "1")]));
    browse(&mut s, CPU.1);
    done(&mut s, "picker.choose", json!({}));
    let own_numbers = label(&mut s, (40, 10));
    assert!(own_numbers.starts_with("new device CPU-OWN"), "{own_numbers}");
    assert!(!own_numbers.contains('\u{b7}'), "{own_numbers}");
    // Chosen with the tool armed the box takes it, and a text that names no variant is refused.
    done(&mut s, "place.variant", json!({"variant": "230v"}));
    assert!(
        shown(&s).starts_with("new device CPU-OWN \u{b7} 230 V"),
        "{}",
        shown(&s)
    );
    let words = failed(&mut s, "place.variant", json!({"variant": "48 V"}));
    assert_eq!(words, "The part has no variant 48 V");
    click(&mut s, (40, 10));
    let both = lines(&[("CPU-OWN-230", "1"), ("CPU-OWN-24", "1")]);
    assert_eq!(ordered(&mut s, &tmp, CPU.1), both);
    s.shutdown();
}

/// The station placed at grid point `k`, by its bus symbol or its box: the device drawn on the page only now.
fn placed(s: &mut ShellModel, k: (i64, i64)) -> Uuid {
    let before: Vec<Option<Uuid>> = tables(s).reps.iter().map(|r| r.device).collect();
    click(s, k);
    // A station's rack opens beside the page: back to the page.
    done(s, "ui.dismiss", json!({}));
    done(s, "tool.select", json!({}));
    let reps = tables(s).reps.clone();
    let new = reps.iter().find(|r| !before.contains(&r.device));
    new.and_then(|r| r.device).expect("a new device")
}

/// The same on a bus page, and the question Put a station on this page on both kinds of page: "A new station" goes on
/// with the choice, "Put … here" draws the one the project has, with the variant it has.
#[test]
fn a_bus_symbol_and_a_new_station_have_the_variant_chosen() {
    let tmp = Tmp::new("variant-bus");
    let mut s = window(&tmp, "bus_topology");
    page(&mut s, "102", "multi_line");
    page(&mut s, "103", "bus_topology");
    own(&mut s, CPU.0, CPU.1, &CPU_VARIANTS);
    done(&mut s, "page.goto", json!({"folio": "101"}));
    choose(&mut s, CPU.1, "24v");
    assert_eq!(
        label(&mut s, (10, 10)),
        "new device CPU-OWN \u{b7} 24 V: click to place"
    );
    let first = placed(&mut s, (10, 10));
    assert_eq!(ordered(&mut s, &tmp, CPU.1), lines(&[("CPU-OWN-24", "1")]));

    // An electrical page, then another bus page: asked first, a new station.
    for (folio, qty) in [("102", "1"), ("103", "2")] {
        done(&mut s, "page.goto", json!({ "folio": folio }));
        choose(&mut s, CPU.1, "230v");
        assert!(
            matches!(s.dialog(), Some(Dialog::Form(f)) if f.action == "bus.put_station"),
            "{folio}: {:?}",
            s.dialog()
        );
        done(&mut s, "bus.put_station", json!({"station": "new"}));
        let at_pointer = label(&mut s, (10, 10));
        assert!(
            at_pointer.starts_with("new device CPU-OWN \u{b7} 230 V"),
            "{folio}: {at_pointer}"
        );
        placed(&mut s, (10, 10));
        let expected = lines(&[("CPU-OWN-230", qty), ("CPU-OWN-24", "1")]);
        assert_eq!(ordered(&mut s, &tmp, CPU.1), expected, "{folio}");
    }

    // Put here: the station the project has, with its own variant.
    choose(&mut s, CPU.1, "230v");
    done(&mut s, "bus.put_station", json!({"station": first.to_string()}));
    let at_pointer = label(&mut s, (60, 10));
    assert!(!at_pointer.contains("230 V"), "{at_pointer}");
    assert_eq!(placed(&mut s, (60, 10)), first);
    let expected = lines(&[("CPU-OWN-230", "2"), ("CPU-OWN-24", "1")]);
    assert_eq!(ordered(&mut s, &tmp, CPU.1), expected);
    s.shutdown();
}

/// A part without variants: no word of one at the pointer, and none to choose in the browser or with the tool armed.
#[test]
fn a_part_without_variants_is_placed_as_before() {
    let tmp = Tmp::new("variant-none");
    let mut s = window(&tmp, "multi_line");
    browse(&mut s, "EW-GEN-PB-1");
    refused(&mut s, "place.variant", json!({"variant": "Blue"}));
    done(&mut s, "picker.choose", json!({}));
    assert_eq!(label(&mut s, (20, 20)), "new device EW-GEN-PB-1");
    refused(&mut s, "place.variant", json!({"variant": "Blue"}));
    click(&mut s, (20, 20));
    done(&mut s, "tool.select", json!({}));
    let one = lines(&[("EW-GEN-PB-1", "1")]);
    assert_eq!(ordered(&mut s, &tmp, "EW-GEN-PB-1"), one);
    s.shutdown();
}

/// The browser keeps the variant with its part: another part with a variant of the same key does not take it.
#[test]
fn a_variant_chosen_for_one_part_is_not_the_other_parts() {
    let tmp = Tmp::new("variant-two-parts");
    let mut s = window(&tmp, "multi_line");
    own(&mut s, "EW-GEN-PB-1", "PB-A", &[("bu", "Blue", "PB-A-BU")]);
    own(&mut s, "EW-GEN-PB-1", "PB-B", &[("bu", "Blue", "PB-B-BU")]);
    browse(&mut s, "PB-A");
    done(&mut s, "place.variant", json!({"variant": "bu"}));
    to_row(&mut s, "PB-B");
    done(&mut s, "picker.choose", json!({}));
    assert_eq!(label(&mut s, (20, 20)), "new device PB-B");
    click(&mut s, (20, 20));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(ordered(&mut s, &tmp, "PB-"), lines(&[("PB-B", "1")]));
    s.shutdown();
}

/// A free function is filled on a device of the variant chosen only, and the row's "join" follows the Variant row; with
/// the own numbers any device of the part is filled.
#[test]
fn a_free_function_is_filled_on_a_device_of_the_variant_chosen() {
    let tmp = Tmp::new("variant-join");
    let mut s = window(&tmp, "multi_line");
    let variants = [("230v", "230 V", "CON-OWN-230"), ("24v", "24 V", "CON-OWN-24")];
    own(&mut s, "EW-GEN-CON-1", "CON-OWN", &variants);
    // The coil of a 24 V contactor: its contacts are free.
    choose(&mut s, "CON-OWN", "24v");
    click(&mut s, (20, 20));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(ordered(&mut s, &tmp, "CON-OWN"), lines(&[("CON-OWN-24", "1")]));

    let on_contact = |s: &mut ShellModel| {
        browse(s, "CON-OWN");
        done(s, "picker.open", json!({}));
        let p = s.picker().expect("the browser");
        let row = (p.rows.iter())
            .position(|r| matches!(r, PickerRow::PartFn(..)) && p.row_line(*r).contains(" joins "))
            .expect("a free function");
        done(s, "picker.row", json!({ "to": row }));
    };
    let line = |s: &ShellModel| {
        let p = s.picker().expect("the browser");
        p.row_line(p.rows[p.row])
    };
    on_contact(&mut s);
    let joins = line(&s);
    done(&mut s, "place.variant", json!({"variant": "230v"}));
    assert!(!line(&s).contains(" joins "), "{}", line(&s));
    done(&mut s, "place.variant", json!({"variant": "24v"}));
    assert_eq!(line(&s), joins);
    done(&mut s, "place.variant", json!({"variant": "230v"}));
    done(&mut s, "picker.choose", json!({}));
    assert_eq!(label(&mut s, (40, 20)), "new device CON-OWN \u{b7} 230 V");
    // The armed tool with the other variant fills the device that has it, and back.
    done(&mut s, "place.variant", json!({"variant": "24v"}));
    assert!(shown(&s).starts_with("join -"), "{}", shown(&s));
    done(&mut s, "place.variant", json!({"variant": "230v"}));
    assert_eq!(shown(&s), "new device CON-OWN \u{b7} 230 V");
    click(&mut s, (40, 20));
    done(&mut s, "tool.select", json!({}));
    let both = lines(&[("CON-OWN-230", "1"), ("CON-OWN-24", "1")]);
    assert_eq!(ordered(&mut s, &tmp, "CON-OWN"), both);
    // The own numbers fill any device of the part.
    on_contact(&mut s);
    done(&mut s, "picker.choose", json!({}));
    assert!(label(&mut s, (60, 20)).starts_with("join -"), "{}", shown(&s));
    click(&mut s, (60, 20));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(ordered(&mut s, &tmp, "CON-OWN"), both);
    s.shutdown();
}

/// Fill and Replace on a valve terminal's position: the valve made there and the one that takes another part have the
/// variant chosen, a valve that has the part already gets the other variant or the own numbers, and one that takes
/// another part with a variant of the same key does not keep it.
#[test]
fn a_valve_of_a_position_has_the_variant_chosen() {
    let tmp = Tmp::new("variant-valve");
    let mut s = window(&tmp, "fluid");
    for (number, v24, v230) in [
        ("VLV-A", "VLV-A-24", "VLV-A-230"),
        ("VLV-B", "VLV-B-24", "VLV-B-230"),
    ] {
        let variants = [("230v", "230 V", v230), ("24v", "24 V", v24)];
        own(&mut s, "EW-GEN-VLV-3", number, &variants);
    }
    done(&mut s, "fluid.valve_terminal", json!({}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-VTM-1"}));
    click(&mut s, (10, 40));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "tool.select", json!({}));
    let (terminal, module) = (tables(&s).reps.iter())
        .find_map(|r| Some((r.device?, r.black_box.as_ref()?.cells.first()?.module)))
        .expect("the terminal drawn as its positions");
    for (part, variant, listed) in [
        ("VLV-A", "24v", "VLV-A-24"),
        ("VLV-A", "230v", "VLV-A-230"),
        ("VLV-B", "", "VLV-B"),
        ("VLV-B", "230v", "VLV-B-230"),
        ("VLV-B", "", "VLV-B"),
        ("VLV-A", "24v", "VLV-A-24"),
    ] {
        done(
            &mut s,
            "fluid.cell_fill",
            json!({"terminal": terminal.to_string(), "module": module.to_string(), "position": 1}),
        );
        to_row(&mut s, part);
        done(&mut s, "place.variant", json!({ "variant": variant }));
        done(&mut s, "picker.choose", json!({}));
        assert_eq!(
            ordered(&mut s, &tmp, "VLV-"),
            lines(&[(listed, "1")]),
            "{part} {variant}"
        );
    }
    s.shutdown();
}

/// One more like the one that stands there has its variant, of a starter part and of one's own: Place terminals… of a
/// terminal's menu, Terminal…'s proposal from the strip's last terminal, and its form, which names the variant.
#[test]
fn one_more_terminal_has_the_variant_of_the_one_there() {
    let tmp = Tmp::new("variant-more-terminals");
    let mut s = window(&tmp, "multi_line");
    own(&mut s, TERMINAL, "TB-OWN", &[("bu", "Blue", "TB-OWN-BU")]);
    for (row, number, variant, listed) in [(20, TERMINAL, "Blue", BLUE), (40, "TB-OWN", "bu", "TB-OWN-BU")] {
        choose(&mut s, number, variant);
        // The strip chooser, once there is a strip.
        if s.picker().is_some() {
            done(&mut s, "picker.choose", json!({}));
        }
        click(&mut s, (20, row));
        done(&mut s, "tool.select", json!({}));
        let first = tables(&s).reps.last().expect("the terminal").id;
        crate::common::select_ids(&mut s, &[first.to_string()]);
        let more = (canvas_menu(&s, MenuSpot::Object, None).into_iter())
            .find(|i| i.id == "tool.place_terminal")
            .expect("Place terminals…");
        done(&mut s, more.id, more.params);
        assert!(
            label(&mut s, (30, row)).ends_with(" \u{b7} Blue"),
            "{}",
            shown(&s)
        );
        click(&mut s, (30, row));
        done(&mut s, "tool.select", json!({}));
        assert_eq!(ordered(&mut s, &tmp, number), lines(&[(listed, "2")]), "its menu");

        done(&mut s, "tool.place_terminal", json!({"count": "1"}));
        click(&mut s, (40, row));
        done(&mut s, "tool.select", json!({}));
        assert_eq!(
            ordered(&mut s, &tmp, number),
            lines(&[(listed, "3")]),
            "the proposal"
        );

        done(&mut s, "tool.place_terminal", json!({}));
        let form = crate::common::form(&s);
        let part = form.fields.iter().find(|f| f.name == "part").expect("Part");
        let words = (part.options.iter())
            .find(|(v, _)| *v == part.value)
            .map(|(_, w)| w.as_str());
        assert!(words.is_some_and(|w| w.starts_with(listed)), "{words:?}");
        let given: serde_json::Map<String, serde_json::Value> = (form.fields.iter())
            .filter(|f| !f.value.is_empty())
            .map(|f| (f.name.to_string(), json!(f.value)))
            .collect();
        done(&mut s, "tool.place_terminal", given.into());
        click(&mut s, (50, row));
        done(&mut s, "tool.select", json!({}));
        assert_eq!(ordered(&mut s, &tmp, number), lines(&[(listed, "4")]), "the form");
    }
    s.shutdown();
}

/// The PE of a row of other names, and PE typed alone, have the part and the variant of the strip's last PE.
#[test]
fn the_pe_of_a_row_has_the_variant_of_the_strips_last_pe() {
    let tmp = Tmp::new("variant-pe");
    let mut s = window(&tmp, "multi_line");
    own(&mut s, "EW-GEN-TRM-2", "PE-OWN", &[("long", "Long", "PE-OWN-L")]);
    choose(&mut s, "PE-OWN", "long");
    click(&mut s, (20, 20));
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "tool.place_terminal", json!({"from": "L1, PE"}));
    click(&mut s, (30, 20));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(
        ordered(&mut s, &tmp, "PE-OWN"),
        lines(&[("PE-OWN-L", "2")]),
        "in a row"
    );
    done(&mut s, "tool.place_terminal", json!({}));
    s.set_form_field("from", "PE");
    let form = crate::common::form(&s);
    let part = form.fields.iter().find(|f| f.name == "part").expect("Part");
    let words = (part.options.iter()).find(|(v, _)| *v == part.value);
    assert!(
        words.is_some_and(|(_, w)| w.starts_with("PE-OWN-L") && w.ends_with("Long")),
        "{words:?}"
    );
    s.shutdown();
}

/// Add valve and Fill down take the variant with the part of the valve they follow; a valve that has the part with its
/// own numbers gets the variant too.
#[test]
fn one_more_valve_has_the_variant_of_the_one_it_follows() {
    let tmp = Tmp::new("variant-more-valves");
    let mut s = window(&tmp, "fluid");
    let variants = [("230v", "230 V", "VLV-A-230"), ("24v", "24 V", "VLV-A-24")];
    own(&mut s, "EW-GEN-VLV-3", "VLV-A", &variants);
    done(&mut s, "fluid.valve_terminal", json!({}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-VTM-1"}));
    click(&mut s, (10, 40));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "tool.select", json!({}));
    let (terminal, module) = (tables(&s).reps.iter())
        .find_map(|r| Some((r.device?, r.black_box.as_ref()?.cells.first()?.module)))
        .expect("the terminal drawn as its positions");
    for (position, variant) in [(1, "24v"), (3, "")] {
        done(
            &mut s,
            "fluid.cell_fill",
            json!({"terminal": terminal.to_string(), "module": module.to_string(), "position": position}),
        );
        to_row(&mut s, "VLV-A");
        done(&mut s, "place.variant", json!({ "variant": variant }));
        done(&mut s, "picker.choose", json!({}));
    }
    done(
        &mut s,
        "fluid.valve_add",
        json!({"module": module.to_string(), "position": 2}),
    );
    let mixed = lines(&[("VLV-A", "1"), ("VLV-A-24", "2")]);
    assert_eq!(ordered(&mut s, &tmp, "VLV-"), mixed, "Add valve");
    done(
        &mut s,
        "plc.rack_editor",
        json!({"station": terminal.to_string()}),
    );
    for (position, to) in [(1, false), (4, true)] {
        done(
            &mut s,
            "plc.rack_select",
            json!({"module": module.to_string(), "position": position, "to": to}),
        );
    }
    done(&mut s, "plc.rack_positions", json!({"op": "fill_down"}));
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(
        ordered(&mut s, &tmp, "VLV-"),
        lines(&[("VLV-A-24", "4")]),
        "Fill down"
    );
    s.shutdown();
}
