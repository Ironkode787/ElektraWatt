// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is saved is what was typed (doc 07 §5.4, §5.6). One walk makes a part of every start the Parts place offers
//! ([`ew_api::parts::STARTS`]) with each group its sheet shows or offers, alone and all together, as the sheet makes it:
//! the same calls the window's `parts.*` actions make, a value in every field of the declaration
//! ([`ew_api::part_fields::PART_FIELDS`]) and of every form. Each part is saved into My parts and the project; the
//! project and the library are closed and opened again, the part saved once more from My parts, and every field is
//! compared with what was typed. A field typed one value at a time that the walk cannot fill is a finding by its name,
//! as is a field that comes back changed, empty or moved.

use std::collections::BTreeMap;

use crate::common;

use ew_api::part_box::{Dir4, EDIT_STEP, PinsFrom, pin_roles};
use ew_api::part_fields::{Entry, Group, PART_FIELDS};
use ew_api::{PartSheet, Session, SessionOptions};
use ew_ids::Uuid;
use serde_json::Value;

/// A part the walk made: what it is called in a finding, its number, its sheet as typed before Save and the part that
/// sheet read, as JSON.
struct Made {
    label: String,
    groups: Vec<Group>,
    number: String,
    item: Uuid,
    sheet: PartSheet,
    part: Value,
}

/// The walk's findings, each in words: a field it could not fill, one that came back otherwise.
#[derive(Default)]
struct Findings(Vec<String>);

impl Findings {
    fn say(&mut self, line: String) {
        self.0.push(line);
    }
}

/// The parts other parts name (a cabinet's plate, what a part comes with): their numbers.
const PLATE: &str = "WALK-PLATE";
const GOES_WITH: &str = "WALK-ACC";

/// A sheet being typed into as the window types: each change read again, as `parts.field` does after it.
struct Typing<'s> {
    s: &'s Session,
    d: PartSheet,
    /// Counts the values typed, so that no two fields get the same one and a value moved to another field shows.
    k: usize,
    /// The walk fills the PLC group too.
    plc: bool,
}

/// A valve terminal's range of positions, which the walk leaves out beside PLC data ([`Typing::plc`]).
const RANGE: &str = "sections.fluid.position_range";

impl Typing<'_> {
    /// Types `text` into `field`; the refusal's words where it does not read.
    fn set(&mut self, field: &str, text: &str) -> Result<(), String> {
        let out = self.s.set_draft_field(&mut self.d, field, text);
        self.s.reread(&mut self.d);
        self.k += 1;
        match out {
            Ok(()) => Ok(()),
            Err(e) => {
                // A text refused stays in the field; the next try replaces it.
                Err(format!("{e:?}"))
            }
        }
    }

    /// Types the first of `texts` that reads into `field`; the finding where none does.
    fn set_any(&mut self, field: &str, texts: &[String], found: &mut Findings, label: &str) {
        let mut why = String::from("no value to try");
        for t in texts {
            match self.set(field, t) {
                Ok(()) => return,
                Err(e) => why = e,
            }
        }
        found.say(format!(
            "{label}: the walk cannot fill {field} ({texts:?}: {why})"
        ));
    }
}

