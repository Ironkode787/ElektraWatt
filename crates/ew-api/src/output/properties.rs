// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The property sheet: what the property grid shows for
//! a set of records — the sections every record reaches, each field's value over the section's targets with its
//! provenance and actions, and the closed list of derived rows with their authored partners.
//!
//! **Sections**. A representation reaches its functions and their devices, a function its device; a section is
//! shown when every selected record reaches it, its targets the union of the records reached, in label order
//! ([`order_records`], never by ID alone). Section order: device, function, representation, connection,
//! junction, page, then the other kinds by rank.
//!
//! **Values** (doc 16 §6.2). Equal canonical JSON on every target is one value; else `‹varies›` with the distinct count and
//! up to eight texts in the natural order of the texts (a link lists records by label, not by UUID). A list's items are rows only when the list is equal on every
//! target; a device aspect's members only when every target has the aspect.
//!
//! **Derived rows** (doc 16 §6.2) come first in their category, each with the authored path its actions write.
//!
//! Plain functions over `Q`: no memoised family of its own; the derived values are the memoised queries
//! `device_tag`, `structure_of`, `wire_props_of`, `wire_numbers`, `potential_partition`, `potential_name`,
//! `title_block`, `xref_text`, `rep_anchor_cell` and the online check findings.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{
    DeviceTag, DisplayedTag, MainRep, PageOrder, PageRef, PropSource, Q, RepAnchorCell, TagSource, short_tag,
};
use ew_ids::{Id, Uuid};
use ew_model::EndpointKey;
use ew_schema::{
    Bond, Channel, Conductor, Connection, Device, DeviceLink, ExternalRef, Function, ImportLineage, Junction,
    Kind, Page, PageItem, PlcConfigProject, PotentialDef, ReportBlock, Representation, Revision, Section,
    StructureBox, StructureNode,
};
use serde_json::Value;

use super::fields::{Category, EditRoute, FieldReadOnly, FieldType, field_catalogue, format_with, spec_of};
use super::table_edit::{Seg, segments};
use crate::Session;

mod bus_rows;
mod connection_rows;
pub(crate) use connection_rows::{end_holder, one_wire, wire_of_selection};
mod context;
mod device_rows;
mod fluid_rows;
mod header;
mod inputs;
mod order;
mod page_rows;
mod potential_rows;
mod sections;
mod selection;
mod signal_rows;
use crate::commands::{Command as _, SetProfile};
pub(crate) use bus_rows::port_words;
use connection_rows::{ip_ends, potential_records, prop_via};
pub(crate) use context::{SheetCx, aspect_label, cable_length_text};
pub(crate) use device_rows::{
    base_cp_designation, cable_gland, cp_designation_command, device_cp_entries, duplicate_cp_host,
    gland_part, no_gland_why, strip_accessory_rows, tech_data_with, variant_parts, variant_use,
};
pub use fluid_rows::DeviceMedia;
pub(crate) use fluid_rows::{medium_points, mounted_words, source_port};
use header::marked_cable;
pub(super) use header::record_title;
pub(in crate::output) use order::function_label;
pub(crate) use order::{order_key, order_records};
pub(super) use sections::company_edit;
use sections::{Built, derived, merge, row_value};
pub use selection::{CompanyColour, SelectionWords, WireColours, WireEnd};

/// The property sheet of a set of records.
#[derive(Clone, PartialEq, Debug)]
pub struct PropertySheet {
    /// The revision it was made at.
    pub rev: u64,
    /// The header.
    pub header: SheetHeader,
    /// The sections every selected record reaches, in section order.
    pub sections: Vec<SheetSection>,
    /// The IDs that name no record of a sheet kind (deleted, unknown, a library copy).
    pub missing: usize,
    /// Why every row is read-only (the front end's read-only reason; `None` from the session).
    pub read_only: Option<String>,
    /// The project languages, source first.
    pub languages: Vec<String>,
}

/// The sheet's header (doc 16 §6.1).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SheetHeader {
    /// A record's tag, wire number, folio and title or name; for several `<n> <kind plural>`.
    pub title: String,
    /// The localized title when the header names a record by a translated kind word (an interruption point, external
    /// reference or earth connection), rendered by the window in its language; `None` when `title` is already a user
    /// name, tag or handled by kind.
    pub title_text: Option<crate::Text>,
    /// How many selected records were found.
    pub items: usize,
    /// The selected records per kind, in kind order.
    pub kinds: Vec<(String, usize)>,
    /// The device's function text.
    pub subtitle: Option<String>,
    /// The main representation's folio and anchor cell (`102-B6`).
    pub location: Option<String>,
    /// The open findings of the drafting scheme on the sheet's records.
    pub findings: Vec<FindingChip>,
    /// The words the record's findings name it by where its title is in none of them (a tube, an unnumbered wire): the
    /// Messages filter of its finding chips; `None`: the title is.
    pub filter: Option<String>,
    /// What the one selected device is; `None` for anything but one device, its function or its symbol.
    pub what: Option<SheetWhat>,
    /// Of things on one face (doc 12-3d §12.6): the title as the program words it ("Cable gland of -101W1", "4 devices,
    /// 3 cable glands") and the line under it ("hole H1 · on Bottom of -UC1 · page 905"), a window renders them in its
    /// language; of the line to a fitting screwed into a port "Screwed in" and which fitting in which port (doc 11 §8.4
    /// rule 23); `None` for every other selection.
    pub thing: Option<(crate::Text, crate::Text)>,
    /// The main part number of the one selected device, if a part is assigned.
    pub part_summary: Option<String>,
    /// Compact resolved structure designation (`=P01+UC1`) for one selected device or page.
    pub structure_summary: Option<String>,
    /// The word of the kind (`parts_list`) of the one report block shown, itself or its place picked, while it prints no
    /// page: "not printed", and the kind's sentence of what gives it rows (`crate::report_fills`).
    pub unprinted: Option<String>,
}

/// What the one selected device is, for the header's line under the title ("Compressed-air supply point ·
/// pneumatic"): its natures, its symbol's name and what a valve or a station adds. A window writes it in its language.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SheetWhat {
    /// Its natures.
    pub natures: super::Natures,
    /// The name of its main representation's symbol in every language it has; `None` for a device not drawn.
    pub symbol: Option<ew_mltext::MlText>,
    /// The number of its solenoids (a valve's).
    pub solenoids: usize,
    /// What kind of valve terminal it is (`Session::terminal_kind`); `None` for any other device.
    pub terminal: Option<super::TerminalKind>,
    /// Whether what is selected is the cable's mark on a page, which stands for the cable (it read as a raw wire
    /// marker).
    pub mark: bool,
}

/// One finding in the header.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FindingChip {
    /// The rule ID (`EW-CORE-023`).
    pub rule: String,
    /// Its severity.
    pub severity: crate::checks::Severity,
    /// The message.
    pub message: String,
    /// The folio in lower case of a completeness finding's page (its page, else its primary target's), `None` for
    /// any other kind: the finding is pending while that page is the editing page, as the Messages pane counts it
    /// The chip counts what the pane counts).
    pub pending_on: Option<String>,
}

/// One section: the rows of one record kind over its targets.
#[derive(Clone, PartialEq, Debug)]
pub struct SheetSection {
    /// The record kind.
    pub kind: String,
    /// The records, in label order: the printed label, then the place, the ID only as the last key.
    pub targets: Vec<Uuid>,
    /// The rows.
    pub rows: Vec<PropRow>,
    /// The interface a section of one port function stands for, in words ("X1"): a bus symbol that draws two or more
    /// port functions shows a section per function (doc 10 §2.7); `None` for every other section.
    pub port: Option<String>,
}

impl SheetSection {
    /// The section's key, the part of its rows' keys before the `/`: its kind, or `<kind>@<interface>` for the section
    /// of one network port of a bus symbol ([`SheetSection::port`]).
    pub fn key(&self) -> String {
        match &self.port {
            Some(port) => format!("{}@{port}", self.kind),
            None => self.kind.clone(),
        }
    }
}

/// The row a wire's cross-section or colour that its cable core gives goes to: the cable's Parts row, whose part gives
/// its cores ("Change it at cable -W1").
pub const CABLE_SOURCE_ROW: &str = "device/parts";

/// The title of a wire without a number, in English; a window writes it in its language.
pub const UNNUMBERED_WIRE: &str = "wire without a number";

/// One row (doc 16 §6.2).
#[derive(Clone, PartialEq, Debug)]
pub struct PropRow {
    /// `<kind>/<row path>` (`device/parts[0].qty`) or `<kind>/derived.<name>`; in the section of one network port of a
    /// bus symbol ([`SheetSection::port`]) `<kind>@<interface>/…` (`function@X1/bus_port.address`), so each port's rows
    /// have keys of their own.
    pub key: String,
    /// The row's path with list indices; for a derived row the authored partner's path (`tag.frozen`,
    /// `overrides.csa`), or `derived.<name>` when it has none.
    pub path: String,
    /// The category.
    pub category: Category,
    /// The nesting level.
    pub depth: u8,
    /// The value type.
    pub ty: FieldType,
    /// The value over the targets.
    pub value: RowValue,
    /// Where it comes from.
    pub provenance: Provenance,
    /// What a person can do with it.
    pub actions: Vec<RowAction>,
    /// How it is edited.
    pub route: EditRoute,
    /// Whether it is an outgoing identifier (FR-UI-044 rule 2).
    pub identifier: bool,
    /// Where a person goes to see or change the source of a derived or inherited value, when it has one (doc 16
    /// §6.2, "go to source").
    pub source: Option<SourceLink>,
    /// Whether its text names its stored value, a reference a window says on hover (an address profile by its
    /// name).
    pub named_reference: bool,
    /// Its label ([`RowLabel`]).
    pub label: RowLabel,
    /// A link the row offers beside its value (doc 12-3d §12.5: a duct's Wires row "Select them", a wire's Way row
    /// "Show on 902"); `None` for every other row.
    pub link: Option<RowLink>,
    /// A line under the row that says how its value is made (doc 12-3d §9: "Routed: 821 mm of way, 50 mm reserve at
    /// each end and a 300 mm door loop, rounded up to 1225 mm"; the way in words); `None` for every other row.
    pub note: Option<crate::Text>,
    /// The value as the program words it, phrases a window renders in its language and joins by
    /// [`PropRow::BETWEEN_WORDS`] (architecture §18: a text stays a text until the window renders it; `value`'s text is
    /// their English, which the command line prints): a duct's Fill, a placement's Ways, a device's part uses. Of a
    /// value that varies, a phrase whose English is a text of [`RowValue::Varies`]. Empty for a value that is no phrase.
    pub words: Vec<crate::Text>,
}

