// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one door of a part written where one of its maker and number may stand (doc 14 §5.2.3 *One door*): [`put`] lays
//! it over the held one by whose word it is ([`Word`]), its pieces and pins by [`ew_derive::part_lay::lay`] and its other
//! values by the rule of its word, and says what became of them ([`Put::says`]). A maker's file and a table reach it by
//! the lay the placer of every parts import takes ([`Functions::lay`]), My parts and a library where a part changed since
//! it was read ([`crate::catalog::LibraryPart::write`]), and a project's copies by [`Session::put_over`], which every
//! `library.update` and `part.edit_copy` is built with. A part that a person saves in a library stands whole: nothing is
//! attached to a library's part.

use std::collections::BTreeMap;

use ew_derive::Q;
use ew_derive::part_lay::{self, Laid, LaidPiece, LayLine};
use ew_ids::{Uuid, v5};
use ew_import_catalog::Over;
use ew_interop_api::{Datum, Named, PartSay, Say};
use ew_mltext::MlText;
use ew_schema::{
    AsRead, AsReadDocument, ContactKind, CpData, FnDef, Kind, LibCopy, LibDocument, LibRef, MechData, Part,
    PartKind,
};

pub use ew_derive::part_lay::{UsedPin, Word, used_pins};

use crate::{Session, Text, library};

/// The function definitions of parts' pieces with their names, taken where they are held, so that a part is laid and its
/// lines are worded on a job's thread too. The starter's are always at hand.
#[derive(Clone, Debug, Default)]
pub struct Functions(BTreeMap<(Uuid, Uuid), (FnDef, Option<MlText>)>);

impl Functions {
    /// Those of `parts`, as the libraries `reg` hold them.
    pub fn of<'a>(reg: &library::Registry, parts: impl IntoIterator<Item = &'a Part>) -> Functions {
        let symbols = |r: &LibRef| {
            (reg.libraries().into_iter())
                .flat_map(|l| reg.documents(l.id, Kind::Symbol))
                .find_map(|d| match d {
                    LibDocument::Symbol(s) if same(&s.item.fndef, r) => Some(s.item.name),
                    _ => None,
                })
        };
        let def = |r: &LibRef| {
            let any = crate::part_offers::lib_ref(r.library.as_uuid(), r.item.as_uuid());
            match reg.resolve(&any) {
                Ok(LibDocument::Fndef(c)) => Some(c.item),
                _ => None,
            }
        };
        Functions::held(parts, &def, &symbols)
    }

    fn held<'a>(
        parts: impl IntoIterator<Item = &'a Part>,
        def: &dyn Fn(&LibRef) -> Option<FnDef>,
        name: &dyn Fn(&LibRef) -> Option<MlText>,
    ) -> Functions {
        let mut out = BTreeMap::new();
        for r in parts
            .into_iter()
            .flat_map(|p| p.function_template.iter())
            .map(|t| &t.fndef)
        {
            let key = (r.library.as_uuid(), r.item.as_uuid());
            if crate::output::starter_fndef_key(key.1).is_none()
                && !out.contains_key(&key)
                && let Some(def) = def(r)
            {
                out.insert(key, (def, name(r)));
            }
        }
        Functions(out)
    }

    /// The function definition `r` names; `None` where nothing at hand holds it.
    pub fn def(&self, r: &LibRef) -> Option<FnDef> {
        let starter = crate::output::starter_fndef_key(r.item.as_uuid())
            .and_then(crate::output::starter_fndef_by_key)
            .map(|c| c.item.clone());
        starter.or_else(|| Some(self.0.get(&(r.library.as_uuid(), r.item.as_uuid()))?.0.clone()))
    }

    /// The function `r` names in words: its name wherever it is held.
    fn words(&self, r: &LibRef) -> Text {
        if let Some(words) = crate::part_pieces::function_words(r.item.as_uuid()) {
            return words;
        }
        match self.0.get(&(r.library.as_uuid(), r.item.as_uuid())) {
            Some((_, Some(name))) => crate::part_pieces::symbol_words(name),
            Some((def, None)) => crate::output::navigators::kind_text(def, &[])
                .unwrap_or_else(|| text!("part-piece-function-missing")),
            None => text!("part-piece-function-missing"),
        }
    }

    /// A piece in words: "NO contact (13, 14)"; of many pins the first and the last ones: "Black box (1, 2, 3 … 32)".
    fn piece(&self, p: &LaidPiece) -> Text {
        const WHOLE: usize = 8;
        let what = self.words(&p.fndef);
        let pins = match p.pins.as_slice() {
            [] => return what,
            [a, b, c, .., last] if p.pins.len() > WHOLE => format!("{a}, {b}, {c} \u{2026} {last}"),
            pins => pins.join(", "),
        };
        text!("part-piece-with-pins", what, pins)
    }

    /// How the parts of a source whose word is `word` are laid over those a library or a project holds, for the placer.
    pub fn lay(&self, word: Word) -> impl Fn(Option<&LibCopy<Part>>, &Part) -> Over + '_ {
        move |held, new| put(held.map(|h| &h.item), new, word, &[], self).over(self)
    }
}

