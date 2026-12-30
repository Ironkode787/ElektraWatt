// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cable section of a cable part as a form (New cable type…): the number of cores, the cross-section, with
//! or without a protective conductor, how the cores are marked, shielded or not, as texts checked one by one, and the
//! cable as it will read (`3G1.5 · BN BU GNYE`). The outer diameter is the part's `sections.cable.outer_diameter`, read
//! through `ew_derive::layout::cable_outer_diameter` (which takes an older part's technical value `outer_diameter`); Save
//! writes the section and leaves the technical value out.
//!
//! **How the cores are marked.** `hd308`: the harmonised colours of HD 308 S2 up to five cores, numbered black cores
//! beyond (the Cable form's written type, [`crate::window::written_cores`]); `numbers`: numbered black cores, the
//! green-yellow last with a protective conductor; `own`: a table of core and colour the person fills in, which starts
//! as the cores the other marking gave. A shielded cable has a shield after its cores, as the starter cables do.
//!
//! **A bus cable** (New bus cable…): `bus` names the bus systems the cable is made for (`BusSection.cable_for`).
//! Choosing a bus fills the cores as the bus has them ([`bus_cores`]: PROFIBUS A green and B red with a shield, an
//! Ethernet cable's four or eight cores by pair, …) in the own marking; a bus cable's cores need no cross-section.

use ew_schema::{BusSection, CableCore, ColourSpec};
use serde_json::{Value, json};

use crate::Session;
use crate::part_editor::{DraftMessage, message, said};
use crate::window::TypeCore;

/// The members of the cable section, in the form's order (`parts.field`'s `cable.<member>`; the own marking's table is
/// `cable.core.<row>` and `cable.colour.<row>`).
pub const CABLE_MEMBERS: [&str; 7] = ["bus", "cores", "csa", "pe", "marking", "shield", "diameter"];

/// The cores a cable made for the bus system `bus` (as the file spells it) has: (designation, colour codes) in pair
/// order, and whether it is shielded; `n` asks for that many cores (an Ethernet cable has four or eight), `None` for
/// the bus's usual number. `None` for a bus without such cores or another number.
pub fn bus_cores(bus: &str, n: Option<usize>) -> Option<(Vec<(&'static str, &'static str)>, bool)> {
    let (cores, shield): (&[(&str, &str)], bool) = match (bus, n) {
        ("profibus_dp", None | Some(2)) => (&[("A", "GN"), ("B", "RD")], true),
        ("profinet" | "ethercat" | "ethernet_ip" | "modbus_tcp", None | Some(4)) => (
            &[("TD+", "YE"), ("TD-", "OG"), ("RD+", "WH"), ("RD-", "BU")],
            true,
        ),
        // Eight cores as T568B pairs them: 1-2, 3-6, 5-4, 7-8.
        ("profinet" | "ethercat" | "ethernet_ip" | "modbus_tcp", Some(8)) => (
            &[
                ("1", "WHOG"),
                ("2", "OG"),
                ("3", "WHGN"),
                ("6", "GN"),
                ("5", "WHBU"),
                ("4", "BU"),
                ("7", "WHBN"),
                ("8", "BN"),
            ],
            true,
        ),
        ("canopen", None | Some(3)) => (&[("CAN_H", "WH"), ("CAN_L", "BN"), ("CAN_GND", "GN")], true),
        ("asi", None | Some(2)) => (&[("ASI+", "BN"), ("ASI-", "BU")], false),
        ("io_link", None | Some(3)) => (&[("L+", "BN"), ("CQ", "BK"), ("L-", "BU")], false),
        _ => return None,
    };
    Some((cores.to_vec(), shield))
}

/// Whether the cores of a cable for the bus systems `bus` are numbered in pairs (an Ethernet cable's twisted pairs).
fn paired(bus: &str) -> bool {
    bus.split_whitespace()
        .any(|b| matches!(b, "profinet" | "ethercat" | "ethernet_ip" | "modbus_tcp"))
}

/// How the cores of a cable are marked, as `cable.marking` spells it.
pub const CABLE_MARKINGS: [&str; 3] = ["hd308", "numbers", "own"];

