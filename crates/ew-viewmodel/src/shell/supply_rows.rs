// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the form Incoming supply holds and how it fills itself (doc 08 §14.2 rules 3 to 6): a system brings its names,
//! its voltage and per conductor the type and voltage its name tells; what a person typed stays. The schematic area opens
//! the form and takes it (`schematic/supply_form.rs`); the forms' setters call [`follow_field`] and [`follow_cell`].

use ew_api::output::{Conductor as Comes, InfeedPlace, conductor_of_name};

use super::choices::{NONE, SUPPLY_SYSTEMS};
use super::forms::{FormRow, SUPPLY_PLACE};
use super::{FormDialog, FormField, FormTable};
use crate::key;
use crate::strings;

/// The action of the form on terminals and points; the marks that float are [`SUPPLY_PLACE`]'s.
pub(super) const SUPPLY_IN: &str = "ip.supply_in";

/// The own names' choice.
pub(super) const OWN: &str = "supply_own";

/// The names a system brings, in the order they are drawn; none for own names.
pub(super) fn system_names(system: &str) -> &'static [&'static str] {
    match system {
        "supply_3p" => &["L1", "L2", "L3", "N", "PE"],
        "supply_3p_no_n" => &["L1", "L2", "L3", "PE"],
        "supply_1p" => &["L", "N", "PE"],
        "supply_dc" => &["24V", "0V"],
        _ => &[],
    }
}

/// The names typed under Own names and into Terminal…, separated by commas.
pub(super) fn typed_names(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether `voltage`, as typed, is a direct voltage.
pub(super) fn is_dc(voltage: &str) -> bool {
    voltage.trim().to_ascii_uppercase().ends_with("DC")
}

/// What the form remembers of its rows.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SupplyRows {
    /// Per row, whether its voltage is its own: typed there, told by its name, or held by the mark that stands. The
    /// form's Voltage goes to every other row, also after it was emptied.
    own: Vec<bool>,
    /// What stands at each place the form opened on, in the order of its rows: the rows after them have no place for a
    /// mark.
    places: Vec<InfeedPlace>,
    /// In how many values the infeeds of its rows differ, by the field of the origin (`location`, `device`), and what an
    /// infeed that Place makes beside them gets; empty where every row has its infeed.
    pub(super) origins: std::collections::BTreeMap<&'static str, (usize, String)>,
    /// Whether a person typed the form's Voltage: only then a voltage that no row takes is said.
    typed: bool,
    /// The lines under the rows ([`tell_lines`]).
    pub(super) lines: Vec<strings::Kept>,
}

impl SupplyRows {
    /// What stands at the place of row `row`; `None` for a row without one.
    fn place(&self, row: usize) -> Option<&InfeedPlace> {
        self.places.get(row)
    }

    /// Whether row `row` shows an infeed or a potential a person named (doc 08 §14.2 rule 7): What comes in and Names
    /// leave it.
    fn keeps(&self, row: usize) -> bool {
        self.place(row)
            .is_some_and(|p| p.here.is_some() || p.given.is_some())
    }

    /// Whether row `row` shows what a potential that a person named has, and no infeed: nothing refills that.
    fn shows(&self, row: usize) -> bool {
        self.place(row)
            .is_some_and(|p| p.here.is_none() && p.given.is_some())
    }
}

/// The voltage of a conductor of the kind `kind` that held `now`, where the form's Voltage is `voltage`: none for N, PE,
/// PEN and FE; for a phase or a pole what it held, else the form's where that is of its current.
pub(super) fn voltage_for_kind(kind: &str, now: &str, voltage: &str) -> String {
    let dc = match kind {
        "n" | "pe" | "pen" | "fe" => return String::new(),
        "l" | "l1" | "l2" | "l3" => false,
        "l_plus" | "l_minus" | "m" => true,
        _ => return now.to_owned(),
    };
    // A text that names no current, or none yet, fits both.
    let ac = |v: &str| v.trim().to_ascii_uppercase().ends_with("AC");
    let fits = |v: &str| !v.trim().is_empty() && if dc { !ac(v) } else { !is_dc(v) };
    [now, voltage]
        .into_iter()
        .find(|v| fits(v))
        .unwrap_or_default()
        .to_owned()
}

