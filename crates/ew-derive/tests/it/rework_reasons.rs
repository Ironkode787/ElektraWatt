// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The reasons of the rework list (doc 13 §3.5, "Reason"): each is a cause the release and now show, and a change whose
//! cause they do not tell apart has none. Three wires of one size land on the first CP of -K1 (0x1001), each from
//! another device: in the release 0x2001 and 0x2002 share a twin ferrule and 0x2003 takes its own.

use crate::common;

use common::{Fx, LIBRARY, id, uid};
use ew_derive::{
    Q, ReworkAction, ReworkItem, ReworkReason, ReworkSubject, WireRecordSet, WorkshopSetting, rework,
    text::rework_changes,
};
use ew_ids::{Id, Uuid, v5};
use ew_mltext::LangTag;
use ew_schema::Connection;
use serde_json::{Value, json};

const FNDEF: u128 = 0x500;
const SYM: u128 = 0x510;
const P1: u128 = 0x100;
/// The clamp the three wires land on, and the devices at their other ends.
const K1: u128 = 0x1001;
const W1: u128 = 0x2001;
const W2: u128 = 0x2002;
const W3: u128 = 0x2003;

/// Five devices of one two-CP function each on one page.
fn devices() -> Fx {
    let mut fx = Fx::new();
    fx.fndef(FNDEF, ["Misc", "Misc", "Plain"], &[(0, "1"), (1, "2")]);
    fx.symbol(SYM, FNDEF, json!("origin"), &[(0, 0, 0, 0), (1, 1, 0, 1_000_000)]);
    fx.page(P1, 1, None, "multi_line", &[], "one");
    for f in K1..=K1 + 4 {
        fx.device(f + 0x20_000, "K", Some(f as u32));
        fx.function(f, Some(f + 0x20_000), FNDEF, true);
        fx.rep(f + 0x10_000, P1, SYM, &[f], 0, f as i64 * 1_000_000);
    }
    fx
}

/// The wire `n` from the first CP of `from` to the first CP of `to`, 1.5 mm² with `more` overrides; it stores the
/// counter of its ID's last digits (`0x2003` is 1.3).
fn wire(fx: &mut Fx, n: u128, from: u128, to: u128, more: Value) {
    let mut overrides = json!({"csa": "1.5"});
    if let (Some(o), Some(m)) = (overrides.as_object_mut(), more.as_object()) {
        o.extend(m.clone());
    }
    fx.push(json!({
        "$k": "connection", "id": uid(n), "page": uid(P1),
        "a": {"cp": [uid(from), 0]}, "b": {"cp": [uid(to), 0]}, "overrides": overrides,
        "number": {"assigned": {"counter": n & 0xff}},
    }));
}

/// The release: 0x2001, 0x2002 and 0x2003 on -K1's first CP from -K2, -K3 and -K4.
fn release() -> Fx {
    let mut fx = devices();
    wire(&mut fx, W1, K1, K1 + 1, json!({}));
    wire(&mut fx, W2, K1, K1 + 2, json!({}));
    wire(&mut fx, W3, K1, K1 + 3, json!({}));
    fx
}

/// `fx` with its devices in a cabinet with a layout, -K5 in the field: a wire to -K5 is made on site.
fn located(mut fx: Fx) -> Fx {
    fx.node(0x900, "location", "CAB", None);
    fx.node(0x901, "location", "FLD", None);
    fx.push(json!({"$k": "layout_space", "id": uid(0x920), "location": uid(0x900)}));
    for f in K1..=K1 + 4 {
        let at = if f == K1 + 4 { 0x901 } else { 0x900 };
        fx.record(f + 0x20_000)["structure"] = json!({"location": uid(at)});
    }
    fx
}

/// The rework list from the release `base` to `now`.
fn work(base: &Fx, now: &Fx) -> (Vec<ReworkItem>, Q, Q) {
    let (b, a) = (base.build(), now.build());
    let (qb, qa) = (Q::new(&b), Q::new(&a));
    (rework(&qb, &qa), qb, qa)
}

/// The printed number of the wire `n` in `q`.
fn number(q: &Q, n: u128) -> String {
    let w: Id<Connection> = id(n);
    q.get::<WireRecordSet>(())
        .iter()
        .find(|r| r.wire.id == w)
        .and_then(|r| r.number.clone())
        .expect("a numbered wire")
}

/// The reasons of the row of the wire `n` with the action `action`.
fn reasons(items: &[ReworkItem], n: u128, action: ReworkAction) -> Vec<ReworkReason> {
    let w: Id<Connection> = id(n);
    items
        .iter()
        .find(|i| i.action == action && matches!(&i.subject, ReworkSubject::Wire(r) if r.wire.id == w))
        .unwrap_or_else(|| panic!("no {action:?} row of {n:#x}: {items:#?}"))
        .reasons
        .clone()
}

/// The clamp as the reasons name it.
fn clamp(items: &[ReworkItem]) -> String {
    items
        .iter()
        .flat_map(|i| &i.reasons)
        .find_map(|r| match r {
            ReworkReason::PartnerPulled { at, .. }
            | ReworkReason::PartnerLeft { at, .. }
            | ReworkReason::PartnerResized { at, .. }
            | ReworkReason::Joined { at, .. } => Some(at.clone()),
            _ => None,
        })
        .expect("a reason naming the clamp")
}

/// 0x2002 pulled: 0x2001 lost its partner, and 0x2003, which takes the twin now, is not said to land there anew (it
/// did in the release): its new partner was freed by the pull.
#[test]
fn a_pulled_partner_frees_the_wire_beside_it() {
    let base = release();
    let mut now = devices();
    wire(&mut now, W1, K1, K1 + 1, json!({}));
    wire(&mut now, W3, K1, K1 + 3, json!({}));
    let (items, qb, _) = work(&base, &now);
    let (at, pulled) = (clamp(&items), number(&qb, W2));
    assert_eq!(
        reasons(&items, W1, ReworkAction::RemakeEnd),
        vec![ReworkReason::PartnerPulled {
            at: at.clone(),
            partner: pulled.clone()
        }]
    );
    assert_eq!(
        reasons(&items, W3, ReworkAction::RemakeEnd),
        vec![ReworkReason::ClampPulled { at, wire: pulled }]
    );
}

/// 0x2002 moved off the clamp to -K5: 0x2001's partner left, and 0x2003 was freed by it.
#[test]
fn a_partner_moved_off_the_clamp_says_so() {
    let base = release();
    let mut now = devices();
    wire(&mut now, W1, K1, K1 + 1, json!({}));
    wire(&mut now, W2, K1 + 4, K1 + 2, json!({}));
    wire(&mut now, W3, K1, K1 + 3, json!({}));
    let (items, qb, _) = work(&base, &now);
    let at = clamp(&items);
    let moved = number(&qb, W2);
    assert_eq!(
        reasons(&items, W1, ReworkAction::RemakeEnd),
        vec![ReworkReason::PartnerLeft {
            at: at.clone(),
            partner: moved.clone(),
            was: None,
        }]
    );
    assert_eq!(
        reasons(&items, W3, ReworkAction::RemakeEnd),
        vec![ReworkReason::ClampLeft {
            at,
            wire: moved,
            was: None,
        }]
    );
}

/// A twin-ferrule partner deleted and drawn to another clamp takes a new number (1.9, matched by `same_wire` to the
/// release's 1.2), while 1.2 now belongs to another wire: the reason and the Change cell name it by the number on the
/// current papers with the old one beside it ("1.9 (was 1.2)"), never by the old number alone.
#[test]
fn a_renumbered_partner_that_left_the_clamp_names_its_current_number_and_the_old_one() {
    let base = release();
    let mut now = devices();
    wire(&mut now, W1, K1, K1 + 1, json!({}));
    // Drawn anew to -K5 (same end -K3 kept -> `same_wire` pairs old W2=1.2 with new 0x2009=1.9).
    wire(&mut now, 0x2009, K1 + 4, K1 + 2, json!({}));
    wire(&mut now, W3, K1, K1 + 3, json!({}));
    // Another unrelated wire (distinct ID) now carries the old number 1.2.
    now.push(json!({
        "$k": "connection", "id": uid(0x2012), "page": uid(P1),
        "a": {"cp": [uid(K1 + 3), 0]}, "b": {"cp": [uid(K1 + 4), 0]}, "overrides": {"csa": "1.5"},
        "number": {"assigned": {"counter": 2}},
    }));
    let (items, _, qa) = work(&base, &now);
    let cat = ew_derive::catalogue();
    let en: LangTag = "en-GB".parse().unwrap();
    let nl: LangTag = "nl-NL".parse().unwrap();
    let names = ew_derive::short_names(&qa);
    let w1 = items
        .iter()
        .find(|i| {
            i.action == ReworkAction::RemakeEnd
                && matches!(&i.subject, ReworkSubject::Wire(r) if r.wire.id == id(W1))
        })
        .expect("W1 Re-make end");
    let w3 = items
        .iter()
        .find(|i| {
            i.action == ReworkAction::RemakeEnd
                && matches!(&i.subject, ReworkSubject::Wire(r) if r.wire.id == id(W3))
        })
        .expect("W3 Re-make end");
    for lang in [&en, &nl] {
        let w1_reason = cat.text_for(
            &ew_derive::text::rework_reasons(&qa, &w1.reasons, &names),
            Some(lang),
        );
        let w1_change = cat.text_for(&rework_changes(&w1.changes), Some(lang));
        let w3_reason = cat.text_for(
            &ew_derive::text::rework_reasons(&qa, &w3.reasons, &names),
            Some(lang),
        );
        assert!(w1_reason.contains("1.9 (was 1.2)"), "{lang}: {w1_reason}");
        assert!(w1_change.contains("1.9 (was 1.2)"), "{lang}: {w1_change}");
        assert!(w3_reason.contains("1.9 (was 1.2)"), "{lang}: {w3_reason}");
    }
}

