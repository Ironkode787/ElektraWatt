// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheet's draft (FR-PRT-022). [`Session::part_draft`] reads a held part
//! copy into texts; [`Session::set_draft_field`] checks each field as it is typed; [`Session::part_edit_plan`] builds
//! `part.edit_copy` (the copy written in place) with what the card shows: the
//! field diff, the devices that use the copy and the component BOM rows that change, read from a preview on a fork of
//! the current snapshot.

use std::collections::{BTreeMap, BTreeSet};

use ew_commands::commands::{EditPartCopy, FieldChange, classify_update};
use ew_derive::{FunctionCps, Q};
use ew_ids::{Id, Uuid};
use ew_mltext::{Ident, LangTag, MlText};
use ew_schema::{
    BusSection, BusSystem, Device, Kind, LibCopy, LibDocument, LibRef, MountKind, OrderUnit, Part,
    PartBusPort, PartKind, PortRole, TechVal, TechValue,
};
use serde_json::Value;

use crate::library::ItemQuery;
use crate::output::FieldType;
use crate::part_offers::{kind_word, lib_ref};
use crate::{AnyCommand, Session};

/// The identity fields of a draft in the sheet's order (`parts.field`'s `field`): the declaration's fields of
/// Identity that a person types or chooses ([`ew_derive::part_fields::PART_FIELDS`]); `tech:<key>` names a technical
/// value.
pub fn identity_fields() -> impl Iterator<Item = &'static str> {
    use ew_derive::part_fields::{Entry, Form, Group, PART_FIELDS};
    PART_FIELDS
        .iter()
        .filter(|f| f.group == Group::Identity && matches!(f.entry, Entry::Field | Entry::Form(Form::Maker)))
        .map(|f| f.path)
}

/// The mounting words the Size and mounting section offers, as [`MountKind`] spells them.
pub fn mount_words() -> Vec<String> {
    enum_words::<MountKind>()
}

/// The part kinds in doc 07 §2.5's order, as the `kind` field spells them: the schema's ([`PartKind`]).
pub fn part_kinds() -> Vec<String> {
    enum_words::<PartKind>()
}

/// Parts of the kind `kind` (as the `kind` field spells it) as a heading of many names them
/// (`ew_derive::text::part_kind_plural`); `None` for a word that names no kind.
pub fn part_kind_plural(kind: &str) -> Option<crate::Text> {
    let kind: PartKind = serde_json::from_value(serde_json::Value::String(kind.to_owned())).ok()?;
    Some(ew_derive::text::part_kind_plural(&kind))
}

/// One field's message: what is wrong with the field, as a text the shell renders in its language.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DraftMessage {
    /// The field (`manufacturer`, `tech:rated_current`).
    pub field: String,
    /// The words (`reason-part-no-manufacturer`, `error-part-tech-unit`); a reason a lower crate words keeps its key.
    pub text: crate::Text,
}

/// Why a draft field or the draft cannot be saved.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PartDraftError {
    /// The whole draft: a reason key (`reason-part-unchanged`).
    Refused(&'static str),
    /// One field's message.
    Field(DraftMessage),
    /// A command that saves or previews the edit was rejected, in the command's own keyed words.
    Command(ew_commands::CmdError),
}

/// A pin a change took away ([`PartSheet::set_aside`]): its name, its index where it is known, its row of Connection
/// points and the row of the item opened it stood in.
pub(crate) type SetAside = (String, Option<u16>, Vec<String>, Option<usize>);

/// The sheet's draft: the editable members as texts, their messages, and the read-only members the
/// editor shows.
#[derive(Clone, PartialEq, Debug)]
pub struct PartSheet {
    /// The held copy.
    pub copy: Uuid,
    /// The texts of [`identity_fields`], in that order.
    pub fields: Vec<(&'static str, String)>,
    /// The technical data: (key, value text), in key order.
    pub tech: Vec<(String, String)>,
    /// The declared rows of the sheet ([`ew_derive::part_fields`]): In the cabinet, a wire's, a ferrule's and a
    /// marker's own data, and the other groups' rows.
    pub rows: Vec<crate::part_rows::DraftRow>,
    /// The declared tables: the pins' clamps, the accessories, the variants, the front's holes.
    pub tables: Vec<crate::part_rows::DraftTable>,
    /// The front's imported outline (`mech.front_2d`), drawn instead of its shape: Import outline… sets it, Remove
    /// empties it, Save writes it.
    pub outline: Vec<Vec<ew_units::Pt2>>,
    /// The part's documents (doc 07 §5.15), the files added here held until Save.
    pub documents: Vec<crate::part_documents::DocumentRow>,
    /// The messages of the fields that do not parse, in the order they were found.
    pub messages: Vec<DraftMessage>,
    /// The source library's name of a copy from a library, as a person reads it ([`crate::parts::library_words`]; its
    /// ID when it is not installed); `None` for a project-local copy.
    pub library: Option<crate::Text>,
    /// The copy's version.
    pub version: String,
    /// The template's function names (read-only), texts the window words in its language.
    pub functions: Vec<crate::Text>,
    /// The part's pins (its CP pattern): added to, removed from and renamed while they are the person's to change
    /// ([`PartSheet::pins_from`]).
    pub pins: Vec<crate::part_box::PinRow>,
    /// The device box: its size and where each pin stands on it; `None` for a box drawn by two clicks.
    pub box_: Option<ew_schema::PartBox>,
    /// The pins of the main function's definition, each with the index of the part's pin at its place.
    pub(crate) defined: Vec<(u16, ew_schema::CpDef)>,
    /// Whether a device of the part is drawn as a box: its main function is a black box.
    pub box_part: bool,
    /// The groups the person added from the contents list (doc 07 §5.4), which the sheet shows while they are still
    /// empty: network ports or a PLC section for a device made without them.
    pub added: Vec<ew_derive::part_fields::Group>,
    /// Whether the draft is a new part (`parts.new`): its bus section is edited here, and Save creates the part.
    pub new: bool,
    /// Whether the part is the person's own (a project-local copy, or a copy of My parts): its bus and PLC sections
    /// are edited as a new part's are, and Save corrects the part itself (in place, or as My parts' next version).
    pub own: bool,
    /// The devices of the project that use the held copy.
    pub users: usize,
    /// The bus interfaces (doc 10 §2.6 "The bus section"), one row each; read-only on a held copy.
    pub bus: Vec<BusRow>,
    /// Whether Save also adds a new part to the person's own parts library ("My parts").
    pub to_library: bool,
    /// The decimal mark of who types into the sheet (`true` a comma), which the window sets: a number that reads two
    /// ways to them is refused ([`crate::output::two_readings`]); `None` for a sheet nobody types into.
    pub comma: Option<bool>,
    /// The PLC section of a new part (doc 10 §2.6) as its form's texts; no role: none.
    pub plc: crate::part_plc::PlcRows,
    /// The cable section: a cable part's cores as its form's texts, edited where the PLC section is.
    pub cable: crate::part_cable::CableRows,
    /// A valve terminal's Kind and Solenoids per position as their texts, edited where the PLC section is.
    pub terminal: crate::part_terminal::TerminalRows,
    /// Whether the terminal's PLC data and pins followed its rows in this edit
    /// ([`PartSheet::terminal_follows`]).
    pub(crate) followed_terminal: bool,
    /// The PLC data and the network ports of a bus node that Kind took away, which come back with it.
    pub(crate) node_aside: Option<(crate::part_plc::PlcRows, Vec<BusRow>)>,
    /// The name of the symbol a new part made from the symbol editor is drawn with ("Make a part for this symbol…").
    pub drawn_with: Option<String>,
    /// Per pin of the part's pins, in their order, the edge the drawing gives it where the part names none (doc 12
    /// §8.1): `top` or `bottom` as the first device of the part (by ID) is drawn, empty where no device draws it.
    /// Connections' Wired at shows it in place of an empty choice.
    pub drawn_faces: Vec<String>,
    /// The new part's main template entry: that symbol's function definition, drawn with that symbol.
    pub(crate) drawn_piece: Option<ew_schema::TemplateFn>,
    /// The library and the item the part was opened from (the project's ID for a part only in this project); `None`
    /// for a new part.
    pub source: Option<(Uuid, Uuid)>,
    /// The start a new part began as (doc 07 §5.5), which decides the groups of a device it asks for; `None` for a part
    /// opened.
    pub start: Option<&'static crate::parts::Start>,
    /// The pieces a part drawn with symbols is drawn as (On the schematic), each what it is with its pins.
    pub pieces: Vec<crate::part_pieces::PieceRow>,
    /// A terminal's levels, each with its left and right clamp.
    pub levels: Vec<crate::part_pieces::LevelRow>,
    /// His own bus symbol (doc 10 §2.7) by its library address (`library:<library>:<item>`); empty: the program's,
    /// from the network ports. Make my own from it… sets it, Use the program's symbol again empties it.
    pub bus_symbol: String,
    pub(crate) original: Part,
    /// The part as its texts last read ([`Session::reread`]): what the declaration's conditions ask of (the rows and
    /// groups the sheet shows, [`PartSheet::shows`]) and what Ready for reads, as the person changes the draft.
    pub(crate) read: Part,
    /// Where that part is listed ([`Session::listed_under`]: its own category, else its main function's, from a held
    /// copy or a library): what Listed under proposes.
    pub(crate) listed: Option<ew_schema::CategoryKey>,
    /// The function definitions of that part's pieces ([`Session::part_fndefs`]): what its pneumatic kind, its ports and
    /// its clamps are read from (doc 07 §5.14), so the sheet shows its kind's fields.
    pub fndefs: ew_derive::part_fields::Pieces,
    pub(crate) manufacturer: (LibRef, Vec<Value>),
    /// The names of the pins the PLC form gave when it last read: those it may take back when its channels change
    /// ([`PartSheet::pins_follow_plc`]); every other pin is the person's.
    pub(crate) formed: Vec<String>,
    /// The pins a change took away, each with its index where it is known (a pin of the item opened), and its row of
    /// Connection points (its texts and where it stood when opened): a pin of the same name that comes back takes them
    /// again ([`PartSheet::pins_to_table`]), so a count typed digit by digit ("1" on the way to "16") loses nothing,
    /// on a part saved or never saved.
    pub(crate) set_aside: Vec<SetAside>,
    /// The new pins whose Connection points took the values the pins like them agree on (doc 07 §5.4), which the
    /// table's line names.
    pub taken_over: Vec<String>,
    /// The coil pieces with named pins that went with a valve function (doc 07 §5.14 rule 4), each as its solenoid and
    /// its named pins (`12`, `B1`, `B2`), which On the schematic's line names before Save.
    pub coils_gone: Vec<(String, Vec<String>)>,
    /// The ports the pieces drew when the table Ports last followed them ([`PartSheet::ports_follow`]): a row of one
    /// of them that holds nothing but its port is the sheet's, which goes with its port.
    pub(crate) ports_drawn: Vec<String>,
    /// What the cylinder's type last read (doc 07 §5.14.3 rule 5), from the type it opened with on: a size that holds
    /// it follows the next reading, as one that is empty does. Kept through a type typed letter by letter, which reads
    /// nothing half typed.
    pub(crate) type_read: Option<(u32, u32)>,
    /// Which of a cable's tick Pre-assembled and its Sold by the last change of the other set
    /// ([`Session::keep_tick_and_unit_apart`]).
    pub(crate) followed: Option<crate::part_cable::Followed>,
}

/// The members of a bus interface row, in the form's order (`parts.field`'s `bus.<row>.<member>`): the declaration's
/// members of a network port that the ports' form writes.
pub fn bus_members() -> impl Iterator<Item = &'static str> {
    use ew_derive::part_fields::{Entry, Form, PART_FIELDS};
    PART_FIELDS
        .iter()
        .filter(|f| f.entry == Entry::Form(Form::Ports))
        .filter_map(|f| f.path.strip_prefix("sections.bus.ports[]."))
}

