// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drawing of a symbol in Parts (doc 07 §5.6): its draft, its history, what is selected and the words of its side
//! panels. The frame holds it (`Frame::symbol_editor`); what a person does with it, its actions, and where the drawing
//! opens are parts'.

use crate::{key, strings};
use ew_api::symbols::{self, SymbolDraft};
use serde_json::{Map, Value};

mod device_box;
mod drawing;
mod selection;
mod sheet;
pub use device_box::{DeviceBox, PinLine, SIDES, side_word, side_words};
pub(in crate::shell) use device_box::{from_words, names_locked};
pub use drawing::{BusDrawing, Drawing, PageDrawing, PieceDrawing};
pub use selection::{Clipboard, Item, bounds, grips, role_words};
pub(in crate::shell) use selection::{cp_texts_follow, value_of};
pub use sheet::{
    BOX, Outline, OutlineGroup, OutlineRow, RowValue, Sheet, SheetRow, Todo, trim_mm, what_kinds,
};

/// The editor's drawing tools, in the order of its bar.
pub const TOOLS: [&str; 13] = [
    "select",
    "line",
    "rectangle",
    "circle",
    "ellipse",
    "arc",
    "text",
    "cp",
    "slot",
    "anchor",
    "link",
    "polyline",
    "polygon",
];

/// The drawing grids offered, each as nanometres per steps (0.5, 1, 2 and 4 mm and QElectroTech's 10 px), the first
/// the default. Connection points keep to the symbol's connection grid whatever is chosen.
pub const GRID_STEPS: [(i64, i64); 5] = [
    (500_000, 1),
    (1_000_000, 1),
    (2_000_000, 1),
    (4_000_000, 1),
    (
        ew_units::Grid::QET_10PX.num() as i64,
        ew_units::Grid::QET_10PX.den() as i64,
    ),
];

/// The potential roles a connection point takes, in the role list's order after "None".
pub const ROLES: [&str; 13] = [
    "l1",
    "l2",
    "l3",
    "l",
    "n",
    "pe",
    "pen",
    "fe",
    "l_plus",
    "l_minus",
    "m",
    "signal",
    "undefined",
];

/// The disciplines a symbol is drawn for, in the order the editor's Discipline list offers them.
pub const DISCIPLINES: [&str; 5] = ["electrical", "pneumatic", "vacuum", "hydraulic", "bus"];

/// The editor tools that take a binding of the keymap while the editor shows (doc 16a P8): the main window's drawing
/// action whose key chooses the tool. Escape (`ui.dismiss`) returns to Select.
pub const TOOL_KEYS: [(&str, &str); 5] = [
    ("select", "ui.dismiss"),
    ("line", "tool.graphic"),
    ("rectangle", "tool.black_box"),
    ("text", "tool.text"),
    ("cp", "tool.ip"),
];

/// The page's editing keys that act on the editor's selection while the editor shows (what a person learned on
/// a page works here): the main window's action whose key it is, the editor's action, and the direction of an arrow.
pub const EDIT_KEYS: [(&str, &str, (i8, i8)); 10] = [
    ("edit.delete_selection", "symbol.delete", (0, 0)),
    ("edit.cut", "symbol.cut", (0, 0)),
    ("edit.copy", "symbol.copy", (0, 0)),
    ("edit.paste_clip", "symbol.paste", (0, 0)),
    ("edit.duplicate", "symbol.duplicate", (0, 0)),
    ("edit.select_all", "symbol.select", (0, 0)),
    ("cursor.left", "symbol.nudge", (-1, 0)),
    ("cursor.right", "symbol.nudge", (1, 0)),
    ("cursor.up", "symbol.nudge", (0, -1)),
    ("cursor.down", "symbol.nudge", (0, 1)),
];

/// The page's key that opens the canvas's context menu (Shift+F10, the menu key), which the drawing's canvas takes too
/// while the editor shows: the window draws the drawing's menu itself.
pub const MENU_KEY: &str = "ui.context_menu";

/// The files the symbol editor opens or imports, as its file picker offers them: the authoring JSON,
/// QElectroTech elements, every EPLAN format and DXF drawings (one draft per block) `symbols::open` reads.
pub const FILE_EXTENSIONS: [&str; 12] = [
    "json", "elmt", "edz", "pxf", "ema", "ems", "esl", "slk", "xml", "zip", "7z", "dxf",
];

