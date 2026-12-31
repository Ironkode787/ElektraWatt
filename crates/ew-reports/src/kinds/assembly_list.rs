// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `assembly_list`: where every device goes and per strip the order the fitter mounts it in (doc 13 §6.1,
//! FR-MFG-016), from `ew_derive::layout::rail_assembly`, `surface_items` and `ew_derive::assembly_rows`.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::layout::{
    CarrierLabel, CarrierLabelKind, DuctAssembly, RailAssembly, RailStart, StripItemKind, Unplaced,
    cabinet_name, carrier_labels, duct_assembly, face_of, on_parents, plate_in_enclosure, rail_assembly,
    surface_datum, surface_glands, surface_items,
};
use ew_derive::{
    AssemblyItem, AssemblyItemKind, BracketFrom, DerivedAccessory, LabelRows, LabelSet, Q, StripAssembly,
    assembly_rows, mm_tenth_short, strip_bracket,
};
use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_mltext::MlText;
use ew_schema::{
    AccessoryKind, Device, DeviceState, LayoutSpace, MountingSurface, Part, PartRef, Placement, ReportBlock,
    ReportKind, TechVal,
};
use ew_units::Dec3;

use super::conn::{
    Bridge, Wires, bridge_span_from_to, bridges, joined, measured_cell, put, terminal_designation,
    terminal_wired, wires_by_cp, words_cell,
};
use super::hole_table::surfaces_in_page_order;
use super::parts::{part_number_cell, part_number_words};
use super::terminal_diagram::strips_of;
use super::terminal_overview::first_segment_position;
use crate::kind::ReportKindDef;
use crate::names::Names;
use crate::rowset::{Cell, CellType, ColumnDef, MissingReason, QtyUnit, Row, RowId, RowKey, RowKind, RowSet};
use crate::words::selecting;

/// The assembly list: for each surface a layout page shows, in the order of its first such page, each rail of it in
/// its legend's order as a block of its own (a heading that says where the rail lies and which end its positions start
/// from, its part, then everything on it from that end with the gaps between, a strip as one row) followed by the
/// blocks of the strips on it; then the surface's devices placed without a rail, with their centres and holes. Then
/// the strips on no rail, and per cabinet the devices not placed, each as a lack. A strip's block: a heading row that
/// says where the strip goes and how long it is, a row per item in mounting order, and its bridges under a heading of
/// their own. A block that chooses its strips lists those and the rails they stand on. Row IDs start with the thing:
/// a rail's heading `(rail, "heading")`, its part `(rail, "rail")`, an item `(rail, n)`, a gap `(rail, "gap n")`; a
/// surface's `(surface, "devices")` and `(surface, n)`; a cabinet's `(space, "unplaced")` and `(space, n)`; a strip's
/// heading `(strip, "heading")`, an item `(strip, n)`, the bridges' heading `(strip, "bridges")` and a bridge `(strip,
/// "bridge", group)`.
#[derive(Clone, Copy, Debug)]
pub struct AssemblyList;

impl ReportKindDef for AssemblyList {
    fn kind(&self) -> ReportKind {
        ReportKind::AssemblyList
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Workshop
    }

    fn workshop(&self) -> bool {
        true
    }

    fn head(&self, q: &Q, _: &ew_derive::Naming) -> Vec<Text> {
        let has_carriers = surfaces_in_page_order(q).into_iter().any(|(surface, _)| {
            carrier_labels(q, surface)
                .iter()
                .any(|(_, l)| matches!(l.kind, CarrierLabelKind::Rail | CarrierLabelKind::Duct))
        });
        if has_carriers {
            vec![text!("read-assembly-mounting-order")]
        } else {
            Vec::new()
        }
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("pos", CellType::Number, text!("column-pos")).weighted(3),
            ColumnDef::new("item", CellType::Text, text!("column-item")).weighted(9),
            ColumnDef::new("device", CellType::Tag, text!("column-device")).weighted(8),
            ColumnDef::new("terminal", CellType::Ident, text!("column-terminal")).weighted(5),
            ColumnDef::new("part_number", CellType::Ident, text!("column-part-number")).weighted(12),
            ColumnDef::new("description", CellType::Text, text!("column-description")).weighted(34),
            ColumnDef::new("colour", CellType::Ident, text!("column-colour")).weighted(5),
            ColumnDef::new("width", CellType::Qty, text!("column-width-mm")).weighted(10),
            ColumnDef::new("position", CellType::Text, text!("column-position-mm")).weighted(10),
            ColumnDef::new("marker", CellType::Ident, text!("column-marker")).weighted(5),
            ColumnDef::new("note", CellType::Text, text!("column-note")).weighted(17),
        ]
    }

    fn rows(&self, q: &Q, block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());
        let mut strips = strips_of(q, block);
        // `strips_of` orders by tag; the stable sort keeps that order among the strips of one page.
        strips.sort_by_cached_key(|s| first_segment_position(q, *s));
        let strips: Vec<StripAssembly> = strips.into_iter().filter_map(|s| assembly_rows(q, s)).collect();
        // A block that chooses its strips lists those and the rails they stand on; every other block every rail,
        // every device placed without one and every device not placed.
        let chosen = !block.manual.include.is_empty();
        let ctx = StripContext::of(q);
        let mut listed: BTreeSet<Id<Device>> = BTreeSet::new();
        for (surface, folio) in surfaces_in_page_order(q) {
            if !chosen {
                plate_block(q, &mut set, surface, &folio);
            }
            let labels = carrier_labels(q, surface);
            for (rail, label) in &labels {
                let rail = *rail;
                if label.kind != CarrierLabelKind::Rail {
                    continue;
                }
                let Some(r) = rail_assembly(q, rail) else {
                    continue;
                };
                let mut on: Vec<&StripAssembly> = strips
                    .iter()
                    .filter(|a| a.on.as_ref().is_some_and(|o| o.rail == rail))
                    .collect();
                on.sort_by_key(|a| a.on.as_ref().map(|o| o.from));
                if chosen && on.is_empty() {
                    continue;
                }
                rail_block(q, &mut set, &r, &folio);
                for a in on {
                    listed.insert(a.strip);
                    strip_block(q, &mut set, a, &ctx);
                }
            }
            if !chosen {
                for (duct, label) in &labels {
                    if label.kind == CarrierLabelKind::Duct
                        && let Some(d) = duct_assembly(q, *duct)
                    {
                        duct_block(q, &mut set, &d, &folio);
                    }
                }
                surface_block(q, &mut set, surface, &folio);
            }
        }
        for a in strips.iter().filter(|a| !listed.contains(&a.strip)) {
            strip_block(q, &mut set, a, &ctx);
        }
        if !chosen {
            on_parent_blocks(q, &mut set);
            unplaced_blocks(q, &mut set);
        }
        set
    }
}

