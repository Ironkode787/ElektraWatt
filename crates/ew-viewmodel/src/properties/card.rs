// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inline preview card of the property grid and of the windows that open one (the find pane's replace, Parts,
//! a renumbering, an arrangement, a table import, a paste, a macro): what it shows, the edit it keeps and its columns.

use ew_api::AnyCommand;
use ew_api::cabinet_route::CabinetRoute;
use ew_api::commands::{RenumberDevices, RenumberPages};
use ew_api::output::Uuid;

use super::*;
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
    /// "3 of 11 numbers change, 8 stay · with them 3 rows of the wire list and 6 wire markers"; `None` while the plan's
    /// counts are not read.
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

/// What a Route card of a cabinet shows (doc 12 §12.5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CabinetCard {
    /// The plan, as the session gives it.
    pub route: CabinetRoute,
    /// The panel page's folio.
    pub folio: String,
    /// "Route: cabinet +CAB. 41 wires get a way through the ducts; 3 are made on site. Nothing has changed yet."
    pub lead: ew_api::Text,
    /// The row picked to show its way alone.
    pub picked: Option<Uuid>,
}

impl CabinetCard {
    /// The card's groups as the design lays them out (doc 12-3d §12.5): Ducts; Lengths; Typed by hand, Made on site,
    /// Without a way and the tick Route every wire again. A row of a wire picks it, which shows its way alone.
    pub fn columns(&self) -> CardColumns {
        let r = &self.route;
        let mm = |n: ew_units::Nm| ew_api::output::mm_with_unit(i128::from(n.0), false);
        let name = |w: &ew_api::cabinet_route::CardWire| {
            if w.number.is_empty() {
                w.ends.clone()
            } else {
                w.number.clone()
            }
        };
        let row = |w: &ew_api::cabinet_route::CardWire, cells: Vec<String>| CardGroupRow {
            id: Some(w.wire),
            cells,
            note: None,
            picked: self.picked == Some(w.wire),
            action: Some((
                "layout.route_card",
                serde_json::json!({ "wire": w.wire.to_string() }),
            )),
        };
        let group = |heading: Key<'static>, rows: Vec<CardGroupRow>| CardGroup {
            heading: strings::text(heading).to_owned(),
            count: Some(rows.len()),
            rows,
            tick: None,
        };
        let ducts = r
            .ducts
            .iter()
            .map(|d| {
                let fill = chip_words(d.percent, d.limit, d.over);
                let wires = strings::format_counted(
                    count_key!("cabinet-route-duct-wires"),
                    d.wires,
                    &[&d.fullest.to_string()],
                );
                let mut note = format!(
                    "{} · {}",
                    strings::render(&d.inner),
                    strings::format(key!("cabinet-route-duct-limit"), &[&d.limit.to_string()])
                );
                for n in &d.notes {
                    note = format!("{note} · {}", strings::render(n));
                }
                CardGroupRow {
                    id: None,
                    cells: vec![strings::render(&d.label), d.size.clone(), wires, fill],
                    note: Some(note),
                    picked: false,
                    action: None,
                }
            })
            .collect();
        let lengths = r
            .lengths
            .iter()
            .map(|w| {
                let length = w.length.map(mm).unwrap_or_default();
                let length = match w.was {
                    Some(was) => format!("{} → {length}", mm(was)),
                    None => length,
                };
                row(w, vec![name(w), w.ends.clone(), length])
            })
            .collect();
        let typed = r
            .typed
            .iter()
            .map(|w| {
                let typed = w.typed.map(mm).unwrap_or_default();
                let words = match w.length {
                    Some(n) => strings::format(key!("cabinet-route-typed-row"), &[&typed, &mm(n)]),
                    None => strings::format(key!("cabinet-route-typed-no-way"), &[&typed]),
                };
                row(w, vec![name(w), words])
            })
            .collect();
        let site = r
            .site
            .iter()
            .map(|w| {
                let why = w
                    .site_end
                    .as_ref()
                    .map_or_else(|| w.ends.clone(), strings::render);
                row(w, vec![name(w), why])
            })
            .collect();
        let without = r
            .without
            .iter()
            .map(|w| {
                let why = w
                    .reason
                    .as_ref()
                    .map(|(_, t)| strings::render(t))
                    .unwrap_or_default();
                row(w, vec![name(w), why])
            })
            .collect();
        let tick = CardTick {
            words: if r.all || r.holding == 0 {
                strings::text(key!("cabinet-route-all-on")).to_owned()
            } else {
                strings::format_count(count_key!("cabinet-route-all"), r.holding)
            },
            on: r.all,
            action: "layout.route_card",
            param: "all",
        };
        CardColumns(vec![
            vec![group(key!("cabinet-route-ducts"), ducts)],
            vec![group(key!("cabinet-route-lengths"), lengths)],
            [
                group(key!("cabinet-route-typed"), typed),
                group(key!("cabinet-route-site-heading"), site),
                group(key!("cabinet-route-without"), without),
            ]
            .into_iter()
            // The stored ways Apply removes, named before it does (doc 12-3d §8.5).
            .chain(r.gone_words().map(|t| CardGroup {
                heading: strings::render(&t),
                count: None,
                rows: Vec::new(),
                tick: None,
            }))
            .chain([CardGroup {
                heading: String::new(),
                count: None,
                rows: Vec::new(),
                tick: Some(tick),
            }])
            .collect(),
        ])
    }
}

