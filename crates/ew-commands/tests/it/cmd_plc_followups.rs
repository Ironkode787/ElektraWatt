// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The model follow-ups of N2 and N3, and their notices in words.
//!
//! - A valve that leaves its
//!   module by `assembly.attach` (to a plain device or another module) unbinds its coil in the same step; a move
//!   within the module keeps it; undo restores it. (`fields.set` does not set `parent`.)
//! - N2 reads a module's children through the parent index, so a child added meanwhile invalidates a prepared
//!   transaction and the commit re-runs N2 over it.
//! - The unbind of a leaving valve checks every descendant of a moved sub-assembly.
//! - `assembly.attach` reads the parent's children through the parent index, so an unrelated device edit
//!   leaves a prepared attach valid.
//! - A module re-parted with `part.assign replace` re-pins its channels from the old part's pins to the new
//!   part's; no pin, or a pin another channel holds, unbinds with a notice; a channel bound elsewhere stays.
//! - Every notice of N2 and N3, whole.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{
    AddValve, AssignModeParam, AssignPart, AttachChildren, BindChannel, ChildSpec, EndpointParam, KindName,
    SetFields,
};
use ew_commands::{Engine, Origin, Receipt};
use ew_ids::Id;
use ew_model::Model;
use ew_model::fixture::*;
use ew_schema::{
    Channel, Device, Endpoint, Extra, Function, LibCopy, LibDocument, Part, PartRef, PartUse, PlcSection,
    Record,
};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------------------------------------
// Fixture (as `cmd_plc_normalisers`)

/// The valve-terminal module part: 8 DO channels, the solenoid-position map H1 (coil 14 on 2p, coil 12 on 2p + 1).
const MODULE_H1: Id<Part> = id(0x6c);
/// The valve part 571334: solenoid 14.
const VALVE: Id<Part> = id(0x6e);

fn channel_id(device: Id<Device>, n: u16) -> Id<Channel> {
    ew_ids::v5::plc_channel_id(device, n)
}

fn set_device(device: Id<Device>, path: &str, value: Value) -> SetFields {
    SetFields {
        kind: KindName::Device,
        targets: vec![device.cast()],
        path: path.into(),
        value,
        copies: Vec::new(),
    }
}

fn plc_part(part_id: Id<Part>, number: &str, plc: Value) -> LibCopy<Part> {
    let mut copy = part(part_id, number);
    copy.item.sections.plc = Some(serde_json::from_value::<PlcSection>(plc).expect("plc section"));
    copy
}

fn mapped_module() -> LibCopy<Part> {
    plc_part(
        MODULE_H1,
        "533361",
        json!({
            "role": "module", "io": [{"dir": "out", "bits": 8}],
            "channels": {"count": 8, "kind": "do"}, "unbound": "deactivated",
            "positions": {"count": 4, "map": [
                {"solenoid": "14", "channel": "2p"}, {"solenoid": "12", "channel": "2p+1"}
            ]}
        }),
    )
}

fn model_with(extra: Vec<LibCopy<Part>>, more: Vec<Record>) -> Model {
    let (p, mut records, mut lib) = mini_project_parts();
    lib.push(LibDocument::Part(mapped_module()));
    lib.push(LibDocument::Part(solenoid_valve_part(VALVE, "571334", &["14"])));
    lib.push(LibDocument::Fndef(valve_52_fndef()));
    lib.push(LibDocument::Fndef(solenoid_fndef()));
    lib.extend(extra.into_iter().map(LibDocument::Part));
    records.extend(more);
    Model::from_records(p, records, lib).expect("plc model is valid")
}

fn uses(part: Id<Part>) -> Value {
    json!([{"part": {"copy": part}, "qty": "1"}])
}

/// Gives `device` the `plc_module` aspect and then the part `part` (N1 instantiates the channels in the part step).
fn make_module_on(e: &mut Engine, device: Id<Device>, part: Id<Part>) -> Receipt {
    e.execute(&set_device(device, "plc_module", json!({})))
        .expect("plc_module");
    e.execute(&set_device(device, "parts", uses(part)))
        .expect("parts")
}

fn make_module(e: &mut Engine, part: Id<Part>) -> Receipt {
    make_module_on(e, DEV_102F2, part)
}

