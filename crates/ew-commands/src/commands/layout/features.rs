// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The holes of a surface (doc 12 §3.7, doc 12 §10.6): a hole by hand (`layout.feature.add`,
//! `layout.feature.edit`) and the choice that moves a derived hole or leaves it out (`layout.hole_choice`). A hole's
//! kind and size are read by [`Hole::parse`], the one parser of the sheet's cells, the Add hole form and the
//! command line; its refusal is its words.

use ew_derive::Q;
use ew_ids::Id;
use ew_mltext::MlText;
use ew_schema::{Carrier, Hole, HoleChoice, HoleKind, Kind, MountingSurface, Placement, SurfaceFeature};
use ew_units::{Nm, Pt2};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::{SurfacePt2S, UuidS};
use crate::tx::TxBuilder;

/// The hole of `kind` (a [`HoleKind`] word) and `size` as typed; the refusal in words at `at`.
fn hole_of(name: &'static str, kind: &str, size: &str) -> Result<Hole, CmdError> {
    let Some(k) = HoleKind::of_word(kind.trim()) else {
        return Err(CmdError::invalid_params(
            name,
            "/kind",
            text!("refusal-layout-feature-kind", kind),
        ));
    };
    Hole::parse(k, size).map_err(|e| {
        CmdError::invalid_params(
            name,
            "/size",
            text!("refusal-layout-feature-size", ew_derive::text::hole_error(&e)),
        )
    })
}

/// Refuses a centre `at` off the sheet of `surface`.
pub(super) fn on_sheet(name: &'static str, surface: &MountingSurface, at: Pt2) -> Result<(), CmdError> {
    let (w, h) = ew_derive::layout::sheet_size(surface).unwrap_or((Nm::ZERO, Nm::ZERO));
    if at.x < Nm::ZERO || at.y < Nm::ZERO || at.x > w || at.y > h {
        let mm = |n: Nm| ew_l10n::TextArg::Measured(ew_derive::mm_tenth_short(i128::from(n.0)));
        return Err(CmdError::invalid_params(
            name,
            "/at",
            text!("refusal-layout-feature-off", mm(w), mm(h)),
        ));
    }
    Ok(())
}

/// A purpose as typed: an empty text is none.
fn purpose_of(text: Option<&str>) -> MlText {
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => MlText::neutral(t),
        None => MlText::default(),
    }
}

/// `layout.feature.add` (`AddFeature`, Add hole here…): a hole by hand on a surface, its centre `at` in the surface's
/// frame, its `kind` and `size` as [`Hole::parse`] reads them ("fixing", "M6"), what it is for. Rejected in words: a
/// surface that does not exist, a kind or a size that does not read, a centre off the sheet. Interactive. Outcome: the
/// feature.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddFeature {
    /// The surface.
    #[schemars(with = "UuidS")]
    pub surface: Id<MountingSurface>,
    /// The centre, in the surface's frame.
    #[schemars(with = "SurfacePt2S")]
    pub at: Pt2,
    /// The kind: `round`, `fixing`, `cutout`, `gland`, `rect`.
    pub kind: String,
    /// The size as typed: "4.5", "M6", "22 mm", "M20", "92 × 92 R 2".
    pub size: String,
    /// What it is for ("Earth stud").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

impl Command for AddFeature {
    const NAME: &'static str = "layout.feature.add";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let Some(surface) = tx.get::<MountingSurface>(self.surface) else {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/surface",
                text!("refusal-params-surface-gone"),
            ));
        };
        let hole = hole_of(Self::NAME, &self.kind, &self.size)?;
        on_sheet(Self::NAME, &surface, self.at)?;
        let id: Id<SurfaceFeature> = tx.mint();
        tx.insert(SurfaceFeature {
            id,
            v: 1,
            surface: self.surface,
            at: self.at,
            hole,
            purpose: purpose_of(self.purpose.as_deref()),
            cable: None,
            for_cable: false,
            extra: Default::default(),
        })?;
        Ok(Outcome::primary((Kind::SurfaceFeature, id.cast())))
    }
}

/// `layout.feature.edit` (`EditFeature`): moves a hole by hand (`at`), changes its size (`size`, read with `kind` or
/// its own kind), what it is for (`purpose`; empty: nothing) and whether it is a cable's gland (`for_cable`; `false`
/// keeps it as a hole). Rejected in words as `layout.feature.add` is, and for a feature that does not exist.
/// Interactive. Outcome: the feature.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditFeature {
    /// The feature.
    #[schemars(with = "UuidS")]
    pub feature: Id<SurfaceFeature>,
    /// Its new centre, in the surface's frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<SurfacePt2S>")]
    pub at: Option<Pt2>,
    /// Its kind; absent: its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Its size as typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// What it is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    /// Whether it is a cable's gland.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_cable: Option<bool>,
}

