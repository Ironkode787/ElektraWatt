// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The natural order of names (tags, folios, wire numbers), which the frame and several areas sort by.

use std::cmp::Ordering;

/// The natural order of two names: runs of decimal digits compare by their value, other runs by their text.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    fn runs(s: &str) -> Vec<(bool, &str)> {
        let mut out = Vec::new();
        let mut start = 0;
        let bytes = s.as_bytes();
        for i in 1..=bytes.len() {
            if i == bytes.len() || bytes[i].is_ascii_digit() != bytes[start].is_ascii_digit() {
                out.push((bytes[start].is_ascii_digit(), &s[start..i]));
                start = i;
            }
        }
        out
    }
    if a.is_empty() || b.is_empty() {
        return a.cmp(b);
    }
    for (x, y) in runs(a).into_iter().zip(runs(b)) {
        let o = match (x, y) {
            ((true, x), (true, y)) => {
                let (tx, ty) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                tx.len().cmp(&ty.len()).then_with(|| tx.cmp(ty))
            }
            ((_, x), (_, y)) => x.cmp(y),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_natural_order_reads_numbers_by_value() {
        let mut v = vec!["L-10", "N-1", "L-2", "L-1", "PE"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["L-1", "L-2", "L-10", "N-1", "PE"]);
        assert_eq!(natural_cmp("24VDC-01", "24VDC-1"), Ordering::Greater);
        assert_eq!(natural_cmp("", "A"), Ordering::Less);
    }
}
