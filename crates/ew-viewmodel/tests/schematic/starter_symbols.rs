// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every starter symbol reaches a usable device from the picker: in a new project each symbol of the
//! starter set is placed by its path, with a generic starter part where the starter parts give one, and each
//! auxiliary symbol joins a device by the join chooser. The table [`PATHS`] must name every starter symbol, so a
//! symbol added later fails the test until it has a path. The device's "Add" menu is not built; no path uses it.

use crate::common;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;

use std::collections::BTreeSet;

use common::{Tmp, at, click, done};
use ew_api::Session;
use ew_api::checks;
use ew_api::library::starter::{self, StarterKind};
use ew_api::output::{TableRep, Uuid};
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::{Mode, ShellModel};
use ew_viewmodel::tools::PickerRow;
use serde_json::json;

/// How a starter symbol reaches a device from the picker.
#[derive(Clone, Copy, Debug)]
enum Path {
    /// `place.pick part=<number> template=<index>` on the page of that type: a new device with the starter part.
    Part(&'static str, usize, &'static str),
    /// A part-first strip terminal: `place.pick part=<number>`, the strip chooser's strip row, a click.
    Terminal(&'static str),
    /// A black box with the part's connection points: `place.pick part=<number>` arms the box tool, two clicks.
    BlackBox(&'static str),
    /// An auxiliary symbol: `place.pick symbol`, `place.join` and the chooser's row of the relay placed with
    /// `EW-GEN-RLY-1`, a click; the representation joins the relay's device.
    Join,
    /// No starter part names the symbol: `place.pick symbol=<key> letter=<letter>` on the page of that type, a click.
    Device(&'static str, &'static str),
    /// No starter part names the symbol, which is drawn as a box (an overview module): `place.pick symbol=<key>
    /// letter=<letter>` arms the box tool on the page of that type, two clicks.
    DeviceBox(&'static str, &'static str),
    /// A drawing aid, no device (a junction, a marker, a strip segment), or the bus symbol, which a device's part draws
    /// on a bus page: it is not placed from the picker.
    Aid,
}

const MULTI: &str = "multi_line";
const FLUID: &str = "fluid";
const OVERVIEW: &str = "overview";
const BUS: &str = "bus_topology";

/// Every starter symbol and its path, in key order.
const PATHS: &[(&str, Path)] = &[
    ("ew.bus.dp-connector@qet10", Path::Device("W", BUS)),
    ("ew.bus.dp-port@qet10", Path::Device("A", BUS)),
    ("ew.bus.pn-port@qet10", Path::Device("A", BUS)),
    ("ew.gen.blackbox@qet10", Path::BlackBox("EW-GEN-DI-1")),
    ("ew.gen.bus@qet10", Path::Aid),
    ("ew.gen.cable-marker@qet10", Path::Aid),
    ("ew.gen.external-arrow@qet10", Path::Device("A", MULTI)),
    ("ew.gen.ip@qet10", Path::Device("A", MULTI)),
    ("ew.gen.ip-target@qet10", Path::Device("A", MULTI)),
    ("ew.gen.junction-bevel@qet10", Path::Aid),
    ("ew.gen.junction-dot@qet10", Path::Aid),
    ("ew.gen.strip-segment@qet10", Path::Aid),
    ("ew.gen.wire-marker@qet10", Path::Aid),
    ("ew.iec.coil@qet10", Path::Part("EW-GEN-RLY-1", 0, MULTI)),
    ("ew.iec.contact-co@qet10", Path::Join),
    ("ew.iec.contact-nc@qet10", Path::Join),
    ("ew.iec.contact-no@qet10", Path::Join),
    (
        "ew.iec.emergency-stop@qet10",
        Path::Part("EW-GEN-ESB-1", 0, MULTI),
    ),
    ("ew.iec.fe@qet10", Path::Device("PE", MULTI)),
    ("ew.iec.fuse@qet10", Path::Part("EW-GEN-FUS-1", 0, MULTI)),
    ("ew.iec.heater@qet10", Path::Device("E", MULTI)),
    ("ew.iec.lamp@qet10", Path::Part("EW-GEN-LMP-1", 0, MULTI)),
    ("ew.iec.mcb-1p@qet10", Path::Part("EW-GEN-MCB-1", 0, MULTI)),
    ("ew.iec.mcb-1pn@qet10", Path::Part("EW-GEN-MCB-2", 0, MULTI)),
    ("ew.iec.mcb-2p@qet10", Path::Part("EW-GEN-MCB-4", 0, MULTI)),
    ("ew.iec.mcb-3p@qet10", Path::Part("EW-GEN-MCB-3", 0, MULTI)),
    ("ew.iec.motor-3ph@qet10", Path::Part("EW-GEN-MOT-1", 0, MULTI)),
    ("ew.iec.pe@qet10", Path::Device("PE", MULTI)),
    ("ew.iec.plug-pin@qet10", Path::Device("X", MULTI)),
    (
        "ew.iec.position-switch-no@qet10",
        Path::Part("EW-GEN-POS-1", 0, MULTI),
    ),
    (
        "ew.iec.proximity-sensor-pnp@qet10",
        Path::Part("EW-GEN-PRX-1", 0, MULTI),
    ),
    ("ew.iec.psu-ac-dc@qet10", Path::Part("EW-GEN-PSU-1", 0, MULTI)),
    ("ew.iec.pushbutton-nc@qet10", Path::Part("EW-GEN-PB-2", 0, MULTI)),
    ("ew.iec.pushbutton-no@qet10", Path::Part("EW-GEN-PB-1", 0, MULTI)),
    ("ew.iec.rcd-2p@qet10", Path::Part("EW-GEN-RCD-1", 0, MULTI)),
    ("ew.iec.resistor@qet10", Path::Device("R", MULTI)),
    (
        "ew.iec.selector-switch-no@qet10",
        Path::Part("EW-GEN-SEL-1", 0, MULTI),
    ),
    ("ew.iec.switch-1p@qet10", Path::Part("EW-GEN-SW-1", 0, MULTI)),
    (
        "ew.iec.switch-2p-manual@qet10",
        Path::Part("EW-GEN-SW-2", 0, MULTI),
    ),
    (
        "ew.iec.switch-3p-manual@qet10",
        Path::Part("EW-GEN-SW-3", 0, MULTI),
    ),
    ("ew.iec.terminal-pe@qet10", Path::Terminal("EW-GEN-TRM-2")),
    ("ew.iec.terminal@qet10", Path::Terminal("EW-GEN-TRM-1")),
    ("ew.iec.thermostat-nc@qet10", Path::Device("B", MULTI)),
    ("ew.iec.transformer-1ph@qet10", Path::Device("T", MULTI)),
    ("ew.iec.valve-coil@qet10", Path::Part("EW-GEN-VLV-1", 1, MULTI)),
    ("ew.iec.valve-solenoid@qet10", Path::Device("Y", MULTI)),
    ("ew.iso.cylinder-double-acting@qet10", Path::Device("M", FLUID)),
    ("ew.iso.process-valve-2way@qet10", Path::Device("Q", FLUID)),
    (
        "ew.iso.valve-3-2-sol-spring@qet10",
        Path::Part("EW-GEN-VLV-2", 0, FLUID),
    ),
    (
        "ew.iso.valve-5-2-sol-spring@qet10",
        Path::Part("EW-GEN-VLV-1", 0, FLUID),
    ),
    ("ew.iso.air-supply@qet10", Path::Device("X", FLUID)),
    ("ew.iso.bulkhead@qet10", Path::Device("X", FLUID)),
    ("ew.iso.check-valve@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.cylinder-single-acting@qet10", Path::Device("M", FLUID)),
    ("ew.iso.ejector@qet10", Path::Device("G", FLUID)),
    ("ew.iso.filter@qet10", Path::Device("R", FLUID)),
    ("ew.iso.flow-control-one-way@qet10", Path::Device("R", FLUID)),
    ("ew.iso.frl@qet10", Path::Device("R", FLUID)),
    ("ew.iso.gripper-parallel@qet10", Path::Device("M", FLUID)),
    ("ew.iso.ip@qet10", Path::Device("A", FLUID)),
    ("ew.iso.ip-target@qet10", Path::Device("A", FLUID)),
    ("ew.iso.lubricator@qet10", Path::Device("R", FLUID)),
    ("ew.iso.plug-fluid@qet10", Path::Device("X", FLUID)),
    ("ew.iso.pressure-gauge@qet10", Path::Device("P", FLUID)),
    ("ew.iso.pressure-switch@qet10", Path::Device("B", FLUID)),
    ("ew.iso.quick-coupling@qet10", Path::Device("X", FLUID)),
    ("ew.iso.quick-exhaust@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.regulator@qet10", Path::Device("R", FLUID)),
    ("ew.iso.semi-rotary-drive@qet10", Path::Device("M", FLUID)),
    ("ew.iso.shuttle-valve@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.silencer@qet10", Path::Device("R", FLUID)),
    ("ew.iso.suction-cup@qet10", Path::Device("U", FLUID)),
    ("ew.iso.throttle@qet10", Path::Device("R", FLUID)),
    ("ew.iso.two-pressure-valve@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.vacuum-switch@qet10", Path::Device("B", FLUID)),
    ("ew.iso.valve-2-2-nc-sol-spring@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.valve-2x3-2-nc@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.valve-3-2-no-sol-spring@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.valve-5-2-pilot-spring@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.valve-5-2-sol-sol@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.valve-5-3-cc@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.valve-5-3-ec@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.valve-5-3-pc@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.valve-on-off@qet10", Path::Device("Q", FLUID)),
    ("ew.iso.valve-supply-plate@qet10", Path::Device("Q", FLUID)),
    // The basic pneumatic parts' own symbols.
    ("ew.iso.air-reservoir@qet10", Path::Part("EW-GEN-RES-1", 0, FLUID)),
    (
        "ew.iso.condensate-drain@qet10",
        Path::Part("EW-GEN-DRN-1", 0, FLUID),
    ),
    (
        "ew.iso.cylinder-double-acting-cushioned@qet10",
        Path::Part("EW-GEN-CYL-4", 0, FLUID),
    ),
    (
        "ew.iso.cylinder-double-acting-magnetic@qet10",
        Path::Part("EW-GEN-CYL-3", 0, FLUID),
    ),
    (
        "ew.iso.cylinder-double-acting-cushioned-magnetic@qet10",
        Path::Device("M", FLUID),
    ),
    (
        "ew.iso.cylinder-rodless@qet10",
        Path::Part("EW-GEN-CYL-5", 0, FLUID),
    ),
    (
        "ew.iso.cylinder-sensor@qet10",
        Path::Part("EW-GEN-CYS-1", 0, FLUID),
    ),
    ("ew.iso.distributor@qet10", Path::Part("EW-GEN-DIS-1", 0, FLUID)),
    ("ew.iso.exhaust@qet10", Path::Part("EW-GEN-EXH-1", 0, FLUID)),
    (
        "ew.iso.filter-auto-drain@qet10",
        Path::Part("EW-GEN-FIL-3", 0, FLUID),
    ),
    (
        "ew.iso.filter-manual-drain@qet10",
        Path::Part("EW-GEN-FIL-2", 0, FLUID),
    ),
    ("ew.iso.frl-detailed@qet10", Path::Part("EW-GEN-FRL-2", 0, FLUID)),
    (
        "ew.iso.regulator-gauge@qet10",
        Path::Part("EW-GEN-REG-2", 0, FLUID),
    ),
    ("ew.iso.soft-start@qet10", Path::Part("EW-GEN-SSV-1", 0, FLUID)),
    (
        "ew.iso.valve-3-2-lever@qet10",
        Path::Part("EW-GEN-VLV-10", 0, FLUID),
    ),
    (
        "ew.iso.valve-3-2-pushbutton@qet10",
        Path::Part("EW-GEN-VLV-9", 0, FLUID),
    ),
    (
        "ew.iso.valve-3-2-roller@qet10",
        Path::Part("EW-GEN-VLV-13", 0, FLUID),
    ),
    (
        "ew.iso.valve-5-2-lever@qet10",
        Path::Part("EW-GEN-VLV-12", 0, FLUID),
    ),
    (
        "ew.iso.valve-5-2-pushbutton@qet10",
        Path::Part("EW-GEN-VLV-11", 0, FLUID),
    ),
    ("ew.ovw.module-wide@qet10", Path::DeviceBox("A", OVERVIEW)),
    ("ew.ovw.module@qet10", Path::DeviceBox("A", OVERVIEW)),
    ("ew.ovw.valve-top@qet10", Path::DeviceBox("Q", OVERVIEW)),
];

/// The starter symbols of the `@qet10` family, the family the picker lists on a page of the new project's grid.
///
/// The starter ships every symbol in two grid families, `<key>` and `<key>@qet10`, with the same function definition;
/// the two must name the same symbols, so a symbol added to either family needs a path here.
fn starter_symbols() -> BTreeSet<&'static str> {
    let symbols = || starter::items().iter().filter(|i| i.kind == StarterKind::Symbol);
    let qet: BTreeSet<&str> = symbols().filter_map(|i| i.key.strip_suffix("@qet10")).collect();
    let native: BTreeSet<&str> = symbols()
        .filter(|i| !i.key.contains('@'))
        .map(|i| i.key)
        .collect();
    assert_eq!(qet, native, "the two grid families name the same symbols");
    symbols()
        .map(|i| i.key)
        .filter(|k| k.ends_with("@qet10"))
        .collect()
}

/// A new project with one page of each type a path uses: 101 multi-line, 102 fluid, 103 overview, 104 bus topology,
/// and the strip `-X`.
fn new_project(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.new_project_in(
        Mode::Headless,
        &[
            ("101", MULTI, MULTI),
            ("102", FLUID, FLUID),
            ("103", OVERVIEW, OVERVIEW),
            ("104", BUS, BUS),
        ],
    );
    done(&mut s, "strip.new", json!({"letter": "X"}));
    s
}

/// The grid index the next symbol placed on a page of type `ty` stands at, that page shown: twelve to a page, four across
/// and three down, 24 grid steps apart, inside the frame's drawing area, which a click keeps a symbol in; after every
/// twelve a new page of the type (`<folio><n>`). A box (`row`) takes a row of its own: a part's box can be as wide as
/// the row, and a symbol clicked inside it would join its device.
fn spot(
    s: &mut ShellModel,
    ty: &'static str,
    placed_on: &mut std::collections::BTreeMap<&str, i64>,
    row: bool,
) -> (i64, i64) {
    let i = placed_on.entry(ty).or_default();
    if row {
        *i = (*i + 3) / 4 * 4;
    }
    let (page, k) = (*i / 12, *i % 12);
    *i += if row { 4 } else { 1 };
    goto(s, ty);
    if page > 0 {
        let folio = format!("{}{page}", folio_of(ty));
        if s.dispatch("page.goto", &json!({ "folio": folio })) != ew_viewmodel::shell::Outcome::Done {
            done(s, "page.new", json!({"folio": folio, "type": ty, "title": ty}));
            done(s, "page.goto", json!({ "folio": folio }));
        }
        done(s, "view.zoom_actual", json!({}));
    }
    (8 + (k % 4) * 24, 10 + (k / 4) * 24)
}

/// The folio of the new project's page of type `ty`.
fn folio_of(ty: &str) -> &'static str {
    match ty {
        MULTI => "101",
        FLUID => "102",
        OVERVIEW => "103",
        _ => "104",
    }
}

