// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parts, the one place for parts (doc 07 §5): what its list finds ([`Session::parts_find`]), where a part lives
//! ([`Lives`], doc 07 §5.8), what the open sheet lacks ([`Session::sheet_lacks`]) and Keep in my parts
//! ([`Session::keep_in_my_parts`]). The open part is a [`PartSheet`]: the part as a value with the texts as typed and
//! their messages, read, checked and saved by the session's part editing.

use ew_derive::part_fields::{Group as G, Lack, PneuKind};
use std::collections::BTreeSet;

use ew_ids::{Id, Uuid, v5};
use ew_library::Tier;
use ew_schema::{Kind, LibCopy, LibDocument, Part, Sha256};
use serde_json::Value;

use crate::commands::{KeepPart, KeptCopy};
use crate::part_editor::{PartDraftError, PartSheet, message, said};
use crate::part_offers::lib_ref;
use crate::{AnyCommand, OfferView, PartOffer, PartOfferQuery, PartPick, Session};

/// Where a part lives, as a person sees it (doc 07 §5.8).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Lives {
    /// A part of My parts: his, changed freely, there in his next project.
    Mine,
    /// A starter part, or a part of a library he cannot write, by the library's name: never changed, made his own.
    NotMine {
        /// The library's name.
        library: String,
        /// Whether it is a part of the program's own starter content.
        starter: bool,
    },
    /// A part the project holds that no library he can read has: changed freely, for this project.
    OnlyHere,
    /// A new part, not saved yet.
    New,
}

/// Everything of a project that uses a part ([`Session::part_uses`]).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PartUses {
    /// The devices that have it as a part (a cable, a terminal and a cabinet among them), each with its tag.
    pub devices: Vec<(Uuid, String)>,
    /// The strips that carry it: as an accessory of their own, one their terminals' parts bring, or their end brackets.
    pub strips: Vec<(Uuid, String)>,
    /// Its other uses in words, counted by kind: "2 rails and ducts", "the workshop stock".
    pub others: Vec<crate::Text>,
}

/// What Incomplete narrows the list to (doc 07 §5.7): nothing, the parts that lack something a feature needs, or
/// the parts that lack one field (the order list's toast: the order number), whatever reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lacking {
    /// Every part: the list is not narrowed.
    #[default]
    Off,
    /// The parts that lack something a feature needs (a warning, doc 07 §5.7), or name a part he does not have.
    Something,
    /// The parts that have the declared field and lack its value.
    Field(&'static ew_derive::part_fields::PartField),
}

/// The list's scopes (doc 07 §5.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PartScope {
    /// Every part: the project's and the libraries'.
    #[default]
    All,
    /// The parts the project holds, used or not.
    Project,
    /// The parts of My parts.
    Mine,
    /// The set an import has just brought, while it applies (doc 07 §5.9): its rows, not found by a search.
    Import,
    /// The project's workshop stock (doc 07 §5.10): the parts of In this project that stand in it, in its order.
    Stock,
}

impl PartScope {
    /// The scopes, in the list's order.
    pub const ALL: [PartScope; 5] = [
        PartScope::All,
        PartScope::Project,
        PartScope::Mine,
        PartScope::Import,
        PartScope::Stock,
    ];

    /// The scopes' words, in the list's order: the closed set `parts.find`'s `scope` takes.
    pub const WORDS: [&'static str; 5] = {
        let mut out = [""; 5];
        let mut i = 0;
        while i < out.len() {
            out[i] = PartScope::ALL[i].word();
            i += 1;
        }
        out
    };

    /// The scope's word in `parts.find`.
    pub const fn word(self) -> &'static str {
        match self {
            PartScope::All => "all",
            PartScope::Project => "project",
            PartScope::Mine => "mine",
            PartScope::Import => "import",
            PartScope::Stock => "stock",
        }
    }
}

/// A row of the list: the part as the choosers offer it, where it lives and whether it lacks something.
#[derive(Clone, PartialEq, Debug)]
pub struct PartFound {
    /// The part, its numbers and its description.
    pub offer: PartOffer,
    /// Where it lives.
    pub lives: Lives,
    /// The copy ID it has, or would have, in the project.
    pub copy: Uuid,
    /// What the features lack of it ([`ew_derive::part_fields::lacks`]), each in Ready for's sentence: what its row's
    /// dot says.
    pub lacks: Vec<Lack>,
    /// Whether My parts has it too, while the project holds it only on a copy of its own (a Keep taken back): Keep in
    /// my parts brings the project onto My parts' copy.
    pub mine_too: bool,
    /// The fields that name a part neither the project nor a library he has holds ([`Session::names_missing`]).
    pub missing: Vec<&'static str>,
}

impl PartFound {
    /// Whether it lacks something: a datum a feature cannot do without (a warning, not a default's note), or a part a
    /// field names that no one holds.
    pub fn lacks_something(&self) -> bool {
        self.lacks.iter().any(Lack::is_warning) || !self.missing.is_empty()
    }

    /// The part as `parts.open` names it: `id:<copy>` for a part the project holds, `lib:<library>/<item>` else.
    pub fn param(&self) -> String {
        match self.offer.pick {
            PartPick::Held(c) => format!("id:{c}"),
            PartPick::Library { library, item } => format!("lib:{library}/{item}"),
        }
    }
}

impl Session {
    /// Where item `item` of library `library` lives: My parts, the project, or a library he cannot write (the starter's
    /// one of them). A copy of a library that is not installed (a colleague's parts, a library removed), or of an item
    /// My parts has no more (taken out of it), is only in this project: the project carries it, and it is his to change
    /// and to keep (doc 07 §5.8).
    pub(crate) fn lives_in(&self, library: Uuid, item: Uuid) -> Lives {
        if library == self.query().project().id.as_uuid() {
            return Lives::OnlyHere;
        }
        let registry = self.libraries();
        match registry.libraries().into_iter().find(|l| l.id == library) {
            Some(l) if l.key == crate::eplan::USER_PARTS_KEY && l.writable => {
                match registry.resolve(&lib_ref(library, item)) {
                    Ok(_) => Lives::Mine,
                    Err(_) => Lives::OnlyHere,
                }
            }
            Some(l) => Lives::NotMine {
                starter: l.key == ew_library::STARTER_PARTS_KEY || l.tier == Tier::System,
                library: l.name,
            },
            None => Lives::OnlyHere,
        }
    }

    /// The copy of part `item` of library `library` that leads where My parts and the project each hold one (doc 07
    /// §5.8), and which it is: the newer of the two, My parts' on a tie; of any other library the project's copy, else
    /// the library's. What the part's sheet shows and what a Save goes on from. `None` where nothing holds the part.
    pub(crate) fn leading_part(&self, library: Uuid, item: Uuid) -> Option<(LibCopy<Part>, PartPick)> {
        let held = (self.query().parts().iter())
            .find(|(_, c)| c.library_id.as_uuid() == library && c.item_id.as_uuid() == item)
            .map(|(_, c)| (**c).clone());
        let own = self.own_part(library, item);
        match (held, own) {
            (Some(h), Some(m)) if !newer(&h.version, &m.version) => {
                Some((m, PartPick::Library { library, item }))
            }
            (Some(h), _) => {
                let id = h.id.as_uuid();
                Some((h, PartPick::Held(id)))
            }
            (None, own) => own
                .or_else(|| match self.libraries().resolve(&lib_ref(library, item)) {
                    Ok(LibDocument::Part(c)) => Some(c),
                    _ => None,
                })
                .map(|c| (c, PartPick::Library { library, item })),
        }
    }