/// The texts to try in a declared row or cell of type `ty` at `path`: a value no other field gets (`k`) where the type
/// allows one.
fn candidates(ty: &ew_api::output::FieldType, path: &str, k: usize, cell: bool) -> Vec<String> {
    use ew_api::output::FieldType as T;
    let n = k % 7;
    match ty.inner() {
        T::Text | T::Ident | T::MlText => vec![format!("W{k}")],
        T::Bool => vec!["yes".into()],
        T::Int { min, max } => {
            let v = (min.unwrap_or(1).max(1) + i64::try_from(n).unwrap_or(0)).min(max.unwrap_or(i64::MAX));
            vec![v.to_string()]
        }
        T::Dec3 => vec![format!("{}.25", 1 + n)],
        T::Csa => vec![format!("{}.5", 1 + k % 3)],
        // A cell's length is small, so a hole lies on the front; a row's is large and its own.
        T::Nm if cell => vec![format!("{}", 2 + k % 9)],
        T::Nm => vec![format!("{}", 200 + k)],
        // A list of lengths typed as one text.
        T::List(item) if matches!(item.inner(), T::Nm) => vec![format!("{}, 6", 200 + k)],
        T::Quantity => ["V", "bar", "A", "W", "°C", "l/min"]
            .iter()
            .map(|u| format!("{} {}", 2 + n, ew_api::unit_of(path).unwrap_or(u)))
            .collect(),
        T::Date => vec!["2026-03-04".into()],
        T::Colour => vec![["BK", "BN", "BU", "GY"][k % 4].to_owned()],
        T::Enum { options } => options.clone(),
        // A reference to another part, by its number.
        T::Group(m) if m.iter().any(|c| c.name == "item") => vec![PLATE.into(), GOES_WITH.into()],
        _ => Vec::new(),
    }
}

/// Fills the declared rows and tables of `group` that the sheet shows, in rounds, as a row shown by another's value
/// (a cut-out's holes after the mounting) comes.
fn fill_declared(t: &mut Typing<'_>, group: Group, found: &mut Findings, label: &str) {
    let mut done: Vec<String> = Vec::new();
    for _ in 0..4 {
        let rows: Vec<(String, ew_api::output::FieldType)> = (t.d.rows.iter())
            .filter(|r| r.group == group && t.d.shows(r.path) && t.d.section_editable(r.group))
            .filter(|r| !done.iter().any(|d| d == r.path))
            .map(|r| (r.path.to_owned(), r.ty.clone()))
            .collect();
        let tables: Vec<String> = (t.d.tables.iter())
            .filter(|x| x.group == group && t.d.shows(x.path) && t.d.section_editable(x.group))
            .filter(|x| !done.iter().any(|d| d == x.path))
            .map(|x| x.path.to_owned())
            .collect();
        if rows.is_empty() && tables.is_empty() {
            return;
        }
        for (path, ty) in rows {
            // A valve terminal's range holds its count, typed before it (Save refuses one that leaves it out): from 1
            // to that count; none beside the walk's PLC data, which is a module's (4 DI, 2 DO) and not the solenoids
            // of a terminal's positions, so Save refuses any range there.
            let texts = match path.as_str() {
                _ if path.starts_with(RANGE) && t.plc => Vec::new(),
                "sections.fluid.position_range.min" => vec!["1".to_owned()],
                "sections.fluid.position_range.max" => {
                    let part = t.s.sheet_part(&t.d);
                    let count = part.sections.fluid.and_then(|f| f.positions).unwrap_or(1);
                    vec![count.to_string()]
                }
                _ => candidates(&ty, &path, t.k, false),
            };
            if !texts.is_empty() {
                t.set_any(&path, &texts, found, label);
            }
            done.push(path);
        }
        for path in tables {
            fill_table(t, &path, found, label);
            done.push(path);
        }
    }
}

/// Fills every cell of table `path`: a row added where the table's rows are the person's, every row of the pins'.
fn fill_table(t: &mut Typing<'_>, path: &str, found: &mut Findings, label: &str) {
    let keyed = t.d.table(path).is_some_and(|x| x.key.is_some());
    if !keyed && !t.d.add_table_row(path) {
        found.say(format!("{label}: the walk cannot add a row to {path}"));
        return;
    }
    let Some(table) = t.d.table(path).cloned() else {
        return;
    };
    let rows = if keyed {
        0..table.rows.len()
    } else {
        table.rows.len() - 1..table.rows.len()
    };
    for i in rows {
        for (column, ty) in &table.columns {
            let field = format!("{path}[{i}].{column}");
            let texts = match *column {
                ew_api::HOLE_KIND => ew_api::HoleKind::ALL
                    .iter()
                    .map(|k| k.word().to_owned())
                    .take(1)
                    .collect(),
                ew_api::HOLE_SIZE => vec!["Ø 22".into(), "M5".into()],
                _ => candidates(ty, &format!("{path}[].{column}"), t.k, true),
            };
            t.set_any(&field, &texts, found, label);
        }
    }
}

