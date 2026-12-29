// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The marker of a wire's end (doc 13 §5.1, §5.2): what the printed sleeve on each end says, by the shop's marking
//! (`WorkshopSettings.marking`, the far end by default), unless a person set it by hand (`EndOverride.marker`), and
//! the rule that shortens a text to the wire markers' part of the workshop stock (`sections.marker.lines`, `chars`).
//! [`mark`] fills the ends of the records of `wire_record_set()`.

use ew_ids::Id;
use ew_schema::{Connection, EndMarker, Marking};

use crate::joins::{cp_pin, cp_tag_from};
use crate::nets::CpRef;
use crate::q::Q;
use crate::wire_record::{EndRecord, WireRecord};
use crate::wires::EndKind;

/// What an end's marker says.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MarkerText {
    /// One to three lines, shortened to the marker part where it names its lines and characters.
    Lines(Vec<String>),
    /// No marker, and why.
    NotMarked(NotMarked),
}

/// Why an end carries no marker.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotMarked {
    /// A cable's core, while the shop does not mark cores.
    Core,
    /// A jumper on one device, while the shop does not mark jumpers.
    Jumper,
    /// An end made outside the project, or by its cable's maker (a pre-assembled cable's end at the device it belongs
    /// to, doc 08 §7.3).
    Outside,
    /// Set by hand to none.
    ByHand,
    /// The marking names nothing for it (a wire without a number, under wire-number marking).
    Nothing,
}

/// Who decided an end's marker.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MarkedBy {
    /// The shop's marking.
    #[default]
    Setting,
    /// A person, by hand.
    Hand,
}

/// The marker part a wire's marker is printed on: the first marker of the workshop stock that marks wires, with the lines
/// and characters per line it holds (`None` where it names none).
pub fn wire_marker_part(q: &Q) -> Option<(Option<u8>, Option<u8>)> {
    crate::labels::set_marker(q, crate::labels::LabelSet::WireMarkers).map(|(_, m)| (m.lines, m.chars))
}

/// A wire end as a marker names it, seen from the end `from` (doc 13 §5.2): its device or terminal without the
/// structure the two ends share, and a device's pin (`-101Q1:1`, `-101G1:+#1`); a terminal by its tag alone, its clamp
/// and side never printed; an end outside the project as the wire list names it (doc 13 §3.2): `ext. L1`, and an open
/// end `open L1` (resolved through `words.ftl` in the project's print language).
pub fn marker_end_text(q: &Q, end: CpRef, kind: EndKind, from: CpRef) -> String {
    match kind {
        EndKind::Device => {}
        EndKind::External => {
            let lang = crate::print_language(q);
            let t = text!("marker-end-ext", crate::joins::cp_label(q, end));
            return crate::catalogue().text_for(&t, lang.as_ref());
        }
        EndKind::Open => {
            let lang = crate::print_language(q);
            let t = text!("marker-end-open", crate::joins::cp_label(q, end));
            return crate::catalogue().text_for(&t, lang.as_ref());
        }
    }
    let tag = cp_tag_from(q, end, Some(from));
    let terminal = q
        .functions()
        .get(end.function)
        .and_then(|f| f.device)
        .and_then(|d| q.devices().get(d))
        .is_some_and(|d| d.aspects.terminal.is_some());
    let pin = cp_pin(q, end);
    match (terminal, tag.is_empty(), pin.is_empty()) {
        (true, _, _) | (false, false, true) => tag,
        (false, true, _) => pin,
        (false, false, false) => format!("{tag}:{pin}"),
    }
}