// One bus interface of a draft (`PartBusPort`) as the texts of [`bus_members`]: `bus` and `role` as the file spells
/// them (`profinet`, `device`), `ports` a count or empty, `termination` `on`, `off` or empty (no switch).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct BusRow {
    /// The interface name ("X1", "DP").
    pub interface: String,
    /// The port label of an interface listed port by port ("P1R"), else empty.
    pub port_label: String,
    /// The bus system.
    pub bus: String,
    /// The role.
    pub role: String,
    /// The number of physical ports (sockets), else empty.
    pub ports: String,
    /// The termination switch's state, else empty.
    pub termination: String,
}

impl BusRow {
    /// The text of member `m` of [`bus_members`]; `""` for another.
    pub fn text(&self, m: &str) -> &str {
        match m {
            "interface" => &self.interface,
            "port_label" => &self.port_label,
            "bus" => &self.bus,
            "role" => &self.role,
            "ports" => &self.ports,
            "termination" => &self.termination,
            _ => "",
        }
    }

    fn slot(&mut self, m: &str) -> Option<&mut String> {
        match m {
            "interface" => Some(&mut self.interface),
            "port_label" => Some(&mut self.port_label),
            "bus" => Some(&mut self.bus),
            "role" => Some(&mut self.role),
            "ports" => Some(&mut self.ports),
            "termination" => Some(&mut self.termination),
            _ => None,
        }
    }

    pub(crate) fn of(p: &PartBusPort) -> BusRow {
        BusRow {
            interface: p.interface.as_str().to_owned(),
            port_label: opt_text(p.port_label.as_ref()),
            bus: stored_word(&p.bus),
            role: stored_word(&p.role),
            ports: p.ports.map_or_else(String::new, |n| n.to_string()),
            termination: p.termination.as_ref().map_or_else(String::new, stored_word),
        }
    }
}

/// The most sockets one interface takes in the form (a 52-port switch fits).
pub const MAX_PORTS: u16 = 64;

/// A stored enum value as the file writes it (`profinet`, `device`).
pub(crate) fn stored_word<T: serde::Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(s)) => s,
        _ => String::new(),
    }
}