/// The text of a member of one of the sheet's own forms (the identity's, the network ports', the PLC's, the cable's),
/// `n` the part's place in the walk; `None` for a member the walk does not know, which is a finding by its name.
fn form_text(field: &str, n: usize, number: &str) -> Option<String> {
    let member = field.rsplit('.').next().unwrap_or(field);
    let form = field.split('.').next().unwrap_or(field);
    Some(match (form, member) {
        (_, "manufacturer") => "Walk".into(),
        (_, "part_number") => number.into(),
        (_, "type_designation") => format!("TD-{n}"),
        (_, "order_number") => format!("ON-{n}"),
        (_, "gtin") => format!("40{n:011}"),
        (_, "description") => format!("Made by the walk {n}"),
        (_, "category") => "Walk/Own/Part".into(),
        (_, "accessory_kind") => "cover".into(),
        ("bus", "interface") => "X5".into(),
        ("bus", "port_label") => "P1R".into(),
        ("bus", "bus") => "profinet".into(),
        ("bus", "role") => "device".into(),
        ("bus", "ports") => "2".into(),
        ("bus", "termination") => "on".into(),
        ("plc", "kind") => "di".into(),
        ("plc", "count") => "4".into(),
        ("plc", "kind2") => "do".into(),
        ("plc", "count2") => "2".into(),
        ("plc", "data_type") => "Bool".into(),
        ("plc", "designation") => "Ch{n}".into(),
        ("plc", "pin_of") => "X1:{n+1}".into(),
        ("plc", "l_plus") => "L+".into(),
        ("plc", "m") => "M".into(),
        ("plc", "slots") => "1-8".into(),
        ("plc", "max_modules") => "8".into(),
        ("cable", "bus") => "profinet".into(),
        ("cable", "cores") => "4".into(),
        // As the field shows it: with its unit.
        ("cable", "csa") => "0.5 mm\u{b2}".into(),
        ("cable", "pe") => "false".into(),
        ("cable", "marking") => "own".into(),
        ("cable", "shield") => "true".into(),
        ("cable", "diameter") => "6.5".into(),
        _ => return None,
    })
}

/// Types one of the sheet's form fields (`plc.count`) by [`form_text`].
fn fill_form(t: &mut Typing<'_>, field: &str, n: usize, number: &str, found: &mut Findings, label: &str) {
    match form_text(field, n, number) {
        Some(text) => t.set_any(field, &[text], found, label),
        None => found.say(format!("{label}: the walk knows no value for {field}")),
    }
}

/// Fills group `group` of the sheet as its form or its declared rows take it.
fn fill(t: &mut Typing<'_>, group: Group, n: usize, number: &str, found: &mut Findings, label: &str) {
    match group {
        Group::Identity => {
            for f in ew_api::identity_fields().filter(|f| !matches!(*f, "kind" | "unit")) {
                // What strip accessory a part is: a row of an accessory part only, as the sheet shows it.
                if f == "accessory_kind" && t.d.text("kind") != "accessory" {
                    continue;
                }
                fill_form(t, f, n, number, found, label);
            }
        }
        Group::Technical => {
            for (key, _) in t.d.tech_rows() {
                let text = match ew_api::unit_of(&format!("tech:{key}")) {
                    Some(unit) => format!("{} {unit}", 3 + t.k % 7),
                    None => format!("W{}", t.k),
                };
                t.set_any(&format!("tech:{key}"), &[text], found, label);
            }
            // A free row of his own.
            t.set_any("tech:walk_note", &[format!("Free{}", t.k)], found, label);
        }
        Group::Ports => {
            if t.d.bus.is_empty() {
                t.d.add_bus_row();
            }
            let role = t.d.bus[0].role.clone();
            for m in ew_api::bus_members() {
                let field = format!("bus.0.{m}");
                // A start's role stays its role (a CPU leads its bus).
                if m == "role" && !role.is_empty() {
                    continue;
                }
                fill_form(t, &field, n, number, found, label);
            }
        }
        Group::Plc => {
            if t.d.plc.role.trim().is_empty() {
                t.set_any("plc.role", &["module".into()], found, label);
            }
            for m in ew_api::PLC_MEMBERS.iter().filter(|m| **m != "role") {
                fill_form(t, &format!("plc.{m}"), n, number, found, label);
            }
            // What the form does not ask for, a row each.
            fill_declared(t, Group::Plc, found, label);
            // A pin of his own beside the channels', which the role never drops.
            let pe = t.d.add_pin(Some("PE"));
            if let Err(e) = t.d.set_pin(pe, None, Some("pe"), None) {
                found.say(format!("{label}: the walk cannot give PE its potential: {e:?}"));
            }
            t.s.reread(&mut t.d);
        }
        Group::Cable => {
            for m in ew_api::CABLE_MEMBERS {
                fill_form(t, &format!("cable.{m}"), n, number, found, label);
            }
            for i in 0..t.d.cable.table.len() {
                t.set_any(&format!("cable.core.{i}"), &[format!("C{}", i + 1)], found, label);
                let colour = ["BK", "BN", "BU", "GY", "WH", "RD", "VT", "PK"][i % 8];
                t.set_any(&format!("cable.colour.{i}"), &[colour.into()], found, label);
            }
            // What the form does not ask for, a row each.
            fill_declared(t, Group::Cable, found, label);
        }
        Group::Schematic => schematic(t, found, label),
        g => fill_declared(t, g, found, label),
    }
}

