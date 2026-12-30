// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The surface view of a panel-layout page as the scene reads it
//! ([`ew_scene::panel`]): the parts of a [`PanelView`] each panel layer reads, filled from the derived layout queries
//! of `ew_derive::layout` (`placement_geometry`, `carrier_geometry`, `layout_label`), never re-derived here.
//!
//! | Part | Layer | Reads |
//! |---|---|---|
//! | [`PageSurfaceView`] | every panel layer | the page row (kind, scale), its page items and its frame's page-to-sheet map |
//! | the surface outlines | `surface` | the surface, its enclosure, the enclosure's and the plate's devices and their part copies (the enclosure and mounting-plate sections) |
//! | the carriers | `carriers` | `carriers_of_surface`, `carrier_geometry`, the carriers' `params` |
//! | the placements | `placements` | the placements on the surface's carriers and on the surface, `placement_geometry`; the end brackets of the surface's rails (`group_accessories`, `rail_occupancy` through `rail_items`) |
//! | the labels | `labels` | the same placements, `layout_label`, [`ShapedText`] in the label style, the surface's usable polygon; the ducts' sizes (the carriers) and the glands' tags (the holes) |
//!
//! The labels layer draws every text on a ground of the paper's colour; the carriers are drawn whole and read no label
//! (decided 2026-12-05, `ew_scene::panel`, "The ground"). So a `layout.move` rebuilds the `placements` and `labels`
//! families of its page only, never `carriers`, `surface`, `frame` or `tables`.

use std::sync::Arc;

use ew_derive::layout::{
    CarrierGeometry, FaceThing, GroupAccessories, LabelMode, LayoutLabel, PlacementGeometry, Profile,
    Quarter, RailAxis, RailExtent, RailItem, ThingRecord, Unplaced, carrier_labels, location_text,
    member_order, member_slot, rail_extent, rail_items, realisation, runs,
};
use ew_derive::{DeviceTag, PageRef, Policy, Q, Query, Tag};
use ew_ids::{Id, Uuid};
use ew_scene::forms::SheetMap;
use ew_scene::panel::{
    BracketDraw, CarrierDraw, DoorEdge, LAYOUT_LABEL_STYLE, LabelShow, PanelLabel, PanelView, PlacementDraw,
    Projection, SurfaceOutline,
};
use ew_schema::{
    Carrier, CarrierKind, CarrierParams, CarrierRef, Device, Enclosure, LayoutLabels, LayoutSpace, LibCopy,
    MountKind, MountingSurface, Page, PageItem, PageItemKind, PageType, Part, Placement, SurfaceLabelMode,
};
use ew_text::{Shaped, TextStyle};
use ew_units::arith::div_round_ties_away;
use ew_units::{Nm, Pt2, Rect};

use super::layers::text_style_table;
use super::layout_edit::comma;
use super::view::PageFrameOf;

/// `shaped_text((text, style))`: a text shaped in a style by the project's fonts (ADR-0015's memoised `shaped_text`;
/// the fit test of a panel page's labels reads it). A function of its key and [`super::ProjectFontsQ`], so it
/// runs again for a text it has shaped only when the project's typeface changes.
#[derive(Debug)]
pub struct ShapedText;

impl Query for ShapedText {
    type Key = (String, TextStyle);
    type Value = Shaped;
    const FAMILY: &'static str = "shaped_text";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Shaped> {
        Arc::new(super::fonts(q).shape(&key.0, &key.1, None))
    }
}

/// The value of [`PageSurfaceView`]: a panel-layout page's surface view.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SurfaceViewOf {
    /// The view's page item.
    pub item: Id<PageItem>,
    /// The surface shown.
    pub surface: Id<MountingSurface>,
    /// How its placements are labelled.
    pub mode: LabelMode,
    /// What each placement is labelled with (the view's `labels`; a value of a newer format draws tags).
    pub show: LabelShow,
    /// The page projection at the page's scale.
    pub projection: Projection,
}

/// `page_surface_view(page)`: the surface view of a panel-layout page: its first `surface_view` item by ID (a page
/// holds at most one; a file with more draws the first), projected at the page's scale on paper: divided by the
/// frame's page-to-sheet factor as well ([`Projection::on_sheet`]). `None` for a missing page, a page of another kind
/// or a page without a view.
#[derive(Debug)]
pub struct PageSurfaceView;

impl Query for PageSurfaceView {
    type Key = Id<Page>;
    type Value = Option<SurfaceViewOf>;
    const FAMILY: &'static str = "page_surface_view";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<Page>) -> Arc<Option<SurfaceViewOf>> {
        let Some(page) = q.pages().get(*key).cloned() else {
            return Arc::new(None);
        };
        if page.kind != PageType::PanelLayout {
            return Arc::new(None);
        }
        // The frame's page-to-sheet factor, so that the page's stated scale holds on paper (review part 1,
        // finding 5); a page without a frame, or a frame without the map, prints at 1.
        let sheet_ppb = q
            .get::<PageFrameOf>(PageRef::Drawn(*key))
            .as_ref()
            .as_ref()
            .map_or(SheetMap::IDENTITY, |f| SheetMap::of(&f.form))
            .scale_ppb;
        let items = q.page_items();
        let mut ids: Vec<Id<PageItem>> = q.idx().page_items_by_page(*key).collect();
        ids.sort();
        let view = ids.into_iter().find_map(|id| {
            let item = items.get(id)?;
            let PageItemKind::SurfaceView(v) = &item.kind else {
                return None;
            };
            Some(SurfaceViewOf {
                item: id,
                surface: v.surface,
                mode: match v.label_mode {
                    SurfaceLabelMode::Full => LabelMode::Full,
                    SurfaceLabelMode::Abbreviated | SurfaceLabelMode::Unknown(_) => LabelMode::Abbreviated,
                },
                show: match v.labels {
                    LayoutLabels::ItemNumbers => LabelShow::ItemNumbers,
                    LayoutLabels::Both => LabelShow::Both,
                    LayoutLabels::TagsOrNumbers => LabelShow::TagsOrNumbers,
                    LayoutLabels::Tags | LayoutLabels::Unknown(_) => LabelShow::Tags,
                },
                projection: Projection::on_sheet(v.datum_at, &page.scale, sheet_ppb),
            })
        });
        Arc::new(view)
    }
}

/// Which parts of a [`PanelView`] to fill.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Parts {
    pub surface: bool,
    pub carriers: bool,
    pub placements: bool,
    pub labels: bool,
    /// The plate's footprints behind a door (the highlights layer).
    pub behind: bool,
    /// The holes of the surface (the features layer).
    pub features: bool,
}

impl Parts {
    pub(crate) const NONE: Parts = Parts {
        surface: false,
        carriers: false,
        placements: false,
        labels: false,
        behind: false,
        features: false,
    };
}

/// The bounds of a polygon.
fn bounds(pts: &[Pt2]) -> Option<Rect> {
    let mut it = pts.iter();
    let first = Rect::from_point(*it.next()?);
    Some(it.fold(first, |r, p| r.union(Rect::from_point(*p))))
}