/// What every strip's block reads: the terminal markers, the wires by CP, the bridges.
struct StripContext {
    markers: BTreeMap<Id<Device>, String>,
    wires: Wires,
    bridges: Vec<Bridge>,
}

impl StripContext {
    fn of(q: &Q) -> StripContext {
        StripContext {
            markers: terminal_markers(q),
            wires: Wires::of(q),
            bridges: bridges(q),
        }
    }
}

/// A strip's block (doc 13 §6.1): its heading, a row per item in mounting order, its bridges under a heading of their
/// own.
fn strip_block(q: &Q, set: &mut RowSet, a: &StripAssembly, ctx: &StripContext) {
    let strip = a.strip;
    let by_cp = wires_by_cp(&ctx.wires);
    set.rows.push(heading(
        &set.columns,
        RowId::entity(strip).with(RowKey::Name("heading".to_owned())),
        Names::measured(q, |name| heading_words(q, a, name)),
    ));
    let dev = q.devices().get(strip).cloned();
    for (n, item) in a.items.iter().enumerate() {
        let note = match &item.kind {
            AssemblyItemKind::Item(StripItemKind::Terminal(t)) => match ew_derive::counted_state(q, *t) {
                DeviceState::NotFitted => Some(text!("cell-not-fitted")),
                DeviceState::Spare if terminal_wired(q, *t, &by_cp) => Some(text!("cell-spare-fed")),
                DeviceState::Spare => Some(text!("cell-spare")),
                _ => None,
            },
            AssemblyItemKind::Item(StripItemKind::Accessory(acc)) => with_words(q, &acc.with),
            AssemblyItemKind::Item(StripItemKind::Own(_)) => Some(text!("cell-added")),
            AssemblyItemKind::EndBracket { .. } => {
                dev.as_ref()
                    .and_then(|d| strip_bracket(q, d))
                    .and_then(|b| match (b.from, b.declared) {
                        (BracketFrom::PartUse(_), _) | (_, None) => None,
                        (_, Some(d)) => with_words(q, &[d.with]),
                    })
            }
        };
        let id = RowId::entity(strip).with(RowKey::Index(u32::try_from(n).unwrap_or(u32::MAX)));
        set.rows.push(item_row(
            q,
            &set.columns,
            id.clone(),
            n,
            item,
            dev.as_deref(),
            &ctx.markers,
            note,
        ));
        if let AssemblyItemKind::Item(StripItemKind::Terminal(t)) = &item.kind {
            brings_rows(q, set, &id, t.cast(), &device_brings(q, *t, item.part.as_ref()));
            added_part_rows(q, set, &id, *t, None);
        }
    }
    added_part_rows(q, set, &RowId::entity(strip), strip, None);
    let own: Vec<&Bridge> = ctx.bridges.iter().filter(|b| b.strip == strip).collect();
    if own.is_empty() {
        return;
    }
    set.rows.push(heading(
        &set.columns,
        RowId::entity(strip).with(RowKey::Name("bridges".to_owned())),
        Names::words(q, |name| text!("cell-bridges-of", name(strip, None))),
    ));
    for b in own {
        set.rows.push(bridge_row(q, &set.columns, b));
    }
}

/// From–to in millimetres as a row prints it: "25–70".
fn from_to(q: &Q, from: i128, to: i128) -> Cell {
    measured_cell(
        q,
        &Text::bare(TextArg::Plain(format!(
            "{}\u{2013}{}",
            mm_tenth_short(from),
            mm_tenth_short(to)
        ))),
    )
}

/// A length in millimetres to the tenth as the Width cell prints it.
fn width_cell(nm: i128) -> Cell {
    let tenths = ew_units::arith::div_round_ties_away(nm, 100_000);
    Cell::Qty(
        Dec3(i64::try_from(tenths.saturating_mul(100)).unwrap_or(i64::MAX)),
        QtyUnit::None,
    )
}

/// The part number and description of `part`, or the lack of a part.
fn part_cells(q: &Q, columns: &[ColumnDef], cells: &mut [Cell], part: Option<&PartRef>) {
    match part.and_then(|p| ew_derive::printed_part(q, p)) {
        Some(copy) => {
            put(
                columns,
                cells,
                "part_number",
                part_number_cell(copy.item.part_number.as_str()),
            );
            put(
                columns,
                cells,
                "description",
                Cell::Text(copy.item.description.clone()),
            );
        }
        None => put(columns, cells, "part_number", Cell::Missing(MissingReason::Part)),
    }
}