    /// The name a person reads for the installed library `library` ([`library_words`]); `None` for one not installed.
    pub fn library_words(&self, library: Uuid) -> Option<crate::Text> {
        self.libraries()
            .libraries()
            .iter()
            .find(|l| l.id == library)
            .map(library_words)
    }

    /// Where the open sheet's part lives.
    pub fn sheet_lives(&self, sheet: &PartSheet) -> Lives {
        match (sheet.new, sheet.source) {
            (false, Some((library, item))) => self.lives_in(library, item),
            _ => Lives::New,
        }
    }

    /// The part of the open sheet as its texts give it now, else as they last read ([`Session::reread`]); an identity
    /// field left empty (a part number, a maker), which a part cannot be without, is read as the part it was opened
    /// with gives it, and Ready for and the fields say it lacks ([`sheet_empty_identity`]).
    pub fn sheet_part(&self, sheet: &PartSheet) -> Part {
        let held;
        let sheet = if sheet_empty_identity(sheet).is_empty() {
            sheet
        } else {
            held = self.with_held_identity(sheet);
            &held
        };
        if (sheet.new || sheet.own)
            && let Ok(p) = self.sectioned_item(sheet)
        {
            return p;
        }
        self.draft_part(sheet)
            .map(|(p, _)| p)
            .unwrap_or_else(|_| sheet.read.clone())
    }

    /// After a change of the open sheet: the part as its texts give it now becomes the one they last read, which the
    /// sheet's rows and groups and Ready for follow; while a text does not read, the last one stays.
    pub fn reread(&self, sheet: &mut PartSheet) {
        if self.sheet_reads(sheet) {
            let q = self.query();
            sheet.read = self.sheet_part(sheet);
            sheet.listed = self.listed_under(&q, &sheet.read);
            sheet.fndefs = self.part_fndefs(&q, &sheet.read);
            sheet.functions = self.part_functions(&q, &sheet.read);
        }
    }

    /// Whether the open sheet's texts read as a part: where they do not (a field typed wrong, a table row not filled
    /// in yet), [`Session::sheet_part`] is the part as it was opened, and Ready for keeps what it said.
    pub fn sheet_reads(&self, sheet: &PartSheet) -> bool {
        let held;
        let sheet = if sheet_empty_identity(sheet).is_empty() {
            sheet
        } else {
            held = self.with_held_identity(sheet);
            &held
        };
        if sheet.new || sheet.own {
            self.sectioned_item(sheet).is_ok()
        } else {
            self.draft_part(sheet).is_ok()
        }
    }

    /// Whether Save of the open sheet, a saved part's, would find nothing to save: its texts give the part it was opened
    /// with.
    pub fn sheet_unchanged(&self, sheet: &PartSheet) -> bool {
        !sheet.new && (self.sectioned_item(sheet)).is_ok_and(|p| p == sheet.original)
    }

    /// Where Listed under proposes the open sheet's part is listed while it names nothing: its main function's
    /// category as the sheet last read it ([`Session::reread`]), as `a/b/c` the field takes; `None` where it names one
    /// or has no function.
    pub fn proposed_category(&self, sheet: &PartSheet) -> Option<String> {
        if !sheet.text("category").trim().is_empty() {
            return None;
        }
        let (a, b, c) = sheet.listed.as_ref()?;
        Some(format!("{}/{}/{}", a.as_str(), b.as_str(), c.as_str()))
    }

    /// What the open sheet's part lacks, as Ready for and the fields show it.
    pub fn sheet_lacks(&self, sheet: &PartSheet) -> Vec<Lack> {
        let part = self.sheet_part(sheet);
        let fndefs = self.part_fndefs(&self.query(), &part);
        ew_derive::part_fields::lacks_with_empty(&part, &fndefs, &sheet_empty_identity(sheet))
    }

    /// The sheet with each identity field it holds empty given the text of the part it was opened with, its message
    /// gone: what the rest of the sheet reads as while the field waits. A new part, which was opened with no maker,
    /// reads as made by `-`, as it is numbered `-`: its pieces make its kind before he names it (doc 07 §5.14 rule 3).
    fn with_held_identity(&self, sheet: &PartSheet) -> PartSheet {
        let mut held = sheet.clone();
        for field in sheet_empty_identity(sheet) {
            let text = match field {
                "part_number" => sheet.original.part_number.as_str().to_owned(),
                _ => ew_derive::manufacturer_name(&self.query(), &sheet.original.manufacturer),
            };
            let text = if text.is_empty() && sheet.new {
                "-".to_owned()
            } else {
                text
            };
            held.set_text(field, &text);
            held.set_message(field, None);
        }
        held
    }

    /// The part copies the project uses: those on its parts list (`bom_rows` in component mode), the parts the Parts
    /// panel lists ("No parts in use yet" where there are none). A copy the project only holds (its workshop stock, a
    /// starter accessory) is not among them.
    pub fn parts_in_use(&self) -> std::collections::BTreeSet<Uuid> {
        let q = self.query();
        q.get::<ew_derive::BomRows>(ew_derive::BomMode::Component)
            .iter()
            .map(|r| r.key.part.as_uuid())
            .collect()
    }

    /// The devices of the project that use the held copy `copy`, each with its tag, in the tags' order.
    pub fn part_users(&self, copy: Uuid) -> Vec<(Uuid, String)> {
        let q = self.query();
        let mut out: Vec<(Uuid, String)> = q
            .devices()
            .iter()
            .filter(|(_, d)| d.parts.iter().any(|u| u.part.copy.as_uuid() == copy))
            .map(|(id, _)| (id.as_uuid(), ew_derive::short_tag(&q, id)))
            .collect();
        out.sort_by(|a, b| ew_mltext::natural_cmp(&a.1, &b.1));
        out
    }

