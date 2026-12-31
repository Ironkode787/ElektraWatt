// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `enclosure_legend`: the layout legend of a mounting surface (FR-LAY-012; doc 12 §5.4, doc 09 §2.2).

use ew_derive::layout::{LegendItem, carrier_labels, layout_legend, page_surface, surface_has_not_fitted};
use ew_derive::{DrawnPageOrder, PageRef, Q};
use ew_ids::Id;
use ew_schema::{AnyId, MountingSurface, OrderUnit, ReportBlock, ReportKind};

use super::conn::text_cell;
use super::cut_list::head_rows;
use super::parts::{manufacturer_cell, part_number_cell, qty_cell, unit_cell};
use crate::kind::{EmbeddedLayout, ReportKindDef};
use crate::rowset::{
    Cell, CellType, ColumnDef, LinkRef, LinkTarget, MissingReason, QtyUnit, Row, RowId, RowKey, RowKind,
    RowSet,
};

/// The enclosure legend: the rows of `ew_derive::layout::layout_legend` for the surface of the block's embedded page,
/// or of the layout page a legend list names (`layout_page`; the surface its `surface_view` shows): the enclosure, the
/// plate, one row per carrier (rails, then ducts, its name "Rail 1" as the page and the other lists print it in the
/// designation's column, the length in metres as the quantity), then
/// the placements by designation, then one row per end-bracket part (the designation empty, the number of derived
/// brackets as the quantity; row ID `entity(surface)` then the part copy and its variant, source the part copy);
/// positions 1 … n. A placement's row links its tag to the placement ([`LinkTarget::Placement`]): to the device on the
/// layout, and back from the device to the row by Follow reference (doc 12 §5.4).
///
/// A block on a page without a surface view has no rows. A block that names no page (the whole-project rows, `ew export
/// report --kind enclosure_legend`) lists the legend of every plate a layout page shows, in page order, each after a
/// heading row "Layout 902" that names the plate's first layout page.
///
/// Printed: the title "LEGEND", two flow columns, each with a header
/// row, the position, DT, quantity and part number at weights 10 : 22 : 16 : 35. A quantity prints with its unit unless
/// it counts pieces ("0.47 m", "1"); the manufacturer, description and unit stay in the rows and the CSV.
#[derive(Clone, Copy, Debug)]
pub struct EnclosureLegend;

impl ReportKindDef for EnclosureLegend {
    fn kind(&self) -> ReportKind {
        ReportKind::EnclosureLegend
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Lists
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("pos", CellType::Ident, text!("column-pos")).weighted(4),
            ColumnDef::new("tag", CellType::Tag, text!("column-dt")).weighted(14),
            ColumnDef::new("manufacturer", CellType::Ident, text!("column-manufacturer")).weighted(15),
            ColumnDef::new("part_number", CellType::Ident, text!("column-part-number")).weighted(17),
            ColumnDef::new("description", CellType::Text, text!("column-description")).weighted(30),
            ColumnDef::new("qty", CellType::Qty, text!("column-qty")).weighted(6),
            ColumnDef::new("unit", CellType::Ident, text!("column-unit")).weighted(4),
        ]
    }

    fn embedded_layout(&self) -> EmbeddedLayout {
        let printed = [("pos", 10), ("tag", 22), ("qty", 16), ("part_number", 35)];
        EmbeddedLayout {
            columns: printed.map(|(k, w)| (k.to_owned(), w)).to_vec(),
            title: crate::words::in_languages(&text!("title-legend")),
            headers: true,
            flow_columns: 2,
        }
    }

    fn rows(&self, q: &Q, block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());
        let page = block.embedded.as_ref().map(|e| e.page).or(block.layout_page);
        if let Some(page) = page {
            if let Some(surface) = page_surface(q, page) {
                if surface_has_not_fitted(q, surface) {
                    set.rows.extend(head_rows(
                        q,
                        set.columns.len(),
                        &[text!("read-legend-not-fitted")],
                    ));
                }
                legend_rows(q, surface, &mut set);
            }
            return set;
        }
        // The whole project (`ew export report --kind enclosure_legend`): every plate a layout page shows,
        // once, in page order, each after a heading that names its first layout page.
        let order = q.get::<DrawnPageOrder>(());
        let mut surfaces = Vec::new();
        for entry in &order.entries {
            let PageRef::Drawn(page) = entry.page else {
                continue;
            };
            let Some(surface) = page_surface(q, page) else {
                continue;
            };
            if surfaces.iter().any(|(_, _, s)| *s == surface) {
                continue;
            }
            surfaces.push((page, entry.folio.clone(), surface));
        }
        if surfaces.iter().any(|(_, _, s)| surface_has_not_fitted(q, *s)) {
            set.rows.extend(head_rows(
                q,
                set.columns.len(),
                &[text!("read-legend-not-fitted")],
            ));
        }
        for (page, folio, surface) in surfaces {
            let mut heading = vec![Cell::Empty; set.columns.len()];
            if let Some(pos) = set.column("pos") {
                // The same English words in every language: no Dutch is written for them.
                heading[pos] = text_cell(format!("Layout {folio}"));
            }
            set.rows.push(Row {
                id: RowId(vec![
                    RowKey::Name("layout".to_owned()),
                    RowKey::Entity(page.as_uuid()),
                ]),
                kind: RowKind::Heading,
                cells: heading,
                links: Vec::new(),
                sources: vec![page.cast()],
            });
            legend_rows(q, surface, &mut set);
        }
        set
    }
}