fn goto(s: &mut ShellModel, ty: &str) {
    done(s, "page.goto", json!({ "folio": folio_of(ty) }));
    done(s, "view.zoom_actual", json!({}));
}

/// The sheet point of grid index `k`.
fn grid(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    let sn = &s.canvas().unwrap().page().snapper;
    sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)))
}

/// A placement click with Alt (no snapping to a neighbour) at grid index `k`.
fn place_at(s: &mut ShellModel, k: (i64, i64)) {
    let p = grid(s, k);
    done(s, "canvas.press", at(p, json!({"alt": true})));
    done(s, "canvas.release", at(p, json!({"alt": true})));
}

fn reps(s: &ShellModel) -> Vec<TableRep> {
    s.canvas().unwrap().page().tables.reps.clone()
}

/// The representations of this page that are new since `before`.
fn new_reps(s: &ShellModel, before: &[TableRep]) -> Vec<TableRep> {
    reps(s)
        .into_iter()
        .filter(|r| before.iter().all(|b| b.id != r.id))
        .collect()
}

/// The tag a representation prints (its first CP's label before `:`).
fn tag_of(s: &ShellModel, rep: &TableRep) -> String {
    let t = &s.canvas().unwrap().page().tables;
    let label = &t.cps.iter().find(|c| c.rep == rep.id).unwrap().label;
    label.rsplit_once(':').unwrap().0.to_owned()
}

