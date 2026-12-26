// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `parts_summary` and `parts_list` (FR-REP-004 … FR-REP-006; folio 901 of the standard layout), and the part
//! cells the other part-based kinds share.

use std::collections::BTreeMap;

use ew_derive::{
    BomMode, BomRows, CountedFrom, DevicePartLines, PageRef, PartLine, Q, TubePartLines, manufacturer_copy,
    manufacturer_name,
};
use ew_ids::Id;
use ew_mltext::{MlText, NaturalKey};
use ew_schema::{Device, LibRef, OrderUnit, Page, Part, RepType, ReportBlock, ReportKind, Representation};
use ew_units::Dec3;

use super::conn::tag_key;
use crate::kind::{ParamDef, ParamKind, ParamValue, ReportKindDef, kind_params};
use crate::names::Names;
use crate::rowset::{
    Cell, CellType, ColumnDef, LinkRef, LinkTarget, MissingReason, QtyUnit, Row, RowId, RowKey, RowSet,
};

/// The block parameter that chooses the BOM mode.
const MODE: &str = "mode";

/// The summarised parts list (EPLAN `.f02`).
///
/// Component mode by default; assembly mode when the block's `params.mode` is `"assembly"` (read through
/// [`kind_params`]: another value gives component mode and one note). Both modes
/// print one "Part number" column (a configured product's order code prints there); assembly mode
/// appends the "Covers" column: the devices whose part lines a configured product replaces,
/// as a compressed tag list, empty on the component rows.
#[derive(Clone, Copy, Debug)]
pub struct PartsSummary;

impl ReportKindDef for PartsSummary {
    fn kind(&self) -> ReportKind {
        ReportKind::PartsSummary
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Lists
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("pos", CellType::Ident, text!("column-pos")).weighted(4),
            ColumnDef::new("qty", CellType::Qty, text!("column-qty")).weighted(4),
            ColumnDef::new("unit", CellType::Ident, text!("column-unit")).weighted(4),
            ColumnDef::new("manufacturer", CellType::Ident, text!("column-manufacturer")).weighted(15),
            ColumnDef::new("part_number", CellType::Ident, text!("column-part-number")).weighted(19),
            ColumnDef::new("description", CellType::Text, text!("column-description")).weighted(31),
            ColumnDef::new("tags", CellType::Range, text!("column-tags")).weighted(19),
            ColumnDef::new("folios", CellType::Folios, text!("column-folios")).weighted(8),
            ColumnDef::new("order_number", CellType::Ident, text!("column-order-number"))
                .weighted(15)
                .of_part("order_number"),
            ColumnDef::new("type", CellType::Ident, text!("column-type"))
                .weighted(15)
                .of_part("type_designation"),
            ColumnDef::new("gtin", CellType::Ident, text!("column-gtin"))
                .weighted(13)
                .of_part("gtin"),
            ColumnDef::new("counted", CellType::Text, text!("column-counted")).weighted(25),
        ]
    }

    /// The columns it prints of its own; Order number, Type, GTIN and Counted from are offered (doc 13 §3.7). Assembly
    /// mode's Covers prints where the mode adds it.
    fn printed(&self) -> Option<&'static [&'static str]> {
        Some(&[
            "pos",
            "qty",
            "unit",
            "manufacturer",
            "part_number",
            "description",
            "tags",
            "folios",
            "covers",
        ])
    }

    /// `mode`: `"component"` (the default) or `"assembly"`.
    fn params(&self) -> &'static [ParamDef] {
        &[ParamDef {
            key: MODE,
            kind: ParamKind::Choice(&["component", "assembly"]),
            default: ParamValue::Choice("component"),
        }]
    }

    fn head(&self, q: &Q, _: &ew_derive::Naming) -> Vec<ew_l10n::Text> {
        tube_allowance_note(q).into_iter().collect()
    }

    fn rows(&self, q: &Q, block: &ReportBlock) -> RowSet {
        let assembly = kind_params(block).choice(MODE) == "assembly";
        self.rows_in_mode(
            q,
            if assembly {
                BomMode::Assembly
            } else {
                BomMode::Component
            },
        )
    }
}

