// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Route on a panel page (doc 12 §8.5, §12.5): the cabinet's plan as Route's preview shows it, from a preview of the
//! `layout.route` that stores it (ADR-0008's fork), so the card's lengths and fills are those the stored ways give.

use ew_derive::layout::{
    DuctFill, Planned, PlannedWire, RouteScope, RouteStatus, cabinet_name, carrier_label, carriers_in_order,
    page_surface, plan_routes, route_status, routed_length, stored_way, way_points,
};
use ew_derive::{PageOrder, PageRef, Q, WireLength, WireRecordSet, cp_label};
use ew_ids::{Id, Uuid};
use ew_l10n::Text;
use ew_schema::{CarrierParams, Enclosure, LayoutSpace, MountingSurface, Page};
use ew_units::{Nm, Pt2};

use crate::commands::LayoutRoute;
use crate::{AnyCommand, CmdError, Preview, Session};

/// One duct of Route's card: its label, size and fill where fullest.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CardDuct {
    /// The duct.
    pub carrier: Uuid,
    /// Its label ("Duct 1").
    pub label: crate::Text,
    /// Its nominal size ("40×60").
    pub size: String,
    /// Its fill where fullest, in whole percent.
    pub percent: i128,
    /// The fill limit, in percent.
    pub limit: u8,
    /// Whether the fullest piece is over the limit.
    pub over: bool,
    /// Where its chip stands on the page: the middle of its fullest piece (page nm); `None` on a page of another
    /// surface.
    pub chip: Option<(i64, i64)>,
    /// How many wires run along it.
    pub wires: usize,
    /// How many of them run along its fullest piece.
    pub fullest: usize,
    /// Its inner area in words, with where it comes from ("2040 mm² · 0.85 × 40 × 60 · no inner size in the part").
    pub inner: Text,
    /// What its fill assumed or left out ("with default diameters (unverified)").
    pub notes: Vec<Text>,
}

/// A stored way the panel page draws for the selection (doc 12 §12.5): its points on the page, whether it no longer
/// holds, and for a wire selected itself its chip and, where it leaves for a door, its door label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ShownWay {
    /// The points (page nm).
    pub points: Vec<(i64, i64)>,
    /// Whether it no longer holds (drawn dashed).
    pub stale: bool,
    /// For a wire selected itself: where its chip stands (page nm), its number and its length.
    pub chip: Option<((i64, i64), String, Option<Nm>)>,
    /// For a wire selected itself whose way crosses into a door: where it leaves the plate (page nm) and the device in
    /// the door.
    pub door: Option<((i64, i64), String)>,
}

/// A duct's fullest piece on its page (doc 12-3d §12.5: a selected duct shows it hatched with its fill chip).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DuctMark {
    /// The duct.
    pub carrier: Uuid,
    /// The fullest piece's two corners on the page (page nm), across the duct's whole width.
    pub piece: [(i64, i64); 2],
    /// Where the chip stands: above the piece's middle (page nm).
    pub chip: (i64, i64),
    /// The fill of the fullest piece in whole percent.
    pub percent: i128,
    /// The fill limit, in percent.
    pub limit: u8,
    /// Whether the fullest piece is over the limit.
    pub over: bool,
}

/// One wire of Route's card.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CardWire {
    /// The wire, by its carrier connection.
    pub wire: Uuid,
    /// Its number (`101.8`); empty without one.
    pub number: String,
    /// Its ends (`-101Q1:2 → -103F1:1`).
    pub ends: String,
    /// The length its stored way gave before, for a wire whose way changes.
    pub was: Option<Nm>,
    /// The length the plan gives it (for a wire with a typed length: what Route gives).
    pub length: Option<Nm>,
    /// The typed length a wire keeps.
    pub typed: Option<Nm>,
    /// Why it gets no way (Without a way), and its words.
    pub reason: Option<(ew_derive::layout::NoWay, Text)>,
    /// Why a wire is made on site (Made on site): its end outside the cabinet ("its end -104B1:13 is in +FLD").
    pub site_end: Option<Text>,
}

