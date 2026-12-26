// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The field catalogue of the property grid: every field of every
//! implemented record kind with its value type, category, label key and edit route, derived from the committed record
//! schemas by one walker; and the parse, display and choice rules of the typed editors, which live here and nowhere
//! else.
//!
//! **The walker** ([`field_catalogue_for`]) walks `ew_schema::kind_schema(kind)` from its `properties`, depth first,
//! members in the order the schema value lists them; `$ref`s resolve within `$defs` (a cycle is cut at depth 12 as
//! [`FieldType::Json`]). A list's item is the node `[]` (`parts[].qty`), a tagged value's payload member the node
//! `<field>.<form>.<member>`. A shape the walker does not know is [`FieldType::Json`], which the test
//! `no_field_of_any_kind_reaches_a_person_as_a_raw_key_or_value` of `ew-viewmodel` refuses in every kind; a value
//! the schema leaves open by design is [`FieldType::Any`]. There is no per-kind code: what the schemas
//! do not say is data — the category of a top-level member, the closed table of members other commands own, the
//! narrowing table and the five project settings rows that exist when absent.
//!
//! **Edit routes**, in this order: identity; the narrowing table (it may make an editable path read-only,
//! never the reverse); `fields.set` by the longest settable prefix (`SETTABLE`); the four members of
//! `project.settings.set`; the table of members other commands own; else no command. A route whose command the
//! registry does not hold is "no command"; one whose command is `HumanOnly` is read-only with the confirmed step, so
//! a future `HumanOnly` command cannot leak into the grid.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use ew_commands::commands::{SETTABLE, SETTABLE_SETTINGS};
use ew_commands::{CommandRegistry, Exposure};
use ew_mltext::{Ident, ident_findings};
use ew_schema::{DateFormat, IecColour, Kind, KindStatus};
use ew_units::Dec3;
use serde_json::Value;

mod catalogue;
mod display;
mod input;

pub use catalogue::*;
pub use display::*;
pub use input::*;

/// The deepest `$ref` nesting the walker follows; below it a node is [`FieldType::Json`].
const MAX_DEPTH: usize = 12;

/// A field's value type: what its editor parses and how it is displayed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FieldType {
    /// One line of text without control characters.
    Text,
    /// An identifier (`ew_mltext::Ident`): NFC, trimmed, non-empty, one line.
    Ident,
    /// A multi-language text: a neutral string or a language object.
    MlText,
    /// A boolean.
    Bool,
    /// An integer within the bounds the schema gives.
    Int {
        /// The smallest value.
        min: Option<i64>,
        /// The largest value.
        max: Option<i64>,
    },
    /// A decimal of three fraction digits (`ew_units::Dec3`) as its canonical text.
    Dec3,
    /// A number with a unit (`{"value": "20", "unit": "A"}`).
    Quantity,
    /// A conductor cross-section (mm², AWG or kcmil).
    Csa,
    /// A length in nanometres, edited in millimetres.
    Nm,
    /// A point or an offset in nanometres (`[x, y]`), shown and typed in millimetres (`20, 15.5 mm`, at most two
    /// decimals, as a sheet shows a length).
    Point,
    /// A calendar date, stored `YYYY-MM-DD`, shown and typed in the project's date format.
    Date,
    /// One or two colour codes.
    Colour,
    /// One of a closed list of words.
    Enum {
        /// The words, in schema order.
        options: Vec<String>,
    },
    /// A reference to a record of `kind` (`part`: a project part copy, `{"copy": id}`).
    Link {
        /// The referenced kind.
        kind: String,
    },
    /// A structure slot: a node, `none`, or absent (inherit).
    Slot,
    /// A record ID (read-only display).
    Uuid,
    /// The inner type or absent (`null`).
    Optional(Box<FieldType>),
    /// A list of the inner type.
    List(Box<FieldType>),
    /// An object with these members.
    Group(Vec<FieldNode>),
    /// A fixed number of values of their own types (a pose's `[x, y, z]`).
    Tuple(Vec<FieldType>),
    /// One of several forms: a word (`"dot"`) or an object with one member that names the form and holds its
    /// payload (`{"bevel": {"orient": "r90"}}`).
    Variant(Vec<Form>),
    /// Members under free keys, each of the inner type (a conflict's members, a page's digests).
    Map(Box<FieldType>),
    /// One of several types, told apart by the JSON type of the value (a technical value: a quantity or an
    /// identifier).
    Either(Vec<FieldType>),
    /// One end of a connection, a definition or a bond: a connection point or a junction.
    Endpoint,
    /// Any JSON value, by design: the schema says nothing of its shape (an open setting, a command's parameters, the
    /// members the schema does not list). Strict JSON in the editor.
    Any,
    /// A shape the walker does not know: strict JSON. The field catalogue test refuses it in a field the grid
    /// shows, so a field is typed, or its shape is taught to the walker.
    Json,
}

/// One form of a [`FieldType::Variant`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Form {
    /// The form's name: the word, or the member that names it.
    pub name: String,
    /// What the form holds; `None` for a bare word.
    pub payload: Option<FieldType>,
}

/// A member of a [`FieldType::Group`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FieldNode {
    /// The member name.
    pub name: String,
    /// Its type.
    pub ty: FieldType,
}

impl FieldType {
    /// The type without its `Optional` wrappers.
    pub fn inner(&self) -> &FieldType {
        match self {
            FieldType::Optional(t) => t.inner(),
            other => other,
        }
    }

    /// Whether the type is optional (`null` clears it).
    pub fn is_optional(&self) -> bool {
        matches!(self, FieldType::Optional(_))
    }

    /// The type's word in the expected catalogue (`text`, `dec3?`, `list<group>`, `enum(used|spare)`).
    pub fn word(&self) -> String {
        match self {
            FieldType::Text => "text".into(),
            FieldType::Ident => "ident".into(),
            FieldType::MlText => "mltext".into(),
            FieldType::Bool => "bool".into(),
            FieldType::Int { min, max } => format!(
                "int[{}..{}]",
                min.map_or_else(String::new, |m| m.to_string()),
                max.map_or_else(String::new, |m| m.to_string())
            ),
            FieldType::Dec3 => "dec3".into(),
            FieldType::Quantity => "quantity".into(),
            FieldType::Csa => "csa".into(),
            FieldType::Nm => "nm".into(),
            FieldType::Point => "point".into(),
            FieldType::Date => "date".into(),
            FieldType::Colour => "colour".into(),
            FieldType::Enum { options } => format!("enum({})", options.join("|")),
            FieldType::Link { kind } => format!("link({kind})"),
            FieldType::Slot => "slot".into(),
            FieldType::Uuid => "uuid".into(),
            FieldType::Optional(t) => format!("{}?", t.word()),
            FieldType::List(t) => format!("list<{}>", t.word()),
            FieldType::Group(_) => "group".into(),
            FieldType::Tuple(items) => format!(
                "tuple({})",
                items.iter().map(FieldType::word).collect::<Vec<_>>().join(",")
            ),
            FieldType::Variant(forms) => format!(
                "variant({})",
                forms
                    .iter()
                    .map(|f| f.name.as_str())
                    .collect::<Vec<_>>()
                    .join("|")
            ),
            FieldType::Map(t) => format!("map<{}>", t.word()),
            FieldType::Either(types) => format!(
                "either({})",
                types.iter().map(FieldType::word).collect::<Vec<_>>().join("|")
            ),
            FieldType::Endpoint => "endpoint".into(),
            FieldType::Any => "any".into(),
            FieldType::Json => "json".into(),
        }
    }

