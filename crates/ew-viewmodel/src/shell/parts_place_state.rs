// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The state of Parts, the one place for parts (doc 07 §5): what the frame holds in `Frame::parts_place` and the types
//! it is made of: where the person came from, the open part's sheet, the list's groups, the set an import brought, the
//! Symbols shelf and several parts selected at once. What the place does, its actions, is parts'.

use super::forms::FormDialog;
use super::part_chooser::PartChooser;
use super::parts_map::PartsMap;
use crate::count_key;
use crate::key;
use crate::strings;
use crate::strings::Key;
use ew_api::output::Uuid;
use ew_api::part_fields::{Group, Lack};
use ew_api::parts::{Lives, PartFound, PartScope};
use ew_api::{DraftMessage, PartSheet};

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
    /// New part… of a list of the Drive card (doc 11 §7.1 rule 15): Save returns to the card with the part chosen in
    /// that list by its copy, Back without it.
    Drive {
        /// The member of `fluid.drive_set` the list sets (`actuator`, `speed_part`, `sensor_part`).
        field: &'static str,
        /// The list's label, which the strip names.
        list: crate::strings::Key<'static>,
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
    /// A new part made from one the project uses (Make my own from it): that part's copy and what uses it in words (its
    /// devices, its strips, its other uses: `Session::part_uses`), which Save and use for gives the new one.
    pub instead: Option<(Uuid, String)>,
    /// Whether Save and use for is then the main button: he came to Parts for the part it was made from. Else he looked
    /// that part up as a template, Save is the main button and Save and use for stands beside it.
    pub use_first: bool,
    /// Why the devices it is made for (the chooser's, or those of the part in `instead`) cannot take it as its texts
    /// give it now (`Session::target_refusal`): only without a reason does Save give it to them.
    pub not_taken: Option<ew_api::Text>,
    /// The makers the Manufacturer field offers.
    pub manufacturers: Vec<String>,
    /// The symbols each piece can be drawn with, by its address and its name, the starter's first
    /// (`Session::piece_symbols`): the Symbol cell's choices.
    pub piece_symbols: Vec<Vec<(String, String)>>,
    /// What the last Import outline… left out or took as chosen ([`OpenSheet::outline_report`]).
    pub outline_notes: Vec<ew_api::import::ReportEntry>,
    /// The refusal of the last Save.
    pub error: Option<SheetRefusal>,
    /// What a refused Save or Keep put among the sheet's messages, which the next one takes off first.
    pub step_message: Option<DraftMessage>,
    /// How many Saves of this opening were refused, and the field of the last refusal that names one, which the window
    /// brings into view once for each: a cell far down a table is not left out of sight.
    pub refused: (u64, Option<String>),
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
    /// number (its maker before it where another maker's part has the same), which the field takes, and its row in words.
    pub named: Vec<(&'static str, Vec<(String, String)>)>,
    /// Where Listed under proposes the part is listed while it names nothing (`ew_api::Session::proposed_category`):
    /// shown greyed in the empty field, the person's to type; Save writes only what he names.
    pub proposed_category: Option<String>,
}

impl OpenSheet {
    /// The Import report of the sheet's outline in the window's language, a line per finding of its drawing; empty for
    /// a sheet whose outline was not imported since it was opened, and once Remove took the outline out.
    pub fn outline_report(&self) -> Vec<String> {
        if self.sheet.outline.is_empty() {
            return Vec::new();
        }
        let lang = strings::rule_language();
        (self.outline_notes.iter())
            .map(|e| ew_api::import::said(&e.say, lang))
            .collect()
    }

    /// The label of Save and use for: of a new part made from one the project uses, where what uses it can take it.
    pub fn use_label(&self) -> Option<String> {
        let (_, users) = self.instead.as_ref().filter(|_| self.not_taken.is_none())?;
        Some(strings::format(key!("parts-save-use"), &[users]))
    }

    /// Where the part is listed by its main function, as a person reads it: the browser's group and the function in words
    /// ("Cylinders · Cylinder, double-acting"), in the window's language. `None` for a part listed elsewhere, whose
    /// Listed under is the person's own words, and for one without a function.
    pub fn listed_words(&self) -> Option<String> {
        let function = self.sheet.main_function();
        let typed = self.sheet.text("category").trim();
        let category = match self.proposed_category.as_deref() {
            Some(proposed) if typed.is_empty() => proposed,
            _ => (function.as_ref())
                .map(|(c, _)| c.as_str())
                .filter(|c| *c == typed)?,
        };
        let group = category.split('/').next()?;
        let group = crate::tools::category_words(group).unwrap_or(group);
        Some(match &function {
            Some((_, words)) => format!("{group} \u{b7} {}", crate::strings::render(words)),
            None => group.to_owned(),
        })
    }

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
    /// keyword that starts with it. On a pneumatic part the pieces its card is for come first (doc 07 §5.14 rule 2),
    /// the card of the part's kind, else of the start it began from. The piece chosen for a sensor's waiting wires
    /// lists the functions with electrical pins alone, those with points of the wires' names first, then the sensors' and
    /// the contacts (doc 07 §5.14.5 rule 1).
    pub fn piece_choices(&self, piece: usize) -> Vec<PieceChoice> {
        let typed = (self.piece_filter.as_ref())
            .filter(|(p, _)| *p == piece)
            .map(|(_, t)| t.as_str())
            .unwrap_or_default();
        let mut choices = crate::shell::what_picker::filter_choices(typed, false);
        if self.sheet.piece_takes_wires(piece) {
            choices.retain(|c| ew_api::part_pieces::has_electrical_pins(&c.key));
        }
        let card = (self.sheet.pneumatic_kind()).or_else(|| self.sheet.start.and_then(|s| s.kind));
        if let Some(kind) = card {
            choices.sort_by_key(|c| !ew_api::part_pieces::piece_is_for(&c.key, kind));
        }
        if self.sheet.piece_takes_wires(piece) {
            let waiting = self.sheet.waiting_pins();
            choices.sort_by_key(|c| ew_api::part_pieces::wires_piece_order(&c.key, &waiting));
        }
        choices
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
            return Some(error.words(field_label));
        }
        let m = (self.sheet.messages.iter().rev()).find(|m| !m.field.starts_with("plc."))?;
        Some(strings::format(
            key!("part-form-message"),
            &[&field_label(&m.field), &strings::render(&m.text)],
        ))
    }

    /// What the field at `path` says (doc 07 §5.4, §5.7): why its text cannot be read, else what follows while it is
    /// empty, of every feature that reads it (the mark in the field, its sentences in the bubble); at a cylinder's
    /// piston and stroke also what its type reads (doc 07 §5.14.3 rule 6): a note where nothing else is said, else
    /// added to what is.
    pub fn field_says(&self, path: &str) -> Option<Says> {
        if let Some(says) = Says::refused(&self.sheet, path) {
            return Some(says);
        }
        let declared = declared_path(path);
        let says = says_of(&self.lacks, |f| f.path == declared, false);
        let Some(read) = self.sheet.type_says(path).map(|t| strings::render(&t)) else {
            return says;
        };
        Some(match says {
            Some(mut says) => {
                says.whole = format!("{} {read}", says.whole);
                says
            }
            None => Says {
                kind: SaysKind::Note,
                line: read.clone(),
                whole: read,
            },
        })
    }

    /// What Ready for's row `ready` says besides its lacks: where it lacks a cylinder's piston or stroke and the type
    /// reads nothing, how a type is read (doc 07 §5.14.3 rule 6).
    pub fn ready_note(&self, ready: &ew_api::part_fields::Ready) -> Option<String> {
        let ew_api::part_fields::Readiness::Lacks(lacks) = &ready.state else {
            return None;
        };
        (lacks.iter().flat_map(|l| l.fields.iter()))
            .find_map(|f| self.sheet.type_says(f.path))
            .map(|t| strings::render(&t))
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
                && f.has.holds(part, &self.sheet.fndefs)
        })
    }

    /// What the form of group `group` (its pieces, its levels, its box's pins, its cores, its ports, its channels)
    /// says on the one line at its foot: what follows while a member that no field or table of the sheet shows is
    /// empty, the members named first. Under On the schematic the coil pieces that went with a valve function come
    /// first (doc 07 §5.14 rule 4), what else it says after them in the whole.
    pub fn form_says(&self, group: Group) -> Option<Says> {
        // What a pin cannot give stands before all else (doc 08 §14.6 rule 1).
        let refused =
            (self.sheet.messages.iter()).find(|m| group == Group::Schematic && m.field.starts_with("pins["));
        if let Some(m) = refused {
            return Some(Says::error(&m.text));
        }
        let says = self.lacks_of_form(group);
        let mut gone: Vec<String> = (self.sheet.coils_gone.iter())
            .filter(|_| group == Group::Schematic)
            .map(|(solenoid, pins)| {
                strings::format(
                    key!("parts-pieces-coil-gone"),
                    &[solenoid, &strings::and_list(pins)],
                )
            })
            .collect();
        // Two pins of one name on a box are one connection point (doc 07 §2.5): said under the pins.
        let pins = &self.sheet.pins;
        let twice = (pins.iter().enumerate())
            .any(|(i, p)| !p.name.is_empty() && pins[..i].iter().any(|q| q.name == p.name));
        if group == Group::Schematic && twice && self.sheet.drawn_as_box() {
            gone.push(strings::text(key!("parts-pins-one-point")).to_owned());
        }
        if gone.is_empty() {
            return says;
        }
        let line = gone.join(" ");
        Some(match says {
            Some(s) => Says {
                kind: s.kind,
                whole: format!("{line} {}", s.whole),
                line,
            },
            None => Says {
                kind: SaysKind::Note,
                whole: line.clone(),
                line,
            },
        })
    }

    /// What the lacks say on the line of the form of group `group` ([`OpenSheet::form_says`]).
    fn lacks_of_form(&self, group: Group) -> Option<Says> {
        let in_table = |p: &str| {
            self.sheet
                .tables
                .iter()
                .any(|t| p.starts_with(&format!("{}[", t.path)))
        };
        let shown_as_field = |p: &str| {
            ew_api::identity_fields().any(|f| f == p)
                || self.sheet.rows.iter().any(|r| r.path == p)
                || p == declared_path("cable.csa")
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

/// What the tick Pre-assembled of the cable part `sheet` and its Sold by say of each other, on the line under the tick
/// (doc 08 §7.3): which of them the last change of the other set, or that the part holds both.
pub fn tick_and_unit_says(sheet: &ew_api::PartSheet) -> Option<Says> {
    use ew_api::TickAndUnit as T;
    let (kind, key) = match sheet.tick_and_unit()? {
        T::SoldByPiece => (SaysKind::Note, key!("parts-cable-sold-by-piece")),
        T::TickOff => (SaysKind::Note, key!("parts-cable-tick-off")),
        T::Both => (SaysKind::Warning, key!("parts-cable-tick-and-metre")),
    };
    let line = strings::text(key).to_owned();
    Some(Says {
        kind,
        whole: line.clone(),
        line,
    })
}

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
        let words = strings::sentence_start(&strings::render(text)).into_owned();
        Says {
            kind: SaysKind::Error,
            line: words.clone(),
            whole: words,
        }
    }
}

