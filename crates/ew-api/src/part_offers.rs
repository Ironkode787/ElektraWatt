// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The part selection dialog's data. [`Session::part_offers`] merges the project's part
//! copies and the catalogue hits of [`Session::part_search`] into one list ordered for the target (the fit to its
//! function, the rank of the text, found by what the part is for before found by its words, held before not held, favourites and recently used parts, the catalogue's order,
//! the natural part number); [`Session::part_pick_command`] compiles a choice into the one command of its gesture
//! (`part.assign` for devices, the strip cell's `fields.set` with `copies` for a bridge or an accessory part).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use ew_commands::commands::{AssignModeParam, AssignPart, AssignPlaceholder, SetFields, SetManyFields};
use ew_derive::{MainFunction, Q};
use ew_ids::{Id, Uuid, v5};
use ew_interop_api::pn_search;
use ew_schema::{Device, FnDef, ItemStatus, LibDocument, LibRef, Part, PartKind};
use ew_units::Dec3;

use crate::library::{FnCompat, PartQuery, Tier};
use crate::output::StripEdit;
use crate::{AnyCommand, ApiError, AssignMode, Session};

/// What the part selection dialog chooses a part for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PartTarget {
    /// The part uses of devices or terminals: one `part.assign` in `mode`.
    Devices {
        /// The devices.
        devices: Vec<Uuid>,
        /// How their part uses change.
        mode: AssignMode,
    },
    /// The bridge part of terminals (the strip editor's Bridge part cell).
    BridgePart {
        /// The terminal devices, each with the level whose bridge is meant (`StripEdit::BridgePart`).
        terminals: Vec<(Uuid, u8)>,
    },
    /// The part of one accessory of a strip (the strip editor's accessory Part cell).
    AccessoryPart {
        /// The strip device.
        strip: Uuid,
        /// The index in `Strip.accessories`.
        index: u32,
    },
    /// The part a strip takes for an accessory its terminals' parts bring, or for its end brackets (Replace part… on
    /// such a row of the strip editor: `StripEdit::Choice`).
    Choice {
        /// The strip device.
        strip: Uuid,
        /// The accessory copy the choice is keyed by (nil: a strip whose end brackets have no part yet).
        of: Uuid,
    },
    /// Every strip that carries an accessory part (Replace in this project… on its row of Parts): each place it stands
    /// takes the part chosen, in one step ([`Session::accessory_strips`]).
    StripAccessories {
        /// The accessory part copy replaced.
        from: Uuid,
    },
    /// The plug of a closed port (Choose plug… on its row of Properties, doc 11 §8.4 rule 10).
    Port {
        /// The port's function.
        function: Uuid,
        /// Its index in the function.
        idx: u16,
    },
}

/// One choice of the dialog.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum PartPick {
    /// A part copy the project holds (its copy ID).
    Held(Uuid),
    /// A catalogue part the project does not hold.
    Library {
        /// The library ID.
        library: Uuid,
        /// The item ID.
        item: Uuid,
    },
}

impl PartPick {
    /// The ID its part copy has, or will have, in the project.
    pub fn copy(&self) -> Uuid {
        match self {
            PartPick::Held(copy) => *copy,
            PartPick::Library { library, item } => v5::lib_copy_id::<()>(*library, *item).as_uuid(),
        }
    }
}

/// How an offer fits the target's function.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Fit {
    /// The part's function template declares the function's FnDef (the same library and item, any version).
    SameFnDef,
    /// A template function has the function's first two category levels and contact kind.
    SameCategory,
    /// Neither, no template, or no function to fit.
    Other,
}

impl Fit {
    /// The describe word (`same-fndef`, `same-category`, `other`).
    pub fn word(self) -> &'static str {
        match self {
            Fit::SameFnDef => "same-fndef",
            Fit::SameCategory => "same-category",
            Fit::Other => "other",
        }
    }
}

/// Which offers the dialog lists.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum OfferView {
    /// The project's copies and the catalogue.
    #[default]
    All,
    /// The project's copies only.
    Project,
    /// The favourites only.
    Favourites,
    /// The recently used parts only, most recent first.
    Recent,
}

impl OfferView {
    /// The views in the dialog's order.
    pub const ALL: [OfferView; 4] = [
        OfferView::All,
        OfferView::Project,
        OfferView::Favourites,
        OfferView::Recent,
    ];

    /// The parameter and describe word (`all`, `project`, `favourites`, `recent`).
    pub fn word(self) -> &'static str {
        match self {
            OfferView::All => "all",
            OfferView::Project => "project",
            OfferView::Favourites => "favourites",
            OfferView::Recent => "recent",
        }
    }

    /// The view of a word of [`OfferView::word`].
    pub fn from_word(word: &str) -> Option<OfferView> {
        OfferView::ALL.into_iter().find(|v| v.word() == word)
    }
}

/// Why an offer does not fit the devices it is offered to ([`PartOffer::misfit`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OfferMisfit {
    /// The first device, in the query's order, that it does not fit.
    pub device: Uuid,
    /// Why it does not fit that device.
    pub misfit: ew_derive::Misfit,
    /// How many of the devices it does not fit.
    pub count: usize,
    /// How many devices it is offered to.
    pub of: usize,
}

impl OfferMisfit {
    /// Whether the part can stand at the devices all the same: it fits some of them.
    pub fn stands(&self) -> bool {
        self.count < self.of
    }
}

/// The dialog's query.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PartOfferQuery {
    /// The typed text: a part number in any spelling, or words of the type, manufacturer and description.
    pub text: String,
    /// Only these part kinds' words (`end_bracket`, `accessory`); all when empty.
    pub kinds: Vec<String>,
    /// A category prefix (the first level, then the second); all when empty.
    pub category: Vec<String>,
    /// The target's function, whose FnDef orders the offers by their fit.
    pub function: Option<Uuid>,
    /// The devices the part is chosen for (a strip's terminals without a part, a selection of several): an offer fits
    /// when it fits every one ([`PartOffer::misfit`]); empty: the device of [`PartOfferQuery::function`].
    pub devices: Vec<Uuid>,
    /// The added parts the choice replaces, each by its device and number (doc 07 §5.11,
    /// [`Session::added_replaced`]): an offer fits when it has for each what that added part has wired.
    pub added: Vec<(Uuid, u16)>,
    /// Hide the offers that fit [`Fit::Other`] and those that fit none of the devices (only with a function).
    pub fits_only: bool,
    /// The view.
    pub view: OfferView,
    /// Also deprecated and withdrawn parts (FR-PRT-034).
    pub include_inactive: bool,
    /// `(library, item)` of the favourites.
    pub favourites: Vec<(Uuid, Uuid)>,
    /// `(library, item)` of the recently used parts, most recent first.
    pub recent: Vec<(Uuid, Uuid)>,
    /// What the text names a part as being for: first category levels (`SensingPosition`), which the
    /// caller reads from the text in the words of the categories; a part whose own category, or whose main
    /// function's FnDef category, starts with one is found by it.
    pub purpose_categories: Vec<String>,
    /// What the text names a part as being for: contact kinds' words (`no`); a part whose main function's FnDef has
    /// one is found by it.
    pub purpose_kinds: Vec<String>,
    /// The reader's language (`nl-NL`): a part's description shows in it, else in English, else in its first
    /// language ([`ew_derive::text_in`]); the text is searched in every language.
    pub lang: Option<String>,
    /// The strip accessory the part is chosen for (`end_plate`, `partition`, `cover`, `marker`: Replace part… on an
    /// accessory row, doc 08 §4): only the parts that say they are that kind, the person's own before the starter's,
    /// then the accessory parts that say no kind ([`PartOffer::unsaid`]); a part that says another kind, or is of
    /// another part kind, is not offered. `None` for every other target.
    pub accessory: Option<String>,
    /// Only the plugs ([`PartTarget::Port`]).
    pub plugs: bool,
}

