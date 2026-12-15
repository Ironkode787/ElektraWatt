// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the parts bring with them on a small fixture (doc 07 §2.5, doc 12 §3.4): a strip's end plate after the last
//! terminal whose part names it, a choice that takes it off or swaps it, the end brackets of a rail group (k abutting
//! strips take k + 1, a strip on no rail two), a strip's older end-bracket part use that keeps its count, the width
//! the strip takes on its rail, and the parts list's accessory lines.

use crate::common;

use common::{Fx, LIBRARY, uid};
use ew_derive::layout::{GroupAccessories, StripItemKind, StripLayout};
use ew_derive::{DevicePartLines, LineSource, PartAccessories, Q, strip_bracket};
use ew_ids::{Id, Uuid};
use ew_schema::{AccessoryPer, Part};
use ew_units::Dec3;
use serde_json::{Value, json};

const MM: i64 = 1_000_000;

const T_A: u128 = 0x100; // terminal part naming the end plate per strip and the bracket per rail group
const T_B: u128 = 0x101; // terminal part naming the end plate per strip only
const EP: u128 = 0x102; // end plate, 2 mm
const EP2: u128 = 0x103; // another end plate, 3 mm
const EB: u128 = 0x104; // end bracket, 10 mm
const EB_OLD: u128 = 0x105; // an end bracket a strip holds as a part use, 8 mm

const LOC: u128 = 0x10;
const SPACE: u128 = 0x20;
const ENCLOSURE: u128 = 0x21;
const SURFACE: u128 = 0x22;
const RAIL: u128 = 0x23;

/// The copy ID of the starter-like library item `n`: `v5(NS_LIBCOPY, LIBRARY ‖ item n)`, so that a declaration's
/// library reference resolves to it.
fn copy(n: u128) -> Id<Part> {
    ew_ids::v5::lib_copy_id(Uuid::from_u128(LIBRARY), Uuid::from_u128(n))
}

fn libref(n: u128) -> Value {
    json!({"library": uid(LIBRARY), "item": uid(n), "version_req": "^1"})
}

fn part(fx: &mut Fx, n: u128, kind: &str, width_mm: i64, accessories: Value) {
    let mut doc = json!({
        "$k": "part", "id": copy(n).to_string(), "library_id": uid(LIBRARY), "item_id": uid(n),
        "version": "1.0.0", "sha256": common::sha((n % 251) as u8),
        "kind": kind, "part_number": format!("P{n:x}"),
        "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
        "mech": {"width": width_mm * MM, "height": 45 * MM, "mount_kind": "ts35x7_5"},
    });
    if accessories != json!([]) {
        doc["accessories"] = accessories;
    }
    fx.lib(doc);
}

fn strip(fx: &mut Fx, n: u128, counter: u32, terminals: &[(u128, u128)], extra: Value) {
    fx.device(n, "X", Some(counter)).with("strip", json!({}));
    for (k, v) in extra.as_object().expect("an object") {
        fx.with(k, v.clone());
    }
    for (seq, (t, p)) in terminals.iter().enumerate() {
        fx.device(*t, "X", None)
            .with(
                "terminal",
                json!({"strip": uid(n), "seq": seq + 1, "designation": (seq + 1).to_string()}),
            )
            .with(
                "parts",
                json!([{"part": {"copy": copy(*p).to_string()}, "qty": "1"}]),
            );
    }
}

fn place(fx: &mut Fx, n: u128, device: u128, s_mm: i64) {
    fx.push(
        json!({"$k": "placement", "id": uid(n), "device": uid(device), "carrier": {"carrier": uid(RAIL)},
                   "pose": {"t": [s_mm * MM, 0, 0], "q": [1_000_000_000, 0, 0, 0]}}),
    );
}

