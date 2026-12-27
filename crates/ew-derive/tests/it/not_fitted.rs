// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Does a device set Not fitted still count (doc 03)? One table: what each kind of device takes with it from what is
//! bought, cut, drilled, labelled and mounted, and its rows of the rework list in both directions. The project is the
//! cabinet of `rework_cabinet` with a second strip that shares an end bracket with the first, a cable with a gland, a
//! valve terminal by order code and a cylinder with a sensor, all of parts a person made.

use std::collections::BTreeMap;

use crate::common;
use crate::rework_cabinet::{
    DOOR, ENCLOSURE, F1, FN, HOME, LAMP, P_BREAKER, P_LAMP, P_TERMINAL, PLATE, RAIL, RAIL_2, SPACE, STRIP, T,
    cabinet, face, place, pose, rail, tag, take_out,
};

use common::{Fx, LIBRARY, id, uid};
use ew_derive::layout::{
    CableGlands, LegendItem, Owner, SurfaceFeatures, Unplaced, layout_legend, on_parents, rail_assembly,
    surface_glands, surface_items, unlocated, unlocated_drawn,
};
use ew_derive::{
    AirRows, BomMode, BomRows, CutFor, LabelRows, LabelSet, LabelTarget, Q, ReworkSubject, rework,
};
use ew_ids::Id;
use ew_schema::{Device, OrderUnit};
use serde_json::{Value, json};

const MM: i64 = 1_000_000;

const FIELD: u128 = 0xb00;
const PAGE: u128 = 0xb01;
const SYM: u128 = 0xb02;
const FN_LEVELS: u128 = 0xb03;
const FN_CYLINDER: u128 = 0xb04;
const WALL: u128 = 0xb05;
const GLAND_HOLE: u128 = 0xb06;
const P_BRACKET: u128 = 0xb10;
const P_BRIDGE: u128 = 0xb11;
const P_CABLE: u128 = 0xb12;
const P_GLAND: u128 = 0xb13;
const P_SET: u128 = 0xb14;
const P_NODE: u128 = 0xb15;
const P_MODULE: u128 = 0xb16;
const P_VALVE: u128 = 0xb17;
const P_CYLINDER: u128 = 0xb18;
const P_SENSOR: u128 = 0xb19;
const LAMP_2: u128 = 0xb20; // as the first lamp
const LAMP_3: u128 = 0xb21; // without a part and a place
const LAMP_4: u128 = 0xb22; // drawn, without a part, a place and a location
const NEXT: u128 = 0xb23; // the strip after the first, and its terminals
const NEXT_1: u128 = 0xb24;
const NEXT_2: u128 = 0xb25;
const CABLE: u128 = 0xb26;
const MOTOR: u128 = 0xb28;
const TERMINAL: u128 = 0xb29;
const MODULE: u128 = 0xb2a;
const VALVE: u128 = 0xb2b;
const CYLINDER: u128 = 0xb2c;
const SENSOR: u128 = 0xb2d;
const LAST: u128 = 0xb2e; // a strip by itself, and its only terminal
const LAST_1: u128 = 0xb2f;
const P_LAST: u128 = 0xb1a;
const P_END_PLATE: u128 = 0xb1b;
const P_CLAMP: u128 = 0xb1c;