/// One row of the dialog's list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PartOffer {
    /// What choosing the row picks.
    pub pick: PartPick,
    /// The part number, verbatim.
    pub part_number: String,
    /// The manufacturer's name.
    pub manufacturer: String,
    /// The description in the query's language ([`PartOfferQuery::lang`]).
    pub description: String,
    /// The part kind's word (`device`, `terminal`, `end_bracket`).
    pub kind: String,
    /// The fit to the target's function.
    pub fit: Fit,
    /// Why the part does not fit the target's devices (doc 07 §4.3 "What fits"): the first device it does not fit and
    /// why, and for how many; `None` when it fits every one or nothing is judged (no function, no added part replaced).
    pub misfit: Option<OfferMisfit>,
    /// Whether the part fits every device while a clamp one of them has wired has no size given (doc 07 §4.3: it takes
    /// any wire, and the offer says that its clamp sizes are not given).
    pub clamps_unsized: bool,
    /// Whether it can stand where it is chosen for (doc 07 §5.11): it fits the target's function and at least one of
    /// its devices, or there is no function to fit and it lacks nothing an added part replaced has wired; the dialog
    /// lists these first, the others on request.
    pub stands: bool,
    /// What tells it apart from the others of its kind ([`ew_derive::part_data_text`]: "C16", "5G1.5"); empty when it
    /// gives none.
    pub data: String,
    /// Its width on a rail ("17.5 mm"); empty when it gives none.
    pub width: String,
    /// Whether the project holds the part.
    pub held: bool,
    /// The library the part comes from, as installed: (ID, name as a person reads it, tier); `None` for a project-local
    /// copy or a library that is not installed.
    pub library: Option<(Uuid, crate::Text, Tier)>,
    /// `(library, item)` of a library part (the favourites' and recent list's key); `None` for a project-local copy.
    pub item: Option<(Uuid, Uuid)>,
    /// The version.
    pub version: String,
    /// The status word (`released`, `draft`, `deprecated`, `withdrawn`).
    pub status: String,
    /// The successor's part number of a deprecated part (FR-PRT-034).
    pub successor: Option<String>,
    /// Whether the part is a favourite.
    pub favourite: bool,
    /// Whether the part was used recently.
    pub recent: bool,
    /// An accessory part that says no kind, offered for a strip accessory ([`PartOfferQuery::accessory`]) after those
    /// that say they are that kind: the dialog lists it under Kind not given.
    pub unsaid: bool,
}

/// A part's width on a rail in writing ("17.5 mm"); empty when it gives none.
fn width_text(p: &Part) -> String {
    (p.mech.as_ref())
        .and_then(|m| m.width)
        .map(|w| ew_derive::text::mm_with_unit(i128::from(w.0), false))
        .unwrap_or_default()
}

/// The word of a part kind (its JSON form).
pub(crate) fn kind_word(kind: &PartKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn status_word(s: &ItemStatus) -> &'static str {
    match s {
        ItemStatus::Draft => "draft",
        ItemStatus::Released => "released",
        ItemStatus::Deprecated(_) => "deprecated",
        ItemStatus::Withdrawn => "withdrawn",
        ItemStatus::Unknown(_) => "unknown",
    }
}

fn inactive(s: &ItemStatus) -> bool {
    matches!(s, ItemStatus::Deprecated(_) | ItemStatus::Withdrawn)
}

/// The rank of a held copy for the text: 0 without text, 1 the normalised part number equals it, 2 starts
/// with it, 3 contains it (three characters or more), 4 every word starts a word of the part number, type, manufacturer,
/// description (in every language) or keywords, or the part is for what the text names (`purpose`), 5 a word stands
/// inside one ([`ew_mltext::found`]); `None` when it does not match.
pub(crate) fn held_rank(text: &str, part: &Part, manufacturer: &str, purpose: bool) -> Option<u8> {
    if text.is_empty() {
        return Some(0);
    }
    let n = pn_search(text);
    let pn = pn_search(part.part_number.as_str());
    if !n.is_empty() {
        if pn == n {
            return Some(1);
        }
        if pn.starts_with(&n) {
            return Some(2);
        }
        if n.chars().count() >= 3 && pn.contains(&n) {
            return Some(3);
        }
    }
    let descriptions: Vec<String> = part
        .description
        .languages()
        .filter_map(|l| part.description.get(l).map(str::to_owned))
        .chain(part.description.as_neutral().map(str::to_owned))
        .collect();
    // The keywords find a held part as the libraries' index finds a library part by them ([`Part::search_keywords`]).
    let keywords = part.search_keywords();
    let texts = [part.part_number.as_str(), manufacturer]
        .into_iter()
        .chain(part.type_designation.as_ref().map(|t| t.as_str()))
        .chain(keywords.iter().chain(&descriptions).map(String::as_str));
    match ew_mltext::found(text, texts) {
        _ if purpose => Some(4),
        Some(ew_mltext::Found::Start) => Some(4),
        Some(ew_mltext::Found::Inside) => Some(5),
        None => None,
    }
}

fn category_matches(category: Option<&ew_schema::CategoryKey>, prefix: &[String]) -> bool {
    if prefix.is_empty() {
        return true;
    }
    let Some((a, b, c)) = category else {
        return false;
    };
    [a, b, c]
        .iter()
        .zip(prefix)
        .all(|(level, want)| level.as_str() == want.as_str())
        && prefix.len() <= 3
}

/// The order key of an offer.
struct Key {
    recent_pos: usize,
    /// A strip accessory's part that says no kind: after those that say it ([`PartOfferQuery::accessory`]).
    unsaid: bool,
    /// A strip accessory's part of a system or community library: after the person's own.
    starter: bool,
    fit: Fit,
    rank: u8,
    /// Not found by what it is for: false leads its rank.
    not_purpose: bool,
    not_held: bool,
    boost: u8,
    score: usize,
    part_number: String,
    manufacturer: String,
    library: Uuid,
    item: Uuid,
}

fn key_order(a: &Key, b: &Key) -> Ordering {
    a.recent_pos
        .cmp(&b.recent_pos)
        .then(a.unsaid.cmp(&b.unsaid))
        .then(a.starter.cmp(&b.starter))
        .then(a.fit.cmp(&b.fit))
        .then(a.rank.cmp(&b.rank))
        .then(a.not_purpose.cmp(&b.not_purpose))
        .then(a.not_held.cmp(&b.not_held))
        .then(a.boost.cmp(&b.boost))
        .then(a.score.cmp(&b.score))
        .then_with(|| ew_mltext::natural_cmp(&a.part_number, &b.part_number))
        .then_with(|| ew_mltext::natural_cmp(&a.manufacturer, &b.manufacturer))
        .then(a.library.cmp(&b.library))
        .then(a.item.cmp(&b.item))
}

