// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Panel-layout pages (doc 12 §5.1 to §5.3): the surface view of a `panel_layout` page
//! drawn into the panel layers of [`ew_dl::Layer::PANEL`].
//!
//! The caller (`ew-api`, which holds `Q`) fills a [`PanelView`] from the derived layout queries, in the frame of the
//! mounting surface (`u` right, `v` up, nanometres): the surface's outlines, each carrier's outline from
//! `carrier_geometry`, each placement's footprint and outline from `placement_geometry` and each label's text from
//! `layout_label`. Nothing here re-derives geometry; it projects and draws.
//!
//! # Projection
//!
//! A surface point `(u, v)` lands on the page at `x = datum.x + u·num/den`, `y = datum.y − v·num/den` (paper `y`
//! points down, doc 12 §5.1), computed in i128 with one rounding to the nearest nanometre (half away from zero). A
//! page of scale 1:n whose frame maps the page to paper at `f` (`page_to_sheet.scale_ppb / 10⁹`, 1 without a map)
//! has `num/den = 1/(n·f)`, so that the stated scale holds on the printed sheet ([`Projection::on_sheet`]):
//! on the shipped QET frames (`f` = 0.986282578) a 750 mm edge at 1:10 is 76.043 mm on the page and 75.000 mm on
//! paper. The datum stays in page coordinates. A page drawn not to scale draws the surface at 1:1 on the
//! page.
//!
//! # Layers
//!
//! | Layer | Items, in order |
//! |---|---|
//! | [`Layer::Surface`](ew_dl::Layer::Surface) | the enclosure outline ([`Pen::P052`]), the plate outline ([`Pen::P026`]), the usable polygon thin dashed ([`Pen::P013`], 4:2) |
//! | [`Layer::Carriers`](ew_dl::Layer::Carriers) | per carrier by ID: its outline rectangles ([`Pen::P026`]); a rail's axis as a chain line ([`Pen::P013`], dash-dot) |
//! | [`Layer::Features`](ew_dl::Layer::Features) | per hole of the surface ([`FeatureDraw`]): a round hole as its circle at true size, a rectangle as its outline, each with a centre cross ([`Pen::P013`]); dashed under a footprint (thin, in the dashes of [`Pen::P026`], so that they show at 1:5); a cable's gland with its nut's room thin dashed; its cable's tag is a label of [`Layer::Labels`](ew_dl::Layer::Labels), under the room with a leader and crowded as the placements' labels are |
//! | [`Layer::Placements`](ew_dl::Layer::Placements) | per placement by ID: its `front_2d` outline (FR-LAY-011), else its footprint rectangle ([`Pen::P026`]; an unknown footprint 4:2 dashed); then each derived end bracket ([`BracketDraw`]) as a rectangle in the footprints' pen ([`Pen::P026`]), by its strip's placement, then its rectangle |
//! | [`Layer::Labels`](ew_dl::Layer::Labels) | first the ground of every text below (see "The ground"), then the page items' texts, then per carrier by ID a duct's "W×H" in mm, in the layout-label style, centred on its longest segment and turned to read bottom to top on a vertical one, then per placement by ID its label (see below) |
//!
//! Carrier outlines and duct labels carry the carrier's entity, placement and label items the placement's (an end
//! bracket the placement of the strip it is attributed to: a bracket is derived, not a record), so that
//! hit-testing on the page returns placements and carriers (FR-UI-007). The surface outlines and a rail's axis carry
//! none: the axis runs through the middle of every footprint on the rail, and its zero-area rectangle would win the
//! canvas's smallest-rectangle pick over the footprint a press lands on.
//!
//! # Labels (FR-LAY-062)
//!
//! A label is printed in the text style [`LAYOUT_LABEL_STYLE`]
//! (`xref.device`, 1.83 mm em printed), at its paper height at every scale: it is never scaled. Its ink
//! box is the shaped text's advance along the text by the face's cap height across it, plus the descent only when the
//! label has a descender glyph ([`has_descender`]), plus [`LABEL_PAD`] on every side (from `ew-text`'s
//! existing advance and vertical metrics, no new API). The fit test against the footprint's paper
//! rectangle takes the first of:
//!
//! 1. horizontal, centred on the footprint, when the box fits as it is;
//! 2. turned by 90° (reading bottom to top), centred, when the box fits turned;
//! 3. outside, above the footprint: the label's bottom [`LEADER_GAP`] above the footprint's top edge, centred on it,
//!    with a leader line from the label down to that edge; below the footprint instead when the label above would
//!    leave the surface's paper bounds.
//!
//! Balloons are 1.0 (doc 12 §5.2), so FR-LAY-062's last step is not built.
//!
//! With [`LabelShow::TagsOrNumbers`] (doc 12 §5.3) a label is its tag where step 1 or 2 places it, else the item
//! number's balloon. With [`PanelView::linked`] (the surface has a legend page, doc 12 §5.4) each footprint is the
//! target of its placement's [`Destination::Placement`], where its legend row's link lands. The labels link nowhere:
//! a click on a label selects and drags its device, and Follow reference goes from the device to its row.
//!
//! # The ground
//!
//! Every text of the page (a tag, a duct's size, an item number) is drawn after the lines and holes, on a ground of the
//! paper's colour ([`Brush::Paper`](ew_dl::Brush::Paper)) a little larger than the text: its **knockout box**, the ink
//! box as placed ([`place_label`]: the advance along the text by the cap height across it, plus the descent with a
//! descender glyph, plus [`LABEL_PAD`] on every side, turned with the text; a label with a balloon the box of both),
//! grown to [`KNOCKOUT_GAP`] beyond the ink, as far as a schematic page's wire stops short of a text, so that a rail's
//! axis, an outline or a hole under a text never runs through it. Nothing moves: a text stands where the
//! rules put it. The labels layer draws every ground before any of its texts (a page item's note beside a tag
//! included), and the layers drawn before it hold lines and holes, the frame's texts aside: a ground is cut to the
//! frame's drawing area, so no ground covers a text. A ground names no entity, so that a click and a band select by
//! the texts and lines as before. The page's writers paint the ground white, as the paper; a DXF, which has no paper,
//! has no ground (its texts stand over the lines). Decided on 2026-12-05 (FT-2501), in place of cutting the carriers
//! round the labels.

use std::sync::Arc;

use ew_dl::{Brush, DashPattern, Destination, EntityRef, Item, Link, Path, PathBuilder, Pen, Stroke};
use ew_ids::Id;
use ew_schema::{Align, Carrier, Enclosure, MountingSurface, PageItem, Placement, Scale};
use ew_text::{Shaped, TextStyle};
use ew_units::{Angle2, Nm, Pt2, Rect, arith};

use crate::knockout::KNOCKOUT_GAP;
use crate::page::{Builder, PageView, TextSpec};

/// The text style the label slot kind is bound to (doc 12 §5.2): `xref.device`.
pub const LAYOUT_LABEL_STYLE: &str = "xref.device";

/// The margin of a label's ink box on every side in the fit test: 0.1 mm.
pub const LABEL_PAD: Nm = Nm(100_000);

/// The gap between a label placed outside its footprint and the footprint's edge, bridged by the leader: 1.5 mm.
pub const LEADER_GAP: Nm = Nm(1_500_000);

/// The page projection of a surface view (see the module documentation).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Projection {
    /// Where the surface's origin lands on the page.
    pub datum: Pt2,
    /// The numerator of the scale (positive).
    pub num: i128,
    /// The denominator of the scale (positive).
    pub den: i128,
}

impl Projection {
    /// The projection of a view at `datum` on a page of `scale` whose frame maps the page to paper at 1: 1:n, or
    /// 1:1 for a page drawn not to scale (or a scale of 0, which the format does not forbid). The same as
    /// [`on_sheet`](Projection::on_sheet) with [`PPB_ONE`](crate::forms::PPB_ONE).
    pub fn of(datum: Pt2, scale: &Scale) -> Projection {
        Projection::on_sheet(datum, scale, crate::forms::PPB_ONE)
    }

    /// The projection of a view at `datum` on a page of `scale` whose frame maps the page to paper at
    /// `sheet_ppb / 10⁹` (the form's `page_to_sheet.scale_ppb`, [`SheetMap`](crate::forms::SheetMap)): a page of
    /// scale 1:n draws a surface length `l` at `l / n / f` on the page, `f = sheet_ppb / 10⁹`, so that it prints at
    /// exactly 1:n on paper (`num/den = 10⁹ / (n · sheet_ppb)`, reduced). A page drawn not to scale draws the surface
    /// at 1:1 on the page whatever the frame's map: it states no scale. A map of 0 counts as 1.
    pub fn on_sheet(datum: Pt2, scale: &Scale, sheet_ppb: u32) -> Projection {
        let one = i128::from(crate::forms::PPB_ONE);
        let (num, den) = match scale {
            Scale::OneTo(n) if *n > 0 => {
                let ppb = if sheet_ppb == 0 {
                    one
                } else {
                    i128::from(sheet_ppb)
                };
                (one, i128::from(*n) * ppb)
            }
            _ => (1, 1),
        };
        // Both terms are positive, so the divisor is at least 1 and fits them.
        let g = arith::gcd(num.unsigned_abs(), den.unsigned_abs()).max(1) as i128;
        Projection {
            datum,
            num: num / g,
            den: den / g,
        }
    }

    /// A length of the surface on the page, rounded once.
    pub fn length(&self, l: i128) -> i128 {
        arith::div_round_ties_away(l * self.num, self.den.max(1))
    }

