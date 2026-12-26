// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rework list's rows (doc 13 §3.5). No registered kind: it compares two states, the release and now, so it is
//! made when a person asks for it and is never a page of the set.

use std::collections::BTreeMap;

use ew_derive::layout::Owner;
use ew_derive::{BusCable, Naming, Q, ReworkAction, ReworkItem, ReworkSubject, TubeEnd, TubeRow};
use ew_ids::Id;
use ew_l10n::Text;
use ew_schema::{AnyId, Device, LengthSource, SurfaceFeature};
use ew_units::Dec3;

use super::conn::Wires;
use super::wire_list::{WireList, wire_row};
use crate::kind::ReportKindDef;
use crate::rowset::{Cell, CellType, ColumnDef, MissingReason, QtyUnit, Row, RowId, RowKey, RowKind, RowSet};

/// The name of the heading row that says what the list does not compare (`ew_derive::text::rework_not_listed`).
pub const NOT_LISTED: &str = "not-listed";

/// The key of the last column a printed list shows, Because: the columns of the wire's ends after it stay in the file.
pub const LAST_PRINTED: &str = "reason";

/// The rows of the rework list between the release `base` and `now` (`ew_derive::rework`): Action, the wire list's
/// printed columns but Pages (`ReportKindDef::printed`: a rework row is a wire to pull or lay, not a place in the
/// drawing set) with their cells (a pulled wire as the release had it, every other row as it is now), and directly after
/// Length, before the columns of the wire's ends, Change, where a thing that goes in or comes out stands and the row's
/// changes in words, and Because, why the row is there where nobody changed its wire by name. The rows stand in the
/// order of the work (`ReworkAction::step`, in which `ew_derive::rework` gives them): a heading row first that says so,
/// a second one ([`NOT_LISTED`]) that says what the list does not compare, then each step under a heading row with its
/// rows' count. A list without work has the second one alone.
pub fn rework_rows(base: &Q, now: &Q, items: &[ReworkItem]) -> RowSet {
    let list = WireList.columns();
    let picked: Vec<usize> = (WireList.printed().unwrap_or_default().iter())
        .filter(|key| **key != "pages")
        .filter_map(|key| list.iter().position(|c| c.key == *key))
        .collect();
    let of_the_wire = (picked.iter().position(|i| list[*i].key == "length")).map_or(picked.len(), |i| i + 1);
    let (wire, ends) = picked.split_at(of_the_wire);
    let mut columns = vec![ColumnDef::new("action", CellType::Text, text!("column-action")).weighted(10)];
    columns.extend(wire.iter().map(|i| list[*i].clone()));
    columns.push(ColumnDef::new("change", CellType::Text, text!("column-change")).weighted(30));
    columns.push(ColumnDef::new(LAST_PRINTED, CellType::Text, text!("column-reason")).weighted(20));
    columns.extend(ends.iter().map(|i| list[*i].clone()));
    let (base_wires, now_wires) = (Wires::of(base), Wires::of(now));
    // One heading for the rows of both states, as the project stands now (doc 09 §3.6).
    let heading_now = ew_derive::project_heading(now);
    let words = |t: &Text| words(now, t);
    let mut set = RowSet::new(columns);
    let data: Vec<Row> = items
        .iter()
        .enumerate()
        .map(|(n, item)| {
            let gone = matches!(
                item.action,
                ReworkAction::Pull
                    | ReworkAction::PullBus
                    | ReworkAction::PullTube
                    | ReworkAction::Unplug
                    | ReworkAction::RemoveDevice
                    | ReworkAction::RemoveTerminal
                    | ReworkAction::RemoveCable
                    | ReworkAction::TakeOut
                    | ReworkAction::CloseHole
            );
            let (q, wires) = if gone {
                (base, &base_wires)
            } else {
                (now, &now_wires)
            };
            let name = ew_derive::list_names(q, &heading_now);
            // Where a thing goes in or comes out, then what else the row says.
            let places =
                (!item.places.is_empty()).then(|| ew_derive::text::device_places(q, &item.places, &name));
            let changes = (!item.changes.is_empty()).then(|| ew_derive::text::rework_changes(&item.changes));
            let change = match (places, changes) {
                (Some(p), Some(c)) => words(&text!("cell-place-and-change", p, c)),
                (Some(t), None) | (None, Some(t)) => words(&t),
                (None, None) => Cell::Empty,
            };
            let reason = if item.reasons.is_empty() {
                Cell::Empty
            } else {
                words(&ew_derive::text::rework_reasons(
                    now,
                    &item.reasons,
                    &ew_derive::list_names(now, &heading_now),
                ))
            };
            let action = words(&ew_derive::text::rework_action(item.action));
            // The row whose cell of the wire list's column `i` is `cell(i)`.
            let row = |id: RowId, cell: &dyn Fn(usize) -> Cell| {
                let mut cells = vec![action.clone()];
                cells.extend(wire.iter().map(|i| cell(*i)));
                cells.push(change.clone());
                cells.push(reason.clone());
                cells.extend(ends.iter().map(|i| cell(*i)));
                Row::data(id, cells)
            };
            // A row of a thing names it in the No. column alone; a new cable's says its length too, as a tube's does.
            let named = |no: Cell, source: Option<AnyId>| {
                let id = RowId(vec![
                    RowKey::Name("label".to_owned()),
                    RowKey::Index(u32::try_from(n).unwrap_or(0)),
                ]);
                let length = match source {
                    Some(d) if item.action == ReworkAction::AddCable => {
                        cable_length(q, Id::from_uuid(d.as_uuid()))
                    }
                    _ => Cell::Empty,
                };
                let mut row = row(id, &|i| match list[i].key.as_str() {
                    "no" => no.clone(),
                    "length" => length.clone(),
                    _ => Cell::Empty,
                });
                row.sources = source.into_iter().collect();
                row
            };
            match &item.subject {
                ReworkSubject::Wire(record) => {
                    let wire = wire_row(q, wires, record);
                    // A wire has a row per end that comes off and goes back on, beside the row of its own change.
                    let id = match item.action {
                        ReworkAction::Reconnect => {
                            RowId::entity(record.wire.id).with(RowKey::Index(u32::try_from(n).unwrap_or(0)))
                        }
                        _ => RowId::entity(record.wire.id),
                    };
                    let mut row = row(id, &|i| match &wire.cells[i] {
                        Cell::Named(ends) => ends.closed(q, &heading_now),
                        cell => cell.clone(),
                    });
                    row.sources = wire.sources;
                    row
                }
                ReworkSubject::Tube(tube) => {
                    let mut row = row(RowId::entity(tube.id), &|i| {
                        tube_cell(q, tube, &list[i].key, &name)
                    });
                    row.sources = tube.constituents.iter().map(|c| c.cast()).collect();
                    row
                }
                ReworkSubject::Bus(bus) => {
                    let mut row = row(RowId::entity(bus.id), &|i| bus_cell(bus, &list[i].key, &name));
                    row.sources = vec![bus.id.cast()];
                    row
                }
                ReworkSubject::Label(_, ew_derive::LabelTarget::TerminalLevel(d, l)) => {
                    named(Cell::Ident(name(*d, Some(*l))), Some(d.cast()))
                }
                ReworkSubject::Label(_, target) => named(
                    (target.device()).map_or(Cell::Empty, |d| Cell::Ident(name(d, None))),
                    target.device().map(|d| d.cast()),
                ),
                ReworkSubject::Device(d) => named(Cell::Ident(name(*d, None)), Some(d.cast())),
                ReworkSubject::Carrier(c) => {
                    let label = ew_derive::layout::carrier_label(q, *c);
                    let no = label.map_or(Cell::Empty, |l| words(&ew_derive::text::carrier_label(l)));
                    named(no, Some(c.cast()))
                }
                ReworkSubject::Face(s) => {
                    let face = Text::bare(ew_derive::text::surface_words(q, *s));
                    named(words(&face), Some(s.cast()))
                }
                ReworkSubject::Hole(f) => {
                    let feature = q.table::<SurfaceFeature>().get(*f);
                    let owner = Owner::ByHand { feature: *f };
                    let what = feature.and_then(|x| {
                        super::hole_table::owner_words(q, &owner, &BTreeMap::new(), &x.hole, &name)
                    });
                    named(
                        what.map_or(Cell::Empty, |w| words(&Text::bare(w))),
                        Some(f.cast()),
                    )
                }
            }
        })
        .collect();
    // The order of work in a heading row first, then each step under its heading.
    let heading = |name: &str, t: &Text, width: usize| {
        let mut cells = vec![Cell::Empty; width];
        cells[0] = words(t);
        Row {
            id: RowId(vec![RowKey::Name(name.to_owned())]),
            kind: RowKind::Heading,
            cells,
            links: Vec::new(),
            sources: Vec::new(),
        }
    };
    let width = set.columns.len();
    if !items.is_empty() {
        set.rows
            .push(heading("order", &ew_derive::text::rework_order(), width));
    }
    // Said of a list without work too: a release without a layout of the cabinet leaves it empty.
    set.rows.push(heading(
        NOT_LISTED,
        &ew_derive::text::rework_not_listed(base, now),
        width,
    ));
    let mut step = None;
    for (item, row) in items.iter().zip(data) {
        let now_step = item.action.step();
        if step != Some(now_step) {
            step = Some(now_step);
            let rows = items.iter().filter(|i| i.action.step() == now_step).count();
            let title = ew_derive::text::rework_step_heading(now_step, rows);
            set.rows
                .push(heading(&format!("step-{now_step:?}"), &title, width));
        }
        set.rows.push(row);
    }
    set
}