/// The declared path of a sheet's field (`tech:power` is `tech_data.power`, a cell `cp_pattern[2].csa_min` its column
/// `cp_pattern[].csa_min`, the cable form's `cable.csa` the cross-section of its cores).
pub fn declared_path(path: &str) -> String {
    let path = match path.strip_prefix("tech:") {
        Some(key) => format!("tech_data.{key}"),
        None if path == "cable.csa" => "sections.cable_cores[].csa".to_owned(),
        None => path.to_owned(),
    };
    ew_api::part_fields::field(&path).map_or(path, |f| f.path.to_owned())
}

/// What `lacks` say of the fields `at` picks: a warning where a feature cannot do without one, else a note; the line
/// names the features ("Needed for: Wire ends, Clamp check"; "Uses a default: Wire routing"), with the fields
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
    /// What Incomplete narrows the list to: nothing, the parts that lack something, or those that lack one field.
    pub lacking: ew_api::parts::Lacking,
    /// The list's maker filter.
    pub maker: Option<String>,
    /// The list's rows, every part it finds: the window lays out the ones on screen.
    pub found: Vec<PartFound>,
    /// The count line's numbers: every part, those of My parts, those the project uses.
    pub counts: ListCounts,
    /// The makers of the parts the list finds without its maker filter, in their order: the Maker filter's choices.
    pub makers: Vec<String>,
    /// The parts opened lately, the latest first, by the copy each has or would have in the project (the list's group
    /// Recently opened).
    pub recent: Vec<Uuid>,
    /// The open part.
    pub sheet: Option<OpenSheet>,
    /// What New part… asks while no sheet is open.
    pub asking: Option<Asking>,
    /// The group of What is it? the question was opened at (`parts.new {group}`; New pneumatic part…'s Pneumatics,
    /// doc 07 §5.14 rule 1), with the number of that asking among the place's: the window brings it into view once for
    /// each.
    pub asked_at: (Option<ew_api::parts::StartGroup>, u64),
    /// The part he came to Parts for (Edit part…, a finding), by its copy; `None` where he came to look one up.
    pub came_for: Option<Uuid>,
    /// The sheets waiting under a part made in passing (doc 07 §5.5: a cabinet's mounting plate made from its field),
    /// each with the field that takes the new part: Save returns to it with the part chosen, Back without it.
    pub under: Vec<(OpenSheet, String)>,
    /// Whether the list shows the Symbols shelf (doc 07 §5.3), else the parts.
    pub shelf_symbols: bool,
    /// The Symbols shelf's rows, Recently drawn first.
    pub symbols: Vec<SymbolFound>,
    /// Whether the place stepped aside for a test placement of the drawing on a page: the page shows, the place and
    /// its drawing wait, and Back to the drawing returns.
    pub aside: bool,
    /// The set an import brought (doc 07 §5.9), shown in the list as the scope This import until it is saved or
    /// discarded.
    pub set: Option<Box<ImportSet>>,
    /// Several parts selected in the list, shown on one sheet of the fields they share (doc 07 §5.9).
    pub many: Option<Box<ManySheet>>,
    /// The list's groups folded shut, by their ids ([`ListGroup::id`]).
    pub folded: std::collections::BTreeSet<String>,
}

