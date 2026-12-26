// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal's count of positions (doc 11 §3.2) on a terminal of the person's own, made in a range: asked on
//! placing, raised and lowered later (`valve_terminal.set_count`), kept or given up when its part is replaced, and its
//! positions set several at once (`valve.set_positions`, doc 10 §3.7).

use ew_api::{AnyCommand, Origin, Session};
use ew_derive::{ChannelAddr, ChannelAddresses};
use ew_ids::{Id, Uuid};
use ew_schema::Device;
use serde_json::{Value, json};

use crate::common::{library_part, new_project, sample};

pub(crate) fn run(s: &mut Session, name: &str, params: Value) -> Result<ew_api::Receipt, String> {
    let cmd = AnyCommand {
        name: name.into(),
        params,
    };
    match s.execute(&cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&cmd).and_then(|p| s.commit(p)),
        other => other,
    }
    .map_err(|e| format!("{e}"))
}

fn device(s: &Session, id: Uuid) -> std::sync::Arc<Device> {
    s.query()
        .devices()
        .get(Id::from_uuid(id))
        .cloned()
        .expect("the device")
}

/// The project with a fluid page 201.
pub(crate) fn project(seed: u64) -> Session {
    let mut s = new_project(seed);
    run(&mut s, "page.create", json!({"kind": "fluid", "number": 201})).expect("the fluid page");
    s
}

pub(crate) fn fluid_page(s: &Session) -> Uuid {
    s.page_tables("201").expect("page 201").page
}

/// A valve terminal of the person's own, copied from the starter `EW-GEN-VTM-2` with the part number `number`, of
/// `count` positions with two outputs each, made in `range` (none: one size): its copy ID and its document.
pub(crate) fn own_terminal(
    s: &Session,
    number: &str,
    range: Option<(u16, u16)>,
    count: u16,
) -> (Uuid, Value) {
    let starter = Id::from_uuid(library_part(s, "EW-GEN-VTM-2"));
    let copy = s
        .library_parts()
        .into_iter()
        .find(|c| c.id == starter)
        .expect("the starter terminal");
    let mut doc = serde_json::to_value(ew_schema::LibDocument::Part(copy)).expect("JSON");
    let library = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0c01);
    let item = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0c00 + u128::from(count));
    let id: Id<ew_schema::Part> = ew_ids::v5::lib_copy_id(library, item);
    doc["id"] = json!(id.to_string());
    doc["library_id"] = json!(library.to_string());
    doc["item_id"] = json!(item.to_string());
    doc["part_number"] = json!(number);
    let sections = &mut doc["sections"];
    sections["fluid"]["positions"] = json!(count);
    match range {
        Some((min, max)) => sections["fluid"]["position_range"] = json!({"min": min, "max": max}),
        None => {
            if let Some(f) = sections["fluid"].as_object_mut() {
                f.remove("position_range");
            }
        }
    }
    let plc = &mut sections["plc"];
    plc["channels"]["count"] = json!(2 * count);
    plc["io"][0]["bits"] = json!(2 * count);
    plc["positions"]["count"] = json!(count);
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    (id.as_uuid(), doc)
}

/// Places the terminal `doc` (a document of [`own_terminal`]) drawn as `positions` positions near `at` on page 201.
pub(crate) fn place(
    s: &mut Session,
    doc: &Value,
    positions: Option<u16>,
    at: (i64, i64),
) -> Result<Uuid, String> {
    place_part(s, doc, positions, at, None)
}

/// [`place`], its box the first part of a terminal drawn in parts beginning at `first` where given, as the window
/// places the first part of a terminal too wide for its page.
pub(crate) fn place_part(
    s: &mut Session,
    doc: &Value,
    positions: Option<u16>,
    at: (i64, i64),
    first: Option<u32>,
) -> Result<Uuid, String> {
    let page = fluid_page(s);
    place_on(s, page, doc, positions, at, first)
}

/// [`place_part`] on page `page`.
pub(crate) fn place_on(
    s: &mut Session,
    page: Uuid,
    doc: &Value,
    positions: Option<u16>,
    at: (i64, i64),
    first: Option<u32>,
) -> Result<Uuid, String> {
    let starter = library_part(s, "EW-GEN-VTM-2");
    let key = "ew.gen.blackbox";
    let mut copies: Vec<Value> = s
        .starter_embed_part(starter, key)
        .expect("closure")
        .map_or_else(Vec::new, |e| e.copies)
        .into_iter()
        .filter(|c| c["id"] != json!(starter.to_string()))
        .collect();
    if s.query().parts().get(Id::from_uuid(own_id(doc))).is_none() {
        copies.push(doc.clone());
    }
    let symbol = s.starter_symbol_copy(key).expect("the black box");
    let count = positions.or_else(|| doc["sections"]["fluid"]["positions"].as_u64().map(|n| n as u16));
    let (pos, mut b) = s.slot_box(page, at, count.unwrap_or(4)).expect("a box");
    if let Some(first) = first {
        b["slots"]["first_position"] = json!(first);
    }
    let before: Vec<Uuid> = s.query().devices().iter().map(|(id, _)| id.as_uuid()).collect();
    let mut params = json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [pos.0, pos.1], "box": b,
        "target": {"from_part": {"part": doc["id"], "template": 0, "letter": "K"}}, "copies": copies});
    if let Some(n) = positions {
        params["positions"] = json!(n);
    }
    run(s, "box.black", params)?;
    Ok(s.query()
        .devices()
        .iter()
        .map(|(id, _)| id.as_uuid())
        .find(|id| !before.contains(id))
        .expect("the terminal"))
}

fn own_id(doc: &Value) -> Uuid {
    doc["id"].as_str().and_then(|s| s.parse().ok()).expect("an ID")
}

