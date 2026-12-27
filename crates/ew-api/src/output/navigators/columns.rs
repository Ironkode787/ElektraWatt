// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The columns of the navigators' tables (doc 16 §5.2, §7.1): a column's key and label, the routes of the edit mapping (doc 16 §7.2) that make
//! a cell editable, the derived flags and the strip editor's columns.
//!
//! Not here: the rows (each provider's own file beside this one) and the table types (`navigators.rs`).

use ew_schema::ReportKind;

use super::bus::BUS_COLUMNS;
use super::libraries;
use super::messages::MESSAGE_COLUMNS;
use super::plc::PLC_COLUMNS;
use super::{NavColumn, NavKind};
use crate::{Text, TextArg};

/// A column with its heading, no route.
fn column(key: &str, label: Text, key_column: bool) -> NavColumn<Text> {
    NavColumn {
        key: key.to_owned(),
        label,
        derived: false,
        key_column,
        route: None,
        strip_cell: None,
    }
}

/// A column headed by the session's words of the key `text` (`column-…`).
pub(super) fn keyed(key: &str, text: &'static str, key_column: bool) -> NavColumn<Text> {
    column(key, super::key_text(text), key_column)
}

/// The columns the table Air consumption and force opens on after its key: those its report's page prints but
/// Cylinder, for which the dock has no room at 1920 × 1080 and which Part names (doc 11 §5.7).
pub fn air_opening_columns() -> Vec<String> {
    (ew_reports::Registry::builtin().get(&ReportKind::AirConsumption))
        .map(|k| {
            (k.columns().into_iter().skip(1))
                .filter(|c| !c.offered && c.key != "cylinder")
                .map(|c| c.key)
                .collect()
        })
        .unwrap_or_default()
}

