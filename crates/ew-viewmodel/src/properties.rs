// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The property grid's panel model: the sheet the shell fetched, the focused
//! row, the edit buffer, the choices and popups, the inline preview card and the toast, and the pure rules over them —
//! the edit policy of FR-UI-044 ([`policy`]), the composition of a leaf into its settable member (`ew_api::output::table_edit::compose`), the
//! read-only reasons ([`read_only_reason`]) and where each row stands ([`plan`]).
//!
//! Only the shell (`ShellModel`'s `props.*` actions) calls the `Session`: once per sheet key for the sheet
//! (`Session::property_sheet`), once per edit for its preview (`Session::preview_with`), then the commit. The card is
//! the stand-in of the Preview tab; the toast of a commit with several targets is a notification of the
//! shell (`crate::notifications`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_api::Cost;
use ew_api::commands::{Command as _, JoinDevice};
use ew_api::output::Uuid;
use ew_dl::EntityRef;

use crate::canvas::PageId;
use crate::strings::Key;
use crate::{count_key, key};
pub use ew_api::output::{
    Category, EditRoute, FieldReadOnly, FieldType, PropRow, PropertySheet, Provenance, RowAction, RowLabel,
    RowValue, SheetSection, SheetWhat, SourceLink,
};
use serde_json::Value;

use crate::strings;
use crate::tools::PreviewState;

mod card;
pub mod plan;

pub use card::*;
pub use plan::{
    Block, Face, FactPart, Place, TopicLine, empty_act, example, face_of, fact_line, is_advanced, lay_out,
    lay_out_open, place_of, rows_on_show,
};

/// What the edit policy decides on a preview.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decision {
    /// Commit the kept preview at once.
    Direct,
    /// Show the card; the key names why.
    Card(Key<'static>),
    /// The preview failed: the row's error state, no card.
    Error,
}

/// The edit policy (FR-UI-044, §6.6): `targets` the command's targets, `identifier` whether the row is an outgoing
/// identifier, `tags` how many tags the preview's derived diff changes, `cost` the command's cost, `alone` whether
/// the preview changes the edited records only, no derived text (no tag, cross-reference text, wire or tube number) and its
/// command says nothing besides (no notice), `ok` whether the preview succeeded. Above [`ew_api::BULK_ABOVE`] targets an edit always goes through the card
/// (FR-UI-044 rule 1); a `Bulk` command's edit whose whole effect is the field itself commits as any other.
pub fn policy(targets: usize, identifier: bool, tags: usize, cost: Cost, alone: bool, ok: bool) -> Decision {
    if !ok {
        Decision::Error
    } else if targets > ew_api::BULK_ABOVE {
        Decision::Card(key!("reason-bulk"))
    } else if (identifier && targets > 1) || tags > 1 {
        Decision::Card(key!("reason-identifiers"))
    } else if cost == Cost::Bulk && !alone {
        Decision::Card(key!("reason-bulk-command"))
    } else {
        Decision::Direct
    }
}

/// What the sheet was fetched for: the project session, its revision, the records, their explicit terminal levels and
/// the language its words are in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct SheetKey {
    pub epoch: u64,
    pub rev: u64,
    pub ids: Vec<EntityRef>,
    /// Explicit terminal levels carried by the selection ([`crate::tools::Selection::decks`]): moving between two
    /// undrawn levels of one block fetches the sheet again.
    pub decks: BTreeMap<Uuid, BTreeSet<u8>>,
    /// The language generation ([`strings::generation`]): another language fetches the sheet again, with the same records.
    pub language: u64,
    /// What is chosen on the frame while Edit frame is active: the sheet is the frame's then.
    pub frame: Option<crate::tools::frame::FrameChoice>,
}

/// An open edit: the row and its buffer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EditBuffer {
    /// The row's key.
    pub row: String,
    /// The text as typed.
    pub buffer: String,
    /// The text the editor opened with when it showed the stored value: committing it unchanged writes nothing (the
    /// display form of a value need not parse back, a part's `<part number> (<manufacturer>)`).
    pub initial: Option<String>,
    /// Whether the person typed in it: the text of `initial` typed again confirms a value that is only derived.
    pub typed: bool,
}

/// What the choices under a field are for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ChoiceKind {
    /// Two readings of an ambiguous number: each value is the leaf's.
    Ambiguous,
    /// The switch between a neutral text and languages (FR-I18N-001): each value is the member's whole new value.
    MlTextSwitch,
    /// The options of a choice editor (doc 16 §6.3): an enum's words, the colour codes, the part copies, the structure nodes
    /// of a slot's aspect, filtered by the buffer (`Session::field_choices`); each value is the leaf's.
    Options,
}

/// The choices under a field.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Choices {
    /// The row's key.
    pub row: String,
    /// The texts and values, in order.
    pub items: Vec<(String, Value)>,
    /// Each item's secondary line, in the items' order (an address profile's reference under its name); empty
    /// when the items have none.
    pub details: Vec<String>,
    /// What they are for.
    pub kind: ChoiceKind,
    /// The highlighted item (Up, Down), if any.
    pub index: Option<usize>,
}

/// Whether a value type has a choice editor with options (doc 16 §6.3: a combo for enums and colours, a picker for part
/// copies, a page's or a report block's form and structure nodes).
pub fn has_options(ty: &FieldType) -> bool {
    matches!(
        ty.inner(),
        FieldType::Enum { .. } | FieldType::Colour | FieldType::Slot
    ) || matches!(ty.inner(), FieldType::Link { kind } if kind == "part" || kind == "form")
        || ty.is_part_uses()
}

/// The stored words a value of type `ty` is one of, where it is one of a set of words: an enumeration's, and the forms
/// of a tagged value that the grid can make (`default`, `child`; a form with members at their defaults,
/// [`ew_api::output::FieldType::form_value`]).
pub fn bare_words(ty: &FieldType) -> Vec<&str> {
    match ty.inner() {
        FieldType::Enum { options } => options.iter().map(String::as_str).collect(),
        FieldType::Variant(_) => ty.formable_forms(),
        _ => Vec::new(),
    }
}

/// The words a choice list of the field `path` of `kind` offers: an enumeration's, and every form of a tagged value that a
/// person can make: one with members at their defaults, one with a plain member typed after its word, one that the field's
/// typed reader reads after its word (`rack 3`).
pub fn offered_words<'t>(kind: &str, path: &str, ty: &'t FieldType) -> Vec<&'t str> {
    match ty.inner() {
        FieldType::Variant(forms) => forms
            .iter()
            .filter(|f| {
                ty.form_value(&f.name).is_some()
                    || f.payload.as_ref().is_some_and(FieldType::has_words_reader)
                    || (f.payload.is_some() && ew_api::output::typed_reader(kind, path))
            })
            .map(|f| f.name.as_str())
            .collect(),
        _ => bare_words(ty),
    }
}

/// The page's connection grid row, whose editor lists the grids in words.
pub(crate) const GRID_ROW: &str = "page/grid";

/// A free text's style row, whose editor lists the project's text styles by their names (the Text styles page's).
pub(crate) const STYLE_ROW: &str = "page_item/kind.free_text.style";

/// A page's Section row, whose editor lists the front matter and the sections; choosing one moves the page there.
pub(crate) const PAGE_SECTION_ROW: &str = "page/folio.section";

/// A terminal's Terminal strip row, whose editor lists the project's strips and New strip; choosing one moves it there.
pub(crate) const STRIP_ROW: &str = "device/terminal.strip";

/// The kind of the Properties section of the frame (its row keys are `frame/<section>.<row>`; its face's topics,
/// `crate::properties::plan::FRAME`, are the sections).
pub(crate) const FRAME_KIND: &str = "frame";

/// The frame's Columns and rows row: a click chooses the rulers.
pub(crate) const RULERS_ROW: &str = "frame/frame.rulers";

/// The frame's Give this page its own frame row.
pub(crate) const OWN_FRAME_ROW: &str = "frame/frame.own_frame";

/// The frame's Use the frames of a template… row.
pub(crate) const ADOPT_ROW: &str = "frame/frame.adopt";

/// The row key of Frame of the lists in the project's Properties.
pub(crate) const LISTS_FRAME_ROW: &str = "project/lists.form";

/// The row path of a field of the project's own: `own.<key>`.
pub(crate) const OWN: &str = "own.";

/// The row of Project properties ▸ Fields of your own that makes a new field.
pub(crate) const OWN_NEW_ROW: &str = "project/own.new";

/// Whether `row` is a field of the project's own or the row that makes one.
pub(crate) fn is_own_row(row: &PropRow) -> bool {
    row.path.starts_with(OWN)
}

/// Whether editing `row` opens a choice list ([`has_options`], the connection grid's words, a text's styles, a page's
/// section, a terminal's strip).
pub fn opens_choices(row: &PropRow) -> bool {
    // A tagged value that is one of its words, or that holds none (a device numbered by the default scheme), offers
    // them; one that holds more is typed (`1:5`).
    let word = matches!(row.ty.inner(), FieldType::Variant(_))
        && matches!(
            &row.value,
            RowValue::Absent
                | RowValue::One {
                    json: Value::String(_) | Value::Null,
                    ..
                }
        )
        && !bare_words(&row.ty).is_empty();
    has_options(&row.ty)
        || word
        || [GRID_ROW, STYLE_ROW, PAGE_SECTION_ROW, STRIP_ROW].contains(&row.key.as_str())
}

/// How an editable row's value is chosen, which its cell shows (so that a drop-down row does not look like
/// any other): from a list (a chevron, a combo box), or in a picker of parts ("…").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ValueChooser {
    /// A closed list: the words of an enumeration, the colours, the structure nodes, the grids.
    List,
    /// The part picker: a Parts row, a part link.
    Picker,
}

/// The way `row`'s value is chosen; `None` for a row typed as text or one that cannot be edited.
pub fn value_chooser(row: &PropRow) -> Option<ValueChooser> {
    if !row.actions.contains(&RowAction::Edit) || !opens_choices(row) {
        return None;
    }
    let part = row.ty.is_part_uses() || matches!(row.ty.inner(), FieldType::Link { kind } if kind == "part");
    Some(if part {
        ValueChooser::Picker
    } else {
        ValueChooser::List
    })
}

/// A popup of the grid.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Popup {
    /// The multi-language popup of a row.
    MlText {
        /// The row's key.
        row: String,
    },
    /// The row's actions as a list.
    Actions {
        /// The row's key.
        row: String,
        /// The highlighted action.
        index: usize,
    },
}

impl Popup {
    /// The transcript's word.
    pub fn word(&self) -> &'static str {
        match self {
            Popup::MlText { .. } => "mltext",
            Popup::Actions { .. } => "actions",
        }
    }

    /// The row the popup belongs to.
    pub fn row(&self) -> &str {
        match self {
            Popup::MlText { row } | Popup::Actions { row, .. } => row,
        }
    }
}

/// The grid's state in the shell.
#[derive(Default, Debug)]
pub struct PropertiesState {
    pub(crate) sheet: Option<Arc<PropertySheet>>,
    pub(crate) key: Option<SheetKey>,
    pub(crate) row: Option<String>,
    pub(crate) edit: Option<EditBuffer>,
    pub(crate) error: Option<(String, crate::strings::Kept)>,
    pub(crate) choices: Option<Choices>,
    pub(crate) popup: Option<Popup>,
    pub(crate) card: Option<Card>,
    pub(crate) notes: Vec<crate::strings::Kept>,
    /// `props.project` shows the project record until the selection changes or another page shows (the selection's
    /// generation and the page on show then).
    pub(crate) project_mode: Option<(u64, Option<PageId>)>,
    /// The selection generation and the page it was made on: the pane shows the selection only while that page is on
    /// show; a page change with nothing selected there shows the page's own sheet (window check, item 6).
    pub(crate) selection_page: Option<(u64, Option<PageId>)>,
    /// The text of the filter field (`props.filter`); it applies only while the field is on show.
    pub(crate) filter: String,
    /// The proposal of a refused tag-letter edit (FR-NUM-029): accepted by `props.accept_tag_proposal`.
    pub(crate) tag_proposal: Option<TagProposal>,
    /// The Medium row whose New medium… opened the form: the medium it makes is set there.
    pub(crate) medium_for: Option<String>,
    /// The step that typed the pressure of a medium several supplies give, while it is the next undo step:
    /// `fluid.medium_own` takes that pressure for its supply alone.
    pub(crate) pressure_typed: Option<crate::notifications::Validity>,
}