/// A group of the list (doc 07 §5.3): Recently opened, then the parts by what they are.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ListGroup {
    /// Recently opened.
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
    pub map: Option<PartsMap>,
    /// The file as it was read, to read again when the map changes.
    pub input: Option<ew_api::catalog::ImportInput>,
    /// The row shown as it will be, by its index among the rows.
    pub row: Option<usize>,
    /// The copies the open project holds of an EPLAN set's parts: how many, and how many of them would change.
    pub copies: Option<(usize, usize)>,
    /// The project's copies among them that stay as they are where the file says otherwise, by part number, each with
    /// what stays, in words.
    pub stays: Vec<(String, Vec<ew_api::Text>)>,
    /// An EPLAN file read for the open project's copies, which their update lays over them.
    pub held: Option<ew_api::catalog::PartsImport>,
    /// The opening of the project and its revision that `copies` and `stays` were counted at.
    pub counted: Option<(u64, u64)>,
    /// The shown row's part as its sheet reads it: each field with a value, by its path, and its text.
    pub texts: Vec<(&'static str, String)>,
    /// Ready for of the shown row's part.
    pub ready: Vec<ew_api::part_fields::Ready>,
    /// What is told of the whole set ([`ImportSet::read_lines`], [`ImportSet::row_lacks`]), made once and not at
    /// each frame; `None` where the set or the project's copies changed since.
    pub(crate) told: Option<Told>,
}

