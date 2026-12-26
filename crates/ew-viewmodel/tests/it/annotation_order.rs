// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A wire annotation prints its wires' colours in the order the wires stand in now (doc 06 §3.6), through the window:
//! after a move, a mirror and a drag of the Annotate tool either way.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::shell::Mode;
use serde_json::json;

/// Rule 2 (doc 06 §3.6 rows 25–27) through the window:
/// - Row 25: dragging the first wire's symbols past the third updates the annotation to "2.5 BU WH BK" while each
///   wire's own colour is unchanged; Undo restores.
/// - Row 26: Mirror (`tool.mirror_x`) flips two 3-pole symbols and their wires, updating the annotation to
///   "2.5 WH BU BK" while keeping the mark's place; Undo restores.
/// - Row 27 (level line): Annotate dragged right-to-left assigns colours in drag order and prints left-to-right
///   ("2.5 WH BU BK"); Undo restores.
/// - Row 27 (upright line): Annotate dragged downwards and dragged upwards across 3 horizontal wires assigns colours
///   in drag order and prints bottom-to-top ("2.5 WH BU BK" then "2.5 BK BU WH"); Undo restores.
#[test]
fn wire_annotation_prints_colours_in_current_wire_order() {
    let tmp = Tmp::new("annotation-wire-order");
    let mut shell = tmp.sample_in(Mode::Headless, true, "103");
    done(
        &mut shell,
        "page.new",
        json!({"folio": "108", "type": "multi_line", "title": "Order"}),
    );
    done(&mut shell, "pages.open", json!({"folio": "108"}));
    let p108 = common::tables(&shell).page;

    // Helper: place a 1-pole push-button at grid (gx, gy) on page 108 via command.run.
    let step: i64 = 2_645_833;
    let place_pb = |shell: &mut ew_viewmodel::shell::ShellModel,
                    gx: i64,
                    gy: i64|
     -> (ew_api::output::Uuid, ew_api::output::Uuid) {
        let before: std::collections::BTreeSet<_> = common::tables(shell).reps.iter().map(|r| r.id).collect();
        done(shell, "tool.place", json!({}));
        done(shell, "place.pick", json!({"part": "EW-GEN-PB-1"}));
        let sn = &shell.canvas().unwrap().page().snapper;
        let pt = sn.page_to_sheet((gx * step, gy * step));
        done(shell, "canvas.pointer", common::at(pt, json!({})));
        done(shell, "canvas.press", common::at(pt, json!({})));
        done(shell, "canvas.release", common::at(pt, json!({})));
        done(shell, "ui.dismiss", json!({}));
        let t = common::tables(shell);
        let rep = t
            .reps
            .iter()
            .find(|r| !before.contains(&r.id))
            .expect("placed rep");
        (rep.id, rep.functions[0])
    };
    let wire_between = |shell: &mut ew_viewmodel::shell::ShellModel,
                        f_top: ew_api::output::Uuid,
                        f_bot: ew_api::output::Uuid|
     -> ew_api::output::Uuid {
        let t = common::tables(shell);
        if let Some(existing) = t.connections.iter().find(|c| {
            let has = |f: ew_api::output::Uuid| {
                matches!(&c.a, ew_api::output::TableEnd::Cp { function, .. } if *function == f)
                    || matches!(&c.b, ew_api::output::TableEnd::Cp { function, .. } if *function == f)
            };
            has(f_top) && has(f_bot)
        }) {
            return existing.id;
        }
        let p_top = t
            .cps
            .iter()
            .find(|c| c.function == f_top && c.idx == 1)
            .expect("top pin")
            .at;
        let p_bot = t
            .cps
            .iter()
            .find(|c| c.function == f_bot && c.idx == 0)
            .expect("bot pin")
            .at;
        let before: std::collections::BTreeSet<_> = t.connections.iter().map(|c| c.id).collect();
        done(
            shell,
            "command.run",
            json!({
                "cmd": "connection.draw",
                "params": {
                    "page": p108.to_string(),
                    "a": {"cp": {"function": f_top.to_string(), "idx": 1}},
                    "b": {"cp": {"function": f_bot.to_string(), "idx": 0}},
                    "route": [[p_top.0, p_top.1], [p_bot.0, p_bot.1]],
                }
            }),
        );
        common::tables(shell)
            .connections
            .iter()
            .find(|c| !before.contains(&c.id))
            .expect("drawn wire")
            .id
    };

    // Build 3 parallel vertical wires at columns 20, 28, 36.
    let (r_t1, f_t1) = place_pb(&mut shell, 20, 14);
    let (r_b1, f_b1) = place_pb(&mut shell, 20, 32);
    let (_r_t2, f_t2) = place_pb(&mut shell, 28, 14);
    let (_r_b2, f_b2) = place_pb(&mut shell, 28, 32);
    let (_r_t3, f_t3) = place_pb(&mut shell, 36, 14);
    let (_r_b3, f_b3) = place_pb(&mut shell, 36, 32);
    let w1 = wire_between(&mut shell, f_t1, f_b1);
    let w2 = wire_between(&mut shell, f_t2, f_b2);
    let w3 = wire_between(&mut shell, f_t3, f_b3);

    // Helper: drag the Annotate tool from `from_page` to `to_page`, type fields, and finish.
    let annotate = |shell: &mut ew_viewmodel::shell::ShellModel,
                    from_p: (i64, i64),
                    to_p: (i64, i64),
                    csa: &str,
                    colours: &str| {
        done(shell, "tool.marker", json!({}));
        let sn = &shell.canvas().unwrap().page().snapper;
        let (a, b) = (sn.page_to_sheet(from_p), sn.page_to_sheet(to_p));
        done(shell, "canvas.pointer", common::at(a, json!({})));
        done(shell, "canvas.press", common::at(a, json!({})));
        done(shell, "canvas.pointer", common::at(b, json!({})));
        done(shell, "canvas.release", common::at(b, json!({})));
        done(shell, "marker.fields", json!({"csa": csa, "colours": colours}));
        done(shell, "tool.finish", json!({}));
        done(shell, "ui.dismiss", json!({}));
    };
    let marker_texts = |shell: &ew_viewmodel::shell::ShellModel| -> Vec<String> {
        common::tables(shell)
            .items
            .iter()
            .filter(|i| i.kind == "wire_marker")
            .filter_map(|i| i.text.clone())
            .collect()
    };
    let wire_colour = |shell: &mut ew_viewmodel::shell::ShellModel, cid: ew_api::output::Uuid| -> String {
        done(shell, "select.set", json!({"ids": [cid.to_string()]}));
        let sheet = shell.property_grid().sheet().expect("wire properties");
        sheet
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|r| r.key == "connection/overrides.colour")
            .map(|r| match &r.value {
                ew_api::output::RowValue::One { text, .. } => text.clone(),
                _ => String::new(),
            })
            .unwrap_or_default()
    };

    // Row 27 (level line, right to left): rightmost wire gets BK, middle BU, leftmost WH; prints "2.5 WH BU BK".
    let y_cross = 23 * step;
    annotate(
        &mut shell,
        (40 * step, y_cross),
        (16 * step, y_cross),
        "2.5",
        "BK, BU, WH",
    );
    assert_eq!(
        wire_colour(&mut shell, w3),
        "BK",
        "rightmost wire got first typed colour"
    );
    assert_eq!(
        wire_colour(&mut shell, w2),
        "BU",
        "middle wire got second typed colour"
    );
    assert_eq!(
        wire_colour(&mut shell, w1),
        "WH",
        "leftmost wire got third typed colour"
    );
    assert_eq!(
        marker_texts(&shell),
        vec!["2.5 WH BU BK"],
        "level annotation drawn right-to-left still prints left-to-right"
    );
    done(&mut shell, "edit.undo", json!({}));
    assert!(marker_texts(&shell).is_empty(), "undo removed annotation");

    // Row 25: annotate left-to-right ("2.5 BK BU WH"), then move first pair past third -> "2.5 BU WH BK".
    annotate(
        &mut shell,
        (16 * step, y_cross),
        (40 * step, y_cross),
        "2.5",
        "BK, BU, WH",
    );
    assert_eq!(marker_texts(&shell), vec!["2.5 BK BU WH"]);
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "rep.move", "params": {"reps": [r_t1.to_string(), r_b1.to_string()], "steps": [24, 0]}}),
    );
    assert_eq!(
        marker_texts(&shell),
        vec!["2.5 BU WH BK"],
        "moving first wire past third updates annotation order"
    );
    assert_eq!(
        (
            wire_colour(&mut shell, w1),
            wire_colour(&mut shell, w2),
            wire_colour(&mut shell, w3)
        ),
        ("BK".into(), "BU".into(), "WH".into()),
        "each wire keeps its own colour"
    );
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(marker_texts(&shell), vec!["2.5 BK BU WH"], "undo restores order");
    done(&mut shell, "edit.undo", json!({}));

    // Row 26: Mirror on two 3-pole symbols wired with 3 vertical wires on page 108.
    let place_mcb3 = |shell: &mut ew_viewmodel::shell::ShellModel,
                      gx: i64,
                      gy: i64|
     -> (ew_api::output::Uuid, Vec<ew_api::output::Uuid>) {
        let before: std::collections::BTreeSet<_> = common::tables(shell).reps.iter().map(|r| r.id).collect();
        done(shell, "tool.place", json!({}));
        done(shell, "place.pick", json!({"part": "EW-GEN-MCB-3"}));
        let sn = &shell.canvas().unwrap().page().snapper;
        let pt = sn.page_to_sheet((gx * step, gy * step));
        done(shell, "canvas.pointer", common::at(pt, json!({})));
        done(shell, "canvas.press", common::at(pt, json!({})));
        done(shell, "canvas.release", common::at(pt, json!({})));
        done(shell, "ui.dismiss", json!({}));
        let t = common::tables(shell);
        let rep = t
            .reps
            .iter()
            .find(|r| !before.contains(&r.id))
            .expect("placed 3-pole MCB");
        (rep.id, rep.functions.clone())
    };
    let (mcb_top, fns_top) = place_mcb3(&mut shell, 65, 14);
    let (mcb_bot, fns_bot) = place_mcb3(&mut shell, 65, 32);
    // Find the 3 bottom pins of `mcb_top` and the 3 top pins of `mcb_bot`, ordered left to right.
    let (top_pins, bot_pins) = {
        let t = common::tables(&shell);
        let mut tp: Vec<_> = t
            .cps
            .iter()
            .filter(|c| fns_top.contains(&c.function))
            .cloned()
            .collect();
        let max_ty = tp.iter().map(|c| c.at.1).max().unwrap();
        tp.retain(|c| c.at.1 == max_ty);
        tp.sort_by_key(|c| c.at.0);
        let mut bp: Vec<_> = t
            .cps
            .iter()
            .filter(|c| fns_bot.contains(&c.function))
            .cloned()
            .collect();
        let min_by = bp.iter().map(|c| c.at.1).min().unwrap();
        bp.retain(|c| c.at.1 == min_by);
        bp.sort_by_key(|c| c.at.0);
        (tp, bp)
    };
    assert_eq!(top_pins.len(), 3, "3 bottom pins on top 3-pole MCB");
    assert_eq!(bot_pins.len(), 3, "3 top pins on bottom 3-pole MCB");
    let mut xs = Vec::new();
    let mut y_mcb = 0i64;
    for i in 0..3 {
        let (a, b) = (&top_pins[i], &bot_pins[i]);
        let exists = common::tables(&shell).connections.iter().find(|c| {
            let matches_cp = |e: &ew_api::output::TableEnd, cp: &ew_api::output::TableCp| {
                matches!(e, ew_api::output::TableEnd::Cp { function, idx } if *function == cp.function && *idx == cp.idx)
            };
            (matches_cp(&c.a, a) && matches_cp(&c.b, b)) || (matches_cp(&c.a, b) && matches_cp(&c.b, a))
        }).map(|c| c.id);
        let cid = match exists {
            Some(id) => id,
            None => {
                let before: std::collections::BTreeSet<_> =
                    common::tables(&shell).connections.iter().map(|c| c.id).collect();
                done(
                    &mut shell,
                    "command.run",
                    json!({
                        "cmd": "connection.draw",
                        "params": {
                            "page": p108.to_string(),
                            "a": {"cp": {"function": a.function.to_string(), "idx": a.idx}},
                            "b": {"cp": {"function": b.function.to_string(), "idx": b.idx}},
                            "route": [[a.at.0, a.at.1], [b.at.0, b.at.1]],
                        }
                    }),
                );
                common::tables(&shell)
                    .connections
                    .iter()
                    .find(|c| !before.contains(&c.id))
                    .unwrap()
                    .id
            }
        };
        let t = common::tables(&shell);
        let poly = &t.connections.iter().find(|c| c.id == cid).unwrap().polyline;
        xs.push(poly[0].0);
        y_mcb = (poly[0].1 + poly[1].1) / 2;
    }
    let x_min = *xs.iter().min().unwrap();
    let x_max = *xs.iter().max().unwrap();
    annotate(
        &mut shell,
        (x_min - 2 * step, y_mcb),
        (x_max + 2 * step, y_mcb),
        "2.5",
        "BK, BU, WH",
    );
    assert_eq!(marker_texts(&shell), vec!["2.5 BK BU WH"]);
    let marker_at = |shell: &mut ew_viewmodel::shell::ShellModel| -> String {
        let mid = common::tables(shell)
            .items
            .iter()
            .find(|i| i.kind == "wire_marker")
            .unwrap()
            .id;
        done(shell, "select.set", json!({"ids": [mid.to_string()]}));
        let sheet = shell.property_grid().sheet().expect("marker properties");
        sheet
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|r| r.key == "page_item/kind.wire_marker.at")
            .map(|r| match &r.value {
                ew_api::output::RowValue::One { text, .. } => text.clone(),
                _ => String::new(),
            })
            .unwrap_or_default()
    };
    let before_at = marker_at(&mut shell);
    done(
        &mut shell,
        "select.set",
        json!({"ids": [mcb_top.to_string(), mcb_bot.to_string()]}),
    );
    done(&mut shell, "tool.mirror_x", json!({}));
    assert_eq!(
        marker_texts(&shell),
        vec!["2.5 WH BU BK"],
        "Mirror flips the 3-pole symbols and their wires, so annotation prints WH BU BK"
    );
    assert_eq!(marker_at(&mut shell), before_at, "mark place unchanged by Mirror");
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(marker_texts(&shell), vec!["2.5 BK BU WH"], "undo restores Mirror");
    done(&mut shell, "edit.undo", json!({}));

    // Row 27 (upright line across 3 horizontal wires): build 3 horizontal wires at y = 50, 56, 62 steps,
    // staggered horizontally so vertical auto-connect does not link rows together.
    let mut h_wires = Vec::new();
    for (idx, row) in [50i64, 56, 62].into_iter().enumerate() {
        let off = idx as i64 * 2;
        let (_rl, fl) = place_pb(&mut shell, 12 + off, row);
        let (_rr, fr) = place_pb(&mut shell, 46 + off, row);
        let t = common::tables(&shell);
        let pl = t.cps.iter().find(|c| c.function == fl && c.idx == 1).unwrap().at;
        let pr = t.cps.iter().find(|c| c.function == fr && c.idx == 1).unwrap().at;
        let before: std::collections::BTreeSet<_> = t.connections.iter().map(|c| c.id).collect();
        done(
            &mut shell,
            "command.run",
            json!({
                "cmd": "connection.draw",
                "params": {
                    "page": p108.to_string(),
                    "a": {"cp": {"function": fl.to_string(), "idx": 1}},
                    "b": {"cp": {"function": fr.to_string(), "idx": 1}},
                    "route": [[pl.0, pl.1], [pr.0, pr.1]],
                }
            }),
        );
        let cid = common::tables(&shell)
            .connections
            .iter()
            .find(|c| !before.contains(&c.id))
            .unwrap()
            .id;
        h_wires.push((cid, pl.1));
    }
    let y_top = h_wires[0].1;
    let y_bot = h_wires[2].1;
    let x_cross = 31 * step;

    // Dragged downwards: top gets BK, mid BU, bottom WH; prints bottom-to-top "2.5 WH BU BK".
    annotate(
        &mut shell,
        (x_cross, y_top - 2 * step),
        (x_cross, y_bot + 2 * step),
        "2.5",
        "BK, BU, WH",
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[0].0),
        "BK",
        "top wire got BK on downward drag"
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[1].0),
        "BU",
        "middle wire got BU on downward drag"
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[2].0),
        "WH",
        "bottom wire got WH on downward drag"
    );
    assert_eq!(
        marker_texts(&shell),
        vec!["2.5 WH BU BK"],
        "upright annotation dragged downwards prints bottom-to-top"
    );
    done(&mut shell, "edit.undo", json!({}));

    // Dragged upwards: bottom gets BK, mid BU, top WH; prints bottom-to-top "2.5 BK BU WH".
    annotate(
        &mut shell,
        (x_cross, y_bot + 2 * step),
        (x_cross, y_top - 2 * step),
        "2.5",
        "BK, BU, WH",
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[2].0),
        "BK",
        "bottom wire got BK on upward drag"
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[1].0),
        "BU",
        "middle wire got BU on upward drag"
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[0].0),
        "WH",
        "top wire got WH on upward drag"
    );
    assert_eq!(
        marker_texts(&shell),
        vec!["2.5 BK BU WH"],
        "upright annotation dragged upwards prints bottom-to-top"
    );
    done(&mut shell, "edit.undo", json!({}));

    shell.shutdown();
}
