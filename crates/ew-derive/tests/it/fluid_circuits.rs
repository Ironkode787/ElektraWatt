// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fluid 1.0 on small circuits (doc 11 §5, §8.2): the fluid BOM lines of tubes, tees, fittings and closures whichever
//! way a tube was drawn; the shipped ejector's vacuum zone; a regulator, a defined medium at its outlet and mixed media
//! behind a shuttle valve; the tube values level by level; gallery separators and a bulkhead's short link; a
//! throttle on the path to the driven device; and the tubes for the workshop (doc 11 §2.4): a tube's length typed or
//! estimated by its ends' locations, and the open ends a fitting proposal fills.

use crate::common;

use common::{Fx, LIBRARY, id, uid};
use ew_derive::{
    BomMode, BomRow, BomRows, CountedFrom, CpRef, DevicePartLines, Effective, FittingFrom, FluidNets,
    FluidTubes, Galleries, JointMisfit, LineSource, MediumKey, MediumOrigin, MediumZones, NotProposed,
    PageRef, PortEnd, Q, TubeLength, TubePropsOf, TubeRows, TubeSource, cp_label, fits, fits_tee,
    fitting_order, node_net, reached_device, tube_ends,
};
use ew_model::EndpointKey;
use ew_schema::{FittingData, FittingSide, FluidPortRole, Part};
use ew_units::{Dec3, Nm};
use serde_json::{Value, json};

const VALVE: u128 = 0x800;
const CYL: u128 = 0x801;
const THROTTLE: u128 = 0x802;
const REG: u128 = 0x803;
const SHUTTLE: u128 = 0x804;
const BULKHEAD: u128 = 0x805;
const PLATE: u128 = 0x806;
const ONE: u128 = 0x807;
const REG_PART: u128 = 0x810;
const EJECTOR_PART: u128 = 0x811;
const TUBE_PART: u128 = 0x812;
const TEE_PART: u128 = 0x813;
const FITTING_PART: u128 = 0x814;
const PLUG_PART: u128 = 0x815;
const SEPARATOR_PART: u128 = 0x816;
const PLATE_PART: u128 = 0x817;
const AIR: u128 = 0x820;
const AIR_2: u128 = 0x821;
const PAGE: u128 = 0x10;

/// The shipped ejector definition (`content/fndefs`), as a project embeds it.
const EJECTOR_JSON: &str = include_str!("../../../../content/fndefs/ew.fn.ejector.json");

fn port(idx: u16, designation: &str, role: &str) -> Value {
    json!({"idx": idx, "designation": designation, "discipline": "pneumatic", "port_role": role})
}

fn flow(from: u16, to: u16) -> Value {
    json!({"flow": {"from": from, "to": to}})
}

/// A model of one position with `paths`.
fn model(paths: Value) -> Value {
    json!({"sections": [{"positions": [{"label": "0", "paths": paths}]}]})
}

fn part(fx: &mut Fx, n: u128, number: &str, fluid: Value) {
    fx.lib_item(
        "part",
        n,
        json!({
            "meta": {}, "kind": "device", "part_number": number, "sections": {"fluid": fluid},
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
        }),
    );
}

/// The definitions, parts and media, and page 0x10.
fn base() -> Fx {
    let mut fx = Fx::new();
    let def = |fx: &mut Fx, n: u128, kind: &str, cps: Value, extra: Value| {
        let mut item =
            json!({"meta": {}, "category": ["Fluid", "Fluid", "Test"], "contact_kind": kind, "cps": cps});
        for (k, v) in extra.as_object().expect("an object") {
            item[k] = v.clone();
        }
        fx.lib_item("fndef", n, item);
    };
    def(
        &mut fx,
        VALVE,
        "valve",
        json!([
            port(0, "1", "supply1"),
            port(1, "2", "working2"),
            port(2, "3", "exhaust3"),
            port(3, "4", "working4"),
            port(4, "5", "exhaust5")
        ]),
        json!({"valve_model": {"sections": [{"positions": [
            {"label": "a", "paths": [flow(0, 3), flow(1, 2)]},
            {"label": "b", "paths": [flow(0, 1), flow(3, 4)]}], "rest": 1}]}}),
    );
    def(
        &mut fx,
        CYL,
        "pole",
        json!([port(0, "A", "consumer"), port(1, "B", "consumer")]),
        json!({}),
    );
    def(
        &mut fx,
        THROTTLE,
        "pole",
        json!([port(0, "1", "generic"), port(1, "2", "generic")]),
        json!({"valve_model": model(json!([{"open": {"a": 0, "b": 1}}]))}),
    );
    def(
        &mut fx,
        REG,
        "pole",
        json!([
            port(0, "1", "supply1"),
            port(1, "2", "working2"),
            port(2, "3", "exhaust3")
        ]),
        json!({"valve_model": model(json!([flow(0, 1), flow(1, 2)]))}),
    );
    def(
        &mut fx,
        SHUTTLE,
        "pole",
        json!([
            port(0, "1", "supply1"),
            port(1, "1", "supply1"),
            port(2, "2", "working2")
        ]),
        json!({"valve_model": model(json!([flow(0, 2), flow(1, 2)]))}),
    );
    def(
        &mut fx,
        BULKHEAD,
        "pole",
        json!([port(0, "1", "generic"), port(1, "2", "generic")]),
        json!({"internal": [{"a": 0, "b": 1, "kind": "short"}]}),
    );
    def(
        &mut fx,
        PLATE,
        "pole",
        json!([
            port(0, "1", "supply1"),
            port(1, "3", "exhaust3"),
            port(2, "5", "exhaust5")
        ]),
        json!({}),
    );
    def(&mut fx, ONE, "pole", json!([port(0, "1", "generic")]), json!({}));
    fx.lib(serde_json::from_str(EJECTOR_JSON).expect("the shipped ejector"));
    part(
        &mut fx,
        REG_PART,
        "REG-4",
        json!({"transform": {"regulator": {"outlet": "2", "p_set": "4"}}}),
    );
    part(
        &mut fx,
        EJECTOR_PART,
        "EJ-1",
        json!({"transform": {"ejector": {"vacuum": "2"}}}),
    );
    part(
        &mut fx,
        TUBE_PART,
        "PUN-6",
        json!({"tube": {"od": 6_000_000, "id": 4_000_000, "material": "pu", "p_rating": "10"}}),
    );
    part(&mut fx, TEE_PART, "TEE-6", json!({}));
    part(&mut fx, FITTING_PART, "FIT-6", json!({}));
    part(&mut fx, PLUG_PART, "PLUG-1", json!({}));
    part(
        &mut fx,
        SEPARATOR_PART,
        "SEP-1",
        json!({"galleries": [{"gallery": "supply1", "separates": true}]}),
    );
    part(
        &mut fx,
        PLATE_PART,
        "PLATE-1",
        json!({"galleries": [{"gallery": "supply1", "tap": "1"}]}),
    );
    for (n, name) in [(AIR, "air"), (AIR_2, "air 2")] {
        fx.push(json!({
            "$k": "medium", "id": uid(n), "name": {"en": name}, "p_nom": "6",
            "default_tube": {"od": 8_000_000, "id": 6_000_000}, "colour": ["BU"],
        }));
    }
    fx.page(PAGE, 1, None, "fluid", &[], "fluid");
    fx
}

