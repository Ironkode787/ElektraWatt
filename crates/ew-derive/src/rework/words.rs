// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of the cabinet's rows of the rework list (doc 13 §3.5.3): places in the words of the assembly list
//! ([`crate::text::device_place`]), holes in the hole table's ([`crate::text::made`]), each said in the state it belongs
//! to, the face once where a thing stays on it.

use ew_ids::Id;
use ew_l10n::{List, Text, TextArg};
use ew_schema::{Carrier, Corner, MountingSurface, OrderUnit};
use ew_units::{Nm, Pt2};

use super::LeftOut;
use crate::Q;
use crate::layout::{
    CarrierLabel, CarrierLabelKind, DevicePlace, Feature, Made, Mounted, carrier_length, duct_assembly,
    face_of, from_datum, rail_assembly, surface_datum,
};
use crate::text::{carrier_label, corner_in_sentence, made, mm, mm_tenth_short, rail_start, surface_on_page};

/// The holes of one thing in one face that are made alike.
pub(super) struct HoleGroup {
    /// How the hole at their place was made that is there already; `None` where the metal has none.
    pub was: Option<Made>,
    /// How they are made.
    pub made: Made,
    /// Their numbers and centres in the frame of the face.
    pub holes: Vec<(u32, Pt2)>,
}

/// Texts joined by `between`.
fn joined(items: impl IntoIterator<Item = Text>, between: &str) -> Text {
    let between = || Text::bare(between);
    let items = items.into_iter().map(TextArg::from).collect();
    Text::bare(List::new(items, between(), between()))
}

/// "… → …".
pub(super) fn from_to(from: impl Into<TextArg>, to: impl Into<TextArg>) -> Text {
    let (from, to): (TextArg, TextArg) = (from.into(), to.into());
    text!("rework-change-seat", from, to)
}

/// The corner a face is measured from.
fn corner(q: &Q, surface: Id<MountingSurface>) -> Text {
    let s = q.table::<MountingSurface>();
    let corner = s
        .get(surface)
        .map_or_else(Corner::default, |s| surface_datum(q, s));
    corner_in_sentence(&corner)
}

/// A point of a face from the corner it is measured from.
fn measured(q: &Q, surface: Id<MountingSurface>, at: (i128, i128)) -> (i128, i128) {
    let s = q.table::<MountingSurface>();
    s.get(surface).map_or(at, |s| from_datum(q, s, at))
}

/// A device that passed a neighbour on its rail: the rail once, from where to where, `was` from the end the rail is
/// measured from now.
pub(super) fn along_rail(now: &Q, to: &DevicePlace, was: (i128, i128)) -> Text {
    let DevicePlace::Rail {
        surface,
        number,
        start,
        from,
        to: end,
    } = to
    else {
        return crate::text::device_place(now, to);
    };
    let (word, folio) = surface_on_page(now, *surface);
    let rail = carrier_label(CarrierLabel {
        kind: CarrierLabelKind::Rail,
        n: *number,
    });
    text!(
        "rework-move-rail",
        rail,
        word,
        folio,
        mm(was.0),
        mm(was.1),
        mm(*from),
        mm(*end),
        rail_start(*start)
    )
}

/// A device that went across its face: the face once, from where to where, `was` its centre in the face's frame.
pub(super) fn across_face(now: &Q, to: &DevicePlace, was: (i128, i128)) -> Text {
    let DevicePlace::Surface { surface, at, holes } = to else {
        return crate::text::device_place(now, to);
    };
    let (word, folio) = surface_on_page(now, *surface);
    let was = measured(now, *surface, was);
    text!(
        "rework-move-surface",
        word,
        folio,
        mm(was.0),
        mm(was.1),
        mm(at.0),
        mm(at.1),
        corner(now, *surface),
        crate::text::place_holes(holes)
    )
}

