// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid report kinds (doc 11 §8.1, §8.2): `tube_list` (FR-FLU-012), `tube_labels` (FR-FLU-013),
//! `valve_terminal_config` (FR-FLU-015), `medium_overview` (FR-FLU-016) and `actuator_list` (FR-FLU-036), over the row
//! sources of `ew-derive` (`tube_rows`, `valve_terminal_rows`, `medium_rows`, `actuator_rows`). The tube cut list is the cut list's Tubes group (`cut_list`).

use ew_derive::{
    ActuatorRow, ActuatorRows, MediumRows, PageRef, Q, SensorCell, TubeEnd, TubePlace, TubeRow, TubeRows,
    ValveTerminalRows, VtSlot, langs, line_kind_text, medium_text, port_role_text, tube_spec_text,
};
use ew_ids::Id;
use ew_l10n::{List, Text, TextArg};
use ew_mltext::{LangTag, MlText};
use ew_schema::{DeviceState, LibCopy, Medium, Part, ReportBlock, ReportKind, SensorPosition, Unit};

use super::cable_overview::part_cell;
use super::conn::{measured_cell, ml_cell, put, words_cell};
use crate::kind::ReportKindDef;
use crate::names::Names;
use crate::rowset::{Cell, CellType, ColumnDef, MissingReason, QtyUnit, Row, RowId, RowKey, RowKind, RowSet};
use crate::words::in_languages;

/// A tube end: its `DT:port`, or "tee" in the reader's language for a junction.
pub(super) fn end_cell(q: &Q, end: &TubeEnd) -> Cell {
    Names::words(q, |name| Text::bare(end.arg(q, name)))
}

/// The points a medium is defined at (`MediumRow::sources`), written by `name`.
pub(super) fn sources_text(q: &Q, sources: &[ew_derive::CpRef], name: &ew_derive::Naming) -> String {
    (sources.iter())
        .map(|cp| ew_derive::cp_label_with(q, *cp, name))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The part number of a part copy; empty when the copy is absent.
fn copy_number(q: &Q, part: Option<Id<Part>>) -> String {
    part.and_then(|p| {
        q.table::<LibCopy<Part>>()
            .get(p)
            .map(|c| c.item.part_number.as_str().to_owned())
    })
    .unwrap_or_default()
}

/// A tube end's Fitting cell: the fitting's part number; "push-in port" or "barb" where none is set and the port takes
/// the tube itself (nothing is needed there); else empty, a fitting still to be chosen (doc 11 §2.4 rule 8).
fn fitting_cell(q: &Q, end: &TubeEnd) -> Cell {
    if end.fitting.is_none() && end.what.takes_tube() {
        let barb = end.what.what == Some(ew_schema::PortConnection::Barb);
        Cell::Text(in_languages(&crate::words::tube_port(barb)))
    } else {
        match copy_number(q, end.fitting) {
            n if n.is_empty() => Cell::Empty,
            n => super::parts::part_number_cell(&n),
        }
    }
}

/// Where a tube's length comes from in words.
fn source_text(length: &ew_derive::TubeLength) -> MlText {
    ew_derive::text::in_languages(&ew_derive::text::tube_length_source(length))
}

// ---------------------------------------------------------------------------------------------------------
// tube_list

/// The tube list (doc 11 §8.2, FR-FLU-012): one row per physical tube, in `tube_rows` order (natural by tag, ties by
/// the from end, then ID); row ID the tube. `from` is a valve's working port end, else end a. `size` prints od×id in
/// millimetres, `length` in metres with its source; `location` prints "from → to" when the tube crosses a location
/// boundary, empty otherwise; `page` the page of the tube's own connection. After the tubes stand the ports without one
/// ([`tube_notes`]), each note a line across the table.
#[derive(Clone, Copy, Debug)]
pub struct TubeList;

impl ReportKindDef for TubeList {
    fn kind(&self) -> ReportKind {
        ReportKind::TubeList
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Fluid
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("tag", CellType::Ident, text!("column-tag")).weighted(8),
            ColumnDef::new("from", CellType::Ident, text!("column-from")).weighted(12),
            ColumnDef::new("from_role", CellType::Text, text!("column-from-role"))
                .weighted(8)
                .offered(),
            ColumnDef::new("to", CellType::Ident, text!("column-to")).weighted(12),
            ColumnDef::new("to_role", CellType::Text, text!("column-to-role"))
                .weighted(8)
                .offered(),
            ColumnDef::new("medium", CellType::Text, text!("column-medium")).weighted(12),
            ColumnDef::new("line_kind", CellType::Text, text!("column-line"))
                .weighted(8)
                .offered(),
            ColumnDef::new("size", CellType::Ident, text!("column-od-id")).weighted(7),
            ColumnDef::new("material", CellType::Ident, text!("column-material")).weighted(9),
            ColumnDef::new("colour", CellType::Colour, text!("column-colour")).weighted(7),
            ColumnDef::new("part", CellType::Ident, text!("column-tube-part")).weighted(10),
            ColumnDef::new("length", CellType::Qty, text!("column-length")).weighted(6),
            ColumnDef::new("length_source", CellType::Text, text!("column-source"))
                .weighted(8)
                .offered(),
            ColumnDef::new("fitting_a", CellType::Ident, text!("column-fitting-a")).weighted(9),
            ColumnDef::new("fitting_b", CellType::Ident, text!("column-fitting-b")).weighted(9),
            ColumnDef::new("location", CellType::Ident, text!("column-location-change")).weighted(16),
            ColumnDef::new("page", CellType::Folio, text!("column-page")).weighted(5),
        ]
    }

    /// The offered columns: a page has no room for them, the file has them (doc 11 §8.2).
    fn filed(&self) -> &'static [&'static str] {
        &["from_role", "to_role", "line_kind", "length_source"]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());
        for r in q.get::<TubeRows>(()).iter() {
            let row = tube_row(q, &set.columns, r);
            set.rows.push(row);
        }
        for (i, note) in (0u32..).zip(tube_notes(q)) {
            let mut cells = vec![Cell::Empty; set.columns.len()];
            cells[0] = note;
            set.rows.push(Row {
                id: RowId(vec![RowKey::Name(super::air::NOTE.to_owned()), RowKey::Index(i)]),
                kind: RowKind::GroupFooter,
                cells,
                links: Vec::new(),
                sources: Vec::new(),
            });
        }
        set
    }
}