/// The printed addresses of `module`'s channels, in number order.
fn outputs(s: &Session, module: Uuid) -> Vec<String> {
    s.query()
        .get::<ChannelAddresses>(Id::from_uuid(module))
        .iter()
        .map(|e| match &e.address {
            ChannelAddr::At { text, .. } => text.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

/// The terminal's count of positions as every reader takes it.
fn count(s: &Session, terminal: Uuid) -> Option<u16> {
    ew_derive::valve_positions(&s.query(), Id::from_uuid(terminal))
}

fn set_count(s: &mut Session, terminal: Uuid, n: u16) -> Result<ew_api::Receipt, String> {
    run(
        s,
        "valve_terminal.set_count",
        json!({"terminal": terminal.to_string(), "count": n}),
    )
}

/// The copies the window sends with a valve part put on `terminal`'s positions: the part and the symbol of its cell.
pub(crate) fn valve_copies(s: &Session, terminal: Uuid, valve: Uuid) -> Vec<Value> {
    let mut copies = s.module_part_copies(valve);
    for c in s.cell_copies(Some(terminal), &[valve], None) {
        if !copies.iter().any(|x| x["id"] == c["id"]) {
            copies.push(c);
        }
    }
    copies
}

/// `valve.set_positions` of `rows` (`(position, holds)`), with the valve part's copies.
pub(crate) fn set_positions(
    s: &mut Session,
    terminal: Uuid,
    rows: &[(u32, Value)],
) -> Result<ew_api::Receipt, String> {
    let valve = library_part(s, "EW-GEN-VLV-3");
    let rows: Vec<Value> = rows
        .iter()
        .map(|(p, h)| json!({"position": p, "holds": h}))
        .collect();
    let copies = valve_copies(s, terminal, valve);
    run(
        s,
        "valve.set_positions",
        json!({"terminal": terminal.to_string(), "rows": rows, "copies": copies}),
    )
}

pub(crate) fn valve(s: &Session) -> Value {
    json!({"valve": {"state": "used", "part": library_part(s, "EW-GEN-VLV-3").to_string()}})
}

pub(crate) fn notices(r: &ew_api::Receipt) -> Vec<String> {
    r.outcome.notices.iter().map(ew_api::Text::english).collect()
}

pub(crate) fn tag(s: &Session, d: Uuid) -> String {
    ew_derive::short_tag(&s.query(), Id::from_uuid(d))
}

/// Rule 2: his own terminal made in 4 to 16 is placed with 6 positions in one step: twelve outputs; a count outside the
/// range is refused with the range, and one whose box leaves the page with how many fit.
#[test]
fn a_terminal_made_in_a_range_is_placed_with_the_count_asked() {
    let mut s = project(2101);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, Some(6), (40_000_000, 40_000_000)).expect("placed with 6");
    assert_eq!(count(&s, t), Some(6));
    assert_eq!(
        device(&s, t)
            .aspects
            .valve_terminal
            .as_ref()
            .and_then(|v| v.positions),
        Some(6)
    );
    assert_eq!(outputs(&s, t).len(), 12, "two outputs a position");
    let at4 = place(&mut s, &doc, Some(4), (40_000_000, 120_000_000)).expect("placed with 4");
    assert_eq!(
        device(&s, at4).aspects.valve_terminal,
        None,
        "the part's count is stored as none"
    );
    let e = place(&mut s, &doc, Some(20), (40_000_000, 200_000_000)).expect_err("20 is outside");
    assert!(
        e.contains("OWN-VTM-4 can have 4 to 16 positions. Enter a whole number in that range."),
        "{e}"
    );
    let e = place(&mut s, &doc, Some(16), (40_000_000, 200_000_000)).expect_err("16 do not fit");
    assert!(
        e.contains("16 positions do not fit on 201. There is room for "),
        "{e}"
    );
}

/// Rules 3 to 6: raised, the terminal gets the new positions' outputs in one step; raised past its page, it is refused
/// with how many fit; lowered over a held position, refused naming it; lowered over empty ones, their outputs go and
/// the notices list them; one undo brings them back.
#[test]
fn the_count_is_raised_and_lowered_in_its_station_view() {
    let mut s = project(2102);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let four = outputs(&s, t);
    assert_eq!(four.len(), 8);
    let r = set_count(&mut s, t, 6).expect("raised to 6");
    assert_eq!(count(&s, t), Some(6));
    assert_eq!(
        outputs(&s, t)[..8],
        four[..],
        "the outputs held keep their addresses"
    );
    assert_eq!(outputs(&s, t).len(), 12);
    let name = tag(&s, t);
    assert!(
        notices(&r).contains(&format!("empty positions 5 to 6 of {name} are added")),
        "{:?}",
        notices(&r)
    );
    let e = set_count(&mut s, t, 16).expect_err("no room for 16");
    assert!(
        e.contains(&format!(
            "16 positions of {name} do not fit at the location of the box on 201. There is room for "
        )),
        "{e}"
    );
    let v = valve(&s);
    set_positions(&mut s, t, &[(5, v), (6, json!({"blank": {}}))]).expect("filled");
    let e = set_count(&mut s, t, 4).expect_err("5 and 6 are held");
    assert!(
        e.contains(&format!("positions above 4 are not empty: {name}-")),
        "{e}"
    );
    assert!(e.contains(", a blanking plate at 6. Empty them first"), "{e}");
    set_positions(&mut s, t, &[(5, json!("empty")), (6, json!("empty"))]).expect("emptied");
    let six = outputs(&s, t);
    let r = set_count(&mut s, t, 4).expect("lowered");
    assert_eq!(count(&s, t), Some(4));
    assert_eq!(outputs(&s, t), four);
    let said = notices(&r);
    assert!(
        said.contains(&format!(
            "position 6 of {name} is removed, with outputs {}, {}",
            six[10], six[11]
        )),
        "{said:?}"
    );
    assert_eq!(
        device(&s, t).aspects.valve_terminal,
        None,
        "back at the part's count"
    );
    s.undo(&Origin::Gui).expect("undo");
    assert_eq!(count(&s, t), Some(6));
    assert_eq!(outputs(&s, t).len(), 12);
}

/// Rule 6: lowering a terminal moves the automatic outputs of the terminal after it, the notices listing each move.
#[test]
fn lowering_the_count_moves_the_outputs_after_it() {
    let mut s = project(2103);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let a = place(&mut s, &doc, Some(6), (40_000_000, 40_000_000)).expect("a");
    let b = place(&mut s, &doc, None, (40_000_000, 140_000_000)).expect("b");
    let before = outputs(&s, b);
    let r = set_count(&mut s, a, 4).expect("lowered");
    let after = outputs(&s, b);
    assert_ne!(before, after, "b's outputs follow a's");
    let said = notices(&r);
    assert!(
        said.iter()
            .any(|n| n.contains(&before[0]) && n.contains(&after[0])),
        "{said:?}"
    );
}

/// Rule 6: a channel that goes with its position is named with everything it held: its symbol, its function text, its
/// target chosen by hand and its binding.
#[test]
fn lowering_names_all_a_channel_held() {
    let mut s = project(2119);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, Some(6), (40_000_000, 40_000_000)).expect("placed with 6");
    let q = s.query();
    let channel = |n: u16| {
        q.table::<ew_schema::Channel>()
            .iter()
            .find(|(_, c)| c.module.as_uuid() == t && c.number == n)
            .map(|(id, _)| id.to_string())
            .expect("the channel")
    };
    let (ten, eleven) = (channel(10), channel(11));
    let function = q
        .table::<ew_schema::Function>()
        .iter()
        .find(|(_, f)| f.device.is_some_and(|d| d.as_uuid() == t))
        .map(|(id, _)| id.to_string())
        .expect("a function of the terminal");
    drop(q);
    let set = |s: &mut Session, target: &str, path: &str, value: Value| {
        run(
            s,
            "fields.set",
            json!({"kind": "channel", "targets": [target], "path": path, "value": value}),
        )
        .expect("set");
    };
    set(&mut s, &ten, "symbol", json!("Y6_14"));
    set(&mut s, &ten, "comment", json!({"en": "Spare air"}));
    set(&mut s, &eleven, "target", json!(function));
    let r = set_count(&mut s, t, 4).expect("lowered");
    let said = notices(&r).join("\n");
    assert!(said.contains("symbol Y6_14"), "{said}");
    assert!(said.contains("the function text “Spare air”"), "{said}");
    assert!(said.contains("manually selected"), "{said}");
}

/// Rule 1: a terminal of a project made before, without a count of its own, has its part's: the sample's -201K1 four.
#[test]
fn a_terminal_made_before_has_its_parts_count() {
    let s = crate::common::sample();
    let k1 = s.resolve_reference("-201K1").expect("-201K1");
    assert_eq!(device(&s, k1).aspects.valve_terminal, None);
    assert_eq!(count(&s, k1), Some(4));
    assert_eq!(outputs(&s, k1).len(), 8);
}

/// Rule 8: replacing the part keeps the count where the new part's range holds it, else takes the new part's count,
/// refused while a position above that is held.
#[test]
fn replacing_the_part_keeps_or_gives_up_the_count() {
    let mut s = project(2104);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, Some(6), (40_000_000, 40_000_000)).expect("placed");
    let (wide, wide_doc) = own_terminal(&s, "OWN-VTM-5", Some((5, 12)), 5);
    let (narrow, narrow_doc) = own_terminal(&s, "OWN-VTM-3", None, 3);
    run(&mut s, "library.embed", json!({"copies": [wide_doc, narrow_doc]})).expect("embedded");
    let replace = |s: &mut Session, part: Uuid| {
        run(
            s,
            "plc.set_module_part",
            json!({"module": t.to_string(), "parts": [{"part": {"copy": part.to_string()}, "qty": "1"}]}),
        )
    };
    replace(&mut s, wide).expect("5 to 12 holds 6");
    assert_eq!(count(&s, t), Some(6));
    assert_eq!(outputs(&s, t).len(), 12, "two outputs a position at 6");
    let v = valve(&s);
    set_positions(&mut s, t, &[(4, v)]).expect("filled 4");
    let e = replace(&mut s, narrow).expect_err("4 is held");
    assert!(e.contains("positions above 3 are not empty"), "{e}");
    set_positions(&mut s, t, &[(4, json!("empty"))]).expect("emptied 4");
    replace(&mut s, narrow).expect("a part of one size");
    assert_eq!(count(&s, t), Some(3));
    assert_eq!(device(&s, t).aspects.valve_terminal, None);
    assert_eq!(outputs(&s, t).len(), 6);
}