fn same(a: &LibRef, b: &LibRef) -> bool {
    a.library == b.library && a.item == b.item
}

/// A part as it is written: laid over the held one of its maker and number, or new. Only [`put`] makes one.
#[derive(Clone, PartialEq, Debug)]
pub struct Put {
    part: Part,
    lines: Vec<LayLine>,
}

impl Put {
    /// The part to write.
    pub fn part(&self) -> &Part {
        &self.part
    }

    /// The part with what the lay did and what it left, as the placer takes them.
    pub fn over(self, functions: &Functions) -> Over {
        let (stays, laid): (Vec<&LayLine>, Vec<&LayLine>) = self.lines.iter().partition(|l| l.stays());
        let says = |lines: Vec<&LayLine>| lines.into_iter().map(|l| say(l, functions, None)).collect();
        Over {
            laid: says(laid),
            stays: says(stays),
            part: self.part,
        }
    }
}

/// `new`, whose word it is by `word`, as it is written over the held part `held` of its maker and number (`None`: there
/// is none); `used` are the pins of a project's copy that something is attached to.
///
/// Of a **file** the pieces and the pins come by the lay, a description, a number, a size and a free property it names
/// over the held one's, and what a person typed of a port, a cylinder or a tube stays; a held part it brings nothing is
/// the same part. A **table's** row is built over the held part already, whose pieces and pins stay. A **person's** part
/// stands whole.
pub fn put(held: Option<&Part>, new: &Part, word: Word, used: &[UsedPin], functions: &Functions) -> Put {
    let defs = |r: &LibRef| functions.def(r);
    let Some(held) = held else {
        let mut part = new.clone();
        if word == Word::File {
            part.as_read = part_lay::taken(new, &defs);
        }
        let lines = Vec::new();
        return Put { part, lines };
    };
    let mut laid = part_lay::lay(held, new, word, used, &defs);
    let part = match word {
        Word::File => of_file(held, new, &mut laid, &defs),
        Word::Table => Part {
            cp_pattern: laid.part().cp_pattern.clone(),
            function_template: laid.part().function_template.clone(),
            as_read: laid.part().as_read.clone(),
            ..new.clone()
        },
        Word::Person => laid.part().clone(),
    };
    Put {
        part,
        lines: laid.lines().to_vec(),
    }
}

