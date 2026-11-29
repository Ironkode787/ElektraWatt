// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rework list's rows (doc 13 §3.5). No registered kind: it compares two states, the release and now, so it is
//! made when a person asks for it and is never a page of the set.

use ew_derive::layout::Mountable;
use ew_derive::{Q, ReworkAction, ReworkItem, ReworkSubject};

use super::conn::Wires;
use super::wire_list::{WireList, wire_row};
use crate::kind::ReportKindDef;
use crate::rowset::{Cell, CellType, ColumnDef, Row, RowId, RowKey, RowKind, RowSet};

/// The rows of the rework list between the release `base` and `now` (`ew_derive::rework`): Action, the wire list's
/// printed columns but Pages (`ReportKindDef::printed`: a rework row is a wire to pull or lay, not a place in the
/// drawing set) with their cells (a pulled wire as the release had it, every other row as it is now), Change, the
/// row's changes in words (for a device that goes in or comes out, where it stands), and Because, why the row is there
/// where nobody changed its wire by name. The rows stand in the order of the work (`ReworkAction::step`, in which
/// `ew_derive::rework` gives them): a heading row first that says so, then each step under a heading row with its rows'
/// count.
pub fn rework_rows(base: &Q, now: &Q, items: &[ReworkItem]) -> RowSet {
    let list = WireList.columns();
    let picked: Vec<usize> = (WireList.printed().unwrap_or_default().iter())
        .filter(|key| **key != "pages")
        .filter_map(|key| list.iter().position(|c| c.key == *key))
        .collect();
    let mut columns = vec![ColumnDef::new("action", CellType::Text, text!("column-action")).weighted(10)];
    columns.extend(picked.iter().map(|i| list[*i].clone()));
    columns.push(ColumnDef::new("change", CellType::Text, text!("column-change")).weighted(30));
    columns.push(ColumnDef::new("reason", CellType::Text, text!("column-reason")).weighted(20));
    let (base_wires, now_wires) = (Wires::of(base), Wires::of(now));
    let mut set = RowSet::new(columns);
    let data: Vec<Row> = items
        .iter()
        .enumerate()
        .map(|(n, item)| {
            let gone = matches!(
                item.action,
                ReworkAction::Pull
                    | ReworkAction::RemoveDevice
                    | ReworkAction::RemoveTerminal
                    | ReworkAction::RemoveCable
            );
            let (q, wires) = if gone {
                (base, &base_wires)
            } else {
                (now, &now_wires)
            };
            // A device to mount that the layout gives no place says the lack, as the assembly list does.
            let unplaced = match (&item.subject, item.action) {
                (ReworkSubject::Label(_, ew_derive::LabelTarget::Device(d)), ReworkAction::MountDevice) => {
                    item.places.is_empty() && q.get::<Mountable>(*d).is_mountable()
                }
                _ => false,
            };
            let change = if !item.places.is_empty() {
                Cell::Text(crate::words::in_languages_measured(
                    q,
                    &ew_derive::text::device_places(q, &item.places),
                ))
            } else if unplaced {
                words(&text!("cell-not-placed"))
            } else if item.changes.is_empty() {
                Cell::Empty
            } else {
                words(&ew_derive::text::rework_changes(&item.changes))
            };
            let reason = if item.reasons.is_empty() {
                Cell::Empty
            } else {
                words(&ew_derive::text::rework_reasons(now, &item.reasons))
            };
            let action = words(&ew_derive::text::rework_action(item.action));
            match &item.subject {
                ReworkSubject::Wire(record) => {
                    let wire = wire_row(q, wires, record);
                    let mut cells = vec![action];
                    cells.extend(picked.iter().map(|i| wire.cells[*i].clone()));
                    cells.push(change);
                    cells.push(reason);
                    let mut row = Row::data(RowId::entity(record.wire.id), cells);
                    row.sources = wire.sources;
                    row
                }
                // A label's row names what it marks in the No. column, its device's tag.
                ReworkSubject::Label(_, target) => {
                    let mut cells = vec![action];
                    cells.extend(picked.iter().map(|i| match (list[*i].key.as_str(), target) {
                        ("no", ew_derive::LabelTarget::TerminalLevel(d, l)) => {
                            Cell::Ident(ew_derive::level_short_tag(q, *d, Some(*l)))
                        }
                        ("no", ew_derive::LabelTarget::Device(d)) => Cell::Ident(ew_derive::short_tag(q, *d)),
                        _ => Cell::Empty,
                    }));
                    cells.push(change);
                    cells.push(reason);
                    let id = RowId(vec![
                        RowKey::Name("label".to_owned()),
                        RowKey::Index(u32::try_from(n).unwrap_or(0)),
                    ]);
                    let mut row = Row::data(id, cells);
                    if let Some(d) = target.device() {
                        row.sources = vec![d.cast()];
                    }
                    row
                }
            }
        })
        .collect();
    if items.is_empty() {
        return set;
    }
    // The order of work in a heading row first, then each step under its heading.
    let heading = |name: &str, t: &ew_l10n::Text, width: usize| {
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
    set.rows
        .push(heading("order", &ew_derive::text::rework_order(), width));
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

/// Words of `ew-derive` as a cell, in every language of its text files.
fn words(t: &ew_l10n::Text) -> Cell {
    Cell::Text(ew_derive::text::in_languages(t))
}
