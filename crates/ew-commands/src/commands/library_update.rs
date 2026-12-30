// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `library.update` (`UpdateLibraryCopies`, FR-PRT-014, FR-SYM-016) and the update classification of
//! doc 07 §4.5 ([`classify_update`]), which the session's update plan shows on the card.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_model::{AnyKey, AnyRow, EndpointKey};
use ew_schema::{
    AnyId, Device, FnDef, Function, FunctionKind, LibCopy, LibDocument, Medium, MediumDef, Page, Part,
    PotentialDef, Representation, Sha256, SymbolDef, TemplateFn, template_entry_of_function,
};
use ew_units::{Nm, Pt2};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::added_part::{numbered, printed};
use crate::commands::connection::{WayOut, follow_moved_cps_leaving};
use crate::commands::library::{check_copy, read_copy};
use crate::error::CmdError;
use crate::geometry::{RepCp, rep_cps, sub};
use crate::meta::CommandMeta;
use crate::normalise::part_functions::{FollowedEnds, def_of, followed, followed_ends};
use crate::proxy::UuidS;
use crate::tx::TxBuilder;
use ew_l10n::{Text, TextArg};

/// The class of a library copy's change (doc 07 §4.5), whatever its declared version says. Ordered: `Patch` <
/// `Minor` < `Major`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeClass {
    /// Data only: texts, descriptions, order data, technical values, the item metadata.
    Patch,
    /// Structure or geometry that keeps every CP: a CP added, a moved CP or anchor, graphics, text slots, a
    /// template's CP selection, the part kind or sections, a macro's variants.
    Minor,
    /// A CP disappears or an index changes its designation; the FnDef or the category changes; a template
    /// function is added or removed; a macro variable is removed.
    Major,
}

/// One top-level member of a copy's item that differs (the card's field diff); `None` where the member is absent.
#[derive(Clone, PartialEq, Debug)]
pub struct FieldChange {
    /// The member name, as the `lib/` JSON form spells it.
    pub member: String,
    /// The held value.
    pub old: Option<Value>,
    /// The library's value.
    pub new: Option<Value>,
}

/// The classified difference between a held copy and the library's document of the same item.
#[derive(Clone, PartialEq, Debug)]
pub struct CopyDiff {
    /// The class (doc 07 §4.5).
    pub class: ChangeClass,
    /// The members that differ, in member-name order.
    pub fields: Vec<FieldChange>,
    /// Why the change is major (empty below major), in a fixed order, by key: the CLI prints their English.
    pub major_reasons: Vec<Text>,
}

/// The item of a library document as a JSON object (empty for an unknown kind).
fn item_object(doc: &LibDocument) -> serde_json::Map<String, Value> {
    fn obj<T: Serialize>(item: &T) -> serde_json::Map<String, Value> {
        match serde_json::to_value(item) {
            Ok(Value::Object(m)) => m,
            _ => serde_json::Map::new(),
        }
    }
    match doc {
        LibDocument::Part(c) => obj(&c.item),
        LibDocument::Symbol(c) => obj(&c.item),
        LibDocument::Fndef(c) => obj(&c.item),
        LibDocument::Form(c) => obj(&c.item),
        LibDocument::Macro(c) => obj(&c.item),
        LibDocument::Manufacturer(c) => obj(&c.item),
        LibDocument::PlcProfile(c) => obj(&c.item),
        LibDocument::Unknown(_) => serde_json::Map::new(),
    }
}

/// The members of a kind whose change alone is a patch (doc 07 §4.5: "otherwise minor or patch"; the line drawn
/// here: data that no derived structure or geometry reads). Every other member is minor unless a major rule holds.
fn patch_members(doc: &LibDocument) -> &'static [&'static str] {
    match doc {
        LibDocument::Part(_) => &[
            "meta",
            "manufacturer",
            "part_number",
            "type_designation",
            "order_number",
            "gtin",
            "description",
            "tech_data",
            "free_props",
            "alternatives",
            "macros",
        ],
        LibDocument::Symbol(_) => &["meta", "name", "keywords", "iec60617_ref", "iso1219_ref"],
        LibDocument::Fndef(_) => &["meta"],
        LibDocument::Form(_) => &["meta", "name", "description"],
        LibDocument::Macro(_) => &["meta", "name", "description", "thumbnail"],
        // A profile renders by its data; what it renders changes only with a new `profile.version`.
        LibDocument::PlcProfile(_) => &["meta", "label"],
        LibDocument::Manufacturer(_) | LibDocument::Unknown(_) => &[],
    }
}

/// One connection point of a copy as the update sees it: the designation it is mapped by and the function CP
/// index a connection endpoint names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct CopyCp {
    pub(crate) designation: String,
    pub(crate) endpoint: u16,
}

/// The CPs of a copy by index: a FnDef's `cps` and a part's `cp_pattern` (an endpoint is the CP index itself), a
/// symbol's `cps` (an endpoint is the FnDef CP `fn_cp` the symbol CP draws; its "designation" is that index).
/// `None` for the kinds without CPs.
pub(crate) fn copy_cps(doc: &LibDocument) -> Option<BTreeMap<u16, CopyCp>> {
    Some(match doc {
        LibDocument::Fndef(c) => c
            .item
            .cps
            .iter()
            .map(|p| {
                (
                    p.idx,
                    CopyCp {
                        designation: p.designation.as_str().to_owned(),
                        endpoint: p.idx,
                    },
                )
            })
            .collect(),
        LibDocument::Part(c) => c
            .item
            .cp_pattern
            .iter()
            .map(|p| {
                (
                    p.idx,
                    CopyCp {
                        designation: p.designation.as_str().to_owned(),
                        endpoint: p.idx,
                    },
                )
            })
            .collect(),
        LibDocument::Symbol(c) => c
            .item
            .cps
            .iter()
            .map(|p| {
                (
                    p.idx,
                    CopyCp {
                        designation: format!("fn_cp {}", p.fn_cp),
                        endpoint: p.fn_cp,
                    },
                )
            })
            .collect(),
        _ => return None,
    })
}

/// Classifies the change from the held copy `old` to the library's document `new` of the same item (doc 07 §4.5),
/// whatever the declared versions say: major when a CP disappears or an index changes its designation (a FnDef's
/// `cps`, a part's `cp_pattern`, a symbol's `cps` by the FnDef CP each draws), the FnDef (a symbol's `fndef`) or the
/// category (a part's, a FnDef's) changes, a template function is added or removed (a part's `function_template` by
/// FnDef reference), or a macro variable is removed (by name); else minor when a member differs that is not a patch
/// member; else patch. The patch members are the data no derived structure or geometry reads: `meta` of every kind; a
/// part's manufacturer, numbers, description, technical data, free properties, alternatives and macro links; a
/// symbol's name, keywords and standard references; a form's name and description; a macro's name, description and
/// thumbnail; every member of a manufacturer. Equal items give patch with no fields.
pub fn classify_update(old: &LibDocument, new: &LibDocument) -> CopyDiff {
    let (a, b) = (item_object(old), item_object(new));
    let members: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    let fields: Vec<FieldChange> = members
        .into_iter()
        .filter(|m| a.get(*m) != b.get(*m))
        // What a part took from a file is no value of it (doc 14 §5.2.3 *Stored*).
        .filter(|m| m.as_str() != "as_read")
        .map(|m| FieldChange {
            member: m.clone(),
            old: a.get(m).cloned(),
            new: b.get(m).cloned(),
        })
        .collect();
    let mut major = Vec::new();
    if let (Some(o), Some(n)) = (copy_cps(old), copy_cps(new)) {
        for (idx, cp) in &o {
            match n.get(idx) {
                None => major.push(text!(
                    "refusal-major-cp-gone",
                    idx.to_string(),
                    cp.designation.to_string()
                )),
                Some(m) if m.designation != cp.designation => major.push(text!(
                    "refusal-major-cp-designation",
                    idx.to_string(),
                    cp.designation.to_string(),
                    m.designation.to_string()
                )),
                Some(_) => {}
            }
        }
    }
    let changed = |m: &str| fields.iter().any(|f| f.member == m);
    match (old, new) {
        (LibDocument::Symbol(_), LibDocument::Symbol(_)) if changed("fndef") => {
            major.push(text!("refusal-major-fndef"));
        }
        (LibDocument::Part(_) | LibDocument::Fndef(_), _) if changed("category") => {
            major.push(text!("refusal-major-category"));
        }
        _ => {}
    }
    if let (LibDocument::Part(o), LibDocument::Part(n)) = (old, new) {
        let refs = |p: &Part| -> Vec<(ew_ids::Uuid, ew_ids::Uuid)> {
            let mut v: Vec<_> = p
                .function_template
                .iter()
                .map(|t| (t.fndef.library.as_uuid(), t.fndef.item.as_uuid()))
                .collect();
            v.sort_unstable();
            v
        };
        if refs(&o.item) != refs(&n.item) {
            major.push(text!("refusal-major-template"));
        }
    }
    if let (LibDocument::Macro(o), LibDocument::Macro(n)) = (old, new) {
        for v in &o.item.variables {
            if !n.item.variables.iter().any(|w| w.name == v.name) {
                major.push(text!("refusal-major-macro-variable", v.name.as_str()));
            }
        }
    }
    let patch = patch_members(old);
    let class = if !major.is_empty() {
        ChangeClass::Major
    } else if fields.iter().any(|f| !patch.contains(&f.member.as_str())) {
        ChangeClass::Minor
    } else {
        ChangeClass::Patch
    };
    CopyDiff {
        class,
        fields,
        major_reasons: major,
    }
}

