// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The columns a list prints (doc 09 §3.8): what its page shows and what Export list… and the package write of it.

use ew_mltext::MlText;
use ew_schema::{ReportColumn, ReportKind};

use crate::kind::Registry;
use crate::rowset::{Cell, RowKind, RowSet};

/// One printed column: its column in the row set, its width and its heading.
pub type Printed<'s> = (usize, u32, &'s MlText);

/// The columns of `set` a list prints: the block's own `own`, those the rows have, in its order, each with its width
/// and its heading or the kind's; else the columns its kind `kind` prints ([`crate::ReportKindDef::printed`]), else
/// every column of the rows that is not only offered ([`crate::ColumnDef::offered`]). A key of an earlier version of
/// the kind is read as the column it became
/// (`ColumnDef::former`); several former keys of one column print it once, as wide as they were together.
pub fn printed<'s>(own: &'s [ReportColumn], kind: Option<&ReportKind>, set: &'s RowSet) -> Vec<Printed<'s>> {
    if !own.is_empty() {
        return own.iter().fold(Vec::new(), |mut out, c| {
            let Some(i) = set.column(&c.key) else {
                return out;
            };
            // A heading of one's own stays where one key became one column; keys that became one take its heading.
            let merged = set.columns[i].key != c.key && set.columns[i].former.len() > 1;
            let heading = if c.heading.is_empty() || merged {
                &set.columns[i].label
            } else {
                &c.heading
            };
            match out.iter_mut().find(|(at, _, _)| *at == i) {
                Some((_, weight, _)) => *weight = weight.saturating_add(c.weight),
                None => out.push((i, c.weight, heading)),
            }
            out
        });
    }
    match kind
        .and_then(|k| Registry::builtin().get(k))
        .and_then(|k| k.printed())
    {
        Some(keys) => keys
            .iter()
            .filter_map(|key| {
                let i = set.column(key)?;
                Some((i, set.columns[i].weight, &set.columns[i].label))
            })
            .collect(),
        None => set
            .columns
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.offered)
            .map(|(i, c)| (i, c.weight, &c.label))
            .collect(),
    }
}

/// The columns of `set` a list's file carries (Export list…, the package's lists): the ones it prints ([`printed`]),
/// then each its kind files beside them that they lack ([`crate::ReportKindDef::filed`]).
pub fn in_file<'s>(own: &'s [ReportColumn], kind: Option<&ReportKind>, set: &'s RowSet) -> Vec<Printed<'s>> {
    let mut out = printed(own, kind, set);
    let filed = kind
        .and_then(|k| Registry::builtin().get(k))
        .map_or(&[][..], |k| k.filed());
    for key in filed {
        if let Some(i) = set.column(key)
            && !out.iter().any(|(at, _, _)| *at == i)
        {
            out.push((i, set.columns[i].weight, &set.columns[i].label));
        }
    }
    out
}

/// `set` with the columns chosen for the list alone (`own`, [`printed`]), under their headings, and the Covers of the
/// parts list's assembly mode, which no list can choose; `set` as it is where none are chosen.
pub fn chosen_columns(own: &[ReportColumn], mut set: RowSet) -> RowSet {
    if own.is_empty() {
        return set;
    }
    let mut chosen: Vec<(usize, MlText)> = (printed(own, None, &set).into_iter())
        .map(|(i, _, heading)| (i, heading.clone()))
        .collect();
    if let Some(i) = set.column("covers")
        && !chosen.iter().any(|(at, _)| *at == i)
    {
        chosen.push((i, set.columns[i].label.clone()));
    }
    for row in &mut set.rows {
        let cells = std::mem::take(&mut row.cells);
        // A heading's words stand in its first cell and lead the row.
        row.cells = (chosen.iter().enumerate())
            .map(|(n, (i, _))| match (row.kind, n) {
                (RowKind::Data, _) => cells.get(*i).cloned().unwrap_or(Cell::Empty),
                (_, 0) => cells.first().cloned().unwrap_or(Cell::Empty),
                _ => Cell::Empty,
            })
            .collect();
        row.links.clear();
    }
    set.columns = (chosen.into_iter())
        .map(|(i, label)| {
            let mut c = set.columns[i].clone();
            c.label = label;
            c
        })
        .collect();
    set
}