/// 0x2002 made 2.5 mm²: 0x2001's partner changed size, and 0x2003, its new partner, was freed by that.
#[test]
fn a_partner_of_another_size_says_so() {
    let base = release();
    let mut now = devices();
    wire(&mut now, W1, K1, K1 + 1, json!({}));
    wire(&mut now, W2, K1, K1 + 2, json!({"csa": "2.5"}));
    wire(&mut now, W3, K1, K1 + 3, json!({}));
    let (items, qb, _) = work(&base, &now);
    let at = clamp(&items);
    let resized = number(&qb, W2);
    assert_eq!(
        reasons(&items, W1, ReworkAction::RemakeEnd),
        vec![ReworkReason::PartnerResized {
            at: at.clone(),
            partner: resized.clone(),
            was: None,
        }]
    );
    assert_eq!(
        reasons(&items, W3, ReworkAction::RemakeEnd),
        vec![ReworkReason::ClampResized {
            at,
            wire: resized,
            was: None,
        }]
    );
}

/// A wire new on the clamp shares the ferrule of the one that stood alone there: that one says it lands there now.
#[test]
fn a_wire_new_on_the_clamp_joins_it() {
    let mut base = devices();
    wire(&mut base, W1, K1, K1 + 1, json!({}));
    let mut now = devices();
    wire(&mut now, W1, K1, K1 + 1, json!({}));
    wire(&mut now, W2, K1, K1 + 2, json!({}));
    let (items, _, qa) = work(&base, &now);
    let joined = reasons(&items, W1, ReworkAction::RemakeEnd);
    assert!(
        matches!(&joined[..], [ReworkReason::Joined { wire, .. }] if *wire == number(&qa, W2)),
        "{joined:?}"
    );
}

/// The workshop's Two wires in one clamp made a ferrule each: the twin's two wires say so by the setting's name.
#[test]
fn a_workshop_setting_says_its_name() {
    let base = release();
    let mut now = release();
    now.project_set("settings", json!({"workshop": {"two_wires": "ferrule_each"}}));
    let (items, _, _) = work(&base, &now);
    for w in [W1, W2] {
        assert_eq!(
            reasons(&items, w, ReworkAction::RemakeEnd),
            vec![ReworkReason::Setting(WorkshopSetting::TwoWires)]
        );
    }
}

/// A wire recoloured by hand whose partner is pulled: the colour is the row's own change and no new size, so the
/// re-made end still says why.
#[test]
fn a_new_colour_keeps_the_partners_reason() {
    let base = release();
    let mut now = devices();
    wire(&mut now, W1, K1, K1 + 1, json!({"colour": ["BU"]}));
    wire(&mut now, W3, K1, K1 + 3, json!({}));
    let (items, qb, _) = work(&base, &now);
    let row = reasons(&items, W1, ReworkAction::Replace);
    assert!(
        row.iter()
            .any(|r| matches!(r, ReworkReason::PartnerPulled { partner, .. } if *partner == number(&qb, W2))),
        "{row:?}"
    );
}

/// 0x2002's other end moved out of the cabinet: it is made on site, so 0x2001, the shop's wire it shared a twin with,
/// shares 0x2003's now (doc 13 §4.3 rule 3), and says so: its partner neither left the clamp nor changed size.
#[test]
fn a_twin_split_between_shop_and_site_says_so() {
    let base = located(release());
    let mut now = devices();
    wire(&mut now, W1, K1, K1 + 1, json!({}));
    wire(&mut now, W2, K1, K1 + 4, json!({}));
    wire(&mut now, W3, K1, K1 + 3, json!({}));
    let now = located(now);
    let (items, qb, _) = work(&base, &now);
    let row = reasons(&items, W1, ReworkAction::RemakeEnd);
    assert!(
        matches!(&row[..], [ReworkReason::SiteApart { partner, partner_on_site: true, .. }]
            if *partner == number(&qb, W2)),
        "{row:?}"
    );
}

/// The end of the wire `n` on -K1's first CP in `q`.
fn on_k1(q: &Q, n: u128) -> ew_derive::EndRecord {
    let w: Id<Connection> = id(n);
    q.get::<WireRecordSet>(())
        .iter()
        .find(|r| r.wire.id == w)
        .and_then(|r| {
            let i = r
                .wire
                .ends
                .iter()
                .position(|e| e.cp == ew_derive::CpRef::new(id(K1), 0))?;
            Some(r.ends[i].clone())
        })
        .expect("the wire on -K1")
}

/// On -K1's first CP a wire of the shop and one made on site: by the rule each takes a ferrule and the field wire joins
/// the shop's on site (doc 13 §4.3 rule 3), and the clamp counts them as one conductor, as their twin was before that
/// rule, so a project releases as it did (EW-POT-010). Set twin by hand, they pair with each other: the rule decides
/// only what nobody set.
#[test]
fn a_shop_and_a_site_wire_join_by_the_rule_and_pair_by_hand() {
    let mut fx = devices();
    wire(&mut fx, W1, K1, K1 + 1, json!({}));
    wire(&mut fx, W2, K1, K1 + 4, json!({}));
    let m = located(fx).build();
    let q = Q::new(&m);
    let shop = on_k1(&q, W1);
    assert!(
        !matches!(shop.treatment, ew_derive::EndTreatment::TwinFerrule { .. }),
        "{shop:?}"
    );
    assert_eq!(shop.joined_on_site, Some(id(W2)));
    let counts = ew_derive::clamp_conductors(&q.get::<WireRecordSet>(()));
    assert_eq!(
        counts.get(&ew_derive::CpRef::new(id(K1), 0)),
        Some(&1),
        "{counts:?}"
    );
    let mut by_hand = devices();
    for (n, to) in [(W1, K1 + 1), (W2, K1 + 4)] {
        wire(
            &mut by_hand,
            n,
            K1,
            to,
            json!({"end_a": {"treatment": "twin_ferrule"}}),
        );
    }
    let m = located(by_hand).build();
    let q = Q::new(&m);
    let partner = |n: u128| match on_k1(&q, n).treatment {
        ew_derive::EndTreatment::TwinFerrule { partner, .. } => partner,
        _ => None,
    };
    assert_eq!((partner(W1), partner(W2)), (Some(id(W2)), Some(id(W1))));
    assert_eq!(on_k1(&q, W1).joined_on_site, None);
}

/// The actions of the wire rows.
fn wire_actions(items: &[ReworkItem]) -> Vec<ReworkAction> {
    items
        .iter()
        .filter(|i| matches!(i.subject, ReworkSubject::Wire(_)))
        .map(|i| i.action)
        .collect()
}

/// A wire deleted and drawn again from the same clamp to another pin takes the next free number of its page (doc 08
/// §5.3), not the one it had; to the fitter it is the wire he has, one end moved: one Move end row. A number of one's
/// own names the wire: drawn again under another one, it is pulled and a new wire is added.
#[test]
fn a_wire_drawn_again_is_the_wire_the_fitter_has_unless_its_own_number_differs() {
    let mut base = devices();
    wire(&mut base, W1, K1, K1 + 1, json!({}));
    let mut now = devices();
    // The program's next free number on the page: 1.9, where the wire had 1.1.
    wire(&mut now, 0x2009, K1, K1 + 2, json!({}));
    let (items, _, _) = work(&base, &now);
    assert_eq!(wire_actions(&items), [ReworkAction::MoveEnd], "{items:#?}");
    base.record(W1)["number"] = json!({"frozen": "6A03"});
    now.record(0x2009)["number"] = json!({"frozen": "6A04"});
    let (items, _, _) = work(&base, &now);
    let mut actions = wire_actions(&items);
    actions.sort();
    assert_eq!(actions, [ReworkAction::Pull, ReworkAction::Add], "{items:#?}");
    now.record(0x2009)["number"] = json!({"frozen": "6A03"});
    let (items, _, _) = work(&base, &now);
    assert_eq!(
        wire_actions(&items),
        [ReworkAction::MoveEnd],
        "the same number of its own"
    );
}

/// The v5 copy ID of a fixture FnDef item in [`LIBRARY`], so `template_cps` pairs a device's part pattern with it.
fn fndef_copy_id(item: u128) -> String {
    v5::lib_copy_id::<ew_schema::FnDef>(Uuid::from_u128(LIBRARY), Uuid::from_u128(item)).to_string()
}

/// Adds a template-origin FnDef with item ID `item` and its exact v5 copy ID.
fn add_fndef(fx: &mut Fx, item: u128, category: [&str; 3], cps: Value) {
    fx.lib(json!({
        "$k": "fndef",
        "id": fndef_copy_id(item),
        "library_id": uid(LIBRARY),
        "item_id": uid(item),
        "version": "1.0.0",
        "sha256": common::sha((item % 251) as u8),
        "meta": {},
        "category": category,
        "contact_kind": "pole",
        "cps": cps,
    }));
}

/// Adds a symbol drawing FnDef `fndef_item` with CPs `0..count`.
fn add_sym(fx: &mut Fx, n: u128, fndef_item: u128, count: u16) {
    let cps: Vec<Value> = (0..count)
        .map(|i| json!({"idx": i, "fn_cp": i, "pos": [0, i64::from(i) * 1_000_000], "dir": "up"}))
        .collect();
    fx.lib_item(
        "symbol",
        n,
        json!({
            "meta": {},
            "name": "symbol",
            "fndef": {"library": uid(LIBRARY), "item": uid(fndef_item), "version_req": "^1"},
            "grid": {"num": 4_000_000, "den": 1},
            "cps": cps,
            "anchor": "origin",
        }),
    );
}