/// The technical value that held a cable's outer diameter before its section did: Save leaves it out.
pub(crate) const OLD_DIAMETER: &str = "outer_diameter";

/// The most cores the form takes.
const MAX_CORES: usize = 99;

/// The cable section of a draft (module documentation).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CableRows {
    /// The number of cores without the shield, as typed.
    pub cores: String,
    /// The cross-section, as typed (`1.5 mm²`, `1,5`, `AWG20`, `250 kcmil`); a bare number is in mm².
    pub csa: String,
    /// Whether one core is the green-yellow protective conductor.
    pub pe: bool,
    /// One of [`CABLE_MARKINGS`].
    pub marking: String,
    /// The own marking's cores, one row per core.
    pub table: Vec<CoreRow>,
    /// Whether the cable has a shield.
    pub shield: bool,
    /// The bus systems the cable is made for, as the file spells them, separated by spaces; empty for none.
    pub bus: String,
    /// The outer diameter in millimetres, as typed; empty for none.
    pub diameter: String,
    /// The cross-section of the sized cores where a core of the part the sheet opened has none. [`Self::csa`] is then
    /// left empty, and left empty each core keeps what it has, a core added taking this one.
    pub others: Option<String>,
}

/// One row of the own marking's table: a core's designation and colour as typed, and the held core it was opened from,
/// which it stays whatever is typed in it or the table does around it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CoreRow {
    /// The designation, as typed.
    pub core: String,
    /// The colour, as typed (`BN`, `GNYE`).
    pub colour: String,
    /// The held core the row was opened from, by its place among the part's cores without the shield; `None` for a row
    /// the form made (a core added, a bus's cores).
    pub held: Option<usize>,
}

impl CableRows {
    /// What a new cable type starts as: three cores of 1.5 mm² with a protective conductor, HD 308 colours.
    pub(crate) fn new_cable() -> CableRows {
        CableRows {
            cores: "3".to_owned(),
            csa: "1.5 mm\u{b2}".to_owned(),
            pe: true,
            marking: "hd308".to_owned(),
            table: Vec::new(),
            shield: false,
            bus: String::new(),
            diameter: String::new(),
            others: None,
        }
    }

    /// After the bus changed, or the count of a bus cable: the cores the bus has ([`bus_cores`]) in the own marking,
    /// without a cross-section; nothing for a bus without such cores.
    fn fill_bus_cores(&mut self, n: Option<usize>) {
        let Some(bus) = self.bus.split_whitespace().next() else {
            return;
        };
        let Some((cores, shield)) = bus_cores(bus, n) else {
            return;
        };
        self.cores = cores.len().to_string();
        self.csa = String::new();
        self.others = None;
        self.pe = false;
        self.marking = "own".to_owned();
        self.shield = shield;
        self.table = cores
            .iter()
            .map(|(c, colour)| CoreRow {
                core: (*c).to_owned(),
                colour: (*colour).to_owned(),
                held: None,
            })
            .collect();
    }

    /// The text of member `m` of [`CABLE_MEMBERS`] (a choice as its word, `true` or `false`); `""` for another and for
    /// the diameter, which is a technical value.
    pub fn text(&self, m: &str) -> &str {
        let yes = |b: bool| if b { "true" } else { "false" };
        match m {
            "bus" => &self.bus,
            "cores" => &self.cores,
            "csa" => &self.csa,
            "pe" => yes(self.pe),
            "marking" => self.shown_marking(),
            "shield" => yes(self.shield),
            "diameter" => &self.diameter,
            _ => "",
        }
    }

    /// The marking as the form shows it: numbers where the harmonised colours stand for none of so many cores and the
    /// cores are numbered (`7G0.75`: 1 to 6 and GNYE), whatever was chosen; else the one chosen.
    fn shown_marking(&self) -> &str {
        let any = ew_schema::Csa::Mm2(ew_units::Dec3(1_000));
        let numbered = self.marking == "hd308"
            && self.count().is_some_and(|n| {
                crate::window::written_cores(n, self.pe, any.clone())
                    == crate::window::numbered_cores(n, self.pe, any.clone())
            });
        if numbered { "numbers" } else { &self.marking }
    }