    /// The value of the form `name` of a tagged value, new: the bare word, or the form with its members at their
    /// defaults (an enumeration's first word, `false`, an empty list, an optional member left out); `None` for a form
    /// the grid cannot make because a member has no neutral value (a number, a reference): that form is changed to by the
    /// command that makes the thing, and its members are edited once it is there.
    pub fn form_value(&self, name: &str) -> Option<Value> {
        let FieldType::Variant(forms) = self.inner() else {
            return None;
        };
        let form = forms.iter().find(|f| f.name == name)?;
        match &form.payload {
            None => Some(Value::String(form.name.clone())),
            Some(payload) => payload
                .default_value()
                .filter(|v| !v.is_null())
                .map(|v| serde_json::json!({ name: v })),
        }
    }

    /// Whether an editor of the type reads words (never JSON): a scalar, an enumeration, a form by its word, an end of a
    /// connection by its tag, a range or a rectangle, a list of part uses. A group is a heading over its parts, a list is
    /// edited by its items, a map by its cells; a value that is a reference or has no words is shown, not edited.
    pub fn has_editor(&self) -> bool {
        match self {
            FieldType::Optional(inner) => inner.has_editor(),
            FieldType::Text
            | FieldType::Ident
            | FieldType::MlText
            | FieldType::Bool
            | FieldType::Int { .. }
            | FieldType::Dec3
            | FieldType::Quantity
            | FieldType::Csa
            | FieldType::Nm
            | FieldType::Point
            | FieldType::Date
            | FieldType::Colour
            | FieldType::Enum { .. }
            | FieldType::Slot
            | FieldType::Endpoint => true,
            FieldType::Link { kind } => kind == "part" || kind == "form",
            FieldType::List(_) => self.is_part_uses(),
            FieldType::Tuple(items) => matches!(
                items.as_slice(),
                [FieldType::Int { .. }, FieldType::Int { .. }] | [FieldType::Point, FieldType::Point]
            ),
            FieldType::Variant(forms) => forms
                .iter()
                .any(|f| f.payload.as_ref().is_none_or(FieldType::has_words_reader)),
            FieldType::Either(types) => types.iter().all(FieldType::has_editor),
            FieldType::Uuid | FieldType::Group(_) | FieldType::Map(_) | FieldType::Any | FieldType::Json => {
                false
            }
        }
    }

    /// Whether a value of the type is typed in words: a plain member of a form is typed after the form's word.
    pub fn has_words_reader(&self) -> bool {
        match self {
            FieldType::Optional(inner) => inner.has_words_reader(),
            FieldType::Text
            | FieldType::Ident
            | FieldType::MlText
            | FieldType::Bool
            | FieldType::Int { .. }
            | FieldType::Dec3
            | FieldType::Quantity
            | FieldType::Csa
            | FieldType::Nm
            | FieldType::Point
            | FieldType::Date
            | FieldType::Colour
            | FieldType::Enum { .. } => true,
            FieldType::Link { kind } => kind == "part" || kind == "form",
            _ => false,
        }
    }

    /// The names of the forms of a tagged value that [`FieldType::form_value`] makes, in schema order.
    pub fn formable_forms(&self) -> Vec<&str> {
        match self.inner() {
            FieldType::Variant(forms) => forms
                .iter()
                .filter(|f| self.form_value(&f.name).is_some())
                .map(|f| f.name.as_str())
                .collect(),
            _ => Vec::new(),
        }
    }

    /// A new value of the type with nothing chosen yet; `None` where a value needs a choice (a number, a reference, a
    /// text). An optional value is `null`: absent.
    pub(crate) fn default_value(&self) -> Option<Value> {
        match self {
            FieldType::Optional(_) => Some(Value::Null),
            FieldType::Enum { options } => options.first().map(|o| Value::String(o.clone())),
            FieldType::Bool => Some(Value::Bool(false)),
            FieldType::List(_) => Some(Value::Array(Vec::new())),
            FieldType::Group(nodes) => {
                let mut members = serde_json::Map::new();
                for node in nodes {
                    let value = node.ty.default_value()?;
                    if !value.is_null() {
                        members.insert(node.name.clone(), value);
                    }
                }
                Some(Value::Object(members))
            }
            FieldType::Variant(forms) => forms
                .iter()
                .find(|f| f.payload.is_none())
                .map(|f| Value::String(f.name.clone())),
            _ => None,
        }
    }

    /// Whether the value is shown and edited as JSON in words (a tagged value's words, a range, a scale): the types
    /// that hold a shape no other editor takes.
    pub fn is_json_valued(&self) -> bool {
        matches!(
            self,
            FieldType::Variant(_)
                | FieldType::Tuple(_)
                | FieldType::Map(_)
                | FieldType::Either(_)
                | FieldType::Endpoint
                | FieldType::Any
                | FieldType::Json
        )
    }

    /// Whether this is a group or a list (the editor is its child rows).
    pub fn is_container(&self) -> bool {
        matches!(self.inner(), FieldType::Group(_) | FieldType::List(_))
    }

    /// Whether this is a list of part uses (a device's `parts`): its editor is the minimal part chooser (the G-PP
    /// run's first finding): the project's part copies by part number, quantity 1.
    pub fn is_part_uses(&self) -> bool {
        matches!(self.inner(), FieldType::List(item) if matches!(&**item, FieldType::Group(c)
            if c.iter().any(|n| n.name == "part") && c.iter().any(|n| n.name == "qty")))
    }
}

/// The category of a field: its top-level member's, in display order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Category {
    /// Where a thing on a face stands: its centre from the datum, or its position along its rail (doc 12-3d §12.6).
    Place,
    /// Tags, names, numbers, states.
    Identity,
    /// Part uses and technical data.
    Part,
    /// Electrical properties and overrides.
    Electrical,
    /// A wire's From end: its treatment and its part (doc 13 §4.5).
    FromEnd,
    /// A wire's To end.
    ToEnd,
    /// Connection-point overrides.
    ConnectionPoints,
    /// Texts.
    Texts,
    /// Structure assignments.
    Structure,
    /// Page placement and geometry.
    Placement,
    /// A panel page's surface view: its surface, label mode and datum.
    SurfaceView,
    /// A hole's or a gland's own rows: its kind, its size, what it is for and how it was made.
    Hole,
    /// The terminal and strip aspects.
    Terminal,
    /// The cable aspect.
    Cable,
    /// The PLC aspects.
    Plc,
    /// The way of a traced signal the selection lies on (doc 10-window "Following a signal").
    Signal,
    /// The assembly aspect.
    Assembly,
    /// With what a bus page draws a device (doc 10 §2.7).
    BusSymbol,
    /// Every other listed member.
    Other,
    /// Members the schema does not list (the flattened `extra` maps).
    Extra,
}

impl Category {
    /// Every category in display order.
    pub const ALL: [Category; 20] = [
        Category::Place,
        Category::Identity,
        Category::Part,
        Category::Electrical,
        Category::FromEnd,
        Category::ToEnd,
        Category::ConnectionPoints,
        Category::Texts,
        Category::Structure,
        Category::Placement,
        Category::SurfaceView,
        Category::Hole,
        Category::Terminal,
        Category::Cable,
        Category::Plc,
        Category::Signal,
        Category::Assembly,
        Category::BusSymbol,
        Category::Other,
        Category::Extra,
    ];

