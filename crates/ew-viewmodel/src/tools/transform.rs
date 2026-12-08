// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Transform and delete on a selection: with Select active and representations selected, R commits
//! `rep.transform {reps, rotate: 1}`, Shift+R `rotate: 3`, X `rotate: 0, mirror: true`, Y `rotate: 2, mirror: true`;
//! V on exactly one representation commits the `rep.transform` whose composition gives the next variant letter.
//! Delete commits `edit.delete` with every entity of the selection the page tables resolve. Transforms act on
//! representations only; a move takes the selection's representations, page items and structure boxes.

use std::collections::BTreeSet;

use ew_api::AnyCommand;
use ew_api::geometry::orient_then;
use ew_dl::EntityRef;
use serde_json::json;

use super::{EntityKind, Selection, ToolKey, selection_kinds};
use crate::canvas::CanvasPage;
use ew_api::commands::DeleteSelection;
use ew_api::commands::TransformReps;

/// The representations of the selection on `page`, in selection order.
pub fn selected_reps(selection: &Selection, page: &CanvasPage) -> Vec<EntityRef> {
    selection_kinds(selection, &page.tables)
        .into_iter()
        .filter(|(_, k)| *k == EntityKind::Rep)
        .map(|(e, _)| e)
        .collect()
}

/// The movable entities of the selection on `page`, in selection order: its representations, page items and
/// structure boxes (connections and junctions are never moved), with the boxes that go with them ([`with_its_boxes`]).
pub fn selected_movable(selection: &Selection, page: &CanvasPage) -> Vec<EntityRef> {
    let movable = selection_kinds(selection, &page.tables)
        .into_iter()
        .filter(|(_, k)| matches!(k, EntityKind::Rep | EntityKind::Item | EntityKind::StructureBox))
        .map(|(e, _)| e)
        .collect();
    with_its_boxes(&page.tables, movable)
}

/// `moved` and, after them, the other boxes of each device whose interface's box on a bus-topology page it holds
/// (doc 10 §2.7): a device with several bus interfaces stands there as a box per interface, and its boxes move
/// together, as one box for such a device would. A valve terminal's box drawn as its positions brings the
/// representations seated in it along: each valve standing in a cell and the supply standing in its supply end,
/// so the terminal never moves out from under its valves.
pub fn with_its_boxes(tables: &ew_api::output::PageTables, mut moved: Vec<EntityRef>) -> Vec<EntityRef> {
    let mut held: BTreeSet<EntityRef> = moved.iter().copied().collect();
    let port_box = |r: &&ew_api::output::TableRep| r.rep_type == "topology" && r.black_box.is_some();
    let devices: BTreeSet<_> = tables
        .reps
        .iter()
        .filter(port_box)
        .filter(|r| held.contains(&EntityRef(r.id)))
        .filter_map(|r| r.device)
        .collect();
    for r in tables.reps.iter().filter(port_box) {
        if r.device.is_some_and(|d| devices.contains(&d)) && held.insert(EntityRef(r.id)) {
            moved.push(EntityRef(r.id));
        }
    }
    // The cells and supply ends of the moved terminal boxes drawn as their positions.
    let seats: Vec<[i64; 4]> = tables
        .reps
        .iter()
        .filter(|r| held.contains(&EntityRef(r.id)))
        .filter_map(|r| r.black_box.as_ref())
        .filter(|b| b.valve_terminal && !b.cells.is_empty())
        .flat_map(|b| b.cells.iter().map(|c| c.rect).chain(b.supply_end))
        .collect();
    if !seats.is_empty() {
        let inside = |p: (i64, i64), [x0, y0, x1, y1]: [i64; 4]| {
            (x0.min(x1)..=x0.max(x1)).contains(&p.0) && (y0.min(y1)..=y0.max(y1)).contains(&p.1)
        };
        for r in &tables.reps {
            // A seated valve or supply is a symbol of its own, never another box.
            if r.black_box.is_none()
                && seats.iter().any(|s| inside(r.pos, *s))
                && held.insert(EntityRef(r.id))
            {
                moved.push(EntityRef(r.id));
            }
        }
    }
    moved
}

/// The rotation and mirror of `rep.transform` that turn orientation `o` into `o + 1` (the next variant letter,
/// wrapping H to A): the first `(rotate, mirror)` in the order `(0..4, false)`, `(0..4, true)` whose composition
/// gives it.
pub fn next_variant_transform(o: u8) -> (u8, bool) {
    let target = (o + 1) % 8;
    for mirror in [false, true] {
        for rotate in 0..4 {
            if orient_then(o, rotate, mirror) == target {
                return (rotate, mirror);
            }
        }
    }
    (0, false)
}