/// A line of What was read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReadLine {
    /// Whether it is of something not read or not taken: a file, or a refused row.
    pub not_taken: bool,
    /// Its words.
    pub text: String,
}

/// What is told of the whole set of an import: a pass over all its rows, made once.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Told {
    /// The language generation it was made in ([`strings::generation`]).
    pub(crate) generation: u64,
    /// Whether measured numbers wrote a decimal comma when it was made ([`strings::LengthOf::open_project`]).
    pub(crate) comma: bool,
    /// What was read, a line each ([`ImportSet::read_lines`]).
    pub(crate) lines: Vec<ReadLine>,
    /// Whether the part of each row lacks a datum ([`ew_api::parts_set::SetRow::lacks`]), by the row's index.
    pub(crate) lacking: Vec<bool>,
}

impl Told {
    /// Whether this summary was made for the window's current language generation and decimal mark.
    pub(crate) fn is_current(&self) -> bool {
        self.generation == strings::generation() && self.comma == strings::LengthOf::open_project().comma()
    }
}

impl ImportSet {
    /// What heads the set: the file's name for one file, or how many files were chosen, in the window's language.
    pub fn heading(&self) -> String {
        match self
            .set
            .as_ref()
            .and_then(ew_api::parts_set::PartsSet::file_count)
        {
            Some(n) => strings::format_count(count_key!("parts-set-files"), n),
            None => self.file.clone(),
        }
    }