/// The conductor and the voltage a name tells ([`conductor_of_name`]), empty for a name that tells none.
pub(super) fn from_name(name: &str, voltage: &str) -> (String, String) {
    let Some((ptype, own)) = conductor_of_name(name) else {
        return (String::new(), String::new());
    };
    let (volts, ac_dc) = own.unzip();
    let told = Comes {
        ptype: Some(ptype),
        voltage: volts,
        ac_dc,
        ..Comes::default()
    };
    let (kind, own) = (told.kind(), told.volts());
    let voltage = if own.is_empty() {
        voltage_for_kind(&kind, "", voltage)
    } else {
        own
    };
    (kind, voltage)
}

/// One conductor as the form holds it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(super) struct Conductor {
    pub(super) name: String,
    /// The type's stored word; empty for none.
    pub(super) kind: String,
    /// As typed; empty for none.
    pub(super) voltage: String,
}

impl Conductor {
    pub(super) fn named(name: &str, voltage: &str) -> Conductor {
        let (kind, voltage) = from_name(name, voltage);
        Conductor {
            name: name.to_owned(),
            kind,
            voltage,
        }
    }

    /// The conductor `name` of a potential that has `kind` and `voltage`; what it lacks is what the name tells.
    pub(super) fn held(name: &str, kind: String, voltage: String, form: &str) -> Conductor {
        let told = Conductor::named(name, form);
        let kind = if kind.is_empty() { told.kind.clone() } else { kind };
        let voltage = match (voltage.is_empty(), kind == told.kind) {
            (false, _) => voltage,
            (true, true) => told.voltage,
            (true, false) => voltage_for_kind(&kind, "", form),
        };
        Conductor {
            name: name.to_owned(),
            kind,
            voltage,
        }
    }
}

/// Whether the rows of `table` stand at terminals or points: their first column is where, and their name a cell.
pub(super) fn stands_at(table: &FormTable) -> bool {
    table.columns.len() == 3
}

pub(super) fn conductor_of(table: &FormTable, row: &FormRow) -> Conductor {
    let cell = |i: usize| row.cells.get(i).cloned().unwrap_or_default();
    if stands_at(table) {
        Conductor {
            name: cell(0),
            kind: cell(1),
            voltage: cell(2),
        }
    } else {
        Conductor {
            name: row.key.clone(),
            kind: cell(0),
            voltage: cell(1),
        }
    }
}

pub(super) fn set_conductor(at: bool, row: &mut FormRow, c: Conductor) {
    if at {
        row.cells = vec![c.name, c.kind, c.voltage];
    } else {
        row.key = c.name;
        row.cells = vec![c.kind, c.voltage];
    }
}

/// A pole without a voltage takes the one a pole beside it states (0V beside 24V).
pub(super) fn fill_dc(rows: &mut [Conductor]) {
    let dc = rows.iter().map(|r| r.voltage.clone()).find(|v| is_dc(v));
    if let Some(dc) = dc {
        for r in rows.iter_mut().filter(|r| r.voltage.is_empty()) {
            r.voltage = voltage_for_kind(&r.kind, "", &dc);
        }
    }
}

pub(super) fn field<'f>(form: &'f FormDialog, name: &str) -> &'f str {
    form.fields
        .iter()
        .find(|f| f.name == name)
        .map_or("", |f| f.value.as_str())
}

pub(super) fn set_field(form: &mut FormDialog, name: &str, value: String) {
    if let Some(f) = form.fields.iter_mut().find(|f| f.name == name) {
        f.value = value;
    }
}

