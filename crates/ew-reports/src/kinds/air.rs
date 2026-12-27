// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Air consumption and force (doc 11 §5.7, §8.2): the report kind `air_consumption` (FR-FLU-044) and the cells of an
//! actuator's figures, which the actuator list, the medium overview and the kind print alike. Every figure is
//! `air_rows()`'s, rounded once here where it is printed (rule 15): Nl per cycle to three decimals, Nl/min to one, a
//! force to whole N, a share to whole per cent, a flow need to whole Nl/min.

use ew_derive::{
    ActuatorAir, AirRows, AirRowsV, CpRef, NotCounted, Q, Supply, auto_function_text, litres, newtons,
};
use ew_l10n::{Text, TextArg};
use ew_schema::{Device, Medium, ReportBlock, ReportKind};
use ew_units::Dec3;

use super::conn::{ml_cell, put};
use super::fluid::sources_text;
use crate::kind::ReportKindDef;
use crate::names::Names;
use crate::rowset::{Cell, CellType, ColumnDef, QtyUnit, Row, RowId, RowKey, RowKind, RowSet};
use crate::words::{in_languages, in_languages_measured};

/// The rows' discriminators: a supply's row, its leakage row, the rows of its units' air that other supplies count and
/// its units' rows, All supplies, No medium and the notes. An actuator's row is its device alone.
pub const SUPPLY: &str = "supply";
/// A supply's leakage row.
pub const LEAKAGE: &str = "leakage";
/// The row of the air a supply's units pass that another supply counts: the supply's medium, then the other's.
pub const ELSEWHERE: &str = "elsewhere";
/// A unit's row.
pub const UNIT: &str = "unit";
/// The row All supplies.
pub const ALL: &str = "all";
/// The heading row of No medium.
pub const NO_MEDIUM: &str = "no_medium";
/// A note's row.
pub const NOTE: &str = "note";

/// A plain number as printed, no unit (the heading names it).
fn number(d: Dec3) -> Cell {
    Cell::Qty(d, QtyUnit::None)
}

/// The short mark of a figure that cannot be given.
fn dash() -> Cell {
    Cell::ident("—")
}

/// Litres of free air (nl in) to `decimals`, printed with all of them, after "≈" where `approx`.
fn air(nl: i64, decimals: u8, approx: bool) -> Cell {
    Cell::stale_if(
        Cell::Qty(litres(nl, u32::from(decimals)), QtyUnit::Places(decimals)),
        approx,
    )
}

/// A pressure range in bar as printed: "6", or "4–6" where the force's and the air's differ.
pub fn pressure_cell(q: &Q, p: Option<(Dec3, Dec3)>) -> Cell {
    match p {
        None => dash(),
        Some((low, high)) if low == high => number(low),
        Some((low, high)) => ml_cell(in_languages_measured(
            q,
            &Text::bare(TextArg::Plain(format!("{low}–{high}"))),
        )),
    }
}

/// A share in whole per cent ("83 %").
pub fn share_cell(share: Dec3) -> Cell {
    Cell::ident(&format!("{} %", share.0 / 1000))
}

/// An actuator's cells of the actuator list's columns from Cycles/min on (doc 11 §5.7 "The window"): its duty as
/// typed, then its pressure, forces, share, air and flows; "—" for a figure it cannot give.
pub fn actuator_cells(q: &Q, columns: &[ColumnDef], cells: &mut [Cell], a: &ActuatorAir) {
    for (key, value) in [("cycles", a.cycles), ("load", a.load), ("speed", a.speed)] {
        if let Some(v) = value {
            put(columns, cells, key, number(v));
        }
    }
    pressure_and_force(q, columns, cells, a);
    if let Some(share) = a.load_share() {
        put(columns, cells, "load_share", share_cell(share));
    }
    put(
        columns,
        cells,
        "air_cycle",
        a.per_cycle.map_or_else(dash, |n| air(n, 3, a.approx)),
    );
    put(
        columns,
        cells,
        "air_min",
        a.per_minute.map_or_else(dash, |n| air(n, 1, a.approx)),
    );
    if let Some(n) = a.flow_needed {
        put(columns, cells, "flow_needed", number(litres(n, 0)));
    }
    if !a.valves.is_empty() {
        put(
            columns,
            cells,
            "valve_flow",
            a.valves
                .iter()
                .filter_map(|v| v.qn)
                .min()
                .map_or_else(dash, number),
        );
    }
}