/// Rules 4 and 8: a part of more positions than the terminal's box has room for on its page is refused as raising the
/// count to them is, saying how many fit; the terminal keeps its part and its count.
#[test]
fn replacing_the_part_grows_the_box_only_where_it_fits() {
    let mut s = project(2115);
    let (own, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let (wide, wide_doc) = own_terminal(&s, "OWN-VTM-16", None, 16);
    run(&mut s, "library.embed", json!({"copies": [wide_doc]})).expect("embedded");
    let e = run(
        &mut s,
        "plc.set_module_part",
        json!({"module": t.to_string(), "parts": [{"part": {"copy": wide.to_string()}, "qty": "1"}]}),
    )
    .expect_err("16 do not fit");
    let name = tag(&s, t);
    assert!(
        e.contains(&format!(
            "16 positions of {name} do not fit at the location of the box on 201. There is room for "
        )),
        "{e}"
    );
    assert_eq!(count(&s, t), Some(4));
    assert_eq!(device(&s, t).own_part().map(|u| u.part.copy.as_uuid()), Some(own));
}

/// doc 10 §3.7: six positions filled in one step, worded per position by tag, part number and outputs alone, and undone
/// in one; a position past the count and a part that is no valve for a terminal refuse the whole step.
#[test]
fn several_positions_are_set_in_one_step() {
    let mut s = project(2105);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, Some(6), (40_000_000, 40_000_000)).expect("placed");
    let name = tag(&s, t);
    let v = valve(&s);
    let rows: Vec<(u32, Value)> = (1..=6).map(|p| (p, v.clone())).collect();
    let r = set_positions(&mut s, t, &rows).expect("filled 1 to 6");
    let said = notices(&r);
    let outs = outputs(&s, t);
    let line = said
        .iter()
        .find(|n| n.starts_with(&format!("position 3: empty → {name}-")))
        .expect("position 3 worded");
    let words: Vec<&str> = line.split(" · ").skip(1).collect();
    assert_eq!(words, ["EW-GEN-VLV-3", &format!("14 {}", outs[4])], "{line}");
    let held = |s: &Session| {
        s.query()
            .devices()
            .iter()
            .filter(|(_, d)| d.parent == Some(Id::from_uuid(t)))
            .count()
    };
    assert_eq!(held(&s), 6);
    s.undo(&Origin::Gui).expect("undo");
    assert_eq!(held(&s), 0, "one undo step");
    let e = set_positions(&mut s, t, &[(1, v.clone()), (7, v)]).expect_err("there is no 7");
    assert!(
        e.contains(&format!("position 7 does not exist. {name} has 6 positions.")),
        "{e}"
    );
    assert_eq!(held(&s), 0, "refused whole");
    let relay = library_part(&s, "EW-GEN-RLY-1");
    let copies = s.module_part_copies(relay);
    let e = run(
        &mut s,
        "valve.set_positions",
        json!({"terminal": t.to_string(), "copies": copies, "rows": [
            {"position": 1, "holds": {"valve": {"state": "used", "part": relay.to_string()}}}]}),
    )
    .expect_err("a relay is no valve");
    assert!(
        e.contains("EW-GEN-RLY-1 is not a valve for a valve terminal. Choose a valve part that has solenoids and no PLC data."),
        "{e}"
    );
}

