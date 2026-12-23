// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a text wider than its room is broken into lines: the function text of a symbol in a row and the text of a
//! card's cell (docs/design/06a-texts-window.md §5.6 rule 6, docs/design/10-plc-behaviour.md §3.6).

/// The lines of `line` in a room `width` wide, `measure` giving the width of a line: broken at its words into the fewest
/// lines that fit, and among those breaks into the one whose widest line is shortest (of equal ones the one whose first
/// line holds more). A line that ends inside brackets counts as an eighth of the room wider, so that of two nearly equal
/// breaks the one before the bracket is taken. A word wider than the room stands on a line of its own.
pub(crate) fn broken(line: &str, width: i64, measure: impl Fn(&str) -> i64) -> Vec<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let in_brackets = |next: usize| {
        let count = |c: char| {
            (words[..next].iter())
                .map(|w| w.matches(c).count())
                .sum::<usize>()
        };
        next < words.len() && count('(') > count(')')
    };
    // From each word on: the lines it takes, the widest of them, the first word of the line after.
    let mut best: Vec<(usize, i64, usize)> = vec![(0, 0, words.len()); words.len() + 1];
    for from in (0..words.len()).rev() {
        let mut found: Option<(usize, i64, usize)> = None;
        for next in from + 1..=words.len() {
            let w = measure(&words[from..next].join(" "));
            if w > width && next > from + 1 {
                break;
            }
            let (lines, widest, _) = best[next];
            let w = if in_brackets(next) { w + width / 8 } else { w };
            let this = (lines + 1, widest.max(w), next);
            if found.is_none_or(|f| (this.0, this.1) <= (f.0, f.1)) {
                found = Some(this);
            }
        }
        best[from] = found.unwrap_or_default();
    }
    let mut out = Vec::new();
    let mut from = 0;
    while from < words.len() {
        let next = best[from].2;
        out.push(words[from..next].join(" "));
        from = next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::broken;

    fn lines(text: &str, width: i64) -> String {
        broken(text, width, |s| s.chars().count() as i64).join(" / ")
    }

    /// The fewest lines first, then the shortest widest line; a line that fits stays whole.
    #[test]
    fn a_text_breaks_into_even_lines() {
        assert_eq!(lines("Running (green lamp)", 14), "Running / (green lamp)");
        assert_eq!(lines("Running (green lamp)", 20), "Running (green lamp)");
        assert_eq!(lines("a bb ccc dddd", 8), "a bb ccc / dddd");
        assert_eq!(lines("aa bb cc", 5), "aa bb / cc");
        assert_eq!(lines("", 5), "");
    }

    /// Of two nearly equal breaks the one before the bracket; a clearly evener one inside it stays.
    #[test]
    fn a_text_breaks_before_its_brackets() {
        assert_eq!(lines("Fault (red lamp)", 12), "Fault / (red lamp)");
        assert_eq!(lines("Part (at infeed, left)", 18), "Part (at / infeed, left)");
        assert_eq!(lines("aaaa (bbbbb cccccc)", 16), "aaaa (bbbbb / cccccc)");
    }

    /// A word wider than the room has a line of its own and is not cut.
    #[test]
    fn a_word_wider_than_the_room_is_not_cut() {
        assert_eq!(
            lines("to Transportbandaandrijving 1", 10),
            "to / Transportbandaandrijving / 1"
        );
    }
}