/// Adds a person's own part copy `copy_n` whose single template entry draws FnDef `fndef_item` with pattern `pins`.
fn add_own_part(
    fx: &mut Fx,
    copy_n: u128,
    number: &str,
    maker: &str,
    fndef_item: u128,
    pins: &[(u16, &str)],
    sections: Value,
) {
    let cp_pattern: Vec<Value> = pins
        .iter()
        .map(|(idx, d)| json!({"idx": idx, "designation": d}))
        .collect();
    let idx_list: Vec<u16> = pins.iter().map(|(idx, _)| *idx).collect();
    fx.lib_item(
        "part",
        copy_n,
        json!({
            "meta": {},
            "kind": "device",
            "part_number": number,
            "unit": "piece",
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": maker},
            "cp_pattern": cp_pattern,
            "function_template": [{
                "fndef": {"library": uid(LIBRARY), "item": uid(fndef_item), "version_req": "^1"},
                "main": true,
                "cps": idx_list,
            }],
            "sections": sections,
        }),
    );
}

/// Adds a person's own part copy `copy_n` with multiple template entries `[(fndef_item, main, &[pin_names])]`.
fn add_multi_part(fx: &mut Fx, copy_n: u128, number: &str, maker: &str, entries: &[(u128, bool, &[&str])]) {
    let mut cp_pattern = Vec::new();
    let mut template = Vec::new();
    let mut next_idx: u16 = 0;
    for &(fndef_item, main, names) in entries {
        let mut cps = Vec::new();
        for name in names {
            cp_pattern.push(json!({"idx": next_idx, "designation": name}));
            cps.push(next_idx);
            next_idx += 1;
        }
        template.push(json!({
            "fndef": {"library": uid(LIBRARY), "item": uid(fndef_item), "version_req": "^1"},
            "main": main,
            "cps": cps,
        }));
    }
    fx.lib_item(
        "part",
        copy_n,
        json!({
            "meta": {},
            "kind": "device",
            "part_number": number,
            "unit": "piece",
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": maker},
            "cp_pattern": cp_pattern,
            "function_template": template,
            "sections": {},
        }),
    );
}

/// Replaces the `cp_pattern` and template CP indices of part copy `copy_n` in place (as `part.edit_copy` does).
fn edit_part_pins(fx: &mut Fx, copy_n: u128, pins: &[(u16, &str)]) {
    let key = uid(copy_n);
    let doc = fx
        .lib
        .iter_mut()
        .find(|d| d["id"] == json!(key))
        .expect("the part copy");
    doc["cp_pattern"] = json!(
        pins.iter()
            .map(|(idx, d)| json!({"idx": idx, "designation": d}))
            .collect::<Vec<_>>()
    );
    doc["function_template"][0]["cps"] = json!(pins.iter().map(|(idx, _)| *idx).collect::<Vec<_>>());
}

/// The English rows of a rework list: `(action, change text)`.
fn rows_en(items: &[ReworkItem]) -> Vec<(ReworkAction, String)> {
    let en: LangTag = "en-GB".parse().expect("a tag");
    items
        .iter()
        .map(|i| {
            let all = ew_derive::text::in_languages(&rework_changes(&i.changes));
            (i.action, ew_derive::text_in(&all, Some(&en)).to_owned())
        })
        .collect()
}