    /// Whether the part of row `row` lacks a datum a feature cannot do without.
    pub fn row_lacks(&self, row: usize) -> bool {
        match &self.told {
            Some(t) => t.lacking.get(row) == Some(&true),
            None => self
                .set
                .as_ref()
                .and_then(|s| s.rows.get(row))
                .is_some_and(ew_api::parts_set::SetRow::lacks),
        }
    }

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
    /// Whether he drew it lately (the shelf's group Recently drawn).
    pub recent: bool,
}

/// What a row of the list says it lacks ([`PartsPlace::lack_line`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LackLine {
    /// The features it lacks for, each with its fields, and the fields that name a part no one holds, joined: what
    /// the window elides to its room.
    pub items: String,
    /// How many more features ("and 2 more"), which the window shows whatever it elides.
    pub more: Option<String>,
    /// The field a click on the line opens the sheet at; `None` for a part he cannot edit (a library's), which opens
    /// where Make my own stands.
    pub field: Option<&'static str>,
}

impl LackLine {
    /// The line whole: its items, then how many more.
    pub fn said(&self) -> String {
        match &self.more {
            Some(more) => format!("{}{LACK_BETWEEN}{more}", self.items),
            None => self.items.clone(),
        }
    }
}

/// What stands between two items of a lack line.
pub const LACK_BETWEEN: &str = " \u{b7} ";

/// How few parts a field of `has` can concern, the fewest first: a kind's or a section's own, then the parts that mount
/// a certain way, the parts that stand in a cabinet, the parts with pins or drawn, and every part. A lack line names a
/// part's own lacks before those that every part of its sort shares (the clamps of every device of one's own).
fn narrowness(has: ew_api::part_fields::Has) -> u8 {
    use ew_api::part_fields::Has as H;
    match has {
        H::Kinds(_)
        | H::Listed
        | H::Fluid
        | H::Pneumatic(_)
        | H::Barbed
        | H::ThreadedFitting
        | H::StemFitting
        | H::StemlessFitting
        | H::Solenoids
        | H::Plc
        | H::Cylinder
        | H::DoubleActing => 0,
        H::Coloured | H::StripAccessory | H::NonBusCores => 0,
        H::Cutout | H::Behind => 1,
        H::Placed | H::Stands | H::Reaches | H::Mounted => 2,
        H::Wired | H::Drawn | H::Pinned | H::Clamps | H::Electric | H::Supply | H::Gives | H::Brings => 3,
        H::Every | H::Landed => 4,
    }
}

/// What a row of the list says it lacks while Incomplete narrows it (doc 07 §5.7): the features it lacks for, each
/// with its fields ("Cabinet layout: width, height · Hole table: holes"), those of the fewest parts first ([`narrowness`]),
/// at most two, then how many more, and the fields that name a part no one holds. `None` for a row that lacks nothing.
fn lack_line(row: &PartFound) -> Option<LackLine> {
    const SHOWN: usize = 2;
    let words = |fields: &[&'static ew_api::part_fields::PartField]| {
        let words: Vec<String> = (fields.iter())
            .map(|f| strings::render(&ew_api::part_fields::word_in(f.word)))
            .collect();
        words.join(", ")
    };
    // The features, each once with every field it lacks and how few parts the narrowest of them concerns (the field's
    // or its reader's), the fewest first, else in the order the part's lacks give them.
    let mut features: Vec<(
        ew_api::part_fields::Feature,
        Vec<&'static ew_api::part_fields::PartField>,
        u8,
    )> = Vec::new();
    for lack in row.lacks.iter().filter(|l| l.is_warning()) {
        let i = match features.iter().position(|(f, ..)| *f == lack.feature) {
            Some(i) => i,
            None => {
                features.push((lack.feature, Vec::new(), u8::MAX));
                features.len() - 1
            }
        };
        for field in &lack.fields {
            let on = (field.readers.iter())
                .filter(|r| r.feature == lack.feature)
                .map(|r| narrowness(r.on))
                .min();
            let rank = narrowness(field.has).min(on.unwrap_or(u8::MAX));
            features[i].2 = features[i].2.min(rank);
            if !features[i].1.contains(field) {
                features[i].1.push(field);
            }
        }
    }
    features.sort_by_key(|(.., rank)| *rank);
    let missing: Vec<&'static ew_api::part_fields::PartField> = (row.missing.iter())
        .filter_map(|p| ew_api::part_fields::field(p))
        .collect();
    let mut items: Vec<String> = (features.iter().take(SHOWN))
        .map(|(feature, fields, _)| {
            let feature = strings::render(&ew_api::part_fields::word(feature.word()));
            strings::format(key!("parts-lack-line-item"), &[&feature, &words(fields)])
        })
        .collect();
    if !missing.is_empty() {
        items.push(strings::format(
            key!("parts-lack-line-missing"),
            &[&words(&missing)],
        ));
    }
    if items.is_empty() {
        return None;
    }
    let more = features.len().saturating_sub(SHOWN);
    let first = (features.first().and_then(|(_, fields, _)| fields.first()))
        .or(missing.first())
        .map(|f| f.path);
    let editable = !matches!(row.lives, Lives::NotMine { .. });
    Some(LackLine {
        items: items.join(LACK_BETWEEN),
        more: (more > 0).then(|| strings::format(key!("parts-lack-line-more"), &[&more.to_string()])),
        field: first.filter(|_| editable),
    })
}