fn add_valve(e: &mut Engine, position: u32) -> (Receipt, Id<Device>, Id<Function>) {
    let r = e
        .execute(&AddValve {
            module: DEV_102F2,
            position: Some(position),
            part: PartUse {
                part: PartRef::new(VALVE),
                qty: dec3("1"),
                added: None,
                extra: Extra::new(),
            },
            letter: None,
            fndef: None,
            structure: Default::default(),
        })
        .expect("valve.add");
    let valve: Id<Device> = primary(&r);
    // the coil function of solenoid 14 that N-FL-1 gives the valve
    (r, valve, coil_function(valve, 0))
}

fn binding(e: &Engine, n: u16) -> Option<Endpoint> {
    row(e, channel_id(DEV_102F2, n)).binding.clone()
}

fn bind(channel: Id<Channel>, endpoint: Option<(Id<Function>, u16)>) -> BindChannel {
    BindChannel {
        channel,
        endpoint: endpoint.map(|(function, idx)| EndpointParam::Cp { function, idx }),
        attach_at: None,
    }
}

fn attach(parent: Id<Device>, valve: Id<Device>, position: Option<u32>) -> AttachChildren {
    AttachChildren {
        parent,
        children: vec![ChildSpec {
            device: valve,
            position,
        }],
        swap: false,
    }
}

/// The printed tag of a device, as the notices name it.
fn tag(e: &Engine, device: Id<Device>) -> String {
    let q = ew_derive::Q::new(e.model());
    q.get::<ew_derive::DeviceTag>(device)
        .as_ref()
        .as_ref()
        .map(ew_derive::Tag::short)
        .expect("a tag")
}

// ---------------------------------------------------------------------------------------------------------

/// Through `assembly.attach`: the valve moved from the module to a plain device leaves no channel bound to
/// it, in the same step, with the notice; undo restores the binding.
#[test]
fn a_valve_attached_elsewhere_unbinds_its_coil_and_undo_restores_it() {
    let mut e = engine(model_with(vec![], vec![]));
    make_module(&mut e, MODULE_H1);
    let (_, valve, f) = add_valve(&mut e, 1);
    assert_eq!(binding(&e, 0), Some(Endpoint::Cp(f, 0)));
    let module_tag = tag(&e, DEV_102F2);
    let r = e
        .execute(&attach(DEV_101F1, valve, None))
        .expect("attach elsewhere");
    // The valve by the tag it has after the step, under its new parent.
    let valve_tag = tag(&e, valve);
    assert!(valve_tag.starts_with(&tag(&e, DEV_101F1)), "{valve_tag}");
    assert!(
        (0..8u16).all(|n| binding(&e, n) != Some(Endpoint::Cp(f, 0))),
        "no channel stays bound to the valve"
    );
    assert_eq!(binding(&e, 0), None);
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        [format!(
            "channel 0 of {module_tag} is unbound because {valve_tag} is no longer in the module"
        )]
    );
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(binding(&e, 0), Some(Endpoint::Cp(f, 0)));
}

/// Between two modules: the valve moved to position 1 of another valve-terminal module leaves its old channel
/// unbound (with the notice) and binds on the new module's map channel in the same step, because the unbinding runs
/// before the pairs. (`fields.set` does not set `parent`, `commands/fields.rs`: `assembly.attach` is the command path
/// that moves a device; the rule sits in N2, so any other path that changes a parent unbinds alike.)
#[test]
fn a_valve_moved_to_another_module_rebinds_there() {
    let mut e = engine(model_with(vec![], vec![]));
    make_module(&mut e, MODULE_H1);
    make_module_on(&mut e, DEV_101F1, MODULE_H1);
    let (_, valve, f) = add_valve(&mut e, 1);
    let module_tag = tag(&e, DEV_102F2);
    let r = e
        .execute(&attach(DEV_101F1, valve, Some(1)))
        .expect("attach to the other module");
    let valve_tag = tag(&e, valve);
    assert!(valve_tag.starts_with(&tag(&e, DEV_101F1)), "{valve_tag}");
    assert!((0..8u16).all(|n| binding(&e, n) != Some(Endpoint::Cp(f, 0))));
    assert_eq!(
        row(&e, channel_id(DEV_101F1, 0)).binding,
        Some(Endpoint::Cp(f, 0)),
        "the new module's map channel"
    );
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        [format!(
            "channel 0 of {module_tag} is unbound because {valve_tag} is no longer in the module"
        )]
    );
}