    /// The number of cores, when it is one the form takes.
    fn count(&self) -> Option<usize> {
        self.cores
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=MAX_CORES).contains(n))
    }

    /// The cross-section, when it is one above nothing, read as Properties reads one (`1,5`, `AWG20`, `250 kcmil`);
    /// where the field is left empty, that of [`Self::others`]. A typed one is asked about where it is checked
    /// ([`Session::check_cable`]), so its own mark is the decimal mark.
    pub(crate) fn size(&self) -> Option<ew_schema::Csa> {
        let typed = match &self.others {
            Some(others) if self.csa.trim().is_empty() => others,
            _ => &self.csa,
        };
        crate::output::given_csa(typed, Some(typed.contains(',')))
    }

    /// Whether a cross-section is needed: always but for a bus cable's own cores, which may leave it out.
    fn needs_size(&self) -> bool {
        self.bus.trim().is_empty() || self.marking != "own"
    }

    /// The cores the marking `marking` gives (the own marking: the table's), without the shield; empty while the
    /// count or a needed cross-section does not parse.
    fn cores_of(&self, marking: &str) -> Vec<TypeCore> {
        let Some(n) = self.count() else {
            return Vec::new();
        };
        let size = self.size();
        // A bus cable's own cores may leave the cross-section out.
        let optional = !self.bus.trim().is_empty() && marking == "own" && self.csa.trim().is_empty();
        match (marking, size) {
            ("own", size) if size.is_some() || optional => self
                .table
                .iter()
                .map(|r| TypeCore {
                    core: r.core.trim().to_owned(),
                    // Without the project's profile: a name only it knows counts as no colour in this line.
                    colour: crate::window::wire_colour(&r.colour, None)
                        .and_then(|codes| serde_json::from_value(json!(codes)).ok()),
                    csa: size.clone(),
                    shield: false,
                    pair: None,
                })
                .collect(),
            ("own", _) | (_, None) => Vec::new(),
            ("numbers", Some(csa)) => crate::window::numbered_cores(n, self.pe, csa),
            (_, Some(csa)) => crate::window::written_cores(n, self.pe, csa),
        }
    }

    /// After the count, the protective conductor or the marking changed: the own marking's table has one row per core,
    /// a row the table lacks taken from what HD 308 gives (switching to the own marking, from what the marking before
    /// gave, `before`). A row added is a core of its own, but switching to the own marking each row is the core of
    /// `held` (the part's cores) of its designation, the core the marking before showed.
    fn fit_table(&mut self, before: &str, held: &[CableCore]) {
        if self.marking != "own" {
            return;
        }
        let Some(n) = self.count() else {
            return;
        };
        let from = if before == "own" { "hd308" } else { before };
        let proposed = self.cores_of(from);
        let switched = before != "own";
        if switched {
            self.table.clear();
        }
        self.table.truncate(n);
        let plain: Vec<&CableCore> = held.iter().filter(|c| !c.shield).collect();
        // A row added takes a core the table does not name yet: the proposal's, else the next free number.
        let mut free = proposed
            .into_iter()
            .map(|c| {
                (
                    c.core,
                    c.colour
                        .as_ref()
                        .map(ew_derive::text::colour_text)
                        .unwrap_or_default(),
                )
            })
            .chain((1..=MAX_CORES).map(|k| (k.to_string(), String::new())));
        while self.table.len() < n {
            let Some((core, colour)) = free.find(|(core, _)| {
                !self
                    .table
                    .iter()
                    .any(|r| r.core.trim().eq_ignore_ascii_case(core))
            }) else {
                break;
            };
            let held = switched
                .then(|| plain.iter().position(|h| h.core.as_str() == core))
                .flatten();
            self.table.push(CoreRow { core, colour, held });
        }
    }

    /// The cable as it will read (`3G1.5 · BN BU GNYE`): the type as [`ew_derive::cable_type_text`] words it, with
    /// a decimal comma in its cross-section where `comma` (a window that writes one: `3G1,5`), then the cores'
    /// designations; `named` is what its part is called ([`crate::PartSheet::name`]), which a bus cable's cores without a
    /// cross-section read as. `None` while the count or the cross-section does not parse.
    pub fn preview(&self, comma: bool, named: Option<&str>) -> Option<String> {
        let cores = self.cores_of(&self.marking);
        if cores.is_empty() {
            return None;
        }
        // A core without a cross-section (Cross-section left empty, `others` set): the cores share no size until one
        // is typed, so the preview agrees with `ew_derive::cable_type_text` instead of showing `others` for every core.
        let gap = self.others.is_some() && self.csa.trim().is_empty();
        let mut kind = ew_derive::cable_type_text(
            cores
                .iter()
                .map(|c| (c.colour.as_ref(), (!gap).then_some(c.csa.as_ref()).flatten())),
            named,
        );
        if comma && named != Some(kind.as_str()) {
            kind = ew_l10n::render::decimal_with_comma(&kind);
        }
        let names: Vec<&str> = cores.iter().map(|c| c.core.as_str()).collect();
        Some(format!("{kind} \u{b7} {}", names.join(" ")))
    }
}