/// The values a schema enum takes, as the file spells them, in declaration order (the form's choices; the verbatim
/// `Unknown` arm is no choice). Read from the type's JSON schema, so a new variant is offered without a list here.
pub fn enum_words<T: schemars::JsonSchema>() -> Vec<String> {
    let schema = serde_json::to_value(schemars::schema_for!(T)).unwrap_or(Value::Null);
    let consts = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|b| {
                        b.get("const")
                            .or(Some(b))
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut out = consts(&schema["enum"]);
    out.extend(consts(&schema["oneOf"]));
    out
}

/// The bus systems the form offers ([`BusSystem`]'s values).
pub fn bus_words() -> Vec<String> {
    enum_words::<BusSystem>()
}

/// The port roles the form offers ([`PortRole`]'s values).
pub fn role_words() -> Vec<String> {
    enum_words::<PortRole>()
}

/// The check of one bus member's text: the member's message, if it does not parse.
fn check_bus_member(field: &str, m: &str, t: &str) -> Result<(), DraftMessage> {
    let ident = |t: &str| {
        Ident::from_input(t)
            .map(|_| ())
            .map_err(|e| said(field, crate::ident_error_text(&e)))
    };
    match m {
        "interface" if t.is_empty() => Err(message(field, key!("error-part-bus-interface"), &[])),
        "interface" => ident(t),
        "port_label" if t.is_empty() => Ok(()),
        "port_label" => ident(t),
        "bus" => match serde_json::from_value::<BusSystem>(Value::String(t.to_owned())) {
            Ok(BusSystem::Unknown(_)) | Err(_) => Err(message(field, key!("error-part-bus-system"), &[t])),
            Ok(_) => Ok(()),
        },
        "role" => match serde_json::from_value::<PortRole>(Value::String(t.to_owned())) {
            Ok(PortRole::Unknown(_)) | Err(_) => Err(message(field, key!("error-part-bus-role"), &[t])),
            Ok(_) => Ok(()),
        },
        "ports" if t.is_empty() => Ok(()),
        "ports" => match t.parse::<u16>() {
            Ok(n) if (1..=MAX_PORTS).contains(&n) => Ok(()),
            _ => Err(message(
                field,
                key!("error-part-bus-ports"),
                &[t, &MAX_PORTS.to_string()],
            )),
        },
        "termination" => match t {
            "" | "on" | "off" => Ok(()),
            _ => Err(message(field, key!("error-part-bus-termination"), &[t])),
        },
        _ => Ok(()),
    }
}

/// The part's bus section from the draft's rows (checked); `None` without a row.
/// The bus section of the form over the held one (`held`): each port keeps the members the form does not show (its
/// connector, rates, address range, IO-Link data, signal map and unknown members) from the held port of the same
/// interface and port label, and the section its `cable_for` and unknown members.
pub(crate) fn merge_bus(held: Option<&BusSection>, made: Option<BusSection>) -> Option<BusSection> {
    let Some(held) = held else {
        return made;
    };
    let mut made = made.unwrap_or_default();
    for port in &mut made.ports {
        if let Some(old) = held
            .ports
            .iter()
            .find(|o| o.interface == port.interface && o.port_label == port.port_label)
        {
            port.connector.clone_from(&old.connector);
            port.rates.clone_from(&old.rates);
            port.address_range.clone_from(&old.address_range);
            port.iolink.clone_from(&old.iolink);
            port.signals.clone_from(&old.signals);
            port.extra.clone_from(&old.extra);
        }
    }
    made.cable_for.clone_from(&held.cable_for);
    made.extra.clone_from(&held.extra);
    (made != BusSection::default()).then_some(made)
}

pub(crate) fn bus_section(rows: &[BusRow]) -> Result<Option<BusSection>, PartDraftError> {
    if rows.is_empty() {
        return Ok(None);
    }
    let mut ports = Vec::with_capacity(rows.len());
    for (i, r) in rows.iter().enumerate() {
        for m in bus_members() {
            check_bus_member(&format!("bus.{i}.{m}"), m, r.text(m).trim()).map_err(PartDraftError::Field)?;
        }
        let word = |t: &str| Value::String(t.trim().to_owned());
        let opt = |t: &str| (!t.trim().is_empty()).then(|| Ident::from_input(t.trim()).expect("checked"));
        ports.push(PartBusPort {
            interface: Ident::from_input(r.interface.trim()).expect("checked"),
            port_label: opt(&r.port_label),
            bus: serde_json::from_value(word(&r.bus)).expect("checked"),
            role: serde_json::from_value(word(&r.role)).expect("checked"),
            termination: (!r.termination.trim().is_empty())
                .then(|| serde_json::from_value(word(&r.termination)).expect("checked")),
            connector: None,
            rates: Vec::new(),
            address_range: None,
            iolink: None,
            signals: std::collections::BTreeMap::new(),
            ports: r.ports.trim().parse().ok(),
            extra: ew_schema::Extra::new(),
        });
    }
    Ok(Some(BusSection {
        ports,
        ..BusSection::default()
    }))
}

impl PartSheet {
    /// The text of a field of [`identity_fields`], a declared row or table cell (`mech.width`, `accessories[0].qty`),
    /// `tech:<key>` or `bus.<row>.<member>`; `""` for another.
    pub fn text(&self, field: &str) -> &str {
        if let Some(t) = self.row_text(field) {
            return t;
        }
        if let Some(m) = crate::part_plc::plc_field(field) {
            return self.plc.text(m);
        }
        if let Some((m, row)) = crate::part_cable::cable_field(field) {
            return match (m, row) {
                ("core", Some(i)) => self.cable.table.get(i).map_or("", |r| r.core.as_str()),
                ("colour", Some(i)) => self.cable.table.get(i).map_or("", |r| r.colour.as_str()),
                _ => self.cable.text(m),
            };
        }
        if let Some((row, m)) = bus_field(field) {
            return self.bus.get(row).map_or("", |r| r.text(m));
        }
        if let Some(key) = field.strip_prefix("tech:") {
            return self
                .tech
                .iter()
                .find(|(k, _)| k == key)
                .map_or("", |(_, v)| v.as_str());
        }
        self.fields
            .iter()
            .find(|(f, _)| *f == field)
            .map_or("", |(_, v)| v.as_str())
    }

    /// What the part is called as typed so far ([`ew_derive::part_name`]): its type designation, else its number; `None`
    /// before either is.
    pub fn name(&self) -> Option<&str> {
        (["type_designation", "part_number"].into_iter())
            .map(|f| self.text(f).trim())
            .find(|t| !t.is_empty() && *t != ew_schema::PLACEHOLDER_PART_NUMBER)
    }

    /// The message of a field, if it does not parse.
    pub fn message(&self, field: &str) -> Option<&DraftMessage> {
        self.messages.iter().find(|m| m.field == field)
    }

    pub(crate) fn set_text(&mut self, field: &str, text: &str) {
        if let Some(slot) = self.fields.iter_mut().find(|(f, _)| *f == field) {
            slot.1 = text.to_owned();
        }
    }

    pub(crate) fn set_message(&mut self, field: &str, m: Option<DraftMessage>) {
        self.messages.retain(|x| x.field != field);
        if let Some(m) = m {
            self.messages.push(m);
        }
    }

    /// Adds a bus interface row to a new part: the next free interface name `X1`, `X2` …, PROFINET, role device.
    pub fn add_bus_row(&mut self) {
        let interface = (1..)
            .map(|n| format!("X{n}"))
            .find(|x| {
                !self
                    .bus
                    .iter()
                    .any(|r| r.interface.trim().eq_ignore_ascii_case(x))
            })
            .unwrap_or_default();
        self.bus.push(BusRow {
            interface,
            bus: "profinet".to_owned(),
            role: "device".to_owned(),
            ..BusRow::default()
        });
        self.recheck_bus();
    }

    /// After row `row`'s bus system changed: an interface name that is still a proposal (`X<n>`, `DP`, `DP<n>`) follows
    /// the bus, `DP` on PROFIBUS DP and `X<n>` on the others, the next free one; a name the person typed stays. (A
    /// PROFIBUS DP interface is not saved as "X1".)
    fn rename_proposed_interface(&mut self, row: usize) {
        let Some(r) = self.bus.get(row) else {
            return;
        };
        let name = r.interface.trim().to_ascii_uppercase();
        let numbered = |prefix: &str| {
            name.strip_prefix(prefix)
                .is_some_and(|n| n.is_empty() || n.chars().all(|c| c.is_ascii_digit()))
        };
        let proposed = numbered("DP") || (numbered("X") && name.len() > 1);
        if !proposed {
            return;
        }
        let dp = r.bus == "profibus_dp";
        if dp == numbered("DP") {
            return;
        }
        let taken = |x: &str| {
            self.bus
                .iter()
                .enumerate()
                .any(|(i, o)| i != row && o.interface.trim().eq_ignore_ascii_case(x))
        };
        let next = if dp {
            std::iter::once("DP".to_owned())
                .chain((2..).map(|n| format!("DP{n}")))
                .find(|x| !taken(x))
        } else {
            (1..).map(|n| format!("X{n}")).find(|x| !taken(x))
        };
        if let (Some(next), Some(r)) = (next, self.bus.get_mut(row)) {
            r.interface = next;
        }
    }

    /// After a field of the PLC form changed: the pins follow it, and its messages.
    pub(crate) fn plc_changed(&mut self) {
        self.pins_follow_plc();
        self.messages
            .retain(|x| crate::part_plc::plc_field(&x.field).is_none());
        self.messages.extend(crate::part_plc::check_plc(&self.plc));
    }

    /// Removes bus interface row `row` (0-based); `false` when there is none.
    pub fn remove_bus_row(&mut self, row: usize) -> bool {
        if row >= self.bus.len() {
            return false;
        }
        self.bus.remove(row);
        self.recheck_bus();
        true
    }

    /// The messages of every bus member again, after a row came or went (a row's messages follow its index), and the
    /// pairs given twice.
    pub(crate) fn recheck_bus(&mut self) {
        self.messages.retain(|m| bus_field(&m.field).is_none());
        for i in 0..self.bus.len() {
            for m in bus_members() {
                let field = format!("bus.{i}.{m}");
                let text = self.bus[i].text(m).trim().to_owned();
                if let Err(e) = check_bus_member(&field, m, &text) {
                    self.messages.push(e);
                }
            }
        }
        for i in 0..self.bus.len() {
            let key = |r: &BusRow| {
                (
                    r.interface.trim().to_lowercase(),
                    r.port_label.trim().to_lowercase(),
                )
            };
            let twice = self.bus[..i].iter().any(|r| key(r) == key(&self.bus[i]));
            let field = format!("bus.{i}.interface");
            if twice && self.message(&field).is_none() {
                self.messages.push(message(
                    &field,
                    key!("error-part-bus-twice"),
                    &[self.bus[i].interface.trim()],
                ));
            }
        }
    }
}

/// `bus.<row>.<member>` as (row, member).
fn bus_field(field: &str) -> Option<(usize, &'static str)> {
    let rest = field.strip_prefix("bus.")?;
    let (row, m) = rest.split_once('.')?;
    let m = bus_members().find(|x| *x == m)?;
    Some((row.parse().ok()?, m))
}

/// What saving a draft does (the card): the command, the field diff, the devices that use the copy
/// and the component BOM rows that change.
#[derive(Clone, Debug)]
pub struct PartEditPlan {
    /// The `part.edit_copy` command (Bulk: preview and commit it).
    pub command: AnyCommand,
    /// The members that differ.
    pub fields: Vec<FieldChange>,
    /// The class of the change (doc 07 §4.5): major where a pin goes or takes another name, or a piece goes.
    pub class: ew_commands::commands::ChangeClass,
    /// The devices that use the copy (in ID order).
    pub devices: Vec<Id<Device>>,
    /// The component BOM's rows that go, each as its columns ("Qty 1 · Unit pc · Part number SW-8P"), in BOM order;
    /// empty when they pair with the rows that come ([`PartEditPlan::bom_changed`]).
    pub bom_removed: Vec<crate::Text>,
    /// The component BOM's rows that come, as [`PartEditPlan::bom_removed`].
    pub bom_added: Vec<crate::Text>,
    /// As many rows go as come: each pair's columns that differ ("Description: … 8 ports → … 6 ports"), in BOM order.
    pub bom_changed: Vec<crate::Text>,
    /// The sockets a bus line ends at that the correction takes away (`-3K2:P8`, [`lost_sockets`]).
    pub lost: Vec<String>,
    /// The drawn boxes the correction draws anew ([`redrawn_boxes`]).
    pub boxes: Vec<RedrawnBox>,
    /// The devices whose boxes draw none of the pins the correction gives them, with how many ([`undrawn_pins`]).
    pub undrawn: Vec<(Id<Device>, usize)>,
    /// The bus symbols whose sockets the correction changes ([`redrawn_symbols`]).
    pub symbols: Vec<RedrawnSymbol>,
    /// The parts' own bus symbols the correction leaves out of step ([`own_symbol_gaps`]).
    pub own_symbols: Vec<OwnSymbolGap>,
    /// The devices the change draws otherwise, each with what it is drawn as now and then and whether the pages draw
    /// it so (doc 07 §5.11), read from the preview the command makes, in device order.
    pub drawn: Vec<(Id<Device>, crate::part_replace::DrawnChange)>,
    /// Why a device the part draws otherwise is still drawn as before (the command's notices).
    pub kept: Vec<crate::Text>,
    /// The added parts already on the devices that the part no longer names under Goes with it: they stay
    /// ([`crate::part_replace::added_kept`]).
    pub added_kept: Vec<crate::Text>,
    /// What stays of the part where something is attached to a pin the correction takes away
    /// ([`crate::UpdatePlan::stays`]).
    pub stays: Vec<crate::Text>,
    /// The devices whose pins take other names on their pages, with the wires on them and the cross-references that
    /// follow ([`pin_changes`]), read from the preview the command makes, in device order.
    pub pins: Vec<(Id<Device>, PinChange)>,
    /// What the correction does in the cabinet where a device's size or mounting changes, one sentence each, read from
    /// the preview the command makes ([`crate::part_replace::cabinet_changes`]): what moves or leaves its place.
    pub cabinet: Vec<crate::Text>,
    /// Where the rail cannot make room, by how much the part is wider and why (the command's own notice), then each
    /// overlap and each thing past its rail's end that the change leaves, also where nothing moves
    /// ([`crate::ReplacePlan::rail`]): faults the layout check then reports.
    pub rail: Vec<crate::Text>,
    /// Whether something on the layout moves, leaves its place or does not fit.
    pub moves: bool,
    /// Whether a cabinet stays apart from its part's new section (doc 12 §2.8): it keeps the sizes it was set with,
    /// which Save asks first to say.
    pub keeps: bool,
    /// Why the project refuses the correction, found by the preview before anything is done (a pin that goes while a
    /// wire is on it); the lists read from the preview are then empty ([`crate::UpdatePlan::refused`]).
    pub refused: Option<ew_commands::CmdError>,
}

impl PartEditPlan {
    /// Whether Save asks first (doc 07 §5.4): the correction changes what is drawn or connected in the project (a pin
    /// that goes or takes another name, a piece that goes, on a device that uses the part; a box or a symbol drawn
    /// anew; a socket a bus line ends at; something on the layout that moves, leaves or does not fit), or a cabinet
    /// keeps its sizes apart from its part. Else Save does it at once.
    pub fn asks_first(&self) -> bool {
        self.keeps || !self.stays.is_empty() || self.changes_devices()
    }

    /// Whether Save asks only to say what stays (a cabinet its sizes, a piece in use its pins): nothing of the devices changes,
    /// so its question says Save alone, not Save and change.
    pub fn keeps_only(&self) -> bool {
        self.asks_first() && !self.changes_devices()
    }

    /// [`Self::asks_first`] but for a cabinet that keeps its sizes.
    fn changes_devices(&self) -> bool {
        self.refused.is_some()
            || asks_first(
                self.class == ew_commands::commands::ChangeClass::Major && !self.devices.is_empty(),
                self.moves || !self.undrawn.is_empty(),
                (&self.boxes, &self.symbols, &self.own_symbols, &self.lost),
            )
    }
}

/// The one rule of whether Save asks first ([`PartEditPlan::asks_first`], [`crate::UpdatePlan::asks_first`]): a major
/// change on a device that uses the part, something on the layout that moves or that no page draws, or a box, a symbol
/// or a socket it changes.
pub(crate) fn asks_first(
    major_used: bool,
    moves: bool,
    (boxes, symbols, own, lost): (&[RedrawnBox], &[RedrawnSymbol], &[OwnSymbolGap], &[String]),
) -> bool {
    major_used || moves || !boxes.is_empty() || !symbols.is_empty() || !own.is_empty() || !lost.is_empty()
}

/// A drawn box of a device that a part's change draws anew (doc 10 §2.6, FT-2208): its pins follow the part's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RedrawnBox {
    /// The device.
    pub device: Id<Device>,
    /// The folio of the page the box stands on.
    pub folio: String,
    /// Whether it went back along its row to stay inside the page's drawing area.
    pub moved: bool,
}

/// What a part's change does at one device's pins on its pages (doc 07 §5.4, Save's question): the pins that take
/// another name where they stand, the wires on them, which stay connected, and the pages its cross-references follow
/// the new names on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PinChange {
    /// The folios of the pages that draw the pins, in natural order.
    pub folios: Vec<String>,
    /// Each pin that takes another name: its name now and then, in the order of its function's pins.
    pub renamed: Vec<(String, String)>,
    /// The numbers of the wires on those pins that have one, in natural order.
    pub wires: Vec<String>,
    /// How many wires on those pins have no number.
    pub unnumbered: usize,
    /// The folios of the pages whose cross-references at the device read otherwise after it, in natural order.
    pub xrefs: Vec<String>,
}