impl Session {
    /// The FnDef of a function as the fit rule reads it: its category's first two levels, contact kind and
    /// `(library, item)`.
    fn function_compat(&self, q: &Q, function: Uuid) -> Option<FnCompat> {
        let f = q.functions().get(Id::from_uuid(function))?;
        let def = q.fndefs().get(f.def)?;
        let (c0, c1, _) = &def.item.category;
        Some(FnCompat {
            category: [c0.as_str().to_owned(), c1.as_str().to_owned()],
            contact_kind: def.item.contact_kind.clone(),
            fndef: Some((def.library_id.as_uuid(), def.item_id.as_uuid())),
        })
    }

    /// Whether `part` fits the part uses `uses` it takes the place of, each a device and its own use (`None`) or its
    /// added part by its number, by what that use has wired ([`ew_derive::use_fit`]), the own one by the device's main
    /// function too ([`ew_derive::fit_report`]): the first device it does not fit and for how many, and whether it fits
    /// them all and a wired clamp of it has no size given. A device without a main function takes any own part. The one
    /// answer of the part dialog's rows and of Save and use for in Parts ([`Self::target_refusal`]).
    fn uses_fit(
        &self,
        q: &Q,
        uses: &[(Id<Device>, Option<u16>)],
        part: &Part,
    ) -> (Option<OfferMisfit>, bool) {
        // Many terminals have one function: the part is read once for each.
        let mut fits: Vec<(FnCompat, bool)> = Vec::new();
        let (mut misfits, mut no_size) = (Vec::<(Uuid, ew_derive::Misfit)>::new(), false);
        let def_of = |r: &ew_schema::LibRef| self.template_fndef(q, r);
        for &(d, group) in uses {
            let (misfit, bare) = if group.is_some() {
                ew_derive::use_fit(q, d, group, part, &def_of)
            } else {
                let Some(compat) =
                    (*q.get::<MainFunction>(d)).and_then(|f| self.function_compat(q, f.as_uuid()))
                else {
                    continue;
                };
                let known = fits.iter().find(|(c, _)| *c == compat).map(|(_, fit)| *fit);
                let fit = known.unwrap_or_else(|| {
                    let fit = self.held_fit(q, part, &compat) != Fit::Other;
                    fits.push((compat, fit));
                    fit
                });
                ew_derive::fit_report(q, d, part, fit, &def_of)
            };
            no_size |= bare;
            // A device with several uses replaced counts once, with its first reason.
            if !misfits.iter().any(|(x, _)| *x == d.as_uuid()) {
                misfits.extend(misfit.map(|m| (d.as_uuid(), m)));
            }
        }
        let of = uses.iter().map(|(d, _)| *d).collect::<BTreeSet<_>>().len();
        let count = misfits.len();
        let misfit = misfits.into_iter().next().map(|(device, misfit)| OfferMisfit {
            device,
            misfit,
            count,
            of,
        });
        let no_size = no_size && misfit.is_none();
        (misfit, no_size)
    }

    /// The FnDef item a template reference names: the held copy, else the libraries'.
    pub(crate) fn template_fndef(&self, q: &Q, r: &LibRef) -> Option<FnDef> {
        let copy: Id<FnDef> = v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        if let Some(c) = q.fndefs().get(copy) {
            return Some(c.item.clone());
        }
        match self.libraries().resolve(r) {
            Ok(LibDocument::Fndef(c)) => Some(c.item),
            _ => None,
        }
    }

    /// Where part `p` is listed when a part is chosen (doc 07 §5.4): its own category, else its main function's (the
    /// first entry where none is marked main), as the browser files a part that names none. Listed under proposes it
    /// while the person has named none ([`Session::proposed_category`]); Save writes only what he names.
    pub(crate) fn listed_under(&self, q: &Q, p: &Part) -> Option<ew_schema::CategoryKey> {
        p.listed_under(|r| self.template_fndef(q, r).map(|d| d.category))
    }

    /// The function definitions of part `p`'s pieces, each where the project or a library holds it: what its
    /// pneumatic kind, its ports and its clamps are read from (doc 07 §5.14).
    pub fn part_fndefs(&self, q: &Q, p: &Part) -> ew_derive::part_fields::Pieces {
        ew_derive::part_fields::Pieces::read(p, |t| self.template_fndef(q, &t.fndef))
    }

    /// Whether a held part is for what the query names: its own category's first level, or its main
    /// template function's FnDef's first category level or contact kind, is among the query's purposes.
    fn held_purpose(&self, q: &Q, part: &Part, query: &PartOfferQuery) -> bool {
        if query.purpose_categories.is_empty() && query.purpose_kinds.is_empty() {
            return false;
        }
        let named = |c: &str| query.purpose_categories.iter().any(|p| p == c);
        if part
            .category
            .as_ref()
            .is_some_and(|(c0, _, _)| named(c0.as_str()))
        {
            return true;
        }
        part.function_template
            .iter()
            .filter(|t| t.main)
            .filter_map(|t| self.template_fndef(q, &t.fndef))
            .any(|d| {
                let kind = serde_json::to_value(&d.contact_kind).unwrap_or_default();
                named(d.category.0.as_str()) || query.purpose_kinds.iter().any(|k| kind.as_str() == Some(k))
            })
    }

    /// The fit of a held part to a function (by the rules the catalogue applies to its hits).
    fn held_fit(&self, q: &Q, part: &Part, compat: &FnCompat) -> Fit {
        let mut same_category = false;
        for t in &part.function_template {
            if compat.fndef == Some((t.fndef.library.as_uuid(), t.fndef.item.as_uuid())) {
                return Fit::SameFnDef;
            }
            if let Some(d) = self.template_fndef(q, &t.fndef) {
                let (c0, c1, _) = &d.category;
                same_category |= c0.as_str() == compat.category[0]
                    && c1.as_str() == compat.category[1]
                    && d.contact_kind == compat.contact_kind;
            }
        }
        if same_category {
            Fit::SameCategory
        } else {
            Fit::Other
        }
    }

    /// The part number of a successor reference, else the reference's item ID.
    fn successor_text(&self, status: &ItemStatus) -> Option<String> {
        let ItemStatus::Deprecated(d) = status else {
            return None;
        };
        let r = d.successor.as_ref()?;
        Some(match self.libraries().resolve(r) {
            Ok(LibDocument::Part(c)) => c.item.part_number.as_str().to_owned(),
            _ => r.item.as_uuid().to_string(),
        })
    }

    /// Whether a part dialog for `devices` offers a part of kind `kind` (as the file spells it): an enclosure and a
    /// mounting plate only when every device has no main function; an end bracket never (a strip's end brackets come
    /// with its terminals' parts, doc 07 §2.5), a rail and a duct never (they are layout items, not part uses of a
    /// device); any other kind always. No layout kind when `devices` is empty or one names no device.
    pub fn chooser_takes_kind(&self, devices: &[Uuid], kind: &str) -> bool {
        match serde_json::from_value::<PartKind>(serde_json::Value::String(kind.to_owned())) {
            Ok(PartKind::Enclosure | PartKind::MountingPlate) => {
                let q = self.query();
                !devices.is_empty()
                    && devices.iter().all(|d| {
                        q.devices().get(Id::<Device>::from_uuid(*d)).is_some()
                            && self.main_function(*d).is_none()
                    })
            }
            Ok(PartKind::EndBracket | PartKind::Rail | PartKind::Duct) => false,
            _ => true,
        }
    }