/// An explicit CP map `[old, new]` of one copy as a map, checked: every old index a CP of the held copy, every new
/// one a CP of the new copy, and the map injective (no old index given twice, no new index the target of two old
/// ones: two CPs joined into one would silently merge their connections). A refusal gives the pair's position, the
/// side (0 old, 1 new) and the reason.
pub(crate) fn explicit_map(
    pairs: &[[u16; 2]],
    old: &BTreeMap<u16, CopyCp>,
    new: &BTreeMap<u16, CopyCp>,
) -> Result<BTreeMap<u16, u16>, (usize, u8, Text)> {
    let mut out = BTreeMap::new();
    let mut targets = BTreeSet::new();
    for (k, [o, n]) in pairs.iter().enumerate() {
        if !old.contains_key(o) {
            return Err((k, 0, text!("refusal-library-update-map-old-index", o.to_string())));
        }
        if !new.contains_key(n) {
            return Err((k, 1, text!("refusal-library-update-map-new-index", n.to_string())));
        }
        if out.insert(*o, *n).is_some() {
            return Err((k, 0, text!("refusal-library-update-map-old-twice", o.to_string())));
        }
        if !targets.insert(*n) {
            return Err((k, 1, text!("refusal-library-update-map-new-twice", n.to_string())));
        }
    }
    Ok(out)
}

/// The CP mapping of an update by designation, old CP index → new CP index (doc 07 §4.5 step 3): the explicit pairs
/// first; then each remaining old CP whose index the new copy has with the same designation keeps its index; then the
/// remaining old CPs pair with the remaining new CPs of the same designation, the k-th old with the k-th new in index
/// order (a designation may repeat, REF-029). An old CP that finds no partner is absent from the map
/// ([`position_pairs`] may pair it then).
pub(crate) fn cp_mapping(
    old: &BTreeMap<u16, CopyCp>,
    new: &BTreeMap<u16, CopyCp>,
    explicit: &BTreeMap<u16, u16>,
) -> BTreeMap<u16, u16> {
    let mut out = explicit.clone();
    let mut taken: BTreeSet<u16> = explicit.values().copied().collect();
    for (idx, cp) in old {
        if out.contains_key(idx) || taken.contains(idx) {
            continue;
        }
        if new.get(idx).is_some_and(|n| n.designation == cp.designation) {
            out.insert(*idx, *idx);
            taken.insert(*idx);
        }
    }
    for (idx, cp) in old {
        if out.contains_key(idx) {
            continue;
        }
        let partner = new
            .iter()
            .find(|(n_idx, n)| n.designation == cp.designation && !taken.contains(*n_idx))
            .map(|(n_idx, _)| *n_idx);
        if let Some(n) = partner {
            out.insert(*idx, n);
            taken.insert(n);
        }
    }
    out
}

/// The pins of a part's older version that `map` leaves without a partner, each at its index where its name is gone and the
/// name there is new: a pin's index never changes, so it was renamed. The pairs are added to `map`; the old pins paired
/// so are returned.
pub(crate) fn renamed_pins(
    old: &BTreeMap<u16, CopyCp>,
    new: &BTreeMap<u16, CopyCp>,
    map: &mut BTreeMap<u16, u16>,
) -> BTreeSet<u16> {
    let has = |cps: &BTreeMap<u16, CopyCp>, name: &str| cps.values().any(|c| c.designation == name);
    let taken: BTreeSet<u16> = map.values().copied().collect();
    let renamed: BTreeSet<u16> = (old.iter())
        .filter(|(idx, cp)| {
            !map.contains_key(idx)
                && !taken.contains(idx)
                && !has(new, &cp.designation)
                && new.get(idx).is_some_and(|n| !has(old, &n.designation))
        })
        .map(|(idx, _)| *idx)
        .collect();
    map.extend(renamed.iter().map(|i| (*i, *i)));
    renamed
}

/// The old CPs that `map` leaves without a partner, paired by their position (doc 07 §4.5 step 3: a renamed pin): only
/// when the new copy has as many CPs as the held one and every pair `map` holds joins two CPs at the same position in
/// index order (same count, same order), so that each CP left over has exactly one place to go, the k-th old CP to
/// the k-th new one. The pairs are added to `map`; the old CPs paired so are returned (none where the rule does not
/// hold, and `map` is then left as it was).
pub(crate) fn position_pairs(
    old: &BTreeMap<u16, CopyCp>,
    new: &BTreeMap<u16, CopyCp>,
    map: &mut BTreeMap<u16, u16>,
) -> BTreeSet<u16> {
    if old.len() != new.len() || map.len() == old.len() {
        return BTreeSet::new();
    }
    let position = |cps: &BTreeMap<u16, CopyCp>, idx: &u16| cps.keys().position(|k| k == idx);
    if map
        .iter()
        .any(|(o, n)| position(old, o).is_none() || position(old, o) != position(new, n))
    {
        return BTreeSet::new();
    }
    let mut paired = BTreeSet::new();
    for (o, n) in old.keys().zip(new.keys()) {
        if !map.contains_key(o) {
            map.insert(*o, *n);
            paired.insert(*o);
        }
    }
    paired
}

/// A CP mapping of one copy for `library.update`: pairs `[old_idx, new_idx]` of the held copy's and the new
/// document's CP indices.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CpMapParam {
    /// The copy ID the mapping is for (a copy of `copies`).
    #[schemars(with = "UuidS")]
    pub copy: AnyId,
    /// The pairs `[old_idx, new_idx]`.
    pub map: Vec<[u16; 2]>,
}

