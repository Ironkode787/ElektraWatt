// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agreement with the command layer: the devices the command layer numbers are exactly the devices whose tag comes
//! from the page-based scheme, so two devices with distinct counters in the command layer's scope never print the
//! same tag. Both layers take the main representation, whose page scopes the counters, by the one rule of
//! `ew_derive::MainRep` (the command layer over its transaction, `ew_derive::main_rep_with`); the cases below pin
//! that rule's fallbacks (a strip, a cable, contact images, auxiliaries).
//!
//! **Schemes.** The command layer numbers the default-scheme devices per (page of the main
//! representation, letter). `device_tag` applies a scheme of the project's settings or a named scheme
//! only when that keeps tags unique wherever the counters are (counter scope `page`, `{page}`, `{letter}`
//! and `{counter}` in every format); otherwise the profile's default scheme applies and a note says so.
//! The property below checks the consequence: two numbered devices print the same product designation
//! exactly when the command layer sees them collide.

use crate::derive_fixture as common;

use common::{Fx, id, uid};
use ew_derive::{DeviceTag, MainRep, Q, TagSource};
use ew_schema::{Device, TagScheme};
use proptest::prelude::*;
use serde_json::json;

const PAGES: [u128; 3] = [0x101, 0x102, 0x103];

fn base() -> Fx {
    let mut fx = Fx::new();
    for (i, p) in PAGES.iter().enumerate() {
        fx.page(*p, 101 + i as u32, None, "multi_line", &[], "page");
    }
    fx.fndef(
        0x500,
        ["ProtectionOvercurrent", "MCB", "1P"],
        &[(0, "1"), (1, "2")],
    )
    .symbol(0x510, 0x500, json!("origin"), &[(0, 0, 0, 0)]);
    fx
}

/// Checks agreement for every device of a model.
fn assert_agree(fx: &Fx, devices: &[u128]) {
    let m = fx.build();
    let q = Q::new(&m);
    for d in devices {
        let dev: ew_ids::Id<Device> = id(*d);
        let record = q.devices().get(dev).unwrap();
        let tag = q.get::<DeviceTag>(dev);
        let tag = tag.as_ref().as_ref().unwrap();
        let scheme_tag = matches!(tag.source, TagSource::Scheme { .. });
        let named = matches!(record.tag.scheme, TagScheme::Named(_));
        // Numbered devices take their tag from a scheme; a scheme tag of a device the command layer does
        // not number is a named-scheme device's (its counter is the user's).
        assert_eq!(
            scheme_tag && !named,
            ew_commands::numbering::numbered(record),
            "numbered {dev}"
        );
        // A scheme that applied keeps the tag unique per counter scope.
        if let TagSource::Scheme { format, .. } = &tag.source {
            if ew_commands::numbering::numbered(record) {
                for t in ["{page}", "{letter}", "{counter}"] {
                    assert!(format.contains(t), "{dev}: {format} lacks {t}");
                }
            }
        }
    }
}

/// Every pair of numbered devices prints the same product designation exactly when the command layer's
/// counters collide.
fn assert_unique_where_counters_are(fx: &Fx, devices: &[u128]) {
    let m = fx.build();
    let q = Q::new(&m);
    for a in devices {
        for b in devices {
            if a >= b {
                continue;
            }
            let (da, db): (ew_ids::Id<Device>, ew_ids::Id<Device>) = (id(*a), id(*b));
            let numbered = |d| ew_commands::numbering::numbered(q.devices().get(d).unwrap());
            if !(numbered(da) && numbered(db)) {
                continue;
            }
            let placed = |d| ew_commands::numbering::main_page_in(&m, d).is_some();
            if !(placed(da) && placed(db)) {
                continue;
            }
            let product = |d| q.get::<DeviceTag>(d).as_ref().as_ref().unwrap().product.clone();
            assert_eq!(
                product(da) == product(db),
                ew_commands::numbering::collided_in(&m, da, db),
                "{da} {} / {db} {}",
                product(da),
                product(db)
            );
        }
    }
}

/// A strip without a segment takes the main representation of its first placed terminal, in both layers:
/// lowest page, then lowest designation in natural order ("2" before
/// "10"), then smallest ID; an unplaced terminal does not count. Its tag gets that page.
#[test]
fn a_strip_without_a_segment_is_placed_through_its_first_terminal() {
    let mut fx = base();
    fx.push(json!({"$k": "device", "id": uid(0x3000), "tag": {"letter": "X", "counter": 1}, "strip": {}}));
    // (terminal, designation, page): the first placed terminal is "2" on page 102.
    for (n, designation, page) in [
        (0x3010, "10", Some(PAGES[1])),
        (0x3020, "2", Some(PAGES[1])),
        (0x3030, "1", Some(PAGES[2])),
        (0x3040, "0", None),
    ] {
        fx.push(json!({"$k": "device", "id": uid(n), "tag": {"letter": "X"},
            "terminal": {"strip": uid(0x3000), "seq": 1, "designation": designation}}));
        fx.function(n + 1, Some(n), 0x500, true);
        if let Some(page) = page {
            fx.rep(n + 2, page, 0x510, &[n + 1], 0, 0);
        }
    }
    let m = fx.build();
    let q = Q::new(&m);
    assert_eq!(*q.get::<MainRep>(id(0x3000)), Some(id(0x3022)));
    assert_eq!(
        ew_commands::numbering::main_page_in(&m, id(0x3000)),
        Some(id(PAGES[1]))
    );
    assert_eq!(
        q.get::<DeviceTag>(id(0x3000)).as_ref().as_ref().unwrap().product,
        "102X1"
    );
    assert_agree(&fx, &[0x3000]);
}