/// A move within the module keeps the binding (`is_on_module`): the coil stays on its channel, and N2 says the map
/// assigns another (the notice whole).
#[test]
fn a_move_within_the_module_keeps_the_binding() {
    let mut e = engine(model_with(vec![], vec![]));
    make_module(&mut e, MODULE_H1);
    let (_, valve, f) = add_valve(&mut e, 1);
    let module_tag = tag(&e, DEV_102F2);
    let r = e
        .execute(&attach(DEV_102F2, valve, Some(2)))
        .expect("move to position 2");
    let valve_tag = tag(&e, valve);
    assert_eq!(binding(&e, 0), Some(Endpoint::Cp(f, 0)));
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        [format!(
            "solenoid 14 of valve {valve_tag} stays on its channel, but the position map of module {module_tag} assigns \
             channel 2 at position 2 (EW-PLC-012), so bind the channel again to move it"
        )]
    );
}

// ---------------------------------------------------------------------------------------------------------

/// N2 reads the module's children through the parent index (`TxBuilder::children_of`, recorded in the read
/// set as `IndexRead::DeviceChildren`). A move within the module prepared before a valve was added to the module is
/// re-run at commit, and the re-run sees the new child.
#[test]
fn reads_the_children_through_the_parent_index() {
    let mut e = engine(model_with(vec![], vec![]));
    make_module(&mut e, MODULE_H1);
    let (_, valve, _) = add_valve(&mut e, 1);
    e.execute(&bind(channel_id(DEV_102F2, 0), None)).expect("unbind");
    let preview = e.preview(&attach(DEV_102F2, valve, Some(3))).expect("preview");
    let base = preview.base_rev();
    let (_, _, other) = add_valve(&mut e, 4);
    assert!(
        !preview.read_set().unchanged_since(e.model(), base),
        "a child added to the module changes the parent index N2 read"
    );
    e.commit(preview).expect("commit re-runs");
    assert_eq!(
        binding(&e, 6),
        Some(Endpoint::Cp(other, 0)),
        "the valve added meanwhile"
    );
    assert!(binding(&e, 4).is_some(), "the moved valve binds at position 3");
}

// ---------------------------------------------------------------------------------------------------------

/// The unbind checks every descendant of a moved sub-assembly: a valve that sits on its
/// module through a sub-assembly leaves the module when the sub-assembly is attached elsewhere; its coil is unbound in
/// the same step, the notice names the valve and the moved sub-assembly, and undo restores the binding.
#[test]
fn a_moved_sub_assembly_unbinds_the_coils_of_its_descendants() {
    let mut e = engine(model_with(vec![], vec![]));
    make_module(&mut e, MODULE_H1);
    let (_, valve, f) = add_valve(&mut e, 1);
    assert_eq!(binding(&e, 0), Some(Endpoint::Cp(f, 0)));
    // the sub-assembly -X1031 on the module, the valve under it: still on the module, so the coil stays bound
    e.execute(&attach(DEV_102F2, DEV_X1031, None))
        .expect("sub-assembly on the module");
    e.execute(&attach(DEV_X1031, valve, Some(1)))
        .expect("valve under the sub-assembly");
    assert_eq!(binding(&e, 0), Some(Endpoint::Cp(f, 0)));
    let (module_tag, valve_tag, sub_tag) = (tag(&e, DEV_102F2), tag(&e, valve), tag(&e, DEV_X1031));
    let r = e
        .execute(&attach(DEV_101F1, DEV_X1031, None))
        .expect("the sub-assembly leaves the module");
    assert_eq!(binding(&e, 0), None);
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        [format!(
            "channel 0 of {module_tag} is unbound because {valve_tag} was removed from the module with {sub_tag}"
        )]
    );
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(binding(&e, 0), Some(Endpoint::Cp(f, 0)));
}

