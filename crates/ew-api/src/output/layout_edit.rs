// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties for layout records and a panel page's Surface view rows:
//! the rows the property sheet shows for a placement, a carrier, a mounting surface, an enclosure and a layout space,
//! the panel page's Surface, Label mode and Datum rows, and [`Session::layout_edit`], the door that compiles one row's
//! text into exactly one command (`layout.move`, `layout.lock`, `layout.carrier.edit`, `layout.surface.edit`,
//! `layout.enclosure.edit`, `layout.space.edit`, `page.surface_view.set`), as `Session::strip_edit` does for a
//! terminal's Group row. A row whose own command checks it writes through that command; `fields.set` (one
//! `fields.set_many` for the technical values of several devices) writes only a member that the row has already
//! read: a wire's length and ends, a gland, the technical values, the variant's parts and a connection point's
//! designation.
//!
//! Besides, the data the window's set-up dialogs offer: the layout parts of a kind (the project's copies,
//! then the libraries' parts with the `copies` that embed them) and the project's locations.
//!
//! Every row is `derived.<name>` of its kind; an editable one carries [`EditRoute::Command`] with its command's name.
//! Lengths are millimetres as the project prints them (its decimal separator), the unit as a suffix.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::layout::{
    FaceThing, Fit, Held, LabelMode, LayoutLabel, PlacementGeometry, Quarter, RailAxis, ThingKind,
    ThingRecord, brackets, carrier_labels, fits_rail, free_length, path_length, rail_items,
};
use ew_derive::text::{mm_sheet, mm_sheet_with_unit, mm_words};
use ew_derive::{DeviceTag, DrawnPageOrder, PageRef, Q};
use ew_ids::{Id, Uuid};
use ew_rds::Aspect;
use ew_scene::panel::{LabelShow, Projection};
use ew_schema::{
    Carrier, CarrierKind, CarrierParams, CarrierRef, Device, Enclosure, Hinge, Kind, LayoutSpace, LibCopy,
    LibDocument, MountingSurface, Page, PageType, Part, PartKind, Placement, Scale,
};
use ew_units::{Nm, Pose3, Pt2, Quat9};
use serde_json::{Value, json};

use super::fields::{Category, EditRoute, FieldReadOnly, FieldType};
use super::panel::PageSurfaceView;
use super::properties::{DerivedRow, PropRow, Provenance, RowAction, RowLabel, RowValue};
use super::scale_fit::{drawn_outline, layout_room, page_fitting_scale};
use super::strip_edit::{StripEdit, StripEditError};
use super::two_readings;
use crate::commands::{
    AttachChildren, CarrierParamsParam, CentreThings, ChildSpec, DefineMedium, EditCarrier, EditEnclosure,
    EditFeature, EditLayoutSpace, EditSurface, HintCp, HoleChoiceEdit, KindName, LabelModeParam, LabelsParam,
    LockPlacement, MovePlacement, PlaceMode, SetFields, SetManyFields, SetProfile, SetSurfaceView,
};
use crate::{AnyCommand, CmdError, DynCommand, Session};

mod rows;
mod things;
use rows::{
    CORNERS, LABELS, RAIL_TURNS, corner_named, labels_param, phrase_row, place_note, placement_surface,
    project_parts_of, quarter, scale_to_send, surfaces_in_order, text_row,
};
pub(crate) use rows::{
    centred_datum, duct_fill_notes, duct_inner_words, layout_rows, showing_page, surface_of,
    surface_view_rows,
};
pub use rows::{corner_choice_words, hinge_choice_words, realised_part_choice_words};
pub(crate) use things::{face_selection, things_header, things_section};

/// One row's edit: the text typed into row `row` (`derived.position`) of the record `target` of `kind`
/// (`placement`, `carrier`, `mounting_surface`, `enclosure`, `layout_space`, `page`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LayoutEdit {
    /// The record kind.
    pub kind: String,
    /// The record.
    pub target: Uuid,
    /// The selection's other records of the kind, for a row that sets them all at once (a wire's length); empty for
    /// the others.
    pub others: Vec<Uuid>,
    /// The row's path (`derived.position`).
    pub row: String,
    /// The text typed (a choice's text for a choice row, `true` or `false` for a yes-or-no row).
    pub text: String,
}

/// Why a layout row's text compiles to no command.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LayoutEditError {
    /// The text does not read: why, as a text of the session ("Type a length in millimetres, such as 158.5."), which
    /// the window renders in its language.
    Refused(crate::Text),
    /// The command the text compiles to cannot be kept: the refusal of the command, which the window words as it words
    /// every refused command.
    Command(CmdError),
}

impl std::fmt::Display for LayoutEditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LayoutEditError::Refused(t) => write!(f, "{}", t.english()),
            LayoutEditError::Command(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LayoutEditError {}

/// The layout kinds whose sheet is built here (their catalogue rows are not shown: the rows replace them).
pub(crate) const LAYOUT_KINDS: [Kind; 6] = [
    Kind::Placement,
    Kind::Carrier,
    Kind::MountingSurface,
    Kind::Enclosure,
    Kind::LayoutSpace,
    Kind::SurfaceFeature,
];

/// One part a set-up dialog or a drawing tool offers (part 4): a project copy, or a library's part with the
/// `copies` that embed it and its closure (the enclosure part's plate part too).
#[derive(Clone, PartialEq, Debug)]
pub struct LayoutPartOffer {
    /// The part copy's ID (the ID its copy has, or will have, in the project).
    pub part: Uuid,
    /// The part number.
    pub number: String,
    /// What a form and a script call the part: its number, a cable part's with its maker before it where the number has
    /// several makers ([`Session::cable_part_named`]).
    pub name: String,
    /// Its maker.
    pub maker: ew_schema::LibRef,
    /// The type designation, if it has one.
    pub type_designation: Option<String>,
    /// The description in the project's language ([`ew_derive::printed_text`]), else English, else its first language.
    pub description: String,
    /// A rail part's profile; a duct part's `W × H` in nm (`mech`), when known.
    pub profile: Option<ew_schema::MountKind>,
    /// A duct part's width and height, nm.
    pub size: Option<(i128, i128)>,
    /// The library documents to embed first; empty for a project copy.
    pub copies: Vec<Value>,
    /// The part's sections (a cable's cores, a bus part's bus section), read with the offer so that a form needs no
    /// second read of the libraries.
    pub sections: ew_schema::PartSections,
    /// The library the part comes from (the project's own ID for a part made in it).
    pub library: Uuid,
}

/// One face of a cabinet as Surface… offers it (doc 12 §3.8): `surfaces(enclosure)` in the session's words.
#[derive(Clone, Debug)]
pub struct SurfaceOffer {
    /// The cabinet's enclosure.
    pub enclosure: Uuid,
    /// The face as `layout.surface_page` names it: the record's ID, else `<enclosure>/<kind>` (`…/door:1` for the
    /// second door).
    pub value: String,
    /// The face in words: "Door" (`ew_derive::text::surface_word`), after its cabinet's tag where the project has
    /// several cabinets.
    pub words: crate::Text,
    /// Its size, "600 × 800 mm", in the project's numbers; `None` where the part gives none.
    pub size: Option<String>,
    /// A door's hinge in words ("Left").
    pub hinge: Option<crate::Text>,
    /// Whether it is the mounting plate.
    pub plate: bool,
    /// The record, once made.
    pub record: Option<Uuid>,
    /// The first page that shows it.
    pub page: Option<Uuid>,
}

/// What the closed-door check judged of one cabinet with a door ([`Session::door_judgements`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DoorJudgement {
    /// The cabinet's tag (`-UC1`).
    pub cabinet: String,
    /// Its doors' surfaces.
    pub doors: Vec<Uuid>,
    /// Whether its own section gives the room between the plate and the closed door: without it nothing is judged.
    pub room: bool,
    /// Whether the door closes over what stands behind it: judged whole, and nothing hit.
    pub closes: bool,
    /// The devices not judged for want of a depth, each with its tag, in placement order.
    pub unjudged: Vec<(Uuid, String)>,
    /// The part copy and the field the first of what is not judged lacks (Edit part… opens it there): without the
    /// room, the cabinet's part where it lacks the depth too.
    pub lack: Option<(Uuid, &'static str)>,
    /// The smallest room left between what stands behind the door and the closed door, in millimetres ("42"); `None`
    /// where nothing was judged.
    pub least_room: Option<String>,
}

/// The stored word of a surface kind (`door`), as `layout.surface.add` takes it.
fn kind_word(kind: &ew_schema::SurfaceKind) -> &'static str {
    use ew_schema::SurfaceKind as K;
    match kind {
        K::Plate => "plate",
        K::Door => "door",
        K::Left => "left",
        K::Right => "right",
        K::Top => "top",
        K::Bottom => "bottom",
        K::Unknown(_) => "",
    }
}

/// Millimetres as the project prints them: the shortest decimal, the project's separator.
pub(crate) fn mm_text(q: &Q, nm: i128) -> String {
    mm_words(nm, comma(q))
}

/// Whether the project prints a decimal comma ([`ew_derive::text::decimal_comma`] in its print language).
pub(super) fn comma(q: &Q) -> bool {
    ew_derive::text::decimal_comma(
        q.project().settings.formatting.decimal_separator.as_ref(),
        ew_derive::print_language(q).as_ref(),
    )
}

/// Why a typed text gives no number.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TypedRefusal {
    /// The text does not read as a number of the kind asked.
    Unread,
    /// It reads as more than a project holds (beyond ±[`ew_units::MAX_SAFE_INTEGER`] nm).
    TooLong,
    /// Its number reads two ways to who typed it, in the words that ask which is meant.
    TwoWays(crate::Text),
}

/// The units a number is typed with: each with its fraction digits and its size in millionths of the unit the number is
/// given in (nanometres for a length). The empty one, last, is what a bare number is in.
type Units = &'static [(&'static str, usize, i128)];
const MILLIMETRES: Units = &[
    ("mm", 6, 1_000_000),
    ("cm", 7, 10_000_000),
    ("m", 9, 1_000_000_000),
    ("", 6, 1_000_000),
];
const METRES: Units = &[
    ("mm", 6, 1_000_000),
    ("cm", 7, 10_000_000),
    ("m", 9, 1_000_000_000),
    ("", 9, 1_000_000_000),
];
const DEGREES: Units = &[("\u{b0}", 6, 1_000_000), ("", 6, 1_000_000)];

/// A length typed in millimetres (`158`, `158.5`, `158,5`, `158 mm`) or with its unit `cm` or `m` (`35 cm`, `2 m`), with
/// an optional sign: nm. `comma` is the decimal mark of who typed it: a number that reads two ways to them (`1,000` with
/// a decimal point) is refused (doc 16 §6.3). `None` for a text that is not judged here, one the program wrote or whose
/// field asked already.
pub fn read_mm(text: &str, comma: Option<bool>) -> Result<i128, TypedRefusal> {
    read_typed(text, comma, MILLIMETRES)
}

/// [`read_mm`] of a length whose field is given in metres: a bare number is metres.
pub fn read_metres(text: &str, comma: Option<bool>) -> Result<i128, TypedRefusal> {
    read_typed(text, comma, METRES)
}

/// An angle typed in degrees, `\u{b0}` after the number or not: millionths of a degree, read and refused as [`read_mm`]
/// reads and refuses a length.
pub fn read_degrees(text: &str, comma: Option<bool>) -> Result<i128, TypedRefusal> {
    read_typed(text, comma, DEGREES)
}

