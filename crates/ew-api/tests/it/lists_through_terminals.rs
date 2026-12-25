// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lists tell what the drawing connects: the starter CPU and input card drawn
//! with the Black box tool, the card's pins wired through starter terminals to two starter push buttons, one of them
//! through a cable core. The terminal diagram names what is on each clamp; the PLC overview, the I/O list and the PLC
//! grid call both channels used by their push button, not spare.

use ew_api::output::{NavKind, RowExport, row_export};
use ew_api::{AnyCommand, Session};
use ew_derive::DeviceTag;
use ew_ids::{Id, Uuid};
use ew_schema::{Channel, Device};
use serde_json::{Value, json};

use crate::common::{first_page, library_part, new_project};
use crate::plc_window::place as place_box;

/// Three steps of the page's connection grid.
pub(crate) const STEP: i64 = 7_937_500;

pub(crate) fn run(s: &mut Session, name: &str, params: Value) {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .unwrap_or_else(|e| panic!("{name}: {e:?}"));
}

/// The one ID of `after` that `before` lacks.
pub(crate) fn made(before: Vec<Uuid>, after: Vec<Uuid>) -> Uuid {
    let new: Vec<Uuid> = after.into_iter().filter(|id| !before.contains(id)).collect();
    let [id] = new.as_slice() else {
        panic!("one new record: {new:?}")
    };
    *id
}

pub(crate) fn devices(s: &Session) -> Vec<Uuid> {
    s.query().devices().iter().map(|(id, _)| id.as_uuid()).collect()
}

fn connections(s: &Session) -> Vec<Uuid> {
    s.query()
        .connections()
        .iter()
        .map(|(id, _)| id.as_uuid())
        .collect()
}

/// The one function of device `d`.
pub(crate) fn function_of(s: &Session, d: Uuid) -> Uuid {
    let q = s.query();
    let fs: Vec<Uuid> = q
        .idx()
        .functions_of_device(Id::from_uuid(d))
        .map(|f| f.as_uuid())
        .collect();
    let [f] = fs.as_slice() else {
        panic!("one function: {fs:?}")
    };
    *f
}

fn tag(s: &Session, d: Uuid) -> String {
    s.query()
        .get::<DeviceTag>(Id::<Device>::from_uuid(d))
        .as_ref()
        .as_ref()
        .map(|t| t.short())
        .expect("a tag")
}

pub(crate) fn cp(f: Uuid, idx: u16) -> Value {
    json!({"cp": {"function": f.to_string(), "idx": idx}})
}

/// Places starter part `number` drawn by the starter symbol `key` at `x` with `target` (its `part` filled in); the new
/// device.
pub(crate) fn place(s: &mut Session, number: &str, key: &str, mut target: Value, x: i64) -> Uuid {
    let page = first_page(s);
    let part = library_part(s, number);
    let copies = s
        .starter_embed_part(part, key)
        .expect("the closure resolves")
        .map_or_else(Vec::new, |e| e.copies);
    let symbol = s.starter_symbol_copy(key).expect("a starter symbol");
    if let Some(t) = target.as_object_mut().and_then(|t| t.values_mut().next()) {
        t["part"] = json!(part.to_string());
    }
    let before = devices(s);
    run(
        s,
        "device.place",
        json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [x, 30 * STEP],
            "target": target, "copies": copies}),
    );
    made(before, devices(s))
}

/// The cells of a CSV line; a quoted one may hold a comma.
fn cells(line: &str) -> Vec<String> {
    let (mut out, mut quoted) = (vec![String::new()], false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            c => out.last_mut().expect("a cell").push(c),
        }
    }
    out
}

/// The CSV rows of `csv` as cells by column name, the data rows only.
fn rows(csv: &str) -> Vec<Vec<(String, String)>> {
    let mut lines = csv.lines();
    let header: Vec<String> = lines
        .next()
        .expect("a header")
        .split(',')
        .map(str::to_owned)
        .collect();
    lines
        .filter(|l| l.starts_with("data,"))
        .map(|l| header.iter().cloned().zip(cells(l)).collect())
        .collect()
}

