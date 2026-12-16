// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Another cabinet for an enclosure (doc 12 §3.1): `layout.enclosure.set_part` with what its card says before Apply.

use ew_derive::Q;
use ew_ids::{Id, Uuid};
use ew_schema::{Enclosure, EnclosureSection, LibDocument, Part};

use super::layout_edit::{mm_text, tag};
use crate::{AnyCommand, Session};

/// What giving an enclosure another cabinet part does ([`Session::enclosure_part_plan`]), as its card says it before
/// Apply.
#[derive(Clone, Debug)]
pub struct EnclosurePartPlan {
    /// The `layout.enclosure.set_part`.
    pub command: AnyCommand,
    /// The enclosure's tag (`-UC1`).
    pub tag: String,
    /// The new cabinet's part number.
    pub number: String,
    /// The cabinet's own size ([`cabinet_size`]) before and after, where it changes: the card's first row, by its
    /// words.
    pub cabinet: Option<(crate::Text, crate::Text, crate::Text)>,
    /// Each surface whose size changes: its words, its size before and after.
    pub sizes: Vec<(crate::Text, String, String)>,
    /// What no longer lies inside its surface, in the layout check's words.
    pub outside: Vec<crate::Text>,
    /// Each door record that takes no door of the new cabinet, which keeps its size and place, in words.
    pub doors_kept: Vec<crate::Text>,
    /// Where the new cabinet names no plate and a plate stands: that it keeps its size and its place, and by how much it
    /// is wider or taller than the new cabinet's inside, where it is (in words); empty otherwise.
    pub plate_kept: Vec<crate::Text>,
    /// The datum corner the places are kept from, where every surface of the enclosure has the same one, in words;
    /// `None` where they differ (each surface's own).
    pub datum: Option<crate::Text>,
}

/// A cabinet's own size in words (doc 12 §2.8): width × height × depth in millimetres ("600 × 800 × 250 mm"), a length
/// it does not know left out; "Not known" where it knows none. What its Cabinet row in Properties and Change its
/// cabinet…'s card say.
pub(crate) fn cabinet_size(q: &Q, section: Option<&EnclosureSection>) -> crate::Text {
    let lengths: Vec<String> = (section.into_iter())
        .flat_map(|s| [s.width, s.height, s.depth])
        .flatten()
        .map(|n| mm_text(q, i128::from(n.0)))
        .collect();
    if lengths.is_empty() {
        return text!("cabinet-size-not-known");
    }
    crate::Text::bare(format!("{} mm", lengths.join(" \u{d7} ")))
}

/// What Change its cabinet… to the cabinet part `number` of section `new`, which names no plate, says of the plate of
/// `enclosure` (doc 12 §3.1): `layout.enclosure.set_part` keeps its frame and its size, so it keeps its size and its
/// place, and where it is wider or taller than the new cabinet (its width and height: its wall is a datum nothing reads),
/// by how much. Nothing where no plate stands.
fn plate_kept(q: &Q, enclosure: Id<Enclosure>, number: &str, new: &EnclosureSection) -> Vec<crate::Text> {
    let Some((w, h)) = (ew_derive::layout::surfaces(q, enclosure).into_iter())
        .find(|f| f.kind == ew_schema::SurfaceKind::Plate)
        .and_then(|f| f.record)
        .and_then(|r| q.table::<ew_schema::MountingSurface>().get(r))
        .and_then(|s| ew_derive::layout::sheet_size(&s))
    else {
        return Vec::new();
    };
    let (w, h) = (i128::from(w.0), i128::from(h.0));
    let mm = |n: i128| mm_text(q, n);
    let mut out = vec![text!("enclosure-part-plate-keeps", number, mm(w), mm(h))];
    let over =
        |plate: i128, outer: Option<ew_units::Nm>| outer.map(|o| plate - i128::from(o.0)).filter(|d| *d > 0);
    out.extend(match (over(w, new.width), over(h, new.height)) {
        (Some(x), Some(y)) => Some(text!("enclosure-part-plate-larger", mm(x), mm(y))),
        (Some(x), None) => Some(text!("enclosure-part-plate-wider", mm(x))),
        (None, Some(y)) => Some(text!("enclosure-part-plate-taller", mm(y))),
        (None, None) => None,
    });
    out
}