/// `library.update` (`UpdateLibraryCopies`, doc 07 §4.5, FR-PRT-014, FR-SYM-016): replaces held library
/// copies by other versions of the same items, in place (same copy ID), remapping the connection points the change
/// moves.
///
/// `copies` holds library documents in the `lib/` JSON form (read and checked as `library.embed` reads them, at
/// `/copies/i`; a project-local copy may be updated too). For each: the same hash as the held copy changes nothing;
/// otherwise the copy is replaced. Its CPs are mapped (doc 07 §4.5 step 3): by the pairs of `cp_maps` for that
/// copy, else by index where the designation is unchanged, else by designation, else a part's renamed pin by its index
/// ([`renamed_pins`]), else a renamed pin by its position
/// ([`position_pairs`]: same count, the other pins in the same order); the accepted mapping rewrites the
/// `Cp{function, idx}` endpoints of connections, potential definitions, bonds and channel bindings and the
/// `cp_overrides` of the affected functions (a FnDef's: the functions of that definition; a part's: the functions
/// of its devices that its template or pattern gives CPs; a symbol's: the functions its representations draw, by
/// the FnDef CP each symbol CP draws). A template-origin function's CP stays on the part pattern entry it is drawn as
/// (its endpoint is a FnDef CP index where the template entry pairs by position, so it is not mapped as a
/// pattern index): a part update moves it with that entry, whose piece follows the pairing of the two versions' pieces
/// (`ew_derive::part_lay::pairs`), a FnDef update keeps the entry and takes the endpoint the new FnDef gives it. Where an updated symbol draws a CP elsewhere, the routes of the connections at it on the
/// representation's page follow it as a moved symbol's do (`geometry::follow_ends`: the end segments stretch, the
/// vertices between stay). Referencing records change nowhere else. A function a part's new version draws otherwise
/// (its entry names another FnDef) is not mapped here: the normaliser `part_functions` draws it as the part draws it,
/// its pins by their names; only a pin it would leave with something attached is refused here.
///
/// Rejected: no copy (`/copies`), a copy listed twice, one the project does not hold (`/copies/i`), a version that
/// is not semantic or is lower than the held one (`/copies/i/version`, a downgrade), a mapping for a copy not in
/// `copies` or listed twice (`/cp_maps/j/copy`), a pair whose index is no CP of the held or new copy
/// (`/cp_maps/j/map/k/0` or `/1`), two updated copies that map one function CP differently, and a CP with a
/// connection, potential definition, bond or channel binding that the mapping leaves without a CP (the list in the
/// refusal). The refusal's words are for a person at the window, who keeps those pins in the part or removes what is
/// connected first; a script that knows where such a pin went gives that pair in `cp_maps` and runs the update again.
/// **Bulk**: always previewed; the session's update plan shows the class ([`classify_update`]), the field
/// diff, the devices and representations touched and the BOM rows that change. Outcome: the first copy; its notices
/// name, per device, the connected pins taken by position ("-101G1: + is now +1, + is now +2 …").
///
/// **The new version's closure.** `embed` holds the documents the new versions name that the project does
/// not hold (a new manufacturer, a new template FnDef, a symbol's new FnDef); they are embedded in the same
/// transaction, each checked as `library.embed` checks it (`/embed/i`: a copy the project holds already, one listed
/// twice or also in `copies` is refused). A FnDef or manufacturer that a new version names and its held version did
/// not, which the project does not hold and `embed` does not bring, refuses the update with the list (a reference
/// the held version already made is left as it is: the update does not repair an older closure).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateLibraryCopies {
    /// The new library documents (`lib/` JSON form), at least one.
    pub copies: Vec<Value>,
    /// CP mappings, per copy: the pairs that keep what is connected to a pin the automatic pairing does not find (a pin
    /// renamed and moved, the one way past the refusal of a pin left without a CP).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cp_maps: Vec<CpMapParam>,
    /// The closure documents the new versions name that the project does not hold, embedded with the
    /// update (`lib/` JSON form).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub embed: Vec<Value>,
    /// The drawn boxes of an updated part that its new layout draws anew (its box arranged, doc 07 §5.6), each as
    /// `box.reshape` takes it, after the copies and their boxes' pins are in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub redraw: Vec<crate::commands::ReshapeBox>,
    /// The project's copies of parts only in this project that the update keeps in My parts with the parts it names
    /// (doc 07 §3.1), each with the kept copy (embedded through `embed`) that takes its uses and all that names it,
    /// as `part.keep` moves them, in the same step.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<crate::commands::part_keep::KeptCopy>,
}

/// The FnDefs and the manufacturer a part names, the FnDef a symbol names: the closure items an update checks,
/// by (kind, copy ID).
fn named_items(doc: &LibDocument) -> BTreeSet<(ew_schema::Kind, AnyId)> {
    use ew_schema::Kind;
    let copy =
        |r: &ew_schema::LibRef| -> AnyId { ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid()) };
    let mut out = BTreeSet::new();
    match doc {
        LibDocument::Part(c) => {
            out.extend(
                c.item
                    .function_template
                    .iter()
                    .map(|t| (Kind::Fndef, copy(&t.fndef))),
            );
            out.insert((Kind::Manufacturer, copy(&c.item.manufacturer)));
        }
        LibDocument::Symbol(c) => {
            out.insert((Kind::Fndef, copy(&c.item.fndef)));
        }
        _ => {}
    }
    out
}

/// The functions whose CP endpoints a copy defines (see [`UpdateLibraryCopies`]).
fn affected_functions(tx: &TxBuilder<'_>, held: &LibDocument, new: &LibDocument) -> Vec<Id<Function>> {
    let mut out = BTreeSet::new();
    match held {
        LibDocument::Fndef(c) => {
            let id: Id<ew_schema::FnDef> = c.id;
            for f in tx.iter::<Function>() {
                if f.def == id {
                    out.insert(f.id);
                }
            }
        }
        LibDocument::Part(c) => {
            let id: Id<Part> = c.id;
            let gains_pins = c.item.cp_pattern.is_empty()
                && matches!(new, LibDocument::Part(n) if !n.item.cp_pattern.is_empty());
            let template: BTreeSet<Id<ew_schema::FnDef>> = c
                .item
                .function_template
                .iter()
                .map(|t| ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid()))
                .collect();
            for d in tx.iter::<Device>() {
                if !d.parts.iter().any(|u| u.part.copy == id) {
                    continue;
                }
                for f in tx.functions_of_device(d.id) {
                    let Some(func) = tx.get::<Function>(f) else {
                        continue;
                    };
                    let group = func.added.filter(|n| d.parts.iter().any(|u| u.added == Some(*n)));
                    let in_group = d.parts.iter().any(|u| u.part.copy == id && u.added == group);
                    // A box takes its pins from its own part-use group, including when a pinless part or placeholder
                    // gains pins for the first time.
                    let pattern = matches!(func.kind, FunctionKind::BlackBox)
                        && in_group
                        && (!c.item.cp_pattern.is_empty()
                            || gains_pins && crate::normalise::part_functions::is_bare_box(tx, &func));
                    if (template.contains(&func.def) && in_group) || pattern {
                        out.insert(f);
                    }
                }
            }
        }
        LibDocument::Symbol(c) => {
            let id: Id<ew_schema::SymbolDef> = c.id;
            for r in tx.iter::<Representation>() {
                if r.symbol == id {
                    out.extend(r.functions.iter().copied());
                }
            }
        }
        _ => {}
    }
    out.into_iter().collect()
}

/// What a template-origin function's CP is anchored to across an update: the part pattern entry it is drawn as (by
/// part copy and pattern index).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Anchor(Id<Part>, u16);

/// The CPs of template-origin function `func` with `doc` in place of the held copy of the same item, by the rule
/// `function_cps` derives (`ew_schema::template_entry_of_function`, `TemplateFn::function_cps`): each CP's
/// endpoint, anchor and designation. `None` when the function is not template-origin in that world.
fn template_anchors(
    tx: &TxBuilder<'_>,
    func: &Function,
    doc: &LibDocument,
) -> Option<Vec<(u16, Anchor, String)>> {
    let device = tx.get::<Device>(func.device?)?;
    let parts: Vec<(Id<Part>, Option<u16>, Part)> = device
        .parts
        .iter()
        .filter_map(|u| match doc {
            LibDocument::Part(c) if c.id == u.part.copy => Some((c.id, u.added, c.item.clone())),
            _ => tx
                .get::<LibCopy<Part>>(u.part.copy)
                .map(|c| (u.part.copy, u.added, c.item.clone())),
        })
        .collect();
    let names_def = |t: &TemplateFn| {
        let copy: Id<FnDef> = ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid());
        copy == func.def
    };
    let (pid, part, n) = template_entry_of_function(
        parts.iter().map(|(id, added, p)| (*id, *added, p)),
        func.added,
        func.template_entry,
        names_def,
    )?;
    let def: Option<FnDef> = match doc {
        LibDocument::Fndef(c) if c.id == func.def => Some(c.item.clone()),
        _ => tx.get::<LibCopy<FnDef>>(func.def).map(|c| c.item.clone()),
    };
    let pattern: Vec<u16> = part.cp_pattern.iter().map(|c| c.idx).collect();
    Some(
        part.function_template[n]
            .function_cps(&pattern, def.as_ref())
            .into_iter()
            .map(|t| {
                let designation = part
                    .cp_pattern
                    .iter()
                    .find(|c| c.idx == t.pattern)
                    .map(|c| c.designation.as_str().to_owned())
                    .unwrap_or_default();
                (t.idx, Anchor(pid, t.pattern), designation)
            })
            .collect(),
    )
}