impl Command for EditFeature {
    const NAME: &'static str = "layout.feature.edit";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let Some(feature) = tx.get::<SurfaceFeature>(self.feature) else {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/feature",
                text!("refusal-layout-feature-gone"),
            ));
        };
        let hole = match (&self.kind, &self.size) {
            (None, None) => None,
            (kind, size) => {
                let own = feature.hole.kind().map(HoleKind::word).unwrap_or_default();
                let size = size.clone().unwrap_or_else(|| feature.hole.to_string());
                Some(hole_of(Self::NAME, kind.as_deref().unwrap_or(own), &size)?)
            }
        };
        if let Some(at) = self.at {
            let Some(surface) = tx.get::<MountingSurface>(feature.surface) else {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    "/feature",
                    text!("refusal-params-surface-gone"),
                ));
            };
            on_sheet(Self::NAME, &surface, at)?;
        }
        let edit = self.clone();
        tx.update::<SurfaceFeature>(self.feature, |f| {
            if let Some(at) = edit.at {
                f.at = at;
            }
            if let Some(h) = hole {
                f.hole = h;
            }
            if let Some(p) = &edit.purpose {
                f.purpose = purpose_of(Some(p));
            }
            if let Some(on) = edit.for_cable {
                f.for_cable = on;
            }
        })?;
        Ok(Outcome::primary((Kind::SurfaceFeature, self.feature.cast())))
    }
}

/// `layout.hole_choice` (`HoleChoiceEdit`, a hole's row in Properties): moves the hole at `index` of a placement's or a
/// carrier's pattern by `offset` (in the surface's frame) or leaves it out (`omit`); neither puts it back. A placement's
/// choice names the part's hole there, so that it stays on that hole when the part's holes change. `lost` drops a
/// placement's choices whose hole its part no longer has (EW-LAY-017's fix; `index` is then not read). Exactly one of
/// `placement` and `carrier`. Rejected in words: an owner that does not exist, an index its pattern has no hole at.
/// Interactive. Outcome: the owner.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HoleChoiceEdit {
    /// The placement whose part's hole it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub placement: Option<Id<Placement>>,
    /// The carrier whose fixing it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub carrier: Option<Id<Carrier>>,
    /// The hole's index in the pattern, from 0.
    pub index: u16,
    /// The hole moved by this offset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<SurfacePt2S>")]
    pub offset: Option<Pt2>,
    /// The hole left out.
    #[serde(default)]
    pub omit: bool,
    /// Drop the placement's choices whose hole its part no longer has.
    #[serde(default)]
    pub lost: bool,
}

impl Command for HoleChoiceEdit {
    const NAME: &'static str = "layout.hole_choice";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let q = Q::new(tx.base_model());
        let gone = || CmdError::invalid_params(Self::NAME, "/placement", text!("refusal-layout-hole-owner"));
        let (count, choices, named) = match (self.placement, self.carrier) {
            (Some(p), None) => {
                let placement = tx.get::<Placement>(p).ok_or_else(gone)?;
                if self.lost {
                    let named = ew_derive::layout::part_holes(&q, p);
                    let kept: Vec<HoleChoice> = placement
                        .hole_choices
                        .iter()
                        .filter(|c| c.hole.as_ref().is_none_or(|h| named.contains(h)))
                        .cloned()
                        .collect();
                    tx.update::<Placement>(p, |x| x.hole_choices = kept)?;
                    return Ok(Outcome::primary((Kind::Placement, p.cast())));
                }
                (
                    ew_derive::layout::placement_holes(&q, p).len(),
                    placement.hole_choices.clone(),
                    ew_derive::layout::part_holes(&q, p)
                        .get(usize::from(self.index))
                        .cloned(),
                )
            }
            (None, Some(c)) => {
                let carrier = tx.get::<Carrier>(c).ok_or_else(gone)?;
                (
                    ew_derive::layout::carrier_fixings(&q, c).len(),
                    carrier.hole_choices.clone(),
                    None,
                )
            }
            _ => return Err(gone()),
        };
        if usize::from(self.index) >= count {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/index",
                text!(
                    "refusal-layout-hole-index",
                    (u32::from(self.index) + 1).to_string(),
                    count.to_string()
                ),
            ));
        }
        // The hole's choice made before: the one naming it, else (a carrier's) the one at its index.
        let same = |c: &HoleChoice| match &named {
            Some(h) => c.hole.as_ref() == Some(h) || (c.hole.is_none() && c.index == self.index),
            None => c.index == self.index,
        };
        let mut choices: Vec<HoleChoice> = choices.into_iter().filter(|c| !same(c)).collect();
        if self.omit || self.offset.is_some() {
            choices.push(HoleChoice {
                index: self.index,
                hole: named.clone(),
                offset: self.offset.filter(|_| !self.omit),
                omit: self.omit,
                extra: Default::default(),
            });
            choices.sort_by_key(|c| c.index);
        }
        match (self.placement, self.carrier) {
            (Some(p), _) => {
                tx.update::<Placement>(p, |x| x.hole_choices = choices)?;
                Ok(Outcome::primary((Kind::Placement, p.cast())))
            }
            (_, Some(c)) => {
                tx.update::<Carrier>(c, |x| x.hole_choices = choices)?;
                Ok(Outcome::primary((Kind::Carrier, c.cast())))
            }
            _ => Err(gone()),
        }
    }
}