/// A data row of `cells` whose source is `source`.
fn sourced(id: RowId, cells: Vec<Cell>, source: ew_schema::AnyId) -> Row {
    let mut row = Row::data(id, cells);
    row.sources = vec![source];
    row
}

/// A rail's block (doc 13 §6.1): its heading (where it lies, its cut length, the end its positions start from), its
/// part, then everything on it from its start with the gaps between, a strip as one row that names its own block.
fn rail_block(q: &Q, set: &mut RowSet, r: &RailAssembly, folio: &str) {
    let corner = q
        .table::<MountingSurface>()
        .get(r.surface)
        .map(|s| surface_datum(q, s))
        .unwrap_or_default();
    let across = matches!(r.start, RailStart::Left | RailStart::Right);
    let words = selecting(key!("cell-rail-heading"))
        .with(
            "rail",
            TextArg::Text(ew_derive::text::carrier_label(CarrierLabel {
                kind: CarrierLabelKind::Rail,
                n: r.number,
            })),
        )
        .with(
            "surface",
            TextArg::Text(ew_derive::text::surface_heading(q, r.surface)),
        )
        .with("folio", folio.to_owned())
        .with(
            "cut",
            r.cut.map_or_else(|| "none".to_owned(), ew_derive::mm_exact),
        )
        .with("axis", if across { "Y" } else { "X" })
        .with("across", mm_tenth_short(r.across))
        .with("along", if across { "X" } else { "Y" })
        .with("lo", mm_tenth_short(r.ends.0))
        .with("hi", mm_tenth_short(r.ends.1))
        .with(
            "corner",
            TextArg::Text(ew_derive::text::corner_in_sentence(&corner)),
        )
        .with("start", TextArg::Text(ew_derive::text::rail_start(r.start)));
    let id = |key: RowKey| RowId::entity(r.rail).with(key);
    set.rows.push(heading(
        &set.columns,
        id(RowKey::Name("heading".to_owned())),
        measured_cell(q, &words),
    ));
    let columns = set.columns.clone();
    let mut cells = vec![Cell::Empty; columns.len()];
    put(&columns, &mut cells, "item", words_cell(&text!("cell-rail")));
    part_cells(q, &columns, &mut cells, r.part.as_ref());
    set.rows
        .push(sourced(id(RowKey::Name("rail".to_owned())), cells, r.rail.cast()));
    brings_rows(
        q,
        set,
        &id(RowKey::Name("rail".to_owned())),
        r.rail.cast(),
        &r.with,
    );
    // A gap between two places known; `None`: after an item without a width, whose end is not known.
    let gap_row = |set: &mut RowSet,
                   row_id: RowId,
                   span: Option<(i128, i128)>,
                   note: Option<Cell>,
                   source: Option<ew_schema::AnyId>| {
        let mut cells = vec![Cell::Empty; columns.len()];
        put(&columns, &mut cells, "item", words_cell(&text!("cell-gap")));
        if let Some((from, to)) = span {
            put(&columns, &mut cells, "width", width_cell(to - from));
            put(&columns, &mut cells, "position", from_to(q, from, to));
        }
        if let Some(note) = note {
            put(&columns, &mut cells, "note", note);
        }
        let mut row = Row::data(row_id, cells);
        row.sources = source.into_iter().collect();
        set.rows.push(row);
    };
    let gap = |set: &mut RowSet, n: u32, span: Option<(i128, i128)>, note: Option<Cell>| {
        gap_row(set, id(RowKey::Name(format!("gap {n}"))), span, note, None);
    };
    // A known gap `(from, to)` split around any spaces kept for not-fitted placements on the rail, so each kept space
    // says which device it is kept for.
    let gap_span = |set: &mut RowSet, n: u32, (from, to): (i128, i128), is_end: bool| {
        let mut cur = from;
        for (j, k) in r.kept.iter().filter(|k| k.to > from && k.from < to).enumerate() {
            let lo = k.from.max(cur);
            let hi = k.to.min(to);
            if lo > cur {
                let note = (cur == 0).then(|| words_cell(&text!("cell-gap-from-start")));
                gap_row(
                    set,
                    id(RowKey::Name(format!("gap {n}.{j}"))),
                    Some((cur, lo)),
                    note,
                    None,
                );
            }
            if hi > lo {
                let note = Names::words(q, |name| text!("cell-gap-kept-for", name(k.device, None)));
                gap_row(
                    set,
                    // Where a fitted device stands in the middle of the space, each side of it is a gap of its own.
                    id(RowKey::Name(format!("kept {n}"))).with(RowKey::Entity(k.placement.as_uuid())),
                    Some((lo, hi)),
                    Some(note),
                    Some(k.device.cast()),
                );
                cur = hi;
            }
        }
        if cur < to {
            let note = if is_end {
                Some(words_cell(&text!("cell-gap-to-end")))
            } else if cur == 0 {
                Some(words_cell(&text!("cell-gap-from-start")))
            } else {
                None
            };
            gap(set, n, Some((cur, to)), note);
        }
    };
    let after = |d: Id<Device>| Names::words(q, |name| text!("cell-gap-not-known", name(d, None)));
    // Where the last item ends; `None` after one without a width, whose place is the page's placeholder: the gap
    // after a run of such items says the place after the last of them is not known.
    let mut at = Some(0);
    let mut unknown: Option<(u32, Id<Device>)> = None;
    for (n, item) in r.items.iter().enumerate() {
        let n32 = u32::try_from(n).unwrap_or(u32::MAX);
        if !item.unknown
            && let Some((k, device)) = unknown.take()
        {
            gap(set, k, None, Some(after(device)));
        }
        if let Some(at) = at
            && !item.unknown
            && item.from > at
        {
            gap_span(set, n32, (at, item.from), false);
        }
        let strip = q
            .devices()
            .get(item.device)
            .is_some_and(|d| d.aspects.strip.is_some());
        let mut cells = vec![Cell::Empty; columns.len()];
        put(&columns, &mut cells, "pos", Cell::Number(i64::from(n32) + 1));
        let kind = if strip {
            text!("cell-strip")
        } else {
            text!("cell-device")
        };
        put(&columns, &mut cells, "item", words_cell(&kind));
        put(&columns, &mut cells, "device", Cell::Tag(item.device));
        if strip {
            let note = Names::words(q, |name| text!("cell-strip-block", name(item.device, None)));
            put(&columns, &mut cells, "note", note);
        } else {
            part_cells(q, &columns, &mut cells, item.part.as_ref());
        }
        let width = if item.unknown {
            words_cell(&text!("cell-width-missing"))
        } else {
            width_cell(item.to - item.from)
        };
        put(&columns, &mut cells, "width", width);
        // Without a width the interval is the page's placeholder: a strip's stored point is its start, a device's its
        // centre.
        let position = if item.unknown {
            measured_cell(q, &ew_derive::text::rail_point_at(item.clip, item.strip))
        } else {
            from_to(q, item.from, item.to)
        };
        put(&columns, &mut cells, "position", position);
        set.rows
            .push(sourced(id(RowKey::Index(n32)), cells, item.device.cast()));
        if !strip {
            let with = device_brings(q, item.device, item.part.as_ref());
            brings_rows(q, set, &id(RowKey::Index(n32)), item.device.cast(), &with);
            added_part_rows(q, set, &id(RowKey::Index(n32)), item.device, Some(item.placement));
        }
        if item.unknown {
            unknown = Some((n32, item.device));
            at = None;
        } else {
            at = Some(at.map_or(item.to, |a| a.max(item.to)));
        }
    }
    if let Some((k, device)) = unknown {
        gap(set, k, None, Some(after(device)));
    }
    if let Some(at) = at
        && r.length > at
    {
        gap_span(set, u32::MAX, (at, r.length), true);
    }
}