/// The voltage the form starts a system with (doc 08 §14.2 rule 4): the project supply's where it is of that system,
/// the phase's of a three-phase supply for a single phase, else the usual one.
pub(super) fn system_voltage(system: &str, project: Option<&(&'static str, String)>) -> String {
    let usual = match system {
        "supply_dc" => "24 V DC",
        "supply_1p" => "230 V AC",
        _ => "400 V AC",
    };
    let Some((own, voltage)) = project else {
        return usual.to_owned();
    };
    let three = |s: &str| s.starts_with("supply_3p");
    if *own == system || (three(own) && three(system)) || (system == OWN && *own != "supply_dc") {
        return voltage.clone();
    }
    if system == "supply_1p" && three(own) {
        for (phases, phase) in [("690", "400"), ("480", "277"), ("208", "120"), ("400", "230")] {
            if voltage.starts_with(&format!("{phases} V")) {
                return format!("{phase} V AC");
            }
        }
        return voltage.clone();
    }
    usual.to_owned()
}

/// The voltage the form starts the conductors `rows` of `system` with. Own names tell a current where the system tells
/// none: poles of a direct current without a phase or an N beside them (0 V alone) take the one a pole states, else the
/// usual of a direct supply. `rows` hold the voltages of their own, not the form's.
pub(super) fn start_voltage(
    system: &str,
    rows: &[Conductor],
    project: Option<&(&'static str, String)>,
) -> String {
    let any = |kinds: &[&str]| rows.iter().any(|c| kinds.contains(&c.kind.as_str()));
    if system != OWN || !any(&["l_plus", "l_minus", "m"]) || any(&["l", "l1", "l2", "l3", "n"]) {
        return system_voltage(system, project);
    }
    let stated = rows.iter().map(|c| &c.voltage).find(|v| is_dc(v));
    stated.map_or_else(|| system_voltage("supply_dc", project), Clone::clone)
}

/// [`start_voltage`] for the form's own names, now that its conductors are `rows`, unless a person typed a voltage.
fn restart_voltage(form: &mut FormDialog, rows: &[Conductor], project: Option<&(&'static str, String)>) {
    if field(form, "system") != OWN || form.table.as_ref().is_some_and(|t| t.supply.typed) {
        return;
    }
    let voltage = start_voltage(OWN, rows, project);
    // One phase voltage is as good as another: what the places hold stays.
    if is_dc(&voltage) || is_dc(field(form, "voltage")) {
        set_field(form, "voltage", voltage);
        spread_voltage(form);
    }
}

/// The system whose names `names` are, in any order; own names for any others.
pub(super) fn system_of(names: &[String]) -> &'static str {
    let mut mine: Vec<String> = names.iter().map(|n| n.to_uppercase()).collect();
    mine.sort_unstable();
    SUPPLY_SYSTEMS
        .iter()
        .copied()
        .find(|s| {
            let mut own = system_names(s).to_vec();
            own.sort_unstable();
            !own.is_empty() && own == mine
        })
        .unwrap_or(OWN)
}

/// Whether the voltage of `c` is its own in the form of `system`, whose Voltage is `voltage`: not the one that gives its
/// conductor, or, of own names, the one its name states, which the form's may only equal by taking it over.
fn has_own(c: &Conductor, system: &str, voltage: &str) -> bool {
    let named =
        || system == OWN && !c.voltage.is_empty() && Conductor::named(&c.name, "").voltage == c.voltage;
    c.voltage != voltage_for_kind(&c.kind, "", voltage) || named()
}

/// Reads which rows of `form`, just filled, have a voltage of their own.
pub(super) fn remember(form: &mut FormDialog) {
    let voltage = field(form, "voltage").to_owned();
    let system = field(form, "system").to_owned();
    let own = (conductors(form).iter())
        .map(|c| has_own(c, &system, &voltage))
        .collect();
    if let Some(table) = &mut form.table {
        table.supply.own = own;
    }
}

/// [`remember`] for a form just opened on terminals or points, with what stands at each of its `places`.
pub(super) fn remember_places(form: &mut FormDialog, places: Vec<InfeedPlace>) {
    if let Some(table) = &mut form.table {
        table.supply.places = places;
    }
    remember(form);
}

/// Whether no row holds the form's Voltage.
pub(super) fn voltage_untaken(form: &FormDialog) -> bool {
    let (voltage, rows) = (field(form, "voltage").trim(), conductors(form));
    !voltage.is_empty() && !rows.is_empty() && rows.iter().all(|c| c.voltage.trim() != voltage)
}

/// Whether the form says under its Voltage that no row takes it: once a person typed one.
pub(super) fn says_untaken(form: &FormDialog) -> bool {
    form.table.as_ref().is_some_and(|t| t.supply.typed) && voltage_untaken(form)
}

/// Writes the lines under the rows (doc 08 §14.7): of each row whose potential comes in elsewhere already, where (S15); of
/// the rows whose name another potential bears, which (S25). `session` is the project's.
pub(super) fn tell_lines(form: &mut FormDialog, session: Option<&ew_api::Session>) {
    let rows = conductors(form);
    let Some((table, session)) = form.table.as_mut().zip(session) else {
        return;
    };
    let mut lines = Vec::new();
    let mut borne = Vec::new();
    for (c, place) in rows.iter().zip(&table.supply.places) {
        let name = c.name.trim();
        if place.here.is_some() || name.is_empty() {
            continue;
        }
        if place.spelled(name).is_some()
            && let Some((first, more)) = place.elsewhere.split_first()
        {
            let or_none = |t: Option<&str>| t.filter(|t| !t.is_empty()).unwrap_or("none").to_owned();
            lines.push(strings::Kept::said(strings::format_counted(
                crate::count_key!("supply-in-elsewhere"),
                more.len(),
                &[
                    name,
                    &or_none(first.place.as_deref()),
                    &or_none(first.page.as_deref()),
                    &or_none(Some(&first.origin)),
                ],
            )));
        }
        borne.extend(
            session
                .name_borne_at(name, Some(place))
                .map(|at| (name.to_owned(), at)),
        );
    }
    lines.extend(borne_words(&borne).map(strings::Kept::said));
    table.supply.lines = lines;
}

/// That other potentials bear the names of `borne`, each with the place and the page of the one that does (S25); `None`
/// for none.
pub(super) fn borne_words(borne: &[(String, (String, Option<String>))]) -> Option<String> {
    let (_, (place, page)) = borne.first()?;
    let names: Vec<String> = borne.iter().map(|(name, _)| name.clone()).collect();
    Some(strings::format_counted(
        crate::count_key!("supply-name-borne"),
        names.len(),
        &[
            &strings::and_list(&names),
            place,
            page.as_deref().unwrap_or("none"),
        ],
    ))
}

/// Makes the rows of a form on terminals or points `n`, never fewer than its places: a row more is a conductor without a
/// place, and says so.
pub(super) fn rows_at_places(table: &mut FormTable, n: usize) {
    let blank = FormRow {
        key: strings::text(key!("supply-not-placed")).to_owned(),
        cells: vec![String::new(); table.columns.len()],
    };
    table.rows.resize(n.max(table.supply.places.len()), blank);
}

/// Gives the rows `names` in order: elsewhere than on terminals and points there is a row per name; there each row that
/// shows no potential of its own ([`SupplyRows::keeps`]) is named, a name such a potential has already is that row's, and a
/// name more than there are places gets a row without one. A row that has its name already keeps what it holds.
pub(super) fn name_rows(form: &mut FormDialog, names: &[String]) {
    let voltage = field(form, "voltage").to_owned();
    let system = field(form, "system").to_owned();
    let Some(table) = &mut form.table else {
        return;
    };
    let at = stands_at(table);
    let now: Vec<(Conductor, bool)> = (table.rows.iter().zip(&table.supply.own))
        .map(|(r, own)| (conductor_of(table, r), *own))
        .collect();
    let mut rows: Vec<(Conductor, bool)> = if at {
        let kept: Vec<bool> = (0..now.len()).map(|i| table.supply.keeps(i)).collect();
        let has = |name: &str| {
            let mut own = now.iter().zip(&kept).filter(|(_, kept)| **kept);
            own.any(|((c, _), _)| c.name.to_lowercase() == name.to_lowercase())
        };
        let mut left = names.iter().filter(|n| !has(n));
        let mut rows = Vec::new();
        for (i, (c, own)) in now.iter().enumerate() {
            // A place without a name of its own keeps what it holds, where it is one.
            let name = if kept[i] { None } else { left.next() };
            match name {
                Some(name) if *name != c.name => rows.push((Conductor::named(name, &voltage), false)),
                None if i >= table.supply.places.len() => {}
                _ => rows.push((c.clone(), *own)),
            }
        }
        rows.extend(left.map(|name| (Conductor::named(name, &voltage), false)));
        rows
    } else {
        let held = |name: &String| now.iter().find(|(c, _)| c.name == *name).cloned();
        let named = |name: &String| held(name).unwrap_or_else(|| (Conductor::named(name, &voltage), false));
        names.iter().map(named).collect()
    };
    // A pole beside another has its voltage; what a potential has, or lacks, is not filled so.
    let mut filled: Vec<Conductor> = rows.iter().map(|(c, _)| c.clone()).collect();
    fill_dc(&mut filled);
    for (i, ((c, own), filled)) in rows.iter_mut().zip(filled).enumerate() {
        if !table.supply.keeps(i) {
            *c = filled;
        }
        *own = *own || has_own(c, &system, &voltage);
    }
    table.supply.own = rows.iter().map(|(_, own)| *own).collect();
    if at {
        rows_at_places(table, rows.len());
        for (row, (c, _)) in table.rows.iter_mut().zip(rows) {
            set_conductor(at, row, c);
        }
    } else {
        table.rows = rows
            .into_iter()
            .map(|(c, _)| {
                let mut row = FormRow {
                    key: String::new(),
                    cells: Vec::new(),
                };
                set_conductor(at, &mut row, c);
                row
            })
            .collect();
    }
}

/// The names of the rows that What comes in and Names fill.
fn free_names(form: &FormDialog) -> Vec<String> {
    let Some(table) = &form.table else {
        return Vec::new();
    };
    let rows = conductors(form).into_iter().enumerate();
    rows.filter(|(i, c)| !table.supply.keeps(*i) && !c.name.is_empty())
        .map(|(_, c)| c.name)
        .collect()
}

/// The field of the own names comes with Own names, right after the system, holding the names on show, and goes with
/// another system.
pub(super) fn own_names_field(form: &mut FormDialog) {
    let own = field(form, "system") == OWN;
    match (own, form.fields.iter().position(|f| f.name == "names")) {
        (true, None) => {
            let names = free_names(form).join(", ");
            form.fields
                .insert(1, text_field("names", key!("supply-names"), names));
        }
        (false, Some(i)) => {
            form.fields.remove(i);
        }
        _ => {}
    }
}

pub(super) fn text_field(name: &'static str, label_key: strings::Key<'static>, value: String) -> FormField {
    FormField {
        label: None,
        name: name.into(),
        label_key,
        choices: &NONE,
        options: Vec::new(),
        value,
    }
}

pub(super) fn conductors(form: &FormDialog) -> Vec<Conductor> {
    form.table
        .as_ref()
        .map(|t| t.rows.iter().map(|r| conductor_of(t, r)).collect())
        .unwrap_or_default()
}

/// In how many values the infeeds the form stands at differ in the field `name` of their origin, while it is left empty:
/// each keeps its own (doc 08 §14.1, R10); with it what a new one gets. `None` for one value, or a text typed.
pub(super) fn origin_varies<'a>(form: &'a FormDialog, name: &str) -> Option<&'a (usize, String)> {
    let origin = form.table.as_ref()?.supply.origins.get(name)?;
    (origin.0 > 1 && field(form, name).trim().is_empty()).then_some(origin)
}