    /// The page point of the surface point `(u, v)`; `None` outside the `Nm` range.
    pub fn point(&self, p: Pt2) -> Option<Pt2> {
        let x = i128::from(self.datum.x.0) + self.length(i128::from(p.x.0));
        let y = i128::from(self.datum.y.0) - self.length(i128::from(p.y.0));
        Some(Pt2::new(Nm(i64::try_from(x).ok()?), Nm(i64::try_from(y).ok()?)))
    }

    /// The page rectangle of a surface rectangle; `None` outside the `Nm` range.
    pub fn rect(&self, r: Rect) -> Option<Rect> {
        Some(Rect::from_points(self.point(r.min())?, self.point(r.max())?))
    }

    /// The page points of surface points; `None` when one falls outside the `Nm` range.
    pub fn points(&self, pts: &[Pt2]) -> Option<Vec<Pt2>> {
        pts.iter().map(|p| self.point(*p)).collect()
    }
}

/// The view of one mounting surface on a panel-layout page, in the surface's frame (see the module documentation).
/// Each layer reads its own part; the caller fills the parts the layer it builds reads.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PanelView {
    /// The surface view's page item.
    pub item: Id<PageItem>,
    /// The page projection.
    pub projection: Projection,
    /// The surface's outlines ([`Layer::Surface`](ew_dl::Layer::Surface)); `None` draws none.
    pub surface: Option<SurfaceOutline>,
    /// The bounds of the surface in its frame (its usable polygon's), which a label placed outside its footprint
    /// stays within when it can ([`Layer::Labels`](ew_dl::Layer::Labels)).
    pub bounds: Option<Rect>,
    /// The carriers on the surface ([`Layer::Carriers`](ew_dl::Layer::Carriers)).
    pub carriers: Vec<CarrierDraw>,
    /// The placements on the surface ([`Layer::Placements`](ew_dl::Layer::Placements)).
    pub placements: Vec<PlacementDraw>,
    /// The derived end brackets on the surface's rails ([`Layer::Placements`](ew_dl::Layer::Placements)).
    pub brackets: Vec<BracketDraw>,
    /// The placements' labels ([`Layer::Labels`](ew_dl::Layer::Labels)).
    pub labels: Vec<PanelLabel>,
    /// What each placement is labelled with.
    pub show: LabelShow,
    /// Whether the surface has a legend page (doc 12 §5.4): each footprint is then the target of
    /// [`Destination::Placement`](ew_dl::Destination::Placement), where its legend row links to; without one nothing is.
    pub linked: bool,
    /// On a door's page, the plate's footprints behind the door in the door's frame ([`Layer::Highlights`]
    /// (ew_dl::Layer::Highlights): on the screen only), so that a handle is put in front of its switch.
    pub behind: Vec<Rect>,
    /// The holes of the surface ([`Layer::Features`](ew_dl::Layer::Features)).
    pub features: Vec<FeatureDraw>,
}

/// One hole of a surface as its page draws it (doc 12 §5.2).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FeatureDraw {
    /// Its centre in the surface frame.
    pub at: Pt2,
    /// Its size across as made: a round hole's diameter twice, a rectangle's width and height.
    pub size: (Nm, Nm),
    /// A round hole (else a rectangle).
    pub round: bool,
    /// It lies under a footprint: drawn dashed, a hidden line.
    pub hidden: bool,
    /// The entity a click selects: a hole by hand's own record, a derived hole's owner; `None` for a derived hole
    /// under a footprint, where a click selects the footprint.
    pub entity: Option<ew_ids::Uuid>,
    /// A cable's gland: its cable's tag, written under it, and its nut's size across, drawn dashed around the hole.
    pub gland: Option<(String, Nm)>,
}

/// What a surface view labels each placement with (doc 12 §5.3, the view's `labels`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LabelShow {
    /// The tag.
    #[default]
    Tags,
    /// The item number (the legend position) in a balloon.
    ItemNumbers,
    /// The balloon with the tag beside it.
    Both,
    /// The tag where it fits inside the footprint (across or turned), else the item number in a balloon.
    TagsOrNumbers,
}

/// The outlines of the shown surface.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SurfaceOutline {
    /// The surface.
    pub surface: Id<MountingSurface>,
    /// The enclosure and its outer outline in the surface's frame, when its size is known (the plate's page).
    pub enclosure: Option<(Id<Enclosure>, Rect)>,
    /// The plate's outline in the surface's frame, when known.
    pub plate: Option<Rect>,
    /// The usable polygon (the plate's).
    pub usable: Vec<Pt2>,
    /// The sheet of a door, a wall, the top or the bottom, drawn as its outline.
    pub sheet: Option<Rect>,
    /// The inner line of a door's or a wall's edge margin, thin dashed.
    pub margin: Option<Rect>,
    /// A door's hinge: on its right edge (else its left), and the word beside its ticks ("Hinge").
    pub hinge: Option<(bool, String)>,
    /// The datum mark: the corner of the sheet (the plate's outline on its page) the holes are measured from, its
    /// two edges' directions into the sheet (`±1` along `u`, `±1` along `v`), and its text ("0").
    pub datum: Option<(Pt2, (i8, i8), String)>,
    /// The caption under the drawing ("Door, seen from outside").
    pub caption: Option<String>,
    /// The edge of a side's, the top's or the bottom's sheet that meets the door, named outside it ("Door's edge"): its
    /// words and which edge of the sheet on the page it is.
    pub door_edge: Option<(String, DoorEdge)>,
}

/// The edge of a face's sheet on its page that meets the door (doc 12 §2.8): the top's lower edge, the bottom's upper
/// one, a left side's right edge, a right side's left one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DoorEdge {
    /// The sheet's upper edge on the page.
    Upper,
    /// Its lower edge.
    Lower,
    /// Its left edge.
    Left,
    /// Its right edge.
    Right,
}

/// One carrier as `carrier_geometry` gives it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CarrierDraw {
    /// The carrier.
    pub carrier: Id<Carrier>,
    /// A rail's axis (its two path points), drawn as a chain line; `None` for a duct.
    pub axis: Option<(Pt2, Pt2)>,
    /// The outline rectangles (one per path segment).
    pub outline: Vec<Rect>,
    /// A duct's width and height, printed "W×H" in millimetres; `None` for a rail.
    pub duct: Option<(Nm, Nm)>,
    /// Its position in the surface's legend (`layout_legend`), its item number, printed in a balloon; `None` on a view
    /// that shows tags alone.
    pub item: Option<u32>,
}

/// One placement as `placement_geometry` gives it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlacementDraw {
    /// The placement.
    pub placement: Id<Placement>,
    /// The footprint.
    pub footprint: Rect,
    /// Whether the footprint is unknown (drawn dashed).
    pub unknown: bool,
    /// The `front_2d` outline placed in the surface's frame; empty draws the footprint (FR-LAY-011).
    pub outline: Vec<Vec<Pt2>>,
    /// The front is round (doc 12 §2.5): the footprint's inscribed circle is drawn instead of its rectangle.
    pub round: bool,
}

/// One derived end bracket (`group_accessories`): a rectangle of the bracket's width along the rail by
/// the largest footprint height across the rail of its run's strips, centred on the rail axis.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BracketDraw {
    /// The placement of the strip the bracket is attributed to (its entity).
    pub placement: Id<Placement>,
    /// The rectangle in the surface's frame.
    pub rect: Rect,
}

/// One placement's label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PanelLabel {
    /// The placement.
    pub placement: Id<Placement>,
    /// The text (`layout_label`).
    pub text: String,
    /// The placement's footprint in the surface's frame.
    pub footprint: Rect,
    /// The text shaped in the label style (the memoised `shaped_text`); `None`: the scene shapes it.
    pub shaped: Option<Arc<Shaped>>,
    /// The placement's position in the surface's legend (`layout_legend`), its item number.
    pub item: Option<u32>,
    /// Where a person moved the label to: its centre as an offset from the footprint's centre, in the surface's frame
    /// (the placement's `label_at`); `None`: placed by the rules.
    pub moved: Option<Pt2>,
    /// Its tag stands above or below the footprint, never inside it: a front in a door or a wall, whose centre mark it
    /// would cross.
    pub outside: bool,
}

/// How a label was placed (the fit steps), in the order they are tried.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LabelFit {
    /// Horizontal inside the footprint.
    Horizontal,
    /// Turned by 90° inside the footprint.
    Turned,
    /// Outside above the footprint, with a leader.
    Above,
    /// Outside below the footprint, with a leader.
    Below,
    /// Where a person moved it (the placement's `label_at`), with a leader when it stands off the footprint.
    Moved,
}

/// Whether a label has a glyph that reaches below the baseline: a lower-case `g`, `j`, `p`, `q`, `y` or one of
/// `, ; ( ) [ ] { } | _ / \ @ $`. Tags (capitals, digits, `-`, `=`, `+`, `:`, `.`) have none.
pub fn has_descender(text: &str) -> bool {
    text.chars().any(|c| "gjpqy,;()[]{}|_/\\@$".contains(c))
}

/// The fit step of a label whose ink box (padded) is `w × h` against a footprint of `fw × fh` on paper.
pub fn fit(w: Nm, h: Nm, fw: Nm, fh: Nm) -> Option<LabelFit> {
    if w <= fw && h <= fh {
        Some(LabelFit::Horizontal)
    } else if h <= fw && w <= fh {
        Some(LabelFit::Turned)
    } else {
        None
    }
}