impl PartsPlace {
    /// What row `row` of the list says it lacks: while Incomplete narrows the list, else nothing ([`LackLine`]).
    pub fn lack_line(&self, row: &PartFound) -> Option<LackLine> {
        self.says_lack(row).then(|| lack_line(row)).flatten()
    }

    /// Whether [`Self::lack_line`] says something of `row`, without its words: what gives a row that is not on screen
    /// its height.
    pub fn says_lack(&self, row: &PartFound) -> bool {
        self.lacking == ew_api::parts::Lacking::Something
            && (row.lacks.iter().any(Lack::is_warning)
                || row
                    .missing
                    .iter()
                    .any(|p| ew_api::part_fields::field(p).is_some()))
    }

    /// The count at the heading of group `group` of the list, which shows `rows` rows: Recently opened its rows; a kind
    /// the whole kind, a part of it that stands under Recently opened too, as the Kind filter counts it.
    pub fn group_count(&self, group: &ListGroup, rows: usize) -> usize {
        match group {
            ListGroup::Recent => rows,
            ListGroup::Kind(k) => self.found.iter().filter(|f| f.offer.kind == *k).count(),
        }
    }

    /// The list's groups as the window shows them, each with its rows as indices into [`PartsPlace::found`] and whether
    /// it is folded: Recently opened, then a group per kind in the kinds' order, a part of Recently opened not again in its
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
            Origin::Drive { list, .. } => Some(strings::format(
                key!("parts-strip-drive"),
                &[strings::text(*list)],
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
            Origin::Form(_) | Origin::Drive { .. } => strings::text(key!("parts-back-without-it")),
        }
    }

    /// Whether the middle shows the set an import brought: it is there and no part is open.
    pub fn set_shown(&self) -> bool {
        self.sheet.is_none() && self.many.is_none() && self.set.is_some()
    }

    /// The label of Save: Save n to My parts for an import's set, Keep in my parts and save for several parts some of
    /// which are only in this project, Save and use for the chooser's target from a chooser and for the devices of the
    /// part the open one was made from where he came for that part and they can take it, else Save: a part made in
    /// passing for another part goes to that part, not to the devices.
    pub fn save_label(&self) -> String {
        if self.set_shown() {
            let n = self.set.as_deref().map_or(0, ImportSet::to_save);
            return strings::format(key!("parts-set-save"), &[&n.to_string()]);
        }
        if (self.many.as_deref()).is_some_and(|m| m.sheets.iter().any(|(_, l)| *l == Lives::OnlyHere)) {
            return strings::text(key!("parts-save-keep")).to_owned();
        }
        if !self.under.is_empty() || self.sheet.as_ref().is_some_and(|o| o.not_taken.is_some()) {
            return strings::text(key!("parts-save")).to_owned();
        }
        if let Some(label) = (self.sheet.as_ref().filter(|o| o.use_first)).and_then(OpenSheet::use_label) {
            return label;
        }
        match &self.origin {
            Origin::Chooser(c) if c.adds() => strings::format(key!("parts-save-add"), &[&c.target_text]),
            Origin::Chooser(c) => strings::format(key!("parts-save-use"), &[&c.target_text]),
            _ => strings::text(key!("parts-save")).to_owned(),
        }
    }
}

