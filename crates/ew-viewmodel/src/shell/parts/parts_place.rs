// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parts, the one place for parts (doc 07 §5): a screen of its own ([`Screen::Parts`](super::Screen::Parts)) with the
//! list, the open part's sheet and its pictures. `parts.open {part?, field?}` opens it on a part (or on the list),
//! from wherever a part is met, at the field an outcome's Edit part… names; `parts.find` changes the list; `parts.new` makes a part (it asks What is it? first,
//! or a form names its start; like another part; for a symbol); `parts.field` and `parts.row` change the open sheet; `parts.save`
//! saves it where it lives (a new part into My parts, a part of My parts as its next version with the card of what
//! changes for the project, a part only in this project in place); `parts.discard` drops the changes; `parts.own`
//! makes a part of one's own from a part that is not; `parts.keep` puts a part only in this project into My parts;
//! `parts.remove` takes a part out of My parts or out of the project; `parts.back` returns to where the person came
//! from. A symbol is drawn in the same place, on its Drawing tab (`shell::parts::symbol_editor`'s `place`; the drawing itself is `shell::symbol_editor`); the list's
//! Symbols shelf lists the symbols to open.

use ew_api::commands::KeepPart;
use ew_api::output::{Id, NavKind, NavRole, Uuid};
use ew_api::part_fields::{Group, Lack, PartLack};
use ew_api::parts::{Lives, PartFound, PartScope, start_named};
use ew_api::{OfferView, PartDraftError, PartOfferQuery, PartPick, PartSheet};
use serde_json::{Map, Value};

use super::part_dialog::{BusPart, PartChooser, card_fields, draft_refusal, matches_text, plug_description};
use crate::key;
use crate::properties::PartCard;
use crate::shell::Frame;
use crate::shell::whole::run_handler;
use crate::shell::{Dialog, FormDialog, Outcome, Prompt, ShellModel, failed, flag, string_param};
use crate::strings;
use ew_api::commands::DeletePartCopy;

/// The sentence that part names a part no one holds, by the fields' words (`missing` as
/// `ew_api::Session::names_missing` gives them), with the way; `None` for none.
pub fn missing_words(missing: &[&str]) -> Option<String> {
    if missing.is_empty() {
        return None;
    }
    let words: Vec<String> = (missing.iter())
        .filter_map(|p| ew_api::part_fields::field(p))
        .map(|f| strings::render(&ew_api::part_fields::word(f.word)))
        .collect();
    Some(strings::format(key!("parts-names-missing"), &[&words.join(", ")]))
}

/// Where a part lives in words ([`lives_word`]), and that My parts has it too where the project holds it only on a
/// copy of its own (a Keep taken back).
pub fn lives_words(lives: &Lives, mine_too: bool) -> String {
    let word = lives_word(lives);
    if mine_too {
        strings::format(key!("parts-lives-mine-too"), &[&word])
    } else {
        word
    }
}

/// Where a part lives, in words: Mine · in My parts, Starter part, the library's name, Only in this project, New.
pub fn lives_word(lives: &Lives) -> String {
    match lives {
        Lives::Mine => strings::text(key!("parts-lives-mine")).to_owned(),
        Lives::NotMine { starter: true, .. } => strings::text(key!("parts-lives-starter")).to_owned(),
        Lives::NotMine { library, .. } => library.clone(),
        Lives::OnlyHere => strings::text(key!("parts-lives-here")).to_owned(),
        Lives::New => strings::text(key!("parts-lives-new")).to_owned(),
    }
}

/// The one line under a group's heading on the sheet of Parts (doc 16a §6.27), where the group has one.
pub fn group_line(group: Group) -> Option<&'static str> {
    let key = match group {
        Group::Schematic => key!("part-line-schematic"),
        Group::Cabinet => key!("part-line-cabinet"),
        Group::Connections => key!("part-line-connections"),
        Group::Ports => key!("part-line-ports"),
        Group::Plc => key!("part-line-plc"),
        Group::Technical => key!("part-line-technical"),
        Group::GoesWith => key!("part-line-goes-with"),
        _ => return None,
    };
    Some(strings::text(key))
}

/// A line under a group of `sheet` that says where a value a person looks for there stands instead: under Technical
/// data of a part with clamps, that its cross-sections and kind of clamp are given per pin under Connection points.
pub fn group_note(group: Group, sheet: &PartSheet) -> Option<&'static str> {
    (group == Group::Technical && sheet.sections().contains(&Group::Connections))
        .then(|| strings::text(key!("part-note-technical-clamps")))
}

/// The hint of a group's heading on the sheet of Parts, where the group has one.
pub fn group_hint(group: Group) -> Option<&'static str> {
    let key = match group {
        Group::Ports => key!("part-hint-ports"),
        Group::Plc => key!("part-hint-plc"),
        Group::Connections => key!("part-hint-connections"),
        Group::Cabinet => key!("part-hint-cabinet"),
        Group::Gland => key!("part-hint-gland"),
        _ => return None,
    };
    Some(strings::text(key))
}

/// The line over a table of the sheet of Parts, by the table's member (`accessories`), where it has one.
pub fn table_hint(path: &str) -> Option<&'static str> {
    let key = match path {
        "accessories" => key!("part-hint-accessories"),
        "variants" => key!("part-hint-variants"),
        _ => return None,
    };
    Some(strings::text(key))
}

/// The button that adds a row to a table of the sheet of Parts, by the table's member; `None` for a table whose rows
/// are not added there (the pins' table, whose rows the pins' form makes).
pub fn table_add_word(path: &str) -> Option<&'static str> {
    let key = match path {
        "accessories" => key!("part-table-add-accessories"),
        "variants" => key!("part-table-add-variants"),
        "mech.holes" => key!("part-table-add-mech-holes"),
        "sections.enclosure.doors" => key!("part-table-add-sections-enclosure-doors"),
        "configured.components" => key!("part-table-add-configured-components"),
        "sections.fluid.ports" => key!("part-table-add-sections-fluid-ports"),
        _ => return None,
    };
    Some(strings::text(key))
}

/// The symbols each piece of `sheet` can be drawn with, in the window's language ([`ew_api::Session::piece_symbols`]).
fn piece_symbols_of(session: &ew_api::Session, sheet: &PartSheet) -> Vec<Vec<(String, String)>> {
    let lang = strings::rule_language().split('-').next().unwrap_or("en");
    sheet
        .pieces
        .iter()
        .map(|p| session.piece_symbols(&p.what, lang))
        .collect()
}

