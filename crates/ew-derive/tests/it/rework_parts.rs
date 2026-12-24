// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the rework list compares beside the wires (doc 13 §3.5): the parts of the devices in both states and the tubes,
//! on a project of its own with made-up parts. A fitter trusts the list: each kind of change here has a row that names
//! it.

use crate::common;

use common::{Fx, LIBRARY, id, uid};
use ew_derive::{Q, ReworkAction, ReworkItem, ReworkReason, ReworkSubject, rework, text::rework_changes};
use ew_mltext::LangTag;
use serde_json::{Value, json};

pub(crate) const FNDEF: u128 = 0x500;
pub(crate) const SYM: u128 = 0x510;
pub(crate) const PAGE: u128 = 0x100;
pub(crate) const VALVE: u128 = 0x201;
pub(crate) const CYLINDER: u128 = 0x202;
pub(crate) const BREAKER: u128 = 0x203;
const CABLE: u128 = 0x204;
pub(crate) const OLD: u128 = 0x810;
pub(crate) const NEW: u128 = 0x811;
const BLOCK: u128 = 0x812;
const NAMESAKE: u128 = 0x813;
pub(crate) const TUBE_6: u128 = 0x814;
pub(crate) const TUBE_8: u128 = 0x815;
pub(crate) const FITTING: u128 = 0x816;
const LEAD: u128 = 0x817;
pub(crate) const TUBE: u128 = 0x300;

fn part(fx: &mut Fx, n: u128, number: &str, maker: &str, unit: &str, sections: Value) {
    fx.lib_item(
        "part",
        n,
        json!({
            "meta": {}, "kind": "device", "part_number": number, "unit": unit, "sections": sections,
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": maker},
        }),
    );
}

/// The release: a valve, a cylinder, a breaker with the part OLD-1 and a cable of 5 m; one tube from the valve's port 1
/// to the cylinder's.
pub(crate) fn release() -> Fx {
    let mut fx = Fx::new();
    fx.project_set("settings", json!({"fluid": {"line_tags": "page_counter"}}));
    let port =
        |idx: u16| json!({"idx": idx, "designation": (idx + 1).to_string(), "discipline": "pneumatic"});
    fx.lib_item(
        "fndef",
        FNDEF,
        json!({"meta": {}, "category": ["Fluid", "Fluid", "Test"], "contact_kind": "pole",
            "cps": [port(0), port(1), port(2)]}),
    );
    fx.symbol(
        SYM,
        FNDEF,
        json!("origin"),
        &[(0, 0, 0, 0), (1, 1, 0, 1_000_000), (2, 2, 0, 2_000_000)],
    );
    part(&mut fx, OLD, "OLD-1", "Maker A", "piece", json!({}));
    part(&mut fx, NEW, "NEW-1", "Maker B", "piece", json!({}));
    part(&mut fx, BLOCK, "BLOCK-1", "Maker A", "piece", json!({}));
    part(&mut fx, NAMESAKE, "OLD-1", "Maker B", "piece", json!({}));
    part(&mut fx, FITTING, "FIT-1", "Maker A", "piece", json!({}));
    part(&mut fx, LEAD, "LEAD-1", "Maker A", "metre", json!({}));
    let tube = |od: i64, id: i64| json!({"fluid": {"tube": {"od": od, "id": id, "material": "pu"}}});
    part(
        &mut fx,
        TUBE_6,
        "TUBE-6",
        "Maker A",
        "metre",
        tube(6_000_000, 4_000_000),
    );
    part(
        &mut fx,
        TUBE_8,
        "TUBE-8",
        "Maker A",
        "metre",
        tube(8_000_000, 6_000_000),
    );
    fx.page(PAGE, 201, None, "fluid", &[], "fluid");
    for (n, letter, counter) in [(VALVE, "Q", 1), (CYLINDER, "M", 1), (BREAKER, "F", 1)] {
        fx.device(n, letter, Some(counter));
        fx.function(n + 0x1000, Some(n), FNDEF, true);
        fx.rep(n + 0x2000, PAGE, SYM, &[n + 0x1000], 0, n as i64 * 1_000_000);
    }
    uses(
        &mut fx,
        BREAKER,
        json!([{"part": {"copy": uid(OLD)}, "qty": "1"}]),
    );
    fx.device(CABLE, "W", Some(1));
    fx.record(CABLE)["cable"] = json!({"length": {"manual": 5_000_000_000_i64}});
    uses(&mut fx, CABLE, json!([{"part": {"copy": uid(LEAD)}, "qty": "1"}]));
    tube_between(
        &mut fx,
        TUBE,
        0,
        0,
        json!({"tube": {"part": {"copy": uid(TUBE_6)}}}),
    );
    fx
}

