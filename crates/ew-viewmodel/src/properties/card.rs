// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inline preview card of the property grid and of the windows that open one (the find pane's replace, Parts,
//! a renumbering, an arrangement, a table import, a paste, a macro): what it shows, the edit it keeps and its columns.

use super::*;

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
    pub name: String,
    /// Its parameters.
    pub params: Value,
    /// The text as typed (kept on a refusal).
    pub typed: String,
    /// The row's label, for the toast.
    pub label: String,
}

impl PendingEdit {
    /// The command `name` with `params` that a host action built, not an edit of a row: no row, kind, path, targets,
    /// base or typed text, read-only by its route.
    pub fn for_command(name: &str, params: Value) -> PendingEdit {
        PendingEdit {
            row: String::new(),
            kind: String::new(),
            route: EditRoute::ReadOnly(FieldReadOnly::NoCommand),
            path: String::new(),
            targets: Vec::new(),
            leaf: None,
            base: None,
            name: name.to_owned(),
            params,
            typed: String::new(),
            label: String::new(),
        }
    }
}

/// Where a card was opened: the property grid, the find pane's replace, or the parts table import (the transcript's
/// `origin`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CardOrigin {
    /// An edit of the property grid.
    Properties,
    /// A replace of the find pane: the query whose hits it writes, so that a stale card runs it again.
    Find {
        /// The query.
        query: crate::find::FindQuery,
        /// The number of hits the replace writes.
        hits: usize,
    },
    /// The Pages navigator's reorder (`pages.reorder`): the card in the Pages pane, with the preview's folio
    /// changes `"<old> → <new>"` in position order.
    Reorder {
        /// The notices of `page.reorder`'s preview.
        notices: Vec<String>,
    },
    /// A finding's quick fix (`messages.fix`): the card in the Messages pane, always previewed.
    QuickFix {
        /// The rule ID of the finding.
        rule: String,
    },
    /// The card of a `Bulk` command a dialog built: Page, Renumber pages… (`page.renumber`) and Tools, Renumber
    /// devices… (`numbering.renumber`); its targets and changes are the number of entity changes. Draw ▸ Bond's
    /// `bond.create` (FT row 7 of the G-PP triage) uses the same card with its own reason. Move to page's card says in
    /// `rows`, one line each in the tab's notices, what the move leaves on the page (the selected texts and boxes), and
    /// in `lead` what moves where; Update library's says in `rows` what changes, each part's lines under its name.
    Bulk {
        /// What the command leaves as it stands, or what it changes, one notice each.
        rows: Vec<crate::preview::PreviewNotice>,
        /// What the command does, which the summary leads with, then what its count of items is made of.
        lead: Option<String>,
        /// What the card's title names in place of the command's title ("Move layout space" for the
        /// `layout.space.edit` that moves a layout space); `None`: the command's.
        title: Option<Key<'static>>,
    },
    /// A gesture of a navigator's table: the card in the navigator's pane, with the gesture's cells, so that
    /// `table.resolve` and `table.drop` rebuild the command and a stale card retargets its rows.
    Table {
        /// The gesture, with its title.
        gesture: crate::navigators::table::TableGesture,
    },
    /// A macro's insertion from the Macros navigator (`macro.insert`, FR-MAC-005): the card in the Preview tab
    /// with the conflicts the user decides on before Apply; a refused preview (a prevent rule) still shows them.
    Macro(Box<MacroInsert>),
    /// The sheet's Save (`part.edit_copy`): the card in the Preview tab with the field diff, the devices
    /// that use the copy, the BOM rows that change and, for a fork, the fork note.
    Part(Box<PartCard>),
    /// The paste choice: a paste whose fragment carries another version of a held library copy; the card in
    /// the Preview tab lists the copies and offers Use the project's copy and Update the project's copy (`paste.resolve`).
    /// It previews nothing: its result is the refusal, so Apply stays blocked.
    PasteVersions(Box<PasteChoice>),
    /// The `library.update` card that "Update the project's copy" opens from the pasted fragment's documents:
    /// after its Apply commits, the shell arms the pending paste of `text` again (two commands, two undo steps).
    PasteUpdate {
        /// The clipboard text of the pending paste.
        text: String,
    },
    /// A table round trip's file read against a navigator's table (`navigator.import_table`): the card in the Preview tab with the counts and the per-cell list; Apply commits the import's one
    /// `fields.set_many`.
    TableImport(Box<TableImportCard>),
    /// Arrange and route (`layout.arrange`, docs/design/06a-drafting.md §7.3): the card in the Preview tab with the plan's
    /// rows; Apply commits the plan's `layout.apply`.
    Arrange(Box<ArrangeCard>),
    /// Route (`layout.route`) over routes a person drew: the card in the Preview tab with the plan's
    /// lead line and one row per connection left unrouted; Apply commits the plan's `layout.apply`.
    Route {
        /// "Route 3 wires on folio 101: 2 routed, 1 not routed."
        lead: String,
        /// One row per connection left unrouted, with its reason.
        rows: Vec<String>,
        /// The page in words (`folio 101`), for the toast.
        page: String,
        /// How many wires the plan routes.
        routed: usize,
    },
    /// Route on a panel page (`layout.route`, doc 12 §12.5): the card of a cabinet's plan in the Preview tab; Apply
    /// commits its one `layout.route`.
    Cabinet(Box<crate::shell::cabinet::CabinetCard>),
    /// Renumber wires… (`numbering.renumber_wires`, doc 08 §5.4): the card in the Preview tab with its scope and tick,
    /// which plan it again, its lines and its lead; Apply commits the one renumber.
    Wires(Box<WiresCard>),
    /// Page ▸ Copy pages… (`page.copy`, doc 06 §3.6): the card in the Preview tab with its lead line and what the copy
    /// leaves out or continues, one line each in the tab's notices; Apply commits the one `page.copy`.
    PageCopy {
        /// "Copy 3 pages."
        lead: String,
        /// The devices drawn also on pages not copied, the frozen tags cleared, the names whose points continue.
        rows: Vec<String>,
        /// The bus devices of the copy, whose copies need a bus line and an address of their own (the toast after Apply
        /// says so too).
        bus: Vec<String>,
    },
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
    pub lines: Vec<String>,
    /// "3 of 11 numbers change, 8 stay · with them 3 rows of the wire list and 6 wire markers".
    pub lead: String,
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