/// Per device of `devices`, what a change from `before` to `after` does at its pins ([`PinChange`]), read from the
/// preview the change makes: a pin of a function drawn as before that takes another name at its place, and of one drawn
/// anew (the normaliser `part_functions`, its own line) a wired pin whose wire is at a pin of another name after. A
/// device whose pins keep their names is not listed.
pub(crate) fn pin_changes(before: &Q, after: &Q, devices: &[Id<Device>]) -> Vec<(Id<Device>, PinChange)> {
    let folio = |page| {
        (after.table::<ew_schema::Page>().get(page))
            .map(|p| ew_derive::folio_label(p))
            .unwrap_or_default()
    };
    let sorted = |mut v: Vec<String>| {
        v.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
        v.dedup();
        v
    };
    let numbers = after.get::<ew_derive::WireNumbers>(());
    // Where the wires of a function drawn anew went.
    let wired = |f: Id<ew_schema::Function>| -> BTreeSet<(u16, u16)> {
        (after.connections().iter())
            .filter_map(|(id, now)| before.connections().get(id).map(|was| (was, now)))
            .flat_map(|(was, now)| [(&was.a, &now.a), (&was.b, &now.b)])
            .filter_map(|ends| match ends {
                (ew_schema::Endpoint::Cp(g, i), ew_schema::Endpoint::Cp(h, j)) if *g == f && *h == f => {
                    Some((*i, *j))
                }
                _ => None,
            })
            .collect()
    };
    let mut out = Vec::new();
    for d in devices {
        let functions: Vec<Id<ew_schema::Function>> = after.idx().functions_of_device(*d).collect();
        let mut renamed = Vec::new();
        let mut at: BTreeSet<(Id<ew_schema::Function>, u16)> = BTreeSet::new();
        let mut folios = Vec::new();
        for f in &functions {
            let (Some(was), Some(is)) = (before.functions().get(*f), after.functions().get(*f)) else {
                continue;
            };
            let (old, new) = (
                before.get::<ew_derive::FunctionCps>(*f),
                after.get::<ew_derive::FunctionCps>(*f),
            );
            let bare_box = before
                .fndefs()
                .get(was.def)
                .is_some_and(|d| d.item.cps.is_empty());
            let pins: BTreeSet<(u16, u16)> = match (was.def == is.def, bare_box) {
                (true, false) => new.iter().map(|cp| (cp.idx, cp.idx)).collect(),
                // A bare box whose old part named no pins pairs by name: no old pin is renamed when a part's pins
                // arrive (an unwired pin that leaves is dropped, not renamed to a new pin placed at its old spot).
                (true, true) if old.iter().all(|c| c.pin.is_none()) => wired(*f),
                (true, true) => {
                    let mut pairs = wired(*f);
                    for r in after.idx().reps_of_function(*f) {
                        let (Some(rb), Some(ra)) = (before.reps().get(r), after.reps().get(r)) else {
                            continue;
                        };
                        if let (Some(bb), Some(ba)) = (rb.box_.as_ref(), ra.box_.as_ref()) {
                            for cb in &bb.cps {
                                if let Some(ca) = ba.cps.iter().find(|c| c.pos == cb.pos) {
                                    pairs.insert((cb.idx, ca.idx));
                                }
                            }
                        }
                    }
                    pairs
                }
                (false, _) => wired(*f),
            };
            for (i, j) in pins {
                if let Some(o) = old.iter().find(|o| o.idx == i)
                    && let Some(cp) = new.iter().find(|c| c.idx == j)
                    && o.designation != cp.designation
                {
                    renamed.push((o.designation.to_string(), cp.designation.to_string()));
                    at.insert((*f, cp.idx));
                }
            }
            if at.iter().any(|(g, _)| g == f) {
                folios.extend(
                    (after.idx().reps_of_function(*f))
                        .filter_map(|r| after.reps().get(r))
                        .map(|r| folio(r.page)),
                );
            }
        }
        if renamed.is_empty() {
            continue;
        }
        let on =
            |e: &ew_schema::Endpoint| matches!(e, ew_schema::Endpoint::Cp(f, i) if at.contains(&(*f, *i)));
        let (numbered, unnumbered): (Vec<_>, Vec<_>) = (after.connections().iter())
            .filter(|(_, c)| on(&c.a) || on(&c.b))
            .map(|(id, _)| numbers.number(id).map(|n| n.label.clone()))
            .partition(Option::is_some);
        let wires = numbered.into_iter().flatten().collect();
        let idx = after.idx();
        let xrefs = (functions.iter())
            .flat_map(|f| idx.reps_of_function(*f))
            .filter(|r| before.reps().get(*r).is_some())
            .filter(|r| {
                before.get::<ew_derive::XrefTextOf>(*r).text != after.get::<ew_derive::XrefTextOf>(*r).text
            })
            .filter_map(|r| after.reps().get(r).map(|r| folio(r.page)))
            .collect();
        out.push((
            *d,
            PinChange {
                folios: sorted(folios),
                renamed,
                wires: sorted(wires),
                unnumbered: unnumbered.len(),
                xrefs: sorted(xrefs),
            },
        ));
    }
    out
}

/// The boxes that a change from `before` to `after` draws anew: each representation drawn with a box whose box or
/// place differs, by its first function's device, in representation ID order.
pub(crate) fn redrawn_boxes(before: &Q, after: &Q) -> Vec<RedrawnBox> {
    let reps = before.table::<ew_schema::Representation>();
    let functions = after.functions();
    let pages = after.table::<ew_schema::Page>();
    after
        .table::<ew_schema::Representation>()
        .iter()
        .filter_map(|(id, rep)| {
            let old = reps.get(id)?;
            rep.box_.as_ref()?;
            if old.box_ == rep.box_ && old.pos == rep.pos {
                return None;
            }
            Some(RedrawnBox {
                device: functions.get(*rep.functions.first()?)?.device?,
                folio: pages
                    .get(rep.page)
                    .map(|p| ew_derive::folio_label(p))
                    .unwrap_or_default(),
                moved: old.pos != rep.pos,
            })
        })
        .collect()
}

/// Per device of `devices`, how many pins the change from `before` to `after` gives its box-drawn functions that no box
/// draws (a PLC card's, doc 10 §3.6: Draw the rest on pages of their own draws them), each pin by its designation;
/// devices without such a pin are left out.
pub(crate) fn undrawn_pins(before: &Q, after: &Q, devices: &[Id<Device>]) -> Vec<(Id<Device>, usize)> {
    let mut out = Vec::new();
    for d in devices {
        let mut count = 0;
        for f in after.idx().functions_of_device(*d) {
            let boxes: Vec<_> = (after.idx().reps_of_function(f))
                .filter_map(|r| after.reps().get(r))
                .filter_map(|r| r.box_.clone())
                .collect();
            if boxes.is_empty() {
                continue;
            }
            let drawn: BTreeSet<u16> = boxes.iter().flat_map(|b| b.cps.iter().map(|c| c.idx)).collect();
            let old: BTreeSet<String> = (before.get::<ew_derive::FunctionCps>(f).iter())
                .map(|c| c.designation.to_string())
                .collect();
            count += (after.get::<ew_derive::FunctionCps>(f).iter())
                .filter(|c| !drawn.contains(&c.idx) && !old.contains(&c.designation.to_string()))
                .count();
        }
        if count > 0 {
            out.push((*d, count));
        }
    }
    out
}

/// A device's bus symbol that a part's change draws anew (doc 10 §2.7): it is derived from the part, so its sockets
/// follow the part's network ports, and the bus lines at a socket that moved follow it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RedrawnSymbol {
    /// The device.
    pub device: Id<Device>,
    /// The folio of the page the symbol stands on.
    pub folio: String,
    /// The sockets it gains, in words ("X1 P3").
    pub added: Vec<String>,
    /// The sockets it loses, in words.
    pub removed: Vec<String>,
}

/// The bus symbols that a change from `before` to `after` draws anew: each representation drawn with a bus symbol whose
/// sockets differ (one gained, one lost, or one standing elsewhere), by its first function's device, in representation
/// ID order.
pub(crate) fn redrawn_symbols(before: &Q, after: &Q) -> Vec<RedrawnSymbol> {
    // Each socket the representation draws, by its words (its interface, and its port where the interface has
    // several), with its place on the page.
    let sockets = |q: &Q, rep: &ew_schema::Representation| -> Option<BTreeMap<String, ew_units::Pt2>> {
        let (symbol, drawn) = ew_derive::drawn(q, rep)?;
        if !ew_derive::is_bus_symbol(&symbol) {
            return None;
        }
        let interface_of = |cp: u16| {
            symbol
                .cps
                .iter()
                .find(|c| c.idx == cp)
                .and_then(|c| c.interface.clone())
        };
        let mut out = BTreeMap::new();
        let grid = ew_derive::page_grid(q, rep.page);
        let drawn_cps = ew_derive::rep_drawn_cps(&drawn, &symbol);
        for c in &drawn_cps {
            let interface = interface_of(c.symbol_cp)?;
            let several = drawn_cps
                .iter()
                .filter(|d| interface_of(d.symbol_cp).as_ref() == Some(&interface))
                .count()
                > 1;
            let words = match q.get::<FunctionCps>(c.function).iter().find(|p| p.idx == c.idx) {
                Some(p) if several => format!("{} {}", interface.as_str(), p.designation),
                _ => interface.as_str().to_owned(),
            };
            out.insert(words, ew_derive::rep_point(&drawn, grid, c.local)?);
        }
        Some(out)
    };
    let reps = before.table::<ew_schema::Representation>();
    let functions = after.functions();
    let pages = after.table::<ew_schema::Page>();
    after
        .table::<ew_schema::Representation>()
        .iter()
        .filter_map(|(id, rep)| {
            let old = reps.get(id)?;
            let (now, was) = (sockets(after, rep)?, sockets(before, old)?);
            if now == was {
                return None;
            }
            Some(RedrawnSymbol {
                device: functions.get(*rep.functions.first()?)?.device?,
                folio: pages
                    .get(rep.page)
                    .map(|p| ew_derive::folio_label(p))
                    .unwrap_or_default(),
                added: now.keys().filter(|k| !was.contains_key(*k)).cloned().collect(),
                removed: was.keys().filter(|k| !now.contains_key(*k)).cloned().collect(),
            })
        })
        .collect()
}

/// A part's bus symbol of one's own that a change leaves out of step with the part's network ports (doc 10 §2.7): the
/// program never redraws it, so the card says what it lacks and what it has too many.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OwnSymbolGap {
    /// The part's number.
    pub part: String,
    /// The sockets of its ports the symbol does not draw, in words ("X1 P3").
    pub missing: Vec<String>,
    /// The sockets it draws that the ports no longer have, in words.
    pub extra: Vec<String>,
}

/// The parts whose bus symbol of one's own a change from `before` to `after` leaves out of step with their network
/// ports, where it was not so before ([`ew_derive::socket_mismatch`]), in copy ID order.
pub(crate) fn own_symbol_gaps(before: &Q, after: &Q) -> Vec<OwnSymbolGap> {
    let gap = |q: &Q, p: &Part| {
        ew_derive::own_bus_symbol(q, p)
            .map(|s| ew_derive::socket_mismatch(&s.item, p))
            .filter(|(m, e)| !m.is_empty() || !e.is_empty())
    };
    after
        .parts()
        .iter()
        .filter_map(|(id, c)| {
            let (missing, extra) = gap(after, &c.item)?;
            let was = before.parts().get(id).and_then(|b| gap(before, &b.item));
            (was.as_ref() != Some(&(missing.clone(), extra.clone()))).then(|| OwnSymbolGap {
                part: c.item.part_number.to_string(),
                missing,
                extra,
            })
        })
        .collect()
}

/// The message of `field`: the session's text `key` with `args`, values written as they are.
pub(crate) fn message(field: &str, key: &'static str, args: &[&str]) -> DraftMessage {
    said(
        field,
        crate::keyed(key, args.iter().map(|a| crate::TextArg::from(*a)).collect()),
    )
}

/// The message of `field` in words already made: a reason a lower crate words (`ident_error_text`).
pub(crate) fn said(field: &str, text: crate::Text) -> DraftMessage {
    DraftMessage {
        field: field.to_owned(),
        text,
    }
}