/// The program's one reader of a typed number with its unit: at most the digits of a millionth (six fraction digits in
/// millimetres, seven in centimetres, nine in metres) and at most [`ew_units::MAX_SAFE_INTEGER`] millionths either way,
/// so that a length stays an exact JSON integer well inside the `Nm` range.
fn read_typed(text: &str, comma: Option<bool>, units: Units) -> Result<i128, TypedRefusal> {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    let (t, places, unit) = (units.iter())
        .find(|(word, ..)| lower.ends_with(word))
        .map(|&(word, places, unit)| (&t[..t.len() - word.len()], places, unit))
        .ok_or(TypedRefusal::Unread)?;
    let t = t.trim();
    let (neg, t) = match t.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, t),
    };
    let (int, frac) = t.split_once(['.', ',']).unwrap_or((t, ""));
    if int.is_empty() && frac.is_empty()
        || frac.len() > places
        || !int.bytes().all(|b| b.is_ascii_digit())
        || !frac.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(TypedRefusal::Unread);
    }
    // Digits alone from here: what does not fit is too long.
    let whole: i128 = if int.is_empty() {
        0
    } else {
        int.parse().map_err(|_| TypedRefusal::TooLong)?
    };
    let frac: i128 = format!("{frac:0<places$}")
        .parse()
        .map_err(|_| TypedRefusal::TooLong)?;
    let v = whole
        .checked_mul(unit)
        .and_then(|w| w.checked_add(frac))
        .ok_or(TypedRefusal::TooLong)?;
    let v = if neg { -v } else { v };
    if Nm::within_file(v).is_none() {
        return Err(TypedRefusal::TooLong);
    }
    match comma.and_then(|c| two_readings(text, c)) {
        Some(why) => Err(TypedRefusal::TwoWays(why)),
        None => Ok(v),
    }
}

/// Two or three lengths typed in millimetres, separated by `;`, or by `,` when the project writes a decimal point
/// (`40, 740`; with a decimal comma `40; 740`).
fn read_mm_list(q: &Q, text: &str, n: usize) -> Result<Vec<i128>, TypedRefusal> {
    let t = text.trim();
    let t = t.strip_suffix("mm").unwrap_or(t);
    let parts: Vec<&str> = if comma(q) || t.contains(';') {
        t.split(';').collect()
    } else {
        t.split(',').collect()
    };
    if parts.len() != n {
        return Err(TypedRefusal::Unread);
    }
    parts.iter().map(|p| read_mm(p, Some(comma(q)))).collect()
}

/// The separator of a list of lengths as the project reads it back ([`read_mm_list`]).
fn list_sep(q: &Q) -> &'static str {
    if comma(q) { "; " } else { ", " }
}

/// A yes-or-no row's text: `true`, `yes`, `on`, `1` or `false`, `no`, `off`, `0` (any case).
fn parse_bool(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Some(true),
        "false" | "no" | "off" | "0" => Some(false),
        _ => None,
    }
}

/// The derived label of a carrier on its surface ("Rail 1"), empty without one.
fn carrier_label(q: &Q, c: &Carrier) -> String {
    carrier_labels(q, c.surface)
        .into_iter()
        .find(|(id, _)| *id == c.id)
        .map(|(_, l)| ew_derive::text::carrier_label(l).english())
        .unwrap_or_default()
}

/// A device's tag as a sentence names it (`-102F1`), empty without one.
pub(super) fn tag(q: &Q, d: Id<Device>) -> String {
    q.try_get::<DeviceTag>(d)
        .ok()
        .and_then(|t| t.as_ref().as_ref().map(ew_derive::Tag::short))
        .unwrap_or_default()
}

/// A surface in words, as the Surface row lists it and the Properties header names it: its face after its cabinet's
/// tag ("-UC1 mounting plate", "-UC1 door"; `ew_derive::text::surface_of`), in English ([`surface_words`]).
pub(crate) fn surface_name(q: &Q, s: &MountingSurface) -> String {
    surface_words(q)
        .into_iter()
        .find(|(id, _)| *id == s.id)
        .map_or_else(String::new, |(_, w)| w.english())
}

/// The words of every mounting surface of the project, in table order: its face after its cabinet's tag
/// (`ew_derive::text::surface_of`). The cabinet's tag is its short one; where two cabinets read alike, each reads its
/// full designation ("=P01+J-E-2416-UC1 door"); where those collide too, each of the alike cabinets gains its ordinal
/// " (1)", " (2)", in page order (by the first panel page that shows one of its surfaces, in drawn page order; the
/// cabinets no page shows follow; then by ID). Two surfaces that still read alike (two plates of one cabinet, a
/// hostile file) each gain their ordinal the same way, by the first page that shows the surface. O(S log S) for S
/// surfaces.
pub(crate) fn surface_words(q: &Q) -> Vec<(Id<MountingSurface>, crate::Text)> {
    let enclosures: Vec<(Id<Enclosure>, String, String)> = q
        .table::<Enclosure>()
        .iter()
        .map(|(id, e)| {
            let (short, full) = q
                .try_get::<DeviceTag>(e.device)
                .ok()
                .and_then(|t| t.as_ref().as_ref().map(|t| (t.short(), t.full.clone())))
                .unwrap_or_default();
            (id, short, full)
        })
        .collect();
    let mut shorts: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, short, _) in &enclosures {
        *shorts.entry(short.as_str()).or_default() += 1;
    }
    let mut tags: Vec<(Id<Enclosure>, String)> = enclosures
        .iter()
        .map(|(id, short, full)| {
            let alike = shorts.get(short.as_str()).copied().unwrap_or(0) > 1;
            (*id, if alike { full.clone() } else { short.clone() })
        })
        .collect();
    // The first page, in drawn page order, that shows each surface.
    let first_page = || {
        let order = q.get::<DrawnPageOrder>(());
        let mut first: BTreeMap<Id<MountingSurface>, usize> = BTreeMap::new();
        for (page, pg) in q.pages().iter() {
            if pg.kind != PageType::PanelLayout {
                continue;
            }
            if let Some(v) = q.get::<PageSurfaceView>(page).as_ref() {
                let at = order.position(PageRef::Drawn(page)).unwrap_or(usize::MAX);
                first
                    .entry(v.surface)
                    .and_modify(|e| *e = (*e).min(at))
                    .or_insert(at);
            }
        }
        first
    };
    let surfaces = q.table::<MountingSurface>();
    if has_alike(&tags) {
        let first = first_page();
        let mut of_cabinet: BTreeMap<Id<Enclosure>, usize> = BTreeMap::new();
        for (id, at) in &first {
            if let Some(s) = surfaces.get(*id) {
                of_cabinet
                    .entry(s.enclosure)
                    .and_modify(|e| *e = (*e).min(*at))
                    .or_insert(*at);
            }
        }
        number_alike(&mut tags, |id| of_cabinet.get(&id).copied());
    }
    let words: Vec<(Id<MountingSurface>, crate::Text)> = surfaces
        .iter()
        .filter_map(|(id, s)| {
            let tag = tags
                .iter()
                .find(|(e, _)| *e == s.enclosure)
                .map(|(_, t)| t.clone())?;
            let face = ew_derive::layout::face_of(q, id)?;
            Some((
                id,
                ew_derive::text::surface_of(tag, &face.kind, face.door, face.doors),
            ))
        })
        .collect();
    let mut english: Vec<(Id<MountingSurface>, String)> =
        words.iter().map(|(id, w)| (*id, w.english())).collect();
    if !has_alike(&english) {
        return words;
    }
    let first = first_page();
    let plain = english.clone();
    number_alike(&mut english, |id| first.get(&id).copied());
    words
        .into_iter()
        .zip(plain.iter().zip(&english))
        .map(|((id, w), ((_, before), (_, after)))| {
            let ordinal = after.strip_prefix(before.as_str()).filter(|o| !o.is_empty());
            match ordinal.and_then(|o| o.trim().strip_prefix('(')?.strip_suffix(')')) {
                Some(n) => (id, text!("surface-alike", w, n.to_owned())),
                None => (id, w),
            }
        })
        .collect()
}

/// Whether two of `words` read the same.
fn has_alike<K>(words: &[(K, String)]) -> bool {
    let mut seen = BTreeSet::new();
    !words.iter().all(|(_, w)| seen.insert(w.as_str()))
}

/// Tells alike words apart: each entry whose words another entry shares gains " (n)", n from 1 in page
/// order, `page(id)` being the position of the first page that shows it; those no page shows follow, then by ID.
/// O(S log S).
fn number_alike<K: Copy + Ord>(words: &mut [(K, String)], page: impl Fn(K) -> Option<usize>) {
    let mut alike: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, (_, w)) in words.iter().enumerate() {
        alike.entry(w.clone()).or_default().push(i);
    }
    for at in alike.values_mut().filter(|at| at.len() > 1) {
        at.sort_by_key(|&i| {
            let id = words[i].0;
            (page(id).map_or((1, 0), |pos| (0, pos)), id)
        });
        for (n, &i) in at.iter().enumerate() {
            let w = &mut words[i].1;
            *w = format!("{w} ({})", n + 1);
        }
    }
}

/// The title of a layout record (the Properties header): a placement's device tag, a carrier's label, a surface's
/// words, an enclosure's device tag, a space's name or its location.
pub(crate) fn layout_title(q: &Q, kind: Kind, id: Uuid) -> Option<String> {
    Some(match kind {
        Kind::Placement => tag(q, q.table::<Placement>().get(Id::from_uuid(id))?.device),
        Kind::Carrier => {
            let c = q.table::<Carrier>().get(Id::from_uuid(id)).cloned()?;
            carrier_label(q, &c)
        }
        Kind::MountingSurface => {
            let s = q.table::<MountingSurface>().get(Id::from_uuid(id)).cloned()?;
            surface_name(q, &s)
        }
        Kind::Enclosure => tag(q, q.table::<Enclosure>().get(Id::from_uuid(id))?.device),
        Kind::LayoutSpace => {
            let s = Id::from_uuid(id);
            q.table::<LayoutSpace>().get(s)?;
            ew_derive::layout::cabinet_name(q, s)
        }
        // A hole by hand by its number on its surface ("H10").
        Kind::SurfaceFeature => {
            let f = q.table::<ew_schema::SurfaceFeature>().get(Id::from_uuid(id))?;
            let no = q
                .get::<ew_derive::layout::SurfaceFeatures>(f.surface)
                .iter()
                .find(|x| {
                    x.owners
                        .contains(&ew_derive::layout::Owner::ByHand { feature: f.id })
                })
                .map(|x| x.no)?;
            format!("H{no}")
        }
        _ => return None,
    })
}

/// The medium taken off the ports `points`: one `fluid.medium.define` without a medium at every point it is defined at in
/// their nets; refused in words where it is defined in none of them (it comes through the valves).
fn medium_off(
    q: &ew_derive::Q,
    points: impl IntoIterator<Item = (Id<ew_schema::Function>, u16)>,
) -> Result<DefineMedium, LayoutEditError> {
    let mut at = super::properties::medium_points(q, points).into_iter();
    let Some(first) = at.next() else {
        return Err(LayoutEditError::Refused(text!("refusal-layout-medium-not-here")));
    };
    Ok(DefineMedium {
        function: first.function,
        idx: first.idx,
        medium: None,
        also: at
            .map(|c| HintCp {
                function: c.function,
                idx: c.idx,
            })
            .collect(),
    })
}

impl Session {
    /// Whether the project writes a decimal comma (`settings.formatting.decimal_separator`, else its print
    /// language's): the shell's millimetre texts follow it (the Properties position row).
    pub fn decimal_comma(&self) -> bool {
        comma(&self.query())
    }