    /// Everything of the project that uses the held copy `copy`, by the kind of the use ([`PartUses`]): each link of the
    /// link table that names a part copy, so that a kind of use added later is counted here too.
    pub fn part_uses(&self, copy: Uuid) -> PartUses {
        let strips = self.accessory_strips(copy);
        let mut counts: Vec<(&'static str, usize)> = Vec::new();
        for (link, (kind, id)) in
            ew_commands::commands::part_copy_uses(self.engine.model(), Id::from_uuid(copy))
        {
            let on_strip =
                link.field.starts_with("strip.accessories") || link.field.starts_with("accessory_");
            let words = match (kind, link.field) {
                (ew_schema::Kind::Device, "parts[].part.copy") => continue,
                (ew_schema::Kind::Device, _)
                    if on_strip && strips.iter().any(|(s, _)| *s == id.as_uuid()) =>
                {
                    continue;
                }
                (ew_schema::Kind::Device, "gland.copy") => key!("part-use-glands"),
                (ew_schema::Kind::Project, f) if f.starts_with("settings.workshop.stock") => {
                    key!("part-use-stock")
                }
                (ew_schema::Kind::Carrier, _) => key!("part-use-carriers"),
                (ew_schema::Kind::Connection, _) => key!("part-use-connections"),
                _ => key!("part-use-places"),
            };
            match counts.iter_mut().find(|(k, _)| *k == words) {
                Some((_, n)) => *n += 1,
                None => counts.push((words, 1)),
            }
        }
        PartUses {
            devices: self.part_users(copy),
            strips,
            others: (counts.into_iter())
                .map(|(k, n)| crate::package::counted(k, n))
                .collect(),
        }
    }

    /// The command that gives the uses of the held copy `from` that are no device's part and no strip's accessory
    /// ([`PartUses::others`]) the held copy `to`, each with everything it chose: `part.keep`, which moves every use.
    ///
    /// # Errors
    ///
    /// [`ApiError::Cmd`] where the command cannot be written.
    pub fn move_uses_command(&self, from: Uuid, to: Uuid) -> Result<AnyCommand, crate::ApiError> {
        AnyCommand::of(&keep_command((from, to), &[], Vec::new())).map_err(crate::ApiError::Cmd)
    }

    /// Ready for of the open sheet's part: every feature that reads it, one entry each.
    pub fn sheet_ready(&self, sheet: &PartSheet) -> Vec<ew_derive::part_fields::Ready> {
        let part = self.sheet_part(sheet);
        let fndefs = self.part_fndefs(&self.query(), &part);
        ew_derive::part_fields::ready_for_with_empty(&part, &fndefs, &sheet_empty_identity(sheet))
    }

    /// The list of Parts: the parts that match `text` (as the choosers match it) in `scope`, of `kind` when given,
    /// narrowed by `lacking` ([`Lacking`]), each with where it lives; at most `limit` rows. The scope of an import's set
    /// finds nothing: its rows are the set's; the stock's finds its parts in its order.
    pub fn parts_find(
        &self,
        text: &str,
        scope: PartScope,
        kind: Option<&str>,
        lacking: Lacking,
        lang: Option<String>,
        limit: usize,
    ) -> Vec<PartFound> {
        if scope == PartScope::Import {
            return Vec::new();
        }
        let offers = self.part_offers(&PartOfferQuery {
            text: text.to_owned(),
            // Every kind, a cable gland too, which a device's choosers leave out.
            kinds: kind.map_or_else(crate::part_kinds, |k| vec![k.to_owned()]),
            view: if matches!(scope, PartScope::Project | PartScope::Stock) {
                OfferView::Project
            } else {
                OfferView::All
            },
            include_inactive: true,
            lang,
            ..PartOfferQuery::default()
        });
        let q = self.query();
        let mut out = Vec::new();
        for offer in offers {
            let (library, part, copy, item) = match offer.pick {
                PartPick::Held(c) => {
                    let Some(copy) = q.parts().get(Id::from_uuid(c)) else {
                        continue;
                    };
                    (
                        copy.library_id.as_uuid(),
                        copy.item.clone(),
                        c,
                        copy.item_id.as_uuid(),
                    )
                }
                PartPick::Library { library, item } => {
                    let Ok(LibDocument::Part(c)) = self.libraries().resolve(&lib_ref(library, item)) else {
                        continue;
                    };
                    let copy: Id<Part> = v5::lib_copy_id(library, item);
                    (library, c.item, copy.as_uuid(), item)
                }
            };
            let lives = self.lives_in(library, item);
            let mine_too = lives == Lives::OnlyHere && self.in_my_parts(item);
            if scope == PartScope::Mine && lives != Lives::Mine {
                continue;
            }
            let missing = self.names_missing(&part);
            let fndefs = self.part_fndefs(&q, &part);
            let lacks = ew_derive::part_fields::lacks(&part, &fndefs);
            let shown = match lacking {
                Lacking::Off => true,
                Lacking::Something => lacks.iter().any(Lack::is_warning) || !missing.is_empty(),
                Lacking::Field(field) => ew_derive::part_fields::lacks_field(&part, &fndefs, field),
            };
            if !shown {
                continue;
            }
            out.push(PartFound {
                offer,
                lives,
                copy,
                lacks,
                mine_too,
                missing,
            });
            if out.len() >= limit && scope != PartScope::Stock {
                break;
            }
        }
        // The stock: its parts in its order of preference.
        if scope == PartScope::Stock {
            let stock = self.stock();
            out.retain(|f| stock.contains(&f.copy));
            out.sort_by_key(|f| stock.iter().position(|c| *c == f.copy));
            out.truncate(limit);
        }
        out
    }

    /// What a list that offers parts leaves out, so that a part is one entry wherever it is offered (doc 07 §5.8): the
    /// one rule for Parts' list, the part dialog, the device browser, the layout's offers and Properties' Parts row.
    pub fn not_offered(&self) -> NotOffered {
        let q = self.query();
        let project = q.project().id.as_uuid();
        let libs = self.libraries().libraries();
        let only_here = |lib: Uuid| lib == project || !libs.iter().any(|l| l.id == lib);
        let (here, kept): (Vec<_>, Vec<_>) =
            (q.parts().iter()).partition(|(_, c)| only_here(c.library_id.as_uuid()));
        let kept: BTreeSet<Uuid> = kept.iter().map(|(_, c)| c.item_id.as_uuid()).collect();
        NotOffered {
            copies: (here.iter())
                .filter(|(_, c)| kept.contains(&c.item_id.as_uuid()))
                .filter(|(id, _)| !ew_commands::commands::part_copy_named(self.engine.model(), *id))
                .map(|(id, _)| id.as_uuid())
                .collect(),
            items: here.iter().map(|(_, c)| c.item_id.as_uuid()).collect(),
        }
    }

    /// The fields of part `p` that name a part neither the project nor a library he has holds (a part kept in My parts
    /// before what it names was kept with it), by their paths in the declaration (`accessories[].part`,
    /// `sections.enclosure.plate`): the part is offered all the same, and its row and its sheet say what it lacks.
    pub fn names_missing(&self, p: &Part) -> Vec<&'static str> {
        let q = self.query();
        let found = |r: &ew_schema::LibRef| {
            q.parts()
                .contains(v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid()))
                || self.libraries().resolve(r).is_ok()
        };
        let mut out = Vec::new();
        if p.accessories.iter().any(|a| !found(&a.part)) {
            out.push("accessories[].part");
        }
        if (p.sections.enclosure.as_ref().and_then(|e| e.plate.as_ref())).is_some_and(|r| !found(r)) {
            out.push("sections.enclosure.plate");
        }
        out
    }

    /// Whether My parts holds item `item`: a part the project holds only on a copy of its own may be his too (kept
    /// before, the project's step taken back since), and its row says so.
    pub fn in_my_parts(&self, item: Uuid) -> bool {
        crate::eplan::find_user_parts_library(self.libraries())
            .is_some_and(|l| self.own_part_number(l, item).is_some())
    }

    /// Whether the copy of item `item` of library `library` is only in this project ([`Session::lives_in`]).
    pub(crate) fn only_here(&self, library: Uuid, item: Uuid) -> bool {
        self.lives_in(library, item) == Lives::OnlyHere
    }

    /// Keep in my parts (doc 07 §5.8), one part or several: the parts of the project's copies `copies` (each only in this
    /// project) written into My parts as items of their own, with the parts only in this project that they name (their
    /// plate, what they come with, a piece's symbol, their bus symbol), all in one write; and the `part.keep` that
    /// embeds them and moves every use of each project's copy to its kept one with what it chose, in one undo step.
    /// The project's own copies stay, unused, until purged. A part taken out of My parts goes back as the item it was: the
    /// project's copy is that item's, and no use of it moves.
    ///
    /// # Errors
    ///
    /// [`PartDraftError::Refused`] (`reason-part-keep`) when a copy is not a part only in this project;
    /// [`PartDraftError::Field`] on `part` when My parts cannot be made or written, or on `part_number` when My parts
    /// holds another part of the maker and number of one of them; nothing is written then.
    pub fn keep_in_my_parts(&mut self, copies: &[Uuid]) -> Result<KeptParts, PartDraftError> {
        let held: Vec<LibCopy<Part>> = {
            let q = self.query();
            copies
                .iter()
                .map(|c| {
                    q.parts()
                        .get(Id::from_uuid(*c))
                        .filter(|c| self.only_here(c.library_id.as_uuid(), c.item_id.as_uuid()))
                        .map(|c| (**c).clone())
                })
                .collect::<Option<_>>()
                .ok_or(PartDraftError::Refused(key!("reason-part-keep")))?
        };
        let lib = self.my_parts_to_keep().map_err(PartDraftError::Field)?;
        // A part My parts holds already (kept before, the project's step taken back since) is not refused: the project
        // takes My parts' copy of it, as Keep does for a part it names.
        let mut kept = Kept::default();
        let mut tos = Vec::new();
        for c in &held {
            let (item, _) = self.keep_item(c.library_id.as_uuid(), c.item_id.as_uuid(), lib, &mut kept)?;
            tos.push(v5::lib_copy_id::<Part>(lib, item).as_uuid());
        }
        // The parts named beside them are said; the parts asked for are not.
        kept.with
            .retain(|(item, _)| !held.iter().any(|c| c.item_id.as_uuid() == *item));
        let copies = self.write_kept(lib, &kept)?;
        let mut moves = kept.moves.clone();
        // The first part asked for is the step's own.
        moves.sort_by_key(|(from, _)| *from != held[0].id.as_uuid());
        let command = (moves.split_first())
            .map(|(first, also)| AnyCommand::of(&keep_command(*first, also, copies)))
            .transpose()
            .map_err(|_| {
                PartDraftError::Field(crate::part_editor::said("part", text!("error-part-internal")))
            })?;
        Ok(KeptParts {
            command,
            copies: tos,
            with: kept.with.into_iter().map(|(_, w)| w).collect(),
            as_there: kept.as_there,
        })
    }

    /// Points every reference of `value` (a part's, a symbol's or a function definition's `lib/` JSON form, its maker
    /// aside) that names a copy only in this project at that item kept in My parts `lib`, keeping it into `kept` with
    /// what it names in turn ([`Session::keep_item`]). A reference to an installed library stays as it is; one that
    /// names nothing the project holds stays too, and the closure then says so.
    pub(crate) fn keep_named(
        &self,
        value: &mut Value,
        lib: Uuid,
        kept: &mut Kept,
    ) -> Result<(), PartDraftError> {
        ew_commands::commands::each_lib_ref(value, &mut |library, item| {
            if !self.only_here(library, item) || self.held_doc(library, item).is_none() {
                return Ok(None);
            }
            let (item, version) = self.keep_item(library, item, lib, kept)?;
            // What goes back to My parts is the item the reference names.
            Ok((library != lib).then_some((lib, item, version)))
        })
    }

    /// The copy the project holds of item `item` of library `library`: a part, a symbol or a function definition.
    fn held_doc(&self, library: Uuid, item: Uuid) -> Option<LibDocument> {
        let q = self.query();
        let of = |l: Uuid, i: Uuid| l == library && i == item;
        (q.parts().iter())
            .find(|(_, c)| of(c.library_id.as_uuid(), c.item_id.as_uuid()))
            .map(|(_, c)| LibDocument::Part((**c).clone()))
            .or_else(|| {
                (q.symbols().iter())
                    .find(|(_, c)| of(c.library_id.as_uuid(), c.item_id.as_uuid()))
                    .map(|(_, c)| LibDocument::Symbol((**c).clone()))
            })
            .or_else(|| {
                (q.fndefs().iter())
                    .find(|(_, c)| of(c.library_id.as_uuid(), c.item_id.as_uuid()))
                    .map(|(_, c)| LibDocument::Fndef((**c).clone()))
            })
    }

    /// Keeps the project's copy of item `item` of library `library` (only in this project) in My parts `lib` with what
    /// it names: the item and version My parts holds it under then. My parts holding it already (kept before, or in
    /// this keep) leaves it there, a part said where it is otherwise ([`AsThere`]); but a part whose project's copy is
    /// the newer one is written over it (doc 07 §5.8). A part of its maker and number that My parts holds as another
    /// item refuses it.
    fn keep_item(
        &self,
        library: Uuid,
        item: Uuid,
        lib: Uuid,
        kept: &mut Kept,
    ) -> Result<(Uuid, String), PartDraftError> {
        if let Some(v) = kept.versions.get(&item) {
            return Ok((item, v.clone()));
        }
        let doc = self
            .held_doc(library, item)
            .ok_or(PartDraftError::Refused(key!("reason-part-keep")))?;
        let kind = doc.kind().unwrap_or(Kind::Part);
        let copy = doc.copy_meta().map(|c| (c.id, c.version.to_owned()));
        let mine = self.libraries().documents(lib, kind);
        let leads = |c: &str| kind == Kind::Part && copy.as_ref().is_some_and(|(_, v)| newer(v, c));
        if let Some((there, c)) = (mine.iter())
            .find_map(|d| Some((d, d.copy_meta().filter(|c| c.item_id.as_uuid() == item)?)))
            .filter(|(_, c)| !leads(c.version))
        {
            if let (LibDocument::Part(p), Some((from, _))) = (&doc, &copy) {
                // Its uses move to My parts' copy, and the move is said by maker and number.
                kept.moves.push((*from, c.id));
                kept.items.push(item);
                let maker = ew_derive::manufacturer_name(&self.query(), &p.item.manufacturer);
                let words = format!("{maker} {}", p.item.part_number.as_str());
                kept.with.push((item, words.trim().to_owned()));
                // What the project's copy names moves with it, said as well.
                kept.versions.insert(item, c.version.to_owned());
                if let Ok(mut value) = serde_json::to_value(&p.item) {
                    self.keep_named(&mut value, lib, kept)?;
                    if let (LibDocument::Part(t), Ok(mut item)) =
                        (there, serde_json::from_value::<Part>(value))
                    {
                        // The maker is the one it was found by.
                        item.manufacturer = t.item.manufacturer.clone();
                        let here = LibDocument::Part(LibCopy { item, ..p.clone() });
                        let mut fields = crate::classify_update(&here, there).fields;
                        fields.retain(|f| f.member != "meta");
                        if !fields.is_empty() {
                            kept.as_there.push(AsThere {
                                part: p.item.part_number.as_str().to_owned(),
                                newer: newer(c.version, &p.version),
                                fields,
                            });
                        }
                    }
                }
            }
            return Ok((item, c.version.to_owned()));
        }
        let version = copy.as_ref().map(|(_, v)| v.clone()).unwrap_or_default();
        match doc {
            LibDocument::Part(c) => self.keep_part(&c, lib, kept)?,
            LibDocument::Symbol(c) => {
                kept.versions.insert(item, version.clone());
                let new = crate::part_new::finish(self.rehome(&c, lib, kept)?, LibDocument::Symbol);
                kept.written.push(LibDocument::Symbol(new));
            }
            LibDocument::Fndef(c) => {
                kept.versions.insert(item, version.clone());
                let new = crate::part_new::finish(self.rehome(&c, lib, kept)?, LibDocument::Fndef);
                kept.written.push(LibDocument::Fndef(new));
            }
            _ => return Err(PartDraftError::Refused(key!("reason-part-keep"))),
        }
        Ok((item, version))
    }

    /// Keeps the project's part copy `c` (only in this project; its item as `c` holds it, which may be its sheet's
    /// texts) in My parts `lib` as the same item with what it names, into `kept`: its maker made there, its uses moving
    /// to the kept copy. One taken out of My parts goes back at the version the project has, or the next where it is
    /// not what the project's copy says (a part it names is kept with it); nothing moves then. A part of its maker and
    /// number that My parts holds as another item refuses it.
    pub(crate) fn keep_part(
        &self,
        c: &LibCopy<Part>,
        lib: Uuid,
        kept: &mut Kept,
    ) -> Result<(), PartDraftError> {
        let item = c.item_id.as_uuid();
        kept.versions.insert(item, c.version.clone());
        let maker = ew_derive::manufacturer_name(&self.query(), &c.item.manufacturer);
        let number = c.item.part_number.as_str().to_owned();
        let parts: Vec<Part> = (self.libraries().documents(lib, Kind::Part).into_iter())
            .filter_map(|d| match d {
                // Itself, which the newer copy is written over.
                LibDocument::Part(m) if m.item_id == c.item_id && newer(&c.version, &m.version) => None,
                LibDocument::Part(m) => Some(m.item),
                _ => None,
            })
            .collect();
        if let Some(there) = self.same_part(&parts, &number, &maker) {
            return Err(crate::part_new::part_exists(there.part_number.as_str(), &maker));
        }
        let back = c.library_id.as_uuid() == lib;
        let mut new = self.rehome(c, lib, kept)?;
        // Kept already as a part another of them names: it is what `c` says.
        kept.written
            .retain(|d| d.copy_meta().is_none_or(|m| m.item_id.as_uuid() != item));
        kept.with.retain(|(i, _)| *i != item);
        if c.item.manufacturer.library.as_uuid() != lib
            || self.libraries().resolve(&c.item.manufacturer).is_err()
        {
            new.item.manufacturer = self.my_maker(lib, &maker, &new.item.meta, &mut kept.written)?;
        }
        if !back {
            new.item.meta.extra.remove("source");
            kept.moves.push((c.id.as_uuid(), new.id.as_uuid()));
            kept.items.push(item);
        } else if new.item != c.item
            && let Some(next) = ew_schema::next_patch(&c.version)
        {
            new.version = next;
        }
        let new = crate::part_new::finish(new, LibDocument::Part);
        kept.with
            .push((item, format!("{maker} {number}").trim().to_owned()));
        kept.written.push(LibDocument::Part(new));
        Ok(())
    }

    /// The project's copy `c` as the same item of My parts `lib`, its references to copies only in this project kept
    /// with it; its hash is the caller's to take.
    fn rehome<T>(&self, c: &LibCopy<T>, lib: Uuid, kept: &mut Kept) -> Result<LibCopy<T>, PartDraftError>
    where
        T: serde::Serialize + serde::de::DeserializeOwned,
    {
        let bad = |e: serde_json::Error| PartDraftError::Field(said("part", crate::serde_error_text(&e)));
        let mut value = serde_json::to_value(&c.item).map_err(bad)?;
        self.keep_named(&mut value, lib, kept)?;
        Ok(LibCopy {
            id: v5::lib_copy_id(lib, c.item_id.as_uuid()),
            v: c.v,
            library_id: Id::from_uuid(lib),
            item_id: c.item_id,
            version: c.version.clone(),
            sha256: Sha256([0; 32]),
            item: serde_json::from_value(value).map_err(bad)?,
        })
    }

    /// Library `lib` could not be written, for the reason `why`: named as a person reads it
    /// (`LibraryInfo::display_name`); a library no longer among the registry's says that and the way back, never its
    /// identifier.
    pub(crate) fn library_failed(&self, lib: Uuid, why: &str) -> crate::part_editor::DraftMessage {
        match self.libraries().library_name(lib) {
            Some(name) => message("part", key!("error-part-library"), &[&name, why]),
            None => message("part", key!("error-part-library-gone"), &[]),
        }
    }

    /// Writes what `kept` keeps into My parts `lib` in one write and reads the closure of `refs` (the parts asked for)
    /// back from it: the documents a command embeds. Where the closure cannot be read, what was written is taken out
    /// again and the refusal names the part in words.
    pub(crate) fn write_kept(&mut self, lib: Uuid, kept: &Kept) -> Result<Vec<Value>, PartDraftError> {
        // What My parts holds of them now, to put back where the closure cannot be read.
        let mut before: Vec<LibDocument> = Vec::new();
        for d in &kept.written {
            if let (Some(kind), Some(new)) = (d.kind(), d.copy_meta()) {
                before.extend(
                    (self.libraries().documents(lib, kind).into_iter())
                        .filter(|d| d.copy_meta().is_some_and(|c| c.item_id == new.item_id)),
                );
            }
        }
        if !kept.written.is_empty()
            && let Err(e) = self.write_documents(lib, &kept.written, &kept.files)
        {
            return Err(PartDraftError::Field(self.library_failed(lib, &e.to_string())));
        }
        // Every part kept comes into the project, whatever names it (its uses move to it).
        let refs: Vec<_> = kept.items.iter().map(|i| lib_ref(lib, *i)).collect();
        match self.closure_docs(&refs) {
            Ok(docs) => Ok(docs.iter().filter_map(|d| serde_json::to_value(d).ok()).collect()),
            Err(e) => {
                let mut by_kind: std::collections::BTreeMap<Kind, Vec<Uuid>> = Default::default();
                for d in &kept.written {
                    if let (Some(k), Some(c)) = (d.kind(), d.copy_meta()) {
                        by_kind.entry(k).or_default().push(c.item_id.as_uuid());
                    }
                }
                let mut taken_back = true;
                for (k, items) in by_kind {
                    taken_back &= self.libraries_mut().remove(lib, k, &items).is_ok();
                }
                taken_back &= before.is_empty() || self.libraries_mut().write(lib, &before).is_ok();
                if !taken_back {
                    // What could not be taken back stands in My parts: said by maker and number.
                    let standing: Vec<&str> = kept.with.iter().map(|(_, w)| w.as_str()).collect();
                    let standing = standing.join(", ");
                    return Err(PartDraftError::Field(match self.libraries().library_name(lib) {
                        Some(name) => {
                            message("part", key!("error-part-take-back-failed"), &[&name, &standing])
                        }
                        None => self.library_failed(lib, &standing),
                    }));
                }
                Err(self.save_error(lib, &e))
            }
        }
    }

    /// My parts, made where it is not there yet, to keep a part in: else why not, each case in its own words: a window
    /// with no folder of its own for it, or a folder where it cannot be made (a drive that is not there, a folder that
    /// cannot be written), with the folder and the reason.
    pub(crate) fn my_parts_to_keep(&mut self) -> Result<Uuid, crate::part_editor::DraftMessage> {
        let dir = self.libraries().tiers().user.clone();
        let ids = self.ids();
        crate::eplan::user_parts_library(self.libraries_mut(), &ids).map_err(|e| {
            if dir.as_os_str().is_empty() {
                message("part", key!("error-part-keep-no-my-parts"), &[])
            } else {
                let at = dir.join(format!("{}.ewlib", crate::eplan::USER_PARTS_KEY));
                message(
                    "part",
                    key!("error-part-keep-not-made"),
                    &[&at.display().to_string(), &e.to_string()],
                )
            }
        })
    }

    /// Why a Save of a part could not read or update what it brings into the project: a command refusal carries the
    /// command's own refusal ([`PartDraftError::Command`]); a library or version conflict names the part in words
    /// ([`PartDraftError::Field`]).
    pub(crate) fn save_error(&self, library: Uuid, e: &crate::ApiError) -> PartDraftError {
        if let crate::ApiError::Cmd(cmd) = e {
            return PartDraftError::Command(cmd.clone());
        }
        PartDraftError::Field(self.save_error_words(library, e))
    }

    /// Why a Save of a part could not read what it brings into the project, in words that name a part by its maker
    /// and number and never by an identifier: a reference no library and not the project answers; a part the
    /// project holds at another version than its library (with the way: update it first); else library `library`'s
    /// error ([`Session::library_failed`]).
    pub(crate) fn save_error_words(
        &self,
        library: Uuid,
        e: &crate::ApiError,
    ) -> crate::part_editor::DraftMessage {
        match e {
            crate::ApiError::Library { .. } => message("part", key!("error-part-names-unknown"), &[]),
            crate::ApiError::OtherVersionHeld {
                copy,
                held,
                library: newer,
            } => {
                let q = self.query();
                let part = (q.parts().get(Id::from_uuid(*copy)))
                    .map(|c| {
                        let maker = ew_derive::manufacturer_name(&q, &c.item.manufacturer);
                        format!("{maker} {}", c.item.part_number.as_str())
                            .trim()
                            .to_owned()
                    })
                    .unwrap_or_default();
                message(
                    "part",
                    key!("error-part-other-version-held"),
                    &[&part, held, newer],
                )
            }
            other => self.library_failed(library, &other.to_string()),
        }
    }
}

