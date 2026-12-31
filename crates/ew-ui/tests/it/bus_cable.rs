// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A bus line gets its cable and its plugs (doc 10 §2.7): Cable… on a selected bus line opens the bus line's form,
//! never a refusal of a wire's cores. The window's own path on a new project.

use crate::own_parts::{new_project, place_box, press_cp};
use crate::relays_paste_and_ip_wires::key;
use crate::support::Tmp;

use ew_viewmodel::ew_api::output::{RowExport, row_export};
use ew_viewmodel::ew_api::{BomMode, Session};
use ew_viewmodel::shell::{Dialog, Outcome};
use serde_json::{Value, json};

/// The value of the option of form field `name` whose words contain `words`.
/// A connection's Kind reads in words, Bus line, never as `{"bus":{}}`.
#[test]
fn a_bus_lines_kind_reads_in_words() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    let page = json!({"folio": "2", "type": "bus_topology", "title": "Network"});
    assert_eq!(d.shell_mut().dispatch("page.new", &page), Outcome::Done);
    d.settle();
    let cpu = place_box(&mut d, "EW-GEN-CPU-2", (20, 15), (30, 22));
    let rio = place_box(&mut d, "EW-GEN-RIO-1", (60, 15), (70, 22));
    let dp = |labels: &[String]| {
        labels
            .iter()
            .find(|l| !l.ends_with(":P1"))
            .cloned()
            .expect("a DP socket")
    };
    d.input(&key("W"));
    d.settle();
    press_cp(&mut d, &dp(&cpu));
    press_cp(&mut d, &dp(&rio));
    d.input(&key("Escape"));
    d.input(&key("Escape"));
    d.settle();
    let line = d
        .shell_mut()
        .canvas()
        .expect("the page")
        .page()
        .tables
        .connections[0]
        .id
        .to_string();
    assert_eq!(
        d.shell_mut().dispatch("select.set", &json!({"ids": [line]})),
        Outcome::Done
    );
    assert_eq!(
        d.shell_mut().dispatch("props.show", &json!({"on": true})),
        Outcome::Done
    );
    d.settle();
    let sheet = d.shell_mut().property_grid().sheet().expect("the sheet").clone();
    let kind = ew_viewmodel::properties::find_row(&sheet, "connection/kind")
        .map(|(_, r)| ew_viewmodel::properties::value_text(r));
    assert_eq!(kind.as_deref(), Some("Bus line"));
}

/// Where the guide is not beside the program no banner about mdbook shows: in the offscreen visual driver
/// a guide link names the page's file under `book/` in a toast instead, with the section F1 chose.
#[test]
fn a_guide_link_names_its_page_in_a_visual_run() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.input(&key("F1"));
    d.settle();
    let toast = d.shell_mut().toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(toast.starts_with("Page in the guide: book/"), "{toast}");
    assert!(toast.contains(".html#"), "{toast}");
}

fn option(d: &mut ew_ui::visual::Driver, name: &str, words: &str) -> String {
    let Some(Dialog::Form(form)) = d.shell_mut().dialog() else {
        panic!("a form");
    };
    let field = form.fields.iter().find(|f| f.name == name).expect("the field");
    field
        .options
        .iter()
        .find(|(_, w)| w.contains(words))
        .unwrap_or_else(|| panic!("no {words} in {:?}", field.options))
        .0
        .clone()
}