/// The message of the outer diameter `typed`, where `opened` is what the part holds: a length in millimetres above
/// zero, or none; a new one that reads two ways to who typed it (`comma`, their mark) is refused too.
fn check_diameter(typed: &str, opened: &str, comma: Option<bool>) -> Option<DraftMessage> {
    let field = "cable.diameter";
    let t = typed.trim();
    if t.is_empty() {
        return None;
    }
    // A diameter left as the sheet was opened with it is nothing a person typed now.
    match crate::output::read_mm(t, comma.filter(|_| typed != opened)) {
        Err(crate::output::TypedRefusal::TwoWays(why)) => Some(said(field, why)),
        Err(_) => Some(message(field, key!("error-part-length"), &[t])),
        Ok(n) if n <= 0 => {
            let declared = ew_derive::part_fields::field("sections.cable.outer_diameter")
                .expect("the cable's outer diameter is declared");
            Some(crate::part_rows::not_above_zero(field, declared))
        }
        Ok(_) => None,
    }
}

/// `cable.<member>`, `cable.core.<row>` or `cable.colour.<row>` as (member, row).
pub(crate) fn cable_field(field: &str) -> Option<(&'static str, Option<usize>)> {
    let rest = field.strip_prefix("cable.")?;
    if let Some((m, row)) = rest.split_once('.') {
        let m = ["core", "colour"].into_iter().find(|x| *x == m)?;
        return Some((m, Some(row.parse().ok()?)));
    }
    CABLE_MEMBERS.into_iter().find(|x| *x == rest).map(|m| (m, None))
}

/// The cable section of a held part ([`rows_of`]) with its outer diameter in millimetres.
pub(crate) fn rows_of_part(p: &ew_schema::Part) -> CableRows {
    CableRows {
        diameter: ew_derive::layout::cable_outer_diameter(p)
            .map(|d| ew_derive::mm_exact(i128::from(d.0)))
            .unwrap_or_default(),
        ..rows_of(&p.sections.cable_cores, p.sections.bus.as_ref())
    }
}