/// The ports the tube list has no tube for, one sentence each (doc 11 §8.4 rule 22): per plug part the ports it closes
/// ("Closed with plug EW-GEN-STP-2: -201K1-Q3:2, -201K1-Q3:4."), then the ports closed with a plug without a part; the
/// same of the silencers; then the devices screwed into a port and those pushed into one (§2.8 rule 9). A device that is
/// not fitted has neither, and a sentence with nothing to name is left out. The window's Tube table shows them under its rows.
pub fn tube_notes(q: &Q) -> Vec<Cell> {
    use ew_schema::ClosureKind;
    // By what closes them: plugs before silencers, a part in natural order before none.
    type By = (bool, bool, ew_mltext::NaturalKey, String);
    let mut closed: std::collections::BTreeMap<By, Vec<ew_derive::CpRef>> = std::collections::BTreeMap::new();
    for p in ew_derive::all_closed_ports(q) {
        if p.device.is_some_and(|d| !ew_derive::is_fitted(q, d)) {
            continue;
        }
        let number = (p.part.as_ref()).map_or_else(String::new, |r| ew_derive::printed_number(q, r));
        let by = (
            p.kind == ClosureKind::Silencer,
            number.is_empty(),
            ew_mltext::natural_key(&number),
            number,
        );
        closed
            .entry(by)
            .or_default()
            .push(ew_derive::CpRef::new(p.function, p.idx));
    }
    let mut out: Vec<Cell> = closed
        .into_iter()
        .map(|((silencer, _, _, number), ports)| {
            let names = Names::new(q);
            let ports = (ports.into_iter().map(|cp| names.cp(cp)))
                .collect::<Vec<_>>()
                .join(", ");
            names.cell(in_languages(&match (silencer, number.is_empty()) {
                (false, false) => text!(
                    "tube-note-plug",
                    ew_l10n::TextArg::Ml(super::parts::part_number_words(&number)),
                    ports
                ),
                (false, true) => text!("tube-note-plug-no-part", ports),
                (true, false) => text!(
                    "tube-note-silencer",
                    ew_l10n::TextArg::Ml(super::parts::part_number_words(&number)),
                    ports
                ),
                (true, true) => text!("tube-note-silencer-no-part", ports),
            }))
        })
        .collect();
    let fitted = |cp| ew_derive::port_device(q, cp).is_none_or(|d| ew_derive::is_fitted(q, d));
    let (pushed, screwed): (Vec<_>, Vec<_>) = (ew_derive::joints(q).into_iter())
        .filter(|j| fitted(j.end) && fitted(j.port))
        .partition(|j| j.pushed);
    let named = |joints: Vec<ew_derive::Joint>, note: fn(Text) -> Text| {
        let names = Names::new(q);
        let words: Vec<TextArg> = (joints.into_iter())
            .filter_map(|j| {
                let device = ew_derive::port_device(q, j.end)?;
                Some(text!("tube-note-mounted-one", names.device(device), names.cp(j.port)).into())
            })
            .collect();
        let between = || Text::bare(", ");
        (!words.is_empty()).then(|| {
            names.cell(in_languages(&note(Text::bare(List::new(
                words,
                between(),
                between(),
            )))))
        })
    };
    out.extend(named(screwed, |w| text!("tube-note-mounted", w)));
    out.extend(named(pushed, |w| text!("tube-note-pushed", w)));
    out
}