/// A cable without a definition line is placed on the page of its first connected core (the smallest
/// connection ID), in both layers, and prints that page; a cable with no connected core prints no page, never `?`.
#[test]
fn a_cable_without_a_definition_line_is_placed_through_its_first_core() {
    let mut fx = base();
    for (cable, counter) in [(0x4000, 1), (0x5000, 2)] {
        fx.push(json!({"$k": "device", "id": uid(cable), "tag": {"letter": "W", "counter": counter}, "cable": {}}));
        fx.push(json!({"$k": "conductor", "id": uid(cable + 1), "cable": uid(cable), "core": "BN"}));
        fx.push(json!({"$k": "conductor", "id": uid(cable + 2), "cable": uid(cable), "core": "BU"}));
    }
    fx.device(0x1000, "E", Some(1))
        .function(0x1001, Some(0x1000), 0x500, true)
        .rep(0x1010, PAGES[1], 0x510, &[0x1001], 0, 0);
    fx.device(0x2000, "E", Some(2))
        .function(0x2001, Some(0x2000), 0x500, true)
        .rep(0x2010, PAGES[2], 0x510, &[0x2001], 0, 0);
    // The cores of 0x4000: BU on 103 (the larger ID), BN on 102 (the smaller, its first core).
    for (n, page, core, f) in [
        (0x4102, PAGES[2], 0x4002, 0x2001),
        (0x4101, PAGES[1], 0x4001, 0x1001),
    ] {
        fx.push(json!({"$k": "connection", "id": uid(n), "page": uid(page),
            "a": {"cp": [uid(f), 0]}, "b": {"cp": [uid(f), 1]}, "kind": {"core": uid(core)}}));
    }
    let m = fx.build();
    let q = Q::new(&m);
    assert_eq!(*q.get::<MainRep>(id(0x4000)), None);
    assert_eq!(
        ew_commands::numbering::main_page_in(&m, id(0x4000)),
        Some(id(PAGES[1]))
    );
    assert_eq!(ew_commands::numbering::main_page_in(&m, id(0x5000)), None);
    let product = |d: u128| {
        q.get::<DeviceTag>(id(d))
            .as_ref()
            .as_ref()
            .unwrap()
            .product
            .clone()
    };
    assert_eq!(product(0x4000), "102W1");
    assert_eq!(product(0x5000), "W2");
    assert_agree(&fx, &[0x4000, 0x5000, 0x1000, 0x2000]);
}

/// A contact image is never the main representation, in both layers (doc 03 §5.1): the device's main
/// function is drawn first as a contact image on 101, then as a multi-line symbol on 102.
#[test]
fn contact_images_are_not_main_representations() {
    let mut fx = base();
    fx.device(0x1000, "K", Some(1))
        .function(0x1001, Some(0x1000), 0x500, true)
        .rep(0x1010, PAGES[0], 0x510, &[0x1001], 0, 0)
        .with("rep_type", json!("contact_image"))
        .rep(0x1011, PAGES[1], 0x510, &[0x1001], 0, 0);
    // Only a contact image: unplaced in both layers.
    fx.device(0x2000, "K", Some(2))
        .function(0x2001, Some(0x2000), 0x500, true)
        .rep(0x2010, PAGES[0], 0x510, &[0x2001], 0, 0)
        .with("rep_type", json!("contact_image"));
    let m = fx.build();
    let q = Q::new(&m);
    assert_eq!(*q.get::<MainRep>(id(0x1000)), Some(id(0x1011)));
    assert_eq!(*q.get::<MainRep>(id(0x2000)), None);
    assert_eq!(
        ew_commands::numbering::main_page_in(&m, id(0x1000)),
        Some(id(PAGES[1]))
    );
    assert_eq!(ew_commands::numbering::main_page_in(&m, id(0x2000)), None);
    assert_agree(&fx, &[0x1000, 0x2000]);
}

/// A device whose main function is not drawn is placed through its other functions, in both layers: the
/// smallest-ID representation that is not a contact image (a contact placed from a part before its coil). Its tag
/// gets that page instead of "?".
#[test]
fn a_device_without_a_drawn_main_function_is_placed_through_its_auxiliaries() {
    let mut fx = base();
    fx.device(0x1000, "K", Some(1))
        .function(0x1001, Some(0x1000), 0x500, true)
        .function(0x1002, Some(0x1000), 0x500, false)
        .function(0x1003, Some(0x1000), 0x500, false)
        .rep(0x1013, PAGES[2], 0x510, &[0x1003], 0, 0)
        .rep(0x1012, PAGES[1], 0x510, &[0x1002], 0, 0)
        .rep(0x1010, PAGES[0], 0x510, &[0x1002], 0, 0)
        .with("rep_type", json!("contact_image"));
    // Only a contact image of an auxiliary: unplaced in both layers.
    fx.device(0x2000, "K", Some(2))
        .function(0x2001, Some(0x2000), 0x500, true)
        .function(0x2002, Some(0x2000), 0x500, false)
        .rep(0x2010, PAGES[0], 0x510, &[0x2002], 0, 0)
        .with("rep_type", json!("contact_image"));
    let m = fx.build();
    let q = Q::new(&m);
    assert_eq!(*q.get::<MainRep>(id(0x1000)), Some(id(0x1012)));
    assert_eq!(
        ew_commands::numbering::main_page_in(&m, id(0x1000)),
        Some(id(PAGES[1]))
    );
    assert_eq!(product_of(&fx, 0x1000), "102K1");
    assert_eq!(*q.get::<MainRep>(id(0x2000)), None);
    assert_eq!(ew_commands::numbering::main_page_in(&m, id(0x2000)), None);
    assert_agree(&fx, &[0x1000, 0x2000]);
}

fn product_of(fx: &Fx, device: u128) -> String {
    let m = fx.build();
    let q = Q::new(&m);
    q.get::<DeviceTag>(id(device))
        .as_ref()
        .as_ref()
        .unwrap()
        .product
        .clone()
}

