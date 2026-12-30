// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The labelled entity list of a preview: the Preview tab's Entities list and the history
//! panel's Show changes read the records a transaction changes as [`PreviewEntity`] lines, each with the label the
//! property grid prints for the record (a device's tag, a page's folio and title, a node's path, a name).
//!
//! **Order**: change (`added`, `changed`, `removed`), then the kind word, then the label in natural
//! order, then the ID; no hash-map order and no time.

use std::cmp::Ordering;

use ew_commands::{ChangeKind, EntityChange, ModelDiff, Preview};
use ew_derive::{PageOrder, PageRef, Q};
use ew_ids::Uuid;
use ew_mltext::natural_cmp;

use super::properties::{function_label, ml_text, record_title};
use crate::Session;

/// One record a preview (or a history entry) changes, with its printed label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PreviewEntity {
    /// `added`, `removed` or `changed`.
    pub change: &'static str,
    /// The record kind's word (`device`, `page`).
    pub kind: String,
    /// The record's ID.
    pub id: Uuid,
    /// The printed label by the property grid's label rule: the candidate's for an added record, the current
    /// model's otherwise.
    pub label: String,
    /// The changed top-level members, sorted (empty for an added or removed record).
    pub fields: Vec<String>,
    /// The whole line in words where the record is said by what it does rather than by its kind: a wire's way
    /// ("101.4: a way through duct 1, 595 mm", "103.2: the way is removed and the wire is unfinished"), a sensor given
    /// to an input ("I0.3 takes -201B1"), a clamp marked as not used; `None` for the line of change, kind and label.
    pub words: Option<crate::Text>,
}

/// The word of a change kind.
fn change_word(change: ChangeKind) -> &'static str {
    match change {
        ChangeKind::Added => "added",
        ChangeKind::Changed => "changed",
        ChangeKind::Removed => "removed",
    }
}

/// The rank of a change word in the list's order: added, changed, removed.
fn change_rank(word: &str) -> u8 {
    match word {
        "added" => 0,
        "changed" => 1,
        _ => 2,
    }
}

/// The top-level member of a changed path (`tag` of `tag.counter`, `parts` of `parts[0].qty`).
fn top_member(path: &str) -> &str {
    let end = path.find(['.', '[']).unwrap_or(path.len());
    &path[..end]
}

/// The source language of the project of `q` (for a multi-language label).
fn source_language(q: &Q) -> Option<String> {
    q.project().languages.as_ref().map(|l| l.source.to_string())
}

/// One line of `change`: its label from `current` (or `candidate` for an added record).
fn entity(change: &EntityChange, current: &Q, candidate: Option<&Q>) -> PreviewEntity {
    let (kind, id) = change.key();
    let id = id.as_uuid();
    let q = match (change.change, candidate) {
        (ChangeKind::Added, Some(c)) => c,
        _ => current,
    };
    let source = source_language(q);
    // A library copy is named too (a part by its number, a manufacturer by its name), and
    // a label that only repeats the kind word ("bond") is left out, so the line never reads "added bond bond".
    // A function has no name of its own: it is said by its clamp, a channel by its address.
    let label = match kind {
        ew_schema::Kind::Function => Some(function_label(q, ew_ids::Id::from_uuid(id))),
        ew_schema::Kind::Channel => crate::window::channel_words(q, id),
        _ => record_title(q, id, source.as_deref())
            .or_else(|| library_name(q, kind, id, source.as_deref()))
            .filter(|l| l != kind.name()),
    }
    .unwrap_or_default();
    let mut fields: Vec<String> = change.fields.iter().map(|f| top_member(f).to_owned()).collect();
    fields.sort();
    fields.dedup();
    let words = match (kind, candidate) {
        (ew_schema::Kind::CommittedRoute, _) => route_words(change.change, id, current, candidate),
        (ew_schema::Kind::Channel, Some(c)) if fields == ["target"] => channel_target_words(id, &label, c),
        (ew_schema::Kind::Function, Some(c)) if fields == ["cp_overrides"] => {
            unused_words(ew_ids::Id::from_uuid(id), current, c)
        }
        _ => None,
    };
    PreviewEntity {
        change: change_word(change.change),
        kind: kind.name().to_owned(),
        id,
        label,
        fields,
        words,
    }
}

/// The channel `id`, `channel` in words, by the sensor `candidate` gives it ("I0.3 takes -201B1") or takes off it.
fn channel_target_words(id: Uuid, channel: &str, candidate: &Q) -> Option<crate::Text> {
    let target = candidate
        .table::<ew_schema::Channel>()
        .get(ew_ids::Id::from_uuid(id))?
        .target;
    Some(match target.and_then(|f| candidate.functions().get(f)?.device) {
        Some(d) => text!(
            "preview-channel-takes",
            channel,
            super::properties::device_tag_text(candidate, d)
        ),
        None => text!("preview-channel-free", channel),
    })
}

