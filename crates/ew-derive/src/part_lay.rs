// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part laid over the one held (doc 14 §5.2.3): the one place that says what becomes of a part's pieces and pins
//! where a part of its maker and number is written over it, whatever writes it ([`lay`]), how the pieces and the
//! connection points of two versions of a part pair ([`pairs`], [`follow_ends`]), and which pins of a project's copy
//! have something attached ([`used_pins`]).
//!
//! Everything in a part is a person's but the names of unnamed pins and what the part still holds as it took it from a
//! file ([`Part::as_read`]). A file adds what the part lacks and corrects what is the file's own; where it reads a
//! person's piece otherwise, a line says so ([`LayLine`]).

use std::collections::{BTreeMap, BTreeSet};

use ew_mltext::Ident;
use ew_schema::{
    AsRead, AsReadPiece, ContactKind, CpData, Endpoint, FnDef, KeyedList, LibCopy, LibRef, Part, PartKind,
    PiecePins, TemplateFn, template_entry_of_function,
};

use crate::Q;

mod file;
mod person;
mod used;

pub use used::{UsedPin, used_pins};

/// Whose word a part is that is laid over a held one (rule 10).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    /// A maker's file: it adds what the part lacks and corrects the file's own.
    File,
    /// A table's row, which says nothing of pieces and pins.
    Table,
    /// A person's: Save in Parts, or his library's version taken into a project. It stands whole.
    Person,
}

/// The function definition a reference names; `None` where no library at hand holds it.
pub type Defs<'a> = &'a dyn Fn(&LibRef) -> Option<FnDef>;

/// A piece in a line's words: its function and its pins' names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LaidPiece {
    /// The function definition.
    pub fndef: LibRef,
    /// The names of its pins, in its order.
    pub pins: Vec<String>,
}

/// One thing a lay did or left that the pins and pieces of the two parts do not say by themselves (doc 14 §5.2.3
/// "Words").
#[derive(Clone, PartialEq, Debug)]
pub enum LayLine {
    /// The file's piece comes in.
    ComesIn(LaidPiece),
    /// A piece has other pins now.
    HasPins {
        /// The piece as it was.
        piece: LaidPiece,
        /// The names of its pins now.
        pins: Vec<String>,
    },
    /// The file's own piece goes: its file no longer has it.
    Goes(LaidPiece),
    /// A pin goes with what was typed on it.
    TypedPinGoes(Box<CpData>),
    /// A pin comes in that no piece has.
    PinWaits(String),
    /// The pins of an unnamed piece take their names from the file.
    Named {
        /// The piece, by its function's names.
        piece: LaidPiece,
        /// Its pins' names now.
        pins: Vec<String>,
    },
    /// Pins take from the file what they lacked (its description of them).
    PinData(Vec<String>),
    /// A person's piece stays, which the file reads as another function.
    ReadAs {
        /// The piece that stays.
        piece: LaidPiece,
        /// What the file reads.
        theirs: Vec<LaidPiece>,
    },
    /// A person's piece stays, whose pins the file names otherwise.
    ReadPins {
        /// The piece that stays.
        piece: LaidPiece,
        /// The file's names.
        pins: Vec<String>,
    },
    /// A person's piece stays; the file does not say what the part is and names pins the part has not.
    NotKnown {
        /// The piece that stays.
        piece: LaidPiece,
        /// The file's pins the part has not.
        pins: Vec<String>,
    },
    /// The part stays of its kind, which a person's piece needs, where the file reads another.
    KindStays {
        /// The kind it stays.
        kind: PartKind,
        /// What the file reads.
        theirs: PartKind,
    },
    /// A piece of the file is not taken: pins of it are in a piece that stays.
    NotTaken {
        /// The file's piece.
        theirs: LaidPiece,
        /// Its pins that the staying piece has.
        pins: Vec<String>,
        /// The piece that stays.
        piece: LaidPiece,
    },
    /// A piece of the file stays out: a person took it out.
    StaysOut(LaidPiece),
    /// A pin of the file stays out: a person took it out.
    PinStaysOut(String),
    /// A piece, or a pin of no piece, stays as it is in this project: something is attached there.
    InUse {
        /// The piece; `None` for a pin alone.
        piece: Option<LaidPiece>,
        /// The pin in use.
        used: Box<UsedPin>,
    },
}