/// The proposal that comes with a tag-letter edit refused for a colliding counter (FR-NUM-029): the same letter with the counter left to online numbering, which gives the next free one. Accepting it is
/// one `fields.set_many` (the counter cleared, then the letter set), so the tag is not frozen.
#[derive(Clone, PartialEq, Debug)]
pub struct TagProposal {
    /// The row the refusal stands under.
    pub row: String,
    /// The proposed tag as the page prints it (`-102F2`).
    pub tag: String,
    /// The counter online numbering gives (`2`), for the toast.
    pub counter: String,
    /// The command that accepts it: the `fields.set_many`, or, for a join instead (an existing device's tag typed into
    /// the Tag field), the `rep.join_device`; `tag` is then that device's tag and `counter` empty.
    pub(crate) command: ew_api::AnyCommand,
    /// The revision the proposal was computed on: accepting it on another is refused.
    pub(crate) base_rev: u64,
}

impl TagProposal {
    /// Whether it is a join rather than a tag.
    pub fn join(&self) -> bool {
        self.command.name == JoinDevice::NAME
    }

    /// The button that accepts it: "Use -102F2", or "Join -K1" for a join.
    pub fn button_text(&self) -> String {
        strings::format(
            if self.join() {
                key!("props-join-tag")
            } else {
                key!("props-use-tag")
            },
            &[&self.tag],
        )
    }
}

impl PropertiesState {
    /// The sheet on show.
    pub fn sheet(&self) -> Option<&PropertySheet> {
        self.sheet.as_deref()
    }

    /// The open edit.
    pub fn edit(&self) -> Option<&EditBuffer> {
        self.edit.as_ref()
    }

    /// Shows `message` as the error under the row `row`, starting with a capital: the line stands on its own under the
    /// row, and the commands' texts are lowercase ([`crate::strings::sentence_start`]). A text by key follows a switch
    /// of the language; words made in one are dropped by it.
    pub(crate) fn set_error(&mut self, row: impl Into<String>, message: impl Into<crate::strings::Kept>) {
        self.error = Some((row.into(), message.into()));
    }

    /// The error under a field in the window's language: (row key, message).
    pub fn error(&self) -> Option<(&str, String)> {
        let (row, message) = self.error.as_ref()?;
        let words = message.words()?;
        Some((row.as_str(), crate::strings::sentence_start(&words).into_owned()))
    }

    /// The proposal of a refused tag-letter edit, if any.
    pub fn tag_proposal(&self) -> Option<&TagProposal> {
        self.tag_proposal.as_ref()
    }

    /// The choices under a field.
    pub fn choices(&self) -> Option<&Choices> {
        self.choices.as_ref()
    }

    /// The open popup.
    pub fn popup(&self) -> Option<&Popup> {
        self.popup.as_ref()
    }

    /// The preview card.
    pub fn card(&self) -> Option<&Card> {
        self.card.as_ref()
    }

    /// The notes of the last commit (confusable code points, an alias that resolved a node) in the window's language.
    pub fn notes(&self) -> Vec<String> {
        self.notes
            .iter()
            .filter_map(crate::strings::Kept::words)
            .collect()
    }

    /// The text of the filter field; `Whole::properties_filter` is the filter in force.
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// The row the cursor was moved to, if it still exists.
    pub fn moved_row(&self) -> Option<&str> {
        self.row.as_deref()
    }
}

/// Where a read-only row is changed instead (`Whole::row_offer`): a button under the row's refusal, its label and
/// the actions it runs in order.
#[derive(Clone, PartialEq, Debug)]
pub struct RowOffer {
    /// The button's words.
    pub label: String,
    /// The actions with their parameters.
    pub steps: Vec<(&'static str, Value)>,
}

/// One row on show with its section.
#[derive(Clone, Copy, Debug)]
pub struct VisibleRow<'s> {
    /// The section.
    pub section: &'s SheetSection,
    /// The row.
    pub row: &'s PropRow,
}

/// The categories of a section in display order with their rows (each category once, rows in sheet order).
pub fn categories(section: &SheetSection) -> Vec<(Category, Vec<&PropRow>)> {
    let mut out: Vec<(Category, Vec<&PropRow>)> = Vec::new();
    for r in &section.rows {
        match out.iter_mut().find(|(c, _)| *c == r.category) {
            Some((_, rows)) => rows.push(r),
            None => out.push((r.category, vec![r])),
        }
    }
    out
}

/// The number of Advanced rows of `sheet` that the Properties filter `filter` leaves (the "Show advanced (n)" link,
/// which goes at 0: under a filter the link toggled to "Hide advanced (2)" and no row came).
pub fn advanced_count(sheet: &PropertySheet, filter: &str) -> usize {
    sheet
        .sections
        .iter()
        .flat_map(|s| s.rows.iter().map(move |r| (s, r)))
        .filter(|(s, r)| is_advanced(r) && row_matches(s, r, filter))
        .count()
}

/// The rows of one group that the Properties filter `filter` keeps: those it matches ([`row_matches`]) and, among
/// the group's rows, their parents, so that two rows on show never share a label without their parents (doc
/// 16a §6.8: "Party 2" above its "Personal data"), and their children, so that a group's head the filter names never
/// stands without its rows ("Rail fixing" with its Screw, its spacing and its distance from the ends).
pub fn filtered<'r>(section: &SheetSection, rows: Vec<&'r PropRow>, filter: &str) -> Vec<&'r PropRow> {
    let matched: Vec<&str> = rows
        .iter()
        .filter(|r| row_matches(section, r, filter))
        .map(|r| r.path.as_str())
        .collect();
    let parent_of = |parent: &str, child: &str| {
        child.len() > parent.len()
            && child.starts_with(parent)
            && matches!(child.as_bytes()[parent.len()], b'.' | b'[')
    };
    rows.into_iter()
        .filter(|r| {
            row_matches(section, r, filter)
                || matched
                    .iter()
                    .any(|m| parent_of(&r.path, m) || parent_of(m, &r.path))
        })
        .collect()
}

/// Whether `row` matches the Properties filter `filter`: an empty filter matches every row, else the row's label or
/// its value text contains the filter, case-folded.
pub fn row_matches(section: &SheetSection, row: &PropRow, filter: &str) -> bool {
    let filter = filter.trim();
    if filter.is_empty() {
        return true;
    }
    let needle = filter.to_lowercase();
    row_label(section, row).to_lowercase().contains(&needle)
        || value_text(row).to_lowercase().contains(&needle)
}

/// The section and row of `key`.
pub fn find_row<'s>(sheet: &'s PropertySheet, key: &str) -> Option<(&'s SheetSection, &'s PropRow)> {
    sheet
        .sections
        .iter()
        .find_map(|s| s.rows.iter().find(|r| r.key == key).map(|r| (s, r)))
}

/// Whether a row is a derived row (doc 16 §6.2).
pub fn is_derived(row: &PropRow) -> bool {
    row.key.contains("/derived.")
}

/// Whether a row is a library item's (`<kind>/derived.item_<name>`, the sheet of a macro or a library copy): its value
/// belongs to the item in its library, not to the project.
pub(crate) fn of_library(row: &PropRow) -> bool {
    row.key.contains("/derived.item_")
}

/// The path a row's label is made from: a derived row's own name (`derived.csa`), else its path.
pub trait LabelPath {
    /// The path.
    fn path_for_label(&self) -> String;
}

impl LabelPath for PropRow {
    fn path_for_label(&self) -> String {
        match self.key.split_once('/') {
            Some((_, rest)) if rest.starts_with("derived.") => rest.to_owned(),
            _ => self.path.clone(),
        }
    }
}

/// The label of a row in the UI language (`Function text`, `Cross-section`): the words its [`RowLabel`] holds, rendered
/// now, so a language switch needs no new row; a field of the catalogue by the text its kind and path name
/// ([`strings::field_name`]); a list item's name that another item holds too followed by that text ("Sample Designer
/// (Party 4)").
pub fn row_label(section: &SheetSection, row: &PropRow) -> String {
    strings::render(&row_label_text(section, row))
}

/// [`row_label`] by key: what a card keeps of a row's label, worded where the card's toast says it.
pub fn row_label_text(section: &SheetSection, row: &PropRow) -> ew_api::Text {
    let field = || strings::field_name_text(&section.kind, &row.path_for_label());
    match row.label.text() {
        Some(name) if row.label.is_shared() => strings::keyed(
            key!("props-shared-name"),
            vec![
                ew_api::TextArg::Text(name.clone()),
                ew_api::TextArg::Text(field()),
            ],
        ),
        Some(words) => words.clone(),
        None => field(),
    }
}

/// Writes a connection's Kind in words (never as `{"bus":{}}`): its variant, as a word or the one member of
/// a variant with data, by its `choice-connection-kind-<word>` text (Wire, Bus line, Tube, Bridge) where the text is
/// raw data or the bare word. The JSON value is unchanged.
pub fn connection_kind_in_words(sheet: &mut PropertySheet) {
    for row in sheet.sections.iter_mut().flat_map(|s| s.rows.iter_mut()) {
        if row.key != "connection/kind" {
            continue;
        }
        if let RowValue::One { json, text } = &mut row.value {
            let word = match json {
                Value::String(w) => Some(w.clone()),
                Value::Object(m) if m.len() == 1 => m.keys().next().cloned(),
                _ => None,
            };
            // A text already in words (a core by its cable's tag and identification, `-1W1 BN`) stays.
            if let Some(w) = word.filter(|w| text.starts_with('{') || text == w) {
                *text = strings::field_choice_text("connection", "kind", &w);
            }
        }
    }
}

/// Writes a fluid port that carries no medium as what to do: set one at the air supply; and a bus device's
/// PLC row while it is in none. The JSON value is unchanged.
pub fn ports_in_words(sheet: &mut PropertySheet) {
    for row in sheet.sections.iter_mut().flat_map(|s| s.rows.iter_mut()) {
        if let RowValue::One { json, text } = &mut row.value
            && row.key.starts_with("device/derived.port[")
            && json.get("medium").is_some_and(Value::is_null)
            && row.words.is_empty()
        {
            *text = strings::text(key!("props-port-no-medium")).to_owned();
        }
        // A bus device in no PLC: what to do, as its choices do it.
        if let RowValue::One { json, text } = &mut row.value
            && row.key == "device/derived.plc"
            && json.is_null()
        {
            *text = strings::text(key!("props-plc-none")).to_owned();
        }
    }
}

/// Writes a valve's solenoid rows in words: where the coil is drawn, else "not drawn"; a multipin terminal's
/// plug row likewise; and the coil symbol's valve as "Solenoid 14 of -201Q1". The JSON value is unchanged.
pub fn solenoids_in_words(sheet: &mut PropertySheet) {
    for row in sheet.sections.iter_mut().flat_map(|s| s.rows.iter_mut()) {
        let RowValue::One { json, text } = &mut row.value else {
            continue;
        };
        if row.key.starts_with("device/derived.solenoid[")
            && let Some(words) = solenoid_seat_words(&json["seat"])
        {
            *text = words;
        } else if row.key.starts_with("device/derived.solenoid[")
            && json.get("drawn").is_some_and(Value::is_null)
        {
            *text = strings::text(key!("props-solenoid-not-drawn")).to_owned();
        } else if row.key == "device/derived.plug" && json.get("drawn").is_some_and(Value::is_null) {
            *text = strings::text(key!("props-plug-not-drawn")).to_owned();
        } else if row.key == "representation/derived.solenoid_of" {
            let word = |k: &str| json.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
            *text = strings::format(key!("props-solenoid-of"), &[&word("name"), &word("tag")]);
        }
    }
}

/// Where a terminal valve's solenoid is driven from, in words, from its row's `seat`: `driven by output
/// Q0.0 of -201K1 (inside the terminal: nothing to wire)`, `pin 3 of -201K1's plug at 101-C2`, or that the plug is not
/// drawn yet; `None` for a stand-alone valve's solenoid.
pub fn solenoid_seat_words(seat: &Value) -> Option<String> {
    let word = |k: &str| seat.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    Some(match seat.get("kind").and_then(Value::as_str)? {
        "terminal" => match seat.get("output").and_then(Value::as_str) {
            Some(output) => strings::format(key!("props-solenoid-terminal"), &[output, &word("terminal")]),
            None => strings::format(key!("props-solenoid-terminal-unbound"), &[&word("terminal")]),
        },
        _ => match seat.get("plug").and_then(Value::as_str) {
            Some(plug) => strings::format(
                key!("props-solenoid-pin"),
                &[&word("pin"), &word("terminal"), plug],
            ),
            None => strings::format(
                key!("props-solenoid-pin-undrawn"),
                &[&word("pin"), &word("terminal")],
            ),
        },
    })
}