impl PartsSummary {
    /// The rows in the given BOM mode, in the default order (`BomRows`): the block's `params.mode` for a
    /// folio, the `--mode` of `ew export bom` for an export.
    pub fn rows_in_mode(&self, q: &Q, mode: BomMode) -> RowSet {
        let mode_name = match mode {
            BomMode::Component => "component",
            BomMode::Assembly => "assembly",
        };
        let mut columns = self.columns();
        if mode == BomMode::Assembly {
            columns.push(ColumnDef::new("covers", CellType::Range, text!("column-covers")).weighted(19));
        }
        let mut set = RowSet::new(columns);
        for row in q.get::<BomRows>(mode).iter() {
            let pos = if row.configured {
                format!("A{}", row.pos)
            } else {
                row.pos.to_string()
            };
            let id = RowId(vec![
                RowKey::Entity(row.key.part.as_uuid()),
                RowKey::Name(
                    row.key
                        .variant
                        .as_ref()
                        .map(|v| v.as_str().to_owned())
                        .unwrap_or_default(),
                ),
                RowKey::Name(mode_name.to_owned()),
            ]);
            // A configured row of a part that is also a component row of the same list keeps its own ID.
            let id = if row.configured {
                id.with(RowKey::Name("configured".to_owned()))
            } else {
                id
            };
            let part = q
                .parts()
                .get(row.key.part)
                .map(|c| c.item.with_variant(row.key.variant.as_ref().map(|v| v.as_str())));
            let [order_number, type_cell, gtin] = order_cells(part.as_deref());
            let mut cells = vec![
                Cell::Ident(pos),
                Cell::stale_if(summed_qty_cell(q, row.qty, row.length_missing), row.estimate),
                unit_cell(&row.unit),
                part_maker_cell(q, &row.manufacturer, &row.part_number),
                part_number_cell(&row.part_number),
                Cell::Text(row.description.clone()),
                Cell::Range(row.devices.clone()),
                Cell::Folios(row.pages.clone()),
                order_number,
                type_cell,
                gtin,
                counted_cell(q, &row.counted),
            ];
            if mode == BomMode::Assembly {
                cells.push(if row.covers.is_empty() {
                    Cell::Empty
                } else {
                    Cell::Range(row.covers.clone())
                });
            }
            let mut r = Row::data(id, cells);
            r.sources = row.devices.iter().map(|d| d.cast()).collect();
            if let Some(d) = row.devices.first() {
                r.links = vec![LinkRef::whole(6, LinkTarget::MainRep(*d))];
            }
            r.links.extend(folio_links(q, 7, &row.devices, &row.pages));
            r.links
                .push(LinkRef::whole(8, LinkTarget::PartField(row.key.part)));
            set.rows.push(r);
        }
        set
    }
}

/// The links of a BOM row's Folios cell in `column`: one per page of `pages`, to the
/// smallest-ID representation on that page of the first of `devices` (in their order) that has one there, not a
/// contact image, else to the page (a panel-layout page of a layout object). A cell with one page links whole; with
/// several, each page links its own item. The representations are read from the model's tables, never from the page
/// order (doc 09 §3.6). The page → representation map is built once per row, walking the devices in their order.
fn folio_links(q: &Q, column: usize, devices: &[Id<Device>], pages: &[PageRef]) -> Vec<LinkRef> {
    let rep_on = rep_by_page(q, devices);
    pages
        .iter()
        .enumerate()
        .filter_map(|(n, p)| {
            let target = match p {
                PageRef::Drawn(page) => rep_on
                    .get(page)
                    .map_or(LinkTarget::Page(*p), |r| LinkTarget::Rep(*r)),
                _ => LinkTarget::Page(*p),
            };
            if pages.len() == 1 {
                Some(LinkRef::whole(column, target))
            } else {
                LinkRef::item(column, n, target)
            }
        })
        .collect()
}

