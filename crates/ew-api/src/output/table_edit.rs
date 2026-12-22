// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Table mode's pure rule (doc 16 §7.1, §7.2; moved down from the view model), so that the grid and the table round
//! trip produce the same command for the same cells.
//!
//! **Editable cells**: a column with a route (`NavColumn::route`), on a row with records of the
//! route's kind ([`row_targets`]). Every other cell is read-only with the first reason of: "derived", "generated", "no
//! record of this kind", "edit in the property grid", "not editable in this table" ([`cell_reason_key`]).
//!
//! **Compile**: the gesture's cells in (row display order, column visible order); each valid cell
//! gives a (target, path, value) triple per target. A cell one of whose (target, path) pairs an earlier cell of the
//! gesture sets to a different value is invalid (`"same record as row <n>"`); with the same value it is merged. A leaf
//! below a settable member (`props.colour`) is composed into the member per target from the target's stored member
//! value, as the property grid composes it ([`compose`]). The result is `fields.set` when every target gets the same
//! (kind, member, value), else one `fields.set_many` with one entry per (kind, member, value) in the order of first
//! appearance ([`compile`]).
//!
//! **Texts**: every text an item here returns is a text key, checked by `key!`
//! ([`cell_reason_key`], [`GestureCell::reason_text`], [`GestureKind::word_key`], [`rows_word_key`]); the view model
//! gives the texts under the old names.

use std::collections::{BTreeMap, BTreeSet};

use crate::AnyCommand;
use crate::commands::{DefinePotential, SetFields, SetManyFields};
use serde_json::{Value, json};

use super::navigators::{NavKind, NavNode, NavRole, NavTable, Uuid};
use super::{EditRoute, FieldType, StripCell, field_catalogue};

/// The pseudo-route kind of a strip-editor cell: its cells compile through `Session::strip_edit`, not
/// through `parse_field_input`. The path is `group`, `bridge_part:<strip>:<bridge>` (one key per bridge group, so that
/// two rows of one group setting different parts are a conflict, "same bridge as row `<n>`") or `accessory_part:<index>`.
pub const STRIP_ROUTE: &str = "@strip";

/// The route of a strip-editor cell of `node` in `column`: Group and Bridge part on a terminal row, the
/// accessory's Part on an accessory row; `None` for every other cell.
pub fn strip_route(table: &NavTable, node: &NavNode, column: usize) -> Option<(String, String)> {
    if table.kind != NavKind::Strips {
        return None;
    }
    let c = table.columns.get(column)?;
    let path = match (c.strip_cell?, node.role) {
        (StripCell::Group, NavRole::Terminal) => "group".to_owned(),
        (StripCell::BridgePart, NavRole::Terminal) => {
            let bridge = cell_of(table, node, "bridge");
            if bridge.is_empty() {
                return None;
            }
            format!(
                "bridge_part:{}:{bridge}",
                node.cells.first().map_or("", String::as_str)
            )
        }
        // A row the terminals' parts bring (an End bracket row among them): the part typed is the strip's choice of it,
        // an empty text leaves it off (`StripEdit::Choice`).
        (StripCell::AccessoryPart, NavRole::Accessory) => match derived_of(node) {
            Some(of) => format!("choice:{of}"),
            None => format!("accessory_part:{}", accessory_index(node)?),
        },
        // A terminal whose part has variants.
        // A terminal whose part has variants: its Part cell chooses one.
        (StripCell::AccessoryPart, NavRole::Terminal) if node.facets.iter().any(|(k, _)| k == "variants") => {
            "variant".to_owned()
        }
        _ => return None,
    };
    Some((STRIP_ROUTE.to_owned(), path))
}

/// The index in `Strip.accessories` of an accessory row (its key's last segment `accessory:<index>`).
pub fn accessory_index(node: &NavNode) -> Option<u32> {
    node.key
        .rsplit('/')
        .next()?
        .strip_prefix("accessory:")?
        .parse()
        .ok()
}

/// The accessory copy of a row the strip's terminals' parts bring (its key's last segment `derived:<of>`).
pub fn derived_of(node: &NavNode) -> Option<Uuid> {
    node.key
        .rsplit('/')
        .next()?
        .strip_prefix("derived:")?
        .split(':')
        .next()?
        .parse()
        .ok()
}

/// The text of `node`'s cell in the column `key` (empty when the table has no such column).
fn cell_of<'n>(table: &NavTable, node: &'n NavNode, key: &str) -> &'n str {
    table
        .columns
        .iter()
        .position(|c| c.key == key)
        .and_then(|i| node.cells.get(i))
        .map_or("", String::as_str)
}

