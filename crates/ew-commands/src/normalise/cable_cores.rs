// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `cable_cores` (doc 08 §7.2): a cable's cores follow its own part, whichever command gave it another one
//! (`part.assign`, `fields.set` of `parts`, `bus.cable.set`) or changed the cores of the one it has (Save or Update of
//! the part).
//!
//! - **Trigger.** A cable of the transaction that was there before and whose own part ([`Device::own_part`]) is another
//!   part than in the base snapshot, or one whose cores changed. The same item under another library (Keep in my
//!   parts) is the same part, and a change elsewhere in a part touches no core, so a size or colour set by hand stays.
//!   A new cable (created, pasted, imported) keeps the cores it was made with.
//! - **Cores.** A part whose cores have no place for one of the cable's wires is refused, naming the cable
//!   ([`wires_room`], the count the part dialog greys a part by), and asked of the cores the wires are on now.
//!   Else, where the part's own cores changed, a core whose name left while a new name joined at the same place
//!   keeps its wires under the new name, and the cable takes the part's cores ([`cores_from_part`]).
//!   `part.assign` of the part the cable has already takes them too ([`take`]): the way to mend a cable whose cores are
//!   not its part's.
//! - **Said.** One line per cable, against its cores before the step, whether the command wrote them or this does:
//!   the cores under another name first, then by their names now those that take another size or colour, those that
//!   get one or lose one, the new ones and those that go.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_schema::{CableCore, Conductor, Device, Kind, LibCopy, Part};

use crate::commands::assign::named_list;
use crate::commands::terminal::{cores_from_part, wires_room};
use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser `cable_cores`.
#[derive(Clone, Copy, Debug, Default)]
pub struct CableCores;

impl Normaliser for CableCores {
    fn id(&self) -> &'static str {
        "cable_cores"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let parts: BTreeSet<Id<Part>> = (tx.changed_of(Kind::Part).iter()).map(|k| k.1.cast()).collect();
        let mut cables: BTreeSet<Id<Device>> =
            (tx.changed_of(Kind::Device).iter()).map(|k| k.1.cast()).collect();
        if !parts.is_empty() {
            let users = tx
                .iter::<Device>()
                .into_iter()
                .filter(|d| d.own_part().is_some_and(|u| parts.contains(&u.part.copy)));
            cables.extend(users.map(|d| d.id));
        }
        let mut changed = false;
        for cable in cables {
            changed |= follow(tx, cable)?;
        }
        Ok(changed)
    }
}

/// The conductors of `cable` as `tx` sees them, by ID.
fn conductors(tx: &TxBuilder<'_>, cable: Id<Device>) -> BTreeMap<Id<Conductor>, Conductor> {
    (tx.conductors_of_cable(cable).into_iter())
        .filter_map(|c| Some((c, (*tx.get::<Conductor>(c)?).clone())))
        .collect()
}

/// `cable`'s cores made its own part's where that part, or its cores, changed; whether a conductor changed.
fn follow(tx: &mut TxBuilder<'_>, cable: Id<Device>) -> Result<bool, CmdError> {
    let Some(device) = tx.get::<Device>(cable).filter(|d| d.aspects.cable.is_some()) else {
        return Ok(false);
    };
    let Some(before) = (tx.base_row(&(Kind::Device, cable.cast()))).and_then(|r| r.get::<Device>().cloned())
    else {
        return Ok(false);
    };
    let Some(own) = device.own_part().map(|u| u.part.clone()) else {
        return Ok(false);
    };
    let Some(part) = tx.get::<LibCopy<Part>>(own.copy) else {
        return Ok(false);
    };
    let was = before.own_part().map(|u| u.part.copy);
    let old = was
        .and_then(|p| tx.base_row(&(Kind::Part, p.cast())))
        .and_then(|r| r.get::<LibCopy<Part>>().cloned());
    let cores = &part.item.sections.cable_cores;
    let same = old.as_ref().filter(|o| o.item_id == part.item_id);
    let untouched = match &old {
        Some(_) => same.is_some_and(|o| o.item.sections.cable_cores == *cores),
        None => was == Some(own.copy),
    };
    if untouched {
        return Ok(false);
    }
    let held = conductors(tx, cable);
    if let Some(old) = same
        && ew_derive::counts_cores(&part.item)
    {
        // Before a core is renamed by its place: a green-yellow core or a shield the part no longer has would else
        // pass for the core that now stands there.
        wires_room(tx, cable, &own, &part)?;
        rename(tx, &held, &old.item.sections.cable_cores, cores)?;
    }
    take(tx, cable, &own)?;
    Ok(conductors(tx, cable) != held)
}

/// `cable`'s cores made the part `own`'s, and the line that says what changed against the step's start.
pub(crate) fn take(
    tx: &mut TxBuilder<'_>,
    cable: Id<Device>,
    own: &ew_schema::PartRef,
) -> Result<(), CmdError> {
    cores_from_part(tx, cable, own)?;
    // Against the cores before the step: a Cable form writes the part's cores itself.
    let base: BTreeMap<Id<Conductor>, Conductor> = (ew_derive::Q::new(tx.base_model()).conductors())
        .iter()
        .filter(|(_, c)| c.cable == cable)
        .map(|(_, c)| (c.id, Conductor::clone(c)))
        .collect();
    tx.notice_named(move |tx| said(tx, cable, &base));
    Ok(())
}

