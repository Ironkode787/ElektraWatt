// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inline preview card of the property grid and of the windows that open one (the find pane's replace, Parts,
//! a renumbering, an arrangement, a table import, a paste, a macro): what it shows, the edit it keeps and its columns.

use ew_api::commands::{RenumberDevices, RenumberPages, TargetRef};
use ew_api::output::Uuid;
use ew_api::{AnyCommand, MacroConflict};

use super::*;
use crate::navigators::table::GestureKindText as _;
use crate::shell::CardOrigin;

/// An edit compiled into a command, kept with the card so that a stale card can be checked and rebuilt.
#[derive(Clone, PartialEq, Debug)]
pub struct PendingEdit {
    /// The row's key.
    pub row: String,
    /// The section's kind.
    pub kind: String,
    /// The targets (UUID text), ascending.
    pub targets: Vec<String>,
    /// The route the command takes.
    pub route: EditRoute,
    /// The row's path below the settable member (`parts[0].qty`), or the member itself.
    pub path: String,
    /// The new value of the edited leaf (`None` for a whole-member value).
    pub leaf: Option<Value>,
    /// The settable member's value on every target when the edit began (`None`: absent or varies).
    pub base: Option<Value>,
    /// The command.
    pub command: AnyCommand,
    /// The text as typed (kept on a refusal).
    pub typed: String,
    /// The row's label by key, for the toast: worded when Apply says what it did.
    pub label: ew_api::Text,
}

/// The command of a card that holds no command: a gesture whose cells all refuse, a choice the person makes before there
/// is a command (the paste of a fragment that carries another version of a held copy). No name and no members; its
/// preview is a refusal, so it is never run.
pub(crate) fn no_command() -> AnyCommand {
    AnyCommand {
        name: String::new(),
        params: Value::Null,
    }
}

impl PendingEdit {
    /// The `command` that a host action built, not an edit of a row: no row, kind, path, targets, base or typed text,
    /// read-only by its route.
    pub fn for_command(command: AnyCommand) -> PendingEdit {
        PendingEdit {
            row: String::new(),
            kind: String::new(),
            route: EditRoute::ReadOnly(FieldReadOnly::NoCommand),
            path: String::new(),
            targets: Vec::new(),
            leaf: None,
            base: None,
            command,
            typed: String::new(),
            label: ew_api::Text::bare(""),
        }
    }
}

/// What a Renumber wires card shows (doc 08 §5.4): its scope and tick, the lines that say what the person may not know
/// (a release behind the project, the scheme by potential) and its lead.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WiresCard {
    /// `selection`, `page` or `project`.
    pub scope: &'static str,
    /// The connections of the selected wires; empty without a selection.
    pub selected: Vec<ew_api::output::Uuid>,
    /// The page on show: its ID and its folio.
    pub page: Option<(ew_api::output::Uuid, String)>,
    /// Whether the numbers typed by hand are renumbered too.
    pub include_frozen: bool,
    /// The lines over the lists, one notice each.
    pub lines: Vec<ew_api::Text>,
    /// "3 of 11 wire numbers change, 8 stay · with them 3 rows of the wire list · 6 wire markers in the cabinet change";
    /// `None` while the plan's counts are not read.
    pub lead: Option<ew_api::Text>,
}

impl WiresCard {
    /// The card's scope chooser and its tick (a row picks the scope, the tick the numbers typed by hand; each plans the
    /// card again with `wires.renumber`).
    pub fn columns(&self) -> CardColumns {
        let row = |scope: &'static str, words: String, can: bool| CardGroupRow {
            id: None,
            cells: vec![words],
            note: None,
            picked: self.scope == scope,
            action: can.then(|| {
                (
                    "wires.renumber",
                    serde_json::json!({ "scope": scope, "include_frozen": self.include_frozen }),
                )
            }),
        };
        let page = self.page.as_ref().map(|(_, f)| f.as_str()).unwrap_or_default();
        CardColumns(vec![vec![CardGroup {
            heading: strings::text(key!("wires-renumber-scope")).to_owned(),
            count: None,
            rows: vec![
                row(
                    "selection",
                    strings::text(key!("wires-renumber-selection")).to_owned(),
                    !self.selected.is_empty(),
                ),
                row(
                    "page",
                    strings::format(key!("wires-renumber-page"), &[page]),
                    self.page.is_some(),
                ),
                row(
                    "project",
                    strings::text(key!("wires-renumber-project")).to_owned(),
                    true,
                ),
            ],
            tick: Some(CardTick {
                words: strings::text(key!("wires-renumber-typed")).to_owned(),
                on: self.include_frozen,
                action: "wires.renumber",
                param: "include_frozen",
            }),
        }]])
    }
}