/// `assembly.attach` reads only the parent's children (ADR-0008): the positions taken under the
/// parent come from the parent index, so an edit of an unrelated device leaves a prepared attach valid, while a
/// child added to the parent invalidates it.
#[test]
fn an_unrelated_device_edit_leaves_a_prepared_attach_valid() {
    let mut e = engine(model_with(vec![], vec![]));
    let preview = e
        .preview(&attach(DEV_102F2, DEV_X1031, Some(2)))
        .expect("preview");
    let base = preview.base_rev();
    e.execute(&set_device(DEV_T1, "tag.scheme", json!("child")))
        .expect("an unrelated edit");
    assert!(
        preview.read_set().unchanged_since(e.model(), base),
        "an unrelated device edit does not touch what the attach read"
    );
    e.execute(&attach(DEV_102F2, DEV_3W1, Some(3)))
        .expect("another child of the parent");
    assert!(
        !preview.read_set().unchanged_since(e.model(), base),
        "a child added to the parent changes the parent index the attach read"
    );
}

// ---------------------------------------------------------------------------------------------------------

/// A DI card part with 4 channels, its pin map and a CP pattern of the given designations at indexes `first`….
fn card(part_id: Id<Part>, number: &str, pin_of: Option<&str>, pins: &[&str], first: u16) -> LibCopy<Part> {
    let mut plc =
        json!({"role": "module", "io": [{"dir": "in", "bits": 4}], "channels": {"count": 4, "kind": "di"}});
    if let Some(p) = pin_of {
        plc["pin_of"] = json!(p);
    }
    let mut copy = plc_part(part_id, number, plc);
    let pattern: Vec<ew_schema::CpData> = pins
        .iter()
        .zip(first..)
        .map(|(d, idx)| serde_json::from_value(json!({"idx": idx, "designation": d})).expect("cp"))
        .collect();
    copy.item.cp_pattern = ew_schema::KeyedList::from_vec(pattern).expect("distinct indexes");
    copy
}

const CARD_N: Id<Part> = id(0x90);
const CARD_X2: Id<Part> = id(0x91);
const CARD_NONE: Id<Part> = id(0x92);
const CARD_SHIFT: Id<Part> = id(0x93);

fn cards() -> Vec<LibCopy<Part>> {
    vec![
        card(CARD_N, "DI-4", Some("{n+1}"), &["1", "2", "3", "4"], 10),
        card(
            CARD_X2,
            "DI-4-X2",
            Some("X2:{n+1}"),
            &["X2:1", "X2:2", "X2:3", "X2:4"],
            20,
        ),
        card(CARD_NONE, "DI-4-INT", None, &["1", "2", "3", "4"], 10),
        card(
            CARD_SHIFT,
            "DI-4-S",
            Some("{n+2}"),
            &["1", "2", "3", "4", "5"],
            10,
        ),
    ]
}

fn replace(from: Id<Part>, to: Id<Part>) -> AssignPart {
    AssignPart {
        devices: vec![DEV_102F2],
        part: to,
        copies: Vec::new(),
        mode: AssignModeParam::Replace,
        from: Some(from),
        added: None,
        qty: None,
        variant: None,
        on_rail: Default::default(),
        take_off: Vec::new(),
    }
}

fn pins(e: &Engine) -> Vec<Option<Endpoint>> {
    (0..4u16).map(|n| binding(e, n)).collect()
}

fn cp(idx: u16) -> Option<Endpoint> {
    Some(Endpoint::Cp(FN_102F2, idx))
}

/// Re-parted to a part whose pin map is "X2:{n+1}" instead of "{n+1}", every channel moves to the new pin;
/// a channel bound elsewhere stays; undo restores the old pins.
#[test]
fn a_part_change_re_pins_the_channels() {
    let mut e = engine(model_with(cards(), vec![]));
    make_module(&mut e, CARD_N);
    assert_eq!(pins(&e), [cp(10), cp(11), cp(12), cp(13)]);
    // channel 3 is bound elsewhere (CP 0 of the main function, 24VDC)
    e.execute(&bind(channel_id(DEV_102F2, 3), Some((FN_102F2, 0))))
        .expect("bound elsewhere");
    let r = e.execute(&replace(CARD_N, CARD_X2)).expect("re-part");
    assert_eq!(pins(&e), [cp(20), cp(21), cp(22), cp(0)]);
    assert!(r.outcome.notices.is_empty(), "{:?}", r.outcome.notices);
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(pins(&e), [cp(10), cp(11), cp(12), cp(0)]);
}

