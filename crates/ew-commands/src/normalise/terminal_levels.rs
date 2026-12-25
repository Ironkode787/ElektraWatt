// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `terminal_levels` (doc 08 §6.3): a terminal's levels follow its part's, numbered by its strip, whichever
//! way the part came to have another number of levels: another part chosen (`part.assign`, `fields.set` of `parts` from
//! the strips table's Part cell or the Parts row), or the copy it uses changed (Save or Update of the part).
//!
//! - **Trigger.** A terminal of the transaction that was there before and whose parts' levels
//!   ([`ew_derive::part_levels`], the most among its part uses) differ from the base snapshot's; a part copy of the
//!   transaction whose levels differ, for each terminal that uses it and was there before. A new terminal's levels are
//!   the command's that makes it: `terminal.insert` numbers them by [`number_levels`], Place lays each level as a
//!   terminal of its own number and joins them (`rep.join_device`).
//! - **More levels.** The levels it lists stay; each further level up to its part's takes the next number by
//!   [`number_levels`], as `terminal.insert` numbers a block: the terminals after it keep their numbers and the wires
//!   stay on their clamps. A notice names the levels' numbers.
//! - **Fewer levels.** Each level above its part's goes, and the numbers it listed for them are free, as a removed
//!   terminal's are. A level that goes with something on one of its connection points (a wire, a potential, a bond, a
//!   channel) refuses the whole step, naming each. A notice names the numbers that go.
//!
//! The previews say it before it happens by these notices, read by their key ([`LEVEL_NOTICE`]): Replace's What
//! follows, the question before Save and Update, and the table's card, which a notice opens.
//!
//! Only a terminal whose part's number of levels the transaction changed is touched: a block it merely meets keeps its
//! levels as they are, also one whose levels share the terminal's number (an older project's, an EPLAN import's),
//! which every view reads and prints as it always did. Several terminals of one transaction are numbered in their
//! strips' order. Idempotent: a terminal whose list holds its part's levels is not changed again.

use std::collections::BTreeMap;

use ew_ids::Id;
use ew_l10n::{List, Text, TextArg};
use ew_schema::{Device, Function, Kind, LevelSpec, LibCopy, Part, PartUse};

use crate::commands::library_update::attached;
use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// The beginning of the keys of this normaliser's notices, by which the previews tell them from the command's others.
pub const LEVEL_NOTICE: &str = "notice-levels-";

/// Normaliser `terminal_levels`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TerminalLevels;

/// The next whole number above those `used` (a designation of digits only; another name counts for none): 1 for none.
pub fn next_number<'a>(used: impl IntoIterator<Item = &'a str>) -> u64 {
    (used.into_iter())
        .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|d| d.parse::<u64>().ok())
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

/// A block's levels numbered on (doc 08 §6.3): the one rule by which `terminal.insert` numbers a new block and a
/// terminal whose part has more levels takes them. The levels `listed` stay as they are; each level from 2 to `levels`
/// it does not list takes the next whole number above every number `used` (the strip's terminals' and their levels'
/// designations, the block's own among them) and those taken before it; level 1 is listed with them, without a number
/// of its own. `listed` as it is where nothing is missing.
pub fn number_levels<'a>(
    used: impl IntoIterator<Item = &'a str>,
    listed: &[LevelSpec],
    levels: u8,
) -> Vec<LevelSpec> {
    let missing: Vec<u8> = (2..=levels)
        .filter(|l| !listed.iter().any(|s| s.level == *l))
        .collect();
    let mut out = listed.to_vec();
    if missing.is_empty() {
        return out;
    }
    let level = |level: u8, designation: Option<u64>| LevelSpec {
        level,
        role: Default::default(),
        designation: designation.and_then(|d| d.to_string().parse().ok()),
        extra: Default::default(),
    };
    if !out.iter().any(|s| s.level == 1) {
        out.push(level(1, None));
    }
    let mut next = next_number(used);
    for l in missing {
        out.push(level(l, Some(next)));
        next = next.saturating_add(1);
    }
    out.sort_by_key(|s| s.level);
    out
}