/// Draws a box from grid index `k` with the armed box tool: two clicks.
fn draw_box(s: &mut ShellModel, key: &str, (x, y): (i64, i64)) {
    assert_eq!(s.tool().name(), "black_box", "{key}");
    let (a, b) = (grid(s, (x, y)), grid(s, (x + 12, y + 8)));
    click(s, a, json!({}));
    click(s, b, json!({}));
}

/// What a path placed: the representation of the symbol, the part number its device must carry, and the device it
/// must join.
struct Placed {
    key: &'static str,
    rep: TableRep,
    part: Option<&'static str>,
    joins: Option<Uuid>,
}

#[test]
fn every_starter_symbol_reaches_a_usable_device_from_the_picker() {
    let tabled: BTreeSet<&str> = PATHS.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        tabled,
        starter_symbols(),
        "every starter symbol needs a path in PATHS"
    );
    place_every_symbol(false);
}

/// The symbols of [`every_starter_symbol_reaches_a_usable_device_from_the_picker`] that are placed on the fluid page,
/// in a project of their own: each action of the shell costs more as the project grows, and the two halves run beside
/// each other.
#[test]
fn every_fluid_starter_symbol_reaches_a_usable_device_from_the_picker() {
    place_every_symbol(true);
}

/// The page a path places its symbol on; `None` for an aid, which is no device symbol.
fn page_of(path: Path) -> Option<&'static str> {
    match path {
        Path::Part(_, _, page) | Path::Device(_, page) | Path::DeviceBox(_, page) => Some(page),
        Path::Aid => None,
        _ => Some(MULTI),
    }
}

