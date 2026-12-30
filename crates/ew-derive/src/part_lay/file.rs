// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A maker's file laid over a held part (doc 14 §5.2.3 rules 2 to 9 and 12).

use super::*;

/// What becomes of a held piece.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// It stays whole.
    Stays,
    /// It is what piece `n` of the file says.
    Becomes(usize),
    /// It goes.
    Goes,
}

/// A pin of the file: where it is in the held part, or that it is new.
#[derive(Clone)]
struct FilePin {
    data: CpData,
    /// The piece of the file that has it.
    piece: Option<usize>,
    /// The held pin it is.
    held: Option<u16>,
    /// The point of an unnamed held piece it names: the piece and the point's place.
    point: Option<(usize, usize)>,
}

struct Lay<'a> {
    held: &'a Part,
    ours: Vec<Piece<'a>>,
    theirs: Vec<Piece<'a>>,
    /// The held pieces that are the file's own, each with its entry of `as_read` where it has one.
    own: Vec<Option<Option<usize>>>,
    pair: Vec<Option<usize>>,
    pins: Vec<FilePin>,
    lines: Vec<LayLine>,
}

/// Whether the file's `name` is `old` with a terminal block in front: `X10:1` for `1` (letter case aside).
fn under_block(name: &Ident, old: &Ident) -> bool {
    let name = name.as_str();
    name.match_indices(':')
        .any(|(at, _)| at > 0 && same_name(&name[at + 1..], old.as_str()))
}