/// Where a link row leads: what `props.follow` (F) and a click on its value do. The one answer to whether a row is such
/// a link, for the grid too.
pub enum LinkGoal<'a> {
    /// A station of a signal's way: its place.
    Place(&'a Value),
    /// A multipin terminal's plug: where it is drawn, or draws it.
    Plug(&'a Value),
    /// A valve's solenoid: its coil, its output or its plug pin, or draws the coil or the plug.
    Solenoid(&'a Value),
    /// A device, with its tag.
    Device(ew_api::output::Uuid, &'a str),
}

/// The [`LinkGoal`] of `row`; `None` for a row that is no link of this kind, or that names nothing.
pub fn link_goal(row: &PropRow) -> Option<LinkGoal<'_>> {
    let (FieldType::Link { kind }, RowValue::One { json, text }) = (row.ty.inner(), &row.value) else {
        return None;
    };
    let device = |id: &Value| id.as_str().and_then(|id| id.parse().ok());
    match kind.as_str() {
        "place" => Some(LinkGoal::Place(json)),
        "plug" => Some(LinkGoal::Plug(json)),
        "solenoid" => Some(LinkGoal::Solenoid(json)),
        "device" => Some(LinkGoal::Device(device(json)?, text)),
        "valve" => Some(LinkGoal::Device(
            device(&json["device"])?,
            json["tag"].as_str().unwrap_or_default(),
        )),
        _ => None,
    }
}

/// The hint of the link row `row` whose value reads `value`: "Click or F: go to 102-C3", or "Click or F: draw it" where
/// nothing draws yet what it names. `None` for a row that is no link.
pub fn link_hint(model: &crate::shell::Frame, row: &PropRow, value: &str) -> Option<String> {
    let goal = match link_goal(row)? {
        LinkGoal::Place(_) => Some(value),
        LinkGoal::Device(_, tag) => Some(tag),
        LinkGoal::Plug(json) => json["drawn"].as_str(),
        LinkGoal::Solenoid(json) => match json["seat"]["kind"].as_str() {
            Some("terminal") => json["seat"]["output"]
                .as_str()
                .or(json["seat"]["terminal"].as_str()),
            Some(_) => json["seat"]["plug"].as_str(),
            None => json["drawn"].as_str(),
        },
    };
    Some(match goal {
        Some(goal) => crate::status::follow_hint(model, goal, "props.follow"),
        None => strings::format(
            key!("status-hint-draw"),
            &[&crate::command_bar::key_of(model, "props.follow")],
        ),
    })
}

/// Whether a row is a connection point row (its value names the point: `function`, `idx`, `unused`).
pub fn is_cp_row(row: &PropRow) -> bool {
    row.key.starts_with("device/derived.cp[") || row.key.starts_with("function/derived.cp[")
}

/// Writes a device's connection point marked not used as "<label> · not used". The JSON value is unchanged.
pub fn cps_in_words(sheet: &mut PropertySheet) {
    for row in sheet
        .sections
        .iter_mut()
        .flat_map(|s| s.rows.iter_mut())
        .filter(|r| is_cp_row(r))
    {
        if let RowValue::One { json, text } = &mut row.value
            && json.get("unused") == Some(&Value::Bool(true))
        {
            *text = strings::format(key!("props-cp-unused"), &[text]);
        }
    }
}

/// The explanation of a row in the UI language: what it is, what changing it does and, for a derived
/// value, where it comes from (the tooltip of its label).
pub fn row_help(section: &SheetSection, row: &PropRow) -> Option<&'static str> {
    strings::field_help(&section.kind, &row.path_for_label())
}

/// The provenance every value row of `sheet` shares when it is not authored (a report page's Properties
/// showed a "generated" chip on each of its rows): the header says it once and the rows show none (doc 16a §6.8).
/// `None` when a row is authored or two rows differ.
pub fn shared_provenance(sheet: &PropertySheet) -> Option<&Provenance> {
    let mut rows = sheet
        .sections
        .iter()
        .flat_map(|s| s.rows.iter().filter(move |r| !is_header(s, r)))
        .map(|r| &r.provenance);
    let first = rows.next()?;
    (!matches!(first, Provenance::Authored) && rows.all(|p| p == first)).then_some(first)
}

/// The Messages filter of a sheet's record: a page by its folio facet (`page:101`; its title "101 Control" is in no
/// finding's text), a tube or an unnumbered wire by the words its findings name it by (`SheetHeader::filter`), any
/// other record by its title (a device's tag, a wire's number). Several records have no filter
/// (the title "2 devices" is in no finding's text, so the chip of four warnings opened "Nothing matches"); the
/// chip's tooltip lists their findings.
pub fn findings_filter(header: &ew_api::output::SheetHeader) -> String {
    if header.items != 1 {
        return String::new();
    }
    if let Some(filter) = &header.filter {
        return filter.clone();
    }
    let page = header.kinds.iter().any(|(k, n)| k == "page" && *n == 1);
    match header.title.split_whitespace().next() {
        Some(folio) if page => format!("page:{folio}"),
        _ => header.title.clone(),
    }
}

/// Whether a row is a group header: a group or list without a route of its own whose members are editable. A row whose
/// route names the place that sets it (a project's parties, Title block fields…) is that row, with its value and its
/// reason.
pub fn is_header(section: &SheetSection, row: &PropRow) -> bool {
    let names_a_place = matches!(
        &row.route,
        EditRoute::ReadOnly(FieldReadOnly::Command { action: Some(_), .. })
    );
    if !row.ty.is_container() || row.route.is_editable() || is_derived(row) || names_a_place {
        return false;
    }
    section.rows.iter().any(|r| {
        r.key != row.key
            && r.path.len() > row.path.len()
            && r.path.starts_with(&row.path)
            && matches!(r.path.as_bytes()[row.path.len()], b'.' | b'[')
            && r.route.is_editable()
    })
}

/// Why a row is read-only, as the grid shows it (doc 16 §6.3); `None` for an editable row, a derived row and a group header.
pub fn read_only_reason(sheet: &PropertySheet, section: &SheetSection, row: &PropRow) -> Option<String> {
    if let Some(r) = &sheet.read_only {
        return Some(r.clone());
    }
    if let Provenance::Generated { block } = &row.provenance {
        return Some(strings::format(
            key!("props-ro-generated"),
            &[&strings::render(block)],
        ));
    }
    if is_derived(row) || is_header(section, row) {
        return None;
    }
    match &row.route {
        EditRoute::FieldsSet { .. }
        | EditRoute::SettingsMember { .. }
        | EditRoute::SupplyMember { .. }
        | EditRoute::Command { .. } => None,
        EditRoute::ReadOnly(reason) => Some(reason_text(reason)),
    }
}

/// The refusal of an edit of read-only row `row` as a sentence: the identity, a command and no command each
/// have their own; any other reason is wrapped (`props-refused-read-only`). `None` where [`read_only_reason`] is.
pub fn refusal_text(sheet: &PropertySheet, section: &SheetSection, row: &PropRow) -> Option<String> {
    let reason = read_only_reason(sheet, section, row)?;
    let generated = matches!(row.provenance, Provenance::Generated { .. });
    Some(match &row.route {
        EditRoute::ReadOnly(r) if sheet.read_only.is_none() && !generated => match r {
            FieldReadOnly::Identity => strings::text(key!("props-refused-identity")).to_owned(),
            FieldReadOnly::Command {
                action: Some(action), ..
            } => strings::format(key!("props-refused-action"), &[&strings::render(action)]),
            FieldReadOnly::Command { command, .. } => {
                strings::format(key!("props-refused-command"), &[strings::command_title(command)])
            }
            FieldReadOnly::NoCommand => strings::text(key!("props-refused-no-command")).to_owned(),
            _ => strings::format(key!("props-refused-read-only"), &[&reason]),
        },
        _ => strings::format(key!("props-refused-read-only"), &[&reason]),
    })
}

/// The text of a read-only reason.
pub fn reason_text(reason: &FieldReadOnly) -> String {
    match reason {
        FieldReadOnly::Identity => strings::text(key!("props-ro-identity")).to_owned(),
        FieldReadOnly::Narrowed { why } => strings::render(why),
        FieldReadOnly::Command {
            action: Some(action), ..
        } => strings::format(key!("props-ro-action"), &[&strings::render(action)]),
        // The command by its title ("Renumber pages"), never its ID.
        FieldReadOnly::Command { command, .. } => {
            strings::format(key!("props-ro-command"), &[strings::command_title(command)])
        }
        FieldReadOnly::HumanOnly { step, .. } => {
            strings::format(key!("props-ro-human-only"), &[&strings::render(step)])
        }
        FieldReadOnly::NoCommand => strings::text(key!("props-ro-no-command")).to_owned(),
        FieldReadOnly::OnSave => strings::text(key!("props-ro-on-save")).to_owned(),
    }
}

/// The settable member of a route: the `fields.set` path, or the settings or supply member's row path.
pub fn member_path(route: &EditRoute) -> Option<String> {
    match route {
        EditRoute::FieldsSet { path, .. } => Some(path.clone()),
        EditRoute::SettingsMember { member } => Some(format!("settings.{member}")),
        EditRoute::SupplyMember { path } => Some(format!("supply.{path}")),
        // A layout row has no settable member; `Session::layout_edit` compiles its text.
        EditRoute::Command { .. } | EditRoute::ReadOnly(_) => None,
    }
}

/// The kind's plural for the card and the toast (`devices`), in the UI language inside a sentence
/// (`apparaten`).
pub fn kind_plural(kind: &str, n: usize) -> String {
    if n == 1 {
        return strings::in_sentence(&strings::kind_heading(kind));
    }
    strings::in_sentence(&strings::kinds_heading(kind))
}

/// The header of a sheet's section of `n` records of `kind`: the kind in sentence case, singular for one,
/// with the count ("Device (1)", "Devices (2)"), in the UI language ("Apparaat (1)", "Apparaten
/// (2)").
pub fn section_header(kind: &str, n: usize) -> String {
    if n == 1 {
        return format!("{} ({n})", strings::kind_heading(kind));
    }
    format!("{} ({n})", strings::kinds_heading(kind))
}

/// The header of `section` of `sheet` ([`section_header`]): its kind counted as the sheet's header counts the selected
/// records of that kind (a wire's every stretch is one wire, "Connection (1)"), else by its targets. A section of one
/// network port of a bus symbol is named by its interface ("Network port X1").
pub fn section_title(sheet: &PropertySheet, section: &SheetSection) -> String {
    if let Some(port) = &section.port {
        return strings::format(key!("props-section-network-port"), &[port]);
    }
    let n = sheet
        .header
        .kinds
        .iter()
        .find(|(kind, _)| *kind == section.kind)
        .map_or(section.targets.len(), |(_, n)| *n);
    section_header(&section.kind, n)
}

/// What a sheet without a section says in place of its rows, in the UI language: that what it showed is gone, that
/// nothing is selected, or that the selected records share no field, each kind with its count and its word ("No
/// common fields: the selection holds 2 symbols, 1 page item").
pub fn empty_sheet_text(sheet: &PropertySheet) -> String {
    if sheet.missing > 0 && sheet.header.items == 0 {
        return strings::text(key!("props-gone-title")).to_owned();
    }
    if sheet.header.items == 0 {
        return strings::text(key!("props-empty")).to_owned();
    }
    let kinds: Vec<String> = sheet
        .header
        .kinds
        .iter()
        .map(|(kind, n)| {
            strings::format(
                key!("props-header-many"),
                &[&n.to_string(), &kind_plural(kind, *n)],
            )
        })
        .collect();
    strings::format(key!("props-none"), &[&kinds.join(", ")])
}

/// The default value of a new list item of type `ty` (`props.list` `add`).
pub fn item_default(ty: &FieldType) -> Value {
    match ty.inner() {
        FieldType::Text | FieldType::Ident | FieldType::MlText => Value::String(String::new()),
        FieldType::Int { min, .. } => Value::from(min.unwrap_or(0).max(0)),
        FieldType::Dec3 => Value::String("0".into()),
        FieldType::Bool => Value::Bool(false),
        FieldType::Group(children) => Value::Object(
            children
                .iter()
                .filter(|c| !c.ty.is_optional() && !matches!(c.ty.inner(), FieldType::Link { .. }))
                .map(|c| (c.name.clone(), item_default(&c.ty)))
                .collect(),
        ),
        FieldType::List(_) => Value::Array(Vec::new()),
        _ => Value::Null,
    }
}

/// Whether a new list item of type `ty` needs a choice [`item_default`] cannot make (FT-2569): a link, or a member that
/// must be there and has no default (a group's required link, a reference, a form of several), so that its default
/// would not read.
pub fn item_needs_choice(ty: &FieldType) -> bool {
    match ty.inner() {
        FieldType::Group(children) => children
            .iter()
            .any(|c| !c.ty.is_optional() && item_needs_choice(&c.ty)),
        inner => !ty.is_optional() && item_default(inner).is_null(),
    }
}

/// Writes a free text's Style row in words: the style's name as the Text styles page lists it ("Device tag"), the
/// default style's name for a text without one. Its JSON value is unchanged.
pub fn style_in_words(sheet: &mut PropertySheet) {
    for row in sheet
        .sections
        .iter_mut()
        .flat_map(|s| s.rows.iter_mut())
        .filter(|r| r.key == STYLE_ROW)
    {
        if let RowValue::One { json, text } = &mut row.value {
            let key = json.as_str().unwrap_or(ew_api::output::DEFAULT_STYLE_KEY);
            *text = ew_api::checks::messages::text_style_name(key, strings::rule_language());
        }
    }
}

/// Writes a page's Connection grid rows in words: the group `{ num, den }` has no text of its own, so its
/// shown value is the grid as the status bar writes it ("2.65 mm", "4 mm"), in the project's mark `of` as the
/// grid factor's length. Its JSON value is unchanged.
pub fn grid_in_words(sheet: &mut PropertySheet, of: strings::LengthOf) {
    for row in sheet
        .sections
        .iter_mut()
        .filter(|s| s.kind == "page")
        .flat_map(|s| s.rows.iter_mut())
        .filter(|r| r.path == "grid")
    {
        if let RowValue::One { json, text } = &mut row.value
            && let (Some(num), Some(den)) = (
                json.get("num").and_then(Value::as_i64),
                json.get("den").and_then(Value::as_i64),
            )
            && den > 0
        {
            *text = crate::status::grid_words(num, den, of);
        }
    }
    // The grid factor (`num`, nanometres) as a length in millimetres, never the count.
    for row in sheet
        .sections
        .iter_mut()
        .filter(|s| s.kind == "page")
        .flat_map(|s| s.rows.iter_mut())
        .filter(|r| r.path == "grid.num")
    {
        if let RowValue::One { json, text } = &mut row.value
            && let Some(nm) = json.as_i64()
        {
            *text = strings::format(key!("status-grid-mm"), &[&strings::mm(i128::from(nm), of)]);
        }
    }
}

/// Writes a report block's printed columns (their headings, the block's own else the report's), a printed column's
/// column and each of its own rows' texts by the report's column headings in the window's language (doc 09 §3.8), never
/// a column's key; `words` gives the headings of a block's report by key. The JSON values are unchanged.
pub fn report_columns_in_words(
    sheet: &mut PropertySheet,
    words: impl Fn(ew_api::output::Uuid) -> Vec<(String, String)>,
) {
    for section in sheet.sections.iter_mut().filter(|s| s.kind == "report_block") {
        let [id] = section.targets.as_slice() else {
            continue;
        };
        let labels = words(*id);
        if labels.is_empty() {
            continue;
        }
        let label = |key: &str| {
            labels
                .iter()
                .find(|(k, _)| k == key)
                .map_or_else(|| key.to_owned(), |(_, l)| l.clone())
        };
        let text_of = |v: &Value| match v {
            Value::String(s) => s.clone(),
            Value::Object(m) => {
                let lang = strings::rule_language();
                m.get(lang)
                    .or_else(|| m.values().next())
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            }
            _ => String::new(),
        };
        for row in &mut section.rows {
            let RowValue::One { json, text } = &mut row.value else {
                continue;
            };
            let path = row.path.as_str();
            if path == "columns" {
                // The printed columns by their headings: a column's own, else the report's.
                let heads: Vec<String> = json
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(
                        |c| match c.get("heading").map(text_of).filter(|h| !h.is_empty()) {
                            Some(h) => h,
                            None => label(c.get("key").and_then(Value::as_str).unwrap_or_default()),
                        },
                    )
                    .collect();
                *text = heads.join(", ");
            } else if path.starts_with("columns[") && path.ends_with("].key") {
                *text = label(json.as_str().unwrap_or_default());
            } else if path.starts_with("added_rows[") && path.ends_with("].cells") {
                let cells: Vec<String> = json
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, v)| format!("{} {}", label(k), text_of(v)))
                    .collect();
                *text = cells.join("; ");
            }
        }
    }
}