/// What an Arrange and route card shows (docs/design/06a-drafting.md §7.3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArrangeCard {
    /// The folio of the page it arranges.
    pub folio: String,
    /// The page in words (`folio 102`), for the toast.
    pub page: String,
    /// The selection it arranges (symbols and wires by ID); empty: the page.
    pub scope: Vec<ew_api::output::Uuid>,
    /// "Arrange and route: folio 102. 14 symbols move, 3 of them across the sheet; 9 wires are routed. Nothing has
    /// changed yet."
    pub lead: String,
    /// The page's figures now, in words.
    pub now: String,
    /// The page's figures as the plan would leave it, in words.
    pub then: String,
    /// The symbols that move (the far moves first), then those unticked.
    pub parts: Vec<ArrangeRow>,
    /// The wires drawn by the person that get a new route, then those unticked.
    pub wires: Vec<ArrangeRow>,
    /// What is left as it is: the symbols kept in place and those without room.
    pub left: Vec<ArrangeRow>,
    /// One sentence per wire left without a way, with what is in it, and per net wired against its symbols' order.
    pub ways: Vec<String>,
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
    /// Its name: a symbol's tag, a wire by its ends.
    pub name: String,
    /// What happens to it, in words ("6 steps right, 31 steps up", "kept in place").
    pub words: String,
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
    /// The file's bytes, which the switch "Take the file's values" reads again.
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

    /// One cell's line of the per-cell list: `-X1031:1 · Function text · "Valve" → "Valve 1" · Apply takes the
    /// file's value` (what Apply will do), with the reason of a read-only or refused cell.
    pub fn cell_line(cell: &ew_api::output::ImportCell) -> String {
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
            Some(reason) => format!("{}: {reason}", strings::text(outcome)),
            None => strings::text(outcome).to_owned(),
        };
        strings::format(
            key!("table-import-cell"),
            &[
                &cell.row_label,
                &cell.column_label,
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
    /// The editor's title (`Edit part 5SY4204-7 (Siemens)`).
    pub title: String,
    /// The members that change: (member, old text, new text).
    pub fields: Vec<(String, String, String)>,
    /// The tags of the devices that use the copy.
    pub devices: Vec<String>,
    /// Each device whose pins take other names on its pages, by its tag, with its line: the pins, the wires on them
    /// that stay connected and the pages its cross-references follow on.
    pub pins: Vec<(String, String)>,
    /// The component BOM's rows that go.
    pub removed: Vec<String>,
    /// The component BOM's rows that come.
    pub added: Vec<String>,
    /// The component BOM's rows that change: each one's columns that differ.
    pub changed: Vec<String>,
    /// The sockets a bus line ends at that the change takes away (`-3K2:P8`).
    pub lost: Vec<String>,
    /// The devices the change draws otherwise, each in words, then why one is still drawn as before.
    pub drawn: Vec<String>,
    /// The drawn boxes and bus symbols the change draws anew, each in words ("-201A3 on page 105").
    pub boxes: Vec<String>,
    /// The parts only in this project that the Save keeps in My parts with it, by maker and number: Apply writes them
    /// and moves their uses in this project to them.
    pub kept: Vec<String>,
    /// Whether saving forks the copy.
    pub fork: bool,
    /// The parts of his own a Save writes into My parts at Apply, by number, in the order they were selected; empty
    /// for a card that writes no part of his (a part only in this project corrected, a cabinet changed).
    pub saves: Vec<String>,
    /// Those of [`PartCard::saves`] whose copy in this project changes with them.
    pub held: Vec<String>,
    /// Why the project refuses the change, in words that name the device, the pin and the wire (a pin that goes
    /// while a wire is on it): Save's question says it in the error colour and its button stands greyed; nothing is
    /// written (doc 07 §5.4).
    pub blocked: Option<String>,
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
    /// The conflicts in words, the refusals first (`Session::macro_conflicts`).
    pub conflicts: Vec<String>,
}

/// One variable's ad-hoc value field on a macro card: a typed value is a literal of `macro.insert`, which wins
/// over the value set and the default.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MacroField {
    /// The variable's name.
    pub name: String,
    /// The variable type's word (`text`, `number`, `bool`, `tag_counter`, …).
    pub ty: String,
    /// What the variable takes without a typed value: the chosen value set's value, else the default; empty for none.
    pub placeholder: String,
    /// The typed value, empty for none.
    pub value: String,
    /// The command's refusal of the typed value, in words; `None` when it is taken.
    pub error: Option<String>,
}