/// A label as the fit places it on the page: what [`Layer::Labels`](ew_dl::Layer::Labels) draws, on its ground (see
/// the module documentation).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlacedLabel {
    /// The fit step taken.
    pub fit: LabelFit,
    /// The text's anchor on the page.
    pub at: Pt2,
    /// The text's angle (0 or 90°, reading bottom to top).
    pub angle: Angle2,
    /// The text's alignment at its anchor.
    pub align: Align,
    /// The leader of a label placed outside, from the label's end to the footprint's edge.
    pub leader: Option<(Pt2, Pt2)>,
    /// The knockout box: the ink box as placed, padded by [`LABEL_PAD`] on every side, on the page: its ground.
    pub knockout: Rect,
    /// The item number's balloon: its centre and radius on the page.
    pub balloon: Option<(Pt2, Nm)>,
}

/// A label placed on the page with its texts, entity, style and shaped texts (the builder's working form).
struct PlacedOnPage<'p> {
    /// The tag printed (empty with item numbers only).
    text: &'p str,
    /// The tag shaped.
    shaped: Arc<Shaped>,
    /// The item number in the balloon, with its shaped text.
    number: Option<(String, Shaped)>,
    /// Where it stands.
    placed: PlacedLabel,
    /// The placement.
    entity: EntityRef,
    /// The label style.
    style: TextStyle,
}

/// A carrier's text as the labels layer prints it (the builder's working form): a duct's item number and size, a
/// rail's item number.
struct CarrierText {
    /// A duct's "W×H" in mm; empty for a rail.
    text: String,
    /// The size's anchor on the page.
    at: Pt2,
    /// The size's angle: 90° on a vertical duct.
    angle: Angle2,
    /// The size shaped.
    shaped: Shaped,
    /// The item number's balloon: its centre and radius on the page, the number and its shaped text.
    number: Option<(Pt2, Nm, String, Shaped)>,
    /// The label style.
    style: TextStyle,
    /// The carrier.
    entity: EntityRef,
    /// Its ground: the padded ink box of all it prints.
    ground: Rect,
}

/// The panel's texts of the labels layer, placed: the carriers' texts and the labels, whose grounds are drawn before any
/// text of the layer ([`Builder::panel_grounds`]) and the texts after them ([`Builder::panel_labels`]).
pub(crate) struct PanelTexts<'p> {
    carriers: Vec<CarrierText>,
    labels: Vec<PlacedOnPage<'p>>,
}

/// The gap between two labels a crowded row stacks above or below each other: 0.5 mm.
pub const LABEL_STACK_GAP: Nm = Nm(500_000);

/// The space between an item number and the inside of its balloon, on every side: 0.3 mm.
pub const BALLOON_PAD: Nm = Nm(300_000);

/// The gap between a balloon and the tag beside it (labels of both): 0.5 mm.
const BALLOON_GAP: Nm = Nm(500_000);

/// How many levels a crowded label may stack away from its footprint on either side.
const STACK_LEVELS: i64 = 4;

/// Whether two rectangles share interior points.
fn overlap(a: Rect, b: Rect) -> bool {
    a.min().x < b.max().x && b.min().x < a.max().x && a.min().y < b.max().y && b.min().y < a.max().y
}

/// `l` moved by `(dx, dy)` on the page: its anchor, its box, its balloon and the near end of its leader (the far end
/// stays on the footprint).
fn moved_by(l: &PlacedLabel, (dx, dy): (i64, i64)) -> PlacedLabel {
    let to = |p: Pt2| Pt2::new(Nm(p.x.0.saturating_add(dx)), Nm(p.y.0.saturating_add(dy)));
    PlacedLabel {
        fit: l.fit,
        at: to(l.at),
        angle: l.angle,
        align: l.align.clone(),
        leader: l.leader.map(|(a, b)| (to(a), b)),
        knockout: Rect::from_points(to(l.knockout.min()), to(l.knockout.max())),
        balloon: l.balloon.map(|(c, r)| (to(c), r)),
    }
}

/// The least move `(dx, dy)` along or across that keeps the text box `bx`, which stands inside the rectangle `fp` (a
/// footprint, a duct), off the `holes` its ground would cut, still inside `fp`; none where it is clear, and where
/// nothing clears it: it then stays, over the hole.
fn clear_of_holes(bx: Rect, fp: Rect, holes: &[Rect]) -> (i64, i64) {
    let clear = |b: Rect| !holes.iter().any(|h| overlap(*h, b));
    let Some(u) = (holes.iter().copied())
        .filter(|h| overlap(*h, bx))
        .reduce(|a, b| a.union(b))
    else {
        return (0, 0);
    };
    let mut ways = [
        (0, u.min().y.0 - bx.max().y.0),
        (0, u.max().y.0 - bx.min().y.0),
        (u.min().x.0 - bx.max().x.0, 0),
        (u.max().x.0 - bx.min().x.0, 0),
    ];
    ways.sort_by_key(|(dx, dy)| dx.abs() + dy.abs());
    let moved = |(dx, dy): (i64, i64)| {
        let to = |p: Pt2| Pt2::new(Nm(p.x.0.saturating_add(dx)), Nm(p.y.0.saturating_add(dy)));
        Rect::from_points(to(bx.min()), to(bx.max()))
    };
    (ways.into_iter())
        .find(|by| fp.holds(moved(*by)) && clear(moved(*by)))
        .unwrap_or_default()
}

/// The holes of `panel` on the page, each with the room two labels keep, so that a hole beside a tag does not read as a
/// letter of it.
fn holes_on_page(panel: &PanelView) -> Vec<Rect> {
    let p = panel.projection;
    (panel.features.iter())
        .filter_map(|f| {
            let c = p.point(f.at)?;
            let half = |l: Nm| {
                let l = i64::try_from(p.length(i128::from(l.0))).ok()?;
                Some(Nm(l / 2 + LABEL_STACK_GAP.0))
            };
            let half = Pt2::new(half(f.size.0)?, half(f.size.1)?);
            Some(Rect::from_points(c - half, c.checked_add(half)?))
        })
        .collect()
}

/// The point of `r` nearest to `p`.
fn nearest(r: Rect, p: Pt2) -> Pt2 {
    Pt2::new(p.x.clamp(r.min().x, r.max().x), p.y.clamp(r.min().y, r.max().y))
}

/// The padded ink box of a one-line text of advance `adv` anchored at `at` with the vertical alignment `valign`
/// (−1 top, 0 middle, 1 bottom) and centred horizontally, turned by `angle` about `at`: the layout rules of the
/// scene's text placement (`forms::text::place`), the cap height above the baseline and `desc` below it.
fn ink_box(at: Pt2, valign: i8, angle: Angle2, adv: Nm, m: &ew_text::VerticalMetrics, desc: Nm) -> Rect {
    let baseline = match valign {
        -1 => at.y.0 + m.ascent.0,
        1 => at.y.0 - m.descent.0,
        _ => at.y.0 + m.cap_height.0.div_euclid(2),
    };
    let x0 = at.x.0 - adv.0.div_euclid(2);
    let a = Pt2::new(Nm(x0 - LABEL_PAD.0), Nm(baseline - m.cap_height.0 - LABEL_PAD.0));
    let b = Pt2::new(Nm(x0 + adv.0 + LABEL_PAD.0), Nm(baseline + desc.0 + LABEL_PAD.0));
    if angle == Angle2::ZERO {
        Rect::from_points(a, b)
    } else {
        Rect::from_points(ew_dl::num::rotate(a, angle, at), ew_dl::num::rotate(b, angle, at))
    }
}

/// Places the label `text`, shaped as `shaped` in `style`, for the footprint `fp` (on the page) within the surface's
/// page `bounds` (the fit steps, see the module documentation).
pub fn place_label(
    fonts: &ew_text::FontSet,
    style: &ew_text::TextStyle,
    text: &str,
    shaped: &Shaped,
    fp: Rect,
    bounds: Option<Rect>,
) -> PlacedLabel {
    place_label_in(fonts, style, text, shaped, fp, bounds, true)
}

/// [`place_label`], inside the footprint only where `inside` allows it (a front in a door stands its tag outside).
pub fn place_label_in(
    fonts: &ew_text::FontSet,
    style: &ew_text::TextStyle,
    text: &str,
    shaped: &Shaped,
    fp: Rect,
    bounds: Option<Rect>,
    inside: bool,
) -> PlacedLabel {
    let m = fonts.vertical_metrics(style);
    let desc = if has_descender(text) { m.descent } else { Nm::ZERO };
    let adv = shaped.advance();
    let w = Nm(adv.0 + 2 * LABEL_PAD.0);
    let h = Nm(m.cap_height.0 + desc.0 + 2 * LABEL_PAD.0);
    match fit(w, h, fp.width(), fp.height()).filter(|_| inside) {
        Some(f @ (LabelFit::Horizontal | LabelFit::Turned)) => {
            let at = centre(fp);
            let angle = if f == LabelFit::Turned {
                Angle2(90_000)
            } else {
                Angle2::ZERO
            };
            PlacedLabel {
                fit: f,
                at,
                angle,
                align: Align::Centre,
                leader: None,
                knockout: ink_box(at, 0, angle, adv, &m, desc),
                balloon: None,
            }
        }
        _ => tag_outside(fp, first_side(fp, h, bounds), adv, &m, desc),
    }
}

/// The side a label of padded height `h` outside the footprint `fp` takes first: above, or below when above would
/// leave the surface's page `bounds` at the top.
fn first_side(fp: Rect, h: Nm, bounds: Option<Rect>) -> LabelFit {
    let above_top = Nm(fp.min().y.0 - LEADER_GAP.0 - h.0);
    if bounds.is_some_and(|b| above_top < b.min().y) {
        LabelFit::Below
    } else {
        LabelFit::Above
    }
}