/// For each page, the smallest-ID representation on it of the first of `devices` (in their order) that has one there,
/// contact images excluded.
fn rep_by_page(q: &Q, devices: &[Id<Device>]) -> BTreeMap<Id<Page>, Id<Representation>> {
    let reps = q.reps();
    let idx = q.idx();
    let mut out: BTreeMap<Id<Page>, Id<Representation>> = BTreeMap::new();
    for d in devices {
        // This device's smallest representation per page; a page an earlier device holds keeps that device's.
        let mut own: BTreeMap<Id<Page>, Id<Representation>> = BTreeMap::new();
        for r in idx.functions_of_device(*d).flat_map(|f| idx.reps_of_function(f)) {
            let Some(x) = reps.get(r) else {
                continue;
            };
            if x.rep_type == RepType::ContactImage || out.contains_key(&x.page) {
                continue;
            }
            own.entry(x.page).and_modify(|m| *m = (*m).min(r)).or_insert(r);
        }
        out.extend(own);
    }
    out
}

/// The parts list, one row per device part line (EPLAN `.f01`), and after the devices one per tube, fitting or tee that
/// no device stands at, by the tube's name (doc 11 §8.4 rule 24).
#[derive(Clone, Copy, Debug)]
pub struct PartsList;

impl ReportKindDef for PartsList {
    fn kind(&self) -> ReportKind {
        ReportKind::PartsList
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Lists
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("device", CellType::Tag, text!("column-device")).weighted(18),
            ColumnDef::new("qty", CellType::Qty, text!("column-qty")).weighted(5),
            ColumnDef::new("unit", CellType::Ident, text!("column-unit")).weighted(5),
            ColumnDef::new("manufacturer", CellType::Ident, text!("column-manufacturer")).weighted(18),
            ColumnDef::new("part_number", CellType::Ident, text!("column-part-number")).weighted(22),
            ColumnDef::new("description", CellType::Text, text!("column-description")).weighted(32),
            ColumnDef::new("order_number", CellType::Ident, text!("column-order-number"))
                .weighted(15)
                .of_part("order_number"),
            ColumnDef::new("type", CellType::Ident, text!("column-type"))
                .weighted(15)
                .of_part("type_designation"),
            ColumnDef::new("gtin", CellType::Ident, text!("column-gtin"))
                .weighted(13)
                .of_part("gtin"),
        ]
    }

    /// The columns it prints of its own; Order number, Type and GTIN are offered (doc 13 §3.7).
    fn printed(&self) -> Option<&'static [&'static str]> {
        Some(&[
            "device",
            "qty",
            "unit",
            "manufacturer",
            "part_number",
            "description",
        ])
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let mut keyed: Vec<(LineKey, Row)> = Vec::new();
        for device in q.devices().ids() {
            let key = tag_key(q, device);
            let lines = q.get::<DevicePartLines>(device);
            for (i, line) in lines.iter().enumerate() {
                let id = line_id(RowId::entity(device), &lines, i);
                let Some(mut r) = part_row(q, id, Cell::Tag(device), line) else {
                    continue;
                };
                r.sources = vec![device.cast()];
                r.links.insert(0, LinkRef::whole(0, LinkTarget::MainRep(device)));
                keyed.push(((key.clone(), device, i), r));
            }
        }
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        let mut set = RowSet::new(self.columns());
        set.rows = keyed.into_iter().map(|(_, r)| r).collect();
        // In the order of the tubes, which is that of their names.
        let tubes = q.get::<TubePartLines>(());
        for of_one in tubes.chunk_by(|a, b| a.tube == b.tube) {
            let lines: Vec<PartLine> = (of_one.iter().map(|t| &t.line))
                .filter(|l| l.device.is_none())
                .cloned()
                .collect();
            for (i, line) in lines.iter().enumerate() {
                let id = line_id(RowId::entity(of_one[0].tube), &lines, i);
                if let Some(mut r) = part_row(q, id, Cell::Empty, line) {
                    r.sources = vec![of_one[0].tube.cast()];
                    set.rows.push(r);
                }
            }
        }
        set
    }
}

