// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheet's groups and their declared rows (doc 07 §5.4): the editor lists the groups of the part's sheet
//! ([`ew_derive::part_fields::Group`]) on its left and shows one at a time. Its rows and tables are the declaration's
//! ([`ew_derive::part_fields::PART_FIELDS`]): a field typed in the sheet is a row, the item members of a list are a
//! table's columns, and each value type is the part schema's ([`crate::output::library_fields`]), so a text is read
//! and checked by the property grid's rules; an item's [`Hole`] is two cells, its Kind and its Size. Identity,
//! Technical data, the pins, the network ports, the PLC and the cable keep forms of their own. In the cabinet adds the
//! front's imported outline and its preview.

use std::borrow::Cow;
use std::sync::OnceLock;

use ew_derive::Q;
use ew_derive::part_fields::{Entry, Form, Group, Limit, PART_FIELDS, PartField};
use ew_ids::Id;
use ew_interop_api::pn_norm;
use ew_mltext::MlText;
use ew_schema::{Hole, HoleKind, Kind, LibCopy, LibDocument, LibRef, Part, PartKind};
use serde_json::{Map, Value};

use crate::Session;
use crate::library::PartQuery;
use crate::output::{FieldType, format_field_value};
use crate::part_editor::{DraftMessage, PartDraftError, PartSheet, message, said};
use crate::part_offers::lib_ref;

/// The cell of a table's hole that holds its kind ([`DraftTable::hole`]).
pub const HOLE_KIND: &str = "hole.kind";

/// The cell of a table's hole that holds its size as text ("22 mm", "M5", "Ø 4.5", "92 × 92 R 2").
pub const HOLE_SIZE: &str = "hole.size";

/// The member of a list's item that holds a [`Hole`], edited in two cells ([`HOLE_KIND`], [`HOLE_SIZE`]).
const HOLE: &str = "hole";

/// Whether the editor writes `field`, typed as one value, through a form of its own (the identity, the technical data, a
/// cable's outer diameter), not as a declared row. The PLC's, the network ports' and the cable's forms write their own
/// members ([`Entry::Form`]); a field of theirs typed one value each that the form does not ask for (a station's I/O
/// lengths, the outputs' ratings, whether a cable is pre-assembled) is a declared row under the form.
fn by_form(field: &PartField) -> bool {
    matches!(field.group, Group::Identity | Group::Technical)
        || field.path == crate::parts_set::OUTER_DIAMETER
}

/// The declared rows: each field typed as one value, outside the groups with forms of their own.
fn declared_rows() -> impl Iterator<Item = &'static PartField> {
    PART_FIELDS
        .iter()
        .filter(|f| f.entry == Entry::Field && !by_form(f) && !f.path.contains('['))
}

/// A declared table: a list member and the members of its item that are its columns.
#[derive(Clone, PartialEq, Eq, Debug)]
struct TableDecl {
    /// The list member (`accessories`).
    path: &'static str,
    /// The group it stands in.
    group: Group,
    /// The item's members its columns edit, in the declaration's order.
    columns: Vec<&'static str>,
    /// Whether its items hold a [`Hole`] in `hole`.
    hole: bool,
}

/// The declared tables: each list whose item members are columns of the sheet (the front's holes too), outside the
/// groups with forms of their own, in the declaration's order.
fn declared_tables() -> &'static [TableDecl] {
    static TABLES: OnceLock<Vec<TableDecl>> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut out: Vec<TableDecl> = Vec::new();
        for f in PART_FIELDS.iter().filter(|f| !by_form(f)) {
            let list = match f.entry {
                Entry::Column(list) => list,
                Entry::Form(Form::Holes) => f.path.split_once("[].").map_or(f.path, |(l, _)| l),
                _ => continue,
            };
            let Some(member) = f.path.strip_prefix(list).and_then(|m| m.strip_prefix("[].")) else {
                continue;
            };
            let t = match out.iter_mut().position(|t| t.path == list) {
                Some(i) => &mut out[i],
                None => {
                    out.push(TableDecl {
                        path: list,
                        group: f.group,
                        columns: Vec::new(),
                        hole: false,
                    });
                    out.last_mut().expect("pushed")
                }
            };
            if member == HOLE {
                t.hole = true;
            } else {
                t.columns.push(member);
            }
        }
        out
    })
}

/// The key column of a table whose rows a form makes (the pins' names, which the pins' form edits): its rows are
/// neither added nor removed here.
fn key_of(table: &str) -> Option<&'static str> {
    (table == "cp_pattern").then_some("designation")
}

/// The group a declared row or table cell stands in.
fn group_of(field: &str) -> Option<Group> {
    if let Some(r) = declared_rows().find(|r| r.path == field) {
        return Some(r.group);
    }
    let (path, _, _) = cell(field)?;
    declared_tables().iter().find(|t| t.path == path).map(|t| t.group)
}

/// The value type of the part member at `path` (`accessories[].qty`), from the part schema.
fn field_type(path: &str) -> Option<FieldType> {
    static FIELDS: OnceLock<Vec<crate::output::FieldSpec>> = OnceLock::new();
    FIELDS
        .get_or_init(|| crate::output::library_fields(Kind::Part))
        .iter()
        .find(|f| f.path == path)
        .map(|f| f.ty.clone())
}

/// The unit the number of the part member at `path` is given in, as the sheet writes it after the value or in its
/// column's head (`mm`, `mm²`, `V`): the declaration's ([`ew_derive::part_fields::PartField::unit`]), else a length's
/// millimetres and a cross-section's square millimetres by the member's type; `None` for a member that is no measure.
/// `tech:<key>` names a technical value, a table's cell its column (`cp_pattern[2].csa_min`).
pub fn unit_of(path: &str) -> Option<&'static str> {
    let path = match (path.strip_prefix("tech:"), cell(path)) {
        (Some(key), _) => format!("tech_data.{key}"),
        (None, Some((list, _, member))) => format!("{list}[].{member}"),
        (None, None) => path.to_owned(),
    };
    if let Some(unit) = ew_derive::part_fields::field(&path).and_then(|f| f.unit) {
        return Some(unit);
    }
    match field_type(&path)?.inner() {
        FieldType::Nm => Some("mm"),
        FieldType::Csa => Some("mm²"),
        _ => None,
    }
}

/// `text` without the unit `path` is given in typed after its number (`70 mm`, `1.5 mm²`, `1.5 mm2`): the number the
/// field reads.
fn without_unit<'t>(path: &str, text: &'t str) -> &'t str {
    let Some(unit) = unit_of(path) else {
        return text;
    };
    let ascii = unit.replace('²', "2");
    text.strip_suffix(unit)
        .or_else(|| text.strip_suffix(ascii.as_str()))
        .map_or(text, str::trim_end)
}

/// `why`, a refusal that quotes `number` (the text read without its unit, [`without_unit`]), quoting the text as it was
/// typed, `typed`, in its place: a refusal quotes what the person typed, whole.
fn quoting_typed(why: crate::Text, number: &str, typed: &str) -> crate::Text {
    let Some((key, english)) = crate::TEXTS.iter().find(|(key, _)| *key == why.key()) else {
        return why;
    };
    let args = why
        .args()
        .iter()
        .map(|arg| match arg {
            ew_l10n::TextArg::Plain(s) if s == number => ew_l10n::TextArg::Plain(typed.to_owned()),
            arg => arg.clone(),
        })
        .collect();
    crate::Text::checked_by_macro(key, english, Some(crate::catalogue), args)
}

/// Whether a column holds a reference to a part (an accessory's `part`), which the editor reads and types as the
/// part's number.
fn is_part_ref(ty: &FieldType) -> bool {
    matches!(ty.inner(), FieldType::Group(m) if ["library", "item", "version_req"]
        .iter()
        .all(|n| m.iter().any(|c| c.name == *n)))
}

/// Whether the part member at `path` names another part (a cabinet's plate), which the place chooses by number.
pub(crate) fn names_a_part(path: &str) -> bool {
    field_type(path).is_some_and(|t| is_part_ref(&t))
}

/// The kinds of part, as the file spells them, that the member at `path` names where it names another part (a row,
/// or a cell as `accessories[2].part`): a cabinet's mounting plate a mounting plate; what a part comes with and a
/// configured product's components any kind a wire does not consume, as the sheet takes them (a wire, a ferrule or a
/// marker is counted from the wires). `None` for a member that names no part. The field offers the parts of these
/// kinds to choose from.
pub fn kinds_named(path: &str) -> Option<Vec<String>> {
    let path = cell(path).map_or_else(
        || path.to_owned(),
        |(list, _, member)| format!("{list}[].{member}"),
    );
    if !names_a_part(&path) {
        return None;
    }
    if path == "sections.enclosure.plate" {
        return Some(vec![crate::part_editor::stored_word(&PartKind::MountingPlate)]);
    }
    Some(
        crate::part_editor::part_kinds()
            .into_iter()
            .filter(|w| {
                serde_json::from_value::<PartKind>(Value::String(w.clone())).is_ok_and(|k| !k.is_consumable())
            })
            .collect(),
    )
}