/// Doc 11 §3.2: a position takes no valve whose coil is one to wire (a stand-alone valve's, an imported one's), by none
/// of the ways a valve comes there: Fill, a valve added, another part given to the valve that stands there. Each says
/// what to do, and nothing is changed.
#[test]
fn a_position_takes_no_valve_with_a_coil_to_wire() {
    let mut s = project(2107);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let v = valve(&s);
    set_positions(&mut s, t, &[(1, v)]).expect("filled 1");
    let one = (s.query().devices().iter())
        .find(|(_, d)| d.parent == Some(Id::from_uuid(t)))
        .map(|(id, _)| id.as_uuid())
        .expect("the valve");
    let alone = library_part(&s, "EW-GEN-VLV-1");
    let copies = valve_copies(&s, t, alone);
    run(&mut s, "library.embed", json!({"copies": copies})).expect("held");
    let before = device(&s, one);
    let part = json!({"part": {"copy": alone.to_string()}, "qty": "1"});
    for (command, params) in [
        (
            "valve.set_positions",
            json!({"terminal": t.to_string(), "rows": [
                {"position": 2, "holds": {"valve": {"state": "used", "part": alone.to_string()}}}]}),
        ),
        ("valve.add", json!({"module": t.to_string(), "part": part})),
        (
            "part.assign",
            json!({"devices": [one.to_string()], "part": alone.to_string(), "mode": "replace"}),
        ),
    ] {
        let e = run(&mut s, command, params).expect_err(command);
        assert!(
            e.contains("EW-GEN-VLV-1 has a coil with its own pins and cannot be placed on a valve terminal"),
            "{command}: {e}"
        );
    }
    assert_eq!(device(&s, one).parts, before.parts);
}

/// Doc 11 §3.2, "by every way there": a valve that stands alone is not attached to a position while its coil is one to
/// wire, and a device it is attached to is not made a terminal above it.
#[test]
fn no_way_leaves_a_coil_to_wire_on_a_position() {
    const SAID: &str = "EW-GEN-VLV-1 has a coil with its own";
    let mut s = project(2109);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let alone = library_part(&s, "EW-GEN-VLV-1");
    let copies = valve_copies(&s, t, alone);
    run(&mut s, "library.embed", json!({"copies": copies})).expect("held");
    let r = run(
        &mut s,
        "device.create",
        json!({"letter": "Q", "parts": [
        {"part": {"copy": alone.to_string()}, "qty": "1"}]}),
    )
    .expect("a valve that stands alone");
    let made = |r: &ew_api::Receipt| {
        let key = r.created.iter().find(|k| k.0 == ew_schema::Kind::Device);
        key.expect("a device").1.as_uuid()
    };
    let two = made(&r);
    let attach = json!({"parent": t.to_string(), "children": [{"device": two.to_string(), "position": 2}]});
    let e = run(&mut s, "assembly.attach", attach.clone()).expect_err("attached");
    assert!(e.contains(SAID), "{e}");
    // Below a device that is no terminal yet it may stand; that device then takes no terminal's part.
    let r = run(&mut s, "device.create", json!({"letter": "K"})).expect("a device");
    let box_ = made(&r);
    let below = json!({"parent": box_.to_string(), "children": [{"device": two.to_string(), "position": 1}]});
    run(&mut s, "assembly.attach", below).expect("attached to a device");
    let terminal = json!([{"part": {"copy": own_copy(&s, t).to_string()}, "qty": "1"}]);
    let e = run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [box_.to_string()], "path": "parts", "value": terminal}),
    )
    .expect_err("made a terminal");
    assert!(e.contains(SAID), "{e}");
}

/// The part's copy of terminal `t`.
fn own_copy(s: &Session, t: Uuid) -> Uuid {
    device(s, t).parts[0].part.copy.as_uuid()
}

/// doc 10 §3.7: a valve row without a part sets the state of the valve there and leaves an empty position as it is,
/// saying so; a valve with another part takes it in place, keeping its tag.
#[test]
fn a_valve_row_sets_the_state_or_the_part_in_place() {
    let mut s = project(2106);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let v = valve(&s);
    set_positions(&mut s, t, &[(1, v)]).expect("filled 1");
    let one = s
        .query()
        .devices()
        .iter()
        .find(|(_, d)| d.parent == Some(Id::from_uuid(t)))
        .map(|(id, _)| id.as_uuid())
        .expect("the valve");
    let r = set_positions(
        &mut s,
        t,
        &[
            (1, json!({"valve": {"state": "spare"}})),
            (2, json!({"valve": {"state": "spare"}})),
        ],
    )
    .expect("states");
    assert_eq!(device(&s, one).state, ew_schema::DeviceState::Spare);
    let said = notices(&r);
    assert!(
        said.contains(&format!(
            "position 2 of {} has no valve and stays empty",
            tag(&s, t)
        )),
        "{said:?}"
    );
    let other = library_part(&s, "EW-GEN-VLV-53");
    let copies = valve_copies(&s, t, other);
    let before = tag(&s, one);
    run(
        &mut s,
        "valve.set_positions",
        json!({"terminal": t.to_string(), "copies": copies, "rows": [
            {"position": 1, "holds": {"valve": {"state": "used", "part": other.to_string()}}}]}),
    )
    .expect("another part");
    assert_eq!(tag(&s, one), before, "the same valve, its tag kept");
    assert_eq!(
        device(&s, one).parts.first().map(|u| u.part.copy.as_uuid()),
        Some(other)
    );
}

/// Doc 11 §3.2 (FT-1793), doc 10 §3.7: on a terminal drawn as its positions, a valve whose cell symbol neither the
/// project nor the call holds is put on its position undrawn by `valve.set_positions` and by `valve.set_occupancy`, its
/// one-row form, alike, each saying so and naming the command that draws it; the one-row form refuses a part that is no
/// valve for a terminal as the range form does.
#[test]
fn a_valve_without_a_symbol_for_its_cell_is_put_undrawn_and_named() {
    let mut s = project(2107);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let name = tag(&s, t);
    let undrawn = |r: &ew_api::Receipt| {
        notices(r).iter().any(|n| {
            n.starts_with(&format!("{name}-"))
                && n.ends_with(
                    " is not drawn in its cell because the project has no symbol for it, so use Draw its valves in the valve terminal to draw it",
                )
        })
    };
    let valve = library_part(&s, "EW-GEN-VLV-3");
    let part_only = s.module_part_copies(valve);
    let r = run(
        &mut s,
        "valve.set_positions",
        json!({"terminal": t.to_string(), "copies": part_only, "rows": [
            {"position": 1, "holds": {"valve": {"state": "used", "part": valve.to_string()}}}]}),
    )
    .expect("put on position 1");
    assert!(undrawn(&r), "{:?}", notices(&r));
    let r = run(
        &mut s,
        "valve.set_occupancy",
        json!({"module": t.to_string(), "position": 2,
        "occupancy": {"valve": {"state": "used", "part": valve.to_string()}}}),
    )
    .expect("put on position 2");
    assert!(undrawn(&r), "{:?}", notices(&r));
    let view = s.rack_view(t).expect("its view");
    assert!(
        view.cells
            .iter()
            .take(2)
            .all(|c| c.at.part_number == "EW-GEN-VLV-3" && c.at.page.is_none()),
        "both stand there undrawn"
    );
    assert!(s.valves_to_draw(t));
    let relay = library_part(&s, "EW-GEN-RLY-1");
    let copies = s.module_part_copies(relay);
    let e = run(
        &mut s,
        "valve.set_occupancy",
        json!({"module": t.to_string(), "position": 3, "copies": copies,
        "occupancy": {"valve": {"state": "used", "part": relay.to_string()}}}),
    )
    .expect_err("a relay is no valve");
    assert!(
        e.contains("EW-GEN-RLY-1 is not a valve for a valve terminal. Choose a valve part that has solenoids and no PLC data."),
        "{e}"
    );
}