/// The parts list's row `id` of the part line `line`, `tag` in its first cell; `None` without its part copy.
fn part_row(q: &Q, id: RowId, tag: Cell, line: &PartLine) -> Option<Row> {
    let copy = q.parts().get(line.part)?;
    let part = copy.item.with_variant(line.variant.as_ref().map(|v| v.as_str()));
    let [order_number, type_cell, gtin] = order_cells(Some(&part));
    let mut r = Row::data(
        id,
        vec![
            tag,
            if line.length_missing {
                Cell::Missing(MissingReason::Length)
            } else {
                Cell::stale_if(qty_cell(line.qty), line.estimate)
            },
            unit_cell(&part.unit),
            part_maker_cell(q, &part.manufacturer, part.part_number.as_str()),
            part_number_cell(part.part_number.as_str()),
            Cell::Text(part.description.clone()),
            order_number,
            type_cell,
            gtin,
        ],
    );
    r.links = vec![LinkRef::whole(6, LinkTarget::PartField(line.part))];
    Some(r)
}

/// What the metres of a tube part hold beside its tubes' lengths, where the project cuts with an allowance: the tube
/// list prints the lengths, the parts summary what is cut.
fn tube_allowance_note(q: &Q) -> Option<ew_l10n::Text> {
    let allowance = ew_derive::cut_allowance(q);
    let counted = |t: &ew_derive::TubeRow| t.props.part.is_some() && t.cut_length.is_some();
    (allowance.0 > 0 && q.get::<ew_derive::TubeRows>(()).iter().any(counted)).then(|| {
        text!(
            "list-tube-allowance",
            ew_l10n::TextArg::Measured(ew_derive::mm_exact(i128::from(allowance.0)))
        )
    })
}

/// The ID of the row of part line `i` of `lines`, appended to `prefix`: the part, the variant when the line
/// has one, and the ordinal among the earlier lines with an equal `(part, variant, source)`. It does not
/// depend on the position of the line, so inserting a part use leaves the other rows' IDs unchanged.
pub(super) fn line_id(prefix: RowId, lines: &[PartLine], i: usize) -> RowId {
    let line = &lines[i];
    let ordinal = lines[..i]
        .iter()
        // The ordinal counts every earlier line of the same part and variant, whatever its source, so a part
        // that is both a part use and an accessory of one device gets two distinct ids (FR-REP-048).
        .filter(|l| l.part == line.part && l.variant == line.variant)
        .count();
    let mut id = prefix.with(RowKey::Entity(line.part.as_uuid()));
    if let Some(v) = &line.variant {
        id = id.with(RowKey::Name(v.as_str().to_owned()));
    }
    id.with(RowKey::Index(u32::try_from(ordinal).unwrap_or(u32::MAX)))
}

/// The sort key of a parts-list row: natural key of the full tag, device, line index.
type LineKey = (NaturalKey, Id<Device>, usize);

/// A quantity as a number: the order unit is the value of the Unit column next to it (the parts list prints
/// "28" and "pc", not "28 pc" twice).
pub(super) fn qty_cell(qty: Dec3) -> Cell {
    Cell::Qty(qty, QtyUnit::None)
}

/// The quantity of a parts-summary row of which `missing` lines count a piece whose length is not known: the
/// quantity; "length missing" where every line lacks it, as the cut list says it; else the quantity known and how many
/// pieces lack their length ("10 and 1 piece without a length").
fn summed_qty_cell(q: &Q, qty: Dec3, missing: u32) -> Cell {
    match missing {
        0 => qty_cell(qty),
        _ if qty == Dec3::ZERO => Cell::Missing(MissingReason::Length),
        n => super::conn::measured_cell(
            q,
            &crate::words::selecting(key!("cell-qty-and-missing"))
                .with("qty", qty.to_string())
                .with("count", ew_l10n::TextArg::Number(i64::from(n))),
        ),
    }
}

/// The cell of an order unit's symbol (`pc`, in Dutch `st.`; `m`; `set`).
pub(super) fn unit_cell(unit: &OrderUnit) -> Cell {
    match unit {
        OrderUnit::Piece => super::conn::words_cell(&text!("cell-piece")),
        OrderUnit::Metre => Cell::Ident("m".to_owned()),
        OrderUnit::Set => Cell::Ident("set".to_owned()),
        OrderUnit::Unknown(v) => Cell::Ident(v.as_str().unwrap_or("?").to_owned()),
    }
}