/// The surface's outlines (doc 12 §5.2). The plate's page: the enclosure's outer rectangle (the cabinet's own section,
/// placed by the plate frame), the plate (the usable polygon's bounds, its own size) and the usable polygon. Any other surface's page: its sheet, its edge margin, a door's hinge and the caption
/// in the project's language (a plate is always seen from the front: its page has none). Both: the datum mark at the
/// corner the holes are measured from.
fn surface_outline(q: &Q, s: &MountingSurface) -> SurfaceOutline {
    let lang = ew_derive::print_language(q);
    let words = |t: &crate::Text| super::print::in_print_language(t, lang.as_ref());
    let face = ew_derive::layout::face_of(q, s.id);
    let caption = face
        .as_ref()
        .map(|f| words(&ew_derive::text::surface_caption(&f.kind, f.door, f.doors)));
    let corner_of = |r: Rect| {
        use ew_schema::Corner as C;
        let (a, b) = (r.min(), r.max());
        let (at, dirs) = match ew_derive::layout::surface_datum(q, s) {
            C::BottomLeft | C::Unknown(_) => (a, (1, 1)),
            C::BottomRight => (Pt2::new(b.x, a.y), (-1, 1)),
            C::TopLeft => (Pt2::new(a.x, b.y), (1, -1)),
            C::TopRight => (b, (-1, -1)),
        };
        (at, dirs, "0".to_owned())
    };
    if s.kind != ew_schema::SurfaceKind::Plate {
        let sheet = bounds(&s.usable);
        let margin = s.edge_margin.filter(|m| m.0 > 0).zip(sheet).and_then(|(m, r)| {
            let a = Pt2::new(r.min().x.checked_add(m)?, r.min().y.checked_add(m)?);
            let b = Pt2::new(r.max().x.checked_sub(m)?, r.max().y.checked_sub(m)?);
            (a.x < b.x && a.y < b.y).then(|| Rect::from_points(a, b))
        });
        let hinge = (s.kind == ew_schema::SurfaceKind::Door).then(|| {
            (
                s.hinge == Some(ew_schema::Hinge::Right),
                words(&ew_derive::text::hinge_word()),
            )
        });
        // Seen from above, the door's edge is the page's lower one; seen from below, its upper one; seen from the left,
        // the right one; seen from the right, the left one (doc 12 §2.8).
        let door_edge = match s.kind {
            ew_schema::SurfaceKind::Top => Some(DoorEdge::Lower),
            ew_schema::SurfaceKind::Bottom => Some(DoorEdge::Upper),
            ew_schema::SurfaceKind::Left => Some(DoorEdge::Right),
            ew_schema::SurfaceKind::Right => Some(DoorEdge::Left),
            _ => None,
        }
        .map(|edge| (words(&ew_derive::text::door_edge_word()), edge));
        return SurfaceOutline {
            surface: s.id,
            enclosure: None,
            plate: None,
            usable: Vec::new(),
            sheet,
            margin,
            hinge,
            datum: sheet.map(corner_of),
            caption,
            door_edge,
        };
    }
    let enclosure = q.table::<Enclosure>().get(s.enclosure).cloned().and_then(|e| {
        let sec = ew_derive::layout::enclosure_section(q, e.id)?;
        let (w, h) = (sec.width?, sec.height?);
        // MVP frames carry no turn: the enclosure's corner lies at minus the frame's offset.
        let [tx, ty, _] = s.frame.t;
        let a = Pt2::new(Nm(0i64.checked_sub(tx.0)?), Nm(0i64.checked_sub(ty.0)?));
        let b = Pt2::new(Nm(w.0.checked_sub(tx.0)?), Nm(h.0.checked_sub(ty.0)?));
        Some((e.id, Rect::from_points(a, b)))
    });
    // The plate by its own size, set from its part when the cabinet was set (doc 12 §2.8): a part saved since changes
    // no plate of a project until Change its cabinet… gives it.
    let plate = bounds(&s.usable);
    SurfaceOutline {
        surface: s.id,
        enclosure,
        plate,
        usable: s.usable.clone(),
        sheet: None,
        margin: None,
        hinge: None,
        datum: plate.map(corner_of),
        caption: None,
        door_edge: None,
    }
}

/// On a door's page, the footprints of its enclosure's plate in the door's frame (doc 12 §5.2): a plate point and a
/// door point of the same `x`, `y` in the enclosure's front view lie one in front of the other (`to_enclosure`).
fn behind_door(q: &Q, door: &MountingSurface) -> Vec<Rect> {
    if door.kind != ew_schema::SurfaceKind::Door {
        return Vec::new();
    }
    let Some(plate) = q
        .table::<MountingSurface>()
        .iter()
        .find(|(_, s)| s.enclosure == door.enclosure && s.kind == ew_schema::SurfaceKind::Plate)
        .map(|(id, _)| id)
    else {
        return Vec::new();
    };
    let shift = |p: Pt2| {
        let e = ew_derive::layout::to_enclosure(q, plate, p)?;
        Some(Pt2::new(
            e.x.checked_sub(door.frame.t[0])?,
            e.y.checked_sub(door.frame.t[1])?,
        ))
    };
    // The plate's rails and ducts, then its devices.
    let outlines: Vec<Rect> = carriers(q, plate, false)
        .into_iter()
        .flat_map(|c| c.outline)
        .collect();
    outlines
        .into_iter()
        .chain(
            placements(q, &placements_on(q, plate))
                .into_iter()
                .filter(|d| !d.not_fitted)
                .map(|d| d.footprint),
        )
        .filter_map(|r| Some(Rect::from_points(shift(r.min())?, shift(r.max())?)))
        .collect()
}

/// The carriers of a surface with their geometry, by ID, each with its name where `named` asks for them.
fn carriers(q: &Q, surface: Id<MountingSurface>, named: bool) -> Vec<CarrierDraw> {
    let names: std::collections::BTreeMap<_, _> = (named.then(|| carrier_labels(q, surface)))
        .into_iter()
        .flatten()
        .collect();
    let name = |id| {
        let words = ew_derive::text::in_languages(&ew_derive::text::carrier_label(*names.get(&id)?));
        Some(ew_derive::printed_text(q, &words).to_owned())
    };
    let mut ids: Vec<_> = q.idx().carriers_of_surface(surface).collect();
    ids.sort();
    let table = q.table::<ew_schema::Carrier>();
    ids.into_iter()
        .filter_map(|id| {
            let geom = q.get::<CarrierGeometry>(id);
            let geom = geom.as_ref().as_ref()?;
            let c = table.get(id)?;
            let duct = match (&c.kind, &c.params) {
                (CarrierKind::Duct, CarrierParams::Duct(d)) => {
                    let (w, h) = (
                        ew_derive::mm_truncated(d.width),
                        ew_derive::mm_truncated(d.height),
                    );
                    Some(ew_derive::printed_measure(q, format!("{w}\u{d7}{h}")))
                }
                _ => None,
            };
            Some(CarrierDraw {
                carrier: id,
                axis: geom
                    .axis
                    .as_ref()
                    .and(c.path.first().copied().zip(c.path.get(1).copied())),
                outline: geom.outline.clone(),
                duct,
                name: name(id).unwrap_or_default(),
            })
        })
        .collect()
}

/// The placements on a surface (on its carriers and on the surface itself), by ID.
pub(crate) fn placements_on(q: &Q, surface: Id<MountingSurface>) -> Vec<Id<Placement>> {
    let mut ids: Vec<Id<Placement>> = q
        .idx()
        .carriers_of_surface(surface)
        .flat_map(|c| q.idx().placements_by_carrier(c).collect::<Vec<_>>())
        .collect();
    ids.extend(q.idx().placements_on_surface(surface));
    ids.sort();
    ids.dedup();
    ids
}

/// The placements of a surface with their geometry (`placement_geometry`; one without geometry draws nothing).
fn placements(q: &Q, ids: &[Id<Placement>]) -> Vec<PlacementDraw> {
    ids.iter()
        .filter_map(|id| {
            let g = q.get::<PlacementGeometry>(*id);
            let g = g.as_ref().as_ref()?;
            Some(PlacementDraw {
                placement: *id,
                footprint: g.footprint,
                unknown: g.unknown,
                outline: g.outline.clone(),
                round: g.round,
                not_fitted: not_fitted(q, *id),
            })
        })
        .collect()
}

/// Whether the device the placement `id` places is not fitted.
fn not_fitted(q: &Q, id: Id<Placement>) -> bool {
    (q.table::<Placement>().get(id)).is_some_and(|p| !ew_derive::is_fitted(q, p.device))
}

/// The label `page` draws at the placement `id` ([`LayoutLabel`]): in brackets where its device is not fitted.
fn drawn_label(q: &Q, id: Id<Placement>, page: Id<Page>, mode: LabelMode) -> String {
    let text = q.get::<LayoutLabel>((id, page, mode));
    if not_fitted(q, id) && !text.is_empty() {
        format!("({text})")
    } else {
        text.as_ref().clone()
    }
}

/// The derived end brackets of a surface's rails, carrier by ID then in `group_accessories`' order: each
/// a rectangle of the bracket's width along the rail by the largest footprint extent across the rail of the strips of
/// its run (the terminals' height), centred on the rail axis. A rail without a valid axis draws none.
fn bracket_draws(q: &Q, surface: Id<MountingSurface>) -> Vec<BracketDraw> {
    let table = q.table::<Carrier>();
    let mut ids: Vec<Id<Carrier>> = q.idx().carriers_of_surface(surface).collect();
    ids.sort();
    let mut out = Vec::new();
    for c in ids {
        let Some(axis) = table
            .get(c)
            .filter(|rec| rec.kind == CarrierKind::Rail)
            .and_then(|rec| RailAxis::of(&rec.path))
        else {
            continue;
        };
        let accessories = q.get::<GroupAccessories>(c);
        if accessories.is_empty() {
            continue;
        }
        let (du, dv) = axis.dir.rotate((1, 0));
        let across = |r: Rect| {
            if du == 0 {
                i128::from(r.width().0)
            } else {
                i128::from(r.height().0)
            }
        };
        // The height of each strip's run: the largest footprint extent across the rail among its strips.
        let items = rail_items(q, c);
        let mut height: std::collections::BTreeMap<Id<Placement>, i128> = std::collections::BTreeMap::new();
        for run in runs(&items) {
            let placed: Vec<Id<Placement>> = run.iter().filter_map(|k| items.get(*k)?.placement).collect();
            let h = placed
                .iter()
                .filter_map(|p| {
                    q.get::<PlacementGeometry>(*p)
                        .as_ref()
                        .as_ref()
                        .map(|g| across(g.footprint))
                })
                .max()
                .unwrap_or(0);
            height.extend(placed.into_iter().map(|p| (p, h)));
        }
        let (su, sv) = (i128::from(axis.start.x.0), i128::from(axis.start.y.0));
        let at = |s: i128, off: i128| -> Option<Pt2> {
            let u = su + s * du - off * dv;
            let v = sv + s * dv + off * du;
            Some(Pt2::new(Nm(i64::try_from(u).ok()?), Nm(i64::try_from(v).ok()?)))
        };
        for b in accessories.iter() {
            let h = height.get(&b.placement).copied().unwrap_or(0);
            let below = h / 2;
            if let (Some(a), Some(z)) = (at(b.s0, -below), at(b.s1, h - below)) {
                out.push(BracketDraw {
                    placement: b.placement,
                    rect: Rect::from_points(a, z),
                });
            }
        }
    }
    out
}