impl CardOrigin {
    /// The transcript's word (`properties`, `find`, `reorder`, `fix`, `bulk`).
    pub fn word(&self) -> &'static str {
        match self {
            CardOrigin::Properties => "properties",
            CardOrigin::Find { .. } => "find",
            CardOrigin::Reorder { .. } => "reorder",
            CardOrigin::QuickFix { .. } => "fix",
            CardOrigin::Bulk { .. } => "bulk",
            CardOrigin::Table { .. } => "table",
            CardOrigin::Macro(_) => "macro",
            CardOrigin::Part(_) => "part",
            CardOrigin::PasteVersions(_) => "paste",
            CardOrigin::PasteUpdate { .. } => "update",
            CardOrigin::TableImport(_) => "table-import",
            CardOrigin::Route { .. } => "route",
            CardOrigin::Arrange(_) => "arrange",
            CardOrigin::Cabinet(_) => "cabinet",
            CardOrigin::Wires(_) => "wires",
            CardOrigin::PageCopy { .. } => "page-copy",
        }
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
}

impl Card {
    /// What the card's title names (`Preview: <it>`): the command's title, but for a route card the button that opened
    /// it, Route (the window check's C3).
    pub fn command(&self) -> &str {
        match &self.origin {
            CardOrigin::Route { .. } => strings::text(key!("action-layout-route")),
            CardOrigin::Arrange(_) => strings::text(key!("action-layout-arrange")),
            CardOrigin::Cabinet(_) => strings::text(key!("action-layout-route")),
            CardOrigin::Wires(_) => strings::text(key!("wires-renumber-title")),
            // A Save of his parts is headed by what it saves ("3 parts"), not by the command under it.
            CardOrigin::Part(p) if !p.saves.is_empty() => &p.title,
            CardOrigin::Bulk {
                title: Some(title), ..
            } => strings::text(*title),
            _ => strings::command_title(&self.preview.name),
        }
    }