/// The identity fields a part cannot be without that the sheet holds empty (a part number, a maker: Make my own empties
/// both), by their paths: missing for every feature that reads them, whatever the part it was opened with gives.
fn sheet_empty_identity(sheet: &PartSheet) -> Vec<&'static str> {
    ["part_number", "manufacturer"]
        .into_iter()
        .filter(|f| sheet.text(f).trim().is_empty())
        .collect()
}

/// Whether version `a` is newer than version `b`, by their numbers.
pub(crate) fn newer(a: &str, b: &str) -> bool {
    ew_schema::semver_core(a.trim()) > ew_schema::semver_core(b.trim())
}

/// What the lists that offer parts leave out ([`Session::not_offered`]).
#[derive(Clone, Debug, Default)]
pub struct NotOffered {
    /// The project's copies a part was kept from: only in this project, beside a copy of an installed library of the
    /// same item, which is the one offered, and named by nothing. One used again (a terminal copied before the Keep and
    /// pasted after it) is offered until it is kept too.
    pub copies: BTreeSet<Uuid>,
    /// The items the project holds on a copy only in this project: a library's part of the same item (My parts', after
    /// a Keep taken back) is that part, offered as the project's copy.
    pub items: BTreeSet<Uuid>,
}

impl NotOffered {
    /// Whether the project's copy `copy` is left out.
    pub fn copy(&self, copy: Uuid) -> bool {
        self.copies.contains(&copy)
    }

