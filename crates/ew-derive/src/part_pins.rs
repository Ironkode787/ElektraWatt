// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which pin of a part each point of a device is (doc 07 §3.3.1): [`part_pins`], the one answer of the fit
//! ([`crate::fit_report`]) and of the normaliser that gives a device its part's functions (`ew-commands`'
//! `part_functions`), so that a part that can stand there prints what the fit judged. A point means a pin of its
//! function, by its name there or the one the part prints; the part says what is printed. It reads and writes nothing.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_mltext::natural_key;
use ew_schema::{ContactKind, FnDef, FnRole, Function, FunctionKind, LibRef, Part, starter};

use crate::Q;
use crate::cps::{FunctionCps, base_cp_designation};
use crate::part_lay::{End, ends};

/// A function of a device, as [`part_pins`] reads it.
#[derive(Clone, PartialEq, Debug)]
pub struct OwnFunction {
    /// Whether it is the device's main function.
    pub main: bool,
    /// The piece of the part it has already, which no other takes.
    pub piece: Option<usize>,
    /// Its definition.
    pub def: FnDef,
    /// Per point its index, its own name (the definition's, or a drawn box's pin) and the name it prints.
    pub points: Vec<(u16, String, String)>,
}

/// Where a point stands in a piece: the connection point of the piece's function, and the part's pin; `None`: the piece
/// names no pins, so its function's names are printed.
pub type PartPin = (u16, Option<u16>);

/// The piece of a part a function takes, or would where it had a pin for every point.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TakenPiece {
    /// The entry of the part's function template.
    pub entry: usize,
    /// Per point of the function where it stands in the piece; `None`: the piece has no such pin.
    pub pins: Vec<(u16, Option<PartPin>)>,
    /// Whether the function takes it: it has a pin for every point. A box without points of its own has no pins but the
    /// part's, so it takes its piece whatever its points are called.
    pub whole: bool,
}

impl TakenPiece {
    /// Where point `idx` of the function stands in the piece; `None` where the function has no such point.
    pub fn pin(&self, idx: u16) -> Option<Option<PartPin>> {
        self.pins.iter().find(|(i, _)| *i == idx).map(|(_, to)| *to)
    }
}

/// Function `f` of `q` as [`part_pins`] reads it, having `piece` already. A point the device adds to those of its
/// definition (a terminal's further level) is none of it.
pub fn own_function(q: &Q, f: Id<Function>, piece: Option<usize>) -> Option<OwnFunction> {
    let func = q.functions().get(f)?;
    let def = q.fndefs().get(func.def)?.item.clone();
    let printed = q.get::<FunctionCps>(f);
    let points = (printed.iter())
        .filter_map(|c| {
            let own = def.cps.iter().find(|d| d.idx == c.idx);
            let name = match own {
                Some(d) => d.designation.to_string(),
                None if func.kind == FunctionKind::BlackBox => base_cp_designation(q, f, c.idx)?,
                None => return None,
            };
            Some((c.idx, name, c.designation.clone()))
        })
        .collect();
    Some(OwnFunction {
        main: func.role == FnRole::Main,
        piece,
        def,
        points,
    })
}

/// The piece of `part` each of `functions` (in ID order) takes, and where each of its points stands in it. `None`: no
/// piece is left for it. `def_of` gives the definition an entry of the part's template names.
///
/// 1. **The piece**, of its category and contact kind, each taken once: first each function gets the piece that prints
///    what it prints, then the rest the first left; the main function before the others, and the part's main entry
///    before its others.
/// 2. **The pin**: the names of all its points together, against those of the pins of the piece's *function*, then those
///    the part prints there ([`starter::pins_of`]). A box without points of its own has no pins but the
///    part's, so its points go by the part's names, by name alone.
/// 3. **What is printed**: that pin's place in the piece ([`ends`]).
///
/// A piece without a pin for one of the points is left free ([`TakenPiece::whole`]).
pub fn part_pins(
    functions: &[OwnFunction],
    part: &Part,
    def_of: &dyn Fn(&LibRef) -> Option<FnDef>,
) -> Vec<Option<TakenPiece>> {
    let template = &part.function_template;
    let defs: Vec<Option<FnDef>> = template.iter().map(|t| def_of(&t.fndef)).collect();
    let mut taken: BTreeSet<usize> = functions.iter().filter_map(|f| f.piece).collect();
    let mut out: Vec<Option<TakenPiece>> = (functions.iter())
        .map(|f| {
            let n = f.piece?;
            Some(stand(f, part, n, defs.get(n)?.as_ref()?))
        })
        .collect();
    let mut left: Vec<usize> = (0..functions.len())
        .filter(|k| functions[*k].piece.is_none())
        .collect();
    left.sort_by_key(|k| !functions[*k].main);
    for by_name in [true, false] {
        left.retain(|k| {
            let f = &functions[*k];
            let mut entries: Vec<(usize, &FnDef)> = (defs.iter().enumerate())
                .filter_map(|(n, d)| Some((n, d.as_ref()?)))
                .filter(|(n, d)| !taken.contains(n) && of_one_kind(&f.def, d))
                .filter(|(n, d)| !by_name || prints_alike(f, &ends(part, *n, Some(d))))
                .collect();
            entries.sort_by_key(|(n, _)| (template[*n].main != f.main, *n));
            let stands: Vec<TakenPiece> = (entries.into_iter()).map(|(n, d)| stand(f, part, n, d)).collect();
            let whole = stands.iter().find(|t| t.whole);
            if let Some(t) = whole {
                taken.insert(t.entry);
            }
            out[*k] = whole.or(stands.first()).cloned();
            whole.is_none()
        });
    }
    out
}