/// What Parts shows (doc 11 §3.2), his own terminal's journey: Another like it from EW-GEN-VTM-2, Positions 8, Fewest 8 and
/// Most 32, typed in any order, are saved together; placed, it is asked 8 in 8 to 32 and gives sixteen outputs (its PLC
/// data written for four positions); its sheet reopened reads them back. Positions outside its range, and a range with
/// one end, are refused on Save at their field, in words.
#[test]
fn his_own_terminal_takes_its_positions_and_range_in_parts() {
    let tmp = ew_testdir::Tmp::new("valve-count-parts");
    let mut s = Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        ew_api::SessionOptions {
            libraries: Some(crate::common::tiers(&tmp.0)),
            ..ew_api::SessionOptions::default()
        },
    )
    .expect("a new project");
    run(&mut s, "page.create", json!({"kind": "fluid", "number": 201})).expect("the fluid page");
    let starter = s
        .library_parts()
        .into_iter()
        .find(|c| c.item.part_number.as_str() == "EW-GEN-VTM-2")
        .expect("the starter terminal");
    let sheet = s
        .library_part_draft(starter.library_id.as_uuid(), starter.item_id.as_uuid())
        .expect("the sheet");
    let mut own = s.new_part_draft_copying(&sheet).expect("Make my own");
    let positions = "sections.fluid.positions";
    let min = "sections.fluid.position_range.min";
    let max = "sections.fluid.position_range.max";
    for (f, v) in [("manufacturer", "Example"), ("part_number", "MY-VTM")] {
        s.set_draft_field(&mut own, f, v).expect(f);
    }
    let typed = [(positions, "8"), (min, "8"), (max, "32")];
    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let mut draft = own.clone();
        for i in order {
            let (f, v) = typed[i];
            s.set_draft_field(&mut draft, f, v).expect(f);
        }
        s.new_part_command(&draft)
            .unwrap_or_else(|e| panic!("{order:?}: {e:?}"));
    }
    let refused = |s: &mut Session, own: &ew_api::PartSheet| match s.new_part_command(own) {
        Err(ew_api::PartDraftError::Field(m)) => (
            m.field.clone(),
            ["en-GB", "nl-NL"].map(|l| ew_api::catalogue().text_or_english(&m.text, l)),
        ),
        other => panic!("{:?}", other.map(|_| ())),
    };
    for (f, v) in [(positions, "40"), (min, "8"), (max, "32")] {
        s.set_draft_field(&mut own, f, v).expect(f);
    }
    let (at, said) = refused(&mut s, &own);
    assert_eq!(at, positions);
    assert!(
        said[0].starts_with("The part has 40 positions. That is outside the range of 8 to 32. Choose a"),
        "{said:?}"
    );
    assert!(
        said[1].starts_with(
            "Het artikel heeft 40 posities. Dat valt buiten het bereik van 8 tot 32. Kies een bereik "
        ),
        "{said:?}"
    );
    s.set_draft_field(&mut own, max, "").expect("emptied");
    let (at, said) = refused(&mut s, &own);
    assert_eq!(at, max);
    assert!(
        said[0].starts_with("A range of positions needs both Fewest positions and Most"),
        "{said:?}"
    );
    for (f, v) in typed {
        s.set_draft_field(&mut own, f, v).expect(f);
    }
    let made = s.new_part_command(&own).expect("saved");
    run(&mut s, &made.command.name.clone(), made.command.params.clone()).expect("committed");
    let id = s
        .query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == "MY-VTM")
        .map(|(id, _)| id.as_uuid())
        .expect("the project holds MY-VTM");
    assert_eq!(s.part_positions(id), Some(8), "placing asks 8");
    assert_eq!(s.part_range(id), Some((8, 32)));
    // The project holds the part: placing it sends no copy of it.
    let doc = json!({"id": id.to_string(), "sections": {"fluid": {"positions": 8}}});
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    assert_eq!(count(&s, t), Some(8));
    assert_eq!(outputs(&s, t).len(), 16, "two outputs a position");
    let again = s.part_draft(id).expect("its sheet again");
    assert_eq!(
        [positions, min, max].map(|f| again.text(f).to_owned()),
        ["8", "8", "32"]
    );
}

/// Doc 11 §8.2: the configuration list prints a terminal's first order code in its row and each further one in a row
/// of its own under it, and lists its positions up to its own count.
#[test]
fn the_configuration_list_prints_the_order_codes_and_the_count() {
    let mut s = project(2110);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, Some(6), (40_000_000, 40_000_000)).expect("placed with 6");
    let configs = json!({"configs": [{"order_code": "OC-TEST-1"}, {"order_code": "OC-TEST-2"}], "bom_basis": "components"});
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [t.to_string()], "path": "assembly", "value": configs}),
    )
    .expect("the order codes");
    let q = s.query();
    let kind = ew_api::output::RowExport::Kind("valve_terminal_config".into());
    let csv = ew_api::output::row_export(&q, &kind, None).expect("the list").csv;
    let lines: Vec<Vec<&str>> = csv.lines().map(|l| l.split(',').collect()).collect();
    let column = lines[0]
        .iter()
        .position(|c| *c == "Order code")
        .expect("the column");
    assert_eq!(lines[0][column - 1], "Module part", "it stands after Module part");
    let name = tag(&s, t);
    let at = lines
        .iter()
        .position(|l| l.get(2) == Some(&name.as_str()))
        .expect("the terminal's row");
    assert_eq!(lines[at][column], "OC-TEST-1");
    assert!(
        lines[at + 1]
            .iter()
            .enumerate()
            .all(|(i, c)| c.is_empty() || i == 0 || i == column),
        "{:?}",
        lines[at + 1]
    );
    assert_eq!(lines[at + 1][column], "OC-TEST-2");
    let positions: Vec<&str> = lines
        .iter()
        .filter(|l| l.get(2) == Some(&name.as_str()))
        .map(|l| l[column + 1])
        .filter(|p| !p.is_empty())
        .collect();
    assert_eq!(positions, ["1", "2", "3", "4", "5", "6"]);
}