/// The label style of the project's text-style table ([`LAYOUT_LABEL_STYLE`]).
pub(crate) fn label_style(q: &Q) -> TextStyle {
    text_style_table(q).resolve_or_default(LAYOUT_LABEL_STYLE)
}

/// The labels of a surface's placements on `page` (`layout_label`), each shaped by [`ShapedText`], with its item number
/// (its position in the surface's `layout_legend`, read only when the view shows item numbers, so balloons and the
/// legend cannot disagree) and where a person moved it (`label_at`).
fn labels(q: &Q, page: Id<Page>, view: &SurfaceViewOf, ids: &[Id<Placement>]) -> Vec<PanelLabel> {
    let style = label_style(q);
    let items: std::collections::BTreeMap<Id<Placement>, u32> = if view.show == LabelShow::Tags {
        std::collections::BTreeMap::new()
    } else {
        ew_derive::layout::layout_legend(q, view.surface)
            .into_iter()
            .filter_map(|row| match row.item {
                ew_derive::layout::LegendItem::Placement(p) => Some((p, row.pos)),
                _ => None,
            })
            .collect()
    };
    let placements = q.table::<Placement>();
    // A front in a door or a wall carries the centre mark of its cut-out: its tag stands outside it.
    let outside = q
        .table::<MountingSurface>()
        .get(view.surface)
        .is_some_and(|s| s.kind != ew_schema::SurfaceKind::Plate);
    ids.iter()
        .filter_map(|id| {
            let g = q.get::<PlacementGeometry>(*id);
            let g = g.as_ref().as_ref()?;
            let text = drawn_label(q, *id, page, view.mode);
            let shaped = (!text.is_empty()).then(|| q.get::<ShapedText>((text.clone(), style)));
            Some(PanelLabel {
                placement: *id,
                text,
                footprint: g.footprint,
                shaped,
                item: items.get(id).copied(),
                moved: placements.get(*id).and_then(|p| p.label_at),
                outside,
            })
        })
        .collect()
}

/// The keys of [`ShapedText`] the labels of `page` read (the sweep of `ew verify-derived`).
pub(crate) fn label_keys(q: &Q, page: Id<Page>) -> Vec<(String, TextStyle)> {
    let Some(view) = q.get::<PageSurfaceView>(page).as_ref().clone() else {
        return Vec::new();
    };
    let style = label_style(q);
    placements_on(q, view.surface)
        .into_iter()
        .map(|id| (drawn_label(q, id, page, view.mode), style))
        .filter(|(t, _)| !t.is_empty())
        .collect()
}

/// The surface view of `page` with the `parts` filled; `None` for a page without one (or whose surface is gone).
pub(crate) fn panel_view(q: &Q, page: Id<Page>, parts: Parts) -> Option<PanelView> {
    let view = q.get::<PageSurfaceView>(page).as_ref().clone()?;
    let surface = q.table::<MountingSurface>().get(view.surface).cloned()?;
    let ids = if parts.placements || parts.labels {
        placements_on(q, surface.id)
    } else {
        Vec::new()
    };
    Some(PanelView {
        item: view.item,
        projection: view.projection,
        surface: parts.surface.then(|| surface_outline(q, &surface)),
        bounds: if parts.labels {
            bounds(&surface.usable)
        } else {
            None
        },
        carriers: if parts.carriers {
            carriers(q, surface.id, parts.labels)
        } else {
            Vec::new()
        },
        placements: if parts.placements {
            placements(q, &ids)
        } else {
            Vec::new()
        },
        brackets: if parts.placements {
            bracket_draws(q, surface.id)
        } else {
            Vec::new()
        },
        labels: if parts.labels {
            labels(q, page, &view, &ids)
        } else {
            Vec::new()
        },
        show: view.show,
        linked: parts.placements && !legend_blocks(q, surface.id).is_empty(),
        behind: if parts.behind {
            behind_door(q, &surface)
        } else {
            Vec::new()
        },
        features: if parts.features {
            feature_draws(q, &surface)
        } else {
            Vec::new()
        },
    })
}

/// The holes of `surface` as its features layer draws them (`ew_derive::layout::SurfaceFeatures`): at their made size,
/// dashed where a footprint covers the centre; a hole by hand selects its record, a derived one its first owner; a
/// cable's gland with its cable's tag and its nut.
fn feature_draws(q: &Q, surface: &MountingSurface) -> Vec<ew_scene::panel::FeatureDraw> {
    use ew_derive::layout::{
        CableGlands, Made, Owner, PlacementGeometry, SurfaceFeatures, gland_nut, gland_section,
    };
    let glands = q
        .table::<Enclosure>()
        .get(surface.enclosure)
        .map(|e| q.get::<CableGlands>(e.space));
    let gland = |feature: Id<ew_schema::SurfaceFeature>| {
        let g = glands.as_ref()?.iter().find(|g| g.placed == Some(feature))?;
        let nut = g
            .part
            .as_ref()
            .ok()
            .and_then(|p| gland_section(q, p))
            .map(|s| gland_nut(&s))?;
        Some((ew_derive::short_tag(q, g.cable), nut))
    };
    let footprints: Vec<Rect> = placements_on(q, surface.id)
        .into_iter()
        .chain(
            q.idx()
                .carriers_of_surface(surface.id)
                .flat_map(|c| q.idx().placements_by_carrier(c).collect::<Vec<_>>()),
        )
        .filter(|p| !not_fitted(q, *p))
        .filter_map(|p| {
            q.get::<PlacementGeometry>(p)
                .as_ref()
                .as_ref()
                .map(|g| g.footprint)
        })
        .collect();
    q.get::<SurfaceFeatures>(surface.id)
        .iter()
        .filter_map(|f| {
            let hidden = footprints.iter().any(|r| r.contains(f.at));
            let entity = match f.owners.first()? {
                Owner::ByHand { feature } => Some(feature.as_uuid()),
                _ if hidden => None,
                Owner::Placement { p, .. } => Some(p.as_uuid()),
                Owner::Carrier { c, .. } => Some(c.as_uuid()),
            };
            let gland = f.owners.iter().find_map(|o| match o {
                Owner::ByHand { feature } => gland(*feature),
                _ => None,
            });
            Some(ew_scene::panel::FeatureDraw {
                at: f.at,
                size: f.made.extent(),
                round: !matches!(f.made, Made::Cut { .. }),
                hidden,
                entity,
                gland,
            })
        })
        .collect()
}

/// The legend lists of `surface` (doc 12 §5.4): the page blocks of kind `enclosure_legend` whose layout page shows it,
/// by ID.
pub(crate) fn legend_blocks(q: &Q, surface: Id<MountingSurface>) -> Vec<Id<ew_schema::ReportBlock>> {
    q.report_blocks()
        .iter()
        .filter(|(_, b)| {
            b.embedded.is_none()
                && matches!(
                    b.source,
                    ew_schema::ReportSource::Kind(ew_schema::ReportKind::EnclosureLegend)
                )
                && b.layout_page
                    .is_some_and(|p| ew_derive::layout::page_surface(q, p) == Some(surface))
        })
        .map(|(id, _)| id)
        .collect()
}

/// The panel page a placement's legend row links back to: the first panel page, in page order, that shows the surface
/// the placement sits on.
pub(crate) fn placement_page(q: &Q, placement: Id<Placement>) -> Option<Id<Page>> {
    let on = q.table::<Placement>().get(placement)?.carrier.clone();
    super::layout_edit::showing_page(q, &on)
}

/// The pages of the legend lists of the surface `placement` sits on ([`legend_blocks`]), in page order: where its
/// label links to.
pub(crate) fn legend_pages(q: &Q, placement: Id<Placement>) -> Vec<PageRef> {
    let Some(surface) = q
        .table::<Placement>()
        .get(placement)
        .and_then(|p| super::layout_edit::surface_of(q, &p.carrier))
    else {
        return Vec::new();
    };
    let blocks = legend_blocks(q, surface);
    q.get::<ew_derive::PageOrder>(())
        .entries
        .iter()
        .map(|e| e.page)
        .filter(|p| matches!(p, PageRef::Generated { block, .. } if blocks.contains(block)))
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// The panel tables: the panel data a layout tool reads, `page_tables`' pattern for a
// panel-layout page, so that a tool never calls the `Session`. A plain function over `Q` that reads the existing
// layout queries (`page_surface_view`, `carrier_geometry`, `rail_occupancy` through `rail_items`,
// `group_accessories`, `placement_geometry`, `layout_label`, `unplaced`): no memo family of its own. Everything is
// in surface nm; sheet <-> surface goes through the page (the frame's page-to-sheet map, then the inverse
// projection [`surface_of_page`]).

/// A rail's axis in the surface frame: the clip point at `s` along it lies at `start + dir · s`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PanelAxis {
    /// `path[0]`, surface nm.
    pub start: (i128, i128),
    /// The unit direction from `path[0]` to `path[1]`: one of `(1, 0)`, `(0, 1)`, `(−1, 0)`, `(0, −1)`.
    pub dir: (i128, i128),
}