/// Places every symbol of [`PATHS`] whose page is (`fluid`) or is not the fluid page through the picker in a new
/// project, saves it, and checks each device's parts after reopening and that no starter part is incomplete.
fn place_every_symbol(fluid: bool) {
    let tmp = Tmp::new("starter-symbols");
    let mut s = new_project(&tmp);
    let mut placed: Vec<Placed> = Vec::new();
    let mut placed_on: std::collections::BTreeMap<&str, i64> = std::collections::BTreeMap::new();
    // The relay the auxiliary contacts join.
    let at = spot(&mut s, MULTI, &mut placed_on, false);
    let relay = {
        let before = reps(&s);
        done(
            &mut s,
            "place.pick",
            json!({"part": "EW-GEN-RLY-1", "template": 0}),
        );
        place_at(&mut s, at);
        done(&mut s, "ui.dismiss", json!({}));
        let [rep] = new_reps(&s, &before).try_into().expect("one relay coil");
        rep
    };
    let relay_tag = tag_of(&s, &relay);
    for &(key, path) in PATHS {
        let (before, at) = {
            let Some(page) = page_of(path) else { continue };
            if (page == FLUID) != fluid {
                continue;
            }
            let row = matches!(path, Path::BlackBox(_) | Path::DeviceBox(..));
            let at = spot(&mut s, page, &mut placed_on, row);
            (reps(&s), at)
        };
        let (part, joins) = match path {
            Path::Part(number, template, _) => {
                done(
                    &mut s,
                    "place.pick",
                    json!({"part": number, "template": template}),
                );
                place_at(&mut s, at);
                (Some(number), None)
            }
            Path::Terminal(number) => {
                done(&mut s, "place.pick", json!({ "part": number }));
                let picker = s.picker().unwrap_or_else(|| panic!("{key}: the strip chooser"));
                let row = picker
                    .rows
                    .iter()
                    .position(|r| matches!(r, PickerRow::Strip(_)))
                    .unwrap_or_else(|| panic!("{key}: the strip -X in {:?}", picker.rows));
                done(&mut s, "picker.choose", json!({ "row": row }));
                place_at(&mut s, at);
                (Some(number), None)
            }
            Path::BlackBox(number) => {
                done(&mut s, "place.pick", json!({ "part": number }));
                draw_box(&mut s, key, at);
                (Some(number), None)
            }
            Path::DeviceBox(letter, _) => {
                done(&mut s, "place.pick", json!({"symbol": key, "letter": letter}));
                draw_box(&mut s, key, at);
                (None, None)
            }
            Path::Join => {
                done(&mut s, "place.pick", json!({"symbol": key, "letter": "K"}));
                done(&mut s, "place.join", json!({}));
                done(&mut s, "chooser.type", json!({ "text": relay_tag }));
                done(&mut s, "chooser.choose", json!({}));
                place_at(&mut s, at);
                (None, relay.device)
            }
            Path::Device(letter, _) => {
                done(&mut s, "place.pick", json!({"symbol": key, "letter": letter}));
                place_at(&mut s, at);
                (None, None)
            }
            Path::Aid => unreachable!(),
        };
        done(&mut s, "ui.dismiss", json!({}));
        done(&mut s, "ui.dismiss", json!({}));
        let new = new_reps(&s, &before);
        let rep = new
            .iter()
            .find(|r| r.symbol_key == key)
            .unwrap_or_else(|| panic!("{key} ({path:?}) placed nothing of its own: {new:?}"))
            .clone();
        assert!(rep.device.is_some(), "{key}: a device");
        if let Some(d) = joins {
            assert_eq!(rep.device, Some(d), "{key} joins the relay {relay_tag}");
        }
        placed.push(Placed {
            key,
            rep,
            part,
            joins,
        });
    }
    // The relay's own coil carries the relay part; the aids are no device symbol.
    placed.push(Placed {
        key: "ew.iec.coil@qet10",
        rep: relay.clone(),
        part: Some("EW-GEN-RLY-1"),
        joins: None,
    });
    done(&mut s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.0.join("new.ew"), "test").unwrap();
    let q = session.query();
    for p in &placed {
        let device = p.rep.device.unwrap();
        let (_, d) = q
            .devices()
            .iter()
            .find(|(id, _)| id.as_uuid() == device)
            .unwrap_or_else(|| panic!("{}: the device after reopening", p.key));
        let numbers: Vec<String> = d
            .parts
            .iter()
            .filter_map(|u| {
                q.parts()
                    .iter()
                    .find(|(id, _)| id.as_uuid() == u.part.copy.as_uuid())
                    .map(|(_, c)| c.item.part_number.as_str().to_owned())
            })
            .collect();
        assert_eq!(numbers.len(), d.parts.len(), "{}: every part use is held", p.key);
        match (p.part, p.joins) {
            (Some(n), _) => assert_eq!(numbers, [n], "{}", p.key),
            (None, Some(_)) => assert_eq!(numbers, ["EW-GEN-RLY-1"], "{}: the relay's part", p.key),
            (None, None) => assert!(numbers.is_empty(), "{}: {numbers:?}", p.key),
        }
    }
    let findings: Vec<String> = checks::run(&q, &checks::FULL, checks::CheckMode::Online)
        .findings
        .into_iter()
        .filter(|f| f.rule == "EW-CORE-042")
        .map(|f| f.message())
        .collect();
    assert!(
        findings.is_empty(),
        "the starter parts are complete: {findings:?}"
    );
}