/// The cable section of a held part's cores (`cable_cores`): the count and the common cross-section of its cores
/// (none where a core states none: [`CableRows::others`]), a green-yellow core as the protective conductor, the
/// marking that gives exactly these cores (else the own marking with them in its table), a shield, and the bus
/// systems of its bus section's `cable_for`.
pub(crate) fn rows_of(cores: &[CableCore], bus: Option<&BusSection>) -> CableRows {
    let bus = bus
        .map(|b| {
            b.cable_for
                .iter()
                .map(crate::part_editor::stored_word)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    if cores.is_empty() {
        return CableRows {
            bus,
            ..CableRows::new_cable()
        };
    }
    let plain: Vec<&CableCore> = cores.iter().filter(|c| !c.shield).collect();
    // A cross-section with its unit, as the form's reader takes it back (`1.5 mm²`, `AWG20`, `250 kcmil`).
    let csas: Vec<String> = plain
        .iter()
        .filter_map(|c| c.csa.as_ref().and_then(ew_derive::text::csa_with_unit))
        .collect();
    // One field stands for every core, so it shows no size that a core states none of.
    let gap = plain.iter().any(|c| c.csa.is_none());
    let first = csas.first().cloned();
    let (csa, others) = if gap { (None, first) } else { (first, None) };
    // Every code as written, one outside the project's table (a foreign `BR`) too.
    let codes = |c: Option<&ColourSpec>| -> Vec<String> {
        c.map(|c| c.codes().iter().map(ew_derive::text::colour_code_text).collect())
            .unwrap_or_default()
    };
    let mut rows = CableRows {
        cores: if plain.is_empty() {
            String::new()
        } else {
            plain.len().to_string()
        },
        csa: csa.unwrap_or_default(),
        pe: (plain.iter()).any(|c| ew_derive::is_green_yellow(c.colour.as_ref())),
        marking: "own".to_owned(),
        table: plain
            .iter()
            .enumerate()
            .map(|(i, c)| CoreRow {
                core: c.core.as_str().to_owned(),
                colour: codes(c.colour.as_ref()).concat(),
                held: Some(i),
            })
            .collect(),
        shield: cores.iter().any(|c| c.shield),
        bus,
        diameter: String::new(),
        others,
    };
    let held: Vec<(String, Vec<String>)> = plain
        .iter()
        .map(|c| (c.core.as_str().to_owned(), codes(c.colour.as_ref())))
        .collect();
    let same_size = csas.len() == plain.len() && csas.iter().all(|c| Some(c) == csas.first());
    if same_size
        && let Some(m) = ["hd308", "numbers"].into_iter().find(|m| {
            let made: Vec<(String, Vec<String>)> = rows
                .cores_of(m)
                .into_iter()
                .map(|c| (c.core, codes(c.colour.as_ref())))
                .collect();
            made == held
        })
    {
        rows.marking = m.to_owned();
        rows.table.clear();
    }
    rows
}

impl Session {
    /// Sets member `m` (row `row` of the own marking's table) of the cable section `rows` of the part `from` to `text`,
    /// the table kept in step with the count and the marking. Every member's message again, in the form's order;
    /// `comma` as in [`Session::check_cable`].
    pub(crate) fn set_cable_field(
        &self,
        rows: &mut CableRows,
        (m, row): (&str, Option<usize>),
        text: &str,
        from: &ew_schema::Part,
        comma: Option<bool>,
    ) -> Vec<DraftMessage> {
        let held = from.sections.cable_cores.as_slice();
        let before = rows.marking.clone();
        let t = text.trim();
        match (m, row) {
            // A bus chosen fills the cores the bus has (module documentation).
            ("bus", _) => {
                rows.bus = t.to_owned();
                rows.fill_bus_cores(None);
                return self.check_cable(rows, from, comma);
            }
            ("cores", _) => {
                rows.cores = text.to_owned();
                if rows.marking == "own" {
                    rows.fill_bus_cores(rows.count());
                }
            }
            ("csa", _) => rows.csa = text.to_owned(),
            ("pe", _) => rows.pe = t == "true",
            ("shield", _) => rows.shield = t == "true",
            ("marking", _) => rows.marking = t.to_owned(),
            ("diameter", _) => rows.diameter = text.to_owned(),
            ("core", Some(i)) => {
                if let Some(r) = rows.table.get_mut(i) {
                    r.core = text.to_owned();
                }
            }
            ("colour", Some(i)) => {
                if let Some(r) = rows.table.get_mut(i) {
                    r.colour = text.to_owned();
                }
            }
            _ => {}
        }
        rows.fit_table(&before, held);
        self.check_cable(rows, from, comma)
    }

    /// The messages of the cable section `rows` of the part `from`: the count a whole number from 1 to 99, the
    /// cross-section one above nothing in any unit, a protective conductor only beside another core, a marking of
    /// [`CABLE_MARKINGS`]; the own marking's cores each named, once, with a colour the project knows
    /// ([`Session::typed_colours`], the rule of the Cable form's cores) or none, or the colour the row held, left as
    /// it was shown; the outer diameter a length above zero. A cross-section or a diameter typed over what the part
    /// holds is refused where it reads two ways to who typed it (`comma`, their mark).
    pub(crate) fn check_cable(
        &self,
        rows: &CableRows,
        from: &ew_schema::Part,
        comma: Option<bool>,
    ) -> Vec<DraftMessage> {
        let held = from.sections.cable_cores.as_slice();
        let opened = rows_of_part(from);
        let mut out = Vec::new();
        match rows.count() {
            None => out.push(message(
                "cable.cores",
                key!("error-cable-section-cores"),
                &[rows.cores.trim(), &MAX_CORES.to_string()],
            )),
            Some(1) if rows.pe => out.push(message("cable.pe", key!("error-cable-section-pe"), &[])),
            Some(_) => {}
        }
        let bus_words = crate::part_editor::bus_words();
        if let Some(word) = rows
            .bus
            .split_whitespace()
            .find(|w| !bus_words.iter().any(|b| b == w))
        {
            out.push(message("cable.bus", key!("error-part-bus-system"), &[word]));
        }
        let two_ways = (rows.csa != opened.csa)
            .then(|| crate::output::csa_reads_two_ways(&rows.csa, comma))
            .flatten();
        if let Some(why) = two_ways {
            out.push(said("cable.csa", why));
        } else if rows.size().is_none() && (rows.needs_size() || !rows.csa.trim().is_empty()) {
            let key = if rows.csa.trim().is_empty() {
                key!("error-cable-section-no-csa")
            } else {
                key!("error-cable-section-csa")
            };
            out.push(message("cable.csa", key, &[rows.csa.trim()]));
        }
        if !CABLE_MARKINGS.contains(&rows.marking.as_str()) {
            out.push(message(
                "cable.marking",
                key!("error-part-cable-marking"),
                &[&rows.marking],
            ));
        }
        if rows.marking == "own" {
            for (i, row) in rows.table.iter().enumerate() {
                let (core, colour) = (row.core.trim(), &row.colour);
                let twice = rows.table[..i]
                    .iter()
                    .any(|r| r.core.trim().eq_ignore_ascii_case(core));
                if core.is_empty() || ew_mltext::Ident::from_input(core).is_err() || twice {
                    out.push(message(
                        &format!("cable.core.{i}"),
                        key!("error-cable-section-core"),
                        &[&(i + 1).to_string(), core],
                    ));
                }
                let known = kept_colour(held, row).is_some()
                    || self.typed_colours(colour).is_ok_and(|c| c.len() <= 1);
                if !known {
                    out.push(message(
                        &format!("cable.colour.{i}"),
                        key!("error-cable-section-colour"),
                        &[&(i + 1).to_string(), colour.trim()],
                    ));
                }
            }
        }
        out.extend(check_diameter(&rows.diameter, &opened.diameter, comma));
        out
    }

    /// The part's `cable_cores` of the cable section `rows` of a part whose cores were `held` (module documentation);
    /// the first message when it does not parse. Each core is the held core it was opened from (an own row's, which
    /// the row carries; another marking's, of its designation) with only what the person changed written over it: its
    /// designation, its colour (a cell left as it was shown keeps the held one, a code outside the project's table
    /// too), the cross-section (left as shown, each core keeps its own) and a bus cable's pairs. Its pair, its own
    /// cross-section and every member the form has no column for stay; a core the form added is made as typed. The
    /// shield is the held one.
    pub(crate) fn cable_cores(
        &self,
        rows: &CableRows,
        from: &ew_schema::Part,
        comma: Option<bool>,
    ) -> Result<Vec<CableCore>, DraftMessage> {
        if let Some(m) = self.check_cable(rows, from, comma).into_iter().next() {
            return Err(m);
        }
        let held = from.sections.cable_cores.as_slice();
        let own = rows.marking == "own";
        let mut cores: Vec<Value> = rows
            .cores_of(&rows.marking)
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                let mut v = json!({ "core": c.core });
                // An own colour in the project's codes (a profile's colour name is its code); a cell left as it was is
                // given its held colour below.
                let colour = if let Some(row) = rows.table.get(i).filter(|_| own) {
                    let codes = (kept_colour(held, row).is_none())
                        .then(|| self.typed_colours(&row.colour).ok().and_then(|mut t| t.pop()))
                        .flatten();
                    codes.filter(|c| !c.is_empty()).map(|c| json!(c))
                } else {
                    c.colour.map(|c| json!(c))
                };
                if let Some(colour) = colour {
                    v["colour"] = colour;
                }
                if let Some(csa) = c.csa {
                    v["csa"] = json!(csa);
                }
                // An Ethernet cable's cores come in twisted pairs, in the order the table lists them.
                if paired(&rows.bus) {
                    v["pair"] = json!(i / 2 + 1);
                }
                v
            })
            .collect();
        if rows.shield {
            cores.push(json!({ "core": "SHIELD", "shield": true }));
        }
        let mut cores: Vec<CableCore> = serde_json::from_value(Value::Array(cores))
            .map_err(|e| said("cable.cores", crate::serde_error_text(&e)))?;
        // Each core from the held core it was opened from, what the person changed written over it.
        let plain: Vec<&CableCore> = held.iter().filter(|c| !c.shield).collect();
        let size_kept = rows.csa == rows_of(held, None).csa;
        for (i, core) in cores.iter_mut().enumerate() {
            if core.shield {
                if let Some(h) = held.iter().find(|h| h.shield) {
                    *core = h.clone();
                }
                continue;
            }
            let row = rows.table.get(i).filter(|_| own);
            let from = match row {
                Some(row) => row.held,
                None => plain.iter().position(|h| h.core == core.core),
            };
            let Some(h) = from.and_then(|j| plain.get(j)) else {
                continue;
            };
            let mut kept = (*h).clone();
            kept.core = core.core.clone();
            kept.colour = match row.and_then(|r| kept_colour(held, r)) {
                Some(colour) => colour,
                None => core.colour.clone(),
            };
            if !size_kept {
                kept.csa = core.csa.clone();
            }
            if paired(&rows.bus) {
                kept.pair = core.pair;
            }
            *core = kept;
        }
        Ok(cores)
    }
}