/// An actuator's pressure and the forces that follow from it, the actuator list's cells and the air consumption's: "—" for
/// a single-acting cylinder's return and for a cylinder without sizes.
fn pressure_and_force(q: &Q, columns: &[ColumnDef], cells: &mut [Cell], a: &ActuatorAir) {
    put(columns, cells, "pressure", pressure_cell(q, a.pressure()));
    let force = |f: Option<i64>| f.map_or_else(dash, |f| number(newtons(f)));
    put(columns, cells, "force_adv", force(a.force_adv));
    put(columns, cells, "force_retr", force(a.force_retr));
}

/// Why an actuator is listed and not counted, as its Note says it ("not counted: no piston diameter and stroke in
/// EW-GEN-GRP-1").
pub fn not_counted_text(q: &Q, a: &ActuatorAir) -> Option<Text> {
    Some(match a.not_counted.as_ref()? {
        NotCounted::NoMedium => text!("air-note-no-medium"),
        NotCounted::NoPressure => text!("air-note-no-pressure"),
        NotCounted::NoPart => text!("air-note-no-part"),
        NotCounted::NotSized(fields) => text!(
            "air-note-not-sized",
            ew_derive::part_fields::fields_arg(fields),
            ew_l10n::TextArg::Ml(super::parts::part_number_words(&ew_derive::part_number(
                q, a.device
            )))
        ),
        NotCounted::NoCycles => text!("air-note-no-cycles"),
    })
}

/// A cylinder's sizes as the report prints them ("32/12 × 100 mm, double-acting"); `None` without a piston and a stroke.
fn cylinder_text(a: &ActuatorAir) -> Option<Text> {
    let sizes = ew_derive::cylinder_sizes(a.piston, a.rod, a.stroke)?;
    Some(if a.double {
        text!("air-cylinder-double", sizes)
    } else {
        text!("air-cylinder-single", sizes)
    })
}

/// The air consumption (doc 11 §8.2, FR-FLU-044): per supply (a pneumatic medium, in natural order of its name) its
/// header (a heading row: the medium, its pressure, its total and where it is defined), its actuators in natural tag
/// order (each counted one's figures, each other's why in Note), its leakage row and its units' rows (part, nominal
/// flow, the air passed and its share); then the heading No medium with the actuators no pressure reaches; then, with
/// any supply, All supplies, the sum of their totals; then the four notes, which print across the table at its end.
#[derive(Clone, Copy, Debug)]
pub struct AirConsumption;

impl ReportKindDef for AirConsumption {
    fn kind(&self) -> ReportKind {
        ReportKind::AirConsumption
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Fluid
    }