/// Parts drawn with a symbol, read for its address and a project revision.
type DrawnParts = (
    (Option<String>, Option<u64>),
    Vec<ew_api::piece_symbols::DrawnPart>,
);

/// Editable document state. History never shares the project's undo stack.
#[derive(Debug)]
pub struct SymbolEditor {
    /// Replacement generation; the view clears transient tool state when this changes.
    pub generation: u64,
    /// Current portable document.
    pub draft: SymbolDraft,
    /// The draft as it was created, imported, exported or published; equality determines unsaved changes.
    pub(in crate::shell) saved: Option<SymbolDraft>,
    /// Whether that state was exported or published (an import or a new draft is in no library yet).
    pub(in crate::shell) stored: bool,
    /// Whether Parts shows the drawing (its Drawing tab); a drawing left is kept in hand with its history.
    pub(crate) shown: bool,
    /// What the drawing is drawn for: its strip and its next step.
    pub purpose: Drawing,
    /// The library Save saves it back to: his own that it came from; `None`, My parts.
    pub(in crate::shell) home: Option<ew_api::output::Uuid>,
    /// Why the drawing is not his to change (a symbol of the starter or of a library he cannot write): it reads as it
    /// is, with Make my own from it; `None` for his own.
    pub locked: Option<Why>,
    /// Whether What it is is still the one taken from the symbol he saved last (a new drawing's start): the short
    /// sheet says so under it.
    pub kept_what: bool,
    /// Whether a new drawing has no name of his yet: Name shows empty and To do asks for one first (its key is made
    /// from its name, so no two symbols are called "New symbol" by default).
    pub unnamed: bool,
    /// The library address the drawing was opened from (`library:<library>:<item>`), whose parts its sheet lists.
    pub opened_from: Option<String>,
    /// The card of Use it for every part with this piece…: the parts it would change, before Apply.
    pub use_for_all: Option<Vec<ew_api::piece_symbols::DrawnPart>>,
    /// Parts drawn with it as last read, with the symbol's address and the project revision it was read for: every
    /// frame of the drawing shows it, and reading it scans every part of the libraries.
    pub(in crate::shell) drawn_parts: std::cell::RefCell<Option<DrawnParts>>,
    pub(in crate::shell) undo: Vec<SymbolDraft>,
    pub(in crate::shell) redo: Vec<SymbolDraft>,
    /// Current orientation of the live preview (A–H).
    pub variant: u8,
    /// The drawing tool chosen, one of [`TOOLS`].
    pub tool: &'static str,
    /// Last operation's error, also shown under the editor controls.
    pub error: Option<Why>,
    /// The draft as last published and the published symbol's picker address (`library:<library>:<item>`).
    pub(in crate::shell) published: Option<(SymbolDraft, String)>,
    /// The text style last chosen for a text of the draft, which a new text takes.
    pub text_style: Option<String>,
    /// Other drawings recovered from the same input; selecting one is an explicit replacement.
    pub candidates: Vec<SymbolDraft>,
    /// The discipline the symbol is drawn for while it has no connection point: its page's.
    pub(in crate::shell) chosen_discipline: Option<&'static str>,
    /// What is selected in the drawing, in the order it was selected: the outline's rows, the drawing and Properties
    /// show the same things.
    pub selection: Vec<Item>,
    /// The drawing grid lines, shapes, texts and link points snap to: an index into [`GRID_STEPS`]. The person's
    /// choice, kept from one drawing to the next (`Settings::symbol_drawing_grid`).
    pub grid: usize,
    /// Whether the drawing tools snap to the drawing grid (off: to 0.01 mm; `Settings::symbol_snap`).
    pub snap: bool,
    /// Counts the changes of the draft, so the window reads what it measured of the drawing again.
    pub revision: u64,
    /// Search filter typed in the Drawing tab's "Function" selector (`symbol.what_filter`).
    pub what_filter: String,
    /// Last starter function key the draft used (preserved across auto-fork so `symbol.reset_pins` can restore it).
    pub standard_what: Option<String>,
    /// A part's device box, arranged in the drawing's place; the symbol draft waits under it.
    pub(in crate::shell) device_box: Option<DeviceBox>,
}