/// Doc 10 §3.7: his own input module of 16 inputs, a copy of EW-GEN-VTI-1 with his number and channel count, goes into
/// his terminal's free slot as a card does; its inputs take the PLC's input addresses and the station view lists it
/// under the terminal with what it gives.
#[test]
fn his_own_input_module_goes_into_a_free_slot_of_the_terminal() {
    let mut s = project(2111);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let view = s.rack_view(t).expect("the terminal's view");
    assert_eq!(view.max_modules, Some(2));
    assert!(view.rows.iter().any(|r| r.module.is_none()), "a free slot");
    let m = add_module(&mut s, t, None).expect("added");
    let inputs = outputs(&s, m);
    assert_eq!(inputs.len(), 16);
    assert!(inputs.iter().all(|a| a.starts_with('I')), "{inputs:?}");
    let view = s.rack_view(t).expect("the terminal's view");
    let row = view.rows.iter().find(|r| r.module == Some(m)).expect("its row");
    assert_eq!(row.gives, "16 DI");
    assert_eq!(row.part_number, "MY-VTI-16");
    assert_eq!(s.plc_station_of(m), Some(t));
}

/// Doc 10 §3.7, EW-PLC-011: a terminal whose part takes two modules takes two beside its head, and the third is refused
/// in words.
#[test]
fn a_terminal_takes_the_modules_its_part_names_beside_its_head() {
    let mut s = project(2120);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    add_module(&mut s, t, None).expect("the first");
    add_module(&mut s, t, None).expect("the second");
    let e = add_module(&mut s, t, None).expect_err("a third is one too many");
    assert!(
        e.contains(&format!("{} has 3 modules, but its part allows", tag(&s, t))),
        "{e}"
    );
}

/// Doc 10 §2.3: a terminal's modules are counted beside its head. Its first module is slot 1 in its station's view, in
/// the configuration list and in Properties, and the view's free slot after it is 2.
#[test]
fn a_terminals_first_module_is_slot_1_in_every_place() {
    use ew_api::output::RowValue;
    let mut s = project(2121);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let m = add_module(&mut s, t, None).expect("added");
    let view = s.rack_view(t).expect("the terminal's view");
    let slot_of = |module: Option<Uuid>| view.rows.iter().find(|r| r.module == module).map(|r| r.slot);
    assert_eq!(slot_of(Some(m)), Some(1), "the view");
    assert_eq!(slot_of(None), Some(2), "the free slot after it");
    let listed = s
        .query()
        .get::<ew_derive::ValveTerminalRows>(())
        .iter()
        .find(|r| r.module == Id::from_uuid(m))
        .and_then(|r| r.module_position);
    assert_eq!(listed, Some(1), "the configuration list");
    let sheet = s.property_sheet(&[m]);
    let row = sheet
        .sections
        .iter()
        .flat_map(|x| x.rows.iter())
        .find(|r| r.key == "device/plc_module.slot")
        .expect("the Slot row");
    let RowValue::One { text, .. } = &row.value else {
        panic!("one value")
    };
    assert_eq!(text, "1", "Properties");
}

/// Doc 10 §3.3: a module added and not drawn yet binds its channels when it is drawn; the addition says so once for the
/// module, not once per channel.
#[test]
fn a_module_added_says_once_that_its_channels_wait_for_its_drawing() {
    let mut s = project(2122);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let (id, module) = own_module(&s);
    let r = run(
        &mut s,
        "plc.add_module",
        json!({"station": t.to_string(), "part": {"part": {"copy": id.to_string()}, "qty": "1"}, "copies": [module]}),
    )
    .expect("added");
    let unbound: Vec<String> = r
        .outcome
        .notices
        .iter()
        .map(|n| n.english())
        .filter(|n| n.contains("unbound"))
        .collect();
    assert_eq!(unbound.len(), 1, "{unbound:?}");
    assert!(unbound[0].starts_with("16 channels of "), "{unbound:?}");
}

/// His own input module of 16 inputs, a copy of the starter `EW-GEN-VTI-1` with his number and channel count: its copy
/// ID and its document.
fn own_module(s: &Session) -> (Uuid, Value) {
    let starter = Id::from_uuid(library_part(s, "EW-GEN-VTI-1"));
    let copy = s
        .library_parts()
        .into_iter()
        .find(|c| c.id == starter)
        .expect("the starter input module");
    let mut module = serde_json::to_value(ew_schema::LibDocument::Part(copy)).expect("JSON");
    let library = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0c01);
    let item = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d16);
    let id: Id<ew_schema::Part> = ew_ids::v5::lib_copy_id(library, item);
    module["id"] = json!(id.to_string());
    module["library_id"] = json!(library.to_string());
    module["item_id"] = json!(item.to_string());
    module["part_number"] = json!("MY-VTI-16");
    module["sections"]["plc"]["channels"]["count"] = json!(16);
    module["sections"]["plc"]["io"][0]["bits"] = json!(16);
    let parsed = ew_schema::LibDocument::from_value(module.clone()).expect("a part document");
    module["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    (id.as_uuid(), module)
}

/// `plc.add_module` of his own input module into `terminal`, in `slot` where given: the module.
fn add_module(s: &mut Session, terminal: Uuid, slot: Option<u16>) -> Result<Uuid, String> {
    let (id, module) = own_module(s);
    let mut params = json!({"station": terminal.to_string(), "part": {"part": {"copy": id.to_string()}, "qty": "1"},
        "copies": [module]});
    if let Some(slot) = slot {
        params["slot"] = json!(slot);
    }
    let r = run(s, "plc.add_module", params)?;
    Ok(r.outcome.primary.expect("the module").1.as_uuid())
}

/// `valve.set_occupancy` of position `p` of `terminal`, with the valve part's copies.
fn occupy(s: &mut Session, terminal: Uuid, p: u32, occupancy: Value) -> Result<ew_api::Receipt, String> {
    let copies = valve_copies(s, terminal, library_part(s, "EW-GEN-VLV-3"));
    run(
        s,
        "valve.set_occupancy",
        json!({"module": terminal.to_string(), "position": p, "occupancy": occupancy, "copies": copies}),
    )
}

/// What each of the terminal's own positions holds: `V` a valve, `B` a blanking plate, `-` nothing; and whether a child
/// stands outside its positions (EW-FL-013).
fn positions(s: &Session, terminal: Uuid) -> (String, bool) {
    let slots = s.query().get::<ew_derive::ValveSlots>(Id::from_uuid(terminal));
    let held = slots
        .slots
        .iter()
        .map(|v| match v {
            ew_derive::ValveSlot::Valve { .. } => 'V',
            ew_derive::ValveSlot::Blank { .. } => 'B',
            ew_derive::ValveSlot::Empty => '-',
        })
        .collect();
    (held, !slots.outside.is_empty())
}