    /// Compiles a connection-point designation rename (`fields.set` on `cp_overrides`) for `function` pin `idx`.
    pub fn cp_designation_command(
        &self,
        function: Uuid,
        idx: u16,
        designation: &str,
    ) -> Result<AnyCommand, LayoutEditError> {
        let q = self.query();
        super::properties::cp_designation_command(&q, Id::from_uuid(function), idx, designation)
    }

    /// The `(label, designation)` of connection point `idx` on `function`, if it exists.
    pub fn cp_info(&self, function: Uuid, idx: u16) -> Option<(String, String)> {
        let q = self.query();
        let func = Id::from_uuid(function);
        let cp = q
            .get::<ew_derive::FunctionCps>(func)
            .iter()
            .find(|c| c.idx == idx)?
            .clone();
        let label = ew_derive::cp_label(&q, ew_derive::CpRef { function: func, idx });
        Some((label, cp.designation))
    }

    /// The one command of a layout row's edit: the door through which the view model commits every row of
    /// [`EditRoute::Command`].
    ///
    /// # Errors
    ///
    /// [`LayoutEditError::Refused`] in words when the text does not read, the record or row does not exist, or the
    /// value names nothing the row offers.
    pub fn layout_edit(&self, edit: &LayoutEdit) -> Result<AnyCommand, LayoutEditError> {
        let q = self.query();
        let name = edit.row.strip_prefix("derived.").unwrap_or(&edit.row);
        let text = edit.text.trim();
        let invalid = |t: crate::Text| Err(LayoutEditError::Refused(t));
        let length_text = || {
            if comma(&q) {
                text!("refusal-layout-length-comma")
            } else {
                text!("refusal-layout-length")
            }
        };
        let pair_text = || {
            if comma(&q) {
                text!("refusal-layout-lengths-two-comma")
            } else {
                text!("refusal-layout-lengths-two")
            }
        };
        // A typed length, or a computed one from it, longer than a project holds: the program's words for a typed
        // value out of range, quoting the text.
        let too_long = || text!("refusal-input-out-of-range", text);
        // The typed length, or the row's refusal: `not` for text that is no length.
        let length_or = |not: crate::Text| match read_mm(text, Some(comma(&q))) {
            Ok(v) => Ok(v),
            Err(TypedRefusal::TwoWays(why)) => Err(LayoutEditError::Refused(why)),
            Err(TypedRefusal::TooLong) => Err(LayoutEditError::Refused(too_long())),
            Err(TypedRefusal::Unread) => Err(LayoutEditError::Refused(not)),
        };
        let surface_edit = |surface| EditSurface {
            surface,
            pe_bond: None,
            width: None,
            height: None,
            hinge: None,
            datum: None,
            edge_margin: None,
        };
        let typed = |cmd: &dyn DynCommand| AnyCommand::of(cmd).map_err(LayoutEditError::Command);
        match (edit.kind.as_str(), name) {
            // A potential's name, type or voltage: it is defined where it has no definition yet.
            ("potential_def", path) => {
                let values = self
                    .potential_values(path, text)
                    .map_err(|e| LayoutEditError::Refused(e.why(text)))?;
                let potentials: Vec<Uuid> = std::iter::once(edit.target)
                    .chain(edit.others.iter().copied())
                    .collect();
                self.potentials_command(&potentials, &values)
                    .map_err(LayoutEditError::Refused)
            }
            ("function", cp) if cp.starts_with("cp[") && cp.ends_with(']') => {
                let Some(idx) = cp[3..cp.len() - 1].parse::<u16>().ok() else {
                    return invalid(text!("refusal-cp-missing"));
                };
                super::properties::cp_designation_command(&q, Id::from_uuid(edit.target), idx, text)
            }
            ("device", cp) if cp.starts_with("cp[") && cp.ends_with(']') => {
                let Some(n) = cp[3..cp.len() - 1].parse::<usize>().ok() else {
                    return invalid(text!("refusal-cp-missing"));
                };
                let entries = super::properties::device_cp_entries(&q, Id::from_uuid(edit.target));
                let Some(entry) = entries.get(n) else {
                    return invalid(text!("refusal-cp-missing"));
                };
                super::properties::cp_designation_command(&q, entry.function, entry.idx, text)
            }
            // A terminal's strip and its tag, its strip and its number (doc 08 §6.11).
            ("device", "terminal.strip") => {
                let Some(to) = self.strip_of_text(text) else {
                    return invalid(text!("refusal-strip-unknown", text));
                };
                self.strip_edit(&StripEdit::Move {
                    terminals: std::iter::once(edit.target)
                        .chain(edit.others.iter().copied())
                        .collect(),
                    before: None,
                    to,
                })
                .map_err(|e| match e {
                    StripEditError::Command(e) => LayoutEditError::Command(e),
                    _ => LayoutEditError::Refused(text!("refusal-strip-unknown", text)),
                })
            }
            ("device", "tag") => self
                .terminal_named(edit.target, text)
                .map_err(LayoutEditError::Refused),
            // The centre of a free thing on a face, or of each of several (doc 12-3d §12.6): one `layout.centre`.
            ("placement" | "surface_feature", "centre_x" | "centre_y") => {
                let Some(v) = Nm::within_file(length_or(length_text())?) else {
                    return invalid(too_long());
                };
                let things = std::iter::once(edit.target)
                    .chain(edit.others.iter().copied())
                    .map(Id::from_uuid)
                    .collect();
                let along = Some(v);
                let (x, y) = if name == "centre_x" {
                    (along, None)
                } else {
                    (None, along)
                };
                typed(&CentreThings { things, x, y })
            }
            // The length typed in Properties for each wire selected (doc 13 §3.3), from any connection of the wire:
            // where the Connections table writes it, the wire's first own connection (`WireRecord::own`); an empty text
            // clears it there. A connection without a length of its own (a bridge, a cable's core) refuses the edit.
            ("connection", "length") => {
                let records = q.get::<ew_derive::WireRecordSet>(());
                let selection: Vec<Id<ew_schema::Connection>> = std::iter::once(edit.target)
                    .chain(edit.others.iter().copied())
                    .map(Id::from_uuid)
                    .collect();
                let holder = |c: &Id<ew_schema::Connection>| {
                    super::properties::wire_of_selection(&q, &records, &selection, *c)
                        .ok()
                        .flatten()
                        // A core has none, laid or not.
                        .filter(|r| {
                            !matches!(r.length, ew_derive::WireLength::WithCable(_))
                                && (r.laid() || r.wire.core.is_none())
                        })
                        .and_then(|r| r.own().first().map(|own| own.cast()))
                };
                let Some(mut targets) = selection.iter().map(holder).collect::<Option<Vec<_>>>() else {
                    return invalid(text!("refusal-length-no-holder"));
                };
                targets.sort();
                targets.dedup();
                let value = if text.is_empty() {
                    Value::Null
                } else {
                    match length_or(length_text())? {
                        nm if nm > 0 => match Nm::within_file(nm) {
                            Some(nm) => Value::from(nm.0),
                            None => return invalid(too_long()),
                        },
                        _ => return invalid(length_text()),
                    }
                };
                typed(&SetFields {
                    kind: KindName::Connection,
                    targets,
                    path: "overrides.length".to_owned(),
                    value,
                    copies: Vec::new(),
                })
            }
            // A wire's end set by hand (doc 13 §4.5), from any connection of the wire: the treatment by its word
            // (`ring_lug`, `ring lug`) or the part (a held ferrule or lug part by its ID or number); an empty text gives
            // the rule's back. One `fields.set` of the `end_a` or `end_b` of the wire's own connection that holds it.
            ("connection", "from_end" | "to_end" | "from_part" | "to_part" | "from_marker" | "to_marker") => {
                let end = usize::from(name.starts_with("to_"));
                let Some((holder, at_a, current)) = super::properties::end_holder(
                    &q,
                    &std::iter::once(edit.target)
                        .chain(edit.others.iter().copied())
                        .map(Id::from_uuid)
                        .collect::<Vec<_>>(),
                    Id::from_uuid(edit.target),
                    end,
                ) else {
                    return invalid(text!("refusal-end-no-holder"));
                };
                let mut value = current
                    .map(|o| serde_json::to_value(o).unwrap_or(Value::Null))
                    .filter(Value::is_object)
                    .unwrap_or_else(|| json!({}));
                let member = if name.ends_with("_end") {
                    "treatment"
                } else if name.ends_with("_marker") {
                    "marker"
                } else {
                    "part"
                };
                let set = if text.is_empty() {
                    Value::Null
                } else if member == "marker" {
                    // A text of its own; `—` for none (doc 13 §5.1).
                    match text {
                        "—" | "-" => Value::String("none".to_owned()),
                        t => json!({ "text": t }),
                    }
                } else if member == "treatment" {
                    let word = text.to_lowercase().replace([' ', '-'], "_");
                    match word.as_str() {
                        "ferrule" | "twin_ferrule" | "ring_lug" | "bare" => Value::String(word),
                        _ => return invalid(text!("refusal-end-treatment-unknown", text.to_owned())),
                    }
                } else {
                    let parts = q.parts();
                    let id = serde_json::from_str::<Value>(text)
                        .ok()
                        .and_then(|v| v.get("copy").and_then(Value::as_str).map(str::to_owned))
                        .unwrap_or_else(|| text.trim_start_matches("id:").to_owned());
                    let found = parts.iter().find(|(pid, c)| {
                        c.item.sections.ferrule.is_some()
                            && (pid.to_string() == id || c.item.part_number.as_str() == text)
                    });
                    match found {
                        Some((pid, _)) => json!({ "copy": pid.to_string() }),
                        None => return invalid(text!("refusal-end-part-unknown", text.to_owned())),
                    }
                };
                if let Some(o) = value.as_object_mut() {
                    if set.is_null() {
                        o.remove(member);
                    } else {
                        o.insert(member.to_owned(), set);
                    }
                }
                let path = if at_a {
                    "overrides.end_a"
                } else {
                    "overrides.end_b"
                };
                typed(&SetFields {
                    kind: KindName::Connection,
                    targets: vec![holder.cast()],
                    path: path.to_owned(),
                    value,
                    copies: Vec::new(),
                })
            }
            // The variant of a device's part: one of the row's words, or a variant's key; the part's own number (or an
            // empty text) clears it. One `fields.set` of the device's parts, the part use's variant alone changed.
            // A strip's accessory its terminals' parts bring: a part number takes that part, an empty text leaves it
            // off the strip (its choice; the strip editor's Delete on the row writes the same).
            ("device", accessory) if accessory.starts_with("accessory.") => {
                let strip = edit.target;
                let rows = super::properties::strip_accessory_rows(&q, Id::from_uuid(strip));
                let Some((_, of, _, _)) = rows.iter().find(|r| r.0 == accessory) else {
                    return invalid(text!("refusal-strip-no-accessory", accessory));
                };
                let part = (!text.is_empty()).then(|| text.to_owned());
                drop(q);
                self.strip_edit(&super::StripEdit::Choice {
                    strip,
                    of: of.as_uuid(),
                    part,
                })
                .map_err(|e| match e {
                    super::StripEditError::Invalid(t) => LayoutEditError::Refused(t),
                    super::StripEditError::Command(e) => LayoutEditError::Command(e),
                    super::StripEditError::Refused(_) | super::StripEditError::Ambiguous(_) => {
                        LayoutEditError::Refused(text!("refusal-strip-nothing"))
                    }
                })
            }
            // A cable's gland: a gland part of the project by its number or ID; an empty text takes the proposal back.
            ("device", "gland") => {
                let value = if text.is_empty() {
                    Value::Null
                } else {
                    let id = text.trim_start_matches("id:");
                    let found = q.parts().iter().find(|(pid, c)| {
                        c.item.sections.gland.is_some()
                            && (pid.to_string() == id || c.item.part_number.as_str() == text)
                    });
                    match found {
                        Some((pid, _)) => json!({ "copy": pid.to_string() }),
                        None => return invalid(text!("refusal-gland-part-unknown", text.to_owned())),
                    }
                };
                typed(&SetFields {
                    kind: KindName::Device,
                    targets: vec![Id::from_uuid(edit.target)],
                    path: "gland".to_owned(),
                    value,
                    copies: Vec::new(),
                })
            }
            // A technical value of a device, typed in its own row: the device's own, an empty text its part's again. Over
            // several devices each one's list with the value, in one step (`fields.set_many`, each its own list).
            ("device", tech) if tech.starts_with("tech.") => {
                let key = tech.trim_start_matches("tech.");
                let mut edits = Vec::new();
                for d in std::iter::once(edit.target).chain(edit.others.iter().copied()) {
                    let list = match super::properties::tech_data_with(self, &q, Id::from_uuid(d), key, text)
                    {
                        Ok(list) => list,
                        Err(t) => return invalid(t),
                    };
                    edits.push(SetFields {
                        kind: KindName::Device,
                        targets: vec![Id::from_uuid(d)],
                        path: "tech_data".to_owned(),
                        value: json!(list),
                        copies: Vec::new(),
                    });
                }
                match <[SetFields; 1]>::try_from(edits) {
                    Ok([one]) => typed(&one),
                    Err(edits) => typed(&SetManyFields {
                        edits,
                        copies: Vec::new(),
                    }),
                }
            }
            ("device", "variant") => {
                let uses = match super::properties::variant_parts(&q, Id::from_uuid(edit.target), text) {
                    Ok(uses) => uses,
                    Err(t) => return invalid(t),
                };
                typed(&SetFields {
                    kind: KindName::Device,
                    targets: vec![Id::from_uuid(edit.target)],
                    path: "parts".to_owned(),
                    value: json!(uses),
                    copies: Vec::new(),
                })
            }
            // Where a marked supply point comes from: the place or the device there typed in its row moves
            // the point and the points of its group to it (a new place is made); a row emptied is not known (doc 06
            // §3.5: an address alone, or a far end not known).
            ("function", "supply_place" | "supply_device") => {
                let Some((place, device)) = self.supply_source(edit.target) else {
                    return Err(LayoutEditError::Refused(text!("props-supply-no-mark")));
                };
                let (location, device) = if name == "supply_place" {
                    (text.to_owned(), device)
                } else {
                    (place, text.to_owned())
                };
                let mut points: Vec<Uuid> = std::iter::once(edit.target)
                    .chain(edit.others.iter().copied())
                    .collect();
                for p in self.supply_group(edit.target) {
                    if !points.contains(&p) {
                        points.push(p);
                    }
                }
                self.supply_in_command(&points, &location, &device)
                    .map_err(LayoutEditError::Refused)
            }
            // A configuration project's address profile, chosen among the profiles at hand; the
            // command refuses a text that names none.
            ("plc_config_project", "profile") => typed(&SetProfile {
                config_project: Id::from_uuid(edit.target),
                profile: text.to_owned(),
            }),
            // A fluid line's medium, chosen among the project's media: defined at the line's end, which replaces the
            // definition of its net (doc 11 §7); the selection's other tubes take it in the same step (`also`: the
            // re-test set it on two tubes and only the first kept it).
            ("connection", "medium") => {
                let Some((function, idx)) = self.line_end_cp(edit.target) else {
                    return invalid(text!("refusal-layout-tube-no-port"));
                };
                if text.is_empty() {
                    let lines = std::iter::once(edit.target).chain(edit.others.iter().copied());
                    let ends = lines.filter_map(|l| self.line_end_cp(l));
                    return typed(&medium_off(&q, ends.map(|(f, idx)| (Id::from_uuid(f), idx)))?);
                }
                let Ok(medium) = text.parse::<Uuid>() else {
                    return invalid(text!("refusal-layout-medium-choose"));
                };
                let also = edit
                    .others
                    .iter()
                    .filter_map(|l| self.line_end_cp(*l))
                    .map(|(function, idx)| HintCp {
                        function: Id::from_uuid(function),
                        idx,
                    })
                    .collect();
                typed(&DefineMedium {
                    function: Id::from_uuid(function),
                    idx,
                    medium: Some(Id::from_uuid(medium)),
                    also,
                })
            }
            // A fluid source's medium: defined at its port, as a tube's at its end.
            ("device", "medium") => {
                let Some((function, idx)) = super::properties::source_port(&q, Id::from_uuid(edit.target))
                else {
                    return invalid(text!("refusal-layout-device-no-fluid-port"));
                };
                if text.is_empty() {
                    return typed(&medium_off(&q, [(function, idx)])?);
                }
                let Ok(medium) = text.parse::<Uuid>() else {
                    return invalid(text!("refusal-layout-medium-choose"));
                };
                typed(&DefineMedium {
                    function,
                    idx,
                    medium: Some(Id::from_uuid(medium)),
                    also: Vec::new(),
                })
            }
            // A valve's position on its module or valve terminal: `assembly.attach` there at the typed position, which
            // refuses a position another child holds in words. An emptied field takes the number off a device that is
            // neither a valve nor a blanking plate; those have one.
            ("device", "position") => {
                let device = q.devices().get(Id::from_uuid(edit.target));
                let position = text.parse::<u32>().ok().filter(|p| *p > 0);
                let off = text.is_empty() && device.is_some_and(|d| !ew_derive::holds_valve_position(&q, d));
                if position.is_none() && !off {
                    return Err(LayoutEditError::Refused(text!("props-position-number")));
                }
                let Some(parent) = device.and_then(|d| d.parent) else {
                    return Err(LayoutEditError::Refused(text!("props-position-no-terminal")));
                };
                typed(&AttachChildren {
                    parent,
                    children: vec![ChildSpec {
                        device: Id::from_uuid(edit.target),
                        position,
                    }],
                    swap: false,
                })
            }
            // A hole by hand: its kind and size together, what it is for (its centre is `layout.centre`'s, above).
            ("surface_feature", n) => {
                let fid = Id::<ew_schema::SurfaceFeature>::from_uuid(edit.target);
                let Some(f) = q.table::<ew_schema::SurfaceFeature>().get(fid).cloned() else {
                    return invalid(text!("refusal-layout-hole-row"));
                };
                let mut hole = EditFeature {
                    feature: fid,
                    at: None,
                    kind: None,
                    size: None,
                    purpose: None,
                    for_cable: None,
                };
                match n {
                    "kind" => {
                        hole.kind = Some(text.to_owned());
                        hole.size = Some(f.hole.to_string());
                    }
                    "size" => hole.size = Some(text.to_owned()),
                    "purpose" => hole.purpose = Some(text.to_owned()),
                    _ => return invalid(text!("refusal-layout-hole-row")),
                }
                typed(&hole)
            }
            // A hole's row of a placement or a carrier (doc 12 §10.6): X and Y from the surface's datum move it,
            // an empty text puts it back; Leave out leaves it out.
            ("placement" | "carrier", n) if n.starts_with("holes[") => {
                let (index, omit_row) = match n.strip_prefix("holes[").and_then(|r| r.split_once(']')) {
                    Some((i, rest)) => (i.parse::<u16>().ok(), rest == ".omit"),
                    None => (None, false),
                };
                let Some(index) = index else {
                    return invalid(text!("refusal-layout-hole-row"));
                };
                let mut choice = HoleChoiceEdit {
                    placement: None,
                    carrier: None,
                    index,
                    offset: None,
                    omit: false,
                    lost: false,
                };
                if edit.kind == "placement" {
                    choice.placement = Some(Id::from_uuid(edit.target));
                } else {
                    choice.carrier = Some(Id::from_uuid(edit.target));
                }
                if omit_row {
                    match parse_bool(text) {
                        Some(on) => choice.omit = on,
                        None => return invalid(text!("refusal-layout-choose-yes-no")),
                    }
                } else if !text.is_empty() {
                    let v = match read_mm_list(&q, text.trim_end_matches("mm").trim(), 2) {
                        Ok(v) => v,
                        Err(TypedRefusal::TwoWays(why)) => return invalid(why),
                        Err(TypedRefusal::TooLong) => return invalid(too_long()),
                        Err(TypedRefusal::Unread) => return invalid(pair_text()),
                    };
                    let surface = if edit.kind == "placement" {
                        placement_surface(&q, Id::from_uuid(edit.target))
                    } else {
                        q.table::<Carrier>()
                            .get(Id::from_uuid(edit.target))
                            .and_then(|c| q.table::<MountingSurface>().get(c.surface).cloned())
                    };
                    let Some(s) = surface else {
                        return invalid(text!("refusal-layout-hole-row"));
                    };
                    let pattern = if edit.kind == "placement" {
                        ew_derive::layout::placement_holes(&q, Id::from_uuid(edit.target))
                    } else {
                        ew_derive::layout::carrier_fixings(&q, Id::from_uuid(edit.target))
                    };
                    let Some((at, _)) = pattern.get(usize::from(index)) else {
                        return invalid(text!("refusal-layout-hole-row"));
                    };
                    // The typed point from the datum, in the surface frame; the offset from the hole's own place.
                    let (u, v) = ew_derive::layout::from_datum(&q, &s, (v[0], v[1]));
                    let offset = (u - i128::from(at.x.0), v - i128::from(at.y.0));
                    let (Some(x), Some(y)) = (Nm::within_file(offset.0), Nm::within_file(offset.1)) else {
                        return invalid(too_long());
                    };
                    choice.offset = Some(Pt2::new(x, y));
                }
                typed(&choice)
            }
            ("placement", _) => {
                let Some(p) = q.table::<Placement>().get(Id::from_uuid(edit.target)) else {
                    return invalid(text!("refusal-layout-placement-gone"));
                };
                let pid = p.id;
                let on_rail = matches!(p.carrier, CarrierRef::Carrier(_));
                let pose_at = |t: [Nm; 3], k: u8| Pose3 {
                    t,
                    q: Quarter::new(k).quat(),
                };
                let turn = quarter(&p.pose);
                match name {
                    // Along the rail from the end the assembly list counts from.
                    "position" => {
                        let s = length_or(length_text())?;
                        let CarrierRef::Carrier(rail) = &p.carrier else {
                            return invalid(length_text());
                        };
                        let Some(s) = Nm::within_file(ew_derive::layout::rail_position(&q, *rail, s)) else {
                            return invalid(too_long());
                        };
                        typed(&MovePlacement {
                            placement: pid,
                            carrier: None,
                            pose: pose_at([s, Nm(0), Nm(0)], turn),
                            mode: Some(PlaceMode::Free),
                            part: None,
                            added: None,
                        })
                    }
                    "rotation" => {
                        let k = if on_rail {
                            match RAIL_TURNS.iter().position(|t| t.eq_ignore_ascii_case(text)) {
                                Some(i) => (i * 2) as u8,
                                None => return invalid(text!("refusal-layout-choose-flip")),
                            }
                        } else {
                            let t = text.trim_end_matches('°').trim();
                            match ["0", "90", "180", "270"].iter().position(|r| *r == t) {
                                Some(i) => i as u8,
                                None => return invalid(text!("refusal-layout-choose-angle")),
                            }
                        };
                        typed(&MovePlacement {
                            placement: pid,
                            carrier: None,
                            pose: pose_at(p.pose.t, k),
                            mode: on_rail.then_some(PlaceMode::Free),
                            part: None,
                            added: None,
                        })
                    }
                    "realised_part" => {
                        // The part use the choice names (`realised_use_word`), with its added-part number.
                        let device = q.devices().get(p.device);
                        let used = device.and_then(|d| {
                            (d.parts.iter()).find(|u| {
                                rows::realised_use_word(&q, d, &u.part, u.added).eq_ignore_ascii_case(text)
                            })
                        });
                        let Some(used) = used else {
                            return invalid(text!(
                                "refusal-layout-placement-no-part",
                                tag(&q, p.device),
                                text
                            ));
                        };
                        typed(&MovePlacement {
                            placement: pid,
                            carrier: None,
                            pose: pose_at(p.pose.t, turn),
                            mode: None,
                            part: Some(used.part.copy),
                            added: used.added,
                        })
                    }
                    "locked" => match parse_bool(text) {
                        Some(on) => typed(&LockPlacement {
                            placement: pid,
                            locked: on,
                        }),
                        None => invalid(text!("refusal-layout-choose-yes-no")),
                    },
                    _ => invalid(text!("refusal-layout-row-not-here")),
                }
            }
            ("carrier", _) => {
                let Some(c) = q.table::<Carrier>().get(Id::from_uuid(edit.target)) else {
                    return invalid(text!("refusal-layout-carrier-gone"));
                };
                let cid = c.id;
                let axis = RailAxis::of(&c.path);
                let point = |p: (i128, i128)| Some(Pt2::new(Nm::within_file(p.0)?, Nm::within_file(p.1)?));
                let edit_carrier = EditCarrier {
                    carrier: cid,
                    surface: None,
                    part: None,
                    path: None,
                    params: None,
                    pe_bond: None,
                };
                match name {
                    "pe_bond" => match parse_bool(text) {
                        Some(on) => typed(&EditCarrier {
                            pe_bond: Some(on),
                            ..edit_carrier
                        }),
                        None => invalid(text!("refusal-layout-choose-yes-no")),
                    },
                    "part" => {
                        let kind = if c.kind == CarrierKind::Rail {
                            PartKind::Rail
                        } else {
                            PartKind::Duct
                        };
                        match project_parts_of(&q, kind.clone())
                            .into_iter()
                            .find(|(_, n)| n.eq_ignore_ascii_case(text))
                        {
                            Some((id, _)) => typed(&EditCarrier {
                                part: Some(Some(id)),
                                ..edit_carrier
                            }),
                            None => invalid(if kind == PartKind::Rail {
                                text!("refusal-layout-no-rail-part", text)
                            } else {
                                text!("refusal-layout-no-duct-part", text)
                            }),
                        }
                    }
                    "start_x" | "start_y" => {
                        let Some(p0) = c.path.first() else {
                            return invalid(text!("refusal-layout-row-not-here"));
                        };
                        let v = length_or(length_text())?;
                        let surface = q.table::<MountingSurface>().get(c.surface);
                        let cur_p0 = (i128::from(p0.x.0), i128::from(p0.y.0));
                        let (cur_x, cur_y) = surface
                            .as_ref()
                            .map_or(cur_p0, |s| ew_derive::layout::from_datum(&q, s, cur_p0));
                        let next_datum = if name == "start_x" { (v, cur_y) } else { (cur_x, v) };
                        let next_p0 = surface
                            .as_ref()
                            .map_or(next_datum, |s| ew_derive::layout::from_datum(&q, s, next_datum));
                        let (dx, dy) = (next_p0.0 - cur_p0.0, next_p0.1 - cur_p0.1);
                        let Some(path) = c
                            .path
                            .iter()
                            .map(|pt| point((i128::from(pt.x.0) + dx, i128::from(pt.y.0) + dy)))
                            .collect::<Option<Vec<_>>>()
                        else {
                            return invalid(too_long());
                        };
                        typed(&EditCarrier {
                            path: Some(path),
                            ..edit_carrier
                        })
                    }
                    "length" => {
                        let Some(a) = axis else {
                            return invalid(text!("refusal-layout-row-not-here"));
                        };
                        let l = length_or(text!("refusal-layout-length-above-zero"))?;
                        if l <= 0 {
                            return invalid(text!("refusal-layout-length-above-zero"));
                        }
                        let start = (i128::from(a.start.x.0), i128::from(a.start.y.0));
                        let (du, dv) = a.dir.rotate((l, 0));
                        let (Some(from), Some(to)) = (point(start), point((start.0 + du, start.1 + dv)))
                        else {
                            return invalid(too_long());
                        };
                        typed(&EditCarrier {
                            path: Some(vec![from, to]),
                            ..edit_carrier
                        })
                    }
                    "width" | "height" => {
                        let CarrierParams::Duct(d) = &c.params else {
                            return invalid(text!("refusal-layout-row-not-here"));
                        };
                        let l = length_or(text!("refusal-layout-length-above-zero"))?;
                        if l <= 0 {
                            return invalid(text!("refusal-layout-length-above-zero"));
                        }
                        let (w, h) = if name == "width" {
                            (l, i128::from(d.height.0))
                        } else {
                            (i128::from(d.width.0), l)
                        };
                        let (Some(width), Some(height)) = (Nm::within_file(w), Nm::within_file(h)) else {
                            return invalid(too_long());
                        };
                        typed(&EditCarrier {
                            params: Some(CarrierParamsParam::Duct {
                                width,
                                height,
                                slot_pitch: d.slot_pitch,
                                cover: d.cover,
                            }),
                            ..edit_carrier
                        })
                    }
                    _ => invalid(text!("refusal-layout-row-not-here")),
                }
            }
            ("mounting_surface", "width" | "height" | "edge_margin") => {
                let value = match read_mm(text, Some(comma(&q))) {
                    Err(TypedRefusal::Unread) if name == "edge_margin" && text.is_empty() => None,
                    Ok(l) if l > 0 || (name == "edge_margin" && l == 0) => match Nm::within_file(l) {
                        Some(nm) => Some(nm),
                        None => return invalid(too_long()),
                    },
                    Err(TypedRefusal::TooLong) => return invalid(too_long()),
                    Err(TypedRefusal::TwoWays(why)) => return invalid(why),
                    _ => return invalid(text!("refusal-layout-length-above-zero")),
                };
                let mut surface = surface_edit(Id::from_uuid(edit.target));
                match name {
                    "width" => surface.width = value,
                    "height" => surface.height = value,
                    _ => surface.edge_margin = Some(value),
                }
                typed(&surface)
            }
            ("mounting_surface", "hinge") => match text.to_ascii_lowercase().as_str() {
                h @ ("left" | "right") => typed(&EditSurface {
                    hinge: Some(Some(if h == "left" { Hinge::Left } else { Hinge::Right })),
                    ..surface_edit(Id::from_uuid(edit.target))
                }),
                _ => invalid(text!("refusal-layout-choose-hinge")),
            },
            ("mounting_surface", "measured_from") => {
                let datum = if text.starts_with("project") {
                    None
                } else if let Some(c) = CORNERS.iter().find(|c| c.eq_ignore_ascii_case(text)) {
                    corner_named(c)
                } else {
                    return invalid(text!("refusal-layout-choose-corner"));
                };
                typed(&EditSurface {
                    datum: Some(datum),
                    ..surface_edit(Id::from_uuid(edit.target))
                })
            }
            ("mounting_surface", "pe_bond") => match parse_bool(text) {
                Some(on) => typed(&EditSurface {
                    pe_bond: Some(on),
                    ..surface_edit(Id::from_uuid(edit.target))
                }),
                None => invalid(text!("refusal-layout-choose-yes-no")),
            },
            ("enclosure", "position") => {
                let v = read_mm_list(&q, text, 3).or_else(|three| {
                    read_mm_list(&q, text, 2)
                        .map(|mut v| {
                            v.push(0);
                            v
                        })
                        // A count that does not fit says nothing: the other reading's refusal stands.
                        .map_err(|two| if three == TypedRefusal::Unread { two } else { three })
                });
                let v = match v {
                    Ok(v) => v,
                    Err(TypedRefusal::TooLong) => return invalid(too_long()),
                    Err(TypedRefusal::TwoWays(why)) => return invalid(why),
                    // The row shows three lengths (x, y, z), so its refusal asks for three.
                    Err(TypedRefusal::Unread) => {
                        return invalid(if comma(&q) {
                            text!("refusal-layout-lengths-three-comma")
                        } else {
                            text!("refusal-layout-lengths-three")
                        });
                    }
                };
                let (Some(x), Some(y), Some(z)) = (
                    Nm::within_file(v[0]),
                    Nm::within_file(v[1]),
                    Nm::within_file(v[2]),
                ) else {
                    return invalid(too_long());
                };
                typed(&EditEnclosure {
                    enclosure: Id::from_uuid(edit.target),
                    pose: Pose3 {
                        t: [x, y, z],
                        q: Quat9::IDENTITY,
                    },
                })
            }
            ("layout_space", "name") => {
                let name = if text.is_empty() {
                    Value::Null
                } else {
                    Value::String(text.to_owned())
                };
                // The name is the text typed: the engine reads and refuses it (a form's text).
                Ok(AnyCommand::named::<EditLayoutSpace>(
                    json!({"space": edit.target.to_string(), "name": name}),
                ))
            }
            ("page", "surface" | "label_mode" | "labels" | "datum") => {
                let page: Id<Page> = Id::from_uuid(edit.target);
                if q.pages().get(page).is_none() {
                    return invalid(text!("refusal-layout-page-gone"));
                }
                let view = q.get::<PageSurfaceView>(page).as_ref().clone();
                let mut scale = None;
                let mut labels = None;
                let (mut surface, mut datum, mut mode) = match &view {
                    Some(v) => (
                        Some(v.surface),
                        Some((v.projection.datum.x.0, v.projection.datum.y.0)),
                        match v.mode {
                            LabelMode::Abbreviated => LabelModeParam::Abbreviated,
                            LabelMode::Full => LabelModeParam::Full,
                        },
                    ),
                    None => (None, None, LabelModeParam::Abbreviated),
                };
                match name {
                    "surface" => {
                        // A choice from the list is its value, the surface's ID; a typed text is its words, which
                        // must name one surface.
                        let surfaces = surfaces_in_order(&q);
                        // The ID in any form `Uuid::parse_str` reads (upper case, braces, simple, padded),
                        // compared as a UUID.
                        let as_id = Uuid::parse_str(text.trim()).ok();
                        let by_id = as_id.and_then(|u| surfaces.iter().find(|(id, _)| id.as_uuid() == u));
                        let by_words: Vec<&(Id<MountingSurface>, crate::Text)> = surfaces
                            .iter()
                            .filter(|(_, n)| n.english().eq_ignore_ascii_case(text))
                            .collect();
                        let id = match (by_id, by_words.as_slice()) {
                            (Some((id, _)), _) | (None, [(id, _)]) => *id,
                            // A surface ID that names no surface (a deleted one, or a stale list): no ID in
                            // the words.
                            (None, []) if as_id.is_some() => {
                                return invalid(text!("refusal-layout-surface-gone"));
                            }
                            (None, []) => {
                                return invalid(text!("refusal-layout-no-surface", text));
                            }
                            (None, _) => {
                                return invalid(text!("refusal-layout-surface-many", text));
                            }
                        };
                        // A page still drawn not to scale takes the fitting scale with the view.
                        scale = scale_to_send(&q, page, id);
                        // A page without a view, or one that takes a scale, centres the enclosure in the frame
                        // at the scale it draws at.
                        if datum.is_none() || surface != Some(id) || scale.is_some() {
                            let at = scale.clone().unwrap_or_else(|| {
                                q.pages().get(page).map(|p| p.scale.clone()).unwrap_or_default()
                            });
                            datum = centred_datum(&q, page, id, &at).or(datum);
                            // A new view of a plate labels a device with its tag where it fits, else its balloon;
                            // of a door, a side, the top or the bottom with its tag (doc 12 §5.3).
                            if view.is_none() {
                                let plate = q
                                    .table::<MountingSurface>()
                                    .get(id)
                                    .is_some_and(|s| s.kind == ew_schema::SurfaceKind::Plate);
                                labels = Some(if plate {
                                    LabelShow::TagsOrNumbers
                                } else {
                                    LabelShow::Tags
                                });
                            }
                        }
                        surface = Some(id);
                    }
                    "labels" => {
                        let Some((show, _)) =
                            LABELS.iter().find(|(_, w)| w.eq_ignore_ascii_case(text.trim()))
                        else {
                            return invalid(text!("refusal-layout-choose-labels"));
                        };
                        labels = Some(*show);
                    }
                    "label_mode" => {
                        mode = match text.to_ascii_lowercase().as_str() {
                            "abbreviated" => LabelModeParam::Abbreviated,
                            "full" => LabelModeParam::Full,
                            _ => return invalid(text!("refusal-layout-choose-label-mode")),
                        }
                    }
                    _ => {
                        let v = match read_mm_list(&q, text, 2) {
                            Ok(v) => v,
                            Err(TypedRefusal::TooLong) => return invalid(too_long()),
                            Err(TypedRefusal::TwoWays(why)) => return invalid(why),
                            Err(TypedRefusal::Unread) => return invalid(pair_text()),
                        };
                        let (Some(x), Some(y)) = (Nm::within_file(v[0]), Nm::within_file(v[1])) else {
                            return invalid(too_long());
                        };
                        datum = Some((x.0, y.0));
                    }
                }
                let Some(surface) = surface else {
                    return invalid(text!("refusal-layout-surface-first"));
                };
                let (x, y) = datum.unwrap_or((0, 0));
                typed(&SetSurfaceView {
                    page,
                    surface,
                    datum_at: Pt2::new(Nm(x), Nm(y)),
                    label_mode: mode,
                    labels: labels.map(labels_param),
                    scale: scale.filter(|s| matches!(s, Scale::OneTo(_))),
                })
            }
            ("project", row @ ("[ew.company].notice" | "party.panel_builder.name")) => {
                match super::properties::company_edit(&q, row, text) {
                    Some(command) => typed(&command),
                    None => invalid(text!("refusal-layout-row-not-here")),
                }
            }
            _ => invalid(text!("refusal-layout-row-not-here")),
        }
    }