/// The owner's job: a PROFIBUS line between a CPU and a remote I/O head is to be a DP cable with its plugs. Cable… on
/// the selected line opens its form, which offers the PROFIBUS cable first and only plugs made for PROFIBUS. Applied
/// with a plug with its termination switched on at one end and an M12 plug at the other, the line is linked to a new
/// cable with the part's cores, the parts list counts the cable and both plugs, and the cable overview lists the cable.
#[test]
fn a_bus_line_takes_a_dp_cable_and_a_plug_at_each_end() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    for (kind, folio) in [("parts_summary", "901"), ("cable_overview_diagrams", "902")] {
        let block = json!({"kind": kind, "folio": folio});
        assert_eq!(d.shell_mut().dispatch("report_block.new", &block), Outcome::Done);
    }
    let page = json!({"folio": "2", "type": "bus_topology", "title": "Network"});
    assert_eq!(d.shell_mut().dispatch("page.new", &page), Outcome::Done);
    d.settle();
    let cpu = place_box(&mut d, "EW-GEN-CPU-2", (20, 15), (30, 22));
    let rio = place_box(&mut d, "EW-GEN-RIO-1", (60, 45), (70, 52));
    let dp = |labels: &[String]| {
        labels
            .iter()
            .find(|l| !l.ends_with(":P1"))
            .cloned()
            .unwrap_or_else(|| panic!("a DP socket in {labels:?}"))
    };
    let (from, to) = (dp(&cpu), dp(&rio));
    d.input(&key("W"));
    d.settle();
    press_cp(&mut d, &from);
    press_cp(&mut d, &to);
    d.input(&key("Escape"));
    d.input(&key("Escape"));
    d.settle();
    let line = {
        let c = d.shell_mut().canvas().expect("the page");
        let lines = &c.page().tables.connections;
        assert_eq!(lines.len(), 1, "one bus line");
        lines[0].id.to_string()
    };
    assert_eq!(
        d.shell_mut().dispatch("select.set", &json!({"ids": [line]})),
        Outcome::Done
    );
    d.settle();
    // The Draw tab's Cable… on the line: its own form.
    assert_eq!(
        d.shell_mut().dispatch("cable.from_wires", &json!({})),
        Outcome::Done
    );
    d.settle();
    {
        let Some(Dialog::Form(form)) = d.shell_mut().dialog() else {
            panic!("the bus line's Cable form");
        };
        assert_eq!(form.action, "bus.cable");
        let part = form
            .fields
            .iter()
            .find(|f| f.name == "part")
            .expect("the cable part");
        assert!(
            part.options[0].1.starts_with("EW-GEN-CBL-2"),
            "the PROFIBUS cable first: {:?}",
            part.options
        );
        assert_eq!(part.value, part.options[0].0, "and chosen");
        assert!(
            part.options
                .iter()
                .any(|(_, w)| w.contains("not suitable for PROFIBUS DP")),
            "another cable says it is not made for the bus: {:?}",
            part.options
        );
        let plugs = &form
            .fields
            .iter()
            .find(|f| f.name == "plug_a")
            .expect("a plug")
            .options;
        assert!(
            plugs.iter().all(|(_, w)| !w.contains("RJ45")),
            "only plugs for PROFIBUS: {plugs:?}"
        );
    }
    let switched = option(&mut d, "plug_a", "EW-GEN-PLG-1");
    let m12 = option(&mut d, "plug_b", "EW-GEN-PLG-5");
    for (name, value) in [
        ("plug_a", switched.as_str()),
        ("termination_a", "true"),
        ("plug_b", m12.as_str()),
        ("length", "12,5"),
    ] {
        d.shell_mut().set_form_field(name, value);
    }
    assert_eq!(d.shell_mut().submit_form(), Outcome::Done);
    d.settle();
    assert!(d.shell_mut().dialog().is_none(), "the form closes");
    let toast = d.shell_mut().toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(toast.ends_with("carries the bus line."), "{toast}");

    assert_eq!(d.shell_mut().dispatch("file.save", &json!({})), Outcome::Done);
    let (saved, _) = Session::open_read_only(&tmp.0.join("p.ew"), "test").unwrap();
    let q = saved.query();
    let kind = q
        .connections()
        .iter()
        .map(|(_, c)| serde_json::to_value(&c.kind).unwrap())
        .next()
        .expect("the line");
    let cable = kind["bus"]["cable"]
        .as_str()
        .expect("the line has its cable")
        .to_owned();
    assert_eq!(kind["bus"]["plug_a"]["termination"], json!("on"));
    assert_eq!(
        kind["bus"]["plug_b"].get("termination"),
        None,
        "the M12 plug has no switch"
    );
    let cores = q
        .conductors()
        .iter()
        .filter(|(_, c)| c.cable.to_string() == cable)
        .count();
    assert!(cores > 0, "the cable has its part's cores");
    let length = q
        .devices()
        .iter()
        .find(|(id, _)| id.to_string() == cable)
        .and_then(|(_, dev)| serde_json::to_value(&dev.aspects.cable).ok())
        .unwrap_or(Value::Null);
    assert_eq!(length["length"], json!({"manual": 12_500_000_000_i64}));
    let bom = csv(&saved, &RowExport::Bom(BomMode::Component)).expect("the parts list");
    for number in ["EW-GEN-CBL-2", "EW-GEN-PLG-1", "EW-GEN-PLG-5"] {
        assert!(bom.contains(number), "{number} in the parts list:\n{bom}");
    }
    // The cable counts by its length.
    assert!(
        bom.lines()
            .any(|l| l.contains("EW-GEN-CBL-2") && l.contains(",12.5,m,")),
        "{bom}"
    );
    let cables = csv(&saved, &RowExport::Cables).expect("the cable overview");
    assert!(cables.contains("EW-GEN-CBL-2"), "the cable overview:\n{cables}");
}