/// What each field of `sheet`'s part that names another part offers ([`OpenSheet::named`]).
fn named_offers(session: &ew_api::Session, sheet: &PartSheet) -> Vec<(&'static str, Vec<(String, String)>)> {
    let part = session.sheet_part(sheet);
    let fields: Vec<(&'static str, Vec<String>)> = ew_api::part_fields::fields_of(&part)
        .into_iter()
        .filter_map(|f| ew_api::kinds_named(f.path).map(|k| (f.path, k)))
        .collect();
    if fields.is_empty() {
        return Vec::new();
    }
    let mut found = session.parts_find(
        "",
        PartScope::All,
        None,
        ew_api::parts::Lacking::Off,
        Some(strings::rule_language().to_owned()),
        usize::MAX,
    );
    found.retain(|f| f.copy != sheet.copy);
    found.sort_by_key(|f| f.lives != Lives::Mine);
    fields
        .into_iter()
        .map(|(path, kinds)| {
            let offers = (found.iter())
                .filter(|f| kinds.contains(&f.offer.kind))
                .map(|f| {
                    let words = format!(
                        "{} {} \u{b7} {}",
                        f.offer.part_number,
                        f.offer.manufacturer,
                        lives_word(&f.lives)
                    );
                    (f.offer.part_number.clone(), words)
                })
                .collect();
            (path, offers)
        })
        .collect()
}

/// The most rows the list shows at once.
pub const LIST_ROWS: usize = 200;

/// Where the person came from, which the strip over the sheet names and Back returns to.
#[derive(Clone, PartialEq, Debug)]
pub enum Origin {
    /// The project's window.
    Project,
    /// The part dialog choosing a part for devices: Save reads Save and use for, Back returns to the dialog.
    Chooser(Box<PartChooser>),
    /// A form that needs a part that is not there (a cable's type, a bus cable, a plug): Save returns to it with the
    /// new part chosen, Back without it.
    Form(Box<FormDialog>),
    /// The device browser of a page, whose New part… made a part: Save returns to the page.
    Browser,
    /// A station's view, whose catalogue asked for a new card or head: Save returns to it with the new part in the
    /// catalogue (its head when the empty head was chosen).
    Station,
    /// A finding's Edit part… in Messages, on the page in words where the finding is shown: Back returns to Messages.
    Finding {
        /// The page ("904 Door"), where the finding is shown on one.
        page: Option<String>,
    },
}

/// The open part of the place.
#[derive(Clone, PartialEq, Debug)]
pub struct OpenSheet {
    /// The part as a value, its texts and their messages.
    pub sheet: PartSheet,
    /// Where it lives.
    pub lives: Lives,
    /// Whether My parts has it too, while the project holds it only on a copy of its own: Keep in my parts brings the
    /// project onto My parts' copy.
    pub mine_too: bool,
    /// The fields that name a part neither the project nor a library he has holds, in words: said over Ready for with
    /// the way (keep that part from the project that holds it, or name another).
    pub missing: Option<String>,
    /// What it lacks, as the texts give it now (Ready for, the dots of the contents list).
    pub lacks: Vec<Lack>,
    /// Ready for: every feature that reads the part, one entry each, as the texts give it now.
    pub ready: Vec<ew_api::part_fields::Ready>,
    /// The project's devices that use the part, each with its tag (the heading's chip "-102Q1 uses it").
    pub used_by: Vec<(Uuid, String)>,
    /// The makers the Maker field offers.
    pub manufacturers: Vec<String>,
    /// The symbols each piece can be drawn with, by its address and its name, the starter's first
    /// (`Session::piece_symbols`): the Symbol cell's choices.
    pub piece_symbols: Vec<Vec<(String, String)>>,
    /// The refusal of the last Save, in words.
    pub error: Option<String>,
    /// What is typed at the top of a piece's What it is (`parts.piece_filter`): the piece (from 0) and the text that
    /// narrows its list ([`OpenSheet::piece_choices`]).
    pub piece_filter: Option<(usize, String)>,
    /// New bus cable… or New plug… of a bus line's Cable form: what the part is made as.
    pub bus_part: Option<BusPart>,
    /// The group the place shows first: the one the field it was opened at stands in.
    pub group: Option<Group>,
    /// The field an outcome's Edit part… opened it at (doc 07 §5.7): ringed, with its sentence under it, while the
    /// part lacks it.
    pub field: Option<&'static str>,
    /// Whether a text was typed since it was opened or saved.
    pub changed: bool,
    /// Whether it was saved and has not changed since: the heading says Saved.
    pub saved: bool,
    /// The number of this opening among all the place's openings: the window shows a part opened anew from its top.
    pub opened: u64,
    /// Whether the project is open read-only: every part is shown, none changed.
    pub read_only: bool,
    /// What each field of the part that names another part offers to choose (a cabinet's mounting plate, a Comes with
    /// row's part, a component), by the field's declared path (`accessories[].part`): his parts and the libraries' of
    /// the kinds it can name ([`ew_api::kinds_named`]), his own first, the part itself not among them; each as its part
    /// number, which the field takes, and its row in words.
    pub named: Vec<(&'static str, Vec<(String, String)>)>,
    /// Where Listed under proposes the part is listed while it names nothing (`ew_api::Session::proposed_category`):
    /// shown greyed in the empty field, the person's to type; Save writes only what he names.
    pub proposed_category: Option<String>,
}

impl OpenSheet {
    /// What the field `path` (a row's, or a cell's as `accessories[2].part`) offers to choose ([`OpenSheet::named`]).
    pub fn offers(&self, path: &str) -> &[(String, String)] {
        let declared = match path.split_once('[').zip(path.split_once("].")) {
            Some(((list, _), (_, member))) => format!("{list}[].{member}"),
            None => path.to_owned(),
        };
        self.named
            .iter()
            .find(|(p, _)| *p == declared)
            .map_or(&[], |(_, o)| o.as_slice())
    }

    /// The choices of What it is of piece `piece` (from 0), each by its key, its words and, for one found by another
    /// word than its name, that word: every piece kind, narrowed by what is typed at the list's top for that piece
    /// (case aside) to those whose name holds it in either language, whose function is for what the text names (its
    /// category or its kind of contact, as the part dialog reads what a part is for), or whose starter symbol has a
    /// keyword that starts with it.
    pub fn piece_choices(&self, piece: usize) -> Vec<PieceChoice> {
        let typed = (self.piece_filter.as_ref())
            .filter(|(p, _)| *p == piece)
            .map(|(_, t)| t.as_str())
            .unwrap_or_default();
        crate::shell::what_picker::filter_choices(typed, false)
    }

    /// Whether the person may change the part's fields: his own, or new, in a project he can write.
    pub fn editable(&self) -> bool {
        !self.read_only && matches!(self.lives, Lives::Mine | Lives::OnlyHere | Lives::New)
    }

    /// The heading: the part number, or New part.
    pub fn title(&self) -> String {
        strings::render(&self.title_text())
    }

    /// [`OpenPart::title`] by key where it is words, the part's number as it is where it is a name.
    pub fn title_text(&self) -> ew_api::Text {
        let number = self.sheet.text("part_number").trim();
        if number.is_empty() || (self.sheet.new && number == "-") {
            strings::keyed(key!("parts-new-title"), Vec::new())
        } else {
            ew_api::Text::bare(number)
        }
    }

    /// The words of the last Save's refusal, else the newest message of a field after the field's words.
    pub fn foot_message(&self) -> Option<String> {
        if let Some(error) = &self.error {
            return Some(error.clone());
        }
        let m = (self.sheet.messages.iter().rev()).find(|m| !m.field.starts_with("plc."))?;
        Some(strings::format(
            key!("part-form-message"),
            &[
                &super::part_dialog::field_label(&m.field),
                &strings::render(&m.text),
            ],
        ))
    }

    /// What the field at `path` says (doc 07 §5.4, §5.7): why its text cannot be read, else what follows while it is
    /// empty, of every feature that reads it (the mark in the field, its sentences in the bubble).
    pub fn field_says(&self, path: &str) -> Option<Says> {
        if let Some(says) = Says::refused(&self.sheet, path) {
            return Some(says);
        }
        let declared = declared_path(path);
        says_of(&self.lacks, |f| f.path == declared, false)
    }

    /// What the table at `table` (`cp_pattern`) says on its one line: why the text of a cell cannot be read, else what
    /// follows while a column is empty, the columns named first.
    pub fn table_says(&self, table: &str) -> Option<Says> {
        let prefix = format!("{table}[");
        if let Some(m) = self.sheet.messages.iter().find(|m| m.field.starts_with(&prefix)) {
            return Some(Says::error(&m.text));
        }
        says_of(&self.lacks, |f| f.path.starts_with(&prefix), true)
    }

    /// Whether group `group` of the part holds a form of the sheet (its pieces, its levels, its box's pins, its cores,
    /// its ports, its channels, its holes, its free technical rows), whose one message line stands at its foot.
    pub fn has_form(&self, group: Group) -> bool {
        use ew_api::part_fields::{Entry, Form, PART_FIELDS};
        let part = self.sheet.read();
        PART_FIELDS.iter().any(|f| {
            f.group == group
                && matches!(f.entry, Entry::Form(form) if form != Form::Maker)
                && f.has.holds(part)
        })
    }

    /// What the form of group `group` (its pieces, its levels, its box's pins, its cores, its ports, its channels)
    /// says on the one line at its foot: what follows while a member that no field or table of the sheet shows is
    /// empty, the members named first.
    pub fn form_says(&self, group: Group) -> Option<Says> {
        let in_table = |p: &str| {
            self.sheet
                .tables
                .iter()
                .any(|t| p.starts_with(&format!("{}[", t.path)))
        };
        let shown_as_field = |p: &str| {
            ew_api::identity_fields().any(|f| f == p) || self.sheet.rows.iter().any(|r| r.path == p)
        };
        says_of(
            &self.lacks,
            |f| f.group == group && !in_table(f.path) && !shown_as_field(f.path),
            true,
        )
    }
}

/// A choice of a piece's What it is ([`OpenSheet::piece_choices`]).
pub type PieceChoice = crate::shell::what_picker::WhatChoice;

/// What the sheet of Parts says at a field, a table or a form (doc 07 §5.4, §5.7).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SaysKind {
    /// A typed text that cannot be read.
    Error,
    /// A feature cannot do without the value, or passes the part by.
    Warning,
    /// A feature takes a default: nothing to do.
    Note,
}

/// What the sheet says at one place: a field's mark in the field, a table's or a form's on its one line.
#[derive(Clone, PartialEq, Debug)]
pub struct Says {
    /// An error, a warning or a note.
    pub kind: SaysKind,
    /// The words of a table's or a form's line, short ("Clamp, From · Needed for: Clamp check").
    pub line: String,
    /// The whole: why the text cannot be read, or the sentences of what follows (the bubble, the line's tooltip).
    pub whole: String,
}

impl Says {
    /// Why the text of the field at `path` of `sheet` cannot be read; `None` where it reads (the sheet of several parts,
    /// which shows no lacks, says this alone).
    pub fn refused(sheet: &PartSheet, path: &str) -> Option<Says> {
        sheet.message(path).map(|m| Says::error(&m.text))
    }

    /// The refusal of a typed text, by its message's words.
    fn error(text: &ew_api::Text) -> Says {
        let words = strings::render(text);
        Says {
            kind: SaysKind::Error,
            line: words.clone(),
            whole: words,
        }
    }
}

/// The declared path of a sheet's field (`tech:power` is `tech_data.power`, a cell `cp_pattern[2].csa_min` its column
/// `cp_pattern[].csa_min`).
pub fn declared_path(path: &str) -> String {
    let path = match path.strip_prefix("tech:") {
        Some(key) => format!("tech_data.{key}"),
        None => path.to_owned(),
    };
    ew_api::part_fields::field(&path).map_or(path, |f| f.path.to_owned())
}

/// What `lacks` say of the fields `at` picks: a warning where a feature cannot do without one, else a note; the line
/// names the features ("Needed for: Wire ends, Clamp check"; "Uses a default: Way of the wires"), with the fields
/// first where `named`; the whole is their sentences.
fn says_of(
    lacks: &[Lack],
    at: impl Fn(&ew_api::part_fields::PartField) -> bool,
    named: bool,
) -> Option<Says> {
    let here: Vec<&Lack> = lacks.iter().filter(|l| l.fields.iter().any(|f| at(f))).collect();
    let warning = here.iter().any(|l| l.is_warning());
    let said: Vec<&&Lack> = here.iter().filter(|l| l.is_warning() == warning).collect();
    if said.is_empty() {
        return None;
    }
    let mut features: Vec<&str> = Vec::new();
    let mut fields: Vec<&str> = Vec::new();
    for l in &said {
        let word = strings::text(strings::Key::run_time(l.feature.word()));
        if !features.contains(&word) {
            features.push(word);
        }
        for f in l.fields.iter().filter(|f| at(f)) {
            let word = strings::text(strings::Key::run_time(f.word));
            if !fields.contains(&word) {
                fields.push(word);
            }
        }
    }
    let key = if warning {
        key!("part-needed-for")
    } else {
        key!("part-uses-default")
    };
    let needed = strings::format(key, &[&features.join(", ")]);
    let line = if named {
        strings::format(key!("part-says-line"), &[&fields.join(", "), &needed])
    } else {
        needed
    };
    Some(Says {
        kind: if warning {
            SaysKind::Warning
        } else {
            SaysKind::Note
        },
        line,
        whole: here
            .iter()
            .map(|l| strings::render(&l.text()))
            .collect::<Vec<_>>()
            .join(" "),
    })
}

/// What New part… asks before a sheet opens (doc 07 §5.5).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asking {
    /// What is it?: the cards of the starts.
    WhatIsIt,
    /// A part like it…: the part to start from, opened from the list.
    LikeWhich,
}

/// The numbers of the list's count line ("1,284 parts · 214 mine · 50 in this project").
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ListCounts {
    /// Every part the list finds.
    pub all: usize,
    /// Those of My parts.
    pub mine: usize,
    /// Those the project uses: on its parts list, as the Parts panel counts them.
    pub project: usize,
}

/// How many parts Lately opened keeps.
const RECENT: usize = 5;

/// The place's state.
#[derive(Clone, PartialEq, Debug)]
pub struct PartsPlace {
    /// Where the person came from.
    pub origin: Origin,
    /// The list's search.
    pub query: String,
    /// The list's scope.
    pub scope: PartScope,
    /// The list's kind filter (a kind as the file spells it).
    pub kind: Option<String>,
    /// What Lacks something narrows the list to: nothing, the parts that lack something, or those that lack one field.
    pub lacking: ew_api::parts::Lacking,
    /// The list's maker filter.
    pub maker: Option<String>,
    /// The list's rows, at most [`LIST_ROWS`].
    pub found: Vec<PartFound>,
    /// What the list holds before it is cut to [`LIST_ROWS`] (the count line): every part, those of My parts, those
    /// the project holds.
    pub counts: ListCounts,
    /// The makers of the parts the list finds without its maker filter, in their order: the Maker filter's choices.
    pub makers: Vec<String>,
    /// The parts opened lately, the latest first, by the copy each has or would have in the project (the list's group
    /// Lately opened).
    pub recent: Vec<Uuid>,
    /// The open part.
    pub sheet: Option<OpenSheet>,
    /// What New part… asks while no sheet is open.
    pub asking: Option<Asking>,
    /// The sheets waiting under a part made in passing (doc 07 §5.5: a cabinet's mounting plate made from its field),
    /// each with the field that takes the new part: Save returns to it with the part chosen, Back without it.
    pub under: Vec<(OpenSheet, String)>,
    /// Whether the list shows the Symbols shelf (doc 07 §5.3), else the parts.
    pub shelf_symbols: bool,
    /// The Symbols shelf's rows, Lately drawn first.
    pub symbols: Vec<SymbolFound>,
    /// Whether the place stepped aside for a test placement of the drawing on a page: the page shows, the place and
    /// its drawing wait, and Back to the drawing returns.
    pub aside: bool,
    /// The set an import brought (doc 07 §5.9), shown in the list as the scope This import until it is saved or
    /// discarded.
    pub set: Option<Box<ImportSet>>,
    /// Several parts selected in the list, shown on one sheet of the fields they share (doc 07 §5.9).
    pub many: Option<Box<super::parts_many::ManySheet>>,
    /// The list's groups folded shut, by their ids ([`ListGroup::id`]).
    pub folded: std::collections::BTreeSet<String>,
}