impl PropRow {
    /// What stands between the phrases of [`PropRow::words`] where they are joined into one text, in every language.
    pub const BETWEEN_WORDS: &str = " · ";
}

/// A row's label: what the row is called, worded where the row is drawn, in the window's language, so a language switch
/// needs no new row.
///
/// **What the type guarantees.** Its insides are private to `output::properties` and the modules under it; outside
/// them a label is made only from a keyed text (`From<Text>`, [`RowLabel::numbered`]) or by [`RowLabel::stored`] (a
/// name that data holds), never from a `String`. Inside them the catalogue's walker in `properties/sections.rs` makes
/// the third form, the label of a field of the catalogue: the shell words it from the text the field's kind and path
/// name, `field-<kind>-<path>`, and a missing text shows as every missing text does; and the fourth, the name of a list
/// item that another item of its list holds too, which the shell follows by the item's field label ("Sample Designer
/// (Party 4)"), so that two items never read alike. A text that carries no key
/// (`Text::bare`) given to the keyed way is not worded: it becomes the stored form, which the walk below sees. The
/// type cannot tell the two apart by its own type, since `Text` is one type; it tells by
/// [`Text::is_bare`](crate::Text::is_bare) when the label is made.
///
/// **What a test guarantees.** That a field of the catalogue has its label text in both languages (the walk over every
/// kind in `strings.rs`), and that a stored name is on a row of an **open** set only (the walk in `props_explain.rs`):
/// a field of the project's own, a part's technical value, a list item a person named, a member of free data that no
/// text of the program names. A member the program writes itself is no open set, whether or not the schema lists it.
#[derive(Clone, PartialEq, Debug)]
pub struct RowLabel(Form);

/// The four forms of a [`RowLabel`].
#[derive(Clone, PartialEq, Debug)]
enum Form {
    /// A field of the catalogue, by its kind and path.
    Field,
    /// A keyed text.
    Words(crate::Text),
    /// A name that data holds, as a bare text.
    Stored(crate::Text),
    /// The name of a list item that another item of its list holds too, as a bare text: the shell follows it by the
    /// item's field label.
    Shared(crate::Text),
}

impl RowLabel {
    /// The label of a name that data holds (a field of the project's own, a technical value of a part's own key, a list
    /// item a person named, a member no text of the program names): shown as it was written, in the reader's language
    /// where it was written in several. The one door a name enters a label by.
    pub fn stored(name: impl Into<crate::TextArg>) -> RowLabel {
        RowLabel(Form::Stored(crate::Text::bare(name)))
    }

    /// A word with the number of the item it names ("Wire 2", "Pin 3"): the label of one of several of a kind.
    pub fn numbered(word: crate::Text, number: usize) -> RowLabel {
        RowLabel::from(text!("row-numbered", word, number.to_string()))
    }

    /// Whether it is the label of a field of the catalogue.
    pub fn is_field(&self) -> bool {
        matches!(self.0, Form::Field)
    }

    /// Whether it is a keyed text of the program.
    pub fn is_words(&self) -> bool {
        matches!(self.0, Form::Words(_))
    }

    /// Whether it is a name that data holds ([`RowLabel::stored`]), shared by another item of its list or not.
    pub fn is_stored(&self) -> bool {
        matches!(self.0, Form::Stored(_) | Form::Shared(_))
    }

    /// Whether it is the name of a list item that another item of its list holds too, which the shell follows by the
    /// item's field label ("Sample Designer (Party 4)").
    pub fn is_shared(&self) -> bool {
        matches!(self.0, Form::Shared(_))
    }

    /// The text of a keyed or stored label; `None` for the label of a field of the catalogue, which the shell words by
    /// its kind and path.
    pub fn text(&self) -> Option<&crate::Text> {
        match &self.0 {
            Form::Field => None,
            Form::Words(t) | Form::Stored(t) | Form::Shared(t) => Some(t),
        }
    }
}

/// A keyed text is the label of a row the program names; a text without a key is a stored name.
impl From<crate::Text> for RowLabel {
    fn from(words: crate::Text) -> RowLabel {
        if words.is_bare() {
            RowLabel(Form::Stored(words))
        } else {
            RowLabel(Form::Words(words))
        }
    }
}

/// A link a Properties row offers beside its value: its words, and the window's actions it runs, in order (the page to
/// go to, then the selection to make).
#[derive(Clone, PartialEq, Debug)]
pub struct RowLink {
    /// Its words ("Select them", "Show on 902").
    pub label: crate::Text,
    /// The actions and their parameters.
    pub actions: Vec<(&'static str, Value)>,
}

/// A derived row (`<kind>/derived.<name>`) as a property sheet builds it: what it shows, and the authored row a write
/// goes to, if any. [`DerivedRow::row`] makes the [`PropRow`].
pub(crate) struct DerivedRow<'a> {
    /// The record kind (`device`).
    pub kind: &'a str,
    /// The derived row's name (`tag`).
    pub name: &'a str,
    /// The row a write goes to: its path, its route and whether it is an outgoing identifier; `None` for a read-only
    /// row without a command, whose path is `derived.<name>`.
    pub partner: Option<(&'a str, EditRoute, bool)>,
    /// The category.
    pub category: Category,
    /// The value type.
    pub ty: FieldType,
    /// Its label.
    pub label: RowLabel,
    /// The value over the targets.
    pub value: RowValue,
    /// Where it comes from.
    pub provenance: Provenance,
    /// What a person can do with it, where its route lets the grid make the write (a read-only row offers none).
    pub actions: Vec<RowAction>,
}

impl DerivedRow<'_> {
    /// The row, at depth 0 and without a source link.
    pub(crate) fn row(self) -> PropRow {
        let (path, route, identifier) = match self.partner {
            Some((path, route, identifier)) => (path.to_owned(), route, identifier),
            None => (
                format!("derived.{}", self.name),
                EditRoute::ReadOnly(FieldReadOnly::NoCommand),
                false,
            ),
        };
        let actions = if route.is_editable() {
            self.actions
        } else {
            Vec::new()
        };
        PropRow {
            key: format!("{}/derived.{}", self.kind, self.name),
            path,
            category: self.category,
            depth: 0,
            ty: self.ty,
            value: self.value,
            provenance: self.provenance,
            actions,
            route,
            identifier,
            source: None,
            named_reference: false,
            label: self.label,
            link: None,
            note: None,
            words: Vec::new(),
        }
    }
}

/// The row that holds the source of a derived or inherited value: the cross-section of a wire from the
/// size profile, a colour from a potential definition, a page's description from the project's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SourceLink {
    /// A row of the sheet of the record `id`: a potential definition, a cable's conductor, the connection that holds
    /// an override.
    Record {
        /// The record.
        id: Uuid,
        /// The row's key (`potential_def/props.colour`).
        row: String,
    },
    /// A row of the project's sheet (`project/settings.colour_profile`).
    Project {
        /// The row's key.
        row: String,
    },
}

/// A row's value over the section's targets.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RowValue {
    /// Equal on every target.
    One {
        /// The value.
        json: Value,
        /// Its display text.
        text: String,
    },
    /// Different values.
    Varies {
        /// The number of distinct values.
        count: usize,
        /// Up to eight of their texts, in natural order of the text (then its bytes, then the JSON).
        texts: Vec<String>,
    },
    /// Not stored on any target (the schema default applies).
    Absent,
}

/// Where a value comes from (doc 16 §2.2). Each phrase of the chip is a text by key with its arguments, which a window
/// renders in its language and the command line prints in English (architecture §18); none is read back out of a
/// sentence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Provenance {
    /// Stored on the record.
    Authored,
    /// Taken from another record.
    Inherited {
        /// From where.
        from: crate::Text,
    },
    /// Computed.
    Derived {
        /// How.
        via: crate::Text,
    },
    /// A stored override of a derived value.
    Overridden {
        /// What it overrides, and how.
        note: crate::Text,
    },
    /// A frozen value.
    Frozen {
        /// How.
        note: crate::Text,
    },
    /// From a library copy.
    Library {
        /// The copy as the Libraries navigator names it, with its version (`EW-GEN-TRM-1 v1.0`): never an identifier.
        item: crate::Text,
    },
    /// On a generated page.
    Generated {
        /// The generated page's derived title ("Wire List 1"), else its report block's title, else the words for a
        /// block without one; the member keeps its name.
        block: crate::Text,
    },
    /// Different on the targets.
    Varies {
        /// The number of distinct values.
        count: usize,
    },
}