/// A device `n` (`-<letter><counter>`) with one function `n + 0x100` of definition `def`.
fn dev(fx: &mut Fx, n: u128, letter: &str, counter: u32, def: u128) {
    fx.device(n, letter, Some(counter))
        .function(n + 0x100, Some(n), def, true);
}

/// Port `idx` of the function of device `n`.
fn at(n: u128, idx: u16) -> Value {
    json!({"cp": [uid(n + 0x100), idx]})
}

fn key(n: u128, idx: u16) -> EndpointKey {
    EndpointKey::Cp(id(n + 0x100), idx)
}

fn line(fx: &mut Fx, n: u128, a: Value, b: Value, fluid: Value) {
    fx.push(json!({"$k": "connection", "id": uid(n), "page": uid(PAGE), "a": a, "b": b, "kind": {"fluid": fluid}}));
}

fn define(fx: &mut Fx, n: u128, a: Value, medium: u128) {
    fx.push(json!({"$k": "medium_def", "id": uid(n), "at": a, "medium": uid(medium)}));
}

/// The keys of the net of a node.
fn keys(q: &Q, at: EndpointKey) -> Vec<(MediumKey, MediumOrigin)> {
    let net = node_net(q, at).expect("a net");
    q.get::<MediumZones>(()).keys(net).cloned().collect()
}

/// The fluid part lines of a device as (part, source, quantity).
fn fluid_lines(q: &Q, d: u128) -> Vec<(ew_ids::Id<Part>, LineSource, Dec3)> {
    q.get::<DevicePartLines>(id(d))
        .iter()
        .filter(|l| {
            matches!(
                l.source,
                LineSource::Closure | LineSource::Tube | LineSource::Fitting
            )
        })
        .map(|l| (l.part, l.source, l.qty))
        .collect()
}

const V: u128 = 0x900;
const C1: u128 = 0x901;
const C2: u128 = 0x902;
const TEE: u128 = 0xa00;

/// FR-FLU-014, FR-FLU-031: a valve feeds two cylinders through a tee. The tube from the tee to -M1 (the lowest ID,
/// drawn from the tee) and the tube from -M2 drawn into the tee are each in the BOM, in metres, on their cylinder,
/// whichever way they were drawn, and the tee's part on the owner of its lowest tube; a fitting is on the device at
/// its end and a plug on the device of the closed port.
#[test]
fn a_tube_and_its_tee_are_in_the_bom_whichever_way_the_tube_was_drawn() {
    let mut fx = base();
    dev(&mut fx, V, "Q", 1, VALVE);
    fx.record(V + 0x100)["cp_overrides"] =
        json!([{"idx": 3, "closure": {"kind": "plug", "part": {"copy": uid(PLUG_PART)}}}]);
    dev(&mut fx, C1, "M", 1, CYL);
    dev(&mut fx, C2, "M", 2, CYL);
    fx.push(json!({
        "$k": "junction", "id": uid(TEE), "page": uid(PAGE), "at": [0, 0], "style": "dot",
        "sequence": [uid(0xb00), uid(0xb01), uid(0xb02)], "fitting": {"copy": uid(TEE_PART)},
    }));
    let tube = |fitting_b: Option<u128>| {
        let mut l = json!({"tube": {"part": {"copy": uid(TUBE_PART)}}, "length": {"manual": 1_000_000_000}});
        if let Some(f) = fitting_b {
            l["fitting_b"] = json!({"copy": uid(f)});
        }
        l
    };
    line(
        &mut fx,
        0xb00,
        json!({"junction": uid(TEE)}),
        at(C1, 0),
        tube(Some(FITTING_PART)),
    );
    line(
        &mut fx,
        0xb01,
        at(V, 1),
        json!({"junction": uid(TEE)}),
        tube(None),
    );
    line(
        &mut fx,
        0xb02,
        at(C2, 0),
        json!({"junction": uid(TEE)}),
        tube(None),
    );
    let m = fx.build();
    let q = Q::new(&m);
    let metre = Dec3::from_int(1).expect("1");
    assert_eq!(
        fluid_lines(&q, C1),
        [
            (id(TUBE_PART), LineSource::Tube, metre),
            (id(FITTING_PART), LineSource::Fitting, Dec3::ONE),
            (id(TEE_PART), LineSource::Fitting, Dec3::ONE),
        ]
    );
    assert_eq!(fluid_lines(&q, C2), [(id(TUBE_PART), LineSource::Tube, metre)]);
    assert_eq!(
        fluid_lines(&q, V),
        [
            (id(PLUG_PART), LineSource::Closure, Dec3::ONE),
            (id(TUBE_PART), LineSource::Tube, metre),
        ]
    );
}

const EJ: u128 = 0x910;
const CUP: u128 = 0x911;
const SILENCER: u128 = 0x912;

/// Doc 11 §2.5, §10.8: the shipped ejector, with a part naming its vacuum port, makes the net behind its port 2 a
/// vacuum zone of the air at its port 1, and its exhaust 3 carries exhaust.
#[test]
fn the_ejector_makes_a_vacuum_zone_behind_it() {
    let mut fx = base();
    let ejector: Value = serde_json::from_str(EJECTOR_JSON).expect("the shipped ejector");
    let def: ew_ids::Id<ew_schema::FnDef> = ejector["id"]
        .as_str()
        .expect("its copy ID")
        .parse()
        .expect("an ID");
    fx.device(EJ, "V", Some(1))
        .with(
            "parts",
            json!([{"part": {"copy": uid(EJECTOR_PART)}, "qty": "1"}]),
        )
        .push(json!({"$k": "function", "id": uid(EJ + 0x100), "device": uid(EJ), "def": def.to_string()}));
    dev(&mut fx, CUP, "M", 1, ONE);
    dev(&mut fx, SILENCER, "R", 1, ONE);
    define(&mut fx, 0xc00, at(EJ, 0), AIR);
    line(&mut fx, 0xb00, at(EJ, 1), at(CUP, 0), json!({}));
    line(&mut fx, 0xb01, at(EJ, 2), at(SILENCER, 0), json!({}));
    let m = fx.build();
    let q = Q::new(&m);
    assert_eq!(
        keys(&q, key(CUP, 0)),
        [(MediumKey::Vacuum(id(AIR)), MediumOrigin::Direct)]
    );
    assert_eq!(
        keys(&q, key(SILENCER, 0)),
        [(MediumKey::Exhaust(id(AIR)), MediumOrigin::Reached)]
    );
}

const SRC: u128 = 0x920;
const SRC_2: u128 = 0x921;
const R: u128 = 0x922;
const SH: u128 = 0x923;