/// The `rep.transform` command of a transform key on `reps`; `None` for a key that is no transform, or for V on
/// another number of representations than one (whose orientation is `orient`).
pub fn transform_command(key: ToolKey, reps: &[EntityRef], orient: Option<u8>) -> Option<Box<AnyCommand>> {
    if reps.is_empty() {
        return None;
    }
    let (rotate, mirror) = match key {
        ToolKey::RotateCw => (1, false),
        ToolKey::RotateCcw => (3, false),
        ToolKey::MirrorX => (0, true),
        ToolKey::MirrorY => (2, true),
        ToolKey::NextVariant if reps.len() == 1 => next_variant_transform(orient?),
        _ => return None,
    };
    let mut params = json!({
        "reps": reps.iter().map(|e| e.0.to_string()).collect::<Vec<_>>(),
        "rotate": rotate,
    });
    if mirror {
        params["mirror"] = json!(true);
    }
    Some(Box::new(AnyCommand::named::<TransformReps>(params)))
}

/// The `edit.delete` command of every entity of the selection the page tables resolve; `None` for none.
pub fn delete_command(selection: &Selection, page: &CanvasPage) -> Option<Box<AnyCommand>> {
    let targets: Vec<_> = selection_kinds(selection, &page.tables)
        .into_iter()
        .map(|(e, k)| json!({"kind": k.kind_name(), "id": e.0.to_string()}))
        .collect();
    if targets.is_empty() {
        return None;
    }
    Some(Box::new(AnyCommand::named::<DeleteSelection>(
        json!({ "targets": targets }),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_api::output::{SlotCell, TableBox, TableRep, Uuid};

    fn rep(id: u128, pos: (i64, i64), black_box: Option<TableBox>) -> TableRep {
        TableRep {
            id: Uuid::from_u128(id),
            functions: Vec::new(),
            device: Some(Uuid::from_u128(id + 1000)),
            symbol: Uuid::from_u128(1),
            symbol_key: String::new(),
            symbol_name: None,
            orient: 0,
            rep_type: "multi_line".to_owned(),
            pos,
            body: [0; 4],
            tag_at: None,
            ip: None,
            black_box,
            terminal: false,
            locked: false,
        }
    }

    /// Moving a valve terminal drawn as its positions takes the valves in its cells and the supply in its supply end
    /// with it; a symbol beside the box stays.
    #[test]
    fn a_terminal_box_moves_with_the_valves_and_supply_seated_in_it() {
        let cell = |position, x0| SlotCell {
            module: Uuid::from_u128(1010),
            position,
            rect: [x0, 0, x0 + 10, 20],
            holder: None,
            blank: false,
        };
        let terminal = TableBox {
            outline: Vec::new(),
            cps: Vec::new(),
            valve_terminal: true,
            cells: vec![cell(1, 10), cell(2, 20)],
            supply_end: Some([0, 0, 10, 20]),
            own_pins: false,
            names: Vec::new(),
            room: (0, 0),
        };
        let mut tables = crate::canvas::empty_tables("1");
        tables.reps = vec![
            rep(10, (5, 5), Some(terminal)),
            rep(11, (15, 10), None),  // a valve in cell 1
            rep(12, (25, 10), None),  // a valve in cell 2
            rep(13, (5, 10), None),   // the supply
            rep(14, (100, 10), None), // beside the box
        ];
        let moved = with_its_boxes(&tables, vec![EntityRef(Uuid::from_u128(10))]);
        let ids: Vec<u128> = moved.iter().map(|e| e.0.as_u128()).collect();
        assert_eq!(ids, vec![10, 11, 12, 13]);
        // A seated valve alone moves alone (it leaves its cell, as a drag of it means).
        let alone = with_its_boxes(&tables, vec![EntityRef(Uuid::from_u128(11))]);
        assert_eq!(alone, vec![EntityRef(Uuid::from_u128(11))]);
    }

    #[test]
    fn the_next_variant_is_reached_by_one_transform_from_every_letter() {
        for o in 0..8u8 {
            let (r, m) = next_variant_transform(o);
            assert_eq!(orient_then(o, r, m), (o + 1) % 8, "{o}");
        }
    }
}