/// The phrases of one chip in one, ` · ` between them ("override (CDP) · no supply found upstream of -F1, …"); `None`
/// for none.
pub(crate) fn via_joined(parts: impl IntoIterator<Item = crate::Text>) -> Option<crate::Text> {
    parts.into_iter().reduce(|a, b| text!("via-joined", a, b))
}

/// What a row offers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum RowAction {
    /// Edit the value.
    Edit,
    /// Clear it (`null`).
    Clear,
    /// Override a derived or inherited value.
    Override,
    /// Remove the override.
    Reset,
    /// Freeze a derived identifier.
    Freeze,
    /// Remove the freeze.
    Unfreeze,
}

impl RowAction {
    /// The word of the transcript and the describe text.
    pub fn word(self) -> &'static str {
        match self {
            RowAction::Edit => "edit",
            RowAction::Clear => "clear",
            RowAction::Override => "override",
            RowAction::Reset => "reset",
            RowAction::Freeze => "freeze",
            RowAction::Unfreeze => "unfreeze",
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Records

/// The kind and JSON of the record `id` of a sheet kind; `None` for a library copy or an unknown ID.
fn lookup(q: &Q, id: Uuid) -> Option<(Kind, Value)> {
    if q.project().id.as_uuid() == id {
        let project = q.project();
        let mut value = serde_json::to_value(&**project).ok()?;
        // The kind is not written while it is the default (a schematic project): its row names it, not a dash.
        if let (Value::Object(members), Ok(kind)) = (&mut value, serde_json::to_value(&project.kind)) {
            members.entry("kind").or_insert(kind);
        }
        return Some((Kind::Project, value));
    }
    if let Some(medium) = q.table::<ew_schema::Medium>().get(Id::from_uuid(id)) {
        let mut value = serde_json::to_value(&**medium).ok()?;
        // As the project's: a pneumatic medium does not write its kind.
        if let (Value::Object(members), Ok(kind)) = (&mut value, serde_json::to_value(&medium.discipline)) {
            members.entry("discipline").or_insert(kind);
        }
        return Some((Kind::Medium, value));
    }
    macro_rules! try_kinds {
        ($($kind:ident => $ty:ty),* $(,)?) => {
            $(if let Some(v) = q
                .table::<$ty>()
                .get(Id::from_uuid(id))
                .and_then(|r| serde_json::to_value(&**r).ok())
            {
                return Some((Kind::$kind, v));
            })*
        };
    }
    try_kinds!(
        PlcConfigProject => PlcConfigProject,
        ImportLineage => ImportLineage,
        StructureNode => StructureNode,
        Section => Section,
        ExternalRef => ExternalRef,
        Page => Page,
        Device => Device,
        Function => Function,
        Representation => Representation,
        Connection => Connection,
        Junction => Junction,
        PageItem => PageItem,
        StructureBox => StructureBox,
        Conductor => Conductor,
        Channel => Channel,
        PotentialDef => PotentialDef,
        Bond => Bond,
        DeviceLink => DeviceLink,
        ReportBlock => ReportBlock,
        Revision => Revision,
        // The layout records' sheets.
        Placement => ew_schema::Placement,
        Carrier => ew_schema::Carrier,
        MountingSurface => ew_schema::MountingSurface,
        Enclosure => ew_schema::Enclosure,
        LayoutSpace => ew_schema::LayoutSpace,
        // A hole by hand and a cable's gland, which Select picks on a surface.
        SurfaceFeature => ew_schema::SurfaceFeature,
        // The bus navigator's nets and the medium table's media: named by their names.
        LogicalNet => ew_schema::LogicalNet,
        PhysicalNet => ew_schema::PhysicalNet,
    );
    None
}

/// The rank of a section kind: device, function, representation, connection, junction, page, then by kind rank.
fn section_rank(kind: Kind) -> (u8, u8) {
    let first = [
        Kind::Device,
        Kind::Function,
        Kind::Representation,
        Kind::Connection,
        Kind::Junction,
        Kind::Page,
    ];
    match first.iter().position(|k| *k == kind) {
        Some(i) => (0, i as u8),
        None => (1, kind.rank().unwrap_or(u8::MAX)),
    }
}

/// The folio label of a drawn page.
pub(crate) fn folio_of(q: &Q, page: Id<Page>) -> Option<String> {
    q.get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.page == PageRef::Drawn(page))
        .map(|e| e.folio.clone())
}

/// A multi-language value as the project's pages print it in its source language `source` ([`ew_derive::text_in`]:
/// the neutral text, else that language, else English, else the first), so that Properties shows a title as the page
/// and its lists show it.
pub(super) fn ml_text(value: &Value, source: Option<&str>) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Object(_) => serde_json::from_value::<ew_mltext::MlText>(value.clone())
            .map(|ml| {
                let lang = source.and_then(|s| s.parse::<ew_mltext::LangTag>().ok());
                ew_derive::text_in(&ml, lang.as_ref()).to_owned()
            })
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// The JSON at a row path (`parts[0].qty`, `[ew.company]`) below `root`.
pub(crate) fn json_at<'v>(root: &'v Value, path: &str) -> Option<&'v Value> {
    let mut cur = root;
    for seg in segments(path) {
        cur = match seg {
            Seg::Member(m) => cur.get(m.as_str())?,
            Seg::Index(i) => cur.get(i)?,
        };
    }
    Some(cur)
}

/// A page item's kind in words (`wire marker`, `free text`) from its stored `kind`: the tag of the object form
/// (`{"wire_marker": {…}}`) or the string form a variant without a body takes (`"underlay"`), as
/// `PageItemKind::name` reads them. `None` for any other form.
fn page_item_kind_words(kind: &Value) -> Option<String> {
    let name = match kind {
        Value::Object(m) if m.len() == 1 => m.keys().next()?.as_str(),
        Value::String(s) => s.as_str(),
        _ => return None,
    };
    Some(name.replace('_', " "))
}

/// The provenance of a device's tag row (doc 16 §6.2): frozen, or derived as a child, a terminal or by a numbering
/// scheme. Shared with `ew query device_tag --explain` ([`Session::tag_provenance`]).
fn tag_provenance(q: &Q, device: Id<Device>, tag: Option<&ew_derive::Tag>) -> Provenance {
    match tag.map(|t| &t.source) {
        Some(TagSource::Frozen) => {
            let hidden = tag.is_some_and(|t| !t.sign_on_pages);
            Provenance::Frozen {
                note: if hidden {
                    text!("via-frozen-sign-hidden")
                } else {
                    text!("via-frozen")
                },
            }
        }
        Some(TagSource::Child) => {
            let parent = q
                .devices()
                .get(device)
                .and_then(|x| x.parent)
                .map(|p| device_tag_text(q, p))
                .unwrap_or_default();
            Provenance::Derived {
                via: text!("via-child-of", parent),
            }
        }
        Some(TagSource::Terminal) => {
            let strip = q
                .devices()
                .get(device)
                .and_then(|x| x.aspects.terminal.as_ref().map(|t| t.strip))
                .map(|s| device_tag_text(q, s))
                .unwrap_or_default();
            Provenance::Derived {
                via: text!("via-terminal-of-strip", strip),
            }
        }
        Some(TagSource::Scheme { key, .. }) => Provenance::Derived {
            via: text!("via-numbering-scheme", scheme_words(q, key)),
        },
        Some(TagSource::EarthConnection) => Provenance::Derived {
            via: text!("via-earth-connection"),
        },
        None => Provenance::Derived {
            via: text!("via-numbering"),
        },
    }
}

/// A numbering scheme by its words: a scheme of the project's own settings by the name a person gave it, in the reader's
/// language (its key where it has none); the profile's by the text of its key, `page-based` the one the program ships.
fn scheme_words(q: &Q, key: &str) -> crate::Text {
    let own = q
        .project()
        .settings
        .extra
        .get("numbering")
        .and_then(|n| n.get("schemes"))
        .and_then(Value::as_array)
        .and_then(|schemes| {
            schemes
                .iter()
                .find(|s| s.get("key").and_then(Value::as_str) == Some(key))
        });
    match own {
        Some(scheme) => scheme
            .get("name")
            .and_then(|n| serde_json::from_value::<ew_mltext::MlText>(n.clone()).ok())
            .filter(|n| !n.is_empty())
            .map_or_else(
                || crate::Text::bare(key),
                |n| crate::Text::bare(crate::TextArg::Ml(n)),
            ),
        None if key == "page-based" => text!("choice-page-based"),
        None => crate::Text::bare(key),
    }
}

/// The property sheet's texts that `ew query` shares: the provenance of a row the query backs and
/// a record's title.
impl Session {
    /// The provenance of `device`'s tag row, as the property sheet shows it.
    pub(crate) fn tag_provenance(q: &Q, device: Id<Device>) -> Provenance {
        tag_provenance(q, device, q.get::<DeviceTag>(device).as_ref().as_ref())
    }

    /// The provenance of a device's main-location row (its folio and cell), as the property sheet shows it.
    pub(crate) fn main_location_provenance() -> Provenance {
        // The main representation's folio and anchor cell.
        Provenance::Derived {
            via: text!("via-main-representation"),
        }
    }

    /// The text of a wire property's source below level 7, as the property sheet's chip shows it.
    pub(crate) fn wire_prop_via(
        q: &Q,
        source: &PropSource,
        potential: &str,
        class: Option<&ew_schema::CircuitClass>,
    ) -> String {
        prop_via(q, source, potential, class).english()
    }