/// A tag of advance `adv` outside the footprint `fp` on `side`: its near edge [`LEADER_GAP`] off the footprint's,
/// centred on it, with a leader line to that edge.
fn tag_outside(fp: Rect, side: LabelFit, adv: Nm, m: &ew_text::VerticalMetrics, desc: Nm) -> PlacedLabel {
    let cx = centre(fp).x;
    let (fit, edge, end, align, valign) = if side == LabelFit::Below {
        let bottom = fp.max().y;
        (
            LabelFit::Below,
            bottom,
            Nm(bottom.0 + LEADER_GAP.0),
            Align::TopCentre,
            -1,
        )
    } else {
        let top = fp.min().y;
        (
            LabelFit::Above,
            top,
            Nm(top.0 - LEADER_GAP.0),
            Align::BottomCentre,
            1,
        )
    };
    let at = Pt2::new(cx, end);
    PlacedLabel {
        fit,
        at,
        angle: Angle2::ZERO,
        align,
        leader: Some((at, Pt2::new(cx, edge))),
        knockout: ink_box(at, valign, Angle2::ZERO, adv, m, desc),
        balloon: None,
    }
}

/// The padded size of a label on the page: of the tag, of advance `adv` and padded ink height `h` (`None` without a
/// tag), and of the balloon of diameter `d` (`None` without an item number). With both, the balloon stands left of
/// the tag, [`BALLOON_GAP`] apart.
fn unit_size(tag: Option<(Nm, Nm)>, d: Option<Nm>) -> (Nm, Nm) {
    let pad = 2 * LABEL_PAD.0;
    match (tag, d) {
        (Some((adv, h)), Some(d)) => (Nm(d.0 + BALLOON_GAP.0 + adv.0 + pad), Nm(h.0.max(d.0 + pad))),
        (Some((adv, h)), None) => (Nm(adv.0 + pad), h),
        (None, Some(d)) => (Nm(d.0 + pad), Nm(d.0 + pad)),
        (None, None) => (Nm::ZERO, Nm::ZERO),
    }
}

/// A balloon label (with the tag beside it, with `tag`) whose padded box is `bx`: the balloon at the box's left, the
/// tag after it left-aligned on the middle line; without the tag the balloon fills the box, its number centred.
fn balloon_label(fit: LabelFit, bx: Rect, d: Nm, tag: bool, leader: Option<(Pt2, Pt2)>) -> PlacedLabel {
    let r = Nm(d.0 / 2);
    let c = centre(bx);
    let (balloon, at, align) = if tag {
        let cx = Nm(bx.min().x.0 + LABEL_PAD.0 + r.0);
        let at = Pt2::new(Nm(bx.min().x.0 + LABEL_PAD.0 + d.0 + BALLOON_GAP.0), c.y);
        ((Pt2::new(cx, c.y), r), at, Align::MiddleLeft)
    } else {
        ((c, r), c, Align::Centre)
    };
    PlacedLabel {
        fit,
        at,
        angle: Angle2::ZERO,
        align,
        leader,
        knockout: bx,
        balloon: Some(balloon),
    }
}

/// The box of a label `w × h` outside the footprint `fp` on `side` (above or below), [`LEADER_GAP`] off its edge,
/// centred on it, with its leader from the box's near edge to the footprint's.
fn outside_box(fp: Rect, side: LabelFit, w: Nm, h: Nm) -> (Rect, (Pt2, Pt2)) {
    let cx = centre(fp).x;
    let x0 = Nm(cx.0 - w.0.div_euclid(2));
    if side == LabelFit::Below {
        let top = Nm(fp.max().y.0 + LEADER_GAP.0);
        let bx = Rect::from_points(Pt2::new(x0, top), Pt2::new(Nm(x0.0 + w.0), Nm(top.0 + h.0)));
        (bx, (Pt2::new(cx, top), Pt2::new(cx, fp.max().y)))
    } else {
        let bottom = Nm(fp.min().y.0 - LEADER_GAP.0);
        let bx = Rect::from_points(Pt2::new(x0, Nm(bottom.0 - h.0)), Pt2::new(Nm(x0.0 + w.0), bottom));
        (bx, (Pt2::new(cx, bottom), Pt2::new(cx, fp.min().y)))
    }
}

/// The longest of `rects` (the first of equal ones).
fn longest(rects: &[Rect]) -> Option<Rect> {
    let mut best: Option<(i64, Rect)> = None;
    for r in rects {
        let len = r.width().0.max(r.height().0);
        if best.is_none_or(|(l, _)| len > l) {
            best = Some((len, *r));
        }
    }
    best.map(|(_, r)| r)
}

/// Where the item number of the rail `r` stands on the page, a balloon of diameter `d`: in the middle of the longest
/// stretch of the rail that none of `on_it` (the devices and the holes on it) covers, the first of equal ones; before
/// the rail's start where no stretch holds it.
fn rail_number_at(r: Rect, d: Nm, on_it: &[Rect]) -> Pt2 {
    let vertical = r.height() > r.width();
    let along = |p: Pt2| if vertical { p.y.0 } else { p.x.0 };
    let mut covered: Vec<(i64, i64)> = (on_it.iter())
        .filter(|o| overlap(**o, r))
        .map(|o| (along(o.min()), along(o.max())))
        .collect();
    covered.sort_unstable();
    let (start, end) = (along(r.min()), along(r.max()));
    let mut best: Option<(i64, i64)> = None;
    let mut from = start;
    for (a, b) in covered.into_iter().chain([(end, end)]) {
        if a - from >= d.0 + 2 * LABEL_PAD.0 && best.is_none_or(|(l, _)| a - from > l) {
            best = Some((a - from, from + (a - from) / 2));
        }
        from = from.max(b);
    }
    let at = best.map_or(start - LEADER_GAP.0 - d.0 / 2, |(_, mid)| mid);
    let c = centre(r);
    if vertical {
        Pt2::new(c.x, Nm(at))
    } else {
        Pt2::new(Nm(at), c.y)
    }
}

/// The centre of a rectangle (halving toward −∞).
/// A part's front drawn in `r` (doc 12 §5.2): its rectangle, or for a round front the rectangle's inscribed circle; the
/// panel page's placements and the sheet's preview ([`part_front`]) draw it so.
fn front_path(r: Rect, round: bool) -> Path {
    if round {
        let half = Nm((r.max().x.0 - r.min().x.0).min(r.max().y.0 - r.min().y.0) / 2);
        Path::circle(centre(r), half)
    } else {
        Path::rect(r)
    }
}

/// The margin round a part's front in the sheet's preview: 5 mm.
pub const FRONT_MARGIN: Nm = Nm(5_000_000);

/// A part's front as the sheet's preview draws it (doc 07 §5, Front view and holes): its imported outline
/// (`front_2d`), else its rectangle or round front as the panel page draws a placement, in the footprints' pen; its
/// holes ([`ew_schema::PartHole`]) at their nominal sizes (a fixing's screw, a cut-out's class, a gland's thread),
/// thin. The list is on a sheet of the front's size and [`FRONT_MARGIN`] on every side, the part frame's `y` up
/// (the front's bottom-left corner at the margin's corner); `None` without a width and a height above zero, or
/// where a length leaves the sheet's range.
pub fn part_front(mech: &ew_schema::MechData) -> Option<(ew_dl::DisplayList, (Nm, Nm))> {
    let (w, h) = (mech.width?, mech.height?);
    if w <= Nm::ZERO || h <= Nm::ZERO {
        return None;
    }
    let m = FRONT_MARGIN.0;
    let sheet = (Nm(w.0.checked_add(2 * m)?), Nm(h.0.checked_add(2 * m)?));
    // The part frame (x right, y up) on the sheet (y down).
    let at = |p: Pt2| {
        Some(Pt2::new(
            Nm(p.x.0.checked_add(m)?),
            Nm(sheet.1.0.checked_sub(m)?.checked_sub(p.y.0)?),
        ))
    };
    let box_of = |c: Pt2, bw: Nm, bh: Nm| {
        let c = at(c)?;
        let (hx, hy) = (bw.0 / 2, bh.0 / 2);
        Some(Rect::from_points(
            Pt2::new(Nm(c.x.0.checked_sub(hx)?), Nm(c.y.0.checked_sub(hy)?)),
            Pt2::new(Nm(c.x.0.checked_add(hx)?), Nm(c.y.0.checked_add(hy)?)),
        ))
    };
    let mut list = ew_dl::DisplayList::new();
    let pen = Stroke::pen(Pen::P026);
    if mech.front_2d.is_empty() {
        let r = box_of(Pt2::new(Nm(w.0 / 2), Nm(h.0 / 2)), w, h)?;
        list.push(Item::path(front_path(r, mech.front_is_round()), Some(pen), None));
    } else {
        for line in mech.front_2d.iter().filter(|l| l.len() >= 2) {
            let pts: Option<Vec<Pt2>> = line.iter().map(|p| at(*p)).collect();
            list.push(Item::path(Path::polyline(&pts?), Some(pen.clone()), None));
        }
    }
    for hole in &mech.holes {
        let c = Pt2::new(hole.x, hole.y);
        let mm = |n: Option<u32>| n.map(|n| Nm::from_mm(i64::from(n)));
        let d = match &hole.hole {
            ew_schema::Hole::Round { d } => Some(*d),
            ew_schema::Hole::Fixing(s) => mm(s.mm()),
            ew_schema::Hole::Cutout(k) => mm(k.mm()),
            ew_schema::Hole::Gland(g) => mm(g.mm()),
            ew_schema::Hole::Rect { .. } | ew_schema::Hole::Unknown(_) => None,
        };
        let path = match (&hole.hole, d) {
            (ew_schema::Hole::Rect { w, h, .. }, _) => Some(Path::rect(box_of(c, *w, *h)?)),
            (_, Some(d)) => Some(Path::circle(at(c)?, Nm(d.0 / 2))),
            _ => None,
        };
        if let Some(path) = path {
            list.push(Item::path(path, Some(Stroke::pen(Pen::P013)), None));
        }
    }
    Some((list, sheet))
}