/// Why the text of a technical value does not read ([`Session::tech_value`]).
pub(crate) enum TechRefusal {
    /// The value is given in this unit and the text is no value in it.
    NotIn(&'static str),
    /// The text is a number in the unit, too large for any value.
    OutOfRange,
    /// Why the text reads as neither a number with its unit nor a word.
    Unread(crate::Text),
    /// Its number reads two ways to who typed it, in the words that ask which is meant.
    TwoWays(crate::Text),
}

impl TechRefusal {
    /// The refusal of `t` typed for value `key` at its field in Parts: the field names the value.
    pub(crate) fn message(self, key: &str, t: &str) -> DraftMessage {
        let field = format!("tech:{key}");
        match self {
            TechRefusal::NotIn(unit) => message(&field, key!("error-part-tech-unit"), &[t, unit]),
            TechRefusal::OutOfRange => said(&field, text!("refusal-input-out-of-range", t.to_owned())),
            TechRefusal::Unread(why) | TechRefusal::TwoWays(why) => said(&field, why),
        }
    }

    /// The refusal of `t` typed in a device's row in Properties: a wrong unit in the words Parts uses.
    pub(crate) fn text(self, t: &str) -> crate::Text {
        match self {
            TechRefusal::NotIn(unit) => text!("error-part-tech-unit", t.to_owned(), unit),
            TechRefusal::OutOfRange => text!("refusal-input-out-of-range", t.to_owned()),
            TechRefusal::Unread(why) => text!("refusal-tech-value", t.to_owned(), why),
            TechRefusal::TwoWays(why) => why,
        }
    }
}

fn unit_word(u: &OrderUnit) -> String {
    serde_json::to_value(u)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The library address a reference names (`library:<library>:<item>`), as the sheet holds a symbol.
fn symbol_address(r: &LibRef) -> String {
    format!("library:{}:{}", r.library.as_uuid(), r.item.as_uuid())
}

fn opt_text(i: Option<&Ident>) -> String {
    i.map_or_else(String::new, |i| i.as_str().to_owned())
}

/// The text of a technical value: a quantity `4 A`, an identifier verbatim.
pub(crate) fn tech_text(v: &TechVal) -> String {
    match v {
        TechVal::Quantity(_) | TechVal::Unknown(_) => {
            let value = serde_json::to_value(v).unwrap_or(Value::Null);
            crate::output::format_field_value(&FieldType::Quantity, &value)
        }
        TechVal::Ident(i) => i.as_str().to_owned(),
    }
}

impl Session {
    /// The manufacturer copies the project holds: (name, reference), in name order.
    fn held_manufacturers(&self, q: &Q) -> Vec<(String, LibRef)> {
        let mut out: Vec<(String, LibRef)> = q
            .manufacturers()
            .iter()
            .map(|(_, c)| {
                let r = lib_ref(c.library_id.as_uuid(), c.item_id.as_uuid());
                (ew_derive::manufacturer_name(q, &r), r)
            })
            .collect();
        out.sort_by(|a, b| ew_mltext::natural_cmp(&a.0, &b.0));
        out
    }

    /// The manufacturers the editor offers: the project's manufacturer copies, then the catalogue's that the
    /// project does not hold, by name in natural order, each name once.
    pub fn part_manufacturers(&self) -> Vec<String> {
        let q = self.query();
        let mut names: Vec<String> = self.held_manufacturers(&q).into_iter().map(|(n, _)| n).collect();
        for h in self.libraries().search_items(&ItemQuery {
            kinds: vec![Kind::Manufacturer],
            ..ItemQuery::default()
        }) {
            let name = if h.name.is_empty() { h.key } else { h.name };
            if !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
                names.push(name);
            }
        }
        names.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
        names
    }

    /// The draft of a held part copy: its editable members as texts and the read-only ones. A copy of a part that My
    /// parts holds too gives the one of the two that leads ([`Session::library_part_draft`]).
    ///
    /// # Errors
    ///
    /// [`crate::ApiError::NotHeld`] when the project holds no part copy `copy`.
    pub fn part_draft(&self, copy: Uuid) -> Result<PartSheet, crate::ApiError> {
        let q = self.query();
        let c = (q.parts().get(Id::from_uuid(copy))).ok_or(crate::ApiError::NotHeld(copy))?;
        self.library_part_draft(c.library_id.as_uuid(), c.item_id.as_uuid())
    }

    /// The draft of part `item` of library `library` (the symbol editor's Device box for a part…, which lists the
    /// parts the project does not hold too): the copy that leads ([`Session::leading_part`]), a library's document read as
    /// a copy of it would be.
    ///
    /// # Errors
    ///
    /// [`crate::ApiError::NotHeld`] when neither the project nor an installed library holds that part.
    pub fn library_part_draft(&self, library: Uuid, item: Uuid) -> Result<PartSheet, crate::ApiError> {
        let (c, pick) = (self.leading_part(library, item)).ok_or_else(|| {
            crate::ApiError::NotHeld(ew_ids::v5::lib_copy_id::<Part>(library, item).as_uuid())
        })?;
        let mut draft = self.unheld_draft(&self.query(), c);
        draft.functions = self.part_offer_functions(&pick);
        Ok(draft)
    }

    /// The sheet `draft`, with nothing typed on it, read again from the copy that leads now
    /// ([`Session::library_part_draft`]), or from the item's other copy where the project uses that one alone (a Keep in
    /// my parts taken back by Undo, or done again); `None` where it reads as it did.
    pub fn draft_read_again(&self, draft: &PartSheet) -> Option<PartSheet> {
        let (library, item) = draft.source?;
        let used = |id| ew_commands::commands::part_copy_named(self.engine.model(), id);
        let q = self.query();
        let other = if used(ew_ids::Id::from_uuid(draft.copy)) {
            None
        } else {
            (q.parts().iter()).find(|(id, c)| c.item_id.as_uuid() == item && used(*id))
        };
        let library = other.map_or(library, |(_, c)| c.library_id.as_uuid());
        let mut now = self.library_part_draft(library, item).ok()?;
        if now.copy == draft.copy && now.original == draft.original && now.version == draft.version {
            return None;
        }
        self.reread(&mut now);
        Some(now)
    }

    /// The draft of a library's part `c` as the library has it, without the names of its functions; a
    /// manufacturer the project does not hold either is named by its library's record.
    pub(crate) fn unheld_draft(&self, q: &Q, c: LibCopy<Part>) -> PartSheet {
        let copy = c.id.as_uuid();
        let maker = c.item.manufacturer.clone();
        let mut draft = self.draft_of(q, c, copy);
        if draft.text("manufacturer").is_empty()
            && let Ok(LibDocument::Manufacturer(m)) = self.libraries().resolve(&maker)
            && let Some(slot) = draft.fields.iter_mut().find(|(f, _)| *f == "manufacturer")
        {
            slot.1 = ew_derive::printed_text(q, &m.item.name).to_owned();
        }
        draft
    }

    /// The draft of the part copy `c` under the copy ID `copy`, without the names of its functions.
    pub(crate) fn draft_of(&self, q: &Q, c: LibCopy<Part>, copy: Uuid) -> PartSheet {
        let project = q.project().id.as_uuid();
        let lib = c.library_id.as_uuid();
        let p = &c.item;
        // The person's own part: of My parts, or only in this project.
        let own = !matches!(
            self.lives_in(lib, c.item_id.as_uuid()),
            crate::parts::Lives::NotMine { .. }
        );
        let library = (lib != project).then(|| {
            self.library_words(lib)
                .unwrap_or_else(|| crate::Text::bare(lib.to_string()))
        });
        let fields = identity_fields()
            .map(|f| {
                let text = match f {
                    "manufacturer" => ew_derive::manufacturer_name(q, &p.manufacturer),
                    "part_number" => p.part_number.as_str().to_owned(),
                    "type_designation" => opt_text(p.type_designation.as_ref()),
                    "order_number" => opt_text(p.order_number.as_ref()),
                    "gtin" => opt_text(p.gtin.as_ref()),
                    // In the project's language (the window's without a project), else English, never the first.
                    "description" => ew_derive::printed_text(q, &p.description).to_owned(),
                    "kind" => kind_word(&p.kind),
                    "accessory_kind" => p.accessory_kind.as_ref().map(stored_word).unwrap_or_default(),
                    "category" => p.category.as_ref().map_or_else(String::new, |(a, b, c)| {
                        format!("{}/{}/{}", a.as_str(), b.as_str(), c.as_str())
                    }),
                    "unit" => unit_word(&p.unit),
                    _ => String::new(),
                };
                (f, text)
            })
            .collect();
        let tech = p
            .tech_data
            .iter()
            .map(|t| (t.key.as_str().to_owned(), tech_text(&t.value)))
            .collect();
        // The function definition of the part's main function: a copy the project holds, else the library's.
        let main_entry = (p.function_template.iter().find(|t| t.main)).or(p.function_template.first());
        let main_def = main_entry.and_then(|t| {
            q.fndefs()
                .iter()
                .find(|(_, c)| {
                    c.library_id.as_uuid() == t.fndef.library.as_uuid()
                        && c.item_id.as_uuid() == t.fndef.item.as_uuid()
                })
                .map(|(_, c)| c.item.clone())
                .or_else(|| match self.libraries().resolve(&t.fndef) {
                    Ok(LibDocument::Fndef(d)) => Some(d.item),
                    _ => None,
                })
        });
        let (rows, tables) = self.part_rows(q, p);
        let mut sheet = PartSheet {
            source: Some((lib, c.item_id.as_uuid())),
            start: None,
            pieces: crate::part_pieces::pieces_of(p),
            levels: crate::part_pieces::levels_of(p),
            bus_symbol: p.bus_symbol.as_ref().map(symbol_address).unwrap_or_default(),
            copy,
            fields,
            tech,
            rows,
            tables,
            outline: p.mech.as_ref().map(|m| m.front_2d.clone()).unwrap_or_default(),
            documents: crate::part_documents::rows(&p.documents, |sha| self.libraries().document_len(sha)),
            messages: Vec::new(),
            own,
            users: q
                .devices()
                .iter()
                .filter(|(_, d)| d.parts.iter().any(|u| u.part.copy.as_uuid() == copy))
                .count(),
            library,
            version: c.version.clone(),
            functions: Vec::new(),
            pins: crate::part_box::pin_rows(p),
            box_: p.box_.clone(),
            defined: main_entry
                .zip(main_def.as_ref())
                .map(|(t, d)| {
                    let pattern: Vec<u16> = p.cp_pattern.iter().map(|c| c.idx).collect();
                    let pins = t.function_cps(&pattern, Some(d)).into_iter();
                    pins.filter_map(|c| Some((c.pattern, d.cps.iter().find(|x| x.idx == c.idx)?.clone())))
                        .collect()
                })
                .unwrap_or_default(),
            added: Vec::new(),
            box_part: main_def
                .as_ref()
                .is_some_and(|d| d.contact_kind == ew_schema::ContactKind::BlackBox),
            new: false,
            bus: p
                .sections
                .bus
                .as_ref()
                .map(|b| b.ports.iter().map(BusRow::of).collect())
                .unwrap_or_default(),
            to_library: false,
            comma: None,
            plc: p
                .sections
                .plc
                .as_ref()
                .map(crate::part_plc::rows_of)
                .unwrap_or_else(crate::part_plc::PlcRows::new_part),
            cable: crate::part_cable::rows_of_part(p),
            terminal: crate::part_terminal::rows_of(p),
            followed_terminal: false,
            node_aside: None,
            formed: (p.sections.plc.as_ref())
                .map(crate::part_plc::section_pins)
                .unwrap_or_default(),
            set_aside: Vec::new(),
            taken_over: Vec::new(),
            coils_gone: Vec::new(),
            followed: None,
            ports_drawn: Vec::new(),
            type_read: None,
            drawn_with: None,
            drawn_faces: drawn_faces(q, copy, p),
            drawn_piece: None,
            manufacturer: (p.manufacturer.clone(), Vec::new()),
            listed: self.listed_under(q, p),
            fndefs: self.part_fndefs(q, p),
            read: c.item.clone(),
            original: c.item,
        };
        if !sheet.formed.is_empty() {
            sheet.order_pins();
        } else if sheet.terminal.kind == crate::part_terminal::MULTIPIN {
            sheet.formed = (sheet.plug().unwrap_or_default().iter())
                .map(|c| c.designation.as_str().to_owned())
                .collect();
        }
        // The table Ports shows the ports the pieces draw, those with no data as rows of their port alone.
        sheet.ports_follow();
        // Sizes that hold what its type reads follow another type (doc 07 §5.14.3 rule 5).
        sheet.type_read = ew_schema::CylinderData::sizes_of_type(sheet.type_text());
        sheet
    }

    /// The manufacturer named `name`: a held copy (no documents), else a catalogue manufacturer with the documents
    /// the project lacks.
    fn find_manufacturer(&self, q: &Q, name: &str) -> Option<(LibRef, Vec<Value>)> {
        if let Some((_, r)) = self
            .held_manufacturers(q)
            .into_iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
        {
            return Some((r, Vec::new()));
        }
        let hit = self
            .libraries()
            .search_items(&ItemQuery {
                text: name.to_owned(),
                kinds: vec![Kind::Manufacturer],
                ..ItemQuery::default()
            })
            .into_iter()
            .find(|h| h.key.eq_ignore_ascii_case(name) || h.name.eq_ignore_ascii_case(name))?;
        let r = lib_ref(hit.library, hit.item);
        let docs = self.closure_docs(std::slice::from_ref(&r)).ok()?;
        Some((
            r,
            docs.iter()
                .map(|d| serde_json::to_value(d).expect("a library document has a JSON form"))
                .collect(),
        ))
    }

    /// Sets a field of the draft from its text and checks it: the text is kept either way, a field that does not
    /// parse gets its message ([`PartSheet::message`]) and the error. `tech:<key>` sets a technical value (an empty
    /// text removes it): a text that starts with a digit parses by the property grid's quantity rule, any other as an
    /// identifier; a key given twice (up to case) is refused.
    ///
    /// # Errors
    ///
    /// [`PartDraftError::Field`] with the field's message; [`PartDraftError::Refused`] (`error-part-field`) for a
    /// field the editor does not have.
    pub fn set_draft_field(
        &self,
        draft: &mut PartSheet,
        field: &str,
        text: &str,
    ) -> Result<(), PartDraftError> {
        let result = self.set_field(draft, field, text);
        // The table Ports follows the pieces, whatever changed them (a piece, the PLC form that draws a box instead),
        // never when editing a row of Ports itself.
        if !field.starts_with(crate::part_pneumatic::PORTS) {
            draft.ports_follow();
        }
        if result.is_ok() {
            self.keep_tick_and_unit_apart(draft, field);
        }
        result
    }

    /// [`Session::set_draft_field`] but the table Ports.
    fn set_field(&self, draft: &mut PartSheet, field: &str, text: &str) -> Result<(), PartDraftError> {
        // Typed in the window: composed, as the part's file stores it (FT-2543).
        let text = &*ew_mltext::to_nfc(text);
        let t = text.trim();
        if let Some(m) = crate::part_plc::plc_field(field) {
            if !(draft.new || draft.own) {
                return Err(PartDraftError::Refused(key!("reason-part-section-held")));
            }
            let Some(slot) = draft.plc.slot(m) else {
                return Err(PartDraftError::Refused(key!("error-part-field")));
            };
            *slot = text.to_owned();
            draft.plc_changed();
            return match draft.message(field) {
                Some(m) => Err(PartDraftError::Field(m.clone())),
                None => Ok(()),
            };
        }
        if let Some(f) = crate::part_cable::cable_field(field) {
            if !draft.new && !draft.own {
                return Err(PartDraftError::Refused(key!("reason-part-section-held")));
            }
            let found = self.set_cable_field(&mut draft.cable, f, text, &draft.original, draft.comma);
            draft
                .messages
                .retain(|x| crate::part_cable::cable_field(&x.field).is_none());
            draft.messages.extend(found);
            return match draft.message(field) {
                Some(m) => Err(PartDraftError::Field(m.clone())),
                None => Ok(()),
            };
        }
        if let Some((row, m)) = bus_field(field) {
            if !(draft.new || draft.own) {
                return Err(PartDraftError::Refused(key!("reason-part-section-held")));
            }
            let Some(slot) = draft.bus.get_mut(row).and_then(|r| r.slot(m)) else {
                return Err(PartDraftError::Refused(key!("error-part-field")));
            };
            *slot = text.to_owned();
            if m == "bus" {
                draft.rename_proposed_interface(row);
            }
            draft.recheck_bus();
            return match draft.message(field) {
                Some(m) => Err(PartDraftError::Field(m.clone())),
                None => Ok(()),
            };
        }
        // His own bus symbol, by its library address; empty: the program's (doc 10 §2.7).
        if field == "bus_symbol" {
            if !(draft.new || draft.own) {
                return Err(PartDraftError::Refused(key!("reason-part-section-held")));
            }
            let kept = draft.original.bus_symbol.as_ref().map(symbol_address);
            if !t.is_empty() && kept.as_deref() != Some(t) && self.library_symbol_ref(t).is_none() {
                let m = message(field, key!("error-part-bus-symbol"), &[t]);
                draft.set_message(field, Some(m.clone()));
                return Err(PartDraftError::Field(m));
            }
            t.clone_into(&mut draft.bus_symbol);
            draft.set_message(field, None);
            return Ok(());
        }
        if let Some(m) = crate::part_terminal::terminal_field(field) {
            if !(draft.new || draft.own) {
                return Err(PartDraftError::Refused(key!("reason-part-section-held")));
            }
            if let Some(why) = crate::part_terminal::check(m, t) {
                draft.set_message(field, Some(why.clone()));
                return Err(PartDraftError::Field(why));
            }
            draft.set_message(field, None);
            if m == "kind" && draft.terminal.kind != t {
                draft.set_terminal_kind(t);
            } else if m == "solenoids" && draft.terminal.solenoids != t {
                t.clone_into(&mut draft.terminal.solenoids);
                draft.terminal_follows();
            }
            return Ok(());
        }
        if let Some(result) = crate::part_documents::set_field(draft, field, text) {
            return result;
        }
        if let Some(result) = self.set_piece_field(draft, field, text) {
            // A part whose piece makes it a cylinder reads its type (doc 07 §5.14.3 rule 4).
            if result.is_ok() && field.ends_with(".what") {
                self.read_type(draft);
            }
            return result;
        }
        if let Some(result) = self.set_row_text(draft, field, text) {
            if crate::part_terminal::follows(field) && result.is_ok() {
                draft.terminal_follows();
                if let Some(why) = draft.message(field) {
                    return Err(PartDraftError::Field(why.clone()));
                }
            }
            return result;
        }
        let result = if let Some(key) = field.strip_prefix("tech:") {
            self.set_tech(draft, key, text)
        } else {
            if !identity_fields().any(|f| f == field) {
                return Err(PartDraftError::Refused(key!("error-part-field")));
            }
            draft.set_text(field, text);
            let checked = self.check_field(draft, field, t);
            // A cylinder's sizes follow its type (doc 07 §5.14.3 rule 4).
            if checked.is_ok() && matches!(field, "type_designation" | "part_number") {
                self.read_type(draft);
            }
            checked
        };
        match result {
            Ok(()) => {
                draft.set_message(field, None);
                Ok(())
            }
            Err(m) => {
                draft.set_message(field, Some(m.clone()));
                Err(PartDraftError::Field(m))
            }
        }
    }

    fn check_field(&self, draft: &mut PartSheet, field: &str, t: &str) -> Result<(), DraftMessage> {
        let ident = |t: &str| Ident::from_input(t).map_err(|e| said(field, crate::ident_error_text(&e)));
        match field {
            "manufacturer" => {
                if t.is_empty() {
                    return Err(message(field, key!("reason-part-no-manufacturer"), &[]));
                }
                // A new part names any manufacturer: Save finds the record by its name or makes one.
                if draft.new {
                    return ident(t).map(|_| ());
                }
                let q = self.query();
                let current = ew_derive::manufacturer_name(&q, &draft.original.manufacturer);
                draft.manufacturer = if current.eq_ignore_ascii_case(t) {
                    (draft.original.manufacturer.clone(), Vec::new())
                } else {
                    self.find_manufacturer(&q, t)
                        .ok_or_else(|| message(field, key!("error-part-manufacturer"), &[t]))?
                };
                Ok(())
            }
            "part_number" => {
                if t.is_empty() {
                    return Err(message(field, key!("reason-part-no-number"), &[]));
                }
                ident(t).map(|_| ())
            }
            "type_designation" | "order_number" | "gtin" | "description" => {
                if t.is_empty() || field == "description" {
                    Ok(())
                } else {
                    ident(t).map(|_| ())
                }
            }
            "kind" => match serde_json::from_value::<PartKind>(Value::String(t.to_owned())) {
                Ok(PartKind::Unknown(_)) | Err(_) => Err(message(field, key!("error-part-kind"), &[t])),
                Ok(_) => Ok(()),
            },
            // Not said, or one of the four a person adds to a strip at a place of its own.
            "accessory_kind" => {
                if t.is_empty() || crate::output::ACCESSORY_KINDS.contains(&t) {
                    Ok(())
                } else {
                    Err(message(field, key!("error-part-accessory-kind-word"), &[t]))
                }
            }
            "category" => {
                if t.is_empty() {
                    return Ok(());
                }
                let levels: Vec<&str> = t.split('/').map(str::trim).collect();
                if levels.len() != 3
                    || levels
                        .iter()
                        .any(|l| Ident::from_input(l).is_err() || l.is_empty())
                {
                    return Err(message(field, key!("error-part-category"), &[]));
                }
                Ok(())
            }
            "unit" => match t {
                "piece" | "m" | "set" => Ok(()),
                _ => Err(message(field, key!("reason-part-unit"), &[])),
            },
            _ => Ok(()),
        }
    }

    /// Sets technical value `key` to `text` as typed (a space typed before its unit stays) and checks it.
    fn set_tech(&self, draft: &mut PartSheet, key: &str, text: &str) -> Result<(), DraftMessage> {
        let t = text.trim();
        let field = format!("tech:{key}");
        if Ident::from_input(key).is_err() || key.trim().is_empty() || key != key.trim() {
            return Err(message(&field, key!("error-part-tech-key"), &[key]));
        }
        if t.is_empty() {
            draft.tech.retain(|(k, _)| k != key);
            return Ok(());
        }
        if draft
            .tech
            .iter()
            .any(|(k, _)| k != key && k.eq_ignore_ascii_case(key))
        {
            return Err(message(&field, key!("error-part-tech-twice"), &[key]));
        }
        match draft.tech.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => text.clone_into(&mut slot.1),
            None => {
                draft.tech.push((key.to_owned(), text.to_owned()));
                draft.tech.sort_by(|a, b| a.0.cmp(&b.0));
            }
        }
        self.tech_value(key, t, draft.comma)
            .map(|_| ())
            .map_err(|why| why.message(key, t))
    }