fn project() -> Fx {
    let mut fx = Fx::new();
    cabinet(&mut fx);
    let part = |fx: &mut Fx, n: u128, number: &str, kind: &str, rest: Value| {
        let mut item = json!({"meta": {}, "kind": kind, "part_number": number,
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"}});
        for (k, v) in rest.as_object().expect("an object") {
            item[k] = v.clone();
        }
        fx.lib_item("part", n, item);
    };
    let mech = |w: i64, kind: &str| json!({"width": w * MM, "height": 50 * MM, "mount_kind": kind});
    part(
        &mut fx,
        P_BRACKET,
        "BRK-6",
        "end_bracket",
        json!({"mech": mech(6, "ts35x7_5")}),
    );
    part(&mut fx, P_BRIDGE, "BRG-2", "accessory", json!({}));
    let cable = json!({"unit": "m", "sections": {"cable": {"outer_diameter": 8 * MM}}});
    part(&mut fx, P_CABLE, "CBL-8", "cable", cable);
    let gland = json!({"sections": {"gland": {"thread": "m20", "clamp_min": 6 * MM, "clamp_max": 12 * MM}}});
    part(&mut fx, P_GLAND, "GLD-20", "gland", gland);
    part(&mut fx, P_SET, "SET-1", "configured", json!({}));
    let mut node = mech(80, "screw");
    node["holes"] = json!([{"x": 10 * MM, "y": 10 * MM, "hole": {"fixing": "m4"}}]);
    part(&mut fx, P_NODE, "NOD-1", "device", json!({"mech": node}));
    let (module, valve) = (mech(20, "on_parent"), mech(10, "on_parent"));
    part(&mut fx, P_MODULE, "MOD-1", "device", json!({"mech": module}));
    part(&mut fx, P_VALVE, "VLV-1", "device", json!({"mech": valve}));
    let cylinder = json!({"piston": 32 * MM, "rod": 12 * MM, "stroke": 100 * MM, "acting": "double"});
    let cylinder = json!({"sections": {"fluid": {"cylinder": cylinder}}});
    part(&mut fx, P_CYLINDER, "CYL-32", "device", cylinder);
    part(&mut fx, P_SENSOR, "SNS-1", "device", json!({}));

    fx.node(FIELD, "location", "FLD", None);
    fx.page(PAGE, 1, None, "multi_line", &[], "Field");
    fx.symbol(SYM, FN, json!("origin"), &[(0, 1, 0, 0), (1, 2, 0, 4 * MM)]);
    let levels: Vec<Value> = [(1, 1), (2, 1), (3, 2), (4, 2)]
        .iter()
        .map(|(idx, level)| json!({"idx": idx, "designation": idx.to_string(), "level": level}))
        .collect();
    let ports: Vec<Value> = [(1, "A"), (2, "B")]
        .iter()
        .map(|(idx, name)| {
            json!({"idx": idx, "designation": name, "discipline": "pneumatic", "port_role": "consumer"})
        })
        .collect();
    for (n, category, cps) in [
        (FN_LEVELS, ["Terminal", "Terminal", "TwoLevel"], levels),
        (FN_CYLINDER, ["CylinderFluid", "Fluid", "Test"], ports),
    ] {
        let item = json!({"meta": {}, "category": category, "contact_kind": "pole", "cps": cps});
        fx.lib_item("fndef", n, item);
    }

    let device = |fx: &mut Fx, n: u128, name: (&str, u32), at: Option<u128>, part: Option<u128>| {
        fx.device(n, name.0, Some(name.1))
            .with("tag", tag(name.0, name.1));
        if let Some(at) = at {
            fx.with("structure", json!({"location": uid(at)}));
        }
        if let Some(p) = part {
            fx.with("parts", json!([{"part": {"copy": uid(p)}, "qty": "1"}]));
        }
        fx.function(n + 0x1000, Some(n), FN, true);
    };
    let (home, field) = (Some(HOME), Some(FIELD));
    fx.record(LAMP)["function_text"] = json!("Running");
    device(&mut fx, LAMP_2, ("H", 2), home, Some(P_LAMP));
    place(&mut fx, LAMP_2, face(DOOR), pose(300 * MM, 500 * MM, 0));
    device(&mut fx, LAMP_3, ("H", 3), home, None);
    device(&mut fx, LAMP_4, ("H", 4), None, None);
    fx.rep(LAMP_4 + 0x2000, PAGE, SYM, &[LAMP_4 + 0x1000], 0, 0);

    // The first strip from 100 to 120 mm with a bridge and a last terminal of two levels, and 6 mm on the next one: three
    // brackets close the two, the one between them the next strip's.
    let bracket = |seq: u32| json!({"accessories": [{"part": {"copy": uid(P_BRACKET)}, "after_seq": seq, "kind": "end_clamp"}]});
    fx.record(STRIP)["strip"] = bracket(40);
    fx.record(T + 4 + 0x1000)["def"] = json!(uid(FN_LEVELS));
    fx.push(
        json!({"$k": "connection", "id": uid(0xb30), "kind": {"bridge": {"kind": "plug_in", "group": 1, "shaft": 1}},
        "a": {"cp": [uid(T + 2 + 0x1000), 1]}, "b": {"cp": [uid(T + 3 + 0x1000), 1]},
        "overrides": {"wire_part": {"copy": uid(P_BRIDGE)}}}),
    );
    fx.device(NEXT, "X", Some(2))
        .with("tag", tag("X", 2))
        .with("structure", json!({"location": uid(HOME)}))
        .with("strip", bracket(20));
    place(&mut fx, NEXT, rail(RAIL_2), pose(126 * MM, 0, 0));
    for (n, seq) in [(NEXT_1, 1), (NEXT_2, 2)] {
        let aspect = json!({"strip": uid(NEXT), "seq": seq * 10, "designation": seq.to_string()});
        fx.device(n, "X", None)
            .with("terminal", aspect)
            .with("parts", json!([{"part": {"copy": uid(P_TERMINAL)}, "qty": "1"}]));
        fx.function(n + 0x1000, Some(n), FN, true);
    }

    // A strip away from both, whose terminal's part names an end plate and an end bracket.
    let mut brings = Vec::new();
    for (n, number, kind, w, per, is) in [
        (P_END_PLATE, "EPL-1", "accessory", 2, "strip", "end_plate"),
        (P_CLAMP, "CLP-1", "end_bracket", 8, "rail_group", "end_clamp"),
    ] {
        part(&mut fx, n, number, kind, json!({"mech": mech(w, "ts35x7_5")}));
        let item = ew_ids::Uuid::from_u128(n + 0x1_0000);
        let copy = ew_ids::v5::lib_copy_id::<ew_schema::Part>(ew_ids::Uuid::from_u128(LIBRARY), item);
        fx.lib.last_mut().expect("the part")["id"] = json!(copy.to_string());
        let part = json!({"library": uid(LIBRARY), "item": item.to_string(), "version_req": "^1"});
        brings.push(json!({"part": part, "qty": "1", "per": per, "kind": is}));
    }
    let terminal = json!({"mech": mech(5, "ts35x7_5"), "accessories": brings});
    part(&mut fx, P_LAST, "TRM-6", "terminal", terminal);
    fx.device(LAST, "X", Some(3))
        .with("tag", tag("X", 3))
        .with("structure", json!({"location": uid(HOME)}))
        .with("strip", json!({}));
    place(&mut fx, LAST, rail(RAIL_2), pose(300 * MM, 0, 0));
    fx.device(LAST_1, "X", None)
        .with(
            "terminal",
            json!({"strip": uid(LAST), "seq": 10, "designation": "1"}),
        )
        .with("parts", json!([{"part": {"copy": uid(P_LAST)}, "qty": "1"}]));
    fx.function(LAST_1 + 0x1000, Some(LAST_1), FN, true);

    // A cable of 5 m from a breaker to a motor in the field, its gland in the bottom.
    fx.push(
        json!({"$k": "mounting_surface", "id": uid(WALL), "enclosure": uid(ENCLOSURE), "kind": "bottom",
        "frame": pose(0, 0, 0), "usable": [[0, 0], [600 * MM, 0], [600 * MM, 200 * MM], [0, 200 * MM]]}),
    );
    device(&mut fx, MOTOR, ("M", 9), field, Some(P_BREAKER));
    fx.device(CABLE, "W", Some(1))
        .with("tag", tag("W", 1))
        .with("cable", json!({"length": {"manual": 5_000 * MM}}))
        .with("gland", json!({"copy": uid(P_GLAND)}))
        .with("parts", json!([{"part": {"copy": uid(P_CABLE)}, "qty": "1"}]));
    fx.push(json!({"$k": "conductor", "id": uid(0xb31), "cable": uid(CABLE), "core": "BN"}));
    fx.push(
        json!({"$k": "connection", "id": uid(0xb32), "page": uid(PAGE), "kind": {"core": uid(0xb31)},
        "a": {"cp": [uid(F1 + 0x1000), 2]}, "b": {"cp": [uid(MOTOR + 0x1000), 1]}}),
    );
    fx.push(
        json!({"$k": "surface_feature", "id": uid(GLAND_HOLE), "surface": uid(WALL), "at": [50 * MM, 50 * MM],
        "hole": {"gland": "m20"}, "cable": uid(CABLE), "for_cable": true}),
    );

    // A valve terminal bought by one order code: its head on the plate, a module on it and a valve on that.
    device(&mut fx, TERMINAL, ("K", 1), home, Some(P_NODE));
    device(&mut fx, MODULE, ("K", 2), home, Some(P_MODULE));
    device(&mut fx, VALVE, ("Q", 1), home, Some(P_VALVE));
    fx.record(TERMINAL)["assembly"] = json!({"configs": [{"order_code": "SET-1", "part": {"copy": uid(P_SET)},
        "covers": [uid(TERMINAL), uid(MODULE), uid(VALVE)]}]});
    fx.record(MODULE)["parent"] = json!(uid(TERMINAL));
    fx.record(VALVE)["parent"] = json!(uid(MODULE));
    place(&mut fx, TERMINAL, face(PLATE), pose(200 * MM, 50 * MM, 0));

    device(&mut fx, CYLINDER, ("M", 1), field, Some(P_CYLINDER));
    fx.record(CYLINDER + 0x1000)["def"] = json!(uid(FN_CYLINDER));
    device(&mut fx, SENSOR, ("B", 1), field, Some(P_SENSOR));
    fx.push(
        json!({"$k": "device_link", "id": uid(0xb33), "from": uid(SENSOR), "to": uid(CYLINDER), "kind": "senses",
        "at": "retracted"}),
    );
    fx
}

/// What every list holds, one entry per thing: a part as often as it is bought, everything else by its device.
fn lists(q: &Q) -> BTreeMap<&'static str, Vec<String>> {
    let tag = |d: Id<Device>| ew_derive::short_tag(q, d).trim_start_matches('-').to_owned();
    let mut out: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    let mut add = |list, what: String| out.entry(list).or_default().push(what);
    for r in q.get::<BomRows>(BomMode::Assembly).iter() {
        if r.unit == OrderUnit::Metre {
            add("parts", format!("{} {} m", r.part_number, r.qty));
        } else {
            (0..r.qty.0 / 1_000).for_each(|_| add("parts", r.part_number.clone()));
        }
    }
    for l in q.get::<LabelRows>(()).iter() {
        match (l.set, &l.target) {
            (LabelSet::Plates, LabelTarget::Device(d)) => add("labels", format!("plate {}", tag(*d))),
            (_, LabelTarget::Device(d)) => add("labels", tag(*d)),
            (_, LabelTarget::TerminalLevel(d, level)) => add("labels", format!("{} level {level}", tag(*d))),
            _ => {}
        }
    }
    let placements = q.table::<ew_schema::Placement>();
    let by_hand = q.table::<ew_schema::SurfaceFeature>();
    for s in [PLATE, DOOR, WALL] {
        for o in q.get::<SurfaceFeatures>(id(s)).iter().flat_map(|f| &f.owners) {
            let of = match o {
                Owner::Placement { p, .. } => placements.get(*p).map(|x| x.device),
                Owner::ByHand { feature } => by_hand.get(*feature).and_then(|x| x.cable),
                Owner::Carrier { .. } => None,
            };
            of.into_iter().for_each(|d| add("holes", tag(d)));
        }
        for i in surface_items(q, id(s)) {
            add("mounted", tag(i.device));
        }
        for g in surface_glands(q, id(s)) {
            add("mounted", format!("gland {}", tag(g.cable)));
        }
        for r in layout_legend(q, id(s)) {
            if let (LegendItem::Placement(_) | LegendItem::Gland(_), Some(d)) = (r.item, r.device) {
                add("legend", tag(d));
            }
        }
    }
    for r in [RAIL, RAIL_2] {
        for i in rail_assembly(q, id(r)).expect("a rail").items {
            add("mounted", tag(i.device));
        }
    }
    for (d, ..) in on_parents(q, id(SPACE)) {
        add("mounted", tag(d));
    }
    for s in [STRIP, NEXT, LAST] {
        if let Some(block) = ew_derive::assembly_rows(q, id(s)) {
            add("blocks", tag(id(s)));
            (0..block.brackets).for_each(|_| add("blocks", format!("bracket {}", tag(id(s)))));
        }
    }
    for g in q.get::<CableGlands>(id(SPACE)).iter() {
        add("glands", tag(g.cable));
    }
    for r in ew_derive::cut_rows(q).into_iter().flat_map(|(_, rows)| rows) {
        if let CutFor::Cable(d) = r.what_for {
            add("cut", tag(d));
        }
    }
    for u in q.get::<Unplaced>(id(SPACE)).iter() {
        add("waits", tag(u.device));
    }
    for d in unlocated(q) {
        add("waits", tag(d));
    }
    for (d, _) in unlocated_drawn(q) {
        add("location", tag(d));
    }
    for d in q.devices().ids().filter(|d| ew_derive::lacks_part(q, *d)) {
        add("no part", tag(d));
    }
    for d in q.get::<AirRows>(()).actuators.keys() {
        add("air", tag(*d));
    }
    out
}

/// What the lists of `now` have less than those of `was`, each thing with its list; what they have more after a plus.
fn lost(was: &Q, now: &Q) -> Vec<String> {
    let (was, mut now) = (lists(was), lists(now));
    let mut out = Vec::new();
    for (list, things) in was {
        let left = now.entry(list).or_default();
        for t in things {
            match left.iter().position(|l| *l == t) {
                Some(i) => drop(left.remove(i)),
                None => out.push(format!("{list}: {t}")),
            }
        }
    }
    for (list, more) in now {
        out.extend(more.into_iter().map(|t| format!("{list}: + {t}")));
    }
    out.sort();
    out
}

/// The rework list from `was` to `now`: each row's action and what it is about.
fn rows(was: &Q, now: &Q) -> Vec<String> {
    let mut out: Vec<String> = (rework(was, now).iter())
        .map(|i| {
            let d = match &i.subject {
                ReworkSubject::Device(d) => Some(*d),
                ReworkSubject::Label(_, t) => t.device(),
                _ => None,
            };
            let of = d.map_or_else(|| "?".to_owned(), |d| ew_derive::short_tag(now, d));
            format!("{:?} {}", i.action, of.trim_start_matches('-'))
        })
        .collect();
    out.sort();
    out
}

/// What the table expects, in the order of [`lost`] and [`rows`].
fn sorted(list: &str) -> Vec<String> {
    let mut out: Vec<String> = (list.split(", ").filter(|s| !s.is_empty()))
        .map(str::to_owned)
        .collect();
    out.sort();
    out
}

struct Case {
    /// The case in words, which a failure names.
    case: &'static str,
    device: u128,
    state: &'static str,
    /// What the lists lose, each thing with its list.
    lost: &'static str,
    /// The rework list where the release had the device fitted.
    comes_out: &'static str,
    /// The rework list where the release had it in this state and it is fitted now.
    goes_in: &'static str,
}

const NOT_FITTED: &str = "not_fitted";

const CASES: &[Case] = &[
    Case {
        case: "a door lamp of a person's own part with a cut-out, beside one of the same part",
        device: LAMP,
        state: NOT_FITTED,
        lost: "parts: LMP-22, labels: H1, labels: plate H1, holes: H1, mounted: H1, legend: H1",
        comes_out: "RemoveDevice H1, CloseHole H1",
        goes_in: "MakeHoles H1, MountDevice H1",
    },
    Case {
        case: "a lamp without a part or a place",
        device: LAMP_3,
        state: NOT_FITTED,
        lost: "waits: H3, no part: H3",
        comes_out: "RemoveDevice H3",
        goes_in: "MountDevice H3",
    },
    Case {
        case: "a drawn lamp without a location",
        device: LAMP_4,
        state: NOT_FITTED,
        lost: "waits: H4, location: H4, no part: H4",
        comes_out: "RemoveDevice H4",
        goes_in: "MountDevice H4",
    },
    Case {
        case: "a strip takes its terminals, its bridge and its own bracket",
        device: STRIP,
        state: NOT_FITTED,
        lost: "parts: TRM-5, parts: TRM-5, parts: TRM-5, parts: TRM-5, parts: BRG-2, parts: BRK-6, \
               labels: X1, labels: X1:1, labels: X1:2, labels: X1:3, labels: X1:4 level 1, labels: X1:4 level 2, \
               mounted: X1, blocks: X1, blocks: bracket X1, legend: X1",
        comes_out: "RemoveDevice X1",
        goes_in: "MountDevice X1",
    },
    Case {
        case: "a strip whose neighbour shares its bracket: the neighbour gets one of its own",
        device: NEXT,
        state: NOT_FITTED,
        lost: "parts: TRM-5, parts: TRM-5, parts: BRK-6, labels: X2, labels: X2:1, labels: X2:2, mounted: X2, \
               blocks: X2, blocks: bracket X2, blocks: bracket X2, blocks: + bracket X1, legend: X2",
        comes_out: "RemoveDevice X2, ChangeParts X1",
        goes_in: "MountDevice X2, ChangeParts X1",
    },
    Case {
        case: "one bridged terminal: the bridge and the strip stay",
        device: T + 2,
        state: NOT_FITTED,
        lost: "parts: TRM-5, labels: X1:2",
        comes_out: "RemoveTerminal X1:2",
        goes_in: "AddTerminal X1:2",
    },
    Case {
        case: "the only terminal of a strip takes the end plate and the brackets its part names",
        device: LAST_1,
        state: NOT_FITTED,
        lost: "parts: TRM-6, parts: EPL-1, parts: CLP-1, parts: CLP-1, labels: X3, labels: X3:1, blocks: bracket X3, \
               blocks: bracket X3",
        // The strip is measured from its first bracket, so it starts further along the rail without one.
        comes_out: "RemoveTerminal X3:1, ChangeParts X3, Slide ?",
        goes_in: "AddTerminal X3:1, ChangeParts X3, Slide ?",
    },
    Case {
        case: "one terminal of two levels: both its markers, one row",
        device: T + 4,
        state: NOT_FITTED,
        lost: "parts: TRM-5, labels: X1:4 level 1, labels: X1:4 level 2",
        comes_out: "RemoveTerminal X1:4",
        goes_in: "AddTerminal X1:4",
    },
    Case {
        case: "a cable takes its gland and its gland's hole",
        device: CABLE,
        state: NOT_FITTED,
        lost: "parts: CBL-8 5 m, parts: GLD-20, labels: W1, holes: W1, mounted: gland W1, legend: W1, glands: W1, \
               cut: W1",
        comes_out: "RemoveCable W1, CloseHole W1",
        goes_in: "AddCable W1, MakeHoles W1",
    },
    Case {
        case: "a valve terminal by order code takes its module and the valve on it",
        device: TERMINAL,
        state: NOT_FITTED,
        lost: "parts: SET-1, labels: K1, labels: K2, labels: Q1, holes: K1, mounted: K1, mounted: K2, mounted: Q1, \
               legend: K1",
        comes_out: "RemoveDevice K1, RemoveDevice K2, RemoveDevice Q1",
        goes_in: "MakeHoles K1, MountDevice K1, MountDevice K2, MountDevice Q1",
    },
    Case {
        case: "a cylinder: the sensor on it keeps its own state",
        device: CYLINDER,
        state: NOT_FITTED,
        lost: "parts: CYL-32, labels: M1, air: M1",
        comes_out: "RemoveDevice M1",
        goes_in: "MountDevice M1",
    },
    Case {
        case: "a reserved lamp keeps its hole and its label",
        device: LAMP,
        state: "reserved",
        lost: "",
        comes_out: "",
        goes_in: "",
    },
    Case {
        case: "a state only a newer version knows counts as fitted",
        device: LAMP,
        state: "a_newer_word",
        lost: "",
        comes_out: "",
        goes_in: "",
    },
];

/// What is bought, cut, drilled, labelled or mounted reads as if a device set Not fitted were not there, whatever it is
/// and whatever holds it; every other state counts as fitted, and so does none, as an older project has it.
#[test]
fn a_device_not_fitted_is_in_no_list_of_what_is_there() {
    let fitted = project().build();
    let mut wrong = Vec::new();
    let mut check = |case: &str, what: &str, got: Vec<String>, want: &str| {
        if got != sorted(want) {
            wrong.push(format!(
                "{case}\n  {what}: {got:?}\n  expected: {:?}",
                sorted(want)
            ));
        }
    };
    for c in CASES {
        let mut fx = project();
        fx.record(c.device)["state"] = json!(c.state);
        let now = fx.build();
        fx.record(SPACE)["name"] = json!("Main");
        let renamed = fx.build();
        let (was, now) = (Q::new(&fitted), Q::new(&now));
        check(c.case, "the lists lose", lost(&was, &now), c.lost);
        check(c.case, "comes out", rows(&was, &now), c.comes_out);
        check(c.case, "goes in", rows(&now, &was), c.goes_in);
        check(c.case, "as it was", rows(&now, &Q::new(&renamed)), "");
    }
    // New since the release and not fitted: nobody mounts it.
    let (mut before, mut now) = (project(), project());
    take_out(&mut before, LAMP);
    now.record(LAMP)["state"] = json!(NOT_FITTED);
    let (before, now) = (before.build(), now.build());
    let case = "a lamp drawn since the release and not fitted";
    check(case, "rework", rows(&Q::new(&before), &Q::new(&now)), "");
    // What holds a strip holds its terminals.
    let mut held = project();
    held.record(LAST)["parent"] = json!(uid(LAMP_3));
    held.record(LAMP_3)["state"] = json!(NOT_FITTED);
    let held = held.build();
    if ew_derive::is_fitted(&Q::new(&held), id(LAST_1)) {
        wrong.push("the terminal of a strip on a device that is not fitted counts as fitted".to_owned());
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
