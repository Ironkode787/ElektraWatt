// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The instrument list (doc 10 §4.7, FR-PLC-050): rows of tag, description, signal type, range, field location and
//! preferred station, read from a table, and the spare channels they are given.
//!
//! [`read_rows`] takes a table's header and rows as texts, each row with its line in the file (the host reads the CSV
//! or the workbook and finds the header by [`column_names`]), and finds the columns by their header, without regard to
//! case, in English or in Dutch: `tag`; `description` (`omschrijving`);
//! `signal type`, `signal` or `type` (`signaaltype`, `signaal`); `range` (`bereik`); `field location` or `location`
//! (`veldlocatie`, `locatie`); `preferred station` or `station` (`voorkeursstation`). Of two columns that could be one
//! the more exact name wins. Only the tag and the signal type are required. A signal type is `DI`, `DO`, `AI` or `AO`.
//!
//! [`assign`] gives each row, in list order, the first spare channel of its kind: of the preferred station when the
//! row names one by its tag, then of every station of the configuration project in allocation order, by slot and
//! channel number. A row without a spare channel of its kind gets none: it is an open item (EW-PRC-002).

use std::collections::BTreeSet;

use ew_derive::{DeviceTag, EffectiveState, PlcRows, Q};
use ew_ids::Id;
use ew_schema::{Channel, ChannelKind, Device, PlcConfigProject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The signal type of an instrument.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    /// A digital input.
    Di,
    /// A digital output.
    Do,
    /// An analogue input.
    Ai,
    /// An analogue output.
    Ao,
}

impl Signal {
    /// The signal's word (`DI`, `DO`, `AI`, `AO`).
    pub fn word(self) -> &'static str {
        match self {
            Signal::Di => "DI",
            Signal::Do => "DO",
            Signal::Ai => "AI",
            Signal::Ao => "AO",
        }
    }

    fn kind(self) -> ChannelKind {
        match self {
            Signal::Di => ChannelKind::Di,
            Signal::Do => ChannelKind::Do,
            Signal::Ai => ChannelKind::Ai,
            Signal::Ao => ChannelKind::Ao,
        }
    }
}

/// One row of an instrument list.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InstrumentRow {
    /// The process tag ("TA05-V-40").
    pub tag: String,
    /// The description.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The signal type.
    pub signal: Signal,
    /// The signal range ("4..20 mA").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub range: String,
    /// The field location.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub location: String,
    /// The preferred station, by its tag ("-201U1").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub station: String,
}

/// Why rows are no instrument list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum InstrumentListError {
    /// The header lacks the tag or the signal type column: it is not an instrument list.
    MissingColumns,
    /// A signal type that is none of DI, DO, AI and AO.
    BadSignal {
        /// The row's line in the file.
        row: u32,
        /// The row's tag.
        tag: String,
        /// The signal type as the table has it.
        word: String,
    },
    /// A tag that two rows carry.
    TagTwice {
        /// The line of the second one.
        row: u32,
        /// The tag.
        tag: String,
    },
}

/// The signal type a cell names; DQ is DO, and AQ is AO.
fn signal_of(word: &str) -> Option<Signal> {
    match word.trim().to_ascii_uppercase().as_str() {
        "DI" => Some(Signal::Di),
        "DO" | "DQ" => Some(Signal::Do),
        "AI" => Some(Signal::Ai),
        "AO" | "AQ" => Some(Signal::Ao),
        _ => None,
    }
}

/// The names each column of a list is known by, the more exact first: tag, signal type, description, range, field
/// location, preferred station.
const NAMES: [&[&str]; 6] = [
    &["tag"],
    &["signal type", "signaaltype", "signal", "signaal", "type"],
    &["description", "omschrijving", "beschrijving"],
    &["range", "bereik"],
    &["field location", "veldlocatie", "location", "locatie"],
    &["preferred station", "voorkeursstation", "station"],
];

/// The headers a list's columns are known by: the host finds the header row by them.
pub fn column_names() -> Vec<&'static str> {
    NAMES.concat()
}