    /// Technical value `key` typed as `t`, the one rule of a part's field in Parts and a device's row in Properties
    /// (doc 07 §2.5): a value with a declared unit ([`crate::part_rows::unit_of`]) in that unit
    /// ([`Session::tech_in_unit`]), another a quantity with its unit or an identifier.
    pub(crate) fn tech_value(&self, key: &str, t: &str, comma: Option<bool>) -> Result<TechVal, TechRefusal> {
        let t = t.trim();
        if let Some(why) = comma.and_then(|c| crate::output::two_readings(t, c)) {
            return Err(TechRefusal::TwoWays(why));
        }
        match crate::part_rows::unit_of(&format!("tech:{key}")) {
            Some(unit) => self.tech_in_unit(unit, t, comma),
            None => self.read_tech_value(t, comma).map_err(TechRefusal::Unread),
        }
    }

    /// A technical value without a declared unit as a person types it: a text that starts with a digit a number with
    /// its unit by the property grid's quantity rule (`16 A`, `0.75 mm²`), any other a word (`C`); `Err` with why it
    /// does not read.
    fn read_tech_value(&self, t: &str, comma: Option<bool>) -> Result<TechVal, crate::Text> {
        if t.starts_with(|c: char| c.is_ascii_digit()) {
            let parsed = self.parse_quantity_text(t, comma).map_err(|e| e.why(t))?;
            serde_json::from_value(parsed).map_err(|e| crate::serde_error_text(&e))
        } else {
            Ident::from_input(t)
                .map(TechVal::Ident)
                .map_err(|e| crate::ident_error_text(&e))
        }
    }