/// A group of the list (doc 07 §5.3): Lately opened, then the parts by what they are.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ListGroup {
    /// Lately opened.
    Recent,
    /// The parts of a kind, as the file spells it.
    Kind(String),
}

impl ListGroup {
    /// The group's id, which `parts.find {fold}` names: `recent`, or the kind.
    pub fn id(&self) -> &str {
        match self {
            ListGroup::Recent => "recent",
            ListGroup::Kind(k) => k,
        }
    }
}

/// The set an import brought into Parts and its first step (doc 07 §5.9): a table's column map, the rows read through
/// it, the row shown as it will be.
#[derive(Clone, PartialEq, Debug)]
pub struct ImportSet {
    /// The file's name (never its path).
    pub file: String,
    /// The set; `None` while the table's map is not usable (the map's refusal under the mapping says why).
    pub set: Option<ew_api::parts_set::PartsSet>,
    /// A table's column map; `None` for an EPLAN parts file.
    pub map: Option<super::parts::PartsMap>,
    /// The file as it was read, to read again when the map changes.
    pub input: Option<ew_api::catalog::ImportInput>,
    /// The row shown as it will be, by its index among the rows.
    pub row: Option<usize>,
    /// The copies the open project holds of an EPLAN set's parts: how many, and how many of them would change.
    pub project: Option<(usize, usize)>,
    /// An EPLAN file read for the open project's copies, which their update lays over them.
    pub held: Option<ew_api::catalog::PartsImport>,
    /// The shown row's part as its sheet reads it: each field with a value, by its path, and its text.
    pub texts: Vec<(&'static str, String)>,
    /// Ready for of the shown row's part.
    pub ready: Vec<ew_api::part_fields::Ready>,
}

impl ImportSet {
    /// The row shown as it will be.
    pub fn shown(&self) -> Option<&ew_api::parts_set::SetRow> {
        self.set.as_ref()?.rows.get(self.row?)
    }

    /// How many of its parts Save writes into My parts: the new and the changed.
    pub fn to_save(&self) -> usize {
        self.set.as_ref().map_or(0, |s| {
            let (new, changed, _, _) = s.counts();
            new + changed
        })
    }
}

/// A row of the Symbols shelf: a symbol by its address, its name, what it is and where it lives.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SymbolFound {
    /// What `parts.open {symbol}` takes: `library:<library>:<item>`, or `id:<copy>` of a symbol only in the project.
    pub address: String,
    /// Its name in the window's language.
    pub name: String,
    /// What it is, in words (where the browsers list it).
    pub what: String,
    /// Where it lives, in words: Mine, Starter, a library's name, Only in this project.
    pub lives: String,
    /// Whether it is his (My parts or another library he can write).
    pub mine: bool,
    /// Whether he drew it lately (the shelf's group Lately drawn).
    pub recent: bool,
}

impl PartsPlace {
    /// The count at the heading of group `group` of the list, which shows `rows` rows: Lately opened its rows; a kind
    /// the whole kind, a part of it that stands under Lately opened too, as the Kind filter counts it.
    pub fn group_count(&self, group: &ListGroup, rows: usize) -> usize {
        match group {
            ListGroup::Recent => rows,
            ListGroup::Kind(k) => self.found.iter().filter(|f| f.offer.kind == *k).count(),
        }
    }

    /// The list's groups as the window shows them, each with its rows as indices into [`PartsPlace::found`] and whether
    /// it is folded: Lately opened, then a group per kind in the kinds' order, a part of Lately opened not again in its
    /// kind's group: each part is one row.
    pub fn list_groups(&self) -> Vec<(ListGroup, Vec<usize>, bool)> {
        let mut out = Vec::new();
        let recent: Vec<usize> = (self.recent.iter())
            .filter_map(|c| self.found.iter().position(|f| f.copy == *c))
            .collect();
        let mut kinds: Vec<&str> = (0..self.found.len())
            .filter(|i| !recent.contains(i))
            .map(|i| self.found[i].offer.kind.as_str())
            .collect();
        kinds.sort_unstable();
        kinds.dedup();
        let by_kind: Vec<(ListGroup, Vec<usize>)> = kinds
            .into_iter()
            .map(|k| {
                let rows = (0..self.found.len())
                    .filter(|i| self.found[*i].offer.kind == k && !recent.contains(i))
                    .collect();
                (ListGroup::Kind(k.to_owned()), rows)
            })
            .collect();
        if !recent.is_empty() {
            out.push((ListGroup::Recent, recent));
        }
        out.extend(by_kind);
        out.into_iter()
            .map(|(g, rows)| {
                let shut = self.folded.contains(g.id());
                (g, rows, shut)
            })
            .collect()
    }

    /// The parts as the list shows them, from its top, as `parts.open` names them: the rows of the groups that are
    /// open.
    pub fn shown_order(&self) -> Vec<String> {
        (self.list_groups().into_iter())
            .filter(|(_, _, shut)| !shut)
            .flat_map(|(_, rows, _)| rows)
            .map(|i| self.found[i].param())
            .collect()
    }

    /// The strip's sentence over the sheet: where the person came from with a purpose; `None` from the project's window.
    pub fn strip(&self) -> Option<String> {
        if let Some((under, field)) = self.under.last() {
            // A whole sentence in every case: without the field's word, the part it is made for alone.
            return Some(match ew_api::part_fields::field(field) {
                Some(f) => strings::format(
                    key!("parts-strip-in-passing"),
                    &[
                        &under.title(),
                        &strings::render(&ew_api::part_fields::word_in(f.word)),
                    ],
                ),
                None => strings::format(key!("parts-strip-in-passing-plain"), &[&under.title()]),
            });
        }
        match &self.origin {
            Origin::Project | Origin::Station | Origin::Browser => None,
            Origin::Finding { page: Some(page) } => {
                Some(strings::format(key!("parts-strip-finding-page"), &[page]))
            }
            Origin::Finding { page: None } => Some(strings::text(key!("parts-strip-finding")).to_owned()),
            Origin::Chooser(c) => Some(strings::format(key!("parts-strip-choosing"), &[&c.target_text])),
            Origin::Form(f) => Some(strings::format(
                key!("parts-strip-form"),
                &[strings::text(f.title_key)],
            )),
        }
    }

    /// The label of the way back: Back without choosing, Back to the form, Back.
    pub fn back_label(&self) -> &'static str {
        if !self.under.is_empty() {
            return strings::text(key!("parts-back-without-it"));
        }
        match &self.origin {
            Origin::Project | Origin::Station | Origin::Browser => strings::text(key!("parts-back")),
            Origin::Finding { .. } => strings::text(key!("parts-back-to-messages")),
            Origin::Chooser(_) => strings::text(key!("parts-back-without-choosing")),
            Origin::Form(_) => strings::text(key!("parts-back-without-it")),
        }
    }

    /// Whether the middle shows the set an import brought: it is there and no part is open.
    pub fn set_shown(&self) -> bool {
        self.sheet.is_none() && self.many.is_none() && self.set.is_some()
    }

    /// The label of Save: Save n to My parts for an import's set, Keep in my parts and save for several parts some of
    /// which are only in this project, Save and use for the chooser's target from a chooser, else Save.
    pub fn save_label(&self) -> String {
        if self.set_shown() {
            let n = self.set.as_deref().map_or(0, ImportSet::to_save);
            return strings::format(key!("parts-set-save"), &[&n.to_string()]);
        }
        if (self.many.as_deref()).is_some_and(|m| m.sheets.iter().any(|(_, l)| *l == Lives::OnlyHere)) {
            return strings::text(key!("parts-save-keep")).to_owned();
        }
        match &self.origin {
            Origin::Chooser(c) => strings::format(key!("parts-save-use"), &[&c.target_text]),
            _ => strings::text(key!("parts-save")).to_owned(),
        }
    }
}

/// A part named by `parts.open`'s `part`: a copy the project holds, or a library's part.
pub(in crate::shell) enum Named {
    Held(Uuid),
    Library(Uuid, Uuid),
}

/// A part's right-click menu in the list of Parts ([`ShellModel::part_menu`]).
#[derive(Clone, PartialEq, Debug)]
pub struct PartMenu {
    /// What the toolbar offers for the part: Like this, Make my own, Keep in my parts, Remove, each enabled as its
    /// button is, a greyed one with the button's reason.
    pub items: Vec<crate::actions::ActionItem>,
    /// Show where it is used: the devices of the open project that use the part, each by its tag, a click showing it
    /// in the project's window as the heading's chips do; empty where none does.
    pub used_by: Vec<crate::actions::ActionItem>,
    /// Why Show where it is used has nothing to show; `None` where a device uses the part.
    pub unused: Option<String>,
}

impl ShellModel {
    /// The right-click menu of the open part in the list of Parts (doc 07 §5.3): a right-click opens the row's part
    /// first, as a click does, and the menu offers for it what the toolbar offers, and the devices that use it.
    /// `None` without an open part.
    pub fn part_menu(&self) -> Option<PartMenu> {
        let open = self.parts_place.as_deref()?.sheet.as_ref()?;
        let mut items: Vec<crate::actions::ActionItem> = Vec::new();
        items.extend(
            self.aimed(
                "parts.new",
                serde_json::json!({ "like": true }),
                strings::text(key!("parts-like-this")).to_owned(),
            )
            .map(|mut i| {
                i.icon = Some("copy");
                i
            }),
        );
        items.extend(self.menu_item("parts.own"));
        // With no project nothing is kept from one, as the toolbar has no Keep in my parts there.
        if !self.parts_without_project() {
            items.extend(self.menu_item("parts.keep"));
            // Another part for every device of this project that uses it (doc 07 §5.11).
            items.extend(self.aimed(
                "part.replace",
                serde_json::json!({}),
                strings::text(key!("parts-menu-replace")).to_owned(),
            ));
            // Add to a device… (doc 07 §5.11): the part added to a device of the project, its own part kept.
            items.extend(self.menu_item("part.add_to"));
        }
        items.extend(self.menu_item("parts.remove"));
        let used_by: Vec<crate::actions::ActionItem> = open
            .used_by
            .iter()
            .filter_map(|(device, tag)| {
                self.aimed(
                    "parts.back",
                    serde_json::json!({ "show": device.to_string() }),
                    tag.clone(),
                )
                .map(|mut i| {
                    i.icon = Some("current-location");
                    i
                })
            })
            .collect();
        let unused = used_by
            .is_empty()
            .then(|| strings::text(key!("parts-menu-unused")).to_owned());
        Some(PartMenu {
            items,
            used_by,
            unused,
        })
    }

    /// The place, when it is shown.
    pub fn parts_place(&self) -> Option<&PartsPlace> {
        self.parts_place.as_deref()
    }

    /// Whether the place shows the set an import brought ([`PartsPlace::set_shown`]).
    pub(crate) fn set_shown(&self) -> bool {
        self.parts_place.as_deref().is_some_and(PartsPlace::set_shown)
    }

    /// Whether the place works on the libraries alone: it was opened with no project (from the start page), so a new
    /// part is saved into My parts only and nothing is kept in or taken out of a project.
    pub fn parts_without_project(&self) -> bool {
        self.parts_alone.is_some()
    }