    /// The part selection dialog's list: the project's part copies and the catalogue hits, one row per
    /// `(library, item)` (an item the project holds is listed once, as the held copy), filtered by the query and
    /// ordered for the target: the fit to the function (when the query names one), the rank of the text, held before
    /// not held, favourites then recently used parts, the catalogue's full-text order, the natural part number, the
    /// manufacturer, the library and item IDs. The view [`OfferView::Recent`] lists the recently used parts most
    /// recent first.
    pub fn part_offers(&self, q: &PartOfferQuery) -> Vec<PartOffer> {
        let query = self.query();
        let project = query.project().id.as_uuid();
        let compat = q.function.and_then(|f| self.function_compat(&query, f));
        let lang: Option<ew_mltext::LangTag> = q.lang.as_deref().and_then(|l| l.parse().ok());
        let libs = self.libraries().libraries();
        let lib_of = |id: Uuid| {
            libs.iter()
                .find(|l| l.id == id)
                .map(|l| (l.id, crate::parts::library_words(l), l.tier))
        };
        let text = q.text.trim();
        let favourite = |k: Option<(Uuid, Uuid)>| k.is_some_and(|k| q.favourites.contains(&k));
        let recent_pos = |k: Option<(Uuid, Uuid)>| k.and_then(|k| q.recent.iter().position(|r| *r == k));
        let mut rows: Vec<(Key, PartOffer)> = Vec::new();
        let mut held_items: BTreeSet<(Uuid, Uuid)> = BTreeSet::new();
        // A cable gland is no device's part (doc 12 §3.9): offered only where a gland is asked for.
        let glands = q.kinds.iter().any(|k| k == "gland");
        // A part is one entry (doc 07 §5.8): the one rule of every list that offers parts.
        let not_offered = self.not_offered();
        for (id, c) in query.parts().iter() {
            held_items.insert((c.library_id.as_uuid(), c.item_id.as_uuid()));
            if not_offered.copy(id.as_uuid()) {
                continue;
            }
            let p = &c.item;
            let kind = kind_word(&p.kind);
            if !q.kinds.is_empty() && !q.kinds.contains(&kind) || p.kind == PartKind::Gland && !glands {
                continue;
            }
            if !category_matches(self.listed_under(&query, p).as_ref(), &q.category) {
                continue;
            }
            if inactive(&p.meta.status) && !q.include_inactive {
                continue;
            }
            let manufacturer = ew_derive::manufacturer_name(&query, &p.manufacturer);
            let description = ew_derive::text_in(&p.description, lang.as_ref()).to_owned();
            let purpose = self.held_purpose(&query, p, q);
            let Some(rank) = held_rank(text, p, &manufacturer, purpose) else {
                continue;
            };
            let lib = c.library_id.as_uuid();
            let item = (lib != project).then_some((lib, c.item_id.as_uuid()));
            let fit = compat
                .as_ref()
                .map_or(Fit::Other, |cp| self.held_fit(&query, p, cp));
            let offer = PartOffer {
                pick: PartPick::Held(id.as_uuid()),
                part_number: p.part_number.as_str().to_owned(),
                manufacturer,
                description,
                kind,
                fit,
                misfit: None,
                clamps_unsized: false,
                stands: true,
                data: ew_derive::part_data_text(p),
                width: width_text(p),
                held: true,
                library: item.and_then(|(l, _)| lib_of(l)),
                item,
                version: c.version.clone(),
                status: status_word(&p.meta.status).to_owned(),
                successor: self.successor_text(&p.meta.status),
                favourite: favourite(item),
                recent: recent_pos(item).is_some(),
                unsaid: false,
            };
            rows.push((
                Key {
                    recent_pos: 0,
                    unsaid: false,
                    starter: false,
                    fit,
                    rank,
                    not_purpose: !purpose,
                    not_held: false,
                    boost: 0,
                    score: 0,
                    part_number: offer.part_number.clone(),
                    manufacturer: offer.manufacturer.clone(),
                    library: lib,
                    item: c.item_id.as_uuid(),
                },
                offer,
            ));
        }
        if q.view != OfferView::Project {
            let kinds: Vec<PartKind> = q
                .kinds
                .iter()
                .filter_map(|k| serde_json::from_value(serde_json::Value::String(k.clone())).ok())
                .collect();
            let mut boost: Vec<(Uuid, Uuid)> = q.favourites.iter().chain(&q.recent).copied().collect();
            boost.sort_unstable();
            boost.dedup();
            let hits = if !q.kinds.is_empty() && kinds.is_empty() {
                Vec::new()
            } else {
                self.part_search(&PartQuery {
                    text: text.to_owned(),
                    kinds,
                    category: q.category.clone(),
                    compatible_with: compat.clone(),
                    include_inactive: q.include_inactive,
                    boost,
                    purpose_categories: q.purpose_categories.clone(),
                    purpose_kinds: q
                        .purpose_kinds
                        .iter()
                        .filter_map(|k| serde_json::from_value(serde_json::Value::String(k.clone())).ok())
                        .collect(),
                    ..PartQuery::default()
                })
            };
            for (pos, h) in hits.into_iter().enumerate() {
                if held_items.contains(&(h.library, h.item))
                    || not_offered.item(h.item)
                    || h.kind == PartKind::Gland && !glands
                {
                    continue;
                }
                let fit = match (h.same_fndef, h.compatible) {
                    (Some(true), _) => Fit::SameFnDef,
                    (_, Some(true)) => Fit::SameCategory,
                    _ => Fit::Other,
                };
                let item = Some((h.library, h.item));
                let fav = favourite(item);
                let rec = recent_pos(item).is_some();
                let offer = PartOffer {
                    pick: PartPick::Library {
                        library: h.library,
                        item: h.item,
                    },
                    part_number: h.part_number.clone(),
                    manufacturer: h.manufacturer.clone(),
                    description: ew_derive::text_in(&h.description, lang.as_ref()).to_owned(),
                    kind: kind_word(&h.kind),
                    fit,
                    misfit: None,
                    clamps_unsized: false,
                    stands: true,
                    data: String::new(),
                    width: String::new(),
                    held: false,
                    library: lib_of(h.library),
                    item,
                    version: h.version.clone(),
                    status: status_word(&h.status).to_owned(),
                    successor: self.successor_text(&h.status),
                    favourite: fav,
                    recent: rec,
                    unsaid: false,
                };
                rows.push((
                    Key {
                        recent_pos: 0,
                        unsaid: false,
                        starter: false,
                        fit,
                        rank: h.rank_tier,
                        not_purpose: !h.purpose,
                        not_held: true,
                        boost: if fav {
                            0
                        } else if rec {
                            1
                        } else {
                            2
                        },
                        score: if h.rank_tier == 4 { pos } else { 0 },
                        part_number: h.part_number,
                        manufacturer: h.manufacturer,
                        library: h.library,
                        item: h.item,
                    },
                    offer,
                ));
            }
        }
        rows.retain(|(_, o)| match q.view {
            OfferView::All => true,
            OfferView::Project => o.held,
            OfferView::Favourites => o.favourite,
            OfferView::Recent => o.recent,
        });
        // What fits the target's devices: an offer fits when it fits every one; else the first device it does not fit
        // with the first reason, from the part and that device's wired pins and wires, and for how many. A misfit
        // ranks after every fitting offer. An own part is judged where there is a function to fit; an added part
        // replaced by what it has wired.
        let devices: Vec<Id<Device>> = if q.devices.is_empty() {
            q.function
                .and_then(|f| query.functions().get(Id::from_uuid(f)).and_then(|f| f.device))
                .into_iter()
                .collect()
        } else {
            q.devices.iter().map(|d| Id::from_uuid(*d)).collect()
        };
        for (_, o) in rows.iter_mut().filter(|(_, o)| !o.held) {
            if let Some(part) = self.offer_part(&o.pick) {
                o.data = ew_derive::part_data_text(&part);
                o.width = width_text(&part);
            }
        }
        let own = devices.iter().filter(|_| compat.is_some()).map(|d| (*d, None));
        let added = q.added.iter().map(|(d, n)| (Id::from_uuid(*d), Some(*n)));
        let uses: Vec<(Id<Device>, Option<u16>)> = own.chain(added).collect();
        if !uses.is_empty() {
            for (k, o) in &mut rows {
                let Some(part) = self.offer_part(&o.pick) else {
                    continue;
                };
                (o.misfit, o.clamps_unsized) = self.uses_fit(&query, &uses, &part);
                if o.misfit.is_some() {
                    k.fit = Fit::Other;
                }
            }
        }
        // What fits none of the devices cannot stand there; one that fits some stands greyed with its reason.
        for (_, o) in &mut rows {
            match &o.misfit {
                Some(m) => o.stands = m.stands(),
                None if compat.is_some() => o.stands = !devices.is_empty() || o.fit != Fit::Other,
                None => {}
            }
        }
        if q.fits_only {
            rows.retain(|(_, o)| o.stands);
        }
        if compat.is_none() {
            for (k, _) in &mut rows {
                k.fit = Fit::Other;
            }
        }
        // A strip accessory's part (doc 08 §4): what the part says it is, by the one rule of Add accessory's Part.
        if let Some(word) = &q.accessory {
            rows.retain_mut(|(k, o)| {
                let part = self.offer_part(&o.pick);
                let Some(said) = part.and_then(|p| crate::output::said_as(&p, word)) else {
                    return false;
                };
                o.unsaid = !said;
                k.unsaid = !said;
                k.starter = o.library.as_ref().is_some_and(|(_, _, tier)| !tier.writable());
                true
            });
        }
        if q.plugs {
            let plugs: BTreeSet<Uuid> = self.plug_offers().into_iter().map(|o| o.part).collect();
            rows.retain(|(_, o)| plugs.contains(&o.pick.copy()));
        }
        if q.view == OfferView::Recent {
            for (k, o) in &mut rows {
                k.recent_pos = recent_pos(o.item).unwrap_or(usize::MAX);
            }
        }
        rows.sort_by(|a, b| key_order(&a.0, &b.0));
        rows.into_iter().map(|(_, o)| o).collect()
    }

