// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rows the property sheet shows for a layout record (a placement, a carrier, a mounting surface, a hole or a
//! gland, an enclosure, a layout space) and the panel page's Surface view rows, each with the command that edits it.

use super::*;
use crate::commands::{
    CentreThings, EditEnclosure, EditFeature, EditLayoutSpace, MovePlacement, SetSurfaceView,
};
use crate::commands::{Command as _, EditCarrier, EditSurface, HoleChoiceEdit, LayoutRoute, LockPlacement};

/// One row (`<kind>/derived.<name>`) of the placement category, edited by `command` where it has one.
fn row(
    kind: &str,
    name: &str,
    label: impl Into<RowLabel>,
    ty: FieldType,
    (json, text): (Value, String),
    provenance: Provenance,
    command: Option<&str>,
) -> PropRow {
    let path = format!("derived.{name}");
    DerivedRow {
        kind,
        name,
        label: label.into(),
        partner: command.map(|c| {
            (
                path.as_str(),
                EditRoute::Command {
                    command: c.to_owned(),
                },
                false,
            )
        }),
        category: Category::Placement,
        ty,
        value: if json.is_null() {
            RowValue::Absent
        } else {
            RowValue::One { json, text }
        },
        provenance,
        actions: vec![RowAction::Edit],
    }
    .row()
}

pub(super) fn text_row(
    kind: &str,
    name: &str,
    label: impl Into<RowLabel>,
    text: String,
    provenance: Provenance,
    command: Option<&str>,
) -> PropRow {
    let json = Value::String(text.clone());
    row(
        kind,
        name,
        label,
        FieldType::Text,
        (json, text),
        provenance,
        command,
    )
}

fn choice_row(
    kind: &str,
    name: &str,
    label: impl Into<RowLabel>,
    text: String,
    options: Vec<String>,
    command: Option<&str>,
) -> PropRow {
    let json = Value::String(text.clone());
    row(
        kind,
        name,
        label,
        FieldType::Enum { options },
        (json, text),
        Provenance::Authored,
        command,
    )
}

fn bool_row(kind: &str, name: &str, label: impl Into<RowLabel>, on: bool, command: &str) -> PropRow {
    // The grid's yes and no, which a window words in its language.
    let text = if on { "yes" } else { "no" }.to_owned();
    row(
        kind,
        name,
        label,
        FieldType::Bool,
        (Value::Bool(on), text),
        Provenance::Authored,
        Some(command),
    )
}

fn derived_of(via: crate::Text) -> Provenance {
    Provenance::Derived { via }
}

/// The rows of a layout record; `None` for any other kind or a missing record. Several things of one face are
/// [`things_section`]'s; a section over several other layout records shows the first one's rows read-only.
pub(crate) fn layout_rows(q: &Q, kind: Kind, targets: &[Uuid]) -> Option<Vec<PropRow>> {
    let id = *targets.first()?;
    let mut rows = match kind {
        Kind::Placement => placement_rows(q, Id::from_uuid(id))?,
        Kind::Carrier => carrier_rows(q, Id::from_uuid(id))?,
        Kind::MountingSurface => surface_rows(q, Id::from_uuid(id))?,
        Kind::SurfaceFeature => feature_rows(q, Id::from_uuid(id))?,
        Kind::Enclosure => {
            let e = q.table::<Enclosure>().get(Id::from_uuid(id))?;
            let [x, y, z] = e.pose.t;
            let text = [x, y, z]
                .iter()
                .map(|n| mm_sheet(i128::from(n.0), comma(q)))
                .collect::<Vec<_>>()
                .join(list_sep(q));
            vec![text_row(
                "enclosure",
                "position",
                text!("field-word-position"),
                format!("{text} mm"),
                Provenance::Authored,
                Some(EditEnclosure::NAME),
            )]
        }
        Kind::LayoutSpace => {
            let s = q.table::<LayoutSpace>().get(Id::from_uuid(id))?;
            let name = s.name.as_ref().map(|n| n.as_str().to_owned());
            let json = name.clone().map_or(Value::Null, Value::String);
            vec![row(
                "layout_space",
                "name",
                text!("field-word-name"),
                FieldType::Text,
                (json, name.unwrap_or_default()),
                Provenance::Authored,
                Some(EditLayoutSpace::NAME),
            )]
        }
        _ => return None,
    };
    if targets.len() > 1 {
        for r in &mut rows {
            r.route = EditRoute::ReadOnly(FieldReadOnly::NoCommand);
            r.actions.clear();
        }
    }
    Some(rows)
}

/// The corners a surface's Measured from row offers, by their stored names, after the project's.
pub(super) const CORNERS: [&str; 4] = ["bottom_left", "bottom_right", "top_left", "top_right"];

/// The stored name of a corner (`bottom_left`).
fn corner_name(c: &ew_schema::Corner) -> &'static str {
    use ew_schema::Corner as C;
    match c {
        C::BottomLeft | C::Unknown(_) => CORNERS[0],
        C::BottomRight => CORNERS[1],
        C::TopLeft => CORNERS[2],
        C::TopRight => CORNERS[3],
    }
}

/// The corner of its stored name (`bottom_left`); `None` for another word.
pub(super) fn corner_named(name: &str) -> Option<ew_schema::Corner> {
    use ew_schema::Corner as C;
    [C::BottomLeft, C::BottomRight, C::TopLeft, C::TopRight]
        .into_iter()
        .find(|c| corner_name(c) == name)
}

/// The words of an option of a surface's Measured from row, for the shell: a corner by its stored name ("Bottom
/// left"), the project's as `project:<corner>` ("The project's: Bottom left"); `None` for another word.
pub fn corner_choice_words(option: &str) -> Option<crate::Text> {
    match option.strip_prefix("project:") {
        Some(c) => Some(text!(
            "surface-datum-project",
            ew_derive::text::corner(&corner_named(c)?)
        )),
        None => Some(ew_derive::text::corner(&corner_named(option)?)),
    }
}

/// The words of an option of a door's Hinge row, for the shell ("Left", "Right"); `None` for another word.
pub fn hinge_choice_words(option: &str) -> Option<crate::Text> {
    match option {
        "left" => Some(ew_derive::text::hinge(&ew_schema::Hinge::Left)),
        "right" => Some(ew_derive::text::hinge(&ew_schema::Hinge::Right)),
        _ => None,
    }
}