impl CardWire {
    /// Why the wire gets no way, as `ew route --json` names it: `unplaced`, `not_mounted`, `no_duct`, `blocked`,
    /// `ducts_apart`, `off_plate`, `other_plate`, `two_doors`, `door_size`, `open_end` or `no_location`.
    pub fn reason_key(&self) -> Option<&'static str> {
        use ew_derive::layout::NoWay;
        self.reason.as_ref().map(|(why, _)| match why {
            NoWay::Unplaced(_) => "unplaced",
            NoWay::NotMounted(_) => "not_mounted",
            NoWay::NoDuct { .. } => "no_duct",
            NoWay::Blocked(_) => "blocked",
            NoWay::OffPlate { .. } => "off_plate",
            NoWay::OtherPlate { .. } => "other_plate",
            NoWay::TwoDoors(..) => "two_doors",
            NoWay::DuctsApart { .. } => "ducts_apart",
            NoWay::DoorWithoutSize(_) => "door_size",
            NoWay::OpenEnd(_) => "open_end",
            NoWay::NoLocation(_) => "no_location",
        })
    }
}

/// One way the canvas draws while the card is open, on the surface the page shows: its points in that surface's frame.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CardWay {
    /// The wire.
    pub wire: Uuid,
    /// The points, from the first pin to the other, in the surface's frame.
    pub points: Vec<Pt2>,
    /// The same on the page (page nm), each way in a duct on a lane of its own across the duct's width, so that the
    /// ways in a duct stand side by side.
    pub page: Vec<(i64, i64)>,
    /// Whether it crosses into a door.
    pub door: bool,
    /// Where it leaves the plate for the door, on the page (page nm): the plate's edge on the hinge side.
    pub door_at: Option<(i64, i64)>,
}

/// Route's card of a cabinet (doc 12 §12.5): what the plan does, before anything changes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CabinetRoute {
    /// The layout space.
    pub space: Uuid,
    /// The cabinet's name (`+CAB`).
    pub cabinet: String,
    /// The plate the panel page shows.
    pub surface: Uuid,
    /// The command that stores the plan.
    pub command: AnyCommand,
    /// Whether every wire is planned again (the tick Route every wire again).
    pub all: bool,
    /// The wires whose way still holds and that the plan keeps (the tick's count).
    pub holding: usize,
    /// The ducts, one over the limit first, else in the legend's order.
    pub ducts: Vec<CardDuct>,
    /// The wires that get a way, in the wire list's order (Lengths).
    pub lengths: Vec<CardWire>,
    /// The wires that keep their typed length, with what Route gives (Typed by hand), or why it lays them no way.
    pub typed: Vec<CardWire>,
    /// The wires made on site.
    pub site: Vec<CardWire>,
    /// The wires without a way, each with why.
    pub without: Vec<CardWire>,
    /// The ways the plan lays on the surface the page shows.
    pub ways: Vec<CardWay>,
    /// The stored ways of wires the cabinet no longer lays (doc 12-3d §8.5), which the plan removes whatever else it
    /// does.
    pub gone: usize,
    /// The wires of those ways, each by its number or its ends, in the wire list's order; a way whose wire is no
    /// physical wire any more is counted in `gone` and named by none.
    pub gone_wires: Vec<String>,
    /// The wires with a typed length whose old way the plan removes, finding them no new one (doc 12-3d §8.5), each by
    /// its number or its ends, in the wire list's order.
    pub dropped_wires: Vec<String>,
}

impl CabinetRoute {
    /// The wires the plan lays a way for: those of Lengths and those of Typed by hand it lays (a typed wire it lays no
    /// way for keeps its length and is laid by no Route).
    pub fn laid(&self) -> impl Iterator<Item = &CardWire> {
        self.lengths
            .iter()
            .chain(self.typed.iter().filter(|w| w.reason.is_none()))
    }