    /// The part an offer picks: the held copy's item, else the library's.
    pub(crate) fn offer_part(&self, pick: &PartPick) -> Option<Part> {
        match pick {
            PartPick::Held(copy) => self
                .query()
                .parts()
                .get(Id::from_uuid(*copy))
                .map(|c| c.item.clone()),
            PartPick::Library { library, item } => {
                match self.libraries().resolve(&lib_ref(*library, *item)) {
                    Ok(LibDocument::Part(c)) => Some(c.item),
                    _ => None,
                }
            }
        }
    }

    /// The names of the functions a part's template declares (the dialog's detail line), in template order: each
    /// entry in words, as the Properties grid's Part function row reads it ("NO contact 13-14", "Coil A1-A2"), else
    /// its FnDef's key; an entry whose FnDef does not resolve has no name and is left out (the line printed
    /// "functions ew.fn.mcb-1pn", or an item ID).
    pub fn part_offer_functions(&self, pick: &PartPick) -> Vec<crate::Text> {
        let q = self.query();
        self.offer_part(pick)
            .map(|p| self.part_functions(&q, &p))
            .unwrap_or_default()
    }

    /// The entries of part `p`'s function template in words ([`Session::part_offer_functions`]).
    pub(crate) fn part_functions(&self, q: &Q, p: &Part) -> Vec<crate::Text> {
        (p.function_template.iter())
            .filter_map(|t| self.template_text(q, p, t))
            .collect()
    }

    /// One entry of part `p`'s function template in words ([`Session::part_offer_functions`]).
    fn template_text(&self, q: &Q, p: &Part, t: &ew_schema::TemplateFn) -> Option<crate::Text> {
        let def = self.template_fndef(q, &t.fndef)?;
        let pattern: Vec<u16> = p.cp_pattern.iter().map(|c| c.idx).collect();
        // The entry's CP designations, else the FnDef's, as the place catalogue reads them.
        let mut cps: Vec<String> = t
            .function_cps(&pattern, Some(&def))
            .iter()
            .filter_map(|c| p.cp_pattern.iter().find(|x| x.idx == c.pattern))
            .map(|c| c.designation.as_str().to_owned())
            .collect();
        if cps.is_empty() {
            let mut own: Vec<(u16, String)> = def
                .cps
                .iter()
                .map(|c| (c.idx, c.designation.as_str().to_owned()))
                .collect();
            own.sort();
            cps = own.into_iter().map(|(_, d)| d).collect();
        }
        crate::output::navigators::kind_text(&def, &cps)
            .or_else(|| def.meta.key.map(|k| crate::Text::bare(k.as_str().to_owned())))
    }

    /// What part `p` is drawn as, in words: its main function's entry of the template, else its first
    /// ([`Session::part_offer_functions`]); `None` for a part without one that resolves.
    pub(crate) fn drawn_as(&self, q: &Q, p: &Part) -> Option<crate::Text> {
        let main = p
            .function_template
            .iter()
            .find(|t| t.main)
            .or(p.function_template.first())?;
        self.template_text(q, p, main)
    }

    /// The line under an offer that lacks a technical value the part in use (`in_use`, the copy replaced) gives, which
    /// the program computes with (doc 07 §5.11: "No rated current specified, so Wire sizing cannot use it."): the first
    /// such value, by the declared field's readers; `None` where it lacks none.
    pub fn offer_note(&self, pick: &PartPick, in_use: Uuid) -> Option<crate::Text> {
        let now = self.query().parts().get(Id::from_uuid(in_use))?.item.clone();
        let then = self.offer_part(pick)?;
        now.tech_data
            .iter()
            .filter(|v| then.tech_data.get(&v.key).is_none())
            .find_map(|v| {
                let field = ew_derive::part_fields::field(&format!("tech_data.{}", v.key.as_str()))?;
                let reader = field.readers.first()?;
                Some(text!(
                    "part-choose-lacks",
                    ew_derive::part_fields::word_in(field.word),
                    ew_derive::part_fields::word(reader.feature.word())
                ))
            })
    }