    /// The widths are millimetres of the house table (261 mm): a number column the width its heading takes at the full
    /// size in the wider of English and Dutch, so every heading prints at one size; the rest to the texts. Function
    /// text, Cylinder Nl and Tubes Nl are offered in List columns…: the page prints twelve columns. The texts wrap in
    /// their cells, the headings do not.
    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("consumer", CellType::Tag, text!("column-consumer")).weighted(17),
            ColumnDef::new("function", CellType::Text, text!("column-function-text"))
                .weighted(22)
                .offered(),
            ColumnDef::new("part", CellType::Ident, text!("column-part")).weighted(18),
            ColumnDef::new("cylinder", CellType::Text, text!("column-cylinder")).weighted(27),
            ColumnDef::new("pressure", CellType::Qty, text!("column-pressure-bar")).weighted(24),
            ColumnDef::new("force_adv", CellType::Qty, text!("column-force-adv")).weighted(23),
            ColumnDef::new("force_retr", CellType::Qty, text!("column-force-retr")).weighted(23),
            ColumnDef::new("load", CellType::Qty, text!("column-load")).weighted(14),
            ColumnDef::new("cycles", CellType::Qty, text!("column-cycles")).weighted(21),
            ColumnDef::new("cylinder_nl", CellType::Qty, text!("column-cylinder-nl"))
                .weighted(18)
                .offered(),
            ColumnDef::new("tubes_nl", CellType::Qty, text!("column-tubes-nl"))
                .weighted(18)
                .offered(),
            ColumnDef::new("air_cycle", CellType::Qty, text!("column-air-cycle")).weighted(22),
            ColumnDef::new("air_min", CellType::Qty, text!("column-air-min")).weighted(28),
            ColumnDef::new("nominal_flow", CellType::Qty, text!("column-nominal-flow")).weighted(22),
            ColumnDef::new("note", CellType::Text, text!("column-note")).weighted(22),
        ]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());
        let air = q.get::<AirRows>(());
        let media = q.get::<ew_derive::MediumRows>(());
        let supplies: Vec<&Supply> = air
            .supplies
            .iter()
            .filter(|s| {
                !s.actuators.is_empty()
                    || !s.units.is_empty()
                    || !s.elsewhere.is_empty()
                    || media
                        .iter()
                        .find(|r| r.medium == s.medium)
                        .is_some_and(|r| !r.sources.is_empty())
            })
            .collect();
        for s in &supplies {
            supply_rows(q, &mut set, &air, s);
        }
        if !air.no_medium.is_empty() {
            let mut cells = vec![Cell::Empty; set.columns.len()];
            put(
                &set.columns,
                &mut cells,
                "consumer",
                ml_cell(in_languages(&text!("air-no-medium"))),
            );
            set.rows.push(Row {
                id: RowId(vec![RowKey::Name(NO_MEDIUM.to_owned())]),
                kind: RowKind::Heading,
                cells,
                links: Vec::new(),
                sources: Vec::new(),
            });
            for d in &air.no_medium {
                if let Some(a) = air.actuators.get(d) {
                    set.rows.push(actuator_row(q, &set.columns, a));
                }
            }
        }
        // The machine's total, the table's last row: with one supply too, whose own total stands in its head, above
        // the fold of a long supply.
        if !supplies.is_empty() {
            let total: i64 = supplies.iter().map(|s| s.total).sum();
            let mut cells = vec![Cell::Empty; set.columns.len()];
            put(
                &set.columns,
                &mut cells,
                "consumer",
                ml_cell(in_languages(&text!("air-all-supplies"))),
            );
            let all = if supplies.iter().all(|s| s.counted == 0) {
                dash()
            } else {
                air_total(total, supplies.iter().any(|s| s.approx))
            };
            put(&set.columns, &mut cells, "air_min", all);
            set.rows
                .push(Row::data(RowId(vec![RowKey::Name(ALL.to_owned())]), cells));
        }
        for (i, note) in notes().iter().enumerate() {
            let mut cells = vec![Cell::Empty; set.columns.len()];
            cells[0] = ml_cell(in_languages(note));
            set.rows.push(Row {
                id: RowId(vec![
                    RowKey::Name(NOTE.to_owned()),
                    RowKey::Index(u32::try_from(i).unwrap_or(u32::MAX)),
                ]),
                kind: RowKind::GroupFooter,
                cells,
                links: Vec::new(),
                sources: Vec::new(),
            });
        }
        set
    }
}

/// The report's notes, in order (doc 11 §8.2): what the figures are, how they are made, what they leave out, and "≈";
/// the Air consumption tab shows the first under its grid and all of them in its tooltip.
pub fn notes() -> [Text; 4] {
    [
        text!("air-note-1"),
        text!("air-note-2"),
        text!("air-note-3"),
        text!("air-note-4"),
    ]
}

/// A total in Nl/min, after "≈" where marked.
fn air_total(nl: i64, approx: bool) -> Cell {
    air(nl, 1, approx)
}

/// A figure of supply `s` in Nl/min, its total, its leakage or a unit's flow, after "≈" where marked: "—" while the
/// supply counts no actuator and the figure is nothing (doc 11 §5.7 "The window").
fn supply_air(s: &Supply, nl: i64, approx: bool) -> Cell {
    if s.counted == 0 && nl == 0 {
        dash()
    } else {
        air_total(nl, approx)
    }
}

/// The total of supply `s` at the head of its group in the Air consumption, "—" while it counts no actuator.
fn supply_total(s: &Supply) -> Cell {
    supply_air(s, s.total, s.approx)
}

