// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of the cabinet's rows of the rework list (doc 13 §3.5.3): places in the words of the assembly list
//! ([`crate::text::device_place`]), holes in the hole table's ([`crate::text::made`]), each said in the state it belongs
//! to, the face once where a thing stays on it.

use ew_ids::Id;
use ew_l10n::{List, Text, TextArg};
use ew_schema::{AccessoryKind, Carrier, CarrierRef, Corner, Device, MountingSurface, OrderUnit, Placement};
use ew_units::{Dec3, Nm, Pt2};

use super::LeftOut;
use crate::layout::{
    CarrierLabel, CarrierLabelKind, DevicePlace, Feature, GroupAccessories, Made, Mounted, StripItemKind,
    StripLayout, duct_assembly, face_of, from_datum, rail_assembly, strip_terminals, surface_datum,
};
use crate::text::{
    carrier_label, corner_in_sentence, made, mm, mm_tenth_short, rail_span, rail_start, surface_folio,
    surface_on_page,
};
use crate::{Naming, Q};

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
pub(super) fn joined(items: impl IntoIterator<Item = Text>, between: &str) -> Text {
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
/// measured from now (with whether its size was unknown and whether it is a strip).
pub(super) fn along_rail(now: &Q, to: &DevicePlace, was: (i128, i128, bool, bool), name: &Naming) -> Text {
    let DevicePlace::Rail {
        surface,
        number,
        start,
        from,
        to: end,
        unknown,
        strip,
    } = to
    else {
        return crate::text::device_place(now, to, name);
    };
    let rail = carrier_label(CarrierLabel {
        kind: CarrierLabelKind::Rail,
        n: *number,
    });
    text!(
        "rework-move-rail",
        rail,
        surface_on_page(now, *surface),
        rail_span(was.0, was.1, was.2, was.3),
        rail_span(*from, *end, *unknown, *strip),
        rail_start(*start)
    )
}

/// A device that went across its face: the face once, from where to where, `was` its centre in the face's frame.
pub(super) fn across_face(now: &Q, to: &DevicePlace, was: (i128, i128), name: &Naming) -> Text {
    let DevicePlace::Surface { surface, at, holes } = to else {
        return crate::text::device_place(now, to, name);
    };
    let was = measured(now, *surface, was);
    text!(
        "rework-move-surface",
        surface_on_page(now, *surface),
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

/// A run of neighbours of the rail `rail` that slid by `by` from its start, each written by `name`; `None` without the
/// rail.
pub(super) fn slide(now: &Q, rail: Id<Carrier>, by: i128, items: &[Mounted], name: &Naming) -> Option<Text> {
    let assembly = rail_assembly(now, rail)?;
    let face = surface_on_page(now, assembly.surface);
    let end = rail_start(assembly.start);
    let items = joined(
        items.iter().map(|i| {
            if i.unknown && !i.strip {
                text!("rework-slide-item-centre", name(i.device, None), mm(i.clip))
            } else {
                text!(
                    "rework-slide-item",
                    name(i.device, None),
                    mm(if i.unknown { i.clip } else { i.from })
                )
            }
        }),
        ", ",
    );
    Some(if by > 0 {
        text!("rework-slide-further", face, mm(by), end, items)
    } else {
        text!("rework-slide-nearer", face, mm(-by), end, items)
    })
}

/// A face whose metal is new.
pub(super) fn every_hole(now: &Q, surface: Id<MountingSurface>) -> Text {
    match surface_folio(now, surface) {
        Some(folio) => text!("rework-holes-all", folio),
        None => text!("rework-holes-all-no-page"),
    }
}

/// The holes to make in a face for one thing, grouped by how they are made.
pub(super) fn holes(now: &Q, surface: Id<MountingSurface>, groups: &[HoleGroup]) -> Text {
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
        surface_on_page(now, surface),
        joined(groups, "; "),
        corner(now, surface)
    )
}

/// A hole of the release that nothing stands in any more.
pub(super) fn close_hole(base: &Q, surface: Id<MountingSurface>, hole: &Feature) -> Text {
    let at = (i128::from(hole.at.x.0), i128::from(hole.at.y.0));
    let (x, y) = measured(base, surface, at);
    text!(
        "rework-close",
        surface_on_page(base, surface),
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
    let face = || surface_on_page(q, carrier.surface);
    let mut out = vec![match centre_line(q, c) {
        Some(line) => text!("rework-carrier-at", face(), line, corner(q, carrier.surface)),
        None => match surface_folio(q, carrier.surface) {
            Some(folio) => text!(
                "rework-carrier-bent",
                crate::text::surface_heading(q, carrier.surface),
                folio
            ),
            None => text!("rework-carrier-bent-no-page", face()),
        },
    }];
    if full {
        let cut = crate::text::cut_lengths(&crate::carrier_cuts(q, c), mm).map(|l| text!("rework-cut-to", l));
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
        (Some(from), Some(to)) if one_corner => Some(text!(
            "rework-carrier-at",
            surface_on_page(now, face),
            from_to(from, to),
            corner(now, face)
        )),
        _ => Some(from_to(carrier(base, b, false)?, carrier(now, a, false)?)),
    }
}

/// What a strip that goes in or comes out as one thing holds: its fitted terminals from the first to the last with their
/// count, the end brackets that stand at it on its rail and the accessories in it (an end plate), as far as the project
/// knows them.
pub(super) fn strip(q: &Q, strip: Id<Device>) -> Vec<Text> {
    let mut terminals = strip_terminals(q, strip);
    terminals.retain(|t| crate::is_fitted(q, t.id));
    let designation = |t: &Device| {
        (t.aspects.terminal.as_ref()).map_or_else(String::new, |a| a.designation.as_str().to_owned())
    };
    let mut out: Vec<Text> = match terminals.as_slice() {
        [] => Vec::new(),
        [one] => vec![text!("rework-strip-terminal", designation(one))],
        [first, .., last] => vec![text!(
            "rework-strip-terminals",
            designation(first),
            designation(last),
            terminals.len().to_string()
        )],
    };
    let Some(device) = q.devices().get(strip) else {
        return out;
    };
    // The pieces of each kind and part, in the order they are met.
    let mut pieces: Vec<(Text, String, Dec3)> = Vec::new();
    let mut add = |kind: &AccessoryKind, part: &ew_schema::PartRef, n: Dec3| {
        let (kind, part) = (
            crate::text::accessory_kind(kind),
            crate::part_text::printed_number(q, part),
        );
        match pieces.iter_mut().find(|(k, p, _)| *k == kind && *p == part) {
            Some((_, _, sum)) => *sum = Dec3(sum.0.saturating_add(n.0)),
            None => pieces.push((kind, part, n)),
        }
    };
    if let Some(b) = crate::strip_bracket(q, device) {
        let brackets: usize = (q.idx().placements_of_device(strip))
            .filter_map(|p| match q.table::<Placement>().get(p)?.carrier {
                CarrierRef::Carrier(c) => Some(q.get::<GroupAccessories>(c).count_of(strip)),
                _ => None,
            })
            .sum();
        if let Ok(n @ 1..) = i64::try_from(brackets) {
            add(&AccessoryKind::EndClamp, &b.part, Dec3(n.saturating_mul(1_000)));
        }
    }
    let own = device
        .aspects
        .strip
        .as_ref()
        .map_or(&[][..], |s| s.accessories.as_slice());
    for item in q.get::<StripLayout>(strip).iter() {
        match &item.kind {
            StripItemKind::Accessory(a) => {
                add(
                    a.kind
                        .as_ref()
                        .unwrap_or(&AccessoryKind::Unknown(Default::default())),
                    &a.part,
                    a.qty,
                );
            }
            StripItemKind::Own(i) => {
                if let Some(a) = own.get(*i) {
                    add(&a.kind, &a.part, Dec3::ONE);
                }
            }
            StripItemKind::Terminal(_) => {}
        }
    }
    out.extend(pieces.into_iter().map(|(kind, part, n)| {
        let of = text!("rework-parts-of", TextArg::Measured(n.to_string()), part);
        text!("rework-piece", kind, of)
    }));
    out
}

/// What a rail or a duct is cut to before and after ([`crate::carrier_cuts`]); "—" where its line gives no length.
pub(super) fn cut(b: &[(i128, u32)], a: &[(i128, u32)]) -> Text {
    let side = |cuts| crate::text::cut_lengths(cuts, mm).unwrap_or_else(|| "\u{2014}".into());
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
            let cabinet = enclosure.map(cabinet).unwrap_or_default();
            match surface_folio(now, *s) {
                Some(folio) => text!("rework-left-out-face", face, cabinet, folio),
                None => text!("rework-left-out-face-no-page", face, cabinet),
            }
        }
    }
}