/// A surface's rows (doc 12 §10.6): Width and Height of its sheet, a door's Hinge, the Edge margin, Measured
/// from (its own corner, or `project:<corner>`, the project's) and PE bond, each through `layout.surface.edit`.
fn surface_rows(q: &Q, id: Id<MountingSurface>) -> Option<Vec<PropRow>> {
    let s = q.table::<MountingSurface>().get(id)?;
    let k = "mounting_surface";
    let cmd = Some(EditSurface::NAME);
    let mm = |n: ew_units::Nm| mm_sheet_with_unit(i128::from(n.0), comma(q));
    let mut rows = Vec::new();
    if let Some((w, h)) = ew_derive::layout::sheet_size(s) {
        rows.push(text_row(
            k,
            "width",
            text!("field-word-width"),
            mm(w),
            Provenance::Authored,
            cmd,
        ));
        rows.push(text_row(
            k,
            "height",
            text!("field-word-height"),
            mm(h),
            Provenance::Authored,
            cmd,
        ));
    }
    if s.kind == ew_schema::SurfaceKind::Door {
        let hinge = match s.hinge {
            Some(ew_schema::Hinge::Right) => "right",
            _ => "left",
        };
        rows.push(choice_row(
            k,
            "hinge",
            text!("field-word-hinge"),
            hinge.to_owned(),
            vec!["left".to_owned(), "right".to_owned()],
            cmd,
        ));
    }
    if s.kind != ew_schema::SurfaceKind::Plate {
        let margin = s.edge_margin.map(mm).unwrap_or_default();
        let json = s
            .edge_margin
            .map_or(Value::Null, |_| Value::String(margin.clone()));
        rows.push(row(
            k,
            "edge_margin",
            text!("field-word-edge-margin"),
            FieldType::Text,
            (json, margin),
            Provenance::Authored,
            cmd,
        ));
    }
    let project = format!(
        "project:{}",
        corner_name(&q.project().settings.workshop.datum.clone().unwrap_or_default())
    );
    let current = s
        .datum
        .as_ref()
        .map_or_else(|| project.clone(), |c| corner_name(c).to_owned());
    let options = std::iter::once(project)
        .chain(CORNERS.iter().map(|c| (*c).to_owned()))
        .collect();
    rows.push(choice_row(
        k,
        "measured_from",
        text!("field-word-measured-from"),
        current,
        options,
        cmd,
    ));
    rows.push(bool_row(
        k,
        "pe_bond",
        text!("field-word-pe-bond"),
        s.pe_bond,
        EditSurface::NAME,
    ));
    let holes = q.get::<ew_derive::layout::SurfaceFeatures>(id).len();
    rows.push(text_row(
        k,
        "holes",
        text!("field-mounting-surface-derived-holes"),
        holes.to_string(),
        derived_of(text!("via-hole-table")),
        None,
    ));
    Some(rows)
}

/// A hole's or a gland's rows (doc 12 §10.6, §12.6): Place, its Centre X and Centre Y from the surface's datum
/// through `layout.centre`; then Hole: Kind, Size and For through `layout.feature.edit`, and Made, read-only: by hand,
/// or for the gland of its cable, with Select the cable; a cable's gland then its Gland, read-only, as the cable's
/// sheet names it.
fn feature_rows(q: &Q, id: Id<ew_schema::SurfaceFeature>) -> Option<Vec<PropRow>> {
    let f = q.table::<ew_schema::SurfaceFeature>().get(id)?;
    let s = q.table::<MountingSurface>().get(f.surface)?;
    let k = "surface_feature";
    let cmd = Some(EditFeature::NAME);
    let kinds = ew_schema::HoleKind::ALL
        .iter()
        .map(|k| k.word().to_owned())
        .collect();
    let kind = f.hole.kind().map(ew_schema::HoleKind::word).unwrap_or_default();
    let centre = ew_derive::layout::from_datum(q, s, (i128::from(f.at.x.0), i128::from(f.at.y.0)));
    let purpose = f
        .purpose
        .neutral_or_first()
        .map(str::to_owned)
        .unwrap_or_default();
    let cable = f.cable.filter(|c| q.devices().get(*c).is_some());
    let made_words = match cable {
        Some(c) => text!("hole-made-for-cable", tag(q, c)),
        None if f.for_cable => text!("hole-made-for-gone-cable"),
        None => text!("hole-made-by-hand"),
    };
    let mut made = phrase_row(
        k,
        "made",
        text!("field-surface-feature-derived-made"),
        vec![made_words],
        Provenance::Authored,
    );
    made.link = cable.map(|c| crate::output::properties::RowLink {
        label: text!("hole-cable-select"),
        actions: vec![("select.set", json!({ "ids": [c.as_uuid().to_string()] }))],
    });
    let mut rows = place_rows(q, k, s, centre, None);
    let mut hole = vec![
        choice_row(
            k,
            "kind",
            text!("field-surface-feature-derived-kind"),
            kind.to_owned(),
            kinds,
            cmd,
        ),
        text_row(
            k,
            "size",
            text!("field-surface-feature-derived-size"),
            f.hole.to_string(),
            Provenance::Authored,
            cmd,
        ),
        text_row(
            k,
            "purpose",
            text!("field-surface-feature-derived-purpose"),
            purpose,
            Provenance::Authored,
            cmd,
        ),
        made,
    ];
    // A cable's gland names its part as the cable's Gland row does ("proposed for 11 mm" where the program chose it by
    // the cable's outer diameter); it is chosen on the cable, which Made selects.
    if let Some(g) = cable.and_then(|c| crate::output::properties::cable_gland(q, c)) {
        let (part, via) = crate::output::properties::gland_part(q, &g);
        hole.push(text_row(
            k,
            "gland",
            text!("field-surface-feature-derived-gland"),
            part,
            via.map_or(Provenance::Authored, derived_of),
            None,
        ));
    }
    for r in &mut hole {
        r.category = Category::Hole;
    }
    rows.extend(hole);
    Some(rows)
}

/// The words under the Place rows of a free thing (doc 12-3d §12.6): where its centre is measured from, in the face's
/// own words; with `many` things, that a measure typed there is given to all of them.
pub(super) fn place_note(q: &Q, s: &MountingSurface, many: Option<usize>) -> crate::Text {
    let corner = ew_derive::text::corner_in_sentence(&ew_derive::layout::surface_datum(q, s));
    let face = ew_derive::text::surface_words(q, s.id);
    let seen = ew_derive::text::surface_seen(&s.kind);
    match many {
        None => text!("place-measured", corner, face, seen),
        Some(n) => text!("place-measured-many", corner, face, seen, n.to_string()),
    }
}

/// The Place rows of one free thing: Centre X and Centre Y from the surface's datum, through `layout.centre`, the line
/// that says where they count from under them.
fn place_rows(
    q: &Q,
    k: &str,
    s: &MountingSurface,
    centre: (i128, i128),
    many: Option<usize>,
) -> Vec<PropRow> {
    let mut rows: Vec<PropRow> = [
        ("centre_x", text!("field-word-centre-x"), centre.0),
        ("centre_y", text!("field-word-centre-y"), centre.1),
    ]
    .into_iter()
    .map(|(name, label, v)| {
        let mut r = text_row(
            k,
            name,
            label,
            mm_sheet_with_unit(v, comma(q)),
            Provenance::Authored,
            Some(CentreThings::NAME),
        );
        r.category = Category::Place;
        r
    })
    .collect();
    if let Some(last) = rows.last_mut() {
        last.note = Some(place_note(q, s, many));
    }
    rows
}