    /// The session the place works on: the libraries alone where it was opened with no project, else the project's.
    /// [`ShellModel::parts_session_mut`] is the same, to change.
    pub(crate) fn parts_session(&self) -> Option<&ew_api::Session> {
        match &self.parts_alone {
            Some(alone) => Some(alone),
            None => self.project.as_ref().map(|p| &p.session),
        }
    }

    /// [`ShellModel::parts_session`] to change, with the place beside it.
    pub(crate) fn parts_session_mut(&mut self) -> (Option<&mut ew_api::Session>, Option<&mut PartsPlace>) {
        let frame: &mut Frame = self;
        let session = match &mut frame.parts_alone {
            Some(alone) => Some(&mut **alone),
            None => frame.project.as_mut().map(|p| &mut p.session),
        };
        (session, frame.parts_place.as_deref_mut())
    }

    /// The part `parts.open`'s `part` names: `id:<copy>`, `lib:<library>/<item>`, or a part number the project holds;
    /// without it, the Libraries navigator's part row when it has the focus, else the part of the property grid's one
    /// function where it belongs to an added part (an auxiliary block's contact), else the grid's device's own part,
    /// else that navigator's cursor row.
    pub(in crate::shell) fn named_part(&self, p: &Map<String, Value>) -> Result<Option<Named>, Outcome> {
        let Some(session) = self.parts_session() else {
            return Ok(None);
        };
        if let Some(text) = string_param(p, "part")? {
            let text = text.trim();
            if let Some(id) = text.strip_prefix("id:") {
                return Ok(id.parse().ok().map(Named::Held));
            }
            if let Some((library, item)) = text.strip_prefix("lib:").and_then(|r| r.split_once('/')) {
                return match (library.parse(), item.parse()) {
                    (Ok(l), Ok(i)) => Ok(Some(Named::Library(l, i))),
                    _ => Err(failed(key!("error-bad-param"), &["part"])),
                };
            }
            let held = session.part_offers(&PartOfferQuery {
                view: OfferView::Project,
                // Every kind, a cable gland too.
                kinds: ew_api::part_kinds(),
                include_inactive: true,
                lang: Some(strings::rule_language().to_owned()),
                ..PartOfferQuery::default()
            });
            let hits: Vec<Uuid> = held
                .iter()
                .filter(|o| matches_text(text, &o.part_number, &o.manufacturer, &o.description))
                .filter_map(|o| match o.pick {
                    PartPick::Held(c) => Some(c),
                    PartPick::Library { .. } => None,
                })
                .collect();
            return match hits.as_slice() {
                [one] => Ok(Some(Named::Held(*one))),
                [] => Err(failed(key!("error-part-unknown"), &[text])),
                _ => Err(failed(key!("error-accessory-part-ambiguous"), &[text])),
            };
        }
        let lib_row = || {
            self.nav_cursor(NavKind::Libraries).and_then(|k| {
                let nav = self.generic(NavKind::Libraries)?;
                let (_, n) = nav.node_of(&k)?;
                (n.role == NavRole::LibCopy)
                    .then(|| n.records.first().copied())
                    .flatten()
            })
        };
        if self.focused_navigator() == Some(NavKind::Libraries)
            && let Some(c) = lib_row()
        {
            return Ok(Some(Named::Held(c)));
        }
        let grid = self.property_grid.sheet().and_then(|sheet| {
            let added = (sheet.sections.iter())
                .find(|s| s.kind == "function")
                .and_then(|s| match s.targets.as_slice() {
                    [f] => self.project_session()?.added_use_of(*f),
                    _ => None,
                })
                .map(|(_, copy)| copy);
            added.or_else(|| {
                let section = sheet.sections.iter().find(|s| s.kind == "device")?;
                match &section.rows.iter().find(|r| r.ty.is_part_uses())?.value {
                    ew_api::output::RowValue::One { json, .. } => json
                        .as_array()?
                        .iter()
                        .find(|u| u.get("added").is_none())?
                        .get("part")?
                        .get("copy")?
                        .as_str()?
                        .parse::<Uuid>()
                        .ok(),
                    _ => None,
                }
            })
        });
        Ok(grid.or_else(lib_row).map(Named::Held))
    }