/// Two terminal parts, the end plates and brackets, one rail of 500 mm on a plate.
fn base() -> Fx {
    let mut fx = Fx::new();
    let per =
        |p: u128, per: &str, kind: &str| json!({"part": libref(p), "qty": "1", "per": per, "kind": kind});
    part(
        &mut fx,
        T_A,
        "terminal",
        5,
        json!([per(EP, "strip", "end_plate"), per(EB, "rail_group", "end_clamp")]),
    );
    part(
        &mut fx,
        T_B,
        "terminal",
        5,
        json!([per(EP, "strip", "end_plate")]),
    );
    part(&mut fx, EP, "accessory", 2, json!([]));
    part(&mut fx, EP2, "accessory", 3, json!([]));
    part(&mut fx, EB, "end_bracket", 10, json!([]));
    part(&mut fx, EB_OLD, "end_bracket", 8, json!([]));
    let identity = json!({"t": [0, 0, 0], "q": [1_000_000_000, 0, 0, 0]});
    fx.node(LOC, "location", "A", None)
        .push(json!({"$k": "layout_space", "id": uid(SPACE), "location": uid(LOC)}))
        .push(json!({"$k": "enclosure", "id": uid(ENCLOSURE), "space": uid(SPACE), "device": uid(0xe0),
                     "pose": identity}))
        .push(json!({"$k": "mounting_surface", "id": uid(SURFACE), "enclosure": uid(ENCLOSURE), "kind": "plate",
                     "frame": identity}))
        .push(json!({"$k": "carrier", "id": uid(RAIL), "surface": uid(SURFACE), "kind": "rail",
                     "path": [[0, 300 * MM], [500 * MM, 300 * MM]], "params": {"rail": {"profile": "ts35x7_5"}}}));
    fx.device(0xe0, "U", Some(1));
    fx
}

fn accessories(q: &Q, device: u128) -> Vec<(Id<Part>, Dec3, AccessoryPer, Option<u128>)> {
    q.get::<PartAccessories>(common::id(device))
        .iter()
        .map(|a| {
            (
                a.part.copy,
                a.qty,
                a.per.clone(),
                a.after.map(|t| t.as_uuid().as_u128()),
            )
        })
        .collect()
}

/// A strip of a TA and a TB terminal takes one end plate, after the TB terminal, the last that names it (both name
/// it), and two end brackets on no rail; a choice without a part takes the end plate off, one with another part swaps
/// it.
#[test]
fn a_strip_takes_its_end_plate_once_after_the_last_terminal_that_names_it() {
    let mut fx = base();
    strip(&mut fx, 0xa0, 1, &[(0xa1, T_A), (0xa2, T_B)], json!({}));
    strip(
        &mut fx,
        0xb0,
        2,
        &[(0xb1, T_A)],
        json!({"accessory_choices": [{"of": copy(EP).to_string()}]}),
    );
    strip(
        &mut fx,
        0xc0,
        3,
        &[(0xc1, T_A)],
        json!({"accessory_choices": [{"of": copy(EP).to_string(), "part": {"copy": copy(EP2).to_string()}}]}),
    );
    let model = fx.build();
    let q = Q::new(&model);
    let two = Dec3::from_int(2).unwrap();
    assert_eq!(
        accessories(&q, 0xa0),
        [
            (copy(EP), Dec3::ONE, AccessoryPer::Strip, Some(0xa2)),
            (copy(EB), two, AccessoryPer::RailGroup, None),
        ]
    );
    let with: Vec<_> = q.get::<PartAccessories>(common::id(0xa0))[0].with.clone();
    assert_eq!(with, [copy(T_A), copy(T_B)]);
    assert_eq!(
        accessories(&q, 0xb0),
        [(copy(EB), two, AccessoryPer::RailGroup, None)]
    );
    assert_eq!(accessories(&q, 0xc0)[0].0, copy(EP2));
    // The strip's items in mounting order: its terminals, the end plate after the second.
    let items: Vec<(bool, Option<i128>, i128)> = q
        .get::<StripLayout>(common::id(0xa0))
        .iter()
        .map(|i| (matches!(i.kind, StripItemKind::Accessory(_)), i.width, i.s))
        .collect();
    let mm = i128::from(MM);
    assert_eq!(
        items,
        [
            (false, Some(5 * mm), 0),
            (false, Some(5 * mm), 5 * mm),
            (true, Some(2 * mm), 10 * mm)
        ]
    );
    // The parts list counts them, each on its own line.
    let lines: Vec<(Id<Part>, Dec3, LineSource)> = q
        .get::<DevicePartLines>(common::id(0xa0))
        .iter()
        .map(|l| (l.part, l.qty, l.source))
        .collect();
    assert_eq!(
        lines,
        [
            (copy(EP), Dec3::ONE, LineSource::Accessory { rail_group: false }),
            (copy(EB), two, LineSource::Accessory { rail_group: true }),
        ]
    );
}