    /// A technical value given in `unit` (`W`): its number, with the unit after it or without, and k, M or m before the
    /// unit (7.5 kW is 7500 W, 500 mA is 0.5 A); another unit, or a number the unit cannot hold to the thousandth, is
    /// no value in the unit ([`TechRefusal::NotIn`]), a number too large for any value out of range.
    fn tech_in_unit(&self, unit: &'static str, t: &str, comma: Option<bool>) -> Result<TechVal, TechRefusal> {
        let not_in = || TechRefusal::NotIn(unit);
        let number = t.strip_suffix(unit).unwrap_or(t).trim_end();
        let (number, scale) = match number.char_indices().last() {
            Some((i, 'k')) => (&number[..i], 1_000_i64),
            Some((i, 'M')) => (&number[..i], 1_000_000),
            Some((i, 'm')) => (&number[..i], -1_000),
            _ => (number, 1),
        };
        let number = number.trim();
        if !number.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(not_in());
        }
        if ew_units::Dec3::parse_lenient(number) == Err(ew_units::UnitsError::DecimalOverflow) {
            return Err(TechRefusal::OutOfRange);
        }
        let parsed = self
            .parse_quantity_text(&format!("{number} {unit}"), comma)
            .map_err(|why| match why {
                crate::output::InputError::Ambiguous { .. } => TechRefusal::TwoWays(why.why(t)),
                _ => not_in(),
            })?;
        let mut q: ew_schema::Quantity = serde_json::from_value(parsed).map_err(|_| not_in())?;
        if q.unit.symbol() != unit {
            return Err(not_in());
        }
        q.value.0 = match scale {
            s if s > 0 => q.value.0.checked_mul(s).ok_or(TechRefusal::OutOfRange)?,
            s => {
                let d = -s;
                if q.value.0 % d != 0 {
                    return Err(not_in());
                }
                q.value.0 / d
            }
        };
        Ok(TechVal::Quantity(q))
    }

    /// The draft's part item and the manufacturer documents it needs; the first message of a field that does not
    /// parse is the refusal.
    pub(crate) fn draft_part(&self, draft: &PartSheet) -> Result<(Part, Vec<Value>), PartDraftError> {
        if let Some(m) = draft.messages.first() {
            return Err(PartDraftError::Field(m.clone()));
        }
        // the checks again, so that a draft built by hand cannot bypass them
        let mut check = draft.clone();
        for f in identity_fields() {
            let text = draft.text(f).trim().to_owned();
            self.check_field(&mut check, f, &text)
                .map_err(PartDraftError::Field)?;
        }
        let mut p = draft.original.clone();
        let text = |f: &str| draft.text(f).trim().to_owned();
        let opt = |f: &str| {
            let t = text(f);
            (!t.is_empty()).then(|| Ident::from_input(&t).expect("checked"))
        };
        p.manufacturer = check.manufacturer.0.clone();
        p.part_number = Ident::from_input(&text("part_number")).expect("checked");
        p.type_designation = opt("type_designation");
        p.order_number = opt("order_number");
        p.gtin = opt("gtin");
        let description = text("description");
        if description != ew_derive::printed_text(&self.query(), &p.description) {
            p.description = self.described(&p.description, draft.new, &[(None, &description)]);
        }
        p.kind = serde_json::from_value(Value::String(text("kind"))).expect("checked");
        // Written on an accessory part only; on another kind a value it had is kept, unread (doc 07 §2.5).
        if p.kind == PartKind::Accessory {
            let t = text("accessory_kind");
            p.accessory_kind =
                (!t.is_empty()).then(|| serde_json::from_value(Value::String(t)).expect("checked"));
        }
        p.category = {
            let t = text("category");
            (!t.is_empty()).then(|| {
                let l: Vec<Ident> = t
                    .split('/')
                    .map(|s| Ident::from_input(s.trim()).expect("checked"))
                    .collect();
                (l[0].clone(), l[1].clone(), l[2].clone())
            })
        };
        p.unit = serde_json::from_value(Value::String(text("unit"))).expect("checked");
        let mut docs = check.manufacturer.1;
        docs.extend(self.apply_rows(draft, &mut p)?);
        p.documents = crate::part_documents::documents(&draft.documents, &draft.original.documents)
            .map_err(PartDraftError::Field)?;
        // His own bus symbol as the sheet names it now: the one it had, another of a library (which comes into the
        // project with the part's Save where the project holds the part), or none.
        let named = draft.bus_symbol.trim();
        if draft.original.bus_symbol.as_ref().map(symbol_address).as_deref() != Some(named) {
            p.bus_symbol = if named.is_empty() {
                None
            } else {
                let r = self.library_symbol_ref(named).ok_or_else(|| {
                    PartDraftError::Field(message("bus_symbol", key!("error-part-bus-symbol"), &[named]))
                })?;
                let held = self.query().parts().contains(Id::from_uuid(draft.copy));
                if held {
                    let copies = self.closure_docs(std::slice::from_ref(&r)).map_err(|_| {
                        PartDraftError::Field(message(
                            "bus_symbol",
                            key!("error-part-bus-symbol-library"),
                            &[named],
                        ))
                    })?;
                    docs.extend(copies.iter().filter_map(|d| serde_json::to_value(d).ok()));
                }
                Some(r)
            };
        }
        let mut tech: Vec<TechValue> = Vec::new();
        for (k, v) in &draft.tech {
            let key = Ident::from_input(k).expect("checked");
            let old = draft.original.tech_data.iter().find(|t| t.key == key);
            // A value whose text is unchanged stays as it was held, before it is read: its unknown members, its own
            // unit (20 mA, not 0.02 A), a unit this build does not offer and a form of a newer format.
            if let Some(old) = old.filter(|o| tech_text(&o.value) == v.trim()) {
                tech.push(old.clone());
                continue;
            }
            let value = self
                .tech_value(k, v, draft.comma)
                .map_err(|why| PartDraftError::Field(why.message(k, v.trim())))?;
            match old {
                Some(old) if old.value == value => tech.push(old.clone()),
                _ => tech.push(TechValue {
                    key,
                    value,
                    extra: ew_schema::Extra::new(),
                }),
            }
        }
        p.tech_data = ew_schema::KeyedList::from_vec(tech)
            .map_err(|e| PartDraftError::Field(said("tech", crate::schema_error_text(&e))))?;
        Ok((p, docs))
    }

    /// The description `held` with the texts `written` for it, each in its language or, typed on a sheet, in none (doc 07
    /// §5.5): the one way the description of a part, and of a variant of it, is written. On a `new` part they are all there is, whatever the part it was
    /// made from says. On a saved part a text without a language is written over the one the sheet shows, and the other
    /// languages stay, but for one that is still a starter part's own words, which the person never wrote. Nothing
    /// written, or a held text without a language written again, gives `held`.
    pub(crate) fn described(&self, held: &MlText, new: bool, written: &[(Option<LangTag>, &str)]) -> MlText {
        if written.iter().all(|(_, text)| held.as_neutral() == Some(*text)) {
            return held.clone();
        }
        let mut out = if new { MlText::new() } else { held.clone() };
        let shown = ew_derive::print_language(&self.query());
        let shown = (!new).then(|| held.printed_tag(shown.as_ref())).flatten();
        let tags: Vec<Option<&LangTag>> = written.iter().map(|(l, _)| l.as_ref().or(shown)).collect();
        for (tag, (_, text)) in tags.iter().zip(written) {
            match tag {
                Some(tag) => out.set_lang((*tag).clone(), text),
                None => out.set_neutral(text),
            }
        }
        let others: Vec<LangTag> = (out.languages())
            .filter(|l| !tags.contains(&Some(*l)))
            .cloned()
            .collect();
        if !others.is_empty() {
            let starters = (self.libraries()).documents(crate::library::starter_parts_library(), Kind::Part);
            for tag in others {
                let words = out.get(&tag);
                let a_starters = (starters.iter())
                    .filter_map(|d| match d {
                        LibDocument::Part(c) => Some(&c.item),
                        _ => None,
                    })
                    .flat_map(|p| {
                        std::iter::once(&p.description).chain(p.variants.iter().map(|v| &v.description))
                    })
                    .any(|d| d.get(&tag) == words);
                if a_starters {
                    out.remove_lang(&tag);
                }
            }
        }
        out
    }

    /// `part.edit_copy` of a draft of a part only in this project (its copy written in place), with what stays of the
    /// copy where something is attached to a pin the draft takes away, in words ([`Session::put_over`]).
    ///
    /// # Errors
    ///
    /// [`PartDraftError::Field`] for the first field that does not parse; [`PartDraftError::Refused`] for a part that
    /// is not changed here, and (`reason-part-unchanged`) when the part equals the copy's.
    fn part_edit(&self, draft: &PartSheet) -> Result<(AnyCommand, Vec<crate::Text>), PartDraftError> {
        // A starter part, or a part of a library he cannot write, is never changed: he makes his own from it. A part of
        // My parts changes there, as its next version (`own_parts_save`), never inside the project alone.
        match self.sheet_lives(draft) {
            crate::parts::Lives::NotMine { .. } => {
                return Err(PartDraftError::Refused(key!("reason-part-edit-not-yours")));
            }
            crate::parts::Lives::Mine => {
                return Err(PartDraftError::Refused(key!("reason-part-edit-mine")));
            }
            crate::parts::Lives::OnlyHere | crate::parts::Lives::New => {}
        }
        let (_, copies) = self.draft_part(draft)?;
        let mut part = self.sectioned_item(draft)?;
        if part == draft.original {
            return Err(PartDraftError::Refused(key!("reason-part-unchanged")));
        }
        let mut stays = Vec::new();
        if let Some(held) = self.query().parts().get(Id::from_uuid(draft.copy)) {
            let (laid, lines) =
                self.put_over(&self.query(), held, &part, (crate::part_store::Word::Person, &[]));
            (part, stays) = (laid, lines.stays);
            // Nothing is left of the change but what stays.
            if part == held.item
                && let Some(line) = stays.first()
            {
                return Err(PartDraftError::Field(said("part", line.clone())));
            }
        }
        // The symbols that draw the devices that use it anew, where it draws otherwise now, and any piece definition
        // the project does not hold yet so a device's function can be made on it.
        let mut copies = copies;
        let users: Vec<Uuid> = (self.query().devices().iter())
            .filter(|(_, d)| d.parts.iter().any(|u| u.part.copy.as_uuid() == draft.copy))
            .map(|(id, _)| id.as_uuid())
            .collect();
        for d in (self.drawing_docs(&part, Some(draft.copy), &users).into_iter())
            .chain(self.function_docs(&part))
            .filter_map(|d| serde_json::to_value(d).ok())
        {
            if !copies.contains(&d) {
                copies.push(d);
            }
        }
        let cmd = EditPartCopy {
            copy: Id::from_uuid(draft.copy),
            part: serde_json::to_value(&part).expect("a part has a JSON form"),
            copies,
            redraw: self.box_redraws(draft.copy, &draft.original, &part),
        };
        let command = AnyCommand::of(&cmd)
            .map_err(|_| PartDraftError::Field(said("part", text!("error-part-internal"))))?;
        Ok((command, stays))
    }

    /// The `part.edit_copy` of a draft of a part only in this project with what the card shows: the field diff, the
    /// devices that use the copy and the component BOM rows that change, from a preview of the command on a fork of the
    /// current snapshot.
    ///
    /// # Errors
    ///
    /// [`PartDraftError::Field`] for the first field that does not parse; [`PartDraftError::Refused`] for a part that
    /// is not changed here or equals the copy's. A preview the project refuses gives the plan with
    /// [`PartEditPlan::refused`], so that Save can say it before anything is done.
    pub fn part_edit_plan(&self, draft: &PartSheet) -> Result<PartEditPlan, PartDraftError> {
        let (command, stays) = self.part_edit(draft)?;
        let q = self.query();
        let held = q
            .parts()
            .get(Id::from_uuid(draft.copy))
            .map(|c| (**c).clone())
            .ok_or(PartDraftError::Refused(key!("reason-part-edit-target")))?;
        let mut edited = held.clone();
        let Ok(Some(edit)) = command.parse::<EditPartCopy>() else {
            unreachable!("`part_edit` wrote a part.edit_copy");
        };
        edited.item = serde_json::from_value(edit.part).expect("the draft's part");
        let diff = classify_update(&LibDocument::Part(held.clone()), &LibDocument::Part(edited));
        let (devices, _) = crate::library_ops::where_used(&q, &LibDocument::Part(held.clone()));
        let model = self.world().model.clone();
        let mut engine = ew_commands::Engine::new(
            model,
            ew_commands::EngineOptions {
                prevent: Some(Box::new(crate::ShippedPrevent)),
                ..ew_commands::EngineOptions::default()
            },
        );
        let mut plan = PartEditPlan {
            command: command.clone(),
            fields: diff.fields,
            class: diff.class,
            devices: devices.into_iter().collect(),
            bom_removed: Vec::new(),
            bom_added: Vec::new(),
            bom_changed: Vec::new(),
            lost: Vec::new(),
            boxes: Vec::new(),
            undrawn: Vec::new(),
            symbols: Vec::new(),
            own_symbols: Vec::new(),
            drawn: Vec::new(),
            kept: Vec::new(),
            added_kept: Vec::new(),
            stays,
            pins: Vec::new(),
            cabinet: Vec::new(),
            rail: Vec::new(),
            moves: false,
            keeps: false,
            refused: None,
        };
        let preview = match engine.preview(&command) {
            Ok(preview) => preview,
            Err(e) => {
                plan.refused = Some(e);
                return Ok(plan);
            }
        };
        let after = self.query_over(preview.candidate());
        (plan.bom_removed, plan.bom_added, plan.bom_changed) = bom_changes(&q, &after);
        plan.lost = lost_sockets(&q, &after);
        plan.boxes = redrawn_boxes(&q, &after);
        plan.undrawn = undrawn_pins(&q, &after, &plan.devices);
        plan.symbols = redrawn_symbols(&q, &after);
        plan.own_symbols = own_symbol_gaps(&q, &after);
        (plan.drawn, plan.kept) = self.drawn_changes(&q, &after, &preview, &plan.devices);
        plan.pins = pin_changes(&q, &after, &plan.devices);
        plan.added_kept = crate::part_replace::added_kept(&q, &after, &plan.devices);
        (plan.cabinet, plan.rail, plan.moves, plan.keeps) =
            crate::part_replace::cabinet_changes(&q, &after, &preview.outcome().notices, &plan.devices);
        Ok(plan)
    }
}