/// The key a draft takes from its name while the user has given it none: `user.` and the name's letters and digits
/// in lower case, every other run of characters one hyphen (`New symbol` gives `user.new-symbol`).
pub(in crate::shell) fn key_of_name(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.chars().take(100).collect();
    let slug = slug.trim_end_matches('-');
    format!("user.{}", if slug.is_empty() { "symbol" } else { slug })
}

/// Whether the draft's key is the one its name gives, in a draft that no library holds yet: such a key follows the
/// name and gives way to a free one when the library holds it for another symbol.
pub(in crate::shell) fn key_from_name(draft: &SymbolDraft) -> bool {
    draft.identity.is_none() && draft.key == key_of_name(&name_words(&draft.symbol.name))
}

impl SymbolEditor {
    pub(in crate::shell) fn new(mut draft: SymbolDraft) -> Self {
        // A person names a symbol; its key is made from the name, never asked for.
        if draft.key.is_empty() && draft.identity.is_none() {
            draft.key = key_of_name(&name_words(&draft.symbol.name));
        }
        let standard_what = draft
            .function_ref
            .as_ref()
            .and_then(ew_api::symbols::starter_function_key)
            .map(str::to_owned);
        Self {
            generation: 0,
            draft: draft.clone(),
            saved: Some(draft.clone()),
            stored: false,
            shown: true,
            purpose: Drawing::Symbol,
            home: None,
            locked: None,
            kept_what: false,
            unnamed: false,
            opened_from: None,
            use_for_all: None,
            drawn_parts: std::cell::RefCell::new(None),
            undo: Vec::new(),
            redo: Vec::new(),
            variant: 0,
            tool: TOOLS[0],
            error: None,
            published: None,
            text_style: None,
            candidates: Vec::new(),
            chosen_discipline: None,
            selection: Vec::new(),
            grid: 0,
            snap: true,
            revision: 0,
            what_filter: String::new(),
            standard_what,
            device_box: None,
        }
    }

    /// Filtered choices for the Drawing tab's "Function" selector (`symbol.what_filter`).
    pub fn what_choices(&self) -> Vec<crate::shell::what_picker::WhatChoice> {
        crate::shell::what_picker::filter_choices(&self.what_filter, true)
    }

    /// The starter function key to reset pins back to when auto-forked to an owned function.
    pub fn standard_what(&self) -> Option<String> {
        if let Some(k) = &self.standard_what {
            return Some(k.clone());
        }
        let kind_val = serde_json::to_value(&self.draft.function.contact_kind).ok()?;
        let kind_str = kind_val.as_str()?;
        let cat_str = self.draft.function.category.0.as_str();
        let count = self.draft.function.cps.len();
        let candidates: Vec<_> = ew_api::part_pieces::symbol_kinds()
            .into_iter()
            .filter(|k| k.contact_kind == kind_str && k.category == cat_str)
            .collect();
        candidates
            .iter()
            .find(|k| ew_api::symbols::starter_function(k.key).is_some_and(|d| d.cps.len() == count))
            .or_else(|| candidates.first())
            .map(|k| k.key.to_owned())
    }

    /// The line under What it is of a symbol of its own whose function has pin numbers of its own (doc 07 §5.6): "NO
    /// contact, with its own pin numbers (1, 2). This symbol is not used for the NO contact of a part.", and the link
    /// that gives it the starter function's again ("Use 13, 14 again", `symbol.reset_pins`); `None` where its pins
    /// are the starter function's or it has none to go back to.
    pub fn own_pins_line(&self) -> Option<(String, String)> {
        if !self.can_reset_pins() {
            return None;
        }
        let def = ew_api::symbols::starter_function(&self.standard_what()?)?;
        let standard: Vec<String> = def.cps.iter().map(|c| c.designation.to_string()).collect();
        let own: Vec<String> = (self.draft.function.cps.iter())
            .map(|c| c.designation.to_string())
            .collect();
        if own == standard {
            return None;
        }
        let kind = self.what_words();
        Some((
            strings::format(
                key!("symbol-own-pins-line"),
                &[&kind, &own.join(", "), &strings::in_sentence(&kind)],
            ),
            strings::format(key!("symbol-use-pins-again"), &[&standard.join(", ")]),
        ))
    }

