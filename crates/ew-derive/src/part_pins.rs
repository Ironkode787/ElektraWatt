// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which pin of a part each point of a device is (doc 07 §3.3.1): [`part_pins`] for functions that had no piece of
//! the part, and [`pieces_after`] for those that had one once the part draws otherwise. Each is the one answer of the
//! fit ([`crate::fit_report`]) and of the normaliser that gives a device its part's functions (`ew-commands`'
//! `part_functions`), so that a part that can stand there prints what the fit judged. A point means a pin of its
//! function, by its name there or the one the part prints; the part says what is printed. It reads and writes nothing.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_mltext::natural_key;
use ew_schema::{
    ContactKind, FnDef, FnRole, Function, FunctionKind, LibRef, Part, starter, template_entry_of_function,
};

use crate::Q;
use crate::cps::{FunctionCps, base_cp_designation};
use crate::part_lay::{self, End, ends};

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
    /// Per point of a [`Former`] the program numbered on the name its part gives it, behind the one it prints
    /// ([`pin_names`]); else empty.
    pub behind: Vec<(u16, String)>,
}

impl OwnFunction {
    /// The name point `idx` goes by beside the one it prints.
    fn behind(&self, idx: u16) -> Option<&String> {
        self.behind.iter().find(|(i, _)| *i == idx).map(|(_, name)| name)
    }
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
        behind: Vec::new(),
    })
}

/// The names function `f` goes by at its point `idx` across a change of its part (doc 07 §3.3.1), the one it prints
/// first: a number the program gave it by numbering on, then the name its part gives it. A name a person typed over a pin
/// is neither, as it follows the part's pin.
pub fn pin_names(q: &Q, f: Id<Function>, idx: u16) -> Vec<String> {
    let given = q.functions().get(f).and_then(|func| {
        let o = func.cp_overrides.iter().find(|o| o.idx == idx && o.by_program)?;
        Some(o.designation.as_ref()?.to_string())
    });
    given.into_iter().chain(base_cp_designation(q, f, idx)).collect()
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
    let mut taken: BTreeSet<usize> = functions.iter().filter_map(|f| f.piece).collect();
    let all = (0..functions.len()).collect();
    take(functions, &[all], part, def_of, &mut taken, &|_, _| Some(0))
}

/// [`part_pins`] where the pieces `taken` are gone, the ones taken here added to them, and `rank` says which of the
/// rest function `k` may take, the lower first. The functions of each of `turns` choose before those of the next. All of
/// them go by one kind of name: what they print, or, where that finds more of them a piece, what their part called them
/// where the program numbered them on.
fn take(
    functions: &[OwnFunction],
    turns: &[Vec<usize>],
    part: &Part,
    def_of: &dyn Fn(&LibRef) -> Option<FnDef>,
    taken: &mut BTreeSet<usize>,
    rank: &dyn Fn(usize, usize) -> Option<u8>,
) -> Vec<Option<TakenPiece>> {
    let template = &part.function_template;
    let defs: Vec<Option<FnDef>> = template.iter().map(|t| def_of(&t.fndef)).collect();
    // How many the names found a piece, what each function takes, and the pieces gone then.
    let matched = |behind: bool| {
        let mut taken = taken.clone();
        let mut out: Vec<Option<TakenPiece>> = (functions.iter())
            .map(|f| {
                let n = f.piece?;
                Some(stand(f, part, n, defs.get(n)?.as_ref()?))
            })
            .collect();
        let mut named = 0;
        for turn in turns {
            let mut left: Vec<usize> = (turn.iter().copied())
                .filter(|k| functions[*k].piece.is_none())
                .collect();
            left.sort_by_key(|k| !functions[*k].main);
            // The piece that prints the function's name, then any.
            for by_name in [true, false] {
                let before = left.len();
                left.retain(|k| {
                    let f = &functions[*k];
                    let mut entries: Vec<(usize, &FnDef)> = (defs.iter().enumerate())
                        .filter_map(|(n, d)| Some((n, d.as_ref()?)))
                        .filter(|(n, d)| {
                            !taken.contains(n) && of_one_kind(&f.def, d) && rank(*k, *n).is_some()
                        })
                        .filter(|(n, d)| !by_name || prints_alike(f, behind, &ends(part, *n, Some(d))))
                        .collect();
                    entries.sort_by_key(|(n, _)| (rank(*k, *n), template[*n].main != f.main, *n));
                    let stands: Vec<TakenPiece> =
                        (entries.into_iter()).map(|(n, d)| stand(f, part, n, d)).collect();
                    let whole = stands.iter().find(|t| t.whole);
                    if let Some(t) = whole {
                        taken.insert(t.entry);
                    }
                    out[*k] = whole.or(stands.first()).cloned();
                    whole.is_none()
                });
                if by_name {
                    named += before - left.len();
                }
            }
        }
        (named, out, taken)
    };
    let (printed, called) = (matched(false), matched(true));
    let (_, out, gone) = if called.0 > printed.0 { called } else { printed };
    *taken = gone;
    out
}