/// A surface's block of the devices placed on it without a rail (doc 13 §6.1): its heading, then each device with its
/// centre from the datum corner and the holes it sits in, by the hole table's numbers. Nothing for a surface without
/// such a device.
fn surface_block(q: &Q, set: &mut RowSet, surface: Id<MountingSurface>, folio: &str) {
    let items = surface_items(q, surface);
    let glands = surface_glands(q, surface);
    let (Some(s), Some(face)) = (q.table::<MountingSurface>().get(surface), face_of(q, surface)) else {
        return;
    };
    if items.is_empty() && glands.is_empty() {
        return;
    }
    let words = text!(
        "cell-surface-heading",
        ew_derive::text::surface_heading(q, surface),
        folio,
        ew_derive::text::surface_seen(&face.kind),
        ew_derive::text::corner_in_sentence(&surface_datum(q, s))
    );
    let id = |key: RowKey| RowId::entity(surface).with(key);
    set.rows.push(heading(
        &set.columns,
        id(RowKey::Name("devices".to_owned())),
        measured_cell(q, &words),
    ));
    let columns = set.columns.clone();
    let mut push_entry = |pos: usize,
                          row_id: RowId,
                          source: ew_schema::AnyId,
                          kind: Text,
                          device: Id<Device>,
                          part: Option<&PartRef>,
                          width: Option<i128>,
                          at_nm: (i128, i128),
                          holes: &[u32],
                          with: &[DerivedAccessory],
                          placement: Option<Id<Placement>>| {
        let mut cells = vec![Cell::Empty; columns.len()];
        put(
            &columns,
            &mut cells,
            "pos",
            Cell::Number(i64::try_from(pos).unwrap_or(i64::MAX)),
        );
        put(&columns, &mut cells, "item", words_cell(&kind));
        put(&columns, &mut cells, "device", Cell::Tag(device));
        part_cells(q, &columns, &mut cells, part);
        let width_cell = width.map_or_else(|| words_cell(&text!("cell-width-missing")), width_cell);
        put(&columns, &mut cells, "width", width_cell);
        let at = text!("cell-at-xy", mm_tenth_short(at_nm.0), mm_tenth_short(at_nm.1));
        put(&columns, &mut cells, "position", measured_cell(q, &at));
        if !holes.is_empty() {
            put(&columns, &mut cells, "note", words_cell(&holes_words(holes)));
        }
        set.rows.push(sourced(row_id.clone(), cells, source));
        brings_rows(q, set, &row_id, source, with);
        if let Some(p) = placement {
            added_part_rows(q, set, &row_id, device, Some(p));
        }
    };
    for (n, item) in items.iter().enumerate() {
        let n32 = u32::try_from(n).unwrap_or(u32::MAX);
        push_entry(
            n + 1,
            id(RowKey::Index(n32)),
            item.device.cast(),
            text!("cell-device"),
            item.device,
            item.part.as_ref(),
            item.size.map(|(w, _)| w),
            item.at,
            &item.holes,
            &device_brings(q, item.device, item.part.as_ref()),
            Some(item.placement),
        );
    }
    for (g_i, gland) in glands.iter().enumerate() {
        push_entry(
            items.len() + g_i + 1,
            id(RowKey::Entity(gland.feature.as_uuid())),
            gland.feature.cast(),
            text!("cell-cable-gland"),
            gland.cable,
            gland.part.as_ref(),
            gland.width,
            gland.at,
            &gland.holes,
            &device_brings(q, gland.cable, gland.part.as_ref()),
            None,
        );
    }
}