    /// Whether the card leads with its Tags list: a renumber's, whose change is the tags.
    pub fn tags_first(&self) -> bool {
        self.preview.name.ends_with("renumber")
    }

    /// The lead line of a failed card (doc 16a P3, words not IDs) and the rule code that may follow it
    /// in secondary text; `None` while the preview stands. A macro card leads with a sentence that says what blocks
    /// the apply and how many conflicts its list shows (the list is the detail, so the lead never repeats a row); the
    /// other cards keep `card-failed` with the command's message.
    pub fn failed_lead(&self) -> Option<FailedLead> {
        let message = self.preview.result.as_ref().err()?;
        // The paste choice card leads with what it asks; its rows and choices are the detail.
        if matches!(self.origin, CardOrigin::PasteVersions(_)) {
            return Some(FailedLead {
                text: strings::text(key!("card-paste-versions-title")).to_owned(),
                rule: None,
            });
        }
        let CardOrigin::Macro(m) = &self.origin else {
            return Some(FailedLead {
                text: strings::format(key!("card-failed"), &[message]),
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
        let (rule, rest) = split_rule_code(message);
        let text = match m.conflicts.len() {
            0 => strings::format(key!("macro-failed-other"), &[rest]),
            n => strings::format_count(crate::count_key!("macro-failed"), n),
        };
        Some(FailedLead {
            text,
            rule: rule.map(str::to_owned),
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

/// A refusal's leading rule code and the rest: `EW-CORE-052: interruption point …` gives `(Some("EW-CORE-052"),
/// "interruption point …")`; a message without one is `(None, message)`. A rule code is `EW-`, upper-case letters,
/// `-` and digits.
fn split_rule_code(message: &str) -> (Option<&str>, &str) {
    let Some((code, rest)) = message.split_once(": ") else {
        return (None, message);
    };
    let mut parts = code.split('-');
    let shaped = parts.next() == Some("EW")
        && parts
            .next()
            .is_some_and(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_uppercase()))
        && parts
            .next()
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        && parts.next().is_none();
    if shaped {
        (Some(code), rest)
    } else {
        (None, message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A refusal's leading rule code is split off for the secondary text; any other message stays whole.
    #[test]
    fn a_rule_code_is_split_off_the_message() {
        assert_eq!(
            split_rule_code("EW-CORE-052: interruption point 0VDC: 2 source points"),
            (Some("EW-CORE-052"), "interruption point 0VDC: 2 source points")
        );
        assert_eq!(split_rule_code("EW-POT-9: x"), (Some("EW-POT-9"), "x"));
        for whole in [
            "interruption point 0VDC: 2 source points",
            "EW-core-052: x",
            "EW-CORE-: x",
            "EW-CORE-5a: x",
        ] {
            assert_eq!(split_rule_code(whole), (None, whole));
        }
    }
}