/// Re-parted to a part without a pin map, the channels on the old pins are unbound, each with the notice.
#[test]
fn a_part_without_pins_unbinds_the_channels() {
    let mut e = engine(model_with(cards(), vec![]));
    make_module(&mut e, CARD_N);
    let module = tag(&e, DEV_102F2);
    let r = e.execute(&replace(CARD_N, CARD_NONE)).expect("re-part");
    assert_eq!(pins(&e), [None, None, None, None]);
    let want: Vec<String> = (0..4)
        .map(|n| format!("channel {n} of {module} is unbound because part DI-4-INT has no pin for it"))
        .collect();
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        want
    );
}

/// Pins that shift between the re-pinned channels never collide ("{n+1}" → "{n+2}": channel 0 takes channel
/// 1's old pin); the last channel has no pin "5"… on the old card, but the new card has one; a pin another module's
/// channel holds unbinds with N3's FR-PLC-005 notice.
#[test]
fn shifted_pins_re_pin_and_a_held_pin_unbinds() {
    // a channel of another module that holds pin "5" (CP 14) of the main function (an import; FR-PLC-005)
    let holder: Record = Record::Channel(
        serde_json::from_value(json!({
            "id": id::<Channel>(0xc100), "module": DEV_101F1, "number": 0, "kind": "di",
            "binding": {"cp": [FN_102F2, 14]}
        }))
        .expect("channel"),
    );
    let mut e = engine(model_with(cards(), vec![holder]));
    make_module(&mut e, CARD_N);
    let module = tag(&e, DEV_102F2);
    let r = e.execute(&replace(CARD_N, CARD_SHIFT)).expect("re-part");
    assert_eq!(pins(&e), [cp(11), cp(12), cp(13), None]);
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        [format!(
            "channel 3 of {module} is unbound because another channel is bound to its pin 5"
        )]
    );
}

// ---------------------------------------------------------------------------------------------------------
// The other notices of N2 and N3, whole

/// N2: a map that gives no channel below the count at the position, and a map channel held by another binding.
#[test]
fn notices_name_the_records_in_words() {
    const SHORT: Id<Part> = id(0x6f);
    let short = plc_part(
        SHORT,
        "SHORT-4",
        json!({"role": "module", "channels": {"count": 4, "kind": "do"},
            "positions": {"count": 4, "map": [{"solenoid": "14", "channel": "2p"}]}}),
    );
    let mut e = engine(model_with(vec![short], vec![]));
    make_module(&mut e, SHORT);
    let module = tag(&e, DEV_102F2);
    let (r, valve, _) = add_valve(&mut e, 3);
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        [format!(
            "solenoid 14 of valve {} stays unbound because the position map of module {module} has no channel below 4 at \
             position 3",
            tag(&e, valve)
        )]
    );

    let mut e = engine(model_with(vec![], vec![]));
    make_module(&mut e, MODULE_H1);
    e.execute(&bind(channel_id(DEV_102F2, 4), Some((FN_102F2, 1))))
        .expect("explicit binding");
    let (r, valve, _) = add_valve(&mut e, 3);
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        [format!(
            "solenoid 14 of valve {} stays unbound because channel 4 of module {module}, which the position map assigns, is \
             bound to {module}:24VDC (EW-FL-002)",
            tag(&e, valve)
        )]
    );
}

/// N3: a pin map that does not expand, a pin no CP carries, a pin another channel binds, and a module without a main
/// function.
#[test]
fn n3_notices_name_the_records_in_words() {
    const PINNED: Id<Part> = id(0x71);
    const BROKEN: Id<Part> = id(0x78);
    let pinned = |part_id, number, pin_of: &str| {
        plc_part(
            part_id,
            number,
            json!({"role": "module", "io": [{"dir": "in", "bits": 4}],
                "channels": {"count": 4, "kind": "di"}, "pin_of": pin_of}),
        )
    };
    let holder: Record = Record::Channel(
        serde_json::from_value(json!({
            "id": id::<Channel>(0xc100), "module": DEV_101F1, "number": 0, "kind": "di",
            "binding": {"cp": [FN_102F2, 9]}
        }))
        .expect("channel"),
    );
    let mut e = engine(model_with(
        vec![
            pinned(PINNED, "DI-4", "Out{n+3}"),
            pinned(BROKEN, "DI-4B", "Out{n"),
        ],
        vec![holder],
    ));
    let r = make_module(&mut e, PINNED);
    let module = tag(&e, DEV_102F2);
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        [
            format!("channel 1 of {module} stays unbound because another channel is bound to its pin Out4"),
            format!(
                "channel 2 of {module} stays unbound because its main function has no connection point named Out5"
            ),
            format!(
                "channel 3 of {module} stays unbound because its main function has no connection point named Out6"
            ),
        ]
    );

    let mut e = engine(model_with(vec![pinned(BROKEN, "DI-4B", "Out{n")], vec![]));
    let r = make_module(&mut e, BROKEN);
    let why = ew_derive::pin_pattern_error(&ew_schema::PinMap::Pattern("Out{n".into()), 0).expect("an error");
    let want: Vec<String> = (0..4)
        .map(|n| {
            format!("channel {n} of {module} stays unbound because the pin map of the part has no pin for it ({why})")
        })
        .collect();
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        want
    );

    // a module device without a main function (the cable -3W1 has none): one notice for its channels
    let mut e = engine(model_with(vec![pinned(PINNED, "DI-4", "Out{n+1}")], vec![]));
    let r = make_module_on(&mut e, DEV_3W1, PINNED);
    let cable = tag(&e, DEV_3W1);
    let want = [format!(
        "4 channels of {cable} stay unbound because the module has no main function for their pins"
    )];
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        want
    );
}