/// The rule that shortens a marker's lines to a marker part of `lines` lines of `chars` characters (doc 13 §5.2): as
/// made; where they are tags (`tag`), a line beginning with the product sign `-` without it; a line too long broken
/// at its last space, which goes, else after its last `:`, else its last `-` or `+`, that leaves the first part
/// within the line. What still does not fit keeps its text whole, and the second value says so: a character is never
/// cut.
pub fn shorten(made: &[String], tag: bool, lines: Option<u8>, chars: Option<u8>) -> (Vec<String>, bool) {
    let max_lines = lines.map_or(usize::MAX, usize::from);
    let max_chars = chars.map_or(usize::MAX, usize::from);
    let fits = |v: &[String]| v.len() <= max_lines && v.iter().all(|l| l.chars().count() <= max_chars);
    if fits(made) {
        return (made.to_vec(), true);
    }
    let unsigned = without_sign(made, tag);
    if fits(&unsigned) {
        return (unsigned, true);
    }
    let mut broken: Vec<String> = Vec::new();
    for line in &unsigned {
        let mut rest = line.clone();
        while rest.chars().count() > max_chars {
            let space = (rest.char_indices())
                .filter(|(i, c)| *c == ' ' && *i > 0 && rest[..*i].chars().count() <= max_chars)
                .map(|(i, _)| i)
                .next_back();
            if let Some(at) = space {
                broken.push(rest[..at].to_owned());
                rest = rest[at + 1..].to_owned();
                continue;
            }
            let at = {
                let within = |c: char| {
                    rest.char_indices()
                        // Never right behind the sign the text begins with.
                        .filter(|(i, x)| {
                            *i > 0 && *x == c && rest[..i + x.len_utf8()].chars().count() <= max_chars
                        })
                        .map(|(i, x)| i + x.len_utf8())
                        .next_back()
                };
                within(':').or_else(|| match (within('-'), within('+')) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                })
            };
            match at {
                Some(at) if at < rest.len() => {
                    broken.push(rest[..at].to_owned());
                    rest = rest[at..].to_owned();
                }
                _ => break,
            }
        }
        broken.push(rest);
    }
    if fits(&broken) {
        (broken, true)
    } else {
        (made.to_vec(), false)
    }
}

/// The fewest characters per line a marker of `lines` lines needs for the text `made` ([`shorten`]), which a text that
/// does not fit says beside what its marker holds; `None` where no line is long enough: the text has more lines.
pub fn chars_needed(made: &[String], tag: bool, lines: Option<u8>) -> Option<usize> {
    let whole = made.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    (1..=u8::MAX)
        .find(|c| shorten(made, tag, lines, Some(*c)).1)
        .map(usize::from)
        .or_else(|| (made.len() <= lines.map_or(usize::MAX, usize::from)).then_some(whole))
}

/// The texts a marker says, each whole: the texts `made`, without the sign [`shorten`] drops where it made other `lines`
/// of them. Two lines of a marker are two texts (both ends) or one text broken, which the lines alone do not tell, nor
/// whether a space stood where it was broken.
pub fn said(made: &[String], tag: bool, lines: &[String]) -> Vec<String> {
    if made == lines {
        return made.to_vec();
    }
    without_sign(made, tag)
}

/// The lines `made`, each without the product sign it begins with where they are tags. Any other text keeps its minus
/// (a potential `-24V`, `-10 V reference`): whoever makes a text says which of the two it is.
fn without_sign(made: &[String], tag: bool) -> Vec<String> {
    made.iter()
        .map(|l| l.strip_prefix('-').filter(|_| tag).unwrap_or(l).to_owned())
        .collect()
}

/// The marker a person set by hand on the end that is set at `hand_at` ([`crate::EndRecord::hand_at`]).
fn set_by_hand(q: &Q, hand_at: Option<(Id<Connection>, bool)>) -> Option<EndMarker> {
    let (c, a) = hand_at?;
    let o = &q.connections().get(c)?.overrides;
    let end = if a { o.end_a.as_ref() } else { o.end_b.as_ref() }?;
    end.marker.clone()
}

/// The text of an end's marker as a person reads it in a field and corrects it: the text set by hand as it was typed,
/// else the texts the marker says, a space between two. `None` for an end not marked. Its lines are for reading alone:
/// where a text is broken is no part of it.
pub fn marker_to_edit(q: &Q, end: &EndRecord) -> Option<String> {
    match (&end.marker, set_by_hand(q, end.hand_at)) {
        (MarkerText::NotMarked(_), _) => None,
        (_, Some(EndMarker::Text(t))) => Some(t.as_str().to_owned()),
        _ => Some(end.marker_said.join(" ")),
    }
}