/// The cell `key` (a column of the wire list) of the row of a tube: its number, its two ends each with the port, its
/// colour, its length in millimetres (after "≈" an estimate), its fittings as an end's part and its markers. What it
/// is stands in the Change column: the wire list's size column counts square millimetres. A device is written by `name`.
fn tube_cell(q: &Q, t: &TubeRow, key: &str, name: &Naming) -> Cell {
    let end = |e: &TubeEnd| match e.device {
        Some(d) => Cell::Ident(name(d, None)),
        None => words(q, &Text::bare(e.arg(q, name))),
    };
    let part = |e: &TubeEnd| ew_derive::tube_end_part(q, e).map_or(Cell::Empty, Cell::Ident);
    let marker = |i: u8| {
        q.get::<ew_derive::LabelRows>(())
            .iter()
            .find(|l| l.target == ew_derive::LabelTarget::TubeEnd(t.id, i))
            .map_or(Cell::Empty, |l| Cell::Ident(l.lines.join(" / ")))
    };
    match key {
        "no" => Cell::ident(&t.tag),
        "from" => end(&t.from),
        "from_cp" => Cell::ident(&t.from.port),
        "to" => end(&t.to),
        "to_cp" => Cell::ident(&t.to.port),
        "colour" => t
            .props
            .colour
            .as_ref()
            .map_or(Cell::Empty, |c| Cell::Colour(c.value.clone())),
        "length" => t.length.value().map_or_else(
            || Cell::Missing(MissingReason::Length),
            |n| Cell::stale_if(Cell::Qty(Dec3(n.0 / 1_000), QtyUnit::None), !t.length.exact()),
        ),
        "from_part" => part(&t.from),
        "to_part" => part(&t.to),
        "from_marker" => marker(0),
        "to_marker" => marker(1),
        _ => Cell::Empty,
    }
}