/// A declared accessory counts the project's own copy of its item where the project has made one (the end plate and
/// the end bracket corrected in the project: `meta.source.fork_of` names the library's item): the strip's end plate,
/// its end brackets and their width are the corrected parts', while a choice stays keyed by the declared copy.
#[test]
fn a_declared_accessory_counts_the_projects_own_copy_of_its_item() {
    const OWN: u128 = 0x7100; // the project's own copies
    let own = |n: u128| ew_ids::v5::lib_copy_id::<Part>(Uuid::from_u128(OWN), Uuid::from_u128(n));
    let mut fx = base();
    for (n, of, width) in [(0x1e1, EP, 4), (0x1e2, EB, 12)] {
        fx.lib(json!({
            "$k": "part", "id": own(n).to_string(), "library_id": uid(OWN), "item_id": uid(n),
            "version": "1.0.0", "sha256": common::sha((n % 251) as u8),
            "kind": if of == EB { "end_bracket" } else { "accessory" }, "part_number": format!("OWN{n:x}"),
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
            "mech": {"width": width * MM, "height": 45 * MM, "mount_kind": "ts35x7_5"},
            "meta": {"source": {"fork_of": {"library": uid(LIBRARY), "item": uid(of), "version": "1.0.0"}}},
        }));
    }
    strip(&mut fx, 0xa0, 1, &[(0xa1, T_A)], json!({}));
    strip(
        &mut fx,
        0xb0,
        2,
        &[(0xb1, T_A)],
        json!({"accessory_choices": [{"of": copy(EP).to_string()}]}),
    );
    let model = fx.build();
    let q = Q::new(&model);
    let parts: Vec<Id<Part>> = accessories(&q, 0xa0).into_iter().map(|a| a.0).collect();
    assert_eq!(parts, [own(0x1e1), own(0x1e2)]);
    let strip_a = q.devices().get(common::id(0xa0)).cloned().unwrap();
    let bracket = strip_bracket(&q, &strip_a).expect("the declared bracket");
    assert_eq!(
        (bracket.part.copy, bracket.width),
        (own(0x1e2), i128::from(12 * MM))
    );
    // The parts list counts the corrected copies, and the end plate stands in the strip at its corrected width.
    let lines: Vec<Id<Part>> = q
        .get::<DevicePartLines>(common::id(0xa0))
        .iter()
        .map(|l| l.part)
        .collect();
    assert_eq!(lines, [own(0x1e1), own(0x1e2)]);
    let plate = q
        .get::<StripLayout>(common::id(0xa0))
        .iter()
        .find(|i| matches!(i.kind, StripItemKind::Accessory(_)))
        .and_then(|i| i.width);
    assert_eq!(plate, Some(i128::from(4 * MM)));
    // The choice that takes the end plate off is keyed by the declared copy, as before.
    let parts: Vec<Id<Part>> = accessories(&q, 0xb0).into_iter().map(|a| a.0).collect();
    assert_eq!(parts, [own(0x1e2)]);
}