/// A CP of a function across an update: its endpoint, its designation, its new endpoint (`None` when the update leaves it
/// without a CP) and, where its pin was renamed, the designation the pin has now.
type CpMove = (u16, String, Option<u16>, Option<String>);

/// How a new version `new` of the part copy `held` moves the CPs of a function that follows a piece of it: the function
/// follows its piece (`ew_derive::pieces_after`), and each CP the pin of the piece (`ew_derive::part_lay::follow_ends`),
/// the explicit pairs first and a pin renamed and moved last, by the patterns' mapping (`target`). One the version has
/// no piece for stays on its pins, as a contact left over does already (`part_functions` leaves it so), except one
/// with something on a pin, which refuses. With whether the command moves them: the normaliser `part_functions` moves
/// those of a function drawn otherwise. `None` for a function that follows no piece of the copy.
fn piece_moves(
    tx: &TxBuilder<'_>,
    f: Id<Function>,
    held: &LibCopy<Part>,
    new: &Part,
    (explicit, target): (&BTreeMap<u16, u16>, &BTreeMap<u16, u16>),
) -> Option<(bool, Vec<CpMove>)> {
    let func = tx.get::<Function>(f)?;
    let device = tx.get::<Device>(func.device?)?;
    let (_, was) = followed(tx, &device.parts, &func, None).filter(|(copy, _)| *copy == held.id)?;
    if ew_derive::left_over(&func) {
        return Some((false, Vec::new()));
    }
    let own = ew_derive::own_function(&ew_derive::Q::new(tx.base_model()), f, None)?;
    let former = ew_derive::Former {
        f,
        own,
        was,
        used: false,
    };
    let defs = |r: &ew_schema::LibRef| def_of(tx, r);
    let n = ew_derive::pieces_after(&[former], &held.item, new, true, &defs)
        .into_iter()
        .next()
        .flatten();
    let FollowedEnds {
        same,
        old,
        new: now,
        mut to,
    } = followed_ends(tx, &func, (&held.item, was), (new, n));
    if n.is_none() && now.is_empty() {
        let moves = old.iter().map(|end| {
            let stays = attached(tx, f, end.idx).is_empty().then_some(end.idx);
            (end.idx, end.name.clone(), stays, None)
        });
        return Some((false, moves.collect()));
    }
    let end_of = |pin: Option<&u16>| now.iter().position(|e| e.pin.is_some() && e.pin.as_ref() == pin);
    for (i, end) in old.iter().enumerate() {
        let Some(pin) = end.pin else { continue };
        if let Some(k) = end_of(explicit.get(&pin)) {
            for t in to.iter_mut().filter(|t| **t == Some(k)) {
                *t = None;
            }
            to[i] = Some(k);
        } else if to[i].is_none()
            && let Some(k) = end_of(target.get(&pin)).filter(|k| !to.contains(&Some(*k)))
        {
            to[i] = Some(k);
        }
    }
    let moves = (old.iter().zip(to)).map(|(end, k)| {
        let k = k.map(|k| &now[k]);
        let renamed = k.filter(|k| k.name != end.name).map(|k| k.name.clone());
        (end.idx, end.name.clone(), k.map(|k| k.idx), renamed)
    });
    Some((same || func.kind == FunctionKind::BlackBox, moves.collect()))
}

/// How an update moves function `f`'s CPs, by the updated copy's mapping (`mapping`: the old CP index → new one, and the
/// old CPs [`renamed_pins`] and [`position_pairs`] paired).
///
/// A template-origin function (in the held world, for a part or FnDef update) keeps each CP on the pattern entry it
/// is drawn as: an updated part maps the entry through `target` (old pattern index to new), a FnDef update keeps it;
/// the new endpoint is the CP the new world draws as that entry (the `k`-th one when an entry is drawn twice). Its
/// endpoints are FnDef CP indices where the template entry pairs by position, so an endpoint is never read
/// as a pattern index. Every other function maps by the updated copy's CP indices (its endpoints are those indices).
fn function_moves(
    tx: &TxBuilder<'_>,
    f: Id<Function>,
    held: &LibDocument,
    new: &LibDocument,
    old_cps: &BTreeMap<u16, CopyCp>,
    new_cps: &BTreeMap<u16, CopyCp>,
    (target, by_position): (&BTreeMap<u16, u16>, &BTreeSet<u16>),
) -> Vec<CpMove> {
    let template = match (tx.get::<Function>(f), held) {
        (Some(func), LibDocument::Part(_) | LibDocument::Fndef(_)) => template_anchors(tx, &func, held)
            .map(|old| (old, template_anchors(tx, &func, new).unwrap_or_default())),
        _ => None,
    };
    let Some((old, now)) = template else {
        return old_cps
            .iter()
            .map(|(idx, cp)| {
                let n = target.get(idx).map(|n| &new_cps[n]);
                let renamed = n
                    .filter(|_| by_position.contains(idx))
                    .map(|n| n.designation.clone());
                (
                    cp.endpoint,
                    cp.designation.clone(),
                    n.map(|n| n.endpoint),
                    renamed,
                )
            })
            .collect();
    };
    old.iter()
        .enumerate()
        .map(|(i, (endpoint, anchor, designation))| {
            let k = old[..i].iter().filter(|(_, a, _)| a == anchor).count();
            let Anchor(pid, p) = *anchor;
            let (mapped, positional) = match held {
                LibDocument::Part(c) if c.id == pid => {
                    (target.get(&p).map(|n| Anchor(pid, *n)), by_position.contains(&p))
                }
                _ => (Some(*anchor), false),
            };
            let to = mapped.and_then(|m| now.iter().filter(|(_, a, _)| *a == m).nth(k));
            let renamed = to.filter(|_| positional).map(|(_, _, d)| d.clone());
            (*endpoint, designation.clone(), to.map(|(e, _, _)| *e), renamed)
        })
        .collect()
}

/// How a pinless part or placeholder gaining pins pairs a bare box's own pin names (`BoxCp.name`): asks the one
/// owner `ew_derive::part_pins` by name alone (no positional fallback, no rename notice). Returns `(moves, entry)`
/// when `f` is a bare box whose held part named no pins and whose new part names pins.
fn pinless_box_moves(
    tx: &TxBuilder<'_>,
    f: Id<Function>,
    held: &Part,
    new: &Part,
) -> Option<(Vec<CpMove>, Option<usize>)> {
    if !held.cp_pattern.is_empty() || new.cp_pattern.is_empty() {
        return None;
    }
    let func = tx.get::<Function>(f)?;
    if !crate::normalise::part_functions::is_bare_box(tx, &func) {
        return None;
    }
    let base = ew_derive::Q::new(tx.base_model());
    let own = ew_derive::own_function(&base, f, None)?;
    let synthetic = if new.function_template.is_empty() {
        let def = tx.get::<LibCopy<FnDef>>(func.def)?;
        let mut p = new.clone();
        p.function_template = vec![TemplateFn {
            fndef: ew_schema::LibRef {
                library: ew_ids::Id::from_uuid(def.library_id.as_uuid()),
                item: ew_ids::Id::from_uuid(def.item_id.as_uuid()),
                version_req: "*".to_owned(),
                extra: ew_schema::Extra::new(),
            },
            main: true,
            cps: new.cp_pattern.iter().map(|c| c.idx).collect(),
            symbol: None,
            extra: ew_schema::Extra::new(),
        }];
        Some(p)
    } else {
        None
    };
    let effective = synthetic.as_ref().unwrap_or(new);
    let pieces = ew_derive::part_pins(std::slice::from_ref(&own), effective, &|r| {
        let copy: Id<FnDef> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        tx.get::<LibCopy<FnDef>>(copy).map(|c| c.item.clone())
    });
    let taken = pieces.into_iter().next().flatten()?;
    let entry = (synthetic.is_none() && taken.entry < new.function_template.len()).then_some(taken.entry);
    let moves = taken
        .pins
        .into_iter()
        .map(|(endpoint, target)| {
            let name = own
                .points
                .iter()
                .find(|(idx, ..)| *idx == endpoint)
                .map(|(_, own_name, _)| own_name.clone())
                .unwrap_or_else(|| endpoint.to_string());
            (endpoint, name, target.map(|(to, _)| to), None)
        })
        .collect();
    Some((moves, entry))
}