/// The length of the cable `cable`: a typed one in millimetres, the column's unit; any other in the words every list
/// prints for it ([`super::cable_overview::length_source_cell`]).
fn cable_length(q: &Q, cable: Id<Device>) -> Cell {
    match (q.devices().get(cable)).and_then(|d| Some(&d.aspects.cable.as_ref()?.length)) {
        Some(LengthSource::Manual(n)) => Cell::Qty(Dec3(n.0 / 1_000), QtyUnit::None),
        Some(source) => super::cable_overview::length_source_cell(source),
        None => Cell::Empty,
    }
}

/// The cell `key` (a column of the wire list) of the row of a bus cable: its cable's number and its two ends, each the
/// device, written by `name`, and the port, an end that is no port of a device as the bus lists name it.
fn bus_cell(b: &BusCable, key: &str, name: &Naming) -> Cell {
    let device = |i: usize| match b.ends[i].device {
        Some(d) => Cell::ident(&name(d, None)),
        None => Cell::ident(&b.ends[i].text),
    };
    match key {
        "no" => b.cable.map_or(Cell::Empty, |d| Cell::ident(&name(d, None))),
        "from" => device(0),
        "from_cp" => Cell::ident(&b.ends[0].port),
        "to" => device(1),
        "to_cp" => Cell::ident(&b.ends[1].port),
        "from_part" => Cell::ident(b.plugs[0].as_deref().unwrap_or_default()),
        "to_part" => Cell::ident(b.plugs[1].as_deref().unwrap_or_default()),
        _ => Cell::Empty,
    }
}

/// Words of `ew-derive` as a cell, in every language of its text files, their measured values as the lists of the project
/// `q` print a quantity in that language.
fn words(q: &Q, t: &Text) -> Cell {
    Cell::Text(crate::words::in_languages_sized(q, t))
}