/// The quarter turns of a pose (0 when it is no quarter turn).
pub(super) fn quarter(pose: &ew_units::Pose3) -> u8 {
    Quarter::of(pose.q).map_or(0, Quarter::k)
}

const ROTATIONS: [&str; 4] = ["0°", "90°", "180°", "270°"];
pub(super) const RAIL_TURNS: [&str; 2] = ["Normal", "Flipped"];

/// A placement's rows.
fn placement_rows(q: &Q, id: Id<Placement>) -> Option<Vec<PropRow>> {
    let p = q.table::<Placement>().get(id)?;
    let k = "placement";
    let mut rows = Vec::new();
    let geom = q.get::<PlacementGeometry>(id).as_ref().clone();
    // Place first (doc 12-3d §12.6): a free placement's centre from its surface's datum, on the plate as on every face;
    // on a rail its position along it from the end the assembly list counts from.
    match &p.carrier {
        CarrierRef::Surface(s) => {
            if let (Some(s), Some(g)) = (q.table::<MountingSurface>().get(*s), &geom) {
                let centre = ew_derive::layout::centre_from_datum(q, s, g.footprint);
                rows.extend(place_rows(q, k, s, centre, None));
            }
        }
        CarrierRef::Carrier(c) => {
            let s = ew_derive::layout::rail_position(q, *c, i128::from(p.pose.t[0].0));
            let mut r = text_row(
                k,
                "position",
                text!("field-word-position"),
                mm_sheet_with_unit(s, comma(q)),
                Provenance::Authored,
                Some(MovePlacement::NAME),
            );
            r.category = Category::Place;
            r.note = ew_derive::layout::rail_assembly(q, *c).and_then(|a| {
                let rail = ew_derive::layout::carrier_label(q, *c)?;
                Some(text!(
                    "place-along-rail",
                    ew_derive::text::carrier_label(rail),
                    ew_derive::text::rail_start(a.start)
                ))
            });
            rows.push(r);
        }
        CarrierRef::Unknown(_) => {}
    }
    // The device as a link, as the sheet's other links are: its ID the value, its tag the words.
    rows.push(row(
        k,
        "device",
        text!("field-word-device"),
        FieldType::Link {
            kind: "device".to_owned(),
        },
        (Value::String(p.device.as_uuid().to_string()), tag(q, p.device)),
        Provenance::Authored,
        None,
    ));
    let device = q.devices().get(p.device);
    // The part the placement stands for (`ew_derive::layout::realisation`; the device's own place without a part: none,
    // "—"); each choice a part use by its word (one of two blocks of one copy with its number, `realised_use_word`); a
    // placement left without a use by the use it names, in the same words as EW-LAY-003.
    let mut options: Vec<String> = Vec::new();
    if let Some(d) = &device {
        for u in mountable_uses(q, d, &p.carrier) {
            let n = realised_use_word(q, d, &u.part, u.added);
            if !n.is_empty() && !options.contains(&n) {
                options.push(n);
            }
        }
    }
    let stands = (device.as_ref()).map(|d| (d, ew_derive::layout::realisation(q, d, p)));
    let current = match &stands {
        Some((d, s)) => (s.part.as_ref())
            .map(|r| realised_use_word(q, d, r, s.added))
            .unwrap_or_default(),
        None => (p.part.as_ref())
            .map(|r| part_number(q, r.copy))
            .unwrap_or_default(),
    };
    let mut part_row = choice_row(
        k,
        "realised_part",
        text!("field-word-realised-part"),
        current,
        options,
        Some(MovePlacement::NAME),
    );
    // Its source is the primary part only where it names no part and realises a use; the device's own place without a
    // part has none.
    if p.part.is_none()
        && (stands.as_ref()).is_some_and(|(_, s)| matches!(s.realised, ew_schema::Realised::Use(_)))
    {
        part_row.provenance = derived_of(text!("via-primary-part"));
    }
    rows.push(part_row);
    let turn = quarter(&p.pose);
    // A door, a wall, the top or the bottom: the surface in words and the centre from its datum.
    let face = match &p.carrier {
        CarrierRef::Surface(s) => q
            .table::<MountingSurface>()
            .get(*s)
            .filter(|s| s.kind != ew_schema::SurfaceKind::Plate)
            .cloned(),
        _ => None,
    };
    // The value is the rail's, the duct's or the surface's ID, which a window words in its language
    // (`Session::layout_words`); the text is its English words.
    let (carrier_text, on_rail, value) = match &p.carrier {
        CarrierRef::Carrier(c) => (
            q.table::<Carrier>()
                .get(*c)
                .map(|c| carrier_label(q, c))
                .unwrap_or_default(),
            true,
            Some(c.as_uuid()),
        ),
        CarrierRef::Surface(s) => (
            q.table::<MountingSurface>()
                .get(*s)
                .map(|s| surface_name(q, s))
                .unwrap_or_default(),
            false,
            Some(s.as_uuid()),
        ),
        // A carrier of a newer format: no words.
        CarrierRef::Unknown(_) => (String::new(), false, None),
    };
    let mut carrier_row = text_row(
        k,
        "carrier",
        text!("field-word-carrier"),
        carrier_text,
        Provenance::Authored,
        None,
    );
    if let (Some(v), RowValue::One { json, .. }) = (value, &mut carrier_row.value) {
        *json = Value::String(v.to_string());
    }
    rows.push(carrier_row);
    if let (Some(s), Some(g)) = (&face, &geom) {
        let mech = g
            .part
            .as_ref()
            .and_then(|r| q.table::<LibCopy<Part>>().get(r.copy))
            .and_then(|c| c.item.mech.clone());
        if let Some(m) = mech.filter(|m| m.width.is_some() && m.height.is_some()) {
            // The front's shape by its measure, in no language: "Ø 30 mm" round, "65 × 65 mm" a rectangle.
            let (w, h) = (m.width.unwrap_or_default(), m.height.unwrap_or_default());
            let text = if m.front_is_round() {
                format!("\u{d8} {} mm", mm_sheet(i128::from(w.0), comma(q)))
            } else {
                format!(
                    "{} \u{d7} {} mm",
                    mm_sheet(i128::from(w.0), comma(q)),
                    mm_sheet(i128::from(h.0), comma(q))
                )
            };
            rows.push(text_row(
                k,
                "front",
                text!("field-word-front"),
                text,
                derived_of(text!("via-part")),
                None,
            ));
        }
        // What reaches inside the cabinet: behind a door, its inside depth on a bottom, a top or a side.
        let (inside, inside_label) = if s.kind == ew_schema::SurfaceKind::Door {
            ("behind_door", text!("field-word-behind-door"))
        } else {
            ("inside_depth", text!("field-placement-derived-inside-depth"))
        };
        match ew_derive::layout::behind_door(q, id) {
            Some(d) => {
                let text = mm_sheet_with_unit(i128::from(d.0), comma(q));
                rows.push(text_row(
                    k,
                    inside,
                    inside_label,
                    text,
                    derived_of(text!("via-part")),
                    None,
                ));
            }
            // A device in a door without a depth (doc 12 §7): the closed door is not checked for it.
            None if s.kind == ew_schema::SurfaceKind::Door => {
                rows.push(phrase_row(
                    k,
                    "behind_door",
                    text!("field-word-behind-door"),
                    vec![depth_unknown()],
                    derived_of(text!("via-part")),
                ));
            }
            None => {}
        }
    }
    let (rotation, options) = if on_rail {
        (
            RAIL_TURNS[usize::from(turn == 2)].to_owned(),
            RAIL_TURNS.iter().map(|s| (*s).to_owned()).collect(),
        )
    } else {
        (
            ROTATIONS[usize::from(turn)].to_owned(),
            ROTATIONS.iter().map(|s| (*s).to_owned()).collect(),
        )
    };
    rows.push(choice_row(
        k,
        "rotation",
        text!("field-word-rotation"),
        rotation,
        options,
        Some(MovePlacement::NAME),
    ));
    rows.push(bool_row(
        k,
        "locked",
        text!("field-word-locked"),
        p.locked,
        LockPlacement::NAME,
    ));
    // Derived rows with provenance. The label as the first panel page, in page order, whose surface view shows the
    // placement's surface prints it; no row without one.
    if let Some(page) = showing_page(q, &p.carrier) {
        let label = q.get::<LayoutLabel>((id, page, LabelMode::Abbreviated));
        rows.push(text_row(
            k,
            "label",
            text!("field-word-label"),
            (*label).clone(),
            derived_of(text!("via-layout-label")),
            None,
        ));
    }
    if let Some(g) = &geom {
        let w = i128::from(g.footprint.max().x.0) - i128::from(g.footprint.min().x.0);
        let h = i128::from(g.footprint.max().y.0) - i128::from(g.footprint.min().y.0);
        let footprint = if g.unknown {
            // A part without a size: a word of the program, which the window renders in its language.
            phrase_row(
                k,
                "footprint",
                text!("field-word-footprint"),
                vec![text!("footprint-unknown")],
                derived_of(text!("via-part")),
            )
        } else {
            text_row(
                k,
                "footprint",
                text!("field-word-footprint"),
                format!("{} \u{d7} {} mm", mm_sheet(w, comma(q)), mm_sheet(h, comma(q))),
                derived_of(text!("via-part")),
                None,
            )
        };
        rows.push(footprint);
        let clearance = g
            .part
            .as_ref()
            .and_then(|r| q.table::<LibCopy<Part>>().get(r.copy))
            .and_then(|c| c.item.mech.as_ref().and_then(|m| m.clearance.clone()));
        let words = match clearance {
            Some(c)
                if c.left.0 != 0 || c.right.0 != 0 || c.top.0 != 0 || c.bottom.0 != 0 || c.front.0 != 0 =>
            {
                text!(
                    "clearance-sides",
                    mm_sheet(i128::from(c.left.0), comma(q)),
                    mm_sheet(i128::from(c.right.0), comma(q)),
                    mm_sheet(i128::from(c.top.0), comma(q)),
                    mm_sheet(i128::from(c.bottom.0), comma(q)),
                    mm_sheet(i128::from(c.front.0), comma(q))
                )
            }
            _ => text!("clearance-none"),
        };
        rows.push(phrase_row(
            k,
            "clearance",
            text!("field-word-clearance"),
            vec![words],
            derived_of(text!("via-part")),
        ));
        // On the plate: what it takes out of it, and the room to the closed door where the enclosure part gives it.
        if face.is_none() {
            let room = q
                .table::<MountingSurface>()
                .get(g.surface)
                .and_then(|s| ew_derive::layout::enclosure_section(q, s.enclosure))
                .and_then(|s| s.usable_depth);
            let reach = match (ew_derive::layout::reach(q, id), room) {
                (None, _) => ew_derive::text!("placement-depth-unknown"),
                (Some(n), None) => ew_derive::text!("placement-reaches", mm_sheet(i128::from(n.0), comma(q))),
                (Some(n), Some(r)) => ew_derive::text!(
                    "placement-reaches-room",
                    mm_sheet(i128::from(n.0), comma(q)),
                    mm_sheet(i128::from(r.0), comma(q))
                ),
            };
            // A sentence the window words in its language and wraps as prose.
            rows.push(phrase_row(
                k,
                "reaches",
                text!("field-word-reaches"),
                vec![reach],
                derived_of(text!("via-part")),
            ));
        }
        rows.extend(ways_row(q, id));
    }
    if let Some(s) = placement_surface(q, id) {
        let pattern = ew_derive::layout::placement_holes(q, id);
        rows.extend(hole_rows(
            q,
            k,
            &s,
            HoleOwner::Placement(id),
            &pattern,
            &p.hole_choices,
        ));
    }
    Some(rows)
}