/// A device turned by `quarters` anti-clockwise as the face is seen; `alone` where it keeps its place.
pub(super) fn turn(quarters: u8, alone: bool) -> Text {
    match (quarters, alone) {
        (1, true) => text!("rework-turn-left"),
        (1, false) => text!("rework-turned-left"),
        (2, true) => text!("rework-turn-half"),
        (2, false) => text!("rework-turned-half"),
        (_, true) => text!("rework-turn-right"),
        (_, false) => text!("rework-turned-right"),
    }
}

/// A run of neighbours of the rail `rail` that slid by `by` from its start; `None` without the rail.
pub(super) fn slide(now: &Q, rail: Id<Carrier>, by: i128, items: &[Mounted]) -> Option<Text> {
    let assembly = rail_assembly(now, rail)?;
    let (word, folio) = surface_on_page(now, assembly.surface);
    let end = rail_start(assembly.start);
    let items = joined(
        items
            .iter()
            .map(|i| text!("rework-slide-item", crate::short_tag(now, i.device), mm(i.from))),
        ", ",
    );
    Some(if by > 0 {
        text!("rework-slide-further", word, folio, mm(by), end, items)
    } else {
        text!("rework-slide-nearer", word, folio, mm(-by), end, items)
    })
}

/// A face whose metal is new.
pub(super) fn every_hole(now: &Q, surface: Id<MountingSurface>) -> Text {
    text!("rework-holes-all", surface_on_page(now, surface).1)
}

/// The holes to make in a face for one thing, grouped by how they are made.
pub(super) fn holes(now: &Q, surface: Id<MountingSurface>, groups: &[HoleGroup]) -> Text {
    let (word, folio) = surface_on_page(now, surface);
    let groups = groups.iter().map(|g| {
        let holes = (g.holes.iter())
            .map(|(no, at)| {
                let (x, y) = measured(now, surface, (i128::from(at.x.0), i128::from(at.y.0)));
                format!("H{no} X {} Y {}", mm_tenth_short(x), mm_tenth_short(y))
            })
            .collect::<Vec<_>>();
        let how = match &g.was {
            Some(was) => from_to(made(was), made(&g.made)),
            None => made(&g.made),
        };
        text!("rework-holes-made", how, TextArg::Measured(holes.join(", ")))
    });
    text!(
        "rework-holes",
        word,
        folio,
        joined(groups, "; "),
        corner(now, surface)
    )
}

/// A hole of the release that nothing stands in any more.
pub(super) fn close_hole(base: &Q, surface: Id<MountingSurface>, hole: &Feature) -> Text {
    let (word, folio) = surface_on_page(base, surface);
    let at = (i128::from(hole.at.x.0), i128::from(hole.at.y.0));
    let (x, y) = measured(base, surface, at);
    text!(
        "rework-close",
        word,
        folio,
        made(&hole.made),
        mm(x),
        mm(y),
        corner(base, surface)
    )
}

/// The centre line of a straight rail or duct from the corner its face is measured from: "centre line at Y 130 mm, from X
/// 25 to 495 mm"; `None` for a bent one.
fn centre_line(q: &Q, c: Id<Carrier>) -> Option<Text> {
    let (across, (from, to), runs_across) = if let Some(r) = rail_assembly(q, c) {
        use crate::layout::RailStart as S;
        (r.across, r.ends, matches!(r.start, S::Left | S::Right))
    } else {
        let d = duct_assembly(q, c)?;
        (d.across, d.ends, d.runs_across)
    };
    let (axis, along) = if runs_across { ("Y", "X") } else { ("X", "Y") };
    Some(text!(
        "rework-carrier-line",
        axis,
        mm(across),
        along,
        mm(from),
        mm(to)
    ))
}