    /// A value of type `ty` as a row of the property grid words it (a record by its title, a length in millimetres).
    pub fn field_value_words(&self, ty: &FieldType, value: &Value) -> String {
        format_with(&SheetCx::new(&self.query(), self), ty, value)
    }

    /// A member value of a re-import's conflict row in words: as the property grid shows the
    /// member `path` of a `kind` record (a link by its record's title, a quantity with its unit), `-` for an absent
    /// value, a record ID by the record's title, and any other member the grid does not list by
    /// [`ew_commands::commands::member_text`].
    pub fn member_words(&self, kind: &str, path: &str, value: Option<&Value>) -> String {
        let Some(value) = value.filter(|v| !v.is_null()) else {
            return "-".to_owned();
        };
        let q = self.query();
        let ty = field_catalogue(kind).and_then(|c| spec_of(&c, path).map(|s| s.ty.clone()));
        if let Some(ty) = ty {
            return self.field_value_words(&ty, value);
        }
        value
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .and_then(|id| Session::record_words(&q, id))
            .unwrap_or_else(|| ew_commands::commands::member_text(Some(value)))
    }

    /// A short title of the record `id`, as the property sheet's header names it: a device's tag, a page's folio and
    /// title, a node's path, a wire's number, a name.
    pub(crate) fn record_words(q: &Q, id: Uuid) -> Option<String> {
        let source = q.project().languages.as_ref().map(|l| l.source.to_string());
        record_title(q, id, source.as_deref())
    }

    /// The device's tag as displayed on its main page, else its short tag (the sheet's tag text).
    pub(crate) fn displayed_tag_text(q: &Q, device: Id<Device>) -> String {
        device_tag_text(q, device)
    }
}

/// The device's tag as displayed on its main page, else its short tag; a device without a tag (an earth connection)
/// by [`untagged_name`].
pub(crate) fn device_tag_text(q: &Q, device: Id<Device>) -> String {
    let main_page = (*q.get::<MainRep>(device)).and_then(|r| q.reps().get(r).map(|rep| rep.page));
    let tag = match main_page {
        Some(page) => q.get::<DisplayedTag>((device, page)).as_ref().clone(),
        None => short_tag(q, device),
    };
    if tag.is_empty() {
        return untagged_name(q, device);
    }
    tag
}

/// The name of a device that has no tag (an earth connection, doc 03 §8.2): the designation of its first pin (`PE`).
pub(crate) fn untagged_name(q: &Q, device: Id<Device>) -> String {
    q.idx()
        .functions_of_device(device)
        .find_map(|f| {
            q.get::<ew_derive::FunctionCps>(f)
                .first()
                .map(|c| c.designation.clone())
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------------------------
// The sheet

/// A resolved selected record.
struct Picked {
    kind: Kind,
    /// The sections it reaches: kind → records.
    reach: BTreeMap<Kind, BTreeSet<Uuid>>,
    /// The report block of a generated page.
    generated: Option<String>,
    /// A generated page's heading, its folio and derived title (P-1).
    page_title: Option<String>,
}

/// For devices that all have the terminal aspect, the rows "Printed label" (the `function_text` row
/// under its own key, its route unchanged, in its place: one field is one row) and "Group" (the label of the strip
/// group covering each terminal, edited through `Session::strip_edit`), inserted after the Designation row of the
/// Terminal section.
fn terminal_rows(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid], built: &mut Vec<Built>) {
    let terminals: Vec<(Id<Device>, u32)> = targets
        .iter()
        .filter_map(|t| {
            let a = q.devices().get(Id::from_uuid(*t))?.aspects.terminal.as_ref()?;
            Some((a.strip, a.seq))
        })
        .collect();
    if terminals.is_empty() || terminals.len() != targets.len() {
        return;
    }
    if !built.iter().any(|b| b.row.key == "device/terminal.designation") {
        return;
    }
    let text = (built.iter().position(|b| b.row.key == "device/function_text")).map(|i| built.remove(i));
    let Some(at) = built
        .iter()
        .position(|b| b.row.key == "device/terminal.designation")
    else {
        return;
    };
    let depth = built[at].row.depth;
    let mut rows = Vec::new();
    if let Some(text) = text {
        let mut row = text.row;
        row.key = "device/derived.printed_label".to_owned();
        row.label = text!("field-device-derived-printed-label").into();
        row.category = Category::Terminal;
        row.depth = depth;
        rows.push(Built { row, derived: true });
    }
    let per: Vec<(Option<Value>, Provenance)> = terminals
        .iter()
        .map(|(strip, seq)| {
            let label = q
                .devices()
                .get(*strip)
                .and_then(|d| d.aspects.strip.as_ref())
                .and_then(|a| a.groups.iter().find(|g| g.from_seq <= *seq && *seq <= g.to_seq))
                .map(|g| ew_derive::printed_text(q, &g.label).to_owned())
                .filter(|l| !l.is_empty());
            (
                label.map(Value::String),
                Provenance::Derived {
                    via: text!("via-strip-groups"),
                },
            )
        })
        .collect();
    let (value, provenance) = merge(cx, &FieldType::Text, per);
    let mut group = derived(DerivedRow {
        kind: "device",
        name: "group",
        label: text!("field-word-group").into(),
        partner: Some((
            "derived.group",
            EditRoute::FieldsSet {
                kind: "device".to_owned(),
                path: "strip.groups".to_owned(),
            },
            false,
        )),
        category: Category::Terminal,
        ty: FieldType::Text,
        value,
        provenance,
        actions: vec![RowAction::Edit],
    });
    group.row.depth = depth;
    rows.push(group);
    rows.push(bridge_row(q, cx, targets, depth));
    let at = at + 1;
    built.splice(at..at, rows);
}

/// The Bridge row of terminals (doc 08 §6.5): the label of the bridge each is joined by (`BR3`; of a block its selected
/// symbol's level, of a block taken whole every level's, `BR1, BR2`), and under it, where they share one, what it joins and passes ("Joins 1 and 3, passes 2"), or that none is bridged. Bridge terminals and
/// Take out of the bridge are the row's menu (the window's).
fn bridge_row(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid], depth: u8) -> Built {
    let groups = ew_derive::bridge_groups(q);
    let of = |t: &Uuid| -> Vec<&String> {
        let id: Id<Device> = Id::from_uuid(*t);
        let whole = BTreeSet::new();
        let decks = cx.decks.get(&id).unwrap_or(&whole);
        (groups.iter().filter(|(_, _, g)| g.joins_any(id, decks)))
            .map(|(label, _, _)| label)
            .collect()
    };
    let named = |labels: Vec<&String>| {
        let labels: Vec<&str> = labels.into_iter().map(String::as_str).collect();
        (!labels.is_empty()).then(|| Value::String(labels.join(", ")))
    };
    let per: Vec<(Option<Value>, Provenance)> = targets
        .iter()
        .map(|t| {
            (
                named(of(t)),
                Provenance::Derived {
                    via: text!("via-strip-bridges"),
                },
            )
        })
        .collect();
    let (value, provenance) = merge(cx, &FieldType::Text, per);
    let mut row = derived(DerivedRow {
        kind: "device",
        name: "bridge",
        label: text!("field-device-derived-bridge").into(),
        partner: None,
        category: Category::Terminal,
        ty: FieldType::Text,
        value,
        provenance,
        actions: Vec::new(),
    });
    row.row.depth = depth;
    let found: BTreeSet<Vec<&String>> = targets.iter().map(of).collect();
    let found: Vec<Vec<&String>> = found.into_iter().collect();
    row.row.note = match found.iter().map(Vec::as_slice).collect::<Vec<_>>().as_slice() {
        [[]] => Some(text!("props-bridge-none")),
        [[label]] => groups.iter().find(|(l, _, _)| l == *label).map(|(_, _, g)| {
            let (head, last, passed) = g.designations(q);
            if passed.is_empty() {
                text!("props-bridge-joins", head, last)
            } else {
                text!("props-bridge-joins-passes", head, last, passed)
            }
        }),
        _ => None,
    };
    row
}

/// The `template_entry` row of a function section: read-only, labelled "Part function", its value the
/// template entry's function and designations as the part names them (`NO contact 13-14`), never the bare index;
/// removed when no target records the member or its entry does not resolve.
fn part_function_row(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid], built: &mut Vec<Built>) {
    let Some(at) = built.iter().position(|b| b.row.path == "template_entry") else {
        return;
    };
    let functions = q.functions();
    let texts: Vec<Option<Value>> = targets
        .iter()
        .map(|id| {
            functions
                .get(Id::from_uuid(*id))
                .and_then(|f| super::navigators::part_function_text(q, f))
                .map(|t| Value::String(t.english()))
        })
        .collect();
    if texts.iter().all(Option::is_none) {
        built.remove(at);
        return;
    }
    let values: Vec<Option<&Value>> = texts.iter().map(Option::as_ref).collect();
    let row = &mut built[at].row;
    row.ty = FieldType::Text;
    row.value = row_value(cx, &FieldType::Text, &values);
    row.route = EditRoute::ReadOnly(FieldReadOnly::NoCommand);
    row.actions = Vec::new();
}

/// The added-part number of a part use (`parts[i].added`) and of a function (`added`): shown, never typed. Add part…
/// and the join give it, Remove part takes it off; a number typed by hand could give two part uses one number, which
/// would make two blocks one.
fn added_numbers_read_only(built: &mut [Built]) {
    let added = |path: &str| {
        path == "added"
            || path
                .strip_prefix("parts[")
                .and_then(|r| r.strip_suffix("].added"))
                .is_some_and(|i| i.parse::<usize>().is_ok())
    };
    for b in built.iter_mut().filter(|b| added(&b.row.path)) {
        b.row.route = EditRoute::ReadOnly(FieldReadOnly::NoCommand);
        b.row.actions = Vec::new();
    }
}

