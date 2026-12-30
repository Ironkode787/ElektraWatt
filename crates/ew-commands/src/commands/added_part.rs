// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Added parts of a device (doc 07 §5.11): the one primitive that `part.assign` mode `append` (Add part…),
//! `rep.join_device` of a device that joins whole and `device.place` `from_part` with a `device` share, so that every
//! entry reaches the same device and functions.
//!
//! A device has parts of its own and added parts. An added part is a part use with a number (`PartUse.added`, the
//! lowest free one); its functions are auxiliary functions that carry that number (`Function.added`) and follow that
//! part use alone (`ew_schema::template_entry_of_function`). Adding never changes the device's main function, its own
//! part or its tag.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_mltext::Ident;
use ew_schema::{
    ContactKind, CpOverride, Device, Extra, FnDef, FnRole, Function, FunctionKind, KeyedList, LibCopy, Part,
    PartRef, PartUse,
};
use ew_units::Dec3;

use crate::error::CmdError;
use crate::tx::TxBuilder;

/// Adds `part` to `device` as an added part with the lowest free number; returns the number.
pub(crate) fn add_use(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    part: PartRef,
    qty: Dec3,
) -> Result<u16, CmdError> {
    let dev = tx.require::<Device>(device)?;
    let n = free_number(&dev);
    tx.update::<Device>(device, |d| {
        d.parts.push(PartUse {
            part,
            qty,
            added: Some(n),
            extra: Extra::new(),
        });
    })?;
    Ok(n)
}

/// Whether `device` has a main function: a part is added only to a device that has one (EW-INV-002 holds a device's
/// functions to exactly one main).
pub(crate) fn has_main(tx: &TxBuilder<'_>, device: Id<Device>) -> bool {
    tx.functions_of_device(device)
        .into_iter()
        .any(|f| tx.get::<Function>(f).is_some_and(|f| f.role == FnRole::Main))
}

/// The lowest number `n ≥ 1` no part use of `device` carries.
pub(crate) fn free_number(device: &Device) -> u16 {
    let taken: BTreeSet<u16> = device.parts.iter().filter_map(|u| u.added).collect();
    (1..=u16::MAX).find(|n| !taken.contains(n)).unwrap_or(u16::MAX)
}

/// Makes every template entry of `part` an unplaced auxiliary function of `device` carrying the added-part number `n`
/// and its entry's index, its ID `v5(device, "added", n, index)` (a black box where the entry's FnDef is one, as a
/// part-first placement makes them); the functions in entry order. A part without a function template makes none (a handle). Refused, naming the part: an
/// entry whose FnDef the project does not hold.
pub(crate) fn make_functions(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    part: Id<Part>,
    n: u16,
) -> Result<Vec<Id<Function>>, CmdError> {
    let copy = tx.require::<LibCopy<Part>>(part)?;
    let mut defs: Vec<(Id<FnDef>, FunctionKind)> = Vec::new();
    for (i, entry) in copy.item.function_template.iter().enumerate() {
        let def: Id<FnDef> =
            ew_ids::v5::lib_copy_id(entry.fndef.library.as_uuid(), entry.fndef.item.as_uuid());
        let Some(fndef) = tx.get::<LibCopy<FnDef>>(def) else {
            return tx.reject(text!(
                "refusal-part-entry-fndef-missing",
                i.to_string(),
                copy.item.part_number.as_str()
            ));
        };
        let kind = if fndef.item.contact_kind == ContactKind::BlackBox {
            FunctionKind::BlackBox
        } else {
            FunctionKind::Normal
        };
        defs.push((def, kind));
    }
    let mut made = Vec::new();
    for (i, (def, kind)) in defs.into_iter().enumerate() {
        let id: Id<Function> = ew_ids::v5::added_function_id(device, n, u32::try_from(i).unwrap_or(u32::MAX));
        tx.insert(Function {
            id,
            v: 1,
            device: Some(device),
            def,
            role: FnRole::Aux,
            kind,
            cp_overrides: KeyedList::default(),
            source_ref: None,
            template_entry: u16::try_from(i).ok(),
            bus_port: None,
            added: Some(n),
            extra: Extra::new(),
        })?;
        made.push(id);
    }
    Ok(made)
}

/// What keeps a function of an added part on its device (doc 07 §5.11): it is drawn, or something is on a pin of it.
/// The one reading of every way an added part is taken off: Remove part, a typed Parts row and `replace_all` refuse
/// with it (the normaliser `part_functions`), `part.assign`'s `take_off` refuses with it, and the part dialog greys
/// its Take off box with it ([`holding`]).
#[derive(Clone, PartialEq, Debug)]
pub struct Hold {
    /// The function held.
    pub function: Id<Function>,
    /// Its pins as its symbol prints them, joined (`23-24`).
    pub pins: String,
    /// Whether that is one pin.
    pub one: bool,
    /// What holds it.
    pub by: HeldBy,
}