impl LayLine {
    /// Whether the line says what stayed as a person made it where the file says otherwise (EW-IMP-211), not what
    /// changed.
    pub fn stays(&self) -> bool {
        match self {
            LayLine::ComesIn(_)
            | LayLine::HasPins { .. }
            | LayLine::Goes(_)
            | LayLine::TypedPinGoes(_)
            | LayLine::PinWaits(_)
            | LayLine::Named { .. }
            | LayLine::PinData(_) => false,
            LayLine::ReadAs { .. }
            | LayLine::ReadPins { .. }
            | LayLine::NotKnown { .. }
            | LayLine::KindStays { .. }
            | LayLine::NotTaken { .. }
            | LayLine::StaysOut(_)
            | LayLine::PinStaysOut(_)
            | LayLine::InUse { .. } => true,
        }
    }
}

/// A part laid over the held one ([`lay`]).
#[derive(Clone, PartialEq, Debug)]
pub struct Laid {
    part: Part,
    pieces: Vec<Option<usize>>,
    pins: BTreeMap<u16, u16>,
    ports: BTreeMap<String, String>,
    taken: Vec<bool>,
    lines: Vec<LayLine>,
}

impl Laid {
    /// The laid part: of a file and a table the held one with its pieces and pins laid, of a person's word his part.
    pub fn part(&self) -> &Part {
        &self.part
    }

    /// Where each held piece stands in the laid part; `None` for one that went.
    pub fn pieces(&self) -> &[Option<usize>] {
        &self.pieces
    }

    /// The laid index of each held pin that is there.
    pub fn pins(&self) -> &BTreeMap<u16, u16> {
        &self.pins
    }

    /// The name the file's pin `name` has in the laid part (a port's thread goes to it); `None` where the part has it
    /// not.
    pub fn name_of(&self, name: &str) -> Option<&str> {
        self.ports.get(name).map(String::as_str)
    }

    /// Whether piece `n` of the file stands in the laid part as the file reads it.
    pub fn takes(&self, n: usize) -> bool {
        self.taken.get(n).copied().unwrap_or_default()
    }

    /// What was done and left, in order.
    pub fn lines(&self) -> &[LayLine] {
        &self.lines
    }

    /// Adds `line`: what the caller did with the part's other values.
    pub fn push(&mut self, line: LayLine) {
        self.lines.push(line);
    }

    /// The part with its pieces and pins laid, for the caller to lay its other values on.
    pub fn into_part(self) -> Part {
        self.part
    }
}

/// `new` laid over `held`, whose word it is by `word`; `used` are the pins of the held copy something is attached to
/// (none outside a project).
pub fn lay(held: &Part, new: &Part, word: Word, used: &[UsedPin], defs: Defs<'_>) -> Laid {
    match word {
        Word::File => file::lay(held, new, used, defs),
        Word::Table => as_held(held),
        Word::Person => person::lay(held, new, used, defs),
    }
}

/// `held` with nothing laid over it.
fn as_held(held: &Part) -> Laid {
    Laid {
        part: held.clone(),
        pieces: (0..held.function_template.len()).map(Some).collect(),
        pins: held.cp_pattern.iter().map(|c| (c.idx, c.idx)).collect(),
        ports: BTreeMap::new(),
        taken: Vec::new(),
        lines: Vec::new(),
    }
}

/// What part `p`, read from a file where none is held, took from it.
pub fn taken(p: &Part, defs: Defs<'_>) -> Option<AsRead> {
    let pieces = read(p, defs);
    let out = AsRead {
        pieces: pieces.iter().map(Piece::as_taken).collect(),
        pins: (p.cp_pattern.iter())
            .filter(|c| !pieces.iter().any(|x| x.has(c.idx)))
            .map(|c| c.designation.clone())
            .collect(),
        extra: Default::default(),
    };
    (!out.pieces.is_empty() || !out.pins.is_empty()).then_some(out)
}

/// Whether part `p` has a piece that is a person's: one it does not hold as it took it from a file.
pub fn has_persons_piece(p: &Part, defs: Defs<'_>) -> bool {
    file::own_pieces(p, &read(p, defs)).iter().any(Option::is_none)
}

/// A pin of a piece: its index in the part's pattern (`None`: a point of its function) and its name.
type Pin = (Option<u16>, Ident);