/// `layout.glands_place` (`PlaceGlands`, doc 12 §3.9): the glands of `cables` as holes of `surface` (a side, the top or
/// the bottom), a row to the right from `at` at the pitch of their nuts and the workshop's web between holes, each a
/// `SurfaceFeature` of its cable with the hole of its gland's thread, in one step. Rejected in words: a door or the
/// mounting plate, a cable that does not leave the cabinet or whose gland is placed, a cable whose gland is not known.
/// Interactive. Outcome: the first feature.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceGlands {
    /// The surface.
    #[schemars(with = "UuidS")]
    pub surface: Id<MountingSurface>,
    /// The first gland's centre, in the surface's frame.
    #[schemars(with = "SurfacePt2S")]
    pub at: Pt2,
    /// The cables, in the row's order.
    #[schemars(with = "Vec<UuidS>")]
    pub cables: Vec<Id<ew_schema::Device>>,
}

impl Command for PlaceGlands {
    const NAME: &'static str = "layout.glands_place";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let Some(surface) = tx.get::<MountingSurface>(self.surface) else {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/surface",
                text!("refusal-params-surface-gone"),
            ));
        };
        if matches!(
            surface.kind,
            ew_schema::SurfaceKind::Plate | ew_schema::SurfaceKind::Door
        ) {
            return tx.reject(text!("refusal-layout-gland-face"));
        }
        let q = Q::new(tx.base_model());
        let space = q
            .table::<ew_schema::Enclosure>()
            .get(surface.enclosure)
            .map(|e| e.space);
        let glands = space
            .map(|s| q.get::<ew_derive::layout::CableGlands>(s))
            .unwrap_or_default();
        let web = q
            .project()
            .settings
            .workshop
            .min_web
            .unwrap_or(ew_checks::rules::holes::DEFAULT_WEB);
        let mut sections = Vec::with_capacity(self.cables.len());
        for (i, cable) in self.cables.iter().enumerate() {
            let tag = ew_derive::short_tag(&q, *cable);
            if self.cables[..i].contains(cable) {
                return tx.reject(text!("refusal-layout-gland-twice", tag));
            }
            let Some(g) = glands.iter().find(|g| g.cable == *cable) else {
                return tx.reject(text!("refusal-layout-gland-stays", tag));
            };
            if g.placed.is_some() {
                return tx.reject(text!("refusal-layout-gland-placed", tag));
            }
            if g.part == Err(ew_derive::layout::NoGland::PreAssembled) {
                return tx.reject(text!("refusal-layout-gland-pre-assembled", tag));
            }
            let Some(section) = g
                .part
                .as_ref()
                .ok()
                .and_then(|p| ew_derive::layout::gland_section(&q, p))
            else {
                // What the gland's part lacks for it, else the cable's part (its outer diameter): Edit part… opens it.
                let copies = q.table::<ew_schema::LibCopy<ew_schema::Part>>();
                let of = |p: &ew_schema::PartRef| {
                    let c = copies.get(p.copy)?;
                    ew_derive::part_fields::PartLack::of(
                        p.copy,
                        &c.item,
                        ew_derive::part_fields::Feature::GlandChoice,
                    )
                };
                let lack = match &g.part {
                    Ok(p) => of(p),
                    Err(_) => (q.table::<ew_schema::Device>().get(*cable))
                        .and_then(|d| ew_derive::layout::cable_part_use(&q, d))
                        .and_then(|p| of(&p)),
                };
                return tx.reject_lacking(text!("refusal-layout-gland-unknown", tag), lack);
            };
            sections.push(section);
        }
        let mut first = None;
        let row = ew_derive::layout::gland_row(&sections, web);
        for ((cable, section), du) in self.cables.iter().zip(sections).zip(row) {
            let at = Pt2::new(Nm(self.at.x.0.saturating_add(du)), self.at.y);
            on_sheet(Self::NAME, &surface, at)?;
            let id: Id<SurfaceFeature> = tx.mint();
            tx.insert(SurfaceFeature {
                id,
                v: 1,
                surface: self.surface,
                at,
                hole: Hole::Gland(section.thread.clone()),
                purpose: MlText::default(),
                cable: Some(*cable),
                for_cable: true,
                extra: Default::default(),
            })?;
            first.get_or_insert((Kind::SurfaceFeature, id.cast()));
        }
        Ok(first.map(Outcome::primary).unwrap_or_default())
    }
}