/// What holds a function of an added part ([`Hold`]).
#[derive(Clone, PartialEq, Debug)]
pub enum HeldBy {
    /// A symbol draws it, at its page's folio and cell (`104-C3`; the folio alone where no cell is known).
    Drawn(String),
    /// Something is on a pin of it: the first, in words (a wire, a potential, a bond, a channel).
    Wired(Text),
}

/// What keeps function `f` on its device ([`Hold`]): its first representation, else the first thing on a pin; `None`
/// where it may go.
pub(crate) fn function_hold(tx: &TxBuilder<'_>, f: Id<Function>) -> Option<Hold> {
    let q = ew_derive::Q::new(tx.base_model());
    let cps: Vec<(u16, String)> = (q.get::<ew_derive::FunctionCps>(f).iter())
        .map(|c| (c.idx, c.designation.to_string()))
        .collect();
    let pins = cps.iter().map(|(_, d)| d.as_str()).collect::<Vec<_>>().join("-");
    let one = cps.len() == 1;
    if let Some(rep) = tx.reps_of_function(f).first().copied() {
        let cell = q.get::<ew_derive::RepAnchorCell>(rep).as_ref().clone();
        let folio = (tx.get::<ew_schema::Representation>(rep)).and_then(|r| crate::words::folio(tx, r.page));
        let place = match (folio, cell) {
            (Some(folio), Some(cell)) => format!("{folio}-{cell}"),
            (Some(folio), None) => folio,
            (None, _) => String::new(),
        };
        return Some(Hold {
            function: f,
            pins,
            one,
            by: HeldBy::Drawn(place),
        });
    }
    let what = (cps.iter()).find_map(|(idx, _)| {
        crate::commands::library_update::attached(tx, f, *idx)
            .into_iter()
            .next()
    })?;
    Some(Hold {
        function: f,
        pins,
        one,
        by: HeldBy::Wired(what),
    })
}

/// What keeps the added part `n` on `device` ([`Hold`]): the first of its functions, in ID order, that is drawn or has
/// something on a pin; `None` where it may be taken off.
pub(crate) fn hold(tx: &TxBuilder<'_>, device: Id<Device>, n: u16) -> Option<Hold> {
    let mut functions = tx.functions_of_device(device);
    functions.sort();
    (functions.into_iter())
        .filter(|f| tx.get::<Function>(*f).is_some_and(|x| x.added == Some(n)))
        .find_map(|f| function_hold(tx, f))
}

/// [`hold`] on `model` as it stands: what the part dialog greys a Take off box with before anything runs.
pub fn holding(model: &ew_model::Model, device: Id<Device>, n: u16) -> Option<Hold> {
    // mint: a transaction that only reads (what holds an added part); it makes no new ID.
    let mut ids = ew_ids::SystemSource;
    hold(&TxBuilder::new(model, &mut ids), device, n)
}

/// Moves the existing `functions` onto `device` as its auxiliary functions of the added part `added` (`None`: a
/// function without a part, which then follows nothing but its FnDef). Records, overrides and what is attached stay.
pub(crate) fn adopt(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    functions: &[Id<Function>],
    added: Option<u16>,
) -> Result<(), CmdError> {
    for f in functions {
        tx.update::<Function>(*f, |func| {
            func.device = Some(device);
            func.role = FnRole::Aux;
            func.added = added;
        })?;
    }
    Ok(())
}

/// The ASCII-folded form a pin name is compared in.
fn fold(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// Whether `s` is a contact number of two digits (`13`).
fn two_digits(s: &str) -> bool {
    s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit())
}

/// Gives pin `idx` the name `name` among `overrides` as the program's ([`CpOverride::by_program`]); a name the person
/// typed stays.
pub(crate) fn program_name(overrides: &mut Vec<CpOverride>, idx: u16, name: Ident) {
    match overrides.iter_mut().find(|o| o.idx == idx) {
        Some(o) if o.designation.is_some() && !o.by_program => {}
        Some(o) => {
            o.designation = Some(name);
            o.by_program = true;
        }
        None => overrides.push(CpOverride {
            idx,
            designation: Some(name),
            alias: None,
            description: None,
            unused: false,
            closure: None,
            by_program: true,
            extra: Extra::new(),
        }),
    }
}

/// Override `o` without a name the program gave (doc 07 §3.3.1); `None` where nothing is left of it.
pub(crate) fn unmarked(mut o: CpOverride) -> Option<CpOverride> {
    if o.by_program {
        o.designation = None;
        o.by_program = false;
    }
    let says = o.designation.is_some()
        || o.alias.is_some()
        || o.description.is_some()
        || o.unused
        || o.closure.is_some()
        || !o.extra.is_empty();
    says.then_some(o)
}