/// Several parts selected in the list, typed into together (doc 07 §5.9).
#[derive(Clone, PartialEq, Debug)]
pub struct ManySheet {
    /// The parts, as `parts.open` names them (`id:…`, `lib:…/…`), in the order they were selected.
    pub parts: Vec<String>,
    /// Each part's sheet and where it lives, in that order.
    pub sheets: Vec<(PartSheet, Lives)>,
    /// The fields they share, as the sheet names them, each with the text they all have or `None` ("mixed").
    pub fields: Vec<(String, Option<String>)>,
    /// Whether a value was typed since they were opened or saved.
    pub changed: bool,
    /// The refusal of the last Save or of a value.
    pub error: Option<SheetRefusal>,
}

impl ManySheet {
    /// The refusal of the last Save or of a value in the window's words, its field named as the sheet names it.
    pub fn error_words(&self) -> Option<String> {
        self.error.as_ref().map(|e| e.words(|f| self.words(f)))
    }

    /// The parts that are not the person's to change (a starter part, a library he cannot write), by number.
    pub fn not_his(&self) -> Vec<String> {
        self.sheets
            .iter()
            .filter(|(_, l)| matches!(l, Lives::NotMine { .. }))
            .map(|(s, _)| s.text("part_number").to_owned())
            .collect()
    }

    /// A shared field in words: a cell of the Connections table by its pin and its column (`Pin 1 · Clamp`), else
    /// [`field_words`].
    pub fn words(&self, field: &str) -> String {
        let cell = field
            .split_once('[')
            .and_then(|(table, rest)| rest.split_once("].").map(|(row, column)| (table, row, column)));
        let pin = cell.and_then(|(table, row, column)| {
            let key = self
                .sheets
                .first()?
                .0
                .table(table)?
                .keys
                .get(row.parse::<usize>().ok()?)?;
            Some((key.clone(), field_words(&format!("{table}[].{column}"))))
        });
        match pin {
            Some((pin, column)) => strings::format(key!("parts-many-cell"), &[&pin, &column]),
            None => field_words(field),
        }
    }

    /// Each part's number and where it lives in words.
    pub fn numbers(&self) -> Vec<(String, String)> {
        self.sheets
            .iter()
            .map(|(s, l)| (s.text("part_number").to_owned(), lives_word(l)))
            .collect()
    }
}

/// A field of a sheet in words: a declared field's word, a named technical value's, else the name.
pub fn field_words(field: &str) -> String {
    let path = match field.strip_prefix("tech:") {
        Some(key) => format!("tech_data.{key}"),
        None => field.to_owned(),
    };
    ew_api::part_fields::field(&path).map_or_else(
        || field.to_owned(),
        |f| strings::render(&ew_api::part_fields::word(f.word)),
    )
}

/// What a data sheet also calls the field `field` ("On a data sheet also: Weight"), for its label's tooltip; `None` where the sheets have the field's own word.
pub fn sheet_words(field: &str) -> Option<String> {
    let words = strings::lookup(ew_api::part_fields::field(field)?.sheet_words?)?;
    Some(strings::format(key!("parts-sheet-words"), &[words]))
}

/// What New bus cable… and New plug… make: a cable or a plug for a bus, and the form field it returns to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BusPart {
    /// A plug; else a bus cable.
    pub plug: bool,
    /// The Cable form's field the new part is chosen in (`part`, `plug_a`, `plug_b`).
    pub field: &'static str,
    /// A plug's cable outlet is angled; else straight.
    pub angled: bool,
    /// A plug with a programming socket.
    pub socket: bool,
}

/// The words of a draft field: a declared field's word (`part_number` is "Part number", `mech.width` "Width", a table's
/// cell `accessories[0].qty` its column's), a form's member by its form (`bus.1.ports` "Ports"), `tech:<key>` a
/// technical value's name ([`ew_api::part_fields::tech_word`]: `characteristic` is "Characteristic", a key of one's own
/// as written).
pub fn field_label(field: &str) -> String {
    if let Some(key) = field.strip_prefix("tech:") {
        return strings::render(&ew_api::part_fields::tech_word(key));
    }
    if let Some(member) = field.strip_prefix("plc.") {
        return plc_label(member).to_owned();
    }
    if let Some(member) = field.strip_prefix("cable.") {
        let member = member.split('.').next().unwrap_or_default();
        return cable_label(member).to_owned();
    }
    if field.starts_with("pins[") {
        return strings::text(key!("box-pin-gives")).to_owned();
    }
    if let Some((_, member)) = field.strip_prefix("bus.").and_then(|r| r.split_once('.')) {
        return bus_label(member).to_owned();
    }
    // A declared field, a row or a table's cell (`mech.width`, `accessories[0].qty`): its word.
    declared_word(field).unwrap_or_else(|| strings::field_label("part", field))
}