/// The instrument rows of a table's `header` and `rows`, each row with its line in the file. A row without a tag is
/// skipped.
///
/// # Errors
///
/// The reason the rows are no instrument list: no tag or signal-type column, a signal type that is none (with its
/// line), a tag that two rows carry.
pub fn read_rows(
    header: &[String],
    rows: &[(u32, Vec<String>)],
) -> Result<Vec<InstrumentRow>, InstrumentListError> {
    let [
        tag_names,
        signal_names,
        description_names,
        range_names,
        location_names,
        station_names,
    ] = NAMES;
    // The first of `names`, the more exact first, that heads a column.
    let column = |names: &[&str]| {
        names
            .iter()
            .find_map(|n| header.iter().position(|h| h.trim().eq_ignore_ascii_case(n)))
    };
    let Some(tag) = column(tag_names) else {
        return Err(InstrumentListError::MissingColumns);
    };
    // Of the columns that may hold the signal type the first whose every word is one: a list may have the device's type
    // under Type, or the signal's value under Signal.
    let signals: Vec<usize> = signal_names.iter().filter_map(|n| column(&[n])).collect();
    let holds = |c: &usize| {
        (rows.iter())
            .filter(|(_, r)| r.get(tag).is_some_and(|t| !t.trim().is_empty()))
            .all(|(_, r)| r.get(*c).is_some_and(|w| signal_of(w).is_some()))
    };
    let Some(signal) = signals.iter().copied().find(holds).or(signals.first().copied()) else {
        return Err(InstrumentListError::MissingColumns);
    };
    let description = column(description_names);
    let range = column(range_names);
    let location = column(location_names);
    let station = column(station_names);
    let cell = |row: &[String], i: Option<usize>| -> String {
        i.and_then(|i| row.get(i))
            .map(|t| t.trim().to_owned())
            .unwrap_or_default()
    };
    let mut out: Vec<InstrumentRow> = Vec::new();
    for (line, row) in rows {
        let tag = cell(row, Some(tag));
        if tag.is_empty() {
            continue;
        }
        let word = cell(row, Some(signal));
        let Some(signal) = signal_of(&word) else {
            return Err(InstrumentListError::BadSignal {
                row: *line,
                tag,
                word,
            });
        };
        if out.iter().any(|r| r.tag == tag) {
            return Err(InstrumentListError::TagTwice { row: *line, tag });
        }
        out.push(InstrumentRow {
            tag,
            description: cell(row, description),
            signal,
            range: cell(row, range),
            location: cell(row, location),
            station: cell(row, station),
        });
    }
    Ok(out)
}

/// The spare channel each of `rows` is given in configuration project `cfg`, in the rows' order; `None` for a row
/// without one. A channel in `taken` (one an earlier list reserved) is passed over.
pub fn assign(
    q: &Q,
    cfg: Id<PlcConfigProject>,
    rows: &[InstrumentRow],
    taken: &BTreeSet<Id<Channel>>,
) -> Vec<Option<Id<Channel>>> {
    let devices = q.devices();
    let stations: Vec<Id<Device>> = ew_derive::stations(q)
        .into_iter()
        .filter(|s| {
            devices
                .get(*s)
                .and_then(|d| d.aspects.plc_station.as_ref())
                .is_some_and(|p| p.config_project == cfg)
        })
        .collect();
    // every spare channel, in station, slot and channel order
    let spare: Vec<(Id<Device>, ChannelKind, Id<Channel>)> = stations
        .iter()
        .flat_map(|s| {
            q.get::<PlcRows>(*s)
                .iter()
                .filter(|r| r.state == EffectiveState::Spare && !taken.contains(&r.channel))
                .map(|r| (r.station, r.kind.clone(), r.channel))
                .collect::<Vec<_>>()
        })
        .collect();
    let named = |text: &str| -> Option<Id<Device>> {
        let text = text.trim();
        stations.iter().copied().find(|s| {
            q.get::<DeviceTag>(*s)
                .as_ref()
                .as_ref()
                .is_some_and(|t| t.short() == text || t.product == text || t.full == text)
        })
    };
    let mut used: BTreeSet<Id<Channel>> = BTreeSet::new();
    rows.iter()
        .map(|row| {
            let kind = row.signal.kind();
            let preferred = named(&row.station);
            let free = |station: Option<Id<Device>>| {
                spare
                    .iter()
                    .find(|(s, k, c)| *k == kind && !used.contains(c) && station.is_none_or(|p| p == *s))
                    .map(|(_, _, c)| *c)
            };
            let channel = preferred.and_then(|p| free(Some(p))).or_else(|| free(None));
            used.extend(channel);
            channel
        })
        .collect()
}