/// A mounting plate's block (doc 13 §6.1): its heading (its enclosure, its page, the corner it is measured from), the
/// enclosure, then the plate with its sides from that corner. Nothing for a surface that is no plate.
fn plate_block(q: &Q, set: &mut RowSet, surface: Id<MountingSurface>, folio: &str) {
    let Some(p) = plate_in_enclosure(q, surface) else {
        return;
    };
    let Some(s) = q.table::<MountingSurface>().get(surface) else {
        return;
    };
    let corner = surface_datum(q, s);
    let enclosure = ew_derive::text::enclosure_tag(q, s.enclosure);
    let words = text!(
        "cell-plate-heading",
        enclosure.clone(),
        folio,
        ew_derive::text::corner_in_sentence(&corner)
    );
    let id = |key: RowKey| RowId::entity(surface).with(key);
    set.rows.push(heading(
        &set.columns,
        id(RowKey::Name("enclosure".to_owned())),
        measured_cell(q, &words),
    ));
    let columns = set.columns.clone();
    let enc_part = ew_derive::layout::owner_part(q, p.enclosure);
    let mut cells = vec![Cell::Empty; columns.len()];
    put(&columns, &mut cells, "item", words_cell(&text!("cell-enclosure")));
    put(&columns, &mut cells, "device", Cell::Tag(p.enclosure));
    part_cells(q, &columns, &mut cells, enc_part.as_ref());
    if let Some(w) = p.enclosure_width {
        put(&columns, &mut cells, "width", width_cell(w));
    }
    let enc_id = id(RowKey::Name("enclosure device".to_owned()));
    set.rows.push(sourced(enc_id.clone(), cells, p.enclosure.cast()));
    let with = device_brings(q, p.enclosure, enc_part.as_ref());
    brings_rows(q, set, &enc_id, p.enclosure.cast(), &with);
    added_part_rows(q, set, &enc_id, p.enclosure, None);
    let plate_part = p.plate.and_then(|plate| ew_derive::layout::owner_part(q, plate));
    let mut cells = vec![Cell::Empty; columns.len()];
    put(
        &columns,
        &mut cells,
        "item",
        words_cell(&text!("cell-mounting-plate")),
    );
    if let Some(plate) = p.plate {
        put(&columns, &mut cells, "device", Cell::Tag(plate));
        part_cells(q, &columns, &mut cells, plate_part.as_ref());
    }
    put(&columns, &mut cells, "width", width_cell(p.width));
    if let Some(((x0, x1), (y0, y1))) = p.span {
        let at = text!(
            "cell-at-xy-span",
            mm_tenth_short(x0),
            mm_tenth_short(x1),
            mm_tenth_short(y0),
            mm_tenth_short(y1)
        );
        put(&columns, &mut cells, "position", measured_cell(q, &at));
    }
    put(
        &columns,
        &mut cells,
        "note",
        words_cell(&text!("cell-plate-in", enclosure)),
    );
    let source = p.plate.map_or_else(|| surface.cast(), |d| d.cast());
    let plate_id = id(RowKey::Name("plate".to_owned()));
    set.rows.push(sourced(plate_id.clone(), cells, source));
    if let Some(plate) = p.plate {
        let with = device_brings(q, plate, plate_part.as_ref());
        brings_rows(q, set, &plate_id, source, &with);
        added_part_rows(q, set, &plate_id, plate, None);
    }
}

/// A duct's block (doc 13 §6.1): its heading (where it lies, measured as a rail is, and how it stands on the plate), the
/// duct with its holes, then each part that comes with it.
fn duct_block(q: &Q, set: &mut RowSet, d: &DuctAssembly, folio: &str) {
    let corner = q
        .table::<MountingSurface>()
        .get(d.surface)
        .map(|s| surface_datum(q, s))
        .unwrap_or_default();
    let meets = d.cuts != [(ew_derive::cut_to(q, d.ends.1 - d.ends.0), 1)];
    let words = selecting(key!("cell-duct-heading"))
        .with(
            "duct",
            TextArg::Text(ew_derive::text::carrier_label(CarrierLabel {
                kind: CarrierLabelKind::Duct,
                n: d.number,
            })),
        )
        .with(
            "surface",
            TextArg::Text(ew_derive::text::surface_heading(q, d.surface)),
        )
        .with("folio", folio.to_owned())
        .with(
            "cut",
            ew_derive::text::cut_lengths(&d.cuts, |l| ew_derive::mm_exact(l).into())
                .unwrap_or_else(|| "none".into()),
        )
        .with("meets", if meets { "yes" } else { "no" })
        .with("axis", if d.runs_across { "Y" } else { "X" })
        .with("across", mm_tenth_short(d.across))
        .with("along", if d.runs_across { "X" } else { "Y" })
        .with("lo", mm_tenth_short(d.ends.0))
        .with("hi", mm_tenth_short(d.ends.1))
        .with(
            "corner",
            TextArg::Text(ew_derive::text::corner_in_sentence(&corner)),
        )
        .with("width", mm_tenth_short(d.size.0))
        .with("height", mm_tenth_short(d.size.1));
    let id = |key: RowKey| RowId::entity(d.duct).with(key);
    set.rows.push(heading(
        &set.columns,
        id(RowKey::Name("heading".to_owned())),
        measured_cell(q, &words),
    ));
    let columns = set.columns.clone();
    let mut cells = vec![Cell::Empty; columns.len()];
    put(&columns, &mut cells, "item", words_cell(&text!("cell-duct")));
    part_cells(q, &columns, &mut cells, d.part.as_ref());
    put(&columns, &mut cells, "width", width_cell(d.size.0));
    put(&columns, &mut cells, "position", from_to(q, d.ends.0, d.ends.1));
    if !d.holes.is_empty() {
        put(&columns, &mut cells, "note", words_cell(&holes_words(&d.holes)));
    }
    set.rows
        .push(sourced(id(RowKey::Name("duct".to_owned())), cells, d.duct.cast()));
    brings_rows(
        q,
        set,
        &id(RowKey::Name("duct".to_owned())),
        d.duct.cast(),
        &d.with,
    );
}