/// Fills the marker of every end of `records` (doc 13 §5.1): set by hand, else none for an end made outside the
/// project or by its cable's maker, a core or a jumper the shop does not mark, else the shop's marking, shortened to the wire markers' part.
pub(crate) fn mark(q: &Q, records: &mut [WireRecord]) {
    let workshop = &q.project().settings.workshop;
    let part = wire_marker_part(q);
    let (lines, chars) = part.unwrap_or((None, None));
    // A wire that is not laid gets no marker.
    for r in records.iter_mut().filter(|r| r.laid()) {
        let device_of = |e: usize| {
            q.functions()
                .get(r.wire.ends[e].cp.function)
                .and_then(|f| f.device)
        };
        let jumper = device_of(0).is_some() && device_of(0) == device_of(1);
        let core = r.wire.core.and_then(|c| q.conductors().get(c));
        let potential = r
            .wire
            .potentials
            .first()
            .map(|p| q.get::<crate::PotentialNameOf>(*p).on_wire.text.clone());
        for i in 0..2 {
            let (here, there) = (r.wire.ends[i], r.wire.ends[1 - i]);
            let by_hand = set_by_hand(q, r.ends[i].hand_at);
            let text = |e: &crate::wires::WireEnd, from: CpRef| marker_end_text(q, e.cp, e.kind, from);
            let (made, by) = match by_hand {
                Some(EndMarker::Text(t)) => (Ok((vec![t.as_str().to_owned()], false)), MarkedBy::Hand),
                Some(EndMarker::None) => (Err(NotMarked::ByHand), MarkedBy::Hand),
                _ if here.kind != EndKind::Device => (Err(NotMarked::Outside), MarkedBy::Setting),
                _ if crate::lead::makers_end(q, core.map(|c| c.cable), &here) => {
                    (Err(NotMarked::Outside), MarkedBy::Setting)
                }
                _ if core.is_some() && !workshop.mark_cores => (Err(NotMarked::Core), MarkedBy::Setting),
                _ if jumper && !workshop.mark_jumpers => (Err(NotMarked::Jumper), MarkedBy::Setting),
                _ => {
                    let core = || core.map(|c| crate::core_name(c, &crate::short_names(q)));
                    let number = (r.number.clone().map(|n| (vec![n], false)))
                        .or_else(|| core().map(|c| (vec![c], true)));
                    let lines = match workshop.marking {
                        Marking::WireNumber => number,
                        Marking::BothEnds => Some((vec![text(&here, there.cp), text(&there, here.cp)], true)),
                        Marking::Potential => potential.clone().map(|p| (vec![p], false)),
                        Marking::Destination | Marking::Unknown(_) => {
                            Some((vec![text(&there, here.cp)], true))
                        }
                    };
                    (lines.ok_or(NotMarked::Nothing), MarkedBy::Setting)
                }
            };
            let (marker, texts, tag, fits) = match made {
                Ok((lines_made, tag)) => {
                    let (shown, fits) = shorten(&lines_made, tag, lines, chars);
                    let texts = said(&lines_made, tag, &shown);
                    (MarkerText::Lines(shown), texts, tag, fits)
                }
                Err(why) => (MarkerText::NotMarked(why), Vec::new(), false, true),
            };
            r.ends[i].marker = marker;
            r.ends[i].marker_said = texts;
            r.ends[i].marker_tag = tag;
            r.ends[i].marked_by = by;
            r.ends[i].marker_fits = fits;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|l| (*l).to_owned()).collect()
    }

    /// A text broken over two lines is said whole, two texts stay two, also where the first ends in a pin named `-`.
    #[test]
    fn a_broken_text_is_said_whole() {
        let of = |tag: bool, made: &[&str], lines, chars| {
            let made = v(made);
            let shown = shorten(&made, tag, Some(lines), Some(chars)).0;
            (shown.len(), said(&made, tag, &shown))
        };
        let whole = |made: &[&str], lines, chars| of(true, made, lines, chars);
        let text = |made: &[&str], lines, chars| of(false, made, lines, chars);
        assert_eq!(whole(&["+CAB-101G1:+1"], 2, 11), (2, v(&["+CAB-101G1:+1"])));
        assert_eq!(
            whole(&["-101G1:-", "-101Q1:1"], 2, 8),
            (2, v(&["-101G1:-", "-101Q1:1"]))
        );
        assert_eq!(
            whole(&["-101G1:-", "-101Q1:1"], 2, 7),
            (2, v(&["101G1:-", "101Q1:1"]))
        );
        assert_eq!(
            whole(&["-104A1-A2:L+", "-101Q1:1"], 3, 8),
            (3, v(&["104A1-A2:L+", "101Q1:1"]))
        );
        // Broken between two words, the text keeps its space: one text, two texts, one over three lines.
        assert_eq!(text(&["Conveyor drive"], 2, 12), (2, v(&["Conveyor drive"])));
        assert_eq!(
            whole(&["Emergency stop", "-101Q1:1"], 3, 9),
            (3, v(&["Emergency stop", "101Q1:1"]))
        );
        assert_eq!(text(&["Pump motor left"], 3, 5), (3, v(&["Pump motor left"])));
        // The minus of a text that is no tag is no product sign, also where it reads like one.
        assert_eq!(text(&["-10 V reference"], 2, 12), (2, v(&["-10 V reference"])));
        assert_eq!(text(&["-24V1 spare"], 2, 6), (2, v(&["-24V1 spare"])));
        assert_eq!(whole(&["-104W1 BK"], 1, 8), (1, v(&["104W1 BK"])));
    }

    /// Each step of the shortening of doc 13 §5.2, and a text that does not fit kept whole.
    #[test]
    fn the_shortening_takes_its_steps_in_order() {
        assert_eq!(
            shorten(&v(&["-101Q1:1"]), true, Some(1), Some(10)),
            (v(&["-101Q1:1"]), true)
        );
        assert_eq!(
            shorten(&v(&["-104A1-A2:L+"]), true, Some(1), Some(11)),
            (v(&["104A1-A2:L+"]), true)
        );
        assert_eq!(
            shorten(&v(&["+CAB-104A1-A2:L+"]), true, Some(2), Some(12)),
            (v(&["+CAB-104A1-", "A2:L+"]), true)
        );
        assert_eq!(
            shorten(&v(&["+CAB-104A1-A2:L+"]), true, Some(1), Some(12)),
            (v(&["+CAB-104A1-A2:L+"]), false)
        );
        assert_eq!(
            shorten(&v(&["anything"]), false, None, None),
            (v(&["anything"]), true)
        );
        // A text of words breaks between them: a door plate's function text on two lines.
        assert_eq!(
            shorten(&v(&["Running (green lamp)"]), false, Some(2), Some(14)),
            (v(&["Running (green", "lamp)"]), true)
        );
    }

    /// What a text needs counts the shortening: the sign dropped, the line broken where the marker has a second one;
    /// two lines fit on no single one, however long.
    #[test]
    fn the_characters_a_text_needs_are_those_of_its_shortest_form() {
        assert_eq!(chars_needed(&v(&["-X1011"]), true, Some(1)), Some(5));
        assert_eq!(chars_needed(&v(&["-X1011"]), false, Some(1)), Some(6));
        assert_eq!(chars_needed(&v(&["-24VDC"]), false, Some(2)), Some(6));
        assert_eq!(chars_needed(&v(&["-104A1-A2:L+"]), true, Some(2)), Some(6));
        assert_eq!(chars_needed(&v(&["1", "Clamp"]), false, Some(1)), None);
        assert_eq!(
            chars_needed(&v(&["Running (green lamp)"]), false, Some(2)),
            Some(12)
        );
    }
}