    /// Type not known yet… of the part dialog (doc 07 §3.3): `part.placeholder` giving `devices` a placeholder part
    /// described by `description`, in the dialog's mode.
    ///
    /// # Errors
    ///
    /// [`ApiError::Cmd`] when the parameters have no JSON form.
    pub fn placeholder_command(
        &self,
        devices: &[Uuid],
        mode: AssignMode,
        description: &str,
    ) -> Result<AnyCommand, ApiError> {
        let (mode, from, added) = mode.params();
        let cmd = AssignPlaceholder {
            devices: devices.iter().map(|d| Id::from_uuid(*d)).collect(),
            description: description.to_owned(),
            mode,
            from,
            added,
        };
        AnyCommand::of(&cmd).map_err(ApiError::Cmd)
    }

    /// The devices that carry the part copy `copy`, in ID order, when it is a placeholder (part number TBD, doc 07
    /// §3.3): a real part chosen for one of them replaces it on all; `None` for another part or a copy the project does
    /// not hold.
    pub fn placeholder_users(&self, copy: Uuid) -> Option<Vec<Uuid>> {
        let q = self.query();
        let id: Id<Part> = Id::from_uuid(copy);
        q.parts().get(id).filter(|c| c.item.is_placeholder())?;
        let mut users: Vec<Uuid> = q
            .devices()
            .iter()
            .filter(|(_, d)| d.parts.iter().any(|u| u.part.copy == id))
            .map(|(d, _)| d.as_uuid())
            .collect();
        users.sort_unstable();
        Some(users)
    }

    /// The one command of a choice: for devices `part.assign` in the target's mode (a held copy with the function
    /// definitions and symbols the project lacks, a catalogue part with its closure); for a closed port `fluid.port.close`; for a bridge or an accessory part the strip cell's `fields.set`
    /// (or `fields.set_many`) with the closure of a catalogue part in `copies`.
    ///
    /// # Errors
    ///
    /// [`ApiError::NotHeld`] for a held pick the project does not hold; [`ApiError::Library`],
    /// [`ApiError::OtherVersionHeld`] and [`ApiError::NotAPart`] as [`Session::assign_part`]; [`ApiError::Strip`]
    /// when the strip cell's compile refuses the part.
    pub fn part_pick_command(&self, target: &PartTarget, pick: &PartPick) -> Result<AnyCommand, ApiError> {
        let q = self.query();
        if let PartPick::Held(copy) = pick
            && !q.parts().contains(Id::from_uuid(*copy))
        {
            return Err(ApiError::NotHeld(*copy));
        }
        match (target, pick) {
            (PartTarget::Port { function, idx }, _) => {
                let plug = (self.plug_offers().into_iter())
                    .find(|o| o.part == pick.copy())
                    .ok_or(ApiError::NotAPart(pick.copy()))?;
                AnyCommand::of(&plug.closes(*function, *idx)).map_err(ApiError::Cmd)
            }
            (PartTarget::Devices { devices, mode }, PartPick::Held(copy)) => {
                let (mode, from, added) = mode.params();
                // A part gives its devices its functions, and one that takes another's place may draw them anew, with
                // function definitions and symbols the project may lack.
                let docs = q.parts().get(Id::from_uuid(*copy)).map_or_else(Vec::new, |c| {
                    let mut docs = self.function_docs(&c.item);
                    if mode != AssignModeParam::Append {
                        docs.extend(self.drawing_docs(&c.item, None, devices));
                    }
                    docs
                });
                let copies = (docs.iter())
                    .map(|d| serde_json::to_value(d).expect("a library document has a JSON form"))
                    .collect();
                let cmd = AssignPart {
                    devices: devices.iter().map(|d| Id::from_uuid(*d)).collect(),
                    part: Id::from_uuid(*copy),
                    copies,
                    mode,
                    from,
                    added,
                    qty: None,
                    variant: None,
                    on_rail: Default::default(),
                    take_off: Vec::new(),
                };
                AnyCommand::of(&cmd).map_err(ApiError::Cmd)
            }
            (PartTarget::Devices { devices, mode }, PartPick::Library { library, item }) => {
                self.assign_part(devices, &lib_ref(*library, *item), *mode, Dec3::ONE)
            }
            (
                PartTarget::BridgePart { .. }
                | PartTarget::AccessoryPart { .. }
                | PartTarget::Choice { .. }
                | PartTarget::StripAccessories { .. },
                _,
            ) => {
                let (copy, extra, docs) = match pick {
                    PartPick::Held(copy) => (*copy, Vec::new(), Vec::new()),
                    PartPick::Library { library, item } => {
                        let r = lib_ref(*library, *item);
                        let doc = self.libraries().resolve(&r).map_err(|error| ApiError::Library {
                            reference: format!("{library}/{item}@*"),
                            error,
                        })?;
                        let LibDocument::Part(c) = doc else {
                            return Err(ApiError::NotAPart(
                                v5::lib_copy_id::<()>(*library, *item).as_uuid(),
                            ));
                        };
                        let docs = self.closure_docs(std::slice::from_ref(&r))?;
                        let copy = c.id.as_uuid();
                        let extra = vec![[
                            copy.hyphenated().to_string(),
                            c.item.part_number.as_str().to_owned(),
                            self.library_manufacturer(&c.item.manufacturer),
                            kind_word(&c.item.kind),
                            ew_derive::printed_text(&self.query(), &c.item.description).to_owned(),
                        ]];
                        (copy, extra, docs)
                    }
                };
                let part = format!("id:{copy}");
                let edits = match target {
                    PartTarget::BridgePart { terminals } => vec![StripEdit::BridgePart {
                        terminals: terminals.clone(),
                        part,
                    }],
                    PartTarget::AccessoryPart { strip, index } => vec![StripEdit::AccessoryPart {
                        strip: *strip,
                        index: *index,
                        part,
                    }],
                    PartTarget::Choice { strip, of } => vec![StripEdit::Choice {
                        strip: *strip,
                        of: *of,
                        part: Some(part),
                    }],
                    PartTarget::StripAccessories { from } => {
                        let q = self.query();
                        (crate::output::accessory_carriers(&q, *from).into_iter())
                            .flat_map(|(_, edits)| edits)
                            .map(|e| match e {
                                StripEdit::AccessoryPart { strip, index, .. } => StripEdit::AccessoryPart {
                                    strip,
                                    index,
                                    part: part.clone(),
                                },
                                StripEdit::Choice { strip, of, .. } => StripEdit::Choice {
                                    strip,
                                    of,
                                    part: Some(part.clone()),
                                },
                                other => other,
                            })
                            .collect()
                    }
                    PartTarget::Devices { .. } | PartTarget::Port { .. } => unreachable!("matched above"),
                };
                let mut cmd = self.strip_edits_with(&edits, extra).map_err(ApiError::Strip)?;
                if !docs.is_empty() {
                    let copies = docs
                        .iter()
                        .map(|d| serde_json::to_value(d).expect("a library document has a JSON form"))
                        .collect();
                    cmd = if let Some(set) = cmd.parse::<SetFields>().map_err(ApiError::Cmd)? {
                        AnyCommand::of(&SetFields { copies, ..set })
                    } else if let Some(many) = cmd.parse::<SetManyFields>().map_err(ApiError::Cmd)? {
                        AnyCommand::of(&SetManyFields { copies, ..many })
                    } else {
                        Ok(cmd)
                    }
                    .map_err(ApiError::Cmd)?;
                }
                Ok(cmd)
            }
        }
    }
}