/// Sets one of the workshop's hole settings (doc 12 §10.3, doc 12 §2.8) on `workshop`: a member of
/// `project.settings.set` as `workshop.<path>` (`member`), `value` its JSON form, `null` its default. `fixing` how a
/// fixing in the plate is made; `rail_fixing.<screw|pitch|from_end>` and `duct_fixing.<…>` one number of a rail's or a
/// duct's fixing, the others kept (a fixing back at its default is stored as none, so the project reads as before it
/// was set); `min_web` the web kept between holes; `datum` the corner holes are measured from. Refused in words at
/// `/value`: a value of no choice, a web or a pitch of nothing or less, a pitch longer than the project's longest
/// straight piece of a rail or a duct of that kind, a distance from the ends below nothing. The hole choices the moved
/// fixing holes no longer name go in the same step (`stale_hole_choices`).
pub(crate) fn hole_member(
    tx: &TxBuilder<'_>,
    workshop: &mut ew_schema::WorkshopSettings,
    member: &str,
    path: &str,
    value: &serde_json::Value,
) -> Result<(), CmdError> {
    use crate::commands::settings::{SetProjectSettings, member_value};
    let refused = |t: ew_l10n::Text| Err(CmdError::invalid_params(SetProjectSettings::NAME, "/value", t));
    let mm = |n: i128| ew_l10n::TextArg::Measured(ew_derive::mm_exact(n));
    let clear = value.is_null();
    match path {
        "fixing" if clear => workshop.fixing = Default::default(),
        "fixing" => workshop.fixing = member_value(member, value)?,
        "datum" if clear => workshop.datum = None,
        "datum" => workshop.datum = Some(member_value(member, value)?),
        "min_web" if clear => workshop.min_web = None,
        "min_web" => {
            let n: Nm = member_value(member, value)?;
            if n.0 <= 0 {
                return refused(text!("refusal-workshop-web", mm(i128::from(n.0))));
            }
            workshop.min_web = Some(n);
        }
        _ => {
            let (slot, default, kind) = match path.split_once('.').map(|(c, _)| c) {
                Some("rail_fixing") => (
                    &mut workshop.rail_fixing,
                    ew_derive::layout::rail_fixing_default(),
                    ew_schema::CarrierKind::Rail,
                ),
                Some("duct_fixing") => (
                    &mut workshop.duct_fixing,
                    ew_derive::layout::duct_fixing_default(),
                    ew_schema::CarrierKind::Duct,
                ),
                _ => return Err(CmdError::internal(format!("{member} is no hole setting"))),
            };
            let mut fixing = slot.clone().unwrap_or_else(|| default.clone());
            match (path.split_once('.').map_or("", |(_, m)| m), clear) {
                ("screw", true) => fixing.screw = default.screw.clone(),
                ("screw", false) => fixing.screw = member_value(member, value)?,
                ("pitch", true) => fixing.pitch = default.pitch,
                ("pitch", false) => {
                    const MIN_FIXING_PITCH_NM: i128 = 1_000_000;
                    let n: Nm = member_value(member, value)?;
                    let pitch = i128::from(n.0);
                    if pitch < MIN_FIXING_PITCH_NM {
                        return refused(text!("refusal-workshop-pitch", mm(pitch)));
                    }
                    // The longest straight piece of a carrier of this kind: a longer pitch leaves only the end holes.
                    let longest = tx
                        .iter::<Carrier>()
                        .iter()
                        .filter(|c| c.kind == kind)
                        .flat_map(|c| {
                            c.path.windows(2).map(|w| {
                                let dx = (i128::from(w[1].x.0) - i128::from(w[0].x.0)).abs();
                                let dy = (i128::from(w[1].y.0) - i128::from(w[0].y.0)).abs();
                                dx.max(dy)
                            })
                        })
                        .max();
                    if let Some(l) = longest.filter(|l| pitch > *l) {
                        return refused(if kind == ew_schema::CarrierKind::Rail {
                            text!("refusal-workshop-pitch-rail", mm(pitch), mm(l))
                        } else {
                            text!("refusal-workshop-pitch-duct", mm(pitch), mm(l))
                        });
                    }
                    fixing.pitch = n;
                }
                ("from_end", true) => fixing.from_end = default.from_end,
                ("from_end", false) => {
                    let n: Nm = member_value(member, value)?;
                    if n.0 < 0 {
                        return refused(text!("refusal-workshop-length-negative"));
                    }
                    fixing.from_end = n;
                }
                _ => return Err(CmdError::internal(format!("{member} is no hole setting"))),
            }
            *slot = (fixing != default).then_some(fixing);
        }
    }
    Ok(())
}