    /// The machine word (`connection_points`).
    pub fn word(self) -> &'static str {
        match self {
            Category::Place => "place",
            Category::Identity => "identity",
            Category::Part => "part",
            Category::Electrical => "electrical",
            Category::FromEnd => "from_end",
            Category::ToEnd => "to_end",
            Category::ConnectionPoints => "connection_points",
            Category::Texts => "texts",
            Category::Structure => "structure",
            Category::Placement => "placement",
            Category::SurfaceView => "surface_view",
            Category::Hole => "hole",
            Category::Terminal => "terminal",
            Category::Cable => "cable",
            Category::Plc => "plc",
            Category::Signal => "signal",
            Category::Assembly => "assembly",
            Category::BusSymbol => "bus_symbol",
            Category::Other => "other",
            Category::Extra => "extra",
        }
    }

    /// The category of top-level member `member` (`listed`: whether the schema lists it).
    pub fn of_member(member: &str, listed: bool) -> Category {
        const TABLE: &[(Category, &[&str])] = &[
            (
                Category::Identity,
                &[
                    "id", "tag", "kind", "state", "folio", "number", "code", "label", "name", "order",
                ],
            ),
            (Category::Part, &["parts", "tech_data"]),
            (
                Category::Electrical,
                &[
                    "overrides",
                    "ptype",
                    "voltage",
                    "env",
                    "circuit_class",
                    "props",
                    "core",
                    "colour",
                    "csa",
                    "shield",
                    "pair",
                ],
            ),
            (Category::ConnectionPoints, &["cp_overrides"]),
            (
                Category::Texts,
                &[
                    "function_text",
                    "process_tag",
                    "title",
                    "description_override",
                    "description",
                    "text_slots",
                    "aliases",
                    "caption",
                ],
            ),
            (
                Category::Structure,
                &["structure", "parent", "position", "assigns", "external"],
            ),
            (
                Category::Placement,
                &[
                    "page",
                    "pos",
                    "orient",
                    "locked",
                    "arrangement",
                    "grid",
                    "scale",
                    "form",
                    "outline",
                    "style",
                    "layer",
                    "at",
                ],
            ),
            (Category::Terminal, &["strip", "terminal"]),
            (Category::Cable, &["cable"]),
            (Category::Plc, &["plc_station", "plc_module"]),
            (Category::Assembly, &["assembly"]),
        ];
        TABLE
            .iter()
            .find(|(_, members)| members.contains(&member))
            .map_or(
                if listed { Category::Other } else { Category::Extra },
                |(c, _)| *c,
            )
    }
}

/// How a field is edited.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EditRoute {
    /// `fields.set` with this kind and settable path (the longest settable prefix of the field's path).
    FieldsSet {
        /// The record kind.
        kind: String,
        /// The settable path.
        path: String,
    },
    /// `project.settings.set` with this member.
    SettingsMember {
        /// The settings member.
        member: String,
    },
    /// `project.settings.set` with the member `supply.<path>` of this member path of the supply (`phases`,
    /// `origin.ik_max`).
    SupplyMember {
        /// The supply's member path.
        path: String,
    },
    /// A layout row: its text compiles through `Session::layout_edit` into exactly this one command (`layout.move`,
    /// `layout.carrier.edit`, `page.surface_view.set`, …), never `fields.set`.
    Command {
        /// The command's name.
        command: String,
    },
    /// Not editable in the grid.
    ReadOnly(FieldReadOnly),
}

/// Why a field is read-only in the grid. Named apart from the crate root's `ReadOnlyReason` of a read-only
/// project.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FieldReadOnly {
    /// The record's identity (`id`).
    Identity,
    /// A settable path the grid shows read-only (the narrowing table).
    Narrowed {
        /// Why, in the reader's language.
        why: crate::Text,
    },
    /// Another command edits it.
    Command {
        /// The command.
        command: String,
        /// Where a person does it (the canvas, a menu, the wizard), if anywhere, in the reader's language.
        action: Option<crate::Text>,
    },
    /// Only a `HumanOnly` command edits it; the grid never builds one.
    HumanOnly {
        /// The command.
        command: String,
        /// Where the confirmed step is, in the reader's language.
        step: crate::Text,
    },
    /// No command edits it yet.
    NoCommand,
    /// The program sets it when the project is saved with changes (the project's edited date, `Session::save`).
    OnSave,
}

impl EditRoute {
    /// The route's text in the expected catalogue (`fields.set:tag.letter`, `settings:numbering`, `read-only:identity`).
    pub fn word(&self) -> String {
        match self {
            EditRoute::FieldsSet { path, .. } => format!("fields.set:{path}"),
            EditRoute::SettingsMember { member } => format!("settings:{member}"),
            EditRoute::SupplyMember { path } => format!("supply:{path}"),
            EditRoute::Command { command } => format!("command:{command}"),
            EditRoute::ReadOnly(FieldReadOnly::Identity) => "read-only:identity".into(),
            EditRoute::ReadOnly(FieldReadOnly::Narrowed { .. }) => "read-only:narrowed".into(),
            EditRoute::ReadOnly(FieldReadOnly::Command { command, .. }) => format!("read-only:{command}"),
            EditRoute::ReadOnly(FieldReadOnly::HumanOnly { command, .. }) => {
                format!("read-only:human-only:{command}")
            }
            EditRoute::ReadOnly(FieldReadOnly::NoCommand) => "read-only:no-command".into(),
            EditRoute::ReadOnly(FieldReadOnly::OnSave) => "read-only:on-save".into(),
        }
    }

    /// Whether the grid can edit the field.
    pub fn is_editable(&self) -> bool {
        !matches!(self, EditRoute::ReadOnly(_))
    }
}

/// One field of a kind's catalogue.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FieldSpec {
    /// The record kind (`device`).
    pub kind: String,
    /// The field's path: members joined by `.`, a list's item as `[]` (`parts[].qty`), a member name with a dot in
    /// brackets (`[ew.company]`).
    pub path: String,
    /// The value type.
    pub ty: FieldType,
    /// The category.
    pub category: Category,
    /// How the grid edits it.
    pub route: EditRoute,
    /// Whether it is an outgoing identifier of FR-UI-044 rule 2 (a tag letter, a counter, a wire number).
    pub identifier: bool,
}

// ---------------------------------------------------------------------------------------------------------------
// The walker

// ---------------------------------------------------------------------------------------------------------------
// Display