pub(crate) fn uses(fx: &mut Fx, device: u128, parts: Value) {
    fx.record(device)["parts"] = parts;
}

/// The tube `n` from the valve's port `from` to the cylinder's port `to`; its number is the last digit of `n` plus 1.
fn tube_between(fx: &mut Fx, n: u128, from: u16, to: u16, fluid: Value) {
    fx.push(json!({
        "$k": "connection", "id": uid(n), "page": uid(PAGE), "kind": {"fluid": fluid},
        "a": {"cp": [uid(VALVE + 0x1000), from]}, "b": {"cp": [uid(CYLINDER + 0x1000), to]},
        "number": {"assigned": {"counter": (n & 0xf) + 1}},
    }));
}

/// The rows from the release to what `change` makes of it, each as its action and its changes in English.
fn work(change: impl FnOnce(&mut Fx)) -> (Vec<ReworkItem>, Vec<(ReworkAction, String)>) {
    work_on(&release(), change)
}

/// [`work`] from the release `base`.
pub(crate) fn work_on(
    base: &Fx,
    change: impl FnOnce(&mut Fx),
) -> (Vec<ReworkItem>, Vec<(ReworkAction, String)>) {
    let mut now = base.clone();
    change(&mut now);
    let (b, a) = (base.build(), now.build());
    let items = rework(&Q::new(&b), &Q::new(&a));
    let en: LangTag = "en-GB".parse().expect("a tag");
    let words = |i: &ReworkItem| {
        let all = ew_derive::text::in_languages(&rework_changes(&i.changes));
        ew_derive::text_in(&all, Some(&en)).to_owned()
    };
    let rows = items.iter().map(|i| (i.action, words(i))).collect();
    (items, rows)
}

/// The finding: a breaker with the same tag and another part had no row, so the old one stayed in the cabinet.
#[test]
fn a_device_with_another_part_is_replaced() {
    let (items, rows) = work(|fx| uses(fx, BREAKER, json!([{"part": {"copy": uid(NEW)}, "qty": "1"}])));
    assert_eq!(
        rows,
        [(ReworkAction::ReplaceDevice, "part OLD-1 → NEW-1".to_owned())]
    );
    assert_eq!(items[0].subject, ReworkSubject::Device(id(BREAKER)));
}

/// Two makers' parts of one number are two parts, and the row says whose.
#[test]
fn a_part_of_one_number_from_another_maker_is_replaced() {
    let (_, rows) = work(|fx| {
        uses(
            fx,
            BREAKER,
            json!([{"part": {"copy": uid(NAMESAKE)}, "qty": "1"}]),
        )
    });
    assert_eq!(
        rows,
        [(
            ReworkAction::ReplaceDevice,
            "part Maker A OLD-1 → Maker B OLD-1".to_owned()
        )]
    );
}