/// Where a rail or a duct lies; `full` with its cut length, its part and what the part brings with it, as one that goes
/// in. `None` for one without a face.
pub(super) fn carrier(q: &Q, c: Id<Carrier>, full: bool) -> Option<Text> {
    let carrier = q.table::<Carrier>().get(c).cloned()?;
    let (word, folio) = surface_on_page(q, carrier.surface);
    let mut out = vec![match centre_line(q, c) {
        Some(line) => text!("rework-carrier-at", word, folio, line, corner(q, carrier.surface)),
        None => text!("rework-carrier-bent", word, folio),
    }];
    if full {
        let cut = carrier_length(q, c).map(|l| text!("rework-cut-to", mm(crate::cut_to(q, l))));
        out.extend(cut);
        let with = crate::cut_list::carrier_brings(q, &[c]);
        let number =
            |p: &ew_schema::PartRef| Some(crate::part_text::printed_number(q, p)).filter(|n| !n.is_empty());
        let parts = (carrier.part.as_ref().and_then(number).map(Text::bare).into_iter()).chain(
            with.iter().filter_map(|w| {
                let name = number(&w.part)?;
                // Of a part by the metre (a duct's cover) goes as much as of the rail or duct.
                let pieces = (crate::printed_part(q, &w.part))
                    .is_some_and(|p| matches!(p.item.unit, OrderUnit::Piece | OrderUnit::Set));
                Some(if pieces {
                    text!("rework-parts-of", TextArg::Measured(w.qty.to_string()), name)
                } else {
                    Text::bare(name)
                })
            }),
        );
        let parts: Vec<Text> = parts.collect();
        if !parts.is_empty() {
            out.push(joined(parts, ", "));
        }
    }
    Some(joined(out, " \u{b7} "))
}

/// A rail or a duct that goes to another place: both places, the face once where it is the same.
pub(super) fn carrier_moved((base, b): (&Q, Id<Carrier>), (now, a): (&Q, Id<Carrier>)) -> Option<Text> {
    let surface = |q: &Q, c| q.table::<Carrier>().get(c).map(|x| x.surface);
    let face = surface(now, a)?;
    // The line it leaves is measured from the corner of now where both are said from one corner.
    let one_corner = surface(base, b) == Some(face) && corner(base, face) == corner(now, face);
    match (centre_line(base, b), centre_line(now, a)) {
        (Some(from), Some(to)) if one_corner => {
            let (word, folio) = surface_on_page(now, face);
            Some(text!(
                "rework-carrier-at",
                word,
                folio,
                from_to(from, to),
                corner(now, face)
            ))
        }
        _ => Some(from_to(carrier(base, b, false)?, carrier(now, a, false)?)),
    }
}

/// The cut length of a rail or a duct before and after; "—" where its line gives none.
pub(super) fn cut(b: Option<i128>, a: Option<i128>) -> Text {
    let side = |l: Option<i128>| l.map_or_else(|| "\u{2014}".into(), mm);
    text!("rework-cut-from-to", side(b), side(a))
}

/// A duct's width and height before and after.
pub(super) fn duct_size(b: (Nm, Nm), a: (Nm, Nm)) -> Text {
    let side = |(w, h): (Nm, Nm)| {
        let mm = |n: Nm| mm_tenth_short(i128::from(n.0));
        TextArg::Measured(format!("{} \u{d7} {}", mm(w), mm(h)))
    };
    text!("rework-duct-size", side(b), side(a))
}

/// What the list says of a cabinet or a face the release has no layout of.
pub(super) fn left_out(now: &Q, left: &LeftOut) -> Text {
    let cabinet = |e: Id<ew_schema::Enclosure>| {
        let enclosures = now.table::<ew_schema::Enclosure>();
        enclosures
            .get(e)
            .map(|e| crate::layout::cabinet_name(now, e.space))
            .unwrap_or_default()
    };
    match left {
        LeftOut::Cabinet(e) => text!("rework-left-out-cabinet", cabinet(*e)),
        LeftOut::Face(s) => {
            let enclosure = now.table::<MountingSurface>().get(*s).map(|s| s.enclosure);
            let face = face_of(now, *s).map_or_else(
                || text!("surface-the-other"),
                |f| crate::text::surface_the(&f.kind, f.door, f.doors),
            );
            text!(
                "rework-left-out-face",
                face,
                enclosure.map(cabinet).unwrap_or_default(),
                surface_on_page(now, *s).1
            )
        }
    }
}