/// The letter a new project (identifier set EN 81346-2:2009) gives each generic starter part placed from the
/// picker without a letter of its own: the selector switch and the one-pole on/off switch S (a manual command,
/// by IEC 81346-2:2019), not the switching device's Q or the relay's K. The solenoid valve, whose main function is its
/// valve, is placed on a fluid page: `valve_solenoids` checks its Q.
#[test]
fn a_new_project_gives_each_starter_part_its_iec_81346_letter() {
    let tmp = Tmp::new("starter-letters");
    let mut s = new_project(&tmp);
    goto(&mut s, MULTI);
    for (k, (number, letter)) in (0i64..).zip([
        ("EW-GEN-RLY-1", "K"),
        ("EW-GEN-PB-1", "S"),
        ("EW-GEN-SEL-1", "S"),
        ("EW-GEN-SW-1", "S"),
        ("EW-GEN-POS-1", "B"),
        ("EW-GEN-LMP-1", "E"),
    ]) {
        let before = reps(&s);
        done(&mut s, "place.pick", json!({"part": number, "template": 0}));
        place_at(&mut s, (8 + k * 24, 10));
        done(&mut s, "ui.dismiss", json!({}));
        done(&mut s, "ui.dismiss", json!({}));
        let new = new_reps(&s, &before);
        let rep = new.first().unwrap_or_else(|| panic!("{number} placed nothing"));
        let tag = tag_of(&s, rep);
        let got: String = tag
            .trim_start_matches('-')
            .chars()
            .skip_while(char::is_ascii_digit)
            .take_while(char::is_ascii_uppercase)
            .collect();
        assert_eq!(got, letter, "{number}: tag {tag}");
    }
}

/// A drawing aid is no device symbol: its function definition is no device function (no letter, no slot).
#[test]
fn the_aids_are_no_device_symbols() {
    let tmp = Tmp::new("starter-aids");
    let mut s = new_project(&tmp);
    goto(&mut s, MULTI);
    for &(key, path) in PATHS {
        if !matches!(path, Path::Aid) {
            continue;
        }
        let before = reps(&s);
        let _ = s.dispatch("place.pick", &json!({"symbol": key, "letter": "A"}));
        let p = grid(&s, (40, 40));
        let _ = s.dispatch("canvas.press", &at(p, json!({"alt": true})));
        let _ = s.dispatch("canvas.release", &at(p, json!({"alt": true})));
        let _ = s.dispatch("ui.dismiss", &json!({}));
        let _ = s.dispatch("ui.dismiss", &json!({}));
        assert!(
            new_reps(&s, &before).iter().all(|r| r.device.is_none()),
            "{key} is an aid, it gives no device"
        );
    }
}