/// The CSV of the row export `what` of `s`.
fn csv(s: &Session, what: &RowExport) -> Option<String> {
    row_export(&s.query(), what, None).ok().map(|r| r.csv)
}

/// A line drawn on the bus layout between the starter CPU's and the remote I/O head's sockets, DP (`dp`) or PROFINET,
/// and selected; its ID.
fn bus_line(d: &mut ew_ui::visual::Driver, cpu: &[String], rio: &[String], dp: bool) -> String {
    let pick = |labels: &[String]| {
        labels
            .iter()
            .find(|l| l.ends_with(":P1") != dp)
            .cloned()
            .unwrap_or_else(|| panic!("a socket in {labels:?}"))
    };
    let lines = |d: &mut ew_ui::visual::Driver| -> Vec<String> {
        d.shell_mut()
            .canvas()
            .expect("the page")
            .page()
            .tables
            .connections
            .iter()
            .map(|c| c.id.to_string())
            .collect()
    };
    let before = lines(d);
    d.input(&key("W"));
    d.settle();
    press_cp(d, &pick(cpu));
    press_cp(d, &pick(rio));
    d.input(&key("Escape"));
    d.input(&key("Escape"));
    d.settle();
    let line = lines(d)
        .into_iter()
        .find(|c| !before.contains(c))
        .expect("the new line");
    assert_eq!(
        d.shell_mut().dispatch("select.set", &json!({"ids": [line]})),
        Outcome::Done
    );
    d.settle();
    line
}

/// The value of form field `name`.
fn field_value(d: &mut ew_ui::visual::Driver, name: &str) -> String {
    let Some(Dialog::Form(form)) = d.shell_mut().dialog() else {
        panic!("a form");
    };
    form.fields
        .iter()
        .find(|f| f.name == name)
        .map(|f| f.value.clone())
        .expect("the field")
}

/// A new project with a bus layout page (folio 2) holding the starter CPU and remote I/O head; their sockets.
fn bus_page(tmp: &Tmp) -> (ew_ui::visual::Driver, Vec<String>, Vec<String>) {
    let mut d = new_project(tmp);
    let page = json!({"folio": "2", "type": "bus_topology", "title": "Network"});
    assert_eq!(d.shell_mut().dispatch("page.new", &page), Outcome::Done);
    d.settle();
    let cpu = place_box(&mut d, "EW-GEN-CPU-2", (20, 15), (30, 22));
    let rio = place_box(&mut d, "EW-GEN-RIO-1", (60, 45), (70, 52));
    (d, cpu, rio)
}