fn get<'r>(row: &'r [(String, String)], column: &str) -> &'r str {
    row.iter()
        .find(|(c, _)| c.starts_with(column))
        .map(|(_, v)| v.as_str())
        .unwrap_or_else(|| panic!("no column {column}: {row:?}"))
}

/// The project of these tests, drawn: [`card_through_terminals`].
struct Wired {
    s: Session,
    card: Uuid,
    strip: Uuid,
    buttons: [Uuid; 2],
    cable: Uuid,
    /// The wires from the card to the terminals.
    inner: [Uuid; 2],
}

/// Input pins 1 and 2 of the card (channels 0 and 1) wired to clamp b of terminals 1 and 2, clamp a of terminal 1 to push
/// button A's contact 13, clamp a of terminal 2 to push button B's contact 13 through core BN of a cable, and a terminal
/// diagram.
fn card_through_terminals() -> Wired {
    let mut s = new_project(3301);
    let page = first_page(&s).to_string();
    place_box(&mut s, "EW-GEN-CPU-1", 1);
    let card = place_box(&mut s, "EW-GEN-DI-1", 2);
    let card_fn = function_of(&s, card);
    let before = devices(&s);
    run(&mut s, "device.create", json!({"letter": "X", "strip": {}}));
    let strip = made(before, devices(&s));
    let (mut ends, mut inner) = (Vec::new(), Vec::new());
    for (n, button) in [(1, "Start"), (2, "Stop")] {
        let terminal = place(
            &mut s,
            "EW-GEN-TRM-1",
            "ew.iec.terminal@qet10",
            json!({"new_terminal": {"strip": strip.to_string(), "designation": n.to_string()}}),
            (4 * n + 1) * STEP,
        );
        let button_dev = place(
            &mut s,
            "EW-GEN-PB-1",
            "ew.iec.pushbutton-no@qet10",
            json!({"from_part": {"letter": "S", "template": 0}}),
            (4 * n + 20) * STEP,
        );
        run(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": [button_dev.to_string()], "path": "function_text",
                "value": button}),
        );
        let (terminal_fn, button_fn) = (function_of(&s, terminal), function_of(&s, button_dev));
        let idx = u16::try_from(n - 1).expect("a pin");
        let before = connections(&s);
        run(
            &mut s,
            "connection.draw",
            json!({"a": cp(card_fn, idx), "b": cp(terminal_fn, 1), "page": page}),
        );
        inner.push(made(before, connections(&s)));
        let before = connections(&s);
        run(
            &mut s,
            "connection.draw",
            json!({"a": cp(terminal_fn, 0), "b": cp(button_fn, 0), "page": page}),
        );
        ends.push((button_dev, made(before, connections(&s))));
    }
    let before = devices(&s);
    run(
        &mut s,
        "cable.create",
        json!({"conductors": [{"core": "BN", "wires": [ends[1].1.to_string()]}]}),
    );
    let cable = made(before, devices(&s));

    // The terminal diagram, a block on the shipped frame as the new-project wizard makes it.
    let [frame, title]: [Value; 2] = [
        include_str!("../../../../content/forms/ew.frame.qet-a4-landscape-nogrid.json"),
        include_str!("../../../../content/forms/ew.titleblock.qet-a4.json"),
    ]
    .map(|t| serde_json::from_str(t).expect("a form"));
    run(
        &mut s,
        "report_block.create",
        json!({"source": {"kind": "terminal_diagram"}, "form": frame["id"], "form_copies": [frame, title],
            "first_folio": 903, "title": "Terminal diagram {n}"}),
    );
    Wired {
        s,
        card,
        strip,
        buttons: [ends[0].0, ends[1].0],
        cable,
        inner: [inner[0], inner[1]],
    }
}