    /// The place shown over the project, from where the person is now: the part dialog (the strip names its target)
    /// or a form that needs a part; it keeps its list when it is shown already.
    pub(crate) fn enter_place(&mut self) {
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.aside = false;
            return;
        }
        let origin = match self.dialog.take() {
            Some(Dialog::PartChoose(c)) => Origin::Chooser(c),
            Some(Dialog::Form(f))
                if crate::shell::forms::chooses_cable_type(&f)
                    || f.action == crate::shell::forms::BUS_CABLE =>
            {
                Origin::Form(Box::new(f))
            }
            other => {
                self.dialog = other;
                if self.tools.picker.is_some() {
                    Origin::Browser
                } else if self.station_tab().is_some() {
                    Origin::Station
                } else {
                    Origin::Project
                }
            }
        };
        self.tools.picker = None;
        // With no project the place works on the libraries alone, read anew at each opening.
        self.parts_alone =
            (!self.has_project()).then(|| Box::new(ew_api::Session::libraries_only(self.session_options())));
        self.parts_place = Some(Box::new(PartsPlace {
            origin,
            query: String::new(),
            scope: PartScope::All,
            kind: None,
            lacking: ew_api::parts::Lacking::Off,
            maker: None,
            found: Vec::new(),
            counts: ListCounts::default(),
            makers: Vec::new(),
            recent: Vec::new(),
            under: Vec::new(),
            sheet: None,
            asking: None,
            shelf_symbols: false,
            symbols: Vec::new(),
            aside: false,
            set: None,
            many: None,
            folded: std::collections::BTreeSet::new(),
        }));
        self.parts_refresh();
    }

    /// The place steps aside for the page (a test placement of the drawing): the page shows, the place and its drawing
    /// wait.
    pub(crate) fn step_aside(&mut self) {
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.aside = true;
        }
    }

    /// The list again, from the place's query.
    pub(crate) fn parts_refresh(&mut self) {
        // The Symbols shelf, while it shows.
        if let Some((query, scope)) = (self.parts_place.as_deref())
            .filter(|p| p.shelf_symbols)
            .map(|p| (p.query.clone(), p.scope))
        {
            let found = self.symbols_found(&query, scope);
            if let Some(place) = self.parts_place.as_deref_mut() {
                place.symbols = found;
            }
        }
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return;
        };
        let session = &*session;
        // The Workshop stock shows the stock as it is, every kind in its order: the list's search, Kind, Maker and Lacks
        // something do not narrow it (they stay for the other scopes, and the window does not show them here).
        let stock = place.scope == PartScope::Stock;
        let mut found = if stock {
            session.parts_find(
                "",
                place.scope,
                None,
                ew_api::parts::Lacking::Off,
                Some(strings::rule_language().to_owned()),
                usize::MAX,
            )
        } else {
            session.parts_find(
                &place.query,
                place.scope,
                place.kind.as_deref(),
                place.lacking,
                Some(strings::rule_language().to_owned()),
                usize::MAX,
            )
        };
        // The set's makers on This import, whose rows are the set's.
        let set_makers = (place.scope == PartScope::Import)
            .then(|| place.set.as_deref().and_then(|s| s.set.as_ref()))
            .flatten()
            .map(|s| {
                s.rows
                    .iter()
                    .filter(|r| !r.maker.is_empty())
                    .map(|r| r.maker.clone())
            });
        let mut makers: Vec<String> = match set_makers {
            Some(m) => m.collect(),
            None => found.iter().map(|f| f.offer.manufacturer.clone()).collect(),
        };
        makers.sort_by_key(|m| m.to_lowercase());
        makers.dedup();
        place.makers = makers;
        if let Some(m) = place.maker.as_ref().filter(|_| !stock) {
            found.retain(|f| &f.offer.manufacturer == m);
        }
        // In use as the Parts panel counts it: on the parts list, not every copy the project holds.
        let in_use = session.parts_in_use();
        place.counts = ListCounts {
            all: found.len(),
            mine: found.iter().filter(|f| f.lives == Lives::Mine).count(),
            project: found
                .iter()
                .filter(|f| matches!(f.offer.pick, PartPick::Held(c) if in_use.contains(&c)))
                .count(),
        };
        found.truncate(LIST_ROWS);
        place.found = found;
        if let Some(open) = &mut place.sheet
            && session.sheet_reads(&open.sheet)
        {
            open.lacks = session.sheet_lacks(&open.sheet);
            open.ready = session.sheet_ready(&open.sheet);
        }
    }

    /// Opens `sheet` in the place, where it lives.
    pub(crate) fn open_sheet(&mut self, mut sheet: PartSheet, bus_part: Option<BusPart>) {
        let Some(session) = self.parts_session() else {
            return;
        };
        session.reread(&mut sheet);
        let lives = session.sheet_lives(&sheet);
        let mine_too =
            lives == Lives::OnlyHere && sheet.source.is_some_and(|(_, item)| session.in_my_parts(item));
        let missing = missing_words(&session.names_missing(sheet.read()));
        let lacks = session.sheet_lacks(&sheet);
        let ready = session.sheet_ready(&sheet);
        let used_by = if sheet.new {
            Vec::new()
        } else {
            session.part_users(sheet.copy)
        };
        let manufacturers = session.part_manufacturers();
        let piece_symbols = piece_symbols_of(session, &sheet);
        let named = named_offers(session, &sheet);
        let proposed_category = session.proposed_category(&sheet);
        // The libraries alone are his to write; a project only where it can be written.
        let read_only = !self.parts_without_project() && !self.is_writable();
        self.areas.parts.parts_opened = self.areas.parts.parts_opened.wrapping_add(1);
        let opened = self.areas.parts.parts_opened;
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.asking = None;
            place.many = None;
            if !sheet.new {
                place.recent.retain(|r| *r != sheet.copy);
                place.recent.insert(0, sheet.copy);
                place.recent.truncate(RECENT);
            }
            place.sheet = Some(OpenSheet {
                opened,
                sheet,
                lives,
                mine_too,
                missing,
                lacks,
                ready,
                used_by,
                manufacturers,
                piece_symbols,
                error: None,
                piece_filter: None,
                bus_part,
                group: None,
                field: None,
                changed: false,
                saved: false,
                read_only,
                named,
                proposed_category,
            });
        }
    }

    /// `parts.open {part?, field?}` (Parts, Edit part…, Open part): shows the place, on the part named (see
    /// [`ShellModel::named_part`]) when there is one, else on its list; with `field` (a field's path, as an outcome's
    /// part lack names it), at that field, ringed.
    pub(crate) fn act_parts_open(&mut self, p: &Map<String, Value>) -> Outcome {
        // A row of the set an import brought, shown as it will be.
        if let Some(v) = p.get("row") {
            let Some(row) = v.as_u64().and_then(|r| usize::try_from(r).ok()) else {
                return failed(key!("error-bad-param"), &["row"]);
            };
            let Some(shown) = self.parts_place.as_deref_mut().and_then(|p| p.set.as_deref_mut()) else {
                return Outcome::refused(key!("reason-no-import-set"));
            };
            if shown.set.as_ref().is_none_or(|s| row >= s.rows.len()) {
                return failed(key!("error-bad-param"), &["row"]);
            }
            shown.row = Some(row);
            self.set_row_shown();
            return Outcome::Done;
        }
        // A row taken into or out of a selection of several (Ctrl), or the rows up to it (Shift).
        if (flag(p, "add") || flag(p, "range")) && self.parts_place.is_some() && p.contains_key("part") {
            // The part as the list names it, a number the project holds too.
            let part = match self.named_part(p) {
                Ok(Some(Named::Held(c))) => format!("id:{c}"),
                Ok(Some(Named::Library(l, i))) => format!("lib:{l}/{i}"),
                Ok(None) => return failed(key!("error-bad-param"), &["part"]),
                Err(out) => return out,
            };
            return self.select_many(&part, flag(p, "range"));
        }
        if self.many_sheet().is_some_and(|m| m.changed) {
            return Outcome::refused(key!("reason-parts-unsaved"));
        }
        if self.parts_session().is_none() {
            // No project and no place: the place over the libraries alone (one a closed project left goes).
            self.parts_place = None;
            self.enter_place();
        }
        // A symbol of the Symbols shelf, in the drawing.
        if let Some(address) = or_return!(string_param(p, "symbol")).map(str::to_owned) {
            if let Some(out) = self.in_hand_asks("parts.open", p) {
                return out;
            }
            return self.open_symbol(&address);
        }
        let named = match self.named_part(p) {
            Ok(n) => n,
            Err(e) => return e,
        };
        let field = match string_param(p, "field") {
            Ok(Some(path)) => match ew_api::part_fields::field(path) {
                Some(f) => Some(f.path),
                None => return failed(key!("error-bad-param"), &["field"]),
            },
            Ok(None) => None,
            Err(e) => return e,
        };
        let sheet = match (self.parts_session(), named) {
            (Some(session), Some(Named::Held(c))) => match session.part_draft(c) {
                Ok(s) => Some(s),
                Err(_) => return Outcome::refused(key!("reason-part-edit-target")),
            },
            (Some(session), Some(Named::Library(l, i))) => match session.library_part_draft(l, i) {
                Ok(s) => Some(s),
                Err(_) => return Outcome::refused(key!("reason-part-edit-target")),
            },
            _ => None,
        };
        // The package dialog's Edit part… of a lack line leads away from it, as its Workshop stock… does.
        if sheet.is_some() && self.package_dialog_shown() {
            self.dialog = None;
        }
        self.enter_place();
        let like = self.parts_place.as_deref().and_then(|p| p.asking) == Some(Asking::LikeWhich);
        if let Some(sheet) = sheet {
            if like && let Some(session) = self.parts_session() {
                return match session.new_part_draft_copying(&sheet) {
                    Ok(mut new) => {
                        let _ = session.set_draft_field(&mut new, "part_number", "");
                        new.messages.clear();
                        self.open_sheet(new, None);
                        Outcome::Done
                    }
                    Err(e) => draft_refusal(e),
                };
            }
            self.open_sheet(sheet, None);
            if let Some(open) = self.parts_place.as_deref_mut().and_then(|p| p.sheet.as_mut()) {
                open.group = field.and_then(Group::of);
                open.field = field;
            }
        }
        Outcome::Done
    }

    /// Edit part… of an outcome that comes from a part's missing datum (a finding, a refusal): Parts on the part at the
    /// field, ringed; opened from a finding in Messages (`origin`), its strip says so and Back returns there.
    pub(crate) fn open_at_lack(&mut self, lack: PartLack, origin: Option<Origin>) -> Outcome {
        let shown = self.parts_place.is_some();
        let out = self.dispatch(
            "parts.open",
            &serde_json::json!({"part": format!("id:{}", lack.copy), "field": lack.field}),
        );
        if out == Outcome::Done
            && !shown
            && let (Some(origin), Some(place)) = (origin, self.parts_place.as_deref_mut())
        {
            place.origin = origin;
        }
        out
    }

    /// The outcome `out` of a commit that command error `e` refused: a refusal for a part's missing datum is said in a
    /// toast that offers Edit part… ([`ShellModel::say_lacking`]).
    pub(crate) fn command_refused(&mut self, e: &ew_api::CmdError, out: Outcome) -> Outcome {
        if let (Some(lack), Outcome::Failed { message }) = (e.part_lack(), &out) {
            self.say_lacking(message.clone(), lack);
        }
        out
    }

    /// A command refused for a part's missing datum `lack` (doc 07 §5.7): its `message` in a toast that offers Edit
    /// part…, which then is where the refusal is said (no banner beside it).
    fn say_lacking(&mut self, message: String, lack: PartLack) {
        let Some(epoch) = self.project.as_ref().map(|p| p.epoch) else {
            return;
        };
        let offer = crate::notifications::Offer::new(
            "edit_part",
            ew_api::checks::messages::lack_label(strings::rule_language()),
            crate::notifications::Validity::Session { epoch },
            crate::notifications::Run::Steps {
                steps: vec![(
                    "parts.open",
                    serde_json::json!({"part": format!("id:{}", lack.copy), "field": lack.field}),
                )],
                once: false,
                keeps: false,
            },
        );
        self.notes.push(
            crate::notifications::Note::new("refusal", message)
                .offering([Some(offer)])
                .toned(crate::notifications::NoteTone::Warning),
        );
        self.said_at(crate::shell::said::Said::Toast);
    }

    /// Page `page` in words as the page list names it: its folio and its title ("904 Door").
    pub(crate) fn page_words(&self, page: Uuid) -> Option<String> {
        let row = self.page_rows().iter().find(|r| r.id == page)?;
        Some(format!("{} {}", row.folio, row.title).trim().to_owned())
    }

    /// Values typed into the sheet of several parts and not saved, before `action` opens another part: `card` `apply`
    /// saves them first (where the project holds them their card then waits, and the action stops there), `cancel`
    /// drops them; without it the window asks Save, Discard or Stay and a script is refused in words. `None` where
    /// `action` goes on.
    fn settle_many(&mut self, action: &'static str, p: &Map<String, Value>) -> Option<Outcome> {
        let many = self.many_sheet().filter(|m| m.changed)?;
        let numbers: Vec<String> = many.numbers().into_iter().map(|(n, _)| n).collect();
        match string_param(p, "card") {
            Err(e) => Some(e),
            Ok(Some("apply")) => {
                self.dialog = None;
                let out = self.save_many(false);
                // A Save that asks first stops here: its question is open.
                let asks = matches!(self.dialog, Some(Dialog::SavePart(_)));
                (out != Outcome::Done || asks).then_some(out)
            }
            Ok(Some("cancel")) => {
                self.dialog = None;
                if let Some(place) = self.parts_place.as_deref_mut() {
                    place.many = None;
                }
                None
            }
            Ok(Some(_)) => Some(failed(key!("error-bad-param"), &["card"])),
            Ok(None) => Some(match self.mode {
                crate::shell::Mode::Headless => Outcome::refused(key!("reason-parts-unsaved")),
                crate::shell::Mode::Gui => self.open_dialog(Dialog::ConfirmLeavePart {
                    number: numbers.join(", "),
                    next: Some((action, p.clone())),
                }),
            }),
        }
    }

    /// `parts.find {text?, scope?, kind?, maker?, lacking?, shelf?}`: the list's search, scope (`all`, `project`,
    /// `mine`), kind filter (`all` for none), maker, Lacks something (`true`, `false`, or a field's path, as
    /// `order_number`: the parts that lack that one), and the shelf it shows (`parts`, `symbols`).
    pub(crate) fn act_parts_find(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = or_return!(string_param(p, "text")).map(str::to_owned);
        let scope = match or_return!(string_param(p, "scope")) {
            None => None,
            Some(w) => match PartScope::ALL.into_iter().find(|s| s.word() == w) {
                Some(s) => Some(s),
                None => return failed(key!("error-bad-param"), &["scope"]),
            },
        };
        let kind = or_return!(string_param(p, "kind")).map(str::to_owned);
        let maker = or_return!(string_param(p, "maker")).map(str::to_owned);
        let fold = or_return!(string_param(p, "fold")).map(str::to_owned);
        let lacking = match p.get("lacking") {
            None => None,
            Some(Value::Bool(false)) => Some(ew_api::parts::Lacking::Off),
            Some(Value::Bool(true)) => Some(ew_api::parts::Lacking::Something),
            Some(Value::String(path)) => match ew_api::part_fields::field(path) {
                Some(f) => Some(ew_api::parts::Lacking::Field(f)),
                None => return failed(key!("error-bad-param"), &["lacking"]),
            },
            Some(_) => return failed(key!("error-bad-param"), &["lacking"]),
        };
        let shelf = match or_return!(string_param(p, "shelf")) {
            None => None,
            Some("parts") => Some(false),
            Some("symbols") => Some(true),
            Some(_) => return failed(key!("error-bad-param"), &["shelf"]),
        };
        // The Symbols shelf keeps the scope he used last.
        if (shelf == Some(true) || self.parts_place.as_deref().is_some_and(|p| p.shelf_symbols))
            && let Some(s) = scope
        {
            self.settings.symbols_scope = Some(s.word().to_owned());
            self.save_settings();
        }
        let last_scope = (self.settings.symbols_scope.as_deref())
            .and_then(|w| PartScope::ALL.into_iter().find(|s| s.word() == w));
        let Some(place) = self.parts_place.as_deref_mut() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        if let Some(symbols) = shelf
            && symbols != place.shelf_symbols
        {
            place.shelf_symbols = symbols;
            if symbols && let Some(s) = last_scope {
                place.scope = s;
            }
        }
        if let Some(t) = text {
            place.query = t;
        }
        if let Some(s) = scope {
            // This import shows the set and its first step in the middle, the open part set aside unless it has
            // changes.
            if s == PartScope::Import {
                if place.set.is_none() {
                    return Outcome::refused(key!("reason-no-import-set"));
                }
                if place.sheet.as_ref().is_some_and(|o| o.changed) {
                    return Outcome::refused(key!("reason-parts-unsaved"));
                }
                place.sheet = None;
                place.shelf_symbols = false;
            }
            place.scope = s;
        }
        if let Some(k) = kind {
            place.kind = (k != "all").then_some(k);
        }
        if let Some(m) = maker {
            place.maker = (m != "all").then_some(m);
        }
        if let Some(l) = lacking {
            place.lacking = l;
        }
        // A group of the list folded shut, or opened again.
        if let Some(id) = fold
            && !place.folded.remove(&id)
        {
            place.folded.insert(id);
        }
        self.parts_refresh();
        Outcome::Done
    }

    /// `parts.new {start?, like?, symbol?, bus?, field?}` (New part…, a card of What is it?, Like this, A part like
    /// it…, New cable type…, New bus cable…, New plug…, a station's New part…): a new part's sheet in the place.
    /// Without a start it asks What is it? first; `start` begins the sheet as that start of [`ew_api::parts::STARTS`]
    /// presets it; `like` starts it as the open part but for its number, with no part open it asks for the part to
    /// start from; `symbol` draws it with a saved symbol; `bus` makes the cable or the plug (start `plug`) for that bus,
    /// and Save returns to the bus line's form's field `field`.
    pub(crate) fn act_parts_new(&mut self, p: &Map<String, Value>) -> Outcome {
        let symbol = or_return!(string_param(p, "symbol")).map(str::to_owned);
        let start = match or_return!(string_param(p, "start")) {
            None => None,
            Some(name) => match start_named(name) {
                Some(s) => Some(s),
                None => return failed(key!("error-bad-param"), &["start"]),
            },
        };
        let like = flag(p, "like");
        let for_field = or_return!(string_param(p, "for_field")).map(str::to_owned);
        if let Some(out) = self.settle_many("parts.new", p) {
            return out;
        }
        let Some(session) = self.parts_session() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let open = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref());
        let made = match (&symbol, start, like) {
            (Some(address), _, _) => session.new_part_draft_for_symbol(address),
            (None, Some(start), _) => session.start_sheet(start),
            (None, None, true) if open.is_some() => {
                let held = &open.expect("checked").sheet;
                session.new_part_draft_copying(held).map(|mut d| {
                    let _ = session.set_draft_field(&mut d, "part_number", "");
                    d.messages.clear();
                    d
                })
            }
            (None, None, _) => {
                // What is it?, or the part to start from: the place asks before a sheet opens.
                self.enter_place();
                if let Some(place) = self.parts_place.as_deref_mut() {
                    place.sheet = None;
                    place.asking = Some(if like { Asking::LikeWhich } else { Asking::WhatIsIt });
                }
                return Outcome::Done;
            }
        };
        let mut sheet = match made {
            Ok(d) => d,
            Err(e) => return draft_refusal(e),
        };
        let set = |sheet: &mut PartSheet, f: &str, v: &str| {
            let _ = session.set_draft_field(sheet, f, v);
        };
        let bus_part = match or_return!(string_param(p, "bus")) {
            None => None,
            Some(bus) => {
                let plug = start.is_some_and(|s| s.name == "plug");
                let field = match or_return!(string_param(p, "field")) {
                    Some("plug_a") => "plug_a",
                    Some("plug_b") => "plug_b",
                    _ if plug => "plug_a",
                    _ => "part",
                };
                if plug {
                    for (f, v) in [("bus.0.bus", bus), ("bus.0.termination", "")] {
                        set(&mut sheet, f, v);
                    }
                } else {
                    set(&mut sheet, "cable.bus", bus);
                }
                let made = BusPart {
                    plug,
                    field,
                    angled: false,
                    socket: false,
                };
                if plug {
                    let words = plug_description(&sheet, made);
                    set(&mut sheet, "description", &words);
                }
                Some(made)
            }
        };
        // A part made in passing: the open sheet waits under it with the field that takes it.
        if let Some(field) = for_field
            && let Some(place) = self.parts_place.as_deref_mut()
            && let Some(waiting) = place.sheet.take()
        {
            place.under.push((waiting, field));
        }
        // From the symbol editor, its view is left with its draft kept (as Close editor does).
        if symbol.is_some()
            && let Some(editor) = &mut self.symbol_editor
        {
            editor.shown = false;
        }
        self.enter_place();
        self.open_sheet(sheet, bus_part);
        Outcome::Done
    }

    /// The open sheet, mutably.
    fn open_mut(&mut self) -> Option<&mut OpenSheet> {
        self.parts_place.as_deref_mut()?.sheet.as_mut()
    }

    /// After a text of the open sheet changed: changed, and what it lacks again.
    pub(crate) fn sheet_changed(&mut self) {
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return;
        };
        if let Some(open) = place.sheet.as_mut() {
            open.changed = true;
            open.saved = false;
            open.error = None;
            // While a field's text does not read, or a table row is not filled in yet, Ready for stays as it was: it
            // says what the part lacks, not what the part as it was opened lacks (and the sheet does not jump).
            if session.sheet_reads(&open.sheet) {
                session.reread(&mut open.sheet);
                open.lacks = session.sheet_lacks(&open.sheet);
                open.ready = session.sheet_ready(&open.sheet);
                open.missing = missing_words(&session.names_missing(open.sheet.read()));
                open.proposed_category = session.proposed_category(&open.sheet);
            }
            open.piece_symbols = piece_symbols_of(session, &open.sheet);
        }
    }

    /// `parts.field {field, value}`: sets one field of the open sheet; a message shows under the field. A part that is
    /// not the person's own refuses in words: he makes his own from it.
    /// `parts.piece_filter {piece, text}`: what is typed at the top of What it is of piece `piece` (from 1) narrows its
    /// list ([`OpenSheet::piece_choices`]), as the picker's filter narrows the picker; an empty text makes it whole.
    pub(crate) fn act_parts_piece_filter(&mut self, p: &Map<String, Value>) -> Outcome {
        let piece = match crate::shell::bulk::uint_param(p, "piece") {
            Ok(Some(n)) if n >= 1 => usize::try_from(n - 1).unwrap_or(usize::MAX),
            Ok(_) => return failed(key!("error-bad-param"), &["piece"]),
            Err(e) => return e,
        };
        let text = match string_param(p, "text") {
            Ok(t) => t.unwrap_or_default().to_owned(),
            Err(e) => return e,
        };
        let Some(open) = self.open_mut() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if piece >= open.sheet.pieces.len() {
            return failed(key!("error-bad-param"), &["piece"]);
        }
        open.piece_filter = (!text.is_empty()).then_some((piece, text));
        Outcome::Done
    }

    pub(crate) fn act_parts_field(&mut self, p: &Map<String, Value>) -> Outcome {
        let (field, value) = match (string_param(p, "field"), string_param(p, "value")) {
            (Ok(Some(f)), Ok(Some(v))) => (f.to_owned(), v.to_owned()),
            (Ok(None), _) => return failed(key!("error-missing-param"), &["field"]),
            (_, Ok(None)) => return failed(key!("error-missing-param"), &["value"]),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        // Several parts selected: the value goes to all of them.
        if self.many_sheet().is_some() {
            return self.many_field(&field, &value);
        }
        // The drawing's short sheet: its name and what it is.
        if let Some(key) = field.strip_prefix("symbol.")
            && self.symbol_editor().is_some()
        {
            return match self.set_symbol_field(key, &value) {
                Ok(()) => Outcome::Done,
                Err(message) => Outcome::Failed { message },
            };
        }
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        let session = &*session;
        let Some(open) = place.sheet.as_mut() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if !open.editable() {
            return Outcome::refused(key!("reason-part-not-yours"));
        }
        // A piece's What it is chosen: its list is whole again.
        if field.starts_with("pieces[") && field.ends_with("].what") {
            open.piece_filter = None;
        }
        // A new plug's cable outlet and programming socket are words of its description, which follows them, its
        // bus and its terminating resistor.
        if let Some(mut plug) = open.bus_part.filter(|b| b.plug) {
            match field.as_str() {
                "plug.angled" => plug.angled = value == "true",
                "plug.socket" => plug.socket = value == "true",
                _ => {}
            }
            open.bus_part = Some(plug);
            if !field.starts_with("plug.")
                && let Err(PartDraftError::Refused(_)) =
                    session.set_draft_field(&mut open.sheet, &field, &value)
            {
                return failed(key!("error-part-field"), &[&field]);
            }
            if field.starts_with("plug.") || field.starts_with("bus.") {
                let words = plug_description(&open.sheet, plug);
                let _ = session.set_draft_field(&mut open.sheet, "description", &words);
            }
            self.sheet_changed();
            return Outcome::Done;
        }
        // A module starts without a bus interface: the port a station's start put in goes when the role is made
        // Module, while it is as the start made it.
        if field == "plc.role" && value == "module" && open.sheet.new && open.sheet.port_as_started() {
            open.sheet.remove_bus_row(0);
        }
        // The front's imported outline is removed by an empty text.
        if field == "mech.front_2d" {
            if !value.is_empty() || !open.sheet.remove_outline() {
                return failed(key!("error-part-field"), &[&field]);
            }
            self.sheet_changed();
            return Outcome::Done;
        }
        let out = match session.set_draft_field(&mut open.sheet, &field, &value) {
            Err(PartDraftError::Refused(_)) => failed(key!("error-part-field"), &[&field]),
            Err(PartDraftError::Command(e)) => Outcome::Failed {
                message: crate::shell::tools::command_error_words(&e),
            },
            Ok(()) | Err(PartDraftError::Field(_)) => Outcome::Done,
        };
        if out == Outcome::Done {
            self.sheet_changed();
        }
        out
    }

    /// `parts.row {table, remove?}`: adds a row to the open sheet's table `table` (`accessories`, `variants`,
    /// `mech.holes`, `sections.enclosure.doors`, …, `bus` the network ports), or removes row `remove` (1-based).
    /// `parts.row {group}` adds a group of the contents list's offer (`ports`, `plc`: `PartSheet::groups_to_add`),
    /// which the sheet then shows empty.
    pub(crate) fn act_parts_row(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Some(name) = or_return!(string_param(p, "group")) {
            let Some(open) = self.open_mut() else {
                return Outcome::refused(key!("reason-no-part-open"));
            };
            if !open.editable() {
                return Outcome::refused(key!("reason-part-not-yours"));
            }
            let Some(group) =
                ew_api::part_fields::Group::named(name).filter(|g| open.sheet.groups_to_add().contains(g))
            else {
                return failed(key!("error-bad-param"), &["group"]);
            };
            open.sheet.added.push(group);
            return Outcome::Done;
        }
        let table = match string_param(p, "table") {
            Ok(Some(t)) => t.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["table"]),
            Err(e) => return e,
        };
        let remove = match p.get("remove") {
            None => None,
            Some(v) => match v
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .filter(|i| *i >= 1)
            {
                Some(i) => Some(i - 1),
                None => return failed(key!("error-bad-param"), &["remove"]),
            },
        };
        let Some(open) = self.open_mut() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if !open.editable() {
            return Outcome::refused(key!("reason-part-not-yours"));
        }
        let done = if table == "bus" {
            match remove {
                None => {
                    open.sheet.add_bus_row();
                    true
                }
                Some(i) => open.sheet.remove_bus_row(i),
            }
        } else if table == "pieces" {
            match remove {
                None => {
                    open.sheet.add_piece();
                    true
                }
                Some(i) => open.sheet.remove_piece(i),
            }
        } else {
            let editable = open
                .sheet
                .table(&table)
                .is_some_and(|t| open.sheet.section_editable(t.group));
            if !editable {
                return failed(key!("error-part-field"), &[&table]);
            }
            match remove {
                None => open.sheet.add_table_row(&table),
                Some(i) => open.sheet.remove_table_row(&table, i),
            }
        };
        if !done {
            return failed(
                key!("error-bad-param"),
                &[if remove.is_some() { "remove" } else { "table" }],
            );
        }
        self.sheet_changed();
        Outcome::Done
    }

    /// `parts.outline {path?}` (Import outline… of In the cabinet, doc 07 §5.4): the front outline of the DXF drawing at
    /// `path` into the open sheet, drawn instead of the front's shape; without `path` the file dialog asks. Refused in
    /// words where the part is not the person's to change, the file cannot be read or holds no line; Save writes it.
    pub(crate) fn act_parts_outline(&mut self, p: &Map<String, Value>) -> Outcome {
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => std::path::PathBuf::from(path),
            Ok(None) => return self.need_path("parts.outline", Prompt::OpenOutline, "path", p),
        };
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        let Some(open) = place.sheet.as_mut() else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        match session.draft_outline_import(&mut open.sheet, &path) {
            Ok(_) => {
                self.sheet_changed();
                Outcome::Done
            }
            Err(why) => {
                let message = strings::render(&why);
                open.error = Some(message.clone());
                Outcome::Failed { message }
            }
        }
    }

    /// `parts.discard`: the open part as it was opened (a new part's sheet closes).
    pub(crate) fn act_parts_discard(&mut self) -> Outcome {
        if self.symbol_editor().is_some() {
            return self.discard_drawing();
        }
        if self.set_shown() {
            return self.discard_set();
        }
        if self.many_sheet().is_some() {
            return self.reopen_many();
        }
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        if open.sheet.new {
            if let Some(place) = self.parts_place.as_deref_mut() {
                place.sheet = None;
            }
            return Outcome::Done;
        }
        let copy = open.sheet.copy;
        let source = open.sheet.source;
        let Some(session) = self.parts_session() else {
            return Outcome::Done;
        };
        let again = match source {
            Some((l, i)) => session.library_part_draft(l, i),
            None => session.part_draft(copy),
        };
        match again {
            Ok(sheet) => {
                self.open_sheet(sheet, None);
                Outcome::Done
            }
            Err(_) => Outcome::refused(key!("reason-part-edit-target")),
        }
    }

    /// `parts.own` (Make my own from it): a new part's sheet with everything the open part has but its number and
    /// maker, which are his to give; Save makes it a part of My parts.
    pub(crate) fn act_parts_own(&mut self) -> Outcome {
        if self.symbol_editor().is_some() {
            return self.own_drawing();
        }
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        let Some(session) = self.parts_session() else {
            return Outcome::Done;
        };
        let mut sheet = match session.new_part_draft_copying(&open.sheet) {
            Ok(s) => s,
            Err(e) => return draft_refusal(e),
        };
        for field in ["part_number", "manufacturer"] {
            let _ = session.set_draft_field(&mut sheet, field, "");
        }
        sheet.messages.clear();
        self.open_sheet(sheet, None);
        Outcome::Done
    }

    /// `parts.keep` (Keep in my parts): the open part, only in this project, written into My parts with the parts only
    /// in this project that it names, and the project's devices given those parts of his (one undo step); the toast
    /// names the parts kept with it.
    pub(crate) fn act_parts_keep(&mut self) -> Outcome {
        let Some((copy, title)) = self
            .parts_place
            .as_deref()
            .and_then(|p| p.sheet.as_ref())
            .filter(|o| o.lives == Lives::OnlyHere)
            .map(|o| (o.sheet.copy, o.title()))
        else {
            return Outcome::refused(key!("reason-part-keep"));
        };
        let (Some(session), _) = self.parts_session_mut() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let kept = match session.keep_in_my_parts(&[copy]) {
            Ok(k) => k,
            Err(e) => return self.save_refused(e),
        };
        let out = self.run_commit(&kept.command);
        if out == Outcome::Done {
            self.libraries_changed();
            let to = match kept.command.parse::<KeepPart>() {
                Ok(Some(keep)) => Some(keep.to.as_uuid()),
                _ => None,
            };
            if let (Some(session), Some(to)) = (self.parts_session(), to)
                && let Ok(sheet) = session.part_draft(to)
            {
                self.open_sheet(sheet, None);
            }
            self.parts_refresh();
            let toast = if kept.with.is_empty() {
                strings::format(key!("toast-part-kept"), &[&title])
            } else {
                strings::format(key!("toast-part-kept-with"), &[&title, &kept.with.join(", ")])
            };
            self.notify(toast, true);
        }
        out
    }

    /// `parts.back {save?, discard?, show?}`: returns to where the person came from: the part dialog with the open part
    /// under its cursor, the form that asked for a part, else the project's window; with `show`, that device on its page
    /// (the heading's "-102Q1 uses it"). While the open part has changes not saved the window asks Save, Discard or
    /// Stay first (a script is refused in words); `save` saves and then leaves, `discard` leaves without them.
    pub(crate) fn act_parts_back(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.symbol_editor().is_some() {
            return self.back_from_drawing();
        }
        let Some(place) = self.parts_place.as_deref() else {
            return Outcome::refused(key!("reason-no-parts-place"));
        };
        // What was typed and not saved: the open part's, or the parts' selected together (named by their numbers).
        let unsaved = match (place.sheet.as_ref(), place.many.as_deref()) {
            (Some(open), _) if open.changed => Some(open.title()),
            (_, Some(many)) if many.changed => Some(
                many.numbers()
                    .into_iter()
                    .map(|(n, _)| n)
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            _ => None,
        };
        if let Some(number) = unsaved {
            if flag(p, "save") {
                // Save, then leave once it saved; a refusal stays on the sheet, said under it.
                self.dialog = None;
                let out = self.act_parts_save(&Map::new());
                // A Save that asks first stays: its question is open over the sheet.
                if out != Outcome::Done
                    || matches!(self.dialog, Some(Dialog::SavePart(_)))
                    || self
                        .parts_place
                        .as_deref()
                        .and_then(|p| p.sheet.as_ref())
                        .is_some_and(|o| o.changed && o.sheet.new)
                {
                    return out;
                }
                if self.parts_place.is_none() {
                    // Save and use for, or a form's part: the place gave way already.
                    return Outcome::Done;
                }
            } else if !flag(p, "discard") {
                return match self.mode {
                    crate::shell::Mode::Headless => Outcome::refused(key!("reason-parts-unsaved")),
                    crate::shell::Mode::Gui => {
                        self.open_dialog(Dialog::ConfirmLeavePart { number, next: None })
                    }
                };
            }
        }
        self.dialog = None;
        if let Some((waiting, field)) = self.parts_place.as_deref_mut().and_then(|p| p.under.pop()) {
            return self.back_to_waiting(waiting, &field, None);
        }
        let show = string_param(p, "show").ok().flatten().map(str::to_owned);
        let place = *self.parts_place.take().expect("checked");
        self.parts_alone = None;
        // A drawing in hand stays in hand, not shown.
        if let Some(editor) = &mut self.symbol_editor {
            editor.shown = false;
        }
        match place.origin {
            Origin::Project | Origin::Station | Origin::Browser | Origin::Finding { .. } => {}
            Origin::Chooser(c) => {
                self.dialog = Some(Dialog::PartChoose(c));
                self.dialog_gen += 1;
                self.part_refresh();
            }
            Origin::Form(f) => {
                self.dialog = Some(Dialog::Form(*f));
                self.dialog_gen += 1;
            }
        }
        // The heading's "-102Q1 uses it": the device on its page.
        if let Some(device) = show {
            return self.act_nav_show(&Map::from_iter([("record".to_owned(), Value::String(device))]));
        }
        Outcome::Done
    }

    /// `parts.remove {confirm?}` (Remove…): takes the open part out of My parts (the project keeps its copy, the toast
    /// names its devices), or out of the project when it is only there and no device uses it. Undo does not bring a part
    /// of My parts back, so without `confirm` the window asks first and a script is refused in words. A part that is
    /// not his is refused in words.
    pub(crate) fn act_parts_remove(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        let (copy, number, lives) = (
            open.sheet.copy,
            open.sheet.text("part_number").to_owned(),
            open.lives.clone(),
        );
        match lives {
            Lives::OnlyHere => {
                let cmd = DeletePartCopy {
                    copy: Id::from_uuid(copy),
                };
                let out = self.run_commit(&cmd);
                if out == Outcome::Done {
                    if let Some(place) = self.parts_place.as_deref_mut() {
                        place.sheet = None;
                    }
                    self.parts_refresh();
                    self.notify(strings::format(key!("part-deleted"), &[&number]), false);
                }
                out
            }
            Lives::Mine => {
                let Some((library, item)) = self.mine_item(copy) else {
                    return Outcome::refused(key!("reason-part-not-own"));
                };
                if !flag(p, "confirm") {
                    return match self.mode {
                        crate::shell::Mode::Headless => failed(key!("error-part-remove-confirm"), &[]),
                        crate::shell::Mode::Gui => self.open_dialog(Dialog::ConfirmRemovePart { number }),
                    };
                }
                let (Some(session), _) = self.parts_session_mut() else {
                    return Outcome::refused(key!("reason-no-parts-place"));
                };
                let removed = match session.remove_own_part(library, item) {
                    Ok(r) => r,
                    Err(e) => return draft_refusal(e),
                };
                if matches!(&self.dialog, Some(Dialog::ConfirmRemovePart { .. })) {
                    self.dialog = None;
                }
                if let Some(place) = self.parts_place.as_deref_mut() {
                    place.sheet = None;
                }
                self.libraries_changed();
                self.parts_refresh();
                let text = if removed.devices.is_empty() {
                    strings::format(key!("part-removed-own"), &[&removed.number])
                } else {
                    strings::format(
                        key!("part-removed-own-kept"),
                        &[&removed.number, &removed.devices.join(", ")],
                    )
                };
                self.notify(text, false);
                Outcome::Done
            }
            Lives::NotMine { .. } | Lives::New => Outcome::refused(key!("reason-part-not-own")),
        }
    }

    /// The library and item of the open part of My parts `copy` (held, or a library part opened from the list).
    fn mine_item(&self, copy: Uuid) -> Option<(Uuid, Uuid)> {
        let session = self.parts_session()?;
        let open = self.parts_place.as_deref()?.sheet.as_ref()?;
        let held = {
            let q = session.query();
            copy.to_string().parse().ok().and_then(|id| {
                q.parts()
                    .get(id)
                    .map(|c| (c.library_id.as_uuid(), c.item_id.as_uuid()))
            })
        };
        let (library, item) = held.or(open.sheet.source)?;
        session.own_part_number(library, item)?;
        Some((library, item))
    }

    /// `parts.save {another?, confirm?}` (Save, Save and use for): saves the open part where it lives, in one step (doc
    /// 07 §5.4). A new part goes into My parts and the project at once (from the part dialog it is then given to the
    /// devices it was chosen for; from a form, the form is back with it chosen; with `another`, a new cable type's next
    /// size opens); a part of My parts writes its next version there and brings the project's copy to it; a part only in
    /// this project is corrected in place. Where that changes what is drawn or connected, Save asks first: a dialog in
    /// the window, a refusal in words to a script, which `confirm` answers. A field that does not parse refuses at its
    /// field; a part that is not his is refused in words.
    pub(crate) fn act_parts_save(&mut self, p: &Map<String, Value>) -> Outcome {
        if self.symbol_editor().is_some() {
            return self.save_drawing();
        }
        if self.set_shown() {
            return self.save_set();
        }
        let confirm = flag(p, "confirm");
        if confirm {
            self.dialog = None;
        }
        if self.many_sheet().is_some() {
            return self.save_many(confirm);
        }
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::refused(key!("reason-no-part-open"));
        };
        let out = match open.lives {
            Lives::New => self.parts_save_new(flag(p, "another")),
            Lives::Mine => self.parts_save_mine(confirm),
            Lives::OnlyHere => self.parts_save_here(confirm),
            Lives::NotMine { .. } => Outcome::refused(key!("reason-part-not-yours")),
        };
        // Saved: the heading says so until the sheet changes (a question still open saved nothing).
        if out == Outcome::Done
            && self.dialog.is_none()
            && let Some(open) = self.open_mut()
            && !open.changed
        {
            open.saved = true;
        }
        out
    }

    /// Puts a refusal of Save under the open sheet, at its field when it names one, and returns it.
    fn save_refused(&mut self, e: PartDraftError) -> Outcome {
        let Some(open) = self.open_mut() else {
            return draft_refusal(e);
        };
        if let PartDraftError::Field(m) = &e {
            open.sheet.messages.retain(|x| x.field != m.field);
            open.sheet.messages.push(m.clone());
        }
        // A row's cell left empty is named by its column's word ("Name: Row 1 needs a value here…").
        let column = match &e {
            PartDraftError::Field(m) if m.text.key() == "error-part-cell-needed" => {
                Some(super::part_dialog::field_label(&m.field))
            }
            _ => None,
        };
        let out = draft_refusal(e);
        let words = match &out {
            Outcome::Refused { reason } => strings::render(reason),
            Outcome::Failed { message } => message.clone(),
            Outcome::Done => String::new(),
        };
        open.error = Some(match column {
            Some(c) => strings::format(key!("part-form-message"), &[&c, &words]),
            None => words,
        });
        out
    }

    /// Save of a part of My parts ([`ShellModel::save_own`]): its next version written and the project's copy brought to
    /// it in one step, or the question first where that changes what is drawn or connected.
    fn parts_save_mine(&mut self, confirm: bool) -> Outcome {
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::Done;
        };
        let (title, sheet) = (open.title_text(), open.sheet.clone());
        let said = strings::format(key!("parts-saved-mine"), &[&strings::render(&title)]);
        match self.save_own(&[sheet], (&title, said), confirm) {
            Ok(out) => out,
            Err((_, e)) => self.save_refused(e),
        }
    }

    /// Save of a part only in this project: its correction (`part.edit_copy`, in place) committed at once, the toast
    /// naming the devices that use it; or the question first where it changes what is drawn or connected.
    fn parts_save_here(&mut self, confirm: bool) -> Outcome {
        let Some(session) = self.parts_session() else {
            return Outcome::Done;
        };
        let Some(open) = self.parts_place.as_deref().and_then(|p| p.sheet.as_ref()) else {
            return Outcome::Done;
        };
        let (title, title_text) = (open.title(), open.title_text());
        let plan = match session.part_edit_plan(&open.sheet) {
            Ok(plan) => plan,
            Err(e) => return self.save_refused(e),
        };
        // A correction the project refuses asks whatever `confirm` says: the question says why, and nothing is done.
        if plan.asks_first() && (!confirm || plan.refused.is_some()) {
            let card = PartCard {
                blocked: plan.refused.clone(),
                title: title_text,
                fields: card_fields(Some(session), &plan.fields),
                devices: self.device_words(plan.devices.iter().map(|d| d.as_uuid())),
                pins: self.pin_lines(plan.pins.iter().map(|(d, c)| (d.as_uuid(), c))),
                removed: plan.bom_removed.clone(),
                added: plan.bom_added.clone(),
                changed: plan.bom_changed.clone(),
                lost: plan.lost.clone(),
                drawn: self.drawing_lines(plan.drawn.iter().map(|(d, c)| (d.as_uuid(), c)), &plan.kept),
                boxes: [
                    self.box_words(&plan.boxes),
                    self.symbol_words(&plan.symbols),
                    self.own_symbol_words(&plan.own_symbols),
                ]
                .concat(),
                kept: Vec::new(),
                fork: plan.fork.is_some(),
                saves: Vec::new(),
                held: Vec::new(),
            };
            return self.ask_save(card, confirm);
        }
        let out = self.run_commit(&plan.command);
        if out != Outcome::Done {
            return out;
        }
        let devices = self.device_words(plan.devices.iter().map(|d| d.as_uuid()));
        let said = if devices.is_empty() {
            strings::format(key!("parts-saved-here-unused"), &[&title])
        } else {
            strings::render(&strings::counted(
                crate::count_key!("parts-saved-here"),
                devices.len(),
                vec![
                    ew_api::TextArg::Plain(title.clone()),
                    ew_api::TextArg::Plain(devices.join(", ")),
                ],
            ))
        };
        self.notify(said, true);
        if let Some(open) = self.open_mut() {
            open.changed = false;
        }
        self.parts_refresh();
        Outcome::Done
    }

    /// Save of a new part: into My parts and the project (`Session::new_part_command`), in one undo step. From the part
    /// dialog the part is given to its devices and the place gives way to the page; from a form, the form is back with
    /// the part chosen; with `another` a new part like this one but for its number and its cross-section opens (the
    /// next size of a series); else the place shows the saved part.
    fn parts_save_new(&mut self, another: bool) -> Outcome {
        let alone = self.parts_without_project();
        let (Some(session), Some(place)) = self.parts_session_mut() else {
            return Outcome::Done;
        };
        let Some(open) = place.sheet.as_ref() else {
            return Outcome::Done;
        };
        let item = open.sheet.copy;
        // With no project the part goes into My parts alone (the library's ID kept to show it from there); else into
        // My parts and the project by the command.
        let made = if alone {
            (session.new_part_in_my_parts(&open.sheet))
                .map(|(lib, name)| (None, Some(name), Some(lib), Vec::new()))
        } else {
            (session.new_part_command(&open.sheet))
                .map(|made| (Some(made.command), made.library, None, made.with))
        };
        let (command, library, mine, with) = match made {
            Ok(made) => made,
            Err(e) => return self.save_refused(e),
        };
        let out = command.as_ref().map_or(Outcome::Done, |c| self.run_commit(c));
        if out != Outcome::Done {
            if let Some(open) = self.open_mut() {
                open.error = Some(match &out {
                    Outcome::Refused { reason } => strings::render(reason),
                    Outcome::Failed { message } => message.clone(),
                    Outcome::Done => String::new(),
                });
            }
            return out;
        }
        let open = self
            .parts_place
            .as_deref_mut()
            .and_then(|p| p.sheet.take())
            .expect("checked");
        let number = open.sheet.text("part_number").trim().to_owned();
        let toast = match &library {
            // With no project open it is in My parts alone.
            Some(_) if alone => strings::format(key!("parts-saved-mine"), &[&number]),
            Some(name) if !with.is_empty() => strings::format(
                key!("toast-part-new-library-with"),
                &[&number, name, &with.join(", ")],
            ),
            Some(name) => strings::format(key!("toast-part-new-library"), &[&number, name]),
            None => strings::format(key!("toast-part-new"), &[&number]),
        };
        self.notify(toast, true);
        self.libraries_changed();
        if another {
            return self.parts_new_like(open);
        }
        if let Some((waiting, field)) = self.parts_place.as_deref_mut().and_then(|p| p.under.pop()) {
            return self.back_to_waiting(waiting, &field, Some(&number));
        }
        let origin = self
            .parts_place
            .as_deref()
            .map(|p| p.origin.clone())
            .unwrap_or(Origin::Project);
        match origin {
            Origin::Form(form) => {
                self.parts_place = None;
                match open.bus_part {
                    Some(b) => self.bus_part_made(*form, &number, b.field),
                    None => self.cable_type_made(*form, &number),
                }
                Outcome::Done
            }
            Origin::Chooser(mut chooser) => {
                // Save and use for: the part goes to the devices it was chosen for, and the place gives way.
                self.parts_place = None;
                chooser.query.text = number.clone();
                chooser.cursor = None;
                self.dialog = Some(Dialog::PartChoose(chooser));
                self.dialog_gen += 1;
                self.part_refresh();
                let pick = Map::from_iter([("part".to_owned(), Value::String(number))]);
                self.act_part_pick(&pick)
            }
            Origin::Browser => {
                // Made from a page's device browser: back to the page, where Device from part offers it.
                self.parts_place = None;
                Outcome::Done
            }
            Origin::Station => {
                // Made from the view of a station not made yet with its empty head chosen, a part that can head a
                // station is its head; else the part stands in the view's catalogue, offered.
                self.parts_place = None;
                let from_head = self
                    .station_tab()
                    .is_some_and(|t| t.cursor == Some(crate::area::StationCursor::Head));
                if from_head && self.station_draft().is_some_and(|d| d.head.is_none()) {
                    let head = Map::from_iter([("head".to_owned(), Value::String(number))]);
                    let _ = run_handler!(self, "plc.rack_set", &head);
                }
                Outcome::Done
            }
            Origin::Project | Origin::Finding { .. } => {
                let saved = self.parts_session().and_then(|session| match mine {
                    Some(lib) => session.library_part_draft(lib, item).ok(),
                    None => {
                        let q = session.query();
                        let copy = (q.parts().iter())
                            .find(|(_, c)| c.item.part_number.as_str() == number)
                            .map(|(id, _)| id.as_uuid())?;
                        session.part_draft(copy).ok()
                    }
                });
                if let Some(sheet) = saved {
                    self.open_sheet(sheet, None);
                }
                self.parts_refresh();
                Outcome::Done
            }
        }
    }

    /// The sheet that waited under a part made in passing, open again: its field `field` takes the part numbered
    /// `number` when it was saved.
    fn back_to_waiting(&mut self, waiting: OpenSheet, field: &str, number: Option<&str>) -> Outcome {
        if let Some(place) = self.parts_place.as_deref_mut() {
            place.sheet = Some(waiting);
        }
        if let Some(number) = number {
            let _ = self.act_parts_field(&Map::from_iter([
                ("field".to_owned(), Value::String(field.to_owned())),
                ("value".to_owned(), Value::String(number.to_owned())),
            ]));
        }
        self.parts_refresh();
        Outcome::Done
    }

    /// A new part like the saved `saved` but for its number and its cross-section (Save and add another size): its own
    /// item ID, the form's way back kept.
    fn parts_new_like(&mut self, saved: OpenSheet) -> Outcome {
        let Some(session) = self.parts_session() else {
            return Outcome::Done;
        };
        let mut sheet = saved.sheet.clone();
        sheet.copy = match session.new_part_draft() {
            Ok(d) => d.copy,
            Err(e) => return draft_refusal(e),
        };
        for field in ["part_number", "cable.csa"] {
            let _ = session.set_draft_field(&mut sheet, field, "");
        }
        sheet.messages.clear();
        self.open_sheet(sheet, saved.bus_part);
        Outcome::Done
    }
}