/// The strip editor's read-only reasons, as text keys: `Some(None)` for an editable strip-editor cell,
/// `Some(reason)` for an accessory row's other cells, the Pos column, a terminal's Bridge cell (how a bridge is made) and
/// a Bridge part cell of a terminal without a bridge; `None` for every other cell (the rules above apply).
fn strip_reason(table: &NavTable, node: &NavNode, column: usize) -> Option<Option<&'static str>> {
    if table.kind != NavKind::Strips {
        return None;
    }
    let c = table.columns.get(column)?;
    let editable = strip_route(table, node, column).is_some();
    if node.role == NavRole::Accessory {
        // What the terminals' parts bring is theirs but its part: Delete on its row leaves it off the strip.
        if derived_of(node).is_some() && !editable {
            return Some(Some(key!("table-derived-accessory")));
        }
        return Some((!editable).then_some(key!("table-accessory-row")));
    }
    if c.key == "pos" {
        return Some(Some(key!("table-pos-move")));
    }
    // The Bridge cell says how a bridge is made; F2 there over marked rows bridges them.
    if node.role == NavRole::Terminal && c.key == "bridge" {
        return Some(Some(key!("table-bridge-how")));
    }
    if node.role == NavRole::Terminal {
        return match c.strip_cell {
            Some(StripCell::BridgePart) if !editable => Some(Some(key!("table-no-bridge"))),
            Some(StripCell::AccessoryPart) if editable => Some(None),
            Some(StripCell::Group | StripCell::BridgePart) => Some(None),
            _ => None,
        };
    }
    None
}

/// A PLC channel row's Function text cell: its function text is the wired device's, which every gesture of the cell
/// (typing, paste, fill down, clear) sets, as the station view's channel table does (`plc.rack_channel`), not through
/// a route of the row's record. `Some(Some(channel))`
/// for such a cell of a channel something is wired to (its Target cell names it), `Some(None)` for one of a channel
/// nothing is wired to, `None` for every other cell.
pub fn channel_text_cell(table: &NavTable, node: &NavNode, column: usize) -> Option<Option<Uuid>> {
    let on = matches!(table.kind, NavKind::Plc | NavKind::PlcGrid)
        && node.role == NavRole::Channel
        && table.columns.get(column)?.key == "function_text";
    on.then(|| {
        (!cell_of(table, node, "target").is_empty())
            .then(|| node.records.first().copied())
            .flatten()
    })
}

/// A Connections wire row's From end, To end, From marker or To marker cell (doc 13 §4.5, §5.1): the end (0 the From
/// end, 1 the To end), whose treatment or marker the cell sets by hand on the wire's own connection that holds it ([`crate::Session::wire_end`]); `None` for every
/// other cell and for a bridge row.
pub fn wire_end_cell(table: &NavTable, node: &NavNode, column: usize) -> Option<usize> {
    let wire = matches!(
        node.kinds.first().map(String::as_str),
        Some("connection" | "shared")
    );
    if table.kind != NavKind::Connections || !wire {
        return None;
    }
    match table.columns.get(column)?.key.as_str() {
        "from_end" | "from_marker" => Some(0),
        "to_end" | "to_marker" => Some(1),
        _ => None,
    }
}

/// A tube table row's Fitting A or Fitting B cell (doc 11 §7): the end (0 the From end, 1 the To end) whose fitting the
/// cell sets on the line whose end it is ([`crate::Session::tube_end`]); `None` for every other cell.
pub fn tube_end_cell(table: &NavTable, column: usize) -> Option<usize> {
    if table.kind != NavKind::Tubes {
        return None;
    }
    match table.columns.get(column)?.key.as_str() {
        "fitting_a" => Some(0),
        "fitting_b" => Some(1),
        _ => None,
    }
}

/// The records a cell of route (`route_kind`, `path`) sets on a row: a conductor route takes a core row's conductor
/// (the records after its cable), a potential definition route a potential row's record when it is a `potential_def`
/// (not the bond row's, nor a connection point naming the potential), a wire's override the wire's own connection
/// that takes it (a wire row's first record, when its kind is `connection`: one no other wire stands for, so a value
/// never reaches the star's feed arm or the chain's arm another wire shares, doc 13 §2.3), a bridge row's length
/// nothing (a bridge has none, doc 13 §3.1), every other route the row's records; deduplicated, in record order.
pub fn row_targets(node: &NavNode, route_kind: &str, path: &str) -> Vec<Uuid> {
    let first = node.kinds.first().map(String::as_str);
    let picked: Vec<Uuid> = match route_kind {
        "connection" if first == Some("bridge") && path == "overrides.length" => Vec::new(),
        "connection" if matches!(first, Some("connection" | "shared")) && path.starts_with("overrides.") => {
            let own = first == Some("connection");
            node.records.iter().take(usize::from(own)).copied().collect()
        }
        "conductor" if node.role == NavRole::Conductor => node.records.iter().skip(1).copied().collect(),
        "conductor" => Vec::new(),
        // A cable's length is edited on its cable row, not on a core row.
        "device" if node.role == NavRole::Conductor => Vec::new(),
        // A PLC channel row: the channel, then its module device (the Slot column's record).
        "channel" if node.role == NavRole::Channel => node.records.iter().take(1).copied().collect(),
        "device" if node.role == NavRole::Channel => node.records.iter().skip(1).take(1).copied().collect(),
        "potential_def"
            if node.role == NavRole::Potential
                && node.facets.iter().any(|(f, _)| f == "potential")
                && node.kinds.first().is_some_and(|k| k == "potential_def") =>
        {
            node.records.clone()
        }
        "potential_def" => Vec::new(),
        _ => node.records.clone(),
    };
    let mut seen = BTreeSet::new();
    picked.into_iter().filter(|u| seen.insert(*u)).collect()
}

