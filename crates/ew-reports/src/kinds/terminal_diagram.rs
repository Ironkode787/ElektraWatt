// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `terminal_diagram`: the terminal diagram of one strip (FR-REP-009; from folio 903 of the standard layout).

use ew_derive::{
    Cp, CpRef, DevicePartLines, FunctionCps, PotentialNameOf, PotentialPartition, Q, WireRecord, short_tag,
};
use ew_ids::Id;
use ew_l10n::Text;
use ew_mltext::{MlText, NaturalKey, natural_key};
use ew_schema::{Device, Endpoint, ReportBlock, ReportKind, Side};

use super::conn::{
    Bridge, Wires, bridges, device_of, end_mltext, external_of, multi_level_deck_note, terminal_state,
    terminal_wired, wires_by_cp, words_cell,
};
use crate::kind::ReportKindDef;
use crate::rowset::{Cell, CellType, ColumnDef, Row, RowId, RowKey, RowSet};

/// The terminal diagram.
///
/// The strips are the devices of the block's manual selection (`manual.include`) that have a strip aspect,
/// else every strip in natural order of its tag; one row per terminal of a strip in `(seq, ID)` order, and for a block
/// of several levels (doc 08 §6.3, FR-TRM-004) one row per level (`ew_derive::terminal_levels`): the level's designation, potential,
/// sides, bridge and state, its part and its CPs without a level on its first row.
/// Row ID: `(strip, terminal, level)`, the level being 1 for a terminal of one level.
///
/// `level` is the level of a block's row (1, 2), empty for a terminal of one level, so that a block's rows read apart
/// whatever their numbers. `strip` is the strip's tag, so that two strips' terminals of one number read apart.
/// `label` is the terminal's function text (the "1+" of the reference), and for a terminal without one what the wires
/// on its strip's field side serve: the automatic function text of the first device there that has one
/// (`ew_derive::auto_function_text`, as a PLC channel's), `group` the caption of the strip
/// group that holds its `seq`. `side1` and `side2` list what is wired to the terminal's CPs of that side
/// (a CP without a side lists on side 1): the far end of
/// each wire, an external point with where it comes from, `via` the cable and core when the wire is a core. `bridge` is the label of the bridge the terminal belongs to (`BR1`).
/// `state` is `spare`, `reserved` or `not fitted` as authored, else `used` when the terminal has a wire or
/// a bridge and `unused` otherwise (doc 08 §6.6).
///
/// Wire numbers (doc 08 §5) are not derived yet, so a target prints no number.
#[derive(Clone, Copy, Debug)]
pub struct TerminalDiagram;

