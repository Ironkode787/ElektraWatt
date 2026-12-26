// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drawn boxes of a corrected part follow it (doc 10 §2.6): `part.edit_copy` and `library.update` give
//! each box a device of the part draws the pins and sockets the part has now.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_schema::{
    BoxCp, BoxSpec, Connection, Device, Dir4, Endpoint, Function, LibCopy, Page, Part, Representation,
    SymbolDef,
};
use ew_units::{Nm, Orient2, Pt2};

use crate::commands::connection::follow_moved_cps;
use crate::error::CmdError;
use crate::tx::TxBuilder;

/// The boxes of the devices that use part copy `part`, after the part changed in this transaction: each black box
/// (a symbol without CPs drawn with a `box`, not a valve terminal's positions) of a function of such a device keeps
/// its CPs, the index of each taken through `remap` (`library.update`'s pairing of the old and the new pattern by
/// designation), drops a CP the function no longer has unless a connection on its page ends there (that line keeps its
/// end; the update's card names it), and takes a CP the function gains that no other box of it draws (a PLC card's
/// box takes none: its row says how many of its pins are drawn, doc 10 §3.6):
/// after the last CP of the edge that holds the
/// CP of the highest index, one pitch on (the pitch of that edge's last two CPs, else one grid step), leaving as it
/// does, the box growing past the edge's far end where a new CP needs it, the CPs of the far edge and their wires with
/// it. A box that grew past its page's drawing area (into the title block, off the sheet) goes back along that row by
/// whole grid steps until it stands inside again, its CPs and their wires with it ([`back_inside`]); otherwise it keeps
/// its top-left. A box turned, or not an axis-aligned rectangle, or without a CP left, takes no new CP: it is drawn
/// again as its part's new layout says when the box is arranged anew (the update's `redraw`), or by deleting it and
/// drawing it again.
pub(crate) fn follow_part_boxes(
    tx: &mut TxBuilder<'_>,
    part: Id<Part>,
    remap: &BTreeMap<(Id<Function>, u16), u16>,
    dropped: &BTreeSet<(Id<Function>, u16)>,
) -> Result<(), CmdError> {
    let devices: Vec<std::sync::Arc<Device>> = tx
        .iter::<Device>()
        .into_iter()
        .filter(|d| d.parts.iter().any(|u| u.part.copy == part))
        .collect();
    for dev in devices {
        for f in tx.functions_of_device(dev.id) {
            follow_function_boxes(tx, &dev, f, &|idx| {
                (!dropped.contains(&(f, idx))).then(|| remap.get(&(f, idx)).copied().unwrap_or(idx))
            })?;
        }
    }
    Ok(())
}

/// The drawn boxes of function `f` on `dev` after its part changed: each kept CP moves through `map_cp` (`None`: gone
/// from the new part), unwired gone CPs leave, and new CPs of the function are placed after the last CP of the edge
/// that holds the highest-indexed CP (a PLC card's box takes none: its row says how many of its pins are drawn, doc 10
/// §3.6). Shared by `part.edit_copy`, `library.update` and `part_functions`.
pub(crate) fn follow_function_boxes(
    tx: &mut TxBuilder<'_>,
    dev: &Device,
    f: Id<Function>,
    map_cp: &dyn Fn(u16) -> Option<u16>,
) -> Result<(), CmdError> {
    if tx.get::<Function>(f).is_none() {
        return Ok(());
    }
    // A PLC card's pins the part gains are drawn by no box: the card's row says how many are drawn, and Draw the
    // rest on pages of their own draws them (doc 10 §3.6).
    let card = crate::normalise::channel_instantiation::module_section(tx, dev)
        .is_some_and(|plc| plc.pin_of.is_some());
    // Ask the owner (`ew_derive::FunctionCps`) which connection points `f` has now and whether each comes from a part
    // pattern (`cp.pin.is_some()`): a box whose part names no pins keeps its own named pins (`box_pin_cps`) with
    // their `BoxCp.name` intact.
    let cps: BTreeMap<u16, bool> = {
        let q = ew_derive::Q::new(tx.planning_model()?);
        q.get::<ew_derive::FunctionCps>(f)
            .iter()
            .map(|c| (c.idx, c.pin.is_some()))
            .collect()
    };
    let reps: Vec<std::sync::Arc<Representation>> = (tx.reps_of_function(f).into_iter())
        .filter_map(|rid| tx.get::<Representation>(rid))
        .collect();
    // The pins each box draws, as the part numbers them now.
    let drawn = |rep: &Representation| -> BTreeSet<u16> {
        (rep.box_.iter().flat_map(|b| &b.cps))
            .filter_map(|c| map_cp(c.idx))
            .collect()
    };
    for rep in &reps {
        let elsewhere: BTreeSet<u16> = (reps.iter())
            .filter(|r| r.id != rep.id && r.functions.first() == Some(&f))
            .flat_map(|r| drawn(r))
            .collect();
        follow_box(tx, rep, f, &cps, map_cp, (card, &elsewhere))?;
    }
    Ok(())
}