/// The held part `held` with the pieces and the pins of `laid` and what the file's part `new` knows of its other values
/// (doc 14 §5.2.1 rule 12): the description, the numbers, the free properties, the size, the importer's own members and
/// its provenance; of its pneumatic section a cylinder's piston and stroke, a port's thread and a tube's colour where the
/// held part has none. What the file does not carry (technical data, category, contacts, the other sections) stays.
fn of_file(held: &Part, new: &Part, laid: &mut Laid, defs: part_lay::Defs<'_>) -> Part {
    let mut out = laid.part().clone();
    if !new.description.is_empty() {
        out.description = new.description.clone();
    }
    if new.type_designation.is_some() {
        out.type_designation = new.type_designation.clone();
    }
    if new.order_number.is_some() {
        out.order_number = new.order_number.clone();
    }
    if new.kind != PartKind::Device && new.kind != held.kind {
        // A kind follows the pieces: a part drawn as a person made it stays of its kind.
        if held.kind == PartKind::Device && !part_lay::has_persons_piece(&out, defs) {
            out.kind = new.kind.clone();
        } else {
            laid.push(LayLine::KindStays {
                kind: held.kind.clone(),
                theirs: new.kind.clone(),
            });
        }
    }
    let fluid = new.sections.fluid.clone().unwrap_or_default();
    // A valve's solenoids are its pieces' coils (doc 07 §5.14 rule 4): they come with the file's valve.
    let valve = (new.function_template.iter().enumerate())
        .any(|(n, t)| laid.takes(n) && defs(&t.fndef).is_some_and(|d| d.contact_kind == ContactKind::Valve));
    if valve {
        let section = out.sections.fluid.get_or_insert_with(Default::default);
        section.solenoids = fluid.solenoids.clone();
        if *section == ew_schema::FluidSection::default() {
            out.sections.fluid = None;
        }
    }
    if let Some(sizes) = fluid.cylinder {
        let kept = (out.sections.fluid.get_or_insert_with(Default::default).cylinder)
            .get_or_insert_with(Default::default);
        kept.piston = kept.piston.or(sizes.piston);
        kept.stroke = kept.stroke.or(sizes.stroke);
    }
    for port in &fluid.ports {
        // On the pin the file's port is here; one that did not come in has no data.
        let Some(name) = laid
            .name_of(port.designation.as_str())
            .and_then(|n| n.parse().ok())
        else {
            continue;
        };
        let mut port = port.clone();
        port.designation = name;
        let ports = &mut out.sections.fluid.get_or_insert_with(Default::default).ports;
        match ports
            .iter_mut()
            .find(|p| p.designation == port.designation && p.position.is_none())
        {
            Some(p) => p.thread = p.thread.take().or(port.thread),
            None => ports.push(port),
        }
    }
    if let Some(colour) = fluid.tube.and_then(|t| t.colour) {
        let tube = (out.sections.fluid.get_or_insert_with(Default::default).tube)
            .get_or_insert_with(Default::default);
        tube.colour = tube.colour.take().or(Some(colour));
    }
    if fluid.fitting.is_some() {
        (out.sections.fluid.get_or_insert_with(Default::default).fitting)
            .get_or_insert_with(Default::default);
    }
    for f in &new.free_props {
        out.free_props.insert(f.clone());
    }
    if let Some(n) = &new.mech {
        let mut m: MechData = out.mech.clone().unwrap_or_default();
        m.width = n.width.or(m.width);
        m.height = n.height.or(m.height);
        m.depth = n.depth.or(m.depth);
        out.mech = Some(m);
    }
    out.extra.extend(new.extra.clone());
    let documents = lay_documents(new, &mut out, laid);
    // A file that brings nothing is no source of the part, and the part remembers nothing of it: it is the same.
    out.as_read = held.as_read.clone();
    if out == *held {
        return out;
    }
    out.as_read = laid.part().as_read.clone();
    if let Some(read) = &mut out.as_read {
        read.documents = documents;
    } else if !documents.is_empty() {
        out.as_read = Some(AsRead {
            documents,
            ..AsRead::default()
        });
    }
    for s in &new.meta.sources {
        if !out.meta.sources.contains(s) {
            out.meta.sources.push(s.clone());
        }
    }
    out.meta.as_of = new.meta.as_of.or(held.meta.as_of);
    if new.meta.licence.is_some() {
        out.meta.licence = new.meta.licence.clone();
    }
    out.meta.foreign_terms |= new.meta.foreign_terms;
    out
}

/// The document files of the file's part `new` laid over `out`, the part as laid so far (doc 14 §5.2.3), and what the
/// part remembers of them then. A new one comes in; one a person removed stays out; one that changed under its name
/// replaces the one read, the title and the kind as they are. What a person added is not touched.
fn lay_documents(new: &Part, out: &mut Part, laid: &mut Laid) -> Vec<AsReadDocument> {
    let mut memory = out
        .as_read
        .as_ref()
        .map_or_else(Vec::new, |r| r.documents.clone());
    let read = new.as_read.as_ref().map_or(&[][..], |r| &r.documents);
    let brought = |sha256| {
        new.documents
            .iter()
            .any(|d| d.file.is_some_and(|f| f.sha256 == sha256))
    };
    for document in &new.documents {
        let Some(file) = document.file else {
            continue;
        };
        let name = (read.iter().find(|r| r.sha256 == file.sha256))
            .map_or_else(|| document.title.clone(), |r| r.name.clone());
        let remembered = AsReadDocument {
            name: name.clone(),
            sha256: file.sha256,
            extra: Default::default(),
        };
        let known = memory.iter().any(|r| r.sha256 == file.sha256);
        if (out.documents.iter()).any(|d| d.file.is_some_and(|f| f.sha256 == file.sha256)) {
            if !known {
                memory.push(remembered);
            }
        } else if known {
            laid.push(LayLine::DocumentStaysOut(name));
        } else if let Some(was) = (memory.iter_mut()).find(|r| r.name == name && !brought(r.sha256)) {
            let old = std::mem::replace(was, remembered).sha256;
            match (out.documents.iter_mut()).find(|d| d.file.is_some_and(|f| f.sha256 == old)) {
                Some(held) => {
                    held.file = Some(file);
                    laid.push(LayLine::DocumentReplaced(name));
                }
                None => laid.push(LayLine::DocumentStaysOut(name)),
            }
        } else {
            out.documents.push(document.clone());
            memory.push(remembered);
        }
    }
    memory
}