/// The colour the core of `held` that `row` was opened from had, when the row's colour is as the form showed it
/// ([`rows_of`]): a cell left as it was keeps what it held, a code outside the project's table too.
fn kept_colour(held: &[CableCore], row: &CoreRow) -> Option<Option<ColourSpec>> {
    let h = held.iter().filter(|c| !c.shield).nth(row.held?)?;
    let shown = h
        .colour
        .as_ref()
        .map(ew_derive::text::colour_text)
        .unwrap_or_default();
    (shown == row.colour.trim()).then(|| h.colour.clone())
}

/// The declared row of a cable part's tick Pre-assembled.
pub(crate) const PRE_ASSEMBLED: &str = "sections.cable.pre_assembled";

/// The order unit Metre as the `unit` field spells it.
const METRE: &str = "m";

/// The order unit Piece as the `unit` field spells it.
const PIECE: &str = "piece";

/// What a change of a cable's tick Pre-assembled or of its Sold by set the other to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Followed {
    /// The tick was set: Sold by, the metre before, is the piece.
    Piece,
    /// Sold by was set to the metre: the tick is off.
    TickOff,
}

/// How a cable part's tick Pre-assembled and its Sold by stand to each other, said where the tick stands (doc 08 §7.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TickAndUnit {
    /// The tick made Sold by the piece.
    SoldByPiece,
    /// Sold by the metre took the tick off.
    TickOff,
    /// The part holds both, as an older or imported one may: it reads as sold by the metre.
    Both,
}

