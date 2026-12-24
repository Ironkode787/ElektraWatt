// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The CPs of a template-origin function (doc 03 §7 "CP instantiation"): which template entry a function
//! follows and how that entry's pattern CPs pair with its function definition's CPs.
//!
//! One rule, read by every place that needs a template-origin function's CP indices: the derived `function_cps`
//! (`ew-derive`), the tables importer's connection endpoints (`ew-import-tables`), the endpoint remapping of
//! `library.update` (`ew-commands`) and the place catalogue's preview (`ew-api`).

use crate::library::{FnDef, Part, TemplateFn};

/// One CP of a template-origin function: the pattern entry it is drawn as, its function CP index and the FnDef CP
/// it stands for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TemplateCp {
    /// The `CpData.idx` of the part pattern entry the CP is drawn as.
    pub pattern: u16,
    /// The function CP index (what `Endpoint::Cp` names).
    pub idx: u16,
    /// The `CpDef.idx` of the FnDef CP the CP stands for; `None` when the FnDef has none for it.
    pub def: Option<u16>,
}

/// The pins of its part a piece has ([`TemplateFn::pins`], doc 14 §5.2.3 rule 1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PiecePins<'a> {
    /// The pins its entry names, by `CpData.idx`, in the piece's order.
    Named(&'a [u16]),
    /// None of the part's: its function's points, under the function's own names.
    Points,
    /// Every pin of the part: a box (a function without points) whose entry names none.
    Every,
    /// None at all: a mark.
    None,
}

impl PiecePins<'_> {
    /// Whether the piece has the pattern entry `idx`.
    #[must_use]
    pub fn has(&self, idx: u16) -> bool {
        match self {
            PiecePins::Named(pins) => pins.contains(&idx),
            PiecePins::Every => true,
            PiecePins::Points | PiecePins::None => false,
        }
    }
}

impl TemplateFn {
    /// Which pins of its part the piece has, the one reader of [`TemplateFn::cps`] (doc 14 §5.2.3 rule 1): a mark
    /// FnDef ([`FnDef::is_mark`]) none, whatever its entry names (the mark stands for its sensor beside the actuator,
    /// and the sensor's other pieces take its pins, doc 11 §3.4 rule 2); else the pins its entry names; without a name
    /// a function with points its own points and a box every pin. A piece whose FnDef copy is missing (`def` `None`)
    /// reads as a box.
    #[must_use]
    pub fn pins(&self, def: Option<&FnDef>) -> PiecePins<'_> {
        piece_pins(&self.cps, def)
    }

    /// The CPs of a function following this entry, in function CP index order. `pattern` lists the part's
    /// `cp_pattern` indices (in any order) and `def` is the FnDef copy (`None` when the copy is missing).
    ///
    /// Of the pins the piece has ([`TemplateFn::pins`]): where it names as many pattern entries as the FnDef has CPs
    /// and every index it lists is in the pattern, they pair **by position**: the FnDef's `k`-th CP (in `idx` order)
    /// is drawn as pattern entry `cps[k]` and keeps the FnDef CP's `idx` (a relay's second changeover contact, pattern
    /// `[5, 6, 7]`, gets CPs 0, 1 and 2). Otherwise (a box's whole pattern, another count, an index outside the
    /// pattern) the selected pattern entries keep their own `idx`, in `idx` order, and stand for the FnDef CP of the
    /// same `idx`. Where the pattern's indices are the FnDef's, both readings agree. A piece with its function's own
    /// points is drawn as no pattern entry and gives none here: its CPs are the FnDef's.
    #[must_use]
    pub fn function_cps(&self, pattern: &[u16], def: Option<&FnDef>) -> Vec<TemplateCp> {
        pair_template_cps(&self.cps, pattern, def)
    }
}

/// [`TemplateFn::function_cps`] for an entry given by its `cps` alone (a reader that holds the entry in another
/// shape, such as the tables importer).
#[must_use]
pub fn pair_template_cps(entry_cps: &[u16], pattern: &[u16], def: Option<&FnDef>) -> Vec<TemplateCp> {
    let named = match piece_pins(entry_cps, def) {
        PiecePins::Named(pins) => Some(pins),
        PiecePins::Every => None,
        PiecePins::Points | PiecePins::None => return Vec::new(),
    };
    let def_cps: Vec<u16> = def
        .map(|d| d.cps.iter().map(|c| c.idx).collect())
        .unwrap_or_default();
    pair(named, pattern, &def_cps)
}