    /// The ways the plan removes, in words, as Route's card and `ew route` say them before and when it stores them
    /// ("2 ways are removed because the wires are no longer laid in +CAB: 101.8, 103.2"); `None` where it removes none.
    pub fn gone_words(&self) -> Option<Text> {
        (self.gone > 0).then(|| {
            crate::package::counted(key!("route-ways-removed"), self.gone)
                .with("cabinet", self.cabinet.clone())
                .with("wires", self.gone_wires.join(", "))
        })
    }

    /// The old ways of typed wires the plan removes, in words, as Route's card and `ew route` say them; `None` where it
    /// removes none.
    pub fn dropped_words(&self) -> Option<Text> {
        let n = self.dropped_wires.len();
        (n > 0).then(|| {
            crate::package::counted(key!("route-old-ways-removed"), n)
                .with("wires", self.dropped_wires.join(", "))
        })
    }

    /// The wires with a typed length that get no way, counted in a sentence: the toast and `ew route` say it where
    /// they would else say that the wires are routed; `None` without such a wire.
    pub fn typed_words(&self) -> Option<Text> {
        let n = self.typed.iter().filter(|w| w.reason.is_some()).count();
        (n > 0).then(|| {
            crate::package::counted(key!("route-typed-no-way"), n).with("cabinet", self.cabinet.clone())
        })
    }
}

/// The layout space and plate of the panel page `page`: the space of the enclosure whose plate it shows.
fn cabinet_of_page(q: &Q, page: Id<Page>) -> Option<(Id<LayoutSpace>, Id<MountingSurface>)> {
    let surface = page_surface(q, page)?;
    let s = q.table::<MountingSurface>().get(surface)?;
    let space = q.table::<Enclosure>().get(s.enclosure)?.space;
    Some((space, surface))
}

/// The ends of a wire in words.
fn ends_text(q: &Q, r: &ew_derive::WireRecord) -> String {
    let [a, b] = r.wire.ends.map(|e| cp_label(q, e.cp));
    format!("{a} → {b}")
}

impl Session {
    /// The layout space the panel page labelled `folio` lays out; `None` for an unknown folio or a page that shows no
    /// cabinet's plate.
    pub fn cabinet_of_folio(&self, folio: &str) -> Option<Uuid> {
        let q = self.query();
        let order = q.get::<PageOrder>(());
        let PageRef::Drawn(page) = order.by_folio(folio)?.page else {
            return None;
        };
        cabinet_of_page(&q, page).map(|(space, _)| space.as_uuid())
    }

