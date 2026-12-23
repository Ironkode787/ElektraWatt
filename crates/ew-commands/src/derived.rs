// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The derived consequences of a transaction (doc 03 §8.6 "diff_query", doc 17 §3.5 `--preview`), v0
//! subset: the printed device tags, the cross-reference texts and the numbers of the wires and tubes. A preview
//! shows them next to its [`ModelDiff`](crate::ModelDiff): a settings edit or a renumber changes one record and many
//! derived values (the tags, the cross-references).
//!
//! Values are read through two tracked-read contexts, one over the snapshot before and one over the
//! candidate, so the diff never reads rows directly (ARCH §3 rule 1). The BOM and TOC rows of
//! doc 03 §8.6 follow with the full `diff_query`.

use std::collections::BTreeSet;

use ew_derive::{Q, XrefTextOf, short_tag};
use ew_ids::Id;
use ew_schema::{Connection, Device, Representation};

/// One derived value that differs: its key, the value before and the value after. A value that does not
/// exist on one side (a device or representation added or removed, a representation without a
/// cross-reference) is the empty string there.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DerivedChange<K> {
    /// The record the value belongs to.
    pub key: K,
    /// The value before.
    pub before: String,
    /// The value after.
    pub after: String,
}

/// The derived values that a transaction changes, each list in key (ID) order.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DerivedDiff {
    /// Printed device tags (`Tag::short`: "-101S1", "S51" for a frozen tag with a hidden sign), terminals
    /// included.
    pub tags: Vec<DerivedChange<Id<Device>>>,
    /// Cross-reference texts (`xref_text`), one per representation that prints one on either side.
    pub xrefs: Vec<DerivedChange<Id<Representation>>>,
    /// Wire numbers, one per wire of both states (matched by `ew_derive::wire_changes`, the one matcher of wires of two
    /// states) whose printed number changes: a frozen number keeps its own and is not listed.
    pub wires: Vec<DerivedChange<Id<Connection>>>,
    /// Tube numbers, one per tube of both states (matched by `ew_derive::tube_changes`) whose printed number changes.
    pub tubes: Vec<DerivedChange<Id<Connection>>>,
}

impl DerivedDiff {
    /// Whether no derived value changed.
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.xrefs.is_empty() && self.wires.is_empty() && self.tubes.is_empty()
    }
}

fn xref_text(q: &Q, id: Id<Representation>) -> String {
    if q.reps().get(id).is_none() {
        return String::new();
    }
    q.get::<XrefTextOf>(id).text.clone()
}

/// The derived values that differ between `before` and `after` (see [`DerivedDiff`]). Cost: one tag per
/// device and one cross-reference text per representation on each side (request-cached in each `Q`).
pub fn derived_diff(before: &Q, after: &Q) -> DerivedDiff {
    let devices: BTreeSet<Id<Device>> = before.devices().ids().chain(after.devices().ids()).collect();
    let tags = devices
        .into_iter()
        .filter_map(|id| {
            let (b, a) = (short_tag(before, id), short_tag(after, id));
            (b != a).then_some(DerivedChange {
                key: id,
                before: b,
                after: a,
            })
        })
        .collect();
    let reps: BTreeSet<Id<Representation>> = before.reps().ids().chain(after.reps().ids()).collect();
    let xrefs = reps
        .into_iter()
        .filter_map(|id| {
            let (b, a) = (xref_text(before, id), xref_text(after, id));
            (b != a).then_some(DerivedChange {
                key: id,
                before: b,
                after: a,
            })
        })
        .collect();
    let (wires_before, wires_after) = (
        before.get::<ew_derive::WireRecordSet>(()),
        after.get::<ew_derive::WireRecordSet>(()),
    );
    let wires = ew_derive::wire_changes(&wires_before, &wires_after)
        .into_iter()
        .filter_map(|pair| {
            let (b, a) = (pair.before?, pair.after?);
            let (bn, an) = (b.number.clone()?, a.number.clone()?);
            (bn != an).then_some(DerivedChange {
                key: a.wire.id,
                before: bn,
                after: an,
            })
        })
        .collect();
    let (tubes_before, tubes_after) = (
        before.get::<ew_derive::TubeRows>(()),
        after.get::<ew_derive::TubeRows>(()),
    );
    let tubes = ew_derive::tube_changes(&tubes_before, &tubes_after)
        .into_iter()
        .filter_map(|pair| {
            let (b, a) = (pair.before?, pair.after?);
            (b.tag != a.tag && !b.tag.is_empty() && !a.tag.is_empty()).then(|| DerivedChange {
                key: a.id,
                before: b.tag.clone(),
                after: a.tag.clone(),
            })
        })
        .collect();
    DerivedDiff {
        tags,
        xrefs,
        wires,
        tubes,
    }
}
