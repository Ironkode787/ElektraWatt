// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What was read of an import's set, the lines of the pane (doc 07 §5.9): what was not read or not taken first, then
//! what a person may want to know, then the rest. What several rows or files say alike is said once, with how many and
//! which ([`said_once`], the one place that does it).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use ew_api::parts_set::{FileLine, FileLineKind, PartsSet, SetRow, SetStatus};

use super::parts::{row_changes, set_refusal_words};
use crate::shell::parts_place_state::{ImportSet, ReadLine};
use crate::{key, strings};

/// The most names a sentence said once lists.
const NAMED: usize = 5;

/// Where a line stands, in the order the pane shows them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Rank {
    NotTaken,
    Notable,
    Routine,
}

/// What a sentence is, which decides how it stands with its subject and how several alike are said once.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    /// A sentence of its own, never said once for several.
    Alone,
    Refused,
    Same,
    Repeats,
    Changed,
    Documents,
    Note,
    LeftOut,
    Lacks,
    LikeUnused,
    /// What a file holds that is not read.
    File,
}

/// One sentence of What was read, before alike ones are said once.
struct Sentence {
    rank: Rank,
    kind: Kind,
    /// The row it is of: what one row says stands in one line.
    row: Option<usize>,
    /// What tells it apart from another sentence of its kind.
    alike: String,
    /// What its line opens with ("Row 4, K-22", a file's name); empty for a sentence of its own.
    subject: String,
    /// Its name in the list of those a sentence said once is of.
    name: String,
    /// What it counts, where the sentence said once gives a total.
    count: usize,
    /// Its words: what follows the subject, or the whole sentence.
    words: String,
}

impl Sentence {
    /// A sentence that stands as it is.
    fn alone(rank: Rank, words: String) -> Sentence {
        Sentence {
            rank,
            kind: Kind::Alone,
            row: None,
            alike: String::new(),
            subject: String::new(),
            name: String::new(),
            count: 0,
            words,
        }
    }
}

impl ImportSet {
    /// What was read of the set, a line each: the lines the shell keeps, which it makes again after an action that
    /// changes the set, the project's copies, the language or the decimal mark.
    pub fn read_lines(&self) -> Cow<'_, [ReadLine]> {
        match &self.told {
            Some(t) if t.is_current() => Cow::Borrowed(&t.lines),
            _ => Cow::Owned(what_was_read(self)),
        }
    }
}

/// What was read of the set `shown`, a line each: a pass over all its rows, which [`ImportSet::read_lines`] keeps.
pub(super) fn what_was_read(shown: &ImportSet) -> Vec<ReadLine> {
    let set = shown.set.as_ref();
    let files = set.map_or_else(Vec::new, |s| s.file_said(strings::rule_language()));
    // What the files that hold parts gave is said once, in counts.
    let (unread, rest): (Vec<&FileLine>, Vec<&FileLine>) = (files.iter())
        .filter(|f| !matches!(f.kind, FileLineKind::Holds(n) if n > 0))
        .partition(|f| f.kind == FileLineKind::NotRead);
    let stays = project_stays(shown).into_iter();
    let rows = (set.into_iter())
        .flat_map(|set| (set.rows.iter().enumerate()).flat_map(move |(i, row)| of_row(set, row, i)));
    let counts = set.and_then(|s| files_counts(s, &files));
    said_once(
        (unread.into_iter().map(of_file))
            .chain(stays.map(|line| Sentence::alone(Rank::Notable, line)))
            .chain(rows)
            .chain(rest.into_iter().map(of_file))
            .chain(counts.map(|line| Sentence::alone(Rank::Routine, line)))
            .collect(),
    )
}