/// The display context of a value: what a text needs beyond the value (part numbers, node paths, record labels,
/// the source language). [`format_field_value`] has none.
pub(crate) trait DisplayCx {
    /// `<part number> (<manufacturer>)` of the part copy `id`.
    fn part_text(&self, _copy: &str) -> Option<String> {
        None
    }
    /// The part number of the part copy `id`.
    fn part_number(&self, _copy: &str) -> Option<String> {
        None
    }
    /// The printed code path of structure node `id` (`+J-E-2416`).
    fn node_text(&self, _node: &str) -> Option<String> {
        None
    }
    /// The label of the record `id`.
    fn record_label(&self, _id: &str) -> Option<String> {
        None
    }
    /// The project's source language (`en`).
    fn source_language(&self) -> Option<String> {
        None
    }
    /// The date format the project shows its dates in; ISO without a project.
    fn date_format(&self) -> DateFormat {
        DateFormat::Iso8601
    }
    /// A cable's length source as the project's lists print it; `None` without a project.
    fn cable_length(&self, _source: &ew_schema::LengthSource) -> Option<String> {
        None
    }
    /// A connection point as pages print it (`-K1:13`); `None` for a junction, another value or without a project.
    fn endpoint_text(&self, _endpoint: &Value) -> Option<String> {
        None
    }
    /// Whether the project writes a decimal comma (a length's `7,5 mm`); a point without a project.
    fn decimal_comma(&self) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Parsing

/// What parsing needs from the project.
pub(crate) trait ParseCx {
    /// The company codes of the project's colour profile (`ew_derive::settings::company_codes`).
    fn company_codes(&self) -> Vec<(String, String)>;
    /// The project's colour profile, whose colour names a colour is typed by. None by default.
    fn colour_profile(&self) -> Option<Value> {
        None
    }
    /// The decimal mark of who types the text (`true` a comma), by which a number that reads two ways is refused
    /// ([`two_readings`]); `None`, the default, for a text no person typed.
    fn typed_comma(&self) -> Option<bool> {
        None
    }
    /// The part copies.
    fn part_copies(&self) -> Vec<PartCopyText>;
    /// The libraries' parts the project does not hold, which a Parts row may choose; their `id`
    /// is the copy ID choosing one gives. Empty by default.
    fn library_parts(&self) -> Vec<PartCopyText> {
        Vec::new()
    }
    /// The copy IDs of the held parts a cylinder sensor is made of (`ew_derive::part_mountable`). Empty by default.
    fn mountable_parts(&self) -> std::collections::BTreeSet<String> {
        std::collections::BTreeSet::new()
    }
    /// The structure nodes of the aspect of a slot named `member` (`location`): (ID, printed code path, aliases).
    fn slot_nodes(&self, member: &str) -> Vec<(String, String, Vec<String>)>;
    /// The date format a date is typed in ([`DateFormat::parse`]); ISO without a project.
    fn date_format(&self) -> DateFormat {
        DateFormat::Iso8601
    }
    /// The forms a page or a report block prints on (every held form but a title block and a label): (copy ID, its
    /// name in words, in the reader's language). Empty by default.
    fn frame_forms(&self) -> Vec<(String, crate::Text)> {
        Vec::new()
    }
}

// The notes of an identifier: its mixed scripts and confusable code points (FR-I18N-011, FR-NUM-016).

/// The catalogue entry of `row_path` (list indices in it: `parts[0].qty`) in `catalogue`.
pub(crate) fn spec_of<'c>(catalogue: &'c [FieldSpec], row_path: &str) -> Option<&'c FieldSpec> {
    let path = generic_path(row_path);
    catalogue.iter().find(|s| s.path == path)
}

/// A row path with its list indices as `[]` (`parts[0].qty` → `parts[].qty`); bracketed member names stay.
pub(crate) fn generic_path(row_path: &str) -> String {
    let mut out = String::with_capacity(row_path.len());
    let mut chars = row_path.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '[' && chars.peek().is_some_and(char::is_ascii_digit) {
            for d in chars.by_ref() {
                if d == ']' {
                    break;
                }
            }
            out.push_str("[]");
        } else {
            out.push(c);
        }
    }
    out
}

impl crate::Session {
    /// A text by the property grid's quantity rule (`4 A`, `0.75 mm²`; [`FieldType::Quantity`]), as the quantity's
    /// JSON form: the sheet's technical values. `comma` as in [`two_readings`].
    pub(crate) fn parse_quantity_text(&self, text: &str, comma: Option<bool>) -> Result<Value, InputError> {
        self.parse_typed_text(&FieldType::Quantity, "", text, comma)
    }