/// Whether module `m` is there with its sixteen inputs.
fn module_whole(s: &Session, m: Uuid) -> bool {
    s.query().devices().get(Id::from_uuid(m)).is_some() && outputs(s, m).len() == 16
}

/// Doc 10 §3.7: a terminal whose valve positions are all held takes its module into the free slot its station view
/// offers; the valves stay on their positions, none outside; one undo takes the module back.
#[test]
fn a_terminal_full_of_valves_takes_its_modules() {
    let mut s = project(2112);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let v = valve(&s);
    let rows: Vec<(u32, Value)> = (1..=4).map(|p| (p, v.clone())).collect();
    set_positions(&mut s, t, &rows).expect("filled 1 to 4");
    let view = s.rack_view(t).expect("the terminal's view");
    let free = view
        .rows
        .iter()
        .find(|r| r.module.is_none())
        .expect("a free slot");
    let slot = u16::try_from(free.slot).expect("a slot");
    let m = add_module(&mut s, t, Some(slot)).expect("into the free slot");
    assert!(module_whole(&s, m));
    assert_eq!(positions(&s, t), ("VVVV".to_owned(), false));
    s.undo(&Origin::Gui).expect("undo");
    assert!(s.query().devices().get(Id::from_uuid(m)).is_none());
    assert_eq!(positions(&s, t), ("VVVV".to_owned(), false));
}

/// Doc 10 §3.7: in an empty terminal a module stands in the row of modules, so position 1 takes a valve, a blanking
/// plate, a paste and Empty while the module keeps its sixteen inputs; each undo brings the position back alone.
#[test]
fn a_module_is_never_a_valve_position() {
    let mut s = project(2113);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let m = add_module(&mut s, t, None).expect("added");
    assert_eq!(positions(&s, t), ("----".to_owned(), false));
    let v = valve(&s);
    occupy(&mut s, t, 1, v.clone()).expect("a valve on 1");
    assert_eq!(positions(&s, t), ("V---".to_owned(), false));
    assert!(module_whole(&s, m));
    occupy(&mut s, t, 1, json!({"blank": {}})).expect("a blanking plate on 1");
    assert_eq!(positions(&s, t), ("B---".to_owned(), false));
    assert!(module_whole(&s, m));
    set_positions(&mut s, t, &[(1, v)]).expect("pasted onto 1");
    assert_eq!(positions(&s, t), ("V---".to_owned(), false));
    assert!(module_whole(&s, m));
    occupy(&mut s, t, 1, json!("empty")).expect("emptied");
    assert_eq!(positions(&s, t), ("----".to_owned(), false));
    assert!(module_whole(&s, m));
    for held in ["V---", "B---", "V---", "----"] {
        s.undo(&Origin::Gui).expect("undo");
        assert_eq!(positions(&s, t).0, held);
        assert!(module_whole(&s, m));
    }
}

/// Doc 10 §3.7: a valve put on position 1 after the module (whose ID is the lower) has its solenoid bound to the
/// position's first output (normaliser N2), and the solenoid map names that valve at position 1, not the module.
#[test]
fn a_valve_beside_a_module_drives_its_own_output() {
    let mut s = project(2118);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    let m = add_module(&mut s, t, None).expect("added");
    let v = valve(&s);
    occupy(&mut s, t, 1, v).expect("a valve on 1");
    let q = s.query();
    let slots = q.get::<ew_derive::ValveSlots>(Id::from_uuid(t));
    let Some(ew_derive::ValveSlot::Valve { device, .. }) = slots.slots.first().cloned() else {
        panic!("a valve on 1: {:?}", slots.slots);
    };
    assert_ne!(device.as_uuid(), m);
    let slots = q.get::<ew_derive::SolenoidPositions>(Id::from_uuid(t));
    let first = slots.iter().find(|x| x.position == 1).expect("position 1");
    assert_eq!(first.valve, Some(device));
    let bound = q
        .table::<ew_schema::Channel>()
        .iter()
        .any(|(_, c)| c.module.as_uuid() == t && c.number == 0 && c.binding.is_some());
    assert!(bound, "output 0 of the terminal drives the valve on 1");
}

/// Doc 11 §3.2 rules 4 and 5: raising and lowering the count never count a module: with a module and valves on 1 to 4,
/// the count goes from 6 to 4 and back, the module whole and nothing outside the positions; undo of each.
#[test]
fn the_count_never_counts_a_module() {
    let mut s = project(2114);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, Some(6), (40_000_000, 40_000_000)).expect("placed with 6");
    let v = valve(&s);
    let rows: Vec<(u32, Value)> = (1..=4).map(|p| (p, v.clone())).collect();
    set_positions(&mut s, t, &rows).expect("filled 1 to 4");
    let m = add_module(&mut s, t, None).expect("added");
    set_count(&mut s, t, 4).expect("lowered to 4");
    assert_eq!(positions(&s, t), ("VVVV".to_owned(), false));
    assert!(module_whole(&s, m));
    set_count(&mut s, t, 5).expect("raised to 5");
    assert_eq!(positions(&s, t), ("VVVV-".to_owned(), false));
    assert!(module_whole(&s, m));
    s.undo(&Origin::Gui).expect("undo the raise");
    assert_eq!(positions(&s, t), ("VVVV".to_owned(), false));
    s.undo(&Origin::Gui).expect("undo the lowering");
    assert_eq!(positions(&s, t), ("VVVV--".to_owned(), false));
    assert!(module_whole(&s, m));
}

/// Types order code `n` of `terminal` in its header as the window does (`order_code_edit`, one `fields.set`).
fn type_code(s: &mut Session, terminal: Uuid, n: usize, code: &str) {
    let set = s
        .order_code_edit(terminal, n, code)
        .expect("typed")
        .expect("a change");
    run(s, "fields.set", serde_json::to_value(&set).expect("JSON")).expect("committed");
}

/// The header's two codes, and every order code with its label as the terminal stores them.
fn codes(s: &Session, terminal: Uuid) -> ([String; 2], Vec<(String, String)>) {
    let view = s.rack_view(terminal).expect("its view");
    (view.header_codes, view.order_codes)
}

fn pair(label: &str, code: &str) -> (String, String) {
    (label.to_owned(), code.to_owned())
}