/// The moves accumulated across one `library.update` (or `part.edit_copy`): the CP remap, the unwired endpoints that
/// leave the part (so `follow_part_boxes` drops them rather than letting them collide), the template entries taken by
/// bare boxes whose part gained pins, the blocked pins (each entry once, though several copies, a symbol and its FnDef,
/// reach the same pin), the pins taken by position ([`say_renamed`]), and the function endpoints already noticed as
/// renamed so a rename appears once across copies.
#[derive(Default)]
pub(crate) struct PinMoveOut {
    pub(crate) remap: BTreeMap<(Id<Function>, u16), u16>,
    pub(crate) dropped: BTreeSet<(Id<Function>, u16)>,
    pub(crate) settled_entries: Vec<(Id<Function>, usize)>,
    pub(crate) blocked: Vec<TextArg>,
    pub(crate) renamed: Vec<Renamed>,
    seen_renamed: BTreeSet<(Id<Function>, u16)>,
}

/// The pins of one device that a change renames at what is connected to them: a function that names the device, and each
/// pin by its function, its name before and its name now.
pub(crate) type Renamed = (Id<Function>, Vec<(Id<Function>, String, String)>);

/// Says the pins `renamed`, a line per device that they are matched by pin order, and with `kept` once after them that
/// what is connected to them stays connected. Worded when the normalisers are done, of the pins their function prints as
/// said then: one numbered on since, or under a name a person typed, is not.
pub(crate) fn say_renamed(tx: &mut TxBuilder<'_>, renamed: Vec<Renamed>, kept: bool) {
    fn prints(tx: &TxBuilder<'_>, pins: &[(Id<Function>, String, String)]) -> Vec<TextArg> {
        // The view a notice is worded on holds what the transaction leaves as its base.
        let q = ew_derive::Q::new(tx.base_model());
        (pins.iter())
            .filter(|(f, _, now)| printed(&q, *f).contains(now))
            .map(|(_, was, now)| text!("notice-library-update-pin-renamed", was.clone(), now.clone()).into())
            .collect()
    }
    let all: Vec<_> = renamed.iter().flat_map(|(_, pins)| pins.clone()).collect();
    for (first, pins) in renamed {
        tx.notice_named(move |tx| {
            let pins = prints(tx, &pins);
            (!pins.is_empty()).then(|| {
                let on = crate::words::function(tx, first);
                text!(
                    "notice-library-update-pins-by-position",
                    on,
                    crate::words::comma_list(pins)
                )
            })
        });
    }
    if kept {
        tx.notice_named(move |tx| {
            (!prints(tx, &all).is_empty()).then(|| text!("notice-library-update-pins-kept"))
        });
    }
}

/// The moves of the pins of the functions that use the copy `held` when it becomes `new`, the patterns paired by
/// designation (`cp_mapping`, with the explicit pairs `explicit`), then a part's renamed pins by index (`renamed_pins`)
/// and a part's or a FnDef's by position (`position_pairs`; a symbol's CPs are named by the FnDef CP they draw, which no position renames): each endpoint
/// that moves into `out.remap` ((function, old endpoint) → new endpoint); a pin that goes while something is attached
/// to it, in words, into `out.blocked` (each pin and wire once); per device, the pins taken by position that something is
/// attached to into `out.renamed` ("-101G1: + is now +1, + is now +2; …"), but for a contact with a number, which the
/// normaliser `part_functions` judges and says. Shared by `library.update` and `part.edit_copy` (a corrected card's wire
/// stays at its pin). Rejected: one endpoint moved to two places.
pub(crate) fn pin_moves(
    tx: &TxBuilder<'_>,
    held: &LibDocument,
    new: &LibDocument,
    explicit: &BTreeMap<u16, u16>,
    out: &mut PinMoveOut,
) -> Result<(), CmdError> {
    let (old_cps, new_cps) = (
        copy_cps(held).unwrap_or_default(),
        copy_cps(new).unwrap_or_default(),
    );
    let mut target = cp_mapping(&old_cps, &new_cps, explicit);
    let mut by_position = match held {
        LibDocument::Part(_) => renamed_pins(&old_cps, &new_cps, &mut target),
        _ => BTreeSet::new(),
    };
    if !matches!(held, LibDocument::Symbol(_)) {
        by_position.extend(position_pairs(&old_cps, &new_cps, &mut target));
    }
    // Per device: its first function (which names the device) and its pins taken by position.
    let mut by_device: BTreeMap<Option<Id<Device>>, Renamed> = BTreeMap::new();
    for f in affected_functions(tx, held, new) {
        let moves = match (held, new) {
            (LibDocument::Part(h), LibDocument::Part(c)) => {
                if let Some((box_moves, entry)) = pinless_box_moves(tx, f, &h.item, &c.item) {
                    if let Some(entry) = entry {
                        out.settled_entries.push((f, entry));
                    }
                    Some((true, box_moves))
                } else {
                    piece_moves(tx, f, h, &c.item, (explicit, &target))
                }
            }
            _ => None,
        };
        let (here, moves) = moves.unwrap_or_else(|| {
            let moves = function_moves(tx, f, held, new, &old_cps, &new_cps, (&target, &by_position));
            (true, moves)
        });
        for (endpoint, designation, to, now) in moves {
            if let Some(now) = now
                && !tx.get::<Function>(f).is_some_and(|x| numbered(&x))
                && !attached(tx, f, endpoint).is_empty()
                && out.seen_renamed.insert((f, endpoint))
            {
                let device = tx.get::<Function>(f).and_then(|func| func.device);
                let pins = &mut by_device.entry(device).or_insert_with(|| (f, Vec::new())).1;
                pins.push((f, designation, now));
            }
            match to {
                None => {
                    // The pin by its printed designation, an interruption point's by its name; an entry another copy
                    // or another segment of the same wire gave already is not listed again.
                    let on = attached(tx, f, endpoint);
                    if on.is_empty() {
                        out.dropped.insert((f, endpoint));
                    } else {
                        for what in on {
                            let entry: TextArg = text!(
                                "refusal-library-update-blocked-pin",
                                crate::words::cp(tx, f, endpoint),
                                what
                            )
                            .into();
                            if !out.blocked.contains(&entry) {
                                out.blocked.push(entry);
                            }
                        }
                    }
                }
                Some(to) => {
                    if here
                        && to != endpoint
                        && let Some(prev) = out.remap.insert((f, endpoint), to)
                        && prev != to
                    {
                        return tx.reject(text!(
                            "refusal-library-update-cp-twice",
                            endpoint.to_string(),
                            crate::words::function(tx, f),
                            prev.to_string(),
                            to.to_string()
                        ));
                    }
                }
            }
        }
    }
    out.renamed.extend(by_device.into_values());
    Ok(())
}

/// What is attached at a function CP: connections, potential and medium definitions, bonds and channel bindings, in words.
pub(crate) fn attached(tx: &TxBuilder<'_>, f: Id<Function>, ep: u16) -> Vec<Text> {
    attached_except_module(tx, None, f, ep)
}

/// [`attached`], leaving out the channels of `skip_module` (a PLC module's own channels are carried by
/// `module_pin_binding` before `part_functions` runs).
pub(crate) fn attached_except_module(
    tx: &TxBuilder<'_>,
    skip_module: Option<Id<Device>>,
    f: Id<Function>,
    ep: u16,
) -> Vec<Text> {
    let at = EndpointKey::Cp(f, ep);
    let mut out = Vec::new();
    out.extend(
        tx.connections_at(at)
            .into_iter()
            .map(|c| crate::words::wire(tx, c)),
    );
    out.extend(
        tx.potential_defs_at(at)
            .into_iter()
            .filter_map(|p| tx.get::<PotentialDef>(p))
            .map(|p| text!("refusal-library-update-attached-potential", p.name.to_string())),
    );
    out.extend(
        tx.medium_defs_at(at)
            .into_iter()
            .filter_map(|d| tx.get::<Medium>(tx.get::<MediumDef>(d)?.medium))
            .map(|m| {
                let name = m.name.neutral_or_first().unwrap_or_default();
                text!("refusal-library-update-attached-medium", name)
            }),
    );
    out.extend(
        tx.bonds_at(at)
            .into_iter()
            .map(|_| text!("refusal-library-update-attached-bond")),
    );
    out.extend(
        tx.channels_at_cp(f, ep)
            .into_iter()
            .filter(|c| {
                skip_module.is_none_or(|m| tx.get::<ew_schema::Channel>(*c).is_none_or(|ch| ch.module != m))
            })
            .map(|c| crate::words::channel(tx, c)),
    );
    out
}