/// The bus symbols of the devices that use part copy `part`, after the part changed in this transaction (doc 10
/// §2.7): [`follow_bus_symbols_of`] those devices.
pub(crate) fn follow_bus_symbols(tx: &mut TxBuilder<'_>, part: Id<Part>) -> Result<(), CmdError> {
    let devices: Vec<Id<Device>> = tx
        .iter::<Device>()
        .into_iter()
        .filter(|d| d.parts.iter().any(|u| u.part.copy == part))
        .map(|d| d.id)
        .collect();
    follow_bus_symbols_of(tx, &devices).map(|_| ())
}

/// What [`follow_bus_symbols_of`] did: the bus symbols drawn anew, the bus lines whose ends followed their sockets,
/// and the ends at a socket the symbol no longer draws.
#[derive(Default, Debug)]
pub(crate) struct BusFollow {
    /// Each bus symbol drawn anew (its body or its sockets changed), with its page.
    pub symbols: Vec<(Id<Representation>, Id<Page>)>,
    /// The bus lines whose ends followed their sockets.
    pub lines: BTreeSet<Id<Connection>>,
    /// The ends at a socket gone, each by its function and connection point.
    pub lost: Vec<(Id<Function>, u16)>,
}

/// The bus symbols of `devices` after their parts changed in this transaction (a part's ports, its own symbol named or
/// dropped, another part assigned): each is drawn by the one rule (`ew_derive::drawn`) in the base and now, nothing of
/// it stored; a bus line on its page whose socket stands elsewhere now keeps its end there, and its route's last
/// segment follows the socket, as a moved symbol's wires do. A socket the symbol no longer draws leaves its line ending
/// where it was. What it did is returned ([`BusFollow`]), for the caller to say.
pub(crate) fn follow_bus_symbols_of(
    tx: &mut TxBuilder<'_>,
    devices: &[Id<Device>],
) -> Result<BusFollow, CmdError> {
    let base = ew_derive::Q::new(tx.base_model());
    let devices = devices.to_vec();
    let mut done = BusFollow::default();
    let mut reps: BTreeSet<Id<Representation>> = BTreeSet::new();
    for d in devices {
        for f in tx.functions_of_device(d) {
            reps.extend(tx.reps_of_function(f));
        }
    }
    for rid in reps {
        let (Some(rep), Some(old)) = (tx.get::<Representation>(rid), base.reps().get(rid)) else {
            continue;
        };
        let bus = tx
            .get::<LibCopy<SymbolDef>>(rep.symbol)
            .is_some_and(|s| ew_derive::is_bus_copy(&s.item));
        let Some((symbol, drawn)) = bus.then(|| ew_derive::drawn(&base, old)).flatten() else {
            continue;
        };
        let grid = tx.require::<Page>(rep.page)?.grid;
        let before: BTreeMap<(Id<Function>, u16), Pt2> = ew_derive::rep_drawn_cps(&drawn, &symbol)
            .into_iter()
            .filter_map(|c| Some(((c.function, c.idx), ew_derive::rep_point(&drawn, grid, c.local)?)))
            .collect();
        if crate::geometry::drawn(tx, &rep).is_some_and(|(s, _)| *s != *symbol) {
            done.symbols.push((rid, rep.page));
        }
        let now = crate::geometry::rep_cps(tx, &rep);
        let moves: BTreeMap<(Id<Function>, u16), Pt2> = now
            .iter()
            .filter_map(|c| {
                let from = before.get(&(c.function, c.idx))?;
                let d = crate::geometry::sub(c.pos, *from).ok()?;
                (d != Pt2::ORIGIN).then_some(((c.function, c.idx), d))
            })
            .collect();
        if !moves.is_empty() {
            for cid in tx.connections_on_page(rep.page) {
                let at_moved =
                    |e: &Endpoint| matches!(e, Endpoint::Cp(f, idx) if moves.contains_key(&(*f, *idx)));
                if tx
                    .get::<Connection>(cid)
                    .is_some_and(|c| at_moved(&c.a) || at_moved(&c.b))
                {
                    done.lines.insert(cid);
                }
            }
            follow_moved_cps(tx, rep.page, grid, &moves, text!("refusal-move-what-update"))?;
        }
        // A socket gone with a bus line at it.
        let gone: Vec<(Id<Function>, u16)> = before
            .keys()
            .filter(|k| !now.iter().any(|c| (c.function, c.idx) == **k))
            .copied()
            .collect();
        for c in tx.connections_on_page(rep.page) {
            let Some(c) = tx.get::<Connection>(c) else {
                continue;
            };
            for end in [&c.a, &c.b] {
                if let Endpoint::Cp(f, idx) = end
                    && gone.contains(&(*f, *idx))
                    && !done.lost.contains(&(*f, *idx))
                {
                    done.lost.push((*f, *idx));
                }
            }
        }
    }
    Ok(done)
}