/// Starter symbols clicked in the Insert symbol list must do something (a choice refused for want of a letter code
/// shows no refusal in the window). On a page of each type, every row
/// of the list is greyed with its reason in words, never for want of a letter code, or its choice arms a tool or opens
/// a chooser; and what the program draws itself (a junction's dot, a cable's marker) is no row.
#[test]
fn every_row_of_the_insert_symbol_list_arms_a_tool_or_says_why_not() {
    use ew_api::output::PlacedBy;
    let tmp = Tmp::new("starter-rows");
    let mut s = new_project(&tmp);
    for ty in [MULTI, FLUID, OVERVIEW, BUS] {
        goto(&mut s, ty);
        done(&mut s, "tool.place", json!({}));
        let picker = s.picker().expect("the picker").clone();
        assert!(!picker.rows.is_empty(), "{ty}");
        for (k, row) in picker.rows.iter().enumerate() {
            let line = picker.row_line(*row);
            if let PickerRow::Symbol(i) = row {
                assert_ne!(
                    picker.catalogue.symbols[*i].placed_by,
                    PlacedBy::Program,
                    "{ty}: {line}"
                );
            }
            if let Some(reason) = picker.disabled(*row) {
                // The air supply is not greyed for want of a letter code. Every shipped symbol is
                // placeable: the project's identifier set maps its category to a letter code.
                assert_ne!(
                    reason,
                    ew_viewmodel::key!("reason-letter-needed"),
                    "{ty}: {line} cannot be placed"
                );
                let words = picker.disabled_words(*row).unwrap_or_default();
                assert!(!words.is_empty(), "{ty}: {line} is greyed without a reason");
                continue;
            }
            done(&mut s, "tool.place", json!({}));
            done(&mut s, "picker.row", json!({ "to": k }));
            done(&mut s, "picker.choose", json!({}));
            let tool = common::state(&s)["canvas"]["tool"]["name"].clone();
            assert!(
                tool != json!("select") || s.picker().is_some(),
                "{ty}: {line} leaves the window as it was"
            );
            for _ in 0..2 {
                let _ = s.dispatch("ui.dismiss", &json!({}));
            }
        }
    }
    // A wire marker and an interruption point arm their own tools.
    goto(&mut s, MULTI);
    for (symbol, tool) in [("wire-marker", "marker"), ("ip", "ip"), ("ip-target", "ip")] {
        done(&mut s, "tool.place", json!({}));
        let picker = s.picker().expect("the picker");
        let key = format!("ew.gen.{symbol}@qet10");
        let k = picker
            .rows
            .iter()
            .position(|r| matches!(r, PickerRow::Symbol(i) if picker.catalogue.symbols[*i].key == key))
            .unwrap_or_else(|| panic!("no row {key}"));
        done(&mut s, "picker.row", json!({ "to": k }));
        done(&mut s, "picker.choose", json!({}));
        assert_eq!(
            common::state(&s)["canvas"]["tool"]["name"],
            json!(tool),
            "{symbol}"
        );
        let _ = s.dispatch("ui.dismiss", &json!({}));
    }
    s.shutdown();
}

/// The text of the selection's Parts row.
fn parts_text(s: &ShellModel) -> String {
    let sheet = s.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, "device/parts").expect("the Parts row");
    match &row.value {
        RowValue::One { text, .. } => text.clone(),
        other => format!("{other:?}"),
    }
}

/// The Parts row of a device in a new project opens the part dialog, which offers the starter parts (the project
/// holds none); choosing one embeds it with its closure and assigns it in one undo step.
#[test]
fn the_parts_row_takes_a_starter_part_in_one_undo_step() {
    let tmp = Tmp::new("starter-parts-row");
    let mut s = new_project(&tmp);
    goto(&mut s, MULTI);
    let before = reps(&s);
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.lamp@qet10", "letter": "P"}),
    );
    place_at(&mut s, (20, 20));
    done(&mut s, "ui.dismiss", json!({}));
    let [lamp] = new_reps(&s, &before).try_into().expect("one lamp");
    let tag = tag_of(&s, &lamp);
    done(&mut s, "select.set", json!({ "refs": [format!("tag:{tag}")] }));
    let empty = parts_text(&s);
    done(&mut s, "props.edit", json!({"row": "device/parts"}));
    let Some(ew_viewmodel::shell::Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
        panic!("the part dialog")
    };
    assert!(
        c.offers.iter().any(|o| o.part_number == "EW-GEN-LMP-1"),
        "the starter lamp"
    );
    let rev = s.revision();
    done(&mut s, "part.pick", json!({"part": "EW-GEN-LMP-1"}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one commit");
    assert_eq!(parts_text(&s), "EW-GEN-LMP-1 × 1");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(parts_text(&s), empty, "one undo step takes the part back");
    done(&mut s, "edit.redo", json!({}));
    assert_eq!(parts_text(&s), "EW-GEN-LMP-1 × 1");
}

/// The starter relay templates its four changeover contacts. Placing the relay's coil makes the four
/// contacts as unplaced slots; each contact symbol joined to the relay fills the next slot, and every contact prints
/// its own designations (11-12-14, 21-22-24, ...) on the CPs its symbol draws, not the first contact's.
#[test]
fn the_starter_relays_contacts_are_its_template_slots_with_their_own_designations() {
    let tmp = Tmp::new("starter-relay-contacts");
    let mut s = new_project(&tmp);
    goto(&mut s, MULTI);
    let before = reps(&s);
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-RLY-1", "template": 0}),
    );
    place_at(&mut s, (8, 10));
    done(&mut s, "ui.dismiss", json!({}));
    let [relay] = new_reps(&s, &before).try_into().expect("one relay coil");
    let tag = tag_of(&s, &relay);
    let mut printed: Vec<Vec<String>> = Vec::new();
    for k in 0..4i64 {
        let before = reps(&s);
        done(
            &mut s,
            "place.pick",
            json!({"symbol": "ew.iec.contact-co@qet10", "letter": "K"}),
        );
        done(&mut s, "place.join", json!({}));
        done(&mut s, "chooser.type", json!({ "text": tag }));
        done(&mut s, "chooser.choose", json!({}));
        place_at(&mut s, (32 + 24 * k, 10));
        done(&mut s, "ui.dismiss", json!({}));
        done(&mut s, "ui.dismiss", json!({}));
        let [contact] = new_reps(&s, &before).try_into().expect("one contact");
        assert_eq!(contact.device, relay.device, "contact {k} joins the relay");
        let t = &s.canvas().unwrap().page().tables;
        let mut cps: Vec<(u16, String)> = t
            .cps
            .iter()
            .filter(|c| c.rep == contact.id)
            .map(|c| (c.idx, c.label.rsplit_once(':').unwrap().1.to_owned()))
            .collect();
        cps.sort();
        printed.push(cps.into_iter().map(|(_, d)| d).collect());
    }
    assert_eq!(
        printed,
        [
            ["11", "12", "14"],
            ["21", "22", "24"],
            ["31", "32", "34"],
            ["41", "42", "44"],
        ],
        "each contact fills its own template slot"
    );
}