fn centre(r: Rect) -> Pt2 {
    let mid = |a: Nm, b: Nm| Nm(a.0 + (b.0 - a.0).div_euclid(2));
    Pt2::new(mid(r.min().x, r.max().x), mid(r.min().y, r.max().y))
}

/// A hinge tick's length on paper, outside the hinge edge.
pub const HINGE_TICK: Nm = Nm(1_500_000);
/// How many ticks mark a hinge edge.
const HINGE_TICKS: i64 = 9;
/// The datum mark's arrows' length on paper along the sheet's edges.
pub const DATUM_ARROW: Nm = Nm(5_000_000);
/// The gap between the drawing and its caption on paper.
pub const CAPTION_GAP: Nm = Nm(2_000_000);
/// The text style of a face's caption under its drawing ("Door, seen from outside"): the drawing's normal text, read at
/// the page's fit zoom.
pub const FACE_CAPTION_STYLE: &str = "text.normal";
/// The text style of the words at a face's edges and corner ("Hinge", "Door's edge", the datum's "0"): the drawing's
/// small data text, read at the page's fit zoom.
pub const FACE_WORD_STYLE: &str = "data.small";
/// The colour of the plate's footprints behind a door (the design's tertiary text colour, on the screen only).
const BEHIND: ew_dl::Color = ew_dl::Color::from_rgb8(0x95, 0x9d, 0xa8);