/// What the card of a delete of pages offers beside the delete: the devices it leaves without a drawing on any
/// schematic page, and the tick that deletes them too, off by default, as `page.delete` takes `delete_devices`. Apply
/// commits the one `edit.delete`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PageDeleteCard {
    /// What Delete was asked for, without the devices.
    pub targets: Vec<TargetRef>,
    /// The devices the tick deletes, by ID and tag, `true` for one that also stands in a cabinet.
    pub devices: Vec<(Uuid, String, bool)>,
    /// A line for each device left without a drawing that the delete cannot take, naming what still needs it.
    pub stays: Vec<ew_api::Text>,
    /// Whether the tick deletes them too.
    pub delete_devices: bool,
}

impl PageDeleteCard {
    /// The devices' tags, as the card names them.
    pub(crate) fn names(&self) -> String {
        let tags: Vec<String> = (self.devices.iter())
            .map(|(_, tag, in_cabinet)| match in_cabinet {
                true => strings::format(key!("preview-card-in-cabinet"), &[tag.as_str()]),
                false => tag.clone(),
            })
            .collect();
        tags.join(", ")
    }

    /// The devices and the tick that deletes them with their pages.
    pub fn columns(&self) -> CardColumns {
        let row = |words: String| CardGroupRow {
            id: None,
            cells: vec![words],
            note: None,
            picked: false,
            action: None,
        };
        let named = (!self.devices.is_empty()).then(|| self.names());
        let stays = self.stays.iter().map(strings::render);
        CardColumns(vec![vec![CardGroup {
            heading: strings::text(key!("preview-card-only-here")).to_owned(),
            count: Some(self.devices.len() + self.stays.len()),
            rows: named.into_iter().chain(stays).map(row).collect(),
            tick: (!self.devices.is_empty()).then(|| CardTick {
                words: strings::format_count(
                    crate::count_key!("preview-card-only-here-delete"),
                    self.devices.len(),
                ),
                on: self.delete_devices,
                action: "navigator.delete",
                param: "delete_devices",
            }),
        }]])
    }
}

/// What an Arrange and route card shows (docs/design/06a-drafting.md §7.3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArrangeCard {
    /// The folio of the page it arranges.
    pub folio: String,
    /// The selection it arranges (symbols and wires by ID); empty: the page.
    pub scope: Vec<ew_api::output::Uuid>,
    /// "Arrange and route: folio 102. 14 symbols move, 3 of them across the sheet; 9 wires are routed. Nothing has
    /// changed yet."
    pub lead: ew_api::Text,
    /// The page's figures now, in words.
    pub now: ew_api::Text,
    /// The page's figures as the plan would leave it, in words.
    pub then: ew_api::Text,
    /// The symbols that move (the far moves first), then those unticked.
    pub parts: Vec<ArrangeRow>,
    /// The wires drawn by the person that get a new route, then those unticked.
    pub wires: Vec<ArrangeRow>,
    /// What is left as it is: the symbols kept in place and those without room.
    pub left: Vec<ArrangeRow>,
    /// One sentence per wire left without a way, with what is in it, and per net wired against its symbols' order.
    pub ways: Vec<ew_api::Text>,
    /// Each moved symbol's body where it stands and where it goes, in page nm.
    pub shifts: Vec<([i64; 4], [i64; 4])>,
    /// How many symbols move.
    pub moved: usize,
    /// How many wires the plan routes.
    pub routed: usize,
}

