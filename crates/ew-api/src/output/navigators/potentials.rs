// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Potentials navigator (doc 16 §5.2): the potential overview's rows with the wire rows that carry each potential.
//!
//! Not here: the wire rows themselves (`connections.rs`); a potential's highlight (`highlight.rs`).

use std::collections::BTreeMap;

use ew_derive::{CpRef, Q};
use ew_ids::Id;

use super::connections::{push_wire_row, wire_list_rows};
use super::{Builder, NavOpen, NavRole, cell_of, folio_pages, row_entity, row_segment};
use super::{plain, plains};
use crate::output::potential_edit::{DefineAt, id_of_potential};

/// Potentials: the potential overview's rows, each with the physical-wire rows of the wire list whose potential
/// cell names it (a bond wire's `A ⇄ B` names both). When multiple potentials share one name (for example on opposite
/// sides of a switching device), each row's `meta` states where it is defined or originates (`<device>:<cp> · <page>`).
pub(super) fn potentials_table(q: &Q, b: &mut Builder) {
    let Some(set) = ew_reports::project_rows(q, &ew_schema::ReportKind::PotentialOverview, None) else {
        return;
    };
    let wires = wire_list_rows(q);
    let pages = folio_pages(q);
    let partition = q.get::<ew_derive::PotentialPartition>(());
    let mut name_counts: BTreeMap<String, usize> = BTreeMap::new();
    for (i, r) in set.rows.iter().enumerate() {
        if r.kind != ew_reports::RowKind::Data {
            continue;
        }
        let bond =
            r.id.0
                .iter()
                .any(|k| matches!(k, ew_reports::RowKey::Name(n) if n == "bond"));
        if bond {
            continue;
        }
        let texts = ew_reports::csv::window_texts(q, &set, i);
        let name = cell_of(&set, &texts, "potential").to_owned();
        *name_counts.entry(name).or_insert(0) += 1;
    }
    for (i, r) in set.rows.iter().enumerate() {
        if r.kind != ew_reports::RowKind::Data {
            continue;
        }
        let Some(record) = row_entity(&r.id, 0) else {
            continue;
        };
        let texts = ew_reports::csv::window_texts(q, &set, i);
        let name = cell_of(&set, &texts, "potential").to_owned();
        let bond =
            r.id.0
                .iter()
                .any(|k| matches!(k, ew_reports::RowKey::Name(n) if n == "bond"));
        let mut facets = vec![("kind".to_owned(), "potential".to_owned())];
        let first = cell_of(&set, &texts, "pages")
            .split([',', '\u{2013}'])
            .map(str::trim)
            .find(|s| !s.is_empty())
            .map(str::to_owned);
        if !bond {
            facets.push(("potential".to_owned(), name.to_lowercase()));
        }
        if let Some(f) = &first {
            facets.push(("page".to_owned(), f.to_lowercase()));
        }
        let segment = format!("potential:{}", row_segment(&r.id));
        let n = b.push(
            None,
            NavRole::Potential,
            &segment,
            plain(name.clone()),
            Vec::new(),
            vec![record],
            Vec::new(),
            Some(plains(texts)),
            facets,
        );
        // The overview's row entity: the bond, the potential's definition, or (a potential without one) its CP.
        let (kind, potential_id) = if bond {
            ("bond", None)
        } else if q.potential_defs().contains(Id::from_uuid(record)) {
            (
                "potential_def",
                Some(ew_derive::PotentialId::Def(Id::from_uuid(record))),
            )
        } else {
            ("cp", Some(ew_derive::PotentialId::Cp(Id::from_uuid(record))))
        };
        b.nodes[n as usize].kinds = vec![kind.to_owned()];
        let cp = if kind == "cp" {
            partition
                .potentials()
                .flat_map(|p| p.cps.iter())
                .find(|cp| cp.id().as_uuid() == record)
                .copied()
        } else {
            None
        };
        if cp.is_some() {
            b.nodes[n as usize].define_at =
                potential_id.and_then(|id| DefineAt::of(q, id, id_of_potential(id)));
        }
        if !bond && name_counts.get(&name).copied().unwrap_or(0) > 1 {
            let def_ep = (kind == "potential_def")
                .then(|| q.potential_defs().get(Id::from_uuid(record)))
                .flatten()
                .map(|d| &d.at);
            let origin_cp = cp.or_else(|| match def_ep {
                Some(ew_schema::Endpoint::Cp(func, idx)) => Some(CpRef::new(*func, *idx)),
                _ => None,
            });
            let origin = origin_cp.map(|c| ew_derive::cp_text(q, c));
            let first_page = first.clone().or_else(|| {
                origin_cp
                    .and_then(|c| {
                        q.reps()
                            .iter()
                            .find(|(_, r)| r.functions.contains(&c.function))
                            .and_then(|(_, r)| q.pages().get(r.page))
                            .map(|p| ew_derive::folio_label(p))
                    })
                    .or_else(|| match def_ep {
                        Some(ew_schema::Endpoint::Junction(j)) => q
                            .junctions()
                            .get(*j)
                            .and_then(|jn| q.pages().get(jn.page))
                            .map(|p| ew_derive::folio_label(p)),
                        _ => None,
                    })
            });
            let suffix = match (origin, first_page) {
                (Some(o), Some(p)) => Some(format!("{o} · {p}")),
                (Some(o), None) => Some(o),
                (None, Some(p)) => Some(p),
                (None, None) => None,
            };
            b.nodes[n as usize].meta = suffix.map(plain);
        }
        b.nodes[n as usize].open = first.and_then(|f| pages.get(&f)).map(|p| NavOpen {
            page: *p,
            select: Vec::new(),
            pin: None,
        });
        let Some(pid) = potential_id else {
            continue;
        };
        for w in wires.iter().filter(|w| !w.bridge && w.potentials.contains(&pid)) {
            push_wire_row(b, n, w, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::navigators::Builder;
    use ew_ids::Uuid;
    use ew_schema::{Project, Record};
    use serde_json::json;

    fn uid(n: u128) -> String {
        Uuid::from_u128(n).hyphenated().to_string()
    }

    #[test]
    fn duplicate_potentials_across_switch_are_distinguished_by_origin_and_page() {
        let starter: Vec<ew_schema::LibDocument> = ew_library::starter::items()
            .iter()
            .filter_map(|i| ew_schema::LibDocument::from_json(i.json).ok())
            .collect();
        let fn_def_id = starter
            .iter()
            .find_map(|d| match d {
                ew_schema::LibDocument::Fndef(f)
                    if f.item
                        .meta
                        .key
                        .as_ref()
                        .is_some_and(|k| k.as_str() == "ew.fn.contact-no") =>
                {
                    Some(f.id.as_uuid().to_string())
                }
                _ => None,
            })
            .expect("ew.fn.contact-no");
        let sym_id = starter
            .iter()
            .find_map(|d| match d {
                ew_schema::LibDocument::Symbol(s)
                    if s.item
                        .meta
                        .key
                        .as_ref()
                        .is_some_and(|k| k.as_str() == "ew.gen.blackbox@qet10") =>
                {
                    Some(s.id.as_uuid().to_string())
                }
                _ => None,
            })
            .expect("ew.gen.blackbox@qet10");
        let project: Project = serde_json::from_value(json!({
            "id": uid(1),
            "derivation_profile": "2027.1",
        }))
        .unwrap();
        let step = 7_937_500_i64 / 3;
        let records: Vec<Record> = vec![
            serde_json::from_value(json!({
                "$k": "page",
                "id": uid(10),
                "kind": "multi_line",
                "folio": { "number": 101 },
                "title": { "en": "Main power" },
                "grid": { "num": 7_937_500, "den": 3 }
            }))
            .unwrap(),
            serde_json::from_value(json!({
                "$k": "device",
                "id": uid(20),
                "tag": { "letter": "Q", "counter": 1 }
            }))
            .unwrap(),
            serde_json::from_value(json!({
                "$k": "function",
                "id": uid(40),
                "device": uid(20),
                "def": fn_def_id,
                "role": "main",
                "cp_overrides": [
                    { "idx": 0, "designation": "1" },
                    { "idx": 1, "designation": "2" }
                ]
            }))
            .unwrap(),
            serde_json::from_value(json!({
                "$k": "representation",
                "id": uid(50),
                "functions": [uid(40)],
                "page": uid(10),
                "symbol": sym_id,
                "pos": [10 * step, 10 * step],
                "rep_type": "multi_line",
                "box": {
                    "outline": [[0, 0], [4 * step, 0], [4 * step, 4 * step], [0, 4 * step]],
                    "cps": [
                        { "idx": 0, "pos": [2 * step, 0], "dir": "up" },
                        { "idx": 1, "pos": [2 * step, 4 * step], "dir": "down" }
                    ]
                }
            }))
            .unwrap(),
            serde_json::from_value(json!({
                "$k": "device",
                "id": uid(21),
                "tag": { "letter": "G", "counter": 1 }
            }))
            .unwrap(),
            serde_json::from_value(json!({
                "$k": "function",
                "id": uid(41),
                "device": uid(21),
                "def": fn_def_id,
                "role": "main",
                "cp_overrides": [
                    { "idx": 0, "designation": "L3" },
                    { "idx": 1, "designation": "24V" }
                ]
            }))
            .unwrap(),
            serde_json::from_value(json!({
                "$k": "representation",
                "id": uid(51),
                "functions": [uid(41)],
                "page": uid(10),
                "symbol": sym_id,
                "pos": [20 * step, 10 * step],
                "rep_type": "multi_line",
                "box": {
                    "outline": [[0, 0], [4 * step, 0], [4 * step, 4 * step], [0, 4 * step]],
                    "cps": [
                        { "idx": 0, "pos": [2 * step, 0], "dir": "up" },
                        { "idx": 1, "pos": [2 * step, 4 * step], "dir": "down" }
                    ]
                }
            }))
            .unwrap(),
            // Upstream L3 at -101G1:L3 (CP 0) and downstream L3 at switch output -101Q1:2 (CP 1).
            serde_json::from_value(json!({
                "$k": "potential_def",
                "id": uid(60),
                "at": { "cp": [uid(41), 0] },
                "name": "L3",
                "ptype": "l3"
            }))
            .unwrap(),
            serde_json::from_value(json!({
                "$k": "potential_def",
                "id": uid(61),
                "at": { "cp": [uid(40), 1] },
                "name": "L3",
                "ptype": "l3"
            }))
            .unwrap(),
            // Unique 24V potential should keep meta = None.
            serde_json::from_value(json!({
                "$k": "potential_def",
                "id": uid(62),
                "at": { "cp": [uid(41), 1] },
                "name": "24V",
                "ptype": "l_plus"
            }))
            .unwrap(),
        ];
        let m = ew_model::Model::from_records(project, records, starter).unwrap();
        let q = Q::new(&m);
        let mut b = Builder {
            nodes: Vec::new(),
            keys: std::collections::BTreeSet::new(),
            export: true,
            point_lengths: true,
        };
        potentials_table(&q, &mut b);
        let l3_nodes: Vec<_> = b
            .nodes
            .iter()
            .filter(|n| n.role == NavRole::Potential && n.label.english() == "L3")
            .collect();
        assert_eq!(l3_nodes.len(), 2, "expected two isolated L3 rows: {:?}", b.nodes);
        let metas: Vec<String> = l3_nodes
            .iter()
            .map(|n| {
                n.meta
                    .as_ref()
                    .expect("duplicate potential has distinguishing meta")
                    .english()
            })
            .collect();
        let g1_l3 = ew_derive::cp_text(&q, CpRef::new(Id::from_uuid(Uuid::from_u128(41)), 0));
        let q1_2 = ew_derive::cp_text(&q, CpRef::new(Id::from_uuid(Uuid::from_u128(40)), 1));
        assert_ne!(metas[0], metas[1], "meta must distinguish the two L3 potentials");
        assert!(
            metas.iter().any(|m| m.contains(&g1_l3) && m.contains("101")),
            "upstream L3 meta: {metas:?}"
        );
        assert!(
            metas.iter().any(|m| m.contains(&q1_2) && m.contains("101")),
            "downstream L3 meta: {metas:?}"
        );
        let v24 = b
            .nodes
            .iter()
            .find(|n| n.role == NavRole::Potential && n.label.english() == "24V")
            .expect("24V row");
        assert!(
            v24.meta.is_none(),
            "unique potential keeps no meta: {:?}",
            v24.meta
        );
    }
}