/// Two abutting strips on a rail take three end brackets (k + 1): the first its start bracket, the second its start
/// bracket (the one between them) and the one after it; each strip's footprint holds its end plate, and a strip that
/// holds an end bracket as a part use keeps its count on that line and asks its terminals for none.
#[test]
fn abutting_strips_take_k_plus_one_brackets_and_an_older_part_use_keeps_its_count() {
    let mut fx = base();
    strip(&mut fx, 0xa0, 1, &[(0xa1, T_A), (0xa2, T_A)], json!({}));
    strip(&mut fx, 0xb0, 2, &[(0xb1, T_A)], json!({}));
    // -X1 is 5 + 5 + 2 = 12 mm wide from 20 mm; -X2 follows after one 10 mm bracket.
    place(&mut fx, 0x51, 0xa0, 20);
    place(&mut fx, 0x52, 0xb0, 42);
    strip(
        &mut fx,
        0xc0,
        3,
        &[(0xc1, T_A)],
        json!({"parts": [{"part": {"copy": copy(EB_OLD).to_string()}, "qty": "4"}]}),
    );
    let model = fx.build();
    let q = Q::new(&model);
    let brackets = q.get::<GroupAccessories>(common::id(RAIL));
    assert_eq!(brackets.len(), 3);
    assert_eq!(brackets.count_of(common::id(0xa0)), 1);
    assert_eq!(brackets.count_of(common::id(0xb0)), 2);
    let rail_group = |d: u128| {
        accessories(&q, d)
            .into_iter()
            .filter(|a| a.2 == AccessoryPer::RailGroup)
            .map(|a| a.1)
            .collect::<Vec<_>>()
    };
    assert_eq!(rail_group(0xa0), [Dec3::ONE]);
    assert_eq!(rail_group(0xb0), [Dec3::from_int(2).unwrap()]);
    // The older part use: its own line, its authored quantity on no rail, no declared bracket.
    let old = q.devices().get(common::id(0xc0)).cloned().unwrap();
    assert_eq!(strip_bracket(&q, &old).map(|b| b.part.copy), Some(copy(EB_OLD)));
    assert!(rail_group(0xc0).is_empty());
    let lines: Vec<(Id<Part>, Dec3, LineSource)> = q
        .get::<DevicePartLines>(common::id(0xc0))
        .iter()
        .map(|l| (l.part, l.qty, l.source))
        .collect();
    assert_eq!(
        lines[0],
        (copy(EB_OLD), Dec3::from_int(4).unwrap(), LineSource::Device)
    );
}