/// One row of an Arrange and route card.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArrangeRow {
    /// The symbol or wire.
    pub id: ew_api::output::Uuid,
    /// Its name: a symbol's tag, a wire by its ends in words.
    pub name: ew_api::Text,
    /// What happens to it ("6 steps right, 31 steps up", "kept in place").
    pub words: ew_api::Text,
    /// Whether the row is ticked (a row of what is left as it is is never).
    pub ticked: bool,
    /// A symbol kept in place: the row shows the pin.
    pub kept: bool,
}

/// What a table import card shows and commits.
#[derive(Clone, PartialEq, Debug)]
pub struct TableImportCard {
    /// The file's base name (`strips.xlsx`).
    pub source: String,
    /// The file read against the project: the cells, the findings, the missing rows and the command.
    pub import: ew_api::output::TableImport,
    /// The file's bytes, which the switch "Use the file values" reads again.
    pub bytes: std::sync::Arc<Vec<u8>>,
    /// Whether a cell changed in both takes the file's value (the switch).
    pub take_file: bool,
}

// The import holds its command's parameters as JSON, which has no NaN: equality is total.
impl Eq for TableImportCard {}

impl TableImportCard {
    /// Whether the file changes nothing it could apply (no command): its Apply is disabled.
    pub fn nothing_to_import(&self) -> bool {
        self.import.command.is_none()
    }

    /// The card's counts line: "5 cells changed, 0 cells kept, 1 conflict: the project's value is kept, …", each count
    /// with its noun; a file that matches the project says so in one sentence.
    pub fn counts_line(&self) -> String {
        let c = self.import.counts();
        if self.nothing_to_import() && c.kept + c.conflicts + c.refused + c.unknown + c.missing == 0 {
            return strings::text(key!("table-import-nothing")).to_owned();
        }
        let conflicts = match (c.conflicts, self.take_file) {
            (0, _) => strings::format(key!("table-import-conflicts"), &["0"]),
            (1, false) => strings::text(key!("table-import-conflict-kept")).to_owned(),
            (n, false) => strings::format(key!("table-import-conflicts-kept"), &[&n.to_string()]),
            (1, true) => strings::text(key!("table-import-conflict-taken")).to_owned(),
            (n, true) => strings::format(key!("table-import-conflicts-taken"), &[&n.to_string()]),
        };
        strings::format(
            key!("table-import-counts"),
            &[
                &strings::format_count(count_key!("table-import-changed"), c.changed),
                &strings::format_count(count_key!("table-import-kept"), c.kept),
                &conflicts,
                &strings::format_count(count_key!("table-import-refused"), c.refused),
                &strings::format_count(count_key!("table-import-unknown"), c.unknown),
                &strings::format_count(count_key!("table-import-missing"), c.missing),
            ],
        )
    }

    /// The column of `cell` in the window's language, as the navigator's table heads it; a report's column, which the
    /// window does not round-trip, by the file's label.
    pub fn column_words(&self, cell: &ew_api::output::ImportCell) -> String {
        ew_api::output::column_heading(&self.import.table, &cell.column)
            .map_or_else(|| cell.column_label.clone(), |heading| strings::render(&heading))
    }

    /// One cell's line of the per-cell list: `-X1031:1 · Function text · "Valve" → "Valve 1" · Apply takes the
    /// file's value` (what Apply will do), with the reason of a read-only or refused cell.
    pub fn cell_line(&self, cell: &ew_api::output::ImportCell) -> String {
        use ew_api::output::CellOutcome;
        let outcome = match cell.outcome {
            CellOutcome::Applied => key!("table-import-cell-applied"),
            CellOutcome::Conflict { taken: true } => key!("table-import-cell-conflict-taken"),
            CellOutcome::Kept => key!("table-import-cell-kept"),
            CellOutcome::Conflict { taken: false } => key!("table-import-cell-conflict"),
            CellOutcome::ReadOnly => key!("table-import-cell-read-only"),
            CellOutcome::Refused => key!("table-import-cell-refused"),
        };
        let outcome = match &cell.reason {
            Some(reason) => format!("{} ({})", strings::text(outcome), strings::render(reason)),
            None => strings::text(outcome).to_owned(),
        };
        strings::format(
            key!("table-import-cell"),
            &[
                &cell.row_label,
                &self.column_words(cell),
                &cell.ew,
                &cell.file,
                &outcome,
            ],
        )
    }
}