/// Where a cell of a potential known only at connection points defines it (the G-PP triage's row 8, amending):
/// the CP (`NavNode::define_at`, the row's minimum member CP). The definition's name is the one typed in the row's Name
/// cell, never the name on show.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DefineAt {
    /// The function of the CP.
    pub function: Uuid,
    /// The CP index.
    pub idx: u16,
}

/// The paths of a potential definition that a potential without one can be given in table mode: Name, Type and
/// Voltage (the Name cell defines the row; Type and Voltage only with a name in the same gesture).
pub const DEFINING_PATHS: [&str; 3] = ["name", "ptype", "voltage"];

/// Where a cell of route (`kind`, `path`) on `node` defines the row's potential: a Potentials row of a potential
/// known only at connection points (record kind `cp`, with its CP), the `potential_def` route of Name, Type or
/// Voltage. `None` for every other cell (the other definition cells stay read-only with "no record of this
/// kind").
pub fn define_point(node: &NavNode, kind: &str, path: &str) -> Option<DefineAt> {
    if kind != "potential_def"
        || !DEFINING_PATHS.contains(&path)
        || node.role != NavRole::Potential
        || !node.kinds.first().is_some_and(|k| k == "cp")
    {
        return None;
    }
    let (function, idx) = node.define_at?;
    Some(DefineAt { function, idx })
}

/// The typed text of a potential definition cell as the field parser takes it, and the further leaf it sets (the G-PP
/// triage's row 8): Type takes the printed `L+` and `L-` (`l_plus`, `l_minus`); Voltage takes the printed form with
/// its unit and current, `230 V AC`, `24 V DC`, `24VDC`, `24 V` or `24`, whose `AC` or `DC` also sets `env.ac_dc`.
/// Every other route's text is returned as it is.
pub fn potential_input(kind: &str, path: &str, text: &str) -> (String, Option<(String, Value)>) {
    if kind != "potential_def" {
        return (text.to_owned(), None);
    }
    let t = text.trim();
    match path {
        "ptype" => {
            let word = match t {
                "L+" | "l+" => "l_plus",
                "L-" | "l-" | "L\u{2212}" | "l\u{2212}" => "l_minus",
                other => other,
            };
            (word.to_owned(), None)
        }
        "voltage" => {
            let compact: String = t.chars().filter(|c| !c.is_whitespace()).collect();
            let upper = compact.to_ascii_uppercase();
            for (suffix, ac_dc) in [
                ("VAC", Some("ac")),
                ("VDC", Some("dc")),
                ("AC", Some("ac")),
                ("DC", Some("dc")),
                ("V", None),
            ] {
                if upper.len() > suffix.len() && upper.ends_with(suffix) {
                    let number = compact[..compact.len() - suffix.len()].to_owned();
                    let extra = ac_dc.map(|w| ("env.ac_dc".to_owned(), Value::String(w.to_owned())));
                    return (number, extra);
                }
            }
            (t.to_owned(), None)
        }
        _ => (text.to_owned(), None),
    }
}

/// The value type of a route's field, from the catalogue.
pub fn route_type(kind: &str, path: &str) -> Option<FieldType> {
    field_catalogue(kind)?
        .iter()
        .find(|f| f.path == path)
        .map(|f| f.ty.clone())
}

/// The settable member of a route's field (the catalogue's `fields.set` path): `props` for `props.colour`.
pub fn route_member(kind: &str, path: &str) -> Option<String> {
    field_catalogue(kind)?
        .iter()
        .find(|f| f.path == path)
        .and_then(|f| match &f.route {
            EditRoute::FieldsSet { path, .. } => Some(path.clone()),
            _ => None,
        })
}

/// Whether a route is an outgoing identifier (FR-UI-044 rule 2) in the catalogue.
pub fn route_identifier(kind: &str, path: &str) -> bool {
    field_catalogue(kind)
        .and_then(|c| c.iter().find(|f| f.path == path).map(|f| f.identifier))
        .unwrap_or(false)
}

/// Whether a type is a scalar (Text, Ident, MlText, Bool, Int, Dec3, Quantity, Csa, Nm, Colour, Enum, or
/// Optional of one).
pub fn is_scalar(ty: &FieldType) -> bool {
    matches!(
        ty.inner(),
        FieldType::Text
            | FieldType::Ident
            | FieldType::MlText
            | FieldType::Bool
            | FieldType::Int { .. }
            | FieldType::Dec3
            | FieldType::Quantity
            | FieldType::Csa
            | FieldType::Nm
            | FieldType::Colour
            | FieldType::Enum { .. }
    )
}

/// The PLC grid's and the bus navigator's cells whose field is not a scalar but has a typed editor in
/// `Session::parse_field_input`: a channel's address and target, a module's slot, a bus port's address.
const TYPED_PLC: [(&str, &str); 9] = [
    ("channel", "address"),
    ("channel", "target"),
    ("device", "plc_module.slot"),
    ("function", "bus_port.address"),
    // The tube table's tube part and fittings and the Medium table's default tube, a part by its number.
    ("connection", "tube_part"),
    ("medium", "tube_part"),
    ("connection", "fitting_a"),
    ("connection", "fitting_b"),
    // The Actuator table's sensor part, a part by its number.
    ("device", "sensor_part"),
];