    /// Parses `text` as a value of type `ty` by the grid's rules, `member` the field's last path member (the part
    /// editor's declared rows). `comma` as in [`two_readings`].
    pub(crate) fn parse_typed_text(
        &self,
        ty: &FieldType,
        member: &str,
        text: &str,
        comma: Option<bool>,
    ) -> Result<Value, InputError> {
        let q = self.query();
        let cx = super::properties::SheetCx::new(&q, self).typed(comma);
        parse_input(&cx, ty, member, text).map(|p| p.value)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    struct Cx;

    impl ParseCx for Cx {
        fn company_codes(&self) -> Vec<(String, String)> {
            vec![("DBU".into(), "BU".into())]
        }
        fn part_copies(&self) -> Vec<PartCopyText> {
            let copy = |id: &str, number: &str, kind: &str, description: &str| PartCopyText {
                id: id.into(),
                number: number.into(),
                manufacturer: "Schneider".into(),
                kind: kind.into(),
                description: description.into(),
            };
            vec![
                copy("c1", "A9F78116", "device", "MCB"),
                copy("c2", "A9P52610", "device", "MCB 1P+N"),
                copy("c3", "TBD", "end_bracket", "End bracket"),
                copy("c4", "TBD", "accessory", "Plug-in bridge"),
            ]
        }
        fn slot_nodes(&self, _member: &str) -> Vec<(String, String, Vec<String>)> {
            vec![("n1".into(), "+J-E-2416".into(), vec!["cabinet".into()])]
        }
    }

    fn parse(ty: FieldType, text: &str) -> Result<Value, InputError> {
        parse_input(&Cx, &ty, "location", text).map(|p| p.value)
    }

    #[test]
    fn decimals_parse_leniently_and_ambiguously() {
        assert_eq!(parse(FieldType::Dec3, "0,75").unwrap(), "0.75");
        assert_eq!(parse(FieldType::Dec3, " 2.5 ").unwrap(), "2.5");
        let Err(InputError::Ambiguous { choices, .. }) = parse(FieldType::Dec3, "1,500") else {
            panic!("1,500 is ambiguous");
        };
        assert_eq!(choices[0], ("1.5".to_owned(), Value::from("1.5")));
        assert_eq!(choices[1], ("1500".to_owned(), Value::from("1500")));
        assert!(matches!(parse(FieldType::Dec3, "x"), Err(InputError::Invalid(_))));
    }

    /// A refusal quotes the text as typed, a number too large is out of range, a bound reads in words and a word not
    /// among a field's or a column's values lists them as a file holds them (review pass 4).
    #[test]
    fn a_refusal_quotes_the_text_as_typed_and_names_its_bounds_in_words() {
        let why = |ty: FieldType, text: &str| parse(ty, text).unwrap_err().why(text).english();
        let mauve = why(FieldType::Colour, "Mauve");
        assert!(mauve.starts_with("“Mauve” is not a colour"), "{mauve}");
        assert_eq!(
            why(FieldType::Quantity, "1,5,5 V"),
            "“1,5,5 V” is not a decimal number"
        );
        assert_eq!(why(FieldType::Csa, "AWG x"), "“AWG x” is not an AWG size");
        assert_eq!(
            why(FieldType::Dec3, "99999999999999999999"),
            "“99999999999999999999” is out of range"
        );
        assert_eq!(
            why(FieldType::Quantity, "99999999999999999999 A"),
            "“99999999999999999999 A” is out of range"
        );
        let int = |min, max| FieldType::Int { min, max };
        assert_eq!(
            why(int(None, None), "99999999999999999999"),
            "“99999999999999999999” is out of range"
        );
        assert_eq!(why(int(Some(0), None), "-5"), "-5 is below 0");
        assert_eq!(why(int(None, Some(10)), "11"), "11 is above 10");
        assert_eq!(
            why(int(Some(0), Some(10)), "11"),
            "11 is out of range: a value must lie between 0 and 10"
        );
        let state = FieldType::Enum {
            options: vec!["used".to_owned(), "spare".to_owned()],
        };
        let e = parse(state, "gebruikt").unwrap_err();
        assert_eq!(
            e.why("gebruikt").english(),
            "“gebruikt” is not one of this field's values: “used”, “spare”"
        );
        assert_eq!(
            e.why_in_column("gebruikt").english(),
            "“gebruikt” is not one of the values: “used”, “spare”"
        );
        let dutch = |t: crate::Text| crate::catalogue().text_or_english(&t, "nl-NL");
        assert_eq!(
            dutch(e.why_in_column("gebruikt")),
            "“gebruikt” is geen van de waarden: “used”, “spare”"
        );
        assert_eq!(
            dutch(parse(int(Some(0), None), "-5").unwrap_err().why("-5")),
            "-5 is lager dan 0"
        );
    }

    #[test]
    fn units_csa_nm_and_colours() {
        assert_eq!(
            parse(FieldType::Quantity, "20 A").unwrap(),
            serde_json::json!({"value": "20", "unit": "A"})
        );
        assert_eq!(
            parse(FieldType::Quantity, "0,75mm²").unwrap(),
            serde_json::json!({"value": "0.75", "unit": "mm2"})
        );
        assert_eq!(
            format_field_value(
                &FieldType::Quantity,
                &serde_json::json!({"value": "0.75", "unit": "mm2"})
            ),
            "0.75 mm²"
        );
        assert_eq!(parse(FieldType::Csa, "0.75 mm²").unwrap(), "0.75");
        assert_eq!(parse(FieldType::Csa, "1.0").unwrap(), "1");
        assert_eq!(
            parse(FieldType::Csa, "AWG 18").unwrap(),
            serde_json::json!({"awg": 18})
        );
        assert_eq!(
            parse(FieldType::Csa, "2/0 AWG").unwrap(),
            serde_json::json!({"awg": -1})
        );
        assert_eq!(
            parse(FieldType::Csa, "250 kcmil").unwrap(),
            serde_json::json!({"kcmil": "250"})
        );
        assert_eq!(
            format_field_value(&FieldType::Csa, &serde_json::json!({"awg": -1})),
            "AWG2/0"
        );
        assert_eq!(
            format_field_value(&FieldType::Csa, &serde_json::json!({"awg": 18})),
            "AWG18"
        );
        assert_eq!(
            format_field_value(&FieldType::Csa, &serde_json::json!("0.75")),
            "0.75 mm²"
        );
        assert_eq!(parse(FieldType::Nm, "12.5 mm").unwrap(), 12_500_000);
        // A length with its unit.
        assert_eq!(parse(FieldType::Nm, "2 m").unwrap(), 2_000_000_000);
        assert_eq!(parse(FieldType::Nm, "35 cm").unwrap(), 350_000_000);
        assert_eq!(parse(FieldType::Nm, "1.5M").unwrap(), 1_500_000_000);
        assert!(parse(FieldType::Nm, "m").is_err());
        assert_eq!(
            parse(FieldType::Nm, "0.0000001").map_err(|e| e.why("0.0000001").english()),
            Err(
                "“0.0000001” is not a length: type millimetres (at most 6 decimals), or the length with its unit, such \
                 as 2 m or 35 cm"
                    .to_owned()
            )
        );
        assert_eq!(
            format_field_value(&FieldType::Nm, &Value::from(12_500_000)),
            "12.5 mm"
        );
        // A value that is no JSON is said once, in the JSON reader's words.
        assert_eq!(
            parse(FieldType::List(Box::new(FieldType::Text)), "x").map_err(|e| e.why("x").english()),
            Err("this is no readable JSON text (line 1, column 1)".to_owned())
        );
        // A length an import or a split made shows two decimals, as every sheet shows a length.
        assert_eq!(
            format_field_value(&FieldType::Nm, &Value::from(2_645_833)),
            "2.65 mm"
        );
        assert_eq!(parse(FieldType::Colour, "BU").unwrap(), serde_json::json!(["BU"]));
        assert_eq!(
            parse(FieldType::Colour, "gnye").unwrap(),
            serde_json::json!(["GN", "YE"])
        );
        assert_eq!(
            parse(FieldType::Colour, "DBU/WH").unwrap(),
            serde_json::json!(["DBU", "WH"])
        );
        let Err(InputError::Invalid(m)) = parse(FieldType::Colour, "BR") else {
            panic!()
        };
        let m = m.english();
        assert!(m.contains("BN brown"), "{m}");
        assert_eq!(
            format_field_value(&FieldType::Colour, &serde_json::json!(["GN", "YE"])),
            "GNYE"
        );
    }

    #[test]
    fn texts_idents_bools_ints_enums_links_slots() {
        assert_eq!(parse(FieldType::Text, "24 V").unwrap(), "24 V");
        assert!(parse(FieldType::Text, "a\nb").is_err());
        let p = parse_input(&Cx, &FieldType::Ident, "", " F\u{410}1 ").unwrap();
        assert_eq!(p.value, "F\u{410}1");
        assert!(
            p.notes
                .iter()
                .any(|n| n.contains("Cyrillic") && n.contains("U+0410")),
            "{:?}",
            p.notes
        );
        assert!(parse(FieldType::Ident, "  ").is_err());
        assert_eq!(parse(FieldType::Bool, "Yes").unwrap(), true);
        assert_eq!(format_field_value(&FieldType::Bool, &Value::Bool(false)), "no");
        assert_eq!(
            parse(
                FieldType::Int {
                    min: Some(0),
                    max: Some(9)
                },
                "7"
            )
            .unwrap(),
            7
        );
        assert!(
            parse(
                FieldType::Int {
                    min: Some(0),
                    max: Some(9)
                },
                "10"
            )
            .is_err()
        );
        let e = FieldType::Enum {
            options: vec!["used".into(), "spare".into()],
        };
        assert_eq!(parse(e.clone(), "SPARE").unwrap(), "spare");
        assert!(parse(e, "gone").is_err());
        let link = FieldType::Link { kind: "part".into() };
        assert_eq!(
            parse(link.clone(), "a9f78116").unwrap(),
            serde_json::json!({"copy": "c1"})
        );
        assert_eq!(parse(link, "id:c2").unwrap(), serde_json::json!({"copy": "c2"}));
        assert_eq!(parse(FieldType::Slot, "none").unwrap(), "none");
        assert_eq!(parse(FieldType::Slot, "").unwrap(), Value::Null);
        let p = parse_input(&Cx, &FieldType::Slot, "location", "cabinet").unwrap();
        assert_eq!(p.value, "n1");
        assert_eq!(p.notes, ["resolved through alias 'cabinet'"]);
        assert_eq!(
            parse(FieldType::Optional(Box::new(FieldType::Ident)), "").unwrap(),
            Value::Null
        );
        assert_eq!(
            parse(FieldType::Json, r#"{"a":1}"#).unwrap(),
            serde_json::json!({"a": 1})
        );
        assert!(parse(FieldType::Json, r#"{"a":1,"a":2}"#).is_err());
        assert_eq!(
            format_field_value(
                &FieldType::MlText,
                &serde_json::json!({"de": "Hallo", "en": "Hello"})
            ),
            "Hello [+1]"
        );
    }

    /// PG1: a registry in which `fields.set` is `HumanOnly` makes every `fields.set` row read-only with the
    /// `HumanOnly` reason, whatever the tables say.
    #[test]
    fn a_human_only_fields_set_makes_every_row_read_only() {
        let builtin = |n: &str| CommandRegistry::builtin().get(n).map(|e| e.meta().exposure);
        let human = |n: &str| {
            if n == "fields.set" {
                Some(Exposure::HumanOnly)
            } else {
                builtin(n)
            }
        };
        let mut editable = 0;
        for k in catalogue_kinds() {
            let schema = ew_schema::kind_schema(k).unwrap();
            let normal = walk_kind(k, &schema, &builtin);
            let guarded = walk_kind(k, &schema, &human);
            for (n, g) in normal.iter().zip(&guarded) {
                // A field `fields.set` sets, edited by its row or by the place its row names.
                let by_fields_set = match &n.route {
                    EditRoute::FieldsSet { .. } => true,
                    EditRoute::ReadOnly(FieldReadOnly::Command { command, .. }) => command == "fields.set",
                    _ => false,
                };
                if by_fields_set {
                    editable += 1;
                    assert!(
                        matches!(&g.route, EditRoute::ReadOnly(FieldReadOnly::HumanOnly { command, .. })
                            if command == "fields.set"),
                        "{} {}: {:?}",
                        g.kind,
                        g.path,
                        g.route
                    );
                } else {
                    assert_eq!(n.route, g.route);
                }
                assert!(!matches!(g.route, EditRoute::FieldsSet { .. }));
            }
        }
        assert!(editable > 50, "{editable}");
    }

    #[test]
    fn generic_paths() {
        assert_eq!(generic_path("parts[0].qty"), "parts[].qty");
        assert_eq!(generic_path("[ew.company]"), "[ew.company]");
    }

    impl DisplayCx for Cx {
        fn part_text(&self, copy: &str) -> Option<String> {
            self.part_copies()
                .into_iter()
                .find(|c| c.id == copy)
                .map(|c| c.short())
        }
        fn part_number(&self, copy: &str) -> Option<String> {
            self.part_copies()
                .into_iter()
                .find(|c| c.id == copy)
                .map(|c| c.number)
        }
        fn node_text(&self, node: &str) -> Option<String> {
            self.slot_nodes("")
                .into_iter()
                .find(|(n, _, _)| n == node)
                .map(|(_, p, _)| p)
        }
    }

    /// Format then parse gives the value back, for every editable value type (an untouched editor commits nothing,
    /// but a display text must also parse back where it is retyped). A three-decimal number with at most three
    /// integer digits is ambiguous by design (doc 16 §6.3): its decimal reading is the value. A length shows at most two
    /// decimals ([`ew_derive::text::mm_sheet`]), so a length at the hundredth is the one that reads back.
    #[test]
    fn every_editable_type_round_trips_through_its_display_text() {
        let opt = |t: FieldType| FieldType::Optional(Box::new(t));
        let cases: Vec<(FieldType, Value)> = vec![
            (FieldType::Text, json!("24 V distribution")),
            (FieldType::Ident, json!("-101F1")),
            (FieldType::MlText, json!("Expansion Control Cabinets")),
            (FieldType::Bool, json!(true)),
            (FieldType::Bool, json!(false)),
            (
                FieldType::Int {
                    min: Some(0),
                    max: None,
                },
                json!(42),
            ),
            (
                FieldType::Int {
                    min: Some(-10),
                    max: Some(10),
                },
                json!(-3),
            ),
            (FieldType::Dec3, json!("0.75")),
            (FieldType::Dec3, json!("1500")),
            (FieldType::Dec3, json!("12.345")),
            (FieldType::Quantity, json!({"value": "20", "unit": "A"})),
            (FieldType::Quantity, json!({"value": "0.75", "unit": "mm2"})),
            (FieldType::Quantity, json!({"value": "40", "unit": "degC"})),
            (FieldType::Quantity, json!({"value": "3", "unit": "piece"})),
            (FieldType::Csa, json!("0.75")),
            (FieldType::Csa, json!({"awg": 18})),
            (FieldType::Csa, json!({"awg": -1})),
            (FieldType::Csa, json!({"kcmil": "250"})),
            (FieldType::Nm, json!(12_500_000)),
            (FieldType::Nm, json!(2_650_000)),
            (FieldType::Nm, json!(-1_000_000)),
            (FieldType::Point, json!([20_000_000, -15_500_000])),
            (FieldType::Colour, json!(["BU"])),
            (FieldType::Colour, json!(["GN", "YE"])),
            (FieldType::Colour, json!(["DBU"])),
            (FieldType::Colour, json!(["DBU", "WH"])),
            (
                FieldType::Enum {
                    options: vec!["used".into(), "spare".into()],
                },
                json!("spare"),
            ),
            (FieldType::Link { kind: "part".into() }, json!({"copy": "c2"})),
            (FieldType::Slot, json!("n1")),
            (FieldType::Slot, json!("none")),
            (opt(FieldType::Ident), json!("F1")),
            (opt(FieldType::Dec3), json!("2.5")),
            (FieldType::Json, json!({"a": [1, 2], "b": "x"})),
            (FieldType::List(Box::new(FieldType::Text)), json!(["a", "b"])),
        ];
        for (ty, value) in cases {
            let shown = format_with(&Cx, &ty, &value);
            // Json and containers are edited as their whole JSON text, not as their (cut) display text.
            let text = if matches!(ty.inner(), FieldType::Json | FieldType::List(_)) {
                value.to_string()
            } else {
                shown.clone()
            };
            let back = match parse_input(&Cx, &ty, "location", &text) {
                Ok(p) => p.value,
                Err(InputError::Ambiguous { choices, .. }) => choices[0].1.clone(),
                Err(e) => panic!("{} {value} shown as {shown:?}: {e:?}", ty.word()),
            };
            assert_eq!(back, value, "{} shown as {shown:?}", ty.word());
        }
        // An optional value's empty text is absent.
        assert_eq!(parse(opt(FieldType::Ident), "").unwrap(), Value::Null);
    }

    /// A JSON value of no typed field shows in words, never as its JSON; a range reads back, JSON reads in no typed
    /// field.
    #[test]
    fn a_json_value_shows_in_words() {
        let shown = |v: Value| format_with(&Cx, &FieldType::Json, &v);
        for (value, words) in [
            (json!("child"), "child"),
            (json!([100, 199]), "100–199"),
            (json!({"bevel": {}}), "bevel"),
            (json!({"bevel": {"orient": "r90"}}), "bevel orient r90"),
        ] {
            assert_eq!(shown(value), words);
        }
        let range = FieldType::Tuple(vec![FieldType::Int { min: None, max: None }; 2]);
        assert_eq!(parse(range.clone(), "100–199").unwrap(), json!([100, 199]));
        assert_eq!(parse(range.clone(), "100-199").unwrap(), json!([100, 199]));
        assert!(parse(range, "[100, 199]").is_err());
        assert_eq!(
            format_with(&Cx, &FieldType::Point, &json!([137_583_333, 0])),
            "137.58, 0 mm"
        );
    }

    /// A row of two numbers in a project that writes a decimal comma shows it, with a semicolon between them, which
    /// cannot be taken for the mark; its editor reads that row back, and the point's form as well.
    #[test]
    fn a_point_and_a_rectangle_show_the_decimal_comma_and_read_back() {
        struct Comma;
        impl DisplayCx for Comma {
            fn decimal_comma(&self) -> bool {
                true
            }
        }
        let point = json!([112_180_000, 71_970_000]);
        assert_eq!(format_with(&Comma, &FieldType::Point, &point), "112,18; 71,97 mm");
        assert_eq!(parse(FieldType::Point, "112,18; 71,97 mm").unwrap(), point);
        assert_eq!(parse(FieldType::Point, "112.18, 71.97 mm").unwrap(), point);
        let rect = json!([[20_000_000, 15_500_000], [80_000_000, 55_500_000]]);
        let shown = format_with(&Comma, &FieldType::Json, &rect);
        assert_eq!(shown, "20; 15,5 mm · 60 × 40 mm");
        assert_eq!(
            format_with(&Cx, &FieldType::Json, &rect),
            "20, 15.5 mm · 60 × 40 mm"
        );
    }

    #[test]
    fn choices_follow_their_orders() {
        let c = choices(&Cx, &FieldType::Colour, "", "");
        assert_eq!(c.len(), 15);
        assert_eq!(c[0].text.english(), "BK");
        assert_eq!(c[14].text.english(), "DBU");
        let c = choices(&Cx, &FieldType::Colour, "", "b");
        assert!(c.iter().all(|x| x.text.english().to_lowercase().contains('b')));
        assert!(choices(&Cx, &FieldType::Text, "", "").is_empty());
    }

    /// A project that holds Schneider parts, with the libraries' ABB and Schneider parts it does not hold.
    struct LibCx;

    impl ParseCx for LibCx {
        fn company_codes(&self) -> Vec<(String, String)> {
            Vec::new()
        }
        fn part_copies(&self) -> Vec<PartCopyText> {
            Cx.part_copies()
        }
        fn library_parts(&self) -> Vec<PartCopyText> {
            let part = |id: &str, number: &str, manufacturer: &str| PartCopyText {
                id: id.into(),
                number: number.into(),
                manufacturer: manufacturer.into(),
                kind: "device".into(),
                description: String::new(),
            };
            vec![part("l1", "A9F79116", "Schneider"), part("l2", "S201-B16", "ABB")]
        }
        fn slot_nodes(&self, _member: &str) -> Vec<(String, String, Vec<String>)> {
            Vec::new()
        }
    }

    /// The Parts row's choices take the place chooser's order, (maker, part number, copy),
    /// embedded and library parts alike: a library part sorts among the embedded ones, not after them.
    #[test]
    fn the_parts_row_takes_the_choosers_order() {
        let texts: Vec<String> = choices(&LibCx, &part_uses(), "", "")
            .into_iter()
            .map(|c| c.text.english())
            .collect();
        assert_eq!(
            texts,
            [
                "S201-B16 (ABB)",
                "A9F78116 (Schneider)",
                "A9F79116 (Schneider)",
                "A9P52610 (Schneider)",
                "TBD (Schneider)",
                "TBD (Schneider)",
            ]
        );
    }

    fn part_uses() -> FieldType {
        FieldType::List(Box::new(FieldType::Group(vec![
            FieldNode {
                name: "part".into(),
                ty: FieldType::Link { kind: "part".into() },
            },
            FieldNode {
                name: "qty".into(),
                ty: FieldType::Dec3,
            },
        ])))
    }

    /// The minimal part chooser (G-PP run, finding 1): a device's parts are typed by part number, quantity 1, or in
    /// the row's display form; a number no copy has is `UnknownPart`, never serde text; JSON is no part number.
    #[test]
    fn part_uses_are_typed_by_part_number() {
        let ty = part_uses();
        assert!(ty.is_part_uses());
        assert!(!FieldType::List(Box::new(FieldType::Text)).is_part_uses());
        let one = |c: &str, q: &str| json!({ "part": { "copy": c }, "qty": q });
        assert_eq!(parse(ty.clone(), "a9f78116"), Ok(json!([one("c1", "1")])));
        assert_eq!(
            parse(ty.clone(), "A9F78116 (Schneider) \u{d7} 2, A9P52610"),
            Ok(json!([one("c1", "2"), one("c2", "1")]))
        );
        assert_eq!(parse(ty.clone(), "  "), Ok(json!([])));
        assert_eq!(
            parse(ty.clone(), "533356"),
            Err(InputError::UnknownPart("533356".into()))
        );
        assert!(matches!(
            parse(ty.clone(), "A9F78116 \u{d7} 0"),
            Err(InputError::Invalid(_))
        ));
        // JSON is no way to type a part: the text is read as a part number, which no copy has.
        assert!(parse(ty.clone(), r#"[{"part":{"copy":"c9"},"qty":"1"}]"#).is_err());
        // The options: one part use of quantity 1 per copy, filtered by the typed text.
        let c = choices(&Cx, &ty, "parts", "p52");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].text.english(), "A9P52610 (Schneider)");
        assert_eq!(c[0].value, json!([one("c2", "1")]));
    }

    /// Every bare word of a tagged value of every kind (a tag scheme's `child`, a length's `from_part`) is typed back to
    /// itself, in any case and with spaces for its underscores; any other word is refused, never stored.
    #[test]
    fn a_bare_word_of_a_tagged_value_is_read_back_and_any_other_is_refused() {
        let mut fields = 0;
        for kind in catalogue_kinds() {
            for f in field_catalogue(kind.name()).iter().flat_map(|c| c.iter()) {
                let FieldType::Variant(forms) = f.ty.inner() else {
                    continue;
                };
                let bare: Vec<&Form> = forms.iter().filter(|f| f.payload.is_none()).collect();
                if bare.is_empty() {
                    continue;
                }
                fields += 1;
                for form in bare {
                    let typed = form.name.replace('_', " ").to_uppercase();
                    assert_eq!(
                        parse(f.ty.inner().clone(), &typed),
                        Ok(Value::String(form.name.clone())),
                        "{} {}: {typed}",
                        kind.name(),
                        f.path
                    );
                }
                assert!(
                    matches!(
                        parse(f.ty.inner().clone(), "zzz"),
                        Err(InputError::NotOneOf { .. })
                    ),
                    "{} {}",
                    kind.name(),
                    f.path
                );
            }
        }
        assert!(fields > 0);
    }

    /// A form with members is changed to with its members at their defaults, where each has one; a form with a member that
    /// needs a choice (a number, a text) is no form the grid makes.
    #[test]
    fn a_form_with_members_is_made_with_its_members_at_their_defaults() {
        let form = |name: &str, payload| Form {
            name: name.into(),
            payload,
        };
        let enum_of = |words: &[&str]| FieldType::Enum {
            options: words.iter().map(|w| (*w).to_owned()).collect(),
        };
        let member = |name: &str, ty| FieldNode {
            name: name.into(),
            ty,
        };
        let ty = FieldType::Variant(vec![
            form("dot", None),
            form(
                "bevel",
                Some(FieldType::Group(vec![member(
                    "orient",
                    FieldType::Optional(Box::new(enum_of(&["r0", "r90"]))),
                )])),
            ),
            form("hole", Some(FieldType::Group(vec![member("d", FieldType::Nm)]))),
            form("fixing", Some(enum_of(&["m3", "m4"]))),
        ]);
        assert_eq!(ty.formable_forms(), ["dot", "bevel", "fixing"]);
        assert_eq!(ty.form_value("bevel"), Some(json!({"bevel": {}})));
        assert_eq!(ty.form_value("fixing"), Some(json!({"fixing": "m3"})));
        assert_eq!(ty.form_value("hole"), None);
        assert_eq!(parse(ty.clone(), "Bevel"), Ok(json!({"bevel": {}})));
        assert_eq!(parse(ty.clone(), "dot"), Ok(json!("dot")));
        assert!(matches!(parse(ty, "hole"), Err(InputError::NotOneOf { .. })));
    }

    /// A value of one of two types is typed as the first of them that reads it: a technical value is a quantity, else an
    /// identifier; a text neither reads is refused.
    #[test]
    fn a_value_of_two_types_is_typed_as_the_first_reading_that_takes_it() {
        let ty = FieldType::Either(vec![FieldType::Quantity, FieldType::Ident]);
        assert_eq!(parse(ty.clone(), "25 A"), Ok(json!({"value": "25", "unit": "A"})));
        assert_eq!(parse(ty.clone(), "C"), Ok(json!("C")));
        assert!(matches!(parse(ty, "  "), Err(InputError::Invalid(_))));
    }

    /// Whether a row of the grid edits the field `node` of `catalogue` (`kind`), else the place that sets it is named:
    /// the row offers Edit (an editor of words, a typed reader of its own, a dialog), or it is a heading over member rows
    /// each of which edits its member and, while it can be absent and no one member makes it, its heading names the place
    /// that does; or it is read-only with a reason that names that place. `Err` says which field fails and why.
    fn edited_or_placed(kind: &str, catalogue: &[FieldSpec], node: &FieldSpec) -> Result<(), String> {
        let places = place_reasons();
        let names_a_place = |t: &crate::Text| places.iter().any(|p| p.key() == t.key());
        let fail = |why: &str| {
            Err(format!(
                "{kind} {}: {why} ({:?}, {:?})",
                node.path, node.ty, node.route
            ))
        };
        match &node.route {
            EditRoute::ReadOnly(FieldReadOnly::Narrowed { why }) if names_a_place(why) => return Ok(()),
            EditRoute::ReadOnly(FieldReadOnly::Command {
                action: Some(place), ..
            }) if names_a_place(place) => return Ok(()),
            EditRoute::ReadOnly(FieldReadOnly::OnSave) => return Ok(()),
            EditRoute::ReadOnly(_) => return fail("read-only without a place"),
            _ if edit_offered(kind, &node.path, &node.ty, &node.route) => return Ok(()),
            _ => {}
        }
        let FieldType::Group(members) = node.ty.inner() else {
            return fail("no row edits it and no place is named");
        };
        // A group that says another kind of thing (a device's strip) has no row while it is not there.
        if node.ty.is_optional()
            && !another_kind_of_thing(kind, &node.path)
            && !made_by_a_member(kind, &node.path, &node.ty)
            && absent_place(kind, &node.path).is_none()
        {
            return fail("not there, no one member makes it and its heading names no place");
        }
        for member in members {
            let path = format!("{}.{}", node.path, segment(&member.name));
            let Some(child) = catalogue.iter().find(|f| f.path == path) else {
                return fail(&format!("its member {path} has no row"));
            };
            edited_or_placed(kind, catalogue, child)?;
        }
        Ok(())
    }

    /// Every field that a command of the grid's routes takes, of every kind (`fields.set`'s `SETTABLE`, the members of
    /// `project.settings.set`), is edited by a row of the grid (an editor of words, a typed reader, a dialog, or member rows
    /// that each edit a member) or names the place that sets it: no settable field leaves the grid silently. A list of
    /// records, a reference or a value no words type that the grid has no row for names its place (the script command
    /// where the window has none yet).
    #[test]
    fn every_settable_field_is_edited_in_words_or_names_where_it_is_set() {
        let mut settable = 0;
        let mut failed = Vec::new();
        for kind in catalogue_kinds().map(|k| k.name()) {
            let catalogue = field_catalogue(kind).expect("a catalogue");
            // The roots of the routes: the node at the path the command sets.
            let fields_set = SETTABLE
                .iter()
                .find(|(k, _)| k.kind().name() == kind)
                .map_or(&[][..], |(_, paths)| *paths);
            for node in catalogue.iter() {
                let root = fields_set.contains(&node.path.as_str())
                    || match &node.route {
                        EditRoute::SettingsMember { member } => {
                            node.path == format!("settings.{member}")
                                || member
                                    .strip_prefix(ew_commands::commands::WORKSHOP_PREFIX)
                                    .is_some_and(|m| node.path == format!("settings.workshop.{m}"))
                        }
                        EditRoute::SupplyMember { path } => node.path == format!("supply.{path}"),
                        _ => false,
                    };
                if !root {
                    continue;
                }
                settable += 1;
                if let Err(why) = edited_or_placed(kind, &catalogue, node) {
                    failed.push(why);
                }
            }
        }
        assert!(failed.is_empty(), "{}", failed.join("\n"));
        assert!(settable > 0);
        let places = place_reasons();
        let names_a_place = |t: &crate::Text| places.iter().any(|p| p.key() == t.key());
        for (kind, paths) in SETTABLE {
            let name = kind.kind().name();
            let catalogue = field_catalogue(name).expect("a catalogue");
            for path in *paths {
                let node = catalogue
                    .iter()
                    .find(|f| f.path == *path)
                    .unwrap_or_else(|| panic!("{name} {path}: no catalogue node"));
                // Every form of such a field is made in the grid (with its members at their defaults, or typed as its word
                // and a plain member, or by the field's typed reader) or its refusal names the place that makes it.
                if let (FieldType::Variant(forms), EditRoute::FieldsSet { .. }) =
                    (node.ty.inner(), &node.route)
                {
                    for form in forms {
                        let made = node.ty.form_value(&form.name).is_some()
                            || form
                                .payload
                                .as_ref()
                                .is_some_and(|p| !matches!(p, FieldType::Group(_)) && p.has_words_reader())
                            || typed_reader(name, path)
                            || form_place(name, path, &form.name).is_some_and(|t| names_a_place(&t));
                        assert!(made, "{name} {path}: the form {} is made nowhere", form.name);
                    }
                }
            }
        }
    }

    /// A member set and cleared again leaves the settable value as it was before the set, for every optional group a
    /// member makes, of every kind: the group is taken away with its last member, never left as `{}` (a party's address).
    #[test]
    fn a_member_set_and_cleared_leaves_the_value_as_before() {
        use crate::output::table_edit::{Seg, compose_row, segments};
        /// The value of the member down to the group's parent, each level with a member of its own that stays.
        fn base(segs: &[Seg]) -> Value {
            match segs.split_first() {
                None => json!({"stays": 1}),
                Some((Seg::Member(m), rest)) => {
                    let mut level = json!({"stays": 1});
                    level[m.as_str()] = base(rest);
                    level
                }
                Some((Seg::Index(_), rest)) => json!([base(rest)]),
            }
        }
        let mut walked = 0;
        for kind in catalogue_kinds().map(|k| k.name()) {
            for group in field_catalogue(kind).expect("a catalogue").iter() {
                let (FieldType::Group(members), EditRoute::FieldsSet { path: member, .. }) =
                    (group.ty.inner(), &group.route)
                else {
                    continue;
                };
                if !group.ty.is_optional() || !made_by_a_member(kind, &group.path, &group.ty) {
                    continue;
                }
                let at = group.path.replace("[]", "[0]");
                let row = format!("{at}.{}", segment(&members[0].name));
                let before = (at != *member).then(|| {
                    let below = &at[member.len()..];
                    let segs = segments(below);
                    base(&segs[..segs.len() - 1])
                });
                let set = compose_row(kind, member, &row, before.as_ref(), &json!(true)).expect("set");
                let cleared = compose_row(kind, member, &row, Some(&set), &Value::Null).expect("cleared");
                assert_eq!(
                    Some(cleared).filter(|v| !v.is_null()),
                    before,
                    "{kind} {}",
                    group.path
                );
                walked += 1;
            }
        }
        assert!(walked > 0);
    }

    /// A multi-language field follows the project's language as the page prints it: English when no project language
    /// is set or when the project names a base tag ("en"), and the project's own language when set, with `[+n]` for
    /// the remaining languages.
    #[test]
    fn mltext_field_shows_the_language_the_page_prints() {
        struct LangCx(Option<&'static str>);
        impl DisplayCx for LangCx {
            fn source_language(&self) -> Option<String> {
                self.0.map(str::to_owned)
            }
        }
        let value = json!({"de-DE": "Pumpe", "en-GB": "P1", "nl-NL": "Pomp"});
        assert_eq!(format_with(&LangCx(None), &FieldType::MlText, &value), "P1 [+2]");
        assert_eq!(
            format_with(&LangCx(Some("en")), &FieldType::MlText, &value),
            "P1 [+2]"
        );
        assert_eq!(
            format_with(&LangCx(Some("nl-NL")), &FieldType::MlText, &value),
            "Pomp [+2]"
        );
        assert_eq!(
            format_with(&LangCx(Some("de-DE")), &FieldType::MlText, &value),
            "Pumpe [+2]"
        );
    }
}