/// A part use of a variant is a parts-list row of its own that prints the variant's number and description (doc 07
/// §2.5 "Variants"); the part's own use prints the part's.
#[test]
fn a_variant_prints_its_own_number_on_its_own_row() {
    let mut fx = base();
    let doc = fx
        .lib
        .iter_mut()
        .find(|d| d["id"] == json!(copy(T_A).to_string()))
        .expect("the terminal part");
    doc["variants"] = json!([{"key": "BU", "name": {"en": "Blue"}, "part_number": "P100-BU",
                              "description": {"en": "Blue terminal"}}]);
    strip(&mut fx, 0xa0, 1, &[(0xa1, T_A), (0xa2, T_A)], json!({}));
    let r = fx
        .records
        .iter_mut()
        .find(|r| r["id"] == json!(uid(0xa2)))
        .expect("the second terminal");
    r["parts"][0]["part"]["variant"] = json!("BU");
    let model = fx.build();
    let q = Q::new(&model);
    let rows = q.get::<ew_derive::BomRows>(ew_derive::BomMode::Component);
    let mut printed: Vec<(String, Option<String>, String)> = rows
        .iter()
        .filter(|r| r.key.part == copy(T_A))
        .map(|r| {
            (
                r.part_number.clone(),
                r.key.variant.as_ref().map(|v| v.as_str().to_owned()),
                r.description.neutral_or_first().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    printed.sort();
    assert_eq!(
        printed,
        [
            ("P100".to_owned(), None, String::new()),
            (
                "P100-BU".to_owned(),
                Some("BU".to_owned()),
                "Blue terminal".to_owned()
            ),
        ]
    );
}

/// The strip's own bracket entry decides its bracket part above what its terminals declare (step 4 read before step 3):
/// an entry a person added by hand on a strip of declaring terminals, as an older project holds it, is counted as its
/// brackets (two on no rail) and the declared part is not; an empty choice of an end bracket part leaves the brackets off
/// a strip whose terminals declare none, its entry kept for Take again.
#[test]
fn the_strips_own_bracket_entry_decides_above_the_declaration() {
    use ew_derive::BracketFrom;
    let entry = |p: u128| {
        json!({"strip": {"accessories": [{"kind": "end_clamp", "after_seq": 0, "part": {"copy": copy(p).to_string()}}]}})
    };
    let mut fx = base();
    strip(&mut fx, 0xa0, 1, &[(0xa1, T_A), (0xa2, T_A)], entry(EB_OLD));
    let model = fx.build();
    let q = Q::new(&model);
    let strip_dev = q.devices().get(common::id(0xa0)).cloned().expect("the strip");
    let b = strip_bracket(&q, &strip_dev).expect("a bracket");
    assert_eq!(
        (b.from, b.part.copy),
        (BracketFrom::StripAccessory(0), copy(EB_OLD))
    );
    let accs = accessories(&q, 0xa0);
    let two = Dec3::from_int(2).expect("two");
    assert!(
        accs.iter()
            .any(|a| a.0 == copy(EB_OLD) && a.1 == two && a.2 == AccessoryPer::RailGroup),
        "{accs:?}"
    );
    assert!(!accs.iter().any(|a| a.0 == copy(EB)), "{accs:?}");

    let mut fx = base();
    let mut left_off = entry(EB_OLD);
    left_off["accessory_choices"] = json!([{"of": copy(EB_OLD).to_string()}]);
    strip(&mut fx, 0xa0, 1, &[(0xa1, T_B)], left_off);
    let model = fx.build();
    let q = Q::new(&model);
    let strip_dev = q.devices().get(common::id(0xa0)).cloned().expect("the strip");
    assert_eq!(strip_bracket(&q, &strip_dev), None);
}

/// 5-step `strip_bracket` chain (`Strip.accessories` end clamp promoted without double-counting in
/// `StripLayout`, and workshop-stock `PartKind::EndBracket` fallback), `label_goes` conditional
/// `"in its end bracket"` / `"in de eindsteun"`, and `PartAccessories` deriving gland locknuts.
#[test]
fn gland_accessories_five_step_strip_bracket_and_label_goes() {
    use ew_derive::text::label_goes;
    use ew_derive::{BracketFrom, LabelSet};
    use ew_mltext::LangTag;

    // 1. Strip without declared bracket and without stock bracket: strip_bracket is None and label_goes omits bracket.
    let mut fx = base();
    strip(&mut fx, 0xa0, 1, &[(0xa1, T_B)], json!({}));
    let m0 = fx.build();
    let q0 = Q::new(&m0);
    let x1 = q0.devices().get(common::id(0xa0)).cloned().unwrap();
    assert_eq!(strip_bracket(&q0, &x1), None);
    let en = LangTag::parse_lenient("en-GB").unwrap();
    let nl = LangTag::parse_lenient("nl-NL").unwrap();
    let goes_en_0 = ew_derive::catalogue().text_for(&label_goes(&q0, LabelSet::StripMarkers), Some(&en));
    let goes_nl_0 = ew_derive::catalogue().text_for(&label_goes(&q0, LabelSet::StripMarkers), Some(&nl));
    assert!(!goes_en_0.contains("end bracket"), "{goes_en_0}");
    assert!(!goes_nl_0.contains("eindsteun"), "{goes_nl_0}");

    // 2. Step 4: Strip.accessories holds an end_clamp entry -> BracketFrom::StripAccessory(0), not double-counted in StripLayout.
    let mut fx_acc = base();
    strip(
        &mut fx_acc,
        0xa0,
        1,
        &[(0xa1, T_B)],
        json!({"strip": {"accessories": [{"kind": "end_clamp", "after_seq": 0, "part": {"copy": copy(EB_OLD).to_string()}}]}}),
    );
    let m_acc = fx_acc.build();
    let q_acc = Q::new(&m_acc);
    let x1_acc = q_acc.devices().get(common::id(0xa0)).cloned().unwrap();
    let b_acc = strip_bracket(&q_acc, &x1_acc).expect("step 4 strip accessory bracket");
    assert_eq!(b_acc.from, BracketFrom::StripAccessory(0));
    assert_eq!(b_acc.part.copy, copy(EB_OLD));
    let sl = q_acc.get::<StripLayout>(common::id(0xa0));
    assert!(
        !sl.iter().any(|it| matches!(it.kind, StripItemKind::Own(_))),
        "promoted end_clamp is not duplicated as an interior StripLayout own accessory"
    );
    let goes_en_1 = ew_derive::catalogue().text_for(&label_goes(&q_acc, LabelSet::StripMarkers), Some(&en));
    let goes_nl_1 = ew_derive::catalogue().text_for(&label_goes(&q_acc, LabelSet::StripMarkers), Some(&nl));
    assert!(goes_en_1.contains("end bracket"), "{goes_en_1}");
    assert!(goes_nl_1.contains("eindsteun"), "{goes_nl_1}");

    // 3. Step 5: Workshop stock holds an EndBracket -> BracketFrom::Stock, emitting AccessoryPer::RailGroup.
    let mut fx_stock = base();
    fx_stock.project_set(
        "settings",
        json!({"workshop": {"stock": [{"copy": copy(EB).to_string()}]}}),
    );
    strip(&mut fx_stock, 0xa0, 1, &[(0xa1, T_B)], json!({}));
    let m_stock = fx_stock.build();
    let q_stock = Q::new(&m_stock);
    let x1_stock = q_stock.devices().get(common::id(0xa0)).cloned().unwrap();
    let b_stock = strip_bracket(&q_stock, &x1_stock).expect("step 5 stock bracket");
    assert_eq!(b_stock.from, BracketFrom::Stock);
    assert_eq!(b_stock.part.copy, copy(EB));
    let accs = q_stock.get::<PartAccessories>(common::id(0xa0));
    assert!(
        accs.iter().any(|a| a.part.copy == copy(EB)
            && a.per == AccessoryPer::RailGroup
            && a.qty == Dec3::from_int(2).unwrap()),
        "stock bracket emitted on PartAccessories: {accs:?}"
    );

    // 4. CableGlands: gland part declaring a required locknut derives it in PartAccessories for the cable device.
    const GLD: u128 = 0x120;
    const LKN: u128 = 0x121;
    const CBL_PART: u128 = 0x122;
    const CABLE: u128 = 0x130;
    const LOC_OUT: u128 = 0x11;
    const PAGE: u128 = 0x30;
    const FNDEF: u128 = 0x50;
    let mut fx_g = base();
    part(&mut fx_g, LKN, "accessory", 2, json!([]));
    part(
        &mut fx_g,
        GLD,
        "gland",
        20,
        json!([{"part": libref(LKN), "qty": "1", "per": "unit", "required": true}]),
    );
    fx_g.lib
        .iter_mut()
        .find(|d| d["id"] == json!(copy(GLD).to_string()))
        .unwrap()["sections"] =
        json!({"gland": {"clamp_min": 4_000_000, "clamp_max": 10_000_000, "thread": "M16"}});
    part(&mut fx_g, CBL_PART, "cable", 6, json!([]));
    fx_g.lib
        .iter_mut()
        .find(|d| d["id"] == json!(copy(CBL_PART).to_string()))
        .unwrap()["sections"] = json!({"cable": {"outer_diameter": 6_000_000}});
    fx_g.project_set(
        "settings",
        json!({"workshop": {"stock": [{"copy": copy(GLD).to_string()}]}}),
    );
    fx_g.node(LOC_OUT, "location", "B", None)
        .page(PAGE, 1, None, "multi_line", &[], "p1")
        .fndef(FNDEF, ["Terminal", "Terminal", "Terminal"], &[(0, "1")]);
    // Cable -W1 with OD 6 mm running from device in LOC (inside cabinet) to device in LOC_OUT (outside).
    fx_g.device(0x131, "X", Some(1))
        .with("structure", json!({"location": uid(LOC)}))
        .function(0x141, Some(0x131), FNDEF, true);
    fx_g.device(0x132, "M", Some(1))
        .with("structure", json!({"location": uid(LOC_OUT)}))
        .function(0x142, Some(0x132), FNDEF, true);
    fx_g.device(CABLE, "W", Some(1)).with("cable", json!({})).with(
        "parts",
        json!([{"part": {"copy": copy(CBL_PART).to_string()}, "qty": "1"}]),
    );
    fx_g.push(json!({"$k": "conductor", "id": uid(0x135), "cable": uid(CABLE), "core": "1"}));
    fx_g.push(json!({
        "$k": "connection", "id": uid(0x136), "page": uid(PAGE),
        "a": {"cp": [uid(0x141), 0]}, "b": {"cp": [uid(0x142), 0]},
        "kind": {"core": uid(0x135)}
    }));
    let m_g = fx_g.build();
    let q_g = Q::new(&m_g);
    let cable_accs = q_g.get::<PartAccessories>(common::id(CABLE));
    assert!(
        cable_accs
            .iter()
            .any(|a| a.part.copy == copy(LKN) && a.qty == Dec3::ONE),
        "locknut derived from gland in PartAccessories: {cable_accs:?}"
    );
}

/// One count of a strip's end brackets, whatever names the bracket part (doc 12 §3.4): the bracket its terminals
/// declare (step 3), an end clamp added to the strip itself (step 4) and the workshop stock's (step 5) each give the parts
/// list as many brackets as the rail holds for the strip, for a lone strip (2), a run of two (1 and 2) and a run of three
/// (1, 1 and 2), and the strip's own end clamp is no line of its own beside them.
#[test]
fn every_bracket_source_counts_the_brackets_the_rail_holds() {
    // (what names the bracket, the terminals' part, the strip's own members, whether the stock holds the bracket)
    type Source = (&'static str, u128, fn() -> Value, bool);
    let sources: [Source; 3] = [
        ("declared", T_A, || json!({}), false),
        (
            "the strip's own end clamp",
            T_B,
            || json!({"strip": {"accessories": [{"kind": "end_clamp", "after_seq": 0, "part": {"copy": copy(EB).to_string()}}]}}),
            false,
        ),
        ("stock", T_B, || json!({}), true),
    ];
    for (name, terminal, extra, stock) in sources {
        for run in 1..=3u128 {
            let mut fx = base();
            if stock {
                fx.project_set(
                    "settings",
                    json!({"workshop": {"stock": [{"copy": copy(EB).to_string()}]}}),
                );
            }
            // Strips of one 5 mm terminal and its 2 mm end plate side by side, one 10 mm bracket between each two.
            let mut at: i64 = 20;
            for k in 0..run {
                let s = 0xa0 + k * 0x10;
                strip(
                    &mut fx,
                    s,
                    u32::try_from(k + 1).unwrap(),
                    &[(s + 1, terminal)],
                    extra(),
                );
                place(&mut fx, 0x50 + k, s, at);
                at += 5 + 2 + 10;
            }
            let model = fx.build();
            let q = Q::new(&model);
            let rail = q.get::<GroupAccessories>(common::id(RAIL));
            assert_eq!(
                rail.len(),
                usize::try_from(run + 1).unwrap(),
                "{name}, run of {run}"
            );
            for k in 0..run {
                let s = 0xa0 + k * 0x10;
                let want = if k + 1 == run { 2 } else { 1 };
                assert_eq!(
                    rail.count_of(common::id(s)),
                    want,
                    "{name}, run of {run}, strip {k}"
                );
                let lines: Vec<(Dec3, LineSource)> = q
                    .get::<DevicePartLines>(common::id(s))
                    .iter()
                    .filter(|l| l.part == copy(EB))
                    .map(|l| (l.qty, l.source))
                    .collect();
                assert_eq!(
                    lines,
                    [(
                        Dec3::from_int(i64::try_from(want).unwrap()).unwrap(),
                        LineSource::Accessory { rail_group: true }
                    )],
                    "{name}, run of {run}, strip {k}"
                );
            }
        }
    }
}

/// A strip after one without a bracket part still has its start bracket, against its own start (doc 12 §3.4): in a run
/// A | X | C where A declares no bracket part, X, set its bracket's width after A, holds its start bracket and C its
/// start bracket and the one after it; X's heading names no strip it abuts (A holds no bracket to share).
#[test]
fn a_strip_after_one_without_a_bracket_keeps_its_start_bracket() {
    let mut fx = base();
    strip(&mut fx, 0xa0, 1, &[(0xa1, T_B)], json!({}));
    strip(&mut fx, 0xb0, 2, &[(0xb1, T_A)], json!({}));
    strip(&mut fx, 0xc0, 3, &[(0xc1, T_A)], json!({}));
    // A [20, 27], X after its 10 mm bracket [37, 44], C after C's 10 mm bracket.
    place(&mut fx, 0x51, 0xa0, 20);
    place(&mut fx, 0x52, 0xb0, 37);
    place(&mut fx, 0x53, 0xc0, 54);
    let model = fx.build();
    let q = Q::new(&model);
    let rail = q.get::<GroupAccessories>(common::id(RAIL));
    assert_eq!(rail.count_of(common::id(0xa0)), 0);
    assert_eq!(rail.count_of(common::id(0xb0)), 1);
    assert_eq!(rail.count_of(common::id(0xc0)), 2);
    assert_eq!(
        ew_derive::placed_brackets(&q, common::id(0xb0)).map(|(n, _)| n),
        Some(1)
    );
    let x = ew_derive::assembly_rows(&q, common::id(0xb0)).expect("X's rows");
    assert_eq!(x.on.as_ref().and_then(|o| o.abuts), None, "{x:?}");
    assert_eq!(x.brackets, 1);
}