/// Of several files, how many were read and not read, how many parts they hold and how many of those repeat one read
/// before, the files counted as chosen whatever their names; `None` for a set of one file.
fn files_counts(set: &PartsSet, said: &[FileLine]) -> Option<String> {
    let chosen = set.file_count()?;
    let read = set.read_count()?;
    let parts: usize = (said.iter())
        .filter_map(|f| match f.kind {
            FileLineKind::Holds(n) => Some(n),
            _ => None,
        })
        .sum();
    let [chosen, read, not_read, parts] = [chosen, read, chosen - read, parts].map(|n| n.to_string());
    let mut line = if not_read == "0" {
        strings::format(key!("parts-set-files-hold"), &[&read, &parts])
    } else {
        strings::format(
            key!("parts-set-files-of-hold"),
            &[&read, &chosen, &not_read, &parts],
        )
    };
    let repeats = (set.rows.iter())
        .filter(|r| matches!(r.status, SetStatus::Repeats(_)))
        .count();
    if repeats > 0 {
        let said = strings::format(key!("parts-set-files-repeats"), &[&repeats.to_string()]);
        line = format!("{line} {said}");
    }
    Some(line)
}

/// What the open project's copies keep where the file says otherwise and no row of the set says it already, a sentence
/// of What was read each: a piece with a wire at a pin it would lose is the project's alone.
pub fn project_stays(shown: &ImportSet) -> Vec<String> {
    let rows: Vec<Sentence> = (shown.set.iter())
        .flat_map(|set| (set.rows.iter().enumerate()).flat_map(move |(i, row)| of_row(set, row, i)))
        .collect();
    (shown.stays.iter())
        .flat_map(|(number, lines)| lines.iter().map(move |l| (number, strings::render(l))))
        .filter(|(_, line)| !(rows.iter()).any(|r| r.words.contains(strings::without_stop(line))))
        .map(|(number, line)| strings::format(key!("parts-set-project-stays"), &[number, &line]))
        .collect()
}

/// What a row of the set says: what it is (refused with why, the same, a repeat, changed with its fields), the notes of
/// the file on its part, the cells its part does not hold, and what a new or a changed part lacks that a list or a
/// check needs.
fn of_row(set: &PartsSet, row: &SetRow, i: usize) -> Vec<Sentence> {
    let at = set.file_of(row.line);
    let line = at.map_or(row.line, |(_, n)| n).to_string();
    let numbered = strings::format(key!("parts-set-row"), &[&line]);
    // Of several files a row is named by its file, of one by its row.
    let subject = match at {
        Some((file, _)) if row.number.is_empty() => {
            strings::format(key!("parts-set-file-row"), &[file, &line])
        }
        Some((file, _)) => strings::format(key!("parts-set-file-part"), &[file, &row.number]),
        None if row.number.is_empty() => numbered.clone(),
        None => strings::format(key!("parts-set-row-part"), &[&line, &row.number]),
    };
    let name = if row.number.is_empty() {
        subject.clone()
    } else {
        row.number.clone()
    };
    let mut out = Vec::new();
    let mut say = |rank, kind, alike: String, count, words: String| {
        let subject = match kind {
            // A refused row of one file is named by its row alone.
            Kind::Refused if at.is_none() => numbered.clone(),
            _ => subject.clone(),
        };
        out.push(Sentence {
            rank,
            kind,
            row: Some(i),
            alike,
            subject,
            name: name.clone(),
            count,
            words,
        });
    };
    match &row.status {
        SetStatus::Refused(why) => {
            let why = set_refusal_words(set, why);
            say(Rank::NotTaken, Kind::Refused, why.clone(), 0, why);
        }
        SetStatus::Same => say(Rank::Routine, Kind::Same, String::new(), 0, String::new()),
        SetStatus::Repeats(of) => {
            let other = match set.file_of(*of) {
                Some((file, _)) => strings::format(key!("parts-set-repeats-file"), &[file]),
                None => strings::format(key!("parts-set-repeats-row"), &[&of.to_string()]),
            };
            say(Rank::Routine, Kind::Repeats, String::new(), 0, other);
        }
        SetStatus::Changed => {
            let mut fields: Vec<String> = row_changes(row).into_iter().map(|(w, _, _)| w).collect();
            fields.dedup();
            let fields = fields.join(", ");
            say(Rank::Routine, Kind::Changed, fields.clone(), 0, fields);
        }
        SetStatus::New => {}
    }
    for note in row.notes_said(strings::rule_language()) {
        let rank = if note.warns { Rank::Notable } else { Rank::Routine };
        match note.documents {
            Some(n) => say(rank, Kind::Documents, String::new(), n, note.said),
            None => say(rank, Kind::Note, note.alike, 0, note.said),
        }
    }
    let left = row.left_out_said(strings::rule_language());
    if !left.is_empty() {
        let words = strings::format(key!("parts-set-left-out"), &[&ew_l10n::listed(&left)]);
        say(Rank::Notable, Kind::LeftOut, words.clone(), 0, words);
    }
    if let Some(lacks) = lacks(row) {
        say(Rank::Routine, Kind::Lacks, String::new(), 0, lacks);
    }
    if row.like_unused {
        let words = strings::text(key!("parts-set-like-unused")).to_owned();
        say(Rank::Routine, Kind::LikeUnused, String::new(), 0, words);
    }
    out
}