/// The one piece of a part beside its marks.
fn only(pieces: &[Piece<'_>]) -> Option<usize> {
    let mut found = (0..pieces.len()).filter(|k| !pieces[*k].is_mark());
    found.next().filter(|_| found.next().is_none())
}

pub(super) fn lay(held: &Part, new: &Part, used: &[UsedPin], defs: Defs<'_>) -> Laid {
    let ours = read(held, defs);
    let mut theirs = read(new, defs);
    // A file that names no function and no pin of a device says nothing of its pieces (an unreadable macro).
    if theirs.is_empty() && new.cp_pattern.is_empty() && new.kind == PartKind::Device {
        return as_held(held);
    }
    let own = own_pieces(held, &ours);
    let persons = |k: usize| own[k].is_none();
    // A file whose only piece is the reader's fall-back does not say what the part is: where a person said it, the box
    // is no piece, its pins are pins of no piece, and no held piece gives way to it.
    let known = (ours.iter().enumerate()).any(|(k, p)| persons(k) && !p.is_mark() && !p.is_unknown());
    let unknown =
        known && theirs.iter().filter(|p| !p.is_mark()).count() == 1 && theirs.iter().any(Piece::is_unknown);
    let box_at = theirs.iter().position(|p| unknown && p.is_unknown());
    if let Some(n) = box_at {
        theirs.remove(n);
    }
    let mut pair = pair_pieces(
        &ours,
        &theirs,
        &|a, b| same_name(a.1.as_str(), b.1.as_str()),
        &persons,
    );
    // A part of one piece is that piece: what a person made it is what the file's one piece is about.
    if let (Some(k), Some(n)) = (only(&ours), only(&theirs))
        && persons(k)
    {
        pair[k] = Some(n);
    }
    let pins = (new.cp_pattern.iter())
        .map(|c| FilePin {
            data: c.clone(),
            piece: theirs.iter().position(|p| p.has(c.idx)),
            held: None,
            point: None,
        })
        .collect();
    let mut lay = Lay {
        held,
        ours,
        theirs,
        own,
        pair,
        pins,
        lines: Vec::new(),
    };
    lay.find_pins();
    lay.finish(used, unknown, box_at)
}

/// Which held pieces are the file's own: those `as_read` still has as they were taken (its function, its pins' names in
/// order, no symbol chosen), each by its entry; and of a part no file was read into since it remembers what it takes, a
/// piece with more pins than its function has points, which only an earlier reading made.
pub(super) fn own_pieces(held: &Part, ours: &[Piece<'_>]) -> Vec<Option<Option<usize>>> {
    let mut entries: Vec<Option<&AsReadPiece>> = held
        .as_read
        .iter()
        .flat_map(|r| r.pieces.iter())
        .map(Some)
        .collect();
    (ours.iter())
        .map(|p| {
            let taken = |e: &AsReadPiece| {
                p.entry.symbol.is_none()
                    && same_item(&e.fndef, &p.entry.fndef)
                    && e.pins.len() == p.pins.len()
                    && e.pins.iter().zip(&p.pins).all(|(a, (_, b))| a == b)
            };
            let at = entries.iter().position(|e| e.is_some_and(taken));
            if let Some(i) = at {
                entries[i] = None;
                return Some(Some(i));
            }
            let points = p.points().len();
            (held.as_read.is_none() && points > 0 && p.pins.len() > points).then_some(None)
        })
        .collect()
}

impl Lay<'_> {
    /// The held piece of a person that piece `n` of the file, which pairs with none, is a part of (rule 7): the box that
    /// stands for the whole device, or the valve he made another one than the file's, whose solenoids stay with it.
    fn stands_for(&self, n: usize) -> Option<usize> {
        let theirs = &self.theirs[n];
        only(&self.ours)
            .filter(|k| self.persons(*k) && self.ours[*k].is_box() && !theirs.is_mark())
            .or_else(|| {
                (0..self.ours.len()).find(|k| {
                    theirs.is_contact_kind(&ContactKind::Coil)
                        && self.persons(*k)
                        && self.ours[*k].is_contact_kind(&ContactKind::Valve)
                        && self.pair[*k].is_some_and(|m| {
                            !same_item(&self.ours[*k].entry.fndef, &self.theirs[m].entry.fndef)
                        })
                })
            })
    }

    fn persons(&self, k: usize) -> bool {
        self.own[k].is_none()
    }

    /// The indices of the file's pins that piece `n` of the file has, in its order.
    fn of_piece(&self, n: usize) -> Vec<usize> {
        (self.theirs[n].pins.iter())
            .filter_map(|(i, _)| self.pins.iter().position(|p| Some(p.data.idx) == *i))
            .collect()
    }

    fn free(&self, idx: u16) -> bool {
        !self.pins.iter().any(|p| p.held == Some(idx))
    }

    fn placed(&self, i: usize) -> bool {
        self.pins[i].held.is_some() || self.pins[i].point.is_some()
    }

    fn point_free(&self, k: usize, at: usize) -> bool {
        !self.pins.iter().any(|p| p.point == Some((k, at)))
    }

    /// The names the part took from its file at the place its pin `idx` has in its piece: a person who names a pin
    /// anew, or adds one, leaves the taken ones where they were.
    fn taken_at(&self, idx: u16) -> impl Iterator<Item = &Ident> {
        let place = (self.ours.iter()).find_map(|p| {
            let at = p.pins.iter().position(|(i, _)| *i == Some(idx))?;
            Some((p, at))
        });
        place.into_iter().flat_map(|(p, at)| {
            (self.held.as_read.iter().flat_map(|r| r.pieces.iter()))
                .filter(|e| same_item(&e.fndef, &p.entry.fndef) && e.pins.len() <= p.pins.len())
                .filter_map(move |e| e.pins.get(at))
        })
    }

    /// Rule 4: which held pin, or which point of an unnamed held piece, each pin of the file is.
    fn find_pins(&mut self) {
        let same = |a: &Ident, b: &Ident| same_name(a.as_str(), b.as_str());
        // (a) The pin of its name: of the piece its own is paired with first, then wherever it stands.
        for (k, n) in self.pairs() {
            for i in self.of_piece(n) {
                let name = self.pins[i].data.designation.clone();
                let at = (self.ours[k].pins.iter())
                    .find(|(p, d)| p.is_some_and(|p| self.free(p)) && same(d, &name));
                self.pins[i].held = at.and_then(|(p, _)| *p);
            }
        }
        // Where no free pin has the very name, one of a paired piece is the pin of its index, this piece's or no
        // piece's, under the name it has or was taken under with a terminal block in front.
        for (k, n) in self.pairs() {
            for i in self.of_piece(n) {
                let (idx, name) = (self.pins[i].data.idx, &self.pins[i].data.designation);
                let had = self.held.cp_pattern.iter().find(|c| c.idx == idx);
                if self.pins[i].held.is_none()
                    && self.free(idx)
                    && (self.ours[k].has(idx) || !self.ours.iter().any(|p| p.has(idx)))
                    && !(self.held.cp_pattern.iter()).any(|c| self.free(c.idx) && same(&c.designation, name))
                    && had.is_some_and(|c| {
                        under_block(name, &c.designation)
                            || self.taken_at(idx).any(|old| under_block(name, old))
                    })
                {
                    self.pins[i].held = Some(idx);
                }
            }
        }
        for i in 0..self.pins.len() {
            if self.pins[i].held.is_none() {
                let name = &self.pins[i].data.designation;
                let at =
                    (self.held.cp_pattern.iter()).find(|c| self.free(c.idx) && same(&c.designation, name));
                self.pins[i].held = at.map(|c| c.idx);
            }
        }
        for (k, n) in self.pairs() {
            let theirs = self.of_piece(n);
            if self.ours[k].is_unnamed() {
                // (c) The point of its name, else the next free one that takes a wire or a tube.
                self.name_points(k, &theirs, true);
            } else if theirs.len() == self.ours[k].pins.len()
                && shared(&self.ours[k].pins, &self.theirs[n].pins, &|a, b| same(&a.1, &b.1)) == 0
            {
                // (b) Its place.
                self.by_place(k, &theirs);
            }
        }
        self.find_loose();
    }

    fn pairs(&self) -> Vec<(usize, usize)> {
        (self.pair.iter().enumerate())
            .filter_map(|(k, n)| n.map(|n| (k, n)))
            .collect()
    }

    fn by_place(&mut self, k: usize, theirs: &[usize]) {
        for (at, i) in theirs.iter().enumerate() {
            let Some((Some(p), _)) = self.ours[k].pins.get(at).cloned() else {
                continue;
            };
            if !self.placed(*i) && self.free(p) {
                self.pins[*i].held = Some(p);
            }
        }
    }

    /// Whether point `at` of piece `k` takes a wire or a tube.
    fn takes(&self, k: usize, at: usize) -> bool {
        let def = self.ours[k].def.as_ref();
        def.and_then(|d| d.cps.as_slice().get(at))
            .is_some_and(|c| c.physical)
    }

    /// The pins `theirs` on the points of the unnamed piece `k`: each on the point of its name, then (`rest`) on the
    /// next free one. A pin another held piece has stays there; one that waited comes to its point.
    fn name_points(&mut self, k: usize, theirs: &[usize], rest: bool) {
        let elsewhere = |lay: &Self, i: usize| {
            let at = lay.pins[i].held;
            at.is_some_and(|p| lay.ours.iter().any(|o| !o.has_every() && o.has(p)))
        };
        let points = self.ours[k].pins.len();
        for by_name in [true, false] {
            if !by_name && !rest {
                break;
            }
            for &i in theirs {
                if self.pins[i].point.is_some() || elsewhere(self, i) {
                    continue;
                }
                let name = self.pins[i].data.designation.clone();
                let at = (0..points).find(|at| {
                    self.takes(k, *at)
                        && self.point_free(k, *at)
                        && (!by_name || same_name(self.ours[k].pins[*at].1.as_str(), name.as_str()))
                });
                self.pins[i].point = at.map(|at| (k, at));
            }
        }
    }

    /// The pins the file has in no piece, on the pieces of a person that no piece of the file is: on the point of
    /// their name of an unnamed one, on the pin that stands on that point of one whose pins have other names; else,
    /// where one such piece alone takes as many, by their places.
    fn find_loose(&mut self) {
        let loose: Vec<usize> = (0..self.pins.len())
            .filter(|i| self.pins[*i].piece.is_none())
            .collect();
        let open: Vec<usize> = (0..self.ours.len())
            .filter(|k| {
                let p = &self.ours[*k];
                self.persons(*k)
                    && self.pair[*k].is_none()
                    && !p.points().is_empty()
                    && !p.pins.iter().any(|(i, _)| i.is_some_and(|i| !self.free(i)))
            })
            .collect();
        for &k in &open {
            if self.ours[k].is_unnamed() {
                self.name_points(k, &loose, false);
                continue;
            }
            let points: Vec<String> = self.ours[k].points().into_iter().map(str::to_owned).collect();
            if points.len() != self.ours[k].pins.len() {
                continue;
            }
            for &i in &loose {
                let name = self.pins[i].data.designation.clone();
                let at = points.iter().position(|p| same_name(p, name.as_str()));
                let pin = at
                    .and_then(|at| self.ours[k].pins[at].0)
                    .filter(|p| self.free(*p));
                if !self.placed(i) {
                    self.pins[i].held = pin;
                }
            }
        }
        if let [k] = open.as_slice()
            && !loose.iter().any(|i| self.placed(*i))
        {
            let points = self.ours[*k].pins.len();
            if self.ours[*k].is_unnamed() {
                if (0..points).filter(|at| self.takes(*k, *at)).count() == loose.len() {
                    self.name_points(*k, &loose, true);
                }
            } else if points == loose.len() {
                self.by_place(*k, &loose);
            }
        }
    }

    /// The first held piece that stays, other than `but`, and has a pin of the file's piece `n` that `but` has not, with
    /// the names of those it has.
    fn held_by(&self, n: usize, fate: &[Fate], but: Option<usize>) -> Option<(usize, Vec<String>)> {
        let theirs = self.of_piece(n);
        (0..self.ours.len())
            .filter(|k| Some(*k) != but && fate[*k] == Fate::Stays && !self.ours[*k].has_every())
            .find_map(|k| {
                let own = |p: u16| but.is_some_and(|b| self.ours[b].has(p));
                let has = |i: &&usize| (self.pins[**i].held).is_some_and(|p| self.ours[k].has(p) && !own(p));
                let names: Vec<String> = (theirs.iter().filter(has))
                    .map(|i| self.pins[*i].data.designation.to_string())
                    .collect();
                (!names.is_empty()).then_some((k, names))
            })
    }

    /// What becomes of each held piece (rules 5, 6 and 8).
    fn fates(&mut self, used: &[UsedPin], unknown: bool) -> (Vec<Fate>, Vec<bool>) {
        let mut in_use = vec![false; self.ours.len()];
        let mut fate: Vec<Fate> = (0..self.ours.len())
            .map(|k| match (self.persons(k) || unknown, self.pair[k]) {
                (true, _) => Fate::Stays,
                // A piece of the file without names says nothing of its pins.
                (false, Some(n)) if self.theirs[n].is_unnamed() => Fate::Stays,
                (false, Some(n)) => Fate::Becomes(n),
                (false, None) => Fate::Goes,
            })
            .collect();
        // A piece kept keeps its pins from the others: until nothing more is kept.
        loop {
            let mut changed = false;
            for k in 0..self.ours.len() {
                let loses = |u: &&UsedPin| {
                    u.piece == Some(k)
                        && match fate[k] {
                            Fate::Stays => false,
                            Fate::Goes => true,
                            Fate::Becomes(n) => !(self.of_piece(n).iter())
                                .any(|i| u.pin.is_some() && self.pins[*i].held == u.pin),
                        }
                };
                if let Some(u) = used.iter().find(loses) {
                    self.lines.push(LayLine::InUse {
                        piece: Some(self.ours[k].laid()),
                        used: Box::new(u.clone()),
                    });
                    (fate[k], in_use[k], changed) = (Fate::Stays, true, true);
                } else if let Fate::Becomes(n) = fate[k]
                    && let Some((j, pins)) = self.held_by(n, &fate, Some(k))
                {
                    // A pin the file gives it now is in a piece that stays.
                    if !in_use[j] {
                        self.lines.push(LayLine::NotTaken {
                            theirs: self.theirs[n].laid(),
                            pins,
                            piece: self.ours[j].laid(),
                        });
                    }
                    (fate[k], changed) = (Fate::Stays, true);
                }
            }
            if !changed {
                return (fate, in_use);
            }
        }
    }

    fn finish(mut self, used: &[UsedPin], unknown: bool, box_at: Option<usize>) -> Laid {
        let (fate, in_use) = self.fates(used, unknown);
        let memory: Vec<AsReadPiece> = self
            .held
            .as_read
            .iter()
            .flat_map(|r| r.pieces.iter().cloned())
            .collect();
        // The entries of what it took that no held piece is any more, as it was taken: a person changed or removed them.
        let mut left: Vec<bool> = vec![true; memory.len()];
        for at in self.own.iter().flatten().flatten() {
            left[*at] = false;
        }
        let was_taken = |p: &Piece<'_>, left: &[bool]| {
            (memory.iter().enumerate()).position(|(i, e)| {
                left[i]
                    && same_item(&e.fndef, &p.entry.fndef)
                    && (e.pins.is_empty() && p.pins.is_empty()
                        || (e.pins.iter()).any(|a| {
                            (p.pins.iter())
                                .any(|(_, b)| same_name(a.as_str(), b.as_str()) || under_block(b, a))
                        }))
            })
        };
        let mut remembers: Vec<AsReadPiece> = Vec::new();
        let mut remembers_pins: Vec<Ident> = Vec::new();
        let mut next = (self.held.cp_pattern.iter())
            .map(|c| c.idx.saturating_add(1))
            .max()
            .unwrap_or(0);
        let mut fresh = || {
            let idx = next;
            next = next.saturating_add(1);
            idx
        };
        let mut pattern_now: BTreeMap<u16, CpData> =
            self.held.cp_pattern.iter().map(|c| (c.idx, c.clone())).collect();
        // The names a pin or a point had and has, for the members that name pins.
        let mut renamed: Vec<(Ident, Ident)> = Vec::new();
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        let mut template: Vec<TemplateFn> = Vec::new();
        let mut pieces: Vec<Option<usize>> = Vec::new();
        let mut taken: Vec<bool> = vec![false; self.theirs.len()];
        let mut place_of: Vec<Option<usize>> = vec![None; self.theirs.len()];
        let mut described: Vec<String> = Vec::new();
        let mut lines = std::mem::take(&mut self.lines);
        let every = (0..self.ours.len()).find(|k| self.persons(*k) && self.ours[*k].has_every());

        for k in 0..self.ours.len() {
            let ours = &self.ours[k];
            let mut entry = ours.entry.clone();
            match fate[k] {
                Fate::Goes => {
                    lines.push(LayLine::Goes(ours.laid()));
                    pieces.push(None);
                    continue;
                }
                Fate::Becomes(n) => {
                    let mut cps = Vec::new();
                    for i in self.of_piece(n) {
                        let pin = self.pins[i].clone();
                        let idx = match pin.held {
                            Some(idx) => idx,
                            None => {
                                let idx = fresh();
                                pattern_now.insert(
                                    idx,
                                    CpData {
                                        idx,
                                        ..pin.data.clone()
                                    },
                                );
                                idx
                            }
                        };
                        cps.push(idx);
                        self.pins[i].held = Some(idx);
                        if let Some(c) = pattern_now.get_mut(&idx)
                            && c.designation != pin.data.designation
                        {
                            renamed.push((c.designation.clone(), pin.data.designation.clone()));
                            c.designation = pin.data.designation.clone();
                        }
                    }
                    let theirs = &self.theirs[n];
                    if !same_item(&entry.fndef, &theirs.entry.fndef) {
                        entry.fndef = theirs.entry.fndef.clone();
                        entry.symbol = None;
                    }
                    if cps != ours.entry.cps {
                        lines.push(LayLine::HasPins {
                            piece: ours.laid(),
                            pins: (cps.iter())
                                .map(|i| pattern_now[i].designation.to_string())
                                .collect(),
                        });
                    }
                    entry.cps = cps;
                    taken[n] = true;
                    place_of[n] = Some(template.len());
                    remembers.push(theirs.as_taken());
                }
                Fate::Stays => {
                    if let Some(at) = self.own[k] {
                        remembers.push(at.map_or_else(|| ours.as_taken(), |i| memory[i].clone()));
                    }
                    self.person_s(
                        k,
                        in_use[k],
                        &memory,
                        &mut entry,
                        &mut pattern_now,
                        &mut fresh,
                        &mut renamed,
                        &mut remembers_pins,
                        &mut lines,
                    );
                    if let Some(n) = self.pair[k] {
                        place_of[n] = Some(template.len());
                        if let Some(at) = was_taken(&self.theirs[n], &left) {
                            left[at] = false;
                            remembers.push(memory[at].clone());
                        }
                    }
                }
            }
            pieces.push(Some(template.len()));
            template.push(entry);
        }

        // Rule 7: the pieces of the file that no held one is.
        let mut boxed: BTreeMap<usize, Vec<LaidPiece>> = BTreeMap::new();
        for n in 0..self.theirs.len() {
            if self.pair.contains(&Some(n)) {
                continue;
            }
            let theirs = &self.theirs[n];
            if let Some(at) = was_taken(theirs, &left) {
                left[at] = false;
                remembers.push(memory[at].clone());
                lines.push(LayLine::StaysOut(theirs.laid()));
                continue;
            }
            // A box that lists no pin has every pin of the part: a piece beside it would share its own.
            if let Some(k) = every.filter(|_| !theirs.is_mark()) {
                boxed.entry(k).or_default().push(theirs.laid());
                continue;
            }
            if let Some((k, pins)) = self.held_by(n, &fate, None) {
                if !in_use[k] {
                    lines.push(LayLine::NotTaken {
                        theirs: theirs.laid(),
                        pins,
                        piece: self.ours[k].laid(),
                    });
                }
                continue;
            }
            if let Some(k) = self.stands_for(n) {
                boxed.entry(k).or_default().push(theirs.laid());
                continue;
            }
            let mut entry = theirs.entry.clone();
            (entry.main, entry.symbol, entry.cps) = (false, None, Vec::new());
            for i in self.of_piece(n) {
                let idx = self.pins[i].held.unwrap_or_else(&mut fresh);
                pattern_now.entry(idx).or_insert_with(|| CpData {
                    idx,
                    ..self.pins[i].data.clone()
                });
                self.pins[i].held = Some(idx);
                entry.cps.push(idx);
            }
            lines.push(LayLine::ComesIn(theirs.laid()));
            remembers.push(theirs.as_taken());
            taken[n] = true;
            place_of[n] = Some(template.len());
            template.push(entry);
        }
        for (k, mut boxed) in boxed {
            let piece = self.ours[k].laid();
            let pair = self.pair[k].map(|n| self.theirs[n].laid());
            match lines.iter_mut().find(|l| {
                matches!(l, LayLine::ReadAs { piece: p, theirs }
                    if *p == piece || pair.is_some() && theirs.first() == pair.as_ref())
            }) {
                Some(LayLine::ReadAs { theirs, .. }) => theirs.append(&mut boxed),
                _ => lines.push(LayLine::ReadAs { piece, theirs: boxed }),
            }
        }

        // The pins the file has in no piece.
        let took_pins: Vec<Ident> = self
            .held
            .as_read
            .iter()
            .flat_map(|r| r.pins.iter().cloned())
            .collect();
        let took = |name: &Ident| took_pins.iter().any(|p| same_name(p.as_str(), name.as_str()));
        let mut not_known: Vec<String> = Vec::new();
        for i in 0..self.pins.len() {
            if self.pins[i].piece.is_some() || self.placed(i) {
                continue;
            }
            let data = self.pins[i].data.clone();
            let name = data.designation.to_string();
            if unknown {
                not_known.push(name);
            } else if took(&data.designation) {
                lines.push(LayLine::PinStaysOut(name));
            } else {
                let idx = fresh();
                pattern_now.insert(idx, CpData { idx, ..data.clone() });
                self.pins[i].held = Some(idx);
                remembers_pins.push(data.designation);
                if every.is_none() && !template.is_empty() {
                    lines.push(LayLine::PinWaits(name));
                }
            }
        }
        if !not_known.is_empty()
            && let Some(p) = (self.ours.iter().enumerate())
                .find(|(k, p)| self.persons(*k) && !p.is_mark() && !p.is_unknown())
                .map(|(_, p)| p.laid())
        {
            lines.push(LayLine::NotKnown {
                piece: p,
                pins: not_known,
            });
        }
        // The person's piece whose pins the file has under other names, in no piece.
        for (k, ours) in self.ours.iter().enumerate() {
            let other = |p: &FilePin| {
                p.piece.is_none()
                    && p.held.is_some_and(|i| {
                        (ours.pins.iter()).any(|(at, n)| {
                            *at == Some(i) && !same_name(n.as_str(), p.data.designation.as_str())
                        })
                    })
            };
            if self.pair[k].is_none() && !ours.has_every() && self.pins.iter().any(other) {
                let pins = (ours.pins.iter())
                    .filter_map(|(at, _)| self.pins.iter().find(|p| p.held.is_some() && p.held == *at))
                    .map(|p| p.data.designation.to_string())
                    .collect();
                lines.push(LayLine::ReadPins {
                    piece: ours.laid(),
                    pins,
                });
            }
        }

        // The pins that go: those only a piece that went or changed had, and those the file gave outside its pieces,
        // where it has them no more (rule 6); none that something is attached to (rule 8).
        let stays: BTreeSet<u16> = template.iter().flat_map(|t| t.cps.iter().copied()).collect();
        let named_now: BTreeSet<u16> = self.pins.iter().filter_map(|p| p.held).collect();
        for c in self.held.cp_pattern.iter() {
            let of_own = (self.ours.iter().zip(&fate)).any(|(p, f)| *f != Fate::Stays && p.has(c.idx));
            let own_loose =
                !unknown && took(&c.designation) && !self.ours.iter().any(|p| !p.has_every() && p.has(c.idx));
            if !(of_own || own_loose) || stays.contains(&c.idx) || named_now.contains(&c.idx) {
                continue;
            }
            if let Some(u) = used.iter().find(|u| u.pin == Some(c.idx)) {
                lines.push(LayLine::InUse {
                    piece: None,
                    used: Box::new(u.clone()),
                });
                remembers_pins.extend(own_loose.then(|| c.designation.clone()));
                continue;
            }
            if typed(c) {
                lines.push(LayLine::TypedPinGoes(Box::new(c.clone())));
            }
            pattern_now.remove(&c.idx);
        }

        // What the file says of a pin that the part lacks.
        for p in &self.pins {
            let Some(c) = p.held.and_then(|i| pattern_now.get_mut(&i)) else {
                continue;
            };
            names.insert(p.data.designation.to_string(), c.designation.to_string());
            let own = self
                .ours
                .iter()
                .zip(&fate)
                .any(|(o, f)| matches!(f, Fate::Becomes(_)) && o.has(c.idx));
            let mut more = false;
            for (key, value) in &p.data.extra {
                if (own || !c.extra.contains_key(key)) && c.extra.get(key) != Some(value) {
                    c.extra.insert(key.clone(), value.clone());
                    more = true;
                }
            }
            if more {
                described.push(c.designation.to_string());
            }
        }
        if !described.is_empty() {
            lines.push(LayLine::PinData(described));
        }

        // The pins a box gained.
        for (k, ours) in self.ours.iter().enumerate().filter(|(_, p)| p.is_box()) {
            let Some(at) = pieces[k].filter(|_| fate[k] == Fate::Stays) else {
                continue;
            };
            let now: Vec<u16> = if ours.has_every() {
                pattern_now.keys().copied().collect()
            } else {
                template[at].cps.clone()
            };
            if now.iter().any(|i| !ours.has(*i)) {
                lines.push(LayLine::HasPins {
                    piece: ours.laid(),
                    pins: now
                        .iter()
                        .map(|i| pattern_now[i].designation.to_string())
                        .collect(),
                });
            }
        }

        // Rule 9: a file's main piece is main only in a part without one.
        let theirs_main = |n: &usize| self.theirs[*n].entry.main;
        if !template.is_empty() && !template.iter().any(|t| t.main) {
            let had = self.ours.iter().any(|p| p.entry.main);
            let at = (0..self.theirs.len()).find(theirs_main).and_then(|n| place_of[n]);
            if let Some(at) = at
                .filter(|at| had || *at >= pieces.iter().flatten().count())
                .or(had.then_some(0))
            {
                template[at].main = true;
            }
        }

        // What it took before that the file still has, or that no one asked about.
        if unknown {
            remembers.extend(
                (memory.iter().zip(&left))
                    .filter(|(_, l)| **l)
                    .map(|(e, _)| e.clone()),
            );
        }
        let still = |n: &&Ident| {
            unknown
                || self
                    .pins
                    .iter()
                    .any(|p| same_name(p.data.designation.as_str(), n.as_str()))
        };
        let mut pins: Vec<Ident> = took_pins.iter().filter(still).cloned().collect();
        for p in remembers_pins {
            if !pins.contains(&p) {
                pins.push(p);
            }
        }

        let mut part = self.held.clone();
        part.function_template = template;
        part.cp_pattern = pattern(pattern_now.into_values().collect());
        if let Some(f) = &mut part.sections.fluid {
            let gone = |n: &Ident| {
                let is = |c: &CpData| c.designation == *n;
                self.held.cp_pattern.iter().any(is)
                    && !part.cp_pattern.iter().any(is)
                    && !renamed.iter().any(|(was, _)| was == n)
            };
            f.ports.retain(|p| p.position.is_some() || !gone(&p.designation));
        }
        follow_names(&mut part, &|n| {
            renamed
                .iter()
                .find(|(was, _)| was == n)
                .map(|(_, now)| now.clone())
        });
        let kept: BTreeSet<u16> = part.cp_pattern.iter().map(|c| c.idx).collect();
        if let Some(b) = &mut part.box_ {
            b.pins
                .retain(|p| kept.contains(&p.idx) || !self.held.cp_pattern.iter().any(|c| c.idx == p.idx));
        }
        if part != *self.held {
            let was = self.held.as_read.clone().unwrap_or_default();
            let now = AsRead {
                pieces: remembers,
                pins,
                documents: was.documents,
                extra: was.extra,
            };
            part.as_read = (!now.pieces.is_empty()
                || !now.pins.is_empty()
                || !now.documents.is_empty()
                || !now.extra.is_empty())
            .then_some(now);
        }
        // As the file numbers its pieces.
        if let Some(n) = box_at {
            taken.insert(n, false);
        }
        Laid {
            pins: (self.held.cp_pattern.iter())
                .map(|c| c.idx)
                .filter(|i| kept.contains(i))
                .map(|i| (i, i))
                .collect(),
            part,
            pieces,
            ports: names,
            taken,
            lines,
        }
    }

    /// Piece `k`, which stays as it is (rule 5): an unnamed one takes the names the file gives its points; the pins of
    /// its pair that it lacks come in on a box of the same function, and wait beside another piece of it; where the
    /// file reads it otherwise a line says so.
    #[allow(
        clippy::too_many_arguments,
        reason = "the parts of one result, written in one pass"
    )]
    fn person_s(
        &mut self,
        k: usize,
        in_use: bool,
        memory: &[AsReadPiece],
        entry: &mut TemplateFn,
        pattern_now: &mut BTreeMap<u16, CpData>,
        fresh: &mut impl FnMut() -> u16,
        renamed: &mut Vec<(Ident, Ident)>,
        remembers_pins: &mut Vec<Ident>,
        lines: &mut Vec<LayLine>,
    ) {
        let was = self.ours[k].laid();
        let mut names: Vec<String> = was.pins.clone();
        if self
            .pins
            .iter()
            .any(|p| matches!(p.point, Some((j, _)) if j == k))
        {
            names.clear();
            for (at, (_, own)) in self.ours[k].pins.clone().into_iter().enumerate() {
                let from = self.pins.iter().position(|p| p.point == Some((k, at)));
                let idx = match from.and_then(|i| self.pins[i].held) {
                    Some(idx) => idx,
                    None => {
                        let data = from.map(|i| self.pins[i].data.clone());
                        let idx = fresh();
                        pattern_now.insert(
                            idx,
                            data.map_or_else(|| pin(idx, own.clone()), |d| CpData { idx, ..d }),
                        );
                        idx
                    }
                };
                if let Some(i) = from {
                    self.pins[i].held = Some(idx);
                }
                let name = pattern_now[&idx].designation.clone();
                if name != own {
                    renamed.push((own, name.clone()));
                }
                names.push(name.to_string());
                entry.cps.push(idx);
            }
            lines.push(LayLine::Named {
                piece: was.clone(),
                pins: names.clone(),
            });
        }
        let Some(n) = self.pair[k].filter(|_| !in_use && self.persons(k)) else {
            return;
        };
        let mut now = LaidPiece { pins: names, ..was };
        let theirs = self.of_piece(n);
        let new: Vec<usize> = theirs.iter().copied().filter(|i| !self.placed(*i)).collect();
        let named = |i: &usize| self.pins[*i].data.designation.to_string();
        if !same_item(&entry.fndef, &self.theirs[n].entry.fndef) {
            if !self.theirs[n].is_unknown() {
                lines.push(LayLine::ReadAs {
                    piece: now,
                    theirs: vec![self.theirs[n].laid()],
                });
            } else if !new.is_empty() {
                lines.push(LayLine::NotKnown {
                    piece: now,
                    pins: new.iter().map(named).collect(),
                });
            }
            return;
        }
        // A name the part took from its file, which the file gives with its terminal block now, follows it; a name he
        // gave stays.
        for &i in &theirs {
            let is = self.pins[i].data.designation.clone();
            let Some(idx) = self.pins[i].held else { continue };
            if let Some(c) = pattern_now.get_mut(&idx)
                && under_block(&is, &c.designation)
                && (self.taken_at(idx)).any(|old| same_name(old.as_str(), c.designation.as_str()))
            {
                renamed.push((c.designation.clone(), is.clone()));
                c.designation = is;
            }
        }
        let other = |i: &usize| {
            let at = self.pins[*i].held.and_then(|p| pattern_now.get(&p));
            at.is_some_and(|c| !same_name(c.designation.as_str(), &named(i)))
        };
        let lacks =
            !theirs.is_empty() && (self.ours[k].pins.iter()).any(|(p, _)| p.is_some_and(|p| self.free(p)));
        let reads: Option<Vec<String>> =
            (theirs.iter().any(other) || lacks).then(|| theirs.iter().map(named).collect());
        for i in new {
            let data = self.pins[i].data.clone();
            let took = self.held.as_read.iter().flat_map(|r| r.pins.iter()).chain(
                memory
                    .iter()
                    .filter(|e| same_item(&e.fndef, &entry.fndef))
                    .flat_map(|e| e.pins.iter()),
            );
            let name = data.designation.clone();
            if took.into_iter().any(|p| same_name(p.as_str(), name.as_str())) {
                lines.push(LayLine::PinStaysOut(name.to_string()));
                continue;
            }
            let idx = fresh();
            pattern_now.insert(idx, CpData { idx, ..data });
            self.pins[i].held = Some(idx);
            if self.ours[k].is_box() {
                now.pins.push(name.to_string());
                if !self.ours[k].has_every() {
                    entry.cps.push(idx);
                }
            } else {
                lines.push(LayLine::PinWaits(name.to_string()));
            }
            remembers_pins.push(name);
        }
        if let Some(pins) = reads {
            lines.push(LayLine::ReadPins { piece: now, pins });
        }
    }
}

/// A pin of its name alone.
fn pin(idx: u16, designation: Ident) -> CpData {
    CpData {
        idx,
        designation,
        potential_role: None,
        output: None,
        level: None,
        side: None,
        clamp: None,
        clamp_type: None,
        csa_min: None,
        csa_max: None,
        max_conductors: None,
        twin_ferrule: false,
        face: None,
        extra: Default::default(),
    }
}