/// Entries 33 and 34: input pins 1 and 2 of the card (channels 0 and 1) wired to clamp b of terminals 1 and 2; clamp a
/// of terminal 1 wired to push button A's contact 13, clamp a of terminal 2 to push button B's contact 13 through core
/// BN of a cable. The terminal diagram names each button's contact (with the cable and core) on side 1 and the card's
/// pin on side 2; the PLC overview, the I/O list and the PLC grid call channels 0 and 1 used by their button, with its
/// function text, and the other channels spare.
#[test]
fn a_channel_wired_through_a_terminal_is_used_and_the_terminal_names_both_ends() {
    let Wired {
        s,
        card,
        strip,
        buttons,
        cable,
        ..
    } = card_through_terminals();
    let (card_tag, cable_tag) = (tag(&s, card), tag(&s, cable));
    let buttons = buttons.map(|d| tag(&s, d));
    let q = s.query();
    let terminals =
        row_export(&q, &RowExport::Terminals { strip: None }, None).expect("the terminal diagram");
    let sides: Vec<(String, String)> = rows(&terminals.csv)
        .iter()
        .map(|r| (get(r, "Side 1").to_owned(), get(r, "Side 2").to_owned()))
        .collect();
    assert_eq!(
        sides,
        [
            (format!("{}:13", buttons[0]), format!("{card_tag}:1")),
            (
                format!("{}:13 via {cable_tag} BN", buttons[1]),
                format!("{card_tag}:2")
            ),
        ],
        "{}",
        terminals.csv
    );

    // A terminal without a text of its own reads what its button does.
    let texts: Vec<String> = (rows(&terminals.csv).iter())
        .map(|r| get(r, "Function text").to_owned())
        .collect();
    assert_eq!(texts, ["Start", "Stop"]);
    // The PLC overview names the card's clamp the wire goes on and the terminal it passes.
    let plc = row_export(&q, &RowExport::Kind("plc_overview".into()), None).expect("plc_overview");
    let way: Vec<(String, String)> = (rows(&plc.csv).iter())
        .filter(|r| get(r, "Module") == card_tag)
        .take(3)
        .map(|r| (get(r, "Clamp").to_owned(), get(r, "Terminal").to_owned()))
        .collect();
    let strip_tag = tag(&s, strip);
    assert_eq!(
        way,
        [
            ("1".to_owned(), format!("{strip_tag}:1")),
            ("2".to_owned(), format!("{strip_tag}:2")),
            ("3".to_owned(), String::new())
        ]
    );

    // The PLC overview and the I/O list: channels 0 and 1 used by their button, the others spare.
    for kind in ["plc_overview", "io_list"] {
        let out = row_export(&q, &RowExport::Kind(kind.into()), None).expect(kind);
        let card_rows: Vec<Vec<(String, String)>> = rows(&out.csv)
            .into_iter()
            .filter(|r| get(r, "Module") == card_tag)
            .collect();
        let seen: Vec<(&str, &str, &str, &str)> = card_rows
            .iter()
            .map(|r| {
                (
                    get(r, "Channel"),
                    get(r, "State"),
                    get(r, "Target"),
                    get(r, "Function text"),
                )
            })
            .collect();
        let mut want = vec![
            ("0", "used", buttons[0].as_str(), "Start"),
            ("1", "used", buttons[1].as_str(), "Stop"),
        ];
        want.extend(["2", "3", "4", "5", "6", "7"].map(|n| (n, "spare", "", "")));
        assert_eq!(seen, want, "{kind}");
    }

    // The PLC grid: the same two channels used by their button.
    drop(q);
    let grid = s.navigator_table(NavKind::PlcGrid);
    let col = |key: &str| grid.columns.iter().position(|c| c.key == key).expect(key);
    for (n, button) in buttons.iter().enumerate() {
        let channel =
            ew_ids::v5::plc_channel_id::<Device, Channel>(Id::from_uuid(card), u16::try_from(n).expect("n"));
        let node = grid
            .nodes
            .iter()
            .find(|r| r.records.first() == Some(&channel.as_uuid()))
            .expect("the channel's row");
        assert_eq!(
            (
                node.cells[col("state")].as_str(),
                node.cells[col("target")].as_str()
            ),
            ("used", button.as_str()),
            "channel {n}"
        );
    }
}