/// The surface a placement stands on, by its geometry (on a rail: the rail's surface).
pub(super) fn placement_surface(q: &Q, id: Id<Placement>) -> Option<std::sync::Arc<MountingSurface>> {
    let s = q
        .get::<ew_derive::layout::PlacementGeometry>(id)
        .as_ref()
        .as_ref()?
        .surface;
    q.table::<MountingSurface>().get(s).cloned()
}

/// Whose holes a Holes section lists.
#[derive(Clone, Copy)]
enum HoleOwner {
    Placement(Id<Placement>),
    Carrier(Id<Carrier>),
}

/// The words of how a hole is made, for a row's chip: "Ø 22.3", "Ø 4.2 · tap M5", "92 × 92" (the chip puts "tap" in
/// the window's language).
fn made_chip(m: &ew_derive::layout::Made) -> crate::Text {
    use ew_derive::layout::Made;
    let d = |n: ew_units::Nm| format!("\u{d8} {}", ew_derive::mm_tenth(i128::from(n.0)));
    match m {
        Made::Drill { d: n } | Made::Punch { d: n } => crate::Text::bare(d(*n)),
        Made::Tap { drill, screw } => text!(
            "via-hole-tap",
            d(*drill),
            screw.mm().unwrap_or_default().to_string()
        ),
        Made::Cut { w, h, .. } => crate::Text::bare(format!(
            "{} \u{d7} {}",
            ew_derive::mm_tenth_short(i128::from(w.0)),
            ew_derive::mm_tenth_short(i128::from(h.0))
        )),
    }
}