/// A cable chosen for a line on a bus layout gets the next tag by the project's numbering, with the page as
/// a cable marked on a wiring page has it, and its mark at the line (a marker listing the line); a second line gets
/// the next tag. Each tag stands once on the page.
#[test]
fn a_bus_cable_takes_the_next_tag_of_its_page_and_its_mark() {
    let tmp = Tmp::new();
    let (mut d, cpu, rio) = bus_page(&tmp);
    let mut tags = Vec::new();
    for dp in [true, false] {
        let line = bus_line(&mut d, &cpu, &rio, dp);
        assert_eq!(
            d.shell_mut().dispatch("cable.from_wires", &json!({})),
            Outcome::Done
        );
        d.settle();
        let proposed = field_value(&mut d, "tag");
        assert_eq!(d.shell_mut().submit_form(), Outcome::Done);
        d.settle();
        let toast = d.shell_mut().toast().map(|t| t.text.clone()).unwrap_or_default();
        assert!(toast.contains(&proposed), "{proposed}: {toast}");
        let marked = crate::own_parts::records(&mut d).into_iter().any(|r| {
            r["kind"]["wire_marker"]["connections"]
                .as_array()
                .is_some_and(|c| c.contains(&json!(line)))
        });
        assert!(marked, "the line {line} is in its cable's mark");
        tags.push(proposed);
    }
    assert_eq!(tags, ["-2W1", "-2W2"], "the page's next tags, one each");
    let texts = crate::own_parts::page_texts(&mut d);
    for tag in &tags {
        assert_eq!(
            texts.iter().filter(|t| *t == tag).count(),
            1,
            "{tag} once on the page: {texts:?}"
        );
    }
}