    /// Whether "Reset to standard pins" is available for the current symbol draft.
    pub fn can_reset_pins(&self) -> bool {
        self.draft.function_ref.is_none()
            && !matches!(self.purpose, Drawing::Piece(_) | Drawing::BusSymbol(_))
            && self.standard_what().is_some()
    }

    /// Whether the editor holds work: a draft with something drawn, with unsaved changes, or one of a library.
    pub fn in_hand(&self) -> bool {
        self.dirty()
            || self.stored
            || !self.draft.symbol.graphics.is_empty()
            || !self.draft.symbol.cps.is_empty()
    }

    /// The discipline the symbol is drawn for (one of [`DISCIPLINES`]): the one most of its function's pins have (the
    /// first met among equals), else the one chosen last, else electrical.
    pub fn discipline(&self) -> &'static str {
        let mut counts = [0_usize; DISCIPLINES.len()];
        for pin in self.draft.function.cps.iter() {
            let word = serde_json::to_value(&pin.discipline).ok();
            if let Some(i) = DISCIPLINES
                .iter()
                .position(|d| word.as_ref().and_then(Value::as_str) == Some(*d))
            {
                counts[i] += 1;
            }
        }
        let most = counts.iter().copied().max().unwrap_or(0);
        if most == 0 {
            return self.chosen_discipline.unwrap_or(DISCIPLINES[0]);
        }
        let first = self.draft.function.cps.iter().find_map(|pin| {
            let word = serde_json::to_value(&pin.discipline).ok()?;
            let i = DISCIPLINES.iter().position(|d| word.as_str() == Some(*d))?;
            (counts[i] == most).then_some(DISCIPLINES[i])
        });
        first.unwrap_or(DISCIPLINES[0])
    }
    /// Whether the draft differs from its last saved state: a new, forked or imported draft is not, until edited.
    pub fn dirty(&self) -> bool {
        self.saved.as_ref() != Some(&self.draft) || self.device_box.as_ref().is_some_and(DeviceBox::dirty)
    }
    /// Whether the draft, unchanged, was exported or published; an unedited new or imported draft is in no library.
    pub fn stored(&self) -> bool {
        self.stored && !self.dirty()
    }
    /// The key of the words naming the draft's state: unsaved changes, saved, or not saved yet.
    pub fn state_key(&self) -> strings::Key<'static> {
        if let Some(b) = &self.device_box {
            return if b.dirty() {
                key!("symbol-dirty")
            } else if b.draft.new {
                key!("symbol-not-saved")
            } else {
                key!("symbol-saved")
            };
        }
        if self.dirty() {
            key!("symbol-dirty")
        } else if self.stored || self.locked.is_some() {
            key!("symbol-saved")
        } else {
            key!("symbol-not-saved")
        }
    }
    /// The picker address of the published symbol when the draft is saved to a library and unchanged since:
    /// Place on a new page with its grid places it; otherwise the offer is Test on a new page.
    pub fn published(&self) -> Option<&str> {
        self.published
            .as_ref()
            .filter(|(draft, _)| *draft == self.draft)
            .map(|(_, address)| address.as_str())
    }
    /// Whether editor undo is available.
    pub fn can_undo(&self) -> bool {
        match &self.device_box {
            Some(b) => b.can_step(false),
            None => !self.undo.is_empty(),
        }
    }
    /// Whether editor redo is available.
    pub fn can_redo(&self) -> bool {
        match &self.device_box {
            Some(b) => b.can_step(true),
            None => !self.redo.is_empty(),
        }
    }
    pub(in crate::shell) fn replace(&mut self, mut draft: SymbolDraft) {
        // A key made from the name follows a new name; a key left empty is made from the name again.
        if draft.identity.is_none()
            && (draft.key.is_empty() || (draft.key == self.draft.key && key_from_name(&self.draft)))
        {
            draft.key = key_of_name(&name_words(&draft.symbol.name));
        }
        if self.draft == draft {
            return;
        }
        if let Some(k) = draft
            .function_ref
            .as_ref()
            .and_then(ew_api::symbols::starter_function_key)
        {
            self.standard_what = Some(k.to_owned());
        } else if self.draft.function_ref.is_some()
            && let Some(k) = self.what().filter(|w| w != BOX)
        {
            self.standard_what = Some(k);
        }
        self.undo.push(std::mem::replace(&mut self.draft, draft));
        // Bounded document history; a document is at most 4 MiB.
        if self.undo.len() > 16 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.error = None;
        self.revision = self.revision.wrapping_add(1);
        self.prune_selection();
    }
}