/// Whether the project holds the relay EW-GEN-RLY-1 and the coil symbol, as the picker's catalogue lists them (a
/// library part the project does not hold has `library`, a starter symbol it does not hold no `copy`).
fn relay_held(s: &mut ShellModel) -> (bool, bool) {
    done(s, "tool.place", json!({}));
    let cat = std::sync::Arc::clone(&s.picker().expect("the picker").catalogue);
    done(s, "ui.dismiss", json!({}));
    let part = cat
        .parts
        .iter()
        .find(|p| p.part_number == "EW-GEN-RLY-1")
        .expect("the relay row");
    let symbol = cat
        .symbols
        .iter()
        .find(|r| r.key == "ew.iec.coil@qet10")
        .expect("the coil row");
    (part.library.is_none(), symbol.copy.is_some())
}

/// placing EW-GEN-RLY-1 from the picker in a new project is one commit, so one undo step: the placement
/// carries the relay's closure (the part, its FnDefs and manufacturer, the coil symbol), and undo takes the device
/// and the copies back together. The recorded command alone places the relay in another new project.
#[test]
fn a_library_part_from_the_picker_is_one_undo_step_and_its_command_replays() {
    let tmp = Tmp::new("ft656-relay");
    let mut s = new_project(&tmp);
    goto(&mut s, MULTI);
    assert_eq!(relay_held(&mut s), (false, false), "a new project holds neither");
    let before = reps(&s);
    let rev = s.revision();
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-RLY-1", "template": 0}),
    );
    assert_eq!(s.revision(), rev, "the pick commits nothing");
    place_at(&mut s, (8, 10));
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one commit");
    let placed = s.recorded_commands().last().expect("the placement").clone();
    assert_eq!(placed.cmd, "device.place");
    let kinds: Vec<&str> = placed.params["copies"]
        .as_array()
        .expect("copies")
        .iter()
        .map(|c| c["$k"].as_str().unwrap_or_default())
        .collect();
    // The maker travels not: the project holds it already with its workshop stock.
    for kind in ["symbol", "fndef", "part"] {
        assert!(kinds.contains(&kind), "{kind} in {kinds:?}");
    }
    assert_eq!(new_reps(&s, &before).len(), 1, "the coil");
    assert_eq!(relay_held(&mut s), (true, true));
    // One undo: the device and the copies go together.
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 2), "the undo is one step");
    assert!(new_reps(&s, &before).is_empty(), "the coil is gone");
    assert_eq!(relay_held(&mut s), (false, false), "and so are the copies");
    // The recorded command, on another new project's page, places the relay without a library lookup.
    let tmp2 = Tmp::new("ft656-replay");
    let mut t = new_project(&tmp2);
    goto(&mut t, MULTI);
    let mut params = placed.params.clone();
    params["page"] = json!(t.canvas().unwrap().page().tables.page.to_string());
    let before = reps(&t);
    done(
        &mut t,
        "command.run",
        json!({"cmd": "device.place", "params": params}),
    );
    let new = new_reps(&t, &before);
    assert_eq!(new.len(), 1, "the replayed coil");
    assert_eq!(new[0].symbol_key, "ew.iec.coil@qet10");
    assert_eq!(relay_held(&mut t), (true, true));
}

/// Whether the project holds the starter symbol `key` (its picker row has a `copy`).
fn symbol_held(s: &mut ShellModel, key: &str) -> bool {
    done(s, "tool.place", json!({}));
    let cat = std::sync::Arc::clone(&s.picker().expect("the picker").catalogue);
    done(s, "ui.dismiss", json!({}));
    cat.symbols
        .iter()
        .find(|r| r.key == key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .copy
        .is_some()
}

/// Places the starter symbol `key` as a new device with `letter` at grid index `k` (one commit) and returns its
/// representation.
fn place_new(s: &mut ShellModel, key: &str, letter: &str, k: (i64, i64)) -> TableRep {
    let before = reps(s);
    done(s, "place.pick", json!({"symbol": key, "letter": letter}));
    place_at(s, k);
    done(s, "ui.dismiss", json!({}));
    let new = new_reps(s, &before);
    assert_eq!(new.len(), 1, "{key}");
    new[0].clone()
}

/// The last recorded command's name and whether it carries `copies`.
fn last_command(s: &ShellModel) -> (String, bool) {
    let last = s.recorded_commands().last().expect("a command").clone();
    let copies = last.params["copies"].as_array().is_some_and(|c| !c.is_empty());
    (last.cmd, copies)
}

/// The exchange flow: exchanging a symbol for a starter symbol the project lacks is one commit
/// (`rep.exchange_symbol` with the symbol's copies), and one undo step takes the copies back with it.
#[test]
fn the_exchange_flow_embeds_its_symbol_in_the_same_undo_step() {
    let tmp = Tmp::new("ft673-exchange");
    let mut s = new_project(&tmp);
    goto(&mut s, MULTI);
    // A coil exchanged for the valve coil, another FnDef with the same CP designations (A1, A2).
    let coil = place_new(&mut s, "ew.iec.coil@qet10", "K", (8, 10));
    const OTHER: &str = "ew.iec.valve-coil@qet10";
    assert!(!symbol_held(&mut s, OTHER), "a new project lacks it");
    let centre = (
        (coil.body[0] + coil.body[2]) / 2,
        (coil.body[1] + coil.body[3]) / 2,
    );
    let p = s.canvas().unwrap().page().snapper.page_to_sheet(centre);
    click(&mut s, p, json!({}));
    let rev = s.revision();
    done(&mut s, "rep.exchange", json!({"symbol": OTHER}));
    assert_eq!(s.revision(), rev, "arming commits nothing");
    done(&mut s, "canvas.press", at(p, json!({})));
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one commit");
    assert_eq!(last_command(&s), ("rep.exchange_symbol".to_owned(), true));
    assert_eq!(
        reps(&s).iter().find(|r| r.id == coil.id).unwrap().symbol_key,
        OTHER
    );
    assert!(symbol_held(&mut s, OTHER));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 2), "the undo is one step");
    assert_eq!(
        reps(&s).iter().find(|r| r.id == coil.id).unwrap().symbol_key,
        coil.symbol_key
    );
    assert!(!symbol_held(&mut s, OTHER), "no copy stays behind");
}