/// A piece of a part as the lay reads it.
struct Piece<'a> {
    entry: &'a TemplateFn,
    def: Option<FnDef>,
    pins: Vec<Pin>,
}

impl Piece<'_> {
    /// Whether it has the part's pin `idx`.
    fn has(&self, idx: u16) -> bool {
        self.pins.iter().any(|(i, _)| *i == Some(idx))
    }

    fn names(&self) -> Vec<String> {
        self.pins.iter().map(|(_, n)| n.to_string()).collect()
    }

    fn is_mark(&self) -> bool {
        self.def.as_ref().is_some_and(FnDef::is_mark)
    }

    /// A function without points that is no mark.
    fn is_box(&self) -> bool {
        self.def.as_ref().is_some_and(|d| d.cps.is_empty()) && !self.is_mark()
    }

    /// The generic black box: what a reader makes of a function it does not know.
    fn is_unknown(&self) -> bool {
        self.is_box() && self.is_contact_kind(&ContactKind::BlackBox)
    }

    /// Its entry names no pin, and it has its function's points.
    fn is_unnamed(&self) -> bool {
        self.entry.pins(self.def.as_ref()) == PiecePins::Points
    }

    /// A box whose entry names no pin: it has every pin of the part.
    fn has_every(&self) -> bool {
        self.entry.pins(self.def.as_ref()) == PiecePins::Every
    }

    fn laid(&self) -> LaidPiece {
        LaidPiece {
            fndef: self.entry.fndef.clone(),
            pins: self.names(),
        }
    }

    fn as_taken(&self) -> AsReadPiece {
        AsReadPiece {
            fndef: self.entry.fndef.clone(),
            pins: self.pins.iter().map(|(_, n)| n.clone()).collect(),
            extra: Default::default(),
        }
    }

    /// The two first levels of its function's category.
    fn category(&self) -> Option<(&str, &str)> {
        let (a, b, _) = &self.def.as_ref()?.category;
        Some((a.as_str(), b.as_str()))
    }

    fn points(&self) -> Vec<&str> {
        let cps = self.def.iter().flat_map(|d| d.cps.iter());
        cps.map(|c| c.designation.as_str()).collect()
    }

    /// Rule 3's third step: the two functions' categories agree in their first two levels, or their points have the
    /// same names. A mark is only a mark's kind.
    fn is_kind_of(&self, other: &Piece<'_>) -> bool {
        self.is_mark() == other.is_mark()
            && (self.category().is_some() && self.category() == other.category()
                || !self.points().is_empty() && self.points() == other.points())
    }

    fn is_contact_kind(&self, kind: &ContactKind) -> bool {
        self.def.as_ref().is_some_and(|d| d.contact_kind == *kind)
    }
}

/// The pieces of `p`, in its template's order.
fn read<'a>(p: &'a Part, defs: Defs<'_>) -> Vec<Piece<'a>> {
    let named = |idx: &u16| {
        let c = p.cp_pattern.iter().find(|c| c.idx == *idx)?;
        Some((Some(c.idx), c.designation.clone()))
    };
    (p.function_template.iter())
        .map(|entry| {
            let def = defs(&entry.fndef);
            let pins = match entry.pins(def.as_ref()) {
                PiecePins::Named(pins) => pins.iter().filter_map(named).collect(),
                PiecePins::Every => (p.cp_pattern.iter())
                    .map(|c| (Some(c.idx), c.designation.clone()))
                    .collect(),
                PiecePins::Points => (def.iter().flat_map(|d| d.cps.iter()))
                    .map(|c| (None, c.designation.clone()))
                    .collect(),
                PiecePins::None => Vec::new(),
            };
            Piece { entry, def, pins }
        })
        .collect()
}

/// Whether two pins have one name (letter case aside).
fn same_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Whether two references name one item.
fn same_item(a: &LibRef, b: &LibRef) -> bool {
    a.library == b.library && a.item == b.item
}

/// How many pins of `a` are pins of `b`, each pin once.
fn shared(a: &[Pin], b: &[Pin], same: &dyn Fn(&Pin, &Pin) -> bool) -> usize {
    let mut free: Vec<&Pin> = b.iter().collect();
    a.iter()
        .filter(|p| match free.iter().position(|q| same(p, q)) {
            Some(i) => {
                free.remove(i);
                true
            }
            None => false,
        })
        .count()
}