/// The name of `draft`'s symbol in the window's language.
pub fn display_name(draft: &SymbolDraft) -> String {
    name_words(&draft.symbol.name)
}

/// A text style's name in the window's words, as the Text styles page names it (`ew_derive::text::text_style_name`); a
/// project's own style by its key, so that two of them stay apart in the choice.
pub fn text_style_words(key: &str) -> String {
    let name = |key: &str| ew_api::checks::messages::text_style_name(key, strings::rule_language());
    let words = name(key);
    if words == name("") && !key.starts_with("qet.") {
        key.to_owned()
    } else {
        words
    }
}

/// The words of a symbol's name in the window's language (the dialog's and the scratch page's titles), else its
/// English text, else its first.
pub(crate) fn name_words(name: &symbols::MlText) -> String {
    let language = strings::locale().split('-').next().unwrap_or("en");
    match name.view() {
        symbols::MlTextView::Neutral(s) => s.to_owned(),
        symbols::MlTextView::Langs(map) => map
            .iter()
            .find(|(k, _)| k.as_str() == language)
            .or_else(|| map.iter().find(|(k, _)| k.as_str() == "en"))
            .or_else(|| map.iter().next())
            .map(|(_, v)| v.to_string())
            .unwrap_or_default(),
    }
}

pub(in crate::shell) fn words(key: strings::Key<'static>) -> String {
    strings::text(key).to_owned()
}

/// Why an action of the drawing did nothing, or why the drawing is not his to change: a text by key, worded where it
/// is read, so the line under the drawing, its note and the greyed entries of its menu follow a language switch.
pub type Why = ew_api::Text;

/// The [`Why`] of `key` with the values `args`, which no language changes (a name, a key, a number as typed).
pub(in crate::shell) fn why(key: strings::Key<'static>, args: &[&str]) -> Why {
    strings::keyed(
        key,
        args.iter()
            .map(|a| ew_api::TextArg::Plain((*a).to_owned()))
            .collect(),
    )
}

/// A message that is not the window's own (a parser's, the system's, a failure worded where it happened) as a
/// [`Why`]: it reads as it is in every language.
pub(in crate::shell) fn as_it_reads(message: impl std::fmt::Display) -> Why {
    ew_api::Text::bare(message.to_string())
}

/// A draft whose own document lacks a member it always has: in words, never the member's name.
pub(in crate::shell) fn damaged() -> Why {
    why(key!("symbol-draft-damaged"), &[])
}

pub(in crate::shell) fn text<'a>(p: &'a Map<String, Value>, key: &str) -> &'a str {
    p.get(key).and_then(Value::as_str).unwrap_or("")
}

/// The coordinate `name` of `p` in nanometres: a number of millimetres, or a length typed as every typed length is
/// read (`read_mm`), within a kilometre of the origin.
pub(in crate::shell) fn nm(p: &Map<String, Value>, name: &str) -> Result<i64, Why> {
    const LIMIT_NM: f64 = 1_000_000.0 * 1_000_000.0;
    let value = match p.get(name) {
        // A symbol is no project's: what is typed for it goes by the window's decimal mark.
        Some(Value::String(typed)) => {
            match ew_api::output::read_mm(typed, Some(strings::LengthOf::Library.comma())) {
                Ok(nm) => Some(nm as f64),
                Err(ew_api::output::TypedRefusal::TwoWays(why)) => return Err(why),
                Err(_) => None,
            }
        }
        v => v.and_then(Value::as_f64).map(|mm| mm * 1_000_000.0),
    }
    .ok_or_else(|| why(key!("symbol-coordinate-required"), &[]))?;
    if !value.is_finite() || value.abs() > LIMIT_NM {
        return Err(why(key!("symbol-geometry-limit"), &[]));
    }
    Ok(value.round() as i64)
}