/// Why a cell is read-only (in this order), as a text key, `None` for an editable cell: "derived", "generated", "no
/// record of this kind", "edit in the property grid", "not editable in this table", and for a wire end cell of a wire
/// with no connection of its own "shares every connection with another wire" (the view model's `cell_reason`
/// gives the text). A column without a route that is not derived has no command yet (`table-reason-no-command`).
pub fn cell_reason_key(table: &NavTable, node: &NavNode, column: usize) -> Option<&'static str> {
    let c = table.columns.get(column)?;
    if let Some(reason) = strip_reason(table, node, column) {
        return reason;
    }
    if let Some(channel) = channel_text_cell(table, node, column) {
        return channel.is_none().then_some(key!("rack-channel-no-device"));
    }
    // A wire whose every connection another wire stands for as well has none of its own to hold an end set by hand.
    if wire_end_cell(table, node, column).is_some() {
        return (node.kinds.first().map(String::as_str) == Some("shared"))
            .then_some(key!("table-reason-end-shared"));
    }
    if c.derived {
        // An actuator's figure it cannot give says why (doc 11 §5.7 "The window").
        let why = (table.kind == NavKind::Actuators && node.cells.get(column).is_some_and(|t| t == "—"))
            .then(|| {
                crate::output::navigators::AIR_WHY
                    .iter()
                    .find(|(badge, _)| node.badges.iter().any(|b| b == badge))
            })
            .flatten();
        return Some(why.map_or(key!("table-reason-derived"), |(_, k)| *k));
    }
    if table.kind == NavKind::Pages && node.badges.iter().any(|b| b == "generated") {
        return Some(key!("table-reason-generated"));
    }
    let Some((kind, path)) = &c.route else {
        return Some(key!("table-reason-no-command"));
    };
    if row_targets(node, kind, path).is_empty() && define_point(node, kind, path).is_none() {
        return Some(key!("table-no-record"));
    }
    match route_type(kind, path) {
        Some(ty) if is_scalar(&ty) => None,
        // A cable's length source has its typed editor (`parse_field_input`).
        Some(_) if (kind.as_str(), path.as_str()) == ("device", "cable.length") => None,
        // The PLC grid's typed editors.
        Some(_) if TYPED_PLC.contains(&(kind.as_str(), path.as_str())) => None,
        Some(_) => Some(key!("table-reason-property-grid")),
        None => Some(key!("table-reason-no-command")),
    }
}

/// What one cell of a gesture holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CellValue {
    /// The parsed value of the route's field (the leaf's value for a path below its member).
    Valid(Value),
    /// The cell cannot be applied: the reason by key, which the window words where the card is drawn.
    Invalid(crate::Text),
    /// An ambiguous number: its readings (text, value).
    Ambiguous(Vec<(String, Value)>),
}

/// One cell of a gesture.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GestureCell {
    /// The row's key.
    pub row: String,
    /// The row's label.
    pub row_label: String,
    /// The row's 1-based position in display order.
    pub row_number: usize,
    /// The column's key.
    pub column: String,
    /// The column's heading by key, which the window words where the card is drawn.
    pub column_label: crate::Text,
    /// The text that was typed, filled, produced or pasted.
    pub text: String,
    /// The route (kind, path), when the cell is editable.
    pub route: Option<(String, String)>,
    /// The records it sets.
    pub targets: Vec<Uuid>,
    /// The parsed value or why not.
    pub value: CellValue,
    /// The row number of an earlier cell that sets one of its records to a different value.
    pub conflict: Option<usize>,
    /// Dropped from the gesture (`table.drop`).
    pub dropped: bool,
    /// Where the cell defines a potential known only at connection points (its targets are empty).
    pub define: Option<DefineAt>,
    /// Further leaves of the same records that the text sets beside the route's (Voltage's `env.ac_dc`).
    pub extra: Vec<(String, Value)>,
    /// A defining cell in a gesture with cells of another row or of a defined record (one `potential.define` per
    /// gesture).
    pub define_clash: bool,
    /// A defining Type or Voltage cell whose row gets no name in the gesture ("Name the
    /// potential first").
    pub define_unnamed: bool,
}

impl GestureCell {
    /// Whether the cell keeps Apply from going (invalid, ambiguous or a conflict) and is not dropped.
    pub fn blocking(&self) -> bool {
        !self.dropped
            && (self.conflict.is_some()
                || self.define_clash
                || self.define_unnamed
                || !matches!(self.value, CellValue::Valid(_)))
    }

    /// The reason a blocking cell is invalid (`None` for an ambiguous one and an applicable one): a text key with its
    /// arguments, or the text an invalid value carries (the view model's `reason` words it).
    pub fn reason_text(&self) -> Option<CellText> {
        if let Some(n) = self.conflict {
            // Two rows of one bridge group with different parts.
            let key = if self
                .route
                .as_ref()
                .is_some_and(|(k, p)| k == STRIP_ROUTE && p.starts_with("bridge_part:"))
            {
                key!("table-same-bridge")
            } else {
                key!("table-same-record")
            };
            return Some(CellText::Key(key, vec![n.to_string()]));
        }
        if self.define_clash {
            return Some(CellText::Key(key!("table-define-alone"), Vec::new()));
        }
        if self.define_unnamed {
            return Some(CellText::Key(key!("table-define-name-first"), Vec::new()));
        }
        match &self.value {
            CellValue::Invalid(r) => Some(CellText::Text(r.clone())),
            _ => None,
        }
    }
}

