// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The entries a cylinder sensor's menus and rows offer by its way (doc 11 §3.4, Properties), the one list of them:
//! the mark's menu, the electrical symbol's, the Properties rows' "⋯" and the Actuator table read it. Model-free:
//! it reads the sensor's facts alone, so the fluid area, the Properties and the context menu share it.

use ew_api::output::{SensorConnection, SensorFacts};
use serde_json::{Value, json};

use crate::key;
use crate::strings;
use crate::strings::Key;

/// One entry a sensor's menus and rows offer: the action, its parameters, its label and, for an entry shown greyed,
/// why in words.
pub(crate) struct SensorEntry {
    /// The action.
    pub(crate) action: &'static str,
    /// Its parameters.
    pub(crate) params: Value,
    /// Its label.
    pub(crate) label: Key<'static>,
    /// Why it is greyed; `None` for an entry that runs.
    pub(crate) greyed: Option<String>,
}

/// Plug all sensors of the valve terminal… where one drives the cylinder of `facts`.
pub(crate) fn plug_all(facts: &SensorFacts) -> Option<SensorEntry> {
    let (terminal, _) = facts.terminal.as_ref()?;
    Some(SensorEntry {
        action: "fluid.plug_terminal_sensors",
        params: json!({ "terminal": terminal.to_string() }),
        label: key!("sensor-entry-plug-all"),
        greyed: None,
    })
}

/// The input entries of the mounted sensor `facts` by its way (doc 11 §3.4, Properties): not connected, Draw on an
/// electrical page… (greyed with why for a part without an electrical symbol) and Plug into an input…, where it is
/// drawn unwired Go to its symbol and Plug in instead… (plugging takes the drawing away, as for a wired one), and,
/// where a valve terminal drives the cylinder, Plug all sensors of the valve terminal…; plugged, Go to input, Plug into another input…, Wire instead… and Unplug; wired,
/// Go to its symbol and Plug in instead…. The mark's menu, the electrical symbol's, the Properties rows' "⋯" and the
/// Actuator table offer these.
pub(crate) fn sensor_entries(facts: &SensorFacts) -> Vec<SensorEntry> {
    let ids = json!({ "sensors": [facts.sensor.to_string()] });
    let entry = |action, params: &Value, label| SensorEntry {
        action,
        params: params.clone(),
        label,
        greyed: None,
    };
    let go = |place: &String, label| entry("nav.goto", &json!({ "text": place }), label);
    // Draw… for a sensor whose part draws an electrical symbol; Go to its symbol where it is drawn already.
    let draw = |label| match (&facts.electrical, &facts.drawn) {
        (None, _) => Some(SensorEntry {
            greyed: Some(strings::format(
                key!("reason-sensor-no-electrical"),
                &[&facts.tag],
            )),
            ..entry("fluid.draw_sensor", &ids, label)
        }),
        (Some(_), None) => Some(entry("fluid.draw_sensor", &ids, label)),
        (Some(_), Some(_)) => None,
    };
    let mut out = Vec::new();
    match &facts.connection {
        SensorConnection::None => {
            match &facts.drawn {
                Some(place) => {
                    out.push(go(place, key!("sensor-entry-go-symbol")));
                    out.push(entry(
                        "fluid.plug_sensor",
                        &ids,
                        key!("sensor-entry-plug-instead"),
                    ));
                }
                None => {
                    out.extend(draw(key!("sensor-entry-draw")));
                    out.push(entry("fluid.plug_sensor", &ids, key!("sensor-entry-plug")));
                }
            }
            out.extend(plug_all(facts));
        }
        SensorConnection::Plugged { place, .. } => {
            if let Some(place) = place {
                out.push(go(place, key!("sensor-entry-go-input")));
            }
            out.push(entry(
                "fluid.plug_sensor",
                &ids,
                key!("sensor-entry-plug-another"),
            ));
            out.extend(draw(key!("sensor-entry-wire-instead")));
            out.push(entry("fluid.unplug_sensor", &ids, key!("sensor-entry-unplug")));
        }
        SensorConnection::Wired { .. } => {
            if let Some(place) = &facts.drawn {
                out.push(go(place, key!("sensor-entry-go-symbol")));
            }
            out.push(entry(
                "fluid.plug_sensor",
                &ids,
                key!("sensor-entry-plug-instead"),
            ));
        }
    }
    out
}