/// The manufacturer cell of a manufacturer reference: the name of the embedded manufacturer copy, else the `key` a
/// file written before the manufacturer copies keeps on the reference (`ew_derive::manufacturer_name`), else
/// "manufacturer missing", never the item ID. A copy with an empty name prints its empty name.
pub(super) fn manufacturer_cell(q: &Q, m: &LibRef) -> Cell {
    let name = manufacturer_name(q, m);
    if name.is_empty() && manufacturer_copy(q, m).is_none() {
        return Cell::Missing(MissingReason::Manufacturer);
    }
    Cell::Ident(name)
}

/// The manufacturer cell of a part numbered `part_number`: [`manufacturer_cell`], but empty, not "manufacturer
/// missing", for a placeholder (TBD) that names no manufacturer, whose type and maker are not known yet (doc 07 §3.3),
/// so that its row reads as a placeholder, not a gap.
pub(super) fn part_maker_cell(q: &Q, m: &LibRef, part_number: &str) -> Cell {
    match manufacturer_cell(q, m) {
        Cell::Missing(_) if part_number == ew_schema::PLACEHOLDER_PART_NUMBER => Cell::Empty,
        cell => cell,
    }
}

/// The part-number cell: `Tbd` when empty or a placeholder's ("TBD").
pub(super) fn part_number_cell(part_number: &str) -> Cell {
    if part_number.is_empty() || part_number == ew_schema::PLACEHOLDER_PART_NUMBER {
        Cell::Tbd
    } else {
        Cell::Ident(part_number.to_owned())
    }
}

/// [`part_number_cell`] where the number stands in a text with other words: the number, or the word the lists print for
/// one that is not known yet. A caller with no part at all says so itself.
pub(super) fn part_number_words(part_number: &str) -> MlText {
    match part_number_cell(part_number) {
        Cell::Tbd => crate::words::in_languages(&text!("cell-tbd")),
        _ => MlText::neutral(part_number),
    }
}

/// Several part numbers as one cell, joined by ", ", each as [`part_number_words`] writes it; empty for none.
pub(super) fn part_numbers_cell(numbers: &[&str]) -> Cell {
    let words: Vec<MlText> = numbers.iter().map(|n| part_number_words(n)).collect();
    let text = super::conn::joined(&words);
    match text.as_neutral() {
        Some(neutral) => Cell::ident(neutral),
        None => Cell::Text(text),
    }
}

/// A part's order number, type and GTIN cells (its variant's where it gives them); empty where it has none.
pub(super) fn order_cells(part: Option<&Part>) -> [Cell; 3] {
    let cell = |v: Option<&ew_mltext::Ident>| {
        v.map(|v| v.as_str())
            .filter(|v| !v.is_empty())
            .map_or(Cell::Empty, |v| Cell::Ident(v.to_owned()))
    };
    match part {
        Some(p) => [
            cell(p.order_number.as_ref()),
            cell(p.type_designation.as_ref()),
            cell(p.gtin.as_ref()),
        ],
        None => [Cell::Empty, Cell::Empty, Cell::Empty],
    }
}

/// A count as the list texts select on it.
pub(super) fn count_arg(n: usize) -> ew_l10n::TextArg {
    ew_l10n::TextArg::Number(i64::try_from(n).unwrap_or(i64::MAX))
}