/// New bus cable… and New plug… in the bus line's Cable form make the parts in a short form, the cable's
/// cores as PROFIBUS has them, the plug angled with its resistor; each is chosen in the form at once, and Apply puts
/// both into the parts list (H15), the cable by its length.
#[test]
fn a_new_bus_cable_and_plug_are_made_in_the_cable_form() {
    let tmp = Tmp::new();
    let (mut d, cpu, rio) = bus_page(&tmp);
    let block = json!({"kind": "parts_summary", "folio": "901"});
    assert_eq!(d.shell_mut().dispatch("report_block.new", &block), Outcome::Done);
    assert_eq!(
        d.shell_mut().dispatch("page.goto", &json!({"folio": "2"})),
        Outcome::Done
    );
    d.settle();
    bus_line(&mut d, &cpu, &rio, true);
    assert_eq!(
        d.shell_mut().dispatch("cable.from_wires", &json!({})),
        Outcome::Done
    );
    d.settle();
    let part_field = |d: &mut ew_ui::visual::Driver, field: &str, value: &str| {
        let p = json!({"field": field, "value": value});
        assert_eq!(d.shell_mut().dispatch("parts.field", &p), Outcome::Done);
    };
    let new_cable = option(&mut d, "part", "New bus cable");
    d.shell_mut().set_form_field("part", &new_cable);
    {
        let Some(e) = d.shell_mut().parts_place().and_then(|p| p.sheet.as_ref()) else {
            panic!("the new bus cable in Parts");
        };
        assert_eq!(e.title(), "New part");
        assert_eq!(e.sheet.text("cable.bus"), "profibus_dp");
        let table: Vec<(&str, &str)> = (e.sheet.cable.table.iter())
            .map(|r| (r.core.as_str(), r.colour.as_str()))
            .collect();
        assert_eq!(table, [("A", "GN"), ("B", "RD")]);
        assert_eq!(e.sheet.text("cable.shield"), "true");
    }
    for (f, v) in [
        ("manufacturer", "Maker"),
        ("type_designation", "DP trunk"),
        ("part_number", "BUS-CBL-9"),
        ("cable.diameter", "8"),
    ] {
        part_field(&mut d, f, v);
    }
    assert_eq!(d.shell_mut().dispatch("parts.save", &json!({})), Outcome::Done);
    d.settle();
    let cable = field_value(&mut d, "part");
    assert_eq!(
        option(&mut d, "part", "BUS-CBL-9"),
        cable,
        "the new cable is chosen"
    );
    let new_plug = option(&mut d, "plug_b", "New plug");
    d.shell_mut().set_form_field("plug_b", &new_plug);
    {
        let Some(e) = d.shell_mut().parts_place().and_then(|p| p.sheet.as_ref()) else {
            panic!("the New plug form");
        };
        assert_eq!(e.title(), "New part");
    }
    for (f, v) in [
        ("manufacturer", "Maker"),
        ("part_number", "BUS-PLG-9"),
        ("plug.angled", "true"),
        ("bus.0.termination", "off"),
    ] {
        part_field(&mut d, f, v);
    }
    {
        let Some(e) = d.shell_mut().parts_place().and_then(|p| p.sheet.as_ref()) else {
            panic!("the New plug form");
        };
        let words = e.sheet.text("description");
        assert!(
            words.contains("PROFIBUS DP")
                && words.contains("angled")
                && words.contains("terminating resistor"),
            "{words}"
        );
    }
    assert_eq!(d.shell_mut().dispatch("parts.save", &json!({})), Outcome::Done);
    d.settle();
    let plug = field_value(&mut d, "plug_b");
    assert_eq!(
        option(&mut d, "plug_b", "BUS-PLG-9"),
        plug,
        "the new plug is chosen"
    );
    d.shell_mut().set_form_field("length", "7.5");
    assert_eq!(d.shell_mut().submit_form(), Outcome::Done);
    d.settle();
    assert_eq!(d.shell_mut().dispatch("file.save", &json!({})), Outcome::Done);
    let (saved, _) = Session::open_read_only(&tmp.0.join("p.ew"), "test").unwrap();
    let bom = csv(&saved, &RowExport::Bom(BomMode::Component)).expect("the parts list");
    let row = |number: &str| {
        bom.lines()
            .find(|l| l.contains(number))
            .unwrap_or_else(|| panic!("{number} in the parts list:\n{bom}"))
            .to_owned()
    };
    assert!(
        row("BUS-CBL-9").contains(",7.5,m,"),
        "the cable by its length: {bom}"
    );
    assert!(row("BUS-PLG-9").contains(",1,pc,"), "{bom}");
}