/// What one piece of part `part` of `device` brings with it ([`ew_derive::part_brings`]); none without a part.
fn device_brings(q: &Q, device: Id<Device>, part: Option<&PartRef>) -> Vec<DerivedAccessory> {
    part.map(|p| ew_derive::part_brings(q, device, p))
        .unwrap_or_default()
}

/// Rows for the added parts fitted on `device` without a placement of their own
/// ([`ew_derive::layout::fitted_added_parts`]), standing directly under the device's row so the fitter sees what to
/// fit onto it (and any unit accessories those added parts bring).
fn added_part_rows(
    q: &Q,
    set: &mut RowSet,
    parent: &RowId,
    device: Id<Device>,
    placement: Option<Id<Placement>>,
) {
    let added = ew_derive::layout::fitted_added_parts(q, device, placement);
    if added.is_empty() {
        return;
    }
    let columns = set.columns.clone();
    for (n, u) in added.iter().enumerate() {
        let mut cells = vec![Cell::Empty; columns.len()];
        put(
            &columns,
            &mut cells,
            "item",
            words_cell(&text!("cell-added-part")),
        );
        put(&columns, &mut cells, "device", Cell::Tag(device));
        part_cells(q, &columns, &mut cells, Some(&u.part));
        let on = Names::words(q, |name| text!("cell-on-device", name(device, None)));
        put(&columns, &mut cells, "position", on);
        if u.qty != Dec3::ONE {
            put(
                &columns,
                &mut cells,
                "note",
                measured_cell(q, &text!("cell-qty-times", TextArg::Measured(u.qty.to_string()))),
            );
        }
        let idx = u
            .added
            .map_or_else(|| 0x1_0000u32 + u32::try_from(n).unwrap_or(0), u32::from);
        let row_id = parent
            .clone()
            .with(RowKey::Name("added".to_owned()))
            .with(RowKey::Index(idx));
        set.rows.push(sourced(row_id.clone(), cells, device.cast()));
        let with = device_brings(q, device, Some(&u.part));
        brings_rows(q, set, &row_id, device.cast(), &with);
    }
}

/// The rows of what the part of the row `parent` brings with it (doc 13 §6.1, doc 07 §2.5), under that row: one per
/// accessory, with its kind, its part and the part it comes with. The one rule of every row of a part: a gland's
/// locknut, a duct's cover, what a device's or a terminal's part names.
fn brings_rows(q: &Q, set: &mut RowSet, parent: &RowId, source: ew_schema::AnyId, with: &[DerivedAccessory]) {
    let columns = set.columns.clone();
    for (n, a) in with.iter().enumerate() {
        let mut cells = vec![Cell::Empty; columns.len()];
        let kind = a
            .kind
            .clone()
            .unwrap_or(AccessoryKind::Unknown(serde_json::Value::Null));
        put(
            &columns,
            &mut cells,
            "item",
            words_cell(&ew_derive::text::accessory_kind(&kind)),
        );
        part_cells(q, &columns, &mut cells, Some(&a.part));
        if let Some(note) = with_words(q, &a.with) {
            put(&columns, &mut cells, "note", words_cell(&note));
        }
        let id = parent
            .clone()
            .with(RowKey::Name("with".to_owned()))
            .with(RowKey::Index(u32::try_from(n).unwrap_or(u32::MAX)));
        set.rows.push(sourced(id, cells, source));
    }
}

/// "in holes H4, H5, H6": the holes a thing sits in, by the hole table's numbers.
fn holes_words(holes: &[u32]) -> Text {
    let list = holes
        .iter()
        .map(|h| format!("H{h}"))
        .collect::<Vec<_>>()
        .join(", ");
    let count = TextArg::Number(i64::try_from(holes.len()).unwrap_or(i64::MAX));
    selecting(key!("cell-in-holes"))
        .with("count", count)
        .with("holes", list)
}

/// Per cabinet, the devices of its location that mount on another device (`on_parents`, doc 13 §6.1): a silencer on its
/// tube, a part on its parent, each with what it stands on.
fn on_parent_blocks(q: &Q, set: &mut RowSet) {
    let columns = set.columns.clone();
    let mut spaces: Vec<Id<LayoutSpace>> = q.table::<LayoutSpace>().ids().collect();
    spaces.sort();
    for space in spaces {
        let devices = on_parents(q, space);
        if devices.is_empty() {
            continue;
        }
        let id = |key: RowKey| RowId::entity(space).with(key);
        set.rows.push(heading(
            &columns,
            id(RowKey::Name("on parent".to_owned())),
            measured_cell(q, &text!("cell-on-parent-heading", cabinet_name(q, space))),
        ));
        for (n, (device, part, on)) in devices.iter().enumerate() {
            let mut cells = vec![Cell::Empty; columns.len()];
            put(
                &columns,
                &mut cells,
                "pos",
                Cell::Number(i64::try_from(n + 1).unwrap_or(i64::MAX)),
            );
            put(&columns, &mut cells, "item", words_cell(&text!("cell-device")));
            put(&columns, &mut cells, "device", Cell::Tag(*device));
            part_cells(q, &columns, &mut cells, part.as_ref());
            let on = Names::words(q, |name| ew_derive::text::on_device(q, on, name));
            put(&columns, &mut cells, "position", on);
            let key = RowKey::Name(format!("on parent {n}"));
            set.rows.push(sourced(id(key.clone()), cells, device.cast()));
            brings_rows(
                q,
                set,
                &id(key.clone()),
                device.cast(),
                &device_brings(q, *device, part.as_ref()),
            );
            added_part_rows(q, set, &id(key), *device, None);
        }
    }
}