/// On the schematic as the sheet asks for it: a terminal's three levels, a device's two pieces with their pins, a
/// box's pins with what they carry, laid out on the box.
fn schematic(t: &mut Typing<'_>, found: &mut Findings, label: &str) {
    if t.d.drawn_as_levels() {
        t.set_any(
            "levels",
            &[ew_api::part_pieces::MOST_LEVELS.to_string()],
            found,
            label,
        );
    } else if t.d.drawn_as_pieces() {
        let kinds: Vec<String> = ew_api::part_pieces::piece_kinds()
            .into_iter()
            .map(|k| k.key.to_owned())
            .filter(|k| !ew_api::part_pieces::piece_pins(k).is_empty())
            .take(2)
            .collect();
        // A start's own pieces (a valve's function and coil) are typed over; more are added.
        for (i, what) in kinds.iter().enumerate() {
            if i >= t.d.pieces.len() {
                t.d.add_piece();
            }
            t.set_any(
                &format!("pieces[{i}].what"),
                std::slice::from_ref(what),
                found,
                label,
            );
            let pins: Vec<String> = (0..ew_api::part_pieces::piece_pins(what).len())
                .map(|k| format!("P{i}{k}"))
                .collect();
            t.set_any(&format!("pieces[{i}].pins"), &[pins.join(", ")], found, label);
        }
    } else if t.d.pins_from() != Some(PinsFrom::Symbol) {
        let roles = pin_roles();
        for (k, name) in ["W1", "W2", "W3"].into_iter().enumerate() {
            let idx = t.d.add_pin(Some(name));
            let role = roles.get(k).cloned().unwrap_or_default();
            if let Err(e) = t.d.set_pin(idx, None, Some(&role), None) {
                found.say(format!(
                    "{label}: the walk cannot give {name} the potential {role}: {e:?}"
                ));
            }
        }
        if t.d.places_pins() {
            t.d.size_box(6 * EDIT_STEP, 5 * EDIT_STEP, false, false);
            if let Some(idx) = t.d.pins.first().map(|p| p.idx) {
                t.d.place_pin(idx, Dir4::Right, 2 * EDIT_STEP);
            }
        }
        t.s.reread(&mut t.d);
    }
}