/// Doc 11 §2.5, §5.3: behind a regulator the air is regulated to its set pressure; a medium defined at its outlet
/// replaces that; two media into a shuttle valve make its outlet mixed, and a mixed net gives no medium tube.
#[test]
fn a_regulator_regulates_a_defined_outlet_replaces_it_and_a_shuttle_mixes() {
    let circuit = || {
        let mut fx = base();
        dev(&mut fx, SRC, "AS", 1, ONE);
        dev(&mut fx, R, "V", 1, REG);
        fx.record(R)["parts"] = json!([{"part": {"copy": uid(REG_PART)}, "qty": "1"}]);
        dev(&mut fx, C1, "M", 1, CYL);
        define(&mut fx, 0xc00, at(SRC, 0), AIR);
        line(&mut fx, 0xb00, at(SRC, 0), at(R, 0), json!({}));
        line(&mut fx, 0xb01, at(R, 1), at(C1, 0), json!({}));
        fx
    };
    let m = circuit().build();
    let q = Q::new(&m);
    let four = Dec3::from_int(4).expect("4");
    assert_eq!(
        keys(&q, key(C1, 0)),
        [(MediumKey::Regulated(id(AIR), four), MediumOrigin::Direct)]
    );
    let mut fx = circuit();
    define(&mut fx, 0xc01, at(R, 1), AIR_2);
    let m = fx.build();
    let q = Q::new(&m);
    assert_eq!(
        keys(&q, key(C1, 0)),
        [(MediumKey::Defined(id(AIR_2)), MediumOrigin::Direct)]
    );

    let mut fx = base();
    dev(&mut fx, SRC, "AS", 1, ONE);
    dev(&mut fx, SRC_2, "AS", 2, ONE);
    dev(&mut fx, SH, "V", 1, SHUTTLE);
    dev(&mut fx, C1, "M", 1, CYL);
    define(&mut fx, 0xc00, at(SRC, 0), AIR);
    define(&mut fx, 0xc01, at(SRC_2, 0), AIR_2);
    line(&mut fx, 0xb00, at(SRC, 0), at(SH, 0), json!({}));
    line(&mut fx, 0xb01, at(SRC_2, 0), at(SH, 1), json!({}));
    line(&mut fx, 0xb02, at(SH, 2), at(C1, 0), json!({}));
    let m = fx.build();
    let q = Q::new(&m);
    let net = node_net(&q, key(C1, 0)).expect("a net");
    assert_eq!(q.get::<MediumZones>(()).effective(net), Effective::Mixed);
    let props = q.get::<TubePropsOf>(id(0xb02));
    assert!(props.mixed && props.od.is_none(), "{props:?}");
}

/// Doc 11 §5.3, §5.4: the exhausts of two valves with a medium each, joined to one silencer, carry exhaust and no mix, and
/// their tube has the values of the first medium.
#[test]
fn an_exhaust_that_two_media_share_is_exhaust() {
    const V_2: u128 = 0x924;
    let mut fx = base();
    dev(&mut fx, SRC, "AS", 1, ONE);
    dev(&mut fx, SRC_2, "AS", 2, ONE);
    dev(&mut fx, V, "Q", 1, VALVE);
    dev(&mut fx, V_2, "Q", 2, VALVE);
    define(&mut fx, 0xc00, at(SRC, 0), AIR);
    define(&mut fx, 0xc01, at(SRC_2, 0), AIR_2);
    line(&mut fx, 0xb00, at(SRC, 0), at(V, 0), json!({}));
    line(&mut fx, 0xb01, at(SRC_2, 0), at(V_2, 0), json!({}));
    line(&mut fx, 0xb02, at(V, 2), at(V_2, 2), json!({}));
    let m = fx.build();
    let q = Q::new(&m);
    let shared: Vec<MediumKey> = keys(&q, key(V, 2)).into_iter().map(|(k, _)| k).collect();
    assert_eq!(
        shared,
        [MediumKey::Exhaust(id(AIR)), MediumKey::Exhaust(id(AIR_2))]
    );
    let net = node_net(&q, key(V, 2)).expect("a net");
    let effective = q.get::<MediumZones>(()).effective(net);
    assert_eq!(effective, Effective::One(MediumKey::Exhaust(id(AIR))));
    let props = q.get::<TubePropsOf>(id(0xb02));
    assert!(!props.mixed && props.od.is_some(), "{props:?}");
}

/// Doc 11 §5.4: each tube value comes from the highest level that sets it: the project's default tube (1), the
/// medium's (2), the tube part's data (3) and the line's override (4), each with its source.
#[test]
fn tube_values_come_level_by_level_with_their_source() {
    let mut fx = base();
    fx.project_set(
        "settings",
        json!({"fluid": {"default_tube": {"od": 4_000_000, "id": 2_000_000, "material": "pe"}}}),
    );
    dev(&mut fx, SRC, "AS", 1, ONE);
    dev(&mut fx, C1, "M", 1, CYL);
    define(&mut fx, 0xc00, at(SRC, 0), AIR);
    line(&mut fx, 0xb00, at(SRC, 0), at(C1, 0), json!({}));
    line(
        &mut fx,
        0xb01,
        at(SRC, 0),
        at(C1, 1),
        json!({"tube": {"part": {"copy": uid(TUBE_PART)}}}),
    );
    line(
        &mut fx,
        0xb02,
        at(SRC, 0),
        json!({"junction": uid(TEE)}),
        json!({"tube": {"od": 10_000_000, "part": {"copy": uid(TUBE_PART)}}}),
    );
    fx.push(
        json!({"$k": "junction", "id": uid(TEE), "page": uid(PAGE), "at": [0, 0], "style": "dot",
        "sequence": [uid(0xb02)]}),
    );
    let m = fx.build();
    let q = Q::new(&m);
    let medium = TubeSource::Medium(id(AIR));
    let plain = q.get::<TubePropsOf>(id(0xb00));
    let od = plain.od.as_ref().expect("an od");
    assert_eq!((od.value, &od.source), (Nm(8_000_000), &medium));
    let material = plain.material.as_ref().expect("a material");
    assert_eq!(material.source, TubeSource::Project);
    assert_eq!(plain.colour.as_ref().map(|c| &c.source), Some(&medium));
    let with_part = q.get::<TubePropsOf>(id(0xb01));
    let part = TubeSource::Part(id(TUBE_PART));
    assert_eq!(
        with_part.od.as_ref().map(|v| (v.value, &v.source)),
        Some((Nm(6_000_000), &part))
    );
    assert_eq!(with_part.p_rating.as_ref().map(|v| &v.source), Some(&part));
    let overridden = q.get::<TubePropsOf>(id(0xb02));
    assert_eq!(
        overridden.od.as_ref().map(|v| (v.value, &v.source)),
        Some((Nm(10_000_000), &TubeSource::Override))
    );
    assert_eq!(overridden.id.as_ref().map(|v| &v.source), Some(&part));
}

const VT: u128 = 0x930;
const CFG: u128 = 0x931;