impl Builder<'_> {
    /// [`Layer::Surface`](ew_dl::Layer::Surface).
    pub(crate) fn panel_surface(&mut self, view: &PageView) {
        let Some(panel) = &view.panel else { return };
        let Some(s) = &panel.surface else { return };
        let p = &panel.projection;
        let entity = EntityRef(s.surface.as_uuid());
        if let Some(r) = s.enclosure.and_then(|(_, r)| p.rect(r)) {
            self.push(Item::path(Path::rect(r), Some(Stroke::pen(Pen::P052)), None));
        }
        if let Some(r) = s.sheet.and_then(|r| p.rect(r)) {
            self.push(Item::path(Path::rect(r), Some(Stroke::pen(Pen::P052)), None));
        }
        if let Some(r) = s.plate.and_then(|r| p.rect(r)) {
            self.push(Item::path(Path::rect(r), Some(Stroke::pen(Pen::P026)), None));
        }
        let dashed = || Some(Stroke::pen(Pen::P013).dashed(DashPattern::Dash42));
        if s.usable.len() >= 3
            && let Some(pts) = p.points(&s.usable)
        {
            self.push(Item::path(Path::polygon(&pts), dashed(), None));
        }
        if let Some(r) = s.margin.and_then(|r| p.rect(r)) {
            self.push(Item::path(Path::rect(r), dashed(), None));
        }
        if let (Some((right, word)), Some(r)) = (&s.hinge, s.sheet.and_then(|r| p.rect(r))) {
            // Ticks outside the hinge edge, evenly along it, and the word beside them, reading bottom to top.
            let (x, out) = if *right { (r.max().x, 1) } else { (r.min().x, -1) };
            let (top, bottom) = (r.min().y, r.max().y);
            let span = bottom.0 - top.0;
            let mut path = PathBuilder::default();
            for i in 1..=HINGE_TICKS {
                let y = Nm(top.0 + span * i / (HINGE_TICKS + 1));
                path = path
                    .move_to(Pt2::new(x, y))
                    .line_to(Pt2::new(Nm(x.0 + out * HINGE_TICK.0), y));
            }
            self.push(Item::path(path.build(), Some(Stroke::pen(Pen::P026)), None));
            self.text(&TextSpec {
                text: word,
                at: Pt2::new(Nm(x.0 + out * 2 * HINGE_TICK.0), Nm(top.0 + span / 2)),
                angle: Angle2(90_000),
                align: if *right {
                    &Align::TopCentre
                } else {
                    &Align::BottomCentre
                },
                style_key: FACE_WORD_STYLE,
                entity,
                link: None,
                items: &[],
            });
        }
        if let Some((corner, (du, dv), zero)) = &s.datum
            && let Some(c) = p.point(*corner)
        {
            // Two short arrows from the corner along its edges, and "0" outside the corner.
            let (dx, dy) = (i64::from(*du), -i64::from(*dv));
            let a = DATUM_ARROW.0;
            let head = a / 5;
            let mut path = PathBuilder::default();
            for (ex, ey) in [(dx, 0), (0, dy)] {
                let tip = Pt2::new(Nm(c.x.0 + ex * a), Nm(c.y.0 + ey * a));
                // The arrow's head: two strokes back from the tip.
                let (bx, by) = (tip.x.0 - ex * head, tip.y.0 - ey * head);
                let (nx, ny) = (ey.abs() * head / 2, ex.abs() * head / 2);
                path = path
                    .move_to(c)
                    .line_to(tip)
                    .move_to(Pt2::new(Nm(bx + nx), Nm(by + ny)))
                    .line_to(tip)
                    .line_to(Pt2::new(Nm(bx - nx), Nm(by - ny)));
            }
            self.push(Item::path(path.build(), Some(Stroke::pen(Pen::P013)), None));
            let align = match (dx > 0, dy > 0) {
                (true, true) => Align::BottomRight,
                (true, false) => Align::TopRight,
                (false, true) => Align::BottomLeft,
                (false, false) => Align::TopLeft,
            };
            let off = head;
            self.text(&TextSpec {
                text: zero,
                at: Pt2::new(Nm(c.x.0 - dx * off), Nm(c.y.0 - dy * off)),
                angle: Angle2::ZERO,
                align: &align,
                style_key: FACE_WORD_STYLE,
                entity,
                link: None,
                items: &[],
            });
        }
        let outer = s
            .enclosure
            .map(|(_, r)| r)
            .or(s.sheet)
            .or(s.plate)
            .and_then(|r| p.rect(r));
        if let (Some((words, edge)), Some(r)) = (&s.door_edge, s.sheet.and_then(|r| p.rect(r))) {
            // Outside its edge, at its middle; along a side's upright edge reading bottom to top, as the hinge's word.
            let half = CAPTION_GAP.0 / 2;
            let (at, angle, align) = match edge {
                DoorEdge::Upper => (
                    Pt2::new(centre(r).x, Nm(r.min().y.0 - half)),
                    Angle2::ZERO,
                    &Align::BottomCentre,
                ),
                DoorEdge::Lower => (
                    Pt2::new(centre(r).x, Nm(r.max().y.0 + half)),
                    Angle2::ZERO,
                    &Align::TopCentre,
                ),
                DoorEdge::Left => (
                    Pt2::new(Nm(r.min().x.0 - half), centre(r).y),
                    Angle2(90_000),
                    &Align::BottomCentre,
                ),
                DoorEdge::Right => (
                    Pt2::new(Nm(r.max().x.0 + half), centre(r).y),
                    Angle2(90_000),
                    &Align::TopCentre,
                ),
            };
            self.text(&TextSpec {
                text: words,
                at,
                angle,
                align,
                style_key: FACE_WORD_STYLE,
                entity,
                link: None,
                items: &[],
            });
        }
        if let (Some(caption), Some(r)) = (&s.caption, outer) {
            self.text(&TextSpec {
                text: caption,
                at: Pt2::new(centre(r).x, Nm(r.max().y.0 + CAPTION_GAP.0)),
                angle: Angle2::ZERO,
                align: &Align::TopCentre,
                style_key: FACE_CAPTION_STYLE,
                entity,
                link: None,
                items: &[],
            });
        }
        // The surface's outlines and words carry no entity (the module documentation): its entity above only
        // names it in a finding of an unknown text style.
        for item in &mut self.out.list.items {
            item.entity = None;
        }
    }

    /// [`Layer::Features`](ew_dl::Layer::Features): every hole of the surface at true size with its centre cross,
    /// dashed under a footprint; a cable's gland with its nut's room dashed (its cable's tag is a label, `placed_labels`).
    pub(crate) fn panel_features(&mut self, view: &PageView) {
        let Some(panel) = &view.panel else { return };
        let p = panel.projection;
        for f in &panel.features {
            let (Some(c), w, h) = (
                p.point(f.at),
                p.length(i128::from(f.size.0.0)),
                p.length(i128::from(f.size.1.0)),
            ) else {
                continue;
            };
            let (Ok(hw), Ok(hh)) = (i64::try_from(w / 2), i64::try_from(h / 2)) else {
                continue;
            };
            // A hidden hole thin, in the dashes of the 0.26 mm pen, which still read at 1:5.
            let stroke = if f.hidden {
                Stroke {
                    dash: Some(DashPattern::Dash42.scaled(Pen::P026.width())),
                    ..Stroke::pen(Pen::P013)
                }
            } else {
                Stroke::pen(Pen::P013)
            };
            let at =
                |dx: i64, dy: i64| Some(Pt2::new(Nm(c.x.0.checked_add(dx)?), Nm(c.y.0.checked_add(dy)?)));
            let (Some(a), Some(b), Some(l), Some(r), Some(t), Some(d)) = (
                at(-hw, -hh),
                at(hw, hh),
                at(-hw, 0),
                at(hw, 0),
                at(0, -hh),
                at(0, hh),
            ) else {
                continue;
            };
            let outline = if f.round {
                Path::circle(c, Nm(hw))
            } else {
                Path::rect(Rect::from_points(a, b))
            };
            let with = |item: Item| match f.entity {
                Some(e) => item.with_entity(EntityRef(e)),
                None => item,
            };
            self.push(with(Item::path(outline, Some(stroke.clone()), None)));
            for (from, to) in [(l, r), (t, d)] {
                self.push(with(Item::path(
                    Path::line(from, to),
                    Some(Stroke::pen(Pen::P013)),
                    None,
                )));
            }
            if let Some((_, nut)) = &f.gland {
                let room = i64::try_from(p.length(i128::from(nut.0)) / 2)
                    .unwrap_or(hw)
                    .max(hw);
                self.push(with(Item::path(
                    Path::circle(c, Nm(room)),
                    Some(Stroke::pen(Pen::P013).dashed(DashPattern::Dash42)),
                    None,
                )));
            }
        }
    }

    /// [`Layer::Highlights`](ew_dl::Layer::Highlights) of a panel page: the plate's rails, ducts and footprints behind
    /// a door, thin dashed in a faint grey (on the screen only).
    pub(crate) fn panel_highlights(&mut self, view: &PageView) {
        let Some(panel) = &view.panel else { return };
        let p = &panel.projection;
        for r in panel.behind.iter().filter_map(|r| p.rect(*r)) {
            let stroke = Stroke::pen(Pen::P013)
                .dashed(DashPattern::Dash42)
                .with_brush(ew_dl::Brush::Solid(BEHIND));
            self.push(Item::path(Path::rect(r), Some(stroke), None));
        }
    }

    /// The labels of `panel` as placed on the page, by placement ID, with their entity, style and shaped texts (labels
    /// with nothing to print and footprints outside the `Nm` range left out; see the module documentation); an unknown
    /// label style is reported.
    fn placed_labels<'p>(&mut self, panel: &'p PanelView) -> Vec<PlacedOnPage<'p>> {
        let p = panel.projection;
        let bounds = panel.bounds.and_then(|b| p.rect(b));
        let mut labels: Vec<&PanelLabel> = panel.labels.iter().collect();
        labels.sort_by_key(|l| l.placement);
        let (show_tag, show_number) = match panel.show {
            LabelShow::Tags => (true, false),
            LabelShow::ItemNumbers => (false, true),
            LabelShow::Both | LabelShow::TagsOrNumbers => (true, true),
        };
        let mut out: Vec<PlacedOnPage<'p>> = Vec::with_capacity(labels.len());
        // Per label: its footprint on the page and, for one placed outside it by the rules, its first place on
        // either side (above, below).
        let mut outside: Vec<(Rect, Option<[PlacedLabel; 2]>)> = Vec::with_capacity(labels.len());
        let holes = holes_on_page(panel);
        for l in labels {
            let mut text: &str = if show_tag { &l.text } else { "" };
            let mut item = l.item.filter(|_| show_number);
            if text.is_empty() && item.is_none() {
                continue;
            }
            let Some(fp) = p.rect(l.footprint) else { continue };
            let entity = EntityRef(l.placement.as_uuid());
            let style = self.style(LAYOUT_LABEL_STYLE, entity);
            let mut shaped = match &l.shaped {
                Some(s) if !text.is_empty() => Arc::clone(s),
                _ => Arc::new(self.fonts.shape(text, &style, None)),
            };
            // Tags or numbers: the tag where it fits inside the footprint (the fit test's first two steps), else the
            // item number in its balloon; a placement without an item number keeps its tag.
            if panel.show == LabelShow::TagsOrNumbers {
                let inside = !text.is_empty()
                    && matches!(
                        place_label_in(self.fonts, &style, text, &shaped, fp, bounds, !l.outside).fit,
                        LabelFit::Horizontal | LabelFit::Turned
                    );
                if inside || item.is_none() {
                    item = None;
                } else {
                    text = "";
                    shaped = Arc::new(self.fonts.shape(text, &style, None));
                }
            }
            let m = self.fonts.vertical_metrics(&style);
            let desc = if has_descender(text) { m.descent } else { Nm::ZERO };
            let tag =
                (!text.is_empty()).then(|| (shaped.advance(), Nm(m.cap_height.0 + desc.0 + 2 * LABEL_PAD.0)));
            let number = item.map(|n| {
                let t = n.to_string();
                let sh = self.fonts.shape(&t, &style, None);
                (t, sh)
            });
            let d = number
                .as_ref()
                .map(|(_, sh)| Nm(sh.advance().0.max(m.cap_height.0) + 2 * BALLOON_PAD.0));
            let (w, h) = unit_size(tag, d);
            let moved = l
                .moved
                .and_then(|off| centre(l.footprint).checked_add(off))
                .and_then(|c| p.point(c));
            let mut sides = None;
            let placed = if let Some(at) = moved {
                // Where a person put it: centred on its point, a leader to the footprint when it stands off it.
                let half = Pt2::new(Nm(w.0.div_euclid(2)), Nm(h.0.div_euclid(2)));
                let bx = Rect::from_points(
                    Pt2::new(at.x - half.x, at.y - half.y),
                    Pt2::new(at.x - half.x + w, at.y - half.y + h),
                );
                let leader = (!overlap(bx, fp)).then(|| (nearest(bx, centre(fp)), nearest(fp, centre(bx))));
                match d {
                    Some(d) => balloon_label(LabelFit::Moved, bx, d, tag.is_some(), leader),
                    None => PlacedLabel {
                        fit: LabelFit::Moved,
                        at,
                        angle: Angle2::ZERO,
                        align: Align::Centre,
                        leader,
                        knockout: ink_box(at, 0, Angle2::ZERO, shaped.advance(), &m, desc),
                        balloon: None,
                    },
                }
            } else if let Some(d) = d {
                if w <= fp.width() && h <= fp.height() {
                    let c = centre(fp);
                    let x0 = Nm(c.x.0 - w.0.div_euclid(2));
                    let y0 = Nm(c.y.0 - h.0.div_euclid(2));
                    let bx = Rect::from_points(Pt2::new(x0, y0), Pt2::new(x0 + w, y0 + h));
                    balloon_label(LabelFit::Horizontal, bx, d, tag.is_some(), None)
                } else {
                    let at = |side| {
                        let (bx, leader) = outside_box(fp, side, w, h);
                        balloon_label(side, bx, d, tag.is_some(), Some(leader))
                    };
                    let both = [at(LabelFit::Above), at(LabelFit::Below)];
                    let first = first_side(fp, h, bounds);
                    let placed = both[usize::from(first == LabelFit::Below)].clone();
                    sides = Some(both);
                    placed
                }
            } else {
                let placed = place_label_in(self.fonts, &style, text, &shaped, fp, bounds, !l.outside);
                if matches!(placed.fit, LabelFit::Above | LabelFit::Below) {
                    let adv = shaped.advance();
                    sides = Some([
                        tag_outside(fp, LabelFit::Above, adv, &m, desc),
                        tag_outside(fp, LabelFit::Below, adv, &m, desc),
                    ]);
                }
                placed
            };
            // The rules' place inside the footprint keeps off the holes; a place a person chose stays his.
            let placed = if moved.is_none() && sides.is_none() {
                moved_by(&placed, clear_of_holes(placed.knockout, fp, &holes))
            } else {
                placed
            };
            outside.push((fp, sides));
            out.push(PlacedOnPage {
                text,
                shaped,
                number,
                placed,
                entity,
                style,
            });
        }
        // A cable's gland: its cable's tag under its nut's room, with a leader, crowded with the placements' labels by
        // the same rule (a row of glands staggers its tags as a row of fittings does).
        let placements = out.len();
        for f in &panel.features {
            let Some((tag, nut)) = &f.gland else { continue };
            let (Some(c), Ok(room), Ok(hole)) = (
                p.point(f.at),
                i64::try_from(p.length(i128::from(nut.0)) / 2),
                i64::try_from(p.length(i128::from(f.size.0.0)) / 2),
            ) else {
                continue;
            };
            let room = room.max(hole);
            let fp = Rect::from_points(
                Pt2::new(Nm(c.x.0 - room), Nm(c.y.0 - room)),
                Pt2::new(Nm(c.x.0 + room), Nm(c.y.0 + room)),
            );
            let entity = EntityRef(f.entity.unwrap_or_default());
            let style = self.style(LAYOUT_LABEL_STYLE, entity);
            let shaped = Arc::new(self.fonts.shape(tag, &style, None));
            let m = self.fonts.vertical_metrics(&style);
            let desc = if has_descender(tag) { m.descent } else { Nm::ZERO };
            let below = tag_outside(fp, LabelFit::Below, shaped.advance(), &m, desc);
            let above = tag_outside(fp, LabelFit::Above, shaped.advance(), &m, desc);
            outside.push((fp, Some([above, below.clone()])));
            out.push(PlacedOnPage {
                text: tag,
                shaped,
                number: None,
                placed: below,
                entity,
                style,
            });
        }
        // Crowded labels move apart: each label placed outside its footprint, left to right, takes the first place
        // that overlaps no label placed before it: its first side, the other side, then the same one stack level
        // further out on either side, and so on; a place other than the first must stay on the surface. Labels
        // inside their footprints and moved ones stand first.
        let mut taken: Vec<Rect> = out
            .iter()
            .zip(&outside)
            .filter(|(_, (_, sides))| sides.is_none())
            .map(|(o, _)| o.placed.knockout)
            .collect();
        let mut order: Vec<usize> = (0..out.len()).filter(|i| outside[*i].1.is_some()).collect();
        order.sort_by_key(|i| (outside[*i].0.min().x, outside[*i].0.min().y, out[*i].entity.0));
        for i in order {
            let Some([above, below]) = outside[i].1.clone() else {
                continue;
            };
            let first = out[i].placed.clone();
            let other = if first.fit == LabelFit::Above {
                below
            } else {
                above
            };
            let step =
                i64::from(first.knockout.height().0 > 0) * (first.knockout.height().0 + LABEL_STACK_GAP.0);
            let mut chosen = None;
            'search: for k in 0..STACK_LEVELS {
                for (n, c) in [&first, &other].into_iter().enumerate() {
                    let dir = if c.fit == LabelFit::Above { -1 } else { 1 };
                    let cand = moved_by(c, (0, dir * k * step));
                    let base = k == 0 && n == 0;
                    if !base && bounds.is_some_and(|bd| !bd.holds(cand.knockout)) {
                        continue;
                    }
                    if taken.iter().all(|t| !overlap(*t, cand.knockout)) {
                        chosen = Some(cand);
                        break 'search;
                    }
                }
            }
            if let Some(c) = chosen {
                out[i].placed = c;
            }
            taken.push(out[i].placed.knockout);
        }
        // A placement's label is one a person moves; a gland's tag is not.
        for o in out.iter().take(placements) {
            self.out.panel_labels.insert(o.entity.0, o.placed.knockout);
        }
        out
    }

    /// [`Layer::Carriers`](ew_dl::Layer::Carriers).
    pub(crate) fn panel_carriers(&mut self, view: &PageView) {
        let Some(panel) = &view.panel else { return };
        let p = panel.projection;
        let mut carriers: Vec<&CarrierDraw> = panel.carriers.iter().collect();
        carriers.sort_by_key(|c| c.carrier);
        for c in carriers {
            let entity = EntityRef(c.carrier.as_uuid());
            for r in c.outline.iter().filter_map(|r| p.rect(*r)) {
                self.push(Item::path(Path::rect(r), Some(Stroke::pen(Pen::P026)), None).with_entity(entity));
            }
            if let Some((a, b)) = c.axis
                && let (Some(a), Some(b)) = (p.point(a), p.point(b))
            {
                self.push(Item::path(
                    Path::line(a, b),
                    Some(Stroke::pen(Pen::P013).dashed(DashPattern::DashDot)),
                    None,
                ));
            }
        }
    }

    /// The carriers' texts of `panel` as the labels layer prints them, by carrier ID, each with its ground: a duct's
    /// "W×H" in mm, after its item number, the two centred on its longest segment and turned to read bottom to top on a
    /// vertical one; a rail's item number ([`rail_number_at`]). A rail of a view of tags prints nothing.
    fn carrier_texts(&mut self, panel: &PanelView) -> Vec<CarrierText> {
        let p = panel.projection;
        let mut carriers: Vec<&CarrierDraw> = panel.carriers.iter().collect();
        carriers.sort_by_key(|c| c.carrier);
        let holes = holes_on_page(panel);
        // What stands on a rail: its devices and its holes.
        let on_rails: Vec<Rect> = (panel.labels.iter().filter_map(|l| p.rect(l.footprint)))
            .chain(holes.iter().copied())
            .collect();
        let mut out = Vec::new();
        for c in carriers {
            let outline: Vec<Rect> = c.outline.iter().filter_map(|r| p.rect(*r)).collect();
            let Some(r) = longest(&outline).filter(|_| c.duct.is_some() || c.item.is_some()) else {
                continue;
            };
            let vertical = r.height() > r.width();
            let entity = EntityRef(c.carrier.as_uuid());
            let text = c.duct.map_or_else(String::new, |(w, h)| {
                format!(
                    "{}\u{d7}{}",
                    ew_derive::mm_truncated(w),
                    ew_derive::mm_truncated(h)
                )
            });
            let style = self.style(LAYOUT_LABEL_STYLE, entity);
            let shaped = self.fonts.shape(&text, &style, None);
            let angle = if vertical { Angle2(90_000) } else { Angle2::ZERO };
            let m = self.fonts.vertical_metrics(&style);
            let desc = if has_descender(&text) { m.descent } else { Nm::ZERO };
            let number = c.item.map(|n| {
                let n = n.to_string();
                let sh = self.fonts.shape(&n, &style, None);
                let d = Nm(sh.advance().0.max(m.cap_height.0) + 2 * BALLOON_PAD.0);
                (d, n, sh)
            });
            let middle = centre(r);
            // A point `by` further along the reading direction than `from`: to the right, or up on a vertical duct.
            let on = |from: Pt2, by: i64| match vertical {
                true => Pt2::new(from.x, Nm(from.y.0 - by)),
                false => Pt2::new(Nm(from.x.0 + by), from.y),
            };
            let (at, balloon) = match (&number, c.duct) {
                (None, _) => (middle, None),
                (Some((d, ..)), None) => (middle, Some(rail_number_at(r, *d, &on_rails))),
                (Some((d, ..)), Some(_)) => {
                    let adv = shaped.advance().0;
                    let half = (d.0 + BALLOON_GAP.0 + adv) / 2;
                    let at = on(middle, half - adv / 2);
                    (at, Some(on(middle, d.0 / 2 - half)))
                }
            };
            let number = number.zip(balloon).map(|((d, n, sh), c)| (c, Nm(d.0 / 2), n, sh));
            let size = (!text.is_empty()).then(|| ink_box(at, 0, angle, shaped.advance(), &m, desc));
            let round = number.as_ref().map(|(c, r, ..)| {
                let r = Nm(r.0 + LABEL_PAD.0);
                Rect::from_points(Pt2::new(c.x - r, c.y - r), Pt2::new(c.x + r, c.y + r))
            });
            let Some(ground) = size.into_iter().chain(round).reduce(|a, b| a.union(b)) else {
                continue;
            };
            // A duct's text keeps off the duct's holes; a rail's number stands off them already.
            let (dx, dy) = match c.duct {
                Some(_) => clear_of_holes(ground, r, &holes),
                None => (0, 0),
            };
            let to = |p: Pt2| Pt2::new(Nm(p.x.0 + dx), Nm(p.y.0 + dy));
            let (at, number) = (to(at), number.map(|(c, r, n, sh)| (to(c), r, n, sh)));
            let ground = Rect::from_points(to(ground.min()), to(ground.max()));
            out.push(CarrierText {
                text,
                at,
                angle,
                shaped,
                number,
                style,
                entity,
                ground,
            });
        }
        out
    }

    /// An item number in its balloon of radius `r` around `c`, as the labels layer draws it.
    fn balloon(
        &mut self,
        (c, r): (Pt2, Nm),
        number: &str,
        shaped: &Shaped,
        style: &TextStyle,
        entity: EntityRef,
    ) {
        self.push(Item::path(Path::circle(c, r), Some(Stroke::pen(Pen::P018)), None).with_entity(entity));
        self.text_shaped(
            &TextSpec {
                text: number,
                at: c,
                angle: Angle2::ZERO,
                align: &Align::Centre,
                style_key: LAYOUT_LABEL_STYLE,
                entity,
                link: None,
                items: &[],
            },
            style,
            shaped,
        );
    }

    /// [`Layer::Placements`](ew_dl::Layer::Placements).
    pub(crate) fn panel_placements(&mut self, view: &PageView) {
        let Some(panel) = &view.panel else { return };
        let p = panel.projection;
        let mut placements: Vec<&PlacementDraw> = panel.placements.iter().collect();
        placements.sort_by_key(|d| d.placement);
        for d in placements {
            let entity = EntityRef(d.placement.as_uuid());
            // With a legend page, the device is where its row's link lands (doc 12 §5.4).
            let linked = |item: Item| {
                if panel.linked {
                    item.with_link(Link::Target(Destination::Placement(entity.0)))
                } else {
                    item
                }
            };
            let outline: Option<Vec<Vec<Pt2>>> = d.outline.iter().map(|l| p.points(l)).collect();
            match outline {
                Some(lines) if !lines.is_empty() => {
                    for line in lines.iter().filter(|l| l.len() >= 2) {
                        self.push(linked(
                            Item::path(Path::polyline(line), Some(Stroke::pen(Pen::P026)), None)
                                .with_entity(entity),
                        ));
                    }
                }
                _ => {
                    let Some(r) = p.rect(d.footprint) else { continue };
                    let stroke = if d.unknown {
                        Stroke::pen(Pen::P026).dashed(DashPattern::Dash42)
                    } else {
                        Stroke::pen(Pen::P026)
                    };
                    let path = front_path(r, d.round && !d.unknown);
                    self.push(linked(Item::path(path, Some(stroke), None).with_entity(entity)));
                }
            }
        }
        let mut brackets: Vec<&BracketDraw> = panel.brackets.iter().collect();
        brackets.sort_by_key(|b| {
            (
                b.placement,
                b.rect.min().x,
                b.rect.min().y,
                b.rect.max().x,
                b.rect.max().y,
            )
        });
        for b in brackets {
            let Some(r) = p.rect(b.rect) else { continue };
            self.push(
                Item::path(Path::rect(r), Some(Stroke::pen(Pen::P026)), None)
                    .with_entity(EntityRef(b.placement.as_uuid())),
            );
        }
    }

    /// The grounds of the panel's texts in [`Layer::Labels`](ew_dl::Layer::Labels), drawn before any text of the layer
    /// (see "The ground" in the module documentation), and the texts they are for, which
    /// [`panel_labels`](Self::panel_labels) draws; `None` on a page without a surface view.
    pub(crate) fn panel_grounds<'p>(&mut self, view: &'p PageView) -> Option<PanelTexts<'p>> {
        let panel = view.panel.as_ref()?;
        let carriers = self.carrier_texts(panel);
        let labels = self.placed_labels(panel);
        let grounds = carriers
            .iter()
            .map(|d| d.ground)
            .chain(labels.iter().map(|o| o.placed.knockout));
        // A line stops as far short of a text as a schematic page's wire does (`KNOCKOUT_GAP`). A ground stays inside
        // the frame's drawing area, so that it never covers the frame's texts. A ground names no entity: a click and a
        // band select by the texts and lines, as without it.
        let grow = Nm(KNOCKOUT_GAP.0 - LABEL_PAD.0);
        let area = crate::page::drawing_area(view);
        for r in grounds.collect::<Vec<_>>() {
            let lo = Pt2::new(
                (r.min().x - grow).max(area.min().x),
                (r.min().y - grow).max(area.min().y),
            );
            let hi = Pt2::new(
                (r.max().x + grow).min(area.max().x),
                (r.max().y + grow).min(area.max().y),
            );
            if lo.x < hi.x && lo.y < hi.y {
                self.push(Item::path(
                    Path::rect(Rect::from_points(lo, hi)),
                    None,
                    Some(Brush::Paper),
                ));
            }
        }
        Some(PanelTexts { carriers, labels })
    }

    /// The panel's texts of [`Layer::Labels`](ew_dl::Layer::Labels), over the grounds
    /// [`panel_grounds`](Self::panel_grounds) drew (see the module documentation).
    pub(crate) fn panel_labels(&mut self, texts: PanelTexts<'_>) {
        let PanelTexts { carriers, labels } = texts;
        for d in &carriers {
            if let Some((c, r, number, shaped)) = &d.number {
                self.balloon((*c, *r), number, shaped, &d.style, d.entity);
            }
            self.text_shaped(
                &TextSpec {
                    text: &d.text,
                    at: d.at,
                    angle: d.angle,
                    align: &Align::Centre,
                    style_key: LAYOUT_LABEL_STYLE,
                    entity: d.entity,
                    link: None,
                    items: &[],
                },
                &d.style,
                &d.shaped,
            );
        }
        for o in labels {
            let (l, entity) = (&o.placed, o.entity);
            if let Some((a, b)) = l.leader {
                self.push(
                    Item::path(Path::line(a, b), Some(Stroke::pen(Pen::P013)), None).with_entity(entity),
                );
            }
            if let (Some(balloon), Some((number, shaped))) = (l.balloon, &o.number) {
                self.balloon(balloon, number, shaped, &o.style, entity);
            }
            self.text_shaped(
                &TextSpec {
                    text: o.text,
                    at: l.at,
                    angle: l.angle,
                    align: &l.align,
                    style_key: LAYOUT_LABEL_STYLE,
                    entity,
                    link: None,
                    items: &[],
                },
                &o.style,
                &o.shaped,
            );
        }
    }
}

