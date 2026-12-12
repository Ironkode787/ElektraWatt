// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A change of a station the command refuses stays under its rack at the place it was made for.

use crate::common::{Tmp, done, make_project};
use ew_viewmodel::area::StationCursor;
use ew_viewmodel::shell::{Mode, Outcome};
use serde_json::json;

/// A valve put on a position the terminal does not have is the command's refusal, written under the rack at that
/// position.
#[test]
fn a_valve_the_command_refuses_stays_under_the_rack_at_its_position() {
    let tmp = Tmp::new("rack-refusal");
    let mut s = tmp.empty_shell(Mode::Headless);
    make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "102", "type": "fluid", "title": "Fluid"}),
    );
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-VTM-1"}));
    done(&mut s, "plc.rack_create", json!({}));
    let terminal = s
        .station_tab()
        .and_then(|t| t.station)
        .expect("the terminal is made");
    let out = s.dispatch(
        "plc.rack_add",
        &json!({"part": "EW-GEN-VLV-3", "module": terminal.to_string(), "position": 99}),
    );
    let Outcome::Failed { message } = out else {
        panic!("the position is refused: {out:?}");
    };
    let tab = s.station_tab().expect("the station's view stays");
    assert_eq!(
        tab.error
            .as_ref()
            .and_then(|(at, e)| Some((*at, e.words()?))),
        Some((
            Some(StationCursor::Position {
                module: terminal,
                position: 99
            }),
            message
        )),
        "the refusal is written at the position it was made for"
    );
}

/// A script's Add valve at a position past a terminal's range is the engine's to refuse, in its words.
#[test]
fn a_valve_added_past_a_terminals_range_is_the_engines_refusal() {
    let tmp = Tmp::new("rack-refusal-valve-range");
    let mut s = tmp.empty_shell(Mode::Headless);
    make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-VTM-1"}));
    done(&mut s, "plc.rack_create", json!({}));
    done(&mut s, "plc.rack_add", json!({"part": "EW-GEN-VLV-3"}));
    let terminal = s
        .station_tab()
        .and_then(|t| t.station)
        .expect("the terminal is made");
    let out = s.dispatch(
        "fluid.valve_add",
        &json!({"module": terminal.to_string(), "position": 4_294_967_297_u64}),
    );
    let words = "Set valve position: Position: the whole number “4294967297” cannot stand here: it takes a whole number \
                 from 0 to 4294967295";
    assert_eq!(
        out,
        Outcome::Failed {
            message: words.into()
        }
    );
}