/// The parts list page's part numbers and, with `nav` (it takes the keyboard), the Parts navigator's part rows, read in
/// the window as they stand.
fn parts_now(d: &mut ew_ui::visual::Driver, nav: bool) -> (Vec<String>, Vec<String>) {
    assert_eq!(
        d.shell_mut().dispatch("page.goto", &json!({"folio": "901"})),
        Outcome::Done
    );
    d.settle();
    let page = crate::own_parts::page_texts(d)
        .into_iter()
        .filter(|t| t.starts_with("EW-GEN-"))
        .collect();
    if !nav {
        assert_eq!(
            d.shell_mut().dispatch("page.goto", &json!({"folio": "2"})),
            Outcome::Done
        );
        d.settle();
        return (page, Vec::new());
    }
    assert_eq!(
        d.shell_mut()
            .dispatch("navigator.show", &json!({ "kind": "parts" })),
        Outcome::Done
    );
    d.settle();
    let nav = d
        .shell_mut()
        .nav(ew_viewmodel::ew_api::output::NavKind::Parts)
        .and_then(|n| n.table())
        .map(|t| {
            t.nodes
                .iter()
                .map(|n| n.label.clone())
                .filter(|l| l.starts_with("EW-GEN-"))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        d.shell_mut().dispatch("page.goto", &json!({"folio": "2"})),
        Outcome::Done
    );
    d.settle();
    (page, nav)
}

/// With the parts list page open before, a bus line's cable and plugs chosen in the Cable form are on that
/// page and in the Parts navigator at once, without a save; a plug at an end without a device (an interruption point)
/// counts too, with the cable.
#[test]
fn the_parts_list_shows_a_bus_lines_plugs_at_once() {
    let tmp = Tmp::new();
    let (mut d, cpu, rio) = bus_page(&tmp);
    let block = json!({"kind": "parts_summary", "folio": "901"});
    assert_eq!(d.shell_mut().dispatch("report_block.new", &block), Outcome::Done);
    d.settle();
    let (page, _) = parts_now(&mut d, false);
    assert!(!page.iter().any(|t| t.contains("PLG")), "{page:?}");
    bus_line(&mut d, &cpu, &rio, true);
    assert_eq!(
        d.shell_mut().dispatch("cable.from_wires", &json!({})),
        Outcome::Done
    );
    d.settle();
    let (a, b) = (
        option(&mut d, "plug_a", "EW-GEN-PLG-5"),
        option(&mut d, "plug_b", "EW-GEN-PLG-1"),
    );
    d.shell_mut().set_form_field("plug_a", &a);
    d.shell_mut().set_form_field("plug_b", &b);
    assert_eq!(d.shell_mut().submit_form(), Outcome::Done);
    d.settle();
    let (page, _) = parts_now(&mut d, false);
    for number in ["EW-GEN-CBL-2", "EW-GEN-PLG-5", "EW-GEN-PLG-1"] {
        assert!(
            page.iter().any(|t| t == number),
            "{number} on the open page: {page:?}"
        );
    }
    // A line from the CPU's DP to an interruption point: its plug there is the cable's.
    let before = crate::own_parts::cp_labels(&mut d);
    assert_eq!(d.shell_mut().dispatch("tool.ip", &json!({})), Outcome::Done);
    d.settle();
    crate::own_parts::cursor_k(&mut d, (45, 15));
    assert_eq!(
        d.shell_mut().dispatch("canvas.activate", &json!({})),
        Outcome::Done
    );
    d.settle();
    d.input(&key("Escape"));
    d.input(&key("Escape"));
    d.settle();
    let ip = crate::own_parts::cp_labels(&mut d)
        .into_iter()
        .find(|l| !before.contains(l))
        .expect("the interruption point");
    d.input(&key("W"));
    d.settle();
    press_cp(&mut d, &ip);
    press_cp(&mut d, cpu.iter().find(|l| !l.ends_with(":P1")).expect("DP"));
    d.input(&key("Escape"));
    d.input(&key("Escape"));
    d.settle();
    let lines: Vec<String> = d
        .shell_mut()
        .canvas()
        .expect("the page")
        .page()
        .tables
        .connections
        .iter()
        .map(|c| c.id.to_string())
        .collect();
    assert_eq!(lines.len(), 2, "two bus lines");
    let new_line = lines
        .into_iter()
        .find(|l| {
            !crate::own_parts::records(&mut d)
                .iter()
                .any(|r| r["id"] == json!(l) && r["kind"]["bus"]["cable"].is_string())
        })
        .expect("the line without a cable");
    assert_eq!(
        d.shell_mut().dispatch("select.set", &json!({"ids": [new_line]})),
        Outcome::Done
    );
    d.settle();
    assert_eq!(
        d.shell_mut().dispatch("cable.from_wires", &json!({})),
        Outcome::Done
    );
    d.settle();
    let plug = option(&mut d, "plug_a", "EW-GEN-PLG-2");
    d.shell_mut().set_form_field("plug_a", &plug);
    assert_eq!(d.shell_mut().submit_form(), Outcome::Done);
    d.settle();
    let (page, nav) = parts_now(&mut d, true);
    for number in ["EW-GEN-CBL-2", "EW-GEN-PLG-5", "EW-GEN-PLG-1", "EW-GEN-PLG-2"] {
        assert!(
            page.iter().any(|t| t == number),
            "{number} on the open page: {page:?}"
        );
        assert!(
            nav.iter().any(|t| t == number),
            "{number} in the navigator: {nav:?}"
        );
    }
    // The plug at the interruption point counts with the line's cable, its line's page as its place.
    assert_eq!(d.shell_mut().dispatch("file.save", &json!({})), Outcome::Done);
    let (saved, _) = Session::open_read_only(&tmp.0.join("p.ew"), "test").unwrap();
    let bom = csv(&saved, &RowExport::Bom(BomMode::Component)).expect("the order list");
    let row = bom
        .lines()
        .find(|l| l.contains("EW-GEN-PLG-2"))
        .unwrap_or_else(|| panic!("{bom}"));
    assert!(row.contains(",-2W2,2,"), "{row}");
}

/// A project made before the cable printed its line's page: its bus cable had the project's counter (`-W1`) and now
/// prints its line's page. Where
/// a cable of that page holds the same counter, both would print `-2W1`: the check reports the duplicate and offers to
/// renumber the newer, so no tag stands twice unseen.
#[test]
fn an_older_bus_cable_that_meets_a_page_tag_is_reported_with_renumber() {
    use ew_viewmodel::ew_api::checks::{CheckMode, PRE_DELIVERY};
    let tmp = Tmp::new();
    let (mut d, cpu, rio) = bus_page(&tmp);
    for dp in [true, false] {
        bus_line(&mut d, &cpu, &rio, dp);
        assert_eq!(
            d.shell_mut().dispatch("cable.from_wires", &json!({})),
            Outcome::Done
        );
        d.settle();
        assert_eq!(d.shell_mut().submit_form(), Outcome::Done);
        d.settle();
    }
    assert_eq!(d.shell_mut().dispatch("file.save", &json!({})), Outcome::Done);
    d.shell_mut().shutdown();
    // The second cable as an older build left it: counter 1 of the project's scope.
    let devices = tmp.0.join("p.ew").join("devices");
    for e in std::fs::read_dir(&devices).unwrap().flatten() {
        let text = std::fs::read_to_string(e.path()).unwrap();
        let older = text.replace(
            r#""tag":{"letter":"W","counter":2}"#,
            r#""tag":{"letter":"W","counter":1}"#,
        );
        if older != text {
            std::fs::write(e.path(), older).unwrap();
        }
    }
    let (s, _) = Session::open_read_only(&tmp.0.join("p.ew"), "test").unwrap();
    let report = s.check(&PRE_DELIVERY, CheckMode::Online);
    let twice: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.rule == "EW-RDS-004" && f.message().contains("-2W1"))
        .collect();
    assert_eq!(twice.len(), 1, "{:?}", report.findings);
    assert!(twice[0].fix.is_some(), "the finding offers to renumber");
}