/// A text a moved item hands a front-end (text keys, never English).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CellText {
    /// A text key and its arguments, in its placeholders' order (`{0}`, …).
    Key(&'static str, Vec<String>),
    /// A text given with the cell (a parser's reason), by key.
    Text(crate::Text),
}

/// What a gesture is (its word in the card's title).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GestureKind {
    /// One cell or a column over the marked rows, typed (`table.commit`, `table.set`).
    Edit,
    /// Fill down (Ctrl+D).
    FillDown,
    /// Pattern fill (Ctrl+Shift+D).
    PatternFill,
    /// Paste from Excel (Ctrl+V).
    Paste,
    /// Clear (Delete).
    Clear,
}

impl GestureKind {
    /// The text key of the word of the card's title (`paste`, `fill down`).
    pub fn word_key(self) -> &'static str {
        match self {
            GestureKind::Edit => key!("table-gesture-edit"),
            GestureKind::FillDown => key!("table-gesture-fill-down"),
            GestureKind::PatternFill => key!("table-gesture-pattern-fill"),
            GestureKind::Paste => key!("table-gesture-paste"),
            GestureKind::Clear => key!("table-gesture-clear"),
        }
    }
}

/// One gesture of table mode: its cells, in (row display order, column visible order).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Gesture {
    /// What it is.
    pub kind: GestureKind,
    /// The navigator.
    pub nav: NavKind,
    /// The cells.
    pub cells: Vec<GestureCell>,
    /// Pasted header labels that matched no column on show (listed on the card).
    pub ignored: Vec<String>,
}

impl Gesture {
    /// The cells that keep Apply from going.
    pub fn blocking(&self) -> usize {
        self.cells.iter().filter(|c| c.blocking()).count()
    }

    /// The headings of the columns it sets, each once, in order.
    pub fn column_labels(&self) -> Vec<&crate::Text> {
        let mut out: Vec<&crate::Text> = Vec::new();
        for c in self.cells.iter().filter(|c| !c.dropped) {
            if !out.contains(&&c.column_label) {
                out.push(&c.column_label);
            }
        }
        out
    }

    /// The number of rows it touches.
    pub fn rows(&self) -> usize {
        let rows: BTreeSet<&str> = self
            .cells
            .iter()
            .filter(|c| !c.dropped)
            .map(|c| c.row.as_str())
            .collect();
        rows.len()
    }

    /// The number of cells it sets (the dropped ones left out).
    pub fn live_cells(&self) -> usize {
        self.cells.iter().filter(|c| !c.dropped).count()
    }
}

/// The command a gesture compiles to.
#[derive(Clone, PartialEq, Debug)]
pub struct Compiled {
    /// `fields.set`, `fields.set_many` or `potential.define`, its members the cells' values as JSON (a cell's text
    /// read by its route's type; `fields.set` carries a path and a value of any record kind by design).
    pub command: AnyCommand,
    /// The number of targets over every entry.
    pub targets: usize,
    /// Whether an identifier route sets more than one target (FR-UI-044 rule 2).
    pub identifier: bool,
}

/// What composing a leaf needs about one target: the stored value of its settable member, and the language a field of
/// it opens on ([`opened_language`]; a language object's text is replaced in that language).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct MemberBase {
    /// The member's stored value (`None`: absent).
    pub value: Option<Value>,
    /// The language a one-language field of the value opens on and writes (`en` when the project names none).
    pub language: String,
}

/// The language a one-language field of the multi-language text `object` opens on, and so the one a text typed in it
/// writes (FT-2515): the one the window shows the text in, as the project's pages print it in its `source` language
/// ([`ew_derive::printed_tag`]: that language, else one of its language, `nl-NL` for `nl`; else English; else the
/// text's first), so that a project that names no language opens on the English its pages and lists show; the source
/// language, else `en`, for an empty object.
pub fn opened_language(object: &serde_json::Map<String, Value>, source: Option<&str>) -> String {
    let lang = source.and_then(|s| s.parse::<ew_mltext::LangTag>().ok());
    let text = serde_json::from_value::<ew_mltext::MlText>(Value::Object(object.clone())).ok();
    text.as_ref()
        .and_then(|t| ew_derive::printed_tag(t, lang.as_ref()))
        .map(ToString::to_string)
        .or_else(|| object.keys().next().cloned())
        .or_else(|| source.map(str::to_owned))
        .unwrap_or_else(|| "en".to_owned())
}

/// The value a target's member gets from a leaf (`path` below `member`) or a whole value (`path == member`), composed
/// onto `base` (the leaf rule): a text typed for a language object replaces the text of the language its field opened
/// on and keeps the others, and an empty text removes that language (the last one, the value). Every place a person
/// types a multi-language text through a one-language field writes through it: the tables' cells, F2 in the lists
/// ([`crate::Session::typed_edit`]) and Properties' rows.
pub fn compose_leaf(
    member: &str,
    path: &str,
    base: &MemberBase,
    leaf: &Value,
    mltext: bool,
) -> Option<Value> {
    if path == member {
        if mltext && let Some(Value::Object(mut object)) = base.value.clone() {
            match leaf {
                Value::String(t) if !t.is_empty() => {
                    object.insert(base.language.clone(), Value::String(t.clone()));
                }
                Value::String(_) | Value::Null => {
                    object.remove(&base.language);
                }
                other => return Some(other.clone()),
            }
            return Some(if object.is_empty() {
                Value::Null
            } else {
                Value::Object(object)
            });
        }
        return Some(leaf.clone());
    }
    compose(member, path, base.value.as_ref(), leaf)
}