/// Doc 11 §5.2, §5.1: a separator closes gallery 1 before it, so the first valve's port 1 is a segment of its own and
/// the second valve shares its segment with the supply plate after it; a bulkhead's short link makes one net of the
/// lines on its two ports.
#[test]
fn a_separator_splits_a_gallery_and_a_bulkhead_joins_its_lines() {
    let mut fx = base();
    fx.push(json!({"$k": "plc_config_project", "id": uid(CFG), "name": "PLC1", "profile": "siemens-tia-intl@2027.1"}));
    fx.device(VT, "U", Some(1)).with(
        "plc_station",
        json!({"config_project": uid(CFG), "role": "valve_terminal"}),
    );
    for (n, position, def, part) in [
        (0x940, 1, VALVE, None),
        (0x941, 2, ONE, Some(SEPARATOR_PART)),
        (0x942, 3, VALVE, None),
        (0x943, 4, PLATE, Some(PLATE_PART)),
    ] {
        dev(&mut fx, n, "Q", position, def);
        fx.record(n)["parent"] = json!(uid(VT));
        fx.record(n)["position"] = json!(position);
        if let Some(p) = part {
            fx.record(n)["parts"] = json!([{"part": {"copy": uid(p)}, "qty": "1"}]);
        }
    }
    dev(&mut fx, 0x950, "X", 1, BULKHEAD);
    dev(&mut fx, SRC, "AS", 1, ONE);
    dev(&mut fx, C1, "M", 1, CYL);
    line(&mut fx, 0xb00, at(SRC, 0), at(0x950, 0), json!({}));
    line(&mut fx, 0xb01, at(0x950, 1), at(C1, 0), json!({}));
    let m = fx.build();
    let q = Q::new(&m);
    let supply: Vec<Vec<EndpointKey>> = q
        .get::<Galleries>(id(VT))
        .iter()
        .filter(|s| s.gallery == FluidPortRole::Supply1)
        .map(|s| s.members.clone())
        .collect();
    assert_eq!(supply, [vec![key(0x940, 0)], vec![key(0x942, 0), key(0x943, 0)]]);
    // The plate that feeds the gallery is the supply its views draw, with a number too.
    assert_eq!(ew_derive::terminal_supply(&q, id(VT)), Some(id(0x943 + 0x100)));
    let nets = q.get::<FluidNets>(());
    let net = nets.net_of(key(SRC, 0)).expect("a net");
    assert!(net.members.contains(&key(C1, 0)), "{:?}", net.members);
}

/// The main session's ruling on the review's question (doc 11 §3.3): a throttle in the working line does not end the
/// path to the driven device, so the cylinder behind it is the valve's reached device.
#[test]
fn a_throttle_does_not_end_the_path_to_the_driven_device() {
    let mut fx = base();
    dev(&mut fx, V, "Q", 1, VALVE);
    dev(&mut fx, 0x960, "R", 1, THROTTLE);
    dev(&mut fx, C1, "M", 1, CYL);
    line(&mut fx, 0xb00, at(V, 1), at(0x960, 0), json!({}));
    line(&mut fx, 0xb01, at(0x960, 1), at(C1, 0), json!({}));
    let m = fx.build();
    let q = Q::new(&m);
    assert_eq!(reached_device(&q, id(V)), Some(id(C1)));
}

/// `TubePropsOf` matches `(material, od, id)` against workshop-stock `PartKind::Tube` parts when no
/// explicit tube part is assigned on the connection or medium.
#[test]
fn tube_props_matches_workshop_stock_tube_part() {
    const STOCK_TUBE: u128 = 0x890;
    let mut fx = base();
    fx.lib_item(
        "part",
        STOCK_TUBE,
        json!({
            "meta": {}, "kind": "tube", "part_number": "EW-GEN-TUB-PU-6X4",
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
            "sections": {"fluid": {"tube": {"od": 6_000_000, "id": 4_000_000, "material": "pu", "p_rating": "10", "colour": ["BU"]}}}
        }),
    );
    fx.project_set(
        "settings",
        json!({"workshop": {"stock": [{"copy": uid(STOCK_TUBE)}]}}),
    );
    dev(&mut fx, V, "Q", 1, VALVE);
    dev(&mut fx, C1, "M", 1, CYL);
    // Tube specifies (material=pu, od=6mm, id=4mm) with no explicit part.
    line(
        &mut fx,
        0xb80,
        at(V, 1),
        at(C1, 0),
        json!({"tube": {"od": 6_000_000, "id": 4_000_000, "material": "pu"}}),
    );
    let m = fx.build();
    let q = Q::new(&m);
    let props = q.get::<TubePropsOf>(id(0xb80));
    assert_eq!(props.part.as_ref().map(|p| p.value), Some(id(STOCK_TUBE)));
    assert_eq!(
        props.p_rating.as_ref().map(|p| p.value),
        Some(Dec3::from_int(10).unwrap())
    );
    assert!(props.colour.is_some());
}

const SIL_DEF: u128 = 0x830;
const IP_DEF: u128 = 0x831;
const IP_SYM: u128 = 0x832;
const PAGE_2: u128 = 0x11;

/// The physical tubes (`fluid_tubes`, `port_mounted`): a silencer drawn on a valve's exhaust by a line without a tube of its own is screwed into the port, no
/// tube; a silencer drawn behind an interruption-point pair stands at the far end of the tube continued through the
/// pair, which an interruption point does not end as if it were a port.
#[test]
fn a_silencer_behind_an_interruption_point_stays_on_its_tube() {
    let mut fx = base();
    fx.lib_item(
        "fndef",
        SIL_DEF,
        json!({"meta": {}, "category": ["FluidFitting", "Silencer", "Standard"], "contact_kind": "pole",
               "cps": [port(0, "1", "generic")]}),
    );
    fx.lib_item(
        "fndef",
        IP_DEF,
        json!({"meta": {}, "category": ["InterruptionPoint", "Ip", "Fluid"], "contact_kind": "pole",
               "cps": [port(0, "1", "generic")]}),
    );
    fx.symbol(IP_SYM, IP_DEF, json!("origin"), &[(0, 0, 0, 0)]);
    fx.page(PAGE_2, 2, None, "fluid", &[], "fluid 2");
    dev(&mut fx, V, "Q", 1, VALVE);
    dev(&mut fx, C1, "R", 1, SIL_DEF);
    dev(&mut fx, C2, "R", 2, SIL_DEF);
    for (n, page, dir) in [(0xd00, PAGE, "source"), (0xd01, PAGE_2, "target")] {
        fx.push(json!({
            "$k": "function", "id": uid(n), "def": uid(IP_DEF), "kind": {"ip": {"name": "EX", "direction": dir}},
        }));
        fx.rep(n + 0x10, page, IP_SYM, &[n], 0, 0);
    }
    // -R1 on exhaust 3, directly; -R2 behind the pair from exhaust 5.
    line(&mut fx, 0xb10, at(V, 2), at(C1, 0), json!({}));
    line(
        &mut fx,
        0xb11,
        at(V, 4),
        json!({"cp": [uid(0xd00), 0]}),
        json!({}),
    );
    fx.push(
        json!({"$k": "connection", "id": uid(0xb12), "page": uid(PAGE_2), "a": {"cp": [uid(0xd01), 0]},
                   "b": at(C2, 0), "kind": {"fluid": {}}}),
    );
    // A number of one's own on the line the lists do not name the tube by, as an older project may hold it.
    fx.record(0xb11)["number"] = json!({"frozen": "A1"});
    let m = fx.build();
    let q = Q::new(&m);
    let tubes: Vec<(Vec<ew_ids::Id<ew_schema::Connection>>, [EndpointKey; 2])> = q
        .get::<FluidTubes>(())
        .iter()
        .map(|t| (t.constituents.clone(), t.ends))
        .collect();
    assert_eq!(tubes.len(), 1, "{tubes:?}");
    assert_eq!(tubes[0].0, [id(0xb11), id(0xb12)], "{tubes:?}");
    let mut ends = tubes[0].1.to_vec();
    ends.sort();
    let mut expected = vec![key(V, 4), key(C2, 0)];
    expected.sort();
    assert_eq!(
        ends, expected,
        "the tube runs from the exhaust to the silencer behind the pair"
    );
    let printed = [0xb11, 0xb12].map(|l| ew_derive::connection_number(&q, id(l)));
    assert_eq!(printed, [Some("A1".to_owned()), Some("A1".to_owned())]);
    assert_eq!(q.get::<TubeRows>(())[0].tag, "A1", "one tube, one number");
}