/// [`TemplateFn::pins`] for an entry given by its `cps` alone.
fn piece_pins<'a>(entry_cps: &'a [u16], def: Option<&FnDef>) -> PiecePins<'a> {
    match def {
        Some(d) if d.is_mark() => PiecePins::None,
        _ if !entry_cps.is_empty() => PiecePins::Named(entry_cps),
        Some(d) if !d.cps.is_empty() => PiecePins::Points,
        _ => PiecePins::Every,
    }
}

/// The pairing of [`TemplateFn::function_cps`] by the FnDef's CP indices; `named` is `None` for the whole pattern.
fn pair(named: Option<&[u16]>, pattern: &[u16], def_cps: &[u16]) -> Vec<TemplateCp> {
    let mut def: Vec<u16> = def_cps.to_vec();
    def.sort_unstable();
    def.dedup();
    if let Some(named) = named.filter(|n| n.len() == def.len() && n.iter().all(|i| pattern.contains(i))) {
        return named
            .iter()
            .zip(&def)
            .map(|(p, d)| TemplateCp {
                pattern: *p,
                idx: *d,
                def: Some(*d),
            })
            .collect();
    }
    let mut selected: Vec<u16> = pattern
        .iter()
        .copied()
        .filter(|c| named.is_none_or(|n| n.contains(c)))
        .collect();
    selected.sort_unstable();
    selected.dedup();
    selected
        .into_iter()
        .map(|p| TemplateCp {
            pattern: p,
            idx: p,
            def: def.binary_search(&p).ok().map(|_| p),
        })
        .collect()
}