impl Normaliser for TerminalLevels {
    fn id(&self) -> &'static str {
        "terminal_levels"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        // A terminal in its strip's order (strip, place, terminal), with its parts' levels before and now.
        type Place = (Id<Device>, u32, Id<Device>);
        let mut terminals: BTreeMap<Place, (u8, u8)> = BTreeMap::new();
        let mut follow = |tx: &TxBuilder<'_>, before: &Device, dev: &Device| {
            let Some(t) = &dev.aspects.terminal else {
                return;
            };
            let (was, now) = (levels_before(tx, &before.parts), levels_now(tx, &dev.parts));
            if was != now {
                terminals.insert((t.strip, t.seq, dev.id), (was, now));
            }
        };
        for key in tx.changed_of(Kind::Device) {
            let Some(dev) = tx.get::<Device>(key.1.cast()) else {
                continue;
            };
            if let Some(before) = tx.base_row(&key).and_then(|r| r.get::<Device>().cloned()) {
                follow(tx, &before, &dev);
            }
        }
        for key in tx.changed_of(Kind::Part) {
            let copy: Id<Part> = key.1.cast();
            let users: Vec<_> = (tx.iter::<Device>().into_iter())
                .filter(|d| d.parts.iter().any(|u| u.part.copy == copy))
                .collect();
            for dev in users {
                let before = tx.base_row(&(Kind::Device, dev.id.cast()));
                if let Some(before) = before.and_then(|r| r.get::<Device>().cloned()) {
                    follow(tx, &before, &dev);
                }
            }
        }
        // In the strips' order, so that several terminals one command changes are numbered as the strip reads.
        let mut changed = false;
        for ((_, _, terminal), (was, now)) in terminals {
            changed |= if now > was {
                more(tx, terminal, now)?
            } else {
                fewer(tx, terminal, now, was)?
            };
        }
        Ok(changed)
    }
}

/// The most levels among the parts of `parts` in the base snapshot ([`ew_derive::part_levels`]); 1 without a part.
fn levels_before(tx: &TxBuilder<'_>, parts: &[PartUse]) -> u8 {
    (parts.iter())
        .filter_map(|u| tx.base_row(&(Kind::Part, u.part.copy.cast())))
        .filter_map(|r| r.get::<LibCopy<Part>>().map(|c| ew_derive::part_levels(&c.item)))
        .max()
        .unwrap_or(1)
}

/// The most levels among the parts of `parts` now; 1 without a part.
fn levels_now(tx: &TxBuilder<'_>, parts: &[PartUse]) -> u8 {
    (parts.iter())
        .filter_map(|u| tx.get::<LibCopy<Part>>(u.part.copy))
        .map(|c| ew_derive::part_levels(&c.item))
        .max()
        .unwrap_or(1)
}

/// The designations its strip's terminals and their levels hold, as `terminal` sees them.
pub(crate) fn used_on_strip(tx: &TxBuilder<'_>, strip: Id<Device>) -> Vec<String> {
    (tx.terminals_of_strip(strip).into_iter())
        .filter_map(|t| tx.get::<Device>(t)?.aspects.terminal.clone())
        .flat_map(|a| {
            let levels: Vec<String> = (a.levels.iter())
                .filter_map(|l| l.designation.as_ref().map(|d| d.as_str().to_owned()))
                .collect();
            std::iter::once(a.designation.as_str().to_owned()).chain(levels)
        })
        .collect()
}

/// The numbers of `levels`' own designations, joined as the reader's language joins a list (`1, 9 and 10`).
fn numbers(own: &str, levels: &[&LevelSpec]) -> TextArg {
    let items = (levels.iter())
        .map(|l| {
            l.designation
                .as_ref()
                .map_or(own, |d| d.as_str())
                .to_owned()
                .into()
        })
        .collect();
    TextArg::List(List::new(
        items,
        text!("refusal-join-comma"),
        text!("refusal-join-and"),
    ))
}