    /// The layout parts of `kind` (`enclosure`, `rail` or `duct`) a set-up dialog or a drawing tool offers: the project's copies
    /// of that kind by part number, then the libraries' parts of that kind the project does not hold, each with
    /// the `copies` that embed it and its closure; an enclosure part's plate part and its closure come along. For
    /// `enclosure` the parts with an enclosure section, of any kind; for `rail` only parts with a rail section; for `cable` (New
    /// cable…) only parts with cable cores; for `plug` (a bus line's Cable…) the accessories with a bus interface; for
    /// `tube` (the Tube tool's list) the tube parts; for `fitting` (a tube end's fitting) the parts with fitting data, of
    /// any kind; for `port_plug` (a closed port's part) the plugs ([`ew_derive::is_plug_part`]), of any kind; nothing for
    /// any other word. A library part whose closure does not
    /// resolve is left out.
    pub fn layout_part_offers(&self, kind: &str) -> Vec<LayoutPartOffer> {
        let fitting = kind == "fitting";
        let port_plug = kind == "port_plug";
        let kind = match kind {
            "enclosure" => PartKind::Enclosure,
            "rail" => PartKind::Rail,
            "duct" => PartKind::Duct,
            "cable" => PartKind::Cable,
            "plug" | "fitting" | "port_plug" => PartKind::Accessory,
            "tube" => PartKind::Tube,
            _ => return Vec::new(),
        };
        let q = self.query();
        let usable = |c: &LibCopy<Part>| {
            if fitting {
                return c
                    .item
                    .sections
                    .fluid
                    .as_ref()
                    .is_some_and(|f| f.fitting.is_some());
            }
            if port_plug {
                return ew_derive::is_plug_part(&c.item, |r| {
                    (self.fndef_by(&q, r)).is_some_and(|(_, d)| ew_derive::is_plug_def(&d))
                });
            }
            // An enclosure is made from a part's enclosure section alone (`layout.enclosure.create_from_part`): a part
            // with one is offered whatever its kind (a parts import gives the kind `device` when its row names none).
            (c.item.kind == kind || (kind == PartKind::Enclosure && c.item.sections.enclosure.is_some()))
                && match kind {
                    PartKind::Enclosure => c.item.sections.enclosure.is_some(),
                    PartKind::Rail => c.item.sections.rail.is_some(),
                    PartKind::Cable => !c.item.sections.cable_cores.is_empty(),
                    PartKind::Accessory => c.item.sections.bus.as_ref().is_some_and(|b| !b.ports.is_empty()),
                    _ => true,
                }
        };
        let offer = |c: &LibCopy<Part>, copies: Vec<Value>| LayoutPartOffer {
            part: c.id.as_uuid(),
            number: c.item.part_number.as_str().to_owned(),
            name: c.item.part_number.as_str().to_owned(),
            maker: c.item.manufacturer.clone(),
            description: ew_derive::printed_text(&q, &c.item.description).to_owned(),
            profile: c.item.sections.rail.as_ref().map(|r| r.profile.clone()),
            size: c
                .item
                .mech
                .as_ref()
                .and_then(|m| Some((i128::from(m.width?.0), i128::from(m.height?.0)))),
            copies,
            sections: c.item.sections.clone(),
            type_designation: c.item.type_designation.as_ref().map(|t| t.as_str().to_owned()),
            library: c.library_id.as_uuid(),
        };
        // A part is one entry, by the rule every list that offers parts reads (doc 07 §5.8).
        let not_offered = self.not_offered();
        let mut held: Vec<LayoutPartOffer> = q
            .table::<LibCopy<Part>>()
            .iter()
            .filter(|(id, c)| usable(c) && !not_offered.copy(id.as_uuid()))
            .map(|(_, c)| offer(c, Vec::new()))
            .collect();
        held.sort_by(|a, b| ew_mltext::natural_cmp(&a.number, &b.number).then(a.part.cmp(&b.part)));
        let mut seen: BTreeSet<Uuid> = held.iter().map(|o| o.part).collect();
        for c in self.library_parts() {
            if !usable(&c) || not_offered.item(c.item_id.as_uuid()) || !seen.insert(c.id.as_uuid()) {
                continue;
            }
            // The reference to the library part, from the part itself: the libraries are read once per computation.
            let r = ew_schema::LibRef {
                library: Id::from_uuid(c.library_id.as_uuid()),
                item: Id::from_uuid(c.item_id.as_uuid()),
                version_req: "*".to_owned(),
                extra: ew_schema::Extra::new(),
            };
            // Its closure brings its plate (doc 07 §3.1); a plate it names that no installed library has is said on
            // its row in Parts, and the cabinet is still offered.
            let Ok(docs) = self.closure_docs(std::slice::from_ref(&r)) else {
                continue;
            };
            let copies: Vec<Value> = docs
                .iter()
                .filter(|d| !matches!(d, LibDocument::Unknown(_)))
                .filter_map(|d| serde_json::to_value(d).ok())
                .collect();
            held.push(offer(&c, copies));
        }
        if kind == PartKind::Cable {
            self.name_by_maker(&mut held);
        }
        held
    }