/// Whether functions `a` and `b` are of one category and contact kind: one can be the other's piece.
fn of_one_kind(a: &FnDef, b: &FnDef) -> bool {
    let ((x, y, _), (v, w, _)) = (&a.category, &b.category);
    x == v && y == w && a.contact_kind == b.contact_kind
}

/// Whether `f` prints the names of `ends`, in any order.
fn prints_alike(f: &OwnFunction, ends: &[End]) -> bool {
    let sorted = |names: Vec<&String>| -> Vec<String> {
        let mut names: Vec<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
        names.sort();
        names
    };
    sorted(f.points.iter().map(|(_, _, printed)| printed).collect())
        == sorted(ends.iter().map(|e| &e.name).collect())
}

/// Where the points of `f` stand in piece `n` of `part`, whose function is `def`.
fn stand(f: &OwnFunction, part: &Part, n: usize, def: &FnDef) -> TakenPiece {
    let ends = ends(part, n, Some(def));
    // A box without points of its own.
    let bare = def.cps.is_empty();
    let at: Vec<Option<&End>> = if bare {
        let mut taken: BTreeSet<usize> = BTreeSet::new();
        (f.points.iter())
            .map(|(_, own, _)| {
                let want = natural_key(own);
                let found = ends
                    .iter()
                    .enumerate()
                    .find(|(k, e)| !taken.contains(k) && natural_key(&e.name) == want)
                    .map(|(k, _)| k);
                if let Some(k) = found {
                    taken.insert(k);
                    Some(&ends[k])
                } else {
                    None
                }
            })
            .collect()
    } else {
        let own: Vec<&str> = f.points.iter().map(|(_, own, _)| own.as_str()).collect();
        let pins: Vec<&str> = def.cps.iter().map(|c| c.designation.as_str()).collect();
        let at = |pin: u16| ends.iter().find(|e| e.def == Some(pin));
        let printed: Vec<&str> = (def.cps.iter())
            .map(|c| at(c.idx).map_or("", |e| e.name.as_str()))
            .collect();
        let contact = matches!(
            def.contact_kind,
            ContactKind::No | ContactKind::Nc | ContactKind::Co
        );
        (starter::pins_of(&own, &pins, &printed, contact).into_iter())
            .map(|k| at(def.cps.as_slice().get(k?)?.idx))
            .collect()
    };
    let pins: Vec<_> = (f.points.iter().zip(at))
        .map(|((idx, ..), end)| (*idx, end.map(|e| (e.idx, e.pin))))
        .collect();
    TakenPiece {
        entry: n,
        whole: bare || pins.iter().all(|(_, to)| to.is_some()),
        pins,
    }
}

/// The one function that has each piece, among functions that follow one: of several that follow the same, the one that
/// names it, then the main one, then the first by ID. The others are contacts beyond the part's. Each row: the function,
/// the piece it follows, and its record.
pub fn piece_owners<'a>(
    rows: impl IntoIterator<Item = (Id<Function>, usize, &'a Function)>,
) -> BTreeMap<Id<Function>, usize> {
    let mut rows: Vec<_> = (rows.into_iter())
        .map(|(f, n, func)| {
            let names = func.template_entry.map(usize::from) == Some(n);
            (!names, func.role != FnRole::Main, f, n)
        })
        .collect();
    rows.sort_unstable();
    let mut taken = BTreeSet::new();
    (rows.into_iter())
        .filter(|(.., n)| taken.insert(*n))
        .map(|(_, _, f, n)| (f, n))
        .collect()
}