/// The rows of the legend of `surface`, pushed onto `set` (see [`EnclosureLegend`]).
fn legend_rows(q: &Q, surface: Id<MountingSurface>, set: &mut RowSet) {
    let tag = set.column("tag");
    let names: std::collections::BTreeMap<_, _> = carrier_labels(q, surface).into_iter().collect();
    for row in layout_legend(q, surface) {
        let (id, source): (RowId, AnyId) = match row.item {
            LegendItem::Enclosure(e) => (RowId::entity(e), e.cast()),
            LegendItem::Surface(s) => (RowId::entity(s), s.cast()),
            LegendItem::Carrier(c) => (RowId::entity(c), c.cast()),
            LegendItem::Placement(p) => (RowId::entity(p), p.cast()),
            LegendItem::AddedPart(d, idx) => (
                RowId::entity(d)
                    .with(RowKey::Name("added".to_owned()))
                    .with(RowKey::Index(idx)),
                d.cast(),
            ),
            LegendItem::Gland(f) => (RowId::entity(f), f.cast()),
            LegendItem::Accessory(ref part) => {
                let mut id = RowId::entity(surface).with(RowKey::Entity(part.copy.as_uuid()));
                if let Some(v) = &part.variant {
                    id = id.with(RowKey::Name(v.as_str().to_owned()));
                }
                (id, part.copy.cast())
            }
        };
        let carrier = matches!(row.item, LegendItem::Carrier(_));
        let name = match row.item {
            LegendItem::Carrier(c) => names.get(&c).map_or(Cell::Empty, |l| {
                super::conn::words_cell(&ew_derive::text::carrier_label(*l))
            }),
            _ => row.device.map_or(Cell::Empty, Cell::Tag),
        };
        let copy = row.part.as_ref().and_then(|p| ew_derive::printed_part(q, p));
        let (manufacturer, part_number, description, unit) = match copy {
            Some(copy) => (
                manufacturer_cell(q, &copy.item.manufacturer),
                part_number_cell(copy.item.part_number.as_str()),
                Cell::Text(copy.item.description.clone()),
                copy.item.unit.clone(),
            ),
            None => strip_summary(q, row.device).unwrap_or((
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
                OrderUnit::Piece,
            )),
        };
        // A carrier's quantity is its length, so its unit is the metre whatever the part's order unit.
        let unit = if carrier { OrderUnit::Metre } else { unit };
        // The printed legend has no Unit column: a quantity that is not a count of pieces carries its unit
        // ("0.47 m"); the CSV and XLSX write it as a number beside the Unit column (`table`).
        let qty = match row.qty {
            Some(qty) if !matches!(unit, OrderUnit::Piece) => Cell::Qty(qty, QtyUnit::Order(unit.clone())),
            Some(qty) => qty_cell(qty),
            None => Cell::Missing(MissingReason::Length),
        };
        let mut r = Row::data(
            id,
            vec![
                Cell::Ident(row.pos.to_string()),
                name,
                manufacturer,
                part_number,
                description,
                qty,
                unit_cell(&unit),
            ],
        );
        r.sources = std::iter::once(source)
            .chain(row.device.map(|d| d.cast()).filter(|id| *id != source))
            .collect();
        if let Some(tag) = tag {
            match &row.item {
                LegendItem::Placement(p) => r.links.push(LinkRef::whole(tag, LinkTarget::Placement(*p))),
                LegendItem::AddedPart(..) => {
                    if let Some(d) = row.device {
                        r.links.push(LinkRef::whole(tag, LinkTarget::MainRep(d)));
                    }
                }
                _ => {}
            }
        }
        set.rows.push(r);
    }
}

/// Summary cells for a placed terminal strip (which holds no single part of its own): of its terminals that are fitted
/// the distinct part numbers and a localized strip summary (`"Terminal strip, N terminals"` / `"Klemmenstrook, N klemmen"`).
fn strip_summary(q: &Q, device: Option<Id<ew_schema::Device>>) -> Option<(Cell, Cell, Cell, OrderUnit)> {
    let dev_id = device?;
    let devices = q.devices();
    devices.get(dev_id)?.aspects.strip.as_ref()?;
    let mut terminals: Vec<(u32, Id<ew_schema::Device>, &ew_schema::Device)> = q
        .idx()
        .terminals_of_strip(dev_id)
        .filter(|t| ew_derive::is_fitted(q, *t))
        .filter_map(|t| {
            let d = devices.get(t)?;
            Some((d.aspects.terminal.as_ref()?.seq, t, d.as_ref()))
        })
        .collect();
    terminals.sort_by_key(|(seq, id, _)| (*seq, *id));
    let mut part_numbers: Vec<String> = Vec::new();
    for (_, _, t) in &terminals {
        if let Some(part) = ew_derive::layout::owner_part(q, t.id)
            && let Some(copy) = ew_derive::printed_part(q, &part)
        {
            let num = copy.item.part_number.as_str();
            if !num.is_empty() && !part_numbers.iter().any(|p| p == num) {
                part_numbers.push(num.to_owned());
            }
        }
    }
    let part_number = if part_numbers.is_empty() {
        super::conn::words_cell(&text!("cell-terminal-strip"))
    } else {
        let numbers: Vec<&str> = part_numbers.iter().map(String::as_str).collect();
        super::parts::part_numbers_cell(&numbers)
    };
    let count = i64::try_from(terminals.len()).unwrap_or(i64::MAX);
    let description = super::conn::words_cell(
        &crate::words::selecting(key!("cell-strip-summary"))
            .with("terminals", ew_l10n::TextArg::Number(count)),
    );
    Some((Cell::Empty, part_number, description, OrderUnit::Piece))
}