/// Whether a row holds a list of lengths (the further tubes of a fitting), typed as sizes with spaces between them.
fn is_lengths(ty: &FieldType) -> bool {
    matches!(ty.inner(), FieldType::List(item) if matches!(item.inner(), FieldType::Nm))
}

/// The text of value `v` of the part member at `path` in a row: a length in millimetres as the layout writes them
/// (`6.2`), or in metres where its field is given in them ([`in_metres`]: `50`), a list of lengths with a comma and a
/// space between, anything else as the grid shows it.
fn display(path: &str, ty: &FieldType, v: &Value) -> String {
    if let (true, Some(items)) = (is_lengths(ty), v.as_array()) {
        let sizes = items.iter().filter_map(Value::as_i64);
        return sizes
            .map(|n| ew_derive::mm_exact(i128::from(n)))
            .collect::<Vec<_>>()
            .join(", ");
    }
    match (ty.inner(), v.as_i64()) {
        (FieldType::Nm, Some(n)) if in_metres(path) => ew_derive::mm_exact(i128::from(n / 1000)),
        (FieldType::Nm, Some(n)) => ew_derive::mm_exact(i128::from(n)),
        _ => format_field_value(ty, v),
    }
}

/// Whether the length at `path` is typed and shown in metres (a tube's order increment).
fn in_metres(path: &str) -> bool {
    unit_of(path) == Some("m")
}

/// One declared row of a draft: its path, its group, its value type and its text.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DraftRow {
    /// The member's path.
    pub path: &'static str,
    /// The group it stands in.
    pub group: Group,
    /// Its value type.
    pub ty: FieldType,
    /// Its text as typed (the value's display text when opened).
    pub text: String,
    /// Its text when opened: a row left so keeps its value byte for byte.
    pub(crate) opened: String,
}

/// One declared table of a draft: its columns with their types and the texts of its rows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DraftTable {
    /// The list member.
    pub path: &'static str,
    /// The group it stands in.
    pub group: Group,
    /// The key column's member, if any: the pins' names, whose rows the pins' form makes.
    pub key: Option<&'static str>,
    /// The key column's text per row (empty without a key column).
    pub keys: Vec<String>,
    /// The columns: the item's member and its value type.
    pub columns: Vec<(&'static str, FieldType)>,
    /// Whether its items hold a [`Hole`], edited in two cells after the columns: its Kind ([`HOLE_KIND`], a choice of
    /// [`HoleKind`]'s words) and its Size ([`HOLE_SIZE`], the text [`Hole::parse`] reads).
    pub hole: bool,
    /// The texts of each row, one per column.
    pub rows: Vec<Vec<String>>,
    /// The texts when opened: a cell left so keeps its value byte for byte.
    pub(crate) opened: Vec<Vec<String>>,
    /// Each row's position when opened (`None` for a row added since), over whose item it is written.
    pub(crate) origin: Vec<Option<usize>>,
}

/// The value at `path` (members joined by `.`) of `v`; `None` where a member is absent.
fn value_at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(v, |v, m| v.get(m))
}