/// Every core of a cable prints its ends in the cable's direction, the one of its overview row, whichever way its signal
/// runs (a sensor's output beside its feed), in the cable overview and in the wire list alike; and the cores come in the
/// order of the terminals they land on, not of their colours.
#[test]
fn a_cable_s_cores_run_one_way_in_the_order_of_their_terminals() {
    let s = crate::common::sample();
    let cables = list(&s, "cable_overview_diagrams");
    let wires = list(&s, "wire_list");
    let is_core = |r: &&Vec<(String, String)>| !get(r, "Core").contains('×');
    // The place in its strip of the terminal an end names, `None` for another end.
    let terminal = |end: &str| {
        let (_, clamp) = end.split_once(':').filter(|(d, _)| d.contains("-X"))?;
        clamp.split('/').next()?.parse::<u32>().ok()
    };
    let (mut against, mut by_terminal) = (0, 0);
    for head in cables.iter().filter(|r| !is_core(r)) {
        let cable = get(head, "Cable");
        let (from, to) = (get(head, "From"), get(head, "To"));
        assert!(
            from.is_empty() || from.split(", ").all(|d| to.split(", ").all(|e| e != d)),
            "{cable}: {from} at both ends"
        );
        let cores: Vec<_> = (cables.iter())
            .filter(is_core)
            .filter(|r| get(r, "Cable") == cable && !get(r, "To").is_empty())
            .collect();
        for core in &cores {
            for end in ["From", "To"] {
                let (at, of_cable) = (get(core, end), get(head, end));
                // An external point stands in the overview by where it comes from.
                let Some((device, _)) = at.split_once(':').filter(|(d, _)| d.starts_with(['-', '+'])) else {
                    continue;
                };
                assert!(
                    of_cable.split(", ").any(|d| d == device),
                    "{cable} {}: {end} is {at}, the cable's {of_cable}",
                    get(core, "Core")
                );
                let no = format!("{cable} {}", get(core, "Core"));
                for wire in wires.iter().filter(|w| get(w, "No.") == no) {
                    assert!(
                        get(wire, end).contains(device),
                        "{no}: the wire list's {end} is {}",
                        get(wire, end)
                    );
                    against += 1;
                }
            }
        }
        let ends: Vec<_> = cores.iter().map(|c| terminal(get(c, "From"))).collect();
        if let Some(places) = ends.into_iter().collect::<Option<Vec<u32>>>() {
            let mut sorted: Vec<&str> = cores.iter().map(|c| get(c, "Core")).collect();
            let printed = sorted.clone();
            sorted.sort_unstable();
            if !get(head, "From").contains(',') {
                assert!(places.is_sorted(), "{cable}: {places:?}");
                by_terminal += usize::from(printed != sorted);
            }
        }
    }
    assert!(against > 0, "a core in both lists");
    assert!(
        by_terminal > 0,
        "a cable whose terminals stand in another order than its colours"
    );
}

/// The rows of the list `kind`, by column.
fn list(s: &Session, kind: &str) -> Vec<Vec<(String, String)>> {
    let list = match kind {
        "terminal_diagram" => RowExport::Terminals { strip: None },
        kind => RowExport::Kind(kind.into()),
    };
    rows(&row_export(&s.query(), &list, None).expect(kind).csv)
}

/// Every row that names `tag` on the pages of the project's list of the kind `kind`, its cells joined.
fn printed(s: &Session, kind: &str, tag: &str) -> Vec<String> {
    let folios: Vec<String> = {
        let q = s.query();
        let of_kind = |b: Id<ew_schema::ReportBlock>| {
            let source = q.report_blocks().get(b).map(|b| b.source.clone());
            matches!(source, Some(ew_schema::ReportSource::Kind(k)) if k.name() == Some(kind))
        };
        (q.get::<ew_derive::PageOrder>(()).entries.iter())
            .filter(|e| matches!(e.page, ew_derive::PageRef::Generated { block, .. } if of_kind(block)))
            .map(|e| e.folio.clone())
            .collect()
    };
    let rows: Vec<String> = (folios.iter())
        .flat_map(|f| s.page_list_table(f).expect("a list").rows)
        .map(|r| r.cells.join("|"))
        .filter(|r| r.contains(tag))
        .collect();
    assert!(!rows.is_empty(), "{kind} names {tag}");
    rows
}