/// The clamps of function `id` that `candidate` marks as not used, where that is all it changes.
fn unused_words(id: ew_ids::Id<ew_schema::Function>, current: &Q, candidate: &Q) -> Option<crate::Text> {
    let old = &current.functions().get(id)?.cp_overrides;
    let changed: Vec<_> = candidate
        .functions()
        .get(id)?
        .cp_overrides
        .iter()
        .filter(|o| !old.iter().any(|b| b == *o))
        .cloned()
        .collect();
    if changed.is_empty() || !changed.iter().all(|o| o.unused) {
        return None;
    }
    let points: Vec<String> = changed
        .iter()
        .map(|o| {
            ew_derive::cp_label(
                current,
                ew_derive::CpRef {
                    function: id,
                    idx: o.idx,
                },
            )
        })
        .collect();
    Some(text!("preview-point-unused", points.join(", ")))
}

/// The stored ways of `q` between the two pins of `route`, whatever wire they name.
fn same_pins(q: &Q, route: &ew_schema::CommittedRoute) -> Vec<std::sync::Arc<ew_schema::CommittedRoute>> {
    let pins = |r: &ew_schema::CommittedRoute| {
        let mut pins = [r.ends[0].cp, r.ends[1].cp];
        pins.sort();
        pins
    };
    let wanted = pins(route);
    q.table::<ew_schema::CommittedRoute>()
        .iter()
        .filter(|(_, r)| pins(r) == wanted)
        .map(|(_, r)| r.clone())
        .collect()
}

/// Whether the stored way `old` of `current`, which `candidate` no longer has, is laid again there under another ID: a
/// wire's way is named by its carrier connection, and an edit can give the wire between the same two pins another
/// carrier. The new way's line then says the old length, and the old one is no line and no way that is gone.
pub(crate) fn laid_again(current: &Q, candidate: &Q, old: &ew_schema::CommittedRoute) -> bool {
    let table = |q: &Q, id| q.table::<ew_schema::CommittedRoute>().get(id).cloned();
    table(candidate, old.id).is_none()
        && (same_pins(candidate, old).iter()).any(|new| table(current, new.id).as_ref() != Some(new))
}

/// A wire's way (`committed_route` `id`) in words, by its wire: an added one "101.4: a way through duct 1, 595 mm", a
/// changed one its new way with the old length "… 610 mm (was 595 mm)", both read from `candidate`, the result (a way
/// that takes the place of one under another ID, [`laid_again`], is a changed one); a removed one "103.2: its way is
/// removed, the wire is unfinished" where the result has no way between the same two pins, else "…: its old way gives
/// way to its new one".
fn route_words(change: ChangeKind, id: Uuid, current: &Q, candidate: Option<&Q>) -> Option<crate::Text> {
    use ew_schema::{CommittedRoute, WayStep};
    let route_id = ew_ids::Id::<CommittedRoute>::from_uuid(id);
    let q = match (change, candidate) {
        (ChangeKind::Removed, _) | (_, None) => current,
        (_, Some(c)) => c,
    };
    let route = q.table::<CommittedRoute>().get(route_id)?.clone();
    // The wire by its own number: its carrier can be a stretch it shares, whose title is another wire's.
    let records = q.get::<ew_derive::WireRecordSet>(());
    let record = records.iter().find(|r| r.wire.id == route.wire);
    let wire = record
        .and_then(|r| r.number.clone())
        .or_else(|| record_title(q, route.wire.as_uuid(), None))?;
    if change == ChangeKind::Removed {
        let kept = candidate.is_some_and(|c| !same_pins(c, &route).is_empty());
        let entered = record.is_some_and(|r| matches!(r.length, ew_derive::WireLength::Typed(_)));
        return Some(if kept {
            text!("preview-route-replaced", wire)
        } else if entered {
            text!("preview-route-entered", wire)
        } else {
            text!("preview-route-unfinished", wire)
        });
    }
    let comma = super::layout_edit::comma(q);
    let run = ew_derive::text::mm_with_unit(i128::from(route.run.0), comma);
    // A changed way says the length it had, where that changed.
    let was = current
        .table::<CommittedRoute>()
        .get(route_id)
        .map(|r| r.run)
        .or_else(|| {
            let new = candidate?;
            same_pins(current, &route)
                .iter()
                .find(|old| laid_again(current, new, old))
                .map(|r| r.run)
        })
        .filter(|old| *old != route.run)
        .map(|old| ew_derive::text::mm_with_unit(i128::from(old.0), comma));
    let mut ducts = Vec::new();
    for step in &route.way {
        if let WayStep::Duct(s) = step
            && !ducts.contains(&s.carrier)
        {
            ducts.push(s.carrier);
        }
    }
    let names: Vec<ew_l10n::TextArg> = ducts
        .iter()
        .filter_map(|c| ew_derive::layout::carrier_label(q, *c))
        .map(|l| ew_l10n::TextArg::Text(ew_derive::text::carrier_label(l)))
        .collect();
    Some(match (names.is_empty(), was) {
        (true, None) => text!("preview-route-way-plain", wire, run),
        (true, Some(was)) => text!("preview-route-way-plain-was", wire, run, was),
        (false, was) => {
            let through = ew_l10n::TextArg::List(ew_l10n::List::new(
                names,
                ew_derive::text!("part-fields-between"),
                ew_derive::text!("part-fields-and"),
            ));
            match was {
                None => text!("preview-route-way", wire, through, run),
                Some(was) => text!("preview-route-way-was", wire, through, run, was),
            }
        }
    })
}