/// The Holes rows of a placement or a carrier (doc 12 §10.6): per hole of its pattern, `holes[i]`, its centre from
/// the surface's datum ("270, 480 mm") with its number and how it is made in the chip, "moved" where its choice moved
/// it (typing X and Y moves it, Reset puts it back), and `holes[i].omit`, Leave out; both through
/// `layout.hole_choice`. A hole left out has no centre and no number.
fn hole_rows(
    q: &Q,
    kind: &str,
    s: &MountingSurface,
    owner: HoleOwner,
    pattern: &[(ew_units::Pt2, ew_schema::Hole)],
    choices: &[ew_schema::HoleChoice],
) -> Vec<PropRow> {
    use ew_derive::layout::Owner;
    let features = q.get::<ew_derive::layout::SurfaceFeatures>(s.id);
    let named = match owner {
        HoleOwner::Placement(p) => ew_derive::layout::part_holes(q, p),
        HoleOwner::Carrier(_) => Vec::new(),
    };
    let cmd = Some(HoleChoiceEdit::NAME);
    let mut rows = Vec::new();
    for (i, (at, _)) in pattern.iter().enumerate() {
        let Ok(index) = u16::try_from(i) else { break };
        let me = match owner {
            HoleOwner::Placement(p) => Owner::Placement { p, index },
            HoleOwner::Carrier(c) => Owner::Carrier { c, index },
        };
        let choice = ew_derive::layout::choice_for(choices, i, named.get(i));
        let omitted = choice.is_some_and(|c| c.omit);
        let feature = features.iter().find(|f| f.owners.contains(&me));
        let name = format!("holes[{i}]");
        let (hole_word, omit_word) = match owner {
            HoleOwner::Placement(_) => (
                text!("field-placement-derived-holes-item"),
                text!("field-placement-derived-holes-item-omit"),
            ),
            HoleOwner::Carrier(_) => (
                text!("field-carrier-derived-holes-item"),
                text!("field-carrier-derived-holes-item-omit"),
            ),
        };
        let label = RowLabel::numbered(hole_word, i + 1);
        let mut r = if let (Some(f), false) = (feature, omitted) {
            let (x, y) = ew_derive::layout::from_datum(q, s, (i128::from(f.at.x.0), i128::from(f.at.y.0)));
            let text = format!(
                "{}{}{} mm",
                mm_sheet(x, comma(q)),
                list_sep(q),
                mm_sheet(y, comma(q))
            );
            let via = text!("via-hole", f.no.to_string(), made_chip(&f.made));
            let provenance = if choice.is_some_and(|c| c.offset.is_some()) {
                Provenance::Overridden {
                    note: text!("via-hole-moved", via),
                }
            } else {
                derived_of(via)
            };
            text_row(kind, &name, label, text, provenance, cmd)
        } else {
            let _ = at;
            text_row(
                kind,
                &name,
                label,
                String::new(),
                Provenance::Overridden {
                    note: text!("via-hole-left-out"),
                },
                cmd,
            )
        };
        if choice.is_some() {
            r.actions.push(RowAction::Reset);
        }
        rows.push(r);
        rows.push(bool_row(
            kind,
            &format!("holes[{i}].omit"),
            omit_word,
            omitted,
            HoleChoiceEdit::NAME,
        ));
    }
    rows
}

/// The Realised part row's word of a part use of `device`, a choice it offers and reads back: its printed part number,
/// and " · 2" after it where [`ew_derive::layout::use_name`] names its added-part number (one of two blocks of one
/// copy); the window words it with [`realised_part_choice_words`].
pub(crate) fn realised_use_word(
    q: &Q,
    device: &Device,
    part: &ew_schema::PartRef,
    added: Option<u16>,
) -> String {
    let number = ew_derive::printed_number(q, part);
    match ew_derive::layout::shared_added(device, part, added) {
        Some(n) => format!("{number} \u{b7} {n}"),
        None => number,
    }
}

/// The words of a choice of a placement's Realised part row ([`realised_use_word`]), for the shell: "EW-GEN-MCB-4 ·
/// added part 2" for one with an added-part number; `None` for a part number alone.
pub fn realised_part_choice_words(option: &str) -> Option<crate::Text> {
    let (number, n) = option.rsplit_once(" \u{b7} ")?;
    Some(ew_derive::layout::added_use_name(
        number.to_owned(),
        n.parse().ok()?,
    ))
}

/// The part uses of the device that the Realised part row offers for a placement on `on`: the mountable uses,
/// those whose part mounts (a mount kind other than `none` and `on_parent`) or has no mount kind (an unknown
/// footprint), and on a rail only those whose mount kind the rail's profile does not refuse. `layout.move {part}`
/// judges the same: on a surface it refuses a `none` or `on_parent` part use, so the row offers mounting parts only.
fn mountable_uses<'d>(q: &Q, device: &'d Device, on: &CarrierRef) -> Vec<&'d ew_schema::PartUse> {
    let profile = match on {
        CarrierRef::Carrier(c) => q.table::<Carrier>().get(*c).and_then(|c| match &c.params {
            CarrierParams::Rail(r) => Some(r.profile.clone()),
            _ => None,
        }),
        _ => None,
    };
    device
        .parts
        .iter()
        .filter(|u| {
            let mount = q
                .table::<LibCopy<Part>>()
                .get(u.part.copy)
                .and_then(|c| c.item.mech.as_ref().and_then(|m| m.mount_kind.clone()));
            let mounts = !matches!(
                mount,
                Some(ew_schema::MountKind::None | ew_schema::MountKind::OnParent)
            );
            mounts
                && profile
                    .as_ref()
                    .is_none_or(|r| fits_rail(mount.as_ref(), r) != Fit::DoesNotFit)
        })
        .collect()
}

/// The surface a placement on `on` sits on: its carrier's, or the surface itself.
pub(crate) fn surface_of(q: &Q, on: &CarrierRef) -> Option<Id<MountingSurface>> {
    match on {
        CarrierRef::Carrier(c) => q.table::<Carrier>().get(*c).map(|c| c.surface),
        CarrierRef::Surface(s) => Some(*s),
        CarrierRef::Unknown(_) => None,
    }
}

/// The first panel page, in page order, whose surface view shows the surface of a placement on `on`.
pub(crate) fn showing_page(q: &Q, on: &CarrierRef) -> Option<Id<Page>> {
    let surface = surface_of(q, on)?;
    let order = q.get::<DrawnPageOrder>(());
    q.pages()
        .iter()
        .filter(|(_, pg)| pg.kind == PageType::PanelLayout)
        .map(|(id, _)| id)
        .filter(|id| {
            q.get::<PageSurfaceView>(*id)
                .as_ref()
                .as_ref()
                .is_some_and(|v| v.surface == surface)
        })
        .min_by_key(|id| (order.position(PageRef::Drawn(*id)).unwrap_or(usize::MAX), *id))
}

/// The project's part copies of `kind`, by part number.
pub(super) fn project_parts_of(q: &Q, kind: PartKind) -> Vec<(Id<Part>, String)> {
    let mut out: Vec<(Id<Part>, String)> = q
        .table::<LibCopy<Part>>()
        .iter()
        .filter(|(_, c)| c.item.kind == kind)
        .map(|(id, c)| (id, c.item.part_number.as_str().to_owned()))
        .collect();
    out.sort_by(|a, b| ew_mltext::natural_cmp(&a.1, &b.1).then(a.0.cmp(&b.0)));
    out
}