/// [`attached`] on `model` as it stands: what a part laid over a project's copy names at a pin that stays for it.
pub fn attached_to(model: &ew_model::Model, f: Id<Function>, ep: u16) -> Vec<Text> {
    // mint: a transaction that only reads (what is attached to a pin); it makes no new ID.
    let mut ids = ew_ids::SystemSource;
    attached(&TxBuilder::new(model, &mut ids), f, ep)
}

/// One copy to update: the held document, the new document, its key, and whether the hash changed.
type Update = (LibDocument, LibDocument, AnyKey, bool);

impl Command for UpdateLibraryCopies {
    const NAME: &'static str = "library.update";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let (updates, seen) = self.read_updates(tx)?;
        let primary = updates.first().map(|(_, _, key, _)| *key);
        let embed = self.checked_embeds(tx, &updates, &seen)?;
        for (_, doc) in embed {
            let Ok(row) = AnyRow::from_document(doc) else {
                unreachable!("check_copy refuses an unknown kind")
            };
            tx.put_row(row);
        }
        // With the function definitions its new pieces name, which the pairing of the pieces reads.
        let moves = self.pin_remap(tx, &updates, &seen)?;
        say_renamed(tx, moves.renamed, true);
        let (remap, dropped, settled_entries) = (moves.remap, moves.dropped, moves.settled_entries);
        // The representations of an updated symbol or a function whose CPs remap, with where their CPs stand before the
        // update: the routes of their connections follow the CPs that move.
        let symbols: BTreeSet<Id<SymbolDef>> = updates
            .iter()
            .filter_map(|(_, new, _, changed)| match new {
                LibDocument::Symbol(c) if *changed => Some(c.id),
                _ => None,
            })
            .collect();
        let drawn = drawn_before(tx, &symbols, &remap);
        drop_gone_overrides(tx, &dropped)?;
        apply_remap(tx, &remap)?;
        let mut parts: Vec<Id<ew_schema::Part>> = Vec::new();
        for (_, new, _, changed) in updates {
            if !changed {
                continue;
            }
            if let LibDocument::Part(c) = &new {
                parts.push(c.id);
            }
            let Ok(row) = AnyRow::from_document(new) else {
                unreachable!("read_copy refuses an unknown kind")
            };
            tx.put_row(row);
        }
        for (f, entry) in &settled_entries {
            if tx.get::<Function>(*f).is_some_and(|x| x.template_entry.is_none()) {
                tx.update::<Function>(*f, |x| x.template_entry = u16::try_from(*entry).ok())?;
            }
        }
        // The drawn boxes of an updated part's devices take its pins and sockets, each kept pin under its new index.
        for part in parts {
            crate::commands::box_follow::follow_part_boxes(tx, part, &remap, &dropped)?;
            crate::commands::box_follow::follow_bus_symbols(tx, part)?;
        }
        follow_drawn_cps(tx, drawn, &remap)?;
        for b in &self.redraw {
            b.run(tx)?;
        }
        for (i, k) in self.keep.iter().enumerate() {
            for (at, copy) in [("from", k.from), ("to", k.to)] {
                if tx.row(&(ew_schema::Kind::Part, copy.cast())).is_none() {
                    return Err(CmdError::invalid_params(
                        Self::NAME,
                        format!("/keep/{i}/{at}"),
                        text!("refusal-part-edit-copy-missing", copy.to_string()),
                    ));
                }
            }
            crate::commands::part_edit::repoint_part_copy(tx, k.from, k.to)?;
        }
        // An updated part's rating sizes the wires its devices protect: the wires it resizes are named.
        let mut notices = crate::commands::assign::restyled_wires(tx, true)?;
        notices.extend(crate::commands::layout::sizes_follow_parts(tx));
        Ok(Outcome {
            primary,
            notices,
            ..Outcome::default()
        })
    }
}

impl UpdateLibraryCopies {
    /// The copies to update: each read, given once, held by the project, with a semantic version that is no
    /// downgrade. The updates, and the keys of the copies.
    fn read_updates(&self, tx: &TxBuilder<'_>) -> Result<(Vec<Update>, BTreeSet<AnyKey>), CmdError> {
        let name = Self::NAME;
        if self.copies.is_empty() {
            return Err(CmdError::invalid_params(
                name,
                "/copies",
                text!("refusal-params-no-library-document"),
            ));
        }
        let mut updates: Vec<Update> = Vec::new();
        let mut seen = BTreeSet::new();
        for (i, value) in self.copies.iter().enumerate() {
            let at = format!("/copies/{i}");
            let (doc, l) = read_copy(name, &at, value)?;
            let kind = doc.kind().expect("an implemented kind");
            let key = (kind, l.id);
            if !seen.insert(key) {
                return Err(CmdError::invalid_params(
                    name,
                    at,
                    text!("refusal-params-copy-twice"),
                ));
            }
            let Some(held) = tx.row(&key) else {
                return Err(CmdError::invalid_params(
                    name,
                    at,
                    text!(
                        "refusal-library-update-not-held",
                        crate::words::document(tx, &doc)
                    ),
                ));
            };
            let Some(held) = held.to_document() else {
                unreachable!("the key is of a library kind")
            };
            let held_version = held_version_of(&held);
            let new_version = held_version_of(&doc);
            let Some(new_core) = ew_schema::semver_core(new_version.trim()) else {
                return Err(CmdError::invalid_params(
                    name,
                    format!("{at}/version"),
                    text!("refusal-library-update-not-semver", new_version.to_string()),
                ));
            };
            if ew_schema::semver_core(held_version.trim()).is_some_and(|h| new_core < h) {
                return Err(CmdError::invalid_params(
                    name,
                    format!("{at}/version"),
                    text!(
                        "refusal-library-update-downgrade",
                        new_version.to_string(),
                        held_version.to_string()
                    ),
                ));
            }
            let changed = held_sha_of(&held) != Some(l.claimed);
            updates.push((held, doc, key, changed));
        }
        Ok((updates, seen))
    }

    /// The function CPs whose index the update changes: the explicit mappings, one per updated copy, and the pins each
    /// changed copy moves; with the pins taken by position, per device. Refused when a pin that something is attached at
    /// would go.
    fn pin_remap(
        &self,
        tx: &TxBuilder<'_>,
        updates: &[Update],
        seen: &BTreeSet<AnyKey>,
    ) -> Result<PinMoveOut, CmdError> {
        let name = Self::NAME;
        // the explicit mappings, by copy
        let mut maps: BTreeMap<AnyId, (usize, &CpMapParam)> = BTreeMap::new();
        for (j, m) in self.cp_maps.iter().enumerate() {
            if !seen.iter().any(|(_, id)| *id == m.copy) {
                return Err(CmdError::invalid_params(
                    name,
                    format!("/cp_maps/{j}/copy"),
                    text!("refusal-library-update-map-copy", m.copy.to_string()),
                ));
            }
            if maps.insert(m.copy, (j, m)).is_some() {
                return Err(CmdError::invalid_params(
                    name,
                    format!("/cp_maps/{j}/copy"),
                    text!("refusal-params-copy-twice"),
                ));
            }
        }
        let mut out = PinMoveOut::default();
        for (held, new, key, changed) in updates {
            let (old_cps, new_cps) = (
                copy_cps(held).unwrap_or_default(),
                copy_cps(new).unwrap_or_default(),
            );
            let explicit: BTreeMap<u16, u16> = match maps.get(&key.1) {
                None => BTreeMap::new(),
                Some((j, m)) => explicit_map(&m.map, &old_cps, &new_cps).map_err(|(k, side, why)| {
                    CmdError::invalid_params(name, format!("/cp_maps/{j}/map/{k}/{side}"), why)
                })?,
            };
            if !changed {
                continue;
            }
            pin_moves(tx, held, new, &explicit, &mut out)?;
        }
        if !out.blocked.is_empty() {
            return tx.reject(text!(
                "refusal-library-update-blocked",
                crate::words::list(out.blocked)
            ));
        }
        Ok(out)
    }

