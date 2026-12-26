// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `structure_overview`: the structure-identifier and device-tag overview (FR-REP-017; folio 910 of the
//! standard layout).

use ew_derive::{DevicePartLines, DeviceTag, Q, StructureOf, StructurePath, structure_order};
use ew_ids::Id;
use ew_mltext::{NaturalKey, natural_key};
use ew_schema::{Device, ReportBlock, ReportKind};

use super::conn::{is_listed_device, words_cell};
use crate::kind::ReportKindDef;
use crate::names::Names;
use crate::rowset::{Cell, CellType, ColumnDef, LinkRef, LinkTarget, Row, RowId, RowSet};

/// The structure-identifier and device-tag overview.
///
/// One row per structure node, in the one order of the structure (`ew_derive::structure_order`: functions before
/// locations, each tree depth first), then one per device that is not a terminal, by tag (terminals are listed by the
/// terminal reports).
#[derive(Clone, Copy, Debug)]
pub struct StructureOverview;

impl ReportKindDef for StructureOverview {
    fn kind(&self) -> ReportKind {
        ReportKind::StructureOverview
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Lists
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("designation", CellType::Ident, text!("column-designation")).weighted(28),
            ColumnDef::new("kind", CellType::Text, text!("column-kind")).weighted(9),
            ColumnDef::new("function_text", CellType::Text, text!("column-function-text")).weighted(30),
            ColumnDef::new("part", CellType::Ident, text!("column-part")).weighted(19),
            ColumnDef::new("location", CellType::Ident, text!("column-location-aspect")).weighted(14),
        ]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());

        // The nodes in the one order of the structure, as the Project structure panel lists them.
        for (id, _) in structure_order(q) {
            let designation = q.get::<StructurePath>(id).designation();
            let mut r = Row::data(
                RowId::entity(id),
                vec![
                    Cell::Ident(designation.clone()),
                    words_cell(&text!("cell-structure")),
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                ],
            );
            r.sources = vec![id.cast()];
            set.rows.push(r);
        }

        let mut devices: Vec<((NaturalKey, Id<Device>), Row)> = Vec::new();
        for id in q.devices().ids() {
            let Some(dev) = q.devices().get(id) else { continue };
            if !is_listed_device(dev) {
                continue;
            }
            let tag = q.get::<DeviceTag>(id);
            let full = tag.as_ref().as_ref().map(|t| t.full.clone()).unwrap_or_default();
            let function_text = if dev.function_text.is_empty() {
                Cell::Empty
            } else {
                Cell::Text(dev.function_text.clone())
            };
            let names = Names::new(q);
            let part = match super::cable_overview::part_words(q, id, &|d, level| names.name(d, level)) {
                Some(words) => names.cell(words),
                None => (q.get::<DevicePartLines>(id).iter())
                    .find(|l| l.is_own())
                    .and_then(|l| l.part_number(q))
                    .map_or(Cell::Empty, |n| super::parts::part_number_cell(&n)),
            };
            let location = q
                .get::<StructureOf>(id)
                .designation(|a| a.as_str() == "location")
                .to_string();
            let mut r = Row::data(
                RowId::entity(id),
                vec![
                    Cell::Ident(full.clone()),
                    words_cell(&text!("cell-device")),
                    function_text,
                    part,
                    if location.is_empty() {
                        Cell::Empty
                    } else {
                        Cell::Ident(location)
                    },
                ],
            );
            r.sources = vec![id.cast()];
            // The designation links the device's main representation (none is drawn without one).
            r.links = vec![LinkRef::whole(0, LinkTarget::MainRep(id))];
            devices.push(((natural_key(&full), id), r));
        }
        devices.sort_by(|a, b| a.0.cmp(&b.0));
        set.rows.extend(devices.into_iter().map(|(_, r)| r));
        set
    }
}