impl PanelAxis {
    /// The surface point at `s` along the axis.
    pub fn point_at(&self, s: i128) -> (i128, i128) {
        (
            self.start.0.saturating_add(self.dir.0.saturating_mul(s)),
            self.start.1.saturating_add(self.dir.1.saturating_mul(s)),
        )
    }

    /// The distance along the axis of the foot of the surface point `p`, and its distance from the axis line.
    pub fn project(&self, p: (i128, i128)) -> (i128, i128) {
        let (du, dv) = (p.0.saturating_sub(self.start.0), p.1.saturating_sub(self.start.1));
        let s = du
            .saturating_mul(self.dir.0)
            .saturating_add(dv.saturating_mul(self.dir.1));
        let off = du
            .saturating_mul(self.dir.1)
            .saturating_sub(dv.saturating_mul(self.dir.0))
            .saturating_abs();
        (s, off)
    }
}

/// One carrier of a panel page's surface, in `carrier_labels` order (rails, then ducts).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PanelCarrier {
    /// The carrier's ID.
    pub id: Uuid,
    /// The carrier record.
    pub carrier: Id<Carrier>,
    /// `rail` or `duct`.
    pub kind: &'static str,
    /// Its label: "Rail 1", "Duct 2" (`ew_derive::text::carrier_label`), which the window renders in its language.
    pub label: crate::Text,
    /// Its label in a sentence: "rail 1".
    pub sentence: crate::Text,
    /// The path, surface nm.
    pub path: Vec<(i64, i64)>,
    /// A rail's axis; `None` for a duct and for a rail whose path is not valid.
    pub axis: Option<PanelAxis>,
    /// The path length, nm; `None` for an invalid path.
    pub length: Option<i128>,
    /// A rail's profile.
    pub profile: Option<MountKind>,
    /// The part copy the carrier realises.
    pub part: Option<Uuid>,
    /// The width across the path: a rail's profile width, a duct's width.
    pub width: Option<i128>,
    /// A duct's height.
    pub height: Option<i128>,
    /// The outline rectangles (`carrier_geometry`), surface nm.
    pub outline: Vec<Rect>,
    /// A rail's items (`rail_items`: the list the commands resolve over).
    pub items: Vec<RailItem>,
    /// A rail's derived end brackets (`group_accessories`): `[s0, s1]` along the axis.
    pub brackets: Vec<(i128, i128)>,
    /// Whether a rail's start, the end its positions count from (the end nearest its surface's datum corner, as the
    /// assembly list counts), is its path's last point.
    pub measured_back: bool,
    /// That end in a sentence ("left end"); `None` for a duct.
    pub start_words: Option<crate::Text>,
}

impl PanelCarrier {
    /// A position `s` along the rail from its path's first point as from its start ([`PanelCarrier::measured_back`]),
    /// and back: what Properties, the live region and the ghost's chip say.
    pub fn from_start(&self, s: i128) -> i128 {
        match self.length {
            Some(l) if self.measured_back => l - s,
            _ => s,
        }
    }
}

/// One placement on a panel page's surface, by ID.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PanelPlacement {
    /// The placement's ID (the entity a click on its footprint or label selects).
    pub id: Uuid,
    /// The placement record.
    pub placement: Id<Placement>,
    /// The device's ID.
    pub device: Uuid,
    /// The layout label on this page (`layout_label`).
    pub label: String,
    /// The box of its label (or balloon) where the page prints it, page nm: what a drag of the label grabs; `None`
    /// when the page prints none.
    pub label_box: Option<Rect>,
    /// Whether a person moved its label (`label_at`): its menu offers to put it back.
    pub label_moved: bool,
    /// The device's tag as a sentence names it (`-102F1`, `T55`).
    pub tag: String,
    /// The rail it sits on; `None` on the surface.
    pub carrier: Option<Uuid>,
    /// The pose: `t.x`, `t.y` (a rail's clip point `s` and 0, or a surface's `u`, `v`) and its quarter turns.
    pub pose: (i64, i64, u8),
    /// The footprint, surface nm.
    pub footprint: Rect,
    /// Whether it is locked.
    pub locked: bool,
    /// Whether its footprint is unknown.
    pub unknown: bool,
    /// Whether it places a strip as a whole.
    pub strip: bool,
    /// A strip's declared end-bracket width.
    pub bracket_width: Option<i128>,
    /// The realised part's mount kind.
    pub mount_kind: Option<MountKind>,
    /// The mount kind in words (`TS 35×7.5`, `screw-mounted`; `ew_derive::text::mount_kind`); empty without one.
    pub mount_label: crate::Text,
    /// The clip point's distance from the footprint's left edge along a rail, for its current turn.
    pub clip: i128,
    /// What it takes along a rail turned 0°.
    pub extent: RailExtent,
    /// What it takes along a rail turned 180°.
    pub extent_flipped: RailExtent,
}

/// One unplaced part use of the surface's layout space, in `unplaced` order (natural full tag, then the part use's
/// order): a device with a door coupling handle beside its switch is two rows until both are placed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnplacedDevice {
    /// The device's ID.
    pub device: Uuid,
    /// The part copy to place; `None` for a strip and a device without parts.
    pub part: Option<Uuid>,
    /// The added-part number of the part use to place (`layout.place {added}`); `None` for one of the device's own.
    pub added: Option<u16>,
    /// Whether it is a part use beside the primary one (a door coupling handle, an added block).
    pub second: bool,
    /// Its tag as a sentence names it (`F55`, `-201U9`).
    pub label: String,
    /// The primary part's number; `None` without a part.
    pub part_number: Option<String>,
    /// The primary part's `W × H`, nm; `None` when unknown.
    pub size: Option<(i128, i128)>,
    /// The part's mount kind.
    pub mount_kind: Option<MountKind>,
    /// The mount kind in words (`TS 35×7.5`, `screw-mounted`); empty without one.
    pub mount_label: crate::Text,
    /// Whether it is a strip placed as a whole.
    pub strip: bool,
    /// A strip's declared end-bracket width.
    pub bracket_width: Option<i128>,
    /// Whether it belongs to an assembly (it has children, or a parent).
    pub assembly: bool,
    /// What it takes along a rail turned 0°.
    pub extent: RailExtent,
    /// What it takes along a rail turned 180°.
    pub extent_flipped: RailExtent,
    /// Per rail of the surface that holds a member of its assembly: the left edge it is pushed in at
    /// (`member_slot`), in carrier order.
    pub slots: Vec<(Uuid, i128)>,
}

/// The panel data of a panel-layout page for the layout tools, all in surface nm.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PanelTables {
    /// The printed folio.
    pub folio: String,
    /// The page's ID.
    pub page: Uuid,
    /// The surface shown.
    pub surface: Uuid,
    /// Whether the surface is the mounting plate (else a door, a wall, the top or the bottom).
    pub plate: bool,
    /// The surface's kind: what goes on it itself (`fits_surface`).
    pub face: ew_schema::SurfaceKind,
    /// The surface's datum corner as a map: a point's measure from it is `origin + sign · p` on each axis
    /// (`from_datum`, doc 12 §2.8), and back.
    pub datum: ((i128, i128), (i128, i128)),
    /// The datum corner in a sentence ("bottom-left"), which the card's measures count from.
    pub datum_words: crate::Text,
    /// The projection the placements layer draws with (`page_surface_view`, the frame's factor included).
    pub projection: Projection,
    /// The surface's usable polygon.
    pub usable: Vec<(i64, i64)>,
    /// The location of the surface's layout space as a designation prints it (`+J-E-2416`).
    pub location: String,
    /// The carriers, in `carrier_labels` order.
    pub carriers: Vec<PanelCarrier>,
    /// The placements on the surface and on its carriers, by ID.
    pub placements: Vec<PanelPlacement>,
    /// The unplaced devices of the surface's layout space, in `unplaced` order.
    pub unplaced: Vec<UnplacedDevice>,
    /// Whether the view labels its placements with item numbers (alone, with their tags, or where a tag does not fit).
    pub numbered: bool,
    /// What the view labels its placements with.
    pub show: LabelShow,
    /// Whether the project writes a decimal comma (`settings.formatting.decimal_separator`): the tools' texts
    /// print millimetres as the project's other millimetre texts do.
    pub decimal_comma: bool,
    /// The report blocks embedded on the page (its legend), by ID: what Select picks, drags and resizes there.
    pub blocks: Vec<PanelBlock>,
    /// The surface's holes by hand, by ID: what Delete takes off it and Select drags.
    pub features: Vec<PanelFeature>,
    /// The things on the surface in reading order (`face_things`): what a selection of them is, Tab's walk, the
    /// count the HUD says.
    pub things: Vec<FaceThing>,
}