/// The medium overview's Consumption: the supply's total, or, where it counts no actuator and another supply counts the
/// air its units pass, where that air is counted.
pub fn consumption(q: &Q, s: &Supply) -> Cell {
    if s.counted == 0 && !s.elsewhere.is_empty() {
        counted_in(q, &s.elsewhere)
    } else {
        supply_total(s)
    }
}

/// "Counted in Clamping air": the media that count the air `of` a supply's units.
fn counted_in(q: &Q, of: &[ew_derive::Elsewhere]) -> Cell {
    let media = q.table::<Medium>();
    let names: Vec<_> = of.iter().filter_map(|e| media.get(e.medium)).collect();
    let names = ew_mltext::MlText::from_langs(crate::catalogue().tags().into_iter().filter_map(|tag| {
        let lang: ew_mltext::LangTag = tag.parse().ok()?;
        let of: Vec<&str> = names
            .iter()
            .map(|m| ew_derive::text_in(&m.name, Some(&lang)))
            .collect();
        Some((lang, of.join(", ")))
    }));
    ml_cell(in_languages(&text!("air-counted-in", TextArg::Ml(names))))
}

/// A supply's group header in every language of the list texts (doc 11 §8.2): the medium `name`, its pressure `p`, its
/// total and the ports it is defined at (`sources`, none where empty), "Compressed air · 6 bar · 40.1 Nl/min · from
/// -201X1:1", each number as the list prints a quantity in that language.
fn supply_head(q: &Q, name: &ew_mltext::MlText, p: Dec3, s: &Supply, sources: &[CpRef]) -> Cell {
    let names = Names::new(q);
    let sources = sources_text(q, sources, &|d, level| names.name(d, level));
    let catalogue = crate::catalogue();
    let head = ew_mltext::MlText::from_langs(catalogue.tags().into_iter().filter_map(|tag| {
        let lang: ew_mltext::LangTag = tag.parse().ok()?;
        let comma = ew_derive::text::writes_comma(q, Some(&lang));
        let total = crate::render::fixed(litres(s.total, 1), 1, comma);
        let total = match (s.counted, s.approx) {
            (0, _) => "—".to_owned(),
            (_, true) => format!("≈ {total}"),
            (_, false) => total,
        };
        let name = ew_derive::text_in(name, Some(&lang)).to_owned();
        let pressure = crate::render::decimal(p, comma);
        let head = if sources.is_empty() {
            text!("air-supply-head", name, pressure, total)
        } else {
            text!("air-supply-head-from", name, pressure, total, sources.clone())
        };
        Some((lang, catalogue.text_or_english(&head, tag)))
    }));
    names.cell(head)
}