/// The Parts row of a device names each part use as every text names it to a person (`ew_derive::layout::use_name`,
/// as the Unplaced devices rows do), so that two uses of one part read apart ("A9F78116 (added part 1) × 1"), in the
/// window's language: a phrase a use, which a window keeps whole; its text is their English. A selection whose
/// devices hold the same uses reads as one of them does. A selection whose devices hold different uses names each
/// device's uses so too: a phrase a text of [`RowValue::Varies`], whose English is that text.
fn part_uses_in_words(q: &Q, targets: &[Uuid], built: &mut [Built]) {
    let Some(b) = built.iter_mut().find(|b| b.row.path == "parts") else {
        return;
    };
    let plain = |s: &str| crate::Text::bare(crate::TextArg::Plain(s.to_owned()));
    let uses_of = |id: &Uuid| -> Option<Vec<crate::Text>> {
        let device = q.devices().get(Id::from_uuid(*id))?;
        let uses = (device.parts.iter()).map(|u| {
            let name = ew_derive::layout::use_name(q, device, &u.part, u.added);
            let qty = crate::TextArg::Plain(u.qty.to_string());
            crate::Text::bare(ew_l10n::List::new(
                vec![crate::TextArg::Text(name), qty],
                plain(" × "),
                plain(" × "),
            ))
        });
        Some(uses.collect())
    };
    match &mut b.row.value {
        RowValue::One { text, .. } => {
            let Some(uses) = targets.first().and_then(uses_of).filter(|u| !u.is_empty()) else {
                return;
            };
            *text = (uses.iter().map(crate::Text::english))
                .collect::<Vec<_>>()
                .join(PropRow::BETWEEN_WORDS);
            b.row.words = uses;
        }
        RowValue::Varies { texts, .. } => {
            let mut words: Vec<(String, crate::Text)> = (targets.iter().filter_map(uses_of))
                .map(|uses| {
                    let between = || plain(PropRow::BETWEEN_WORDS);
                    let items = uses.into_iter().map(crate::TextArg::Text).collect();
                    let words = crate::Text::bare(ew_l10n::List::new(items, between(), between()));
                    (words.english(), words)
                })
                .collect();
            words.sort_by(|(a, _), (b, _)| ew_mltext::natural_cmp(a, b).then_with(|| a.cmp(b)));
            words.dedup_by(|(a, _), (b, _)| a == b);
            words.truncate(texts.len());
            *texts = words.iter().map(|(english, _)| english.clone()).collect();
            b.row.words = words.into_iter().map(|(_, w)| w).collect();
        }
        RowValue::Absent => {}
    }
}

/// The Levels row of one terminal of several levels reads its levels by the numbers the strip gives them ("4 · 9 · 10",
/// doc 08 §6.3), the first level's the terminal's own; a terminal of one level keeps its row as it is.
fn terminal_levels_in_words(q: &Q, targets: &[Uuid], built: &mut [Built]) {
    let [terminal] = targets else {
        return;
    };
    let Some(b) = built.iter_mut().find(|b| b.row.path == "terminal.levels") else {
        return;
    };
    let id = Id::from_uuid(*terminal);
    let Some(t) = q.devices().get(id).and_then(|d| d.aspects.terminal.as_ref()) else {
        return;
    };
    let levels = ew_derive::terminal_levels(q, id);
    if levels.iter().flatten().count() < 2 {
        return;
    }
    if let RowValue::One { text, .. } = &mut b.row.value {
        *text = (levels.iter().flatten())
            .map(|l| t.level_designation(Some(*l)).as_str())
            .collect::<Vec<_>>()
            .join(PropRow::BETWEEN_WORDS);
    }
}

/// The Accessories row of one strip reads what the strip carries, by kind ("2 end brackets · 1 end plate · 1 cover"),
/// as a link to the Terminal strips table filtered to the strip, its cursor on the strip's first accessory row (doc 16
/// §5.2): the end brackets its rails give it, what its terminals' parts bring and what was added at a place of its own.
/// The list's items have no rows: they are the table's.
fn strip_accessories_in_words(q: &Q, targets: &[Uuid], built: &mut Vec<Built>) {
    const LIST: &str = "strip.accessories";
    built.retain(|b| !b.row.path.strip_prefix(LIST).is_some_and(|t| t.starts_with('[')));
    let [strip] = targets else {
        return;
    };
    let id: Id<ew_schema::Device> = Id::from_uuid(*strip);
    let Some(device) = q.devices().get(id) else {
        return;
    };
    let Some(b) = built.iter_mut().find(|b| b.row.path == LIST) else {
        return;
    };
    // Kinds in the order Add accessory offers them, end brackets first.
    use ew_schema::AccessoryKind as K;
    let mut counts: Vec<(K, usize)> = [K::EndClamp, K::EndPlate, K::Partition, K::Cover, K::Marker]
        .into_iter()
        .map(|k| (k, 0))
        .collect();
    let mut add = |kind: &K, n: usize| match counts.iter_mut().find(|(k, _)| k == kind) {
        Some((_, c)) => *c += n,
        None => counts.push((K::Unknown(Value::Null), n)),
    };
    if ew_derive::strip_bracket(q, device).is_some() {
        add(&K::EndClamp, ew_derive::bracket_count(q, id));
    }
    for a in ew_derive::strip_accessories(q, device) {
        add(a.kind.as_ref().unwrap_or(&K::Unknown(Value::Null)), 1);
    }
    for a in device.aspects.strip.iter().flat_map(|s| s.accessories.iter()) {
        if !ew_derive::is_strip_end_bracket_accessory(q, a) {
            add(&a.kind, 1);
        }
    }
    let key = |k: &K| match k {
        K::EndClamp => key!("props-strip-end-brackets"),
        K::EndPlate => key!("props-strip-end-plates"),
        K::Partition => key!("props-strip-partitions"),
        K::Cover => key!("props-strip-covers"),
        K::Marker => key!("props-strip-markers"),
        K::Unknown(_) => key!("props-strip-others"),
    };
    let phrases: Vec<crate::TextArg> = (counts.iter())
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| crate::TextArg::Text(crate::package::counted(key(k), *n)))
        .collect();
    let between = || crate::Text::bare(crate::TextArg::Plain(PropRow::BETWEEN_WORDS.to_owned()));
    let label = if phrases.is_empty() {
        text!("props-strip-no-accessories")
    } else {
        crate::Text::bare(ew_l10n::List::new(phrases, between(), between()))
    };
    if let RowValue::One { text, .. } = &mut b.row.value {
        text.clear();
    } else {
        b.row.value = RowValue::One {
            json: Value::Null,
            text: String::new(),
        };
    }
    b.row.words = Vec::new();
    b.row.link = Some(RowLink {
        label,
        actions: vec![(
            "strip.edit",
            serde_json::json!({ "strip": strip.to_string(), "accessories": true }),
        )],
    });
}

/// A PLC module's Part use names the use it reads as every text names a use (`ew_derive::layout::use_name`: "EW-GEN-DI-1
/// · added part 1"), not the number of its place in the Parts row, in the window's language: a phrase, and its text
/// the English. Its number is still what the row stores and what is typed.
fn module_use_in_words(q: &Q, targets: &[Uuid], built: &mut [Built]) {
    let [device] = targets else {
        return;
    };
    let Some(device) = q.devices().get(Id::from_uuid(*device)) else {
        return;
    };
    let Some(b) = built.iter_mut().find(|b| b.row.path == "plc_module.part_use") else {
        return;
    };
    let RowValue::One { json, text } = &mut b.row.value else {
        return;
    };
    let Some(used) = json
        .as_u64()
        .and_then(|i| usize::try_from(i).ok())
        .and_then(|i| device.parts.get(i))
    else {
        return;
    };
    let name = ew_derive::layout::use_name(q, device, &used.part, used.added);
    *text = name.english();
    b.row.words = vec![name];
}

/// A configuration project's address profile is a choice of the profiles at hand (the built-ins and
/// the project's copies) by their references, which `plc.set_profile` pins through
/// [`Session::layout_edit`].
/// The row's text is the chosen profile's name, its value the reference.
fn profile_chooser(q: &Q, built: &mut [Built]) {
    let copies = q.plc_profiles();
    let at_hand = ew_derive::profiles_at_hand(copies.iter().map(|(_, c)| &**c));
    let options: Vec<String> = at_hand.iter().map(|p| p.reference()).collect();
    for b in built.iter_mut().filter(|b| b.row.path == "profile") {
        if let RowValue::One { json, text } = &mut b.row.value
            && let Some(p) = at_hand
                .iter()
                .find(|p| json.as_str() == Some(p.reference().as_str()))
        {
            text.clone_from(&p.label);
        }
        b.row.route = EditRoute::Command {
            command: SetProfile::NAME.to_owned(),
        };
        b.row.ty = FieldType::Enum {
            options: options.clone(),
        };
        b.row.actions = vec![RowAction::Edit];
        b.row.named_reference = true;
    }
}