/// The device `tag` given the location `code`, as Properties sets it.
fn give_location(s: &mut Session, tag: &str, code: &str) {
    let device = {
        let q = s.query();
        (q.devices().ids())
            .find(|d| ew_derive::short_tag(&q, *d) == tag)
            .expect("the device")
    };
    let location = location(s, code);
    run(
        s,
        "fields.set",
        json!({"kind": "device", "targets": [device.to_string()], "path": "structure.location", "value": location}),
    );
}

fn location(s: &Session, code: &str) -> String {
    (s.query().structure_nodes().iter())
        .find(|(_, n)| n.code.as_str() == code)
        .map(|(id, _)| id.to_string())
        .expect("the location")
}

/// A list leaves out the location its page's heading prints and no other. The sample's strip -X1041 as a junction box at
/// the machine: the cable list, the terminal diagram, the cut list and the actuator list, all headed +CAB, name it
/// +FLD-X1041, and a cable that runs inside the field names both its ends so; what stands in the cabinet prints bare.
#[test]
fn a_list_leaves_out_no_location_but_the_one_in_its_heading() {
    let mut s = crate::common::sample();
    give_location(&mut s, "-X1041", "FLD");
    let whole = |kind: &str, tag: &str| {
        for row in printed(&s, kind, tag) {
            assert!(!row.contains("+CAB"), "{kind}: {row}");
            for field in ["-X1041", "-104B1", "-201B1", "-201M1", "-103M1"] {
                let bare = row.replace(&format!("+FLD{field}"), "");
                assert!(!bare.contains(field), "{kind}: {row}");
            }
        }
    };
    whole("cable_overview_diagrams", "-104B1");
    whole("cable_overview_diagrams", "-X1011");
    whole("cable_overview_diagrams", "-103M1");
    whole("terminal_diagram", "-104B1");
    whole("terminal_diagram", "-103M1");
    whole("cut_list", "-104B1");
    whole("cut_list", "-103M1");
    whole("actuator_list", "-201M1");
    // The wire list's Side and To stand under its From; the marker at the end keeps the marker's own words.
    let ends: Vec<String> = (printed(&s, "wire_list", "-X1041").iter())
        .filter_map(|r| r.split('|').nth(2).map(str::to_owned))
        .collect();
    assert!(ends.iter().any(|e| e.starts_with("+FLD-X1041:")), "{ends:?}");
    assert!(
        ends.iter()
            .all(|e| !e.starts_with("-X1041") && !e.contains("+CAB")),
        "{ends:?}"
    );
}

/// With a second cabinet on a page of their section, the lists' heading names no location, so they leave none out: a cable inside one of them names
/// both its ends with it. A CSV has no heading either.
#[test]
fn a_list_of_two_cabinets_and_a_csv_print_every_location() {
    let mut s = crate::common::sample();
    for row in list(&s, "cable_overview_diagrams") {
        if get(&row, "Cable") == "-105W1" && !get(&row, "To").is_empty() {
            assert!(get(&row, "From").starts_with("+CAB-104A1"), "{row:?}");
            assert!(get(&row, "To").starts_with("+CAB-201K1"), "{row:?}");
        }
    }
    let one = printed(&s, "cable_overview_diagrams", "-105W1");
    assert!(one.iter().all(|r| !r.contains("+CAB")), "{one:?}");
    let field = location(&s, "FLD");
    run(&mut s, "layout.space.create", json!({"location": field}));
    // The second cabinet's layout page in the lists' section, which then stands in no one location.
    let page = s
        .page_rows()
        .into_iter()
        .find(|p| p.folio == "904")
        .expect("a layout page")
        .id;
    run(
        &mut s,
        "fields.set",
        json!({"kind": "page", "targets": [page.to_string()], "path": "structure.location", "value": field}),
    );
    let two = printed(&s, "cable_overview_diagrams", "-104A1");
    assert!(
        two.iter()
            .all(|r| r.contains("+CAB-104A1") && r.contains("+CAB-201K1")),
        "{two:?}"
    );
    let wires = printed(&s, "wire_list", "-101F1");
    let ends = |row: &String| row.split('|').nth(2).is_some_and(|e| e.starts_with("+CAB-"));
    assert!(wires.iter().all(ends), "{wires:?}");
}