/// A function that had a piece of its device's part, as [`pieces_after`] reads it.
#[derive(Clone, PartialEq, Debug)]
pub struct Former {
    /// The function.
    pub f: Id<Function>,
    /// As [`part_pins`] reads it.
    pub own: OwnFunction,
    /// The piece of the part it had.
    pub was: usize,
    /// Whether it is drawn or has a wire on it.
    pub used: bool,
}

/// The functions of `device` that have a piece of the part copy `copy`, among its part uses of the added part `group`
/// (`None`: its own), each piece owned by one function ([`piece_owners`]), in ID order. Each prints here the names it
/// goes by ([`pin_names`]).
pub fn formers(q: &Q, device: Id<ew_schema::Device>, group: Option<u16>, copy: Id<Part>) -> Vec<Former> {
    let Some(dev) = q.devices().get(device) else {
        return Vec::new();
    };
    let parts = q.parts();
    let uses =
        (dev.parts.iter()).filter_map(|u| parts.get(u.part.copy).map(|p| (u.part.copy, u.added, &p.item)));
    let rows: Vec<(Id<Function>, usize, &Function)> = (q.idx().functions_of_device(device))
        .filter_map(|f| Some((f, &**q.functions().get(f)?)))
        .filter(|(_, func)| {
            let its = func
                .added
                .filter(|n| dev.parts.iter().any(|u| u.added == Some(*n)));
            its == group
                && matches!(func.kind, FunctionKind::Normal | FunctionKind::BlackBox)
                && func.bus_port.is_none()
                && !ew_model::left_over(func)
        })
        .filter_map(|(f, func)| {
            let names = |t: &ew_schema::TemplateFn| {
                let def: Id<FnDef> =
                    ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid());
                def == func.def
            };
            let (of, _, n) =
                template_entry_of_function(uses.clone(), func.added, func.template_entry, names)?;
            (of == copy).then_some((f, n, func))
        })
        .collect();
    let owners = piece_owners(rows.iter().copied());
    (owners.into_iter())
        .filter_map(|(f, was)| {
            let mut own = own_function(q, f, None)?;
            for (idx, _, printed) in &mut own.points {
                let mut names = pin_names(q, f, *idx).into_iter();
                if let Some(name) = names.next() {
                    *printed = name;
                }
                own.behind.extend(names.next().map(|name| (*idx, name)));
            }
            Some(Former {
                f,
                own,
                was,
                used: q.idx().reps_of_function(f).next().is_some()
                    || !q.idx().connected_cps_of_function(f).is_empty(),
            })
        })
        .collect()
}

/// [`ew_model::part_lacks_contact`] for function `f` of `q`'s project.
pub fn part_lacks_contact(q: &Q, f: &Function) -> bool {
    let parts = q.parts();
    let pieces = |p| parts.get(p).is_some_and(|p| !p.item.function_template.is_empty());
    (f.device.and_then(|d| q.devices().get(d))).is_some_and(|d| ew_model::part_lacks_contact(d, f, pieces))
}

/// Where each point of the former `f` stands in piece `n` of `new`, by the names it goes by ([`pin_names`]): a name
/// counts only among the pins of the piece. The fit judges its wired points by it.
pub(crate) fn stands_after(
    f: &Former,
    new: &Part,
    n: usize,
    def_of: &dyn Fn(&LibRef) -> Option<FnDef>,
) -> TakenPiece {
    let def = new.function_template.get(n).and_then(|t| def_of(&t.fndef));
    let after = ends(new, n, def.as_ref());
    let pins: Vec<_> = (f.own.points.iter())
        .map(|(idx, _, printed)| {
            let end = ([Some(printed), f.own.behind(*idx)].into_iter().flatten()).find_map(|name| {
                let key = natural_key(name);
                after.iter().find(|e| natural_key(&e.name) == key)
            });
            (*idx, end.map(|e| (e.idx, e.pin)))
        })
        .collect();
    TakenPiece {
        entry: n,
        whole: pins.iter().all(|(_, to)| to.is_some()),
        pins,
    }
}

/// The piece of `new` that each of `formers`, which had a piece of `old`, has once its device's part draws as `new`
/// does; `None`: `new` has none for it. `version`: `new` is `old` corrected ([`part_lay::is_version_of`]). The one
/// answer of every way a part comes to draw otherwise (doc 07 §3.3.1).
///
/// - A part corrected: the piece its own pairs with ([`part_lay::pairs`]).
/// - Another part: of its category and contact kind, first the piece that prints what it prints, then the first left,
///   each once ([`part_pins`]). Where the program numbered contacts on, what their old part called them is tried too, for
///   all of them together. The main function, the drawn and the wired ones choose before the rest, within each in the old
///   part's order. A main pole (a contact 1-2, 3-4, … of a part that has 1-2 and 3-4) takes a pole first, and
///   an auxiliary contact takes none, unless it prints that pole's pins.
/// - The main function takes the new main entry where no piece is left for it; any other has none.
pub fn pieces_after(
    formers: &[Former],
    old: &Part,
    new: &Part,
    version: bool,
    def_of: &dyn Fn(&LibRef) -> Option<FnDef>,
) -> Vec<Option<usize>> {
    let mut out = if version {
        let pairs = part_lay::pairs(old, new, def_of);
        (formers.iter())
            .map(|f| pairs.get(f.was).copied().flatten())
            .collect()
    } else {
        of_another_part(formers, old, new, def_of)
    };
    let template = &new.function_template;
    let main = (template.iter().position(|t| t.main)).or((!template.is_empty()).then_some(0));
    for (k, f) in formers.iter().enumerate() {
        if f.own.main && out[k].is_none() && !out.contains(&main) {
            out[k] = main;
        }
    }
    out
}