/// Which connection point a wire's end is between two revisions (doc 13 §3.5, FT-2981): cases B1–B10 and a device set
/// Not fitted in either state, with a part a person made himself.
#[test]
fn ends_between_revisions() {
    use ReworkAction as A;

    const COIL_ITEM_A: u128 = 0x1_0600;
    const COIL_ITEM_B: u128 = 0x1_0601;
    const OTHER_ITEM: u128 = 0x1_0602;
    const TERM_ITEM: u128 = 0x1_0603;
    const VLV_ITEM: u128 = 0x1_0604;
    const BUS_ITEM: u128 = 0x1_0605;
    const SIL_ITEM: u128 = 0x1_0606;
    const SYM_A: u128 = 0x610;
    const SYM_B: u128 = 0x611;
    const SYM_OTHER: u128 = 0x612;
    const SYM_TERM: u128 = 0x613;
    const SYM_VLV: u128 = 0x614;
    const SYM_BUS: u128 = 0x615;
    const SYM_SIL: u128 = 0x616;
    const OWN_COIL: u128 = 0x800;
    const ALT_COIL_B: u128 = 0x801;
    const ALT_COIL_A: u128 = 0x802;
    const OWN_VLV: u128 = 0x803;
    const OWN_BUS: u128 = 0x804;
    const OWN_SIL: u128 = 0x805;
    const TUBE_PART: u128 = 0x806;
    const K1_DEV: u128 = 0x2_1001;
    const K1_FN: u128 = 0x1001;
    const K1_REP: u128 = 0x1_1001;
    const A9_DEV: u128 = 0x2_1002;
    const A9_FN: u128 = 0x1002;
    const A9_REP: u128 = 0x1_1002;
    const A8_DEV: u128 = 0x2_1003;
    const A8_FN: u128 = 0x1003;
    const A8_REP: u128 = 0x1_1003;
    const W_LINE: u128 = 0x2001;
    const W_JMP: u128 = 0x2002;
    const W_TWIN: u128 = 0x2003;
    const W_REDRAW: u128 = 0x2009;

    // Coil -K1 with an own part OWN-COIL-1 (pins 0:"13", 1:"14") and partner -A9 (0:"a", 1:"b"), wire W_LINE from
    // -K1:13 to -A9:a.
    let coil_base = |pins: &[(u16, &str)], marking: Option<&str>| -> Fx {
        let mut fx = Fx::new();
        if let Some(m) = marking {
            fx.project_set("settings", json!({"workshop": {"marking": m}}));
        }
        let cp_vals = |ps: &[(u16, &str)]| {
            json!(
                ps.iter()
                    .map(|(i, d)| json!({"idx": i, "designation": d}))
                    .collect::<Vec<_>>()
            )
        };
        add_fndef(&mut fx, COIL_ITEM_A, ["Coils", "Coils", "Relay"], cp_vals(pins));
        add_fndef(
            &mut fx,
            COIL_ITEM_B,
            ["Coils", "Coils", "Relay"],
            cp_vals(&[(0, "14"), (1, "13")]),
        );
        add_fndef(
            &mut fx,
            OTHER_ITEM,
            ["Misc", "Misc", "Plain"],
            cp_vals(&[(0, "a"), (1, "b")]),
        );
        add_sym(&mut fx, SYM_A, COIL_ITEM_A, pins.len() as u16);
        add_sym(&mut fx, SYM_B, COIL_ITEM_B, 2);
        add_sym(&mut fx, SYM_OTHER, OTHER_ITEM, 2);
        add_own_part(
            &mut fx,
            OWN_COIL,
            "OWN-COIL-1",
            "Maker A",
            COIL_ITEM_A,
            pins,
            json!({}),
        );
        add_own_part(
            &mut fx,
            ALT_COIL_B,
            "ALT-COIL-1",
            "Maker B",
            COIL_ITEM_B,
            &[(0, "14"), (1, "13")],
            json!({}),
        );
        add_own_part(
            &mut fx,
            ALT_COIL_A,
            "ALT-COIL-2",
            "Maker B",
            COIL_ITEM_A,
            &[(0, "14"), (1, "13")],
            json!({}),
        );
        fx.page(P1, 1, None, "multi_line", &[], "one");
        fx.device(K1_DEV, "K", Some(1))
            .with("parts", json!([{"part": {"copy": uid(OWN_COIL)}, "qty": "1"}]));
        fx.push(json!({
            "$k": "function", "id": uid(K1_FN), "device": uid(K1_DEV), "def": fndef_copy_id(COIL_ITEM_A),
        }));
        fx.rep(K1_REP, P1, SYM_A, &[K1_FN], 0, 1_000_000);
        fx.device(A9_DEV, "A", Some(9));
        fx.push(json!({
            "$k": "function", "id": uid(A9_FN), "device": uid(A9_DEV), "def": fndef_copy_id(OTHER_ITEM),
        }));
        fx.rep(A9_REP, P1, SYM_OTHER, &[A9_FN], 0, 2_000_000);
        fx.device(A8_DEV, "A", Some(8));
        fx.push(json!({
            "$k": "function", "id": uid(A8_FN), "device": uid(A8_DEV), "def": fndef_copy_id(OTHER_ITEM),
        }));
        fx.rep(A8_REP, P1, SYM_OTHER, &[A8_FN], 0, 3_000_000);
        fx.push(json!({
            "$k": "connection", "id": uid(W_LINE), "page": uid(P1),
            "a": {"cp": [uid(K1_FN), 0]}, "b": {"cp": [uid(A9_FN), 0]},
            "overrides": {"csa": "1.5"},
            "number": {"assigned": {"counter": 1}},
        }));
        fx
    };

    // Fluid valve -Q1 with own part OWN-VLV-1, cylinder -M1, and silencer -R1 for B10a/c/d.
    let fluid_base = |pins: &[(u16, &str)], valve_sections: Value| -> Fx {
        let mut fx = Fx::new();
        fx.project_set("settings", json!({"fluid": {"line_tags": "page_counter"}}));
        let port_cps: Value = json!(
            pins.iter()
                .map(|(i, d)| json!({"idx": i, "designation": d, "discipline": "pneumatic"}))
                .collect::<Vec<_>>()
        );
        add_fndef(&mut fx, VLV_ITEM, ["Fluid", "Fluid", "Valve"], port_cps);
        add_fndef(
            &mut fx,
            SIL_ITEM,
            ["Fluid", "Fluid", "Silencer"],
            json!([{"idx": 0, "designation": "1", "discipline": "pneumatic"}]),
        );
        add_sym(&mut fx, SYM_VLV, VLV_ITEM, pins.len() as u16);
        add_sym(&mut fx, SYM_SIL, SIL_ITEM, 1);
        add_own_part(
            &mut fx,
            OWN_VLV,
            "OWN-VLV-1",
            "Maker A",
            VLV_ITEM,
            pins,
            valve_sections,
        );
        add_own_part(
            &mut fx,
            OWN_SIL,
            "OWN-SIL-1",
            "Maker A",
            SIL_ITEM,
            &[(0, "1")],
            json!({"fluid": {"ports": [{"designation": "1", "connection": "external_thread", "thread": "g1/8"}]}}),
        );
        fx.lib_item(
            "part",
            TUBE_PART,
            json!({
                "meta": {}, "kind": "device", "part_number": "OWN-TUBE-6", "unit": "metre",
                "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"},
                "sections": {"fluid": {"tube": {"od": 6_000_000, "id": 4_000_000, "material": "pu"}}},
            }),
        );
        fx.page(P1, 201, None, "fluid", &[], "fluid");
        fx.device(K1_DEV, "Q", Some(1))
            .with("parts", json!([{"part": {"copy": uid(OWN_VLV)}, "qty": "1"}]));
        fx.push(json!({
            "$k": "function", "id": uid(K1_FN), "device": uid(K1_DEV), "def": fndef_copy_id(VLV_ITEM),
        }));
        fx.rep(K1_REP, P1, SYM_VLV, &[K1_FN], 0, 1_000_000);
        fx.device(A9_DEV, "M", Some(1));
        fx.push(json!({
            "$k": "function", "id": uid(A9_FN), "device": uid(A9_DEV), "def": fndef_copy_id(VLV_ITEM),
        }));
        fx.rep(A9_REP, P1, SYM_VLV, &[A9_FN], 0, 2_000_000);
        fx
    };

    // -K1 with an added block of two NO contacts, 53-54 and 63-64, and a wire at the second pin of each. The part
    // `number` of `maker` with the pins `is` takes the block's place; `given` are the pins the program numbered the
    // contacts on to, in both states.
    let block_replaced = |number: &str, maker: &str, is: [[&str; 2]; 2], given: Option<[[&str; 2]; 2]>| {
        const BLK_WAS: u128 = 0x840;
        const BLK_IS: u128 = 0x841;
        let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
        let was = [["53", "54"], ["63", "64"]];
        for (copy, number, maker, pins) in [
            (BLK_WAS, "OWN-BLK-A", "Maker A", was),
            (BLK_IS, number, maker, is),
        ] {
            let entries = [
                (COIL_ITEM_A, false, &pins[0][..]),
                (COIL_ITEM_A, false, &pins[1][..]),
            ];
            add_multi_part(&mut base, copy, number, maker, &entries);
        }
        for (i, to) in [(0u16, (A8_FN, 0u16)), (1, (A9_FN, 1))] {
            let f = 0x1021 + u128::from(i);
            let mut contact = json!({
                "$k": "function", "id": uid(f), "device": uid(K1_DEV), "role": "aux",
                "def": fndef_copy_id(COIL_ITEM_A), "added": 1, "template_entry": i,
            });
            if let Some(names) = given {
                let pins = &names[usize::from(i)];
                contact["cp_overrides"] = json!([
                    {"idx": 0, "designation": pins[0], "by_program": true},
                    {"idx": 1, "designation": pins[1], "by_program": true},
                ]);
            }
            base.push(contact);
            base.rep(
                0x1_1021 + u128::from(i),
                P1,
                SYM_A,
                &[f],
                0,
                4_000_000 + 1_000_000 * i64::from(i),
            );
            base.push(json!({
                "$k": "connection", "id": uid(0x2021 + u128::from(i)), "page": uid(P1),
                "a": {"cp": [uid(f), 1]}, "b": {"cp": [uid(to.0), to.1]},
                "overrides": {"csa": "1.5"},
                "number": {"assigned": {"counter": 5 + u32::from(i)}},
            }));
        }
        let mut now = base.clone();
        for (fx, copy) in [(&mut base, BLK_WAS), (&mut now, BLK_IS)] {
            fx.record(K1_DEV)["parts"] = json!([
                {"part": {"copy": uid(OWN_COIL)}, "qty": "1"},
                {"part": {"copy": uid(copy)}, "qty": "1", "added": 1},
            ]);
        }
        (base, now)
    };
    // The block's wires come off and go back on at `at`; the wire at the relay's own contact has no row.
    let taken_off = |items: &[ReworkItem], at: [&str; 2]| {
        let rows = rows_en(items);
        let mut again: Vec<&str> = (rows.iter())
            .filter(|(a, _)| *a == A::Reconnect)
            .map(|(_, t)| t.as_str())
            .collect();
        again.sort_unstable();
        let want = at.map(|pin| format!("at -1K1:{pin}, the wire stays"));
        let exchanged = rows.iter().any(|(a, _)| *a == A::ChangeParts);
        if again == want && wire_actions(items).len() == 2 && exchanged {
            Ok(())
        } else {
            Err(format!(
                "expected ChangeParts and Reconnect at {at:?}, got {rows:?}"
            ))
        }
    };

    // The block is another part: the contact with other pins says so itself (Move end, and no second row for that end),
    // the one that keeps its pins comes off and goes back.
    let moved_beside_a_kept = |items: &[ReworkItem]| {
        let rows = rows_en(items);
        match &(rows
            .iter()
            .filter(|(a, _)| *a != A::ChangeParts)
            .collect::<Vec<_>>())[..]
        {
            [(A::Reconnect, kept), (A::MoveEnd, moved)]
                if kept == "at -1K1:64, the wire stays" && moved.contains("-1K1:54 → -1K1:74") =>
            {
                Ok(())
            }
            _ => Err(format!(
                "expected MoveEnd -1K1:54 → -1K1:74 and Reconnect at -1K1:64, got {rows:?}"
            )),
        }
    };

    type Case<'a> = (
        &'static str,
        Box<dyn Fn() -> (Fx, Fx) + 'a>,
        Box<dyn Fn(&[ReworkItem]) -> Result<(), String> + 'a>,
    );

    let cases: Vec<Case<'_>> = vec![
        // B1 (FT-2981): 13 and 14 swap places in own part OWN-COIL-1; jumper (Bare/RingLug) and wire follow -> no row.
        (
            "B1: pins 13 and 14 swapped in own part",
            Box::new(|| {
                let mut base = coil_base(&[(0, "13"), (1, "14")], None);
                base.push(json!({
                    "$k": "connection", "id": uid(W_JMP), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN), 0]}, "b": {"cp": [uid(K1_FN), 1]},
                    "overrides": {"csa": "1.5", "end_a": {"treatment": "bare"}, "end_b": {"treatment": "ring_lug"}},
                    "number": {"assigned": {"counter": 2}},
                }));
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_COIL, &[(0, "14"), (1, "13")]);
                now.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                now.record(W_JMP)["a"] = json!({"cp": [uid(K1_FN), 1]});
                now.record(W_JMP)["b"] = json!({"cp": [uid(K1_FN), 0]});
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no row, got {rows:?}"))
                }
            }),
        ),
        // B1 (same_wire): wire deleted and redrawn from -K1:13 to -A9:b while 13 and 14 swapped -> one MoveEnd.
        (
            "B1_same_wire: wire redrawn to another pin while 13 and 14 swapped",
            Box::new(|| {
                let base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_COIL, &[(0, "14"), (1, "13")]);
                now.records.retain(|r| r["id"] != json!(uid(W_LINE)));
                now.push(json!({
                    "$k": "connection", "id": uid(W_REDRAW), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN), 1]}, "b": {"cp": [uid(A9_FN), 1]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 9}},
                }));
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.len() == 1 && rows[0].0 == A::MoveEnd && rows[0].1.contains("-1A9:a → -1A9:b") {
                    Ok(())
                } else {
                    Err(format!("expected one MoveEnd -1A9:a → -1A9:b, got {rows:?}"))
                }
            }),
        ),
        // B1 (reasons): twin ferrule partner on -K1:13 pulled while 13 and 14 swapped -> PartnerPulled kept.
        (
            "B1_reason: twin partner pulled while 13 and 14 swapped",
            Box::new(|| {
                let mut base = coil_base(&[(0, "13"), (1, "14")], None);
                base.push(json!({
                    "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN), 0]}, "b": {"cp": [uid(A8_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 3}},
                }));
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_COIL, &[(0, "14"), (1, "13")]);
                now.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                now.records.retain(|r| r["id"] != json!(uid(W_TWIN)));
                (base, now)
            }),
            Box::new(|items| {
                let remake = items.iter().find(|i| {
                    i.action == A::RemakeEnd
                        && matches!(&i.subject, ReworkSubject::Wire(w) if w.wire.id == id(W_LINE))
                });
                match remake {
                    Some(i)
                        if i.reasons.iter().any(
                            |r| matches!(r, ReworkReason::PartnerPulled { at, .. } if at == "-1K1:13"),
                        ) =>
                    {
                        Ok(())
                    }
                    other => Err(format!(
                        "expected RemakeEnd with PartnerPulled at -1K1:13, got {other:?} (all: {:?})",
                        rows_en(items)
                    )),
                }
            }),
        ),
        // B2: 13 renamed to 1 in own part -> no MoveEnd; Remark where destination marker prints the pin.
        (
            "B2: pin 13 renamed to 1",
            Box::new(|| {
                let base = coil_base(&[(0, "13"), (1, "14")], None);
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_COIL, &[(0, "1"), (1, "14")]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.len() == 1 && rows[0].0 == A::Remark && rows[0].1.contains("-1K1:13 → -1K1:1") {
                    Ok(())
                } else {
                    Err(format!("expected one Remark -1K1:13 → -1K1:1, got {rows:?}"))
                }
            }),
        ),
        // B3: both renamed and swapped (13, 14 -> 2, 1), wire kept its index -> no row (wire-number marker).
        (
            "B3: both renamed and swapped",
            Box::new(|| {
                let base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_COIL, &[(0, "2"), (1, "1")]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no row, got {rows:?}"))
                }
            }),
        ),
        // B4: a pin added (21) -> no row.
        (
            "B4: a pin added",
            Box::new(|| {
                let base = coil_base(&[(0, "13"), (1, "14")], None);
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_COIL, &[(0, "13"), (1, "14"), (2, "21")]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no row, got {rows:?}"))
                }
            }),
        ),
        // B5: a pin removed after the wire moved off it first -> MoveEnd (including when the kept pin shifts into its index).
        (
            "B5: a pin removed after wire moved first",
            Box::new(|| {
                let mut base = coil_base(&[(0, "13"), (1, "14"), (2, "21")], Some("wire_number"));
                base.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 2]});
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_COIL, &[(0, "13"), (1, "14")]);
                now.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.len() == 1 && rows[0].0 == A::MoveEnd && rows[0].1.contains("-1K1:21 → -1K1:14") {
                    Ok(())
                } else {
                    Err(format!("expected MoveEnd -1K1:21 → -1K1:14, got {rows:?}"))
                }
            }),
        ),
        (
            "B5_shifted: removed pin's index taken by kept pin",
            Box::new(|| {
                let base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                let mut now = base.clone();
                // Pin 13 removed; pin 14 now stands at index 0, where the moved wire lands.
                edit_part_pins(&mut now, OWN_COIL, &[(0, "14")]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.len() == 1 && rows[0].0 == A::MoveEnd && rows[0].1.contains("-1K1:13 → -1K1:14") {
                    Ok(())
                } else {
                    Err(format!("expected MoveEnd -1K1:13 → -1K1:14, got {rows:?}"))
                }
            }),
        ),
        // B6: another maker's part with another FnDef, 13 and 14 in the other order, wire followed by name -> ReplaceDevice + Reconnect at -K1:13, no MoveEnd.
        (
            "B6: other maker's part with other FnDef, 13 and 14 reversed",
            Box::new(|| {
                let base = coil_base(&[(0, "13"), (1, "14")], None);
                let mut now = base.clone();
                now.record(K1_DEV)["parts"] = json!([{"part": {"copy": uid(ALT_COIL_B)}, "qty": "1"}]);
                now.record(K1_FN)["def"] = json!(fndef_copy_id(COIL_ITEM_B));
                now.record(K1_REP)["symbol"] = json!(uid(SYM_B));
                now.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                let expected = vec![
                    (A::Reconnect, "at -1K1:13, the wire stays".to_owned()),
                    (A::ReplaceDevice, "part OWN-COIL-1 → ALT-COIL-1".to_owned()),
                ];
                if rows == expected {
                    Ok(())
                } else {
                    Err(format!("expected {expected:?}, got {rows:?}"))
                }
            }),
        ),
        // B7: another maker's part with the SAME FnDef, 13 and 14 in the other order, wire kept index 0 (prints 14) -> ReplaceDevice + MoveEnd -K1:13 → -K1:14.
        (
            "B7: other maker's part with same FnDef, 13 and 14 reversed",
            Box::new(|| {
                let base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                let mut now = base.clone();
                now.record(K1_DEV)["parts"] = json!([{"part": {"copy": uid(ALT_COIL_A)}, "qty": "1"}]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                let has_replace = rows
                    .iter()
                    .any(|(a, t)| *a == A::ReplaceDevice && t == "part OWN-COIL-1 → ALT-COIL-2");
                let has_move = rows
                    .iter()
                    .any(|(a, t)| *a == A::MoveEnd && t.contains("-1K1:13 → -1K1:14"));
                let has_reconnect = rows.iter().any(|(a, _)| *a == A::Reconnect);
                if has_replace && has_move && !has_reconnect && rows.len() == 2 {
                    Ok(())
                } else {
                    Err(format!(
                        "expected ReplaceDevice + MoveEnd -1K1:13 → -1K1:14 (no Reconnect), got {rows:?}"
                    ))
                }
            }),
        ),
        // B8: names swapped on the device itself (Properties cp_overrides), with own part and without a part -> MoveEnd 13 → 14.
        (
            "B8_own_part: names swapped on the device itself",
            Box::new(|| {
                let base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                let mut now = base.clone();
                now.record(K1_FN)["cp_overrides"] = json!([
                    {"idx": 0, "designation": "14"},
                    {"idx": 1, "designation": "13"},
                ]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.len() == 1 && rows[0].0 == A::MoveEnd && rows[0].1.contains("-1K1:13 → -1K1:14") {
                    Ok(())
                } else {
                    Err(format!("expected MoveEnd -1K1:13 → -1K1:14, got {rows:?}"))
                }
            }),
        ),
        (
            "B8_no_part: names swapped on a device without a part",
            Box::new(|| {
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                base.record(K1_DEV)["parts"] = json!([]);
                let mut now = base.clone();
                now.record(K1_FN)["cp_overrides"] = json!([
                    {"idx": 0, "designation": "14"},
                    {"idx": 1, "designation": "13"},
                ]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.len() == 1 && rows[0].0 == A::MoveEnd && rows[0].1.contains("-1K1:13 → -1K1:14") {
                    Ok(())
                } else {
                    Err(format!("expected MoveEnd -1K1:13 → -1K1:14, got {rows:?}"))
                }
            }),
        ),
        // B9a: two pins both named PE stay in order; moving from PE#1 to PE#2 is MoveEnd.
        (
            "B9_pe: two pins both named PE stay in order",
            Box::new(|| {
                let base = coil_base(&[(0, "PE"), (1, "PE")], Some("wire_number"));
                let mut now = base.clone();
                now.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.len() == 1 && rows[0].0 == A::MoveEnd && rows[0].1.contains("-1K1:PE#1 → -1K1:PE#2")
                {
                    Ok(())
                } else {
                    Err(format!("expected MoveEnd -1K1:PE#1 → -1K1:PE#2, got {rows:?}"))
                }
            }),
        ),
        // B9b: Swap sides on a terminal -> MoveEnd a → b.
        (
            "B9_swap_sides: swap sides on a terminal",
            Box::new(|| {
                const STRIP: u128 = 0x2_1010;
                let mut base = Fx::new();
                base.project_set("settings", json!({"workshop": {"marking": "wire_number"}}));
                add_fndef(
                    &mut base,
                    TERM_ITEM,
                    ["Terminals", "Terminals", "FeedThrough"],
                    json!([
                        {"idx": 0, "designation": "a", "level": 1, "side": "side1", "clamp": {"clamp": "a"}},
                        {"idx": 1, "designation": "b", "level": 1, "side": "side2", "clamp": {"clamp": "b"}},
                    ]),
                );
                add_fndef(
                    &mut base,
                    OTHER_ITEM,
                    ["Misc", "Misc", "Plain"],
                    json!([{"idx": 0, "designation": "a"}, {"idx": 1, "designation": "b"}]),
                );
                add_sym(&mut base, SYM_TERM, TERM_ITEM, 2);
                add_sym(&mut base, SYM_OTHER, OTHER_ITEM, 2);
                base.page(P1, 1, None, "multi_line", &[], "one");
                base.device(STRIP, "X", Some(1)).with("strip", json!({}));
                base.device(K1_DEV, "X", None).with(
                    "terminal",
                    json!({"strip": uid(STRIP), "seq": 1, "designation": "1"}),
                );
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN), "device": uid(K1_DEV), "def": fndef_copy_id(TERM_ITEM),
                }));
                base.rep(K1_REP, P1, SYM_TERM, &[K1_FN], 0, 1_000_000);
                base.device(A9_DEV, "A", Some(9));
                base.push(json!({
                    "$k": "function", "id": uid(A9_FN), "device": uid(A9_DEV), "def": fndef_copy_id(OTHER_ITEM),
                }));
                base.rep(A9_REP, P1, SYM_OTHER, &[A9_FN], 0, 2_000_000);
                base.push(json!({
                    "$k": "connection", "id": uid(W_LINE), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN), 0]}, "b": {"cp": [uid(A9_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 1}},
                }));
                let mut now = base.clone();
                now.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.len() == 1 && rows[0].0 == A::MoveEnd && rows[0].1.contains("-1X1:1/a → -1X1:1/b") {
                    Ok(())
                } else {
                    Err(format!("expected MoveEnd -1X1:1/a → -1X1:1/b, got {rows:?}"))
                }
            }),
        ),
        // B10a: a tube's port at another index in own fluid part -> no row.
        (
            "B10_tube: tube port swapped in own part",
            Box::new(|| {
                let mut base = fluid_base(&[(0, "1"), (1, "2")], json!({}));
                base.push(json!({
                    "$k": "connection", "id": uid(W_LINE), "page": uid(P1),
                    "kind": {"fluid": {"tube": {"part": {"copy": uid(TUBE_PART)}}}},
                    "a": {"cp": [uid(K1_FN), 0]}, "b": {"cp": [uid(A9_FN), 0]},
                    "number": {"assigned": {"counter": 1}},
                }));
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_VLV, &[(0, "2"), (1, "1")]);
                now.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no row, got {rows:?}"))
                }
            }),
        ),
        // B10b: a bus port at another index in own bus part -> no row.
        (
            "B10_bus: bus port swapped in own part",
            Box::new(|| {
                const BUS_CABLE: u128 = 0x2_1020;
                let mut base = Fx::new();
                add_fndef(
                    &mut base,
                    BUS_ITEM,
                    ["Plc", "Bus", "Port"],
                    json!([{"idx": 0, "designation": "P1"}, {"idx": 1, "designation": "P2"}]),
                );
                add_sym(&mut base, SYM_BUS, BUS_ITEM, 2);
                add_own_part(
                    &mut base,
                    OWN_BUS,
                    "OWN-BUS-1",
                    "Maker A",
                    BUS_ITEM,
                    &[(0, "P1"), (1, "P2")],
                    json!({}),
                );
                base.page(P1, 1, None, "multi_line", &[], "bus");
                base.device(K1_DEV, "U", Some(1))
                    .with("parts", json!([{"part": {"copy": uid(OWN_BUS)}, "qty": "1"}]));
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN), "device": uid(K1_DEV), "def": fndef_copy_id(BUS_ITEM),
                    "bus_port": {"interface": "X1", "bus": "profinet", "role": "slave", "address": "tbd"},
                }));
                base.rep(K1_REP, P1, SYM_BUS, &[K1_FN], 0, 1_000_000);
                base.device(A9_DEV, "U", Some(2));
                base.push(json!({
                    "$k": "function", "id": uid(A9_FN), "device": uid(A9_DEV), "def": fndef_copy_id(BUS_ITEM),
                    "bus_port": {"interface": "X1", "bus": "profinet", "role": "slave", "address": "tbd"},
                }));
                base.rep(A9_REP, P1, SYM_BUS, &[A9_FN], 0, 2_000_000);
                base.device(BUS_CABLE, "W", Some(1)).with("cable", json!({}));
                base.push(json!({
                    "$k": "connection", "id": uid(W_LINE), "page": uid(P1),
                    "kind": {"bus": {"cable": uid(BUS_CABLE)}},
                    "a": {"cp": [uid(K1_FN), 0]}, "b": {"cp": [uid(A9_FN), 0]},
                }));
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_BUS, &[(0, "P2"), (1, "P1")]);
                now.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no row, got {rows:?}"))
                }
            }),
        ),
        // B10c: a closed port at another index in own fluid part -> no row.
        (
            "B10_closure: closed port swapped in own part",
            Box::new(|| {
                let mut base = fluid_base(&[(0, "3"), (1, "5")], json!({}));
                base.record(K1_FN)["cp_overrides"] = json!([{"idx": 0, "closure": {"kind": "plug"}}]);
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_VLV, &[(0, "5"), (1, "3")]);
                now.record(K1_FN)["cp_overrides"] = json!([{"idx": 1, "closure": {"kind": "plug"}}]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no row, got {rows:?}"))
                }
            }),
        ),
        // B10d: a device screwed into a port (SeatAt::Port) at another index in own fluid part -> no row.
        (
            "B10_seat_port: port-mounted device on swapped port",
            Box::new(|| {
                let mut base = fluid_base(
                    &[(0, "3"), (1, "5")],
                    json!({"fluid": {"ports": [
                        {"designation": "3", "connection": "internal_thread", "thread": "g1/8"},
                        {"designation": "5", "connection": "internal_thread", "thread": "g1/8"},
                    ]}}),
                );
                base.device(A8_DEV, "R", Some(1))
                    .with("parts", json!([{"part": {"copy": uid(OWN_SIL)}, "qty": "1"}]));
                base.push(json!({
                    "$k": "function", "id": uid(A8_FN), "device": uid(A8_DEV), "def": fndef_copy_id(SIL_ITEM),
                }));
                base.rep(A8_REP, P1, SYM_SIL, &[A8_FN], 0, 3_000_000);
                base.push(json!({
                    "$k": "connection", "id": uid(W_LINE), "page": uid(P1),
                    "kind": {"fluid": {}},
                    "a": {"cp": [uid(A8_FN), 0]}, "b": {"cp": [uid(K1_FN), 0]},
                }));
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_VLV, &[(0, "5"), (1, "3")]);
                now.record(W_LINE)["b"] = json!({"cp": [uid(K1_FN), 1]});
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no row, got {rows:?}"))
                }
            }),
        ),
        // Not fitted in now (with pins swapped): wire is pulled, not paired back in.
        (
            "not_fitted_now: wire to Not fitted device in now is pulled even with swapped pins",
            Box::new(|| {
                let base = coil_base(&[(0, "13"), (1, "14")], None);
                let mut now = base.clone();
                edit_part_pins(&mut now, OWN_COIL, &[(0, "14"), (1, "13")]);
                now.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                now.record(A9_DEV)["state"] = json!("not_fitted");
                (base, now)
            }),
            Box::new(|items| {
                let actions: Vec<A> = items.iter().map(|i| i.action).collect();
                if actions == [A::RemoveDevice, A::Pull] {
                    Ok(())
                } else {
                    Err(format!(
                        "expected [RemoveDevice, Pull], got {actions:?}: {:?}",
                        rows_en(items)
                    ))
                }
            }),
        ),
        // Not fitted in base (with pins swapped): wire is added, not paired as kept.
        (
            "not_fitted_base: wire to Not fitted device in base is added even with swapped pins",
            Box::new(|| {
                let mut base = coil_base(&[(0, "13"), (1, "14")], None);
                base.record(A9_DEV)["state"] = json!("not_fitted");
                let mut now = coil_base(&[(0, "13"), (1, "14")], None);
                edit_part_pins(&mut now, OWN_COIL, &[(0, "14"), (1, "13")]);
                now.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                (base, now)
            }),
            Box::new(|items| {
                let actions: Vec<A> = items.iter().map(|i| i.action).collect();
                if actions == [A::MountDevice, A::Add] {
                    Ok(())
                } else {
                    Err(format!(
                        "expected [MountDevice, Add], got {actions:?}: {:?}",
                        rows_en(items)
                    ))
                }
            }),
        ),
        // M1 (with own part): two contacts of one relay (13-14 and 23-24) exchanged in Properties -> two MoveEnd rows.
        (
            "M1_own_part: two contacts exchanged in Properties with own part",
            Box::new(|| {
                const K1_FN2: u128 = 0x1011;
                const K1_REP2: u128 = 0x1_1011;
                const RLY_2NO: u128 = 0x820;
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                add_multi_part(
                    &mut base,
                    RLY_2NO,
                    "OWN-RLY-2NO",
                    "Maker A",
                    &[
                        (COIL_ITEM_A, true, &["13", "14"]),
                        (COIL_ITEM_A, false, &["23", "24"]),
                    ],
                );
                base.record(K1_DEV)["parts"] = json!([{"part": {"copy": uid(RLY_2NO)}, "qty": "1"}]);
                base.record(K1_FN)["template_entry"] = json!(0);
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN2), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A), "template_entry": 1,
                }));
                base.rep(K1_REP2, P1, SYM_A, &[K1_FN2], 0, 4_000_000);
                // Wire 1 on 14, wire 2 on 24.
                base.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                base.push(json!({
                    "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN2), 1]}, "b": {"cp": [uid(A8_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 3}},
                }));
                let mut now = base.clone();
                now.record(K1_FN)["cp_overrides"] = json!([
                    {"idx": 0, "designation": "23"},
                    {"idx": 1, "designation": "24"},
                ]);
                now.record(K1_FN2)["cp_overrides"] = json!([
                    {"idx": 0, "designation": "13"},
                    {"idx": 1, "designation": "14"},
                ]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                let m1 = rows
                    .iter()
                    .any(|(a, t)| *a == A::MoveEnd && t.contains("-1K1:14 → -1K1:24"));
                let m2 = rows
                    .iter()
                    .any(|(a, t)| *a == A::MoveEnd && t.contains("-1K1:24 → -1K1:14"));
                if rows.len() == 2 && m1 && m2 {
                    Ok(())
                } else {
                    Err(format!("expected two MoveEnd rows (14→24, 24→14), got {rows:?}"))
                }
            }),
        ),
        // M1 (without a part, second contact numbered on with by_program): two contacts exchanged -> two MoveEnd rows.
        (
            "M1_no_part: two contacts exchanged in Properties without a part",
            Box::new(|| {
                const K1_FN2: u128 = 0x1011;
                const K1_REP2: u128 = 0x1_1011;
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                base.record(K1_DEV)["parts"] = json!([]);
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN2), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A),
                    "cp_overrides": [
                        {"idx": 0, "designation": "23", "by_program": true},
                        {"idx": 1, "designation": "24", "by_program": true},
                    ],
                }));
                base.rep(K1_REP2, P1, SYM_A, &[K1_FN2], 0, 4_000_000);
                base.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                base.push(json!({
                    "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN2), 1]}, "b": {"cp": [uid(A8_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 3}},
                }));
                let mut now = base.clone();
                now.record(K1_FN)["cp_overrides"] = json!([
                    {"idx": 0, "designation": "23"},
                    {"idx": 1, "designation": "24"},
                ]);
                now.record(K1_FN2)["cp_overrides"] = json!([
                    {"idx": 0, "designation": "13"},
                    {"idx": 1, "designation": "14"},
                ]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                let m1 = rows
                    .iter()
                    .any(|(a, t)| *a == A::MoveEnd && t.contains("-1K1:14 → -1K1:24"));
                let m2 = rows
                    .iter()
                    .any(|(a, t)| *a == A::MoveEnd && t.contains("-1K1:24 → -1K1:14"));
                if rows.len() == 2 && m1 && m2 {
                    Ok(())
                } else {
                    Err(format!("expected two MoveEnd rows (14→24, 24→14), got {rows:?}"))
                }
            }),
        ),
        // M2 (added block, 73-74 listed first): 53-54/63-64 replaced by 73-74/63-64 -> MoveEnd 54 → 74, Reconnect at 64.
        (
            "M2_block_first: added block replaced (73-74 first)",
            Box::new(|| {
                const K1_FN2: u128 = 0x1011;
                const K1_FN3: u128 = 0x1012;
                const K1_REP2: u128 = 0x1_1011;
                const K1_REP3: u128 = 0x1_1012;
                const BLK1: u128 = 0x821;
                const BLK2: u128 = 0x822;
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                add_multi_part(
                    &mut base,
                    BLK1,
                    "OWN-BLK-1",
                    "Maker A",
                    &[
                        (COIL_ITEM_A, false, &["53", "54"]),
                        (COIL_ITEM_A, false, &["63", "64"]),
                    ],
                );
                add_multi_part(
                    &mut base,
                    BLK2,
                    "OWN-BLK-2A",
                    "Maker A",
                    &[
                        (COIL_ITEM_A, false, &["73", "74"]),
                        (COIL_ITEM_A, false, &["63", "64"]),
                    ],
                );
                base.record(K1_DEV)["parts"] = json!([
                    {"part": {"copy": uid(OWN_COIL)}, "qty": "1"},
                    {"part": {"copy": uid(BLK1)}, "qty": "1", "added": 1},
                ]);
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN2), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A), "added": 1, "template_entry": 0,
                }));
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN3), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A), "added": 1, "template_entry": 1,
                }));
                base.rep(K1_REP2, P1, SYM_A, &[K1_FN2], 0, 4_000_000);
                base.rep(K1_REP3, P1, SYM_A, &[K1_FN3], 0, 5_000_000);
                base.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN2), 1]});
                base.push(json!({
                    "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN3), 1]}, "b": {"cp": [uid(A8_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 3}},
                }));
                let mut now = base.clone();
                now.record(K1_DEV)["parts"] = json!([
                    {"part": {"copy": uid(OWN_COIL)}, "qty": "1"},
                    {"part": {"copy": uid(BLK2)}, "qty": "1", "added": 1},
                ]);
                (base, now)
            }),
            Box::new(|items| moved_beside_a_kept(items)),
        ),
        // M2 (added block, 73-74 listed second): 53-54/63-64 replaced by 63-64/73-74 -> MoveEnd 54 → 74, Reconnect at 64.
        (
            "M2_block_second: added block replaced (73-74 second)",
            Box::new(|| {
                const K1_FN2: u128 = 0x1011;
                const K1_FN3: u128 = 0x1012;
                const K1_REP2: u128 = 0x1_1011;
                const K1_REP3: u128 = 0x1_1012;
                const BLK1: u128 = 0x821;
                const BLK2: u128 = 0x823;
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                add_multi_part(
                    &mut base,
                    BLK1,
                    "OWN-BLK-1",
                    "Maker A",
                    &[
                        (COIL_ITEM_A, false, &["53", "54"]),
                        (COIL_ITEM_A, false, &["63", "64"]),
                    ],
                );
                add_multi_part(
                    &mut base,
                    BLK2,
                    "OWN-BLK-2B",
                    "Maker A",
                    &[
                        (COIL_ITEM_A, false, &["63", "64"]),
                        (COIL_ITEM_A, false, &["73", "74"]),
                    ],
                );
                base.record(K1_DEV)["parts"] = json!([
                    {"part": {"copy": uid(OWN_COIL)}, "qty": "1"},
                    {"part": {"copy": uid(BLK1)}, "qty": "1", "added": 1},
                ]);
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN2), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A), "added": 1, "template_entry": 0,
                }));
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN3), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A), "added": 1, "template_entry": 1,
                }));
                base.rep(K1_REP2, P1, SYM_A, &[K1_FN2], 0, 4_000_000);
                base.rep(K1_REP3, P1, SYM_A, &[K1_FN3], 0, 5_000_000);
                base.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN2), 1]});
                base.push(json!({
                    "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN3), 1]}, "b": {"cp": [uid(A8_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 3}},
                }));
                let mut now = base.clone();
                now.record(K1_DEV)["parts"] = json!([
                    {"part": {"copy": uid(OWN_COIL)}, "qty": "1"},
                    {"part": {"copy": uid(BLK2)}, "qty": "1", "added": 1},
                ]);
                now.record(K1_FN2)["template_entry"] = json!(1);
                now.record(K1_FN3)["template_entry"] = json!(0);
                (base, now)
            }),
            Box::new(|items| moved_beside_a_kept(items)),
        ),
        // M2 (first part, 3-4 listed first): contact drawn without a part (13-14, 23-24) gets first part (3-4, 23-24) -> MoveEnd 14 → 4.
        (
            "M2_first_part_first: first part prints 3-4 first",
            Box::new(|| {
                const K1_FN2: u128 = 0x1011;
                const K1_REP2: u128 = 0x1_1011;
                const PB_A: u128 = 0x824;
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                add_multi_part(
                    &mut base,
                    PB_A,
                    "OWN-PB-A",
                    "Maker A",
                    &[
                        (COIL_ITEM_A, true, &["3", "4"]),
                        (COIL_ITEM_A, false, &["23", "24"]),
                    ],
                );
                base.record(K1_DEV)["tag"] = json!({"letter": "S", "counter": 1});
                base.record(K1_DEV)["parts"] = json!([]);
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN2), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A),
                    "cp_overrides": [
                        {"idx": 0, "designation": "23", "by_program": true},
                        {"idx": 1, "designation": "24", "by_program": true},
                    ],
                }));
                base.rep(K1_REP2, P1, SYM_A, &[K1_FN2], 0, 4_000_000);
                base.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                base.push(json!({
                    "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN2), 1]}, "b": {"cp": [uid(A8_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 3}},
                }));
                let mut now = base.clone();
                now.record(K1_DEV)["parts"] = json!([{"part": {"copy": uid(PB_A)}, "qty": "1"}]);
                now.record(K1_FN)["template_entry"] = json!(0);
                now.record(K1_FN2)["template_entry"] = json!(1);
                now.record(K1_FN2)["cp_overrides"] = json!([]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                let wires: Vec<_> = rows.iter().filter(|(a, _)| *a != A::ChangeParts).collect();
                if wires.len() == 1 && wires[0].0 == A::MoveEnd && wires[0].1.contains("-1S1:14 → -1S1:4") {
                    Ok(())
                } else {
                    Err(format!(
                        "expected MoveEnd -1S1:14 → -1S1:4 (plus ChangeParts), got {rows:?}"
                    ))
                }
            }),
        ),
        // M2 (first part, 3-4 listed second): contact drawn without a part (13-14, 23-24) gets first part (23-24, 3-4) -> MoveEnd 14 → 4.
        (
            "M2_first_part_second: first part prints 3-4 second",
            Box::new(|| {
                const K1_FN2: u128 = 0x1011;
                const K1_REP2: u128 = 0x1_1011;
                const PB_B: u128 = 0x825;
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                add_multi_part(
                    &mut base,
                    PB_B,
                    "OWN-PB-B",
                    "Maker A",
                    &[
                        (COIL_ITEM_A, true, &["23", "24"]),
                        (COIL_ITEM_A, false, &["3", "4"]),
                    ],
                );
                base.record(K1_DEV)["tag"] = json!({"letter": "S", "counter": 1});
                base.record(K1_DEV)["parts"] = json!([]);
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN2), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A),
                    "cp_overrides": [
                        {"idx": 0, "designation": "23", "by_program": true},
                        {"idx": 1, "designation": "24", "by_program": true},
                    ],
                }));
                base.rep(K1_REP2, P1, SYM_A, &[K1_FN2], 0, 4_000_000);
                base.record(W_LINE)["a"] = json!({"cp": [uid(K1_FN), 1]});
                base.push(json!({
                    "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN2), 1]}, "b": {"cp": [uid(A8_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 3}},
                }));
                let mut now = base.clone();
                now.record(K1_DEV)["parts"] = json!([{"part": {"copy": uid(PB_B)}, "qty": "1"}]);
                now.record(K1_FN)["template_entry"] = json!(1);
                now.record(K1_FN2)["template_entry"] = json!(0);
                now.record(K1_FN2)["cp_overrides"] = json!([]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                let wires: Vec<_> = rows.iter().filter(|(a, _)| *a != A::ChangeParts).collect();
                if wires.len() == 1 && wires[0].0 == A::MoveEnd && wires[0].1.contains("-1S1:14 → -1S1:4") {
                    Ok(())
                } else {
                    Err(format!(
                        "expected MoveEnd -1S1:14 → -1S1:4 (plus ChangeParts), got {rows:?}"
                    ))
                }
            }),
        ),
        // Starter-style breaker (pins 1-2) gaining and losing its part: same pin names -> no wire row.
        (
            "M2_breaker_gain: breaker without a part gains its part (same names)",
            Box::new(|| {
                let mut base = coil_base(&[(0, "1"), (1, "2")], Some("wire_number"));
                base.record(K1_DEV)["tag"] = json!({"letter": "F", "counter": 1});
                base.record(K1_DEV)["parts"] = json!([]);
                let mut now = base.clone();
                now.record(K1_DEV)["parts"] = json!([{"part": {"copy": uid(OWN_COIL)}, "qty": "1"}]);
                (base, now)
            }),
            Box::new(|items| {
                let wires = wire_actions(items);
                if wires.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no wire row, got {:?}", rows_en(items)))
                }
            }),
        ),
        (
            "M2_breaker_lose: breaker with its part loses its part (same names)",
            Box::new(|| {
                let mut base = coil_base(&[(0, "1"), (1, "2")], Some("wire_number"));
                base.record(K1_DEV)["tag"] = json!({"letter": "F", "counter": 1});
                let mut now = base.clone();
                now.record(K1_DEV)["parts"] = json!([]);
                (base, now)
            }),
            Box::new(|items| {
                let wires = wire_actions(items);
                if wires.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no wire row, got {:?}", rows_en(items)))
                }
            }),
        ),
        // Starter-style relay (coil A1-A2 + contact 13-14) gaining and losing its part: same pin names -> no wire row.
        (
            "M2_relay_gain: relay without a part gains its part (same names)",
            Box::new(|| {
                const RLY_COIL_ITEM: u128 = 0x1_0610;
                const SYM_RLY_COIL: u128 = 0x620;
                const K1_FN2: u128 = 0x1011;
                const K1_REP2: u128 = 0x1_1011;
                const RLY_PART: u128 = 0x826;
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                add_fndef(
                    &mut base,
                    RLY_COIL_ITEM,
                    ["Coils", "Coils", "Relay"],
                    json!([{"idx": 0, "designation": "A1"}, {"idx": 1, "designation": "A2"}]),
                );
                add_sym(&mut base, SYM_RLY_COIL, RLY_COIL_ITEM, 2);
                add_multi_part(
                    &mut base,
                    RLY_PART,
                    "OWN-RLY-1",
                    "Maker A",
                    &[
                        (RLY_COIL_ITEM, true, &["A1", "A2"]),
                        (COIL_ITEM_A, false, &["13", "14"]),
                    ],
                );
                base.record(K1_DEV)["parts"] = json!([]);
                base.record(K1_FN)["def"] = json!(fndef_copy_id(RLY_COIL_ITEM));
                base.record(K1_REP)["symbol"] = json!(uid(SYM_RLY_COIL));
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN2), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A),
                }));
                base.rep(K1_REP2, P1, SYM_A, &[K1_FN2], 0, 4_000_000);
                base.push(json!({
                    "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN2), 1]}, "b": {"cp": [uid(A8_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 3}},
                }));
                let mut now = base.clone();
                now.record(K1_DEV)["parts"] = json!([{"part": {"copy": uid(RLY_PART)}, "qty": "1"}]);
                now.record(K1_FN)["template_entry"] = json!(0);
                now.record(K1_FN2)["template_entry"] = json!(1);
                (base, now)
            }),
            Box::new(|items| {
                let wires = wire_actions(items);
                if wires.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no wire row, got {:?}", rows_en(items)))
                }
            }),
        ),
        (
            "M2_relay_lose: relay with its part loses its part (same names)",
            Box::new(|| {
                const RLY_COIL_ITEM: u128 = 0x1_0610;
                const SYM_RLY_COIL: u128 = 0x620;
                const K1_FN2: u128 = 0x1011;
                const K1_REP2: u128 = 0x1_1011;
                const RLY_PART: u128 = 0x826;
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                add_fndef(
                    &mut base,
                    RLY_COIL_ITEM,
                    ["Coils", "Coils", "Relay"],
                    json!([{"idx": 0, "designation": "A1"}, {"idx": 1, "designation": "A2"}]),
                );
                add_sym(&mut base, SYM_RLY_COIL, RLY_COIL_ITEM, 2);
                add_multi_part(
                    &mut base,
                    RLY_PART,
                    "OWN-RLY-1",
                    "Maker A",
                    &[
                        (RLY_COIL_ITEM, true, &["A1", "A2"]),
                        (COIL_ITEM_A, false, &["13", "14"]),
                    ],
                );
                base.record(K1_DEV)["parts"] = json!([{"part": {"copy": uid(RLY_PART)}, "qty": "1"}]);
                base.record(K1_FN)["def"] = json!(fndef_copy_id(RLY_COIL_ITEM));
                base.record(K1_FN)["template_entry"] = json!(0);
                base.record(K1_REP)["symbol"] = json!(uid(SYM_RLY_COIL));
                base.push(json!({
                    "$k": "function", "id": uid(K1_FN2), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A), "template_entry": 1,
                }));
                base.rep(K1_REP2, P1, SYM_A, &[K1_FN2], 0, 4_000_000);
                base.push(json!({
                    "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                    "a": {"cp": [uid(K1_FN2), 1]}, "b": {"cp": [uid(A8_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 3}},
                }));
                let mut now = base.clone();
                now.record(K1_DEV)["parts"] = json!([]);
                now.record(K1_FN)["template_entry"] = Value::Null;
                now.record(K1_FN2)["template_entry"] = Value::Null;
                (base, now)
            }),
            Box::new(|items| {
                let wires = wire_actions(items);
                if wires.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no wire row, got {:?}", rows_en(items)))
                }
            }),
        ),
        // The same name elsewhere on the device: a contact deleted and drawn again takes its wire back -> no row.
        (
            "drawn_again: a contact deleted and drawn again with the same numbers",
            Box::new(|| {
                const DRAWN: u128 = 0x1011;
                const AGAIN: u128 = 0x1012;
                let base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                let with_contact = |f: u128| {
                    let mut fx = base.clone();
                    fx.push(json!({
                        "$k": "function", "id": uid(f), "device": uid(K1_DEV), "role": "aux",
                        "def": fndef_copy_id(COIL_ITEM_A),
                        "cp_overrides": [
                            {"idx": 0, "designation": "23", "by_program": true},
                            {"idx": 1, "designation": "24", "by_program": true},
                        ],
                    }));
                    fx.rep(0x1_1011, P1, SYM_A, &[f], 0, 4_000_000);
                    fx.push(json!({
                        "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                        "a": {"cp": [uid(f), 1]}, "b": {"cp": [uid(A8_FN), 0]},
                        "overrides": {"csa": "1.5"},
                        "number": {"assigned": {"counter": 3}},
                    }));
                    fx
                };
                (with_contact(DRAWN), with_contact(AGAIN))
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no row, got {rows:?}"))
                }
            }),
        ),
        // The old name is still printed: of two contacts that both printed 13-14 one becomes 23-24, and the wire at its
        // 14 goes to 24, not merely to a new marker.
        (
            "still_printed: one of two contacts of one name gets its own number",
            Box::new(|| {
                const SECOND: u128 = 0x1011;
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                base.push(json!({
                    "$k": "function", "id": uid(SECOND), "device": uid(K1_DEV), "role": "aux",
                    "def": fndef_copy_id(COIL_ITEM_A),
                }));
                base.rep(0x1_1011, P1, SYM_A, &[SECOND], 0, 4_000_000);
                base.push(json!({
                    "$k": "connection", "id": uid(W_TWIN), "page": uid(P1),
                    "a": {"cp": [uid(SECOND), 1]}, "b": {"cp": [uid(A8_FN), 0]},
                    "overrides": {"csa": "1.5"},
                    "number": {"assigned": {"counter": 3}},
                }));
                base.record(K1_DEV)["parts"] = json!([]);
                let mut now = base.clone();
                now.record(SECOND)["cp_overrides"] = json!([
                    {"idx": 0, "designation": "23"},
                    {"idx": 1, "designation": "24"},
                ]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                let moved = rows
                    .iter()
                    .any(|(a, t)| *a == A::MoveEnd && t.contains("→ -1K1:24"));
                if wire_actions(items).len() == 1 && moved {
                    Ok(())
                } else {
                    Err(format!("expected one MoveEnd to 24, got {rows:?}"))
                }
            }),
        ),
        // A name typed on a device without a part: the same place renamed -> a new marker, no Move end.
        (
            "renamed_no_part: pin 13 renamed to X on a device without a part",
            Box::new(|| {
                let mut base = coil_base(&[(0, "13"), (1, "14")], None);
                base.record(K1_DEV)["parts"] = json!([]);
                let mut now = base.clone();
                now.record(K1_FN)["cp_overrides"] = json!([{"idx": 0, "designation": "X"}]);
                (base, now)
            }),
            Box::new(|items| {
                let rows = rows_en(items);
                if rows.len() == 1 && rows[0].0 == A::Remark && rows[0].1.contains("-1K1:13 → -1K1:X") {
                    Ok(())
                } else {
                    Err(format!("expected one Remark -1K1:13 → -1K1:X, got {rows:?}"))
                }
            }),
        ),
        // A newer version of an added block renames a pin: the same place renamed -> no Move end.
        (
            "new_version: an added block's new version renames 53 to 55",
            Box::new(|| {
                const BLK_OLD: u128 = 0x830;
                const BLK_NEW: u128 = 0x831;
                let mut base = coil_base(&[(0, "13"), (1, "14")], Some("wire_number"));
                for (copy, pins) in [(BLK_OLD, ["53", "54"]), (BLK_NEW, ["55", "54"])] {
                    add_multi_part(
                        &mut base,
                        copy,
                        "OWN-BLK-3",
                        "Maker A",
                        &[(COIL_ITEM_A, false, &pins)],
                    );
                }
                base.record(K1_FN)["added"] = json!(1);
                base.record(K1_FN)["template_entry"] = json!(0);
                let mut now = base.clone();
                for (fx, copy) in [(&mut base, BLK_OLD), (&mut now, BLK_NEW)] {
                    fx.record(K1_DEV)["parts"] =
                        json!([{"part": {"copy": uid(copy)}, "qty": "1", "added": 1}]);
                }
                (base, now)
            }),
            Box::new(|items| {
                let wires = wire_actions(items);
                if wires.is_empty() {
                    Ok(())
                } else {
                    Err(format!("expected no wire row, got {:?}", rows_en(items)))
                }
            }),
        ),
        // The review before the 0.5.6 candidate, F4: an added block that another part takes the place of comes off,
        // and its wires with it.
        (
            "block: another maker's block of the same number and pins",
            Box::new(|| block_replaced("OWN-BLK-A", "Maker B", [["53", "54"], ["63", "64"]], None)),
            Box::new(|items| taken_off(items, ["54", "64"])),
        ),
        (
            "block: numbered on by the program",
            Box::new(|| {
                let given = Some([["23", "24"], ["33", "34"]]);
                block_replaced("OWN-BLK-B", "Maker A", [["53", "54"], ["63", "64"]], given)
            }),
            Box::new(|items| taken_off(items, ["24", "34"])),
        ),
    ];

    let mut failures = Vec::new();
    for (name, build, check) in cases {
        let (base, now) = build();
        let (items, _, _) = work(&base, &now);
        if let Err(msg) = check(&items) {
            failures.push(format!("{name}: {msg}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} case(s) failed:\n  {}",
        failures.len(),
        failures.join("\n  ")
    );
}