/// The cut list says from where to where each piece runs, so that the fitter need not look its number up: a wire as the
/// wire list names its ends, a cable as the cable list; a rail and a duct run from nowhere.
#[test]
fn the_cut_list_says_from_where_to_where_a_piece_runs() {
    let s = crate::common::sample();
    let cut = list(&s, "cut_list");
    let mut named = 0;
    for wire in list(&s, "wire_list") {
        let no = get(&wire, "No.");
        for piece in cut.iter().filter(|r| !no.is_empty() && get(r, "For") == no) {
            for end in ["From", "To"] {
                let (device, pin) = get(piece, end).rsplit_once(':').expect("a device's pin");
                assert!(
                    get(&wire, end).contains(device),
                    "{no}: {end} {device}:{pin}, {wire:?}"
                );
            }
            named += 1;
        }
    }
    assert!(named > 0, "a wire in both lists");
    for cable in list(&s, "cable_overview_diagrams") {
        if get(&cable, "Core").contains('×') {
            for piece in cut.iter().filter(|r| get(r, "For") == get(&cable, "Cable")) {
                assert_eq!(get(piece, "From"), get(&cable, "From"), "{piece:?}");
                assert_eq!(get(piece, "To"), get(&cable, "To"), "{piece:?}");
            }
        }
    }
    let rail = cut
        .iter()
        .find(|r| get(r, "For").starts_with("Rail "))
        .expect("a rail");
    assert_eq!((get(rail, "From"), get(rail, "To")), ("", ""));
}

/// A signal nobody named reads by its channel's address in every list, the one the PLC overview prints, and by the name
/// a person gives it once he does.
#[test]
fn a_signal_reads_by_its_channel_s_address_in_every_list() {
    let mut w = card_through_terminals();
    let card = tag(&w.s, w.card);
    let addresses: Vec<String> = (list(&w.s, "plc_overview").iter())
        .filter(|r| get(r, "Module") == card)
        .take(2)
        .map(|r| get(r, "Address").to_owned())
        .collect();
    assert!(addresses.iter().all(|a| a.starts_with('I')), "{addresses:?}");
    let potentials = |s: &Session, kind: &str| -> Vec<String> {
        let mut names: Vec<String> = (list(s, kind).iter())
            .map(|r| get(r, "Potential").to_owned())
            .collect();
        names.dedup();
        names
    };
    for kind in ["terminal_diagram", "wire_list", "potential_overview"] {
        assert_eq!(potentials(&w.s, kind), addresses, "{kind}");
    }
    let q = w.s.query();
    let a = q
        .connections()
        .get(Id::from_uuid(w.inner[0]))
        .expect("the wire")
        .a
        .clone();
    drop(q);
    let ew_schema::Endpoint::Cp(f, idx) = a else {
        panic!("a pin")
    };
    // Properties takes the address as no name of the person's: a voltage alone asks for one, until he gave it.
    let voltage_alone = |s: &Session| {
        let end = ew_api::output::TableEnd::Cp {
            function: f.as_uuid(),
            idx,
        };
        let potential = s.potential_at_end(end).expect("the signal's potential");
        let values = s.potential_values("voltage", "24 V DC").expect("a voltage");
        s.potential_command(potential, &values)
    };
    assert!(voltage_alone(&w.s).is_err());
    run(
        &mut w.s,
        "potential.define",
        json!({"at": cp(f.as_uuid(), idx), "name": "START"}),
    );
    assert!(voltage_alone(&w.s).is_ok());
    for kind in ["terminal_diagram", "wire_list", "potential_overview"] {
        let mut seen = potentials(&w.s, kind);
        seen.sort();
        assert_eq!(seen, [addresses[1].as_str(), "START"], "{kind}");
    }
}