/// A carrier's rows.
fn carrier_rows(q: &Q, id: Id<Carrier>) -> Option<Vec<PropRow>> {
    let c = q.table::<Carrier>().get(id)?;
    let k = "carrier";
    let rail = c.kind == CarrierKind::Rail;
    let part_kind = if rail { PartKind::Rail } else { PartKind::Duct };
    let options: Vec<String> = project_parts_of(q, part_kind)
        .into_iter()
        .map(|(_, n)| n)
        .collect();
    let current = c
        .part
        .as_ref()
        .map(|p| part_number(q, p.copy))
        .unwrap_or_default();
    let mut rows = vec![choice_row(
        k,
        "part",
        text!("field-word-part"),
        current,
        options,
        Some(EditCarrier::NAME),
    )];
    let length = path_length(&c.path);
    let surface = q.table::<MountingSurface>().get(c.surface);
    let to_datum = |p: (i128, i128)| {
        surface
            .as_ref()
            .map_or(p, |s| ew_derive::layout::from_datum(q, s, p))
    };
    let push_straight_coords = |rows: &mut Vec<PropRow>, a: RailAxis, length_editable: bool| {
        let start_pt = (i128::from(a.start.x.0), i128::from(a.start.y.0));
        let (du, dv) = a.dir.rotate((a.length, 0));
        let end_pt = (start_pt.0 + du, start_pt.1 + dv);
        let (sx, sy) = to_datum(start_pt);
        let (ex, ey) = to_datum(end_pt);
        for (name, label, v) in [
            ("start_x", text!("field-word-start-x"), sx),
            ("start_y", text!("field-word-start-y"), sy),
        ] {
            rows.push(text_row(
                k,
                name,
                label,
                mm_sheet_with_unit(v, comma(q)),
                Provenance::Authored,
                Some(EditCarrier::NAME),
            ));
        }
        rows.push(text_row(
            k,
            "length",
            text!("field-word-length"),
            mm_sheet_with_unit(a.length, comma(q)),
            if length_editable {
                Provenance::Authored
            } else {
                derived_of(text!("via-path"))
            },
            length_editable.then_some(EditCarrier::NAME),
        ));
        rows.push(text_row(
            k,
            "end_x",
            text!("field-word-end-x"),
            mm_sheet_with_unit(ex, comma(q)),
            derived_of(text!("via-path")),
            None,
        ));
        let mut end_y = text_row(
            k,
            "end_y",
            text!("field-word-end-y"),
            mm_sheet_with_unit(ey, comma(q)),
            derived_of(text!("via-path")),
            None,
        );
        end_y.note = surface.as_ref().map(|s| place_note(q, s, None));
        rows.push(end_y);
    };
    match (&c.params, RailAxis::of(&c.path)) {
        (CarrierParams::Rail(r), axis) if rail => {
            rows.push(phrase_row(
                k,
                "profile",
                text!("field-word-profile"),
                vec![ew_derive::text::mount_kind(&r.profile)],
                Provenance::Authored,
            ));
            if let Some(a) = axis {
                push_straight_coords(&mut rows, a, true);
                let items = rail_items(q, id);
                let free = free_length(a.length, &items, &brackets(&items));
                rows.push(text_row(
                    k,
                    "free_length",
                    text!("field-word-free-length"),
                    mm_sheet_with_unit(free, comma(q)),
                    derived_of(text!("via-rail-length")),
                    None,
                ));
            }
        }
        (CarrierParams::Duct(d), axis) => {
            rows.push(text_row(
                k,
                "width",
                text!("field-word-width"),
                mm_sheet_with_unit(i128::from(d.width.0), comma(q)),
                Provenance::Authored,
                Some(EditCarrier::NAME),
            ));
            rows.push(text_row(
                k,
                "height",
                text!("field-word-height"),
                mm_sheet_with_unit(i128::from(d.height.0), comma(q)),
                Provenance::Authored,
                Some(EditCarrier::NAME),
            ));
            if let Some(a) = axis {
                push_straight_coords(&mut rows, a, true);
            } else {
                if let Some(p0) = c.path.first() {
                    let (sx, sy) = to_datum((i128::from(p0.x.0), i128::from(p0.y.0)));
                    rows.push(text_row(
                        k,
                        "start_x",
                        text!("field-word-start-x"),
                        mm_sheet_with_unit(sx, comma(q)),
                        Provenance::Authored,
                        Some(EditCarrier::NAME),
                    ));
                    let mut start_y = text_row(
                        k,
                        "start_y",
                        text!("field-word-start-y"),
                        mm_sheet_with_unit(sy, comma(q)),
                        Provenance::Authored,
                        Some(EditCarrier::NAME),
                    );
                    start_y.note = surface.as_ref().map(|s| place_note(q, s, None));
                    rows.push(start_y);
                }
                rows.push(text_row(
                    k,
                    "length",
                    text!("field-word-length"),
                    mm_sheet_with_unit(length, comma(q)),
                    derived_of(text!("via-path")),
                    None,
                ));
            }
            rows.extend(fill_rows(q, id, d));
        }
        _ => {}
    }
    rows.push(bool_row(
        k,
        "pe_bond",
        text!("field-word-pe-bond"),
        c.pe_bond,
        EditCarrier::NAME,
    ));
    if let Some(s) = q.table::<MountingSurface>().get(c.surface) {
        let pattern = ew_derive::layout::carrier_fixings(c, &q.project().settings.workshop);
        rows.extend(hole_rows(
            q,
            k,
            s,
            HoleOwner::Carrier(id),
            &pattern,
            &c.hole_choices,
        ));
    }
    Some(rows)
}

/// A duct's fill rows (doc 12 §8.6, §12.5): its inner area with where it comes from, its fill where fullest against
/// the limit (with the note that it read default diameters) and the wires along it.
fn fill_rows(q: &Q, id: Id<Carrier>, d: &ew_schema::DuctParams) -> Vec<PropRow> {
    use ew_derive::layout::DuctFill;
    let Some(fill) = q.get::<DuctFill>(id).as_ref().clone() else {
        return Vec::new();
    };
    let k = "carrier";
    // Select them: the duct's wires selected, for the Connections table and for their ways on the page.
    let ids: Vec<Uuid> = fill.wires.iter().map(|w| w.as_uuid()).collect();
    let mut wires = text_row(
        k,
        "wires",
        text!("field-word-wires"),
        fill.wires.len().to_string(),
        derived_of(text!("via-stored-ways")),
        None,
    );
    wires.link = (!ids.is_empty()).then(|| crate::output::properties::RowLink {
        label: ew_derive::text!("duct-wires-select"),
        actions: vec![("select.set", json!({ "ids": ids }))],
    });
    vec![
        phrase_row(
            k,
            "inner_area",
            text!("field-word-inner-area"),
            vec![duct_inner_words(q, &fill, d)],
            derived_of(text!("via-part")),
        ),
        phrase_row(
            k,
            "fill",
            text!("field-word-fill"),
            fill_phrases(&fill),
            derived_of(text!("via-stored-ways")),
        ),
        wires,
    ]
}