/// The IP tool: placing an interruption point in a new project is one commit (`ip.place` with the IP
/// symbol's copies), and one undo step takes the copies back with it.
#[test]
fn the_ip_tool_embeds_its_symbol_in_the_same_undo_step() {
    let tmp = Tmp::new("ft673-ip");
    let mut s = new_project(&tmp);
    goto(&mut s, MULTI);
    const IP: &str = "ew.gen.ip@qet10";
    assert!(!symbol_held(&mut s, IP), "a new project lacks it");
    let before = reps(&s);
    let rev = s.revision();
    done(&mut s, "tool.ip", json!({}));
    assert_eq!(s.revision(), rev, "arming commits nothing");
    let p = grid(&s, (20, 20));
    click(&mut s, p, json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one commit");
    assert_eq!(last_command(&s), ("ip.place".to_owned(), true));
    assert_eq!(new_reps(&s, &before).len(), 1, "the IP");
    assert!(symbol_held(&mut s, IP));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 2), "the undo is one step");
    assert!(new_reps(&s, &before).is_empty());
    assert!(!symbol_held(&mut s, IP), "no copy stays behind");
}

/// P while routing: a wire ended in a new interruption point in a new project is one commit
/// (`connection.draw_to_ip` with the IP symbol's copies), and one undo step takes the copies back with it.
#[test]
fn p_while_routing_embeds_the_ip_symbol_in_the_same_undo_step() {
    let tmp = Tmp::new("ft673-wire-ip");
    let mut s = new_project(&tmp);
    goto(&mut s, MULTI);
    const IP: &str = "ew.gen.ip@qet10";
    let lamp = place_new(&mut s, "ew.iec.lamp@qet10", "P", (8, 10));
    assert!(!symbol_held(&mut s, IP), "a new project lacks it");
    let cp = {
        let t = &s.canvas().unwrap().page().tables;
        t.cps
            .iter()
            .filter(|c| c.rep == lamp.id)
            .max_by_key(|c| c.at.1)
            .unwrap()
            .at
    };
    let sn = s.canvas().unwrap().page().snapper.clone();
    let before = reps(&s);
    let rev = s.revision();
    done(&mut s, "tool.wire", json!({}));
    done(&mut s, "cursor.set", at(sn.page_to_sheet(cp), json!({})));
    done(&mut s, "canvas.activate", json!({}));
    assert_eq!(s.tool().state(), "routing");
    let k = (sn.grid_index_of(cp.0), sn.grid_index_of(cp.1));
    let end = (sn.page_of_index(k.0), sn.page_of_index(k.1 + 4));
    done(&mut s, "cursor.set", at(sn.page_to_sheet(end), json!({})));
    done(&mut s, "tool.ip", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one commit");
    assert_eq!(last_command(&s), ("connection.draw_to_ip".to_owned(), true));
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(new_reps(&s, &before).len(), 1, "the IP");
    assert!(symbol_held(&mut s, IP));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 2), "the undo is one step");
    assert!(new_reps(&s, &before).is_empty());
    assert!(!symbol_held(&mut s, IP), "no copy stays behind");
}

/// `place.pick device=`: a contact the project lacks joined to a relay is one commit (`device.place` with
/// the contact's copies), and one undo step takes the copies back with it.
#[test]
fn place_pick_device_embeds_the_contact_in_the_same_undo_step() {
    let tmp = Tmp::new("ft673-join");
    let mut s = new_project(&tmp);
    goto(&mut s, MULTI);
    const NO: &str = "ew.iec.contact-no@qet10";
    let coil = place_new(&mut s, "ew.iec.coil@qet10", "K", (8, 10));
    let tag = tag_of(&s, &coil);
    assert!(!symbol_held(&mut s, NO), "a new project lacks it");
    let before = reps(&s);
    let rev = s.revision();
    done(&mut s, "place.pick", json!({"symbol": NO, "device": tag}));
    assert_eq!(s.revision(), rev, "the pick commits nothing");
    place_at(&mut s, (14, 10));
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one commit");
    assert_eq!(last_command(&s), ("device.place".to_owned(), true));
    let new = new_reps(&s, &before);
    assert_eq!(new.len(), 1, "the contact");
    assert_eq!(new[0].device, coil.device, "it joined the relay");
    assert!(symbol_held(&mut s, NO));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 2), "the undo is one step");
    assert!(new_reps(&s, &before).is_empty());
    assert!(!symbol_held(&mut s, NO), "no copy stays behind");
}