/// A core of `held` whose name the part's cores `now` no longer have, where a name new to them stands at its place in
/// `old`, takes that name, with its wires. A green-yellow core takes no other colour's name and a shield no core's:
/// their wires take the core the part has for them ([`cores_from_part`]).
fn rename(
    tx: &mut TxBuilder<'_>,
    held: &BTreeMap<Id<Conductor>, Conductor>,
    old: &[CableCore],
    now: &[CableCore],
) -> Result<(), CmdError> {
    let has = |cores: &[CableCore], name: &str| cores.iter().any(|c| c.core.as_str() == name);
    let green_yellow = |c: &CableCore| ew_derive::is_green_yellow(c.colour.as_ref());
    for (a, b) in old.iter().zip(now) {
        if (green_yellow(a) && !green_yellow(b)) || a.shield != b.shield {
            continue;
        }
        if has(now, a.core.as_str()) || has(old, b.core.as_str()) || held.values().any(|c| c.core == b.core) {
            continue;
        }
        if let Some(c) = held.values().find(|c| c.core == a.core) {
            tx.update::<Conductor>(c.id, |r| r.core = b.core.clone())?;
        }
    }
    Ok(())
}

/// The one line of what `cable`'s cores are now against `base`, its conductors before; `None` where nothing a list
/// prints changed.
fn said(tx: &TxBuilder<'_>, cable: Id<Device>, base: &BTreeMap<Id<Conductor>, Conductor>) -> Option<Text> {
    let now = conductors(tx, cable);
    // What a list prints of a core: its size and its colour.
    let looks = |c: &Conductor| {
        [
            c.csa.as_ref().and_then(ew_derive::text::csa_with_unit),
            c.colour.as_ref().map(ew_derive::text::colour_text),
        ]
    };
    let mut resized: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut gets: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut loses: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut renamed: Vec<(String, String)> = Vec::new();
    let mut new: Vec<String> = Vec::new();
    for (id, c) in &now {
        let Some(old) = base.get(id) else {
            new.push(c.core.to_string());
            continue;
        };
        if old.core != c.core {
            renamed.push((c.core.to_string(), old.core.to_string()));
        }
        let [mut was, mut is, mut got, mut lost] = [const { Vec::new() }; 4];
        for of in looks(old).into_iter().zip(looks(c)) {
            match of {
                (Some(a), Some(b)) if a != b => {
                    was.push(a);
                    is.push(b);
                }
                (None, Some(b)) => got.push(b),
                (Some(a), None) => lost.push(a),
                _ => {}
            }
        }
        if !was.is_empty() {
            (resized.entry((was.join(" "), is.join(" "))).or_default()).push(c.core.to_string());
        }
        for (into, what) in [(&mut gets, got), (&mut loses, lost)] {
            if !what.is_empty() {
                into.entry(what.join(" ")).or_default().push(c.core.to_string());
            }
        }
    }
    let gone: Vec<String> = (base.iter())
        .filter(|(id, _)| !now.contains_key(id))
        .map(|(_, c)| c.core.to_string())
        .collect();
    let mut clauses: Vec<TextArg> = Vec::new();
    if !renamed.is_empty() {
        // By the new names, so that the old ones stand in the same order.
        renamed.sort_by(|a, b| ew_mltext::natural_cmp(&a.0, &b.0));
        let one = renamed.len() == 1;
        let (now, old): (Vec<String>, Vec<String>) = renamed.into_iter().unzip();
        let (old, now) = (
            crate::words::and_list(plain(old)),
            crate::words::and_list(plain(now)),
        );
        clauses.push(if one {
            text!("notice-part-cores-renamed-one", old, now).into()
        } else {
            text!("notice-part-cores-renamed", old, now).into()
        });
    }
    for ((was, is), cores) in resized {
        let one = cores.len() == 1;
        let cores = named_list(cores);
        let (was, is) = (TextArg::Measured(was), TextArg::Measured(is));
        clauses.push(if one {
            text!("notice-part-cores-changed-one", cores, was, is).into()
        } else {
            text!("notice-part-cores-changed", cores, was, is).into()
        });
    }
    for (what, cores) in gets {
        let one = cores.len() == 1;
        let cores = named_list(cores);
        let what = TextArg::Measured(what);
        clauses.push(if one {
            text!("notice-part-cores-changed-gets-one", cores, what).into()
        } else {
            text!("notice-part-cores-changed-gets", cores, what).into()
        });
    }
    for (what, cores) in loses {
        let one = cores.len() == 1;
        let cores = named_list(cores);
        let what = TextArg::Measured(what);
        clauses.push(if one {
            text!("notice-part-cores-changed-loses-one", cores, what).into()
        } else {
            text!("notice-part-cores-changed-loses", cores, what).into()
        });
    }
    if !new.is_empty() {
        let one = new.len() == 1;
        let cores = named_list(new);
        clauses.push(if one {
            text!("notice-part-cores-new-one", cores).into()
        } else {
            text!("notice-part-cores-new", cores).into()
        });
    }
    if !gone.is_empty() {
        let one = gone.len() == 1;
        let cores = named_list(gone);
        clauses.push(if one {
            text!("notice-part-cores-gone-one", cores).into()
        } else {
            text!("notice-part-cores-gone", cores).into()
        });
    }
    if clauses.is_empty() {
        return None;
    }
    let what = crate::words::and_list(clauses);
    Some(text!("notice-part-cores", crate::words::device(tx, cable), what))
}

fn plain(names: Vec<String>) -> Vec<TextArg> {
    names.into_iter().map(TextArg::Plain).collect()
}