/// The sockets that a change from `before` to `after` takes from a bus port while a bus line ends at them (a
/// corrected part with fewer ports): each by its label as `before` prints it (`-3K2:P8`), sorted. The line keeps its
/// end; the update says so.
pub(crate) fn lost_sockets(before: &Q, after: &Q) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, c) in after.connections().iter() {
        if !matches!(c.kind, ew_schema::ConnectionKind::Bus(_)) {
            continue;
        }
        for end in [&c.a, &c.b] {
            let ew_schema::Endpoint::Cp(f, idx) = end else {
                continue;
            };
            let has = |q: &Q| {
                q.get::<ew_derive::FunctionCps>(*f)
                    .iter()
                    .any(|cp| cp.idx == *idx)
            };
            if has(before) && !has(after) {
                out.push(ew_derive::cp_label(before, ew_derive::CpRef::new(*f, *idx)));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The component BOM's rows that a change from `before` to `after` takes away and adds, each as its columns ("Qty 1 ·
/// Unit pc · Part number SW-8P"), and, when as many go as come, instead each pair's columns that differ ("Description:
/// … 8 ports → … 6 ports"): (removed, added, changed), in BOM order, each column under its heading in the reader's
/// language. A running number (the position) is left out: a row that only moved up or down is no change.
pub(crate) fn bom_changes(before: &Q, after: &Q) -> (Vec<crate::Text>, Vec<crate::Text>, Vec<crate::Text>) {
    use ew_l10n::{List, TextArg};
    let ((head_before, before), (head_after, after)) = (
        crate::output::rows::bom_rows(before),
        crate::output::rows::bom_rows(after),
    );
    let header = if head_before.is_empty() {
        head_after
    } else {
        head_before
    };
    let running = |i: usize| {
        [&before, &after]
            .iter()
            .all(|t| (t.iter().enumerate()).all(|(k, r)| r.get(i).is_some_and(|c| *c == (k + 1).to_string())))
    };
    let kept: Vec<usize> = (0..header.len()).filter(|i| !running(*i)).collect();
    let strip = |r: &Vec<String>| -> Vec<String> {
        kept.iter()
            .map(|i| r.get(*i).cloned().unwrap_or_default())
            .collect()
    };
    let (before, after): (Vec<Vec<String>>, Vec<Vec<String>>) = (
        before.iter().map(strip).collect(),
        after.iter().map(strip).collect(),
    );
    let heading = |k: usize| TextArg::Ml(header[kept[k]].clone());
    let joined = |items: Vec<TextArg>, between: crate::Text| {
        crate::Text::bare(TextArg::List(List::new(items, between.clone(), between)))
    };
    let before_rows: Vec<&Vec<String>> = before.iter().filter(|r| !after.contains(r)).collect();
    let after_rows: Vec<&Vec<String>> = after.iter().filter(|r| !before.contains(r)).collect();
    // A row as its columns: each cell after its column's heading ("Part number SW-8P").
    let words = |r: &Vec<String>| -> crate::Text {
        let cells = (r.iter().enumerate())
            .filter(|(_, c)| !c.trim().is_empty())
            .map(|(k, c)| TextArg::Text(text!("part-bom-cell", heading(k), c.clone())))
            .collect();
        joined(cells, text!("part-bom-between"))
    };
    // Rows that go and come in pairs are one row changed: its columns that differ ("Description: … → …").
    if before_rows.len() == after_rows.len() {
        let changed = (before_rows.iter().zip(&after_rows))
            .map(|(a, b)| {
                let cells = (0..kept.len())
                    .filter(|k| a.get(*k) != b.get(*k))
                    .map(|k| {
                        TextArg::Text(text!(
                            "part-bom-change",
                            heading(k),
                            a.get(k).cloned().unwrap_or_default(),
                            b.get(k).cloned().unwrap_or_default()
                        ))
                    })
                    .collect();
                joined(cells, text!("part-bom-changes-between"))
            })
            .collect();
        (Vec::new(), Vec::new(), changed)
    } else {
        (
            before_rows.iter().map(|r| words(r)).collect(),
            after_rows.iter().map(|r| words(r)).collect(),
            Vec::new(),
        )
    }
}

/// The edge the drawing gives each pin of the part `p` (copy `copy`), in its pins' order ([`PartSheet::drawn_faces`]).
fn drawn_faces(q: &Q, copy: Uuid, p: &Part) -> Vec<String> {
    let mut devices: Vec<ew_ids::Id<ew_schema::Device>> = q
        .devices()
        .iter()
        .filter(|(_, d)| d.parts.iter().any(|u| u.part.copy.as_uuid() == copy))
        .map(|(id, _)| id)
        .collect();
    devices.sort();
    let mut faces: std::collections::BTreeMap<u16, ew_schema::PinFace> = std::collections::BTreeMap::new();
    for d in devices {
        for f in q.idx().functions_of_device(d) {
            for cp in q.get::<ew_derive::FunctionCps>(f).iter() {
                if let Some((idx, _)) = cp.pin {
                    faces
                        .entry(idx)
                        .or_insert_with(|| ew_derive::layout::drawn_face(q, f, cp.idx));
                }
            }
        }
        if !faces.is_empty() {
            break;
        }
    }
    p.cp_pattern
        .iter()
        .map(|c| match faces.get(&c.idx) {
            Some(ew_schema::PinFace::Top) => "top".to_owned(),
            Some(ew_schema::PinFace::Bottom) => "bottom".to_owned(),
            _ => String::new(),
        })
        .collect()
}