/// The template entry a function follows among its device's part uses, the one rule every reader takes (the CP
/// derivation, the normaliser `part_functions`, `library.update`, the place catalogue and the invariants).
///
/// `uses` gives each part use of the device, in `Device.parts` order, as a caller's key, its added-part number
/// (`PartUse.added`) and the part copy (a use whose copy is missing is left out); `added` is `Function.added`,
/// `template_entry` is `Function.template_entry`; `names_def` tells whether an entry names the function's FnDef copy.
///
/// - A function with a number that a use carries follows that use only: the entry at `template_entry` where it names
///   the FnDef, else the use's first entry naming it. Two identical blocks on one device stay apart.
/// - Otherwise (the device's own functions, or a number no use carries) it follows the uses without a number: the
///   entry at `template_entry` in the first of them whose template has, at that index, an entry naming the FnDef;
///   without the index, or when it names no such entry, the first entry naming the FnDef in part-use order. This is
///   the rule of a file written before added parts.
///
/// `None` when no entry names it (the function is not template-origin).
pub fn template_entry_of_function<'a, K, I, F>(
    uses: I,
    added: Option<u16>,
    template_entry: Option<u16>,
    names_def: F,
) -> Option<(K, &'a Part, usize)>
where
    K: Copy,
    I: IntoIterator<Item = (K, Option<u16>, &'a Part)> + Clone,
    F: Fn(&TemplateFn) -> bool,
{
    let numbered = added.filter(|n| uses.clone().into_iter().any(|(_, a, _)| a == Some(*n)));
    let group: Vec<(K, &'a Part)> = uses
        .into_iter()
        .filter(|(_, a, _)| *a == numbered)
        .map(|(k, _, p)| (k, p))
        .collect();
    template_entry_of(group, template_entry, names_def)
}

/// The entry at `template_entry` in the first of `parts` whose template has, at that index, one naming the FnDef;
/// else the first entry naming it, in order.
fn template_entry_of<'a, K, I, F>(
    parts: I,
    template_entry: Option<u16>,
    names_def: F,
) -> Option<(K, &'a Part, usize)>
where
    K: Copy,
    I: IntoIterator<Item = (K, &'a Part)> + Clone,
    F: Fn(&TemplateFn) -> bool,
{
    let by_entry = template_entry.and_then(|i| {
        let i = usize::from(i);
        parts.clone().into_iter().find_map(|(k, part)| {
            part.function_template
                .get(i)
                .filter(|t| names_def(t))
                .map(|_| (k, part, i))
        })
    });
    by_entry.or_else(|| {
        parts.into_iter().find_map(|(k, part)| {
            part.function_template
                .iter()
                .position(&names_def)
                .map(|n| (k, part, n))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{PiecePins, TemplateCp, pair, template_entry_of_function};
    use crate::library::{FnDef, Part, TemplateFn};
    use crate::value::LibRef;

    fn entry(cps: &[u16]) -> TemplateFn {
        TemplateFn {
            fndef: serde_json::from_value::<LibRef>(serde_json::json!({
                "library": "00000000-0000-4000-8000-000000000001",
                "item": "00000000-0000-4000-8000-000000000002",
                "version_req": "^0.1"
            }))
            .expect("a LibRef"),
            main: false,
            cps: cps.to_vec(),
            symbol: None,
            extra: Default::default(),
        }
    }

    /// Two added parts whose templates name the same FnDef at the same index give each function its own use's entry
    /// (its pins); a number no use carries falls back to the device's own parts, as a file before added parts reads.
    #[test]
    fn a_numbered_function_follows_its_own_use_and_a_stray_number_the_own_parts() {
        let part = |cps: &[u16]| {
            let mut p: Part = serde_json::from_value(serde_json::json!({
                "part_number": "P",
                "manufacturer": {
                    "library": "00000000-0000-4000-8000-000000000001",
                    "item": "00000000-0000-4000-8000-000000000003",
                    "version_req": "^0.1"
                },
                "kind": "device"
            }))
            .expect("a part");
            p.function_template = vec![entry(cps)];
            p
        };
        let (own, first, second) = (part(&[0, 1]), part(&[2, 3]), part(&[4, 5]));
        let uses = [
            ("own", None, &own),
            ("a", Some(1), &first),
            ("b", Some(2), &second),
        ];
        let of = |added| {
            template_entry_of_function(uses.iter().map(|(k, a, p)| (*k, *a, *p)), added, Some(0), |_| {
                true
            })
            .map(|(k, _, n)| (k, n))
        };
        assert_eq!(of(Some(1)), Some(("a", 0)));
        assert_eq!(of(Some(2)), Some(("b", 0)));
        assert_eq!(of(Some(7)), Some(("own", 0)));
        assert_eq!(of(None), Some(("own", 0)));
    }

    fn cp(pattern: u16, idx: u16, def: Option<u16>) -> TemplateCp {
        TemplateCp { pattern, idx, def }
    }

    #[test]
    fn as_many_pattern_cps_as_fndef_cps_pair_by_position() {
        // a contactor's aux contact 13/14 at pattern 8 and 9 of a two-CP FnDef
        let got = pair(Some(&[8, 9]), &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], &[1, 0]);
        assert_eq!(got, vec![cp(8, 0, Some(0)), cp(9, 1, Some(1))]);
    }

    #[test]
    fn another_count_keeps_the_pattern_indices() {
        let got = pair(Some(&[3, 1]), &[0, 1, 2, 3], &[0, 1, 2]);
        assert_eq!(got, vec![cp(1, 1, Some(1)), cp(3, 3, None)]);
    }

    /// Doc 14 §5.2.3 rule 1: a piece that names no pin has its function's points and no pin of the part; its named
    /// neighbour has its own.
    #[test]
    fn an_unnamed_piece_has_its_functions_points_and_no_pin_of_the_part() {
        let coil: FnDef = serde_json::from_value(serde_json::json!({
            "category": ["Coil", "Contactor", "Generic"], "contact_kind": "coil",
            "cps": [{"idx": 0, "designation": "A1"}, {"idx": 1, "designation": "A2"}]
        }))
        .expect("a FnDef");
        assert_eq!(entry(&[]).pins(Some(&coil)), PiecePins::Points);
        assert_eq!(entry(&[]).function_cps(&[0, 1], Some(&coil)), vec![]);
        assert_eq!(entry(&[0, 1]).pins(Some(&coil)), PiecePins::Named(&[0, 1]));
    }

    #[test]
    fn an_index_outside_the_pattern_falls_back() {
        let got = pair(Some(&[0, 7]), &[0, 1], &[0, 1]);
        assert_eq!(got, vec![cp(0, 0, Some(0))]);
    }

    /// A mark FnDef takes none of its part's pins, whatever its entry names; a black box's FnDef, also without CPs,
    /// still takes the whole pattern.
    #[test]
    fn a_mark_takes_no_pins_and_a_black_box_the_whole_pattern() {
        let def = |category: [&str; 3], kind: &str| -> FnDef {
            serde_json::from_value(serde_json::json!({ "category": category, "contact_kind": kind }))
                .expect("a FnDef")
        };
        let mark = def(["SensingPosition", "CylinderSensor", "Mark"], "pole");
        let black_box = def(["Assembly", "BlackBox", "Generic"], "black_box");
        assert!(mark.is_mark() && !black_box.is_mark());
        assert_eq!(entry(&[]).function_cps(&[0, 1, 2], Some(&mark)), vec![]);
        assert_eq!(entry(&[0, 2]).function_cps(&[0, 1, 2], Some(&mark)), vec![]);
        let whole = vec![cp(0, 0, None), cp(1, 1, None), cp(2, 2, None)];
        assert_eq!(entry(&[]).function_cps(&[0, 1, 2], Some(&black_box)), whole);
        assert_eq!(entry(&[]).function_cps(&[0, 1, 2], None), whole);
    }
}