/// A duct's fill as its chip and its card row say it: "9 %", "72 % · over 60 %".
pub(crate) fn chip_words(percent: i128, limit: u8, over: bool) -> String {
    if over {
        strings::format(
            key!("cabinet-route-chip-over"),
            &[&percent.to_string(), &limit.to_string()],
        )
    } else {
        strings::format(key!("cabinet-route-chip"), &[&percent.to_string()])
    }
}

/// The cards that cabinet alone opens, held by `CardOrigin::Cabinet` (ADR-0035 amendment 5, decision 4). They stand in
/// the frame with the cards they hold, as the frame names them: a card's lead, its title and its Apply.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CabinetOrigin {
    /// Route on a panel page (`layout.route`, doc 12 §12.5): the card of a cabinet's plan in the Preview tab; Apply
    /// commits its one `layout.route`.
    Route(Box<CabinetCard>),
    /// Arrange and route (`layout.arrange`, docs/design/06a-drafting.md §7.3): the card in the Preview tab with the plan's
    /// rows; Apply commits the plan's `layout.apply`.
    Arrange(Box<ArrangeCard>),
    /// Another cabinet for an enclosure's device (`layout.enclosure.set_part`): the card in the Preview tab with
    /// each surface whose size changes, what then lies outside its surface, where the datum stays and whether the
    /// plate stays. (The sheet's Save and Save of his parts ask in `Dialog::SavePart`, not in a card.)
    Part(Box<PartCard>),
}

impl CabinetOrigin {
    /// What the card's title names: the button that opened it, Route or Arrange and route; `None` for the part card,
    /// whose title is its command's.
    pub fn command(&self) -> Option<&str> {
        match self {
            CabinetOrigin::Route(_) => Some(strings::text(key!("action-layout-route"))),
            CabinetOrigin::Arrange(_) => Some(strings::text(key!("action-layout-arrange"))),
            CabinetOrigin::Part(_) => None,
        }
    }

    /// The transcript's word (`cabinet`, `arrange`, `part`).
    pub fn word(&self) -> &'static str {
        match self {
            CabinetOrigin::Route(_) => "cabinet",
            CabinetOrigin::Arrange(_) => "arrange",
            CabinetOrigin::Part(_) => "part",
        }
    }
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
            Some(reason) => format!("{}: {}", strings::text(outcome), strings::render(reason)),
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
    /// written (doc 07 §5.4). The session's error as it is, which [`PartCard::blocked_words`] words where it is shown.
    pub blocked: Option<ew_api::CmdError>,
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
}

impl Card {
    /// Whether the card leads with its Tags list: a renumber's, whose change is the tags, wherever it opened (a
    /// renumber dialog, the quick fix "Renumber the newer").
    pub fn tags_first(&self) -> bool {
        [RenumberDevices::NAME, RenumberPages::NAME].contains(&self.edit.command.name.as_str())
    }

    /// What the card's title names (`Preview: <it>`): the command's title, but for a route card the button that opened
    /// it, Route (the window check's C3).
    pub fn command(&self) -> &str {
        match &self.origin {
            CardOrigin::Route { .. } => strings::text(key!("action-layout-route")),
            CardOrigin::Cabinet(origin) => origin
                .command()
                .unwrap_or_else(|| strings::command_title(&self.preview.name)),
            CardOrigin::Wires(_) => strings::text(key!("wires-renumber-title")),
            _ => strings::command_title(&self.preview.name),
        }
    }

    /// The lead line of a failed card (doc 16a P3, words not IDs) and the rule code that may follow it
    /// in secondary text; `None` while the preview stands. A macro card leads with a sentence that says what blocks
    /// the apply and how many conflicts its list shows (the list is the detail, so the lead never repeats a row); the
    /// other cards keep `card-failed` with the command's message.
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
        let CardOrigin::Macro(m) = &self.origin else {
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