/// The piece of `b` each piece of `a` pairs with (rule 3): by the most pins they share, then by the same function, then
/// by the same kind, each piece once; within a step the pieces of `a` go in order, each to the first free one.
fn pair_pieces(a: &[Piece<'_>], b: &[Piece<'_>], same: &dyn Fn(&Pin, &Pin) -> bool) -> Vec<Option<usize>> {
    let mut out = vec![None; a.len()];
    let mut free = vec![true; b.len()];
    let mut counts: Vec<(usize, usize, usize)> = Vec::new();
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            counts.push((shared(&x.pins, &y.pins, same), i, j));
        }
    }
    counts.sort_by_key(|(n, i, j)| (std::cmp::Reverse(*n), *i, *j));
    for (_, i, j) in counts.into_iter().filter(|(n, _, _)| *n > 0) {
        if out[i].is_none() && free[j] {
            out[i] = Some(j);
            free[j] = false;
        }
    }
    type Step = fn(&Piece<'_>, &Piece<'_>) -> bool;
    let steps: [Step; 2] = [
        |x, y| same_item(&x.entry.fndef, &y.entry.fndef),
        |x, y| x.is_kind_of(y),
    ];
    for step in steps {
        for (i, x) in a.iter().enumerate() {
            if out[i].is_none()
                && let Some(j) = (0..b.len()).find(|j| free[*j] && step(x, &b[*j]))
            {
                out[i] = Some(j);
                free[j] = false;
            }
        }
    }
    out
}

/// Whether two pins of two versions of one part are the same: of one name, or of one index where the one's name is gone
/// and the other's is new (a pin renamed).
fn same_pin<'a>(old: &'a Part, new: &'a Part) -> impl Fn(&Pin, &Pin) -> bool + 'a {
    let has = |p: &Part, n: &str| p.cp_pattern.iter().any(|c| same_name(c.designation.as_str(), n));
    move |a, b| {
        same_name(a.1.as_str(), b.1.as_str())
            || a.0.is_some() && a.0 == b.0 && !has(new, a.1.as_str()) && !has(old, b.1.as_str())
    }
}

/// Whether `new` is another version of the copy `old`: forked from its item, or of its maker and number.
pub fn is_version_of(old: &LibCopy<Part>, new: &Part) -> bool {
    let key = |r: &LibRef| r.extra.get("key").and_then(|k| k.as_str()).map(str::to_owned);
    let (a, b) = (&old.item.manufacturer, &new.manufacturer);
    new.meta
        .fork_of()
        .is_some_and(|f| f.library == old.library_id.as_uuid() && f.item == old.item_id.as_uuid())
        || old.item.part_number == new.part_number
            && (same_item(a, b) || key(a).is_some() && key(a) == key(b))
}

/// The piece of `new` each piece of its older version `old` is now (rules 3 and 10): a function follows its piece by
/// it.
pub fn pairs(old: &Part, new: &Part, defs: Defs<'_>) -> Vec<Option<usize>> {
    pair_pieces(&read(old, defs), &read(new, defs), &same_pin(old, new))
}

/// The entry a function follows once its part draws otherwise. Between two versions of a part (`pairs`, of
/// [`pairs`]) the one its piece `was` pairs with; else, where no piece pairs with it, by its place: a
/// function of an added part (`added`) the entry at its own index whatever that entry's `main` flag; the main one for
/// the main function, and for another the entry at its own index where that entry is no main entry. The one rule: the
/// normaliser follows it, and `ew-api` reads it to know which symbols a part's command carries.
pub fn entry_after(
    template: &[TemplateFn],
    pairs: Option<&[Option<usize>]>,
    was: usize,
    main: bool,
    added: bool,
) -> Option<usize> {
    let pair = pairs.and_then(|p| p.get(was).copied().flatten());
    pair.or_else(|| {
        entry_for(template, main, Some(was), added).filter(|n| pairs.is_none_or(|p| !p.contains(&Some(*n))))
    })
}

/// The entry of a function by its place ([`entry_after`]).
fn entry_for(template: &[TemplateFn], main: bool, at: Option<usize>, added: bool) -> Option<usize> {
    if added {
        at.filter(|i| *i < template.len())
    } else if main {
        template
            .iter()
            .position(|t| t.main)
            .or((!template.is_empty()).then_some(0))
    } else {
        at.filter(|i| template.get(*i).is_some_and(|t| !t.main))
    }
}