/// Whether the program gave a pin of function `f` its name ([`CpOverride::by_program`]).
pub(crate) fn numbered(f: &Function) -> bool {
    f.cp_overrides.iter().any(|o| o.by_program)
}

/// The names the program gave the pins of function `f` taken away; whether there was one.
pub(crate) fn drop_marked_names(tx: &mut TxBuilder<'_>, f: Id<Function>) -> Result<bool, CmdError> {
    let func = tx.require::<Function>(f)?;
    if !numbered(&func) {
        return Ok(false);
    }
    let kept = func.cp_overrides.iter().cloned().filter_map(unmarked).collect();
    let kept =
        KeyedList::from_vec(kept).map_err(|e| CmdError::internal(format!("the pin names of {f}: {e}")))?;
    tx.update::<Function>(f, |func| func.cp_overrides = kept)?;
    Ok(true)
}

/// The pin names the functions of `device` beside `group` print.
pub(crate) fn printed_beside(q: &ew_derive::Q, device: Id<Device>, group: &[Id<Function>]) -> Vec<String> {
    (q.idx().functions_of_device(device))
        .filter(|f| !group.contains(f))
        .flat_map(|f| printed(q, f))
        .collect()
}

/// The pin names function `f` prints.
pub(crate) fn printed(q: &ew_derive::Q, f: Id<Function>) -> Vec<String> {
    let cps = q.get::<ew_derive::FunctionCps>(f);
    cps.iter().map(|c| c.designation.clone()).collect()
}

/// What `name_again` names a group past: the names settled on the device, and what the page printed at each pin before
/// the step.
pub(crate) type Past<'a> = (&'a [String], &'a BTreeMap<(Id<Function>, u16), String>);

/// The default pin names of an arriving group on `device` (doc 03 §7 "pin names", rule of the default on attaching):
/// `group` is the functions of one arriving part use, or the one function without a part, already on `device`. Where
/// one of its names is printed on another function of `device` already (ASCII case-insensitive), every pin of
/// the group without a name the person gave is renamed in the same step, stored as a rename (`cp_overrides`) that the
/// program gave ([`CpOverride::by_program`]), so that a printed name does not change when another part is added later. A
/// name the program gave before is none: it goes first, and the pin may be named again:
///
/// - names that are all contact numbers of two digits move to the lowest free tens (13-14 becomes 23-24; a group of
///   several tens takes as many free tens, in order);
/// - otherwise the lowest free `n ≥ 1` goes in front (1, 2 become 1.1, 1.2; a second block 2.1, 2.2).
///
/// With `past` `None` the names taken are those of every other function, and a pin printed before what its part calls
/// it. The notice that says what a pin printed and prints now ("pins 1 and 2 are named 1.1 and 1.2 on -Q1 because 1 and
/// 2 are already in use there"); `None` where each prints what it did.
pub(crate) fn name_pins(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    group: &[Id<Function>],
    past: Option<Past<'_>>,
) -> Result<Option<Text>, CmdError> {
    for f in group {
        drop_marked_names(tx, *f)?;
    }
    let (others, pins) = {
        let q = ew_derive::Q::new(tx.planning_model()?);
        let others = match past {
            Some((settled, _)) => settled.to_vec(),
            None => printed_beside(&q, device, group),
        };
        // The group's pins without a name the person gave, each with its printed name.
        let mut pins: Vec<(Id<Function>, u16, String)> = Vec::new();
        for f in group {
            let renamed: BTreeSet<u16> = tx
                .get::<Function>(*f)
                .map(|func| {
                    func.cp_overrides
                        .iter()
                        .filter(|o| o.designation.is_some())
                        .map(|o| o.idx)
                        .collect()
                })
                .unwrap_or_default();
            pins.extend(
                q.get::<ew_derive::FunctionCps>(*f)
                    .iter()
                    .filter(|c| !renamed.contains(&c.idx))
                    .map(|c| (*f, c.idx, c.designation.to_string())),
            );
        }
        (others, pins)
    };
    let taken: BTreeSet<String> = others.iter().map(|o| fold(o)).collect();
    let colliding: Vec<String> = pins
        .iter()
        .filter(|(_, _, name)| taken.contains(&fold(name)))
        .map(|(_, _, name)| name.clone())
        .collect();
    let names: Vec<&str> = pins.iter().map(|(_, _, n)| n.as_str()).collect();
    let new = if colliding.is_empty() {
        pins.iter().map(|(_, _, n)| n.clone()).collect()
    } else {
        by_tens(&names, &others).unwrap_or_else(|| by_prefix(&names, &taken))
    };
    let (mut old, mut named) = (Vec::new(), Vec::new());
    for ((f, idx, part), name) in pins.iter().zip(&new) {
        if part != name {
            let Ok(designation) = Ident::from_input(name) else {
                continue;
            };
            let func = tx.require::<Function>(*f)?;
            let mut overrides: Vec<CpOverride> = func.cp_overrides.iter().cloned().collect();
            program_name(&mut overrides, *idx, designation);
            let overrides = KeyedList::from_vec(overrides)
                .map_err(|e| CmdError::internal(format!("the pin names of {f}: {e}")))?;
            tx.update::<Function>(*f, |func| func.cp_overrides = overrides)?;
        }
        let was = past
            .and_then(|(_, printed)| printed.get(&(*f, *idx)))
            .unwrap_or(part);
        if was != name {
            old.push(was.clone());
            named.push(name.clone());
        }
    }
    if old.is_empty() {
        return Ok(None);
    }
    let words = |list: &[String]| -> TextArg {
        crate::words::and_list(list.iter().map(|s| TextArg::Plain(s.clone())).collect())
    };
    // Why: what a pin printed is in use there now, else what its part calls it is.
    let mut why: Vec<String> = (old.iter().filter(|o| taken.contains(&fold(o))))
        .cloned()
        .collect();
    if why.is_empty() {
        why = colliding;
    }
    why.sort();
    why.dedup();
    // "1 is already in use there", "1 and 2 are already in use there": the clause agrees with the names it lists.
    let taken = if why.len() == 1 {
        text!("notice-pins-taken-one", words(&why))
    } else {
        text!("notice-pins-taken-many", words(&why))
    };
    let (old_words, new_words, on) = (words(&old), words(&named), crate::words::device(tx, device));
    Ok(Some(if old.len() == 1 {
        text!("notice-pins-named-one", old_words, new_words, on, taken)
    } else {
        text!("notice-pins-named-many", old_words, new_words, on, taken)
    }))
}