/// The word of the declared field `field` (a table's cell by its column: `accessories[0].qty` is
/// `accessories[].qty`), from the declaration of a part's fields.
pub(crate) fn declared_word(field: &str) -> Option<String> {
    declared_text(field).map(|t| strings::render(&t))
}

/// [`declared_word`] by key, worded where it is drawn.
pub(in crate::shell) fn declared_text(field: &str) -> Option<ew_api::Text> {
    let mut generic = String::with_capacity(field.len());
    let mut rest = field;
    while let Some((head, tail)) = rest.split_once('[') {
        generic.push_str(head);
        generic.push_str("[]");
        rest = tail.split_once(']').map_or("", |(_, t)| t);
    }
    generic.push_str(rest);
    let f = ew_api::part_fields::field(&generic)?;
    Some(strings::keyed(Key::run_time(f.word), Vec::new()))
}

/// The label of the sheet's PLC member `member` (`part-plc-<member>`).
pub fn plc_label(member: &str) -> &'static str {
    strings::text(Key::run_time(&format!("part-plc-{member}")))
}

/// The label of the sheet's cable member `member` (`part-cable-<member>`); the cores' own two words are the column
/// map's ([`ew_api::part_fields::cable_word`]).
pub fn cable_label(member: &str) -> String {
    match ew_api::part_fields::cable_word(member) {
        Some(word) => strings::render(&word),
        None => strings::text(Key::run_time(&format!("part-cable-{member}"))).to_owned(),
    }
}

/// The label of the sheet's bus member `member` (`part-bus-<member>`).
pub fn bus_label(member: &str) -> &'static str {
    strings::text(Key::run_time(&format!("part-bus-{member}")))
}

/// Why the last Save or value of a sheet was refused: the field it is about by its path, and why by key. Both are
/// worded where the sheet is drawn, so an open sheet's refusal follows a language switch.
#[derive(Clone, PartialEq, Debug)]
pub struct SheetRefusal {
    /// The field it names, by its path; `None` where it names none.
    pub field: Option<String>,
    /// Why: by key where the refusal has one, a command's failure in the words it was given.
    pub why: ew_api::Text,
}

impl SheetRefusal {
    /// The refusal of the outcome `out` of a Save or a value (a refusal by key, a failure in its words), naming `field`.
    pub(in crate::shell) fn of(out: &super::Outcome, field: Option<String>) -> Self {
        let why = match out {
            super::Outcome::Refused { reason } => reason.clone(),
            super::Outcome::Failed { message } => ew_api::Text::bare(message.clone()),
            super::Outcome::Done => ew_api::Text::bare(""),
        };
        Self { field, why }
    }

    /// In the window's words, the field first as `field_words` names it; without a field the refusal stands alone at
    /// the sheet's foot and starts as a sentence ([`strings::sentence_of`]).
    pub fn words(&self, field_words: impl Fn(&str) -> String) -> String {
        match &self.field {
            Some(field) => strings::format(
                key!("part-form-message"),
                &[&field_words(field), &strings::render(&self.why)],
            ),
            None => strings::sentence_of(&self.why),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SheetRefusal;
    use crate::strings;

    /// A refusal at the foot of a sheet stands alone and starts as a sentence, a command's words being lower-case to
    /// stand after a title; one that opens with a value of its own (a maker's name) keeps it as it was written.
    #[test]
    fn a_refusal_at_the_foot_starts_as_a_sentence_and_a_name_as_written() {
        let words = |why| SheetRefusal { field: None, why }.words(str::to_owned);
        assert_eq!(
            words(ew_api::Text::bare("the project has no part copy `1`")),
            "The project has no part copy `1`"
        );
        let exists = strings::static_key("error-part-exists").expect("the key of a part that exists");
        let named = words(strings::keyed(exists, vec!["CON-18-24".into(), "acme".into()]));
        assert!(named.starts_with("acme CON-18-24 "), "{named}");
    }
}