/// A new cable chosen for a line whose cable carries nothing else takes that cable's place: the form proposes
/// the tag the numbering then gives (the old cable's, free again), the old cable goes in the same step, so the parts
/// list holds the new cable only, and one Undo brings the old one back.
#[test]
fn a_replaced_bus_cable_goes_and_its_tag_is_proposed_again() {
    let tmp = Tmp::new();
    let (mut d, cpu, rio) = bus_page(&tmp);
    bus_line(&mut d, &cpu, &rio, true);
    assert_eq!(
        d.shell_mut().dispatch("cable.from_wires", &json!({})),
        Outcome::Done
    );
    d.settle();
    assert_eq!(d.shell_mut().submit_form(), Outcome::Done);
    d.settle();
    let cables = |d: &mut ew_ui::visual::Driver| -> Vec<String> {
        crate::own_parts::records(d)
            .into_iter()
            .filter(|r| r.get("cable").is_some() && r.get("tag").is_some())
            .map(|r| r["parts"][0]["part"]["copy"].to_string())
            .collect()
    };
    assert_eq!(cables(&mut d).len(), 1, "one cable");
    assert_eq!(
        d.shell_mut().dispatch("cable.from_wires", &json!({})),
        Outcome::Done
    );
    d.settle();
    let new_cable = option(&mut d, "cable", "A new cable");
    d.shell_mut().set_form_field("cable", &new_cable);
    let proposed = field_value(&mut d, "tag");
    assert_eq!(proposed, "-2W1", "the replaced cable's tag is free again");
    let other = option(&mut d, "part", "EW-GEN-CBL-26");
    d.shell_mut().set_form_field("part", &other);
    assert_eq!(d.shell_mut().submit_form(), Outcome::Done);
    d.settle();
    let toast = d.shell_mut().toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(toast.contains("-2W1"), "{toast}");
    let now = cables(&mut d);
    assert_eq!(now.len(), 1, "the replaced cable is gone: {now:?}");
    assert!(now[0].contains(&other), "{now:?}");
    assert_eq!(d.shell_mut().dispatch("edit.undo", &json!({})), Outcome::Done);
    d.settle();
    let back = cables(&mut d);
    assert_eq!(back.len(), 1, "{back:?}");
    assert!(!back[0].contains(&other), "the old cable is back: {back:?}");
}