    /// Whether a library's part of item `item`, which the project does not hold, is left out.
    pub fn item(&self, item: Uuid) -> bool {
        self.items.contains(&item)
    }
}

/// What Keep in my parts does ([`Session::keep_in_my_parts`]): the command that brings the kept parts into the project,
/// and the parts only in this project kept with them, each by its maker and number ("Example EX-EP-1").
#[derive(Clone, Debug)]
pub struct KeptParts {
    /// The `part.keep` of the kept parts; `None` where every one of them went back to My parts as the item it was, so
    /// that the project has it already.
    pub command: Option<AnyCommand>,
    /// The project's copies of the parts asked for, as they are kept.
    pub copies: Vec<Uuid>,
    /// The parts kept with them, by maker and number, in the order they were kept.
    pub with: Vec<String>,
    /// The parts My parts held already, otherwise than the project did: nothing was written over them.
    pub as_there: Vec<AsThere>,
}

/// A part Keep in my parts found in My parts, otherwise than the project's copy whose uses move to it.
#[derive(Clone, PartialEq, Debug)]
pub struct AsThere {
    /// Its number.
    pub part: String,
    /// Whether My parts' is the newer of the two; else they have one version.
    pub newer: bool,
    /// What differs: the project's value, then My parts'.
    pub fields: Vec<crate::FieldChange>,
}