/// The name of a library copy in the project: a part's number, a manufacturer's name; `None` for any other kind.
pub(super) fn library_name(q: &Q, kind: ew_schema::Kind, id: Uuid, source: Option<&str>) -> Option<String> {
    match kind {
        ew_schema::Kind::Part => q
            .parts()
            .get(ew_ids::Id::from_uuid(id))
            .map(|c| c.item.part_number.to_string()),
        ew_schema::Kind::Manufacturer => q
            .manufacturers()
            .get(ew_ids::Id::from_uuid(id))
            .and_then(|c| serde_json::to_value(&c.item.name).ok())
            .map(|v| ml_text(&v, source)),
        _ => None,
    }
}

/// The lines of `diff` in the order of [`entity_order`]: labels from `current`, anadded record's from `candidate` (else from
/// `current`, where it has none and its label is empty). A way that is laid again under another ID ([`laid_again`]) is
/// one line, its new way's.
pub(crate) fn entities_of(diff: &ModelDiff, current: &Q, candidate: Option<&Q>) -> Vec<PreviewEntity> {
    let mut out: Vec<PreviewEntity> = diff
        .changes
        .iter()
        .filter(|c| {
            let (kind, id) = c.key();
            let old = (kind == ew_schema::Kind::CommittedRoute && c.change == ChangeKind::Removed)
                .then(|| current.table::<ew_schema::CommittedRoute>().get(id.cast()))
                .flatten();
            !old.zip(candidate)
                .is_some_and(|(old, new)| laid_again(current, new, old))
        })
        .map(|c| entity(c, current, candidate))
        .collect();
    out.sort_by(entity_order);
    out
}

/// The order: change, kind, label in natural order (then bytes), ID.
fn entity_order(a: &PreviewEntity, b: &PreviewEntity) -> Ordering {
    change_rank(a.change)
        .cmp(&change_rank(b.change))
        .then_with(|| a.kind.cmp(&b.kind))
        .then_with(|| natural_cmp(&a.label, &b.label))
        .then_with(|| a.label.cmp(&b.label))
        .then_with(|| a.id.cmp(&b.id))
}

impl Session {
    /// The records `preview` changes, one per `EntityChange` of [`Preview::diff`] (a wire's way laid again under another
    /// ID once), labelled by the
    /// property grid's rule (an added record by the candidate model's), in the order change (`added`, `changed`,
    /// `removed`), kind, label in natural order, ID. One call per card. The candidate model is read where a record is
    /// added, where a wire's way changes (its line says the new way) or goes (whether the wire keeps one), and where an
    /// input or a clamp changes (its line says to what).
    pub fn preview_entities(&self, preview: &Preview) -> Vec<PreviewEntity> {
        let current = self.query();
        let candidate = preview
            .diff()
            .changes
            .iter()
            .any(|c| {
                use ew_schema::Kind::{Channel, CommittedRoute, Function};
                c.change == ChangeKind::Added || matches!(c.key().0, CommittedRoute | Channel | Function)
            })
            .then(|| self.query_over(preview.candidate()));
        entities_of(preview.diff(), &current, candidate.as_ref())
    }

    /// The folio of every drawn page in `preview`'s candidate model, by page ID, in its page order: the Preview tab
    /// names a page whose folio the card changes by both folios ("106 → 104").
    pub fn preview_folios(&self, preview: &Preview) -> Vec<(Uuid, String)> {
        let q = self.query_over(preview.candidate());
        q.get::<PageOrder>(())
            .entries
            .iter()
            .filter_map(|e| match e.page {
                PageRef::Drawn(p) => Some((p.as_uuid(), e.folio.clone())),
                _ => None,
            })
            .collect()
    }