impl crate::PartSheet {
    /// Whether a cable's tick Pre-assembled is set as typed.
    fn ticked(&self) -> bool {
        // The words a yes or no field reads as yes.
        let yes = |t: &str| {
            ["yes", "true", "1"]
                .iter()
                .any(|w| t.trim().eq_ignore_ascii_case(w))
        };
        self.text("kind") == "cable" && self.row(PRE_ASSEMBLED).is_some_and(|r| yes(&r.text))
    }

    /// How the tick Pre-assembled and Sold by stand to each other; `None` where neither set the other and they agree.
    pub fn tick_and_unit(&self) -> Option<TickAndUnit> {
        if self.ticked() && self.text("unit") == METRE {
            return Some(TickAndUnit::Both);
        }
        self.followed.map(|f| match f {
            Followed::Piece => TickAndUnit::SoldByPiece,
            Followed::TickOff => TickAndUnit::TickOff,
        })
    }
}

impl Session {
    /// After `field` of a cable's draft changed: a cable whose maker made its ends is no cable by the metre, so its
    /// tick Pre-assembled makes Sold by the piece, and Sold by the metre takes the tick off. Taking either back brings
    /// the other back.
    pub(crate) fn keep_tick_and_unit_apart(&self, draft: &mut crate::PartSheet, field: &str) {
        if draft.text("kind") != "cable" || !matches!(field, PRE_ASSEMBLED | "unit") {
            return;
        }
        let (ticked, metre) = (draft.ticked(), draft.text("unit") == METRE);
        let was = draft.followed.take();
        let mut tick = |text: &str| matches!(self.set_row_text(draft, PRE_ASSEMBLED, text), Some(Ok(())));
        draft.followed = match (field, ticked, metre, was) {
            ("unit", true, true, _) => tick("").then_some(Followed::TickOff),
            ("unit", false, false, Some(Followed::TickOff)) => {
                tick("yes");
                None
            }
            (PRE_ASSEMBLED, true, true, _) => {
                draft.set_text("unit", PIECE);
                Some(Followed::Piece)
            }
            (PRE_ASSEMBLED, false, false, Some(Followed::Piece)) => {
                draft.set_text("unit", METRE);
                None
            }
            _ => None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three markings give the cores a panel builder expects, and the preview reads them.
    #[test]
    fn each_marking_gives_its_cores_and_reads_as_the_cable() {
        let mut rows = CableRows::new_cable();
        assert_eq!(
            rows.preview(false, None).as_deref(),
            Some("3G1.5 \u{b7} BN BU GNYE")
        );
        assert_eq!(
            rows.preview(true, None).as_deref(),
            Some("3G1,5 \u{b7} BN BU GNYE")
        );
        // Beyond the numbers of cores the harmonised colours stand for the cores are numbered, and the form says so; the
        // choice stays for when the number goes back.
        for (cores, shown) in [("5", "hd308"), ("7", "numbers"), ("3", "hd308")] {
            rows.cores = cores.to_owned();
            assert_eq!(rows.text("marking"), shown, "{cores} cores");
        }
        rows.marking = "numbers".to_owned();
        rows.cores = "4".to_owned();
        assert_eq!(
            rows.preview(false, None).as_deref(),
            Some("4G1.5 \u{b7} 1 2 3 GNYE")
        );
        rows.fit_table("numbers", &[]);
        rows.marking = "own".to_owned();
        rows.fit_table("numbers", &[]);
        assert_eq!(rows.table.len(), 4);
        // More cores: the rows added are named as no row is yet.
        rows.cores = "6".to_owned();
        rows.fit_table("own", &[]);
        let names: Vec<&str> = rows.table.iter().map(|r| r.core.as_str()).collect();
        assert_eq!(names, ["1", "2", "3", "GNYE", "4", "5"]);
        rows.cores = "4".to_owned();
        rows.fit_table("own", &[]);
        rows.table[0].colour = "wh".to_owned();
        rows.pe = false;
        rows.table[3] = CoreRow {
            core: "4".to_owned(),
            colour: "BK".to_owned(),
            held: None,
        };
        assert_eq!(rows.preview(false, None).as_deref(), Some("4X1.5 \u{b7} 1 2 3 4"));
        rows.cores = "nine".to_owned();
        assert_eq!(rows.preview(false, None), None);
    }
}