/// The parts only in this project that keeping a part in My parts brings with it (doc 07 §3.1): what is written into
/// My parts in the one write, the uses that move from each project's copy to its kept copy, the parts kept by item with
/// their maker and number, and the version each kept item has.
#[derive(Default)]
pub(crate) struct Kept {
    /// The documents to write into My parts.
    pub(crate) written: Vec<LibDocument>,
    /// Each project's copy kept, and the copy of My parts that takes its uses.
    pub(crate) moves: Vec<(Uuid, Uuid)>,
    /// Each part kept by its item, with its maker and number.
    pub(crate) with: Vec<(Uuid, String)>,
    /// The items of My parts the project takes: the parts kept, and those My parts held already.
    pub(crate) items: Vec<Uuid>,
    /// The parts My parts held already, otherwise than the project's copy.
    as_there: Vec<AsThere>,
    /// The version of each item kept in this write.
    versions: std::collections::BTreeMap<Uuid, String>,
    /// The files added on the sheets whose parts are written.
    pub(crate) files: Vec<crate::part_documents::HeldFile>,
}

/// The name a person reads for library `l`, as the window shows it everywhere (the Parts list's scope, a toast, a part's
/// card, the Libraries navigator): My parts in the reader's words, which the person never named, any other library by
/// its own name ([`ew_library::LibraryInfo::display_name`]).
pub fn library_words(l: &ew_library::LibraryInfo) -> crate::Text {
    if l.key == crate::eplan::USER_PARTS_KEY && l.writable {
        text!("lib-my-parts")
    } else {
        crate::Text::bare(l.display_name())
    }
}

/// The `part.keep` of the kept copies: `first` the step's own, `also` the others.
pub(crate) fn keep_command(first: (Uuid, Uuid), also: &[(Uuid, Uuid)], copies: Vec<Value>) -> KeepPart {
    KeepPart {
        from: Id::from_uuid(first.0),
        to: Id::from_uuid(first.1),
        copies,
        also: also
            .iter()
            .map(|&(from, to)| KeptCopy {
                from: Id::from_uuid(from),
                to: Id::from_uuid(to),
            })
            .collect(),
    }
}

/// The groups of the first question's cards, in its order (doc 07 §5.5).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StartGroup {
    /// Devices.
    Devices,
    /// Terminals, cables and wiring.
    Wiring,
    /// Cabinet.
    Cabinet,
    /// Pneumatics.
    Fluid,
}

impl StartGroup {
    /// Every group, in the question's order.
    pub const ALL: [StartGroup; 4] = [
        StartGroup::Devices,
        StartGroup::Wiring,
        StartGroup::Cabinet,
        StartGroup::Fluid,
    ];