/// A hole by hand of a panel page's surface: its ID and its centre, surface nm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PanelFeature {
    /// The feature's ID.
    pub id: Uuid,
    /// Its centre in the surface's frame.
    pub at: (i64, i64),
}

/// A report block embedded on a panel page (a legend), page nm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PanelBlock {
    /// The block's ID.
    pub id: Uuid,
    /// Its rectangle as stored (`ReportBlock.embedded.rect`): the room it may take.
    pub rect: Rect,
    /// The box it draws (`ew_scene::embedded::boxed_box`: a lookup table ends under its last row).
    pub drawn: Rect,
}

impl PanelTables {
    /// The embedded block with the ID `id`.
    pub fn block(&self, id: Uuid) -> Option<&PanelBlock> {
        self.blocks.iter().find(|b| b.id == id)
    }

    /// The hole by hand with the ID `id`.
    pub fn feature(&self, id: Uuid) -> Option<&PanelFeature> {
        self.features.iter().find(|f| f.id == id)
    }

    /// The placement row with the ID `id`.
    pub fn placement(&self, id: Uuid) -> Option<&PanelPlacement> {
        self.placements.iter().find(|p| p.id == id)
    }

    /// The measure of the surface point `p` from the datum corner (`from_datum`).
    pub fn measured(&self, p: (i128, i128)) -> (i128, i128) {
        let ((ox, oy), (sx, sy)) = self.datum;
        (ox + sx * p.0, oy + sy * p.1)
    }

    /// The surface point whose measure from the datum corner is `m` ([`PanelTables::measured`] back).
    pub fn from_measured(&self, m: (i128, i128)) -> (i128, i128) {
        let ((ox, oy), (sx, sy)) = self.datum;
        (sx * (m.0 - ox), sy * (m.1 - oy))
    }

    /// Whether the unplaced row `u` goes on this face (doc 12-3d §12.7): its part goes on the surface itself (`fits_surface`), or
    /// on a rail of it; a part without a mount kind on the plate.
    pub fn waits_here(&self, u: &UnplacedDevice) -> bool {
        use ew_derive::layout::{Fit, fits_rail, fits_surface};
        let rail = self.carriers.iter().any(|c| {
            c.axis.is_some()
                && c.profile
                    .as_ref()
                    .is_some_and(|p| fits_rail(u.mount_kind.as_ref(), p) == Fit::Fits)
        });
        match fits_surface(u.mount_kind.as_ref(), &self.face) {
            Fit::Fits => true,
            Fit::Unknown => self.plate || rail,
            Fit::DoesNotFit => rail,
        }
    }

    /// The thing on the surface whose record has the ID `id`.
    pub fn thing(&self, id: Uuid) -> Option<&FaceThing> {
        self.things.iter().find(|t| thing_uuid(t.record) == id)
    }

    /// The carrier row with the ID `id`.
    pub fn carrier(&self, id: Uuid) -> Option<&PanelCarrier> {
        self.carriers.iter().find(|c| c.id == id)
    }

    /// The first unplaced row of the device `id` (its primary part's, while that is unplaced).
    pub fn unplaced_device(&self, id: Uuid) -> Option<&UnplacedDevice> {
        self.unplaced.iter().find(|u| u.device == id)
    }

    /// The unplaced row of the device `id` with the part `part` (with `added`, the added part of that number), else its
    /// first.
    pub fn unplaced_part(&self, id: Uuid, part: Option<Uuid>, added: Option<u16>) -> Option<&UnplacedDevice> {
        (part.and_then(|p| {
            (self.unplaced.iter())
                .find(|u| u.device == id && u.part == Some(p) && (added.is_none() || u.added == added))
        }))
        .or_else(|| self.unplaced_device(id))
    }

    /// The surface point of the page point `p` ([`surface_of_page`]).
    pub fn to_surface(&self, p: (i64, i64)) -> (i128, i128) {
        surface_of_page(&self.projection, p)
    }

    /// The page point of the surface point `p` ([`page_of_surface`]).
    pub fn to_page(&self, p: (i128, i128)) -> (i64, i64) {
        page_of_surface(&self.projection, p)
    }
}

/// The ID of a thing's record (`FaceThing::record`).
pub fn thing_uuid(record: ThingRecord) -> Uuid {
    match record {
        ThingRecord::Placement(p) => p.as_uuid(),
        ThingRecord::Feature(f) => f.as_uuid(),
        ThingRecord::Carrier(c) => c.as_uuid(),
    }
}

/// The surface point of the page point `p` by the inverse projection: `u = (x − datum.x)·den/num`,
/// `v = (datum.y − y)·den/num`, in i128 with one rounding to the nearest nm, halves away from zero.
pub fn surface_of_page(projection: &Projection, p: (i64, i64)) -> (i128, i128) {
    let num = projection.num.max(1);
    let den = projection.den;
    let (dx, dy) = (i128::from(projection.datum.x.0), i128::from(projection.datum.y.0));
    (
        div_round_ties_away((i128::from(p.0) - dx).saturating_mul(den), num),
        div_round_ties_away((dy - i128::from(p.1)).saturating_mul(den), num),
    )
}

/// The page point of the surface point `(u, v)` by the projection (`Projection::point` in i128, saturating at the
/// `i64` range).
pub fn page_of_surface(projection: &Projection, (u, v): (i128, i128)) -> (i64, i64) {
    let len = |l: i128| div_round_ties_away(l.saturating_mul(projection.num), projection.den.max(1));
    let x = i128::from(projection.datum.x.0).saturating_add(len(u));
    let y = i128::from(projection.datum.y.0).saturating_sub(len(v));
    let sat = |n: i128| i64::try_from(n).unwrap_or(if n < 0 { i64::MIN } else { i64::MAX });
    (sat(x), sat(y))
}

/// A device's tag as a sentence names it (the derived short tag, `-102F1`), empty without one.
fn device_tag(q: &Q, d: Id<Device>) -> String {
    q.try_get::<DeviceTag>(d)
        .ok()
        .and_then(|t| t.as_ref().as_ref().map(Tag::short))
        .unwrap_or_default()
}

/// The root of a device's assembly (as `layout.place_assembly` finds it): the device when it has
/// children, else its parent.
fn assembly_root(q: &Q, device: &Device) -> Option<Id<Device>> {
    if q.idx().device_children(device.id).any(|c| c != device.id) {
        Some(device.id)
    } else {
        device.parent
    }
}

/// The `i64` pair of a point.
fn xy(p: Pt2) -> (i64, i64) {
    (p.x.0, p.y.0)
}

/// The carriers of a surface.
fn carriers_of(q: &Q, surface: Id<MountingSurface>) -> Vec<PanelCarrier> {
    let table = q.table::<Carrier>();
    let mut out = Vec::new();
    for (id, label) in carrier_labels(q, surface) {
        let Some(c) = table.get(id) else {
            continue;
        };
        let geom = q.get::<CarrierGeometry>(id);
        let geom = geom.as_ref().as_ref();
        let rail = c.kind == CarrierKind::Rail;
        let (profile, width, height) = match &c.params {
            CarrierParams::Rail(r) => (
                Some(r.profile.clone()),
                Profile::of(&r.profile).map(Profile::width),
                None,
            ),
            CarrierParams::Duct(d) => (None, Some(i128::from(d.width.0)), Some(i128::from(d.height.0))),
            _ => (None, None, None),
        };
        let axis = rail.then(|| RailAxis::of(&c.path)).flatten().map(|a| PanelAxis {
            start: (i128::from(a.start.x.0), i128::from(a.start.y.0)),
            dir: a.dir.rotate((1, 0)),
        });
        let length = geom.and_then(|g| g.length);
        let (items, spans) = if axis.is_some() {
            let items = rail_items(q, id);
            let spans = q
                .get::<GroupAccessories>(id)
                .iter()
                .map(|b| (b.s0, b.s1))
                .collect();
            (items, spans)
        } else {
            (Vec::new(), Vec::new())
        };
        out.push(PanelCarrier {
            id: id.as_uuid(),
            carrier: id,
            kind: if rail { "rail" } else { "duct" },
            label: ew_derive::text::carrier_label(label),
            sentence: ew_derive::text::carrier_in_sentence(label),
            path: c.path.iter().copied().map(xy).collect(),
            axis,
            length,
            profile,
            part: c.part.as_ref().map(|p| p.copy.as_uuid()),
            width,
            height,
            outline: geom.map(|g| g.outline.clone()).unwrap_or_default(),
            items,
            brackets: spans,
            measured_back: rail
                && length.is_some_and(|l| l != 0 && ew_derive::layout::rail_position(q, id, 0) == l),
            start_words: ew_derive::layout::rail_assembly(q, id)
                .map(|a| ew_derive::text::rail_start(a.start)),
        });
    }
    out
}