/// The finding: a maker with another name in the project gave "Replace device" for every device of his. A maker is the
/// one the library names, whatever the project calls him; one of a release that knew only his key is he as well.
#[test]
fn a_maker_with_another_name_is_no_other_maker() {
    let copy = ew_ids::v5::lib_copy_id::<ew_schema::Manufacturer>(
        uid(LIBRARY).parse().expect("a UUID"),
        uid(0x9000).parse().expect("a UUID"),
    );
    let named = |fx: &mut Fx, name: &str| {
        fx.lib(
            json!({"$k": "manufacturer", "id": copy.to_string(), "library_id": uid(LIBRARY),
            "item_id": uid(0x9000), "version": "1.0.0", "sha256": common::sha(1), "key": "MA", "name": name}),
        );
    };
    let mut base = release();
    named(&mut base, "Maker A");
    let (_, rows) = work_on(&base, |fx| {
        fx.lib.retain(|d| d["$k"] != "manufacturer");
        named(fx, "Maker A Automation");
    });
    assert_eq!(rows, []);
    let (_, rows) = work_on(&release(), |fx| named(fx, "Maker A Automation"));
    assert_eq!(rows, []);
}

/// What stands beside a device's own part is a row too, and the device stays.
#[test]
fn an_added_part_is_fitted_and_the_device_stays() {
    let both = json!([{"part": {"copy": uid(OLD)}, "qty": "1"}, {"part": {"copy": uid(BLOCK)}, "qty": "2", "added": 1}]);
    let (_, rows) = work(|fx| uses(fx, BREAKER, both));
    assert_eq!(rows, [(ReworkAction::ChangeParts, "fit 2 × BLOCK-1".to_owned())]);
}

/// A device set to "not fitted" keeps its label and its symbol, and comes out of the cabinet.
#[test]
fn a_device_no_longer_fitted_is_removed() {
    let (items, rows) = work(|fx| fx.record(BREAKER)["state"] = json!("not_fitted"));
    assert_eq!(rows, [(ReworkAction::RemoveDevice, String::new())]);
    assert_eq!(items[0].subject, ReworkSubject::Device(id(BREAKER)));
}

/// Without a layout too a new thing's row says what goes in and where: its part, one a person made himself, with what
/// comes beside it, and its page; a cable its part. One without a part says that none is chosen.
#[test]
fn a_new_thing_names_its_part_and_its_page() {
    let mut base = release();
    let gone = [BREAKER, BREAKER + 0x1000, BREAKER + 0x2000, CABLE].map(uid);
    base.records.retain(|r| gone.iter().all(|g| r["id"] != json!(g)));
    let new = |parts: Value| {
        let (_, rows) = work_on(&base, |fx| {
            *fx = release();
            uses(fx, BREAKER, parts);
        });
        rows
    };
    let beside = json!([{"part": {"copy": uid(NEW)}, "qty": "1"},
                        {"part": {"copy": uid(BLOCK)}, "qty": "2", "added": 1}]);
    assert_eq!(
        new(beside),
        [
            (
                ReworkAction::MountDevice,
                "see page 201; NEW-1, 2 × BLOCK-1".to_owned()
            ),
            (ReworkAction::AddCable, "LEAD-1".to_owned()),
        ]
    );
    let bare = new(json!([]));
    assert_eq!(bare[0].1, "see page 201; no part is chosen for it");
}

/// A cable cut to another length: its part is the same, its metres are no pieces.
#[test]
fn a_cable_of_another_length_is_checked() {
    let (_, rows) = work(|fx| {
        fx.record(CABLE)["cable"] = json!({"length": {"manual": 8_000_000_000_i64}});
    });
    assert_eq!(
        rows,
        [(ReworkAction::CheckLength, "length 5000 → 8000 mm".to_owned())]
    );
}