    /// The group's name in a command (`parts.new {group}`).
    pub fn name(self) -> &'static str {
        match self {
            StartGroup::Devices => "devices",
            StartGroup::Wiring => "wiring",
            StartGroup::Cabinet => "cabinet",
            StartGroup::Fluid => "pneumatics",
        }
    }

    /// The group of name `name` ([`StartGroup::name`]).
    pub fn named(name: &str) -> Option<StartGroup> {
        StartGroup::ALL.into_iter().find(|g| g.name() == name)
    }

    /// The group's heading.
    pub fn word(self) -> &'static str {
        match self {
            StartGroup::Devices => key!("part-starts-devices"),
            StartGroup::Wiring => key!("part-starts-wiring"),
            StartGroup::Cabinet => key!("part-starts-cabinet"),
            StartGroup::Fluid => key!("part-starts-fluid"),
        }
    }
}

/// The section a start begins a part with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StartSection {
    /// The pneumatic section: a valve's ports and coil, a cylinder's ports.
    Fluid,
    /// The enclosure section: a cabinet's size, plate and doors.
    Enclosure,
}

/// A start's card of the first question: its group, its title, the line of what it will be asked for, its icon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StartCard {
    /// The group it stands in.
    pub group: StartGroup,
    /// Its title's key.
    pub word: &'static str,
    /// The key of its line.
    pub line: &'static str,
    /// The window's icon name.
    pub icon: &'static str,
}

/// What a new part starts as (doc 07 §5.5): a card of the first question, or a start a form names (a station's head,
/// a bus line's plug). The answer decides what the sheet asks for: its kind and its presets, and the groups of a
/// device it asks for beyond those every device has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Start {
    /// The start's name in a command (`parts.new {start}`).
    pub name: &'static str,
    /// Its card; `None` for a start only a form names.
    pub card: Option<StartCard>,
    /// The fields it presets, as the sheet's fields and their texts (`kind` first).
    pub presets: &'static [(&'static str, &'static str)],
    /// The groups of a device it asks for that a device without data in them does not show: what it is in the PLC,
    /// its network ports.
    pub asks: &'static [G],
    /// The section of its kind the part starts with, empty: its group asks for it, and the feature that reads it
    /// takes the part (Enclosure… offers a cabinet before its size is typed).
    pub section: Option<StartSection>,
    /// The role of the one network port it starts with (`X1`, PROFINET), if any.
    pub port: Option<&'static str>,
    /// Whether a device of it is drawn as its pieces, each a symbol (On the schematic asks what each piece is and its
    /// pins); else as a box with its pins.
    pub pieces: bool,
    /// The pneumatic kind its card begins (doc 07 §5.14 rule 2), whose function categories it is for
    /// ([`PneuKind::categories`]); the kind of the part is read from the part, never from the start (rule 3).
    pub kind: Option<PneuKind>,
    /// The pieces it begins with, by their starter functions' keys, in order.
    pub first: &'static [&'static str],
}

const fn card(
    group: StartGroup,
    word: &'static str,
    line: &'static str,
    icon: &'static str,
) -> Option<StartCard> {
    Some(StartCard {
        group,
        word,
        line,
        icon,
    })
}

const fn start(
    name: &'static str,
    card: Option<StartCard>,
    presets: &'static [(&'static str, &'static str)],
) -> Start {
    Start {
        name,
        card,
        presets,
        asks: &[],
        section: None,
        port: None,
        pieces: false,
        kind: None,
        first: &[],
    }
}

/// A pneumatic card's start (doc 07 §5.14): a device with its pneumatic section, drawn as the pieces `first`, of kind
/// `kind`, its title `word` and its line `line`.
const fn pneumatic(
    name: &'static str,
    kind: PneuKind,
    (word, line, icon): (&'static str, &'static str, &'static str),
    first: &'static [&'static str],
) -> Start {
    Start {
        section: Some(StartSection::Fluid),
        pieces: true,
        kind: Some(kind),
        first,
        ..start(
            name,
            card(StartGroup::Fluid, word, line, icon),
            &[("kind", "device")],
        )
    }
}

/// A PLC part's groups.
const PLC_ASKS: &[G] = &[G::Plc, G::Ports];

/// The valve function the valve cards begin with: a 5/2 valve, solenoid and spring.
const VALVE_FIRST: &str = "ew.fn.valve-5-2-sol-spring";