/// Marks the same-record conflicts of a gesture, in cell order, over the cells that are not dropped and parse.
pub fn mark_conflicts(gesture: &mut Gesture) {
    // A defining cell compiles to its own `potential.define`: it may share the gesture only with defining cells of
    // its row.
    let live = |c: &GestureCell| !c.dropped && c.route.is_some();
    let define_rows: BTreeSet<String> = gesture
        .cells
        .iter()
        .filter(|c| live(c) && c.define.is_some())
        .map(|c| c.row.clone())
        .collect();
    let others = gesture.cells.iter().any(|c| live(c) && c.define.is_none());
    for cell in &mut gesture.cells {
        cell.define_clash = live(cell) && cell.define.is_some() && (define_rows.len() > 1 || others);
    }
    // A potential is defined under a name the user types; Type, Voltage or `env.ac_dc` typed on
    // a row known only at its CPs, without a Name in the same gesture, refuses ("Name the potential first").
    let sets = |c: &GestureCell| {
        live(c) && c.define.is_some() && matches!(&c.value, CellValue::Valid(v) if !v.is_null())
    };
    let named: BTreeSet<String> = gesture
        .cells
        .iter()
        .filter(|c| sets(c) && c.route.as_ref().is_some_and(|(_, p)| p == "name"))
        .map(|c| c.row.clone())
        .collect();
    for cell in &mut gesture.cells {
        cell.define_unnamed =
            sets(cell) && cell.route.as_ref().is_some_and(|(_, p)| p != "name") && !named.contains(&cell.row);
    }
    // (target, kind, path) -> the first value set on it and that cell's row number.
    let mut seen: BTreeMap<(Uuid, String, String), (Value, usize)> = BTreeMap::new();
    for cell in &mut gesture.cells {
        cell.conflict = None;
        let (CellValue::Valid(v), Some((kind, path)), false) = (&cell.value, &cell.route, cell.dropped)
        else {
            continue;
        };
        let clash = cell.targets.iter().find_map(|t| {
            seen.get(&(*t, kind.clone(), path.clone()))
                .filter(|(val, _)| val != v)
                .map(|(_, row)| *row)
        });
        if clash.is_some() {
            cell.conflict = clash;
            continue;
        }
        for t in &cell.targets {
            seen.entry((*t, kind.clone(), path.clone()))
                .or_insert_with(|| (v.clone(), cell.row_number));
        }
    }
}

/// Compiles the applicable cells of a gesture (after [`mark_conflicts`]) into one command; `base(kind, target,
/// member)` reads a target's stored member for a composed leaf or a language object. `None` when no cell applies.
pub fn compile(gesture: &Gesture, base: &mut dyn FnMut(&str, Uuid, &str) -> MemberBase) -> Option<Compiled> {
    let applicable = |c: &&GestureCell| {
        matches!(c.value, CellValue::Valid(_))
            && c.route.is_some()
            && !c.dropped
            && c.conflict.is_none()
            && !c.define_clash
            && !c.define_unnamed
    };
    let defining: Vec<&GestureCell> = gesture
        .cells
        .iter()
        .filter(applicable)
        .filter(|c| c.define.is_some())
        .collect();
    if !defining.is_empty() {
        return compile_define(&defining);
    }
    // (kind, member, target) -> composed value, in the order of first appearance; `at_of` indexes it.
    let mut values: Vec<((String, String, Uuid), Value)> = Vec::new();
    let mut at_of: BTreeMap<(String, String, Uuid), usize> = BTreeMap::new();
    let mut identifier_routes: BTreeMap<(String, String), BTreeSet<Uuid>> = BTreeMap::new();
    let mut bases: BTreeMap<(String, String, Uuid), MemberBase> = BTreeMap::new();
    for cell in &gesture.cells {
        let (CellValue::Valid(v), Some((kind, path)), false, None) =
            (&cell.value, &cell.route, cell.dropped, cell.conflict)
        else {
            continue;
        };
        // A strip-editor cell compiles through `Session::strip_edit`, in the shell.
        if kind == STRIP_ROUTE {
            continue;
        }
        for (path, v) in std::iter::once((path, v)).chain(cell.extra.iter().map(|(p, x)| (p, x))) {
            let member = route_member(kind, path).unwrap_or_else(|| path.clone());
            let mltext = route_type(kind, path).is_some_and(|t| matches!(t.inner(), FieldType::MlText));
            let leaf = path != &member || mltext;
            if route_identifier(kind, path) {
                identifier_routes
                    .entry((kind.clone(), path.clone()))
                    .or_default()
                    .extend(cell.targets.iter().copied());
            }
            for t in &cell.targets {
                let key = (kind.clone(), member.clone(), *t);
                let at = at_of.get(&key).copied();
                let new = if leaf {
                    // The stored member, read once per target; a second leaf composes onto the first one's result.
                    let stored = match bases.get(&key) {
                        Some(b) => b.clone(),
                        None => {
                            let b = base(kind, *t, &member);
                            bases.insert(key.clone(), b.clone());
                            b
                        }
                    };
                    let b = match at {
                        Some(i) => MemberBase {
                            value: Some(values[i].1.clone()),
                            language: stored.language,
                        },
                        None => stored,
                    };
                    match compose_leaf(&member, path, &b, v, mltext) {
                        Some(x) => x,
                        None => continue,
                    }
                } else {
                    v.clone()
                };
                match at {
                    Some(i) => values[i].1 = new,
                    None => {
                        at_of.insert(key.clone(), values.len());
                        values.push((key, new));
                    }
                }
            }
        }
    }
    if values.is_empty() {
        return None;
    }
    let identifier = identifier_routes.values().any(|s| s.len() > 1);
    let targets = values.len();
    let first = &values[0];
    let same = values
        .iter()
        .all(|((k, m, _), v)| *k == first.0.0 && *m == first.0.1 && *v == first.1);
    if same {
        let ids: Vec<String> = values.iter().map(|((_, _, t), _)| t.to_string()).collect();
        return Some(Compiled {
            command: AnyCommand::named::<SetFields>(
                json!({"kind": first.0.0, "targets": ids, "path": first.0.1, "value": first.1}),
            ),
            targets,
            identifier,
        });
    }
    // One entry per (kind, member, value), its targets in order of appearance; a value is indexed by its JSON text
    // and compared with `==` inside that bucket.
    let mut entries: Vec<(String, String, Value, Vec<String>)> = Vec::new();
    let mut entry_of: BTreeMap<(String, String, String), Vec<usize>> = BTreeMap::new();
    for ((k, m, t), v) in &values {
        let bucket = entry_of.entry((k.clone(), m.clone(), v.to_string())).or_default();
        match bucket.iter().copied().find(|i| entries[*i].2 == *v) {
            Some(i) => entries[i].3.push(t.to_string()),
            None => {
                bucket.push(entries.len());
                entries.push((k.clone(), m.clone(), v.clone(), vec![t.to_string()]));
            }
        }
    }
    let edits: Vec<Value> = entries
        .into_iter()
        .map(|(k, m, v, ts)| json!({"kind": k, "targets": ts, "path": m, "value": v}))
        .collect();
    Some(Compiled {
        command: AnyCommand::named::<SetManyFields>(json!({ "edits": edits })),
        targets,
        identifier,
    })
}