/// On PROFIBUS another cable type chosen for the line's cable and applied was dropped in
/// silence. Now the cable takes the part, its cores following, in one step.
#[test]
fn another_cable_type_for_a_bus_lines_cable_is_the_cables() {
    let tmp = Tmp::new();
    let (mut d, cpu, rio) = bus_page(&tmp);
    bus_line(&mut d, &cpu, &rio, true);
    for change in [false, true] {
        assert_eq!(
            d.shell_mut().dispatch("cable.from_wires", &json!({})),
            Outcome::Done
        );
        d.settle();
        if change {
            let other = option(&mut d, "part", "EW-GEN-CBL-26");
            d.shell_mut().set_form_field("part", &other);
        }
        assert_eq!(d.shell_mut().submit_form(), Outcome::Done);
        d.settle();
    }
    let records = crate::own_parts::records(&mut d);
    let cables: Vec<&serde_json::Value> = records
        .iter()
        .filter(|r| r.get("cable").is_some() && r.get("tag").is_some())
        .collect();
    assert_eq!(cables.len(), 1, "the line's one cable");
    let id = cables[0]["id"].clone();
    let cores = records
        .iter()
        .filter(|r| r.get("core").is_some() && r["cable"] == id)
        .count();
    assert_eq!(cores, 9, "the eight-core cable's cores and its shield");
}

/// On PROFIBUS no cable was asked for when a bus line was drawn. Now a toast says so with
/// Choose cable…, which opens the line's Cable form, and the line's right-click menu has Cable… first.
#[test]
fn a_bus_line_drawn_asks_for_its_cable() {
    let tmp = Tmp::new();
    let (mut d, cpu, rio) = bus_page(&tmp);
    bus_line(&mut d, &cpu, &rio, true);
    let menu = ew_viewmodel::command_bar::canvas_menu(
        d.shell_mut(),
        ew_viewmodel::command_bar::MenuSpot::Object,
        None,
    );
    assert_eq!(
        menu.first().map(|i| i.id),
        Some("cable.from_wires"),
        "Cable… first"
    );
    let toast = d.shell_mut().toast().cloned().expect("a toast");
    assert_eq!(toast.text, "Bus line drawn. It has no cable yet.");
    assert_eq!(
        d.shell_mut().dispatch("select.set", &json!({"ids": []})),
        Outcome::Done
    );
    let run = json!({"entry": toast.serial, "action": "choose_cable"});
    assert_eq!(d.shell_mut().dispatch("notifications.run", &run), Outcome::Done);
    d.settle();
    let Some(Dialog::Form(form)) = d.shell_mut().dialog() else {
        panic!("the Cable form");
    };
    assert_eq!(form.action, "bus.cable");
    let names: Vec<&str> = form.fields.iter().map(|f| f.name.as_ref()).collect();
    assert_eq!(names[..4], ["cable", "part", "tag", "length"]);
}