/// A mount kind in words; an empty text without one.
fn mount_words(kind: Option<&MountKind>) -> crate::Text {
    kind.map_or_else(
        || crate::Text::bare(crate::TextArg::Plain(String::new())),
        ew_derive::text::mount_kind,
    )
}

/// The mount kind of a part use's part.
fn mount_of(q: &Q, part: Option<&ew_schema::PartRef>) -> Option<MountKind> {
    let p = part?;
    q.table::<LibCopy<Part>>()
        .get(p.copy)
        .and_then(|c| c.item.mech.as_ref().and_then(|m| m.mount_kind.clone()))
}

/// The placements of a surface with their rail data.
fn placements_of(q: &Q, page: Id<Page>, surface: Id<MountingSurface>) -> Vec<PanelPlacement> {
    let Some(view) = q.get::<PageSurfaceView>(page).as_ref().clone() else {
        return Vec::new();
    };
    let table = q.table::<Placement>();
    let devices = q.devices();
    let labels = super::layers::page_layer(q, PageRef::Drawn(page), ew_dl::Layer::Labels);
    let mut out = Vec::new();
    for pid in placements_on(q, surface) {
        let (Some(pl), Some(geom)) = (table.get(pid), q.get::<PlacementGeometry>(pid).as_ref().clone())
        else {
            continue;
        };
        let Some(dev) = devices.get(pl.device) else {
            continue;
        };
        let turn = Quarter::of(pl.pose.q);
        // The part it stands for (`realisation`): its extent and its mount.
        let realised = realisation(q, dev, pl).part;
        let extent = rail_extent(q, dev, realised.as_ref(), false);
        let extent_flipped = rail_extent(q, dev, realised.as_ref(), true);
        let current = if turn == Some(Quarter::HALF) {
            extent_flipped
        } else {
            extent
        };
        out.push(PanelPlacement {
            id: pid.as_uuid(),
            placement: pid,
            device: pl.device.as_uuid(),
            label: drawn_label(q, pid, page, view.mode),
            label_box: labels.panel_labels.get(&pid.as_uuid()).copied(),
            label_moved: pl.label_at.is_some(),
            tag: device_tag(q, pl.device),
            carrier: match pl.carrier {
                CarrierRef::Carrier(c) => Some(c.as_uuid()),
                _ => None,
            },
            pose: (pl.pose.t[0].0, pl.pose.t[1].0, turn.map_or(0, Quarter::k)),
            footprint: geom.footprint,
            locked: pl.locked,
            unknown: geom.unknown,
            strip: current.strip,
            bracket_width: if current.strip {
                ew_derive::strip_bracket(q, dev).map(|b| b.width)
            } else {
                None
            },
            mount_kind: mount_of(q, realised.as_ref()),
            mount_label: mount_words(mount_of(q, realised.as_ref()).as_ref()),
            clip: current.clip,
            extent,
            extent_flipped,
        });
    }
    out
}

/// The unplaced devices of a layout space with their slots on the surface's rails.
fn unplaced_of(q: &Q, space: Id<LayoutSpace>, carriers: &[PanelCarrier]) -> Vec<UnplacedDevice> {
    let devices = q.devices();
    let parts = q.table::<LibCopy<Part>>();
    let placements = q.table::<Placement>();
    // Pre-index each rail's placed items by device once instead of scanning `c.items` per assembly member.
    let items_by_rail: Vec<(Uuid, _)> = carriers
        .iter()
        .filter(|c| c.axis.is_some())
        .map(|c| {
            let mut by_dev: std::collections::BTreeMap<Id<Device>, Vec<RailItem>> =
                std::collections::BTreeMap::new();
            for item in &c.items {
                if let Some(dev) = item.placement.and_then(|p| placements.get(p)).map(|p| p.device) {
                    by_dev.entry(dev).or_default().push(*item);
                }
            }
            (c.id, by_dev)
        })
        .collect();
    let mut out = Vec::new();
    for waiting in q.get::<Unplaced>(space).iter() {
        let (d, use_part) = (waiting.device, &waiting.part);
        let Some(dev) = devices.get(d) else {
            continue;
        };
        let part = use_part.as_ref().map(|u| u.part.clone());
        // A part of a device that is placed, or another part of one that waits: named as a part.
        let second = !waiting.device_waits;
        let mech = part
            .as_ref()
            .and_then(|p| parts.get(p.copy))
            .and_then(|c| c.item.mech.clone());
        let extent = rail_extent(q, dev, part.as_ref(), false);
        let extent_flipped = rail_extent(q, dev, part.as_ref(), true);
        let size = mech
            .as_ref()
            .and_then(|m| Some((i128::from(m.width?.0), i128::from(m.height?.0))));
        let mount_kind = mech.as_ref().and_then(|m| m.mount_kind.clone());
        let bracket_width = if extent.strip {
            ew_derive::strip_bracket(q, dev).map(|b| b.width)
        } else {
            None
        };
        let root = assembly_root(q, dev);
        let mut slots = Vec::new();
        if let Some(root) = root {
            let order = member_order(q, root);
            let at = order.iter().position(|x| *x == d).unwrap_or(0);
            let item = RailItem {
                s0: 0,
                s1: extent.width,
                strip: extent.strip,
                w: bracket_width,
                pad: extent.pad,
                locked: false,
                placement: None,
            };
            for (cid, by_dev) in &items_by_rail {
                let items_of = |member: Id<Device>| -> &[RailItem] {
                    by_dev.get(&member).map_or(&[][..], Vec::as_slice)
                };
                // As `layout.place_assembly` inserts a member: after its nearest earlier member on the
                // rail, else before its first later one.
                let pred = order[..at]
                    .iter()
                    .rev()
                    .find_map(|m| items_of(*m).iter().max_by_key(|i| (i.s1, i.s0)).copied());
                let succ = match pred {
                    Some(_) => None,
                    None => order
                        .get(at + 1..)
                        .unwrap_or_default()
                        .iter()
                        .find_map(|m| items_of(*m).iter().min_by_key(|i| (i.s0, i.s1)).copied()),
                };
                if pred.is_some() || succ.is_some() {
                    slots.push((*cid, member_slot(pred.as_ref(), succ.as_ref(), &item)));
                }
            }
        }
        out.push(UnplacedDevice {
            device: d.as_uuid(),
            part: use_part.as_ref().map(|u| u.part.copy.as_uuid()),
            added: use_part.as_ref().and_then(|u| u.added),
            second,
            label: device_tag(q, d),
            part_number: part
                .as_ref()
                .and_then(|p| ew_derive::printed_part(q, p))
                .map(|c| c.item.part_number.to_string()),
            size,
            mount_label: mount_words(mount_kind.as_ref()),
            mount_kind,
            strip: extent.strip,
            bracket_width,
            assembly: root.is_some(),
            extent,
            extent_flipped,
            slots,
        });
    }
    out
}

/// The panel tables of the panel-layout page `page`; `None` without a surface view or a surface.
pub(crate) fn panel_tables_of(q: &Q, folio: &str, page: Id<Page>) -> Option<PanelTables> {
    let view = q.get::<PageSurfaceView>(page).as_ref().clone()?;
    let surface = q.table::<MountingSurface>().get(view.surface).cloned()?;
    let carriers = carriers_of(q, surface.id);
    let placements = placements_of(q, page, surface.id);
    let space = q.table::<Enclosure>().get(surface.enclosure).map(|e| e.space);
    let location = space
        .and_then(|s| q.table::<LayoutSpace>().get(s).map(|s| s.location))
        .map(|l| location_text(q, l))
        .unwrap_or_default();
    let unplaced = space.map(|s| unplaced_of(q, s, &carriers)).unwrap_or_default();
    Some(PanelTables {
        folio: folio.to_owned(),
        page: page.as_uuid(),
        surface: surface.id.as_uuid(),
        plate: surface.kind == ew_schema::SurfaceKind::Plate,
        face: surface.kind.clone(),
        datum: {
            let o = ew_derive::layout::from_datum(q, &surface, (0, 0));
            let one = ew_derive::layout::from_datum(q, &surface, (1, 1));
            (o, (one.0 - o.0, one.1 - o.1))
        },
        datum_words: ew_derive::text::corner_in_sentence(&ew_derive::layout::surface_datum(q, &surface)),
        projection: view.projection,
        usable: surface.usable.iter().copied().map(xy).collect(),
        location,
        carriers,
        placements,
        unplaced,
        numbered: view.show != LabelShow::Tags,
        show: view.show,
        decimal_comma: comma(q),
        blocks: blocks_of(q, page),
        features: q
            .table::<ew_schema::SurfaceFeature>()
            .iter()
            .filter(|(_, f)| f.surface == surface.id)
            .map(|(id, f)| PanelFeature {
                id: id.as_uuid(),
                at: (f.at.x.0, f.at.y.0),
            })
            .collect(),
        things: ew_derive::layout::face_things(q, surface.id),
    })
}