/// A tube to a page link with nothing drawn beyond it is a row of the tube list like the tubes beside it, whether the
/// link goes on to one page or to several, behind a port or a tee of either style.
#[test]
fn a_tube_to_a_link_with_nothing_drawn_beyond_it_is_listed() {
    for (style, pages) in [
        (json!("dot"), 1),
        (json!("dot"), 2),
        (json!({"bevel": {}}), 1),
        (json!({"bevel": {}}), 2),
    ] {
        let mut fx = base();
        fx.lib_item(
            "fndef",
            IP_DEF,
            json!({"meta": {}, "category": ["InterruptionPoint", "Ip", "Fluid"], "contact_kind": "pole",
                   "cps": [port(0, "1", "generic")]}),
        );
        fx.symbol(IP_SYM, IP_DEF, json!("origin"), &[(0, 0, 0, 0)]);
        dev(&mut fx, V, "Q", 1, VALVE);
        dev(&mut fx, C1, "M", 1, CYL);
        for n in 0..=pages {
            fx.push(json!({
                "$k": "function", "id": uid(0xd00 + n), "def": uid(IP_DEF),
                "kind": {"ip": {"name": "EX", "direction": if n == 0 { "source" } else { "target" }}},
            }));
            fx.rep(0xd10 + n, PAGE, IP_SYM, &[0xd00 + n], 0, 0);
        }
        let tee = json!({"junction": uid(0xc00)});
        fx.push(json!({
            "$k": "junction", "id": uid(0xc00), "page": uid(PAGE), "at": [0, 0], "style": style,
            "sequence": [uid(0xb10), uid(0xb11), uid(0xb12)],
        }));
        line(&mut fx, 0xb10, at(V, 1), tee.clone(), json!({}));
        line(
            &mut fx,
            0xb11,
            tee.clone(),
            json!({"cp": [uid(0xd00), 0]}),
            json!({}),
        );
        line(&mut fx, 0xb12, tee, at(C1, 0), json!({}));
        let m = fx.build();
        let q = Q::new(&m);
        let mut listed: Vec<_> = q.get::<TubeRows>(()).iter().map(|r| r.id).collect();
        listed.sort();
        assert_eq!(
            listed,
            [id(0xb10), id(0xb11), id(0xb12)],
            "{style}, {pages} pages"
        );
    }
}

/// A tube number that a page prints is a row of the tube list: a silencer's line to its port is no tube, so the counter
/// the numbering gave it prints nowhere; a number of one's own on it makes it a tube, printed and listed.
#[test]
fn a_mounted_fittings_line_prints_no_number_that_no_list_has() {
    let build = |number: Value| {
        let mut fx = base();
        fx.project_set("settings", json!({"fluid": {"line_tags": "page_counter"}}));
        fx.lib_item(
            "fndef",
            SIL_DEF,
            json!({"meta": {}, "category": ["FluidFitting", "Silencer", "Standard"], "contact_kind": "pole",
                   "cps": [port(0, "1", "generic")]}),
        );
        dev(&mut fx, V, "Q", 1, VALVE);
        dev(&mut fx, C1, "R", 1, SIL_DEF);
        line(&mut fx, 0xb10, at(V, 2), at(C1, 0), json!({}));
        fx.record(0xb10)["number"] = number;
        fx.build()
    };
    let shown = |m: &ew_model::Model| {
        let q = Q::new(m);
        let listed: Vec<String> = q.get::<TubeRows>(()).iter().map(|r| r.tag.clone()).collect();
        (ew_derive::connection_number(&q, id(0xb10)), listed)
    };
    assert_eq!(shown(&build(json!({"assigned": {"counter": 7}}))), (None, vec![]));
    assert_eq!(
        shown(&build(json!({"frozen": "S1"}))),
        (Some("S1".to_owned()), vec!["S1".to_owned()])
    );
}

const CAB: u128 = 0x60;
const FLD: u128 = 0x61;
const FLD_A: u128 = 0x62;
const GONE: u128 = 0x63;