/// The Potential Overview prints every size the profile gives the wires of a potential, the smallest first: the sample
/// with its breaker -101F1 rated 32 A has earth wires of several sizes, and the overview printed one wire's for them all.
#[test]
fn the_potential_overview_prints_every_size_of_a_potential() {
    let sample = crate::common::sample();
    let breaker = (devices(&sample).into_iter())
        .find(|d| tag(&sample, *d) == "-101F1")
        .expect("the breaker");
    let (project, mut records, lib) = crate::common::sample_records();
    for r in &mut records {
        if let ew_schema::Record::Device(d) = r
            && d.id.as_uuid() == breaker
        {
            let rated = json!([{"key": "rated_current", "value": {"value": "32", "unit": "A"}}]);
            d.tech_data = serde_json::from_value(rated).expect("technical data");
        }
    }
    let s = crate::common::session_of(project, records, lib);
    let mut sizes = std::collections::BTreeMap::<String, Vec<String>>::new();
    for w in list(&s, "wire_list") {
        // The size's source stands first where the colour has another.
        if get(&w, "Source").split('/').next() == Some("rule") {
            let of = sizes.entry(get(&w, "Potential").to_owned()).or_default();
            of.push(get(&w, "mm²").to_owned());
        }
    }
    for of in sizes.values_mut() {
        of.sort_by(|a, b| {
            let mm2 = |s: &str| s.parse::<f64>().expect("a size in mm²");
            mm2(a).total_cmp(&mm2(b))
        });
        of.dedup();
    }
    sizes.retain(|_, of| of.len() > 1);
    assert!(!sizes.is_empty(), "a potential with wires of two sizes");
    let overview = list(&s, "potential_overview");
    for (potential, of) in &sizes {
        let row = (overview.iter().find(|r| get(r, "Potential") == potential)).expect("its row");
        assert_eq!(get(row, "mm²"), of.join(", "), "{potential}");
    }
}

/// The terminal diagram offers the size, the colour and the page of the wires on each side: unticked in a block that
/// chooses no columns, and per wire where two wires of a side differ.
#[test]
fn the_terminal_diagram_offers_size_colour_and_page_per_side() {
    let mut w = card_through_terminals();
    let keys = ["mm2", "colour", "pages"].map(|k| ["side1", "side2"].map(|s| format!("{s}_{k}")));
    let columns = ew_reports::Registry::builtin()
        .get(&ew_schema::ReportKind::TerminalDiagram)
        .expect("the kind")
        .columns();
    for key in keys.iter().flatten() {
        let column = columns
            .iter()
            .find(|c| c.key == *key)
            .unwrap_or_else(|| panic!("{key}"));
        assert!(column.offered, "{key} prints only where it is ticked");
    }
    let (first, second) = (w.inner[0].to_string(), w.inner[1].to_string());
    for (wire, csa, colour) in [(&first, "1.5", "RD"), (&second, "0.75", "BU")] {
        run(
            &mut w.s,
            "fields.set",
            json!({"kind": "connection", "targets": [wire], "path": "overrides.csa", "value": csa}),
        );
        run(
            &mut w.s,
            "fields.set",
            json!({"kind": "connection", "targets": [wire], "path": "overrides.colour", "value": [colour]}),
        );
    }
    let side2 = |s: &Session, n: usize| -> [String; 3] {
        let rows = list(s, "terminal_diagram");
        ["mm²", "colour", "page"].map(|c| get(&rows[n], &format!("Side 2 {c}")).to_owned())
    };
    let folio = side2(&w.s, 0)[2].clone();
    assert!(!folio.is_empty());
    assert_eq!(side2(&w.s, 0), ["1.5", "RD", folio.as_str()]);
    assert_eq!(side2(&w.s, 1), ["0.75", "BU", folio.as_str()]);
    // A second wire on the clamp, of another size and colour.
    let ends = {
        let q = w.s.query();
        let wire = q.connections().get(Id::from_uuid(w.inner[0])).expect("the wire");
        [wire.a.clone(), wire.b.clone()].map(|e| match e {
            ew_schema::Endpoint::Cp(f, idx) => (f.as_uuid(), idx),
            _ => panic!("a pin"),
        })
    };
    let page = first_page(&w.s).to_string();
    let before = connections(&w.s);
    run(
        &mut w.s,
        "connection.draw",
        json!({"a": cp(ends[0].0, 2), "b": cp(ends[1].0, ends[1].1), "page": page}),
    );
    let third = made(before, connections(&w.s)).to_string();
    for (path, value) in [
        ("overrides.csa", json!("0.75")),
        ("overrides.colour", json!(["BU"])),
    ] {
        run(
            &mut w.s,
            "fields.set",
            json!({"kind": "connection", "targets": [third], "path": path, "value": value}),
        );
    }
    let [size, colour, page] = side2(&w.s, 0);
    let mut both: Vec<(&str, &str)> = size.split(", ").zip(colour.split(", ")).collect();
    both.sort_unstable();
    assert_eq!(both, [("0.75", "BU"), ("1.5", "RD")]);
    assert_eq!(page, folio);
}