impl Session {
    /// The stored value at `path` of the record `id`, when it is a record of kind `kind` (the catalogue's name of
    /// the kind): the JSON its property row holds, read from the record alone. `None` where the record is of another
    /// kind or the value is absent or `null`. A caller that needs one stored value of each of many records asks
    /// this, not a property sheet per record. The value is a record's free JSON by design (its kind and its path name
    /// any member of any record), hence the name: no one type holds it.
    pub fn stored_field_json(&self, kind: &str, id: Uuid, path: &str) -> Option<Value> {
        let (found, json) = lookup(&self.query(), id)?;
        if found.name() != kind {
            return None;
        }
        json_at(&json, path).filter(|v| !v.is_null()).cloned()
    }

    /// The project's source language, when it names its languages.
    pub fn source_language(&self) -> Option<String> {
        self.query()
            .project()
            .languages
            .as_ref()
            .map(|l| l.source.to_string())
    }

    /// The property sheet of the records `ids` in the current snapshot. Deterministic; reads
    /// memoised queries only and adds no memoised family.
    pub fn property_sheet(&self, ids: &[Uuid]) -> PropertySheet {
        self.property_sheet_decks(ids, &BTreeMap::new())
    }

    /// [`Self::property_sheet`] with explicit terminal levels `decks` from rows of the Terminal strips table (doc 08
    /// §6.3, [`ew_derive::selected_decks`]).
    pub fn property_sheet_decks(&self, ids: &[Uuid], decks: &BTreeMap<Uuid, BTreeSet<u8>>) -> PropertySheet {
        let q = self.query();
        // A library item a navigator row selected (a macro, a copy) is no record of a sheet kind: its own sheet, never
        // "no longer exists"; with others, the rows they share and the count, as records picked together.
        let mut seen = BTreeSet::new();
        let (mut library, mut records) = (Vec::new(), Vec::new());
        for id in ids.iter().filter(|id| seen.insert(**id)) {
            match lookup(&q, *id)
                .is_none()
                .then(|| self.library_sheet(*id))
                .flatten()
            {
                Some(sheet) => library.push(sheet),
                None => records.push(*id),
            }
        }
        if !library.is_empty() {
            let base = (!records.is_empty()).then(|| self.property_sheet_decks(&records, decks));
            let mut sheets = base.into_iter().chain(library);
            if let Some(first) = sheets.next() {
                return picked_together(first, sheets.collect());
            }
        }
        let mut cx = SheetCx::new(&q, self);
        cx.decks = ew_derive::selected_decks(&q, ids.iter().copied(), decks);
        let source = cx.source.clone();
        let rev = self.world().rev.0;
        let languages = q
            .project()
            .languages
            .as_ref()
            .map(|l| {
                std::iter::once(l.source.to_string())
                    .chain(l.translations.iter().map(ToString::to_string))
                    .collect()
            })
            .unwrap_or_default();
        // The generated pages: v5 page ID → (block, block title, the page's own heading).
        // The heading is the page's folio and derived title ("901 Parts Summary 1"), not the block's title format.
        let order = q.get::<PageOrder>(());
        let generated: BTreeMap<Uuid, (Uuid, String, String)> = order
            .shown_entries()
            .into_iter()
            .filter_map(|(e, _)| match e.page {
                PageRef::Generated { block, .. } => {
                    let b = q.report_blocks().get(block)?;
                    let page_title = order
                        .generated(e.page)
                        .and_then(|g| serde_json::to_value(&g.title).ok())
                        .map(|t| ml_text(&t, source.as_deref()))
                        .unwrap_or_default();
                    // A generated row's provenance names the page's derived title ("Wire List 1"), not the
                    // block's title format ("Wire List {n}").
                    let title = if page_title.is_empty() {
                        ml_text(&serde_json::to_value(&b.title).ok()?, source.as_deref())
                    } else {
                        page_title.clone()
                    };
                    Some((
                        super::page_uuid(e.page),
                        (
                            block.as_uuid(),
                            title,
                            format!("{} {page_title}", e.folio).trim().to_owned(),
                        ),
                    ))
                }
                _ => None,
            })
            .collect();
        let mut missing = 0;
        let mut picked: Vec<Picked> = Vec::new();
        let mut seen = BTreeSet::new();
        for id in ids {
            if !seen.insert(*id) {
                continue;
            }
            let (id, gen_block, page_title) = match generated.get(id) {
                Some((block, title, heading)) => (*block, Some(title.clone()), Some(heading.clone())),
                None => (*id, None, None),
            };
            // A potential no definition names is picked by a connection point of it.
            let kind = match lookup(&q, id) {
                Some((kind, _)) => kind,
                None if self.is_potential(id) => Kind::PotentialDef,
                None => {
                    missing += 1;
                    continue;
                }
            };
            let mut reach: BTreeMap<Kind, BTreeSet<Uuid>> = BTreeMap::new();
            // A cable's mark stands for its cable: the cable's rows, not the marker's.
            match (kind == Kind::PageItem)
                .then(|| marked_cable(&q, Id::from_uuid(id)))
                .flatten()
            {
                Some(cable) => {
                    reach.entry(Kind::Device).or_default().insert(cable.as_uuid());
                }
                // A definition stands for its potential: what is typed changes every definition the potential has.
                None if kind == Kind::PotentialDef => {
                    reach
                        .entry(kind)
                        .or_default()
                        .extend(self.potential_definitions(id));
                }
                None => {
                    reach.entry(kind).or_default().insert(id);
                }
            };
            let functions: Vec<Id<Function>> = match kind {
                Kind::Representation => q
                    .reps()
                    .get(Id::from_uuid(id))
                    .map(|r| r.functions.clone())
                    .unwrap_or_default(),
                Kind::Function => vec![Id::from_uuid(id)],
                _ => Vec::new(),
            };
            for f in &functions {
                reach.entry(Kind::Function).or_default().insert(f.as_uuid());
                if let Some(d) = q.functions().get(*f).and_then(|f| f.device) {
                    reach.entry(Kind::Device).or_default().insert(d.as_uuid());
                }
            }
            // A wire and an interruption point reach their potential, defined or not: its name, type and voltage are
            // typed there too. A bus line and a tube carry none.
            let ends: Vec<EndpointKey> = match kind {
                Kind::Connection => q
                    .connections()
                    .get(Id::from_uuid(id))
                    .filter(|c| {
                        !matches!(
                            c.kind,
                            ew_schema::ConnectionKind::Bus(_) | ew_schema::ConnectionKind::Fluid(_)
                        )
                    })
                    .map(|c| [&c.a, &c.b].into_iter().filter_map(EndpointKey::of).collect())
                    .unwrap_or_default(),
                _ => functions.iter().flat_map(|f| ip_ends(&q, *f)).collect(),
            };
            let potential = potential_records(&q, &ends);
            if !potential.is_empty() {
                reach.entry(Kind::PotentialDef).or_default().extend(potential);
            }
            // A fluid line and an air supply reach the medium they carry: its pressure is typed there (doc 11 §7).
            let devices = reach.get(&Kind::Device).into_iter().flatten();
            let carried = fluid_rows::media_of(&q, (kind == Kind::Connection).then_some(id), devices);
            if !carried.is_empty() {
                reach.entry(Kind::Medium).or_default().extend(carried);
            }
            picked.push(Picked {
                kind,
                reach,
                generated: gen_block,
                page_title,
            });
        }
        // The sections every record reaches.
        let mut common: Option<BTreeSet<Kind>> = None;
        for p in &picked {
            let kinds: BTreeSet<Kind> = p.reach.keys().copied().collect();
            common = Some(match common {
                None => kinds,
                Some(c) => c.intersection(&kinds).copied().collect(),
            });
        }
        let mut section_kinds: Vec<Kind> = common.unwrap_or_default().into_iter().collect();
        section_kinds.sort_by_key(|k| section_rank(*k));
        // A port's symbol or box: its function's
        // section, with the port's address, comes first.
        let ports_only = !picked.is_empty()
            && picked.iter().all(|p| {
                p.kind == Kind::Representation
                    && p.reach.get(&Kind::Function).is_some_and(|fs| {
                        !fs.is_empty()
                            && fs.iter().all(|f| {
                                q.functions()
                                    .get(Id::from_uuid(*f))
                                    .is_some_and(|f| f.bus_port.is_some())
                            })
                    })
            });
        if ports_only && let Some(i) = section_kinds.iter().position(|k| *k == Kind::Function) {
            let f = section_kinds.remove(i);
            section_kinds.insert(0, f);
        }
        let generated_block = picked.iter().find_map(|p| p.generated.clone());
        let mut sections = Vec::new();
        // Things of one face: two or more show their place alone (doc 12-3d §12.6).
        let things = crate::output::layout_edit::face_selection(&q, ids).filter(|_| missing == 0);
        if let Some((surface, records)) = things.as_ref().filter(|(_, r)| r.len() > 1) {
            section_kinds.clear();
            sections.extend(crate::output::layout_edit::things_section(&q, *surface, records));
        }
        for kind in section_kinds {
            let targets: BTreeSet<Uuid> = picked
                .iter()
                .flat_map(|p| p.reach.get(&kind).into_iter().flatten().copied())
                .collect();
            let mut targets: Vec<Uuid> = targets.into_iter().collect();
            order_records(&q, kind, &mut targets, source.as_deref());
            // One bus symbol drawing two or more port functions: a section per function, in the symbol's order, named by
            // its interface (doc 10 §2.7).
            if kind == Kind::Function && ports_only && picked.len() == 1 && targets.len() > 1 {
                let drawn: Vec<Uuid> = picked[0]
                    .reach
                    .get(&Kind::Representation)
                    .and_then(|r| r.first())
                    .and_then(|r| q.reps().get(Id::from_uuid(*r)))
                    .map(|r| r.functions.iter().map(|f| f.as_uuid()).collect())
                    .unwrap_or_default();
                targets.sort_by_key(|t| drawn.iter().position(|d| d == t));
                for f in targets {
                    let mut section = self.section(&q, &cx, kind, vec![f], generated_block.as_deref());
                    section.port = q
                        .functions()
                        .get(Id::from_uuid(f))
                        .and_then(|x| x.bus_port.clone())
                        .map(|p| ew_derive::interface_words(&p.interface, p.port_label.as_ref()));
                    let key = section.key();
                    for row in &mut section.rows {
                        if let Some(rest) = row.key.strip_prefix(&format!("{}/", section.kind)) {
                            row.key = format!("{key}/{rest}");
                        }
                        // A port's connection points read by their field, "Connection point 1" by the index, where a
                        // function of one symbol reads its pins.
                        if let Some(n) = row
                            .path
                            .strip_prefix("derived.cp[")
                            .and_then(|r| r.strip_suffix(']'))
                            .and_then(|n| n.parse::<usize>().ok())
                        {
                            row.label = RowLabel::numbered(text!("field-word-cp-item"), n + 1);
                        }
                    }
                    sections.push(section);
                }
                continue;
            }
            sections.push(self.section(&q, &cx, kind, targets, generated_block.as_deref()));
        }
        // A symbol's points are its function's: the device's, which list every function's, are not repeated beside them.
        if sections.iter().any(|s| s.kind == "function") {
            for s in sections.iter_mut().filter(|s| s.kind == "device") {
                s.rows
                    .retain(|r| r.path != "derived.cp" && !r.path.starts_with("derived.cp["));
            }
        }
        // One generated page's Title row is the title it prints ("Legend of layout 920"), not its block's format with
        // the placeholders; pages picked together, each printing its own, show the format they share.
        if let [
            Picked {
                generated: Some(title),
                ..
            },
        ] = picked.as_slice()
        {
            for row in sections
                .iter_mut()
                .flat_map(|s| &mut s.rows)
                .filter(|r| r.key == "report_block/title")
            {
                if let RowValue::One { text, .. } = &mut row.value {
                    title.clone_into(text);
                }
            }
        }
        // A medium several supplies give: its Pressure row says where else it changes (doc 11 §7).
        if let Some(section) = sections.iter_mut().find(|s| s.kind == "medium")
            && let [medium] = section.targets[..]
            && let Some(row) = section.rows.iter_mut().find(|r| r.key == "medium/p_nom")
        {
            let devices = match picked.as_slice() {
                [p] => p.reach.get(&Kind::Device),
                _ => None,
            };
            let device = devices.filter(|d| d.len() == 1).and_then(|d| d.first().copied());
            fluid_rows::say_shared_medium(&q, row, medium, device);
            // A default tube given by its sizes and no part, by a command, reads as those sizes.
            let sizes = q.table::<ew_schema::Medium>().get(Id::from_uuid(medium));
            let sizes = sizes.map_or_else(String::new, |m| ew_derive::tube_spec_text(&q, &m.default_tube));
            let mut rows = section.rows.iter_mut();
            if let Some(tube) = rows.find(|r| r.key == "medium/tube_part" && r.value == RowValue::Absent)
                && !sizes.is_empty()
            {
                tube.value = RowValue::One {
                    json: Value::Null,
                    text: sizes,
                };
            }
        }
        // A cable's mark picked alone says where it stands, as a symbol does: its folio and cell, in the On page topic
        // and the fact line, in place of its cable's main location (a cable has no symbol).
        let mark_at = match (picked.as_slice(), ids.first()) {
            ([p], Some(id)) if p.kind == Kind::PageItem && p.reach.contains_key(&Kind::Device) => {
                mark_location(&q, Id::from_uuid(*id))
            }
            _ => None,
        };
        if let Some(at) = &mark_at {
            for row in sections
                .iter_mut()
                .filter(|s| s.kind == "device")
                .flat_map(|s| &mut s.rows)
                .filter(|r| r.path == "derived.main_location")
            {
                row.value = RowValue::One {
                    json: Value::String(at.clone()),
                    text: at.clone(),
                };
            }
        }
        let mut header = self.header(&q, &cx, &picked, &sections);
        if mark_at.is_some() {
            header.location = mark_at;
        }
        if let Some((surface, records)) = things {
            header.thing = crate::output::layout_edit::things_header(&q, surface, &records);
        }
        PropertySheet {
            rev,
            header,
            sections,
            missing,
            read_only: None,
            languages,
        }
    }
}