/// [`pieces_after`] for another part than the functions had a piece of.
fn of_another_part(
    formers: &[Former],
    old: &Part,
    new: &Part,
    def_of: &dyn Fn(&LibRef) -> Option<FnDef>,
) -> Vec<Option<usize>> {
    let (old_poles, new_poles) = (poles(old, def_of), poles(new, def_of));
    let mut order: Vec<usize> = (0..formers.len()).collect();
    order.sort_by_key(|k| (!formers[*k].own.main, !formers[*k].used, formers[*k].was));
    let (first, rest): (Vec<usize>, Vec<usize>) =
        (order.into_iter()).partition(|k| formers[*k].own.main || formers[*k].used);
    let functions: Vec<OwnFunction> = formers.iter().map(|f| f.own.clone()).collect();
    let rank = |k: usize, n: usize| -> Option<u8> {
        let pole = new_poles.get(n) == Some(&Some(true));
        match old_poles.get(formers[k].was).copied().flatten() {
            // The old part gave it no numbers, so nothing tells what it was.
            None => Some(0),
            Some(true) => Some(u8::from(!pole)),
            Some(false) => {
                let def = new.function_template.get(n).and_then(|t| def_of(&t.fndef));
                (!pole || prints_alike(&functions[k], false, &ends(new, n, def.as_ref()))).then_some(0)
            }
        }
    };
    let pieces = take(
        &functions,
        &[first, rest],
        new,
        def_of,
        &mut BTreeSet::new(),
        &rank,
    );
    (pieces.into_iter())
        .map(|piece| piece.filter(|t| t.whole).map(|t| t.entry))
        .collect()
}

/// Per piece of part `p` whether it is a main pole: a contact of the pins 1-2, 3-4, 5-6 or 7-8 (`1/L1`, `2/T1` count as
/// 1 and 2), in a part that has contacts 1-2 and 3-4. A part stores no such mark, so the numbers tell. `None` for a
/// piece that names no pins of the part.
fn poles(p: &Part, def_of: &dyn Fn(&LibRef) -> Option<FnDef>) -> Vec<Option<bool>> {
    let pairs: Vec<Option<Option<u8>>> = (p.function_template.iter().enumerate())
        .map(|(n, t)| {
            let def = def_of(&t.fndef);
            let ends = ends(p, n, def.as_ref());
            if ends.iter().all(|e| e.pin.is_none()) {
                return None;
            }
            let contact = def.is_some_and(|d| matches!(d.contact_kind, ContactKind::No | ContactKind::Nc));
            let mut numbers: Vec<u8> = (ends.iter())
                .filter_map(|e| e.name.split('/').next()?.trim().parse().ok())
                .collect();
            numbers.sort_unstable();
            Some(match numbers[..] {
                [a, b] if contact && ends.len() == 2 && a % 2 == 1 && a <= 7 && b == a + 1 => Some(a),
                _ => None,
            })
        })
        .collect();
    let has = |first: u8| pairs.contains(&Some(Some(first)));
    let has_poles = has(1) && has(3);
    (pairs.iter())
        .map(|p| p.map(|pair| has_poles && pair.is_some()))
        .collect()
}

/// The pieces of `new` that no piece of `old`, the same part before, pairs with: those the correction added.
pub fn new_pieces(old: &Part, new: &Part, def_of: &dyn Fn(&LibRef) -> Option<FnDef>) -> Vec<usize> {
    let pairs = part_lay::pairs(old, new, def_of);
    (0..new.function_template.len())
        .filter(|n| !pairs.contains(&Some(*n)))
        .collect()
}

/// Whether functions `a` and `b` are of one category and contact kind: one can be the other's piece.
fn of_one_kind(a: &FnDef, b: &FnDef) -> bool {
    let ((x, y, _), (v, w, _)) = (&a.category, &b.category);
    x == v && y == w && a.contact_kind == b.contact_kind
}

/// Whether `f` prints the names of `ends`, in any order; where `behind`, the names its part gave it.
fn prints_alike(f: &OwnFunction, behind: bool, ends: &[End]) -> bool {
    let sorted = |names: Vec<&String>| -> Vec<String> {
        let mut names: Vec<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
        names.sort();
        names
    };
    let names =
        (f.points.iter()).map(|(idx, _, printed)| f.behind(*idx).filter(|_| behind).unwrap_or(printed));
    sorted(names.collect()) == sorted(ends.iter().map(|e| &e.name).collect())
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