/// What the paste choice card shows and keeps.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PasteChoice {
    /// The clipboard text of the pending paste.
    pub text: String,
    /// The connections the copy dropped (the paste tool's label).
    pub dropped: usize,
    /// Each copy in another version: its title, the project's version, the pasted version and the class word
    /// (`patch`, `minor`, `major`) of the change from the pasted version to the project's.
    pub conflicts: Vec<PasteConflict>,
    /// Why Use the project's copy is disabled (`reason-paste-adapt-major`); `None`: enabled.
    pub adapt: Option<Key<'static>>,
    /// Why Update the project's copy is disabled (`reason-paste-update-older`); `None`: enabled.
    pub update: Option<Key<'static>>,
}

/// One copy of the paste choice card.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PasteConflict {
    /// The copy ID.
    pub copy: ew_api::output::Uuid,
    /// The copy's printed name (`FX-MCB-1PN (Fixture)`).
    pub title: String,
    /// The project's version.
    pub held: String,
    /// The pasted version.
    pub pasted: String,
    /// The class word: `patch`, `minor` or `major`.
    pub class: &'static str,
}

impl PasteChoice {
    /// The copies the paste carries in another version, by their printed names (`FX-MCB-1PN (Fixture), …`): what the
    /// refusal and the HUD's prompt name.
    pub fn copies_named(&self) -> String {
        let titles: Vec<&str> = self.conflicts.iter().map(|c| c.title.as_str()).collect();
        titles.join(", ")
    }

    /// Why the paste waits: the copies are named, so the card's refusal, the paste's outcome and the outcome of Apply
    /// on this card say the same sentence (a key alone would show its placeholder).
    pub fn refusal(&self) -> ew_api::Text {
        strings::keyed(
            key!("reason-paste-versions"),
            vec![ew_api::TextArg::Plain(self.copies_named())],
        )
    }

    /// The card's line of one choice (`adapt` or `update`): `choice <word> enabled`, or `choice <word> disabled:
    /// "<reason>"`.
    pub fn choice_line(word: &str, reason: Option<Key<'static>>) -> String {
        match reason {
            None => format!("choice {word} enabled"),
            Some(key) => format!("choice {word} disabled: \"{}\"", strings::text(key)),
        }
    }

    /// The card's text of one conflict (`FX-MCB-1PN (Fixture): this project 1.1.0, pasted 1.0.0, a data change`): the
    /// change size in words, the describe line keeps the class word.
    pub fn conflict_text(c: &PasteConflict) -> String {
        let size = match c.class {
            "major" => strings::text(key!("paste-class-major")),
            "minor" => strings::text(key!("paste-class-minor")),
            _ => strings::text(key!("paste-class-patch")),
        };
        strings::format(key!("paste-conflict"), &[&c.title, &c.held, &c.pasted, size])
    }
}