/// Whether `form` is Incoming supply.
pub(super) fn is_supply_form(form: &FormDialog) -> bool {
    [SUPPLY_PLACE, SUPPLY_IN].contains(&form.action)
}

/// The line at the form's foot: what Place and Escape do.
pub(super) fn foot(form: &FormDialog) -> Option<&'static str> {
    is_supply_form(form).then(|| {
        strings::text(if form.action == SUPPLY_PLACE {
            key!("supply-foot-floating")
        } else if form.ok_key == key!("supply-place-ok") {
            key!("supply-foot-at")
        } else {
            key!("supply-foot-change")
        })
    })
}

/// What the rest of the form takes from the field `name`, just set by a person: another system brings its names and
/// its voltage; the own names make the rows; the voltage goes to the rows whose current it is and that have none of
/// their own. The row of a potential a person named stays (doc 08 §14.2 rule 7).
pub(super) fn follow_field(form: &mut FormDialog, name: &str, project: Option<&(&'static str, String)>) {
    match name {
        "system" => {
            let system = field(form, "system").to_owned();
            own_names_field(form);
            set_field(
                form,
                "voltage",
                start_voltage(&system, &conductors(form), project),
            );
            if let Some(t) = &mut form.table {
                t.supply.typed = false;
            }
            if system == OWN {
                spread_voltage(form);
            } else {
                let names: Vec<String> = system_names(&system).iter().map(|n| (*n).to_owned()).collect();
                // The names stay where they were the same; what a row carries is the new system's.
                if let Some(t) = &mut form.table {
                    let at = stands_at(t);
                    for i in 0..t.rows.len() {
                        if t.supply.keeps(i) {
                            continue;
                        }
                        set_conductor(at, &mut t.rows[i], Conductor::default());
                        t.supply.own[i] = false;
                    }
                }
                name_rows(form, &names);
                spread_voltage(form);
            }
        }
        "names" => {
            let names = typed_names(field(form, "names"));
            let kept = conductors(form).into_iter().enumerate();
            let mut rows: Vec<Conductor> = kept
                .filter(|(i, _)| form.table.as_ref().is_some_and(|t| t.supply.keeps(*i)))
                .map(|(_, c)| c)
                .collect();
            rows.extend(names.iter().map(|name| Conductor::named(name, "")));
            restart_voltage(form, &rows, project);
            name_rows(form, &names);
        }
        "voltage" => {
            if let Some(t) = &mut form.table {
                t.supply.typed = true;
            }
            spread_voltage(form);
        }
        _ => {}
    }
}

/// The form's Voltage to the rows whose current it is and that have none of their own, and a pole it does not suit takes
/// that of a pole beside it ([`fill_dc`]); the voltage a named potential has is its own.
fn spread_voltage(form: &mut FormDialog) {
    let voltage = field(form, "voltage").to_owned();
    let Some(table) = &mut form.table else {
        return;
    };
    let at = stands_at(table);
    let mut rows: Vec<Conductor> = table.rows.iter().map(|r| conductor_of(table, r)).collect();
    let follows = |i: &usize| {
        let has = table.supply.shows(*i) && table.supply.places[*i].voltage.is_some();
        !has && table.supply.own.get(*i) == Some(&false)
    };
    let follows: Vec<usize> = (0..rows.len()).filter(follows).collect();
    for i in &follows {
        rows[*i].voltage = voltage_for_kind(&rows[*i].kind, "", &voltage);
    }
    fill_dc(&mut rows);
    for i in follows {
        set_conductor(at, &mut table.rows[i], rows[i].clone());
    }
}

/// What row `row` takes from its cell just set, `was` being the row before: another name brings its conductor and its
/// voltage unless the person set them; another conductor its voltage. A new name of a potential that has one leaves what
/// it is, and what is typed over a potential that comes in here is judged as it stands (doc 08 §14.2 rule 7).
pub(super) fn follow_cell(
    form: &mut FormDialog,
    row: usize,
    was: &FormRow,
    project: Option<&(&'static str, String)>,
) {
    let voltage = field(form, "voltage").to_owned();
    let system = field(form, "system").to_owned();
    let Some(table) = &mut form.table else {
        return;
    };
    let at = stands_at(table);
    let before = conductor_of(table, was);
    let Some(mut now) = table.rows.get(row).map(|r| conductor_of(table, r)) else {
        return;
    };
    if table.supply.shows(row) {
        // Judged at Place.
    } else if now.name != before.name && !table.supply.keeps(row) {
        let told = Conductor::named(&before.name, &voltage);
        if (told.kind, told.voltage) == (before.kind.clone(), before.voltage.clone()) {
            now = Conductor::named(&now.name, &voltage);
        }
    } else if now.kind != before.kind {
        now.voltage = voltage_for_kind(&now.kind, &now.voltage, &voltage);
    }
    // Another infeed of the same potential shows the same potential.
    let mark = |i: usize| Some(table.supply.place(i)?.here.as_ref()?.mark);
    let of_one = |i: &usize| {
        let others = table
            .supply
            .place(row)
            .filter(|p| p.here.is_some())
            .map(|p| &p.elsewhere);
        *i == row || others.is_some_and(|all| all.iter().any(|f| Some(f.mark) == mark(*i)))
    };
    let same: Vec<usize> = (0..table.rows.len()).filter(of_one).collect();
    for i in same {
        set_conductor(at, &mut table.rows[i], now.clone());
        if let Some(own) = table.supply.own.get_mut(i) {
            *own = has_own(&now, &system, &voltage);
        }
    }
    let own = table.supply.own.clone();
    let rows = conductors(form).into_iter().zip(own).map(|(c, own)| match own {
        true => c,
        false => Conductor::held(&c.name, c.kind, String::new(), ""),
    });
    let rows: Vec<Conductor> = rows.collect();
    restart_voltage(form, &rows, project);
}

#[cfg(test)]
mod tests {
    use super::{Conductor, OWN, fill_dc, from_name, has_own, system_of, system_voltage, voltage_for_kind};

    /// A row made N or PE drops the phase's voltage it had; one made a phase takes the form's where it had none, never a
    /// direct one.
    #[test]
    fn a_conductor_takes_the_voltage_of_its_kind() {
        let v = "230 V AC";
        assert_eq!(voltage_for_kind("n", v, v), "");
        assert_eq!(voltage_for_kind("pe", v, v), "");
        assert_eq!(voltage_for_kind("l1", "", v), "230 V AC");
        assert_eq!(voltage_for_kind("l1", "400 V AC", v), "400 V AC");
        assert_eq!(voltage_for_kind("l_plus", "24 V DC", v), "24 V DC");
        assert_eq!(voltage_for_kind("m", "", v), "");
        assert_eq!(voltage_for_kind("l1", "24 V DC", v), "230 V AC");
    }

    #[test]
    fn own_names_tell_their_conductors_and_0v_takes_the_plus_s_voltage() {
        let mut rows: Vec<Conductor> = ["48V", "0V", "Feed"]
            .map(|n| Conductor::named(n, "400 V AC"))
            .to_vec();
        fill_dc(&mut rows);
        let told: Vec<(&str, &str)> = rows
            .iter()
            .map(|r| (r.kind.as_str(), r.voltage.as_str()))
            .collect();
        assert_eq!(told, [("l_plus", "48 V DC"), ("m", "48 V DC"), ("", "")]);
        assert_eq!(
            from_name("L2-EXT", "400 V AC"),
            ("l2".to_owned(), "400 V AC".to_owned())
        );
        // A name that states an AC voltage keeps its own voltage in Own names, just like a DC one.
        assert!(has_own(&Conductor::named("400V", "400 V AC"), OWN, "400 V AC"));
        assert!(has_own(&Conductor::named("230V", "230 V AC"), OWN, "230 V AC"));
        assert!(has_own(&Conductor::named("24VAC", "24 V AC"), OWN, "24 V AC"));
        assert!(!has_own(&Conductor::named("L1", "400 V AC"), OWN, "400 V AC"));
    }

    #[test]
    fn the_names_tell_the_system_and_the_system_its_voltage() {
        let names = |n: &[&str]| n.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        assert_eq!(system_of(&names(&["PE", "L1", "L2", "L3", "N"])), "supply_3p");
        assert_eq!(system_of(&names(&["L", "N", "PE"])), "supply_1p");
        assert_eq!(system_of(&names(&["24V", "0V"])), "supply_dc");
        assert_eq!(system_of(&names(&["L1", "N", "PE"])), "supply_own");
        let project = ("supply_3p", "400 V AC".to_owned());
        assert_eq!(system_voltage("supply_1p", Some(&project)), "230 V AC");
        assert_eq!(system_voltage("supply_3p_no_n", Some(&project)), "400 V AC");
        assert_eq!(system_voltage("supply_dc", Some(&project)), "24 V DC");
        assert_eq!(system_voltage("supply_3p", None), "400 V AC");
        let us = ("supply_3p", "480 V AC".to_owned());
        assert_eq!(system_voltage("supply_1p", Some(&us)), "277 V AC");
    }
}