/// Doc 10 §3.7: code 2 typed before code 1 stays code 2, labelled by its place, and code 1 typed next goes before it;
/// both come back so from the disk.
#[test]
fn an_order_code_keeps_its_place_whatever_is_typed_first() {
    let tmp = ew_testdir::Tmp::new("order-codes");
    let mut s = project(2116);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    type_code(&mut s, t, 2, "OC-TEST-2");
    assert_eq!(
        codes(&s, t),
        (
            [String::new(), "OC-TEST-2".to_owned()],
            vec![pair("Order code 2", "OC-TEST-2")]
        )
    );
    type_code(&mut s, t, 1, "OC-TEST-1");
    let both = (
        ["OC-TEST-1".to_owned(), "OC-TEST-2".to_owned()],
        vec![
            pair("Order code 1", "OC-TEST-1"),
            pair("Order code 2", "OC-TEST-2"),
        ],
    );
    assert_eq!(codes(&s, t), both);
    let store = || {
        let mut o = ew_api::StoreOptions::new("0.0.0-test");
        o.state_dir = Some(tmp.path("state"));
        o
    };
    let dir = tmp.path("codes.ew");
    s.create(&dir, store()).expect("saved");
    s.close();
    let (again, _) = Session::open(
        &dir,
        store(),
        ew_api::SessionOptions::default(),
        ew_api::Recovery::Keep,
    )
    .expect("it opens again");
    assert_eq!(codes(&again, t), both);
}

/// Doc 10 §3.7: code 1 emptied leaves code 2 at its place, and code 2 emptied next takes the `assembly` it made with
/// it: the saved terminal holds none.
#[test]
fn emptied_order_codes_leave_no_member() {
    let tmp = ew_testdir::Tmp::new("order-codes-empty");
    let mut s = project(2117);
    let (_, doc) = own_terminal(&s, "OWN-VTM-4", Some((4, 16)), 4);
    let t = place(&mut s, &doc, None, (40_000_000, 40_000_000)).expect("placed");
    type_code(&mut s, t, 1, "OC-TEST-1");
    type_code(&mut s, t, 2, "OC-TEST-2");
    type_code(&mut s, t, 1, "");
    assert_eq!(
        codes(&s, t),
        (
            [String::new(), "OC-TEST-2".to_owned()],
            vec![pair("Order code 2", "OC-TEST-2")]
        )
    );
    type_code(&mut s, t, 2, "");
    assert_eq!(codes(&s, t), (Default::default(), Vec::new()));
    assert_eq!(device(&s, t).aspects.assembly, None);
    let mut store = ew_api::StoreOptions::new("0.0.0-test");
    store.state_dir = Some(tmp.path("state"));
    let dir = tmp.path("empty.ew");
    s.create(&dir, store).expect("saved");
    let held = std::fs::read_dir(dir.join("devices"))
        .expect("the devices")
        .flatten()
        .any(|e| {
            std::fs::read_to_string(e.path())
                .unwrap_or_default()
                .contains("\"assembly\"")
        });
    assert!(!held, "no device file holds an assembly");
}

/// The valve-terminal configuration prints at each valve the function text its output has in the I/O list, a used
/// valve's the text of the cylinder it drives ("Clamp"), and names the place of the terminal's input module, whose card
/// a page draws.
#[test]
fn the_configuration_prints_a_valve_s_text_as_the_io_list_does() {
    let s = sample();
    let q = s.query();
    let rows = |kind: &str| -> Vec<std::collections::BTreeMap<String, String>> {
        let kind = ew_api::output::RowExport::Kind(kind.into());
        let csv = ew_api::output::row_export(&q, &kind, None).expect("the list").csv;
        let mut lines = csv.lines().map(|l| l.split(',').map(str::to_owned));
        let head: Vec<String> = lines.next().expect("its head").collect();
        lines.map(|l| head.iter().cloned().zip(l).collect()).collect()
    };
    let io = rows("io_list");
    let mut used = 0;
    for row in rows("valve_terminal_config") {
        if row["Valve"].is_empty() {
            assert!(!row["Drawn at"].is_empty(), "drawn nowhere: {row:?}");
            continue;
        }
        let output = (io.iter())
            .find(|o| o["Target"] == row["Valve"])
            .unwrap_or_else(|| panic!("no output drives {}", row["Valve"]));
        assert_eq!(row["Function text"], output["Function text"], "{}", row["Valve"]);
        used += usize::from(!["", "Spare"].contains(&row["Function text"].as_str()));
    }
    assert!(used > 0, "the sample's terminal drives something");
}

/// A valve whose data lists its ports (as a maker's file brings them) is a valve for a terminal like any other: with no
/// valve in the project, the terminal proposes it, as its positions offer it.
#[test]
fn a_valve_that_lists_its_ports_is_proposed_where_it_is_offered() {
    use ew_api::library::{LibraryTiers, Registry};
    use ew_schema::{LibCopy, LibDocument, Part};

    let root = ew_testdir::Tmp::new("valve-with-ports");
    let tiers = LibraryTiers {
        company: vec![root.0.join("company")],
        ..crate::common::tiers(&root.0)
    };
    let mut reg = Registry::open(&tiers).expect("the libraries");
    let lib = reg
        .create(
            &root.0.join("company").join("own.ewlib"),
            "own",
            "Own",
            "NOASSERTION",
        )
        .expect("a library of one's own");
    // The starter's valve for a terminal under a number that sorts first, its ports listed.
    let starter: LibCopy<Part> = new_project(70)
        .library_parts()
        .into_iter()
        .find(|c| c.item.part_number.as_str() == "EW-GEN-VLV-3")
        .expect("the starter valve");
    let item = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d01);
    let mut doc = serde_json::to_value(LibDocument::Part(starter)).expect("JSON");
    doc["id"] = json!(ew_ids::v5::lib_copy_id::<Part>(lib, item).to_string());
    doc["library_id"] = json!(lib.to_string());
    doc["item_id"] = json!(item.to_string());
    doc["part_number"] = json!("AAA-VALVE");
    doc["cp_pattern"] = json!([{"idx": 0, "designation": "2"}, {"idx": 1, "designation": "4"}]);
    let own = LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&own).unwrap()).to_string());
    let own = LibDocument::from_value(doc).expect("a part document");
    reg.write(lib, &[own]).expect("written");
    let mut s = Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        ew_api::SessionOptions {
            libraries: Some(tiers),
            ids: Some(ew_testids::seeded_ids(71)),
            ..ew_api::SessionOptions::default()
        },
    )
    .expect("a new project");
    run(&mut s, "page.create", json!({"kind": "fluid", "number": 201})).expect("the fluid page");
    let (_, terminal) = own_terminal(&s, "OWN-VT", None, 4);
    let terminal = place(&mut s, &terminal, None, (40_000_000, 40_000_000)).expect("placed");
    let own_copy = ew_ids::v5::lib_copy_id::<Part>(lib, item).as_uuid();
    let taken = s.fluid_menu(terminal).valve_part;
    assert_eq!(taken.map(|p| p.copy.as_uuid()), Some(own_copy));
}