/// Two devices on two pages with equal letter and counter; the command layer accepts both.
fn two_pages(fx: &mut Fx) -> [u128; 2] {
    for (i, d) in [0x1000u128, 0x2000].into_iter().enumerate() {
        fx.device(d, "F", Some(1))
            .function(d + 1, Some(d), 0x500, true)
            .rep(d + 0x10, PAGES[i], 0x510, &[d + 1], 0, 0);
    }
    [0x1000, 0x2000]
}

/// A settings scheme that the command layer does not number (project scope, or no `{page}`) is not
/// applied: the profile's default scheme prints. A page-scoped scheme with all three tokens is applied.
#[test]
fn settings_schemes_the_command_layer_does_not_number_are_not_applied() {
    let cases = [
        (
            json!({"key": "flat", "format": "{letter}{counter}", "counter_scope": "project"}),
            "101F1",
        ),
        (json!({"key": "flat", "format": "{letter}{counter}"}), "101F1"),
        (json!({"key": "flat", "format": "{page}{counter}"}), "101F1"),
        (
            json!({"key": "flat", "format": "{page}{letter}{counter}",
                   "rules": [{"select": {"letter": "F"}, "format": "{letter}{counter}"}]}),
            "101F1",
        ),
        (
            json!({"key": "flat", "format": "{letter}{page}.{counter}"}),
            "F101.1",
        ),
    ];
    for (scheme, want) in cases {
        let mut fx = base();
        fx.project_set(
            "settings",
            json!({"numbering": {"default": "flat", "schemes": [scheme]}}),
        );
        let devices = two_pages(&mut fx);
        assert_eq!(product_of(&fx, devices[0]), want, "{scheme}");
        assert_agree(&fx, &devices);
        assert_unique_where_counters_are(&fx, &devices);
    }
}

/// A named scheme is applied when page-scoped and complete, else the profile's default scheme prints; an
/// unknown key resolves to the project's default. Named-scheme devices are not numbered by
/// the command layer.
#[test]
fn named_schemes_agree_with_the_command_layer() {
    let mut fx = base();
    fx.project_set(
        "settings",
        json!({"numbering": {"default": "page-based", "schemes": [
            {"key": "page-based", "format": "{page}{letter}{counter}"},
            {"key": "plc", "format": "{letter}{page}-{counter}"},
            {"key": "flat", "format": "{letter}{counter}", "counter_scope": "project"},
        ]}}),
    );
    for (d, scheme) in [(0x1000u128, "plc"), (0x2000, "flat"), (0x3000, "nope")] {
        fx.device(d, "K", Some(7))
            .with(
                "tag",
                json!({"letter": "K", "counter": 7, "scheme": {"named": scheme}}),
            )
            .function(d + 1, Some(d), 0x500, true)
            .rep(d + 0x10, PAGES[0], 0x510, &[d + 1], 0, 0);
    }
    let devices = [0x1000, 0x2000, 0x3000];
    assert_eq!(product_of(&fx, 0x1000), "K101-7");
    assert_eq!(product_of(&fx, 0x2000), "101K7");
    assert_eq!(product_of(&fx, 0x3000), "101K7");
    assert_agree(&fx, &devices);
}

#[test]
fn several_main_functions_and_representations() {
    let mut fx = base();
    // Device A: the main function is drawn three times on two pages (the smallest rep ID wins), aux
    // functions are drawn on other pages with smaller rep IDs.
    fx.device(0x1000, "F", Some(1))
        .function(0x1003, Some(0x1000), 0x500, false)
        .function(0x1001, Some(0x1000), 0x500, false)
        .function(0x1002, Some(0x1000), 0x500, true)
        .rep(0x1010, PAGES[0], 0x510, &[0x1003], 0, 0)
        .rep(0x1012, PAGES[2], 0x510, &[0x1002], 0, 0)
        .rep(0x1011, PAGES[1], 0x510, &[0x1001], 0, 0)
        .rep(0x1014, PAGES[0], 0x510, &[0x1002], 0, 0);
    // Device B: frozen; device C: unplaced; device D: a terminal of strip E.
    fx.device(0x2000, "S", None)
        .with(
            "tag",
            json!({"letter": "S", "frozen": {"text": "S51", "sign": "hidden"}}),
        )
        .function(0x2001, Some(0x2000), 0x500, true)
        .rep(0x2002, PAGES[1], 0x510, &[0x2001], 0, 0);
    fx.device(0x3000, "K", None);
    fx.device(0x5000, "X", Some(1))
        .with("strip", json!({}))
        .function(0x5001, Some(0x5000), 0x500, true)
        .rep(0x5002, PAGES[2], 0x510, &[0x5001], 0, 0);
    fx.device(0x4000, "X", None).with(
        "terminal",
        json!({"strip": uid(0x5000), "seq": 1, "designation": "1"}),
    );
    assert_agree(&fx, &[0x1000, 0x2000, 0x3000, 0x4000, 0x5000]);
}