/// The report blocks embedded on `page`, by ID, with the boxes they draw.
fn blocks_of(q: &Q, page: Id<Page>) -> Vec<PanelBlock> {
    let sheet = q
        .get::<PageFrameOf>(PageRef::Drawn(page))
        .as_ref()
        .as_ref()
        .map_or(SheetMap::IDENTITY, |f| SheetMap::of(&f.form));
    let styles = text_style_table(q);
    let mut out: Vec<PanelBlock> = q
        .table::<ew_schema::ReportBlock>()
        .iter()
        .filter_map(|(id, b)| {
            let e = b.embedded.as_ref().filter(|e| e.page == page)?;
            let rect = e.rect.0;
            let table = super::view::boxed_table(q, b, page);
            let drawn = ew_scene::embedded::boxed_box(rect, &table, sheet, super::fonts(q), &styles);
            Some(PanelBlock {
                id: id.as_uuid(),
                rect,
                drawn,
            })
        })
        .collect();
    out.sort_by_key(|b| b.id);
    out
}

/// Where Add legend would put a panel page's legend ([`Session::legend_offer`](crate::Session::legend_offer)).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LegendOffer {
    /// The page is no panel-layout page, or it shows no surface yet.
    NoLayout,
    /// The page holds a legend already: this embedded `enclosure_legend` block (the first by ID).
    Exists(Uuid),
    /// The surface the page shows has its legend page (a legend list, doc 12 §5.4).
    Paged,
    /// No side of the layout leaves the room in which the legend prints every row and every text whole: Add legend
    /// makes its legend page.
    NoRoom,
    /// The rectangle beside the layout on the page (page nm) where the legend goes and prints whole.
    At(Rect),
}

/// The printed columns of a legend a person makes, beside the layout or as its page (doc 12 §5.4): `(key, weight)`,
/// the position, the tag, the quantity, the part number and the description.
pub const LEGEND_COLUMNS: [(&str, u32); 5] = [
    ("pos", 8),
    ("tag", 18),
    ("qty", 10),
    ("part_number", 24),
    ("description", 40),
];

/// `legend_offer(page)`: [`LegendOffer`] of a panel page, memoised, since the window asks it every frame for the menus
/// and the hint while the fit of the legend shapes its texts.
#[derive(Debug)]
pub struct LegendOfferOf;

impl Query for LegendOfferOf {
    type Key = Id<Page>;
    type Value = LegendOffer;
    const FAMILY: &'static str = "legend_offer";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Id<Page>) -> Arc<LegendOffer> {
        Arc::new(legend_offer_of(q, *key))
    }
}

/// Whether the legend Add legend would make in `rect` on `page` prints every row and every text whole there: as its
/// box draws it, no row left out and no text cut (a description may wrap, an identifier shrink).
fn prints_whole(q: &Q, page: Id<Page>, rect: Rect) -> bool {
    let kind = ew_schema::ReportKind::EnclosureLegend;
    let Some(def) = ew_reports::Registry::builtin().get(&kind) else {
        return false;
    };
    let nil = Uuid::nil();
    let block = ew_schema::ReportBlock {
        id: Id::from_uuid(nil),
        v: 1,
        source: ew_schema::ReportSource::Kind(kind),
        manual: Default::default(),
        sort: Vec::new(),
        group: None,
        form: Id::from_uuid(nil),
        section: None,
        first_folio: None,
        continuation: Default::default(),
        title: Default::default(),
        empty: Default::default(),
        embedded: Some(ew_schema::EmbedSpec {
            page,
            rect: ew_schema::Bounds(rect),
            extra: Default::default(),
        }),
        source_ref: None,
        extra: Default::default(),
        columns: LEGEND_COLUMNS
            .iter()
            .map(|(key, weight)| ew_schema::ReportColumn {
                key: (*key).to_owned(),
                weight: *weight,
                heading: Default::default(),
                extra: Default::default(),
            })
            .collect(),
        caption: Default::default(),
        legend: Default::default(),
        added_rows: Vec::new(),
        layout_page: None,
    };
    let set = ew_reports::arranged(q, &block, def.rows(q, &block));
    let table = super::view::boxed_table_of(q, &block, &set, page);
    let sheet = q
        .get::<PageFrameOf>(PageRef::Drawn(page))
        .as_ref()
        .as_ref()
        .map_or(SheetMap::IDENTITY, |f| SheetMap::of(&f.form));
    let view = ew_scene::embedded::EmbeddedView {
        rect,
        content: ew_scene::embedded::EmbeddedContent::Table(table),
    };
    let lowered = ew_scene::embedded::lower_embedded(&view, sheet, super::fonts(q), &text_style_table(q));
    !lowered.findings.iter().any(|f| {
        matches!(
            f,
            ew_scene::table::TableFinding::TooManyRows { .. }
                | ew_scene::table::TableFinding::Overflow { .. }
        )
    })
}

/// The least room a legend takes beside the layout: 60 mm wide, 40 mm high (page nm).
const LEGEND_MIN: (i64, i64) = (60_000_000, 40_000_000);

/// The gap between the layout and its legend, and between the legend and the drawing area's edge: 10 mm and 5 mm.
const LEGEND_GAP: (i64, i64) = (10_000_000, 5_000_000);

/// [`LegendOffer`] of the panel page `page`: the layout's extent on the page is its enclosure's outline (else its
/// plate's, else its usable polygon's bounds) as the page projects it; the legend takes the largest free part of the
/// frame's drawing area right of it, left of it, below it or above it (in that order on a tie), [`LEGEND_GAP`] off
/// the layout and the area's edge, when that part is at least [`LEGEND_MIN`] and the legend prints whole there
/// ([`prints_whole`]). A surface with a legend page is offered no second legend.
fn legend_offer_of(q: &Q, page: Id<Page>) -> LegendOffer {
    let Some(view) = panel_view(
        q,
        page,
        Parts {
            surface: true,
            ..Parts::NONE
        },
    ) else {
        return LegendOffer::NoLayout;
    };
    let held = q.table::<ew_schema::ReportBlock>().iter().find_map(|(id, b)| {
        (b.embedded.as_ref().is_some_and(|e| e.page == page)
            && matches!(
                b.source,
                ew_schema::ReportSource::Kind(ew_schema::ReportKind::EnclosureLegend)
            ))
        .then_some(id)
    });
    if let Some(block) = held {
        return LegendOffer::Exists(block.as_uuid());
    }
    if view
        .surface
        .as_ref()
        .is_some_and(|s| !legend_blocks(q, s.surface).is_empty())
    {
        return LegendOffer::Paged;
    }
    let p = view.projection;
    let Some(layout) = view.surface.as_ref().and_then(|s| {
        s.enclosure
            .map(|(_, r)| r)
            .or(s.sheet)
            .or(s.plate)
            .or_else(|| bounds(&s.usable))
            .and_then(|r| p.rect(r))
    }) else {
        return LegendOffer::NoLayout;
    };
    // The drawing area is in page coordinates already (the frame's geometry before its page-to-sheet map).
    let Some((area, _)) = super::scale_fit::drawing_area(q, page) else {
        return LegendOffer::NoRoom;
    };
    let (gap, edge) = LEGEND_GAP;
    let (x0, y0, x1, y1) = (
        area.min().x.0 + edge,
        area.min().y.0 + edge,
        area.max().x.0 - edge,
        area.max().y.0 - edge,
    );
    let (lx0, ly0, lx1, ly1) = (
        layout.min().x.0 - gap,
        layout.min().y.0 - gap,
        layout.max().x.0 + gap,
        layout.max().y.0 + gap,
    );
    let sides = [
        (lx1, y0, x1, y1),
        (x0, y0, lx0, y1),
        (x0, ly1, x1, y1),
        (x0, y0, x1, ly0),
    ];
    let mut best: Option<(i128, Rect)> = None;
    for (a, b, c, d) in sides {
        let (w, h) = (c.saturating_sub(a), d.saturating_sub(b));
        if w < LEGEND_MIN.0 || h < LEGEND_MIN.1 {
            continue;
        }
        let size = i128::from(w) * i128::from(h);
        if best.is_none_or(|(s, _)| size > s) {
            best = Some((
                size,
                Rect::from_points(Pt2::new(Nm(a), Nm(b)), Pt2::new(Nm(c), Nm(d))),
            ));
        }
    }
    match best {
        Some((_, r)) if prints_whole(q, page, r) => LegendOffer::At(r),
        _ => LegendOffer::NoRoom,
    }
}

impl crate::Session {
    /// The slot texts of the drawn page labelled `folio` where its labels layer prints them, in print order: what a
    /// drag of a symbol's text grabs (doc 06 §2.5); empty for an unknown folio or a generated page.
    pub fn page_slot_texts(&self, folio: &str) -> Vec<ew_scene::page::SlotTextBox> {
        let q = self.query();
        let order = q.get::<ew_derive::PageOrder>(());
        let Some(entry) = order.by_folio(folio) else {
            return Vec::new();
        };
        super::layers::page_layer(&q, entry.page, ew_dl::Layer::Labels)
            .slot_texts
            .clone()
    }