/// Doc 11 §2.4 rules 5 and 6: a tube without a typed length takes the estimate of the project's row whose two
/// locations hold its ends, in either order, the row nearest to the ends winning (a row for the end's own location
/// before one for the location above it) and the earlier of two as near; a row naming a location no longer in the
/// project matches nothing. Typed on every one of its lines, the length is the typed sum. The cut length adds the cut
/// allowance at both ends. A tube to a tee on a page of no location has no length.
#[test]
fn a_tube_takes_its_typed_length_else_the_nearest_estimate_of_its_ends_locations() {
    let metres = |m: i64| m * 1_000_000_000;
    let build = |typed: bool| {
        let mut fx = base();
        fx.node(CAB, "location", "CAB", None)
            .node(FLD, "location", "FLD", None)
            .node(FLD_A, "location", "A", Some(FLD));
        let estimate = |a: u128, b: u128, m: i64| json!({"a": uid(a), "b": uid(b), "length": metres(m)});
        fx.project_set(
            "settings",
            json!({"fluid": {"cut_allowance": 15_000_000, "estimates": [
                estimate(FLD, CAB, 4),
                estimate(CAB, GONE, 1),
                estimate(CAB, FLD_A, 2),
                estimate(FLD_A, CAB, 9),
            ]}}),
        );
        dev(&mut fx, V, "Q", 1, VALVE);
        fx.record(V)["structure"] = json!({"location": uid(CAB)});
        dev(&mut fx, C1, "M", 1, CYL);
        fx.record(C1)["structure"] = json!({"location": uid(FLD_A)});
        let mut tube = json!({"tube": {"part": {"copy": uid(TUBE_PART)}}});
        if typed {
            tube["length"] = json!({"manual": 1_500_000_000});
        }
        line(&mut fx, 0xc00, at(V, 1), at(C1, 0), tube);
        fx.push(json!({
            "$k": "junction", "id": uid(TEE), "page": uid(PAGE), "at": [0, 0], "style": "dot",
            "sequence": [uid(0xc01)],
        }));
        line(&mut fx, 0xc01, at(V, 3), json!({"junction": uid(TEE)}), json!({}));
        fx.build()
    };
    let rows = |typed: bool| {
        let m = build(typed);
        let q = Q::new(&m);
        q.get::<TubeRows>(())
            .iter()
            .map(|r| (r.id, r.length, r.cut_length))
            .collect::<Vec<_>>()
    };
    let estimated = rows(false);
    let to_cylinder = estimated
        .iter()
        .find(|r| r.0 == id(0xc00))
        .expect("the tube to -M1");
    assert_eq!(
        (to_cylinder.1, to_cylinder.2),
        (
            TubeLength::Estimate {
                length: Nm(metres(2)),
                row: 2
            },
            Some(Nm(metres(2) + 30_000_000))
        ),
        "the nearest row, the earlier of two"
    );
    let to_tee = estimated
        .iter()
        .find(|r| r.0 == id(0xc01))
        .expect("the tube to the tee");
    assert_eq!((to_tee.1, to_tee.2), (TubeLength::Missing, None));
    let typed = rows(true);
    let to_cylinder = typed.iter().find(|r| r.0 == id(0xc00)).expect("the tube to -M1");
    assert_eq!(
        (to_cylinder.1, to_cylinder.2),
        (TubeLength::Typed(Nm(1_500_000_000)), Some(Nm(1_530_000_000)))
    );
    assert!(
        !TubeLength::Estimate {
            length: Nm(1),
            row: 0
        }
        .exact()
            && TubeLength::Typed(Nm(1)).exact()
    );
}

const CYL_PART: u128 = 0x818;
const BARE_PART: u128 = 0x819;
const SIL_PART: u128 = 0x81a;
const C3: u128 = 0x903;
const C4: u128 = 0x904;