/// The Behind the door row of a door's device without a depth (doc 12 §7): the closed door is not checked for it.
fn depth_unknown() -> crate::Text {
    ew_derive::text!("placement-depth-unknown")
}

/// A duct's Fill row as phrases (doc 12 §8.6): its fill where fullest against the limit, then its notes.
fn fill_phrases(fill: &ew_derive::layout::DuctFillV) -> Vec<crate::Text> {
    let percent = fill.percent().to_string();
    let limit = fill.limit.to_string();
    let first = if fill.over() {
        ew_derive::text!("duct-fill-over", percent, limit)
    } else {
        ew_derive::text!("duct-fill", percent, limit)
    };
    std::iter::once(first).chain(duct_fill_notes(fill)).collect()
}

/// A read-only row whose value the program words (`PropRow::words`): the phrases, which the window renders in its
/// language, and their English joined by [`PropRow::BETWEEN_WORDS`] as its text, which the command line prints.
pub(super) fn phrase_row(
    kind: &str,
    name: &str,
    label: impl Into<RowLabel>,
    phrases: Vec<crate::Text>,
    provenance: Provenance,
) -> PropRow {
    let english = phrases
        .iter()
        .map(crate::Text::english)
        .collect::<Vec<_>>()
        .join(PropRow::BETWEEN_WORDS);
    let mut row = text_row(kind, name, label, english, provenance, None);
    row.words = phrases;
    row
}

/// A placement's Ways row (doc 12-3d §12.5): how many of the ways laid for its wires hold, or how many no longer hold,
/// with Route ("5 no longer hold · Route"); none for a placement without a laid way.
fn ways_row(q: &Q, id: Id<Placement>) -> Option<PropRow> {
    let (text, stale) = ways_text(q, id)?;
    let mut row = phrase_row(
        "placement",
        "ways",
        text!("field-word-ways"),
        vec![text],
        derived_of(text!("via-stored-ways")),
    );
    row.link = stale.then(|| crate::output::properties::RowLink {
        label: ew_derive::text!("way-route"),
        actions: vec![(LayoutRoute::NAME, Value::Null)],
    });
    Some(row)
}

/// The words of a placement's Ways row and whether a way no longer holds; `None` for a placement without a laid way.
fn ways_text(q: &Q, id: Id<Placement>) -> Option<(crate::Text, bool)> {
    use ew_derive::layout::{RouteStatus, placement_of_function, route_status, stored_way};
    let records = q.get::<ew_derive::WireRecordSet>(());
    let (mut laid, mut stale) = (0i64, 0i64);
    for r in records.iter() {
        let Some(way) = stored_way(q, &r.wire) else {
            continue;
        };
        if !way
            .ends
            .iter()
            .any(|e| placement_of_function(q, e.cp.0) == Some(id))
        {
            continue;
        }
        laid += 1;
        if matches!(route_status(q, &r.wire), RouteStatus::Stale { .. }) {
            stale += 1;
        }
    }
    if laid == 0 {
        return None;
    }
    let text = match (stale, laid) {
        (1, _) => ew_derive::text!("placement-ways-stale-one"),
        (0, 1) => ew_derive::text!("placement-ways-hold-one"),
        (0, n) => ew_derive::text!("placement-ways-hold", n.to_string()),
        (n, _) => ew_derive::text!("placement-ways-stale", n.to_string()),
    };
    Some((text, stale > 0))
}

/// A duct's inner area in words, with where it comes from (doc 12-3d §8.6): "2040 mm² · the part's inner size",
/// "2040 mm² · 0.85 × 40 × 60: the part gives no inner size". Properties of a duct and Route's card say it.
pub(crate) fn duct_inner_words(
    q: &Q,
    fill: &ew_derive::layout::DuctFillV,
    d: &ew_schema::DuctParams,
) -> crate::Text {
    let mm2 = ew_units::arith::div_round_ties_away(fill.inner.0, 1_000_000_000_000).to_string();
    match fill.inner.1 {
        ew_derive::layout::InnerFrom::Part => ew_derive::text!("duct-inner-area-part", mm2),
        ew_derive::layout::InnerFrom::Share => ew_derive::text!(
            "duct-inner-area-share",
            mm2,
            mm_sheet(i128::from(d.width.0), comma(q)),
            mm_sheet(i128::from(d.height.0), comma(q))
        ),
    }
}

/// What a duct's fill assumed or left out (doc 12-3d §8.6): "with default diameters (unverified)", "1 without a
/// diameter not counted". Properties of a duct and Route's card say it.
pub(crate) fn duct_fill_notes(fill: &ew_derive::layout::DuctFillV) -> Vec<crate::Text> {
    let mut out = Vec::new();
    if fill.default_diameter {
        out.push(ew_derive::text!("duct-fill-default"));
    }
    if fill.without_diameter > 0 {
        out.push(ew_derive::text!(
            "duct-fill-without",
            fill.without_diameter.to_string()
        ));
    }
    out
}

/// The panel page's Surface view rows: Surface (the project's surfaces by "<enclosure tag> plate"), Label mode,
/// Labels (tags, item numbers or both) and Datum, committed by `page.surface_view.set`; empty for any other page.
pub(crate) fn surface_view_rows(q: &Q, page: Id<Page>) -> Vec<PropRow> {
    let Some(pg) = q.pages().get(page) else {
        return Vec::new();
    };
    if pg.kind != PageType::PanelLayout {
        return Vec::new();
    }
    let k = "page";
    let view = q.get::<PageSurfaceView>(page).as_ref().clone();
    let surfaces = surfaces_in_order(q);
    // The options are the surfaces by their IDs: the window names each in its language (`Session::surface_choices`).
    let options: Vec<String> = surfaces.iter().map(|(id, _)| id.as_uuid().to_string()).collect();
    let current = view
        .as_ref()
        .and_then(|v| surfaces.iter().find(|(id, _)| *id == v.surface))
        .map(|(id, n)| (id.as_uuid().to_string(), n.english()));
    let mut rows = Vec::new();
    let mut surface = choice_row(
        k,
        "surface",
        text!("field-word-surface"),
        String::new(),
        options,
        Some(SetSurfaceView::NAME),
    );
    // The value is the surface (its ID), the text its words: a choice resolves by its value.
    surface.value = match current {
        Some((id, words)) => RowValue::One {
            json: Value::String(id),
            text: words,
        },
        None => RowValue::Absent,
    };
    rows.push(surface);
    if let Some(v) = view {
        let mode = match v.mode {
            LabelMode::Abbreviated => "Abbreviated",
            LabelMode::Full => "Full",
        };
        rows.push(choice_row(
            k,
            "label_mode",
            text!("field-word-label-mode"),
            mode.to_owned(),
            vec!["Abbreviated".to_owned(), "Full".to_owned()],
            Some(SetSurfaceView::NAME),
        ));
        rows.push(choice_row(
            k,
            "labels",
            text!("field-word-labels"),
            labels_word(v.show).to_owned(),
            LABELS.iter().map(|(_, w)| (*w).to_owned()).collect(),
            Some(SetSurfaceView::NAME),
        ));
        let d = v.projection.datum;
        rows.push(text_row(
            k,
            "datum",
            text!("field-word-datum"),
            format!(
                "{}{}{} mm",
                mm_sheet(i128::from(d.x.0), comma(q)),
                list_sep(q),
                mm_sheet(i128::from(d.y.0), comma(q))
            ),
            Provenance::Authored,
            Some(SetSurfaceView::NAME),
        ));
    }
    // The rows sit under their own heading, Surface view, not Placement.
    for r in &mut rows {
        r.category = Category::SurfaceView;
    }
    rows
}