/// The `potential.define` of the defining cells of one row (the G-PP triage's row 8): at the row's CP,
/// with the name typed in the row's Name cell and the Type, Voltage and `env.ac_dc` the cells set; `None` when no
/// cell names it (a clear, or Type and Voltage alone, which [`mark_conflicts`] refuses).
fn compile_define(cells: &[&GestureCell]) -> Option<Compiled> {
    let at = cells[0].define.as_ref()?;
    let mut params = json!({
        "at": {"cp": {"function": at.function.to_string(), "idx": at.idx}},
    });
    let mut named = false;
    for cell in cells {
        let (Some((_, path)), CellValue::Valid(v)) = (&cell.route, &cell.value) else {
            continue;
        };
        for (path, v) in std::iter::once((path, v)).chain(cell.extra.iter().map(|(p, x)| (p, x))) {
            if v.is_null() {
                continue;
            }
            match path.as_str() {
                "name" => {
                    params["name"] = v.clone();
                    named = true;
                }
                "ptype" | "voltage" => params[path.as_str()] = v.clone(),
                "env.ac_dc" => params["env"] = json!({ "ac_dc": v }),
                _ => continue,
            }
        }
    }
    named.then_some(Compiled {
        command: AnyCommand::named::<DefinePotential>(params),
        targets: 1,
        identifier: false,
    })
}
/// The text key of the word of a navigator's table rows, singular for one (`terminal`, `structure nodes`).
pub fn rows_word_key(kind: NavKind, n: usize) -> &'static str {
    let (one, many) = match kind {
        NavKind::Pages => (key!("table-row-pages"), key!("table-rows-pages")),
        NavKind::Devices => (key!("table-row-devices"), key!("table-rows-devices")),
        NavKind::Connections => (key!("table-row-connections"), key!("table-rows-connections")),
        NavKind::Strips => (key!("table-row-strips"), key!("table-rows-strips")),
        NavKind::Cables => (key!("table-row-cables"), key!("table-rows-cables")),
        NavKind::Plc | NavKind::PlcGrid => (key!("table-row-plc"), key!("table-rows-plc")),
        NavKind::Bus => (key!("table-row-bus"), key!("table-rows-bus")),
        NavKind::Fluid | NavKind::Tubes => (key!("table-row-tubes"), key!("table-rows-tubes")),
        NavKind::Media => (key!("table-row-media"), key!("table-rows-media")),
        NavKind::Air => (key!("table-row-air"), key!("table-rows-air")),
        NavKind::Actuators => (key!("table-row-actuators"), key!("table-rows-actuators")),
        NavKind::Potentials => (key!("table-row-potentials"), key!("table-rows-potentials")),
        NavKind::Ips => (key!("table-row-ips"), key!("table-rows-ips")),
        NavKind::Structure => (key!("table-row-structure"), key!("table-rows-structure")),
        NavKind::Parts => (key!("table-row-parts"), key!("table-rows-parts")),
        NavKind::Blocks => (key!("table-row-blocks"), key!("table-rows-blocks")),
        NavKind::Unplaced => (key!("table-row-unplaced"), key!("table-rows-unplaced")),
        NavKind::Macros => (key!("table-row-macros"), key!("table-rows-macros")),
        NavKind::Libraries => (key!("table-row-libraries"), key!("table-rows-libraries")),
        // The Messages pane has no table mode (`navigator.table` fails); its rows are findings.
        NavKind::Messages => (key!("table-row-messages"), key!("table-rows-messages")),
    };
    if n == 1 { one } else { many }
}

