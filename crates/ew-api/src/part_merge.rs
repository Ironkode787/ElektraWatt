// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pieces of a part read again from a maker's file (doc 14 §5.2.1 rule 12): the one rule of which held piece stays
//! and which piece of the file comes in, for every kind of piece ([`lay_pieces`]).
//!
//! What a person chose a part to be is not undone by a file, which cannot know it (a cushion, a coil the terminal
//! drives, PNP). **A held piece goes only where a piece of the file takes its pins**: one that has a pin of it and
//! others the held pieces have not. A piece whose pins are not named has its function's names. The file's piece that is
//! a held one already brings nothing: the ports of a pneumatic part are as many (each the port of its name, else in
//! order), the pins of any other piece are all there or the held pieces of its function have as many, and a mark is a
//! mark. A black box is the import's own fallback: a held one goes, and the file's comes in only for its pins.

use std::collections::{BTreeMap, BTreeSet};

use ew_mltext::Ident;
use ew_schema::{CpData, FnDef, KeyedList, Part, PartKind, TemplateFn};

/// What a piece is to the merge.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    /// The generic black box.
    Box,
    /// A mark, which has no pin.
    Mark,
    /// A piece of the pneumatic drawing: one with ports, or a coil beside one.
    Pneumatic,
    /// Any other.
    Other,
}

/// A piece of a part as the merge weighs it.
struct Piece<'a> {
    entry: &'a TemplateFn,
    /// The starter function's key; `None` for a function the starter has not.
    key: Option<&'static str>,
    sort: Sort,
    /// Its pins by their names, each with its index in the part's pattern; without one, its function's names.
    pins: Vec<(Option<u16>, String)>,
    /// The names of those that are ports, in its function's order.
    ports: Vec<String>,
}

impl Piece<'_> {
    fn has(&self, name: &str) -> bool {
        self.pins.iter().any(|(_, n)| same(n, name))
    }

    fn meets(&self, other: &Piece<'_>) -> bool {
        self.pins.iter().any(|(_, n)| other.has(n))
    }
}

/// Whether two pins have one name, as a device's pins follow a changed part (`part_functions`).
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The pieces of part `p`, in its template's order.
fn pieces(p: &Part) -> Vec<Piece<'_>> {
    let taken: BTreeSet<u16> = p.function_template.iter().flat_map(|t| t.cps.clone()).collect();
    let mut out: Vec<Piece<'_>> = (p.function_template.iter())
        .map(|entry| {
            let key = crate::output::starter_fndef_key(entry.fndef.item.as_uuid());
            let def = key.and_then(crate::output::starter_fndef_by_key).map(|d| &d.item);
            let mark = def.is_some_and(FnDef::is_mark);
            // An entry that names no pin takes those no other does (doc 03, CP instantiation); a mark none.
            let on = |c: &&CpData| match entry.cps.is_empty() {
                true => !mark && !taken.contains(&c.idx),
                false => !mark && entry.cps.contains(&c.idx),
            };
            let mut found: Vec<&CpData> = p.cp_pattern.iter().filter(on).collect();
            found.sort_by_key(|c| entry.cps.iter().position(|i| *i == c.idx));
            let mut pins: Vec<(Option<u16>, String)> = (found.into_iter())
                .map(|c| (Some(c.idx), c.designation.to_string()))
                .collect();
            if pins.is_empty() {
                pins = (def.iter().flat_map(|d| d.cps.iter()))
                    .map(|c| (None, c.designation.to_string()))
                    .collect();
            }
            let ports = crate::part_pneumatic::fluid_ports(&crate::part_pieces::PieceRow {
                what: key.unwrap_or_default().to_owned(),
                pins: pins.iter().map(|(_, n)| n.clone()).collect(),
                symbol: String::new(),
            });
            let sort = match key {
                Some(ew_schema::starter::FN_BLACKBOX) => Sort::Box,
                _ if mark => Sort::Mark,
                _ if !ports.is_empty() => Sort::Pneumatic,
                _ => Sort::Other,
            };
            Piece {
                entry,
                key,
                sort,
                pins,
                ports: ports.into_iter().map(|(name, _)| name).collect(),
            }
        })
        .collect();
    if out.iter().any(|p| p.sort == Sort::Pneumatic) {
        for p in &mut out {
            if p.key.is_some_and(crate::part_pieces::is_coil) {
                p.sort = Sort::Pneumatic;
            }
        }
    }
    out
}