/// Every value at `path` of `json` (`cp_pattern[].csa_min` each pin's, `tech_data.power` the technical value's), as the
/// sheet words it ([`Session::part_value_text`]: a part named by its number), so that a library's copy and the project's
/// compare.
fn values_at(s: &Session, json: &Value, path: &str) -> Vec<String> {
    if let Some(key) = path.strip_prefix("tech_data.") {
        return (json["tech_data"].as_array().into_iter().flatten())
            .filter(|t| t["key"] == key)
            .map(|t| t["value"].to_string())
            .collect();
    }
    let mut values: Vec<&Value> = vec![json];
    for segment in path.split('.') {
        let (name, list) = segment.strip_suffix("[]").map_or((segment, false), |n| (n, true));
        values = values
            .into_iter()
            .filter_map(|v| v.get(name))
            .flat_map(|v| match (list, v.as_array()) {
                (true, Some(items)) => items.iter().collect(),
                _ => vec![v],
            })
            .collect();
    }
    values
        .into_iter()
        .map(|v| match s.part_value_text(path, v) {
            Some((text, _)) if !text.is_empty() || v.is_null() => text,
            _ => v.to_string(),
        })
        .collect()
}

/// Whether every value at `path` is something: the list's items each have it, and a member out of a list is there.
fn filled(s: &Session, json: &Value, path: &str) -> bool {
    let values = values_at(s, json, path);
    let in_list = path.contains("[]");
    (in_list || !values.is_empty()) && values.iter().all(|v| !v.is_empty() && v != "null" && v != "[]")
}

/// The groups of a new part of start `start` that the walk fills: those its sheet shows and those it offers to add,
/// where it is the person's to fill; About (where the part came from) is the Save's.
fn groups_of(s: &Session, start: &'static ew_api::parts::Start) -> Vec<Group> {
    let d = s.start_sheet(start).expect("a sheet of every start");
    let mut out: Vec<Group> = d.sections().into_iter().chain(d.groups_to_add()).collect();
    out.retain(|g| !matches!(g, Group::Identity | Group::About));
    out.sort();
    out.dedup();
    out
}

/// Makes the part of start `start` with the groups `groups` filled, numbered `number`; what it lacks in the fields typed
/// one value at a time are findings.
fn make(
    s: &mut Session,
    start: &'static ew_api::parts::Start,
    groups: &[Group],
    n: usize,
    found: &mut Findings,
) -> Made {
    let number = format!("WALK-{n}");
    let label = format!("{number} ({} with {groups:?})", start.name);
    let mut t = Typing {
        s: &*s,
        d: s.start_sheet(start).expect("a sheet"),
        k: n * 100,
        plc: groups.contains(&Group::Plc),
    };
    for g in groups {
        if t.d.groups_to_add().contains(g) {
            t.d.added.push(*g);
        }
    }
    fill(&mut t, Group::Identity, n, &number, found, &label);
    for g in groups {
        fill(&mut t, *g, n, &number, found, &label);
    }
    let d = t.d;
    if let Some(m) = d.messages.first() {
        found.say(format!("{label}: the sheet does not read: {m:?}"));
    }
    let part = serde_json::to_value(s.sheet_part(&d)).expect("JSON");
    // Every field typed one value at a time, or a column of a table, has its value where the part has the field (the
    // identity's are compared as typed).
    for f in PART_FIELDS
        .iter()
        .filter(|f| matches!(f.entry, Entry::Field | Entry::Column(_)) && groups.contains(&f.group))
        .filter(|f| !(f.path.starts_with(RANGE) && groups.contains(&Group::Plc)))
    {
        let shape: ew_schema::Part = serde_json::from_value(part.clone()).expect("a part");
        if f.has.holds(&shape, &s.part_fndefs(&s.query(), &shape)) && !filled(s, &part, f.path) {
            found.say(format!(
                "{label}: the walk cannot fill {} ({:?})",
                f.path, f.group
            ));
        }
    }
    let item = d.copy;
    match s.new_part_command(&d) {
        Ok(made) => run(s, &made.command),
        Err(e) => found.say(format!("{label}: Save refuses: {e:?}")),
    }
    Made {
        label,
        groups: groups.to_vec(),
        number,
        item,
        sheet: d,
        part,
    }
}

fn run(s: &mut Session, cmd: &ew_api::AnyCommand) {
    match s.execute(cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => {
            let p = s.preview(cmd).expect("a preview");
            s.commit(p).expect("committed");
        }
        other => {
            other.expect("committed");
        }
    }
}