/// A cable that comes in from outside the cabinet says in its overview row where it comes from.
#[test]
fn a_cable_from_an_external_point_says_where_it_comes_from() {
    let s = crate::common::sample();
    let rows = list(&s, "cable_overview_diagrams");
    let mut supplies = 0;
    for head in rows.iter().filter(|r| get(r, "Core").contains('×')) {
        let cable = get(head, "Cable");
        let external = (rows.iter()).any(|r| get(r, "Cable") == cable && get(r, "From").starts_with("ext. "));
        if external {
            supplies += 1;
            assert!(!get(head, "From").is_empty(), "{cable}: {head:?}");
        }
    }
    assert!(supplies > 0, "the sample's supply cable");
}

/// A terminal is named by its strip and its number in every list, also where an older project holds a tag typed on it
/// (doc 08 §6.11), and by its new strip after it moved: page, Properties and lists say one name.
#[test]
fn a_terminal_reads_by_its_strip_and_number_in_every_list() {
    let (project, mut records, lib) = crate::common::sample_records();
    let mut typed = 0;
    for r in &mut records {
        if let ew_schema::Record::Device(d) = r
            && d.aspects.terminal.is_some()
        {
            typed += 1;
            d.tag.frozen =
                Some(serde_json::from_value(json!({"text": format!("T{typed}T")})).expect("a typed tag"));
        }
    }
    assert!(typed > 1);
    let mut s = crate::common::session_of(project, records, lib);
    let named = |s: &Session, what: &str| {
        for kind in [
            "terminal_diagram",
            "wire_list",
            "cable_overview_diagrams",
            "device_list",
        ] {
            let list = match kind {
                "terminal_diagram" => RowExport::Terminals { strip: None },
                kind => RowExport::Kind(kind.into()),
            };
            let csv = row_export(&s.query(), &list, None).expect(kind).csv;
            let own: Vec<String> = (1..=typed).map(|n| format!("T{n}T")).collect();
            let found = own.iter().find(|t| csv.contains(t.as_str()));
            assert_eq!(found, None, "{kind} names a typed tag");
            if matches!(kind, "wire_list" | "cable_overview_diagrams") {
                assert!(csv.contains(what), "{kind} names {what}");
            }
        }
    };
    named(&s, "-X1041:1");
    // Its wires and the core of its cable say the new name.
    let terminal = s.resolve_reference("tag:-X1041:1").expect("the terminal");
    let strip = s.resolve_reference("tag:-X1021").expect("the strip");
    run(
        &mut s,
        "terminal.move",
        json!({"terminals": [terminal.to_string()], "strip": strip.to_string()}),
    );
    named(&s, "-X1021:9");
}
