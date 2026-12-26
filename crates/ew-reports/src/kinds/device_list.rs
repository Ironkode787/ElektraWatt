// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `device_list`: the device list (FR-REP-008).

use ew_derive::{
    DevicePartLines, DeviceTag, LineSource, MainRep, PageRef, Q, RepAnchorCell, StructureOf,
    tech_data_with_value,
};
use ew_ids::Id;
use ew_mltext::{NaturalKey, natural_key};
use ew_schema::{Device, ReportBlock, ReportKind};

use super::conn::{is_listed_device, ml_cell, put};
use crate::kind::ReportKindDef;
use crate::names::Names;
use crate::rowset::{Cell, CellType, ColumnDef, LinkRef, LinkTarget, Row, RowId, RowSet};

/// The device list.
///
/// One row per device that is not a terminal (the device rows of `structure_overview`, one shared predicate), in the
/// natural order of the full tag, ties by ID; row ID `entity(device)`, sources the device. The kind does not group:
/// doc 09's grouping by location is a block's `group` over the `location` column.
///
/// - `tag`: the full designation (`=P01+J-E-2416-101F1`).
/// - `function_text`: the device's function text, empty when none.
/// - `parts`: the part numbers of the device's own part uses (`LineSource::Device` lines and a placed strip's end-bracket
///   line, `LineSource::GroupAccessory`, which is one of its part uses; no strip accessory, bridge, configuration or
///   carrier line), each once, in line order, joined by ", "; of a lead without a part the device it comes with.
/// - `tech_data`: a fluid device's value and the technical data (`ew_derive::tech_data_with_value`).
/// - `location`: the location designation, as `structure_overview` prints it.
/// - `main_rep`: the frame cell of the device's main representation (`MainRep`, `RepAnchorCell`), empty when the
///   device has none.
#[derive(Clone, Copy, Debug)]
pub struct DeviceList;

impl ReportKindDef for DeviceList {
    fn kind(&self) -> ReportKind {
        ReportKind::DeviceList
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Lists
    }

    /// The weights are millimetres of the house table's 260.96 mm: each column holds the widest text of its kind (the
    /// header or a cell: "=P01+J-E-2416-UC1-plate", "Function text", "NEBU-G78W5-K-2-N-LE5",
    /// "Technical data", "Location (+)", "Main representation") at the house cap height, about 1.5 mm a character,
    /// with room to spare.
    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("tag", CellType::Ident, text!("column-tag")).weighted(52),
            ColumnDef::new("function_text", CellType::Text, text!("column-function-text")).weighted(50),
            ColumnDef::new("parts", CellType::Ident, text!("column-parts")).weighted(46),
            ColumnDef::new("tech_data", CellType::Text, text!("column-technical-data")).weighted(40),
            ColumnDef::new("location", CellType::Ident, text!("column-location-aspect")).weighted(31),
            ColumnDef::new("main_rep", CellType::CellRef, text!("column-main-representation")).weighted(42),
        ]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let columns = self.columns();
        let mut keyed: Vec<((NaturalKey, Id<Device>), Row)> = Vec::new();
        for id in q.devices().ids() {
            let Some(dev) = q.devices().get(id) else { continue };
            if !is_listed_device(dev) {
                continue;
            }
            let full = q
                .get::<DeviceTag>(id)
                .as_ref()
                .as_ref()
                .map(|t| t.full.clone())
                .unwrap_or_default();
            let mut cells = vec![Cell::Empty; columns.len()];
            put(&columns, &mut cells, "tag", Cell::ident(&full));
            if !dev.function_text.is_empty() {
                put(
                    &columns,
                    &mut cells,
                    "function_text",
                    Cell::Text(dev.function_text.clone()),
                );
            }
            let names = Names::new(q);
            let parts = match super::cable_overview::part_words(q, id, &|d, level| names.name(d, level)) {
                Some(words) => names.cell(words),
                None => parts_cell(q, id),
            };
            put(&columns, &mut cells, "parts", parts);
            put(
                &columns,
                &mut cells,
                "tech_data",
                ml_cell(tech_data_with_value(q, id)),
            );
            let location = q
                .get::<StructureOf>(id)
                .designation(|a| a.as_str() == "location")
                .to_string();
            put(&columns, &mut cells, "location", Cell::ident(&location));
            if let Some(cell) = main_rep_cell(q, id) {
                put(&columns, &mut cells, "main_rep", cell);
            }
            let mut r = Row::data(RowId::entity(id), cells);
            r.sources = vec![id.cast()];
            // The tag and the main representation link the main representation.
            r.links = ["tag", "main_rep"]
                .iter()
                .filter_map(|k| columns.iter().position(|c| c.key == *k))
                .map(|c| LinkRef::whole(c, LinkTarget::MainRep(id)))
                .collect();
            keyed.push(((natural_key(&full), id), r));
        }
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        let mut set = RowSet::new(columns);
        set.rows = keyed.into_iter().map(|(_, r)| r).collect();
        set
    }
}

/// The part numbers of the device's own part uses (`LineSource::Device` and `LineSource::GroupAccessory`),
/// each once, in line order.
fn parts_cell(q: &Q, device: Id<Device>) -> Cell {
    let mut numbers: Vec<String> = Vec::new();
    for line in q
        .get::<DevicePartLines>(device)
        .iter()
        .filter(|l| matches!(l.source, LineSource::Device | LineSource::GroupAccessory))
    {
        let Some(number) = line.part_number(q) else {
            continue;
        };
        let number = number.as_str();
        if !numbers.iter().any(|n| n == number) {
            numbers.push(number.to_owned());
        }
    }
    let numbers: Vec<&str> = numbers.iter().map(String::as_str).collect();
    super::parts::part_numbers_cell(&numbers)
}

/// The frame cell of the device's main representation (`101-B8`); `None` without one or without a cell.
fn main_rep_cell(q: &Q, device: Id<Device>) -> Option<Cell> {
    let rep = (*q.get::<MainRep>(device))?;
    let page = q.reps().get(rep)?.page;
    let cell = q.get::<RepAnchorCell>(rep).as_ref().clone()?;
    Some(Cell::CellRef(PageRef::Drawn(page), cell))
}
