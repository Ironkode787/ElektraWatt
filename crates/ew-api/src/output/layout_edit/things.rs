// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Properties of several things of one face selected together (doc 12-3d §12.6): which selection that is, its
//! header in words and its one section, Place.

use super::*;
use crate::commands::{CentreThings, Command as _};

/// The things of one face a selection holds (doc 12-3d §12.6): their surface and records, when every ID names a
/// device, a hole or gland, a rail or a duct of that one face; `None` for any other selection.
pub(crate) fn face_selection(q: &Q, ids: &[Uuid]) -> Option<(Id<MountingSurface>, Vec<ThingRecord>)> {
    let mut surface = None;
    let mut records = Vec::new();
    for id in ids {
        let record = ew_derive::layout::thing_record(q, Id::from_uuid(*id))?;
        let s = ew_derive::layout::thing_surface(q, record)?;
        if *surface.get_or_insert(s) != s {
            return None;
        }
        if !records.contains(&record) {
            records.push(record);
        }
    }
    Some((surface?, records))
}

/// The header of a selection of things of one face: its title in words ("Cable gland of -101W1", "Hole H3", a device's
/// tag, "4 devices, 3 cable glands") and the line under it ("hole H1 · on Bottom of -UC1 · page 905").
pub(crate) fn things_header(
    q: &Q,
    surface: Id<MountingSurface>,
    records: &[ThingRecord],
) -> Option<(crate::Text, crate::Text)> {
    let things = ew_derive::layout::face_things(q, surface);
    let chosen: Vec<&FaceThing> = things.iter().filter(|t| records.contains(&t.record)).collect();
    let word = ew_derive::text::surface_name(q, surface);
    let folio = ew_derive::text::surface_folio(q, surface).unwrap_or_else(|| "\u{2014}".to_owned());
    let cabinet = q
        .table::<MountingSurface>()
        .get(surface)
        .and_then(|s| q.table::<Enclosure>().get(s.enclosure))
        .map(|e| ew_derive::short_tag(q, e.device))
        .unwrap_or_default();
    let on_face = text!("thing-on-face", word, cabinet, folio);
    Some(match chosen.as_slice() {
        // A rail or a duct alone keeps its own title in the window's language ("Kabelgoot 1").
        [one] if matches!(one.kind, ThingKind::Rail | ThingKind::Duct) => return None,
        [one] => match (one.kind, one.record) {
            (ThingKind::Gland, ThingRecord::Feature(f)) => {
                let no = ew_derive::layout::hole_number(q, f)
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                (
                    text!("thing-title-gland", one.of.map(|c| tag(q, c)).unwrap_or_default()),
                    text!("thing-gland-line", no, on_face),
                )
            }
            (ThingKind::Hole, ThingRecord::Feature(f)) => (
                text!(
                    "thing-title-hole",
                    ew_derive::layout::hole_number(q, f)
                        .map(|n| n.to_string())
                        .unwrap_or_default()
                ),
                on_face,
            ),
            (_, record) => (
                crate::Text::bare(
                    layout_title(q, record_kind(record), crate::output::panel::thing_uuid(record))
                        .unwrap_or_default(),
                ),
                on_face,
            ),
        },
        _ => {
            let mut kinds: BTreeMap<ThingKind, usize> = BTreeMap::new();
            for t in &chosen {
                *kinds.entry(t.kind).or_default() += 1;
            }
            let kinds: Vec<(ThingKind, usize)> = kinds.into_iter().collect();
            (ew_derive::text::things_words(&kinds), on_face)
        }
    })
}

/// The record kind of a thing.
fn record_kind(record: ThingRecord) -> Kind {
    match record {
        ThingRecord::Placement(_) => Kind::Placement,
        ThingRecord::Feature(_) => Kind::SurfaceFeature,
        ThingRecord::Carrier(_) => Kind::Carrier,
    }
}

/// The one section of two or more things of one face (doc 12-3d §12.6): Place alone. Where every one stands free,
/// Centre X and Centre Y with the measure they share or `‹varies›`, typed through one `layout.centre` for all; else the
/// sentence that names the first that does not stand free, with Select the ones that stand free.
pub(crate) fn things_section(
    q: &Q,
    surface: Id<MountingSurface>,
    records: &[ThingRecord],
) -> Option<crate::output::properties::SheetSection> {
    let s = q.table::<MountingSurface>().get(surface)?.clone();
    let things = ew_derive::layout::face_things(q, surface);
    let chosen: Vec<&FaceThing> = records
        .iter()
        .filter_map(|r| things.iter().find(|t| t.record == *r))
        .collect();
    let first = *chosen.first()?;
    let k = record_kind(first.record).name();
    let free: Vec<&&FaceThing> = chosen.iter().filter(|t| t.held == Held::Free).collect();
    let rows = if free.len() == chosen.len() {
        let mut rows = Vec::new();
        for (name, label, axis) in [
            ("centre_x", text!("field-word-centre-x"), 0),
            ("centre_y", text!("field-word-centre-y"), 1),
        ] {
            let values: BTreeSet<i128> = free
                .iter()
                .filter_map(|t| t.centre.map(|c| if axis == 0 { c.0 } else { c.1 }))
                .collect();
            let texts: Vec<String> = values.iter().map(|v| mm_sheet_with_unit(*v, comma(q))).collect();
            let mut r = text_row(
                k,
                name,
                label,
                texts.first().cloned().unwrap_or_default(),
                Provenance::Authored,
                Some(CentreThings::NAME),
            );
            if texts.len() > 1 {
                r.value = RowValue::Varies {
                    count: texts.len(),
                    texts: texts.into_iter().take(8).collect(),
                };
                r.provenance = Provenance::Varies { count: values.len() };
            }
            r.category = Category::Place;
            rows.push(r);
        }
        if let Some(last) = rows.last_mut() {
            last.note = Some(place_note(q, &s, Some(chosen.len())));
        }
        rows
    } else {
        let not_free = chosen.iter().find(|t| t.held != Held::Free)?;
        let count = chosen.len().to_string();
        let sentence = match (not_free.held, not_free.record) {
            (Held::OnRail(rail), _) => text!(
                "place-not-free-rail",
                count,
                not_free.of.map(|d| tag(q, d)).unwrap_or_default(),
                ew_derive::layout::carrier_label(q, rail).map_or_else(
                    || crate::Text::bare(String::new()),
                    ew_derive::text::carrier_label
                )
            ),
            (_, record) => text!(
                "place-not-free-carrier",
                count,
                layout_title(q, record_kind(record), crate::output::panel::thing_uuid(record))
                    .unwrap_or_default()
            ),
        };
        // The sentence is the line under the row, which wraps; the row holds the action that narrows the selection.
        let mut r = phrase_row(
            k,
            "place",
            text!("field-word-place"),
            Vec::new(),
            Provenance::Authored,
        );
        r.category = Category::Place;
        r.note = Some(sentence);
        if !free.is_empty() {
            let ids: Vec<String> = free
                .iter()
                .map(|t| crate::output::panel::thing_uuid(t.record).to_string())
                .collect();
            r.link = Some(crate::output::properties::RowLink {
                label: crate::package::counted(key!("place-select-free"), free.len()),
                actions: vec![("select.set", json!({ "ids": ids }))],
            });
        }
        vec![r]
    };
    Some(crate::output::properties::SheetSection {
        kind: k.to_owned(),
        targets: records
            .iter()
            .map(|r| crate::output::panel::thing_uuid(*r))
            .collect(),
        rows,
        port: None,
    })
}