impl ReportKindDef for TerminalDiagram {
    fn kind(&self) -> ReportKind {
        ReportKind::TerminalDiagram
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Connections
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("strip", CellType::Tag, text!("column-strip")).weighted(8),
            ColumnDef::new("terminal", CellType::Ident, text!("column-terminal")).weighted(7),
            ColumnDef::new("level", CellType::Ident, text!("column-level")).weighted(5),
            ColumnDef::new("label", CellType::Text, text!("column-function-text")).weighted(8),
            ColumnDef::new("group", CellType::Text, text!("column-group")).weighted(9),
            ColumnDef::new("part", CellType::Ident, text!("column-part")).weighted(11),
            ColumnDef::new("potential", CellType::Ident, text!("column-potential")).weighted(9),
            ColumnDef::new("side1", CellType::Text, text!("column-side-1-clamp-a")).weighted(21),
            ColumnDef::new("side2", CellType::Text, text!("column-side-2-clamp-b")).weighted(24),
            ColumnDef::new("bridge", CellType::Ident, text!("column-bridge")).weighted(6),
            ColumnDef::new("state", CellType::Text, text!("column-state")).weighted(7),
        ]
    }

    fn head(&self, q: &Q) -> Vec<Text> {
        multi_level_deck_note(q).into_iter().collect()
    }

    fn rows(&self, q: &Q, block: &ReportBlock) -> RowSet {
        let columns = self.columns();
        let strips = strips_of(q, block);
        let wires = Wires::of(q);
        let by_cp = wires_by_cp(&wires);
        let bridges = bridges(q);
        let partition = q.get::<PotentialPartition>(());
        let strip_sides = ew_derive::strip_sides(q);

        let mut set = RowSet::new(columns);
        for strip in strips {
            let field_on_2 = (strip_sides.get(&strip).and_then(|s| s.field_on_2()))
                .unwrap_or_else(|| ew_derive::field_side(q, strip) != Some(Side::Side1));
            let Some(strip_dev) = q.devices().get(strip) else {
                continue;
            };
            let aspect = strip_dev.aspects.strip.as_ref();
            let mut terminals: Vec<(u32, Id<Device>)> = q
                .idx()
                .terminals_of_strip(strip)
                .filter_map(|t| Some((q.devices().get(t)?.aspects.terminal.as_ref()?.seq, t)))
                .collect();
            terminals.sort_unstable();
            for (seq, t) in terminals {
                let Some(dev) = q.devices().get(t) else { continue };
                let Some(term) = dev.aspects.terminal.as_ref() else {
                    continue;
                };
                let group = aspect
                    .and_then(|a| a.groups.iter().find(|g| g.from_seq <= seq && seq <= g.to_seq))
                    .map_or(Cell::Empty, |g| Cell::Text(g.label.clone()));
                let part = q
                    .get::<DevicePartLines>(t)
                    .iter()
                    .find(|l| l.is_own())
                    .and_then(|l| l.part_number(q))
                    .map_or(Cell::Empty, |n| super::parts::part_number_cell(&n));

                let cps: Vec<(CpRef, Cp)> = q
                    .idx()
                    .functions_of_device(t)
                    .flat_map(|f| {
                        q.get::<FunctionCps>(f)
                            .iter()
                            .map(|c| (CpRef::new(f, c.idx), c.clone()))
                            .collect::<Vec<_>>()
                    })
                    .collect();
                for (n, level) in ew_derive::terminal_levels(q, t).into_iter().enumerate() {
                    let first = n == 0;
                    // The CPs of this row: the level's, and on the first row those without a level.
                    let here: Vec<&(CpRef, Cp)> = cps
                        .iter()
                        .filter(|(_, c)| level.is_none() || c.level == level || (first && c.level.is_none()))
                        .collect();
                    let (mut side1, mut side2) = (Vec::new(), Vec::new());
                    let mut potential = Cell::Empty;
                    let mut text = dev.function_text.clone();
                    for (r, cp) in &here {
                        if potential == Cell::Empty
                            && let Some(p) = partition.potential_at(r.key())
                        {
                            potential = Cell::Ident(q.get::<PotentialNameOf>(p.id).name.text.clone());
                        }
                        let Some(recs) = by_cp.get(r) else { continue };
                        // A CP whose part and definition give it no side lists on side 1, never nowhere.
                        let target = match cp.side {
                            Some(Side::Side2) => &mut side2,
                            _ => &mut side1,
                        };
                        let on_field = matches!(cp.side, Some(Side::Side2)) == field_on_2;
                        for rec in recs {
                            target.push(target_text(q, rec, *r));
                            if text.is_empty() && on_field {
                                text = served_text(q, rec, *r);
                            }
                        }
                    }
                    let bridge = bridges
                        .iter()
                        .find(|b| b.terminals.contains(&t) && (level.is_none() || bridged_at(q, b, &here)));
                    let wired = match level {
                        None => terminal_wired(q, t, &by_cp),
                        Some(_) => here.iter().any(|(r, _)| by_cp.contains_key(r)),
                    };
                    let state = terminal_state(&dev.state, wired, bridge.is_some());
                    let mut r = Row::data(
                        RowId(vec![
                            RowKey::Entity(strip.as_uuid()),
                            RowKey::Entity(t.as_uuid()),
                            RowKey::Index(level.map_or(1, u32::from)),
                        ]),
                        vec![
                            Cell::Tag(strip),
                            Cell::Ident(term.level_designation(level).as_str().to_owned()),
                            level.map_or(Cell::Empty, |l| Cell::Ident(l.to_string())),
                            if text.is_empty() {
                                Cell::Empty
                            } else {
                                Cell::Text(text)
                            },
                            group.clone(),
                            // The block's one part, on its first row.
                            if first { part.clone() } else { Cell::Empty },
                            potential,
                            text_cell_ml(side1),
                            text_cell_ml(side2),
                            // A terminal a bridge passes says so: "BR3 passes" (doc 08 §6.5).
                            match (bridge, bridges.iter().find(|b| b.passed.contains(&t))) {
                                (Some(b), _) => Cell::Ident(b.label.clone()),
                                (None, Some(b)) => words_cell(&text!("cell-bridge-passes", b.label.clone())),
                                (None, None) => Cell::Empty,
                            },
                            words_cell(&state.words()),
                        ],
                    );
                    r.sources = vec![t.cast(), strip.cast()];
                    set.rows.push(r);
                }
            }
        }
        set
    }
}