/// A symbol error in the window's words: an invalid draft's issues one per line, a refusal of the reader in its
/// words, a taken key named, a reader's or the system's own message by the reason alone.
pub(in crate::shell) fn symbol_error(e: symbols::Error) -> Why {
    match e {
        symbols::Error::Invalid(issues) => ew_api::Text::bare(strings::joined(
            issues
                .iter()
                .map(|i| ew_api::TextArg::Text(issue_why(i)))
                .collect(),
            "\n",
        )),
        // A pointer in it is a place in the person's own symbol file, shown as it is: `text_words` names members of a
        // command's parameters, and a symbol's `slots` is no PLC's.
        symbols::Error::Refused(t) => t,
        symbols::Error::KeyTaken { key, function } => why(
            if function {
                key!("symbol-function-key-taken")
            } else {
                key!("symbol-key-taken")
            },
            &[&key],
        ),
        symbols::Error::Library(e) => library_error(&e),
        // What the bound counts and the most it takes, as every reader's limit is worded.
        symbols::Error::Limit { what, max } => strings::keyed(
            key!("symbol-over-limit"),
            vec![ew_api::TextArg::Text(symbols::limit_text(what, max))],
        ),
        // Why the text is no JSON, with its line and column or the member it names.
        symbols::Error::Schema(e) => strings::keyed(
            key!("symbol-input-not-json"),
            vec![ew_api::TextArg::Text(ew_api::schema_error_text(&e))],
        ),
        symbols::Error::Input(_) => why(key!("symbol-input-unreadable"), &[]),
    }
}

/// An issue of an invalid draft by its code with its detail; a code the window has no words for, its detail as it
/// reads.
pub(in crate::shell) fn issue_why(issue: &symbols::Issue) -> Why {
    match strings::static_key(issue.code) {
        Some(key) => why(key, &[&issue.detail]),
        None => as_it_reads(&issue.detail),
    }
}

/// A library error in helpful, localised sentences saying what failed and what to do.
pub(in crate::shell) fn library_error(e: &ew_api::library::LibraryError) -> Why {
    use ew_api::library::{DocumentError, LibraryError};
    let version = |key, args: &[&String]| {
        let the_symbol = ew_api::TextArg::Text(key!("symbol-the-symbol").into());
        let args = args.iter().map(|a| ew_api::TextArg::Plain((*a).clone()));
        strings::keyed(key, std::iter::once(the_symbol).chain(args).collect())
    };
    match e {
        LibraryError::ReadOnly => why(key!("symbol-library-read-only"), &[]),
        LibraryError::NotFound => why(key!("symbol-library-not-found"), &[]),
        LibraryError::Locked { holder, host, .. } => why(key!("symbol-library-locked"), &[holder, host]),
        LibraryError::Stale { holder, host, .. } => why(key!("symbol-library-stale"), &[holder, host]),
        LibraryError::Immutable { version: v, .. } => version(key!("symbol-version-taken"), &[v]),
        LibraryError::Downgrade { version: v, held, .. } => version(key!("symbol-version-older"), &[v, held]),
        LibraryError::Document(DocumentError::UnsupportedFormat { name }) => {
            why(key!("symbol-library-document-format"), &[name])
        }
        LibraryError::Document(DocumentError::TooLarge { name, len, limit }) => strings::keyed(
            key!("symbol-library-document-too-large"),
            vec![
                ew_api::TextArg::Plain(name.clone()),
                ew_api::TextArg::Measured(ew_api::library::document_mb(*len)),
                ew_api::TextArg::Measured(ew_api::library::document_mb(*limit)),
            ],
        ),
        LibraryError::Document(DocumentError::TooManyPixels {
            name,
            width,
            height,
            limit,
        }) => strings::keyed(
            key!("symbol-library-document-too-many-pixels"),
            vec![
                ew_api::TextArg::Plain(name.clone()),
                ew_api::TextArg::Count(u64::from(*width)),
                ew_api::TextArg::Count(u64::from(*height)),
                ew_api::TextArg::Count(*limit),
                ew_api::TextArg::Count(u64::from(u16::MAX)),
            ],
        ),
        LibraryError::Format(e) => library_format_error(e),
        LibraryError::Index(_) => why(key!("symbol-library-index"), &[]),
        LibraryError::Io(_) => why(key!("symbol-library-io"), &[]),
    }
}