/// The reference to a library item at any version.
pub(crate) fn lib_ref(library: Uuid, item: Uuid) -> LibRef {
    LibRef {
        library: Id::from_uuid(library),
        item: Id::from_uuid(item),
        version_req: "*".to_owned(),
        extra: ew_schema::Extra::new(),
    }
}

impl Session {
    /// Why an offer does not fit the devices it is offered to, in one sentence: the reason for its one device, else for
    /// how many of them and the first ("Does not fit 3 of 12; -X1:4: Its clamp 1 takes …").
    pub fn offer_misfit_text(&self, m: &OfferMisfit) -> crate::Text {
        let reason = self.misfit_text(m.device, &m.misfit);
        if m.of < 2 {
            return reason;
        }
        let tag = ew_derive::short_tag(&self.query(), Id::from_uuid(m.device));
        text!("misfit-of", m.count.to_string(), m.of.to_string(), tag, reason)
    }

    /// Why choosing the held part `pick` for `target` would give a device that part as its own twice, which
    /// `part.assign` refuses (EW-INV-027, doc 12 §2.3): "-102F1 has it as its own part already"; `None` where it does
    /// not, for a mode that gives no own part (an added part's row, Add part…) and for a part the project does not hold.
    pub fn own_twice_text(&self, target: &PartTarget, pick: &PartPick) -> Option<crate::Text> {
        let (PartTarget::Devices { devices, mode }, PartPick::Held(copy)) = (target, pick) else {
            return None;
        };
        let from = match mode {
            AssignMode::Replace { from, added: None } | AssignMode::ReplaceEverywhere { from } => Some(*from),
            AssignMode::Own => None,
            _ => return None,
        };
        let q = self.query();
        let devs = q.devices();
        let twice = devices.iter().find(|d| {
            let Some(dev) = devs.get(Id::from_uuid(**d)) else {
                return false;
            };
            let own = dev.parts.iter().filter(|u| u.added.is_none());
            // The uses without a number that hold the part after the change: the one replaced, and those holding it.
            let count = match from {
                Some(from) => own
                    .filter(|u| u.part.copy.as_uuid() == from || u.part.copy.as_uuid() == *copy)
                    .count(),
                // Choose part…: the first use without a number replaced, else one given.
                None => 1 + own.skip(1).filter(|u| u.part.copy.as_uuid() == *copy).count(),
            };
            count > 1
        })?;
        Some(text!(
            "part-misfit-own-twice",
            ew_derive::short_tag(&q, Id::from_uuid(*twice))
        ))
    }

    /// Why the devices of `target` cannot take the part of `sheet`, which Save and use for gives them, in the words the
    /// part dialog greys it with ([`Self::own_kind_text`], [`Self::offer_misfit_text`]): `None` where they can, a part
    /// that fits only some of them too, and for any other target.
    pub fn target_refusal(&self, target: &PartTarget, sheet: &crate::PartSheet) -> Option<crate::Text> {
        let PartTarget::Devices { devices, .. } = target else {
            return None;
        };
        let (q, part) = (self.query(), sheet.read());
        if devices.is_empty() {
            return None;
        }
        // A kind the dialog does not list for them, as no device has a rail or an end bracket for its part.
        if !self.chooser_takes_kind(devices, &kind_word(&part.kind)) {
            return Some(text!("misfit-function"));
        }
        self.own_kind_of(target, part).or_else(|| {
            let own = (self.own_devices(target).into_iter()).map(|d| (Id::from_uuid(d), None));
            let added = (self.added_replaced(target).into_iter()).map(|(d, n)| (Id::from_uuid(d), Some(n)));
            let uses: Vec<_> = own.chain(added).collect();
            let misfit = self.uses_fit(&q, &uses, part).0.filter(|m| !m.stands())?;
            Some(self.offer_misfit_text(&misfit))
        })
    }

    /// The devices of `target` whose own part the choice changes, which it has to fit by their function: none for a part
    /// added or an added part replaced, which stands beside the device's function (doc 07 §5.11).
    pub fn own_devices(&self, target: &PartTarget) -> Vec<Uuid> {
        let PartTarget::Devices { devices, mode } = target else {
            return Vec::new();
        };
        let q = self.query();
        let own = |d: &Uuid| match mode {
            AssignMode::Append | AssignMode::Replace { added: Some(_), .. } => false,
            AssignMode::ReplaceAll | AssignMode::Own => true,
            AssignMode::Replace { from, added: None } | AssignMode::ReplaceEverywhere { from } => {
                (q.devices().get(Id::from_uuid(*d))).and_then(|d| d.own_part().map(|u| u.part.copy.as_uuid()))
                    == Some(*from)
            }
        };
        devices.iter().copied().filter(own).collect()
    }

    /// The added parts of `target`'s devices that the choice replaces, each by its device and number: the new part has
    /// to take what each has wired, as the own part's place does (doc 07 §3.3.1).
    pub fn added_replaced(&self, target: &PartTarget) -> Vec<(Uuid, u16)> {
        let PartTarget::Devices { devices, mode } = target else {
            return Vec::new();
        };
        let (from, one) = match mode {
            AssignMode::Replace { from, added: Some(n) } => (*from, Some(*n)),
            AssignMode::ReplaceEverywhere { from } => (*from, None),
            _ => return Vec::new(),
        };
        let q = self.query();
        let mut out = Vec::new();
        for d in devices {
            let Some(dev) = q.devices().get(Id::from_uuid(*d)) else {
                continue;
            };
            let replaced = (dev.parts.iter())
                .filter(|u| u.part.copy.as_uuid() == from)
                .filter_map(|u| u.added)
                .filter(|n| one.is_none_or(|m| m == *n));
            out.extend(replaced.map(|n| (*d, n)));
        }
        out
    }

    /// Why choosing `pick` for `target` would give a cable a part its wires do not fit, or a cabinet, its plate or a
    /// cable a part of another kind as its own, which `part.assign` refuses in the same words
    /// ([`ew_derive::kind_misfit`]); `None` where it would not, and for a target that changes no own part.
    pub fn own_kind_text(&self, target: &PartTarget, pick: &PartPick) -> Option<crate::Text> {
        self.own_kind_of(target, &self.offer_part(pick)?)
    }

    /// [`Self::own_kind_text`] of a part not picked yet.
    fn own_kind_of(&self, target: &PartTarget, part: &Part) -> Option<crate::Text> {
        let (q, own) = (self.query(), self.own_devices(target));
        (own.iter().find_map(|d| self.cable_part_misfit(*d, part)))
            .or_else(|| (own.iter()).find_map(|d| ew_derive::kind_misfit(&q, Id::from_uuid(*d), part)))
    }