    /// Where Add legend would put the legend of the panel page `page` ([`LegendOffer`]); `NoLayout` for a page the
    /// project does not hold.
    pub fn legend_offer(&self, page: Uuid) -> LegendOffer {
        *self.query().get::<LegendOfferOf>(Id::from_uuid(page))
    }

    /// The printed folio of the first page, in page order, of the legend list of the plate the panel page `page` shows
    /// (doc 12 §5.4: a legend belongs to the plate, whichever of its layout pages it was made from); `None` without one.
    pub fn legend_page_folio(&self, page: Uuid) -> Option<String> {
        let q = self.query();
        let blocks = legend_blocks(&q, ew_derive::layout::page_surface(&q, Id::from_uuid(page))?);
        let order = q.get::<ew_derive::PageOrder>(());
        order
            .entries
            .iter()
            .find(|e| matches!(e.page, PageRef::Generated { block, .. } if blocks.contains(&block)))
            .map(|e| e.folio.clone())
    }

    /// `panel_tables(folio)`: the panel data of the panel-layout page labelled `folio` for the layout
    /// tools, keyed by folio like [`Session::page_tables`](crate::Session::page_tables); `None` for an unknown folio,
    /// a page that is not a panel-layout page or one without a surface view. A plain function over `Q`.
    pub fn panel_tables(&self, folio: &str) -> Option<PanelTables> {
        let q = self.query();
        let order = q.get::<ew_derive::PageOrder>(());
        let entry = order.by_folio(folio)?;
        let ew_derive::PageRef::Drawn(page) = entry.page else {
            return None;
        };
        panel_tables_of(&q, folio, page)
    }

    /// Structured per-reason diagnostics explaining which cables await glands on `surface` and why others cannot
    /// be placed here yet (`wrong_surface_kind`, `no_diameter`, `none_seals`, `already_placed`, `location_mismatch`,
    /// `no_cables_in_project`).
    pub fn gland_diagnostics(&self, surface: Uuid) -> GlandDiagnostics {
        let q = self.query();
        let mut diag = GlandDiagnostics::default();
        let all_cables: Vec<Id<Device>> = q
            .devices()
            .iter()
            .filter(|(_, d)| d.aspects.cable.is_some())
            .map(|(id, _)| id)
            .collect();
        diag.no_cables_in_project = all_cables.is_empty();
        let Some(surf) = q.table::<MountingSurface>().get(Id::from_uuid(surface)) else {
            return diag;
        };
        if !matches!(
            surf.kind,
            ew_schema::SurfaceKind::Left
                | ew_schema::SurfaceKind::Right
                | ew_schema::SurfaceKind::Top
                | ew_schema::SurfaceKind::Bottom
        ) {
            diag.wrong_surface_kind = Some(surf.kind.clone());
        }
        let Some(space) = q.table::<Enclosure>().get(surf.enclosure).map(|e| e.space) else {
            return diag;
        };
        diag.cabinet = (q.table::<LayoutSpace>().get(space))
            .map_or_else(String::new, |s| ew_derive::layout::location_text(&q, s.location));
        let glands = q.get::<ew_derive::layout::CableGlands>(space);
        let mut seen_cables: std::collections::BTreeSet<Id<Device>> = std::collections::BTreeSet::new();
        for g in glands.iter() {
            seen_cables.insert(g.cable);
            if g.placed.is_some() {
                diag.already_placed.push(g.cable.as_uuid());
                continue;
            }
            match &g.part {
                Ok(_) => diag.waiting.push(g.cable.as_uuid()),
                Err(ew_derive::layout::NoGland::NoDiameter) => {
                    diag.no_diameter.push(g.cable.as_uuid());
                }
                Err(ew_derive::layout::NoGland::NoneSeals { od }) => {
                    diag.none_seals.push((g.cable.as_uuid(), i128::from(od.0)));
                }
                Err(ew_derive::layout::NoGland::PreAssembled) => {
                    diag.pre_assembled.push(g.cable.as_uuid());
                }
            }
        }
        for cable in all_cables {
            if !seen_cables.contains(&cable) {
                diag.location_mismatch.push(cable.as_uuid());
            }
        }
        diag
    }

    /// The folio of the panel layout page the unplaced `device` waits for (doc 12 §3.3, §3.8): its cabinet's door for a
    /// device whose part goes in a cut-out, else its mounting plate. `None` for a device no cabinet waits for, and for a
    /// face no page shows yet.
    pub fn layout_folio_for(&self, device: Uuid) -> Option<String> {
        let q = self.query();
        let d = Id::<Device>::from_uuid(device);
        let (space, part) = q.table::<LayoutSpace>().iter().find_map(|(space, _)| {
            let unplaced = q.get::<Unplaced>(space);
            let waiting = unplaced.iter().find(|w| w.device == d)?;
            Some((space, waiting.part.as_ref().map(|u| u.part.clone())))
        })?;
        let cutout = part
            .and_then(|p| {
                q.table::<LibCopy<Part>>()
                    .get(p.copy)
                    .and_then(|c| c.item.mech.clone())
            })
            .and_then(|m| m.mount_kind)
            == Some(MountKind::DoorCutout);
        let kind = if cutout {
            ew_schema::SurfaceKind::Door
        } else {
            ew_schema::SurfaceKind::Plate
        };
        let enclosure = q
            .table::<Enclosure>()
            .iter()
            .find(|(_, e)| e.space == space)
            .map(|(id, _)| id)?;
        let surface = q
            .table::<MountingSurface>()
            .iter()
            .find(|(_, s)| s.enclosure == enclosure && s.kind == kind)
            .map(|(id, _)| id)?;
        let page = ew_derive::layout::surface_page(&q, surface)?;
        q.get::<ew_derive::PageOrder>(())
            .entries
            .iter()
            .find(|e| e.page == PageRef::Drawn(page))
            .map(|e| e.folio.clone())
    }

    /// How many fixing holes the rails and ducts of the project make on their surfaces (doc 12 §10.3): what a change
    /// of the workshop's Rail fixing or Duct fixing moves.
    pub fn carrier_fixing_holes(&self) -> usize {
        let q = self.query();
        q.table::<MountingSurface>()
            .iter()
            .map(|(id, _)| {
                q.get::<ew_derive::layout::SurfaceFeatures>(id)
                    .iter()
                    .filter(|f| {
                        f.owners
                            .iter()
                            .any(|o| matches!(o, ew_derive::layout::Owner::Carrier { .. }))
                    })
                    .count()
            })
            .sum()
    }

    /// Why the cable `cable` has no gland, in words with what to do, as its Gland row says it in Properties; `None` for a
    /// cable with its gland, a device that is no cable, and a project without a cabinet.
    pub fn cable_no_gland_why(&self, cable: Uuid) -> Option<crate::Text> {
        super::properties::no_gland_why(&self.query(), Id::from_uuid(cable))
    }

    /// The part copy and the field the cable `cable`'s part lacks first for its gland (its outer diameter): Edit part…
    /// opens it there, as the gland check's finding does; `None` for a cable without a cable part or whose part lacks
    /// nothing for it.
    pub fn cable_gland_lack(&self, cable: Uuid) -> Option<(Uuid, &'static str)> {
        let q = self.query();
        let device = q.devices().get(Id::from_uuid(cable))?;
        let part = ew_derive::layout::cable_part_use(&q, device)?;
        let copy = q.table::<ew_schema::LibCopy<ew_schema::Part>>().get(part.copy)?;
        ew_derive::part_fields::PartLack::of(
            part.copy,
            &copy.item,
            ew_derive::part_fields::Feature::GlandChoice,
        )
        .map(|lack| (lack.copy.as_uuid(), lack.field))
    }
}

/// Structured per-reason gland diagnostics for one surface ([`Session::gland_diagnostics`]).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct GlandDiagnostics {
    /// Cables waiting to have their gland placed on a wall/top/bottom surface (same IDs as `waiting_glands`).
    pub waiting: Vec<Uuid>,
    /// Present when the surface itself cannot carry cable glands (a mounting plate or a door).
    pub wrong_surface_kind: Option<ew_schema::SurfaceKind>,
    /// Cables leaving this cabinet whose part gives no outer diameter (`NoGland::NoDiameter`).
    pub no_diameter: Vec<Uuid>,
    /// Cables leaving this cabinet whose outer diameter no workshop-stock gland seals (`NoGland::NoneSeals { od }`),
    /// each with that diameter in nanometres.
    pub none_seals: Vec<(Uuid, i128)>,
    /// Cables leaving this cabinet that are pre-assembled, for which none is asked (`NoGland::PreAssembled`).
    pub pre_assembled: Vec<Uuid>,
    /// The cabinet as its location prints (`+CAB`).
    pub cabinet: String,
    /// Cables leaving this cabinet whose gland is already placed on a surface.
    pub already_placed: Vec<Uuid>,
    /// Cables of the project that leave no cabinet of this one's location: those between other locations, those that
    /// run inside it only, and those with an end not connected or without cores (no gland is theirs here).
    pub location_mismatch: Vec<Uuid>,
    /// True when the project holds no cable device at all.
    pub no_cables_in_project: bool,
}