/// Doc 11 §2.4 rule 8: the open ends of the tubes are those at a device's port whose line has no fitting there and
/// whose port names a thread and no push-in size; an end at a push-in port, at a tee or with a fitting is none; an end
/// at a device without a part, at a port whose part names neither, of a tube without an outer diameter, and at a
/// silencer on a tube, whose thread screws into a port itself, is listed with why, not guessed. A fitting fits by its
/// thread, without case, and its tube size; a straight one comes before an elbow, the project's before My parts' before
/// a library's, then by part number in natural order.
#[test]
fn the_open_ends_are_the_threaded_ports_without_a_fitting_and_the_rest_is_listed() {
    let mut fx = base();
    part(
        &mut fx,
        CYL_PART,
        "CYL-OWN",
        json!({"ports": [{"designation": "A", "thread": "G1/8"}, {"designation": "B", "push_in_od": 6_000_000}]}),
    );
    part(&mut fx, BARE_PART, "CYL-BARE", json!({}));
    dev(&mut fx, V, "Q", 1, VALVE);
    for (n, counter, p) in [
        (C1, 1, CYL_PART),
        (C2, 2, BARE_PART),
        (C3, 3, CYL_PART),
        (C4, 4, CYL_PART),
    ] {
        dev(&mut fx, n, "M", counter, CYL);
        fx.record(n)["parts"] = json!([{"part": {"copy": uid(p)}, "qty": "1"}]);
    }
    fx.push(json!({
        "$k": "junction", "id": uid(TEE), "page": uid(PAGE), "at": [0, 0], "style": "dot",
        "sequence": [uid(0xc02), uid(0xc03), uid(0xc04)],
    }));
    let tube = json!({"tube": {"part": {"copy": uid(TUBE_PART)}}});
    let tee = || json!({"junction": uid(TEE)});
    line(&mut fx, 0xc00, at(V, 1), at(C1, 0), tube.clone());
    line(&mut fx, 0xc01, at(V, 3), at(C1, 1), tube.clone());
    line(&mut fx, 0xc02, tee(), at(C2, 0), tube.clone());
    line(&mut fx, 0xc03, tee(), at(C3, 0), json!({}));
    let mut fitted = tube.clone();
    fitted["fitting_b"] = json!({"copy": uid(FITTING_PART)});
    line(&mut fx, 0xc04, tee(), at(C4, 0), fitted);
    fx.lib_item(
        "fndef",
        SIL_DEF,
        json!({"meta": {}, "category": ["FluidFitting", "Silencer", "Standard"], "contact_kind": "pole",
            "cps": [port(0, "1", "generic")]}),
    );
    part(
        &mut fx,
        SIL_PART,
        "SIL-OWN",
        json!({"ports": [{"designation": "1", "thread": "G1/8"}]}),
    );
    dev(&mut fx, SILENCER, "X", 5, SIL_DEF);
    fx.record(SILENCER)["parts"] = json!([{"part": {"copy": uid(SIL_PART)}, "qty": "1"}]);
    line(&mut fx, 0xc05, at(V, 2), at(SILENCER, 0), tube.clone());
    let m = fx.build();
    let q = Q::new(&m);
    let label = |n: u128, idx: u16| cp_label(&q, CpRef::new(id(n + 0x100), idx));
    let (open, listed) = tube_ends(&q, &[]);
    let open: Vec<_> = open
        .iter()
        .map(|e| {
            (
                (e.line, e.at_a),
                e.port.clone(),
                (e.thread.as_str(), e.external),
                e.od,
            )
        })
        .collect();
    // The silencer on a tube has an external thread, which takes a fitting with an internal one (§2.8 rule 21).
    assert_eq!(
        open,
        [
            ((id(0xc00), false), label(C1, 0), ("G1/8", false), Nm(6_000_000)),
            (
                (id(0xc05), false),
                label(SILENCER, 0),
                ("G1/8", true),
                Nm(6_000_000)
            ),
        ]
    );
    let mut listed: Vec<_> = listed.into_iter().map(|l| (l.port, l.why)).collect();
    listed.sort();
    let mut want = vec![
        (label(V, 1), NotProposed::NoPart),
        (label(V, 3), NotProposed::NoPart),
        (label(C2, 0), NotProposed::NoThread),
        (label(C3, 0), NotProposed::NoTubeSize),
        (label(V, 2), NotProposed::NoPart),
    ];
    want.sort();
    assert_eq!(listed, want);
    assert_eq!(tube_ends(&q, &[id(0xc02)]).0, [], "the tubes asked for alone");
    assert_eq!(tube_ends(&q, &[id(0xc02)]).1.len(), 1);
    // The lists say where no fitting is needed: only a port whose data names a push-in size takes its tube itself.
    let rows = q.get::<TubeRows>(());
    let push_in = |c: u128| {
        let r = rows.iter().find(|r| r.id == id(c)).expect("the tube");
        (r.from.what.push_in().is_some(), r.to.what.push_in().is_some())
    };
    assert_eq!(
        [push_in(0xc00), push_in(0xc01), push_in(0xc02), push_in(0xc03)],
        [(false, false), (false, true), (false, false), (false, false)],
        "a threaded port, a push-in port, a tee at a port without data, a tee at a threaded port"
    );

    let data = |thread: &str, od: i64, form: Option<&str>| -> FittingData {
        let mut v = json!({"port_thread": thread, "tube_od": od});
        if let Some(f) = form {
            v["form"] = json!(f);
        }
        serde_json::from_value(v).expect("fitting data")
    };
    assert!(fits(&data("g1/8", 6_000_000, None), "G1/8", false, Nm(6_000_000)));
    assert!(!fits(
        &data("G1/8", 8_000_000, None),
        "G1/8",
        false,
        Nm(6_000_000)
    ));
    assert!(!fits(&data("M5", 6_000_000, None), "G1/8", false, Nm(6_000_000)));
    // The thread's side is the counterpart of the port's; one for several tubes, or with a stem, is for no such end.
    let mut inner = data("G1/8", 6_000_000, None);
    inner.connection = Some(FittingSide::InternalThread);
    assert!(fits(&inner, "G1/8", true, Nm(6_000_000)) && !fits(&inner, "G1/8", false, Nm(6_000_000)));
    assert!(!fits(&data("G1/8", 6_000_000, None), "G1/8", true, Nm(6_000_000)));
    let mut tee = data("G1/8", 6_000_000, None);
    tee.further_tubes = vec![Nm(8_000_000), Nm(6_000_000)];
    assert!(!fits(&tee, "G1/8", false, Nm(6_000_000)));
    let sizes = |of: [i64; 3]| of.map(|n| Nm(n * 1_000_000));
    assert!(
        !fits_tee(&tee, &sizes([6, 6, 8])),
        "its thread would stay open at a tee"
    );
    tee.port_thread = None;
    assert!(fits_tee(&tee, &sizes([6, 6, 8])));
    assert!(!fits_tee(&tee, &sizes([6, 6, 6])) && !fits_tee(&tee, &sizes([6, 6, 8])[..2]));

    // One match says what goes on which port, for the proposal and both checks (doc 11 §2.8 rules 21, 22 and 24).
    let port = |v: Value| PortEnd::read(Some(&serde_json::from_value(v).expect("a port")), false);
    let kind =
        |f: &FittingData, p: Value| ew_derive::fitting_misfit(f, &port(p)).map(|m| m == JointMisfit::Kind);
    let internal = || json!({"designation": "1", "thread": "G1/8"});
    let external = || json!({"designation": "1", "connection": "external_thread", "thread": "g1/8"});
    let push_in = |mm: i64| json!({"designation": "1", "push_in_od": mm * 1_000_000});
    let stem = || json!({"designation": "1", "connection": "stem", "push_in_od": 6_000_000});
    let barb = || json!({"designation": "1", "barb_id": 6_000_000});
    let outer = data("G1/8", 6_000_000, None);
    let [ok, wrong_kind, wrong_size] = [None, Some(true), Some(false)];
    for (fitting, want) in [
        (&outer, [ok, wrong_kind, wrong_kind, wrong_kind, wrong_kind]),
        (&inner, [wrong_kind, ok, wrong_kind, wrong_kind, wrong_kind]),
        // A union or a T without a thread holds a stem.
        (&tee, [wrong_kind, wrong_kind, wrong_kind, ok, wrong_kind]),
    ] {
        let at = [internal(), external(), push_in(6), stem(), barb()];
        assert_eq!(at.map(|p| kind(fitting, p)), want, "{fitting:?}");
    }
    let mut plugged = data("G1/8", 6_000_000, None);
    (plugged.port_thread, plugged.connection) = (None, Some(FittingSide::Stem));
    assert_eq!(kind(&plugged, push_in(8)), ok, "a stem without a diameter");
    plugged.stem_od = Some(Nm(6_000_000));
    assert_eq!(kind(&plugged, push_in(6)), ok);
    assert_eq!(kind(&plugged, push_in(8)), wrong_size);
    assert_eq!(kind(&plugged, internal()), wrong_kind);
    assert_eq!(kind(&data("M5", 6_000_000, None), internal()), wrong_size);

    let straight = data("G1/8", 6_000_000, Some("straight"));
    let unsaid = data("G1/8", 6_000_000, None);
    let elbow = data("G1/8", 6_000_000, Some("elbow"));
    let mut offers = [
        ("ELBOW-1", fitting_order(&elbow, FittingFrom::Project, "ELBOW-1")),
        ("LIB-1", fitting_order(&straight, FittingFrom::Library, "LIB-1")),
        ("MINE-1", fitting_order(&unsaid, FittingFrom::Mine, "MINE-1")),
        ("FIT-10", fitting_order(&straight, FittingFrom::Project, "FIT-10")),
        ("FIT-9", fitting_order(&unsaid, FittingFrom::Project, "FIT-9")),
    ];
    offers.sort_by(|a, b| a.1.cmp(&b.1));
    let order: Vec<&str> = offers.iter().map(|o| o.0).collect();
    assert_eq!(order, ["FIT-9", "FIT-10", "MINE-1", "LIB-1", "ELBOW-1"]);
}

const T1: u128 = 0xa10;
const T2: u128 = 0xa11;
const POINT: u128 = 0x920;

/// A tee of the tubes `sequence` with its part.
fn tee(fx: &mut Fx, n: u128, sequence: [u128; 3]) {
    fx.push(json!({
        "$k": "junction", "id": uid(n), "page": uid(PAGE), "at": [0, 0], "style": "dot",
        "sequence": sequence.map(uid), "fitting": {"copy": uid(TEE_PART)},
    }));
}

/// An interruption point into tee `T1`, whose two other tubes run to the tees `T2` and
/// `TEE`; `T2`'s to the valve -Q1 and the cylinder -M1, `TEE`'s to -M1 and -M2: seven tubes of 1 to 7 m.
fn between_tees() -> Fx {
    let mut fx = base();
    dev(&mut fx, V, "Q", 1, VALVE);
    dev(&mut fx, C1, "M", 1, CYL);
    dev(&mut fx, C2, "M", 2, CYL);
    fx.push(json!({
        "$k": "function", "id": uid(POINT + 0x100), "def": uid(ONE),
        "kind": {"ip": {"name": "AIR", "direction": "target"}},
    }));
    fx.symbol(IP_SYM, ONE, json!("origin"), &[(0, 0, 0, 0)]);
    fx.rep(POINT + 0x110, PAGE, IP_SYM, &[POINT + 0x100], 0, 0);
    let j = |n: u128| json!({"junction": uid(n)});
    let tubes = [
        (at(POINT, 0), j(T1)),
        (j(T1), j(T2)),
        (j(T1), j(TEE)),
        (at(V, 1), j(T2)),
        (j(T2), at(C1, 0)),
        (j(TEE), at(C1, 1)),
        (j(TEE), at(C2, 0)),
    ];
    for (i, (a, b)) in (1u32..).zip(tubes) {
        let nm = i64::from(i) * 1_000_000_000;
        let kind = json!({"tube": {"part": {"copy": uid(TUBE_PART)}}, "length": {"manual": nm}});
        line(&mut fx, 0xb10 + u128::from(i), a, b, kind);
    }
    tee(&mut fx, T1, [0xb11, 0xb12, 0xb13]);
    tee(&mut fx, T2, [0xb12, 0xb14, 0xb15]);
    tee(&mut fx, TEE, [0xb13, 0xb16, 0xb17]);
    fx
}