    /// What lets `pick`, which can stand there, do so at the devices of `target` where their records, not a function,
    /// narrow the parts they take (a cable, a cabinet, its plate, a blanking plate: [`ew_derive::kind_stands`]); `None`
    /// for other devices, and for a target that changes no own part.
    pub fn own_kind_stands(&self, target: &PartTarget, pick: &PartPick) -> Option<crate::Text> {
        let (q, part) = (self.query(), self.offer_part(pick)?);
        let own: Vec<Id<Device>> = self.own_devices(target).into_iter().map(Id::from_uuid).collect();
        ew_derive::kind_stands_many(&q, &own, &part)
    }

    /// Why the plug `pick` does not fit the port `target` names: it closes a port of another size, or its data name none.
    /// The person may choose it all the same: he holds the plug, and a part's data may be wrong. `None` for one that fits,
    /// for a port whose size its part does not say, and for every other target.
    pub fn plug_misfit_text(&self, target: &PartTarget, pick: &PartPick) -> Option<crate::Text> {
        let PartTarget::Port { function, idx } = target else {
            return None;
        };
        let port = self.size_of_port(*function, *idx)?;
        match ew_derive::plug_size(&self.offer_part(pick)?.sections) {
            Some(plug) if plug == port => None,
            Some(plug) => Some(text!("part-misfit-plug", plug.words(), port.words())),
            None => Some(text!("part-misfit-plug-no-size")),
        }
    }

    /// The sentence that says why an offer does not fit `device` ([`OfferMisfit::misfit`], doc 07 §4.3): "It has no pin 4;
    /// -101F1:4 is wired", "Its clamp 2 takes 0.5 to 1.5 mm²; wire 102.1 is 2.5 mm²".
    pub fn misfit_text(&self, device: Uuid, misfit: &ew_derive::Misfit) -> crate::Text {
        let q = self.query();
        match misfit {
            ew_derive::Misfit::Function { part } => {
                // Both kinds in words ("A part of another kind: Coil, not Circuit breaker"), as the function kinds'
                // navigator names them, when both definitions are known.
                let kind = |def: &ew_schema::FnDef| crate::output::navigators::kind_text(def, &[]);
                let device_kind = q
                    .idx()
                    .functions_of_device(Id::from_uuid(device))
                    .filter_map(|f| q.functions().get(f).cloned())
                    .find(|f| f.role == ew_schema::FnRole::Main)
                    .and_then(|f| q.fndefs().get(f.def).cloned())
                    .and_then(|d| kind(&d.item));
                let part_kind = part.as_ref().and_then(|r| {
                    let held = q
                        .fndefs()
                        .get(ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid()))
                        .map(|c| c.item.clone());
                    let def = held.or_else(|| match self.libraries().resolve(r) {
                        Ok(LibDocument::Fndef(c)) => Some(c.item),
                        _ => None,
                    })?;
                    kind(&def)
                });
                match (part_kind, device_kind) {
                    (Some(a), Some(b)) => text!("misfit-function-kinds", a, b),
                    _ => text!("misfit-function"),
                }
            }
            ew_derive::Misfit::Contact { pins } => {
                let tag = ew_derive::short_tag(&q, Id::from_uuid(device));
                text!("misfit-contact", tag, pins.clone())
            }
            ew_derive::Misfit::MissingPin { pin } => {
                text!(
                    "misfit-pin",
                    pin.clone(),
                    ew_derive::short_tag(&q, Id::from_uuid(device))
                )
            }
            ew_derive::Misfit::PinOnOtherContact { pin, pins, is, on } => {
                // A contact of a kind, in words.
                let contact = |k: &ew_schema::ContactKind| match k {
                    ew_schema::ContactKind::No => text!("misfit-kind-no"),
                    ew_schema::ContactKind::Nc => text!("misfit-kind-nc"),
                    _ => text!("misfit-kind-co"),
                };
                let tag = ew_derive::short_tag(&q, Id::from_uuid(device));
                text!(
                    "misfit-pin-other-contact",
                    pin.clone(),
                    contact(on),
                    tag,
                    pins.clone(),
                    contact(is)
                )
            }
            ew_derive::Misfit::Many(items) => {
                let tag = ew_derive::short_tag(&q, Id::from_uuid(device));
                let join = |args: Vec<crate::TextArg>| {
                    crate::TextArg::List(ew_l10n::List::new(
                        args,
                        ew_derive::text!("part-fields-between"),
                        ew_derive::text!("part-fields-and"),
                    ))
                };
                if items
                    .iter()
                    .all(|m| matches!(m, ew_derive::ContactMisfit::Contact { .. }))
                {
                    let pins = items
                        .iter()
                        .filter_map(|m| match m {
                            ew_derive::ContactMisfit::Contact { pins } => {
                                Some(crate::TextArg::Plain(pins.clone()))
                            }
                            _ => None,
                        })
                        .collect();
                    text!("misfit-contacts", tag, join(pins))
                } else {
                    let contact = |k: &ew_schema::ContactKind| match k {
                        ew_schema::ContactKind::No => text!("misfit-kind-no"),
                        ew_schema::ContactKind::Nc => text!("misfit-kind-nc"),
                        _ => text!("misfit-kind-co"),
                    };
                    let parts = items
                        .iter()
                        .map(|m| {
                            crate::TextArg::Text(match m {
                                ew_derive::ContactMisfit::Contact { pins } => {
                                    text!("misfit-item-contact", pins.clone())
                                }
                                ew_derive::ContactMisfit::PinOnOtherContact { pin, pins, on, .. } => {
                                    text!(
                                        "misfit-item-other-contact",
                                        pins.clone(),
                                        pin.clone(),
                                        contact(on)
                                    )
                                }
                                ew_derive::ContactMisfit::MissingPin { pin } => {
                                    text!("misfit-item-pin", pin.clone())
                                }
                            })
                        })
                        .collect();
                    text!("misfit-many", tag, join(parts))
                }
            }
            ew_derive::Misfit::ClampTooSmall {
                pin,
                takes,
                wire,
                csa,
            } => {
                let (min, max) = (takes.0.to_string(), takes.1.to_string());
                // The wire's size as given (`2.5 mm²`, `AWG14`).
                let csa = ew_l10n::TextArg::Measured(ew_derive::csa_with_unit(csa).unwrap_or_default());
                match q.get::<ew_derive::WireNumbers>(()).number(*wire) {
                    Some(n) => text!("misfit-clamp", pin.clone(), min, max, n.label.clone(), csa),
                    None => text!("misfit-clamp-unnumbered", pin.clone(), min, max, csa),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_round_trip_their_words() {
        for v in OfferView::ALL {
            assert_eq!(OfferView::from_word(v.word()), Some(v));
        }
        assert_eq!(OfferView::from_word("everything"), None);
    }

    #[test]
    fn a_category_prefix_matches_by_level() {
        let id = |s: &str| ew_mltext::Ident::from_input(s).unwrap();
        let cat = (id("ProtectionOvercurrent"), id("MCB"), id("1P+N"));
        assert!(category_matches(Some(&cat), &[]));
        assert!(category_matches(Some(&cat), &["ProtectionOvercurrent".into()]));
        assert!(category_matches(
            Some(&cat),
            &["ProtectionOvercurrent".into(), "MCB".into()]
        ));
        assert!(!category_matches(Some(&cat), &["Switching".into()]));
        assert!(!category_matches(None, &["ProtectionOvercurrent".into()]));
    }
}