fn tube_row(q: &Q, columns: &[ColumnDef], r: &TubeRow) -> Row {
    let mut cells = vec![Cell::Empty; columns.len()];
    put(columns, &mut cells, "tag", Cell::ident(&r.tag));
    put(columns, &mut cells, "from", end_cell(q, &r.from));
    put(columns, &mut cells, "to", end_cell(q, &r.to));
    if let Some(role) = &r.from.role {
        put(columns, &mut cells, "from_role", ml_cell(port_role_text(role)));
    }
    if let Some(role) = &r.to.role {
        put(columns, &mut cells, "to_role", ml_cell(port_role_text(role)));
    }
    put(columns, &mut cells, "medium", ml_cell(medium_text(q, r.net)));
    put(
        columns,
        &mut cells,
        "line_kind",
        ml_cell(line_kind_text(&r.line_kind)),
    );
    let size = ew_l10n::Text::bare(r.props.size_text());
    put(columns, &mut cells, "size", measured_cell(q, &size));
    if let Some(m) = &r.props.material {
        put(columns, &mut cells, "material", Cell::ident(m.value.code()));
    }
    if let Some(c) = &r.props.colour {
        put(columns, &mut cells, "colour", Cell::Colour(c.value.clone()));
    }
    put(
        columns,
        &mut cells,
        "part",
        match copy_number(q, r.props.part.as_ref().map(|p| p.value)) {
            n if n.is_empty() => Cell::Empty,
            n => super::parts::part_number_cell(&n),
        },
    );
    put(
        columns,
        &mut cells,
        "length",
        // No length says so, as in the cable list. An estimate after "≈".
        r.length
            .value()
            .map_or(Cell::Missing(MissingReason::Length), |n| {
                Cell::stale_if(Cell::metres(n), !r.length.exact())
            }),
    );
    put(
        columns,
        &mut cells,
        "length_source",
        ml_cell(source_text(&r.length)),
    );
    put(columns, &mut cells, "fitting_a", fitting_cell(q, &r.from));
    put(columns, &mut cells, "fitting_b", fitting_cell(q, &r.to));
    if let Some([from, to]) = r.location_change(q) {
        let words = |p: TubePlace| match p {
            TubePlace::In(location) if location.is_empty() => {
                ew_l10n::TextArg::from(ew_derive::text!("place-no-location"))
            }
            TubePlace::In(location) => location.into(),
            TubePlace::OnMachine => ew_l10n::TextArg::from(ew_derive::text!("place-on-machine")),
        };
        let cell = match (&from, &to) {
            (TubePlace::In(a), TubePlace::In(b)) if !a.is_empty() && !b.is_empty() => {
                Cell::ident(&format!("{a} → {b}"))
            }
            _ => words_cell(&ew_derive::text::tube_ends(words(from), words(to))),
        };
        put(columns, &mut cells, "location", cell);
    }
    if let Some(page) = r.page {
        put(columns, &mut cells, "page", Cell::Folio(PageRef::Drawn(page)));
    }
    let mut row = Row::data(RowId::entity(r.id), cells);
    row.sources = r.constituents.iter().map(|c| c.cast()).collect();
    row
}