/// The ports of `pieces`, in order.
fn ports(pieces: &[Piece<'_>]) -> Vec<String> {
    pieces.iter().flat_map(|p| p.ports.iter().cloned()).collect()
}

/// What [`lay_pieces`] makes of a held part and a file's.
pub(crate) struct Laid {
    /// The pins.
    pub(crate) pins: KeyedList<CpData>,
    /// The pieces.
    pub(crate) template: Vec<TemplateFn>,
    /// Each port of the file's pieces that has another name here, with that name.
    renamed: Vec<(String, String)>,
    /// The ports that went with their piece.
    pub(crate) ports_gone: Vec<String>,
    /// Whether the file's pneumatic pieces came in, whose solenoids come with them.
    pub(crate) solenoids: bool,
}

impl Laid {
    /// The port here that port `name` of the file is.
    pub(crate) fn port<'a>(&'a self, name: &'a str) -> &'a str {
        (self.renamed.iter().find(|(file, _)| file == name)).map_or(name, |(_, here)| here)
    }
}

/// Whether a person typed clamp data on pin `c`: what the import never writes on a pin.
pub(crate) fn typed(c: &CpData) -> bool {
    c.potential_role.is_some()
        || c.level.is_some()
        || c.side.is_some()
        || c.clamp.is_some()
        || c.clamp_type.is_some()
        || c.csa_min.is_some()
        || c.csa_max.is_some()
        || c.max_conductors.is_some()
        || c.twin_ferrule
        || c.face.is_some()
}

/// The pieces and the pins of `held` once the file's part `new` is laid over it (the rule: this module's
/// documentation). A piece that comes in stands where the one it replaces stood, drawn by that one's symbol where the
/// two are one function; beside the held ones the file's main piece comes first. A held pin keeps its index, its name
/// and what was typed on it and takes the file's facts of its name; the pins of a piece that goes, go with it but for
/// one a device uses (`used`, by its name): the port that comes in its place has its name, another pin stays. `None`:
/// the file says nothing of the pieces.
pub(crate) fn lay_pieces(held: &Part, new: &Part, used: &BTreeSet<String>) -> Option<Laid> {
    // A tube and a fitting have no piece, which is something said.
    let none = new.kind == PartKind::Tube || (new.sections.fluid.iter()).any(|f| f.fitting.is_some());
    if new.function_template.is_empty() && !none {
        return None;
    }
    let (ours, mut theirs) = (pieces(held), pieces(new));
    let known = ours.iter().any(|p| p.sort != Sort::Box);
    let (h, n) = (ports(&ours), ports(&theirs));
    let same_ports = !h.is_empty() && h.len() == n.len();
    let (goes, mut comes) = weighed(&ours, &theirs, (known, same_ports, !n.is_empty()));
    let stays = |name: &str| {
        (ours.iter().zip(&goes)).any(|(p, gone)| !gone && p.has(name))
            || (theirs.iter().zip(&comes)).any(|(p, come)| *come && p.has(name))
    };
    // Of the file's box beside pieces: what a held box had and no piece takes.
    let boxed =
        |name: &str| known && (!ours.iter().any(|p| p.sort == Sort::Box && p.has(name)) || stays(name));
    let left: Vec<Vec<(Option<u16>, String)>> = (theirs.iter())
        .map(|p| {
            p.pins
                .iter()
                .filter(|(_, x)| p.sort != Sort::Box || !boxed(x))
                .cloned()
                .collect()
        })
        .collect();
    let file_taken: BTreeSet<u16> = (theirs.iter())
        .flat_map(|p| p.pins.iter().filter_map(|(i, _)| *i))
        .collect();
    for ((p, pins), come) in theirs.iter_mut().zip(left).zip(&mut comes) {
        if p.sort == Sort::Box {
            *come = !pins.is_empty();
            p.pins = pins;
        }
    }
    // The ports: each the one of its name, else in order.
    let by_name = n.iter().all(|p| h.contains(p));
    let mut renamed: Vec<(String, String)> = Vec::new();
    if !by_name {
        renamed = (n.iter().cloned().zip(h.iter().cloned()))
            .filter(|(file, here)| {
                same_ports || used.contains(here) && !n.contains(here) && !h.contains(file)
            })
            .collect();
    }
    let here = |name: &str| -> String {
        (renamed.iter().find(|(file, _)| file == name))
            .map_or(name, |(_, h)| h.as_str())
            .to_owned()
    };
    let coming = |name: &str| {
        (theirs.iter().zip(&comes)).any(|(p, c)| *c && p.pins.iter().any(|(_, x)| same(&here(x), name)))
    };
    let staying = |name: &str| ours.iter().zip(&goes).any(|(p, gone)| !gone && p.has(name));

    // The held pins that stay: those of the pieces that stay, one a device uses, one no piece takes that the file has
    // or a person typed on.
    let mut pins = KeyedList::new();
    for c in &held.cp_pattern {
        let name = c.designation.as_str();
        let on: Vec<bool> = (ours.iter().zip(&goes))
            .filter(|(p, _)| p.pins.iter().any(|(i, _)| *i == Some(c.idx)))
            .map(|(_, gone)| *gone)
            .collect();
        let stays = match on.as_slice() {
            [] => {
                !coming(name)
                    && (none
                        || known && typed(c)
                        || new.cp_pattern.iter().any(|f| same(f.designation.as_str(), name)))
            }
            gone => gone.contains(&false) || used.contains(name) && !coming(name),
        };
        if stays {
            pins.insert(c.clone());
        }
    }
    for c in pins.clone().iter() {
        let file =
            (new.cp_pattern.iter()).find(|f| same(&here(f.designation.as_str()), c.designation.as_str()));
        if let Some(f) = file {
            let mut c = c.clone();
            c.extra.extend(f.extra.clone());
            pins.insert(c);
        }
    }

    // The file's pins that come in: its pieces', and those no piece of it takes (a sensor's wires), but for the ones a
    // piece that stays has: of its name, or, where none has a name of it, as many.
    let loose: Vec<&CpData> = (new.cp_pattern.iter())
        .filter(|c| !file_taken.contains(&c.idx))
        .collect();
    let wires: usize = (ours.iter().zip(&goes))
        .filter(|(p, gone)| !**gone && p.sort != Sort::Box)
        .map(|(p, _)| p.pins.len() - p.ports.len().min(p.pins.len()))
        .sum();
    let theirs_all = loose.len() == wires && !loose.iter().any(|c| staying(c.designation.as_str()));
    let mut incoming: Vec<&CpData> = (theirs.iter().zip(&comes))
        .filter(|(_, come)| **come)
        .flat_map(|(p, _)| p.pins.iter().filter_map(|(i, _)| *i))
        .filter_map(|i| new.cp_pattern.get(&i))
        .collect();
    incoming.extend((loose.into_iter()).filter(|c| {
        let name = c.designation.as_str();
        !theirs_all && !staying(name) && !pins.iter().any(|p| same(p.designation.as_str(), name))
    }));
    // Each on the held pin of its name, what was typed there with it; then the others at the file's index, else after.
    let mut at: BTreeMap<u16, u16> = BTreeMap::new();
    for by_held in [true, false] {
        for c in &incoming {
            if at.contains_key(&c.idx) {
                continue;
            }
            let name = here(c.designation.as_str());
            let was = (held.cp_pattern.iter())
                .find(|h| same(h.designation.as_str(), &name) && pins.get(&h.idx).is_none());
            if by_held && was.is_none() {
                continue;
            }
            let mut pin = was.unwrap_or(c).clone();
            if was.is_some() {
                pin.extra.extend(c.extra.clone());
            } else {
                if let Ok(name) = Ident::from_input(&name) {
                    pin.designation = name;
                }
                if pins.get(&pin.idx).is_some() {
                    pin.idx = next(&pins);
                }
            }
            at.insert(c.idx, pin.idx);
            pins.insert(pin);
        }
    }

    // The pieces.
    let enter = |f: &Piece<'_>, main: bool| TemplateFn {
        main,
        cps: (f.pins.iter())
            .filter_map(|(i, _)| i.and_then(|i| at.get(&i)).copied())
            .collect(),
        symbol: (ours.iter().zip(&goes))
            .find(|(p, gone)| **gone && p.entry.fndef.item == f.entry.fndef.item && p.entry.symbol.is_some())
            .map_or_else(|| f.entry.symbol.clone(), |(p, _)| p.entry.symbol.clone()),
        ..f.entry.clone()
    };
    let mut template: Vec<TemplateFn> = Vec::new();
    let mut entered = vec![false; theirs.len()];
    for (p, gone) in ours.iter().zip(&goes) {
        if !gone {
            template.push(p.entry.clone());
            continue;
        }
        if !known {
            continue;
        }
        let first = template.len();
        for (k, f) in theirs.iter().enumerate() {
            let one = p.sort == Sort::Pneumatic && f.sort == Sort::Pneumatic;
            if comes[k] && !entered[k] && (one || p.meets(f)) {
                entered[k] = true;
                template.push(enter(f, p.entry.main && f.entry.main));
            }
        }
        if p.entry.main && !template[first..].iter().any(|t| t.main) && first < template.len() {
            template[first].main = true;
        }
    }
    for (k, f) in theirs.iter().enumerate().filter(|(k, _)| comes[*k]) {
        if entered[k] {
            continue;
        }
        if known && f.entry.main {
            for t in &mut template {
                t.main = false;
            }
            template.insert(0, enter(f, true));
        } else {
            template.push(enter(f, f.entry.main));
        }
    }
    if let Some(first) = template
        .first_mut()
        .filter(|_| held.function_template.iter().any(|t| t.main))
        && !first.main
        && !template.iter().skip(1).any(|t| t.main)
    {
        template[0].main = true;
    }
    // A piece that stays and names no pin would take the pins that came in: it names its own.
    let indices = |p: &KeyedList<CpData>| -> Vec<u16> { p.iter().map(|c| c.idx).collect() };
    if indices(&pins) != indices(&held.cp_pattern) && !pins.is_empty() {
        for p in (ours.iter().zip(&goes)).filter(|(p, gone)| !**gone && p.entry.cps.is_empty()) {
            let mut cps = Vec::new();
            for (idx, name) in &p.0.pins {
                cps.push(match (idx, Ident::from_input(name)) {
                    (Some(idx), _) => *idx,
                    (None, Ok(name)) => {
                        let pin = pin(next(&pins), name);
                        let idx = pin.idx;
                        pins.insert(pin);
                        idx
                    }
                    (None, Err(_)) => continue,
                });
            }
            if let Some(t) = template
                .iter_mut()
                .find(|t| t.cps.is_empty() && t.fndef == p.0.entry.fndef)
            {
                t.cps = cps;
            }
        }
    }
    let ports_gone = (ours.iter().zip(&goes))
        .filter(|(_, gone)| **gone)
        .flat_map(|(p, _)| p.ports.iter().cloned())
        .filter(|p| !coming(p) && !staying(p))
        .collect();
    let solenoids = !known || (theirs.iter().zip(&comes)).any(|(p, come)| *come && p.sort == Sort::Pneumatic);
    Some(Laid {
        pins,
        template,
        renamed,
        ports_gone,
        solenoids,
    })
}

