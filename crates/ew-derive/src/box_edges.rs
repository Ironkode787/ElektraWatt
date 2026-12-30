// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the pins of a box nobody arranged stand on its edges (doc 07 §2.5, "The device box"): the rule a part's box
//! without a layout, the black box tool and a bus symbol's sockets (doc 10 §2.7) share.

/// The indices of the pins `cps` (index, name) of a box without a layout, in the order [`split`] then takes them: block
/// by block, each in the order it first comes, where every pin's name has its terminal block in front (`X10:1`, as an
/// imported part's, doc 14 §5.2.1 rule 9); else the order they have.
pub fn by_block<S: AsRef<str>>(cps: &[(u16, S)]) -> Vec<u16> {
    let mut blocks: Vec<&str> = Vec::new();
    let found: Option<Vec<(usize, u16)>> = (cps.iter())
        .map(|(idx, name)| {
            let (block, pin) = name.as_ref().split_once(':')?;
            if block.is_empty() || pin.is_empty() {
                return None;
            }
            let at = blocks.iter().position(|b| *b == block).unwrap_or(blocks.len());
            if at == blocks.len() {
                blocks.push(block);
            }
            Some((at, *idx))
        })
        .collect();
    match found {
        Some(mut found) => {
            found.sort_by_key(|(at, _)| *at);
            found.into_iter().map(|(_, idx)| idx).collect()
        }
        None => cps.iter().map(|(idx, _)| *idx).collect(),
    }
}

/// The pins of a box without a layout in their order along its edges and how many of them stand on top: with some
/// but not all of them among `outputs` (a source's outputs) the others on top and those below, else the first half
/// on top.
pub fn split(cps: &[u16], outputs: &[u16]) -> (Vec<u16>, usize) {
    let n = cps.len();
    let out = |c: &&u16| outputs.contains(c);
    let below = cps.iter().filter(out).count();
    if below > 0 && below < n {
        let inputs = cps.iter().filter(|c| !out(c));
        (inputs.chain(cps.iter().filter(out)).copied().collect(), n - below)
    } else {
        (cps.to_vec(), n.div_ceil(2))
    }
}

/// The grid offset of pin `k` of `m` on an edge `width` grid steps long: the pins one common pitch apart, the largest
/// whole number of grid steps that fits `m + 1` times into the edge (at least one), and the group centred on the edge
/// (half a step to the left when it cannot be centred exactly). Every pin lies at least one grid step from both
/// corners whenever `width ≥ m + 1`.
pub fn spread(width: i64, m: i64, k: i64) -> i64 {
    let pitch = (width / (m + 1)).max(1);
    let start = (width - (m - 1) * pitch) / 2;
    start + k * pitch
}