// ---------------------------------------------------------------------------------------------------------
// tube_labels

/// The tube labels (doc 11 §8.2, FR-FLU-013), the label engine's input: one row per tube end, in `tube_rows` order,
/// the from end first; the text is the tube's line tag, else the destination (the other end, `-203Q1:A`). Row ID the
/// tube with the end's index. No marker part (no part data names one).
#[derive(Clone, Copy, Debug)]
pub struct TubeLabels;

impl ReportKindDef for TubeLabels {
    fn kind(&self) -> ReportKind {
        ReportKind::TubeLabels
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Fluid
    }

    /// The label list's columns (doc 13 §5.3): the tube markers are labels of the one label engine.
    fn columns(&self) -> Vec<ColumnDef> {
        super::labels::label_columns()
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        super::labels::label_set_rows(q, |set| set == ew_derive::LabelSet::TubeMarkers)
    }
}

// ---------------------------------------------------------------------------------------------------------
// valve_terminal_config

/// The valve-terminal configuration (doc 11 §8.2, FR-FLU-015): per valve terminal, a row for the terminal and each
/// child in position order, and for a module with valve positions a row per position up to its count: position,
/// module, module part, order code, valve, valve part, solenoids, addresses, function text, process tag, occupancy and
/// where it is drawn (`ew_derive::drawn_at`: a position's cell, on the part that holds it).
/// A terminal's row prints its first order code, each further one a row of its own under it with that cell alone. Row
/// ID the module (with the position for a position row, with `order-code` and its number for a further code).
#[derive(Clone, Copy, Debug)]
pub struct ValveTerminalConfig;

impl ReportKindDef for ValveTerminalConfig {
    fn kind(&self) -> ReportKind {
        ReportKind::ValveTerminalConfig
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Fluid
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("module_position", CellType::Number, text!("column-slot")).weighted(5),
            ColumnDef::new("module", CellType::Tag, text!("column-module")).weighted(10),
            ColumnDef::new("module_part", CellType::Ident, text!("column-module-part")).weighted(10),
            ColumnDef::new("order_code", CellType::Ident, text!("column-order-code")).weighted(10),
            ColumnDef::new("position", CellType::Number, text!("column-position")).weighted(6),
            ColumnDef::new("valve", CellType::Ident, text!("column-valve")).weighted(11),
            ColumnDef::new("valve_part", CellType::Ident, text!("column-valve-part")).weighted(10),
            ColumnDef::new("solenoids", CellType::Ident, text!("column-solenoids")).weighted(7),
            ColumnDef::new("address", CellType::Address, text!("column-address")).weighted(9),
            ColumnDef::new("function", CellType::Text, text!("column-function-text")).weighted(12),
            ColumnDef::new("process_tag", CellType::Ident, text!("column-process-tag")).weighted(11),
            ColumnDef::new("occupancy", CellType::Text, text!("column-occupancy")).weighted(12),
            ColumnDef::new("drawn_at", CellType::Ident, text!("column-drawn-at")).weighted(9),
        ]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());
        for r in q.get::<ValveTerminalRows>(()).iter() {
            let c = &set.columns;
            let mut cells = vec![Cell::Empty; c.len()];
            if let Some(p) = r.module_position {
                put(c, &mut cells, "module_position", Cell::Number(i64::from(p)));
            }
            put(c, &mut cells, "module", Cell::Tag(r.module));
            put(c, &mut cells, "module_part", part_cell(q, r.module));
            let mut id = RowId::entity(r.module);
            if let Some(p) = r.position {
                put(c, &mut cells, "position", Cell::Number(i64::from(p)));
                id = id.with(RowKey::Index(p));
                let occupancy = match (&r.slot, &r.state) {
                    (VtSlot::Valve, Some(DeviceState::Spare)) => in_languages(&text!("cell-valve-spare")),
                    (VtSlot::Valve, Some(DeviceState::Reserved)) => {
                        in_languages(&text!("cell-valve-reserved"))
                    }
                    (VtSlot::Valve, Some(DeviceState::NotFitted)) => {
                        in_languages(&text!("cell-valve-not-fitted"))
                    }
                    (VtSlot::Valve, _) => in_languages(&text!("cell-valve")),
                    (VtSlot::Blank, _) => in_languages(&text!("cell-blanking-plate")),
                    (VtSlot::Empty, _) => in_languages(&text!("cell-empty")),
                    (VtSlot::Module, _) => MlText::default(),
                };
                put(c, &mut cells, "occupancy", ml_cell(occupancy));
            }
            if let Some(d) = r.device {
                put(c, &mut cells, "valve", Cell::Tag(d));
                put(c, &mut cells, "valve_part", part_cell(q, d));
            }
            put(c, &mut cells, "solenoids", Cell::ident(&r.solenoids.join(", ")));
            if let Some(a) = &r.addresses {
                put(c, &mut cells, "address", Cell::Address(a.clone()));
            }
            put(c, &mut cells, "function", ml_cell(r.function_text.clone()));
            put(
                c,
                &mut cells,
                "process_tag",
                Cell::ident(r.process_tag.as_deref().unwrap_or_default()),
            );
            // A terminal's row prints its first order code, each further one a row of its own under it.
            let codes: Vec<String> = (r.module == r.terminal && r.position.is_none())
                .then(|| q.devices().get(r.module).and_then(|d| d.aspects.assembly.clone()))
                .flatten()
                .map(|a| {
                    a.configs
                        .iter()
                        .map(|c| c.order_code.as_str().to_owned())
                        .collect()
                })
                .unwrap_or_default();
            if let Some(first) = codes.first() {
                put(c, &mut cells, "order_code", Cell::ident(first));
            }
            if let Some(at) = ew_derive::drawn_at(q, r) {
                put(c, &mut cells, "drawn_at", Cell::ident(&at));
            }
            let mut row = Row::data(id, cells);
            row.sources = r
                .device
                .into_iter()
                .map(|d| d.cast())
                .chain([r.module.cast()])
                .collect();
            set.rows.push(row);
            for (n, code) in (2u32..).zip(codes.iter().skip(1)) {
                let mut cells = vec![Cell::Empty; set.columns.len()];
                put(&set.columns, &mut cells, "order_code", Cell::ident(code));
                let id = RowId::entity(r.module)
                    .with(RowKey::Name("order-code".into()))
                    .with(RowKey::Index(n));
                let mut row = Row::data(id, cells);
                row.sources = vec![r.module.cast()];
                set.rows.push(row);
            }
        }
        set
    }
}

