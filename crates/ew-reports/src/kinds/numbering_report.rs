// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `numbering_report`: frozen tags with their rule-derived values and the wires' numbers of their own with the
//! wires' ends (FR-REP-022, FR-NUM-022, doc 08 §5.5, doc 09 §2.4).

use ew_derive::{Q, WireRecordSet, cp_label_from, rule_product};
use ew_ids::Id;
use ew_l10n::Text;
use ew_mltext::NaturalKey;
use ew_schema::{Device, ReportBlock, ReportKind};

use super::conn::{tag_key, words_cell};
use crate::kind::ReportKindDef;
use crate::rowset::{Cell, CellType, ColumnDef, Row, RowId, RowSet};

/// The numbering report.
///
/// One row per **frozen tag** (`TagSpec.frozen`, doc 03 §8.5) in natural order of the device's full tag,
/// then one row per **wire number of one's own** (`NumberSpec::Frozen` on a wire's carrier, doc 08 §5.5) in the
/// order of the wires. `item` is the device tag, or a wire's two ends (From, then To); `kind` `tag` or `wire
/// number`; `frozen` the frozen text. For a tag, `rule` is the value the active scheme derives when the frozen value
/// is left out (`ew_derive::rule_product`, "?" where the scheme cannot derive one) and `status` `deviates` or
/// `matches` (EW-NUM-001 reports the tags that deviate). A wire's number of its own is no deviation from anything
/// (a wire's number is given once and stored, not derived): its `rule` and `status` are empty.
#[derive(Clone, Copy, Debug)]
pub struct NumberingReport;

impl ReportKindDef for NumberingReport {
    fn kind(&self) -> ReportKind {
        ReportKind::NumberingReport
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Project
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("item", CellType::Tag, text!("column-item")).weighted(15),
            ColumnDef::new("kind", CellType::Text, text!("column-kind")).weighted(10),
            ColumnDef::new("frozen", CellType::Ident, text!("column-frozen")).weighted(12),
            ColumnDef::new("rule", CellType::Ident, text!("column-rule-value")).weighted(12),
            ColumnDef::new("status", CellType::Text, text!("column-status")).weighted(10),
        ]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());
        let mut tags: Vec<(NaturalKey, Id<Device>, String)> = q
            .devices()
            .iter()
            .filter_map(|(id, d)| {
                d.tag
                    .frozen
                    .as_ref()
                    .map(|f| (tag_key(q, id), id, f.text.as_str().to_owned()))
            })
            .collect();
        tags.sort();
        for (_, id, frozen) in tags {
            let rule = rule_product(q, id).map(|(p, _)| p).unwrap_or_default();
            set.rows.push(row(
                RowId::entity(id),
                Cell::Tag(id),
                text!("cell-item-tag"),
                &frozen,
                &rule,
            ));
        }
        let records = q.get::<WireRecordSet>(());
        for r in records.iter() {
            let Some(frozen) = q.connections().get(r.wire.id).and_then(|c| match &c.number {
                ew_schema::NumberSpec::Frozen(t) => Some(t.as_str().to_owned()),
                _ => None,
            }) else {
                continue;
            };
            let ends = format!(
                "{} – {}",
                cp_label_from(q, r.wire.ends[0].cp, Some(r.wire.ends[1].cp)),
                cp_label_from(q, r.wire.ends[1].cp, Some(r.wire.ends[0].cp))
            );
            set.rows.push(Row::data(
                RowId::entity(r.wire.id),
                vec![
                    Cell::Ident(ends),
                    words_cell(&text!("cell-item-wire-number")),
                    Cell::Ident(frozen),
                    Cell::Empty,
                    Cell::Empty,
                ],
            ));
        }
        set
    }
}

/// `kind` is the item's kind in words.
fn row(id: RowId, item: Cell, kind: Text, frozen: &str, rule: &str) -> Row {
    let status = if frozen == rule {
        words_cell(&text!("cell-matches"))
    } else {
        words_cell(&text!("cell-deviates"))
    };
    Row::data(
        id,
        vec![
            item,
            words_cell(&kind),
            Cell::Ident(frozen.to_owned()),
            if rule.is_empty() {
                Cell::Empty
            } else {
                Cell::Ident(rule.to_owned())
            },
            status,
        ],
    )
}