proptest! {
    /// Random letters and counters on random pages under a random settings scheme (applicable or not): two
    /// numbered devices print the same product designation exactly when the command layer's counters
    /// collide.
    #[test]
    fn tags_are_unique_wherever_the_counters_are(
        scheme in 0usize..4,
        devices in proptest::collection::vec((0usize..3, 0usize..2, 1u32..3, any::<bool>()), 2..8),
    ) {
        let formats = [
            json!(null),
            json!({"key": "s", "format": "{letter}{counter}", "counter_scope": "project"}),
            json!({"key": "s", "format": "{page}.{letter}{counter}"}),
            json!({"key": "s", "format": "{letter}{counter}"}),
        ];
        let mut fx = base();
        if !formats[scheme].is_null() {
            fx.project_set(
                "settings",
                json!({"numbering": {"default": "s", "schemes": [formats[scheme].clone()]}}),
            );
        }
        let mut ids = Vec::new();
        for (i, (page, letter, counter, contact_first)) in devices.iter().enumerate() {
            let d = 0x10_000 + (i as u128) * 0x100;
            ids.push(d);
            fx.device(d, ["F", "K"][*letter], Some(*counter))
                .function(d + 1, Some(d), 0x500, true);
            if *contact_first {
                fx.rep(d + 0x10, PAGES[(page + 1) % 3], 0x510, &[d + 1], 0, 0)
                    .with("rep_type", json!("contact_image"));
            }
            fx.rep(d + 0x20, PAGES[*page], 0x510, &[d + 1], 0, 0);
        }
        assert_agree(&fx, &ids);
        assert_unique_where_counters_are(&fx, &ids);
    }

    /// Random devices (one main function, aux functions) drawn by random representations on random pages.
    #[test]
    fn main_page_agrees_with_the_command_layer(
        devices in proptest::collection::vec(
            proptest::collection::vec(proptest::collection::vec((0usize..3, 0u128..64), 0..3), 1..4),
            1..6,
        )
    ) {
        let mut fx = base();
        let mut ids = Vec::new();
        let mut used = std::collections::BTreeSet::new();
        for (di, functions) in devices.iter().enumerate() {
            let d = 0x10_000 + (di as u128) * 0x1000;
            ids.push(d);
            fx.device(d, "F", Some(1));
            for (fi, reps) in functions.iter().enumerate() {
                let f = d + 0x100 + fi as u128;
                fx.function(f, Some(d), 0x500, fi == 0);
                for (page, salt) in reps {
                    // Representation IDs vary independently of the function order.
                    let mut r = 0x100_000 + salt * 0x100 + f % 0x100 + (di as u128) * 0x10_000;
                    while !used.insert(r) {
                        r += 1;
                    }
                    fx.rep(r, PAGES[*page], 0x510, &[f], 0, 0);
                }
            }
        }
        assert_agree(&fx, &ids);
    }
}

// ---------------------------------------------------------------------------------------------------------
// Anchor cells: `ew_commands::numbering::anchor_cell` is the model-only copy of `RepAnchorCell` that
// online numbering orders by (normalisers see no derived data). The two must agree on every representation, for
// every anchor policy, orientation, slot override and frame resolution the derivation handles.

/// The QET grid frame's copy ID (`content/forms/ew.frame.qet-a4-landscape-grid.json`).
const FRAME_COPY: &str = "c80af135-34f8-574c-8f52-756bd24c7bd0";
/// The page every anchor case draws on.
const ANCHOR_PAGE: u128 = 0x701;
const MM: i64 = 1_000_000;
const ORIENTS: [&str; 8] = ["r0", "r90", "r180", "r270", "m0", "m90", "m180", "m270"];

/// A frame form with its own grid: 3 columns from index 1 with the labels I and II (the third has none: no cell),
/// 4 rows skipping I and O, below a 10 mm header band.
fn labelled_form() -> serde_json::Value {
    json!({
        "kind": "frame",
        "sheet": {"width": 297_000_000, "height": 210_000_000},
        "grid": {
            "header_band": {"num": 10_000_000, "den": 1},
            "columns": {"count": 3, "start_index": 1, "width": {"num": 20_000_000, "den": 1}, "labels": ["I", "II"]},
            "rows": {"count": 4, "height": {"num": 20_000_000, "den": 1}, "skip_io": true},
        },
    })
}