/// A connection point a piece gives its function.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct End {
    /// The index an endpoint names.
    pub idx: u16,
    /// The pin of the part it is; `None` for a point of its function.
    pub pin: Option<u16>,
    /// The point of the function definition it stands for.
    pub def: Option<u16>,
    /// Its name.
    pub name: String,
}

/// The connection points of a function that follows piece `n` of `p`, whose function definition is `def`.
pub fn ends(p: &Part, n: usize, def: Option<&FnDef>) -> Vec<End> {
    let Some(entry) = p.function_template.get(n) else {
        return Vec::new();
    };
    let pattern: Vec<u16> = p.cp_pattern.iter().map(|c| c.idx).collect();
    let named: Vec<End> = (entry.function_cps(&pattern, def).into_iter())
        .filter_map(|t| {
            let c = p.cp_pattern.iter().find(|c| c.idx == t.pattern)?;
            Some(End {
                idx: t.idx,
                pin: Some(t.pattern),
                def: t.def,
                name: c.designation.to_string(),
            })
        })
        .collect();
    if !named.is_empty() {
        return named;
    }
    (def.iter().flat_map(|d| d.cps.iter()))
        .map(|c| End {
            idx: c.idx,
            pin: None,
            def: Some(c.idx),
            name: c.designation.to_string(),
        })
        .collect()
}

/// Where each connection point of `old` is among `new`, those of the same piece in two versions of its part: the same
/// pin under the same name; the same point of one function (`one_function`) where a version gives it no pin of the part;
/// the pin of its name; the same pin renamed. Each new one once.
pub fn follow_ends(old: &[End], new: &[End], one_function: bool) -> Vec<Option<usize>> {
    let mut out = vec![None; old.len()];
    let mut free = vec![true; new.len()];
    type Step = fn(&End, &End) -> bool;
    let steps: [(bool, Step); 4] = [
        (true, |a, b| {
            a.pin == b.pin && a.pin.is_some() && same_name(&a.name, &b.name)
        }),
        (one_function, |a, b| {
            (a.pin.is_none() || b.pin.is_none()) && a.def.is_some() && a.def == b.def
        }),
        (true, |a, b| same_name(&a.name, &b.name)),
        (true, |a, b| a.pin == b.pin && a.pin.is_some()),
    ];
    for (_, step) in steps.into_iter().filter(|(on, _)| *on) {
        for (i, a) in old.iter().enumerate() {
            if out[i].is_none()
                && let Some(j) = (0..new.len()).find(|j| free[*j] && step(a, &new[*j]))
            {
                out[i] = Some(j);
                free[j] = false;
            }
        }
    }
    out
}

/// The members of `p` that name a pin by its designation (a port's data, a supply group's, a gallery's tap) after a pin's rename: `to` gives a pin's new name.
fn follow_names(p: &mut Part, to: &dyn Fn(&Ident) -> Option<Ident>) {
    let follow = |n: &mut Ident| {
        if let Some(now) = to(n) {
            *n = now;
        }
    };
    if let Some(f) = &mut p.sections.fluid {
        f.ports
            .iter_mut()
            .filter(|p| p.position.is_none())
            .for_each(|p| follow(&mut p.designation));
        f.galleries
            .iter_mut()
            .filter_map(|g| g.tap.as_mut())
            .for_each(follow);
    }
    for g in p.sections.plc.iter_mut().flat_map(|p| p.supply_groups.iter_mut()) {
        follow(&mut g.cps.l_plus);
        follow(&mut g.cps.m);
    }
}

/// Whether a person typed something on a pin beside its name.
pub fn typed(c: &CpData) -> bool {
    c.potential_role.is_some()
        || c.output.is_some()
        || c.clamp_type.is_some()
        || c.csa_min.is_some()
        || c.csa_max.is_some()
        || c.max_conductors.is_some()
        || c.twin_ferrule
        || c.face.is_some()
}

/// `pins` as a pattern (each index is once in it).
fn pattern(pins: Vec<CpData>) -> KeyedList<CpData> {
    let mut out = KeyedList::default();
    for c in pins {
        out.insert(c);
    }
    out
}

#[cfg(test)]
mod tests;