/// What a part card shows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PartCard {
    /// The card's title: the part's number (`5SY4204-7`), what a Save of several parts counts, or the cabinet a card
    /// changes. A name is [`Text::bare`](ew_api::Text::bare).
    pub title: ew_api::Text,
    /// The members that change: (the member's word, the value before, the value after), the values as the sheet shows
    /// them; each a text by key where it holds words of ours (a yes or no, a choice, a unit, a count), a name or a number
    /// as it is.
    pub fields: Vec<(ew_api::Text, ew_api::Text, ew_api::Text)>,
    /// The members of the project's copy that the Save replaces though the sheet did not show its value, as
    /// [`PartCard::fields`], which leaves them out (doc 07 §5.8).
    pub replaces: Vec<(ew_api::Text, ew_api::Text, ew_api::Text)>,
    /// The tags of the devices that use the copy.
    pub devices: Vec<String>,
    /// Each device whose pins take other names on its pages, by its tag, with its line: the pins, the wires on them
    /// that stay connected and the pages its cross-references follow on.
    pub pins: Vec<(String, ew_api::Text)>,
    /// The component BOM's rows that go.
    pub removed: Vec<ew_api::Text>,
    /// The component BOM's rows that come.
    pub added: Vec<ew_api::Text>,
    /// The component BOM's rows that change: each one's columns that differ.
    pub changed: Vec<ew_api::Text>,
    /// The sockets a bus line ends at that the change takes away (`-3K2:P8`).
    pub lost: Vec<String>,
    /// The devices the change draws otherwise, each in words, then why one is still drawn as before.
    pub drawn: Vec<ew_api::Text>,
    /// The drawn boxes and bus symbols the change draws anew, each in words ("-201A3 on page 105").
    pub boxes: Vec<ew_api::Text>,
    /// What the change does on the layout where a device's size or mounting changes (what moves or leaves its place),
    /// then where the rail cannot make room, marked: each a sentence of the command's preview.
    pub cabinet: (Vec<ew_api::Text>, Vec<ew_api::Text>),
    /// Whether Save asks only to say what stays, a cabinet's sizes (doc 12 §2.8) or a piece in use (doc 14 §5.2.3 rule 8), or what the
    /// sheet did not show ([`PartCard::replaces`]): nothing of the devices changes, so its question and its yes say Save, not Save and change.
    pub keeps_only: bool,
    /// The parts only in this project that the Save keeps in My parts with it, by maker and number: Apply writes them
    /// and moves their uses in this project to them.
    pub kept: Vec<String>,
    /// The pieces that stay as something is attached to a pin they would lose (`ew_api::UpdatePlan::stays`), then
    /// the added parts already on the devices that stay though the part no longer names them under Goes with it,
    /// each a sentence with how many devices carry it (`ew_api::UpdatePlan::added_kept`).
    pub stays: Vec<ew_api::Text>,
    /// The parts of his own a Save writes into My parts at Apply, by number, in the order they were selected; empty
    /// for a card that writes no part of his (a part only in this project corrected, a cabinet changed).
    pub saves: Vec<String>,
    /// Those of [`PartCard::saves`] whose copy in this project changes with them.
    pub held: Vec<String>,
    /// Why the project refuses the change, in words that name the device, the pin and the wire (a pin that goes
    /// while a wire is on it): Save's question says it in the error colour and its button stands greyed; nothing is
    /// written (doc 07 §5.4). The session's error as it is, which [`PartCard::blocked_words`] words where it is shown.
    pub blocked: Option<ew_api::CmdError>,
}

impl PartCard {
    /// The card `title` that changes nothing.
    pub(crate) fn of(title: ew_api::Text) -> PartCard {
        PartCard {
            title,
            fields: Vec::new(),
            replaces: Vec::new(),
            devices: Vec::new(),
            pins: Vec::new(),
            removed: Vec::new(),
            added: Vec::new(),
            changed: Vec::new(),
            lost: Vec::new(),
            drawn: Vec::new(),
            boxes: Vec::new(),
            cabinet: (Vec::new(), Vec::new()),
            keeps_only: false,
            kept: Vec::new(),
            stays: Vec::new(),
            saves: Vec::new(),
            held: Vec::new(),
            blocked: None,
        }
    }

    /// The project's refusal of a Save's change as Save's question says it ([`PartCard::blocked`]): the command's words in
    /// the window's language, a sentence that starts with a capital; `None` where the project takes the change.
    pub fn blocked_words(&self) -> Option<String> {
        self.blocked.as_ref().map(|e| {
            let words = crate::shell::tools::command_error_words(e);
            let mut chars = words.chars();
            chars
                .next()
                .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
        })
    }
}