/// Per cabinet, the devices of its location that have no place in its layout (`unplaced`), each said as a lack.
fn unplaced_blocks(q: &Q, set: &mut RowSet) {
    let columns = set.columns.clone();
    let mut spaces: Vec<Id<LayoutSpace>> = q.table::<LayoutSpace>().ids().collect();
    spaces.sort();
    for space in spaces {
        let unplaced = q.get::<Unplaced>(space);
        if unplaced.is_empty() {
            continue;
        }
        let id = |key: RowKey| RowId::entity(space).with(key);
        let words = text!("cell-unplaced-heading", cabinet_name(q, space));
        set.rows.push(heading(
            &columns,
            id(RowKey::Name("unplaced".to_owned())),
            measured_cell(q, &words),
        ));
        for (n, waiting) in unplaced.iter().enumerate() {
            let (device, used) = (&waiting.device, &waiting.part);
            let part = used.as_ref().map(|u| u.part.clone());
            let mut cells = vec![Cell::Empty; columns.len()];
            put(&columns, &mut cells, "item", words_cell(&text!("cell-device")));
            put(&columns, &mut cells, "device", Cell::Tag(*device));
            part_cells(q, &columns, &mut cells, part.as_ref());
            put(
                &columns,
                &mut cells,
                "position",
                words_cell(&text!("cell-not-placed")),
            );
            // One of two blocks of one copy: the note names it with its added-part number, so the rows read apart.
            let dev = q.devices().get(*device);
            if let (Some(d), Some(u)) = (dev, used.as_ref())
                && ew_derive::layout::shared_added(d, &u.part, u.added).is_some()
            {
                let name = ew_derive::layout::use_name(q, d, &u.part, u.added);
                put(&columns, &mut cells, "note", words_cell(&name));
            }
            let key = RowKey::Index(u32::try_from(n).unwrap_or(u32::MAX));
            set.rows.push(sourced(id(key.clone()), cells, device.cast()));
            brings_rows(
                q,
                set,
                &id(key.clone()),
                device.cast(),
                &device_brings(q, *device, part.as_ref()),
            );
            if waiting.device_waits && !dev.is_some_and(|d| d.aspects.strip.is_some()) {
                added_part_rows(q, set, &id(key), *device, None);
            }
        }
    }
}

/// A heading row: `words` in the first cell.
fn heading(columns: &[ColumnDef], id: RowId, words: Cell) -> Row {
    let mut cells = vec![Cell::Empty; columns.len()];
    cells[0] = words;
    Row {
        id,
        kind: RowKind::Heading,
        cells,
        links: Vec::new(),
        sources: Vec::new(),
    }
}

/// The heading of a strip (doc 13 §6.1): its tag, where it goes (the rail, with its surface where the project has more
/// than one enclosure), the rail's cut length, the strip its start bracket stands against and the strip whose start
/// bracket closes it, whether it is turned, its terminals and its length with its end brackets, as one text, the strips
/// written by `name`.
fn heading_words(q: &Q, a: &StripAssembly, name: &ew_derive::Naming) -> Text {
    let none = || "none".to_owned();
    let surface = (a.on.as_ref())
        .filter(|_| ew_derive::text::names_enclosures(q))
        .and_then(|on| q.table::<ew_schema::Carrier>().get(on.rail))
        .map_or_else(
            || TextArg::from(none()),
            |c| ew_derive::text::surface_heading(q, c.surface).into(),
        );
    let (rail, from, to, cut, abuts, closed, turned) = match &a.on {
        Some(on) => (
            i64::from(on.number),
            mm_tenth_short(on.from),
            mm_tenth_short(on.to),
            on.cut.map_or_else(none, ew_derive::mm_exact),
            on.abuts.map_or_else(none, |s| name(s, None)),
            on.closed_by.map_or_else(none, |s| name(s, None)),
            if on.turned { "yes" } else { "no" },
        ),
        None => (0, String::new(), String::new(), none(), none(), none(), "no"),
    };
    let length = match (a.width_missing, a.brackets) {
        (false, 0) => "exact",
        (true, 0) => "least",
        (false, 1) => "bracket",
        (true, 1) => "least-bracket",
        (false, _) => "brackets",
        (true, _) => "least-brackets",
    };
    selecting(key!("cell-assembly-heading"))
        .with("strip", name(a.strip, None))
        .with("rail", TextArg::Number(rail))
        .with("surface", surface)
        .with("from", from)
        .with("to", to)
        .with("cut", cut)
        .with("abuts", abuts)
        .with("closed", closed)
        .with("turned", turned)
        .with(
            "terminals",
            TextArg::Number(i64::try_from(a.terminals).unwrap_or(i64::MAX)),
        )
        .with("length", mm_tenth_short(a.length))
        .with("form", length)
}

/// "with EW-GEN-TRM-1, EW-GEN-TRM-2": the parts an accessory comes with, by number; `None` for none.
fn with_words(q: &Q, with: &[Id<Part>]) -> Option<Text> {
    let numbers: Vec<MlText> = with
        .iter()
        .filter_map(|p| {
            q.parts()
                .get(*p)
                .map(|c| part_number_words(c.item.part_number.as_str()))
        })
        .collect();
    (!numbers.is_empty()).then(|| text!("cell-with", TextArg::Ml(joined(&numbers))))
}