// ---------------------------------------------------------------------------------------------------------
// library.update of a module's part

/// `sha256:<hex>` of a library document's item, as `library.update` checks it.
fn sha_text(v: &Value) -> String {
    let doc = LibDocument::from_value(v.clone()).expect("a library document");
    let hash = ew_format::library_copy_hash(&doc).expect("a known kind");
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

/// N1 after `library.update` (which keeps the copy's ID): a new version of the module's part with four DO channels
/// instead of two DI channels creates channels 2 and 3 and turns channels 0 and 1 into outputs, in the same step.
#[test]
fn a_library_update_of_the_module_part_re_instantiates_its_channels() {
    const LIBRARY: u128 = 0xf656_0000;
    const ITEM: u128 = 0xf656_0001;
    let copy: Id<Part> = ew_ids::v5::lib_copy_id(uuid(LIBRARY), uuid(ITEM));
    let card = |count: u16, kind: &str, version: &str| {
        let mut c = plc_part(
            copy,
            "DIO-4",
            json!({"role": "module", "io": [{"dir": "in", "bits": 8}], "channels": {"count": count, "kind": kind}}),
        );
        c.library_id = Id::from_uuid(uuid(LIBRARY));
        c.item_id = Id::from_uuid(uuid(ITEM));
        c.version = version.into();
        c
    };
    let mut e = engine(model_with(vec![card(2, "di", "1.0.0")], vec![]));
    make_module(&mut e, copy);
    let mut v = serde_json::to_value(LibDocument::Part(card(4, "do", "2.0.0"))).expect("a library document");
    v["sha256"] = json!(sha_text(&v));
    let update = ew_commands::AnyCommand {
        name: "library.update".into(),
        params: json!({ "copies": [v] }),
    };
    let preview = e.preview(&update).expect("library.update previews");
    e.commit(preview).expect("library.update");
    for n in 0..4 {
        assert_eq!(
            row(&e, channel_id(DEV_102F2, n)).kind,
            ew_schema::ChannelKind::Do,
            "channel {n}"
        );
    }
}

/// `library.update` of an address profile the project holds takes the new version, as for every other library kind.
#[test]
fn a_library_update_of_a_held_address_profile_takes_the_new_version() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/plc-profiles/iec-61131-3.json");
    let text = std::fs::read_to_string(path).expect("the profile file");
    let held = LibDocument::from_json(&text).expect("a library document");
    let (p, records, mut lib) = mini_project_parts();
    lib.push(held.clone());
    let mut e = engine(Model::from_records(p, records, lib).expect("a valid model"));
    let mut v = serde_json::to_value(held).expect("a library document");
    v["version"] = json!("0.2.0");
    v["label"] = json!("IEC 61131-3 (2)");
    v["sha256"] = json!(sha_text(&v));
    let update = ew_commands::AnyCommand {
        name: "library.update".into(),
        params: json!({ "copies": [v] }),
    };
    let preview = e.preview(&update).expect("library.update previews");
    e.commit(preview).expect("library.update");
    let copies = rows::<LibCopy<ew_schema::PlcProfileDef>>(&e);
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].item.label, "IEC 61131-3 (2)");
}