/// What a macro card inserts and the conflicts it lists.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MacroInsert {
    /// The Macros navigator's row key of the macro.
    pub key: String,
    /// The macro's name.
    pub name: String,
    /// The target page (its page UUID).
    pub page: ew_api::output::Uuid,
    /// The anchor on the page, nm.
    pub at: (i64, i64),
    /// The instance ID the shell minted (`Session::next_macro_instance`).
    pub instance: ew_api::output::Uuid,
    /// The value set chosen, `None` for the defaults.
    pub value_set: Option<String>,
    /// The macro's value sets.
    pub value_sets: Vec<String>,
    /// The variables' ad-hoc value fields, in the macro's order.
    pub fields: Vec<MacroField>,
    /// The conflicts as the session lists them, the refusals first (`Session::macro_conflicts`);
    /// [`MacroInsert::conflict_lines`] words them where they are drawn.
    pub conflicts: Vec<ew_api::MacroConflict>,
}

impl MacroInsert {
    /// The conflicts in the window's language, the refusals first: worded where they are drawn, so an open card follows
    /// a language switch.
    pub fn conflict_lines(&self) -> Vec<String> {
        conflict_words(&self.conflicts)
    }
}

/// The conflicts of a macro card in words, the refusals first, each on a row of its own: a prevent rule's finding as a
/// command's text on its own row is worded ([`row_words`](crate::shell::tools::row_words)).
fn conflict_words(conflicts: &[MacroConflict]) -> Vec<String> {
    let mut refused = Vec::new();
    let mut other = Vec::new();
    for c in conflicts {
        match c {
            MacroConflict::Refused { text, .. } => refused.push(crate::shell::tools::row_words(text)),
            MacroConflict::Tag(t) => other.push(strings::format(key!("macro-conflict-tag"), &[t])),
            MacroConflict::Pairs { name, with } => other.push(strings::format_counted(
                crate::count_key!("macro-conflict-pairs"),
                *with,
                &[name],
            )),
            MacroConflict::Address(a) => other.push(strings::format(key!("macro-conflict-address"), &[a])),
            MacroConflict::ProcessTag(t) => {
                other.push(strings::format(key!("macro-conflict-process-tag"), &[t]))
            }
        }
    }
    refused.extend(other);
    refused
}

/// One variable's ad-hoc value field on a macro card: a typed value is a literal of `macro.insert`, which wins
/// over the value set and the default.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MacroField {
    /// The variable's name.
    pub name: String,
    /// The variable type's word (`text`, `number`, `bool`, `tag_counter`, …).
    pub ty: String,
    /// What the variable takes without a typed value: the chosen value set's value, else the default; empty for none. A
    /// text slots' words are keyed, worded where the field is drawn.
    pub placeholder: ew_api::Text,
    /// The typed value, empty for none.
    pub value: String,
    /// The command's refusal of the typed value, by key ([`MacroField::reason`] words it); `None` when it is taken.
    pub(crate) error: Option<ew_api::Text>,
}

impl MacroField {
    /// The command's refusal of the typed value in the window's language, worded when the field is drawn, so an open
    /// card follows a language switch; `None` when the value is taken.
    pub fn reason(&self) -> Option<String> {
        self.error.as_ref().map(crate::shell::tools::rejected_words)
    }
}

/// A card's groups in columns (doc 16a §6.9): the groups of a column one under the other, the columns side by side where
/// the card is wide enough for them, else one under the other. The layout a card declares for its groups, which the
/// window draws for every card that has one.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct CardColumns(pub Vec<Vec<CardGroup>>);

/// One group of a card's rows: its heading with its count, its rows, and a tick under them.
#[derive(Clone, PartialEq, Debug)]
pub struct CardGroup {
    /// The heading ("Lengths"); empty for a group of a tick alone.
    pub heading: String,
    /// The count beside the heading.
    pub count: Option<usize>,
    /// The rows.
    pub rows: Vec<CardGroupRow>,
    /// A tick under the rows.
    pub tick: Option<CardTick>,
}