/// The phrase of one way a row's quantity is counted (doc 13 §3.7's table).
fn counted_phrase(q: &Q, fact: &CountedFrom, names: &Names) -> ew_l10n::Text {
    use crate::words::selecting;
    use ew_schema::AccessoryPer;
    let parts = q.parts();
    let numbers = |ids: &[Id<Part>]| {
        let names: Vec<ew_l10n::TextArg> = ids
            .iter()
            .filter_map(|p| parts.get(*p))
            .map(|c| ew_l10n::TextArg::Ml(part_number_words(c.item.part_number.as_str())))
            .collect();
        ew_l10n::Text::bare(ew_l10n::List::new(
            names,
            text!("cell-list-comma"),
            text!("cell-list-and"),
        ))
    };
    match fact {
        CountedFrom::Tags { tags, each: None } => {
            selecting(key!("cell-counted-tags")).with("count", count_arg(*tags))
        }
        CountedFrom::Tags {
            tags,
            each: Some(each),
        } => selecting(key!("cell-counted-tags-each"))
            .with("count", count_arg(*tags))
            .with("each", each.to_string()),
        CountedFrom::Brought {
            with,
            per,
            units,
            devices,
        } => {
            let by_metre = with
                .first()
                .and_then(|p| parts.get(*p))
                .is_some_and(|c| c.item.unit == OrderUnit::Metre);
            let phrase = match per {
                AccessoryPer::Strip => {
                    selecting(key!("cell-counted-per-strip")).with("count", count_arg(*devices))
                }
                AccessoryPer::RailGroup => {
                    let brackets = usize::try_from(units.0 / 1000).unwrap_or(0);
                    let groups = brackets.saturating_sub(*devices);
                    return if with.is_empty() {
                        selecting(key!("cell-counted-rail-group"))
                    } else {
                        selecting(key!("cell-counted-per-rail-group")).with("parts", numbers(with))
                    }
                    .with("strips", count_arg(*devices))
                    .with("groups", count_arg(groups));
                }
                _ if by_metre => selecting(key!("cell-counted-per-metre")).with("units", units.to_string()),
                _ => selecting(key!("cell-counted-per-piece")).with("units", units.to_string()),
            };
            phrase.with("parts", numbers(with))
        }
        CountedFrom::Chosen { strips, units } => {
            let brackets = usize::try_from(units.0 / 1000).unwrap_or(0);
            let tags: Vec<ew_l10n::TextArg> = (strips.iter())
                .map(|s| ew_l10n::TextArg::Plain(names.device(*s)))
                .collect();
            selecting(key!("cell-counted-chosen-rail-group"))
                .with(
                    "chosen",
                    ew_l10n::Text::bare(ew_l10n::List::new(
                        tags,
                        text!("cell-list-comma"),
                        text!("cell-list-and"),
                    )),
                )
                .with("strips", count_arg(strips.len()))
                .with("groups", count_arg(brackets.saturating_sub(strips.len())))
        }
        CountedFrom::Carriers { rails: true, n } => {
            selecting(key!("cell-counted-rails")).with("count", count_arg(*n))
        }
        CountedFrom::Carriers { rails: false, n } => {
            selecting(key!("cell-counted-ducts")).with("count", count_arg(*n))
        }
        CountedFrom::CableLength { cables } => {
            let tags: Vec<ew_l10n::TextArg> = cables
                .iter()
                .map(|c| ew_l10n::TextArg::Plain(names.device(*c)))
                .collect();
            selecting(key!("cell-counted-cable")).with(
                "cables",
                ew_l10n::Text::bare(ew_l10n::List::new(
                    tags,
                    text!("cell-list-comma"),
                    text!("cell-list-and"),
                )),
            )
        }
        CountedFrom::Tubes { n } => selecting(key!("cell-counted-tubes"))
            .with("count", count_arg(*n))
            .with(
                "mm",
                // The text's `[0]` matches the number, not the text "0".
                match ew_derive::cut_allowance(q).0 {
                    0 => ew_l10n::TextArg::Number(0),
                    nm => ew_l10n::TextArg::Plain(ew_derive::mm_exact(i128::from(nm))),
                },
            ),
        CountedFrom::TubeEnds { n } => selecting(key!("cell-counted-tube-ends")).with("count", count_arg(*n)),
        CountedFrom::Tees { n } => selecting(key!("cell-counted-tees")).with("count", count_arg(*n)),
        CountedFrom::Glands { cables, spaces } => match spaces.as_slice() {
            [one] => selecting(key!("cell-counted-glands-of"))
                .with("count", count_arg(*cables))
                .with("cabinet", ew_derive::layout::cabinet_name(q, *one)),
            _ => selecting(key!("cell-counted-glands")).with("count", count_arg(*cables)),
        },
        CountedFrom::Bridges { n, strips } => match strips.as_slice() {
            [one] => selecting(key!("cell-counted-bridges-of"))
                .with("count", count_arg(*n))
                .with("strip", names.device(*one)),
            _ => selecting(key!("cell-counted-bridges")).with("count", count_arg(*n)),
        },
        CountedFrom::Plugs { n, cables } => match cables.as_slice() {
            [one] => selecting(key!("cell-counted-plugs-of"))
                .with("count", count_arg(*n))
                .with("cable", names.device(*one)),
            _ => selecting(key!("cell-counted-plugs")).with("count", count_arg(*n)),
        },
    }
}