/// The finding: two new tubes had no row. A tube added says what it is, one gone too.
#[test]
fn a_tube_added_and_a_tube_gone_have_a_row_each() {
    let (_, rows) = work(|fx| {
        tube_between(
            fx,
            TUBE + 1,
            1,
            1,
            json!({"tube": {"part": {"copy": uid(TUBE_8)}}}),
        );
    });
    assert_eq!(rows, [(ReworkAction::AddTube, "PU 8×6, TUBE-8".to_owned())]);
    let (_, rows) = work(|fx| fx.records.retain(|r| r["id"] != json!(uid(TUBE))));
    assert_eq!(rows, [(ReworkAction::PullTube, "PU 6×4, TUBE-6".to_owned())]);
}

/// The finding: a page renumbered gives its tubes new numbers, and both markers of each are written anew.
#[test]
fn a_tube_with_another_number_is_marked_anew_at_both_ends() {
    let (items, rows) = work(|fx| fx.record(PAGE)["folio"] = json!({"number": 210}));
    let tube = (items.iter())
        .position(|i| matches!(i.subject, ReworkSubject::Tube(_)))
        .expect("a row of the tube");
    assert_eq!(rows[tube].0, ReworkAction::Remark);
    assert_eq!(
        rows[tube].1.matches("201.1 → 210.1").count(),
        2,
        "{}",
        rows[tube].1
    );
    assert_eq!(items[tube].remarked, [0, 1]);
}

/// A kept tube of another size is laid anew; one whose end goes to another port is moved, and without lengths nobody
/// knows that it reaches; another fitting re-makes its end.
#[test]
fn a_changed_tube_says_what_changed() {
    let (_, rows) = work(|fx| {
        fx.record(TUBE)["kind"] = json!({"fluid": {"tube": {"part": {"copy": uid(TUBE_8)}}}});
    });
    assert_eq!(
        rows,
        [(
            ReworkAction::ReplaceTube,
            "tube PU 6×4, TUBE-6 → PU 8×6, TUBE-8".to_owned()
        )]
    );
    let (items, rows) = work(|fx| {
        fx.record(TUBE)["b"] = json!({"cp": [uid(CYLINDER + 0x1000), 2]});
    });
    assert_eq!(
        rows,
        [(ReworkAction::MoveEnd, "end -201M1:1 → -201M1:3".to_owned())]
    );
    assert_eq!(
        items[0].reasons,
        [ReworkReason::LengthUnknown(ew_derive::LengthOf::Tube)]
    );
    let (_, rows) = work(|fx| {
        fx.record(TUBE)["kind"]["fluid"]["fitting_b"] = json!({"copy": uid(FITTING)});
    });
    assert_eq!(
        rows,
        [(
            ReworkAction::RemakeEnd,
            "fitting at -201M1:1: — → FIT-1".to_owned()
        )]
    );
}

/// A tube whose record changed while its two ends stayed (drawn anew) is the tube it was.
#[test]
fn a_tube_drawn_again_between_its_ends_is_the_same_tube() {
    let (_, rows) = work(|fx| fx.record(TUBE)["id"] = json!(uid(0x30_0000)));
    assert_eq!(rows, []);
}

/// A wire or a tube whose part the release did not name, in the size and the colour it had, is the same thing in the
/// cabinet; another part is another thing.
#[test]
fn a_part_that_is_only_named_now_is_no_work() {
    let tube = |part: Option<u128>| {
        move |fx: &mut Fx| {
            let mut tube = json!({"od": 6_000_000, "id": 4_000_000, "material": "pu"});
            if let Some(p) = part {
                tube["part"] = json!({"copy": uid(p)});
            }
            fx.record(TUBE)["kind"] = json!({"fluid": {"tube": tube}});
        }
    };
    let mut base = release();
    tube(None)(&mut base);
    let (_, named) = work_on(&base, tube(Some(TUBE_6)));
    assert_eq!(named, []);
    let mut base = release();
    tube(Some(TUBE_6))(&mut base);
    let (_, other) = work_on(&base, tube(Some(TUBE_8)));
    assert_eq!(other.len(), 1, "{other:?}");
    assert_eq!(other[0].0, ReworkAction::ReplaceTube);
}