/// Compares the part `m` as it came back (`sheet`, its stored item `json`) with what was typed: every declared field's
/// values, every field typed into the sheet's forms and rows, its pins, pieces, levels and box.
fn compare(s: &Session, m: &Made, sheet: &PartSheet, json: &Value, place: &str, found: &mut Findings) {
    for f in PART_FIELDS
        .iter()
        .filter(|f| f.group != Group::About && f.entry != Entry::Form(ew_api::part_fields::Form::Maker))
    {
        let (typed, back) = (values_at(s, &m.part, f.path), values_at(s, json, f.path));
        if typed != back {
            found.say(format!(
                "{} in {place}: {} was {typed:?}, came back {back:?}",
                m.label, f.path
            ));
        }
    }
    let texts = |d: &PartSheet| -> BTreeMap<String, String> {
        let mut out: BTreeMap<String, String> = (d.fields.iter().map(|(f, t)| ((*f).to_owned(), t.clone())))
            .chain(d.tech.iter().map(|(k, v)| (format!("tech:{k}"), v.clone())))
            .chain(d.rows.iter().map(|r| (r.path.to_owned(), r.text.clone())))
            .collect();
        for t in &d.tables {
            for (i, row) in t.rows.iter().enumerate() {
                for ((c, _), text) in t.columns.iter().zip(row) {
                    out.insert(format!("{}[{i}].{c}", t.path), text.clone());
                }
            }
        }
        out.retain(|_, t| !t.is_empty());
        out
    };
    let (typed, back) = (texts(&m.sheet), texts(sheet));
    for (field, text) in &typed {
        if back.get(field) != Some(text) {
            found.say(format!(
                "{} in {place}: {field} was typed {text:?}, reads {:?}",
                m.label,
                back.get(field)
            ));
        }
    }
    // The forms of the groups typed into, each as the sheet holds it.
    let pins = |d: &PartSheet| {
        format!(
            "{:?}",
            d.pins.iter().map(|p| (&p.name, &p.role)).collect::<Vec<_>>()
        )
    };
    // A part draws its pieces or its levels where the sheet asks for them: a PLC card's channels give its pins.
    let pieces = |d: &PartSheet| format!("{:?}", d.drawn_as_pieces().then_some(&d.pieces));
    let levels = |d: &PartSheet| format!("{:?}", d.drawn_as_levels().then_some(&d.levels));
    // The cable section as typed: the held core a row was opened from is the editor's, not what was typed.
    let cable = |d: &PartSheet| {
        let mut c = d.cable.clone();
        c.table.iter_mut().for_each(|r| r.held = None);
        format!("{c:?}")
    };
    let forms: [Form; 6] = [
        ("pins", &[Group::Schematic, Group::Plc], pins),
        ("pieces", &[Group::Schematic], pieces),
        ("levels", &[Group::Schematic], levels),
        ("network ports", &[Group::Ports], |d| format!("{:?}", d.bus)),
        ("PLC", &[Group::Plc], |d| format!("{:?}", d.plc)),
        ("cable", &[Group::Cable], cable),
    ];
    for (form, groups, of) in forms {
        if groups.iter().any(|g| m.groups.contains(g)) && of(&m.sheet) != of(sheet) {
            found.say(format!(
                "{} in {place}: {form} were {}, came back {}",
                m.label,
                of(&m.sheet),
                of(sheet)
            ));
        }
    }
}

/// A form of the sheet compared after Save: its name, the groups it is typed in, and its state as text.
type Form = (&'static str, &'static [Group], fn(&PartSheet) -> String);

/// The stored item of part `item` of library `lib`, as JSON.
fn library_item(s: &Session, lib: Uuid, item: Uuid) -> Option<Value> {
    s.libraries()
        .documents(lib, ew_schema::Kind::Part)
        .into_iter()
        .find_map(|d| match d {
            ew_schema::LibDocument::Part(c) if c.item_id.as_uuid() == item => {
                serde_json::to_value(&c.item).ok()
            }
            _ => None,
        })
}

