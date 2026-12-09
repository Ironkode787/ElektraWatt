// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A wire's end is the wire's, on the sample's page 104 (doc 06 §3, doc 07a), as the maintainer met it after a release:
//!
//! - with the wire 104.5 selected, a drag from its end on the DI card's pin took the whole card along: a selected
//!   item's handles come before what lies under them, so the press takes the wire's segment and the card stays;
//! - drawing a wire from the card's input 3 to the field switch's terminal, a click on the terminal's drawn circle was
//!   refused with "A bend cannot sit inside a symbol". The terminal's connection points stand where doc 07a puts them, at
//!   the ends of its short leads beside the circle; a click on the circle takes the nearer of them within a grid step,
//!   as a click on any symbol's body takes its pin (three persona runs aimed at the circle and were told "beside").

use crate::common;

use common::{Tmp, at, done, sheet, tables};
use ew_viewmodel::ew_api::output::TableCp;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// The connection point of page 104 labelled `label`.
fn cp(s: &ShellModel, label: &str) -> TableCp {
    tables(s)
        .cps
        .iter()
        .find(|c| c.label == label)
        .cloned()
        .unwrap_or_else(|| panic!("no connection point {label}"))
}

/// The page position of the representation `rep`.
fn pos(s: &ShellModel, rep: ew_viewmodel::ew_api::output::Uuid) -> (i64, i64) {
    tables(s)
        .reps
        .iter()
        .find(|r| r.id == rep)
        .map(|r| r.pos)
        .expect("the representation")
}

#[test]
fn a_drag_from_a_selected_wires_end_on_a_card_moves_the_wire_not_the_card() {
    let tmp = Tmp::new("wire-end-handle");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "view.zoom_actual", json!({}));
    let input = cp(&s, "-104A1-A1:2");
    let wire = input.connections[0];
    let card = pos(&s, input.rep);
    done(&mut s, "select.set", json!({ "ids": [wire.to_string()] }));
    // From the wire's end on the card's pin, one grid step to the right.
    let from = sheet(&s, input.at);
    let step = {
        let sn = &s.canvas().expect("page 104").page().snapper;
        sn.sheet_of_index(1, 0) - sn.sheet_of_index(0, 0)
    };
    let to = (from.0 + step, from.1);
    let before = s.revision();
    done(&mut s, "canvas.press", at(from, json!({})));
    done(&mut s, "canvas.pointer", at(to, json!({})));
    done(&mut s, "canvas.release", at(to, json!({})));
    assert_eq!(pos(&s, input.rep), card, "the card stays");
    assert_eq!(s.revision(), before.map(|r| r + 1), "the wire's route, one step");
    assert_eq!(
        s.recorded_commands().last().map(|c| c.cmd.as_str()),
        Some("connection.route")
    );
    s.shutdown();
}

#[test]
fn a_click_on_a_terminals_circle_ends_the_wire_on_the_terminal() {
    let tmp = Tmp::new("wire-end-beside");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "view.zoom_actual", json!({}));
    // 104.5 deleted, so the terminal's lower point and the card's inputs are free.
    let input = cp(&s, "-104A1-A1:2");
    done(
        &mut s,
        "select.set",
        json!({ "ids": [input.connections[0].to_string()] }),
    );
    done(&mut s, "edit.delete_selection", json!({}));
    if s.property_grid().card().is_some() {
        done(&mut s, "preview.apply", json!({}));
    }
    let (next, terminal) = (cp(&s, "-104A1-A1:3"), cp(&s, "-X1041:2/a"));
    let body = tables(&s)
        .reps
        .iter()
        .find(|r| r.id == terminal.rep)
        .map(|r| r.body)
        .expect("-X1041:2");
    // The terminal's circle is its body; its connection point stands at the end of its lead, outside the body.
    let circle = ((body[0] + body[2]) / 2, (body[1] + body[3]) / 2);
    let inside = |q: (i64, i64)| body[0] < q.0 && q.0 < body[2] && body[1] < q.1 && q.1 < body[3];
    assert!(
        inside(circle) && !inside(terminal.at),
        "{body:?} {:?}",
        terminal.at
    );
    done(&mut s, "tool.wire", json!({}));
    let start = sheet(&s, next.at);
    for a in ["canvas.pointer", "canvas.press", "canvas.release"] {
        done(&mut s, a, at(start, json!({})));
    }
    let q = sheet(&s, circle);
    for a in ["canvas.pointer", "canvas.press", "canvas.release"] {
        done(&mut s, a, at(q, json!({})));
    }
    let step = s.recorded_commands().last().expect("a command").clone();
    assert_eq!(step.cmd, "connection.draw");
    assert_eq!(step.params["b"]["cp"]["function"], terminal.function.to_string());
    s.shutdown();
}

/// The lamp -104E1's X1 carries the wire 104.2. A wire begun 2 mm inside the lamp below X1, far outside the snap's reach
/// at 300 %, starts at X1 and ends on the card's free input.
#[test]
fn a_click_on_a_lamps_body_takes_its_pin_that_carries_a_wire() {
    let tmp = Tmp::new("wire-body-pin");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "view.zoom_to", json!({"percent": 300}));
    let (x1, x2, input) = (cp(&s, "-104E1:X1"), cp(&s, "-104E1:X2"), cp(&s, "-104A1-A1:3"));
    assert!(!x1.connections.is_empty(), "X1 carries a wire");
    let body = tables(&s)
        .reps
        .iter()
        .find(|r| r.id == x1.rep)
        .map(|r| r.body)
        .expect("-104E1");
    let q = (x1.at.0, x1.at.1 + 2_000_000);
    let holds = (body[0].min(body[2])..=body[0].max(body[2])).contains(&q.0)
        && (body[1].min(body[3])..=body[1].max(body[3])).contains(&q.1);
    assert!(holds, "{body:?} {q:?}");
    assert!(
        (x2.at.1 - q.1).abs() > 2_645_833,
        "X2 is more than a grid step away"
    );
    done(&mut s, "tool.wire", json!({}));
    let q = sheet(&s, q);
    for a in ["canvas.pointer", "canvas.press", "canvas.release"] {
        done(&mut s, a, at(q, json!({})));
    }
    assert_eq!(s.tool().state(), "routing", "the wire starts");
    let end = sheet(&s, input.at);
    for a in ["canvas.pointer", "canvas.press", "canvas.release"] {
        done(&mut s, a, at(end, json!({})));
    }
    let step = s.recorded_commands().last().expect("a command").clone();
    assert_eq!(step.cmd, "connection.draw");
    assert_eq!(step.params["a"]["cp"]["function"], x1.function.to_string());
    assert_eq!(step.params["a"]["cp"]["idx"], x1.idx);
    s.shutdown();
}