/// Every start of the place, the cards in the question's order (doc 07 §5.5).
pub static STARTS: &[Start] = &[
    Start {
        pieces: true,
        ..start(
            "device",
            card(
                StartGroup::Devices,
                key!("part-start-device"),
                key!("part-start-device-line"),
                "circuit-switch-open",
            ),
            &[("kind", "device")],
        )
    },
    Start {
        asks: &[G::Ports],
        ..start(
            "box",
            card(
                StartGroup::Devices,
                key!("part-start-box"),
                key!("part-start-box-line"),
                "ew-black-box",
            ),
            &[("kind", "device")],
        )
    },
    Start {
        asks: PLC_ASKS,
        ..start(
            "module",
            card(
                StartGroup::Devices,
                key!("part-start-module"),
                key!("part-start-module-line"),
                "cpu",
            ),
            &[("kind", "device"), ("plc.role", "module")],
        )
    },
    Start {
        pieces: true,
        ..start(
            "door",
            card(
                StartGroup::Devices,
                key!("part-start-door"),
                key!("part-start-door-line"),
                "circle-dot",
            ),
            &[("kind", "device"), ("mech.mount_kind", "door_cutout")],
        )
    },
    start(
        "terminal",
        card(
            StartGroup::Wiring,
            key!("part-start-terminal"),
            key!("part-start-terminal-line"),
            "ew-terminal-strip",
        ),
        &[("kind", "terminal"), ("levels", "1")],
    ),
    start(
        "cable",
        card(
            StartGroup::Wiring,
            key!("part-start-cable"),
            key!("part-start-cable-line"),
            "ew-cable",
        ),
        &[("kind", "cable"), ("unit", "m")],
    ),
    start(
        "wire",
        card(
            StartGroup::Wiring,
            key!("part-start-wire"),
            key!("part-start-wire-line"),
            "wave-sine",
        ),
        &[("kind", "wire"), ("unit", "m")],
    ),
    start(
        "ferrule",
        card(
            StartGroup::Wiring,
            key!("part-start-ferrule"),
            key!("part-start-ferrule-line"),
            "pin",
        ),
        &[("kind", "ferrule")],
    ),
    start(
        "marker",
        card(
            StartGroup::Wiring,
            key!("part-start-marker"),
            key!("part-start-marker-line"),
            "tag",
        ),
        &[("kind", "marker")],
    ),
    start(
        "gland",
        card(
            StartGroup::Wiring,
            key!("part-start-gland"),
            key!("part-start-gland-line"),
            "plug",
        ),
        &[("kind", "gland")],
    ),
    Start {
        section: Some(StartSection::Enclosure),
        ..start(
            "enclosure",
            card(
                StartGroup::Cabinet,
                key!("part-start-enclosure"),
                key!("part-start-enclosure-line"),
                "door",
            ),
            &[("kind", "enclosure")],
        )
    },
    start(
        "plate",
        card(
            StartGroup::Cabinet,
            key!("part-start-plate"),
            key!("part-start-plate-line"),
            "ew-mounting-plate",
        ),
        &[("kind", "mounting_plate")],
    ),
    start(
        "rail",
        card(
            StartGroup::Cabinet,
            key!("part-start-rail"),
            key!("part-start-rail-line"),
            "ew-din-rail",
        ),
        &[("kind", "rail"), ("unit", "m")],
    ),
    start(
        "duct",
        card(
            StartGroup::Cabinet,
            key!("part-start-duct"),
            key!("part-start-duct-line"),
            "ew-duct",
        ),
        &[("kind", "duct"), ("unit", "m")],
    ),
    start(
        "accessory",
        card(
            StartGroup::Cabinet,
            key!("part-start-accessory"),
            key!("part-start-accessory-line"),
            "assembly",
        ),
        &[("kind", "accessory")],
    ),
    // Pneumatics (doc 07 §5.14): the valves, the drives and sensors, air and lines, then the tube and the fall-back. A
    // valve's coil pieces follow its function (rule 4): the card names the first.
    pneumatic(
        "valve",
        PneuKind::Valve,
        (
            key!("part-start-valve"),
            key!("part-start-valve-alone"),
            "droplet",
        ),
        &[VALVE_FIRST, ew_schema::starter::FN_VALVE_COIL],
    ),
    pneumatic(
        "terminal_valve",
        PneuKind::TerminalValve,
        (
            key!("part-start-terminal-valve"),
            key!("part-start-terminal-valve-line"),
            "droplet-half-2",
        ),
        &[VALVE_FIRST, ew_schema::starter::FN_VALVE_SOLENOID],
    ),
    // The station a terminal's view starts (doc 11, valve terminals, §3.2): a bus node of four positions of two
    // solenoids, whose PLC data, pins and PROFINET port follow its Kind (`PartSheet::terminal_follows`).
    Start {
        asks: PLC_ASKS,
        section: Some(StartSection::Fluid),
        kind: Some(PneuKind::ValveTerminal),
        ..start(
            "valve_terminal",
            card(
                StartGroup::Fluid,
                key!("part-start-valve-terminal"),
                key!("part-start-valve-terminal-line"),
                "columns-3",
            ),
            &[
                ("kind", "device"),
                ("sections.fluid.positions", "4"),
                ("terminal.kind", "node"),
                ("terminal.solenoids", "2"),
            ],
        )
    },
    pneumatic(
        "cylinder",
        PneuKind::Cylinder,
        (
            key!("part-start-cylinder"),
            key!("part-start-cylinder-line"),
            "cylinder",
        ),
        &["ew.fn.cylinder-double-acting"],
    ),
    pneumatic(
        "gripper",
        PneuKind::Gripper,
        (
            key!("part-start-gripper"),
            key!("part-start-gripper-line"),
            "magnet",
        ),
        &["ew.fn.gripper-parallel"],
    ),
    pneumatic(
        "sensor",
        PneuKind::Sensor,
        (
            key!("part-start-sensor"),
            key!("part-start-sensor-line"),
            "current-location",
        ),
        &["ew.fn.cylinder-sensor", "ew.fn.proximity-sensor-pnp"],
    ),
    pneumatic(
        "air",
        PneuKind::AirPreparation,
        (key!("part-start-air"), key!("part-start-air-line"), "wind"),
        &["ew.fn.frl"],
    ),
    pneumatic(
        "flow",
        PneuKind::Flow,
        (
            key!("part-start-flow"),
            key!("part-start-flow-line"),
            "adjustments",
        ),
        &["ew.fn.flow-control-one-way"],
    ),
    // A fitting a tube's end takes in a port: an accessory with its pneumatic section, whose Pneumatics group asks what
    // it is at the port (a thread or a stem) with its size, the tubes it takes and its form (doc 11 §2.4 rule 8, §2.8
    // rule 21); never drawn, never in a cabinet (its kind's groups, doc 07 §5.14 rule 8).
    Start {
        section: Some(StartSection::Fluid),
        kind: Some(PneuKind::Fitting),
        ..start(
            "fitting",
            card(
                StartGroup::Fluid,
                key!("part-start-fitting"),
                key!("part-start-fitting-line"),
                "plug-connected",
            ),
            &[("kind", "accessory")],
        )
    },
    Start {
        kind: Some(PneuKind::Tube),
        ..start(
            "tube",
            card(
                StartGroup::Fluid,
                key!("part-start-tube"),
                key!("part-start-tube-line"),
                "pipeline",
            ),
            &[("kind", "tube"), ("unit", "m")],
        )
    },
    pneumatic(
        "fluid",
        PneuKind::Other,
        (
            key!("part-start-fluid"),
            key!("part-start-other-line"),
            "droplet-plus",
        ),
        &[],
    ),
    // The heads of a station the rack's view asks for: a CPU leads its bus as a PROFINET controller, the others answer
    // as devices; a valve terminal's (above) eight channels are outputs for its valves, a compact device's inputs.
    Start {
        asks: PLC_ASKS,
        port: Some("controller"),
        ..start("cpu", None, &[("kind", "device"), ("plc.role", "station")])
    },
    Start {
        asks: PLC_ASKS,
        port: Some("device"),
        ..start("remote", None, &[("kind", "device"), ("plc.role", "station")])
    },
    Start {
        asks: PLC_ASKS,
        port: Some("device"),
        ..start(
            "compact",
            None,
            &[
                ("kind", "device"),
                ("plc.role", "station"),
                ("plc.kind", "di"),
                ("plc.count", "8"),
            ],
        )
    },
    // A bus line's New plug…: an accessory with a passive interface of the line's bus.
    Start {
        asks: &[G::Ports],
        port: Some("passive"),
        ..start("plug", None, &[("kind", "accessory")])
    },
];

/// The start named `name`.
pub fn start_named(name: &str) -> Option<&'static Start> {
    STARTS.iter().find(|s| s.name == name)
}

impl Session {
    /// A new part's sheet as `start` begins it: its kind and presets typed in, a pneumatic section where it has one,
    /// its first pieces, its network port; the sheet asks for what the start decides ([`PartSheet::sections`]).
    ///
    /// # Errors
    ///
    /// As [`Session::new_part_draft`].
    pub fn start_sheet(&self, start: &'static Start) -> Result<PartSheet, PartDraftError> {
        let mut sheet = self.new_part_draft()?;
        if let Some(section) = start.section {
            match section {
                StartSection::Fluid => sheet.original.sections.fluid = Some(Default::default()),
                StartSection::Enclosure => sheet.original.sections.enclosure = Some(Default::default()),
            }
            (sheet.rows, sheet.tables) = self.part_rows(&self.query(), &sheet.original);
            // The groups follow the part as last read, which holds the section before a maker and a number are typed.
            sheet.read.sections = sheet.original.sections.clone();
        }
        sheet.start = Some(start);
        for (field, text) in start.presets {
            self.set_draft_field(&mut sheet, field, text)?;
        }
        // Its first pieces as the card names them, their pins waiting to be named.
        sheet.pieces = (start.first.iter())
            .map(|key| crate::part_pieces::PieceRow {
                what: (*key).to_owned(),
                ..Default::default()
            })
            .collect();
        sheet.ports_follow();
        if let Some(role) = start.port {
            sheet.add_bus_row();
            self.set_draft_field(&mut sheet, "bus.0.role", role)?;
        }
        self.reread(&mut sheet);
        Ok(sheet)
    }
}

impl PartSheet {
    /// Whether the network ports are the one port the start gave, as it gave it (`X1`, PROFINET, the start's role).
    pub fn port_as_started(&self) -> bool {
        let Some(role) = self.start.and_then(|s| s.port) else {
            return false;
        };
        matches!(self.bus.as_slice(), [r] if *r == crate::part_editor::BusRow {
            interface: "X1".to_owned(),
            bus: "profinet".to_owned(),
            role: role.to_owned(),
            ..Default::default()
        })
    }
}