/// The cell of what a row's quantity is counted from (doc 13 §3.7 "Counted from"): each way's phrase, joined.
pub(super) fn counted_cell(q: &Q, facts: &[CountedFrom]) -> Cell {
    if facts.is_empty() {
        return Cell::Empty;
    }
    let names = Names::new(q);
    let phrases: Vec<ew_l10n::TextArg> = (facts.iter())
        .map(|f| counted_phrase(q, f, &names).into())
        .collect();
    names.cell(crate::words::in_languages_measured(
        q,
        &ew_l10n::Text::bare(ew_l10n::List::new(
            phrases,
            text!("cell-counted-join"),
            text!("cell-counted-join"),
        )),
    ))
}

/// The manufacturer, part-number and description cells of a part.
pub(super) fn part_cells(q: &Q, part: &Part) -> [Cell; 3] {
    [
        part_maker_cell(q, &part.manufacturer, part.part_number.as_str()),
        part_number_cell(part.part_number.as_str()),
        Cell::Text(part.description.clone()),
    ]
}

#[cfg(test)]
mod tests {
    use ew_derive::LineSource;
    use ew_ids::Uuid;

    use super::*;

    fn line(part: u128, source: LineSource) -> PartLine {
        PartLine {
            device: Some(Id::from_uuid(Uuid::from_u128(0x10))),
            part: Id::from_uuid(Uuid::from_u128(part)),
            variant: None,
            qty: Dec3::from_int(1).expect("1 is a Dec3"),
            source,
            configured: false,
            length_missing: false,
            estimate: false,
            counted: ew_derive::Counted::PerDevice,
        }
    }

    /// FR-REP-048: a part that is both a part use and a strip accessory of one device gives two distinct ids.
    #[test]
    fn a_part_use_and_an_accessory_of_the_same_part_have_distinct_ids() {
        let lines = [
            line(0x601, LineSource::Device),
            line(0x601, LineSource::StripAccessory),
        ];
        let prefix = RowId::entity(lines[0].device.expect("its device"));
        let a = line_id(prefix.clone(), &lines, 0);
        let b = line_id(prefix, &lines, 1);
        assert_ne!(a, b);
        assert_ne!(a.to_string(), b.to_string());
    }

    /// A manufacturer reference with no embedded copy and no `key` prints "manufacturer missing", never the
    /// item ID; with a `key` it prints the key. Ruling 2 of the FT42 brief: "(a). FT42 edits that one line" of
    /// `enclosure_legend`, so every caller of `manufacturer_cell` (the summary, the list, `part_cells` and the
    /// enclosure legend) shows the missing cell.
    #[test]
    fn a_missing_manufacturer_prints_the_missing_cell_not_its_id() {
        use ew_schema::{Project, Record};

        use crate::render::{RenderOptions, render};

        let project: Project = serde_json::from_value(serde_json::json!({
            "id": Uuid::from_u128(1).hyphenated().to_string(),
            "derivation_profile": "2027.1",
        }))
        .unwrap();
        let m = ew_model::Model::from_records(project, Vec::<Record>::new(), []).unwrap();
        let q = Q::new(&m);
        let item = Uuid::from_u128(0x7001);
        let reference = |key: Option<&str>| -> LibRef {
            let mut v = serde_json::json!({
                "library": Uuid::from_u128(0x7000).hyphenated().to_string(),
                "item": item.hyphenated().to_string(),
                "version_req": "^1",
            });
            if let Some(key) = key {
                v["key"] = key.into();
            }
            serde_json::from_value(v).unwrap()
        };

        let missing = manufacturer_cell(&q, &reference(None));
        assert_eq!(missing, Cell::Missing(MissingReason::Manufacturer));
        let text = render(&q, &missing, &RenderOptions::default());
        assert_eq!(text, "manufacturer missing");
        assert!(!text.contains(&item.to_string()));

        assert_eq!(
            manufacturer_cell(&q, &reference(Some("ACME"))),
            Cell::Ident("ACME".to_owned())
        );
    }
}