#[test]
fn every_kind_of_part_with_every_section_is_saved_as_typed() {
    let tmp = ew_testdir::Tmp::new("saved-as-typed");
    let dir = tmp.0.join("walk.ew");
    let store = || {
        let mut store = ew_api::StoreOptions::new("0.0.0-test");
        store.state_dir = Some(tmp.0.join("state"));
        store
    };
    let options = || SessionOptions {
        libraries: Some(common::tiers(&tmp.0)),
        ..SessionOptions::default()
    };
    let mut s = Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        options(),
    )
    .expect("a new project");
    s.create(&dir, store()).expect("written");
    let mut found = Findings::default();
    // The parts the others name: a plate for a cabinet, an accessory for what a part comes with.
    for (start, number) in [("plate", PLATE), ("accessory", GOES_WITH)] {
        let mut d = s
            .start_sheet(ew_api::parts::start_named(start).expect(start))
            .expect("a sheet");
        for (f, v) in [("manufacturer", "Walk"), ("part_number", number)] {
            s.set_draft_field(&mut d, f, v).expect(f);
        }
        let made = s.new_part_command(&d).expect("saved");
        run(&mut s, &made.command);
    }
    let mut made: Vec<Made> = Vec::new();
    for start in ew_api::parts::STARTS {
        let groups = groups_of(&s, start);
        let alone = groups.iter().map(|g| vec![*g]);
        for combo in alone.chain(std::iter::once(groups.clone())) {
            let n = made.len() + 1;
            made.push(make(&mut s, start, &combo, n, &mut found));
        }
    }
    s.save().expect("saved");
    s.close();
    // The project opened again, and the library on its own.
    let (s, _) = Session::open(&dir, store(), options(), ew_api::Recovery::Keep).expect("opens again");
    let mut mine = Session::libraries_only(options(), None);
    let ids = mine.ids();
    let lib = ew_api::eplan::user_parts_library(mine.libraries_mut(), &ids).expect("My parts");
    for m in &made {
        let q = s.query();
        match (q.parts().iter()).find(|(_, c)| c.item.part_number.as_str() == m.number) {
            Some((copy, c)) => {
                let json = serde_json::to_value(&c.item).expect("JSON");
                let sheet = s.part_draft(copy.as_uuid()).expect("its sheet");
                compare(&s, m, &sheet, &json, "the project", &mut found);
            }
            None => found.say(format!("{}: the project does not hold it", m.label)),
        }
        match (
            library_item(&mine, lib, m.item),
            mine.library_part_draft(lib, m.item),
        ) {
            (Some(json), Ok(sheet)) => compare(&mine, m, &sheet, &json, "My parts", &mut found),
            _ => found.say(format!("{}: My parts does not hold it", m.label)),
        }
    }
    // Saved once more from My parts, a word of its description changed: every other field as it was.
    for m in &mut made {
        let Ok(mut sheet) = mine.library_part_draft(lib, m.item) else {
            continue;
        };
        let again = format!("{} again", m.sheet.text("description"));
        mine.set_draft_field(&mut sheet, "description", &again)
            .expect("a description");
        match mine.own_parts_save(&[&sheet]) {
            Ok(save) => mine.write_own_save(&save).expect("written"),
            Err(e) => {
                found.say(format!("{}: Save in My parts refuses: {e:?}", m.label));
                continue;
            }
        }
        mine.set_draft_field(&mut m.sheet, "description", &again)
            .expect("a description");
        m.part["description"] = Value::String(again);
    }
    let mine = Session::libraries_only(options(), None);
    for m in &made {
        match (
            library_item(&mine, lib, m.item),
            mine.library_part_draft(lib, m.item),
        ) {
            (Some(json), Ok(sheet)) => compare(&mine, m, &sheet, &json, "My parts saved again", &mut found),
            _ => found.say(format!("{}: My parts does not hold it", m.label)),
        }
    }
    assert!(
        found.0.is_empty(),
        "{} findings:\n{}",
        found.0.len(),
        found.0.join("\n")
    );
}