/// The sheet of sheets picked together (a selection of library items, alone or with records, each sheet built on its
/// own): one sheet alone as it is; several as records picked together read, the sections of a kind every sheet has with
/// the rows they all have (a value they share, else how many it varies over) and a header of the count.
fn picked_together(first: PropertySheet, others: Vec<PropertySheet>) -> PropertySheet {
    if others.is_empty() {
        return first;
    }
    let sheets: Vec<PropertySheet> = std::iter::once(first.clone()).chain(others).collect();
    let mut sections = Vec::new();
    for section in &first.sections {
        let same: Vec<&SheetSection> = sheets
            .iter()
            .filter_map(|s| s.sections.iter().find(|x| x.kind == section.kind))
            .collect();
        if same.len() != sheets.len() {
            continue;
        }
        let rows: Vec<PropRow> = section
            .rows
            .iter()
            .filter_map(|row| {
                let values: Vec<&RowValue> = same
                    .iter()
                    .map(|s| s.rows.iter().find(|r| r.key == row.key).map(|r| &r.value))
                    .collect::<Option<_>>()?;
                let mut row = row.clone();
                row.value = shared_value(&values);
                Some(row)
            })
            .collect();
        sections.push(SheetSection {
            kind: section.kind.clone(),
            targets: same.iter().flat_map(|s| s.targets.iter().copied()).collect(),
            rows,
            port: None,
        });
    }
    let items = sheets.iter().map(|s| s.header.items).sum();
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for (kind, n) in sheets.iter().flat_map(|s| &s.header.kinds) {
        match kinds.iter_mut().find(|(k, _)| k == kind) {
            Some((_, m)) => *m += n,
            None => kinds.push((kind.clone(), *n)),
        }
    }
    let title = match sections.first() {
        Some(s) if kinds.len() == 1 => format!("{} {}", s.targets.len(), kind_plural(&s.kind)),
        _ => format!("{items} items"),
    };
    PropertySheet {
        rev: first.rev,
        header: SheetHeader {
            title,
            items,
            kinds,
            ..SheetHeader::default()
        },
        sections,
        missing: sheets.iter().map(|s| s.missing).sum(),
        read_only: None,
        languages: first.languages,
    }
}

/// The value of a row over sheets picked together: the one they share, else how many it varies over and their texts
/// (up to eight, in their natural order), as [`RowValue::Varies`] reads.
fn shared_value(values: &[&RowValue]) -> RowValue {
    let texts = |v: &RowValue| -> Vec<(String, String)> {
        match v {
            RowValue::One { json, text } => vec![(text.clone(), json.to_string())],
            RowValue::Varies { texts, .. } => texts.iter().map(|t| (t.clone(), t.clone())).collect(),
            RowValue::Absent => vec![(String::new(), "null".to_owned())],
        }
    };
    let mut all: Vec<(String, String)> = values.iter().flat_map(|v| texts(v)).collect();
    all.sort_by(|a, b| ew_mltext::natural_cmp(&a.0, &b.0).then_with(|| a.cmp(b)));
    all.dedup();
    match (values.first(), all.len()) {
        (Some(v), 1) => (*v).clone(),
        _ => RowValue::Varies {
            count: all.len(),
            texts: all.into_iter().take(8).map(|(t, _)| t).collect(),
        },
    }
}

/// `<folio>-<cell>` of a device's main representation.
pub(crate) fn main_location(q: &Q, device: Id<Device>) -> Option<String> {
    rep_location(q, (*q.get::<MainRep>(device).as_ref())?)
}

/// Where a representation stands: its page's folio and its anchor cell (`102-B6`), the folio alone without a cell.
pub(crate) fn rep_location(q: &Q, rep: Id<Representation>) -> Option<String> {
    let page = q.reps().get(rep)?.page;
    let folio = folio_of(q, page)?;
    let cell = q.get::<RepAnchorCell>(rep);
    Some(match cell.as_ref() {
        Some(c) => format!("{folio}-{c}"),
        None => folio,
    })
}

impl Session {
    /// Where the symbol `rep` stands, as a cross-reference to it prints: its page's folio and its anchor's cell.
    pub fn symbol_place(&self, rep: Uuid) -> Option<String> {
        rep_location(&self.query(), Id::from_uuid(rep))
    }
}

/// Where a cable's mark stands: its page's folio and the cell of its anchor (`101-E8`), the folio alone without a cell.
fn mark_location(q: &Q, item: Id<ew_schema::PageItem>) -> Option<String> {
    let item = q.page_items().get(item)?;
    let at = item.kind.wire_marker()?.at;
    let folio = folio_of(q, item.page)?;
    Some(match q.get::<ew_derive::CellOf>((item.page, at)).as_ref() {
        Some(c) => format!("{folio}-{c}"),
        None => folio,
    })
}

/// The plural of a kind's name for a header (`12 devices`, `2 potential definitions`): the derivation's table of the
/// record kinds' words (`ew_derive::text::record_words_named`).
pub(crate) fn kind_plural(kind: &str) -> String {
    let [_, _, names] = ew_derive::text::record_words_named(kind);
    names.english()
}

#[cfg(test)]
mod tests {
    use ew_derive::WireNumbers;