/// The rows of one supply: its row, its actuators, its leakage, the air its units pass that other supplies count, its
/// units.
fn supply_rows(q: &Q, set: &mut RowSet, air: &AirRowsV, s: &Supply) {
    let columns = set.columns.clone();
    let media = q.table::<Medium>();
    let Some(m) = media.get(s.medium) else {
        return;
    };
    let sources = q
        .get::<ew_derive::MediumRows>(())
        .iter()
        .find(|r| r.medium == s.medium)
        .map(|r| r.sources.clone())
        .unwrap_or_default();
    // The group's header (§8.2): a page prints its first cell across the table; the other cells carry the same figures
    // for the CSV and the Air consumption tab.
    let mut cells = vec![Cell::Empty; columns.len()];
    put(
        &columns,
        &mut cells,
        "consumer",
        supply_head(q, &m.name, m.p_nom, s, &sources),
    );
    put(&columns, &mut cells, "pressure", number(m.p_nom));
    put(&columns, &mut cells, "air_min", supply_total(s));
    if !sources.is_empty() {
        put(
            &columns,
            &mut cells,
            "note",
            Names::words(q, |name| text!("air-from", sources_text(q, &sources, name))),
        );
    }
    set.rows.push(Row {
        id: RowId(vec![
            RowKey::Name(SUPPLY.to_owned()),
            RowKey::Entity(s.medium.as_uuid()),
        ]),
        kind: RowKind::Heading,
        cells,
        links: Vec::new(),
        sources: vec![s.medium.cast()],
    });
    for d in &s.actuators {
        if let Some(a) = air.actuators.get(d) {
            set.rows.push(actuator_row(q, &columns, a));
        }
    }
    let mut cells = vec![Cell::Empty; columns.len()];
    put(
        &columns,
        &mut cells,
        "consumer",
        ml_cell(in_languages_measured(
            q,
            &text!("air-leakage", air.leakage.to_string()),
        )),
    );
    put(
        &columns,
        &mut cells,
        "air_min",
        supply_air(s, s.leakage, s.approx),
    );
    set.rows.push(Row::data(
        RowId(vec![
            RowKey::Name(LEAKAGE.to_owned()),
            RowKey::Entity(s.medium.as_uuid()),
        ]),
        cells,
    ));
    for e in &s.elsewhere {
        let mut cells = vec![Cell::Empty; columns.len()];
        put(
            &columns,
            &mut cells,
            "consumer",
            counted_in(q, std::slice::from_ref(e)),
        );
        put(&columns, &mut cells, "air_min", air_total(e.air, e.approx));
        set.rows.push(Row::data(
            RowId(vec![
                RowKey::Name(ELSEWHERE.to_owned()),
                RowKey::Entity(s.medium.as_uuid()),
                RowKey::Entity(e.medium.as_uuid()),
            ]),
            cells,
        ));
    }
    for u in &s.units {
        let mut cells = vec![Cell::Empty; columns.len()];
        put(&columns, &mut cells, "consumer", Cell::Tag(u.device));
        put(
            &columns,
            &mut cells,
            "part",
            super::cable_overview::part_cell(q, u.device),
        );
        put(
            &columns,
            &mut cells,
            "nominal_flow",
            u.qn.map_or_else(dash, number),
        );
        put(&columns, &mut cells, "air_min", supply_air(s, u.passes, u.approx));
        if let Some(share) = u.share().filter(|_| s.counted > 0 || u.passes > 0) {
            put(&columns, &mut cells, "note", share_cell(share));
        }
        let mut row = Row::data(
            RowId(vec![
                RowKey::Name(UNIT.to_owned()),
                RowKey::Entity(s.medium.as_uuid()),
                RowKey::Entity(u.device.as_uuid()),
            ]),
            cells,
        );
        row.sources = vec![u.device.cast()];
        set.rows.push(row);
    }
}

/// An actuator's row: its tag, function text, part and cylinder, its pressure, forces and cycles, its air (each counted one),
/// and why it is not counted.
fn actuator_row(q: &Q, columns: &[ColumnDef], a: &ActuatorAir) -> Row {
    let mut cells = vec![Cell::Empty; columns.len()];
    put(columns, &mut cells, "consumer", Cell::Tag(a.device));
    put(
        columns,
        &mut cells,
        "function",
        ml_cell(auto_function_text(q, a.device)),
    );
    put(
        columns,
        &mut cells,
        "part",
        match ew_derive::part_number(q, a.device) {
            number if number.is_empty() => Cell::Empty,
            number => super::parts::part_number_cell(&number),
        },
    );
    if let Some(t) = cylinder_text(a) {
        put(
            columns,
            &mut cells,
            "cylinder",
            ml_cell(in_languages_measured(q, &t)),
        );
    }
    pressure_and_force(q, columns, &mut cells, a);
    if let Some(load) = a.load {
        put(columns, &mut cells, "load", number(load));
    }
    if let Some(c) = a.cycles {
        put(columns, &mut cells, "cycles", number(c));
    }
    let tubes_approx = a.approx;
    for (key, value, decimals) in [
        ("cylinder_nl", a.cylinder.map(|n| (n, false)), 3),
        ("tubes_nl", a.tubes.map(|n| (n, tubes_approx)), 3),
        ("air_cycle", a.per_cycle.map(|n| (n, tubes_approx)), 3),
        ("air_min", a.per_minute.map(|n| (n, tubes_approx)), 1),
    ] {
        put(
            columns,
            &mut cells,
            key,
            value.map_or_else(dash, |(n, approx)| air(n, decimals, approx)),
        );
    }
    if let Some(t) = not_counted_text(q, a) {
        put(columns, &mut cells, "note", ml_cell(in_languages(&t)));
    }
    let mut row = Row::data(RowId::entity::<Device>(a.device), cells);
    row.sources = vec![a.device.cast()];
    row
}