/// One row of a [`CardGroup`]: its cells (the last stands at the right), a line under it in the secondary colour,
/// whether it is the row picked, and the action a click on it runs.
#[derive(Clone, PartialEq, Debug)]
pub struct CardGroupRow {
    /// What the row is of (a wire), which a pointer over it names.
    pub id: Option<ew_api::output::Uuid>,
    /// The cells.
    pub cells: Vec<String>,
    /// The line under it.
    pub note: Option<String>,
    /// Whether it is the row picked.
    pub picked: bool,
    /// The action a click runs, with its parameters.
    pub action: Option<(&'static str, Value)>,
}

/// A tick of a card: its words, whether it is on, and the action that sets it (`{<param>: bool}`).
#[derive(Clone, PartialEq, Debug)]
pub struct CardTick {
    /// Its words.
    pub words: String,
    /// Whether it is on.
    pub on: bool,
    /// The action.
    pub action: &'static str,
    /// The parameter the action takes the tick's state as.
    pub param: &'static str,
}

impl CardColumns {
    /// Every group, column by column.
    pub fn groups(&self) -> impl Iterator<Item = &CardGroup> {
        self.0.iter().flatten()
    }
}

/// The inline preview card.
#[derive(Debug)]
pub struct Card {
    /// The preview.
    pub preview: PreviewState,
    /// The edit it shows.
    pub edit: PendingEdit,
    /// The number of targets.
    pub targets: usize,
    /// The number of changed records (a replace: the number of replaced hits).
    pub changes: usize,
    /// Why the card opened (`reason-identifiers`).
    pub reason: Key<'static>,
    /// Where it was opened.
    pub origin: CardOrigin,
    /// A delete of pages that draw devices no other page draws; `None` for every other card.
    pub page_delete: Option<Box<PageDeleteCard>>,
}

impl Card {
    /// Whether the card leads with its Tags list: a renumber's, whose change is the tags, wherever it opened (a
    /// renumber dialog, the quick fix "Renumber the newer device").
    pub fn tags_first(&self) -> bool {
        [RenumberDevices::NAME, RenumberPages::NAME].contains(&self.edit.command.name.as_str())
    }

    /// What the card's title names (`Preview: <it>`): the command's title, but for a route card the button that opened
    /// it, Route (the window check's C3), and for a table card the gesture ("Paste", "Fill down"): the command it runs
    /// is the same few for every gesture, and a gesture that cannot run has none.
    pub fn command(&self) -> std::borrow::Cow<'_, str> {
        use std::borrow::Cow::{Borrowed, Owned};
        match &self.origin {
            CardOrigin::Route { .. } => Borrowed(strings::text(key!("action-layout-route"))),
            CardOrigin::Cabinet(origin) => Borrowed(
                origin
                    .command()
                    .unwrap_or_else(|| strings::command_title(&self.preview.name)),
            ),
            CardOrigin::Wires(_) => Borrowed(strings::text(key!("wires-renumber-title"))),
            CardOrigin::Table { gesture } => Owned(strings::sentence_start(gesture.kind.word()).into_owned()),
            CardOrigin::Bulk {
                title: Some(title), ..
            } => Borrowed(strings::text(*title)),
            _ => Borrowed(strings::command_title(&self.preview.name)),
        }
    }