/// Why a library or a document in it cannot be used, by its typed reason ([`ew_api::library::FormatError`]): a
/// reader's message underneath (a damaged file's hash or line) stays with the command line, the reason is said.
fn library_format_error(e: &ew_api::library::FormatError) -> Why {
    use ew_api::library::FormatError as F;
    match e {
        F::UnknownKind => why(key!("symbol-library-format-kind"), &[]),
        F::NoIdentity => why(key!("symbol-library-format-identity"), &[]),
        F::OtherLibrary { .. } => why(key!("symbol-library-format-other"), &[]),
        F::Invalid { error, .. } => strings::keyed(
            key!("symbol-library-format-invalid"),
            vec![ew_api::TextArg::Text(ew_api::schema_error_text(error))],
        ),
        F::Record(_) => why(key!("symbol-library-format-record"), &[]),
        F::Twice(_) => why(key!("symbol-library-format-twice"), &[]),
        F::Manifest(_) => why(key!("symbol-library-format-manifest"), &[]),
        F::ManifestOtherLibrary => why(key!("symbol-library-format-manifest-other"), &[]),
        F::Shard(_) => why(key!("symbol-library-format-shard"), &[]),
        F::Damaged(_) => why(key!("symbol-library-format-damaged"), &[]),
        F::Untyped(_) => why(key!("symbol-library-format-untyped"), &[]),
        F::Key(key) => why(key!("symbol-library-format-key"), &[key]),
        F::NameLicence => why(key!("symbol-library-format-name"), &[]),
        // The folder by its name: a path is never a user text.
        F::NotEmpty(dir) => why(
            key!("symbol-library-format-not-empty"),
            &[&dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()],
        ),
    }
}