/// One box of [`follow_function_boxes`]: the box `rep` of function `f`, whose CPs are `cps` now (each mapped to
/// whether a part pattern supplies it: `true` clears `BoxCp.name`, `false` keeps it). It takes no CP that another box
/// of `f` draws (`elsewhere`: a card drawn as several boxes) and, for a PLC card (`card`), no CP at all.
fn follow_box(
    tx: &mut TxBuilder<'_>,
    rep: &Representation,
    f: Id<Function>,
    cps: &BTreeMap<u16, bool>,
    map_cp: &dyn Fn(u16) -> Option<u16>,
    (card, elsewhere): (bool, &BTreeSet<u16>),
) -> Result<(), CmdError> {
    let Some(b) = rep.box_.as_ref().filter(|b| b.slots.is_none()) else {
        return Ok(());
    };
    let drawn_by_box = tx
        .get::<LibCopy<SymbolDef>>(rep.symbol)
        .is_some_and(|s| s.item.cps.is_empty());
    if rep.functions.first() != Some(&f) || !drawn_by_box {
        return Ok(());
    }
    let ends_here = |tx: &TxBuilder<'_>, idx: u16| {
        tx.connections_of_function(f).into_iter().any(|cid| {
            tx.get::<Connection>(cid).is_some_and(|c| {
                c.page == Some(rep.page)
                    && [&c.a, &c.b]
                        .into_iter()
                        .any(|e| matches!(e, Endpoint::Cp(g, i) if *g == f && *i == idx))
            })
        })
    };
    let mut kept: Vec<BoxCp> = b
        .cps
        .iter()
        .filter_map(|c| {
            let idx = map_cp(c.idx)?;
            let from_part = cps.get(&idx).copied();
            (from_part.is_some() || ends_here(tx, idx)).then(|| BoxCp {
                idx,
                name: if from_part == Some(true) {
                    None
                } else {
                    c.name.clone()
                },
                ..c.clone()
            })
        })
        .collect();
    let new: Vec<u16> = cps
        .keys()
        .copied()
        .filter(|i| !card && !elsewhere.contains(i) && !kept.iter().any(|c| c.idx == *i))
        .collect();
    if kept == b.cps && new.is_empty() {
        return Ok(());
    }
    let page = tx.require::<Page>(rep.page)?;
    let grid = page.grid;
    let mut outline = b.outline.clone();
    let mut pos = rep.pos;
    let mut moves: BTreeMap<(Id<Function>, u16), Pt2> = BTreeMap::new();
    if rep.orient == Orient2::default()
        && let Some((placed, grown)) = place_new(grid, rep.pos, &outline, &kept, &new)
    {
        let along_x = placed
            .first()
            .is_some_and(|c| matches!(c.dir, Dir4::Up | Dir4::Down));
        let held: Vec<u16> = kept.iter().map(|c| c.idx).collect();
        if let Some((far, to)) = grown {
            let shift = to.0 - far.0;
            let at = |p: &mut Pt2| {
                let v = if along_x { &mut p.x } else { &mut p.y };
                if *v == far {
                    *v = to;
                    true
                } else {
                    false
                }
            };
            for v in &mut outline {
                at(v);
            }
            for c in &mut kept {
                if at(&mut c.pos) {
                    let d = if along_x {
                        Pt2::new(Nm(shift), Nm::ZERO)
                    } else {
                        Pt2::new(Nm::ZERO, Nm(shift))
                    };
                    moves.insert((f, c.idx), d);
                }
            }
        }
        kept.extend(placed);
        if grown.is_some()
            && let Some(back) = back_inside(tx, &page, pos, (&b.outline, &b.cps), (&outline, &kept), along_x)
        {
            pos = Pt2::new(Nm(pos.x.0 + back.x.0), Nm(pos.y.0 + back.y.0));
            for idx in held {
                let d = moves.entry((f, idx)).or_insert(Pt2::new(Nm::ZERO, Nm::ZERO));
                *d = Pt2::new(Nm(d.x.0 + back.x.0), Nm(d.y.0 + back.y.0));
            }
        }
    }
    if !moves.is_empty() {
        follow_moved_cps(tx, rep.page, grid, &moves, text!("refusal-move-what-update"))?;
    }
    let mut next = rep.clone();
    next.pos = pos;
    next.box_ = Some(BoxSpec {
        outline,
        cps: kept,
        ..b.clone()
    });
    tx.put(next);
    Ok(())
}