/// One segment of a row path below its member.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Seg {
    /// A member name.
    Member(String),
    /// A list index.
    Index(usize),
}

/// The segments of a row path (`[0].qty` → index 0, member `qty`).
pub fn segments(path: &str) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = path.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '.' => {
                if !cur.is_empty() {
                    out.push(Seg::Member(std::mem::take(&mut cur)));
                }
            }
            '[' => {
                if !cur.is_empty() {
                    out.push(Seg::Member(std::mem::take(&mut cur)));
                }
                let mut inner = String::new();
                for d in chars.by_ref() {
                    if d == ']' {
                        break;
                    }
                    inner.push(d);
                }
                match inner.parse::<usize>() {
                    Ok(i) => out.push(Seg::Index(i)),
                    Err(_) => out.push(Seg::Member(inner)),
                }
            }
            other => cur.push(other),
        }
    }
    if !cur.is_empty() {
        out.push(Seg::Member(cur));
    }
    out
}

/// The settable member's new value with the leaf at `row_path` (a path below `member`) replaced by `leaf`:
/// `base` is the member's current value (`None`: absent, starts from an empty object). A `null` leaf removes the
/// member. `None` when the path does not lie below the member or crosses a value that is not an object or list.
pub fn compose(member: &str, row_path: &str, base: Option<&Value>, leaf: &Value) -> Option<Value> {
    if row_path == member {
        return Some(leaf.clone());
    }
    let rest = row_path.strip_prefix(member)?;
    if !(rest.starts_with('.') || rest.starts_with('[')) {
        return None;
    }
    let mut root = base.cloned().unwrap_or_else(|| Value::Object(Default::default()));
    let segs = segments(rest);
    let (last, parents) = segs.split_last()?;
    let mut cur = &mut root;
    for s in parents {
        cur = match s {
            Seg::Member(m) => {
                let obj = cur.as_object_mut()?;
                obj.entry(m.clone())
                    .or_insert_with(|| Value::Object(Default::default()))
            }
            Seg::Index(i) => cur.as_array_mut()?.get_mut(*i)?,
        };
    }
    match last {
        Seg::Member(m) => {
            let obj = cur.as_object_mut()?;
            if leaf.is_null() {
                obj.remove(m);
            } else {
                obj.insert(m.clone(), leaf.clone());
            }
        }
        Seg::Index(i) => *cur.as_array_mut()?.get_mut(*i)? = leaf.clone(),
    }
    Some(root)
}

/// [`compose`] for the row at `row_path` of a record of `kind`: where the `null` leaf leaves an optional group that a
/// member makes with nothing set (a party's address without its last line), the group goes as well, and so on up to the
/// settable member, which is then `null`: the group is not there, as before its member was set. A group that is there
/// with nothing set (a device's strip, a fail-safe module's safety data) stays, and so does a list's item.
pub fn compose_row(
    kind: &str,
    member: &str,
    row_path: &str,
    base: Option<&Value>,
    leaf: &Value,
) -> Option<Value> {
    let mut root = compose(member, row_path, base, leaf)?;
    let Some(catalogue) = field_catalogue(kind).filter(|_| leaf.is_null() && row_path != member) else {
        return Some(root);
    };
    let segs = segments(&row_path[member.len()..]);
    // The groups above the leaf, innermost first; `n` segments below the member name each.
    for n in (0..segs.len()).rev() {
        let path = segs[..n].iter().fold(member.to_owned(), |p, s| match s {
            Seg::Member(m) if m.contains('.') => format!("{p}[{m}]"),
            Seg::Member(m) => format!("{p}.{m}"),
            Seg::Index(i) => format!("{p}[{i}]"),
        });
        let optional = super::fields::spec_of(&catalogue, &path)
            .is_some_and(|f| f.ty.is_optional() && super::fields::made_by_a_member(kind, &f.path, &f.ty));
        let mut at = Some(&root);
        for s in &segs[..n] {
            at = at.and_then(|v| match s {
                Seg::Member(m) => v.get(m),
                Seg::Index(i) => v.get(i),
            });
        }
        if !optional
            || !at
                .and_then(Value::as_object)
                .is_some_and(serde_json::Map::is_empty)
        {
            break;
        }
        let Some((last, parents)) = segs[..n].split_last() else {
            return Some(Value::Null);
        };
        let Seg::Member(name) = last else { break };
        let mut parent = &mut root;
        for s in parents {
            parent = match s {
                Seg::Member(m) => parent.get_mut(m)?,
                Seg::Index(i) => parent.get_mut(*i)?,
            };
        }
        parent.as_object_mut()?.remove(name);
    }
    Some(root)
}