/// What a new or a changed row's part lacks that a list or a check cannot do without (the declaration's readers that
/// refuse the part or skip it, not those that take a default or only print), in its sheet's words; `None` where it
/// lacks nothing of that. A lack of no field (a sensor plugged only until its piece is chosen) is no field the file
/// could give: its note says it (EW-IMP-210).
fn lacks(row: &SetRow) -> Option<String> {
    use ew_api::part_fields::Without;
    if !matches!(row.status, SetStatus::New | SetStatus::Changed) {
        return None;
    }
    let lacks: Vec<String> = ew_api::part_fields::lacks(row.part.as_ref()?, &row.pieces)
        .iter()
        .filter(|l| matches!(l.without, Without::Refused | Without::Skipped) && !l.fields.is_empty())
        .map(|l| strings::render(&l.text()))
        .collect();
    (!lacks.is_empty()).then(|| lacks.join(" "))
}

/// What a line about a file says.
fn of_file(f: &FileLine) -> Sentence {
    let words = format!("{}.", strings::without_stop(&strings::sentence_start(&f.said)));
    let file = f.file.clone().unwrap_or_default();
    match f.kind {
        // A file nothing was taken from (a file that holds parts is counted by [`files_counts`]).
        FileLineKind::NotRead | FileLineKind::Holds(_) => Sentence::alone(Rank::NotTaken, words),
        FileLineKind::LeftOut if file.is_empty() => Sentence::alone(Rank::Notable, words),
        // After a file's name the sentence goes on as the command wrote it.
        FileLineKind::LeftOut => Sentence {
            kind: Kind::File,
            alike: f.said.clone(),
            subject: file.clone(),
            name: file,
            ..Sentence::alone(Rank::Notable, format!("{}.", strings::without_stop(&f.said)))
        },
        // Each file whose findings are not all listed is named.
        FileLineKind::NotListed => Sentence {
            subject: file,
            ..Sentence::alone(Rank::Notable, words)
        },
    }
}

/// The lines of `said`: what two or more rows or files say alike once, with how many and which; the rest, what one row
/// says in one line; in the order a person needs to see them.
fn said_once(said: Vec<Sentence>) -> Vec<ReadLine> {
    let of = |i: usize| (said[i].row, said[i].name.as_str());
    let mut alike: BTreeMap<(Kind, &str), Vec<usize>> = BTreeMap::new();
    for (i, s) in said.iter().enumerate() {
        if s.kind != Kind::Alone {
            alike.entry((s.kind, &s.alike)).or_default().push(i);
        }
    }
    alike.retain(|_, is| is.iter().any(|&i| of(i) != of(is[0])));
    let once: BTreeSet<usize> = alike.values().flatten().copied().collect();
    let line = |is: &[usize], many: bool| {
        let these: Vec<&Sentence> = is.iter().map(|&i| &said[i]).collect();
        let rank = these.iter().map(|s| s.rank).min().unwrap_or(Rank::Routine);
        let text = if many {
            for_several(&these)
        } else {
            one_line(&these)
        };
        (rank, is[0], text)
    };
    let mut lines: Vec<(Rank, usize, String)> = (alike.values()).map(|is| line(is, true)).collect();
    let mut rows: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, s) in said.iter().enumerate().filter(|(i, _)| !once.contains(i)) {
        match s.row {
            Some(row) => rows.entry(row).or_default().push(i),
            None => lines.push(line(&[i], false)),
        }
    }
    lines.extend(rows.values().map(|is| line(is, false)));
    lines.sort_by_key(|(rank, at, _)| (*rank, *at));
    (lines.into_iter())
        .map(|(rank, _, text)| ReadLine {
            not_taken: rank == Rank::NotTaken,
            text,
        })
        .collect()
}