    /// Each offer whose number several makers of `offers` have, named by its maker before the number.
    fn name_by_maker(&self, offers: &mut [LayoutPartOffer]) {
        let mut makers: BTreeMap<String, Vec<ew_schema::LibRef>> = BTreeMap::new();
        for o in offers.iter() {
            let number = o.number.to_ascii_uppercase();
            makers.entry(number).or_default().push(o.maker.clone());
        }
        for o in offers {
            let of_number = &makers[&o.number.to_ascii_uppercase()];
            if of_number.len() > 1 && self.makers_of(of_number).len() > 1 {
                o.name = format!("{} {}", self.library_manufacturer(&o.maker), o.number);
            }
        }
    }

    /// The faces of the project's cabinets as Surface… offers them (doc 12 §3.8): those of `enclosure`, else of every
    /// enclosure; each face of `surfaces(enclosure)` with its words, size, hinge, record and page. A face of a kind of a
    /// newer format is not offered.
    pub fn surface_offers(&self, enclosure: Option<Uuid>) -> Vec<SurfaceOffer> {
        let q = self.query();
        let mut enclosures: Vec<(Id<Enclosure>, String)> = q
            .table::<Enclosure>()
            .iter()
            .map(|(id, e)| (id, tag(&q, e.device)))
            .filter(|(id, _)| enclosure.is_none_or(|e| id.as_uuid() == e))
            .collect();
        enclosures.sort_by(|a, b| ew_mltext::natural_cmp(&a.1, &b.1).then(a.0.cmp(&b.0)));
        let several = q.table::<Enclosure>().len() > 1;
        enclosures
            .into_iter()
            .flat_map(|(e, t)| {
                ew_derive::layout::surfaces(&q, e)
                    .into_iter()
                    .filter(|f| !matches!(f.kind, ew_schema::SurfaceKind::Unknown(_)))
                    .map(|f| {
                        let words = if several {
                            ew_derive::text::surface_of(t.clone(), &f.kind, f.door, f.doors)
                        } else {
                            ew_derive::text::surface_word(&f.kind, f.door, f.doors)
                        };
                        let value = match (f.record, f.door) {
                            (Some(r), _) => r.as_uuid().to_string(),
                            (None, Some(i)) if i > 0 => format!("{}/door:{i}", e.as_uuid()),
                            (None, _) => format!("{}/{}", e.as_uuid(), kind_word(&f.kind)),
                        };
                        SurfaceOffer {
                            enclosure: e.as_uuid(),
                            value,
                            words,
                            size: f.size.map(|(w, h)| {
                                format!(
                                    "{} \u{d7} {} mm",
                                    mm_text(&q, i128::from(w.0)),
                                    mm_text(&q, i128::from(h.0))
                                )
                            }),
                            hinge: f.hinge.as_ref().map(ew_derive::text::hinge),
                            plate: f.kind == ew_schema::SurfaceKind::Plate,
                            record: f.record.map(|r| r.as_uuid()),
                            page: f.page.map(|p| p.as_uuid()),
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// A point `(u, v)` of `surface` measured from its datum corner (the same map takes it back); the point itself for
    /// a surface the project does not hold.
    pub fn surface_measured(&self, surface: Uuid, pt: (i128, i128)) -> (i128, i128) {
        let q = self.query();
        match q.table::<MountingSurface>().get(Id::from_uuid(surface)) {
            Some(s) => ew_derive::layout::from_datum(&q, s, pt),
            None => pt,
        }
    }

    /// The cables whose glands wait to be placed in the cabinet of `surface` and have a gland (doc 12 §3.9), in
    /// natural order of their tags.
    pub fn waiting_glands(&self, surface: Uuid) -> Vec<Uuid> {
        let q = self.query();
        let Some(space) = q
            .table::<MountingSurface>()
            .get(Id::from_uuid(surface))
            .and_then(|s| q.table::<Enclosure>().get(s.enclosure))
            .map(|e| e.space)
        else {
            return Vec::new();
        };
        q.get::<ew_derive::layout::CableGlands>(space)
            .iter()
            .filter(|g| g.placed.is_none() && g.part.is_ok())
            .map(|g| g.cable.as_uuid())
            .collect()
    }

    /// The glands of `cables` in the row `layout.glands_place` lays them on `surface` ([`ew_derive::layout::gland_row`]):
    /// each one's centre along the surface's first axis from the first's and its nut across its flats, surface nm;
    /// empty when a cable has no gland that waits in the cabinet: the outline a drag of the glands floats.
    pub fn gland_row(&self, surface: Uuid, cables: &[Uuid]) -> Vec<(i128, i128)> {
        let q = self.query();
        let Some(space) = q
            .table::<MountingSurface>()
            .get(Id::from_uuid(surface))
            .and_then(|s| q.table::<Enclosure>().get(s.enclosure))
            .map(|e| e.space)
        else {
            return Vec::new();
        };
        let glands = q.get::<ew_derive::layout::CableGlands>(space);
        let sections: Option<Vec<ew_schema::GlandSection>> = cables
            .iter()
            .map(|c| {
                let g = glands
                    .iter()
                    .find(|g| g.cable.as_uuid() == *c && g.placed.is_none())?;
                ew_derive::layout::gland_section(&q, g.part.as_ref().ok()?)
            })
            .collect();
        let Some(sections) = sections else {
            return Vec::new();
        };
        let web = q
            .project()
            .settings
            .workshop
            .min_web
            .unwrap_or(crate::checks::rules::holes::DEFAULT_WEB);
        ew_derive::layout::gland_row(&sections, web)
            .into_iter()
            .zip(&sections)
            .map(|(at, s)| (i128::from(at), i128::from(ew_derive::layout::gland_nut(s).0)))
            .collect()
    }

    /// Where the row of the glands of `cables` starts on `surface` when no place is given for it
    /// ([`ew_derive::layout::gland_start`]); `None`: the surface has no room left for it.
    pub fn gland_start(&self, surface: Uuid, cables: &[Uuid]) -> Option<ew_derive::layout::GlandStart> {
        let row = self.gland_row(surface, cables);
        let snap = cables.first().and_then(|c| self.gland_snap_of(surface, *c));
        let q = self.query();
        let s = q.table::<MountingSurface>().get(Id::from_uuid(surface))?;
        let web = q
            .project()
            .settings
            .workshop
            .min_web
            .unwrap_or(crate::checks::rules::holes::DEFAULT_WEB);
        let placed = snap.map(|s| s.placed).unwrap_or_default();
        ew_derive::layout::gland_start(s, &placed, &row, web)
    }

    /// What a single gland of `cable` snaps to on `surface` ([`GlandSnap`]): the glands placed there already, each with
    /// the nut of the gland its stored hole takes ([`ew_derive::layout::hole_nut`]), and its own nut; `None` where
    /// the cable has no gland that waits in the cabinet of the surface. The drop and the outline that floats before it
    /// read the same.
    pub fn gland_snap_of(&self, surface: Uuid, cable: Uuid) -> Option<GlandSnap> {
        let q = self.query();
        let s = q.table::<MountingSurface>().get(Id::from_uuid(surface))?;
        let space = q.table::<Enclosure>().get(s.enclosure).map(|e| e.space)?;
        let glands = q.get::<ew_derive::layout::CableGlands>(space);
        let section = |c: Id<ew_schema::Device>| {
            let part = glands.iter().find(|g| g.cable == c)?.part.clone().ok()?;
            ew_derive::layout::gland_section(&q, &part)
        };
        let nut = ew_derive::layout::gland_nut(&section(Id::from_uuid(cable))?);
        let web = q
            .project()
            .settings
            .workshop
            .min_web
            .unwrap_or(crate::checks::rules::holes::DEFAULT_WEB);
        let stock: Vec<ew_schema::GlandSection> = q
            .project()
            .settings
            .workshop
            .stock
            .iter()
            .filter_map(|p| ew_derive::layout::gland_section(&q, p))
            .collect();
        let placed = q
            .table::<ew_schema::SurfaceFeature>()
            .iter()
            .filter(|(_, f)| f.surface == s.id && f.cable.is_some_and(|c| c.as_uuid() != cable))
            .filter_map(|(_, f)| {
                let own = section(f.cable?);
                let nut = ew_derive::layout::hole_nut(&f.hole, own.iter().chain(&stock))?;
                Some(((i128::from(f.at.x.0), i128::from(f.at.y.0)), nut))
            })
            .collect();
        Some(GlandSnap { placed, nut, web })
    }

    /// Whether `feature` is a hole made for a cable's gland (`SurfaceFeature.for_cable`): what Keep it as a hole
    /// turns into a hole by hand.
    pub fn feature_for_cable(&self, feature: Uuid) -> bool {
        self.query()
            .table::<ew_schema::SurfaceFeature>()
            .get(Id::from_uuid(feature))
            .is_some_and(|f| f.for_cable)
    }

    /// A surface after its cabinet's tag, in words ("-UC1 door"), as the page's Surface row names it.
    pub fn surface_in_words(&self, surface: Uuid) -> Option<crate::Text> {
        let q = self.query();
        surface_words(&q)
            .into_iter()
            .find(|(id, _)| id.as_uuid() == surface)
            .map(|(_, w)| w)
    }

    /// The stored word of a surface record's kind (`door`); `None` for a missing record or a kind of a newer format.
    pub fn surface_kind_word(&self, surface: Uuid) -> Option<&'static str> {
        let q = self.query();
        let word = kind_word(&q.table::<MountingSurface>().get(Id::from_uuid(surface))?.kind);
        (!word.is_empty()).then_some(word)
    }

    /// What the closed-door check judged of each cabinet with a door (doc 12 §7, `ew_checks`' `door_verdicts`, the
    /// check's one judgement), with the tags a window names: the door's page and the check's result read it.
    pub fn door_judgements(&self) -> Vec<DoorJudgement> {
        let q = self.query();
        ew_checks::rules::layout::door_verdicts(&q)
            .into_iter()
            .filter_map(|v| {
                let device = q.table::<Enclosure>().get(v.enclosure)?.device;
                Some(DoorJudgement {
                    cabinet: tag(&q, device),
                    doors: v.doors.iter().map(|d| d.as_uuid()).collect(),
                    room: v.room,
                    closes: v.closes(),
                    unjudged: v.unjudged.iter().map(|d| (d.as_uuid(), tag(&q, *d))).collect(),
                    lack: v.lack.map(|l| (l.copy.as_uuid(), l.field)),
                    least_room: v.least_room.map(|n| mm_text(&q, i128::from(n.0))),
                })
            })
            .collect()
    }

    /// The tag of an enclosure's device as a sentence names it (`-UC1`).
    pub fn enclosure_tag(&self, enclosure: Uuid) -> Option<String> {
        let q = self.query();
        Some(tag(
            &q,
            q.table::<Enclosure>().get(Id::from_uuid(enclosure))?.device,
        ))
    }

    /// The enclosure whose surface the panel page `page` shows; `None` for another page.
    pub fn page_enclosure(&self, page: Uuid) -> Option<Uuid> {
        let q = self.query();
        let surface = ew_derive::layout::page_surface(&q, Id::from_uuid(page))?;
        Some(q.table::<MountingSurface>().get(surface)?.enclosure.as_uuid())
    }

    /// A layout record in the window's words by its ID: a surface as [`Session::surface_choices`] names it ("-UC1
    /// mounting plate"), a rail or a duct by its label ("Rail 1"); `None` for another ID.
    pub fn layout_words(&self, id: Uuid) -> Option<crate::Text> {
        if let Some((_, w)) = self.surface_choices().into_iter().find(|(s, _)| *s == id) {
            return Some(w);
        }
        let q = self.query();
        let c = q.table::<Carrier>().get(Id::from_uuid(id))?.clone();
        carrier_labels(&q, c.surface)
            .into_iter()
            .find(|(x, _)| *x == c.id)
            .map(|(_, l)| ew_derive::text::carrier_label(l))
    }

    /// The Surface row's choices: the project's mounting surfaces as `(surface, words)`, in the row's
    /// order, the words a text the window renders in its language ("-UC1 door"); choosing one commits its ID.
    pub fn surface_choices(&self) -> Vec<(Uuid, crate::Text)> {
        surfaces_in_order(&self.query())
            .into_iter()
            .map(|(id, w)| (id.as_uuid(), w))
            .collect()
    }

    /// The address profiles at hand as `(reference, name)`: the Address profile row's choices, each shown by
    /// its name with its reference as the secondary line; choosing one commits its reference.
    pub fn profile_choices(&self) -> Vec<(String, String)> {
        let q = self.query();
        let copies = q.plc_profiles();
        ew_derive::profiles_at_hand(copies.iter().map(|(_, c)| &**c))
            .iter()
            .map(|p| (p.reference(), p.label.clone()))
            .collect()
    }

    /// The mountable devices without a location and without a placement (`ew_derive::layout::unlocated`), by tag.
    pub fn unlocated_devices(&self) -> Vec<Uuid> {
        ew_derive::layout::unlocated(&self.query())
            .into_iter()
            .map(|d| d.as_uuid())
            .collect()
    }

    /// The devices drawn on a wiring page without a location, whatever their part says of mounting, each with whether it
    /// seems to stand outside the cabinet (`ew_derive::layout::unlocated_drawn`), by tag.
    pub fn unlocated_drawn_devices(&self) -> Vec<(Uuid, bool)> {
        ew_derive::layout::unlocated_drawn(&self.query())
            .into_iter()
            .map(|(d, field)| (d.as_uuid(), field))
            .collect()
    }

    /// The devices Auto-fill rail lists for a rail of the mounting surface `surface`, each with why it does not go on a
    /// rail, in words with what to do, and whether it seems to stand outside the cabinet
    /// (`ew_derive::layout::fill_candidates`): its layout space's unplaced devices, then the devices without a location.
    /// Empty for a surface the project does not hold.
    pub fn fill_candidates(&self, surface: Uuid) -> Vec<(Uuid, Option<crate::Text>, bool)> {
        use ew_derive::layout::NotOnRail;
        let q = self.query();
        let why = |not: NotOnRail| match not {
            NotOnRail::NoPart => text!("fill-not-no-part"),
            NotOnRail::NotStated(part) => text!("fill-not-stated", ew_derive::printed_number(&q, &part)),
            NotOnRail::Otherwise(kind) => text!("fill-not-otherwise", ew_derive::text::mount_kind(&kind)),
        };
        let space = q
            .table::<MountingSurface>()
            .get(Id::from_uuid(surface))
            .and_then(|s| q.table::<Enclosure>().get(s.enclosure))
            .map(|e| e.space);
        space.map_or_else(Vec::new, |space| {
            ew_derive::layout::fill_candidates(&q, space)
                .into_iter()
                .map(|(d, not, outside)| (d.as_uuid(), not.map(why), outside))
                .collect()
        })
    }

    /// The project's locations (the structure nodes of the location aspect) as `(node, +code path)`, in the one order
    /// of the structure ([`Self::structure_nodes`]).
    pub fn layout_locations(&self) -> Vec<(Uuid, String)> {
        let q = self.query();
        self.structure_nodes(Aspect::Location)
            .into_iter()
            .map(|n| (n.id, ew_derive::layout::location_text(&q, Id::from_uuid(n.id))))
            .filter(|(_, code)| !code.is_empty())
            .collect()
    }

    /// The location Create enclosure proposes, opened on the page `page`; `None` where the person chooses between
    /// several with an enclosure, or no location is left but a supply's
    /// (`ew_derive::layout::proposed_cabinet_location`).
    pub fn proposed_cabinet_location(&self, page: Option<Uuid>) -> Option<Uuid> {
        ew_derive::layout::proposed_cabinet_location(&self.query(), page.map(Id::from_uuid))
            .map(|l| l.as_uuid())
    }

    /// The location Set location… proposes for the devices outside the cabinet: of those outside every cabinet the one
    /// most devices on the wiring pages have, never a supply's (`ew_derive::layout::proposed_field_location`).
    pub fn proposed_field_location(&self) -> Option<Uuid> {
        ew_derive::layout::proposed_field_location(&self.query()).map(|l| l.as_uuid())
    }

    /// Whether the location `location` is one a supply comes from (`ew_derive::layout::supply_locations`).
    pub fn is_supply_location(&self, location: Uuid) -> bool {
        ew_derive::layout::supply_locations(&self.query()).contains(&Id::from_uuid(location))
    }

    /// Whether the cabinet at the location `cabinet` holds the location `location` (`ew_derive::layout::cabinet_of`):
    /// itself, or one under it without a layout of its own.
    pub fn cabinet_holds(&self, cabinet: Uuid, location: Uuid) -> bool {
        ew_derive::layout::cabinet_of(&self.query(), Id::from_uuid(location)) == Some(Id::from_uuid(cabinet))
    }

    /// The project's layout spaces as `(space id, display name, location node id)`, ordered by name then ID.
    pub fn layout_spaces(&self) -> Vec<(Uuid, String, Option<Uuid>)> {
        let q = self.query();
        let mut out: Vec<(Uuid, String, Option<Uuid>)> = q
            .table::<LayoutSpace>()
            .iter()
            .map(|(id, space)| {
                (
                    id.as_uuid(),
                    ew_derive::layout::cabinet_name(&q, id),
                    Some(space.location.as_uuid()),
                )
            })
            .collect();
        out.sort_by(|a, b| ew_mltext::natural_cmp(&a.1, &b.1).then(a.0.cmp(&b.0)));
        out
    }

    /// The enclosures of the project's locations as `(location node, enclosure tag, its mounting plate, the part copy
    /// of its device)`, in [`Self::layout_locations`]' order: what the Create enclosure dialog offers to draw on a
    /// layout page, with the part it has. An enclosure without a mounting plate is left out: there is nothing to draw.
    pub fn location_enclosures(&self) -> Vec<(Uuid, String, Uuid, Option<Uuid>)> {
        let q = self.query();
        self.layout_locations()
            .into_iter()
            .filter_map(|(location, _)| {
                let space = q
                    .table::<LayoutSpace>()
                    .iter()
                    .find(|(_, s)| s.location.as_uuid() == location)
                    .map(|(id, _)| id)?;
                let (enclosure, e) = q.table::<Enclosure>().iter().find(|(_, e)| e.space == space)?;
                let surface = ew_derive::layout::surfaces(&q, enclosure)
                    .into_iter()
                    .find(|f| f.kind == ew_schema::SurfaceKind::Plate)?
                    .record?;
                let tag = q
                    .try_get::<DeviceTag>(e.device)
                    .ok()
                    .and_then(|t| t.as_ref().as_ref().map(|t| t.short()))
                    .unwrap_or_default();
                let part = (q.devices().get(e.device))
                    .and_then(|d| d.own_part())
                    .map(|u| u.part.copy.as_uuid());
                Some((location, tag, surface.as_uuid(), part))
            })
            .collect()
    }

    /// The command that gives the page `to` the structure of the page `from` (a surface's new page takes its plate's
    /// page's location, doc 12 §3.8): the nodes `from` stands in, its section's included (`ew_derive::page_assignment`);
    /// normaliser `page_slots` drops what `to`'s section gives. `None` where `from` stands in no node or a page is
    /// missing.
    pub fn page_structure_from(&self, from: Uuid, to: Uuid) -> Option<AnyCommand> {
        let q = self.query();
        q.pages().get(Id::from_uuid(from))?;
        q.pages().get(Id::from_uuid(to))?;
        let structure = &ew_derive::page_assignment(&q, Id::from_uuid(from));
        if structure.is_empty() {
            return None;
        }
        AnyCommand::of(&SetFields {
            kind: KindName::Page,
            targets: vec![Id::from_uuid(to)],
            path: "structure".to_owned(),
            value: serde_json::to_value(structure).ok()?,
            copies: Vec::new(),
        })
        .ok()
    }

    /// The location and function nodes the page `page` stands in (its own or its section's, `ew_derive::PageStructure`),
    /// for the Create enclosure dialog's defaults and the enclosure device's function ("the focused page's function").
    pub fn page_structure(&self, page: Uuid) -> (Option<Uuid>, Option<Uuid>) {
        let s = self.query().get::<ew_derive::PageStructure>(Id::from_uuid(page));
        let node = |a: Aspect| s.node(a).map(|n| n.as_uuid());
        (node(Aspect::Location), node(Aspect::Function))
    }

    /// The command that gives the panel page `page` the whole sheet, as a new view takes it (doc 12 §5.1):
    /// `page.surface_view.set` of its view at the fitting scale, its enclosure centred in the frame's drawing area, its
    /// labels kept; it changes the datum and the scale, never a stored pose. `None` for a page without a view or a frame
    /// grid, and for a page that draws so already.
    pub fn sheet_fit(&self, page: Uuid) -> Option<SetSurfaceView> {
        let q = self.query();
        let id: Id<Page> = Id::from_uuid(page);
        let drawn = q.pages().get(id)?.scale.clone();
        let view = q.get::<PageSurfaceView>(id).as_ref().clone()?;
        let n = page_fitting_scale(&q, id, view.surface)?;
        let (x, y) = centred_datum(&q, id, view.surface, &Scale::OneTo(n))?;
        if drawn == Scale::OneTo(n) && (view.projection.datum.x.0, view.projection.datum.y.0) == (x, y) {
            return None;
        }
        let mode = match view.mode {
            LabelMode::Abbreviated => LabelModeParam::Abbreviated,
            LabelMode::Full => LabelModeParam::Full,
        };
        Some(SetSurfaceView {
            page: id,
            surface: view.surface,
            datum_at: Pt2::new(Nm(x), Nm(y)),
            label_mode: mode,
            labels: None,
            scale: Some(Scale::OneTo(n)),
        })
    }
}

/// What a single gland dropped on a surface snaps to (doc 12 §3.9, [`Session::gland_snap_of`]): the glands placed there
/// already, each with its centre in the surface frame and the nut of the gland its hole takes, the dropped gland's nut
/// and the workshop's web between holes. The tool that floats the gland's outline holds it, so that the outline stands
/// where the drop puts it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GlandSnap {
    placed: Vec<((i128, i128), ew_units::Nm)>,
    nut: ew_units::Nm,
    web: ew_units::Nm,
}

impl GlandSnap {
    /// Where the gland dropped at `at` (the surface frame) goes beside a row placed already, at an end of it at the
    /// pitch of the two nuts and the web; `None` where the drop is beside none ([`ew_derive::layout::gland_snap`]).
    pub fn snap(&self, at: (i128, i128)) -> Option<(i128, i128)> {
        ew_derive::layout::gland_snap(&self.placed, self.nut, self.web, at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn millimetres_read_with_either_separator_and_an_optional_unit() {
        let mm = |t| read_mm(t, None).ok();
        assert_eq!(mm("158"), Some(158_000_000));
        assert_eq!(mm(" 158.5 mm"), Some(158_500_000));
        assert_eq!(mm("158,5"), Some(158_500_000));
        assert_eq!(mm("-2.25"), Some(-2_250_000));
        assert_eq!(mm("0.000001"), Some(1));
        assert_eq!(mm("0.0000001"), None, "more than six fraction digits");
        assert_eq!(mm("12a"), None);
        assert_eq!(mm(""), None);
        assert_eq!(mm("99999999999"), None, "bounded");
        assert_eq!(parse_bool("Yes"), Some(true));
        assert_eq!(parse_bool("off"), Some(false));
        assert_eq!(parse_bool("maybe"), None);
    }

    /// The one reader of a typed number (the layout's fields, Properties, a cable's length, an angle): a length with its
    /// unit `mm`, `cm` or `m`, to the nanometre, bounded by the exact JSON integers; a number that reads two ways to who
    /// typed it is refused, whatever it is a number of.
    #[test]
    fn a_length_is_read_with_its_unit_to_the_nanometre() {
        let mm = |t| read_mm(t, None).ok();
        assert_eq!(mm("2 m"), Some(2_000_000_000));
        assert_eq!(mm("35 cm"), Some(350_000_000));
        assert_eq!(mm("0,000000001 m"), Some(1));
        assert_eq!(mm("0.0000000001 m"), None, "below the nanometre");
        assert_eq!(mm("9007199254 mm"), Some(9_007_199_254_000_000));
        assert_eq!(mm("9007199255 mm"), None, "past the exact JSON integers");
        assert_eq!(read_metres("1.5", Some(false)), Ok(1_500_000_000));
        assert_eq!(read_metres("350 mm", Some(false)), Ok(350_000_000));
        assert_eq!(read_degrees("22,5\u{b0}", Some(true)), Ok(22_500_000));
        assert_eq!(read_degrees("1e2", None), Err(TypedRefusal::Unread));
        assert_eq!(read_degrees("5 mm", None), Err(TypedRefusal::Unread));
        // The mark of who typed it is the decimal mark; the other, before three digits, can mean both numbers.
        type Reader = fn(&str, Option<bool>) -> Result<i128, TypedRefusal>;
        let readers: [(Reader, &str); 3] = [(read_mm, ""), (read_metres, ""), (read_degrees, "\u{b0}")];
        for (read, unit) in readers {
            for (comma, own, other) in [(false, "1.000", "1,000"), (true, "1,000", "1.000")] {
                let own = read(&format!("{own}{unit}"), Some(comma));
                assert!(own.is_ok(), "{own:?}");
                let other = read(&format!("{other}{unit}"), Some(comma));
                assert!(matches!(other, Err(TypedRefusal::TwoWays(_))), "{other:?}");
            }
        }
    }

    /// Two untagged enclosures both read "plate"; the one a page shows first is "plate (1)", the other, which
    /// no page shows, "plate (2)", though its ID sorts first; a lone word stays as it is.
    #[test]
    fn alike_words_gain_their_ordinal_in_page_order() {
        let id = |n| Id::<MountingSurface>::from_uuid(Uuid::from_u128(n));
        let (a, b, c) = (id(1), id(2), id(3));
        let mut words = vec![
            (a, "plate".to_owned()),
            (b, "plate".to_owned()),
            (c, "-UC1 plate".to_owned()),
        ];
        assert!(has_alike(&words));
        number_alike(&mut words, |id| (id == b).then_some(4));
        assert_eq!(
            words,
            [
                (a, "plate (2)".to_owned()),
                (b, "plate (1)".to_owned()),
                (c, "-UC1 plate".to_owned()),
            ]
        );
        assert!(!has_alike(&words));
    }
}