/// The terminal markers' texts by terminal and the strip markers' by strip (`label_rows`, doc 13 §5.3), their lines
/// joined by " / ", and so the markers of a terminal's levels: a terminal's row and a strip's start bracket print them.
fn terminal_markers(q: &Q) -> BTreeMap<Id<Device>, String> {
    let mut out: BTreeMap<Id<Device>, String> = BTreeMap::new();
    for l in q
        .get::<LabelRows>(())
        .iter()
        .filter(|l| matches!(l.set, LabelSet::TerminalMarkers | LabelSet::StripMarkers))
    {
        if let Some(d) = l.target.device() {
            let text = out.entry(d).or_default();
            if !text.is_empty() {
                text.push_str(" / ");
            }
            text.push_str(&l.lines.join(" / "));
        }
    }
    out
}

/// One item's row.
#[allow(clippy::too_many_arguments)]
fn item_row(
    q: &Q,
    columns: &[ColumnDef],
    id: RowId,
    n: usize,
    item: &AssemblyItem,
    strip: Option<&Device>,
    markers: &BTreeMap<Id<Device>, String>,
    note: Option<Text>,
) -> Row {
    let mut cells = vec![Cell::Empty; columns.len()];
    let mut set = |key: &str, cell: Cell| put(columns, &mut cells, key, cell);
    set("pos", Cell::Number(i64::try_from(n + 1).unwrap_or(i64::MAX)));
    let kind = match &item.kind {
        AssemblyItemKind::EndBracket { .. } => Some(AccessoryKind::EndClamp),
        AssemblyItemKind::Item(StripItemKind::Terminal(_)) => None,
        AssemblyItemKind::Item(StripItemKind::Accessory(a)) => Some(
            a.kind
                .clone()
                .unwrap_or(AccessoryKind::Unknown(serde_json::Value::Null)),
        ),
        AssemblyItemKind::Item(StripItemKind::Own(i)) => strip
            .and_then(|s| s.aspects.strip.as_ref())
            .and_then(|s| s.accessories.get(*i))
            .map(|a| a.kind.clone()),
    };
    set(
        "item",
        words_cell(&kind.map_or_else(|| text!("cell-terminal"), |k| ew_derive::text::accessory_kind(&k))),
    );
    let mut sources = Vec::new();
    if let (AssemblyItemKind::EndBracket { start: true }, Some(s)) = (&item.kind, strip)
        && let Some(m) = markers.get(&s.id)
    {
        set("marker", Cell::ident(m));
    }
    if let AssemblyItemKind::Item(StripItemKind::Terminal(t)) = &item.kind {
        sources.push(t.cast());
        set("terminal", Cell::ident(&terminal_designation(q, *t)));
        if let Some(TechVal::Ident(c)) = ew_derive::tech_value(q, *t, "colour") {
            set("colour", Cell::ident(c.as_str()));
        }
        if let Some(m) = markers.get(t) {
            set("marker", Cell::ident(m));
        }
    }
    match item.part.as_ref().and_then(|p| ew_derive::printed_part(q, p)) {
        Some(copy) => {
            set("part_number", part_number_cell(copy.item.part_number.as_str()));
            set("description", Cell::Text(copy.item.description.clone()));
        }
        None => set("part_number", Cell::Missing(MissingReason::Part)),
    }
    set(
        "width",
        match item.width {
            Some(w) => Cell::Qty(Dec3(i64::try_from(w / 1_000).unwrap_or(i64::MAX)), QtyUnit::None),
            None => words_cell(&text!("cell-width-missing")),
        },
    );
    if let Some(note) = note {
        set("note", words_cell(&note));
    }
    let mut row = Row::data(id, cells);
    row.sources = sources;
    row
}

/// A bridge's row in its strip's bridge block: its label, the terminals it joins, its part and its poles.
fn bridge_row(q: &Q, columns: &[ColumnDef], b: &Bridge) -> Row {
    let mut cells = vec![Cell::Empty; columns.len()];
    let mut set = |key: &str, cell: Cell| put(columns, &mut cells, key, cell);
    set("item", words_cell(&text!("cell-bridge-label", b.label.clone())));
    set("terminal", words_cell(&bridge_span_from_to(q, b)));
    match b.group.part.as_ref().and_then(|p| ew_derive::printed_part(q, p)) {
        Some(copy) => {
            set("part_number", part_number_cell(copy.item.part_number.as_str()));
            set("description", Cell::Text(copy.item.description.clone()));
        }
        // A bridge without a part is still to be decided (FR-CHK-034, EW-MFG-021).
        None => set("part_number", Cell::Tbd),
    }
    let poles = TextArg::Number(i64::try_from(b.group.terminals.len()).unwrap_or(i64::MAX));
    // A bridge that passes a terminal: its poles over its places, and where it makes no contact (doc 08 §6.5).
    let note = if b.group.passed.is_empty() {
        selecting(key!("cell-poles")).with("count", poles)
    } else {
        let (_, _, passed) = b.group.designations(q);
        let places = b.group.terminals.len() + b.group.passed.len();
        selecting(key!("cell-poles-over"))
            .with("count", poles)
            .with(
                "places",
                TextArg::Number(i64::try_from(places).unwrap_or(i64::MAX)),
            )
            .with("passed", TextArg::Plain(passed))
    };
    set("note", words_cell(&note));
    let id = RowId::entity(b.strip)
        .with(RowKey::Name("bridge".to_owned()))
        .with(RowKey::Index(u32::from(b.group.group)));
    let mut row = Row::data(id, cells);
    row.sources = b.group.terminals.iter().map(|t| t.cast()).collect();
    row
}
