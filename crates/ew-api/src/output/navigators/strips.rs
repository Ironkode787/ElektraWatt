// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Terminal strips navigator (doc 16 §5.2): each strip's terminals in mounting order with the accessories between them.
//!
//! Not here: the strip editor's columns (`columns.rs`) and its edits (`output/strip_edit.rs`); cables (`cables.rs`).

use std::collections::BTreeMap;

use ew_derive::Q;
use ew_ids::{Id, Uuid};
use ew_mltext::{NaturalKey, natural_key};
use ew_schema::{Device, DeviceState};

use super::{
    Builder, NavRole, base_facets, cell_of, device_drawables, folios, report_cells, row_entity, state_word,
};
use super::{plain, plains};
use crate::Text;
use ew_derive::{list_tag, short_tag};

/// The strips of the project in natural tag order.
pub(crate) fn strips(q: &Q) -> Vec<Id<Device>> {
    let mut v: Vec<(NaturalKey, Id<Device>)> = q
        .devices()
        .ids()
        .filter(|d| q.devices().get(*d).is_some_and(|x| x.aspects.strip.is_some()))
        .map(|d| (natural_key(&short_tag(q, d)), d))
        .collect();
    v.sort();
    v.into_iter().map(|(_, d)| d).collect()
}

/// Terminal strips: strip → its rows in mounting order: the accessories placed before the
/// first terminal, then each terminal (from the strip's terminal diagram) followed by the accessories placed after it.
/// The table has a leading `strip` column, `pos` (the terminal's `seq`, an accessory's `<after_seq>.<k>`) and
/// `bridge_part` (the part number of the row's bridge: a level's own). Every node of a strip carries the facet `strip` (the
/// case-folded strip tag). The Strip column names the strip as a list of the whole project does (doc 09 §3.6).
pub(super) fn strips_table(q: &Q, b: &mut Builder) {
    let folios = folios(q);
    // The bridge parts by the bridge's label (`BR1`, as the Bridge cell names it): the part number of the group's part,
    // when it has one. A row's Bridge part is its Bridge's, so a block's level the bridge does not reach shows none.
    let bridge_parts: BTreeMap<String, String> = (ew_derive::bridge_groups(q).into_iter())
        .filter_map(|(label, _, g)| Some((label, ew_derive::printed_number(q, g.part.as_ref()?))))
        .collect();
    let heading = ew_derive::project_heading(q);
    for strip in strips(q) {
        let Some(set) =
            ew_reports::project_rows(q, &ew_schema::ReportKind::TerminalDiagram, Some(strip.as_uuid()))
        else {
            continue;
        };
        let tag = short_tag(q, strip);
        let listed = list_tag(q, strip, None, &heading);
        let strip_facet = ("strip".to_owned(), tag.to_lowercase());
        let mut terminals = Vec::new();
        for (i, r) in set.rows.iter().enumerate() {
            if r.kind != ew_reports::RowKind::Data {
                continue;
            }
            let Some(t) = row_entity(&r.id, 1) else { continue };
            terminals.push((i, t));
        }
        let spare = |t: Uuid| {
            q.devices()
                .get(Id::from_uuid(t))
                .is_some_and(|d| d.state == DeviceState::Spare)
        };
        let n_spare = terminals.iter().filter(|(_, t)| spare(*t)).count();
        let drawables = device_drawables(q, &folios, strip);
        // The strip's own drawables are its strip segments.
        let strip_drawn = !drawables.is_empty();
        let mut badges = Vec::new();
        if n_spare > 0 {
            badges.push(format!("{n_spare} spare"));
        }
        let mut facets = base_facets(NavRole::Strip, &drawables);
        facets.push(strip_facet.clone());
        let snode = b.push(
            None,
            NavRole::Strip,
            &format!("strip:{}", strip.as_uuid()),
            plain(tag.clone()),
            badges,
            vec![strip.as_uuid()],
            drawables,
            None,
            facets,
        );
        // The accessories in (after_seq, list index) order, each with its `pos` and the index of the terminal
        // it follows (`None`: before the first terminal).
        let seqs: Vec<u32> = terminals
            .iter()
            .map(|(_, t)| {
                q.devices()
                    .get(Id::from_uuid(*t))
                    .and_then(|d| d.aspects.terminal.as_ref())
                    .map_or(0, |a| a.seq)
            })
            .collect();
        let accessories = accessory_rows(q, strip, &seqs);
        let mut next_accessory = 0;
        let mut push_accessories = |b: &mut Builder, after: Option<usize>| {
            while let Some(a) = accessories.get(next_accessory)
                && a.after == after
            {
                let mut cells = vec![
                    plain(listed.clone()),
                    plain(a.pos.clone()),
                    plain(""),
                    plain(""),
                    a.word.clone(),
                ];
                cells.extend(plains(vec![
                    String::new(),
                    a.part.clone(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                ]));
                let mut facets = vec![("kind".to_owned(), "accessory".to_owned()), strip_facet.clone()];
                if !a.part.is_empty() {
                    facets.push(("part".to_owned(), a.part.to_lowercase()));
                }
                b.push(
                    Some(snode),
                    NavRole::Accessory,
                    &format!("accessory:{}", a.index),
                    a.word.clone(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Some(cells),
                    facets,
                );
                next_accessory += 1;
            }
        };
        push_accessories(b, None);
        let derived = derived_rows(q, strip, &terminal_ids(&terminals));
        let push_derived = |b: &mut Builder, after: Option<usize>| {
            for (n, d) in derived.iter().enumerate().filter(|(_, d)| d.after == after) {
                let mut cells = vec![
                    plain(listed.clone()),
                    plain(""),
                    plain(""),
                    plain(""),
                    d.word.clone(),
                ];
                let with = if d.left_off {
                    text!("strips-left-off")
                } else {
                    d.with.clone()
                };
                cells.extend(vec![plain(""), plain(d.part.clone()), with]);
                cells.extend(plains(vec![String::new(); 5]));
                let mut facets = vec![
                    ("kind".to_owned(), "accessory".to_owned()),
                    ("derived".to_owned(), String::new()),
                    strip_facet.clone(),
                ];
                if d.left_off {
                    facets.push(("left_off".to_owned(), String::new()));
                }
                if !d.part.is_empty() {
                    facets.push(("part".to_owned(), d.part.to_lowercase()));
                }
                b.push(
                    Some(snode),
                    NavRole::Accessory,
                    &format!("derived:{}:{n}", d.of),
                    d.word.clone(),
                    if d.left_off {
                        vec!["left off".to_owned()]
                    } else {
                        Vec::new()
                    },
                    Vec::new(),
                    Vec::new(),
                    Some(cells),
                    facets,
                );
            }
        };
        push_derived(b, None);
        // `bridge_part` follows `bridge`; the list's `strip` cell is the row's first already, and what the list only
        // offers is no column here (`columns.rs`).
        let bridge_part_at = set.column("bridge").map_or(usize::MAX, |c| c + 1);
        let strip_at = set.column("strip");
        // A block's rows: the Terminal cell is the level's number, the Level cell which level of the block it is (empty
        // for a terminal of one level); Pos and Part stand on its first row only.
        let level_at = set.column("level");
        let part_at = set.column("part");
        for (k, (i, t)) in terminals.into_iter().enumerate() {
            let texts = ew_reports::csv::window_texts(q, &set, i);
            let id: Id<Device> = Id::from_uuid(t);
            // A row of a block of two levels is that level: it selects
            // the symbol of its level, and a level from 2 has a key of its own.
            let level = level_at
                .and_then(|c| texts.get(c))
                .and_then(|l| l.parse::<u8>().ok());
            let mut drawables = device_drawables(q, &folios, id);
            let drawn = !drawables.is_empty();
            if let Some(l) = level {
                drawables.retain(|d| {
                    q.reps()
                        .get(Id::from_uuid(d.record))
                        .is_none_or(|r| ew_derive::rep_level(q, r).unwrap_or(1) == l)
                });
            }
            let used = crate::output::properties::variant_use(q, id);
            let mut facets = base_facets(NavRole::Terminal, &drawables);
            facets.push(strip_facet.clone());
            let mut badges = Vec::new();
            // A terminal with no representation of its own on a strip that no strip segment draws is unplaced
            // (a strip's segments draw all its terminals).
            if !drawn && !strip_drawn {
                badges.push("unplaced".to_owned());
                facets.push(("unplaced".to_owned(), String::new()));
            }
            // A terminal whose part has variants: its Part cell chooses the variant.
            if used.is_some() {
                facets.push(("variants".to_owned(), String::new()));
            }
            if let Some(d) = q.devices().get(id) {
                if d.state == DeviceState::Spare {
                    badges.push("spare".to_owned());
                }
                facets.push(("state".to_owned(), state_word(&d.state).to_owned()));
            }
            let potential = cell_of(&set, &texts, "potential");
            if !potential.is_empty() {
                facets.push(("potential".to_owned(), potential.to_lowercase()));
            }
            let part = cell_of(&set, &texts, "part");
            if !part.is_empty() {
                facets.push(("part".to_owned(), part.to_lowercase()));
            }
            let label = cell_of(&set, &texts, "terminal").to_owned();
            let further = level.is_some_and(|l| l >= 2);
            let pos = if further {
                String::new()
            } else {
                seqs[k].to_string()
            };
            let mut cells = vec![plain(listed.clone()), plain(pos)];
            let bridge_part = plain(
                (bridge_parts.get(cell_of(&set, &texts, "bridge")))
                    .cloned()
                    .unwrap_or_default(),
            );
            let n = texts.len();
            for (c, text) in report_cells(q, &set, i, &["state"]).into_iter().enumerate() {
                if c == bridge_part_at {
                    cells.push(bridge_part.clone());
                }
                if further && Some(c) == part_at {
                    cells.push(plain(String::new()));
                } else if Some(c) != strip_at && !set.columns[c].offered {
                    cells.push(text);
                }
            }
            if bridge_part_at >= n {
                cells.push(bridge_part);
            }
            let key = match level.filter(|l| *l >= 2) {
                Some(l) => format!("terminal:{t}:{l}"),
                None => format!("terminal:{t}"),
            };
            b.push(
                Some(snode),
                NavRole::Terminal,
                &key,
                plain(label),
                badges,
                vec![t],
                drawables,
                Some(cells),
                facets,
            );
            push_accessories(b, Some(k));
            push_derived(b, Some(k));
        }
    }
}

/// The terminal devices of a strip's rows, in mounting order.
fn terminal_ids(terminals: &[(usize, Uuid)]) -> Vec<Uuid> {
    terminals.iter().map(|(_, t)| *t).collect()
}

/// One row of what a strip's terminals' parts bring with them (doc 07 §2.5): an end bracket before the first terminal
/// and after the last, an end plate after the last terminal whose part names it, and one the strip left off.
struct DerivedRow {
    /// The accessory copy the declaration names (the row's key; Delete writes the strip's choice of it).
    of: Uuid,
    /// The index of the terminal it stands after (`None`: before the first).
    after: Option<usize>,
    /// The kind word.
    word: Text,
    /// The part number counted.
    part: String,
    /// "with EW-GEN-TRM-1": the parts it comes with.
    with: Text,
    /// Left off this strip by the strip's choice.
    left_off: bool,
}

/// The derived rows of `strip` over its terminals in mounting order.
fn derived_rows(q: &Q, strip: Id<Device>, terminals: &[Uuid]) -> Vec<DerivedRow> {
    let Some(device) = q.devices().get(strip) else {
        return Vec::new();
    };
    let number = |p: Id<ew_schema::Part>| {
        q.parts()
            .get(p)
            .map(|c| c.item.part_number.as_str().to_owned())
            .unwrap_or_default()
    };
    let with = |parts: &[Id<ew_schema::Part>]| {
        let numbers: Vec<String> = parts.iter().map(|p| number(*p)).collect();
        text!("strips-with", numbers.join(", "))
    };
    let word = |kind: &Option<ew_schema::AccessoryKind>| {
        kind.as_ref()
            .map(ew_derive::text::accessory_kind)
            .unwrap_or_else(|| text!("strips-accessory"))
    };
    let last = terminals.len().checked_sub(1);
    // A terminal of several levels has a row per level: what stands after it stands after its last.
    let index_of = |t: Id<Device>| terminals.iter().rposition(|x| *x == t.as_uuid());
    let mut out = Vec::new();
    let mut closing = None;
    // The two End bracket rows (doc 12 §3.4): the rail's brackets at the strip's ends, their part the one the strip
    // counts; keyed by the declaration where its terminals name one (a choice of it), else by the part counted (the
    // strip's own bracket entry; nil where none is yet). A strip that left them off has its row of that below; an older
    // part use's bracket is counted on its own line and has none.
    let declared = ew_derive::declared_bracket(q, device);
    let bracket = ew_derive::strip_bracket(q, device);
    let tag = list_tag(q, strip, None, &ew_derive::project_heading(q));
    let bracket_word = word(
        &declared
            .as_ref()
            .map_or(Some(ew_schema::AccessoryKind::EndClamp), |d| d.kind.clone()),
    );
    let left_off_bracket = device.accessory_choices.iter().any(|c| {
        c.part.is_none()
            && (declared.as_ref().is_some_and(|d| d.of == c.of)
                || q.parts()
                    .get(c.of)
                    .is_some_and(|p| p.item.kind == ew_schema::PartKind::EndBracket))
    });
    let older = bracket
        .as_ref()
        .is_some_and(|b| matches!(b.from, ew_derive::BracketFrom::PartUse(_)));
    if !terminals.is_empty() && !older && !left_off_bracket {
        let (part, with_text, counted) = match &bracket {
            Some(b) => (
                ew_derive::printed_number(q, &b.part),
                match (b.from, &declared) {
                    (ew_derive::BracketFrom::Declared, Some(d)) => with(&[d.with]),
                    (ew_derive::BracketFrom::Stock, _) => text!("strips-from-stock"),
                    _ => text!("strips-chosen-for", tag.clone()),
                },
                b.part.copy.as_uuid(),
            ),
            None => (String::new(), text!("strips-bracket-none"), Uuid::nil()),
        };
        let of = declared.as_ref().map_or(counted, |d| d.of.as_uuid());
        let row = |after| DerivedRow {
            of,
            after,
            word: bracket_word.clone(),
            part: part.clone(),
            with: with_text.clone(),
            left_off: false,
        };
        out.push(row(None));
        closing = Some(row(last));
    }
    for a in ew_derive::strip_accessories(q, device) {
        out.push(DerivedRow {
            of: a.of.as_uuid(),
            after: a.after.and_then(index_of),
            word: word(&a.kind),
            part: ew_derive::printed_number(q, &a.part),
            with: with(&a.with),
            left_off: false,
        });
    }
    // What the strip left off: a choice without a part, of an accessory its terminals' parts name.
    for c in device.accessory_choices.iter().filter(|c| c.part.is_none()) {
        let named = terminals.iter().rev().find_map(|t| {
            let d = q.devices().get(Id::from_uuid(*t))?;
            d.parts.iter().find_map(|u| {
                let copy = q.parts().get(u.part.copy)?;
                let a = copy
                    .item
                    .accessories
                    .iter()
                    .find(|a| ew_derive::accessory_copy(a) == c.of)?;
                Some((a.kind.clone(), u.part.copy, index_of(d.id)))
            })
        });
        let Some((kind, from, after)) = named else {
            // The end brackets of a strip whose terminals declare none, left off by its choice of their part.
            if declared.is_none()
                && q.parts()
                    .get(c.of)
                    .is_some_and(|p| p.item.kind == ew_schema::PartKind::EndBracket)
            {
                out.push(DerivedRow {
                    of: c.of.as_uuid(),
                    after: None,
                    word: bracket_word.clone(),
                    part: number(c.of),
                    with: text!("strips-chosen-for", tag.clone()),
                    left_off: true,
                });
            }
            continue;
        };
        out.push(DerivedRow {
            of: c.of.as_uuid(),
            after,
            word: word(&kind),
            part: number(c.of),
            with: with(&[from]),
            left_off: true,
        });
    }
    // In mounting order: before the first terminal, then by the terminal each follows (the bracket after the last
    // terminal last).
    out.sort_by_key(|d| d.after.map_or(0, |x| x + 1));
    out.extend(closing);
    out
}

/// One accessory row of a strip.
struct AccessoryRow {
    /// Its index in `Strip.accessories`.
    index: usize,
    /// The index of the terminal (in mounting order) it follows; `None` before the first terminal.
    after: Option<usize>,
    /// `<after_seq>.<k>`.
    pos: String,
    /// The kind word (`End bracket`).
    word: Text,
    /// The part number, empty when the copy is missing.
    part: String,
}

/// The accessory rows of `strip` over its terminals' `seqs` (mounting order): each placed after the terminal whose
/// `seq` is the greatest not above its `after_seq` (before the first terminal when none is), in (after_seq, list
/// index) order; `k` counts from 1 among equal `after_seq` in list order. An end bracket entry has no row of its own:
/// it is the strip's choice of its bracket part, which the two End bracket rows show ([`derived_rows`]).
fn accessory_rows(q: &Q, strip: Id<Device>, seqs: &[u32]) -> Vec<AccessoryRow> {
    let Some(aspect) = q.devices().get(strip).and_then(|d| d.aspects.strip.clone()) else {
        return Vec::new();
    };
    let mut order: Vec<(u32, usize)> = aspect
        .accessories
        .iter()
        .enumerate()
        .filter(|(_, a)| !ew_derive::is_strip_end_bracket_accessory(q, a))
        .map(|(i, a)| (a.after_seq, i))
        .collect();
    order.sort_unstable();
    let mut out = Vec::with_capacity(order.len());
    let mut k = 0u32;
    let mut last: Option<u32> = None;
    for (after_seq, index) in order {
        k = if last == Some(after_seq) { k + 1 } else { 1 };
        last = Some(after_seq);
        let a = &aspect.accessories[index];
        let after = seqs.iter().rposition(|s| *s <= after_seq);
        let part = ew_derive::printed_number(q, &a.part);
        out.push(AccessoryRow {
            index,
            after,
            pos: format!("{after_seq}.{k}"),
            word: ew_derive::text::accessory_kind(&a.kind),
            part,
        });
    }
    // Stable by placement, so that the rows follow the terminals in one pass.
    out.sort_by_key(|a| a.after.map_or(0, |x| x + 1));
    out
}