/// What a surface view labels its placements with: the command's value and the row's word, in the row's order.
pub(super) const LABELS: [(LabelShow, &str); 4] = [
    (LabelShow::Tags, "Tags"),
    (LabelShow::ItemNumbers, "Item numbers"),
    (LabelShow::Both, "Both"),
    (LabelShow::TagsOrNumbers, "Tags or numbers"),
];

/// The row's word of `show`.
fn labels_word(show: LabelShow) -> &'static str {
    LABELS.iter().find(|(s, _)| *s == show).map_or("Tags", |(_, w)| w)
}

/// The command's value of `show` (`labels` of `page.surface_view.set`).
pub(super) fn labels_param(show: LabelShow) -> LabelsParam {
    match show {
        LabelShow::Tags => LabelsParam::Tags,
        LabelShow::ItemNumbers => LabelsParam::ItemNumbers,
        LabelShow::Both => LabelsParam::Both,
        LabelShow::TagsOrNumbers => LabelsParam::TagsOrNumbers,
    }
}

/// The project's mounting surfaces with their words, by their cabinet's tag, then in the order of a cabinet's faces
/// (the plate, the doors from the left, the left and the right side, the top, the bottom), then ID.
pub(super) fn surfaces_in_order(q: &Q) -> Vec<(Id<MountingSurface>, crate::Text)> {
    let table = q.table::<MountingSurface>();
    let tag = |s: &MountingSurface| {
        q.table::<Enclosure>()
            .get(s.enclosure)
            .map(|e| tag(q, e.device))
            .unwrap_or_default()
    };
    let rank = |id: Id<MountingSurface>| {
        let Some(s) = table.get(id) else {
            return (String::new(), 9, 0);
        };
        let kind = match s.kind {
            ew_schema::SurfaceKind::Plate => 0,
            ew_schema::SurfaceKind::Door => 1,
            ew_schema::SurfaceKind::Left => 2,
            ew_schema::SurfaceKind::Right => 3,
            ew_schema::SurfaceKind::Top => 4,
            ew_schema::SurfaceKind::Bottom => 5,
            ew_schema::SurfaceKind::Unknown(_) => 6,
        };
        (tag(s), kind, ew_derive::layout::door_index(q, id).unwrap_or(0))
    };
    let mut out: Vec<_> = surface_words(q)
        .into_iter()
        .map(|(id, w)| (rank(id), id, w))
        .collect();
    out.sort_by(|a, b| {
        ew_mltext::natural_cmp(&a.0.0, &b.0.0)
            .then((a.0.1, a.0.2).cmp(&(b.0.1, b.0.2)))
            .then_with(|| ew_mltext::natural_cmp(&a.2.english(), &b.2.english()))
            .then(a.1.cmp(&b.1))
    });
    out.into_iter().map(|(_, id, w)| (id, w)).collect()
}

/// The scale a surface view set of `surface` on `page` sends: the fitting scale when the page is
/// still drawn not to scale (a new page's) and one fits; `None`, the page's scale kept, otherwise.
pub(super) fn scale_to_send(q: &Q, page: Id<Page>, surface: Id<MountingSurface>) -> Option<Scale> {
    let pg = q.pages().get(page)?;
    if pg.scale != Scale::NotToScale {
        return None;
    }
    page_fitting_scale(q, page, surface).map(Scale::OneTo)
}

/// The datum that centres the enclosure of `surface` (its outer rectangle, else the usable polygon's bounds) in the
/// drawing area of `page`'s frame grid at `scale` (the page's, or the one sent with the view; the grid
/// the page's cells read, the built-in default one on a page without a frame form); `None` without a frame
/// grid: no centred datum is offered, and a page without a view then keeps the datum (0, 0), one with a view its own.
pub(crate) fn centred_datum(
    q: &Q,
    page: Id<Page>,
    surface: Id<MountingSurface>,
    scale: &Scale,
) -> Option<(i64, i64)> {
    q.pages().get(page)?;
    let s = q.table::<MountingSurface>().get(surface)?;
    // The drawing area's centre on the page: the frame's geometry is in page coordinates already.
    let (area, map) = drawing_area(q, page)?;
    let mid = ew_units::Pt2::new(
        ew_units::Nm((area.min().x.0 + area.max().x.0) / 2),
        ew_units::Nm((area.min().y.0 + area.max().y.0) / 2),
    );
    // The enclosure's rectangle in the surface's frame: its corner at minus the frame's offset (the MVP frames).
    let enclosure = q
        .table::<Enclosure>()
        .get(s.enclosure)
        .and_then(|e| q.devices().get(e.device))
        .and_then(|d| {
            d.parts.iter().find_map(|u| {
                let c = q.table::<LibCopy<Part>>().get(u.part.copy)?;
                let sec = c.item.sections.enclosure.as_ref()?;
                Some((i128::from(sec.width?.0), i128::from(sec.height?.0)))
            })
        })
        .map(|(w, h)| {
            let [tx, ty, _] = s.frame.t;
            let (tx, ty) = (i128::from(tx.0), i128::from(ty.0));
            (-tx, -ty, w - tx, h - ty)
        });
    let enclosure = enclosure.filter(|_| s.kind == ew_schema::SurfaceKind::Plate);
    let bounds = enclosure.or_else(|| {
        let us = s.usable.iter().map(|p| i128::from(p.x.0));
        let vs = s.usable.iter().map(|p| i128::from(p.y.0));
        Some((us.clone().min()?, vs.clone().min()?, us.max()?, vs.max()?))
    })?;
    let (uc, vc) = ((bounds.0 + bounds.2) / 2, (bounds.1 + bounds.3) / 2);
    let projection = Projection::on_sheet(ew_units::Pt2::ORIGIN, scale, map.scale_ppb);
    // A door, a side, the top and the bottom fill their page: they stand 4 mm higher, so that the caption under them
    // stays clear of the title block; the plate's page keeps its place, its caption 2 mm under the enclosure.
    let room = if s.kind == ew_schema::SurfaceKind::Plate {
        0
    } else {
        4_000_000
    };
    let x = i128::from(mid.x.0) - projection.length(uc);
    let y = i128::from(mid.y.0) + projection.length(vc) - room;
    Some((i64::try_from(x).ok()?, i64::try_from(y).ok()?))
}