/// Writes a page's and a report block's Form row by the form's name in the window's language (doc 09 §3.8), never its
/// ID; `forms` gives the project's forms by name, asked only when a Form row names one. A page that names no frame of
/// its own reads the frame it draws with, which `default_frame` gives (the row was empty). The JSON value of
/// a named form is unchanged.
pub fn forms_in_words(
    sheet: &mut PropertySheet,
    forms: impl FnOnce() -> Vec<(ew_api::output::Uuid, String)>,
    default_frame: impl Fn(ew_api::output::Uuid) -> Option<ew_api::output::Uuid>,
) {
    let (mut forms, mut names) = (Some(forms), None);
    for section in sheet
        .sections
        .iter_mut()
        .filter(|s| s.kind == "page" || s.kind == "report_block")
    {
        let page = match section.targets.as_slice() {
            [one] if section.kind == "page" => Some(*one),
            _ => None,
        };
        for row in section.rows.iter_mut().filter(|r| r.path == "form") {
            if let (RowValue::Absent, Some(frame)) = (&row.value, page.and_then(&default_frame)) {
                row.value = RowValue::One {
                    json: Value::String(frame.to_string()),
                    text: String::new(),
                };
            }
            let RowValue::One {
                json: Value::String(id),
                text,
            } = &mut row.value
            else {
                continue;
            };
            let names: &Vec<_> = names.get_or_insert_with(|| forms.take().map_or_else(Vec::new, |f| f()));
            if let Some((_, name)) = names.iter().find(|(form, _)| form.to_string() == *id) {
                *text = name.clone();
            }
        }
    }
    // The project's Frames row: its default and each page type's frame by name, never by ID.
    for row in sheet
        .sections
        .iter_mut()
        .filter(|s| s.kind == "project")
        .flat_map(|s| s.rows.iter_mut())
        .filter(|r| r.path == "settings.frames")
    {
        let RowValue::One { json, text } = &mut row.value else {
            continue;
        };
        let names: &Vec<_> = names.get_or_insert_with(|| forms.take().map_or_else(Vec::new, |f| f()));
        let name = |id: &Value| {
            let id = id.as_str().unwrap_or_default();
            names
                .iter()
                .find(|(form, _)| form.to_string() == id)
                .map_or_else(|| id.to_owned(), |(_, n)| n.clone())
        };
        let default = json
            .get("default")
            .map(|id| strings::format(key!("props-frames-default"), &[&name(id)]));
        let types = json
            .get("per_page_type")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|e| {
                let kind =
                    strings::choice_text(e.get("page_type").and_then(Value::as_str).unwrap_or_default());
                strings::format(key!("props-frames-type"), &[&kind, &name(&e["form"])])
            });
        let words: Vec<String> = default.into_iter().chain(types).collect();
        if !words.is_empty() {
            *text = words.join("; ");
        }
    }
}

/// Writes a connection's ends A and B in words (W51 finding G): each end as the live description says it
/// (the device's tag and its connection point, else "a junction"), never its JSON;
/// `words` gives a record's description values. The JSON values are unchanged.
pub fn ends_in_words(
    sheet: &mut PropertySheet,
    words: impl Fn(ew_api::output::Uuid) -> Option<ew_api::output::SelectionWords>,
) {
    for section in sheet.sections.iter_mut().filter(|s| s.kind == "connection") {
        let [id] = section.targets.as_slice() else {
            continue;
        };
        let Some(ew_api::output::SelectionWords::Wire { from, to, .. }) = words(*id) else {
            continue;
        };
        for row in &mut section.rows {
            let end = match row.path.as_str() {
                "a" => &from,
                "b" => &to,
                _ => continue,
            };
            if let RowValue::One { text, .. } = &mut row.value {
                *text = crate::status::end_words(end);
            }
        }
    }
}

/// A choice of a row its own command commits in the UI language's words (W51 finding J): a panel page's Label
/// mode as its `choice-label_mode-<mode>` text, a door's Hinge and a surface's Measured from in the session's words;
/// any other choice as it is (a page's Surface is named by [`surfaces_in_words`]). The option itself is what the
/// command reads.
pub fn command_choice_text(path: &str, option: &str) -> String {
    match path.rsplit('.').next().unwrap_or(path) {
        "label_mode" => strings::lookup(&format!("choice-label_mode-{}", option.to_lowercase()))
            .map_or_else(|| option.to_owned(), str::to_owned),
        // A wire's end set by hand (doc 13 §4.5): its treatment by its choice word ("Ring lug", "Ringkabelschoen").
        "from_end" | "to_end" => strings::lookup(&format!("choice-{}", option.replace('_', "-")))
            .map_or_else(|| option.to_owned(), str::to_owned),
        "labels" => strings::lookup(&format!(
            "choice-labels-{}",
            option.to_lowercase().replace(' ', "_")
        ))
        .map_or_else(|| option.to_owned(), str::to_owned),
        // A rail's turn: normal or flipped (a turn in degrees is no word).
        "rotation" => match option {
            "Normal" => strings::text(key!("choice-rail-turn-normal")).to_owned(),
            "Flipped" => strings::text(key!("choice-rail-turn-flipped")).to_owned(),
            other => other.to_owned(),
        },
        "hinge" => ew_api::output::hinge_choice_words(option)
            .map_or_else(|| option.to_owned(), |t| strings::render(&t)),
        "measured_from" => ew_api::output::corner_choice_words(option)
            .map_or_else(|| option.to_owned(), |t| strings::render(&t)),
        // A potential's type by its word ("L+", "PE").
        "ptype" => strings::field_choice_text("potential_def", "ptype", option),
        // One of two blocks of one copy by its added-part number ("EW-GEN-MCB-4 (toegevoegd artikel 2)").
        "realised_part" => ew_api::output::realised_part_choice_words(option)
            .map_or_else(|| option.to_owned(), |t| strings::render(&t)),
        // A hole's kind by its word ("Fixing", "Bevestiging"), as Add hole here… offers it.
        "kind" if ew_api::HoleKind::of_word(option).is_some() => {
            strings::field_choice_text("surface_feature", path, option)
        }
        _ => option.to_owned(),
    }
}

/// Writes every row whose value the program words (`PropRow::words`) in the UI language: its phrases rendered and
/// joined by [`PropRow::BETWEEN_WORDS`]. Of a value that differs over the targets, each text the phrase whose English
/// it is; a device's connection point keeps its pin's name: its words are its function's kind, which its label names
/// ([`row_label`]).
pub fn words_in_language(sheet: &mut PropertySheet) {
    for row in sheet.sections.iter_mut().flat_map(|s| s.rows.iter_mut()) {
        if row.words.is_empty() || row.key.starts_with("device/derived.cp[") {
            continue;
        }
        match &mut row.value {
            RowValue::One { text, .. } => {
                *text = (row.words.iter().map(crate::strings::render))
                    .collect::<Vec<_>>()
                    .join(PropRow::BETWEEN_WORDS);
            }
            RowValue::Varies { texts, .. } => {
                for text in texts {
                    if let Some(words) = row.words.iter().find(|w| w.english() == *text) {
                        *text = crate::strings::render(words);
                    }
                }
            }
            RowValue::Absent => {}
        }
    }
}

/// Writes the surfaces and carriers of a sheet in the UI language's words, as `words` names a surface's or a carrier's
/// ID (`Session::layout_words`, "-UC1 deur", "Rail 1"): a panel page's Surface row and a placement's Carrier row,
/// whose values are those IDs, and the header of one selected surface or carrier.
pub fn surfaces_in_words(
    sheet: &mut PropertySheet,
    selected: &[ew_api::output::Uuid],
    words: impl Fn(&str) -> Option<String>,
) {
    if let [one] = selected
        && let Some(w) = words(&one.to_string())
    {
        sheet.header.title = w;
    }
    for row in sheet.sections.iter_mut().flat_map(|s| s.rows.iter_mut()) {
        if !matches!(
            row.key.as_str(),
            "page/derived.surface" | "placement/derived.carrier"
        ) {
            continue;
        }
        if let RowValue::One { json, text } = &mut row.value
            && let Some(w) = json.as_str().and_then(&words)
        {
            *text = w;
        }
    }
}