/// What one row says, or a sentence that stands alone, in one line: its status, its notes together, then the rest.
fn one_line(said: &[&Sentence]) -> String {
    let notes: Vec<&str> = (said.iter())
        .filter(|s| matches!(s.kind, Kind::Documents | Kind::Note))
        .map(|s| s.words.as_str())
        .collect();
    let mut notes = (!notes.is_empty()).then(|| ew_l10n::listed(&notes));
    let sentences: Vec<String> = (said.iter())
        .filter_map(|s| {
            let of = |key, words: &str| strings::format(key, &[&s.subject, words]);
            Some(match s.kind {
                Kind::Documents | Kind::Note => of(key!("parts-set-notes-line"), &notes.take()?),
                Kind::LeftOut | Kind::LikeUnused => of(key!("parts-set-notes-line"), &s.words),
                Kind::Refused => of(key!("parts-set-refused-line"), &s.words),
                Kind::Same => strings::format(key!("parts-set-same-line"), &[&s.subject]),
                Kind::Repeats => of(key!("parts-set-repeats-line"), &s.words),
                Kind::Changed => of(key!("parts-set-changed-line"), &s.words),
                Kind::Lacks => of(key!("parts-set-lacks-line"), &s.words),
                Kind::Alone | Kind::File if s.subject.is_empty() => s.words.clone(),
                Kind::Alone | Kind::File => of(key!("parts-set-file-line"), &s.words),
            })
        })
        .collect();
    sentences.join(" ")
}

/// What several rows or files say alike, once: how many and which, at most [`NAMED`] of them by name.
fn for_several(said: &[&Sentence]) -> String {
    let mut seen = BTreeSet::new();
    let entries: Vec<(&str, &str)> = (said.iter())
        .filter(|s| seen.insert((s.row, s.name.as_str())))
        .map(|s| (s.subject.as_str(), s.name.as_str()))
        .collect();
    // When two rows share one part number (repeats or conflicts from several files), show each row's subject so its
    // file is not lost.
    let mut unique = BTreeSet::new();
    let dup_name = entries.iter().any(|(_, name)| !unique.insert(*name));
    let names: Vec<&str> = entries
        .iter()
        .map(|&(subject, name)| {
            if dup_name && !subject.is_empty() {
                subject
            } else {
                name
            }
        })
        .collect();
    let n = names.len().to_string();
    let sep = if names.iter().take(NAMED).any(|n| n.contains(", ")) {
        "; "
    } else {
        ", "
    };
    let shown = names[..names.len().min(NAMED)].join(sep);
    let list = match names.len().saturating_sub(NAMED) {
        0 => shown,
        more => strings::format(key!("parts-set-and-more"), &[&shown, &more.to_string()]),
    };
    let total = said.iter().map(|s| s.count).sum::<usize>().to_string();
    let first = said[0];
    let whole = |words: &str| format!("{}.", strings::without_stop(&strings::sentence_start(words)));
    let holds = |key| strings::format(key, &[&n, &list]);
    match first.kind {
        Kind::Same => holds(key!("parts-set-same-many")),
        Kind::Repeats => holds(key!("parts-set-repeats-many")),
        Kind::Lacks => holds(key!("parts-set-lacks-many")),
        Kind::Changed => strings::format(key!("parts-set-changed-many"), &[&n, &first.words, &list]),
        Kind::Documents => strings::format(key!("parts-set-documents-many"), &[&n, &total]),
        Kind::Refused => format!(
            "{} {}",
            whole(&strings::format(key!("parts-set-cannot-import"), &[&first.words])),
            holds(key!("parts-set-holds-for"))
        ),
        Kind::Alone | Kind::Note | Kind::LeftOut | Kind::LikeUnused => {
            format!("{} {}", whole(&first.words), holds(key!("parts-set-holds-for")))
        }
        Kind::File => format!(
            "{} {}",
            whole(&first.words),
            holds(key!("parts-set-holds-for-files"))
        ),
    }
}