    /// Whether `preview` leaves page `page` holding nothing at all: no symbol, wire, junction, text or box.
    pub fn preview_holds_nothing(&self, preview: &Preview, page: Uuid) -> bool {
        let q = self.query_over(preview.candidate());
        let (idx, page) = (q.idx(), ew_ids::Id::from_uuid(page));
        idx.reps_by_page(page).next().is_none()
            && idx.connections_by_page(page).next().is_none()
            && idx.junctions_by_page(page).next().is_none()
            && idx.page_items_by_page(page).next().is_none()
            && idx.structure_boxes_by_page(page).next().is_none()
    }

    /// The devices whose node of `aspect` `preview` changes, by their tags in natural order: a device it gives a node
    /// to, and every device that takes its node from a page, a section, a structure box or a parent device the preview
    /// moves, placed on a layout or not (`ew_derive::StructureOf` in the current and the candidate model).
    pub fn preview_devices_moved(&self, preview: &Preview, aspect: ew_rds::Aspect) -> Vec<String> {
        let (current, candidate) = (self.query(), self.query_over(preview.candidate()));
        let node = |q: &Q, d| q.get::<ew_derive::StructureOf>(d).node(aspect);
        let source = source_language(&current);
        let mut tags: Vec<String> = candidate
            .devices()
            .iter()
            .filter(|(id, _)| node(&current, *id) != node(&candidate, *id))
            .filter_map(|(id, _)| record_title(&candidate, id.as_uuid(), source.as_deref()))
            .collect();
        tags.sort_by(|a, b| natural_cmp(a, b).then_with(|| a.cmp(b)));
        tags
    }

    /// The drawn pages whose node of `aspect` `preview` changes, their own or their section's
    /// (`ew_derive::PageStructure` in the current and the candidate model), by ID in the candidate's page order: the
    /// pages whose title block prints another location after a layout moves.
    pub fn preview_pages_moved(&self, preview: &Preview, aspect: ew_rds::Aspect) -> Vec<Uuid> {
        let (current, candidate) = (self.query(), self.query_over(preview.candidate()));
        let node = |q: &Q, p| q.get::<ew_derive::PageStructure>(p).node(aspect);
        candidate
            .get::<PageOrder>(())
            .entries
            .iter()
            .filter_map(|e| match e.page {
                PageRef::Drawn(p) if node(&current, p) != node(&candidate, p) => Some(p.as_uuid()),
                _ => None,
            })
            .collect()
    }

    /// Whether a device or a drawn page still stands in the location node `location` in `preview`'s candidate model
    /// (its own or what it takes it from): Move layout says a location it leaves empty may be deleted.
    pub fn preview_location_holds(&self, preview: &Preview, location: Uuid) -> bool {
        let q = self.query_over(preview.candidate());
        let here = Some(location);
        let of = ew_rds::Aspect::Location;
        q.devices()
            .iter()
            .any(|(d, _)| q.get::<ew_derive::StructureOf>(d).node(of).map(|n| n.as_uuid()) == here)
            || q.get::<PageOrder>(()).entries.iter().any(|e| match e.page {
                PageRef::Drawn(p) => {
                    q.get::<ew_derive::PageStructure>(p).node(of).map(|n| n.as_uuid()) == here
                }
                _ => false,
            })
    }

    /// The sheet display list of the page labelled `folio` as `preview` would leave it, read from its candidate model:
    /// the page Arrange and route shows before anything changes (docs/design/06a-drafting.md §7.3). `None` for a
    /// folio the candidate does not have.
    pub fn preview_page(&self, preview: &Preview, folio: &str) -> Option<ew_export::PdfPage> {
        let options = super::ExportOptions {
            pages: super::PageSelection::Folios(vec![folio.to_owned()]),
            underlays: true,
            screen: true,
            ..super::ExportOptions::default()
        };
        let q = self.query_over(preview.candidate());
        super::export_pages_with(&q, &options, &super::ExportAssets::of(preview.candidate()))
            .ok()?
            .pages
            .into_iter()
            .next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_member_of_a_path() {
        assert_eq!(top_member("tag.counter"), "tag");
        assert_eq!(top_member("parts[0].qty"), "parts");
        assert_eq!(top_member("folio"), "folio");
    }

    #[test]
    fn the_change_order_is_added_changed_removed() {
        let line = |change, label: &str| PreviewEntity {
            change,
            kind: "device".into(),
            id: Uuid::nil(),
            label: label.into(),
            fields: Vec::new(),
            words: None,
        };
        let mut v = [
            line("removed", "-1"),
            line("changed", "-10"),
            line("changed", "-9"),
            line("added", "-2"),
        ];
        v.sort_by(entity_order);
        let got: Vec<(&str, &str)> = v.iter().map(|e| (e.change, e.label.as_str())).collect();
        assert_eq!(
            got,
            [
                ("added", "-2"),
                ("changed", "-9"),
                ("changed", "-10"),
                ("removed", "-1")
            ]
        );
    }
}