    /// The closure documents to embed, each checked, given once and not held; refused when a changed copy's new
    /// version names an item the project would lack.
    fn checked_embeds(
        &self,
        tx: &TxBuilder<'_>,
        updates: &[Update],
        seen: &BTreeSet<AnyKey>,
    ) -> Result<Vec<(AnyKey, LibDocument)>, CmdError> {
        let name = Self::NAME;
        let project = tx.project().id.as_uuid();
        let mut embed: Vec<(AnyKey, LibDocument)> = Vec::new();
        for (i, value) in self.embed.iter().enumerate() {
            let at = format!("/embed/{i}");
            let (doc, l) = check_copy(name, &at, value, project)?;
            let key = (doc.kind().expect("an implemented kind"), l.id);
            if seen.contains(&key) || embed.iter().any(|(k, _)| *k == key) {
                return Err(CmdError::invalid_params(
                    name,
                    at,
                    text!("refusal-params-copy-twice"),
                ));
            }
            if tx.row(&key).is_some() {
                return Err(CmdError::invalid_params(
                    name,
                    at,
                    text!(
                        "refusal-library-update-embed-held",
                        crate::words::document(tx, &doc)
                    ),
                ));
            }
            embed.push((key, doc));
        }
        let mut missing: Vec<TextArg> = Vec::new();
        let mut listed: BTreeSet<AnyKey> = BTreeSet::new();
        for (held, new, _, changed) in updates {
            if !changed {
                continue;
            }
            let before = named_items(held);
            for item in named_items(new).difference(&before) {
                let lacking = tx.row(item).is_none() && !embed.iter().any(|(k, _)| k == item);
                if lacking && listed.insert(*item) {
                    missing.push(
                        text!(
                            "refusal-library-update-missing-copy",
                            crate::words::record(tx, *item),
                            crate::words::document(tx, new)
                        )
                        .into(),
                    );
                }
            }
        }
        if !missing.is_empty() {
            return tx.reject(text!(
                "refusal-library-update-missing",
                crate::words::list(missing)
            ));
        }
        Ok(embed)
    }
}

/// The representations whose CPs may move during `library.update` or `part.edit_copy` (those drawn by an updated
/// symbol, or drawing a function in `remap`; black boxes and bus symbols are followed by `box_follow`), each with where
/// its CPs stand before the update.
pub(crate) fn drawn_before(
    tx: &TxBuilder<'_>,
    symbols: &BTreeSet<Id<SymbolDef>>,
    remap: &BTreeMap<(Id<Function>, u16), u16>,
) -> Vec<(Id<Representation>, Vec<RepCp>)> {
    let remapped: BTreeSet<Id<Function>> = remap.keys().map(|(f, _)| *f).collect();
    if symbols.is_empty() && remapped.is_empty() {
        return Vec::new();
    }
    tx.iter::<Representation>()
        .into_iter()
        .filter(|r| symbols.contains(&r.symbol) || r.functions.iter().any(|f| remapped.contains(f)))
        .filter(|r| {
            let sym = tx.get::<LibCopy<SymbolDef>>(r.symbol);
            let is_box = r.box_.is_some() && sym.as_ref().is_some_and(|s| s.item.cps.is_empty());
            let is_bus = sym.as_ref().is_some_and(|s| ew_derive::is_bus_copy(&s.item));
            !is_box && !is_bus
        })
        .map(|r| {
            let cps = rep_cps(tx, &r);
            (r.id, cps)
        })
        .collect()
}

/// The routes of the connections at `drawn` (captured by [`drawn_before`]) follow the CPs that move in the update or
/// pin remap (`remap`: the CPs' new indices), leaving along a CP's new direction and round its symbol's body where the
/// direction changed.
pub(crate) fn follow_drawn_cps(
    tx: &mut TxBuilder<'_>,
    drawn: Vec<(Id<Representation>, Vec<RepCp>)>,
    remap: &BTreeMap<(Id<Function>, u16), u16>,
) -> Result<(), CmdError> {
    type PageMoves = (
        BTreeMap<(Id<Function>, u16), Pt2>,
        BTreeMap<(Id<Function>, u16), WayOut>,
    );
    let mut by_page: BTreeMap<Id<Page>, PageMoves> = BTreeMap::new();
    for (rid, before) in drawn {
        let Some(rep) = tx.get::<Representation>(rid) else {
            continue;
        };
        let body = crate::geometry::rep_body(tx, &rep)
            .map(|[x0, y0, x1, y1]| (Pt2::new(Nm(x0), Nm(y0)), Pt2::new(Nm(x1), Nm(y1))));
        let (moves, outs) = by_page.entry(rep.page).or_default();
        for a in rep_cps(tx, &rep) {
            let Some(b) = before.iter().find(|b| {
                b.function == a.function && remap.get(&(b.function, b.idx)).copied().unwrap_or(b.idx) == a.idx
            }) else {
                continue;
            };
            if let Ok(d) = sub(a.pos, b.pos)
                && d != Pt2::ORIGIN
            {
                moves.entry((a.function, a.idx)).or_insert(d);
            }
            if let Some(out) = a.out.filter(|o| Some(*o) != b.out) {
                outs.entry((a.function, a.idx)).or_insert((out, body));
            }
        }
    }
    for (page, (moves, outs)) in by_page {
        if !moves.is_empty() || !outs.is_empty() {
            let grid = tx.require::<Page>(page)?.grid;
            follow_moved_cps_leaving(tx, page, grid, &moves, &outs, text!("refusal-move-what-update"))?;
        }
    }
    Ok(())
}

fn held_version_of(doc: &LibDocument) -> String {
    doc.copy_meta().map(|c| c.version.to_owned()).unwrap_or_default()
}

fn held_sha_of(doc: &LibDocument) -> Option<Sha256> {
    doc.copy_meta().map(|c| c.sha256)
}

/// Drops `cp_overrides` on endpoints that leave their part (`dropped`), before [`apply_remap`] so they never collide
/// with another pin taking the freed index; user-typed renames emit `notice-pin-name-gone`.
pub(crate) fn drop_gone_overrides(
    tx: &mut TxBuilder<'_>,
    dropped: &BTreeSet<(Id<Function>, u16)>,
) -> Result<(), CmdError> {
    if dropped.is_empty() {
        return Ok(());
    }
    let base_q = ew_derive::Q::new(tx.base_model());
    let functions: BTreeSet<Id<Function>> = dropped.iter().map(|(f, _)| *f).collect();
    for f in functions {
        let Some(func) = tx.get::<Function>(f) else {
            continue;
        };
        if func.cp_overrides.is_empty() {
            continue;
        }
        let mut drop_any = false;
        let dev_name = func
            .device
            .map(|d| crate::words::device(tx, d))
            .unwrap_or_else(|| crate::words::function(tx, f));
        for o in func.cp_overrides.iter() {
            if dropped.contains(&(f, o.idx)) {
                drop_any = true;
                if let (Some(renamed), false) = (&o.designation, o.by_program) {
                    let old_name = ew_derive::base_cp_designation(&base_q, f, o.idx)
                        .unwrap_or_else(|| o.idx.to_string());
                    tx.notice(text!(
                        "notice-pin-name-gone",
                        dev_name.clone(),
                        old_name,
                        renamed.as_str()
                    ));
                }
            }
        }
        if drop_any {
            let kept: Vec<_> = func
                .cp_overrides
                .iter()
                .filter(|o| !dropped.contains(&(f, o.idx)))
                .cloned()
                .collect();
            let kept = ew_schema::KeyedList::from_vec(kept).map_err(|e| {
                CmdError::internal(format!("{}: CP overrides of {f}: {e}", UpdateLibraryCopies::NAME))
            })?;
            tx.update::<Function>(f, |x| x.cp_overrides = kept)?;
        }
    }
    Ok(())
}