impl ShellModel {
    /// The schematic picture of the open sheet's part as its texts give it now (doc 07 §5.6): its pieces drawn by
    /// their functions' symbols, the piece `mark` names in its colour; while the texts do not read, as they last read.
    pub fn part_schematic(
        &self,
        sheet: &PartSheet,
        mark: Option<(usize, ew_dl::Color)>,
    ) -> Option<(ew_dl::DisplayList, (ew_units::Nm, ew_units::Nm))> {
        let session = self.parts_session()?;
        let last = (self.parts_place.as_deref())
            .and_then(|p| p.sheet.as_ref())
            .filter(|o| o.sheet.copy == sheet.copy && !session.sheet_reads(sheet))
            .map(|o| o.sheet.read());
        // A part drawn as a box: its box with its pins, as the page lays it out; else its pieces' symbols.
        sheet.box_picture().or_else(|| match last {
            Some(part) => session.part_schematic(part, mark),
            None => session.part_schematic(&session.sheet_part(sheet), mark),
        })
    }

    /// The open sheet's part "On a bus page" as its texts give it now (doc 10 §2.7): the bus symbol a bus page draws its
    /// devices with, his own or the program's; `None` for a part without network ports.
    pub fn part_bus_symbol(&self, sheet: &PartSheet) -> Option<ew_api::output::PartBusSymbol> {
        let session = self.parts_session()?;
        session.part_bus_symbol(&session.sheet_part(sheet))
    }
}