/// Writes the choices of the rows their own command commits in the UI language's words ([`command_choice_text`]).
/// The JSON values are unchanged.
pub fn command_choices_in_words(sheet: &mut PropertySheet) {
    for row in sheet.sections.iter_mut().flat_map(|s| s.rows.iter_mut()) {
        if !matches!(row.route, EditRoute::Command { .. })
            || !matches!(row.ty.inner(), FieldType::Enum { .. })
        {
            continue;
        }
        match &mut row.value {
            RowValue::One { text, .. } => *text = command_choice_text(&row.path, text),
            RowValue::Varies { texts, .. } => {
                for text in texts {
                    *text = command_choice_text(&row.path, text);
                }
            }
            RowValue::Absent => {}
        }
    }
}

/// Writes the values of the enumerated rows in the UI language's words: each stored word as
/// [`strings::choice_text`] gives it ("Multi-line", "Meerlijnschema"), as the row's choices show them. The JSON values
/// are unchanged, and a word typed in the editor is read back ([`enum_value_of`]). A layout row keeps
/// the texts its sheet built.
pub fn enums_in_words(sheet: &mut PropertySheet) {
    for section in &mut sheet.sections {
        for row in &mut section.rows {
            if !matches!(row.ty.inner(), FieldType::Enum { .. })
                || matches!(row.route, EditRoute::Command { .. })
            {
                continue;
            }
            let words = |w: &str| strings::field_choice_text(&section.kind, &row.path, w);
            match &mut row.value {
                RowValue::One {
                    json: Value::String(word),
                    text,
                } => *text = words(word),
                RowValue::Varies { texts, .. } => {
                    for text in texts {
                        *text = words(text);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The stored word of an enumerated row that `text` names in the UI language's words, else `text` as typed:
/// the parser reads the stored words.
pub fn enum_value_of<'t>(kind: &str, row: &PropRow, text: &'t str) -> std::borrow::Cow<'t, str> {
    if matches!(row.route, EditRoute::Command { .. }) {
        // A Surface view choice typed in the UI language's words is its option; a yes or no (a placement's Locked)
        // is read as any row's.
        let FieldType::Enum { options } = row.ty.inner() else {
            return enum_word_of(kind, &row.path, &row.ty, text);
        };
        return options
            .iter()
            .find(|o| command_choice_text(&row.path, o).eq_ignore_ascii_case(text.trim()))
            .map_or(text.into(), |o| o.clone().into());
    }
    enum_word_of(kind, &row.path, &row.ty, text)
}

/// The stored word of a value of the field `path` of `kind`, of type `ty`, that `text` names in the UI language's
/// words, else `text` as typed: what [`enum_value_of`] reads for a row and a table cell for its column's field.
pub fn enum_word_of<'t>(kind: &str, path: &str, ty: &FieldType, text: &'t str) -> std::borrow::Cow<'t, str> {
    let typed = text.trim();
    // A yes or no row takes the words it shows ("ja", "nee").
    if matches!(ty.inner(), FieldType::Bool) {
        return if typed.eq_ignore_ascii_case(strings::text(key!("props-yes"))) {
            "yes".into()
        } else if typed.eq_ignore_ascii_case(strings::text(key!("props-no"))) {
            "no".into()
        } else {
            text.into()
        };
    }
    // A form with members typed in the window's words (`Met naam page-based`, `In het rek 3`) is its stored word and what
    // follows (`named page-based`, `rack 3`).
    if let FieldType::Variant(forms) = ty.inner() {
        let lower = typed.to_lowercase();
        for form in forms.iter().filter(|f| f.payload.is_some()) {
            let mut words: Vec<String> = strings::field_choice_texts(kind, path, &form.name)
                .into_iter()
                .map(str::to_owned)
                .collect();
            words.push(strings::field_choice_text(kind, path, &form.name));
            for word in words {
                let word = word.to_lowercase();
                if let Some(rest) = lower.strip_prefix(&word).and_then(|r| r.strip_prefix(' '))
                    && let Some(rest) = typed.get(typed.len() - rest.len()..)
                {
                    return format!("{} {rest}", form.name.replace('_', " ")).into();
                }
            }
        }
    }
    // Every form's word reads back, so that one the grid does not make is refused by the place that makes it.
    let words: Vec<&str> = match ty.inner() {
        FieldType::Variant(forms) => forms.iter().map(|f| f.name.as_str()).collect(),
        _ => bare_words(ty),
    };
    // The word as the window's language words it, or as any shipped language does: the stored word either way.
    words
        .iter()
        .find(|o| {
            let same = |w: &str| w.to_lowercase() == typed.to_lowercase();
            same(&strings::field_choice_text(kind, path, o))
                || strings::field_choice_texts(kind, path, o).iter().any(|w| same(w))
        })
        .map_or(text.into(), |o| (*o).to_owned().into())
}

/// A Properties card's summary line (`card-line`): its targets, then its changes, tags and cross-reference texts each
/// counted with its own singular (as the quick fix's), a count of none left out; the window and the describe text
/// show it.
pub fn card_line(card: &Card) -> String {
    strings::format(
        key!("card-line"),
        &[
            &card.targets.to_string(),
            &kind_plural(&card.edit.kind, card.targets),
            &change_counts(card, Some(card.changes)),
        ],
    )
}

/// A Find card's summary line (`find-card-line`): its results, the records they change, its tags and cross-reference
/// texts, each counted with its own singular; the window and the describe text show it.
pub fn find_line(card: &Card) -> String {
    strings::format_counts(
        crate::count_key!("find-card-line"),
        &[
            card.changes,
            card.targets,
            card.preview.derived.tags.len(),
            card.preview.derived.xrefs.len(),
        ],
        &[],
    )
}

/// A reorder card's title by the command it previews: "Move sections" for `section.reorder`, else "Move pages".
pub fn reorder_title(card: &Card) -> Key<'static> {
    use ew_api::commands::Command as _;
    if card.preview.name == ew_api::commands::ReorderSections::NAME {
        key!("card-title-reorder-sections")
    } else {
        key!("card-title-reorder")
    }
}

/// A reorder card's summary line (`card-reorder`): its moves (`notices`, worded here), then its tags and
/// cross-reference texts each counted with its own singular, a count of none left out.
pub fn reorder_line(card: &Card, notices: &[ew_api::Text]) -> String {
    let moves = crate::shell::tools::notices_words(notices).join(", ");
    let counts = change_counts(card, None);
    if counts.is_empty() {
        return moves;
    }
    strings::format(key!("card-reorder"), &[&moves, &counts])
}

/// A quick fix card's summary line: its changes, tags and cross-reference texts each counted with its own singular,
/// a count of none left out; the window and the describe text show it.
pub fn fix_line(card: &Card) -> String {
    change_counts(card, Some(card.changes))
}

/// A card's changes (when given), tags, wire and tube numbers and cross-reference texts, counted and joined by commas; a count of none is
/// left out (a card read "0 tags, 0 cross-reference texts"), the changes always said.
fn change_counts(card: &Card, changes: Option<usize>) -> String {
    let counts = [
        (
            crate::count_key!("preview-tags-count"),
            card.preview.derived.tags.len(),
        ),
        (
            crate::count_key!("preview-wires-count"),
            card.preview.derived.wires.len(),
        ),
        (
            crate::count_key!("preview-tubes-count"),
            card.preview.derived.tubes.len(),
        ),
        (
            crate::count_key!("preview-xrefs-count"),
            card.preview.derived.xrefs.len(),
        ),
    ];
    match changes {
        Some(n) => crate::preview::counted(
            &[
                [(crate::count_key!("preview-changes-count"), n)].as_slice(),
                &counts,
            ]
            .concat(),
            ", ",
        ),
        None => counts
            .iter()
            .filter(|(_, n)| *n > 0)
            .map(|(k, n)| strings::format_count(*k, *n))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// The refusal of a word that is not one of an enumerated field's, in the UI language: a potential's Type
/// names its printed forms (`error-potential-type`), any other field its words as its choices show them.
pub fn not_one_of_text(kind: &str, path: &str, typed: &str, options: &[String]) -> String {
    strings::render(&not_one_of_words(kind, path, typed, options))
}

/// [`not_one_of_text`] by key, worded where a card draws it.
pub fn not_one_of_words(kind: &str, path: &str, typed: &str, options: &[String]) -> ew_api::Text {
    if kind == "potential_def" && path == "ptype" {
        return strings::keyed(key!("error-potential-type"), vec![typed.into()]);
    }
    let words = options
        .iter()
        .map(|o| strings::field_choice_arg(kind, path, o))
        .collect();
    strings::keyed(
        key!("error-not-one-of"),
        vec![typed.into(), strings::joined(words, ", ")],
    )
}

/// Writes a report block's row source in words, the block picked or its page: a built-in kind as its name
/// (`ew-reports`' "Table of contents"), a user SQL report with its file, never the JSON. The JSON value is unchanged;
/// the row is read-only.
pub fn report_source_in_words(sheet: &mut PropertySheet) {
    for row in sheet
        .sections
        .iter_mut()
        .filter(|s| s.kind == "report_block")
        .flat_map(|s| s.rows.iter_mut())
        .filter(|r| r.path == "source")
    {
        if let RowValue::One { json, text } = &mut row.value {
            if let Some(kind) = json.get("kind").and_then(Value::as_str) {
                // A kind of a newer format reads as its words, never as JSON.
                *text = ew_api::report_kind_name(kind, strings::rule_language())
                    .unwrap_or_else(|| strings::choice_words(kind));
            } else if let Some(file) = json.pointer("/sql_query/file").and_then(Value::as_str) {
                *text = strings::format(key!("report-source-sql"), &[file]);
            }
        }
    }
}

/// Writes the values `ew-api` gives in English words in the UI language's: a yes or no ("ja", "nee"), a
/// list's count ("4 elementen") and a project setting's structured value in words, never its JSON (`json_words`).
/// The JSON values are unchanged, and the CLI keeps the English words.
pub fn values_in_words(sheet: &mut PropertySheet) {
    let yes_no = |text: &mut String| match text.as_str() {
        "yes" => *text = strings::text(key!("props-yes")).to_owned(),
        "no" => *text = strings::text(key!("props-no")).to_owned(),
        _ => {}
    };
    for section in &mut sheet.sections {
        let project = section.kind == "project";
        for row in &mut section.rows {
            value_in_words(row, project, &yes_no);
        }
    }
}

/// [`values_in_words`] for one row; a structured value is worded on the project's sheet only.
fn value_in_words(row: &mut PropRow, project: bool, yes_no: &dyn Fn(&mut String)) {
    match (row.ty.inner(), &mut row.value) {
        (FieldType::Bool, RowValue::One { text, .. }) => yes_no(text),
        (FieldType::Bool, RowValue::Varies { texts, .. }) => texts.iter_mut().for_each(yes_no),
        (
            FieldType::List(_),
            RowValue::One {
                json: Value::Array(items),
                text,
            },
        ) if *text
            == if items.len() == 1 {
                "1 item".to_owned()
            } else {
                format!("{} items", items.len())
            } =>
        {
            *text = strings::format_count(crate::count_key!("props-items"), items.len());
        }
        // Only where no pass before worded the row (the Frames row's "Default: …"): its text is still `ew-api`'s.
        (FieldType::Any, RowValue::One { json, text })
            if project
                && (json.is_object() || json.is_array())
                && *text == ew_api::output::format_field_value(&FieldType::Any, json) =>
        {
            *text = json_words(json);
        }
        (
            FieldType::Any,
            RowValue::One {
                json: Value::Null,
                text,
            },
        ) if project && row.key == "project/settings.xref_format" => {
            *text = strings::text(key!("choice-xref-qet")).to_owned();
        }
        _ => {}
    }
}

/// Writes the rows of a tagged value, a tuple, a map and a technical value in the UI language's words where `ew-api`
/// has no words of its own for them: its text is the stored value's raw words ([`ew_api::output::json_words`]), or the
/// word of a form that holds nothing. A composite value reads as its parts joined by ` · `, the form's word first and
/// every other part in sentence case (`Bevel · orientation rotated 90° clockwise`, `Manual · area inputs · byte 4`): a
/// form is worded by its choice text, a member by its label ([`strings::field_label`]), any other value by `leaf` (as
/// the grid words it: a record by its title, a length in millimetres). Where the targets differ, each distinct value
/// is worded, its stored value read by `stored` (the record's, at the row's path). The JSON values are unchanged.
pub fn shapes_in_words(
    sheet: &mut PropertySheet,
    leaf: &dyn Fn(&FieldType, &Value) -> String,
    stored: &dyn Fn(ew_api::output::Uuid, &str, &str) -> Option<Value>,
) {
    for section in &mut sheet.sections {
        // A value whose members stand as rows under it says its form alone: the rows say the rest.
        let paths: Vec<String> = section.rows.iter().map(|r| r.path.clone()).collect();
        let has_members = |p: &str| {
            paths
                .iter()
                .any(|q| q.len() > p.len() && q.starts_with(p) && q.as_bytes()[p.len()] == b'.')
        };
        for row in &mut section.rows {
            let (ty, path) = (row.ty.inner(), row.path.as_str());
            if !matches!(
                ty,
                FieldType::Variant(_)
                    | FieldType::Tuple(_)
                    | FieldType::Map(_)
                    | FieldType::Either(_)
                    | FieldType::Endpoint
            ) {
                continue;
            }
            // What `ew-api` writes where it has no words: a bare word as its English, any other value as its keys.
            let raw = |json: &Value| match (ty, json) {
                (FieldType::Variant(forms), Value::String(word))
                    if forms.iter().any(|f| f.name == *word && f.payload.is_none()) =>
                {
                    ew_api::output::format_field_value(ty, json)
                }
                _ => ew_api::output::json_words(json),
            };
            match &mut row.value {
                RowValue::One { json, text } if *text == raw(json) => {
                    let mut parts = shape_parts(&section.kind, path, ty, json, leaf, true);
                    if json.is_object() && has_members(path) {
                        parts.truncate(1);
                    }
                    *text = parts.join(PART_JOIN);
                }
                RowValue::Varies { texts, .. } => {
                    for target in &section.targets {
                        let Some(json) = stored(*target, &section.kind, path).filter(|j| !j.is_null()) else {
                            continue;
                        };
                        if let Some(shown) = texts.iter_mut().find(|t| **t == raw(&json)) {
                            *shown = shape_parts(&section.kind, path, ty, &json, leaf, true).join(PART_JOIN);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// What joins the parts of a composite value: it stands where a value has no member rows (a list's line, a table cell, a
/// header); a row whose members are rows says its form alone.
const PART_JOIN: &str = " · ";

/// The parts of `json` as a value of type `ty` of the field `path` of `kind` ([`shapes_in_words`]); `lead` is whether
/// the first part starts the phrase (a capital) or stands inside it.
fn shape_parts(
    kind: &str,
    path: &str,
    ty: &FieldType,
    json: &Value,
    leaf: &dyn Fn(&FieldType, &Value) -> String,
    lead: bool,
) -> Vec<String> {
    let word = |value: &str, path: &str| {
        let text = strings::field_choice_text(kind, path, value);
        if lead { text } else { strings::in_sentence(&text) }
    };
    // The members of a group: each its label and its words in one part, or its label and then its parts; a member the
    // value does not hold is left out.
    let members = |nodes: &[ew_api::output::FieldNode], path: &str, value: &Value| {
        let mut parts = Vec::new();
        for n in nodes {
            let Some(held) = value.get(&n.name) else {
                continue;
            };
            let member = format!("{path}.{}", n.name);
            let label = strings::in_sentence(&strings::field_label(kind, &member));
            let mut sub = shape_parts(kind, &member, &n.ty, held, leaf, false);
            match sub.len() {
                0 => {}
                1 => parts.push(format!("{label} {}", sub.remove(0))),
                _ => {
                    parts.push(label);
                    parts.extend(sub);
                }
            }
        }
        parts
    };
    let count = |n: usize| vec![strings::format_count(count_key!("props-items"), n)];
    match (ty, json) {
        (_, Value::Null) => Vec::new(),
        (FieldType::Optional(inner), _) => shape_parts(kind, path, inner, json, leaf, lead),
        (FieldType::Enum { .. } | FieldType::Variant(_), Value::String(w)) => vec![word(w, path)],
        (FieldType::Variant(forms), Value::Object(m)) => match m.iter().next().filter(|_| m.len() == 1) {
            Some((tag, payload)) => {
                let form_path = format!("{path}.{tag}");
                let mut parts = vec![word(tag, path)];
                match forms
                    .iter()
                    .find(|f| f.name == *tag)
                    .and_then(|f| f.payload.as_ref())
                {
                    Some(FieldType::Group(nodes)) => parts.extend(members(nodes, &form_path, payload)),
                    Some(payload_ty) => {
                        parts.extend(shape_parts(kind, &form_path, payload_ty, payload, leaf, false));
                    }
                    None => {}
                }
                parts
            }
            None => vec![ew_api::output::json_words(json)],
        },
        (FieldType::Group(nodes), Value::Object(_)) => members(nodes, path, json),
        // A range of two whole numbers (a section's folios) reads `100–199`, as its editor reads it back.
        (FieldType::Tuple(items), Value::Array(values))
            if matches!(items.as_slice(), [FieldType::Int { .. }, FieldType::Int { .. }])
                && values.len() == 2 =>
        {
            vec![ew_api::output::json_words(json)]
        }
        (FieldType::Tuple(items), Value::Array(values)) if items.len() == values.len() => vec![
            items
                .iter()
                .zip(values)
                .map(|(t, v)| shape_parts(kind, path, t, v, leaf, false).join(PART_JOIN))
                .collect::<Vec<_>>()
                .join(", "),
        ],
        (FieldType::Map(_), Value::Object(m)) => count(m.len()),
        (FieldType::List(_), Value::Array(items)) => count(items.len()),
        // The type that the JSON type of the value tells.
        (FieldType::Either(types), _) => types
            .iter()
            .find(|t| match t {
                FieldType::Quantity | FieldType::Group(_) | FieldType::Map(_) => json.is_object(),
                FieldType::Text | FieldType::Ident | FieldType::Enum { .. } => json.is_string(),
                _ => true,
            })
            .map_or_else(
                || vec![ew_api::output::json_words(json)],
                |t| shape_parts(kind, path, t, json, leaf, lead),
            ),
        (FieldType::Endpoint, Value::Object(m)) if m.contains_key("junction") => {
            vec![crate::status::end_words(&ew_api::output::WireEnd::Junction)]
        }
        (FieldType::Endpoint, _) => vec![crate::status::end_words(&ew_api::output::WireEnd::Unknown)],
        _ => vec![leaf(ty, json)],
    }
}

/// A structured value in words: its name (a profile's "DBU/WH 24 V", in the UI language where it has one),
/// else its key or its default (a numbering's scheme), else the count of its items or members.
fn json_words(json: &Value) -> String {
    let named = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Object(m) => m
            .get(strings::rule_language())
            .or_else(|| m.get(strings::rule_language().split('-').next().unwrap_or("en")))
            .or_else(|| m.get("en"))
            .or_else(|| m.values().next())
            .and_then(Value::as_str)
            .map(str::to_owned),
        _ => None,
    };
    match json {
        Value::Object(m) => m
            .get("name")
            .and_then(named)
            .or_else(|| {
                ["key", "default"]
                    .iter()
                    .find_map(|k| m.get(*k)?.as_str())
                    // A scheme by its name where the value holds it (a numbering's default), else by its key.
                    .map(|key| {
                        m.get("schemes")
                            .and_then(Value::as_array)
                            .and_then(|all| {
                                all.iter()
                                    .find(|s| s.get("key").and_then(Value::as_str) == Some(key))
                            })
                            .and_then(|s| s.get("name"))
                            .and_then(named)
                            .unwrap_or_else(|| key.to_owned())
                    })
            })
            .unwrap_or_else(|| strings::format_count(crate::count_key!("props-items"), m.len())),
        Value::Array(items) => strings::format_count(crate::count_key!("props-items"), items.len()),
        other => other.to_string(),
    }
}

/// Writes the sheet's header in words: a record without a title of its own by its kind as a heading
/// in the UI language ("Project", not `project`), a wire without a number and a fluid line by its line kind ("Working
/// line", "Werkleiding") in words, its ID row likewise, and a selection of several records by its count and kind ("2
/// apparaten").
pub fn header_in_words(sheet: &mut PropertySheet) {
    // Things on one face by the words a person has for them, with their face and page under the title (doc 12-3d
    // §12.6).
    let english = sheet.header.title.clone();
    if let Some((title, line)) = &sheet.header.thing {
        sheet.header.title = strings::render(title);
        sheet.header.subtitle = Some(strings::render(line));
        id_row_in_words(sheet, &english);
        return;
    }
    if let Some(title) = &sheet.header.title_text {
        sheet.header.title = strings::render(title);
        id_row_in_words(sheet, &english);
        return;
    }
    // A selection of several records is titled by its first section's count and kind in the UI
    // language ("2 apparaten"), as the card lines are (FT52i), or by its count when it has no section.
    let picked: usize = sheet.header.kinds.iter().map(|(_, n)| n).sum();
    // Nothing picked ("0 items") is counted in words too.
    if picked != 1 {
        sheet.header.title = match sheet.sections.first() {
            Some(s) => strings::format(
                key!("props-header-many"),
                &[
                    &s.targets.len().to_string(),
                    &kind_plural(&s.kind, s.targets.len()),
                ],
            ),
            None => strings::format_count(crate::count_key!("props-items"), picked),
        };
        return;
    }
    let [(kind, 1)] = sheet.header.kinds.as_slice() else {
        return;
    };
    // A page item titled by its kind's words (`free text`) by that kind's one name (`Text`).
    let item_kind = (kind == "page_item")
        .then(|| {
            sheet
                .sections
                .iter()
                .flat_map(|s| &s.rows)
                .find(|r| r.path == "kind")
        })
        .flatten()
        .and_then(|r| match &r.value {
            RowValue::One {
                json: Value::Object(m),
                ..
            } if m.len() == 1 => m.keys().next().cloned(),
            RowValue::One {
                json: Value::String(s),
                ..
            } => Some(s.clone()),
            _ => None,
        });
    if sheet.header.title == *kind {
        sheet.header.title = strings::kind_heading(kind);
    } else if let Some(variant) = item_kind.filter(|v| sheet.header.title == v.replace('_', " ")) {
        sheet.header.title = strings::page_item_name(&variant).to_owned();
    } else if kind == "connection" && sheet.header.title == "bus line" {
        sheet.header.title = strings::text(key!("choice-connection-kind-bus")).to_owned();
    } else if kind == "connection"
        && let Some(rest) = sheet.header.title.strip_prefix(ew_api::output::UNNUMBERED_WIRE)
        && (rest.is_empty() || rest.starts_with(" \u{b7} "))
    {
        // A wire without a number in words (one stretch or several).
        sheet.header.title = format!("{}{rest}", strings::text(key!("props-wire-unnumbered")));
    } else if kind == "connection"
        && let Some(RowValue::One {
            json: Value::String(word),
            ..
        }) = sheet
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|r| r.path == "line_kind")
            .map(|r| &r.value)
    {
        let words = strings::field_choice_text("connection", "line_kind", word);
        sheet.header.title = strings::format(key!("props-fluid-line"), &[&words]);
    }
    id_row_in_words(sheet, &english);
}

/// The ID row names the record as its title does: where the title, `english` before, is worded, so is the row.
fn id_row_in_words(sheet: &mut PropertySheet, english: &str) {
    if sheet.header.title != english {
        for row in sheet.sections.iter_mut().flat_map(|s| &mut s.rows) {
            if let RowValue::One { text, .. } = &mut row.value
                && row.path == "id"
                && *text == english
            {
                text.clone_from(&sheet.header.title);
            }
        }
    }
}

/// What the one selected device is, in the UI language, the header's line under the title: what it is
/// first — a PLC station or module, a terminal, a strip or a cable by that word, anything else by its symbol's name —
/// then its natures ("Compressed-air supply point · pneumatic", "5/2 valve, solenoid and spring · pneumatic, 1
/// solenoid", "PLC station · CPU", "Valve terminal · PLC station on PROFIBUS DP", "Valve terminal · multipin, wired",
/// "Terminal"). A valve's electrical points are its solenoids, so a fluid device with solenoids counts them instead of
/// saying electrical.
pub fn what_words(what: &SheetWhat) -> String {
    use ew_api::symbols::schema::{Discipline, StationRole};
    if let Some(kind) = &what.terminal {
        return terminal_kind_text(kind);
    }
    let n = &what.natures;
    let word = |k: Key<'static>| strings::text(k).to_owned();
    let role = |r: &StationRole| {
        serde_json::to_value(r)
            .ok()
            .and_then(|v| v.as_str().map(strings::choice_text))
            .unwrap_or_default()
    };
    let (lead, mut details): (Option<String>, Vec<String>) = match &n.station {
        Some(r) => (Some(word(key!("nature-plc-station"))), vec![role(r)]),
        None if n.module => (Some(word(key!("nature-plc-module"))), Vec::new()),
        None if n.terminal => (Some(word(key!("nature-terminal"))), Vec::new()),
        None if n.strip => (Some(word(key!("nature-strip"))), Vec::new()),
        // A cable's mark stands for its cable (it read as a raw wire marker).
        None if n.cable && what.mark => (Some(word(key!("nature-cable-mark"))), Vec::new()),
        None if n.cable => (Some(word(key!("nature-cable"))), Vec::new()),
        None => (
            what.symbol
                .as_ref()
                .map(crate::shell::symbol_document::name_words),
            Vec::new(),
        ),
    };
    if n.station.is_none() && !n.module && !n.terminal && !n.strip && !n.cable {
        for d in &n.disciplines {
            let k = match d {
                Discipline::Electrical if n.fluid() && what.solenoids > 0 => continue,
                Discipline::Electrical => key!("nature-electrical"),
                Discipline::Pneumatic => key!("nature-pneumatic"),
                Discipline::Vacuum => key!("nature-vacuum"),
                Discipline::Hydraulic => key!("nature-hydraulic"),
                Discipline::Bus | Discipline::Unknown(_) => continue,
            };
            details.push(word(k));
        }
        if n.fluid() && what.solenoids > 0 {
            details.push(strings::format_count(
                count_key!("nature-solenoids"),
                what.solenoids,
            ));
        }
        if n.bus_device() {
            details.push(word(key!("nature-bus-device")));
        }
        if n.mechanical_only() {
            details.push(word(key!("nature-mechanical")));
        }
    }
    let details = details.join(", ");
    match lead.filter(|l| !l.is_empty()) {
        Some(lead) if details.is_empty() => lead,
        Some(lead) => strings::format(key!("props-what"), &[&lead, &details]),
        None => strings::sentence_start(&details).into_owned(),
    }
}

/// What kind of valve terminal it is, in words: `Valve terminal · PLC station on PROFIBUS DP`, `Valve
/// terminal · PLC station with bus node`, `Valve terminal · multipin, wired`. Properties' header, the terminal's menu
/// and its row's hover in the Devices list say it.
pub fn terminal_kind_text(kind: &ew_api::output::TerminalKind) -> String {
    use ew_api::output::TerminalKind;
    match kind {
        TerminalKind::BusNode { bus: Some(bus) } => strings::format(key!("kind-terminal-bus"), &[bus]),
        TerminalKind::BusNode { bus: None } => strings::text(key!("kind-terminal-bus-node")).to_owned(),
        TerminalKind::Multipin => strings::text(key!("kind-terminal-multipin")).to_owned(),
    }
}

/// The display text of a row's value in the grid and the describe text: one value's text, `‹varies›` with its count,
/// or empty when absent.
pub fn value_text(row: &PropRow) -> String {
    match &row.value {
        RowValue::One { text, .. } => text.clone(),
        RowValue::Varies { count, .. } => strings::format(key!("props-varies"), &[&count.to_string()]),
        RowValue::Absent => String::new(),
    }
}

/// One entry of a row's actions menu: a row action of the grid, the shell's Make variable, which remembers the row's field as a variable of the next Save as macro…, or a Parts row's Choose
/// part…, Add part… and Edit part….
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowMenuItem {
    /// A row action of the grid.
    Action(RowAction),
    /// Make variable (`props.make_variable`).
    MakeVariable,
    /// Choose part… on a Parts row: `part.choose` for the device's own part (doc 07 §5.11), labelled Replace part…
    /// where the device has one.
    ChoosePart {
        /// Whether the device has a part of its own (a use without an added-part number), which the choice replaces.
        own: bool,
    },
    /// Replace part… on a part use's Part row (its row action Edit, named for what it does): `part.choose` for use
    /// `index`, the part dialog headed "Another part for …" (doc 07 §5.11).
    ReplacePart {
        /// The part use.
        index: usize,
    },
    /// Add part… on a Parts row: `part.choose add=true`.
    AddPart,
    /// Remove part on an added part's Part row: the part use removed (`fields.set` of `parts`), its functions that are
    /// neither drawn nor wired with it (doc 07 §5.11).
    RemovePart {
        /// The part use.
        index: usize,
    },
    /// Type not known yet… on a Parts row, beside Choose part…: `part.placeholder` (the part dialog with its field).
    Placeholder,
    /// Edit part… on a Parts row that names a part: `parts.open`.
    EditPart,
    /// Go to source on a derived or inherited row whose source is a row of a record or of the project (doc 16 §6.2):
    /// that row, with the cursor on it.
    GoToSource,
    /// Mark not used (`on`) or Mark used on a device's connection point row: `cp.unused`.
    CpUnused {
        /// Whether the point is to be marked not used.
        on: bool,
    },
    /// Function text over its path on a device's Function text row, while one of its symbols is selected:
    /// `text.function_over_path`.
    FunctionOverPath,
    /// Next free address on a bus port's Address row: its next free station address, as EW-BUS-001's quick fix gives
    /// an open port one (`Session::next_free_address`).
    NextFreeAddress,
    /// Rename… on a field of the project's own: `field.rename`.
    RenameField,
    /// Remove on a field of the project's own: `field.remove`.
    RemoveField,
    /// Bridge terminals on a terminal's Bridge row, where the selected terminals take a bridge: `strip.bridge`.
    BridgeTerminals,
    /// Take out of the bridge on a terminal's Bridge row, where a selected terminal is in one: `strip.unbridge`.
    TakeOutOfBridge,
    /// Renumber wires… on a wire's Wire number row (doc 08 §5.4): `wires.renumber`, its card on the selected wires.
    RenumberWires,
    /// Renumber pages… on a page's Number row: `pages.renumber`, its form on the page's section.
    RenumberPages,
    /// Choose plug… on the row of a port closed with a plug (doc 11 §8.4 rule 10): `part.choose` for that port.
    ChoosePlug,
    /// Open the port on a closed port's row: `fluid.port.close` without a closure.
    OpenPort,
    /// The link beside the row's value (the workshop stock's Open in Parts, a duct's Select them), named by its first
    /// action: what F and a click on the link run (`props.follow`).
    Link {
        /// The link's first action.
        action: &'static str,
    },
    /// A cylinder sensor's entry on an actuator's Sensors row or on a sensor's Input row (doc 11 §3.4): the entry of
    /// action `action` labelled `label` that the sensor's menus offer (`shell::sensor_menu::sensor_entries`), or
    /// Select sensor (`select.set`) and Delete sensor (`fluid.delete_sensor`).
    Sensor {
        /// The action.
        action: &'static str,
        /// The sensor.
        sensor: ew_api::output::Uuid,
        /// Its label.
        label: Key<'static>,
    },
}

/// What an entry of the row's actions menu does, its tooltip, where its label does not say it (Make variable read as the
/// stand-in part); `None` for the others.
pub fn menu_tip(item: RowMenuItem) -> Option<&'static str> {
    match item {
        RowMenuItem::MakeVariable => Some(strings::text(key!("props-tip-make-variable"))),
        _ => None,
    }
}

/// The label of an entry of the row's actions menu.
pub fn menu_label(item: RowMenuItem) -> &'static str {
    match item {
        RowMenuItem::Action(a) => action_label(a),
        RowMenuItem::MakeVariable => strings::text(key!("props-action-make-variable")),
        // Choose part… where the row names no part, Replace part… where it does (doc 07 §5.11).
        RowMenuItem::ChoosePart { own: false } => strings::text(key!("action-part-choose")),
        RowMenuItem::ChoosePart { own: true } => strings::text(key!("action-part-replace")),
        RowMenuItem::ReplacePart { .. } => strings::text(key!("action-part-replace")),
        RowMenuItem::AddPart => strings::text(key!("action-part-add")),
        RowMenuItem::RemovePart { .. } => strings::text(key!("action-part-remove")),
        RowMenuItem::Placeholder => strings::text(key!("action-part-placeholder")),
        RowMenuItem::EditPart => strings::text(key!("action-part-edit-card")),
        RowMenuItem::GoToSource => strings::text(key!("props-action-go-to-source")),
        RowMenuItem::CpUnused { on: true } => strings::text(key!("action-cp-unused")),
        RowMenuItem::CpUnused { on: false } => strings::text(key!("props-action-cp-used")),
        RowMenuItem::FunctionOverPath => strings::text(key!("action-text-function-over-path")),
        RowMenuItem::NextFreeAddress => strings::text(key!("props-action-next-free-address")),
        RowMenuItem::RenameField => strings::text(key!("action-field-rename")),
        RowMenuItem::RemoveField => strings::text(key!("action-field-remove")),
        RowMenuItem::BridgeTerminals => strings::text(key!("action-strip-bridge")),
        RowMenuItem::TakeOutOfBridge => strings::text(key!("action-strip-unbridge")),
        RowMenuItem::RenumberWires => strings::text(key!("action-wires-renumber")),
        RowMenuItem::RenumberPages => strings::text(key!("action-pages-renumber")),
        RowMenuItem::ChoosePlug => strings::text(key!("props-action-choose-plug")),
        RowMenuItem::OpenPort => strings::text(key!("props-action-open-port")),
        RowMenuItem::Link { action } => crate::actions::find(action).map_or(action, |a| a.label()),
        RowMenuItem::Sensor { label, .. } => strings::text(label),
    }
}

/// The label of a row action in the row's actions menu (doc 16a §6.8: "Reset to derived", "Freeze").
pub fn action_label(action: RowAction) -> &'static str {
    strings::text(match action {
        RowAction::Edit => key!("props-action-edit"),
        RowAction::Clear => key!("props-action-clear"),
        RowAction::Override => key!("props-action-override"),
        RowAction::Reset => key!("props-action-reset"),
        RowAction::Freeze => key!("props-action-freeze"),
        RowAction::Unfreeze => key!("props-action-unfreeze"),
    })
}

/// Whether the phrase `t`, or a phrase it is made of, is said by one of the keys `keys`.
fn says(t: &ew_api::Text, keys: &[&str]) -> bool {
    keys.contains(&t.key())
        || t.args()
            .iter()
            .any(|a| matches!(a, ew_api::TextArg::Text(part) if says(part, keys)))
}

/// The first phrase of `t`: its first part where it is phrases joined (`via-joined`), else itself.
fn first_phrase(t: &ew_api::Text) -> &ew_api::Text {
    match t.args().first() {
        Some(ew_api::TextArg::Text(part)) if t.key() == "via-joined" => first_phrase(part),
        _ => t,
    }
}

/// The provenance chip's text (an icon glyph and words, never colour alone; FR-UI-025), its phrase in the UI language.
pub fn chip_text(p: &Provenance) -> String {
    match p {
        Provenance::Authored => strings::text(key!("chip-authored")).to_owned(),
        Provenance::Inherited { from } => strings::format(key!("chip-inherited"), &[&strings::render(from)]),
        Provenance::Derived { via } => strings::format(key!("chip-derived"), &[&strings::render(via)]),
        Provenance::Overridden { note } => {
            strings::format(key!("chip-overridden"), &[&strings::render(note)])
        }
        Provenance::Frozen { note } => strings::format(key!("chip-frozen"), &[&strings::render(note)]),
        Provenance::Library { item } => strings::format(key!("chip-library"), &[&strings::render(item)]),
        Provenance::Generated { block } => {
            strings::format(key!("chip-generated"), &[&strings::render(block)])
        }
        Provenance::Varies { count } => strings::format(key!("chip-varies"), &[&count.to_string()]),
    }
}

/// The provenance chip's one word (doc 16a §6.8): the value's source, "page" for a value inherited from a page (or
/// from a structure box on a page), "inherited" for any other inheritance; a derived value from a potential definition,
/// a profile, a cable's core or a default by that source ("potential", "profile", "cable", "default"); else the kind
/// ("computed", "override", "frozen", "library", "generated", "varies"); an authored value has no chip (the word is
/// empty). [`chip_text`] is the whole text (the tooltip and the accessible description). The source is read from the
/// keys of the phrase, never from its words.
pub fn chip_word(p: &Provenance) -> &'static str {
    match p {
        Provenance::Authored => "",
        Provenance::Inherited { from } if says(from, &["via-page", "via-structure-box-on-page"]) => {
            strings::text(key!("chip-word-page"))
        }
        Provenance::Inherited { .. } => strings::text(key!("chip-word-inherited")),
        // A size that no protective device's rating sizes says why where it shows: for want of a supply, or of a
        // protective device upstream; a colour that no row of the profile gives because its potential has no type
        // says that.
        Provenance::Derived { via } if says(via, &["via-no-supply", "via-unfed"]) => {
            strings::text(key!("chip-word-no-supply"))
        }
        Provenance::Derived { via } if says(via, &["via-no-protection"]) => {
            strings::text(key!("chip-word-no-protection"))
        }
        Provenance::Derived { via } if says(via, &["via-colour-untyped"]) => {
            strings::text(key!("chip-word-no-type"))
        }
        // A potential's name, type or voltage names what gives it where no definition does (doc 08 §14.4 rule 2).
        Provenance::Derived { via } if says(via, &["via-pin-role", "via-pin-name"]) => {
            strings::text(key!("chip-word-pin"))
        }
        Provenance::Derived { via } if says(via, &["via-source-output"]) => {
            strings::text(key!("chip-word-output"))
        }
        Provenance::Derived { via } if says(via, &["via-fed-through"]) => {
            strings::text(key!("chip-word-supply"))
        }
        Provenance::Derived { via } if says(via, &["via-interruption-point"]) => {
            strings::text(key!("chip-word-point"))
        }
        // A wire property names the level of the chain it comes from.
        Provenance::Derived { via } if says(via, &["prop-via-colour-profile", "prop-via-size-profile"]) => {
            strings::text(key!("chip-word-profile"))
        }
        Provenance::Derived { via }
            if ["prop-via-potential", "via-potential-definition-at"].contains(&first_phrase(via).key()) =>
        {
            strings::text(key!("chip-word-potential"))
        }
        Provenance::Derived { via } if first_phrase(via).key() == "prop-via-core" => {
            strings::text(key!("chip-word-cable"))
        }
        // A tube's length from the project's estimates: the Tube table's word for it.
        Provenance::Derived { via } if says(via, &["via-tube-estimate"]) => {
            strings::text(key!("nav-badge-estimate"))
        }
        Provenance::Derived { via }
            if via.key() == "via-project-default"
                || ["prop-via-built-in", "via-colour-no-row"].contains(&first_phrase(via).key()) =>
        {
            strings::text(key!("chip-word-default"))
        }
        Provenance::Derived { .. } => strings::text(key!("chip-word-derived")),
        Provenance::Overridden { .. } => strings::text(key!("chip-word-override")),
        Provenance::Frozen { .. } => strings::text(key!("chip-word-frozen")),
        Provenance::Library { .. } => strings::text(key!("chip-word-library")),
        Provenance::Generated { .. } => strings::text(key!("chip-word-generated")),
        Provenance::Varies { .. } => strings::text(key!("chip-word-varies")),
    }
}

/// Visual tone for a provenance pill in Properties.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProvenanceTone {
    /// Passive source (`derived`, `page`, `inherited`, `default`, `library`, `generated`, `varies`).
    Passive,
    /// Active user exception (`override`, `frozen`).
    Active,
    /// Missing upstream requirement (`no supply`, `no protection`, `no type`).
    Warning,
}

/// Visual tone for `p`'s provenance pill.
pub fn provenance_tone(p: &Provenance) -> ProvenanceTone {
    match p {
        Provenance::Overridden { .. } | Provenance::Frozen { .. } => ProvenanceTone::Active,
        Provenance::Derived { via }
            if says(
                via,
                &[
                    "via-no-supply",
                    "via-unfed",
                    "via-colour-untyped",
                    "via-no-protection",
                ],
            ) =>
        {
            ProvenanceTone::Warning
        }
        _ => ProvenanceTone::Passive,
    }
}

#[cfg(test)]
mod tests {
    use ew_api::output::table_edit::compose;
    use serde_json::json;

    use super::*;

    /// A section's header names its kind in sentence case, singular for one record.
    #[test]
    fn a_section_header_reads_in_sentence_case() {
        assert_eq!(
            [
                section_header("device", 1),
                section_header("device", 2),
                section_header("potential_def", 3)
            ],
            ["Device (1)", "Devices (2)", "Potential definitions (3)"]
        );
        // One record's kind in the UI language.
        assert!(strings::set_locale("nl"));
        assert_eq!(section_header("device", 1), "Apparaat (1)");
        // Several records' kind in the plural of the UI language.
        assert_eq!(
            [section_header("device", 2), section_header("potential_def", 3)],
            ["Apparaten (2)", "Potentiaaldefinities (3)"]
        );
        assert!(strings::set_locale("en"));
    }

    /// A selection whose records share no field names each kind with its count in the UI language, never by its code
    /// word; nothing selected is counted in words as well.
    #[test]
    fn a_selection_without_common_fields_names_its_kinds_in_words() {
        let sheet = |kinds: Vec<(&str, usize)>| PropertySheet {
            rev: 0,
            header: ew_api::output::SheetHeader {
                title: "0 items".to_owned(),
                items: kinds.iter().map(|(_, n)| n).sum(),
                kinds: kinds.into_iter().map(|(k, n)| (k.to_owned(), n)).collect(),
                ..Default::default()
            },
            sections: Vec::new(),
            missing: 0,
            read_only: None,
            languages: Vec::new(),
        };
        let mixed = sheet(vec![("representation", 2), ("page_item", 1)]);
        assert_eq!(
            empty_sheet_text(&mixed),
            "No common fields. The selection contains 2 symbols, 1 page item."
        );
        assert!(strings::set_locale("nl"));
        let words = empty_sheet_text(&mixed);
        assert!(
            !words.contains("page_item") && !words.contains("representation"),
            "{words}"
        );
        let mut none = sheet(Vec::new());
        header_in_words(&mut none);
        assert_eq!(none.header.title, "0 elementen");
        assert!(strings::set_locale("en"));
    }

    /// The card line's and the toast's kind reads in the UI language inside a sentence.
    #[test]
    fn a_card_kind_reads_in_the_ui_language() {
        assert_eq!(
            [
                kind_plural("device", 1),
                kind_plural("device", 2),
                kind_plural("medium", 2)
            ],
            ["device", "devices", "media"]
        );
        assert!(strings::set_locale("nl"));
        let dutch = [
            kind_plural("device", 1),
            kind_plural("device", 2),
            kind_plural("potential_def", 3),
        ];
        assert!(strings::set_locale("en"));
        assert_eq!(dutch, ["apparaat", "apparaten", "potentiaaldefinities"]);
    }

    /// A row another command edits names the command by its title, in the UI language, never its ID.
    #[test]
    fn a_read_only_reason_names_the_command_by_its_title() {
        let folio = FieldReadOnly::Command {
            command: "page.renumber".to_owned(),
            action: None,
        };
        assert_eq!(reason_text(&folio), "changed by Renumber pages");
        assert!(strings::set_locale("nl"));
        assert_eq!(reason_text(&folio), "gewijzigd door Pagina's hernummeren");
        assert!(strings::set_locale("en"));
    }

    /// Doc 16a §6.8: the chip names the source in one word; an authored value has none.
    #[test]
    fn the_chip_word_names_the_source() {
        let inherited = |from: ew_api::Text| Provenance::Inherited { from };
        let derived = |via: ew_api::Text| Provenance::Derived { via };
        assert_eq!(chip_word(&Provenance::Authored), "");
        assert_eq!(chip_word(&inherited(ew_api::text!("via-page", "101"))), "page");
        assert_eq!(
            chip_word(&inherited(ew_api::text!("via-structure-box-on-page", "103"))),
            "page"
        );
        assert_eq!(
            chip_word(&inherited(ew_api::text!("via-project-description"))),
            "inherited"
        );
        assert_eq!(chip_word(&inherited(ew_api::Text::bare("-X1"))), "inherited");
        assert_eq!(chip_word(&derived(ew_api::text!("via-numbering"))), "computed");
        // The source is read from the phrase's keys, also where it joins others.
        let unfed = ew_api::text!(
            "via-joined",
            ew_api::text!("via-connectivity"),
            ew_api::text!("via-no-supply")
        );
        assert_eq!(chip_word(&derived(unfed)), "no supply");
        assert_eq!(
            chip_word(&derived(ew_api::text!("via-project-default"))),
            "default"
        );
        assert_eq!(
            chip_word(&Provenance::Overridden {
                note: ew_api::text!("via-override")
            }),
            "override"
        );
        assert_eq!(
            chip_word(&Provenance::Frozen {
                note: ew_api::text!("via-frozen")
            }),
            "frozen"
        );
        assert_eq!(
            chip_word(&Provenance::Library {
                item: ew_api::Text::bare("EW-GEN-TRM-1 v1")
            }),
            "library"
        );
        assert_eq!(
            chip_word(&Provenance::Generated {
                block: ew_api::Text::bare("b")
            }),
            "generated"
        );
        assert_eq!(chip_word(&Provenance::Varies { count: 2 }), "varies");
    }

    #[test]
    fn the_policy_follows_fr_ui_044() {
        assert_eq!(
            policy(1, false, 0, Cost::Interactive, true, true),
            Decision::Direct
        );
        assert_eq!(
            policy(12, false, 0, Cost::Interactive, true, true),
            Decision::Direct
        );
        assert_eq!(
            policy(501, false, 0, Cost::Interactive, true, true),
            Decision::Card(key!("reason-bulk"))
        );
        assert_eq!(
            policy(2, true, 0, Cost::Interactive, true, true),
            Decision::Card(key!("reason-identifiers"))
        );
        assert_eq!(
            policy(1, true, 1, Cost::Interactive, false, true),
            Decision::Direct
        );
        assert_eq!(
            policy(1, false, 2, Cost::Interactive, false, true),
            Decision::Card(key!("reason-identifiers"))
        );
        // A bulk command's edit: at once when the field is its whole effect, else the card says what else changes.
        assert_eq!(policy(1, false, 0, Cost::Bulk, true, true), Decision::Direct);
        assert_eq!(
            policy(1, false, 0, Cost::Bulk, false, true),
            Decision::Card(key!("reason-bulk-command"))
        );
        assert_eq!(
            policy(1, false, 0, Cost::Interactive, true, false),
            Decision::Error
        );
    }

    #[test]
    fn a_leaf_is_composed_into_its_member() {
        let parts = json!([{"part": {"copy": "a"}, "qty": "1"}, {"part": {"copy": "b"}, "qty": "2"}]);
        assert_eq!(
            compose("parts", "parts[1].qty", Some(&parts), &json!("3")).unwrap(),
            json!([{"part": {"copy": "a"}, "qty": "1"}, {"part": {"copy": "b"}, "qty": "3"}])
        );
        assert_eq!(
            compose("structure", "structure.location", None, &json!("n1")).unwrap(),
            json!({"location": "n1"})
        );
        assert_eq!(
            compose(
                "structure",
                "structure.location",
                Some(&json!({"location": "n1", "function": "f"})),
                &Value::Null
            )
            .unwrap(),
            json!({"function": "f"})
        );
        assert_eq!(compose("title", "title", None, &json!("x")).unwrap(), json!("x"));
        assert!(compose("parts", "partsx", None, &json!(1)).is_none());
        assert!(compose("parts", "parts[5].qty", Some(&parts), &json!("1")).is_none());
    }

    #[test]
    fn list_item_defaults() {
        assert_eq!(item_default(&FieldType::Text), json!(""));
        assert_eq!(item_default(&FieldType::Bool), json!(false));
        assert_eq!(
            item_default(&FieldType::Int {
                min: Some(1),
                max: None
            }),
            json!(1)
        );
    }

    /// A page's chip filters Messages by its folio facet, a device's by its tag.
    #[test]
    fn a_finding_chip_filters_a_page_by_folio_and_a_device_by_tag() {
        use ew_api::output::SheetHeader;
        let page = SheetHeader {
            title: "101 Control".into(),
            items: 1,
            kinds: vec![("page".into(), 1)],
            ..SheetHeader::default()
        };
        assert_eq!(super::findings_filter(&page), "page:101");
        let device = SheetHeader {
            title: "-101S1".into(),
            items: 1,
            kinds: vec![("device".into(), 1)],
            ..SheetHeader::default()
        };
        assert_eq!(super::findings_filter(&device), "-101S1");
    }
}