pub(in crate::shell) fn edit_error(e: symbols::Error) -> Why {
    match e {
        symbols::Error::Input(_) | symbols::Error::Schema(_) => why(key!("symbol-change-invalid"), &[]),
        symbols::Error::Refused(t) if !t.key().starts_with("symbol-") => {
            why(key!("symbol-change-invalid"), &[])
        }
        e => symbol_error(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_api::library::{FormatError, LibraryError};

    /// A library that cannot be used says why, by its typed reason, in both languages: a key it cannot have and a
    /// folder that is not empty (each read "its format is damaged"), the folder by its name alone.
    #[test]
    fn a_library_format_error_says_its_reason_in_both_languages() {
        let key = LibraryError::Format(FormatError::Key("My Parts".into()));
        let folder = LibraryError::Format(FormatError::NotEmpty(std::path::Path::new("x").join("mine")));
        let words = |locale| {
            strings::set_locale(locale);
            [
                strings::render(&library_error(&key)),
                strings::render(&library_error(&folder)),
            ]
        };
        let (english, dutch) = (words("en"), words("nl"));
        strings::set_locale("en");
        assert_eq!(
            english,
            [
                "“My Parts” is not a valid library key. Use 1 to 64 characters: a to z, 0 to 9, the full stop, the underscore and the hyphen.",
                "The folder “mine” is not empty. Choose an empty folder for the new library."
            ]
        );
        assert_eq!(
            dutch,
            [
                "“My Parts” is geen geldige bibliotheeksleutel. Gebruik 1 tot 64 tekens: a tot z, 0 tot 9, de punt, het liggende streepje en het koppelteken.",
                "De map “mine” is niet leeg. Kies een lege map voor de nieuwe bibliotheek."
            ]
        );

        // Major 3 reproduction: refused part document files carry their reason in both English and Dutch
        // (with decimal comma in Dutch), never "A file of the library is damaged".
        let root = ew_testdir::Tmp::new("ew-vm-doc-err");
        let tiers = ew_api::library::LibraryTiers::under(
            &root.join("data"),
            &root.join("cache"),
            Vec::new(),
            Vec::new(),
        );
        let mut reg = ew_api::library::Registry::open(&tiers).unwrap();
        let lib = reg
            .create(&tiers.user.join("mine.ewlib"), "mine", "My parts", "CC0-1.0")
            .unwrap();
        let bad_fmt = reg
            .write_with_files(
                lib,
                &[],
                &[ew_api::library::DocumentFile {
                    name: "notes.docx",
                    bytes: b"PK\x03\x04not a pdf",
                }],
            )
            .unwrap_err();
        let mut big_png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x00\x04\x00\x00\x00\x04\x08\x06\x00\x00\x00\x00\x00\x00\x00".to_vec();
        big_png.resize(16 * 1024 * 1024 + 1, 0);
        let too_big = reg
            .write_with_files(
                lib,
                &[],
                &[ew_api::library::DocumentFile {
                    name: "photo.png",
                    bytes: &big_png,
                }],
            )
            .unwrap_err();
        let doc_words = |locale| {
            strings::set_locale(locale);
            [
                strings::render(&library_error(&bad_fmt)),
                strings::render(&library_error(&too_big)),
            ]
        };
        let (doc_en, doc_nl) = (doc_words("en"), doc_words("nl"));
        strings::set_locale("en");
        assert_eq!(
            doc_en,
            [
                "notes.docx is not a PDF, PNG or JPEG file, so it cannot be added.",
                "photo.png is 16.1 MB. A document can be 16 MB at most."
            ]
        );
        assert_eq!(
            doc_nl,
            [
                "notes.docx is geen PDF-, PNG- of JPEG-bestand en kan daarom niet worden toegevoegd.",
                "photo.png is 16,1 MB. Een document mag ten hoogste 16 MB zijn."
            ]
        );

        // Typed ValueCause refusals from `Registry::write` -> `LibDocument::validate` carry their EN/NL
        // sentences rather than falling back to "this value could not be read".
        let zero = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
        let item = "00000000-0000-0000-0000-000000000001";
        let maker = "00000000-0000-0000-0000-000000000002";
        let bad_url_doc = symbols::schema::LibDocument::from_value(serde_json::json!({
            "$k": "part",
            "id": item,
            "library_id": lib.to_string(),
            "item_id": item,
            "version": "1.0.0",
            "sha256": zero,
            "manufacturer": {"library": lib.to_string(), "item": maker, "version_req": "^1"},
            "part_number": "EW-VM-URL",
            "documents": [{"title": "Bad", "url": "file:///etc/passwd"}]
        }))
        .unwrap();
        let bad_url = reg.write(lib, &[bad_url_doc]).unwrap_err();
        let mut bad_src_doc = symbols::schema::LibDocument::from_value(serde_json::json!({
            "$k": "part",
            "id": item,
            "library_id": lib.to_string(),
            "item_id": item,
            "version": "1.0.0",
            "sha256": zero,
            "manufacturer": {"library": lib.to_string(), "item": maker, "version_req": "^1"},
            "part_number": "EW-VM-SRC",
            "documents": [{"title": "Neither", "url": "https://example.invalid/ok"}]
        }))
        .unwrap();
        if let symbols::schema::LibDocument::Part(copy) = &mut bad_src_doc {
            copy.item.documents[0].url = None;
        }
        let bad_src = reg.write(lib, &[bad_src_doc]).unwrap_err();
        let cause_words = |locale| {
            strings::set_locale(locale);
            [
                strings::render(&library_error(&bad_url)),
                strings::render(&library_error(&bad_src)),
            ]
        };
        let (cause_en, cause_nl) = (cause_words("en"), cause_words("nl"));
        strings::set_locale("en");
        assert!(
            cause_en[0].contains("a web address starts with http:// or https://"),
            "{cause_en:?}"
        );
        assert!(
            cause_en[1].contains("a document needs either a file or a web address, not both"),
            "{cause_en:?}"
        );
        assert!(
            cause_nl[0].contains("een webadres begint met http:// of https://"),
            "{cause_nl:?}"
        );
        assert!(
            cause_nl[1].contains("een document heeft een bestand of een webadres nodig, niet beide"),
            "{cause_nl:?}"
        );
    }
}