    /// The lead line of a failed card (doc 16a P3, words not IDs) and the rule code that may follow it
    /// in secondary text; `None` while the preview stands. A macro card leads with a sentence that says what blocks
    /// the apply and how many conflicts its list shows (the list is the detail, so the lead never repeats a row); a
    /// table card, whose gesture cannot run, with its reason alone; the other cards keep `card-failed` with the
    /// command's message.
    pub fn failed_lead(&self) -> Option<FailedLead> {
        let refusal = self.preview.result.as_ref().err()?;
        let message = refusal.sentence(&self.preview.command);
        // The paste choice card leads with what it asks; its rows and choices are the detail.
        if matches!(self.origin, CardOrigin::PasteVersions(_)) {
            return Some(FailedLead {
                text: strings::text(key!("card-paste-versions-title")).to_owned(),
                rule: None,
            });
        }
        // A gesture of a table that cannot run is refused, not failed: its reason, as the sentence it is; so is a column
        // of the Drive card that cannot be drawn (doc 11 §7.1 rule 15).
        if matches!(self.origin, CardOrigin::Table { .. } | CardOrigin::Fluid(_)) {
            return Some(FailedLead {
                text: strings::sentence_start(&message).into_owned(),
                rule: None,
            });
        }
        let Some(m) = self.origin.macro_insert() else {
            return Some(FailedLead {
                text: strings::format(key!("card-failed"), &[&message]),
                rule: None,
            });
        };
        // A typed value the command did not take leads in words naming its variable; the reason is under the
        // field.
        if let Some(f) = m.fields.iter().find(|f| f.error.is_some()) {
            return Some(FailedLead {
                text: strings::format(key!("macro-failed-value"), &[&f.name]),
                rule: None,
            });
        }
        let text = match m.conflicts.len() {
            0 => strings::format(key!("macro-failed-other"), &[&message]),
            n => strings::format_count(crate::count_key!("macro-failed"), n),
        };
        Some(FailedLead {
            text,
            rule: refusal.rule().map(str::to_owned),
        })
    }
}

/// The lead line of a failed card ([`Card::failed_lead`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FailedLead {
    /// The sentence.
    pub text: String,
    /// The rule code of the refusal (`EW-CORE-052`), shown after the sentence in secondary text; `None` without one.
    pub rule: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A refused conflict is a command's text, lower-case to stand after a title; on the card's row of its own it starts
    /// with a capital in either language, as the shell's own conflicts do.
    #[test]
    fn a_refused_conflict_on_its_row_starts_with_a_capital() {
        let refused = MacroConflict::Refused {
            rule: "EW-CORE-052".into(),
            text: strings::keyed(key!("refusal-words-wire"), vec!["101.8".into()]),
        };
        for (language, row) in [("en", "Wire 101.8"), ("nl", "Draad 101.8")] {
            assert!(strings::set_locale(language));
            assert_eq!(conflict_words(std::slice::from_ref(&refused)), [row]);
        }
        assert!(strings::set_locale("en"));
    }

    #[test]
    fn refusals_come_first_in_words() {
        let words = conflict_words(&[
            MacroConflict::Pairs {
                name: "L-1".into(),
                with: 2,
            },
            MacroConflict::Refused {
                rule: "EW-CORE-052".into(),
                text: ew_api::Text::bare("a second source"),
            },
            MacroConflict::Pairs {
                name: "N-1".into(),
                with: 1,
            },
        ]);
        assert_eq!(words[0], "A second source");
        assert!(words[1].contains("L-1") && words[1].contains('2'), "{words:?}");
        assert!(words[2].contains("N-1"), "{words:?}");
    }

    /// A bulk card takes the command title its origin names (valve positions wrapped with plugs in `FixAll`), and an
    /// untitled bulk card keeps its own command's title even when that command is `FixAll`.
    #[test]
    fn a_bulk_card_uses_its_own_title_rather_than_assuming_every_fix_all_is_valve_positions() {
        use crate::tools::{PreviewRefusal, Refusal};
        use ew_api::commands::FixAll;
        let card = |title: Option<Key<'static>>| Card {
            preview: PreviewState {
                base_rev: 0,
                command: Value::Null,
                name: FixAll::NAME.to_owned(),
                result: Err(PreviewRefusal(Refusal::Shell(ew_api::Text::bare("")))),
                derived: Default::default(),
            },
            edit: PendingEdit::for_command(no_command()),
            targets: 0,
            changes: 0,
            reason: key!("reason-bulk"),
            origin: CardOrigin::Bulk {
                rows: Vec::new(),
                lead: None,
                made: None,
                title,
            },
            page_delete: None,
        };
        assert_eq!(
            card(Some(key!("command-valve-set_positions"))).command(),
            strings::text(key!("command-valve-set_positions"))
        );
        assert_eq!(card(None).command(), strings::command_title(FixAll::NAME));
        assert_ne!(
            card(None).command(),
            strings::text(key!("command-valve-set_positions"))
        );
    }
}