/// The names of `names` (all contact numbers of two digits) moved to the lowest free tens on a device that prints
/// `others`: each distinct tens of the group, in order, to the next tens no two-digit name of `others` uses. `None`
/// where a name is no such number or the free tens do not suffice.
fn by_tens(names: &[&str], others: &[String]) -> Option<Vec<String>> {
    if !names.iter().all(|n| two_digits(n)) {
        return None;
    }
    let used: BTreeSet<u8> = others
        .iter()
        .filter(|o| two_digits(o))
        .map(|o| o.as_bytes()[0])
        .collect();
    let mut tens: Vec<u8> = names.iter().map(|n| n.as_bytes()[0]).collect();
    tens.sort_unstable();
    tens.dedup();
    let free: Vec<u8> = (b'1'..=b'9').filter(|t| !used.contains(t)).collect();
    if free.len() < tens.len() {
        return None;
    }
    Some(
        names
            .iter()
            .map(|n| {
                let at = tens.iter().position(|t| *t == n.as_bytes()[0]).unwrap_or(0);
                format!("{}{}", char::from(free[at]), &n[1..])
            })
            .collect(),
    )
}

/// The names of `names` with the lowest free `n ≥ 1` and a dot in front, on a device whose printed names (folded) are
/// `taken`: free where no taken name starts with `n.` and none of the new names is taken.
fn by_prefix(names: &[&str], taken: &BTreeSet<String>) -> Vec<String> {
    let with = |n: u32| -> Vec<String> { names.iter().map(|s| format!("{n}.{s}")).collect() };
    (1..=u32::from(u16::MAX))
        .find(|n| {
            let prefix = format!("{n}.");
            !taken.iter().any(|t| t.starts_with(&prefix))
                && with(*n).iter().all(|s| !taken.contains(&fold(s)))
        })
        .map_or_else(|| names.iter().map(|s| (*s).to_owned()).collect(), with)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{by_prefix, by_tens};

    fn owned(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    /// Contact numbers move to the lowest free tens, a group of two tens to two free tens in order; a name of another
    /// form takes no tens.
    #[test]
    fn contact_numbers_move_to_the_lowest_free_tens() {
        assert_eq!(
            by_tens(&["13", "14"], &owned(&["13", "14", "A1"])),
            Some(owned(&["23", "24"]))
        );
        assert_eq!(
            by_tens(&["53", "54", "61", "62"], &owned(&["13", "14", "21", "22"])),
            Some(owned(&["33", "34", "41", "42"]))
        );
        assert_eq!(by_tens(&["1", "2"], &owned(&["1", "2"])), None);
    }

    /// Other names take the lowest free number with a dot in front; a second block the next one.
    #[test]
    fn other_names_take_the_lowest_free_number_in_front() {
        let taken: BTreeSet<String> = ["1", "2", "3", "4"].iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(by_prefix(&["1", "2"], &taken), owned(&["1.1", "1.2"]));
        let taken: BTreeSet<String> = ["1", "2", "1.1", "1.2"].iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(by_prefix(&["1", "2"], &taken), owned(&["2.1", "2.2"]));
    }
}
