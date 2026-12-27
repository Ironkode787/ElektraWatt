// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell's clipboard: one text value, what it holds, and the text the window
//! puts on the system clipboard.
//!
//! **Headless** runs have no system clipboard: the shell keeps the text. `clipboard.text` sets it as an
//! external copy would; `edit.copy`, `edit.cut` and `edit.copy_tags` write it; `edit.paste_clip` reads it. **In the
//! window** the same actions run: a copy also leaves its text in [`ClipboardState::take_outbox`], which the window
//! hands to egui's `Context::copy_text`, and a paste event's text arrives as `edit.paste_clip`'s `text`.
//!
//! **A cut** removes nothing: beside the text the clipboard keeps what was cut ([`Cut`]), until other text arrives or
//! Escape ends it, and a paste moves those things while they stand where they were cut (doc 06 §3.6).
//!
//! **Record IDs.** A fragment is data, not machine text: the clipboard keeps it with its real UUIDs (another instance
//! or a later session pastes it), `clipboard.text` takes it as given (its `text` is not an alias parameter), and
//! neither the transcript's `clipboard` member nor the describe line prints it, only its kind and counts.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ew_api::Session;
use ew_api::output::Uuid;

use crate::key;
use crate::strings::Key;

/// What the clipboard holds (the transcript's `clipboard` member).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ClipKind {
    /// A project fragment (`#ew-fragment v1`), with its record and library-copy line counts.
    Fragment {
        /// The record lines.
        records: usize,
        /// The library-copy lines.
        copies: usize,
    },
    /// Any other text, with its line count.
    Text {
        /// The lines.
        lines: usize,
    },
}

/// What a cut holds until it is pasted.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cut {
    /// The project cut from, by its place on disk.
    pub project: PathBuf,
    /// The page cut from.
    pub page: Uuid,
    /// The things cut, each with where it stood ([`Session::standing`]), the symbols first.
    pub things: Vec<(Uuid, (i64, i64))>,
    /// How many of them are symbols.
    pub symbols: usize,
    /// The anchor of the block on that page (page nm), a grid point, which its paste floats by.
    pub anchor: (i64, i64),
    /// The things' rectangles relative to the anchor, and which of them are free texts and graphics.
    pub ghost: Vec<[i64; 4]>,
    /// As [`ew_api::window::ParsedFragment::free`].
    pub free: Vec<usize>,
}

impl Cut {
    /// What was cut in words ("3 symbols", "2 symbols and 1 other item").
    pub fn words(&self) -> String {
        crate::tools::counts_words((self.symbols, 0, self.things.len() - self.symbols))
    }

    /// Whether every thing cut still stands on the page and at the place it was cut from, in the project at `project`:
    /// then a paste is its move, and the page outlines it; else a paste is a copy.
    pub fn stands(&self, project: &Path, session: &Session) -> bool {
        self.project == project
            && (self.things.iter()).all(|(id, at)| session.standing(*id) == Some((self.page, *at)))
    }
}

/// The shell's clipboard.
#[derive(Clone, Debug, Default)]
pub struct ClipboardState {
    /// The text, `None` while empty.
    text: Option<String>,
    /// What the text holds.
    kind: Option<ClipKind>,
    /// The connections the copy that wrote the fragment dropped (0 for a text from elsewhere).
    dropped: usize,
    /// What the copy that wrote the fragment left behind, by kind ([`ew_api::window::CopiedFragment::skipped`]).
    skipped: Vec<(String, usize)>,
    /// The cut that wrote the text, until Escape ends it.
    cut: Option<Arc<Cut>>,
    /// The text the window puts on the system clipboard at the end of the frame.
    outbox: Option<String>,
}

/// What `text` holds, without parsing it (the transcript reads this every step, so it costs no `parse_fragment` call):
/// a fragment when its first line is the fragment header, its records the lines after the header line that are not
/// `$lib` or `$node` lines; else plain text with its line count.
pub fn classify(text: &str) -> ClipKind {
    let mut lines = text.lines();
    if lines.next() == Some(ew_api::window::FRAGMENT_HEADER) {
        let body: Vec<&str> = lines.skip(1).filter(|l| !l.trim().is_empty()).collect();
        let copies = body.iter().filter(|l| l.starts_with("{\"$lib\"")).count();
        let nodes = body.iter().filter(|l| l.starts_with("{\"$node\"")).count();
        ClipKind::Fragment {
            records: body.len() - copies - nodes,
            copies,
        }
    } else {
        ClipKind::Text {
            lines: text.lines().count(),
        }
    }
}

impl ClipboardState {
    /// The text, `None` while empty.
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// What the clipboard holds, `None` while empty.
    pub fn kind(&self) -> Option<&ClipKind> {
        self.kind.as_ref()
    }

    /// The connections the copy of the fragment dropped.
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    /// What the copy of the fragment left behind, by kind.
    pub fn skipped(&self) -> &[(String, usize)] {
        &self.skipped
    }

    /// Keeps what the copy of the fragment just set left behind.
    pub(crate) fn keep_skipped(&mut self, skipped: Vec<(String, usize)>) {
        self.skipped = skipped;
    }