/// The columns of a report kind, the first one the key column, each headed by the list's own heading (in every
/// language of the list texts) except the columns `own` heads by the session's words (key, `column-…`), where the
/// navigator words a heading apart from the printed list.
fn kind_columns(kind: &ReportKind, own: &[(&str, &'static str)]) -> Vec<NavColumn<Text>> {
    ew_reports::Registry::builtin()
        .get(kind)
        .map(|k| {
            (k.columns().iter().enumerate())
                .map(|(i, c)| match own.iter().find(|(key, _)| *key == c.key) {
                    Some((_, text)) => keyed(&c.key, text, i == 0),
                    None => column(&c.key, Text::bare(TextArg::Ml(c.label.clone())), i == 0),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A wire's, a core's and a potential's colour reads "Aderkleur" in the navigators, where the lists print "Kleur".
const CORE_COLOUR: [(&str, &str); 1] = [("colour", key!("column-colour"))];

/// The editable columns of table mode: (navigator, column key, route kind, route path).
/// Every other column is read-only.
pub(super) const EDITABLE_COLUMNS: [(NavKind, &str, &str, &str); 48] = [
    (NavKind::Pages, "title", "page", "title"),
    (NavKind::Pages, "type", "page", "kind"),
    (NavKind::Devices, "function_text", "device", "function_text"),
    (NavKind::Connections, "colour", "connection", "overrides.colour"),
    (
        NavKind::Connections,
        "cross_section",
        "connection",
        "overrides.csa",
    ),
    // A wire's length typed by hand (doc 13 §3.3), on its carrier connection (`table_edit::row_targets`).
    (NavKind::Connections, "length", "connection", "overrides.length"),
    (NavKind::Strips, "terminal", "device", "terminal.designation"),
    (NavKind::Strips, "label", "device", "function_text"),
    (NavKind::Strips, "state", "device", "state"),
    (NavKind::Cables, "colour", "conductor", "colour"),
    (NavKind::Cables, "cross_section", "conductor", "csa"),
    // FR-CBL-016: a core's name (an identifier of its cable), shield and pair; a cable's length
    // through its typed editor.
    (NavKind::Cables, "core", "conductor", "core"),
    (NavKind::Cables, "shield", "conductor", "shield"),
    (NavKind::Cables, "pair", "conductor", "pair"),
    (NavKind::Cables, "length", "device", "cable.length"),
    (NavKind::Potentials, "potential", "potential_def", "name"),
    // Each cell sets a member of the definition; on a potential without one it defines it (`NavNode::define_at`, doc 08
    // §14.4).
    (NavKind::Potentials, "kind", "potential_def", "ptype"),
    (NavKind::Potentials, "voltage", "potential_def", "voltage"),
    (NavKind::Potentials, "class", "potential_def", "circuit_class"),
    (NavKind::Potentials, "colour", "potential_def", "props.colour"),
    (NavKind::Potentials, "cross_section", "potential_def", "props.csa"),
    // FR-PLC-021: a channel's members through `fields.set`; Address and Target through
    // their typed editors (`Session::parse_field_input`), Slot the module's through its typed editor.
    (NavKind::Plc, "slot", "device", "plc_module.slot"),
    (NavKind::Plc, "designation", "channel", "designation"),
    (NavKind::Plc, "address", "channel", "address"),
    (NavKind::Plc, "symbol", "channel", "symbol"),
    (NavKind::Plc, "state", "channel", "state"),
    (NavKind::Plc, "target", "channel", "target"),
    (NavKind::Plc, "comment", "channel", "comment"),
    // A channel's data type and signal range in the cell; its safety data in Properties (the cell says so).
    (NavKind::Plc, "data_type", "channel", "data_type"),
    (NavKind::Plc, "signal_range", "channel", "signal_range"),
    (NavKind::Plc, "safety", "channel", "safety"),
    // A bus port's address through its typed editor, its termination as its choice.
    (NavKind::Bus, "address", "function", "bus_port.address"),
    (NavKind::Bus, "termination", "function", "bus_port.termination"),
    // The tube table's tube part and length, the line's.
    (NavKind::Tubes, "part", "connection", "tube_part"),
    (NavKind::Tubes, "length", "connection", "tube_length"),
    // Its Fitting cells: the fitting of the row's end, on the line whose end it is (`table_edit::tube_end_cell`).
    (NavKind::Tubes, "fitting_a", "connection", "fitting_a"),
    (NavKind::Tubes, "fitting_b", "connection", "fitting_b"),
    // The Medium table's: what the medium is called, its pressure, its kind and its default tube (doc 11 §7).
    (NavKind::Media, "medium", "medium", "name"),
    (NavKind::Media, "p_nom", "medium", "p_nom"),
    (NavKind::Media, "kind", "medium", "discipline"),
    (NavKind::Media, "default_tube", "medium", "tube_part"),
    // The Actuator table's function text and the part of the row's sensors (doc 11 §3.4).
    (NavKind::Actuators, "function", "device", "function_text"),
    (NavKind::Actuators, "sensor_part", "device", "sensor_part"),
    // Its duty, typed in its unit (doc 11 §5.7 rule 16).
    (NavKind::Actuators, "cycles", "device", "duty.cycles"),
    (NavKind::Actuators, "load", "device", "duty.load"),
    (NavKind::Actuators, "speed", "device", "duty.speed"),
    (NavKind::Structure, "designation", "structure_node", "code"),
    (
        NavKind::Structure,
        "function_text",
        "structure_node",
        "description",
    ),
];

/// The derived columns: cells the derivation computes from other records rather than a
/// field of the row's record (a connection's or terminal's potential, the folios a row is drawn on, counts). Drawn
/// italic in table mode and read-only with the reason "derived".
const DERIVED_COLUMNS: [(NavKind, &str); 42] = [
    (NavKind::Pages, "changed_in"),
    (NavKind::Connections, "potential"),
    (NavKind::Cables, "potential"),
    (NavKind::Connections, "pages"),
    (NavKind::Strips, "potential"),
    (NavKind::Potentials, "aliases"),
    (NavKind::Potentials, "members"),
    (NavKind::Potentials, "pages"),
    (NavKind::Structure, "usage"),
    (NavKind::Blocks, "pages"),
    // A channel's process tag comes from its target, its page from the bound coil. Its function text, its target's
    // too, is typed in its cell (`table_edit::channel_text_cell`).
    (NavKind::Plc, "process_tag"),
    (NavKind::Plc, "placed_on"),
    // The rack is the module's slot's (edited in the Slot cell).
    (NavKind::Plc, "rack"),
    // The Unplaced devices navigator's cells are the device's tag and its primary part's data.
    (NavKind::Unplaced, "device"),
    (NavKind::Unplaced, "part"),
    (NavKind::Unplaced, "size"),
    (NavKind::Unplaced, "mount"),
    // An actuator's figures (doc 11 §5.7): its pressure, forces, share, air and flows.
    (NavKind::Actuators, "pressure"),
    (NavKind::Actuators, "force_adv"),
    (NavKind::Actuators, "force_retr"),
    (NavKind::Actuators, "load_share"),
    (NavKind::Actuators, "air_cycle"),
    (NavKind::Actuators, "air_min"),
    (NavKind::Actuators, "flow_needed"),
    (NavKind::Actuators, "valve_flow"),
    // The Air consumption table's computed figures (same quantities as Actuators).
    (NavKind::Air, "pressure"),
    (NavKind::Air, "force_adv"),
    (NavKind::Air, "force_retr"),
    (NavKind::Air, "cylinder_nl"),
    (NavKind::Air, "tubes_nl"),
    (NavKind::Air, "air_cycle"),
    (NavKind::Air, "air_min"),
    (NavKind::Air, "nominal_flow"),
    // The Tube table's derived columns: medium from the net, size from the part, length source, location change and page.
    (NavKind::Tubes, "medium"),
    (NavKind::Tubes, "size"),
    (NavKind::Tubes, "length_source"),
    (NavKind::Tubes, "location"),
    (NavKind::Tubes, "page"),
    // The Medium table's derived columns: sources, consumers, count and air consumption.
    (NavKind::Media, "sources"),
    (NavKind::Media, "consumers"),
    (NavKind::Media, "consumer_count"),
    (NavKind::Media, "consumption"),
];

/// The strip-editor columns of the Terminal strips navigator: (column key, its compile).
const STRIP_CELLS: [(&str, crate::output::strip_edit::StripCell); 3] = [
    ("group", crate::output::strip_edit::StripCell::Group),
    ("bridge_part", crate::output::strip_edit::StripCell::BridgePart),
    ("part", crate::output::strip_edit::StripCell::AccessoryPart),
];

/// The columns of a navigator with the editable-cell routes and the derived flags.
pub(super) fn columns_of(kind: NavKind) -> Vec<NavColumn<Text>> {
    // The PLC grid has the PLC navigator's columns.
    let kind = kind.source();
    let mut columns = plain_columns_of(kind);
    for c in &mut columns {
        if kind == NavKind::Strips
            && let Some((_, cell)) = STRIP_CELLS.iter().find(|(k, _)| *k == c.key)
        {
            c.strip_cell = Some(*cell);
        }
        if DERIVED_COLUMNS.contains(&(kind, c.key.as_str())) {
            c.derived = true;
            c.route = None;
        } else if let Some((_, _, k, p)) = EDITABLE_COLUMNS
            .iter()
            .find(|(n, key, _, _)| *n == kind && *key == c.key)
        {
            c.route = Some(((*k).to_owned(), (*p).to_owned()));
        }
    }
    columns
}

/// The columns of a navigator before the editable-cell routes.
fn plain_columns_of(kind: NavKind) -> Vec<NavColumn<Text>> {
    let own = |keys: &[(&str, &'static str)]| -> Vec<NavColumn<Text>> {
        keys.iter()
            .enumerate()
            .map(|(i, (k, text))| keyed(k, text, i == 0))
            .collect()
    };
    match kind.source() {
        NavKind::Pages => own(&[
            ("folio", key!("choice-folio")),
            ("title", key!("column-title")),
            ("type", key!("choice-type")),
            ("frame", key!("column-frame")),
            ("generated", key!("column-generated")),
            // The page change status of doc 15 §5.6.
            ("changed_in", key!("column-changed-in")),
        ]),
        NavKind::Devices => kind_columns(&ReportKind::StructureOverview, &[]),
        NavKind::Connections => kind_columns(&ReportKind::WireList, &CORE_COLOUR),
        // `pos` after `strip`, `bridge_part` after `bridge`; the list's own `strip` column is the first. Its `level`
        // column stays only where a strip has a terminal of several levels (`Builder::finish`). What the list only offers
        // (the size, the colour and the page of each side's wires) stays the list's: the wires have a table of their own.
        NavKind::Strips => {
            let offered: Vec<String> = ew_reports::Registry::builtin()
                .get(&ReportKind::TerminalDiagram)
                .map(|k| {
                    k.columns()
                        .into_iter()
                        .filter(|c| c.offered)
                        .map(|c| c.key)
                        .collect()
                })
                .unwrap_or_default();
            let mut c = own(&[("strip", key!("column-strip"))]);
            c.push(keyed("pos", key!("column-pos"), false));
            for mut k in kind_columns(&ReportKind::TerminalDiagram, &[])
                .into_iter()
                .filter(|k| k.key != "strip" && !offered.contains(&k.key))
            {
                k.key_column = false;
                let bridge = k.key == "bridge";
                c.push(k);
                if bridge {
                    c.push(keyed("bridge_part", key!("choice-bridge-part"), false));
                }
            }
            c
        }
        // The cable overview's columns (a core row's From and To are the far ends of its
        // wires, as the cable diagram prints them), then a core's derived potential, its shield flag and pair.
        NavKind::Cables => {
            let mut c = kind_columns(&ReportKind::CableOverviewDiagrams, &CORE_COLOUR);
            c.extend(
                [
                    ("potential", key!("choice-potential")),
                    ("shield", key!("choice-shield")),
                    ("pair", key!("column-pair")),
                ]
                .map(|(k, text)| keyed(k, text, false)),
            );
            c
        }
        // The PLC grid's own columns; the first, Address, is the key column.
        NavKind::Plc | NavKind::PlcGrid => own(&PLC_COLUMNS),
        NavKind::Bus => own(&BUS_COLUMNS),
        // The fluid navigator's table mode lists its tubes (`NavKind::source`).
        NavKind::Fluid | NavKind::Tubes => kind_columns(&ReportKind::TubeList, &[]),
        NavKind::Media => kind_columns(&ReportKind::MediumOverview, &[]),
        NavKind::Air => kind_columns(&ReportKind::AirConsumption, &[]),
        // The actuator list's columns with Sensor part in the place of Tubes, which the printed list keeps (doc 11 §3.4,
        // §5.7): the duty and the figures stand after it.
        NavKind::Actuators => kind_columns(&ReportKind::ActuatorList, &[])
            .into_iter()
            .map(|c| match c.key.as_str() {
                "tubes" => keyed("sensor_part", key!("column-sensor-part"), false),
                _ => c,
            })
            .collect(),
        NavKind::Potentials => kind_columns(&ReportKind::PotentialOverview, &CORE_COLOUR),
        NavKind::Ips => own(&[
            ("name", key!("choice-name")),
            ("page_cell", key!("column-page-cell")),
            ("direction", key!("column-direction")),
            ("partner", key!("column-partner")),
            ("external", key!("column-external")),
        ]),
        NavKind::Structure => {
            let mut c = kind_columns(&ReportKind::StructureOverview, &[]);
            c.push(keyed("usage", key!("column-usage"), false));
            c
        }
        NavKind::Parts => kind_columns(&ReportKind::PartsSummary, &[]),
        NavKind::Blocks => own(&[
            ("title", key!("column-title")),
            ("kind", key!("column-kind")),
            ("first_folio", key!("column-first-folio")),
            ("section", key!("choice-section")),
            ("pages", key!("choice-pages")),
        ]),
        // The device (the key column, as the tree row names it in table mode), Part,
        // W × H (mm), Mount.
        NavKind::Unplaced => own(&[
            ("device", key!("choice-device")),
            ("part", key!("column-part")),
            ("size", key!("column-size")),
            ("mount", key!("column-mount")),
        ]),
        // The Macros and Libraries navigators' own columns.
        NavKind::Macros => own(&libraries::MACRO_COLUMNS),
        NavKind::Libraries => own(&libraries::LIBRARY_COLUMNS),
        // Every column is derived and read-only; `rule` is the key column.
        NavKind::Messages => MESSAGE_COLUMNS
            .iter()
            .map(|(k, text)| NavColumn {
                derived: true,
                ..keyed(k, text, *k == "rule")
            })
            .collect(),
    }
}