/// How the label of `text` shaped as `shaped` fits a footprint of `fw × fh` on paper in `fonts` and `style` (the
/// scene's fit test, for callers and tests): `None` when it goes outside with a leader.
pub fn label_fit(
    fonts: &ew_text::FontSet,
    style: &ew_text::TextStyle,
    text: &str,
    shaped: &Shaped,
    fw: Nm,
    fh: Nm,
) -> Option<LabelFit> {
    let fp = Rect::from_points(Pt2::ORIGIN, Pt2::new(fw, fh));
    match place_label(fonts, style, text, shaped, fp, None).fit {
        f @ (LabelFit::Horizontal | LabelFit::Turned) => Some(f),
        LabelFit::Above | LabelFit::Below | LabelFit::Moved => None,
    }
}

/// The length of a pin's stub outside a part's box in its picture.
const BOX_STUB: Nm = Nm(2_500_000);

/// A part's device box as the place's picture draws it (doc 07 §5.6, a part drawn as a box): the box's outline and a
/// stub at each pin on its edge, on a sheet with [`FRONT_MARGIN`] round it; `None` for a box without a size.
pub fn part_box(b: &ew_schema::PartBox) -> Option<(ew_dl::DisplayList, (Nm, Nm))> {
    use ew_schema::Dir4;
    let (w, h) = (b.width.0, b.height.0);
    if w <= 0 || h <= 0 {
        return None;
    }
    let m = FRONT_MARGIN.0;
    let sheet = (Nm(w.checked_add(2 * m)?), Nm(h.checked_add(2 * m)?));
    let p = |x: i64, y: i64| Some(Pt2::new(Nm(x.checked_add(m)?), Nm(y.checked_add(m)?)));
    let mut list = ew_dl::DisplayList::new();
    let pen = Stroke::pen(Pen::P026);
    let outline = Rect::from_points(p(0, 0)?, p(w, h)?);
    list.push(Item::path(Path::rect(outline), Some(pen.clone()), None));
    let s = BOX_STUB.0;
    for pin in &b.pins {
        let at = pin.at.0;
        let (a, z) = match pin.side {
            Dir4::Up => (p(at, 0)?, p(at, -s)?),
            Dir4::Down => (p(at, h)?, p(at, h + s)?),
            Dir4::Left => (p(0, at)?, p(-s, at)?),
            Dir4::Right => (p(w, at)?, p(w + s, at)?),
            Dir4::Unknown(_) => continue,
        };
        list.push(Item::path(Path::line(a, z), Some(pen.clone()), None));
    }
    Some((list, sheet))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_projection_rounds_once_half_away_from_zero() {
        let p = Projection::of(Pt2::new(Nm(25_000_000), Nm(167_000_000)), &Scale::OneTo(10));
        // The enclosure's corner (-50, -50) mm of the plate frame lands at (20, 172) mm.
        assert_eq!(
            p.point(Pt2::new(Nm(-50_000_000), Nm(-50_000_000))),
            Some(Pt2::new(Nm(20_000_000), Nm(172_000_000)))
        );
        assert_eq!(p.length(15), 2);
        assert_eq!(p.length(-15), -2);
        assert_eq!(p.length(14), 1);
        assert_eq!(p.length(-14), -1);
        assert_eq!(Projection::of(Pt2::ORIGIN, &Scale::NotToScale).den, 1);
        assert_eq!(Projection::of(Pt2::ORIGIN, &Scale::OneTo(0)).den, 1);
        assert_eq!((p.num, p.den), (1, 10), "reduced");
    }

    /// The stated scale holds on paper.
    #[test]
    fn the_projection_divides_by_the_frames_sheet_factor() {
        const PPB: u32 = 986_282_578;
        let datum = Pt2::new(Nm(25_000_000), Nm(167_000_000));
        let p = Projection::on_sheet(datum, &Scale::OneTo(10), PPB);
        // A 750 mm edge at 1:10 on a 0.986282578 frame: 750 / 10 / 0.986282578 = 76.04311… mm on the page …
        let page = p.length(750_000_000);
        assert_eq!(page, 76_043_116);
        // … and 75.000 mm printed (the sheet map multiplies by the factor), to the nanometre rounding.
        let printed = (page * i128::from(PPB) + 500_000_000) / 1_000_000_000;
        assert_eq!(printed, 75_000_000);
        // The datum stays in page coordinates; the enclosure's corner (-50, -50) mm lands 5 mm printed from it.
        assert_eq!(
            p.point(Pt2::new(Nm(-50_000_000), Nm(-50_000_000))),
            Some(Pt2::new(Nm(25_000_000 - 5_069_541), Nm(167_000_000 + 5_069_541)))
        );
        assert_eq!(p.point(Pt2::ORIGIN), Some(datum));
        // Not to scale claims nothing: 1:1 on the page whatever the map.
        let n = Projection::on_sheet(datum, &Scale::NotToScale, PPB);
        assert_eq!((n.num, n.den), (1, 1));
        // A frame without a map (and a map of 0) is `of`.
        assert_eq!(
            Projection::on_sheet(datum, &Scale::OneTo(10), crate::forms::PPB_ONE),
            Projection::of(datum, &Scale::OneTo(10))
        );
        assert_eq!(
            Projection::on_sheet(datum, &Scale::OneTo(10), 0),
            Projection::of(datum, &Scale::OneTo(10))
        );
        // Extremes stay exact in i128.
        let x = Projection::on_sheet(Pt2::ORIGIN, &Scale::OneTo(u32::MAX), u32::MAX);
        assert_eq!((x.num, x.den), (40_000_000, 737_869_762_604_784_681));
        assert_eq!(x.length(i128::from(i64::MAX)), 500_000_000);
    }

    #[test]
    fn the_fit_steps() {
        let mm = |v: f64| Nm((v * 1e6) as i64);
        assert_eq!(
            fit(mm(5.0), mm(1.5), mm(10.0), mm(7.0)),
            Some(LabelFit::Horizontal)
        );
        assert_eq!(fit(mm(6.0), mm(1.5), mm(1.8), mm(8.5)), Some(LabelFit::Turned));
        assert_eq!(fit(mm(6.0), mm(1.5), mm(0.6), mm(8.5)), None);
    }

    #[test]
    fn descenders_and_millimetres() {
        assert!(!has_descender("-101F1"));
        assert!(!has_descender("=P01+J-E-2416-X1031:1"));
        assert!(has_descender("Pump"));
        assert_eq!(ew_derive::mm_truncated(Nm(40_000_000)), "40");
        assert_eq!(ew_derive::mm_truncated(Nm(37_500_000)), "37.5");
        assert_eq!(ew_derive::mm_truncated(Nm(6_250_000)), "6.25");
    }
}