    /// The stored ways of the wires at the placements among `ids`, and of the wires among them, on the panel page
    /// labelled `folio` (doc 12 §12.5: a device selected on the panel page shows the ways of its wires, a wire selected
    /// in the Connections table or on a schematic page its way): each way's points on the page and whether it no
    /// longer holds (drawn dashed).
    pub fn ways_at(&self, folio: &str, ids: &[Uuid]) -> Vec<ShownWay> {
        let q = self.query();
        let Some(PageRef::Drawn(page)) = q.get::<PageOrder>(()).by_folio(folio).map(|e| e.page) else {
            return Vec::new();
        };
        let Some(view) = q.get::<crate::output::PageSurfaceView>(page).as_ref().clone() else {
            return Vec::new();
        };
        let records = q.get::<WireRecordSet>(());
        // The wire a selection of its stretches stands for (one row of the Connections table).
        let conns: Vec<Id<ew_schema::Connection>> = ids.iter().map(|u| Id::from_uuid(*u)).collect();
        let one = crate::output::properties::one_wire(&records, &conns).map(|r| r.wire.id);
        let mut out = Vec::new();
        for r in records.iter() {
            let Some(way) = ew_derive::layout::stored_way(&q, &r.wire) else {
                continue;
            };
            let itself = one == Some(r.wire.id) || ids.contains(&r.wire.id.as_uuid());
            let at = itself
                || way.ends.iter().any(|e| {
                    ew_derive::layout::placement_of_function(&q, e.cp.0)
                        .is_some_and(|p| ids.contains(&p.as_uuid()))
                });
            // A way is drawn on the page of its ducts' plate (of its door, between two devices of one door).
            if !at || ew_derive::layout::way_surface(&q, &way.ends, &way.way) != Some(view.surface) {
                continue;
            }
            let planned = ew_derive::layout::Way {
                ends: way.ends.clone(),
                steps: way.way.clone(),
                run: way.run,
            };
            let points = page_points(&q, Some(&view.projection), &planned, |_| 0);
            let stale = matches!(route_status(&q, &r.wire), RouteStatus::Stale { .. });
            // A wire selected itself: its chip at the middle of the longest stretch of its line, and the device in the
            // door where the way leaves the plate.
            let chip = itself.then(|| {
                let at = points
                    .windows(2)
                    .max_by_key(|w| (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs())
                    .map_or((0, 0), |w| ((w[0].0 + w[1].0) / 2, (w[0].1 + w[1].1) / 2));
                (at, r.number.clone().unwrap_or_default(), r.length.value())
            });
            let door = itself
                .then(|| {
                    let (end, at) = match (way.way.first(), way.way.last()) {
                        (Some(ew_schema::WayStep::Door(_)), _) => (&way.ends[0], points.first()),
                        (_, Some(ew_schema::WayStep::Door(_))) => (&way.ends[1], points.last()),
                        _ => return None,
                    };
                    let device = q.functions().get(end.cp.0).and_then(|f| f.device)?;
                    Some((*at?, ew_derive::short_tag(&q, device)))
                })
                .flatten();
            out.push(ShownWay {
                points,
                stale,
                chip,
                door,
            });
        }
        out
    }

    /// The fullest pieces of the ducts among `ids` on the panel page labelled `folio`, each with its fill (doc 12-3d
    /// §12.5: a selected duct shows its fullest piece hatched and its fill chip); a duct without ways along it has none.
    pub fn duct_marks(&self, folio: &str, ids: &[Uuid]) -> Vec<DuctMark> {
        let q = self.query();
        let Some(PageRef::Drawn(page)) = q.get::<PageOrder>(()).by_folio(folio).map(|e| e.page) else {
            return Vec::new();
        };
        let Some(view) = q.get::<crate::output::PageSurfaceView>(page).as_ref().clone() else {
            return Vec::new();
        };
        let projection = Some(&view.projection);
        ids.iter()
            .filter_map(|id| {
                let c = Id::<ew_schema::Carrier>::from_uuid(*id);
                let carrier = q.table::<ew_schema::Carrier>().get(c)?.clone();
                let CarrierParams::Duct(d) = &carrier.params else {
                    return None;
                };
                if carrier.surface != view.surface {
                    return None;
                }
                let fill = q.get::<DuctFill>(c).as_ref().clone()?;
                let piece = fill.fullest.and_then(|i| fill.pieces.get(i))?;
                let line = ew_derive::layout::DuctLine::of(&q, c)?;
                let (_, mid) = line.at((piece.from + piece.to) / 2)?;
                Some(DuctMark {
                    carrier: *id,
                    piece: line.as_cut(piece.from, piece.to)?.map(|p| on_page(projection, p)),
                    // The chip stands above the piece, clear of its hatch.
                    chip: on_page(projection, (mid.0, mid.1 + i128::from(d.width.0))),
                    percent: fill.percent(),
                    limit: fill.limit,
                    over: fill.over(),
                })
            })
            .collect()
    }

    /// What Route has to do on the panel page labelled `folio` (doc 12 §12.5, the HUD's next step): the wires of its
    /// cabinet Route lays that have no length yet, and those whose way no longer holds (EW-LAY-011's count, whatever the
    /// wire's length is: a length typed for a wire keeps the typed length and its way is still laid again); `None` for a
    /// page that shows no cabinet's plate.
    pub fn cabinet_due(&self, folio: &str) -> Option<(usize, usize)> {
        let space = Id::<LayoutSpace>::from_uuid(self.cabinet_of_folio(folio)?);
        let q = self.query();
        let wires = ew_derive::layout::cabinet_wires(&q, space);
        let routed = wires
            .iter()
            .filter(|(_, k)| *k == ew_derive::layout::CabinetWire::Routed);
        let (mut missing, mut stale) = (0, 0);
        for (r, _) in routed {
            if matches!(r.length, WireLength::Missing) {
                missing += 1;
            }
            if matches!(route_status(&q, &r.wire), RouteStatus::Stale { .. }) {
                stale += 1;
            }
        }
        Some((missing, stale))
    }

    /// Route on the panel page labelled `folio` (doc 12 §8.5, §12.5): the card of the cabinet's plan and the preview
    /// of the `layout.route` that stores it, which [`Session::commit`] applies in one step; `all` plans every wire of
    /// the cabinet again. `None` for a page that shows no cabinet's plate.
    ///
    /// # Errors
    ///
    /// The command's refusal.
    pub fn cabinet_route(
        &mut self,
        folio: &str,
        all: bool,
    ) -> Option<Result<(CabinetRoute, Preview), CmdError>> {
        let space = Id::<LayoutSpace>::from_uuid(self.cabinet_of_folio(folio)?);
        let command = LayoutRoute {
            space,
            wires: Vec::new(),
            all,
        };
        let preview = match self.preview(&command) {
            Ok(p) => p,
            Err(e) => return Some(Err(e)),
        };
        let command = match AnyCommand::of(&command) {
            Ok(c) => c,
            Err(e) => return Some(Err(e)),
        };
        let now = self.query();
        let after = self.query_over(preview.candidate());
        let page = match now.get::<PageOrder>(()).by_folio(folio).map(|e| e.page) {
            Some(PageRef::Drawn(p)) => Some(p),
            _ => None,
        };
        let view = page.and_then(|p| now.get::<crate::output::PageSurfaceView>(p).as_ref().clone());
        let card = card(&now, &after, space, command, all, view.as_ref());
        Some(Ok((card, preview)))
    }
}

/// A surface point on the page (`(0, 0)` without a projection).
fn on_page(projection: Option<&ew_scene::panel::Projection>, (u, v): (i128, i128)) -> (i64, i64) {
    projection.map_or((0, 0), |p| crate::output::panel::page_of_surface(p, (u, v)))
}

/// A way's points on the page, each duct stretch shifted across its duct by `lane(carrier)`; a direct way across, then
/// along; an end in a door at the plate's edge on the hinge side (`mark_ends`).
fn page_points(
    q: &Q,
    projection: Option<&ew_scene::panel::Projection>,
    way: &ew_derive::layout::Way,
    lane: impl Fn(Id<ew_schema::Carrier>) -> i128,
) -> Vec<(i64, i64)> {
    use ew_derive::layout::DuctLine;
    use ew_schema::WayStep;
    let at = |p: Pt2| (i128::from(p.x.0), i128::from(p.y.0));
    let [a, b] = ew_derive::layout::mark_ends(q, &way.ends, &way.steps).map(at);
    let mut pts: Vec<(i128, i128)> = vec![a];
    let mut any = false;
    for step in &way.steps {
        let WayStep::Duct(d) = step else { continue };
        let Some(line) = DuctLine::of(q, d.carrier) else {
            continue;
        };
        let stretch = line.stretch(i128::from(d.from.0), i128::from(d.to.0));
        let off = lane(d.carrier);
        // A horizontal neighbour moves a point up or down, a vertical one left or right.
        for (i, p) in stretch.iter().enumerate() {
            let near = [i.checked_sub(1).and_then(|j| stretch.get(j)), stretch.get(i + 1)];
            let (mut dx, mut dy) = (0, 0);
            for n in near.into_iter().flatten() {
                if n.1 == p.1 && n.0 != p.0 {
                    dy = off;
                }
                if n.0 == p.0 && n.1 != p.1 {
                    dx = off;
                }
            }
            pts.push((p.0 + dx, p.1 + dy));
        }
        any = true;
    }
    if !any {
        pts.push((b.0, a.1));
    }
    pts.push(b);
    let mut out: Vec<(i64, i64)> = pts.into_iter().map(|p| on_page(projection, p)).collect();
    out.dedup();
    out
}

/// Why a wire of a cabinet is made on site (doc 12 §8.1): its first end outside the cabinet
/// ([`ew_derive::layout::end_place`]), and where that end is ("its end -104B1:13 is in +FLD"; "… is outside the
/// cabinet" for an external point; "… is on the machine" for a device that stands there under the cabinet's own location
/// or under none).
fn site_end(q: &Q, space: Id<LayoutSpace>, r: &ew_derive::WireRecord) -> Option<Text> {
    use ew_derive::layout::{EndPlace, apart, end_place, location_text};
    let cabinet = q.table::<LayoutSpace>().get(space)?.location;
    r.wire.ends.iter().find_map(|e| match end_place(q, e, cabinet) {
        EndPlace::OnMachine(n) if n.is_none_or(|n| !apart(q, n, cabinet)) => {
            Some(ew_derive::text!("way-site-end-machine", cp_label(q, e.cp)))
        }
        EndPlace::Outside(Some(n)) | EndPlace::OnMachine(Some(n)) => Some(ew_derive::text!(
            "way-site-end-in",
            cp_label(q, e.cp),
            location_text(q, n)
        )),
        EndPlace::Outside(None) | EndPlace::OnMachine(None) => {
            Some(ew_derive::text!("way-site-end", cp_label(q, e.cp)))
        }
        EndPlace::Inside | EndPlace::Unknown => None,
    })
}

/// What Route's plan does for each wire of the cabinet of `space`, read from what the previewed `layout.route` stored
/// (`after`): the cabinet is planned once, by the command. A wire it plans gets the way it stored; one it leaves
/// without a way is laid alone once more, for the reason in words; the others it keeps, makes on site or cuts with
/// their cable.
fn planned_by(now: &Q, after: &Q, space: Id<LayoutSpace>, all: bool) -> Vec<PlannedWire> {
    use ew_derive::layout::{CabinetWire, Way, cabinet_wires};
    let stored = after.get::<WireRecordSet>(());
    let by_id: std::collections::BTreeMap<_, _> = stored.iter().map(|r| (r.wire.id, r)).collect();
    let mut without = std::collections::BTreeSet::new();
    let mut out: Vec<PlannedWire> = cabinet_wires(now, space)
        .into_iter()
        .map(|(r, kind)| {
            let planned = match kind {
                CabinetWire::Site => Planned::Site,
                CabinetWire::Core => Planned::Core,
                CabinetWire::Unfinished(why) => Planned::NoWay(why),
                CabinetWire::Routed
                    if !all && matches!(route_status(now, &r.wire), RouteStatus::Holds { .. }) =>
                {
                    Planned::Kept
                }
                CabinetWire::Routed => {
                    let laid = by_id
                        .get(&r.wire.id)
                        .filter(|a| matches!(route_status(after, &a.wire), RouteStatus::Holds { .. }))
                        .and_then(|a| stored_way(after, &a.wire));
                    match laid {
                        Some(w) => Planned::Way(Way {
                            ends: w.ends.clone(),
                            steps: w.way.clone(),
                            run: w.run,
                        }),
                        None => {
                            without.insert(r.wire.id);
                            Planned::Kept
                        }
                    }
                }
            };
            PlannedWire { wire: r, planned }
        })
        .collect();
    if !without.is_empty() {
        let why = plan_routes(now, space, &RouteScope::Wires(without.clone()));
        for w in out.iter_mut().filter(|w| without.contains(&w.wire.wire.id)) {
            if let Some(p) = why.wires.iter().find(|p| p.wire.wire.id == w.wire.wire.id) {
                w.planned = p.planned.clone();
            }
        }
    }
    out
}

/// The card of the plan of `space` on the snapshot `now`, its stored state `after`; its marks on the page of `view`, of
/// the surface that page shows alone.
fn card(
    now: &Q,
    after: &Q,
    space: Id<LayoutSpace>,
    command: AnyCommand,
    all: bool,
    view: Option<&crate::output::panel::SurfaceViewOf>,
) -> CabinetRoute {
    let (shown, projection) = (view.map(|v| v.surface), view.map(|v| &v.projection));
    let plan = planned_by(now, after, space, all);
    let surface = ew_derive::layout::plate_of_space(now, space);
    let records = after.get::<WireRecordSet>(());
    let after_length = |wire| records.iter().find(|r| r.wire.id == wire).map(|r| r.length);
    let mut out = CabinetRoute {
        space: space.as_uuid(),
        cabinet: cabinet_name(now, space),
        surface: surface.map_or(Uuid::nil(), |s| s.as_uuid()),
        command,
        all,
        holding: 0,
        ducts: Vec::new(),
        lengths: Vec::new(),
        typed: Vec::new(),
        site: Vec::new(),
        without: Vec::new(),
        ways: Vec::new(),
        gone: 0,
        gone_wires: Vec::new(),
        dropped_wires: Vec::new(),
    };
    let named = |r: &ew_derive::WireRecord| r.number.clone().unwrap_or_else(|| ends_text(now, r));
    // The typed wires whose old way the plan removes, finding them no new one.
    let dropped: std::collections::BTreeSet<Id<ew_schema::Connection>> = plan
        .iter()
        .filter(|w| {
            matches!(w.planned, Planned::NoWay(_))
                && matches!(w.wire.length, WireLength::Typed(_))
                && stored_way(now, &w.wire.wire).is_some()
                && stored_way(after, &w.wire.wire).is_none()
        })
        .map(|w| w.wire.wire.id)
        .collect();
    out.dropped_wires = plan
        .iter()
        .filter(|w| dropped.contains(&w.wire.wire.id))
        .map(|w| named(&w.wire))
        .collect();
    // The stored ways of wires no longer laid that the plan removes, and the wires they were laid for; one laid again
    // under another ID is not gone.
    let gone: std::collections::BTreeSet<Id<ew_schema::Connection>> = now
        .table::<ew_schema::CommittedRoute>()
        .iter()
        .filter(|(id, c)| {
            c.space == space
                && !dropped.contains(&c.wire)
                && !after.table::<ew_schema::CommittedRoute>().contains(*id)
                && !crate::output::preview::laid_again(now, after, c)
        })
        .map(|(_, c)| c.wire)
        .collect();
    out.gone = gone.len();
    out.gone_wires = now
        .get::<WireRecordSet>(())
        .iter()
        .filter(|r| gone.contains(&r.wire.id))
        .map(named)
        .collect();
    // The lanes: each duct's planned ways side by side across its width, in the plan's order.
    let mut lanes: std::collections::BTreeMap<
        Id<ew_schema::Carrier>,
        Vec<ew_ids::Id<ew_schema::Connection>>,
    > = std::collections::BTreeMap::new();
    for w in &plan {
        if let Planned::Way(way) = &w.planned {
            for step in &way.steps {
                if let ew_schema::WayStep::Duct(d) = step {
                    lanes.entry(d.carrier).or_default().push(w.wire.wire.id);
                }
            }
        }
    }
    let width = |c: Id<ew_schema::Carrier>| match now.table::<ew_schema::Carrier>().get(c).map(|c| &c.params)
    {
        Some(CarrierParams::Duct(d)) => i128::from(d.width.0),
        _ => 0,
    };
    let lane_of = |wire: ew_ids::Id<ew_schema::Connection>, c: Id<ew_schema::Carrier>| {
        let all = lanes.get(&c).map_or(&[][..], Vec::as_slice);
        let (k, n) = (all.iter().position(|w| *w == wire).unwrap_or(0), all.len());
        let n = i128::try_from(n).unwrap_or(1);
        let k = i128::try_from(k).unwrap_or(0);
        width(c) * (2 * k + 2 - (n + 1)) / (2 * (n + 1))
    };
    for w in &plan {
        let r = &w.wire;
        let row = CardWire {
            wire: r.wire.id.as_uuid(),
            number: r.number.clone().unwrap_or_default(),
            ends: ends_text(now, r),
            was: None,
            length: None,
            typed: None,
            reason: None,
            site_end: None,
        };
        match &w.planned {
            Planned::Way(way) => {
                // A way is drawn on the page of its ducts' plate (of its door, between two devices of one door).
                if ew_derive::layout::way_surface(now, &way.ends, &way.steps) == shown {
                    let page = page_points(now, projection, way, |c| lane_of(r.wire.id, c));
                    // The end in the door is drawn at the plate's edge on the hinge side.
                    let door_at = match (way.steps.first(), way.steps.last()) {
                        (Some(ew_schema::WayStep::Door(_)), _) => page.first().copied(),
                        (_, Some(ew_schema::WayStep::Door(_))) => page.last().copied(),
                        _ => None,
                    };
                    out.ways.push(CardWay {
                        wire: r.wire.id.as_uuid(),
                        points: way_points(now, &way.ends, &way.steps),
                        page,
                        door: way.door(),
                        door_at,
                    });
                }
                if let WireLength::Typed(n) = r.length {
                    out.typed.push(CardWire {
                        typed: Some(n),
                        length: Some(routed_length(now, way.run, way.door())),
                        ..row
                    });
                    continue;
                }
                let was = match route_status(now, &r.wire) {
                    RouteStatus::Holds { run, door } | RouteStatus::Stale { run, door, .. } => {
                        Some(routed_length(now, run, door))
                    }
                    RouteStatus::None => None,
                };
                let length = after_length(r.wire.id).and_then(WireLength::value);
                out.lengths.push(CardWire {
                    was: was.filter(|w| Some(*w) != length),
                    length,
                    ..row
                });
            }
            Planned::Kept => out.holding += 1,
            // A typed wire Route lays no way for has the length a person gave it: under Typed by hand, with the reason.
            Planned::NoWay(why) if matches!(r.length, WireLength::Typed(_)) => out.typed.push(CardWire {
                typed: r.length.value(),
                reason: Some((*why, ew_derive::text::no_way(now, *why, r))),
                ..row
            }),
            Planned::NoWay(why) => out.without.push(CardWire {
                reason: Some((*why, ew_derive::text::no_way(now, *why, r))),
                ..row
            }),
            Planned::Site => out.site.push(CardWire {
                site_end: site_end(now, space, r),
                ..row
            }),
            Planned::Core => {}
        }
    }
    // Every wire with a stored way that holds counts for the tick, also one the plan lays again with it.
    if all {
        out.holding = plan
            .iter()
            .filter(|w| matches!(route_status(now, &w.wire.wire), RouteStatus::Holds { .. }))
            .count();
    }
    if let Some(plate) = surface {
        for c in carriers_in_order(after, plate) {
            let (Some(fill), Some(carrier)) = (
                after.get::<DuctFill>(c).as_ref().clone(),
                after.table::<ew_schema::Carrier>().get(c).cloned(),
            ) else {
                continue;
            };
            let (CarrierParams::Duct(d), Some(label)) = (&carrier.params, carrier_label(after, c)) else {
                continue;
            };
            let chip = ew_derive::layout::DuctLine::of(after, c)
                .filter(|_| shown == Some(plate))
                .and_then(|l| {
                    let piece = fill.fullest.and_then(|i| fill.pieces.get(i))?;
                    l.at((piece.from + piece.to) / 2)
                        .map(|(_, p)| on_page(projection, p))
                });
            out.ducts.push(CardDuct {
                carrier: c.as_uuid(),
                label: ew_derive::text::carrier_label(label),
                size: format!(
                    "{}×{}",
                    crate::output::layout_edit::mm_text(now, i128::from(d.width.0)),
                    crate::output::layout_edit::mm_text(now, i128::from(d.height.0))
                ),
                percent: fill.percent(),
                limit: fill.limit,
                over: fill.over(),
                chip,
                wires: fill.wires.len(),
                fullest: fill
                    .fullest
                    .and_then(|i| fill.pieces.get(i))
                    .map_or(0, |p| p.wires),
                inner: crate::output::layout_edit::duct_inner_words(after, &fill, d),
                notes: crate::output::layout_edit::duct_fill_notes(&fill),
            });
        }
        out.ducts.sort_by_key(|d| !d.over);
    }
    out
}