/// `terminal`'s further levels up to `levels`, numbered on ([`number_levels`]); whether it changed.
fn more(tx: &mut TxBuilder<'_>, terminal: Id<Device>, levels: u8) -> Result<bool, CmdError> {
    let Some(aspect) = tx
        .get::<Device>(terminal)
        .and_then(|d| d.aspects.terminal.clone())
    else {
        return Ok(false);
    };
    let used = used_on_strip(tx, aspect.strip);
    let numbered = number_levels(used.iter().map(String::as_str), &aspect.levels, levels);
    if numbered == aspect.levels {
        return Ok(false);
    }
    let shown: Vec<&LevelSpec> = numbered.iter().collect();
    let notice = text!(
        "notice-levels-numbered",
        crate::words::device(tx, terminal),
        shown.len().to_string(),
        numbers(aspect.designation.as_str(), &shown)
    );
    tx.update::<Device>(terminal, |d| {
        if let Some(t) = d.aspects.terminal.as_mut() {
            t.levels = numbered;
        }
    })?;
    tx.notice(notice);
    Ok(true)
}

/// `terminal`'s levels above `levels` (its part's, which had `was`) gone, refused where one has something on it;
/// whether it changed.
fn fewer(tx: &mut TxBuilder<'_>, terminal: Id<Device>, levels: u8, was: u8) -> Result<bool, CmdError> {
    let Some(aspect) = tx
        .get::<Device>(terminal)
        .and_then(|d| d.aspects.terminal.clone())
    else {
        return Ok(false);
    };
    // What is on a connection point of a level that goes, read from the base snapshot, whose connection points carry
    // the levels the part had.
    let going = |l: Option<u8>| l.is_some_and(|l| l > levels && l <= was.max(levels));
    // Each such level by its tag as the pages print it (`-X1:9`), with what is on it.
    let mut wired: Vec<String> = Vec::new();
    let mut on: Vec<Text> = Vec::new();
    {
        let q = ew_derive::Q::new(tx.base_model());
        let mut functions: Vec<Id<Function>> = tx.functions_of_device(terminal);
        functions.sort();
        for f in functions {
            for cp in q
                .get::<ew_derive::FunctionCps>(f)
                .iter()
                .filter(|c| going(c.level))
            {
                let things = attached(tx, f, cp.idx);
                let tag = ew_derive::level_short_tag(&q, terminal, cp.level);
                if !things.is_empty() && !wired.contains(&tag) {
                    wired.push(tag);
                }
                on.extend(things);
            }
        }
    }
    if !on.is_empty() {
        let join = |items: Vec<TextArg>| {
            TextArg::List(List::new(
                items,
                text!("refusal-join-comma"),
                text!("refusal-join-and"),
            ))
        };
        let one = wired.len() == 1;
        let levels = join(wired.into_iter().map(TextArg::from).collect());
        let what = join(on.into_iter().map(TextArg::from).collect());
        return tx.reject(if one {
            text!("refusal-levels-wired-one", levels, what)
        } else {
            text!("refusal-levels-wired-many", levels, what)
        });
    }
    let (kept, gone): (Vec<LevelSpec>, Vec<LevelSpec>) =
        (aspect.levels.iter().cloned()).partition(|s| s.level <= levels);
    if gone.is_empty() {
        return Ok(false);
    }
    let gone: Vec<&LevelSpec> = gone.iter().collect();
    let notice = text!(
        "notice-levels-gone",
        crate::words::device(tx, terminal),
        numbers(aspect.designation.as_str(), &gone)
    );
    // A block of one level lists none.
    let kept = if kept.iter().any(|s| s.level > 1) {
        kept
    } else {
        Vec::new()
    };
    tx.update::<Device>(terminal, |d| {
        if let Some(t) = d.aspects.terminal.as_mut() {
            t.levels = kept;
        }
    })?;
    tx.notice(notice);
    Ok(true)
}