impl Session {
    /// Giving the enclosure of device `device` (an enclosure's device, -UC1) the cabinet part `pick` (doc 12 §3.1): the
    /// `layout.enclosure.set_part` with what it embeds, and what its card says before Apply, read from a preview on a
    /// throwaway engine: the cabinet's own size where it changes, each surface whose size changes, what then no longer
    /// lies inside its surface by the layout's own check (EW-LAY-010), and each door record the new cabinet has no
    /// door for, which keeps its size and place. `None` where `device` is no enclosure's device or the part is no cabinet (the
    /// part dialog then gives the device its part as for any other).
    pub fn enclosure_part_plan(
        &self,
        device: Uuid,
        pick: &crate::PartPick,
    ) -> Option<Result<EnclosurePartPlan, crate::ApiError>> {
        let q = self.query();
        let (enclosure, _) = q
            .table::<Enclosure>()
            .iter()
            .find(|(_, e)| e.device.as_uuid() == device)?;
        let (copy, item, copies) = match pick {
            crate::PartPick::Held(c) => (*c, q.parts().get(Id::from_uuid(*c))?.item.clone(), Vec::new()),
            crate::PartPick::Library { library, item } => {
                let r = crate::part_offers::lib_ref(*library, *item);
                let docs = match self.closure_docs(std::slice::from_ref(&r)) {
                    Ok(d) => d,
                    Err(e) => return Some(Err(e)),
                };
                let part = docs.iter().find_map(|d| match d {
                    LibDocument::Part(c) if c.item_id.as_uuid() == *item => Some(c.item.clone()),
                    _ => None,
                })?;
                let copy = ew_ids::v5::lib_copy_id::<Part>(*library, *item).as_uuid();
                (
                    copy,
                    part,
                    docs.iter().filter_map(|d| serde_json::to_value(d).ok()).collect(),
                )
            }
        };
        let new_section = ew_derive::layout::own_section(item.sections.enclosure.as_ref()?);
        let datum = {
            let corners: Vec<ew_schema::Corner> = (q.table::<ew_schema::MountingSurface>().iter())
                .filter(|(_, m)| m.enclosure == enclosure)
                .map(|(_, m)| ew_derive::layout::surface_datum(&q, m))
                .collect();
            (corners.windows(2).all(|w| w[0] == w[1]))
                .then(|| corners.first().map(ew_derive::text::corner))
                .flatten()
        };
        // A cabinet that names its plate gives the plate that one, centred; one that names none keeps the plate there is.
        let plate_kept = if item
            .sections
            .enclosure
            .as_ref()
            .is_some_and(|s| s.plate.is_some())
        {
            Vec::new()
        } else {
            plate_kept(&q, enclosure, item.part_number.as_str(), &new_section)
        };
        let cmd = ew_commands::commands::SetEnclosurePart {
            enclosure,
            part: Id::from_uuid(copy),
            copies,
        };
        let command = match AnyCommand::of(&cmd) {
            Ok(c) => c,
            Err(e) => return Some(Err(crate::ApiError::Cmd(e))),
        };
        let mut engine = ew_commands::Engine::new(
            self.world().model.clone(),
            ew_commands::EngineOptions {
                prevent: Some(Box::new(crate::ShippedPrevent)),
                ..ew_commands::EngineOptions::default()
            },
        );
        let preview = match engine.preview(&command) {
            Ok(p) => p,
            Err(e) => return Some(Err(crate::ApiError::Cmd(e))),
        };
        let after = self.query_over(preview.candidate());
        let size = |q: &Q, record: Uuid| {
            ew_derive::layout::surfaces(q, enclosure)
                .into_iter()
                .find(|f| f.record.map(|r| r.as_uuid()) == Some(record))
                .and_then(|f| f.size)
                .map(|(w, h)| {
                    format!(
                        "{} \u{d7} {} mm",
                        mm_text(q, i128::from(w.0)),
                        mm_text(q, i128::from(h.0))
                    )
                })
                .unwrap_or_default()
        };
        let cabinet = {
            let of = |q: &Q| cabinet_size(q, ew_derive::layout::enclosure_section(q, enclosure).as_ref());
            let (old, new) = (of(&q), of(&after));
            (old != new).then(|| (text!("field-device-derived-cabinet"), old, new))
        };
        // A door record whose door the new cabinet does not have keeps its frame (`layout.enclosure.set_part`).
        let doors = ew_derive::layout::door_count(&new_section);
        let doors_kept = ew_derive::layout::surfaces(&q, enclosure)
            .into_iter()
            .filter(|f| f.record.is_some() && f.door.is_some_and(|i| i >= doors))
            .map(|f| {
                let word = ew_derive::text::surface_word(&f.kind, f.door, f.doors);
                crate::package::counted(key!("enclosure-part-door-kept"), doors).with("door", word)
            })
            .collect();
        let sizes = ew_derive::layout::surfaces(&q, enclosure)
            .into_iter()
            .filter_map(|f| {
                let record = f.record?.as_uuid();
                let (old, new) = (size(&q, record), size(&after, record));
                (old != new).then(|| (ew_derive::text::surface_word(&f.kind, f.door, f.doors), old, new))
            })
            .collect();
        // What the layout's own check says lies outside its surface after it, and did not before.
        let scheme = self.online_scheme();
        let outside_of = |q: &Q| -> Vec<(String, crate::Text)> {
            self.check_over(q, scheme, crate::checks::CheckMode::Online, Vec::new())
                .findings
                .into_iter()
                .filter(|f| f.rule == "EW-LAY-010")
                .map(|f| (format!("{:?}", f.targets), f.text))
                .collect()
        };
        let before = outside_of(&q);
        let outside = outside_of(&after)
            .into_iter()
            .filter(|(t, _)| !before.iter().any(|(b, _)| b == t))
            .map(|(_, text)| text)
            .collect();
        Some(Ok(EnclosurePartPlan {
            command,
            tag: tag(&q, q.table::<Enclosure>().get(enclosure)?.device),
            number: item.part_number.as_str().to_owned(),
            cabinet,
            sizes,
            outside,
            doors_kept,
            plate_kept,
            datum,
        }))
    }
}