// ---------------------------------------------------------------------------------------------------------
// medium_overview

/// The medium overview (doc 11 §8.2, FR-FLU-016): one row per project medium, in natural order of its name: the
/// name, its definition points, the nominal pressure, the quality class, the consumers (valves whose port 1 and actuators
/// whose consumer port lie in a net carrying it) with their count, and the default tube. Row ID the medium.
#[derive(Clone, Copy, Debug)]
pub struct MediumOverview;

impl ReportKindDef for MediumOverview {
    fn kind(&self) -> ReportKind {
        ReportKind::MediumOverview
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Fluid
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("medium", CellType::Text, text!("column-medium")).weighted(16),
            ColumnDef::new("sources", CellType::Ident, text!("column-sources")).weighted(14),
            ColumnDef::new("p_nom", CellType::Qty, text!("column-pressure")).weighted(8),
            ColumnDef::new("kind", CellType::Text, text!("column-kind"))
                .weighted(8)
                .offered(),
            ColumnDef::new("quality", CellType::Ident, text!("column-quality")).weighted(8),
            ColumnDef::new("consumers", CellType::Range, text!("column-consumers")).weighted(20),
            ColumnDef::new("consumer_count", CellType::Number, text!("column-count")).weighted(6),
            ColumnDef::new("default_tube", CellType::Ident, text!("column-default-tube")).weighted(12),
            ColumnDef::new("consumption", CellType::Qty, text!("column-consumption")).weighted(8),
        ]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());
        let media = q.table::<Medium>();
        let air = q.get::<ew_derive::AirRows>(());
        for r in q.get::<MediumRows>(()).iter() {
            let Some(m) = media.get(r.medium) else { continue };
            let c = &set.columns;
            let mut cells = vec![Cell::Empty; c.len()];
            put(c, &mut cells, "medium", ml_cell(m.name.clone()));
            let sources = Names::words(q, |name| Text::bare(sources_text(q, &r.sources, name)));
            put(c, &mut cells, "sources", sources);
            put(
                c,
                &mut cells,
                "p_nom",
                Cell::Qty(m.p_nom, QtyUnit::Unit(Unit::Bar)),
            );
            put(
                c,
                &mut cells,
                "kind",
                ml_cell(ew_derive::medium_kind_text(&m.discipline)),
            );
            put(
                c,
                &mut cells,
                "quality",
                Cell::ident(m.quality.as_ref().map(|x| x.as_str()).unwrap_or_default()),
            );
            put(c, &mut cells, "consumers", Cell::Range(r.consumers.clone()));
            put(
                c,
                &mut cells,
                "consumer_count",
                Cell::Number(i64::try_from(r.consumers.len()).unwrap_or(i64::MAX)),
            );
            put(
                c,
                &mut cells,
                "default_tube",
                measured_cell(q, &ew_l10n::Text::bare(tube_spec_text(q, &m.default_tube))),
            );
            // A supply's total (doc 11 §5.7 rule 9), where its air is counted when another supply counts it (rule 10), "—"
            // while nothing is counted; a medium of another discipline none.
            if let Some(s) = air.supply(r.medium) {
                put(c, &mut cells, "consumption", super::air::consumption(q, s));
            }
            let mut row = Row::data(RowId::entity(r.medium), cells);
            row.sources = vec![r.medium.cast()];
            set.rows.push(row);
        }
        set
    }
}