    use super::order::function_label;
    use super::selection::{number_order, wire_number_text, wires_of};
    use super::*;

    #[test]
    fn row_paths_split_into_members_and_indices() {
        assert_eq!(
            segments("parts[0].qty"),
            [
                Seg::Member("parts".into()),
                Seg::Index(0),
                Seg::Member("qty".into())
            ]
        );
        assert_eq!(segments("[ew.company]"), [Seg::Member("ew.company".into())]);
        let v = serde_json::json!({"parts": [{"qty": "1"}], "ew.company": {"a": 1}});
        assert_eq!(json_at(&v, "parts[0].qty"), Some(&Value::from("1")));
        assert_eq!(json_at(&v, "[ew.company].a"), Some(&Value::from(1)));
        assert_eq!(json_at(&v, "parts[1]"), None);
    }

    /// A derived row whose authored partner the grid cannot write offers no action.
    #[test]
    fn a_derived_row_with_a_read_only_partner_has_no_action() {
        let built = derived(DerivedRow {
            kind: "device",
            name: "tag",
            label: text!("field-word-tag").into(),
            partner: Some(("tag.frozen", EditRoute::ReadOnly(FieldReadOnly::NoCommand), true)),
            category: Category::Identity,
            ty: FieldType::Ident,
            value: RowValue::Absent,
            provenance: Provenance::Authored,
            actions: vec![RowAction::Freeze, RowAction::Unfreeze],
        });
        assert!(built.row.actions.is_empty());
        let built = derived(DerivedRow {
            kind: "device",
            name: "tag",
            label: text!("field-word-tag").into(),
            partner: Some((
                "tag.frozen",
                EditRoute::FieldsSet {
                    kind: "device".into(),
                    path: "tag.frozen".into(),
                },
                true,
            )),
            category: Category::Identity,
            ty: FieldType::Ident,
            value: RowValue::Absent,
            provenance: Provenance::Authored,
            actions: vec![RowAction::Freeze],
        });
        assert_eq!(built.row.actions, [RowAction::Freeze]);
    }

    /// A page item's kind in words from the object form and the string form.
    #[test]
    fn page_item_kinds_in_words() {
        use serde_json::json;
        assert_eq!(
            page_item_kind_words(&json!({"wire_marker": {"connections": []}})).as_deref(),
            Some("wire marker")
        );
        assert_eq!(
            page_item_kind_words(&json!("surface_view")).as_deref(),
            Some("surface view")
        );
        assert_eq!(page_item_kind_words(&json!({})), None);
        assert_eq!(page_item_kind_words(&json!({"a": 1, "b": 2})), None);
        assert_eq!(page_item_kind_words(&json!(7)), None);
    }

    #[test]
    fn plurals() {
        assert_eq!(kind_plural("device"), "devices");
        assert_eq!(kind_plural("potential_def"), "potential definitions");
    }

    /// The sample project, read-only.
    fn sample() -> Session {
        Session::open_read_only(std::path::Path::new(ew_testdir::SAMPLE), "ElektraWatt test")
            .unwrap()
            .0
    }

    /// Through the model, a wire end of a newer format is unknown, not a junction (before, every end
    /// but a labelled connection point read "a junction"). A connection point with an empty label has no model: the
    /// invariants refuse a dangling function and a function without a device that is no interruption point.
    #[test]
    fn a_wire_end_that_is_no_junction_is_never_called_one() {
        let session = sample();
        let q = session.query();
        let conn = q
            .connections()
            .iter()
            .find_map(|(_, c)| {
                let (ew_schema::Endpoint::Cp(f, _), ew_schema::Endpoint::Cp(..)) = (&c.a, &c.b) else {
                    return None;
                };
                q.functions()
                    .get(*f)
                    .is_some_and(|f| f.device.is_some() && !matches!(f.kind, ew_schema::FunctionKind::Ip(_)))
                    .then(|| c.as_ref().clone())
            })
            .expect("a wire between two connection points of devices");
        let mut unknown = conn.clone();
        unknown.b = ew_schema::Endpoint::Unknown(serde_json::json!({"port": 1}));
        let model = session.world().model.clone();
        let rev = ew_model::Rev(model.rev().0 + 1);
        let ops = [ew_model::Op::update(
            ew_model::AnyRow::of(conn.clone()),
            ew_model::AnyRow::of(unknown),
        )];
        let session = Session::new(
            model
                .apply_with(&ops, rev, &ew_model::ApplyOptions::default())
                .unwrap(),
            Default::default(),
        );
        let Some(SelectionWords::Wire { from, to, .. }) = session.selection_words(conn.id.as_uuid()) else {
            panic!("the wire's words");
        };
        assert!(matches!(from, WireEnd::Point(_)), "{from:?}");
        assert_eq!(to, WireEnd::Unknown);
    }

    /// A connection's first wire has the smallest printed number (natural order), an unnumbered wire
    /// comes after every numbered one; the carrier ID only breaks a tie.
    #[test]
    fn the_first_wire_has_the_smallest_printed_number_and_unnumbered_wires_come_last() {
        use std::cmp::Ordering::{Equal, Greater, Less};
        assert_eq!(number_order(Some("W9"), Some("W10")), Less, "natural, not bytes");
        assert_eq!(number_order(Some("101.2"), Some("101.10")), Less);
        assert_eq!(number_order(Some("W10"), None), Less, "unnumbered last");
        assert_eq!(number_order(None, Some("W1")), Greater);
        assert_eq!(number_order(None, None), Equal);
        // The sample: every connection's wires in that order, and the printed number is the first wire's.
        let s = sample();
        let q = s.query();
        let numbers = q.get::<WireNumbers>(());
        let mut several = 0;
        for (c, _) in q.connections().iter() {
            let wires = wires_of(&q, c);
            let labels: Vec<Option<String>> = wires
                .iter()
                .map(|(w, _)| numbers.number(*w).map(|n| n.label.clone()))
                .collect();
            assert!(
                labels
                    .windows(2)
                    .all(|w| number_order(w[0].as_deref(), w[1].as_deref()) != Greater),
                "{labels:?}"
            );
            if let Some(Some(first)) = labels.first() {
                assert_eq!(&wire_number_text(&q, c), first);
            }
            if labels.iter().flatten().collect::<BTreeSet<_>>().len() > 1 {
                several += 1;
            }
        }
        assert!(
            several > 0,
            "the sample has connections of several numbered wires"
        );
    }

    /// A function's label is its first connection point's label; a representation's is its first
    /// function's; a device's is its tag.
    #[test]
    fn a_function_and_a_representation_are_labelled_by_their_first_connection_point() {
        let s = sample();
        let device = s.resolve_reference("tag:-101F1").unwrap();
        let q = s.query();
        let d: Id<Device> = Id::from_uuid(device);
        let functions: Vec<Id<Function>> = q.idx().functions_of_device(d).collect();
        assert!(!functions.is_empty());
        for f in functions {
            let first = q
                .get::<ew_derive::FunctionCps>(f)
                .iter()
                .map(|c| c.idx)
                .min()
                .unwrap();
            let label = function_label(&q, f);
            assert_eq!(
                label,
                ew_derive::cp_label(
                    &q,
                    ew_derive::CpRef {
                        function: f,
                        idx: first
                    }
                )
            );
            assert!(label.starts_with("-101F1:"), "{label}");
            assert_eq!(order_key(&q, Kind::Function, f.as_uuid(), None).0, label);
            for r in q.idx().reps_of_function(f).collect::<Vec<_>>() {
                let rep = q.reps().get(r).unwrap();
                let (rep_label, place) = order_key(&q, Kind::Representation, r.as_uuid(), None);
                assert_eq!(rep_label, function_label(&q, rep.functions[0]));
                assert!(place.is_some(), "a drawn representation has a place");
            }
        }
        assert_eq!(order_key(&q, Kind::Device, device, None).0, "-101F1");
    }

    /// Every member the importers keep in a project record (a page, a device, a connection, the project: the sources of
    /// `ew-import-qet`'s `project` module and of `ew-import-eplan`'s report import) has its words, so that a sheet never shows
    /// it by the name it is stored by. The names are read from those sources, so no list is kept here: a member an importer
    /// adds and no text words fails this test.
    #[test]
    fn every_member_an_importer_keeps_in_a_project_record_has_words() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut sources = Vec::new();
        for entry in std::fs::read_dir(crates.join("ew-import-qet/src/project")).unwrap() {
            sources.push(entry.unwrap().path());
        }
        sources.push(crates.join("ew-import-eplan/src/report.rs"));
        let mut names = BTreeSet::new();
        for file in sources
            .iter()
            .filter(|f| f.extension().is_some_and(|e| e == "rs"))
        {
            let text = std::fs::read_to_string(file).unwrap();
            for prefix in ["\"qet.", "\"eplan."] {
                for (at, _) in text.match_indices(prefix) {
                    // A member read from a library document (`.get("qet.uuid")`) is no member of a project record.
                    if text[..at].trim_end().ends_with("get(") || text[..at].ends_with("strip_prefix(") {
                        continue;
                    }
                    let rest = &text[at + 1..];
                    if let Some(end) = rest.find('"') {
                        names.insert(rest[..end].to_owned());
                    }
                }
            }
        }
        assert!(
            names.contains("qet.titleblock") && names.contains("eplan.part"),
            "{names:?}"
        );
        let unworded: Vec<&String> = names
            .iter()
            .filter(|n| sections::program_member_words("device", n).is_none())
            .collect();
        assert!(
            unworded.is_empty(),
            "members of an importer without words: {unworded:?}"
        );
    }
}