/// What a lay over a project's copy says ([`Session::put_over`]), one sentence each.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Lines {
    /// What became of its pieces and pins.
    pub(crate) laid: Vec<Text>,
    /// What stays as it was made, or as something is attached to it.
    pub(crate) stays: Vec<Text>,
    /// The pins a line of `laid` says the coming or the going of.
    pub(crate) pins: Vec<String>,
    /// The functions of the pieces that lines of `laid` say come in, and of those that go.
    pub(crate) comes: Vec<LibRef>,
    pub(crate) goes: Vec<LibRef>,
    /// Whether a line of `laid` says that pins took the file's description.
    pub(crate) described: bool,
}

impl Lines {
    /// Whether the pieces of `new` are those of `held` but for the ones a line says come in or go.
    pub(crate) fn say_the_pieces(&self, held: &Part, new: &Part) -> bool {
        let refs = |p: &Part, more: &[LibRef]| {
            let own = p.function_template.iter().map(|t| &t.fndef).chain(more);
            let mut out: Vec<_> = own.map(|r| (r.library.as_uuid(), r.item.as_uuid())).collect();
            out.sort_unstable();
            out
        };
        !(self.comes.is_empty() && self.goes.is_empty()) && refs(held, &self.comes) == refs(new, &self.goes)
    }
}

/// Words that name something (a piece, a device) in each of the program's languages.
fn named(words: &Text) -> Named {
    let langs = (crate::catalogue().tags().into_iter())
        .filter_map(|tag| Some((tag.parse().ok()?, crate::import::text_in(words, tag))))
        .collect::<Vec<_>>();
    Named::of(&MlText::from_langs(langs))
}

/// Several things in one text, joined by `, ` or `; `.
fn joined(items: Vec<Text>, between: &str) -> Text {
    let between = || Text::bare(between.to_owned());
    let items = items.into_iter().map(Into::into).collect();
    Text::bare(ew_l10n::List::new(items, between(), between()))
}

/// The fields a person filled on pin `c`, by their words on the sheet.
fn typed_fields(c: &CpData) -> Text {
    let item = serde_json::to_value(c).unwrap_or_default();
    let fields = (ew_derive::part_fields::PART_FIELDS.iter())
        .filter_map(|f| Some((f.path.strip_prefix("cp_pattern[].")?, f)))
        .filter(|(member, _)| !matches!(*member, "idx" | "designation"))
        .filter(|(member, _)| crate::library_ops::at(&item, member).is_some())
        .map(|(_, f)| ew_derive::part_fields::word_in(f.word))
        .collect();
    joined(fields, ", ")
}

/// The words of a pin of a project's copy that something is attached to: its device and what is attached.
type PinWords<'a> = &'a dyn Fn(&UsedPin) -> (Text, Text);

/// Line `line` as a message of the program, `at` for a pin of a project's copy.
fn say(line: &LayLine, functions: &Functions, at: Option<PinWords<'_>>) -> Say {
    let piece = |p: &LaidPiece| named(&functions.piece(p));
    let pieces = |p: &[LaidPiece]| named(&joined(p.iter().map(|p| functions.piece(p)).collect(), "; "));
    let list = |pins: &[String]| Datum::from_file(pins.join(", "));
    let pin = |name: &str| Datum::from_file(name);
    match line {
        LayLine::ComesIn(p) => PartSay::PieceComesIn { piece: piece(p) },
        LayLine::HasPins { piece: p, pins } => PartSay::PieceHasPins {
            piece: piece(p),
            pins: list(pins),
        },
        LayLine::Goes(p) => PartSay::PieceGoes { piece: piece(p) },
        LayLine::TypedPinGoes(c) => PartSay::TypedPinGoes {
            pin: pin(c.designation.as_str()),
            fields: named(&typed_fields(c)),
        },
        LayLine::PinWaits(name) => PartSay::PinWaits { pin: pin(name) },
        LayLine::Named { piece: p, pins } => PartSay::PieceNamed {
            piece: piece(p),
            pins: list(pins),
        },
        LayLine::PinData(pins) => PartSay::PinsDescribed { pins: list(pins) },
        LayLine::ReadAs { piece: p, theirs } => PartSay::PieceReadAs {
            piece: piece(p),
            theirs: pieces(theirs),
        },
        LayLine::ReadPins { piece: p, pins } => PartSay::PieceReadPins {
            piece: piece(p),
            pins: list(pins),
        },
        LayLine::NotKnown { piece: p, pins } => PartSay::PieceNotKnown {
            piece: piece(p),
            pins: list(pins),
        },
        LayLine::KindStays { kind, theirs } => PartSay::KindStays {
            kind: named(&ew_derive::text::part_kind_plural(kind)),
            theirs: named(&ew_derive::text::part_kind_plural(theirs)),
        },
        LayLine::NotTaken {
            theirs,
            pins,
            piece: p,
        } => PartSay::PieceNotTaken {
            theirs: piece(theirs),
            pins: list(pins),
            piece: piece(p),
        },
        LayLine::StaysOut(p) => PartSay::PieceStaysOut { theirs: piece(p) },
        LayLine::PinStaysOut(name) => PartSay::PinStaysOut { pin: pin(name) },
        LayLine::DocumentStaysOut(name) => PartSay::DocumentStaysOut {
            file: Datum::from_file(name.as_str()),
        },
        LayLine::DocumentReplaced(name) => PartSay::DocumentReplaced {
            file: Datum::from_file(name.as_str()),
        },
        LayLine::InUse { piece: p, used } => {
            let (device, what) = at.map_or_else(|| (Text::bare(""), Text::bare("")), |at| at(used));
            let (device, what, pin) = (named(&device), named(&what), pin(&used.name));
            match p {
                Some(p) => PartSay::PieceInUse {
                    piece: piece(p),
                    device,
                    what,
                    pin,
                },
                None => PartSay::PinInUse { device, what, pin },
            }
        }
    }
    .into()
}