/// One frame resolution of `ew_derive::FrameGridOf`: page type, `Page.form`, `frames` shim (`null`: none),
/// whether the page has cells at all.
type FrameCase = (&'static str, Option<String>, serde_json::Value, bool);

/// The frame resolutions of `ew_derive::FrameGridOf`, one per case.
fn frame_cases() -> Vec<FrameCase> {
    let custom = uid(0x600);
    let nogrid = uid(0x601);
    vec![
        // The page's own form.
        ("multi_line", Some(FRAME_COPY.into()), json!(null), true),
        // Nothing configured: the built-in default grid.
        ("multi_line", None, json!(null), true),
        // The shim's default.
        ("multi_line", None, json!({"default": custom}), true),
        // The shim's entry of the page type wins over its default.
        (
            "multi_line",
            None,
            json!({"default": FRAME_COPY, "per_page_type": [{"page_type": "multi_line", "form": custom}]}),
            true,
        ),
        // An entry of another page type does not apply.
        (
            "multi_line",
            None,
            json!({"default": custom, "per_page_type": [{"page_type": "fluid", "form": FRAME_COPY}]}),
            true,
        ),
        // The page's form wins over the shim; a form without a grid has no cells.
        (
            "multi_line",
            Some(nogrid.clone()),
            json!({"default": FRAME_COPY}),
            false,
        ),
        ("multi_line", None, json!({"default": nogrid}), false),
        // Forms the project does not hold fall through to the built-in grid.
        (
            "multi_line",
            None,
            json!({"default": uid(0x777), "per_page_type": [{"page_type": "multi_line", "form": uid(0x778)}]}),
            true,
        ),
        // A malformed matching entry falls through to the default; a malformed shim to the built-in grid.
        (
            "multi_line",
            None,
            json!({"default": custom, "per_page_type": [{"page_type": "multi_line", "form": 1}, 7]}),
            true,
        ),
        ("multi_line", None, json!("not an object"), true),
        (
            "multi_line",
            None,
            json!({"default": 5, "per_page_type": 3}),
            true,
        ),
        // Title, contents and divider pages: no grid without configuration; the shim's default or entry applies.
        ("title_page", None, json!(null), false),
        ("table_of_contents", None, json!({"default": FRAME_COPY}), true),
        ("section_divider", None, json!(null), false),
        (
            "title_page",
            None,
            json!({"per_page_type": [{"page_type": "title_page", "form": custom}]}),
            true,
        ),
    ]
}

/// One symbol of the anchor cases: copy ID, anchor policy, graphics, text slots.
type AnchorSymbol = (
    u128,
    serde_json::Value,
    Vec<serde_json::Value>,
    Vec<serde_json::Value>,
);

/// The symbols of the anchor cases, by copy ID: every anchor policy (`origin`, `named`, `slot` with and without a
/// matching slot, `graphic_centre` with and without graphics, a policy of a newer format).
fn anchor_symbols(fx: &mut Fx) -> Vec<u128> {
    let rect = |x0: i64, y0: i64, x1: i64, y1: i64| json!({"rect": {"rect": [[x0, y0], [x1, y1]]}});
    let slot = |kind: &str, x: i64, y: i64| json!({"kind": kind, "pos": [x, y], "align": "centre"});
    let symbols: Vec<AnchorSymbol> = vec![
        (0x520, json!("origin"), vec![], vec![]),
        (0x521, json!({"named": [16 * MM, 8 * MM]}), vec![], vec![]),
        (
            0x522,
            json!({"slot": "xref"}),
            vec![],
            vec![slot("tag", 0, 0), slot("xref", 8 * MM, -8 * MM)],
        ),
        (
            0x523,
            json!({"slot": "plc_address"}),
            vec![],
            vec![slot("tag", 16 * MM, 16 * MM)],
        ),
        (
            0x524,
            json!("graphic_centre"),
            vec![
                rect(0, 0, 16 * MM, 32 * MM),
                json!({"circle": {"centre": [-3, 5], "r": 8 * MM}}),
                json!({"ellipse": {"rect": [[0, -8 * MM], [33 * MM, 8 * MM + 1]]}}),
            ],
            vec![],
        ),
        (0x525, json!("graphic_centre"), vec![], vec![]),
        (0x526, json!("a_policy_of_a_newer_format"), vec![], vec![]),
    ];
    let mut out = Vec::new();
    for (n, anchor, graphics, slots) in symbols {
        fx.symbol(n, 0x500, anchor, &[(0, 0, 0, 0)]);
        let doc = fx.lib.last_mut().expect("the symbol");
        if !graphics.is_empty() {
            doc["graphics"] = json!(graphics);
        }
        if !slots.is_empty() {
            doc["text_slots"] = json!(slots);
        }
        out.push(n);
    }
    out
}

/// The point at grid index `(kx, ky)` of the QET 10 px grid, in nm.
fn qet(kx: i64, ky: i64) -> (i64, i64) {
    let g = ew_units::Grid::QET_10PX;
    (g.at(kx).expect("fits").0, g.at(ky).expect("fits").0)
}

/// Asserts that both layers give every representation of `m` the same anchor cell; returns how many have one.
fn assert_anchor_cells_agree(m: &ew_model::Model, what: &str) -> usize {
    let q = Q::new(m);
    let mut with_cell = 0;
    for (rep, _) in q.reps().iter() {
        let derived = (*q.get::<ew_derive::RepAnchorCell>(rep)).clone();
        let ours = ew_commands::numbering::anchor_cell_in(m, rep);
        assert_eq!(ours, derived, "{what}: representation {rep}");
        with_cell += usize::from(derived.is_some());
    }
    with_cell
}

/// A fixture with the QET grid frame, the labelled frame (0x600), a frame without a grid (0x601), the anchor
/// symbols and one device whose main function the representations draw; the page is added by the caller.
fn anchor_fixture() -> (Fx, Vec<u128>) {
    let mut fx = Fx::new();
    fx.lib(
        serde_json::from_str(include_str!(
            "../../../../content/forms/ew.frame.qet-a4-landscape-grid.json"
        ))
        .unwrap(),
    );
    fx.lib(
        serde_json::from_str(include_str!(
            "../../../../content/forms/ew.titleblock.qet-a4.json"
        ))
        .unwrap(),
    );
    fx.lib_item("form", 0x600, labelled_form());
    fx.lib_item(
        "form",
        0x601,
        json!({"kind": "frame", "sheet": {"width": 297_000_000, "height": 210_000_000}}),
    );
    fx.fndef(0x500, ["ProtectionOvercurrent", "MCB", "1P"], &[(0, "1")]);
    let symbols = anchor_symbols(&mut fx);
    fx.device(0x1000, "F", Some(1))
        .function(0x1001, Some(0x1000), 0x500, true);
    (fx, symbols)
}

/// Each frame case with representations of every anchor policy, in every orientation, at points inside, on the
/// boundaries of and outside the drawing area (and off the grid), with and without a slot override and a
/// representation's own anchor policy.
#[test]
fn anchor_cells_agree_with_the_command_layer() {
    let points: Vec<(i64, i64)> = vec![
        qet(11, 38),
        qet(53, 14),
        qet(101, 62),
        qet(1, 1),
        qet(103, 10),
        qet(104, 10),
        qet(10, 66),
        qet(-5, 10),
        (25_000_000, 15_000_000),
        (25_000_001, 34_999_999),
        (45_000_000, 90_000_000),
    ];
    for (case, (kind, form, frames, cells)) in frame_cases().into_iter().enumerate() {
        let (mut fx, symbols) = anchor_fixture();
        if !frames.is_null() {
            fx.project_set("settings", json!({ "frames": frames }));
        }
        fx.page(ANCHOR_PAGE, 101, None, kind, &[], "anchors");
        fx.record(ANCHOR_PAGE)["grid"] = json!({"num": 7_937_500, "den": 3});
        if let Some(form) = &form {
            fx.record(ANCHOR_PAGE)["form"] = json!(form);
        }
        let mut n = 0x10_000u128;
        for (si, symbol) in symbols.iter().enumerate() {
            for (pi, (x, y)) in points.iter().enumerate() {
                // Two opposite orientations per symbol and point, rotating with them: every symbol, point and
                // orientation occurs, at a quarter of the full grid.
                for oi in [(si + pi) % 8, (si + pi + 4) % 8] {
                    let orient = &ORIENTS[oi];
                    fx.rep(n, ANCHOR_PAGE, *symbol, &[0x1001], *x, *y);
                    fx.record(n)["orient"] = json!(orient);
                    // Every third: the xref slot (index 1) dragged 16 mm in symbol coordinates; every fifth: the
                    // representation's own policy overrides the symbol's.
                    if (si + oi + pi) % 3 == 0 {
                        fx.record(n)["text_slots"] = json!([{"slot": 1, "pos": [16 * MM, 0]}]);
                    }
                    if (si + oi + pi) % 5 == 0 {
                        fx.record(n)["anchor"] = json!({"named": [-8 * MM, 24 * MM]});
                    }
                    n += 1;
                }
            }
        }
        let m = fx.build();
        let with_cell = assert_anchor_cells_agree(&m, &format!("frame case {case}"));
        assert_eq!(with_cell > 0, cells, "frame case {case}: {with_cell} cells");
    }
}

proptest! {
    // 32 cases per gate (the fixed grid of `anchor_cells_agree_with_the_command_layer` covers the shapes);
    // PROPTEST_CASES overrides it.
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Random anchors (a representation's named point or a dragged slot), orientations and positions on the QET grid
    /// frame and on the labelled frame: both layers give the same cell.
    #[test]
    fn random_anchor_cells_agree_with_the_command_layer(
        labelled in any::<bool>(),
        reps in proptest::collection::vec(
            (0usize..8, -60i64..360, -60i64..260, -40i64..40, -40i64..40, any::<bool>()),
            1..12,
        ),
    ) {
        let (mut fx, symbols) = anchor_fixture();
        fx.page(ANCHOR_PAGE, 101, None, "multi_line", &[], "anchors");
        fx.record(ANCHOR_PAGE)["grid"] = json!({"num": 7_937_500, "den": 3});
        fx.record(ANCHOR_PAGE)["form"] = json!(if labelled { uid(0x600) } else { FRAME_COPY.into() });
        for (i, (orient, x, y, ax, ay, slot)) in reps.iter().enumerate() {
            let n = 0x10_000 + i as u128;
            // Positions in 1 mm steps plus an odd remainder, so on- and off-grid points both occur.
            fx.rep(n, ANCHOR_PAGE, symbols[2], &[0x1001], x * MM + x % 7, y * MM - y % 5);
            fx.record(n)["orient"] = json!(ORIENTS[*orient]);
            if *slot {
                fx.record(n)["text_slots"] = json!([{"slot": 1, "pos": [ax * MM, ay * MM]}]);
            } else {
                fx.record(n)["anchor"] = json!({"named": [ax * MM, ay * MM]});
            }
        }
        let m = fx.build();
        assert_anchor_cells_agree(&m, "random");
    }
}

// ---------------------------------------------------------------------------------------------------------
// A valve terminal's supply and positions: the views (`ew_derive::terminal_supply`, `ValveSlots`) and what the commands
// do with them.

/// The terminal, the function its slotted box draws, and that box.
const VT: u128 = 0x7a00;
const VT_BOX_FN: u128 = 0x7a01;
const VT_BOX: u128 = 0x7a02;
/// The FnDefs beside the 5/2 valve body: no ports with a role; a supply's (ports 1, 3, 5, category `ValveTerminal`); a
/// port with the role of the supply on another definition.
const PLAIN: u128 = 0x7a03;
const SUPPLY: u128 = 0x7a04;
const PORT: u128 = 0x7a05;
/// Terminal parts of four positions, one of them tapping its supply gallery, and a supply plate part whose tap matches
/// nothing.
const VT_PART: u128 = 0x7a06;
const VT_TAPPING: u128 = 0x7a07;
const PLATE_PART_NOTHING: u128 = 0x7a09;
/// A device under the terminal that is a blanking plate, and one that stands in the row of modules.
const BLANKING: u128 = 0x7a13;
const MODULE_ROW: u128 = 0x7a10;

/// A child of the terminal: (device, position, part, functions as (function, FnDef); 0 is the valve body).
type Piece = (u128, Option<u32>, Option<u128>, &'static [(u128, u128)]);

/// One way a terminal's children stand, what the views say of its supply and position 1, and what Blanking plate on
/// position 1 removes (`None`: it is refused).
struct Terminal {
    what: &'static str,
    part: u128,
    own: &'static [(u128, u128)],
    pieces: &'static [Piece],
    supply: Option<u128>,
    holder: Option<u128>,
    blank: Option<&'static [u128]>,
}

const SUPPLY_FN: u128 = 0x7b20;
const PLATE: Piece = (0x7a20, None, None, &[(SUPPLY_FN, SUPPLY)]);
const VALVE_1: Piece = (0x7a11, Some(1), None, &[(0x7b11, 0)]);

const TERMINALS: [Terminal; 12] = [
    Terminal {
        what: "an own valve",
        part: VT_PART,
        own: &[],
        pieces: &[VALVE_1, PLATE],
        supply: Some(SUPPLY_FN),
        holder: Some(0x7a11),
        blank: Some(&[0x7a11]),
    },
    Terminal {
        what: "a blanking plate",
        part: VT_PART,
        own: &[],
        pieces: &[(BLANKING, Some(1), None, &[]), PLATE],
        supply: Some(SUPPLY_FN),
        holder: Some(BLANKING),
        blank: Some(&[]),
    },
    Terminal {
        what: "two valves on one position",
        part: VT_PART,
        own: &[],
        pieces: &[VALVE_1, (0x7a12, Some(1), None, &[(0x7b12, 0)]), PLATE],
        supply: Some(SUPPLY_FN),
        holder: Some(0x7a11),
        blank: Some(&[0x7a11]),
    },
    Terminal {
        what: "a supply plate numbered as the position",
        part: VT_PART,
        own: &[],
        pieces: &[(0x7a20, Some(1), None, &[(SUPPLY_FN, SUPPLY)])],
        supply: Some(SUPPLY_FN),
        holder: None,
        blank: None,
    },
    Terminal {
        what: "a supply plate numbered above the count",
        part: VT_PART,
        own: &[],
        pieces: &[(0x7a20, Some(9), None, &[(SUPPLY_FN, SUPPLY)])],
        supply: Some(SUPPLY_FN),
        holder: None,
        blank: Some(&[]),
    },
    Terminal {
        what: "a module and a valve both numbered 1",
        part: VT_PART,
        own: &[],
        pieces: &[(MODULE_ROW, Some(1), None, &[]), VALVE_1, PLATE],
        supply: Some(SUPPLY_FN),
        holder: Some(0x7a11),
        blank: Some(&[0x7a11]),
    },
    Terminal {
        what: "a device without functions on the position",
        part: VT_PART,
        own: &[],
        pieces: &[(0x7a30, Some(1), None, &[]), PLATE],
        supply: Some(SUPPLY_FN),
        holder: None,
        blank: None,
    },
    Terminal {
        what: "the terminal's own supply beside a plate",
        part: VT_PART,
        own: &[(0x7b30, SUPPLY)],
        pieces: &[PLATE],
        supply: Some(0x7b30),
        holder: None,
        blank: Some(&[]),
    },
    Terminal {
        what: "a plate of two pieces, the supply one second",
        part: VT_PART,
        own: &[],
        pieces: &[(0x7a20, None, None, &[(0x7b1f, PLAIN), (SUPPLY_FN, SUPPLY)])],
        supply: Some(SUPPLY_FN),
        holder: None,
        blank: Some(&[]),
    },
    Terminal {
        what: "a plate with a valve of its own",
        part: VT_PART,
        own: &[],
        pieces: &[(0x7a20, None, None, &[(0x7b1f, 0), (SUPPLY_FN, SUPPLY)])],
        supply: Some(SUPPLY_FN),
        holder: None,
        blank: Some(&[]),
    },
    Terminal {
        what: "a terminal whose part taps a port of its own",
        part: VT_TAPPING,
        own: &[(0x7b30, PORT)],
        pieces: &[],
        supply: Some(0x7b30),
        holder: None,
        blank: Some(&[]),
    },
    Terminal {
        what: "a plate whose tap matches nothing",
        part: VT_PART,
        own: &[],
        pieces: &[(0x7a20, None, Some(PLATE_PART_NOTHING), &[(SUPPLY_FN, PLAIN)])],
        supply: None,
        holder: None,
        blank: Some(&[]),
    },
];

/// The terminal of `case` drawn as its positions on page 102, every other function of it and of its children drawn
/// there too.
fn terminal_model(case: &Terminal) -> ew_model::Model {
    use ew_model::fixture::{PAGE_102, fndef, function, mini_project_parts, part, valve_52_fndef};

    let (project, mut records, _) = mini_project_parts();
    let mut lib = crate::common::library();
    let valve_body = valve_52_fndef();
    let body = valve_body.id;
    lib.push(ew_schema::LibDocument::Fndef(valve_body));
    for (def, supply) in [(PLAIN, false), (SUPPLY, true), (PORT, false)] {
        let mut copy = fndef(id(def), &["1", "3", "5"]);
        copy.item.contact_kind = ew_schema::ContactKind::Pole;
        if supply {
            let word = |w: &str| w.parse().expect("an identifier");
            copy.item.category = (word("ValveTerminal"), word("SupplyPlate"), word("Generic"));
        }
        let cps = copy.item.cps.iter().cloned().map(|mut cp| {
            cp.discipline = ew_schema::Discipline::Pneumatic;
            let role = match (def, cp.idx) {
                (SUPPLY | PORT, 0) => "supply1",
                (SUPPLY, 1) => "exhaust3",
                (SUPPLY, 2) => "exhaust5",
                _ => return cp,
            };
            cp.port_role = serde_json::from_value(json!(role)).expect("a port role");
            cp
        });
        let cps: Vec<_> = cps.collect();
        copy.item.cps = ew_schema::KeyedList::from_vec(cps).expect("distinct CP indexes");
        lib.push(ew_schema::LibDocument::Fndef(copy));
    }
    for (p, fluid) in [
        (VT_PART, json!({"positions": 4})),
        (
            VT_TAPPING,
            json!({"positions": 4, "galleries": [{"gallery": "supply1", "tap": "1"}]}),
        ),
        (
            PLATE_PART_NOTHING,
            json!({"galleries": [{"gallery": "supply1", "tap": "X9"}]}),
        ),
    ] {
        let mut copy = part(id(p), &format!("P-{p:x}"));
        copy.item.sections.fluid = Some(serde_json::from_value(fluid).expect("a fluid section"));
        lib.push(ew_schema::LibDocument::Part(copy));
    }
    let cfg = id::<ew_schema::PlcConfigProject>(0x7a0a);
    records.push(ew_schema::Record::PlcConfigProject(
        serde_json::from_value(json!({
            "$k": "plc_config_project", "id": cfg.to_string(), "name": "PLC1", "profile": "siemens-tia-intl@2027.1"
        }))
        .expect("a PLC project"),
    ));
    let uses = |p: u128| {
        serde_json::from_value(json!({"part": {"copy": id::<ew_schema::Part>(p).to_string()}, "qty": "1"}))
            .expect("a part use")
    };
    let mut terminal = ew_model::fixture::device(id(VT), "U", 61);
    terminal.aspects.plc_station = Some(
        serde_json::from_value(json!({"config_project": cfg.to_string(), "role": "valve_terminal"}))
            .expect("a station"),
    );
    terminal.parts.push(uses(case.part));
    records.push(ew_schema::Record::Device(terminal));

    let mut drawn = 0;
    let mut draw = |records: &mut Vec<ew_schema::Record>, (f, def): (u128, u128), device: u128, role| {
        let def = if def == 0 { body } else { id(def) };
        let made = function(id(f), id(device), def, role);
        records.push(ew_schema::Record::Function(made));
        drawn += 1;
        let rep = json!({
            "id": id::<ew_schema::Representation>(f + 0x1000).to_string(),
            "functions": [id::<ew_schema::Function>(f).to_string()],
            "page": PAGE_102.to_string(), "symbol": crate::common::SYM_TWO.to_string(),
            "pos": crate::common::pt(30 * crate::common::G, drawn * 4 * crate::common::G),
            "rep_type": "multi_line"
        });
        let rep = serde_json::from_value(rep).expect("a representation");
        records.push(ew_schema::Record::Representation(rep));
    };
    // The box's function is the terminal's main one.
    for &made in case.own {
        draw(&mut records, made, VT, ew_schema::FnRole::Aux);
    }
    for &(d, position, part, functions) in case.pieces {
        let mut child = ew_model::fixture::device(id(d), "Q", u32::try_from(d & 0xff).expect("small"));
        child.parent = Some(id(VT));
        child.position = position;
        child.parts.extend(part.map(uses));
        if d == BLANKING {
            child.kind = Some(ew_schema::DeviceKind::BlankingPlate);
        }
        if d == MODULE_ROW {
            child.aspects.plc_module = Some(Default::default());
        }
        records.push(ew_schema::Record::Device(child));
        for (i, &made) in functions.iter().enumerate() {
            let role = if i == 0 {
                ew_schema::FnRole::Main
            } else {
                ew_schema::FnRole::Aux
            };
            draw(&mut records, made, d, role);
        }
    }
    records.push(ew_schema::Record::Function(function(
        id(VT_BOX_FN),
        id(VT),
        id(PLAIN),
        ew_schema::FnRole::Main,
    )));
    let g = crate::common::G;
    let slotted = json!({
        "id": id::<ew_schema::Representation>(VT_BOX).to_string(),
        "functions": [id::<ew_schema::Function>(VT_BOX_FN).to_string()],
        "page": PAGE_102.to_string(), "symbol": crate::common::SYM_TWO.to_string(),
        "pos": crate::common::pt(3 * g, 3 * g), "rep_type": "multi_line",
        "box": {
            "outline": [crate::common::pt(0, 0), crate::common::pt(24 * g, 0),
                crate::common::pt(24 * g, 8 * g), crate::common::pt(0, 8 * g)],
            "slots": {"pitch": 6 * g}
        }
    });
    records.push(ew_schema::Record::Representation(
        serde_json::from_value(slotted).expect("the slotted box"),
    ));
    ew_model::Model::from_records(project, records, lib).expect("the terminal")
}

/// A command that answers for itself which function feeds a terminal, or who holds a position, parts from the views:
/// moving the box takes another symbol along, or Blanking plate removes another device.
#[test]
fn the_commands_answer_a_terminals_supply_and_positions_as_the_views_do() {
    use ew_commands::commands::{MoveReps, OccupancyParam, SetValveOccupancy};

    for case in &TERMINALS {
        let what = case.what;
        let model = terminal_model(case);
        let q = Q::new(&model);
        assert_eq!(
            ew_derive::terminal_supply(&q, id(VT)),
            case.supply.map(id),
            "{what}: supply"
        );
        // The nets, and so the checks, take the same function for what feeds the valves.
        let feeds = (q.get::<ew_derive::Galleries>(id(VT)).iter())
            .flat_map(|s| &s.members)
            .any(|at| matches!(at, ew_model::EndpointKey::Cp(f, _) if Some(*f) == case.supply.map(id)));
        assert_eq!(feeds, case.supply.is_some(), "{what}: feeds the galleries");
        let holder = q.get::<ew_derive::ValveSlots>(id(VT)).holder(1);
        assert_eq!(holder, case.holder.map(id), "{what}: holder");

        // Moving the box takes along the supply's symbol and the holder's, and no other.
        let places = |e: &ew_commands::Engine| -> std::collections::BTreeMap<_, _> {
            let q = Q::new(e.model());
            (q.reps().ids())
                .filter_map(|r| Some((r, q.reps().get(r)?.pos)))
                .collect()
        };
        let mut e = crate::common::engine(model.clone());
        let before = places(&e);
        e.execute(&MoveReps {
            reps: vec![id(VT_BOX)],
            delta: crate::common::pt(4 * crate::common::G, 2 * crate::common::G),
            steps: None,
            page: None,
            items: Vec::new(),
            routes: Vec::new(),
            connect: Vec::new(),
            into: None,
            keep: Default::default(),
        })
        .unwrap_or_else(|x| panic!("{what}: {x}"));
        let after = places(&e);
        let moved: std::collections::BTreeSet<_> = before
            .iter()
            .filter(|(rep, pos)| after.get(*rep) != Some(*pos))
            .map(|(rep, _)| *rep)
            .collect();
        let of_holder = (case.pieces.iter())
            .filter(|p| Some(p.0) == case.holder)
            .flat_map(|p| p.3.iter().map(|(f, _)| *f));
        let along = of_holder
            .chain(case.supply)
            .map(|f| id::<ew_schema::Representation>(f + 0x1000));
        let expected: std::collections::BTreeSet<_> = along.chain([id(VT_BOX)]).collect();
        assert_eq!(moved, expected, "{what}: moved with the box");

        // Blanking plate on position 1 removes the valve that holds it, and no device that holds none.
        let devices = |e: &ew_commands::Engine| -> std::collections::BTreeSet<_> {
            Q::new(e.model()).devices().ids().collect()
        };
        let mut e = crate::common::engine(model);
        let before = devices(&e);
        let blanked = e.execute(&SetValveOccupancy {
            module: id(VT),
            position: 1,
            occupancy: OccupancyParam::Blank { part: None },
            copies: Vec::new(),
        });
        assert_eq!(blanked.is_ok(), case.blank.is_some(), "{what}: {blanked:?}");
        let gone: Vec<_> = before.difference(&devices(&e)).copied().collect();
        let expected: Vec<_> = case.blank.unwrap_or_default().iter().map(|d| id(*d)).collect();
        assert_eq!(gone, expected, "{what}: removed");
    }
}