/// Whether one of the connections of bridge `b` ends at one of the CPs `here`.
fn bridged_at(q: &Q, b: &Bridge, here: &[&(CpRef, Cp)]) -> bool {
    let connections = q.connections();
    b.connections.iter().filter_map(|c| connections.get(*c)).any(|c| {
        [&c.a, &c.b].into_iter().any(|e| match e {
            Endpoint::Cp(f, i) => here.iter().any(|(r, _)| *r == CpRef::new(*f, *i)),
            _ => false,
        })
    })
}

/// The strips of a block: the strip devices of its manual selection, else all strips by natural tag (shared with
/// `terminal_overview`).
pub(super) fn strips_of(q: &Q, block: &ReportBlock) -> Vec<Id<Device>> {
    let is_strip = |d: Id<Device>| q.devices().get(d).is_some_and(|d| d.aspects.strip.is_some());
    let selected: Vec<Id<Device>> = block
        .manual
        .include
        .as_slice()
        .iter()
        .map(|a| Id::<Device>::from_uuid(a.as_uuid()))
        .filter(|d| is_strip(*d))
        .collect();
    let mut strips = if selected.is_empty() {
        q.devices().ids().filter(|d| is_strip(*d)).collect()
    } else {
        selected
    };
    let mut keyed: Vec<(NaturalKey, Id<Device>)> = strips
        .drain(..)
        .map(|s| (natural_key(&short_tag(q, s)), s))
        .collect();
    keyed.sort();
    keyed.dedup();
    keyed.into_iter().map(|(_, s)| s).collect()
}

/// The function text of the device the wire `rec` ending at `at` leads to; empty for another terminal and an end on no
/// device.
fn served_text(q: &Q, rec: &WireRecord, at: CpRef) -> MlText {
    (rec.wire.ends.iter())
        .find(|e| e.cp != at)
        .and_then(|e| device_of(q, e.cp.function))
        .filter(|d| (q.devices().get(*d)).is_some_and(|d| d.aspects.terminal.is_none()))
        .map(|d| ew_derive::auto_function_text(q, d))
        .unwrap_or_default()
}

/// What the wire `rec` ending at `at` leads to: the far end, an external point with where it comes from ("ext. L1
/// (+Supply / -X0)"), and the cable and core when it is a core.
fn target_text(q: &Q, rec: &WireRecord, at: CpRef) -> MlText {
    let far = rec
        .wire
        .ends
        .iter()
        .find(|e| e.cp != at)
        .or_else(|| rec.wire.ends.first());
    let mut text = far
        .map(|e| end_mltext(q, e))
        .unwrap_or_else(|| MlText::neutral(""));
    if let Some(from) = far.and_then(|e| external_of(q, e.cp.function)) {
        text = ew_derive::map_ml(&text, |s| format!("{s} ({from})"));
    }
    if let Some(core) = rec.wire.core.and_then(|c| q.conductors().get(c)) {
        let via = format!(" via {} {}", short_tag(q, core.cable), core.core.as_str());
        ew_derive::map_ml(&text, |s| format!("{s}{via}"))
    } else {
        text
    }
}

fn text_cell_ml(items: Vec<MlText>) -> Cell {
    if items.is_empty() {
        return Cell::Empty;
    }
    if items.iter().all(|m| m.as_neutral().is_some()) {
        let joined: Vec<&str> = items.iter().filter_map(|m| m.as_neutral()).collect();
        return Cell::Text(MlText::neutral(&joined.join(", ")));
    }
    let mut langs = std::collections::BTreeSet::new();
    for m in &items {
        langs.extend(m.languages().cloned());
    }
    Cell::Text(MlText::from_langs(langs.into_iter().map(|lang| {
        let joined: Vec<&str> = items.iter().map(|m| ew_derive::text_in(m, Some(&lang))).collect();
        (lang, joined.join(", "))
    })))
}