/// Sets the value at `path` of `v`, making the objects on the way; `Value::Null` removes the member, and an object
/// left empty by it goes too.
fn set_at(v: &mut Value, path: &str, value: Value) {
    let members: Vec<&str> = path.split('.').collect();
    fn set(v: &mut Value, members: &[&str], value: Value) {
        let Some(obj) = v.as_object_mut() else {
            return;
        };
        let [first, rest @ ..] = members else {
            return;
        };
        if rest.is_empty() {
            if value.is_null() {
                obj.remove(*first);
            } else {
                obj.insert((*first).to_owned(), value);
            }
            return;
        }
        if value.is_null() && !obj.contains_key(*first) {
            return;
        }
        let child = obj
            .entry((*first).to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        set(child, rest, value);
        if child.as_object().is_some_and(Map::is_empty) {
            obj.remove(*first);
        }
    }
    set(v, &members, value);
}

/// Whether a sheet's group shown on demand holds a value.
type Holds = fn(&PartSheet) -> bool;

/// The groups a sheet shows only on demand (doc 07 §5.4), each with whether it holds a value: the network ports and the
/// PLC section, which a part shows where its start asked for them, where they hold a value or where the person added
/// them from the contents list ([`PartSheet::groups_to_add`]).
static ON_DEMAND: [(Group, Holds); 2] = [
    (Group::Ports, |s| !s.bus.is_empty()),
    (Group::Plc, |s| {
        !s.plc.role.is_empty() || s.original.sections.plc.is_some()
    }),
];

impl PartSheet {
    /// The pins' table of Connections follows the pins (doc 07 §5.4): one row per pin in the pins' order, named by it; a
    /// pin's row keeps its texts, a pin removed sets its row aside, a new pin takes the row set aside under its name,
    /// else a row empty but for its name. The names of the pins that got an empty row. A refused
    /// voltage is judged again: its message goes with its pin, and names a pin renamed by its new name.
    pub(crate) fn pins_to_table(&mut self) -> Vec<String> {
        let refused: Vec<_> = (self.pins.iter())
            .filter(|p| self.message(&crate::part_box::gives_field(p.idx)).is_some())
            .cloned()
            .collect();
        self.messages.retain(|m| !m.field.starts_with("pins["));
        for pin in refused {
            let field = crate::part_box::gives_field(pin.idx);
            let why = self.check_gives(&pin).err().map(|m| said(&field, m.text));
            self.set_message(&field, why);
        }
        let held: Vec<u16> = self.original.cp_pattern.iter().map(|c| c.idx).collect();
        let pins = &self.pins;
        let Some(t) = self.tables.iter_mut().find(|t| t.key.is_some()) else {
            return Vec::new();
        };
        let current: Vec<Option<u16>> = (0..t.rows.len())
            .map(|i| match t.origin.get(i).copied().flatten() {
                Some(o) => held.get(o).copied(),
                None => pins
                    .iter()
                    .find(|p| t.keys.get(i) == Some(&p.name))
                    .map(|p| p.idx),
            })
            .collect();
        let (mut rows, mut origin, mut empty) = (Vec::new(), Vec::new(), Vec::new());
        let mut used = vec![false; t.rows.len()];
        for pin in pins {
            match current.iter().position(|c| *c == Some(pin.idx)) {
                Some(i) => {
                    used[i] = true;
                    rows.push(t.rows[i].clone());
                    origin.push(t.origin.get(i).copied().flatten());
                }
                None => match self.set_aside.iter().position(|(n, ..)| *n == pin.name) {
                    Some(k) => {
                        let (_, idx, texts, from) = self.set_aside.remove(k);
                        rows.push(texts);
                        // Written over the item it was opened from only where the pin kept its index.
                        origin.push(from.filter(|o| idx == Some(pin.idx) && held.get(*o) == Some(&pin.idx)));
                    }
                    None => {
                        rows.push(vec![String::new(); t.columns.len()]);
                        origin.push(None);
                        empty.push(pin.name.clone());
                    }
                },
            }
        }
        // Every row of a pin that went is set aside by its name, also one of a pin never saved (no origin, its pin gone):
        // with the index its pin had where it is still known.
        for (i, row) in t.rows.iter().enumerate().filter(|(i, _)| !used[*i]) {
            let Some(name) = t.keys.get(i) else {
                continue;
            };
            self.set_aside.retain(|(n, ..)| n != name);
            let from = t.origin.get(i).copied().flatten();
            self.set_aside.push((name.clone(), current[i], row.clone(), from));
        }
        t.keys = pins.iter().map(|p| p.name.clone()).collect();
        t.rows = rows;
        t.origin = origin;
        empty
    }

    /// Each new pin of `new` takes, column by column, the value the pins like it agree on (doc 07 §5.4): a PLC card's
    /// channel pin the other channels', a supply pin the supply's, a terminal's new level the other levels' clamps'.
    /// A pin of a box or of a piece is a pin of its own and takes nothing. The pins that took a value are named under
    /// the table ([`PartSheet::taken_over`]).
    pub(crate) fn take_from_like(&mut self, new: &[String]) {
        use crate::part_pieces::ConnOf;
        let groups = self.connection_groups();
        let Some(t) = self.tables.iter_mut().find(|t| t.key.is_some()) else {
            return;
        };
        let alike = |a: &ConnOf, b: &ConnOf| {
            matches!(
                (a, b),
                (ConnOf::Level(_), ConnOf::Level(_))
                    | (ConnOf::Channels, ConnOf::Channels)
                    | (ConnOf::Supply, ConnOf::Supply)
            )
        };
        for name in new {
            let Some(row) = t.keys.iter().position(|k| k == name) else {
                continue;
            };
            let Some(of) = groups.iter().find(|g| g.rows.contains(&row)).map(|g| &g.of) else {
                continue;
            };
            let like: Vec<usize> = (groups.iter())
                .filter(|g| alike(of, &g.of))
                .flat_map(|g| g.rows.iter().copied())
                .filter(|i| t.keys.get(*i).is_some_and(|k| !new.contains(k)))
                .collect();
            let mut took = false;
            for c in 0..t.columns.len() {
                let mut texts = like.iter().filter_map(|i| t.rows.get(*i).and_then(|r| r.get(c)));
                let Some(first) = texts.next().cloned() else {
                    continue;
                };
                if !first.is_empty() && texts.all(|x| *x == first) {
                    t.rows[row][c] = first;
                    took = true;
                }
            }
            if took && !self.taken_over.contains(name) {
                self.taken_over.push(name.clone());
            }
        }
    }

    /// The groups the sheet and its contents list, in the sheet's order: Identity always, Technical data where it shows
    /// a value ([`PartSheet::tech_rows`]: a ferrule's sheet, whose kind names none, has none); a group of
    /// declared rows or tables where a field of it holds for a part of the draft's kind; the pins where the kind has
    /// them; the cable's form for a cable; the network ports and the PLC section where the start asked for them
    /// (doc 07 §5.5), where they hold a value, or where the person added them ([`PartSheet::groups_to_add`]). A
    /// pneumatic part's groups are its kind's (doc 07 §5.14 rules 7 and 8).
    pub fn sections(&self) -> Vec<Group> {
        // A group shown on demand: where the start asks for it or the person added it, else where it holds a value.
        let part = self.of_kind();
        let asks =
            |g: Group| self.start.is_some_and(|start| start.asks.contains(&g)) || self.added.contains(&g);
        let mut out: Vec<Group> = self
            .fields(&part)
            .into_iter()
            .filter(|f| match f.group {
                Group::Identity | Group::Technical | Group::About => false,
                Group::Documents | Group::Schematic | Group::Cable => true,
                g => match ON_DEMAND.iter().find(|(d, _)| *d == g) {
                    Some((_, holds)) => asks(g) || holds(self),
                    None => {
                        declared_rows().any(|r| r.path == f.path)
                            || declared_tables()
                                .iter()
                                .any(|t| f.path.starts_with(&format!("{}[]", t.path)))
                    }
                },
            })
            .map(|f| f.group)
            .chain([Group::Identity])
            .chain((!self.tech_rows().is_empty()).then_some(Group::Technical))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The fields `part` (the draft's part as [`PartSheet::of_kind`] reads it) has as the sheet shows them: of its
    /// pieces' function definitions, a field held when the sheet opened kept ([`ew_derive::part_fields::fields_shown`]).
    fn fields(&self, part: &Part) -> Vec<&'static ew_derive::part_fields::PartField> {
        ew_derive::part_fields::fields_shown(part, &self.fndefs, &self.original)
    }

    /// The technical values Technical data shows, as `(key, text)`: the named ones the draft's kind has (doc 07 §2.5,
    /// decision 15: a field each, typed into where it is empty), in the declaration's order, then every other the draft
    /// holds, in key order; a cable's outer diameter is its Cable group's. A part whose kind names none and that holds
    /// none (a ferrule) has no such group.
    pub fn tech_rows(&self) -> Vec<(String, String)> {
        let part = self.of_kind();
        let named: Vec<&str> = self
            .fields(&part)
            .into_iter()
            .filter_map(|f| f.path.strip_prefix("tech_data."))
            .collect();
        let cable = self.text("kind") == "cable";
        named
            .iter()
            .map(|k| ((*k).to_owned(), self.text(&format!("tech:{k}")).to_owned()))
            .chain(
                self.tech
                    .iter()
                    .filter(|(k, _)| !named.contains(&k.as_str()))
                    .cloned(),
            )
            .filter(|(k, _)| !(cable && k == "outer_diameter"))
            .collect()
    }

    /// The groups a part of the draft's kind may have that the sheet does not show yet, which its contents list offers
    /// to add: the groups shown on demand ([`ON_DEMAND`]) that it has not; on a pneumatic part only on a valve terminal,
    /// a sensor and another pneumatic device (doc 07 §5.14 rule 8), which a bus or a PLC drives.
    pub fn groups_to_add(&self) -> Vec<Group> {
        use ew_derive::part_fields::PneuKind as K;
        let part = self.of_kind();
        let shown = self.sections();
        let fields = self.fields(&part);
        let offered = match ew_derive::part_fields::pneumatic_kind(&part, &self.fndefs) {
            None | Some(K::ValveTerminal | K::Sensor | K::Other) => true,
            Some(_) => false,
        };
        ON_DEMAND
            .iter()
            .map(|(g, _)| *g)
            .filter(|g| offered && !shown.contains(g))
            .filter(|g| fields.iter().any(|f| f.group == *g))
            .collect()
    }

    /// The part as its texts last read ([`crate::Session::reread`]).
    pub fn read(&self) -> &Part {
        &self.read
    }

    /// The part as its texts last read, of the kind its Kind field says now: what the declaration's
    /// [`ew_derive::part_fields::Has`] asks of it (its kind, its mounting, its pins, its sections), so the sheet follows
    /// a change of any of them as it is typed.
    pub(crate) fn of_kind(&self) -> Part {
        let mut part = self.read.clone();
        part.kind = serde_json::from_value::<PartKind>(Value::String(self.text("kind").to_owned()))
            .unwrap_or(PartKind::Unknown(Value::Null));
        part
    }

    /// Whether the sheet shows the declared row or table `path` (`mech.width`, `accessories`): a part of the draft's
    /// kind has it.
    pub fn shows(&self, path: &str) -> bool {
        holds(path, &self.of_kind(), self)
    }

    /// Whether the sheet shows column `member` of the declared table `table` (`sections.fluid.ports`, `qn`): a column
    /// whose field the draft's kind has, as a pneumatic part's Ports follow its kind (doc 07 §5.14.1), one it does not
    /// shown where a row holds a value in it; a cell that is no declared field (a hole's kind and size) with its table.
    pub fn shows_column(&self, table: &str, member: &str) -> bool {
        let path = format!("{table}[].{member}");
        ew_derive::part_fields::field(&path).is_none() || self.shows(&path)
    }

    /// Whether the rows of group `group` may be changed: the pins' clamps and what goes with the part on any part
    /// the editor saves; the others on a part of one's own or a new one.
    pub fn section_editable(&self, group: Group) -> bool {
        match group {
            Group::Connections | Group::GoesWith => true,
            _ => self.own || self.new,
        }
    }

    /// Remove of the front's outline: the imported outline goes, and the front is drawn by its shape again; `false`
    /// where In the cabinet is not the person's to change.
    pub fn remove_outline(&mut self) -> bool {
        if !self.section_editable(Group::Cabinet) {
            return false;
        }
        self.outline.clear();
        true
    }

    /// Also stored: each member nothing reads ([`Entry::Stored`]) that the part has a value of, by its word's key with
    /// its value as text (a list's values joined). Shown, never typed: Save starts from the part as opened, so these
    /// are written back as they were.
    pub fn also_stored(&self) -> Vec<(&'static str, String)> {
        self.also_stored_typed()
            .into_iter()
            .map(|(_, word, _, text)| (word, text))
            .collect()
    }

    /// [`Self::also_stored`] together with each field's path and [`FieldType`] so the UI can localise booleans and
    /// choices in the window's language.
    pub fn also_stored_typed(&self) -> Vec<(&'static str, &'static str, FieldType, String)> {
        let json = serde_json::to_value(&self.original).unwrap_or(Value::Null);
        self.fields(&self.original)
            .into_iter()
            .filter(|f| matches!(f.entry, Entry::Stored(_)))
            .filter_map(|f| {
                let ty = field_type(f.path)?;
                let mut values: Vec<&Value> = vec![&json];
                for segment in f.path.split('.') {
                    let (name, list) = match segment.strip_suffix("[]") {
                        Some(n) => (n, true),
                        None => (segment, false),
                    };
                    values = values
                        .into_iter()
                        .filter_map(|v| v.get(name))
                        .flat_map(|v| match (list, v.as_array()) {
                            (true, Some(items)) => items.iter().collect(),
                            _ => vec![v],
                        })
                        .filter(|v| !v.is_null())
                        .collect();
                }
                let texts: Vec<String> = values.into_iter().map(|v| display(f.path, &ty, v)).collect();
                (!texts.is_empty()).then(|| (f.path, f.word, ty, texts.join(", ")))
            })
            .collect()
    }

    /// The front as Front view and holes previews it ([`ew_scene::panel::part_front`]): the width, height and shape as
    /// typed, the imported outline and every hole whose cells read; `None` without a width and a height.
    pub fn front_preview(&self) -> Option<(ew_dl::DisplayList, (ew_units::Nm, ew_units::Nm))> {
        let mm = |path: &str| mm_of(&self.row(path)?.text);
        let holes = self
            .table("mech.holes")
            .map(|t| {
                (0..t.rows.len())
                    .filter_map(|i| {
                        let text = |m: &str| {
                            let c = t.columns.iter().position(|(x, _)| *x == m)?;
                            t.rows[i].get(c).map(String::as_str)
                        };
                        let (kind, size) = hole_texts(t, i)?;
                        Some(ew_schema::PartHole {
                            x: mm_of(text("x")?)?,
                            y: mm_of(text("y")?)?,
                            hole: hole_of("", &kind, &size).ok()??,
                            extra: Default::default(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let shape = self
            .row("mech.front_shape")
            .map(|r| r.text.as_str())
            .unwrap_or_default();
        // A cabinet's front is its own size, its enclosure's; any other part's its size in the cabinet.
        let (width, height) = if self.text("kind") == "enclosure" {
            ("sections.enclosure.width", "sections.enclosure.height")
        } else {
            ("mech.width", "mech.height")
        };
        let mech = ew_schema::MechData {
            width: mm(width),
            height: mm(height),
            front_shape: (shape == "round").then_some(ew_schema::FrontShape::Round),
            front_2d: self.outline.clone(),
            holes,
            ..Default::default()
        };
        ew_scene::panel::part_front(&mech)
    }

    /// The text of the declared row `row` as a window that writes `comma` shows it ([`shown`]).
    pub fn shown_row<'a>(&self, row: &'a DraftRow, comma: bool) -> Cow<'a, str> {
        shown(Some(&row.ty), &row.text, comma && row.text == row.opened)
    }

    /// The text of cell `column` of row `row` of `table` as such a window shows it ([`shown`]).
    pub fn shown_cell<'a>(
        &self,
        table: &'a DraftTable,
        row: usize,
        column: usize,
        comma: bool,
    ) -> Cow<'a, str> {
        let text = table
            .rows
            .get(row)
            .and_then(|r| r.get(column))
            .map_or("", String::as_str);
        let opened = (table.origin.get(row).copied().flatten())
            .and_then(|o| table.opened.get(o))
            .and_then(|r| r.get(column));
        // A hole's size is a text of numbers (`22.5 × 30`).
        let ty = (table.columns.get(column))
            .filter(|(member, _)| *member != HOLE_SIZE)
            .map(|(_, ty)| ty);
        shown(ty, text, comma && opened.is_some_and(|o| o == text))
    }

    /// The technical value `text` of `key` as such a window shows it ([`shown`]).
    pub fn shown_tech<'a>(&self, key: &str, text: &'a str, comma: bool) -> Cow<'a, str> {
        let stored = (self.original.tech_data.iter())
            .any(|t| t.key.as_str() == key && crate::part_editor::tech_text(&t.value) == text);
        shown(None, text, comma && stored)
    }

    /// The draft's declared row at `path`.
    pub fn row(&self, path: &str) -> Option<&DraftRow> {
        self.rows.iter().find(|r| r.path == path)
    }

    /// The draft's declared table of the list member `path`.
    pub fn table(&self, path: &str) -> Option<&DraftTable> {
        self.tables.iter().find(|t| t.path == path)
    }

    /// Adds an empty row to table `path` (one whose rows the editor adds); `false` when it is no such table.
    pub fn add_table_row(&mut self, path: &str) -> bool {
        match self.tables.iter_mut().find(|t| t.path == path && t.key.is_none()) {
            Some(t) => {
                t.rows.push(vec![String::new(); t.columns.len()]);
                t.origin.push(None);
                true
            }
            None => false,
        }
    }

    /// Removes row `row` (0-based) of table `path` and the messages of that table; `false` when there is none.
    pub fn remove_table_row(&mut self, path: &str, row: usize) -> bool {
        let Some(t) = self
            .tables
            .iter_mut()
            .find(|t| t.path == path && t.key.is_none() && row < t.rows.len())
        else {
            return false;
        };
        t.rows.remove(row);
        t.origin.remove(row);
        let prefix = format!("{path}[");
        self.messages.retain(|m| !m.field.starts_with(&prefix));
        true
    }

    /// The text of a declared row (`mech.width`) or table cell (`accessories[0].qty`); `None` for another field.
    pub(crate) fn row_text(&self, field: &str) -> Option<&str> {
        if let Some(r) = self.row(field) {
            return Some(&r.text);
        }
        let (path, row, column) = cell(field)?;
        let t = self.table(path)?;
        let c = t.columns.iter().position(|(m, _)| *m == column)?;
        t.rows.get(row)?.get(c).map(String::as_str)
    }
}

/// The text of a hole's cell `member` ([`HOLE_KIND`], [`HOLE_SIZE`]) of a table's `item`: the kind's word and the
/// size's text form; a hole of a newer format gives no kind and its stored form.
fn hole_cell(item: &Value, member: &str) -> String {
    let Some(v) = item.get("hole").filter(|v| !v.is_null()) else {
        return String::new();
    };
    let hole: Hole = serde_json::from_value(v.clone()).unwrap_or(Hole::Unknown(v.clone()));
    match member {
        HOLE_KIND => hole.kind().map(|k| k.word().to_owned()).unwrap_or_default(),
        _ => hole.to_string(),
    }
}

/// A length in millimetres as a row or a cell holds it; a typed one was asked about where it was typed.
fn mm_of(text: &str) -> Option<ew_units::Nm> {
    crate::output::read_mm(text, None)
        .ok()
        .and_then(|n| i64::try_from(n).ok())
        .map(ew_units::Nm)
}

/// The kind and size texts of row `row` of a table with a hole.
fn hole_texts(t: &DraftTable, row: usize) -> Option<(String, String)> {
    let text = |m: &str| {
        let c = t.columns.iter().position(|(x, _)| *x == m)?;
        t.rows.get(row)?.get(c).cloned()
    };
    Some((text(HOLE_KIND)?, text(HOLE_SIZE)?))
}

/// What row `row` of a table with a hole lacks, in words that name only the cells it left empty (its X, its Y, its kind,
/// its size, in the language that reads them), on the first of them.
fn hole_incomplete(d: &DraftTable, row: usize, texts: &[String], first: usize) -> DraftMessage {
    let word = |member: &str| match member {
        "x" => key!("part-hole-cell-x"),
        "y" => key!("part-hole-cell-y"),
        HOLE_KIND => key!("part-hole-cell-kind"),
        // The columns of a hole's table are those four ([`declared_tables`]).
        _ => key!("part-hole-cell-size"),
    };
    let missing = d
        .columns
        .iter()
        .zip(texts)
        .filter(|(_, text)| text.trim().is_empty())
        .map(|((member, _), _)| crate::TextArg::Text(crate::keyed(word(member), Vec::new())))
        .collect();
    let comma = crate::Text::bare(crate::TextArg::Plain(", ".to_owned()));
    let and = crate::keyed(key!("part-hole-and"), Vec::new());
    said(
        &format!("{}[{row}].{}", d.path, d.columns[first].0),
        crate::keyed(
            key!("error-part-hole-incomplete"),
            vec![
                crate::TextArg::from((row + 1).to_string().as_str()),
                crate::TextArg::List(ew_l10n::List::new(missing, comma, and)),
            ],
        ),
    )
}

/// The hole of a row's kind and size texts; `None` while either is empty (Save asks for both); the size's message,
/// in words, on `field` where it does not read for its kind.
fn hole_of(field: &str, kind: &str, size: &str) -> Result<Option<Hole>, DraftMessage> {
    let (Some(kind), false) = (HoleKind::of_word(kind.trim()), size.trim().is_empty()) else {
        return Ok(None);
    };
    Hole::parse(kind, size)
        .map(Some)
        .map_err(|e| said(field, ew_derive::text::hole_error(&e)))
}

/// A valve terminal's range of positions, once begun, needs both its ends (doc 11 §3.2): the end left empty is asked
/// for.
fn check_position_range(json: &Value) -> Result<(), PartDraftError> {
    let Some(r) = value_at(json, "sections.fluid.position_range") else {
        return Ok(());
    };
    match ["min", "max"]
        .into_iter()
        .find(|m| r.get(*m).is_none_or(Value::is_null))
    {
        Some(m) => Err(PartDraftError::Field(message(
            &format!("sections.fluid.position_range.{m}"),
            key!("error-part-range-end"),
            &[],
        ))),
        None => Ok(()),
    }
}

/// A gland's section, once begun, needs its thread and its clamping range, the smaller first (doc 12 §3.9).
fn check_gland(json: &Value) -> Result<(), PartDraftError> {
    let Some(g) = value_at(json, "sections.gland") else {
        return Ok(());
    };
    let refuse = |field: &str, k: &'static str| Err(PartDraftError::Field(message(field, k, &[])));
    for m in ["thread", "clamp_min", "clamp_max"] {
        if g.get(m).is_none_or(Value::is_null) {
            return refuse(
                &format!("sections.gland.{m}"),
                key!("error-part-gland-incomplete"),
            );
        }
    }
    let n = |m: &str| g.get(m).and_then(Value::as_i64).unwrap_or_default();
    if n("clamp_min") > n("clamp_max") {
        return refuse("sections.gland.clamp_max", key!("error-part-gland-range"));
    }
    Ok(())
}

/// Front view and holes written into the part's `json` (doc 07 §5): the imported outline where Import outline… or
/// Remove changed it; then its checks, in words: a round front needs the same width and height, and a hole's centre
/// lies on the front.
fn apply_front(draft: &PartSheet, json: &mut Value) -> Result<(), PartDraftError> {
    let held = draft.original.mech.as_ref().map(|m| &m.front_2d);
    if held.map_or(!draft.outline.is_empty(), |h| *h != draft.outline) {
        let outline = if draft.outline.is_empty() {
            Value::Null
        } else {
            serde_json::to_value(&draft.outline).expect("an outline has a JSON form")
        };
        set_at(json, "mech.front_2d", outline);
    }
    let mech = json.get("mech");
    let nm = |v: Option<&Value>, m: &str| v.and_then(|v| v.get(m)).and_then(Value::as_i64);
    let (w, h) = (nm(mech, "width"), nm(mech, "height"));
    let round = mech.and_then(|m| m.get("front_shape")).and_then(Value::as_str) == Some("round");
    if round && (w.is_none() || w != h) {
        return Err(PartDraftError::Field(message(
            "mech.front_shape",
            key!("error-part-front-round"),
            &[],
        )));
    }
    let (Some(w), Some(h)) = (w, h) else {
        return Ok(());
    };
    let holes = mech.and_then(|m| m.get("holes")).and_then(Value::as_array);
    for (i, hole) in holes.into_iter().flatten().enumerate() {
        let (Some(x), Some(y)) = (nm(Some(hole), "x"), nm(Some(hole), "y")) else {
            continue;
        };
        if !(0..=w).contains(&x) || !(0..=h).contains(&y) {
            // A part is no project's: the window's mark, which the sheet asks for its own numbers.
            let mm = |n: i64| {
                let text = ew_derive::mm_exact(i128::from(n));
                shown(None, &text, draft.comma == Some(true)).into_owned()
            };
            return Err(PartDraftError::Field(message(
                &format!("mech.holes[{i}].x"),
                key!("error-part-hole-off"),
                &[&(i + 1).to_string(), &mm(x), &mm(y), &mm(w), &mm(h)],
            )));
        }
    }
    Ok(())
}

/// A table cell's field `<list>[<row>].<member>` as (list, row, member).
pub(crate) fn cell(field: &str) -> Option<(&str, usize, &str)> {
    let (head, member) = field.rsplit_once("].")?;
    let (path, row) = head.split_once('[')?;
    Some((path, row.parse().ok()?, member))
}

impl Session {
    /// The text of value `v` of the part member at `path`, of type `ty`, in a row or a cell: a part's number for a
    /// reference to a part, a text of several languages in the project's language (doc 09 §4.7), as a list prints it.
    fn value_text(&self, q: &Q, path: &str, ty: &FieldType, v: &Value) -> String {
        if is_part_ref(ty) {
            return serde_json::from_value::<LibRef>(v.clone())
                .ok()
                .and_then(|r| self.ref_number(q, &r))
                .unwrap_or_default();
        }
        if let (FieldType::MlText, Ok(text)) = (ty.inner(), serde_json::from_value::<MlText>(v.clone())) {
            return ew_derive::printed_text(q, &text).to_owned();
        }
        display(path, ty, v)
    }

    /// The text of value `v` of the part member at `path` (`mech.width`, `cp_pattern[].csa_min`, `accessories[].part`)
    /// as the sheet shows it, outside the sheet (Update library's preview): its row's or its cell's text, a hole by its
    /// size; a member the schema does not type as compact JSON; empty for none.
    pub(crate) fn member_text(&self, q: &Q, path: &str, v: &Value) -> String {
        let ty = field_type(path).unwrap_or(FieldType::Any);
        if v.is_null() {
            String::new()
        } else if path.ends_with(&format!("[].{HOLE}")) {
            hole_cell(&serde_json::json!({ HOLE: v }), HOLE_SIZE)
        } else {
            self.value_text(q, path, &ty, v)
        }
    }

    /// The declared rows and tables of part `p`, each with its texts.
    pub(crate) fn part_rows(&self, q: &Q, p: &Part) -> (Vec<DraftRow>, Vec<DraftTable>) {
        let json = serde_json::to_value(p).unwrap_or(Value::Null);
        let mut rows = Vec::new();
        for r in declared_rows() {
            let Some(ty) = field_type(r.path) else {
                continue;
            };
            let text = value_at(&json, r.path)
                .filter(|v| !v.is_null())
                .map(|v| self.value_text(q, r.path, &ty, v))
                .unwrap_or_default();
            rows.push(DraftRow {
                path: r.path,
                group: r.group,
                ty,
                opened: text.clone(),
                text,
            });
        }
        let mut tables = Vec::new();
        for t in declared_tables() {
            let mut columns: Vec<(&'static str, FieldType)> = t
                .columns
                .iter()
                .filter_map(|c| Some((*c, field_type(&format!("{}[].{c}", t.path))?)))
                .collect();
            if t.hole {
                columns.push((
                    HOLE_KIND,
                    FieldType::Enum {
                        options: HoleKind::ALL.iter().map(|k| k.word().to_owned()).collect(),
                    },
                ));
                columns.push((HOLE_SIZE, FieldType::Text));
            }
            let items = value_at(&json, t.path)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let key = key_of(t.path);
            let keys = key
                .map(|k| {
                    items
                        .iter()
                        .map(|i| i.get(k).and_then(Value::as_str).unwrap_or_default().to_owned())
                        .collect()
                })
                .unwrap_or_default();
            let texts: Vec<Vec<String>> = items
                .iter()
                .map(|item| {
                    columns
                        .iter()
                        .map(|(m, ty)| match item.get(*m).filter(|v| !v.is_null()) {
                            _ if matches!(*m, HOLE_KIND | HOLE_SIZE) => hole_cell(item, m),
                            Some(v) => self.value_text(q, &format!("{}[].{m}", t.path), ty, v),
                            None => String::new(),
                        })
                        .collect()
                })
                .collect();
            tables.push(DraftTable {
                path: t.path,
                group: t.group,
                key,
                keys,
                columns,
                hole: t.hole,
                origin: (0..texts.len()).map(Some).collect(),
                opened: texts.clone(),
                rows: texts,
            });
        }
        (rows, tables)
    }

    /// Import outline… of Front view and holes: the front outline of the DXF drawing at `path` into `draft`, read as
    /// the command line's outline import reads it, in millimetres where the drawing names no unit (a front is drawn in
    /// millimetres); what the import noticed (the unit it took, what it left out). A file larger than an import takes is
    /// refused before it is read.
    ///
    /// # Errors
    ///
    /// In words a window renders in its language: the section is not the person's to change, the file cannot be read,
    /// the front door's refusal, a drawing without a line.
    pub fn draft_outline_import(
        &self,
        draft: &mut PartSheet,
        path: &std::path::Path,
    ) -> Result<Vec<crate::import::ReportEntry>, crate::Text> {
        if !draft.section_editable(Group::Cabinet) {
            return Err(text!("error-part-outline-locked"));
        }
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let limit = crate::import::Limits::default().max_input_bytes;
        let read = std::fs::metadata(path).and_then(|m| {
            if m.len() > limit {
                Ok(None)
            } else {
                std::fs::read(path).map(Some)
            }
        });
        let bytes = match read {
            Ok(Some(b)) => b,
            // In the front door's words, which say what an import takes.
            Ok(None) => {
                let refusal = crate::import::Refusal::Import(crate::import::ImportError::limit(
                    ew_interop_api::LimitWhat::InputSize,
                    limit,
                ));
                return Err(crate::dxf::DxfError::from(refusal).text());
            }
            Err(e) => {
                return Err(text!(
                    "error-part-outline-unreadable",
                    name.as_str(),
                    e.to_string()
                ));
            }
        };
        let outline = crate::dxf::read_outline(&name, &bytes, Some(ew_import_dxf::Unit::Millimetre))?;
        draft.outline = outline.lines;
        Ok(outline.entries)
    }

    /// The text the sheet of Parts shows for value `v` of the part member at `path` (`mech.width`,
    /// `accessories[].part`), with the member's value type: a length in millimetres as typed, a part by its number, a
    /// choice as the file spells it (the window words it); `None` for a path the part schema does not have.
    pub fn part_value_text(&self, path: &str, v: &Value) -> Option<(String, FieldType)> {
        let ty = field_type(path)?;
        Some((self.value_text(&self.query(), path, &ty, v), ty))
    }

    /// The part name shown for the part `r` names: its number, with the maker before it when several makers have that
    /// number ([`Session::makers_of`]), so reopening the sheet names the same part that [`Session::part_by_number`]
    /// reads back.
    fn ref_number(&self, q: &Q, r: &LibRef) -> Option<String> {
        let id: Id<Part> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        let part = match q.parts().get(id) {
            Some(c) => (**c).clone(),
            None => match self.libraries().resolve(r) {
                Ok(LibDocument::Part(c)) => c,
                _ => return None,
            },
        };
        let number = part.item.part_number.as_str();
        let alike = self.parts_of_number(q, number);
        if self.makers_of(alike.iter().map(|c| &c.item.manufacturer)).len() > 1 {
            Some(format!(
                "{} {number}",
                self.library_manufacturer(&part.item.manufacturer)
            ))
        } else {
            Some(number.to_owned())
        }
    }

    /// The parts numbered `number` ([`pn_norm`]), the project's copies first, then the libraries' (a new part of his
    /// too), found by their part number as the lists find a part (a part's key need not be its number).
    fn parts_of_number(&self, q: &Q, number: &str) -> Vec<LibCopy<Part>> {
        let not_offered = self.not_offered();
        let norm = pn_norm(number);
        let numbered = |n: &str| !norm.is_empty() && pn_norm(n) == norm;
        let held = (q.parts().iter())
            .filter(|(id, c)| !not_offered.copy(id.as_uuid()) && numbered(c.item.part_number.as_str()))
            .map(|(_, c)| (**c).clone());
        let hits = self.part_search(&PartQuery {
            text: number.to_owned(),
            include_inactive: true,
            ..PartQuery::default()
        });
        let in_library = (hits.into_iter())
            .filter(|h| numbered(&h.part_number))
            .filter_map(|h| match self.libraries().resolve(&lib_ref(h.library, h.item)) {
                Ok(LibDocument::Part(c)) => Some(c),
                _ => None,
            });
        held.chain(in_library).collect()
    }

    /// The part the text `typed` names: by its number, a copy the project holds (no documents) before a library's part
    /// with the documents that embed it; with its kind. A number that several makers have is told apart by the maker
    /// before it ("Example FT-4"), as a table's Like cell does ([`Session::makers_of`]).
    ///
    /// # Errors
    ///
    /// In words: no part has the number, or several makers have it, who they are and how to name the one meant.
    fn part_by_number(&self, q: &Q, typed: &str) -> Result<(LibRef, PartKind, Vec<Value>), crate::Text> {
        let mut found = self.parts_of_number(q, typed);
        for (at, _) in typed.char_indices().filter(|(_, c)| c.is_whitespace()) {
            if found.is_empty() {
                found = self.parts_of_number(q, typed[at..].trim());
                found.retain(|c| self.names_maker(&c.item.manufacturer, typed[..at].trim()));
            }
        }
        let none = || text!("error-part-accessory", typed);
        let part = found.first().ok_or_else(none)?;
        let makers = self.makers_of(found.iter().map(|c| &c.item.manufacturer));
        if makers.len() > 1 {
            let named = format!("{} {typed}", makers[0]);
            return Err(text!(
                "error-part-several-makers",
                typed,
                makers.join(", "),
                named
            ));
        }
        let r = lib_ref(part.library_id.as_uuid(), part.item_id.as_uuid());
        let docs = match q.parts().contains(part.id) {
            true => Vec::new(),
            false => self.closure_docs(std::slice::from_ref(&r)).map_err(|_| none())?,
        };
        let docs = (docs.iter())
            .map(|d| serde_json::to_value(d).expect("a library document has a JSON form"))
            .collect();
        Ok((r, part.item.kind.clone(), docs))
    }

    /// The value of a declared row's or cell's text: `Value::Null` for an empty text; the check's message for a text
    /// that does not parse, for a number that reads two ways to who typed it (`comma`, their mark), for a length not
    /// above zero where the row asks it, for a part number no part has or several makers have and for an accessory
    /// that a wire consumes. `docs` gets the documents a library part named by number needs.
    fn row_value(
        &self,
        q: &Q,
        field: &str,
        ty: &FieldType,
        positive: bool,
        (text, comma): (&str, Option<bool>),
        docs: &mut Vec<Value>,
    ) -> Result<Value, DraftMessage> {
        // A number typed with the unit the sheet writes after it is that number; a refusal quotes the text as typed.
        let typed = text.trim();
        let t = without_unit(field, typed);
        if t.is_empty() {
            return Ok(Value::Null);
        }
        // A size typed as a gauge (`AWG 18`, `250 kcmil`) where the format keeps square millimetres (a wire's, a
        // ferrule's, a clamp's) is its standard area, the measure every rule compares by (FT-2549).
        if unit_of(field) == Some("mm²")
            && !matches!(ty.inner(), FieldType::Csa)
            // csa-form: only a size typed as a gauge is turned into its area; one in mm² stays as typed.
            && let Some(c @ (ew_schema::Csa::Awg(_) | ew_schema::Csa::Kcmil(_))) = crate::output::given_csa(t, comma)
            && let Some(area) = c.area_mm2()
        {
            return Ok(Value::String(area.to_string()));
        }
        if is_part_ref(ty) {
            let (r, kind, more) = self.part_by_number(q, t).map_err(|why| said(field, why))?;
            if kind.is_consumable() {
                return Err(message(field, key!("error-part-accessory-kind"), &[t]));
            }
            docs.extend(more);
            return Ok(serde_json::to_value(r).expect("a reference has a JSON form"));
        }
        // A length is millimetres as the layout's fields take them (`6,2`, `22.5`), at least zero, above zero where the
        // row asks it, which a length of 0 or less is told in words of its own; anything else is no length.
        if matches!(ty.inner(), FieldType::Nm) {
            let declared = ew_derive::part_fields::field(field);
            let no_length = || match declared.filter(|_| in_metres(field)) {
                Some(f) => not_above_zero(field, f),
                None => message(field, key!("error-part-length"), &[typed]),
            };
            // A field in metres reads a bare number as metres, a length with its unit as that length.
            let read = if in_metres(field) {
                crate::output::read_metres(typed, comma)
            } else {
                crate::output::read_mm(t, comma)
            };
            let n = match read {
                Err(crate::output::TypedRefusal::TwoWays(why)) => return Err(said(field, why)),
                read => (read.ok().and_then(|n| i64::try_from(n).ok())).ok_or_else(no_length)?,
            };
            if n > 0 || (!positive && n == 0) {
                return Ok(Value::from(n));
            }
            return Err(match declared.filter(|_| positive) {
                Some(f) => not_above_zero(field, f),
                None => no_length(),
            });
        }
        // A list of lengths: each size above zero, a space or a comma and a space between two. A comma inside a size is
        // refused, since it could stand between two sizes or in one.
        if is_lengths(ty) {
            let mut out = Vec::new();
            for size in t.split_whitespace() {
                let size = size.trim_matches([',', ';']);
                let size = size.strip_suffix("mm").unwrap_or(size);
                if size.is_empty() {
                    continue;
                }
                if size.contains([',', ';']) {
                    return Err(message(field, key!("error-part-lengths-comma"), &[size]));
                }
                let n = match crate::output::read_mm(size, comma) {
                    Err(crate::output::TypedRefusal::TwoWays(why)) => return Err(said(field, why)),
                    read => read.ok().and_then(|n| i64::try_from(n).ok()),
                };
                match n {
                    Some(n) if n > 0 => out.push(Value::from(n)),
                    Some(_) => {
                        return Err(match ew_derive::part_fields::field(field) {
                            Some(f) => not_above_zero(field, f),
                            None => message(field, key!("error-part-length"), &[size]),
                        });
                    }
                    None => return Err(message(field, key!("error-part-length"), &[size])),
                }
            }
            return Ok(Value::Array(out));
        }
        let member = field.rsplit('.').next().unwrap_or(field);
        // The grid's own words, in the window's language.
        let value = self
            .parse_typed_text(ty, member, t, comma)
            .map_err(|e| said(field, quoting_typed(e.why(typed), t, typed)))?;
        Ok(value)
    }

    /// Sets a declared row's or table cell's text in `draft` and checks it; `None` when `field` is neither.
    pub(crate) fn set_row_text(
        &self,
        draft: &mut PartSheet,
        field: &str,
        text: &str,
    ) -> Option<Result<(), PartDraftError>> {
        let group = group_of(field)?;
        // A section the sheet does not let a person change says so, not that the sheet has no such field (FT-2546).
        if !draft.section_editable(group) {
            return Some(Err(PartDraftError::Refused(key!("reason-part-section-held"))));
        }
        let q = self.query();
        let mut pair = None;
        let (ty, positive) = if let Some(r) = draft.rows.iter_mut().find(|r| r.path == field) {
            r.text = text.to_owned();
            (r.ty.clone(), above_zero(field))
        } else {
            let (path, row, member) = cell(field)?;
            let t = draft.tables.iter_mut().find(|t| t.path == path)?;
            let c = t.columns.iter().position(|(m, _)| *m == member)?;
            let slot = t.rows.get_mut(row)?.get_mut(c)?;
            *slot = text.to_owned();
            if matches!(member, HOLE_KIND | HOLE_SIZE) {
                pair = hole_texts(t, row).map(|(k, s)| (format!("{path}[{row}].{HOLE_SIZE}"), k, s));
            }
            (t.columns[c].1.clone(), above_zero(&format!("{path}[].{member}")))
        };
        // A hole's kind is a choice of its words; its size is read with its kind, its message under the size.
        let result = self
            .row_value(&q, field, &ty, positive, (text, draft.comma), &mut Vec::new())
            .and_then(|v| match &pair {
                Some((at, kind, size)) => hole_of(at, kind, size).map(|_| v),
                None => Ok(v),
            });
        draft.messages.retain(|m| m.field != field);
        if let Some((at, _, _)) = &pair {
            draft.messages.retain(|m| m.field != *at);
        }
        Some(match result {
            Ok(_) => Ok(()),
            Err(m) => {
                draft.messages.push(m.clone());
                Err(PartDraftError::Field(m))
            }
        })
    }

    /// The draft's declared rows and tables written into `p` (checked again): a row's value replaces the member, an
    /// empty text leaves it out; a table's rows replace the list, each over the item it was opened from so that the
    /// members the editor does not show stay. A row or a table the part as written no longer has (Keep free in front
    /// of a part moved into the door's cut-out, a device's rows after Kind made it an enclosure) is not written: the
    /// sheet no longer shows it, so what was typed there is not the person's entry, and the part keeps what it had
    /// for it. The PLC section's rows are written over the section its form makes ([`Session::apply_plc_rows`]). Returns
    /// the documents the named library parts need.
    pub(crate) fn apply_rows(&self, draft: &PartSheet, p: &mut Part) -> Result<Vec<Value>, PartDraftError> {
        let base = p.clone();
        let docs = self.write_rows(draft, p, &|path| !of_plc(path))?;
        let written = p.clone();
        let gone = |path: &str| !holds(path, &written, draft);
        if draft.rows.iter().any(|d| row_changed(d) && gone(d.path))
            || draft.tables.iter().any(|d| table_changed(d) && gone(d.path))
        {
            *p = base;
            return self.write_rows(draft, p, &|path| !of_plc(path) && holds(path, &written, draft));
        }
        Ok(docs)
    }

    /// The PLC section's own rows (a station's I/O lengths, the outputs' ratings) written into the section of `p` that
    /// the PLC form made: the form makes the section anew, so its rows come after it. Nothing for a part without one.
    pub(crate) fn apply_plc_rows(&self, draft: &PartSheet, p: &mut Part) -> Result<(), PartDraftError> {
        if p.sections.plc.is_none() {
            return Ok(());
        }
        self.write_rows(draft, p, &of_plc).map(|_| ())
    }

    /// [`Session::apply_rows`] of the rows and tables whose path `shown` takes.
    fn write_rows(
        &self,
        draft: &PartSheet,
        p: &mut Part,
        shown: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<Value>, PartDraftError> {
        let q = self.query();
        let original = serde_json::to_value(&draft.original).unwrap_or(Value::Null);
        let mut json = serde_json::to_value(&*p).unwrap_or(Value::Null);
        let mut docs = Vec::new();
        // The tables written, each with the sheet's row of every item.
        let mut written: Vec<(&DraftTable, Vec<usize>)> = Vec::new();
        for d in draft
            .rows
            .iter()
            .filter(|d| row_changed(d) && draft.section_editable(d.group) && shown(d.path))
        {
            let value = self
                .row_value(
                    &q,
                    d.path,
                    &d.ty,
                    above_zero(d.path),
                    (&d.text, draft.comma),
                    &mut docs,
                )
                .map_err(PartDraftError::Field)?;
            set_at(&mut json, d.path, value);
        }
        // A pin renamed keeps its row: its key differs from the item it was opened from.
        let renamed = |d: &DraftTable| {
            d.key.is_some_and(|k| {
                let held = value_at(&original, d.path).and_then(Value::as_array);
                d.keys.iter().enumerate().any(|(i, name)| {
                    d.origin.get(i).copied().flatten().is_some_and(|o| {
                        held.and_then(|h| h.get(o))
                            .and_then(|item| item.get(k))
                            .and_then(Value::as_str)
                            != Some(name.as_str())
                    })
                })
            })
        };
        for d in draft
            .tables
            .iter()
            .filter(|d| draft.section_editable(d.group) && (table_changed(d) || renamed(d)) && shown(d.path))
        {
            let held = value_at(&original, d.path)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut items = Vec::with_capacity(d.rows.len());
            let mut rows = Vec::with_capacity(d.rows.len());
            for (i, texts) in d.rows.iter().enumerate() {
                let origin = d.origin.get(i).copied().flatten();
                // An added row nothing is typed in is no row; a pin's stands for its pin.
                if d.key.is_none() && origin.is_none() && texts.iter().all(|x| x.trim().is_empty()) {
                    continue;
                }
                // A port's row that names its port alone is not written (doc 07 §5.14.1 rule 1).
                let named_alone = |c: usize| {
                    texts
                        .iter()
                        .enumerate()
                        .all(|(k, x)| k == c || x.trim().is_empty())
                };
                if d.path == crate::part_pneumatic::PORTS
                    && d.columns
                        .iter()
                        .position(|(m, _)| *m == "designation")
                        .is_some_and(named_alone)
                {
                    continue;
                }
                let mut item = origin
                    .and_then(|o| held.get(o).cloned())
                    .unwrap_or_else(|| Value::Object(Map::new()));
                // A pin's row is that pin: its index and its name, which the pins give (a new pin's, a renamed one's).
                if let Some(key) = d.key
                    && let Some(pin) = draft.pins.iter().find(|p| d.keys.get(i) == Some(&p.name))
                {
                    set_at(&mut item, "idx", Value::from(pin.idx));
                    set_at(&mut item, key, Value::String(pin.name.clone()));
                }
                let opened = origin.and_then(|o| d.opened.get(o));
                // A hole's row, new or changed, gives every cell; its kind and size are written together.
                if d.hole && opened != Some(texts) {
                    if let Some(c) = texts.iter().position(|x| x.trim().is_empty()) {
                        return Err(PartDraftError::Field(hole_incomplete(d, i, texts, c)));
                    }
                    let (kind, size) = hole_texts(d, i).unwrap_or_default();
                    let hole = hole_of(&format!("{}[{i}].{HOLE_SIZE}", d.path), &kind, &size)
                        .map_err(PartDraftError::Field)?;
                    set_at(
                        &mut item,
                        HOLE,
                        serde_json::to_value(hole).expect("a hole has a JSON form"),
                    );
                }
                for (c, ((m, ty), text)) in d.columns.iter().zip(texts).enumerate() {
                    // A cell as it was opened keeps its item's value; the hole's cells are written above.
                    if opened.and_then(|o| o.get(c)) == Some(text) || matches!(*m, HOLE_KIND | HOLE_SIZE) {
                        continue;
                    }
                    let field = format!("{}[{i}].{m}", d.path);
                    let positive = above_zero(&format!("{}[].{m}", d.path));
                    let mut value = self
                        .row_value(&q, &field, ty, positive, (text, draft.comma), &mut docs)
                        .map_err(PartDraftError::Field)?;
                    // A variant's own words are written as the part's are; emptied, the variant follows the part's.
                    if (d.path, *m) == ("variants", "description")
                        && let (Some(typed), Some(held)) = (value.as_str(), item.get(*m))
                        && let Ok(held) = serde_json::from_value::<MlText>(held.clone())
                    {
                        let words = self.described(&held, draft.new, &[(None, typed)]);
                        value = serde_json::to_value(words).expect("a text has a JSON form");
                    }
                    set_at(&mut item, m, value);
                }
                // A row that lacks a value its item needs (an accessory's quantity, a variant's name) is refused at
                // that cell, which names it. A variant without a description of its own follows the part's.
                if let Some((m, _)) = d.columns.iter().find(|(m, ty)| {
                    !ty.is_optional()
                        && !matches!(ty.inner(), FieldType::Bool)
                        && !matches!(*m, HOLE_KIND | HOLE_SIZE)
                        && (d.path, *m) != ("variants", "description")
                        && value_at(&item, m).is_none_or(Value::is_null)
                }) {
                    return Err(PartDraftError::Field(message(
                        &format!("{}[{i}].{m}", d.path),
                        key!("error-part-cell-needed"),
                        &[&(i + 1).to_string()],
                    )));
                }
                items.push(item);
                rows.push(i);
            }
            // A table that held nothing and gives nothing (the drawn ports' rows of their port alone) makes no section.
            if items.is_empty() && held.is_empty() {
                continue;
            }
            set_at(&mut json, d.path, Value::Array(items));
            written.push((d, rows));
        }
        if draft.section_editable(Group::Cabinet) {
            apply_front(draft, &mut json)?;
        }
        if draft.section_editable(Group::Gland) {
            check_gland(&json)?;
        }
        check_position_range(&json)?;
        // The one reader of what was typed: it puts each keyed list in the order of its keys, whatever order its rows have.
        *p = ew_schema::from_value_typed(&json).map_err(|e| {
            PartDraftError::Field(
                value_lacking(draft, &json)
                    .or_else(|| row_refusal(&e, &written))
                    .unwrap_or_else(|| said("rows", crate::schema_error_text(&e))),
            )
        })?;
        Ok(docs)
    }
}

/// The refusal at the row whose value the part as typed, `json`, cannot be without: a group of values that has others and
/// lacks that one (a wire's colour without its cross-section).
fn value_lacking(draft: &PartSheet, json: &Value) -> Option<DraftMessage> {
    draft.rows.iter().find_map(|d| {
        let (group, member) = d.path.rsplit_once('.')?;
        let lacks = value_at(json, group)?.get(member).is_none_or(Value::is_null);
        let needed = !d.ty.is_optional() && !matches!(d.ty.inner(), FieldType::Bool);
        let word = ew_derive::part_fields::field(d.path).map(|f| ew_derive::part_fields::word_in(f.word))?;
        (lacks && needed).then(|| said(d.path, text!("error-part-value-needed", word)))
    })
}

/// The refusal at the row of the tables `written` (each with the sheet's row of every item) that the reader's error `e`
/// is about: at its cell, else at its first one, whose word names the table. `None` where it is about no row.
fn row_refusal(e: &ew_schema::SchemaError, written: &[(&DraftTable, Vec<usize>)]) -> Option<DraftMessage> {
    let path = e.path()?;
    written.iter().find_map(|(d, rows)| {
        let below = path.strip_prefix(&format!("/{}/", d.path.replace('.', "/")))?;
        let mut steps = below.split('/');
        let row = *rows.get(steps.next()?.parse::<usize>().ok()?)?;
        let member = steps.next();
        let columns = || d.columns.iter().map(|(m, _)| *m);
        let column = columns()
            .find(|m| Some(*m) == member)
            .or_else(|| columns().next())?;
        let n = (row + 1).to_string();
        let field = ew_derive::part_fields::field(&format!("{}[].{column}", d.path))?;
        let word = ew_derive::part_fields::word_in(field.word);
        let text = match e {
            ew_schema::SchemaError::DuplicateKey { key, .. } if member.is_none() => {
                text!("error-part-row-twice", n, word, key.clone())
            }
            _ => text!("error-part-row", n, word, crate::schema_reason(e)),
        };
        Some(said(&format!("{}[{row}].{column}", d.path), text))
    })
}

/// Whether part `part` of sheet `sheet` has the declared row or table `path` (`mech.width`, `accessories`): one of its
/// fields is among those the sheet shows of it ([`PartSheet::fields`]).
fn holds(path: &str, part: &Part, sheet: &PartSheet) -> bool {
    let list = format!("{path}[].");
    sheet
        .fields(part)
        .iter()
        .any(|f| f.path == path || f.path.starts_with(&list))
}

/// Whether the declared row or table `path` stands in the PLC section's group.
fn of_plc(path: &str) -> bool {
    group_of(path) == Some(Group::Plc)
}

/// `text` with a comma where `comma` asks for it and it is a number's, of type `ty` (`None`: a technical value or a
/// hole's size). The sheet asks for it for a stored value left as it was opened: the draft keeps the point, which a
/// parts file reads and a list of lengths needs (a comma ends a size there), and a text typed since stays as typed, so
/// that a `1.500` the sheet asks about is not shown as `1,500`.
fn shown<'a>(ty: Option<&FieldType>, text: &'a str, comma: bool) -> Cow<'a, str> {
    let number = ty.is_none_or(|t| {
        matches!(
            t.inner(),
            FieldType::Nm | FieldType::Dec3 | FieldType::Quantity | FieldType::Csa
        )
    });
    if comma && number {
        Cow::Owned(ew_l10n::render::decimal_with_comma(text))
    } else {
        Cow::Borrowed(text)
    }
}

/// Whether a row's text differs from the one it was opened with.
fn row_changed(d: &DraftRow) -> bool {
    d.text != d.opened
}

/// Whether a table's rows, or their order, differ from those it was opened with.
fn table_changed(d: &DraftTable) -> bool {
    d.rows != d.opened || d.origin.iter().enumerate().any(|(i, o)| *o != Some(i))
}

/// Whether the declared field `path` (a list's item member as `[]`) is a length that must be above zero.
fn above_zero(path: &str) -> bool {
    ew_derive::part_fields::field(path).is_some_and(|f| f.limit == Limit::AboveZero)
}

/// The refusal at `at` of a length of 0 or less typed for field `f`, which is above zero: the field's own sentence
/// ([`PartField::refusal`]), else it is a length, too small, said with the field's word ("For piston diameter, give a
/// length larger than 0 mm, such as 32.").
pub(crate) fn not_above_zero(at: &str, f: &PartField) -> DraftMessage {
    let text = match f.refusal {
        Some(key) => ew_derive::part_fields::word(key),
        None => text!("error-part-above-zero", ew_derive::part_fields::word_in(f.word)),
    };
    said(at, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every member of a part's schema has its one row in the declaration ([`PART_FIELDS`]), a reference to another
    /// part one row for its three members, a list of lengths typed as one text one row, and every row names a member or
    /// a named technical value: a member added to the schema fails here until it says where a person enters it and what
    /// reads it.
    #[test]
    fn every_member_of_a_part_has_its_row() {
        let catalogue = crate::output::library_fields(Kind::Part);
        // The part's own members, not the copy's (its IDs, version and hash); what it took from a file (`as_read`) is
        // the program's memory, no value of the part (doc 14 §5.2.3).
        let schema = serde_json::to_value(schemars::schema_for!(Part)).expect("a schema");
        let own = schema["properties"].as_object().expect("the part's members");
        let member = |path: &str| {
            let member = path.split(['.', '[']).next().unwrap_or(path);
            member != "as_read" && own.contains_key(member)
        };
        let part_ref = |path: &str| catalogue.iter().any(|f| f.path == path && is_part_ref(&f.ty));
        // The payload of a tagged value is read and entered with its value, not as a member of its own.
        let tagged = |path: &str| {
            catalogue.iter().any(|f| {
                matches!(f.ty.inner(), FieldType::Variant(_)) && path.starts_with(&format!("{}.", f.path))
            })
        };
        for f in catalogue
            .iter()
            .filter(|f| member(&f.path) && !f.ty.is_container() && !tagged(&f.path))
        {
            let parent = f.path.rsplit_once('.').map(|(p, _)| p).filter(|p| part_ref(p));
            let rows = PART_FIELDS
                .iter()
                .filter(|r| {
                    let whole = f
                        .path
                        .strip_suffix("[]")
                        .filter(|_| matches!(f.ty.inner(), FieldType::Nm));
                    r.path == f.path || Some(r.path) == parent || Some(r.path) == whole
                })
                .count();
            assert_eq!(rows, 1, "{} has {rows} rows in the declaration", f.path);
        }
        for r in PART_FIELDS {
            let named = r.path.starts_with("tech_data.");
            assert!(
                named || catalogue.iter().any(|f| f.path == r.path),
                "{} is no member of a part",
                r.path
            );
        }
    }

    #[test]
    fn a_cell_field_reads_its_list_row_and_member() {
        assert_eq!(cell("accessories[2].qty"), Some(("accessories", 2, "qty")));
        assert_eq!(cell("mech.width"), None);
    }

    #[test]
    fn setting_null_removes_the_member_and_an_emptied_object() {
        let mut v = serde_json::json!({"mech": {"width": 5}});
        set_at(&mut v, "mech.width", Value::Null);
        assert_eq!(v, serde_json::json!({}));
        set_at(&mut v, "sections.wire.csa", serde_json::json!("1.5"));
        assert_eq!(v, serde_json::json!({"sections": {"wire": {"csa": "1.5"}}}));
    }
}