/// Which of the held pieces `ours` go and which of the file's `theirs` come in: `known` whether a held one is more than
/// a black box, `same_ports` whether the ports pair, `ported` whether the file has any.
fn weighed(
    ours: &[Piece<'_>],
    theirs: &[Piece<'_>],
    (known, same_ports, ported): (bool, bool, bool),
) -> (Vec<bool>, Vec<bool>) {
    let mut goes: Vec<bool> = (ours.iter())
        .map(|p| p.sort == Sort::Box || p.sort == Sort::Pneumatic && ported && !same_ports)
        .collect();
    // A piece that goes may leave pins of the file's others undrawn, so until nothing more goes.
    loop {
        let staying = || ours.iter().zip(&goes).filter(|(_, gone)| !**gone).map(|(p, _)| p);
        let comes: Vec<bool> = (theirs.iter())
            .map(|f| match f.sort {
                Sort::Box => !known,
                Sort::Mark => !ours.iter().any(|p| p.sort == Sort::Mark),
                Sort::Pneumatic => !same_ports,
                Sort::Other if ours.iter().any(|p| p.meets(f)) => {
                    !f.pins.iter().all(|(_, name)| staying().any(|p| p.has(name)))
                }
                Sort::Other => {
                    let alike: usize = staying().filter(|p| p.key == f.key).map(|p| p.pins.len()).sum();
                    alike != f.pins.len()
                }
            })
            .collect();
        let next: Vec<bool> = (ours.iter().zip(&goes))
            .map(|(p, gone)| *gone || theirs.iter().zip(&comes).any(|(f, come)| *come && f.meets(p)))
            .collect();
        if next == goes {
            return (goes, comes);
        }
        goes = next;
    }
}

/// The index after those of `pins`.
fn next(pins: &KeyedList<CpData>) -> u16 {
    pins.iter().last().map_or(0, |c| c.idx.saturating_add(1))
}

/// A pin of its name alone.
fn pin(idx: u16, designation: Ident) -> CpData {
    CpData {
        idx,
        designation,
        potential_role: None,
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