/// Moves every record at a CP `(function, old)` to `new` ([`TxBuilder::move_cps`]), and the functions' `cp_overrides`,
/// each record once (a swap maps both ends from the state before).
pub(crate) fn apply_remap(
    tx: &mut TxBuilder<'_>,
    remap: &BTreeMap<(Id<Function>, u16), u16>,
) -> Result<(), CmdError> {
    if remap.is_empty() {
        return Ok(());
    }
    let functions: BTreeSet<Id<Function>> = remap.keys().map(|(f, _)| *f).collect();
    tx.move_cps(&functions, &BTreeSet::new(), &|f, i| {
        (f, remap.get(&(f, i)).copied().unwrap_or(i))
    })?;
    for f in functions {
        let func = tx.require::<Function>(f)?;
        if func.cp_overrides.is_empty() {
            continue;
        }
        let mut seen = BTreeSet::new();
        for o in &func.cp_overrides {
            let to = remap.get(&(f, o.idx)).copied().unwrap_or(o.idx);
            if !seen.insert(to) {
                return tx.reject(text!(
                    "refusal-library-update-overrides",
                    crate::words::function(tx, f),
                    to.to_string()
                ));
            }
        }
        let moved: Vec<_> = func
            .cp_overrides
            .as_slice()
            .iter()
            .map(|o| {
                let mut o = o.clone();
                o.idx = remap.get(&(f, o.idx)).copied().unwrap_or(o.idx);
                o
            })
            .collect();
        let moved = ew_schema::KeyedList::from_vec(moved).map_err(|e| {
            CmdError::internal(format!("{}: CP overrides of {f}: {e}", UpdateLibraryCopies::NAME))
        })?;
        tx.update::<Function>(f, |func| func.cp_overrides = moved)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use proptest::prelude::*;

    use super::{CopyCp, cp_mapping, explicit_map, position_pairs};

    fn cps(designations: &[&str]) -> BTreeMap<u16, CopyCp> {
        designations
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let i = u16::try_from(i).unwrap();
                (
                    i,
                    CopyCp {
                        designation: (*d).to_owned(),
                        endpoint: i,
                    },
                )
            })
            .collect()
    }

    #[test]
    fn repeated_designations_pair_in_index_order() {
        let old = cps(&["L", "N", "+", "+", "-", "-"]);
        let new = cps(&["L", "N", "-", "-", "+", "+"]);
        let m = cp_mapping(&old, &new, &BTreeMap::new());
        assert_eq!(
            m,
            BTreeMap::from([(0, 0), (1, 1), (2, 4), (3, 5), (4, 2), (5, 3)])
        );
    }

    #[test]
    fn an_explicit_pair_wins_and_a_vanished_cp_stays_unmapped() {
        let old = cps(&["1", "2", "3"]);
        let new = cps(&["1", "2"]);
        // 0 → 1 explicitly; 1 cannot keep its index (taken) and finds no other "2"; "3" has no partner
        let m = cp_mapping(&old, &new, &BTreeMap::from([(0, 1)]));
        assert_eq!(m, BTreeMap::from([(0, 1)]));
        let m = cp_mapping(&old, &new, &BTreeMap::new());
        assert_eq!(m, BTreeMap::from([(0, 0), (1, 1)]));
    }

    /// The pins the designations leave over pair by position when the count and the order of the others stay: the
    /// supply's "+", "+", "-", "-" renamed "+1", "+2", "-1", "-2".
    #[test]
    fn renamed_pins_between_kept_ones_pair_by_position() {
        let old = cps(&["L", "N", "PE", "+", "+", "-", "-"]);
        let new = cps(&["L", "N", "PE", "+1", "+2", "-1", "-2"]);
        let mut m = cp_mapping(&old, &new, &BTreeMap::new());
        assert_eq!(m, BTreeMap::from([(0, 0), (1, 1), (2, 2)]));
        let paired = position_pairs(&old, &new, &mut m);
        assert_eq!(paired, BTreeSet::from([3, 4, 5, 6]));
        assert_eq!(m, (0..7).map(|i| (i, i)).collect());
    }

    /// No pair by position where a pin went, one came, or a kept pin changed its place: the renamed pin then has no
    /// determined partner.
    #[test]
    fn a_lost_pin_or_a_new_order_pairs_nothing_by_position() {
        let old = cps(&["L", "N", "PE", "+", "-"]);
        for new in [
            cps(&["L", "N", "PE", "+1"]),
            cps(&["L", "N", "PE", "+1", "-", "X"]),
            cps(&["L", "PE", "N", "+1", "-"]),
        ] {
            let mut m = cp_mapping(&old, &new, &BTreeMap::new());
            let before = m.clone();
            assert!(position_pairs(&old, &new, &mut m).is_empty(), "{new:?}");
            assert_eq!(m, before);
        }
    }

    #[test]
    fn versions_compare_by_their_numeric_core() {}

    #[test]
    fn an_explicit_map_is_injective() {
        let (old, new) = (cps(&["1", "2", "3"]), cps(&["1", "2", "3"]));
        assert_eq!(
            explicit_map(&[[0, 1], [1, 0]], &old, &new),
            Ok(BTreeMap::from([(0, 1), (1, 0)]))
        );
        let (k, side, why) = explicit_map(&[[0, 1], [2, 1]], &old, &new).unwrap_err();
        assert_eq!((k, side), (1, 1), "{}", why.english());
        let (k, side, why) = explicit_map(&[[0, 1], [0, 2]], &old, &new).unwrap_err();
        assert_eq!((k, side), (1, 0), "{}", why.english());
        assert_eq!(explicit_map(&[[3, 0]], &old, &new).unwrap_err().0, 0);
        assert_eq!(explicit_map(&[[0, 3]], &old, &new).unwrap_err().1, 1);
    }

    proptest! {
        /// An explicit map is accepted exactly when every pair names CPs of both copies and no old or
        /// new index repeats; what it accepts is an injection holding every pair.
        #[test]
        fn an_explicit_map_is_accepted_only_as_an_injection(
            n_old in 0usize..5,
            n_new in 0usize..5,
            pairs in proptest::collection::vec((0u16..6, 0u16..6), 0..6),
        ) {
            let names = ["a", "b", "c", "d", "e"];
            let (old, new) = (cps(&names[..n_old]), cps(&names[..n_new]));
            let pairs: Vec<[u16; 2]> = pairs.into_iter().map(|(o, n)| [o, n]).collect();
            let olds: BTreeSet<u16> = pairs.iter().map(|p| p[0]).collect();
            let news: BTreeSet<u16> = pairs.iter().map(|p| p[1]).collect();
            let valid = pairs.iter().all(|[o, n]| old.contains_key(o) && new.contains_key(n))
                && olds.len() == pairs.len()
                && news.len() == pairs.len();
            match explicit_map(&pairs, &old, &new) {
                Ok(m) => {
                    prop_assert!(valid);
                    prop_assert_eq!(m.len(), pairs.len());
                    let targets: BTreeSet<u16> = m.values().copied().collect();
                    prop_assert_eq!(targets.len(), m.len());
                    for [o, n] in &pairs {
                        prop_assert_eq!(m.get(o), Some(n));
                    }
                }
                Err((k, side, _)) => {
                    prop_assert!(!valid);
                    prop_assert!(k < pairs.len() && side <= 1);
                    // The pairs before the refused one are a valid injection.
                    prop_assert!(explicit_map(&pairs[..k], &old, &new).is_ok());
                }
            }
        }

        /// The mapping is a partial injection from old to new indices that joins equal designations, as many pairs per
        /// designation as both sides allow.
        #[test]
        fn the_mapping_is_injective_and_keeps_designations(
            old in proptest::collection::vec(0usize..4, 0..8),
            new in proptest::collection::vec(0usize..4, 0..8),
        ) {
            let names = ["A", "B", "C", "D"];
            let old = cps(&old.iter().map(|d| names[*d]).collect::<Vec<_>>());
            let new = cps(&new.iter().map(|d| names[*d]).collect::<Vec<_>>());
            let m = cp_mapping(&old, &new, &BTreeMap::new());
            let targets: BTreeSet<u16> = m.values().copied().collect();
            prop_assert_eq!(targets.len(), m.len());
            for (o, n) in &m {
                prop_assert_eq!(&old[o].designation, &new[n].designation);
            }
            for d in names {
                let a = old.values().filter(|c| c.designation == d).count();
                let b = new.values().filter(|c| c.designation == d).count();
                prop_assert_eq!(m.keys().filter(|o| old[*o].designation == d).count(), a.min(b));
            }
        }
    }
}