// ---------------------------------------------------------------------------------------------------------
// actuator_list

/// The actuator list (doc 11 §8.2, FR-FLU-036): one row per actuator in `actuator_rows` order (its page, then its tag);
/// row ID the actuator. Its function text, part, the valves that drive it with their outputs by solenoid, the sensor at
/// each end with its input's address ("I0.3"; "to -X101:4" where it leaves this project at terminals, "not
/// connected" without either) and, offered, how the signal reaches it ("plugged into
/// -201K1", "through -X1041:3,4,5"), the intermediate sensors with theirs, the tubes at its ports with their size, and
/// where it is drawn ("201-C4"). A position without a sensor is empty.
#[derive(Clone, Copy, Debug)]
pub struct ActuatorList;

/// The intermediate sensors of a row with their inputs ("-201B5 I4.4"), in every language; empty without one.
fn intermediates(q: &Q, r: &ActuatorRow) -> Cell {
    let cells: Vec<&SensorCell> = r
        .sensors
        .iter()
        .filter(|s| matches!(s.at, Some(SensorPosition::Intermediate(_))))
        .collect();
    if cells.is_empty() {
        return Cell::Empty;
    }
    let names = Names::new(q);
    let texts: Vec<(String, MlText)> = (cells.iter())
        .map(|s| (names.device(s.sensor), input(q, s, &names)))
        .collect();
    let in_lang = |lang: &str| {
        let tag: LangTag = lang.parse().expect("a language tag");
        (texts.iter())
            .map(|(sensor, input)| format!("{sensor} {}", input.text_for(&tag).unwrap_or_default()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    names.cell(langs(&in_lang("en-GB"), &in_lang("nl-NL")))
}

/// The input of a row's sensor, its devices written by `names`.
fn input(q: &Q, s: &SensorCell, names: &Names) -> MlText {
    ew_derive::input_text(q, s.sensor, s.input.as_ref(), &|d, level| names.name(d, level))
}

impl ReportKindDef for ActuatorList {
    fn kind(&self) -> ReportKind {
        ReportKind::ActuatorList
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Fluid
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("tag", CellType::Ident, text!("column-tag")).weighted(8),
            ColumnDef::new("function", CellType::Text, text!("column-function-text")).weighted(14),
            ColumnDef::new("part", CellType::Ident, text!("column-part")).weighted(10),
            ColumnDef::new("valve", CellType::Ident, text!("column-valve")).weighted(9),
            ColumnDef::new("outputs", CellType::Ident, text!("column-outputs")).weighted(10),
            ColumnDef::new("retracted", CellType::Ident, text!("column-retracted")).weighted(8),
            ColumnDef::new("retracted_input", CellType::Text, text!("column-retracted-input")).weighted(12),
            // How each input is reached ("plugged into -201K1", "through -X1041:3,4,5"): ticked by List columns….
            ColumnDef::new(
                "retracted_through",
                CellType::Text,
                text!("column-retracted-through"),
            )
            .weighted(12)
            .offered(),
            ColumnDef::new("extended", CellType::Ident, text!("column-extended")).weighted(8),
            ColumnDef::new("extended_input", CellType::Text, text!("column-extended-input")).weighted(12),
            ColumnDef::new(
                "extended_through",
                CellType::Text,
                text!("column-extended-through"),
            )
            .weighted(12)
            .offered(),
            ColumnDef::new("intermediate", CellType::Text, text!("column-intermediate")).weighted(12),
            ColumnDef::new("tubes", CellType::Ident, text!("column-tubes")).weighted(14),
            // The duty, force and air (doc 11 §5.7): List columns… ticks them into a block's print.
            ColumnDef::new("cycles", CellType::Qty, text!("column-cycles"))
                .weighted(6)
                .offered(),
            ColumnDef::new("load", CellType::Qty, text!("column-load"))
                .weighted(6)
                .offered(),
            ColumnDef::new("speed", CellType::Qty, text!("column-speed"))
                .weighted(6)
                .offered(),
            ColumnDef::new("pressure", CellType::Qty, text!("column-pressure-bar"))
                .weighted(6)
                .offered(),
            ColumnDef::new("force_adv", CellType::Qty, text!("column-force-adv"))
                .weighted(6)
                .offered(),
            ColumnDef::new("force_retr", CellType::Qty, text!("column-force-retr"))
                .weighted(6)
                .offered(),
            ColumnDef::new("load_share", CellType::Ident, text!("column-load-share"))
                .weighted(6)
                .offered(),
            ColumnDef::new("air_cycle", CellType::Qty, text!("column-air-cycle"))
                .weighted(7)
                .offered(),
            ColumnDef::new("air_min", CellType::Qty, text!("column-air-min"))
                .weighted(7)
                .offered(),
            ColumnDef::new("flow_needed", CellType::Qty, text!("column-flow-needed"))
                .weighted(7)
                .offered(),
            ColumnDef::new("valve_flow", CellType::Qty, text!("column-valve-flow"))
                .weighted(7)
                .offered(),
            ColumnDef::new("page", CellType::Ident, text!("column-page")).weighted(6),
        ]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());
        let air = q.get::<ew_derive::AirRows>(());
        for r in q.get::<ActuatorRows>(()).iter() {
            let c = &set.columns;
            let mut cells = vec![Cell::Empty; c.len()];
            put(c, &mut cells, "tag", Cell::Tag(r.device));
            put(c, &mut cells, "function", ml_cell(r.function_text.clone()));
            put(c, &mut cells, "part", part_cell(q, r.device));
            if !r.valves.is_empty() {
                put(c, &mut cells, "valve", Cell::Range(r.valves.clone()));
            }
            put(c, &mut cells, "outputs", Cell::ident(&r.outputs));
            for (at, tag, input_key, through) in [
                (
                    SensorPosition::Retracted,
                    "retracted",
                    "retracted_input",
                    "retracted_through",
                ),
                (
                    SensorPosition::Extended,
                    "extended",
                    "extended_input",
                    "extended_through",
                ),
            ] {
                if let Some(s) = r.at(&at) {
                    put(c, &mut cells, tag, Cell::Tag(s.sensor));
                    let names = Names::new(q);
                    let text = input(q, s, &names);
                    put(c, &mut cells, input_key, names.cell(text));
                    let names = Names::new(q);
                    let name = |d, level| names.name(d, level);
                    let text = ew_derive::through_words(q, s.sensor, s.input.as_ref(), &name);
                    put(c, &mut cells, through, names.cell(text));
                }
            }
            put(c, &mut cells, "intermediate", intermediates(q, r));
            put(
                c,
                &mut cells,
                "tubes",
                Names::words(q, |name| r.tube_words(q, name)),
            );
            if let Some(a) = air.actuators.get(&r.device) {
                super::air::actuator_cells(q, c, &mut cells, a);
            }
            put(c, &mut cells, "page", Cell::ident(&r.place));
            let mut row = Row::data(RowId::entity(r.device), cells);
            row.sources = std::iter::once(r.device.cast())
                .chain(r.sensors.iter().map(|s| s.sensor.cast()))
                .collect();
            set.rows.push(row);
        }
        set
    }
}