impl Session {
    /// The part `new`, whose word it is by `word`, as it is written over the project's copy `held`: a piece with
    /// something attached to a pin it would lose stays whole (rule 8), but for the pins `mapped`, which the person gave
    /// another place; with what the lay did and left, in words.
    pub(crate) fn put_over(
        &self,
        q: &Q,
        held: &LibCopy<Part>,
        new: &Part,
        (word, mapped): (Word, &[u16]),
    ) -> (Part, Lines) {
        let mut used = part_lay::used_pins(q, held);
        used.retain(|u| !u.pin.is_some_and(|p| mapped.contains(&p)));
        let functions = self.functions_of(q, [&held.item, new]);
        let put = put(Some(&held.item), new, word, &used, &functions);
        let at = |u: &UsedPin| {
            let device = q.functions().get(u.function).and_then(|f| f.device);
            let tag = device.map(|d| ew_derive::short_tag(q, d)).unwrap_or_default();
            let what = ew_commands::commands::attached_to(&self.world().model, u.function, u.end);
            (Text::bare(tag), joined(what, ", "))
        };
        let mut lines = Lines::default();
        for l in &put.lines {
            let words = ew_checks::rules::imp::import_text(&say(l, &functions, Some(&at)));
            match l {
                LayLine::PinWaits(name) => lines.pins.push(name.clone()),
                LayLine::TypedPinGoes(c) => lines.pins.push(c.designation.to_string()),
                LayLine::ComesIn(p) => {
                    lines.pins.extend(p.pins.iter().cloned());
                    lines.comes.push(p.fndef.clone());
                }
                LayLine::Goes(p) => {
                    lines.pins.extend(p.pins.iter().cloned());
                    lines.goes.push(p.fndef.clone());
                }
                LayLine::HasPins { pins, .. } | LayLine::Named { pins, .. } => {
                    lines.pins.extend(pins.iter().cloned());
                }
                LayLine::PinData(_) => lines.described = true,
                _ => {}
            }
            (if l.stays() {
                &mut lines.stays
            } else {
                &mut lines.laid
            })
            .push(words);
        }
        (put.part, lines)
    }

    /// The function definitions of `parts` where the project or a library holds them.
    pub(crate) fn functions_of<'a>(&self, q: &Q, parts: impl IntoIterator<Item = &'a Part>) -> Functions {
        let parts: Vec<&Part> = parts.into_iter().collect();
        let libraries = Functions::of(self.libraries(), parts.iter().copied());
        let name = |r: &LibRef| {
            let def = v5::lib_copy_id::<FnDef>(r.library.as_uuid(), r.item.as_uuid());
            (q.symbols().iter())
                .find(|(_, s)| {
                    v5::lib_copy_id::<FnDef>(s.item.fndef.library.as_uuid(), s.item.fndef.item.as_uuid())
                        == def
                })
                .map(|(_, s)| s.item.name.clone())
                .or_else(|| {
                    libraries
                        .0
                        .get(&(r.library.as_uuid(), r.item.as_uuid()))?
                        .1
                        .clone()
                })
        };
        Functions::held(parts, &|r| self.template_fndef(q, r), &name)
    }
}