/// The row of part `part` in the parts summary by `mode`.
fn summed(q: &Q, mode: BomMode, part: u128) -> BomRow {
    let rows = q.get::<BomRows>(mode);
    (rows.iter().find(|r| r.key.part == id(part)).cloned()).expect("its row")
}

/// Doc 11 §8.4 rule 24: a tube from tee to tee, one from an interruption point to a tee and a tee with such tubes alone
/// are in the parts summary as every other: all seven tubes by their length and three tees, on the page they are drawn
/// on; and a tube between two tees without a length is a piece without one.
#[test]
fn every_tube_and_every_tee_is_in_the_parts_summary_once() {
    let mut fx = between_tees();
    let m = fx.build();
    let q = Q::new(&m);
    let whole = |n: i64| Dec3::from_int(n).expect("a number");
    let tubes = summed(&q, BomMode::Component, TUBE_PART);
    assert_eq!((tubes.qty, tubes.length_missing), (whole(28), 0));
    let tees = summed(&q, BomMode::Component, TEE_PART);
    assert_eq!(tees.qty, whole(3));
    let page = PageRef::Drawn(id(PAGE));
    assert_eq!((&tubes.pages[..], &tees.pages[..]), (&[page][..], &[page][..]));

    assert_eq!(tees.counted, [CountedFrom::Tees { n: 3 }]);

    // And a fitting set where that tube meets its first tee.
    fx.record(0xb12)["kind"]["fluid"]["length"] = json!("missing");
    fx.record(0xb12)["kind"]["fluid"]["fitting_a"] = json!({"copy": uid(FITTING_PART)});
    let m = fx.build();
    let q = Q::new(&m);
    let tubes = summed(&q, BomMode::Component, TUBE_PART);
    assert_eq!((tubes.qty, tubes.length_missing), (whole(26), 1));
    let fitting = summed(&q, BomMode::Component, FITTING_PART);
    assert_eq!(
        (fitting.qty, &fitting.counted[..]),
        (whole(1), &[CountedFrom::TubeEnds { n: 1 }][..])
    );
}

/// Doc 11 §8.4 rule 24: the tubes, the fittings and the tees at a cylinder that is not fitted and at a valve an order
/// code covers are cut and set all the same: only the part of the valve goes.
#[test]
fn a_device_not_fitted_or_covered_by_an_order_code_keeps_its_tubes_in_the_summary() {
    let mut fx = between_tees();
    fx.record(V)["parts"] = json!([{"part": {"copy": uid(REG_PART)}, "qty": "1"}]);
    fx.record(V)["assembly"] = json!({"configs": [{"order_code": "SET-1", "part": {"copy": uid(EJECTOR_PART)}, "covers": [uid(V)]}]});
    for (line, end) in [(0xb14, "fitting_a"), (0xb17, "fitting_b")] {
        fx.record(line)["kind"]["fluid"][end] = json!({"copy": uid(FITTING_PART)});
    }
    fx.record(C2)["state"] = json!("not_fitted");
    let m = fx.build();
    let q = Q::new(&m);
    let whole = |n: i64| Dec3::from_int(n).expect("a number");
    for mode in [BomMode::Component, BomMode::Assembly] {
        let of = |part| summed(&q, mode, part).qty;
        assert_eq!(
            (of(TUBE_PART), of(FITTING_PART), of(TEE_PART)),
            (whole(28), whole(2), whole(3)),
            "{mode:?}"
        );
    }
    let covered = q.get::<BomRows>(BomMode::Assembly);
    assert!(covered.iter().all(|r| r.key.part != id(REG_PART)), "{covered:?}");
}

/// A stale port closure left in `cp_overrides` on a port that carries a fluid line is not closed (`closed_ports`) and
/// contributes no closure line to the BOM.
#[test]
fn stale_closure_on_lined_port_is_not_counted_in_bom() {
    let mut fx = base();
    dev(&mut fx, V, "Q", 1, VALVE);
    dev(&mut fx, C1, "M", 1, CYL);
    fx.record(V + 0x100)["cp_overrides"] =
        json!([{"idx": 3, "closure": {"kind": "plug", "part": {"copy": uid(PLUG_PART)}}}]);
    line(&mut fx, 0xb90, at(V, 3), at(C1, 0), json!({}));
    let m = fx.build();
    let q = Q::new(&m);
    assert!(
        fluid_lines(&q, V)
            .iter()
            .all(|(_, src, _)| *src != LineSource::Closure),
        "a lined port is open, so its stale closure must not enter the BOM"
    );
}

/// `medium_words` carries the medium's multi-language name so Properties and menus render it in the reader's language
/// instead of locking it to the project's print language.
#[test]
fn medium_words_renders_in_the_reader_language() {
    let mut fx = base();
    fx.push(json!({
        "$k": "medium", "id": uid(0x829), "code": "AIR",
        "name": {"en-GB": "Compressed air", "nl-NL": "Perslucht"},
        "discipline": "pneumatic", "p_nom": "6",
    }));
    fx.push(json!({
        "$k": "medium", "id": uid(0x82a), "code": "EXH",
        "name": {"en-GB": "Exhaust air", "nl-NL": "Afvoerlucht"},
        "discipline": "pneumatic", "p_nom": "0",
    }));
    let m = fx.build();
    let q = Q::new(&m);
    let media = q.table::<ew_schema::Medium>();
    let nl: ew_mltext::LangTag = "nl-NL".parse().expect("nl-NL");
    let en: ew_mltext::LangTag = "en-GB".parse().expect("en-GB");
    let air = ew_derive::text::in_languages(&ew_derive::medium_words(&q, media.get(id(0x829)).expect("air")));
    assert_eq!(ew_derive::text_in(&air, Some(&en)), "Compressed air, 6 bar");
    assert_eq!(ew_derive::text_in(&air, Some(&nl)), "Perslucht, 6 bar");
    let exh = ew_derive::text::in_languages(&ew_derive::medium_words(&q, media.get(id(0x82a)).expect("exh")));
    assert_eq!(ew_derive::text_in(&exh, Some(&en)), "Exhaust air");
    assert_eq!(ew_derive::text_in(&exh, Some(&nl)), "Afvoerlucht");
}