/// How far a box at `pos` that grew from `before` (its outline and CPs, relative to `pos`) to `after` goes back along
/// the axis it grew on so that its outline and CPs stand inside the drawing area of `page` again: the displacement, in
/// whole grid steps. `None` when it fits as it grew, when it did not fit before it grew either, on a page without a
/// frame grid, and when no place of its row back to the drawing area's edge fits it.
fn back_inside(
    tx: &TxBuilder<'_>,
    page: &Page,
    pos: Pt2,
    before: (&[Pt2], &[BoxCp]),
    after: (&[Pt2], &[BoxCp]),
    along_x: bool,
) -> Option<Pt2> {
    let frame = crate::numbering::frame_grid(tx, page)?;
    let inside = |at: Pt2, (outline, cps): (&[Pt2], &[BoxCp])| {
        outline.iter().copied().chain(cps.iter().map(|c| c.pos)).all(|p| {
            ew_derive::cell_in_grid(
                &frame,
                page.grid,
                Pt2::new(Nm(at.x.0 + p.x.0), Nm(at.y.0 + p.y.0)),
            )
            .is_some()
        })
    };
    if inside(pos, after) || !inside(pos, before) {
        return None;
    }
    let from = page.grid.snap(if along_x { pos.x } else { pos.y });
    (1..)
        .map_while(|k| page.grid.at(from - k))
        .map(|c| {
            if along_x {
                Pt2::new(c, pos.y)
            } else {
                Pt2::new(pos.x, c)
            }
        })
        .take_while(|to| inside(*to, before))
        .find(|to| inside(*to, after))
        .map(|to| Pt2::new(Nm(to.x.0 - pos.x.0), Nm(to.y.0 - pos.y.0)))
}

/// Where the new CPs `new` of the rectangle `outline` with the CPs `kept` (relative to `pos`, unturned) stand (see
/// [`follow_part_boxes`]), and, when the box must grow for them, its far edge's coordinate along the row's axis and the
/// one it moves to. `None` for an outline that is no axis-aligned rectangle, without a CP to continue from, without a
/// new CP, or off the grid's range.
#[allow(clippy::type_complexity)]
fn place_new(
    grid: ew_units::Grid,
    pos: Pt2,
    outline: &[Pt2],
    kept: &[BoxCp],
    new: &[u16],
) -> Option<(Vec<BoxCp>, Option<(Nm, Nm)>)> {
    let rectangle = outline.len() == 4
        && outline[0].y == outline[1].y
        && outline[1].x == outline[2].x
        && outline[2].y == outline[3].y
        && outline[3].x == outline[0].x;
    if !rectangle || new.is_empty() {
        return None;
    }
    let last = kept.iter().max_by_key(|c| c.idx)?;
    let along_x = matches!(last.dir, Dir4::Up | Dir4::Down);
    let coord = |p: Pt2| if along_x { p.x } else { p.y };
    let base = coord(pos);
    let k = |v: Nm| grid.snap(Nm(base.0 + v.0));
    let at = |k: i64| grid.at(k).map(|n| Nm(n.0 - base.0));
    let mut row: Vec<i64> = kept
        .iter()
        .filter(|c| c.dir == last.dir)
        .map(|c| k(coord(c.pos)))
        .collect();
    row.sort_unstable();
    let end = *row.last()?;
    let pitch = row
        .len()
        .checked_sub(2)
        .and_then(|i| row.get(i))
        .map_or(1, |before| (end - before).max(1));
    let far = outline.iter().map(|p| coord(*p)).max()?;
    let mut kk = end;
    let mut placed = Vec::with_capacity(new.len());
    for idx in new {
        kk += pitch;
        let c = at(kk)?;
        let p = if along_x {
            Pt2::new(c, last.pos.y)
        } else {
            Pt2::new(last.pos.x, c)
        };
        placed.push(BoxCp {
            idx: *idx,
            pos: p,
            dir: last.dir.clone(),
            name: None,
            extra: Default::default(),
        });
    }
    // The far edge one step past the last new CP, where the box ends sooner.
    let grown = if kk + 1 > k(far) {
        Some((far, at(kk + 1)?))
    } else {
        None
    };
    Some((placed, grown))
}