    /// The cut that wrote the text.
    pub fn cut(&self) -> Option<&Arc<Cut>> {
        self.cut.as_ref()
    }

    /// Keeps the cut that wrote the text just set.
    pub(crate) fn keep_cut(&mut self, cut: Cut) {
        self.cut = Some(Arc::new(cut));
    }

    /// Ends the cut, if one is held: its text stays, for a paste of a copy.
    pub(crate) fn end_cut(&mut self) -> bool {
        self.cut.take().is_some()
    }

    /// Sets the text: `kind` when the caller knows it (a copy), else classified; `to_system` when the window should put
    /// it on the system clipboard. What a copy left behind, and a cut, are kept after it.
    pub(crate) fn set(&mut self, text: String, kind: Option<ClipKind>, dropped: usize, to_system: bool) {
        self.kind = Some(kind.unwrap_or_else(|| classify(&text)));
        self.dropped = dropped;
        self.skipped = Vec::new();
        self.cut = None;
        if to_system {
            self.outbox = Some(text.clone());
        }
        self.text = Some(text);
    }

    /// The text the window puts on the system clipboard, once.
    pub fn take_outbox(&mut self) -> Option<String> {
        self.outbox.take()
    }

    /// The describe line: `clipboard fragment records <n> copies <n>`, `clipboard text lines <n>` or
    /// `clipboard none`.
    pub fn describe_line(&self) -> String {
        match &self.kind {
            None => "clipboard none".to_owned(),
            Some(ClipKind::Fragment { records, copies }) => {
                format!("clipboard fragment records {records} copies {copies}")
            }
            Some(ClipKind::Text { lines }) => format!("clipboard text lines {lines}"),
        }
    }
}

/// The keyed text of what a copy left behind ("Not copied: 1 bond, 2 bridges."); `None` where it left nothing.
pub(crate) fn not_copied_text(skipped: &[(String, usize)]) -> Option<ew_api::Text> {
    let items: Vec<ew_api::TextArg> = skipped
        .iter()
        .map(|(kind, n)| {
            let key = match kind.as_str() {
                "bond" => crate::count_key!("not-copied-bonds"),
                "bridge" => crate::count_key!("not-copied-bridges"),
                "cable" => crate::count_key!("not-copied-cables"),
                "image" => crate::count_key!("not-copied-images"),
                "wire_marker" => crate::count_key!("not-copied-annotations"),
                _ => crate::count_key!("label-paste-other"),
            };
            ew_api::TextArg::Text(crate::strings::counted(key, *n, Vec::new()))
        })
        .collect();
    (!items.is_empty()).then(|| {
        crate::strings::keyed(
            key!("toast-not-copied"),
            vec![crate::strings::joined(items, ", ")],
        )
    })
}

/// The sentence of what a copy left behind, in words ("Not copied: 1 bond, 2 bridges."); `None` where it left nothing.
pub(crate) fn not_copied_words(skipped: &[(String, usize)]) -> Option<String> {
    not_copied_text(skipped).map(|t| crate::strings::render(&t))
}

/// The reason key of a copy refusal.
pub fn copy_refusal(e: ew_api::window::CopyError) -> Key<'static> {
    match e {
        ew_api::window::CopyError::Empty => key!("reason-nothing-selected"),
        ew_api::window::CopyError::NotOnePage => key!("reason-copy-pages"),
        ew_api::window::CopyError::Generated => key!("reason-copy-generated"),
    }
}

/// A fragment's error in the window's language.
pub fn fragment_words(e: &ew_api::window::FragmentError) -> String {
    crate::shell::tools::rejected_words(&e.text())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_counts_records_and_copies_and_text_lines() {
        let f = "#ew-fragment v1\n{\"$fragment\":{}}\n{\"$k\":\"device\"}\n{\"$k\":\"function\"}\n{\"$lib\":{}}\n{\"$node\":{}}\n";
        assert_eq!(
            classify(f),
            ClipKind::Fragment {
                records: 2,
                copies: 1
            }
        );
        assert_eq!(classify("-101F1\nF55\nS51\n"), ClipKind::Text { lines: 3 });
        assert_eq!(classify(""), ClipKind::Text { lines: 0 });
    }

    #[test]
    fn what_a_copy_leaves_behind_reads_in_both_languages() {
        let left = [("bond".to_owned(), 1), ("bridge".to_owned(), 2)];
        assert_eq!(
            not_copied_words(&left).as_deref(),
            Some("Not copied: 1 bond, 2 bridges.")
        );
        assert!(crate::strings::set_locale("nl"));
        assert_eq!(
            not_copied_words(&left).as_deref(),
            Some("Niet gekopieerd: 1 potentiaalverbinding, 2 bruggen.")
        );
        assert!(crate::strings::set_locale("en"));
        assert_eq!(not_copied_words(&[]), None);
    }

    #[test]
    fn the_outbox_is_taken_once() {
        let mut c = ClipboardState::default();
        c.set("a".into(), None, 0, true);
        assert_eq!(c.take_outbox().as_deref(), Some("a"));
        assert_eq!(c.take_outbox(), None);
        assert_eq!(c.text(), Some("a"));
        assert_eq!(c.describe_line(), "clipboard text lines 1");
    }
}
