// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The part texts of a device's symbol slots: manufacturer, part number, type designation and technical data
//! (FR-SYM-011, FR-DEV-009, FR-DEV-016, doc 07 §9.1 step 4, D-18, D-33, D-35), and the
//! confidence of a part's data sections (FR-PRT-031).
//!
//! These are plain functions of the tracked reads of a [`Q`], not memoised queries: a caller that already
//! runs inside a query (the page view, a report) gets the reads attributed to it.
//!
//! # The main part
//!
//! The part a device's slots print is its main part ([`main_part`]): among its own part uses (an added part,
//! `PartUse.added`, never), the first whose copy's function template has a `main` function with the FnDef of the
//! device's main function, else the first whose copy exists (doc 07 §3.3 step 6). A device with one part use prints
//! that part.
//!
//! # What a part use prints
//!
//! [`printed_part`] hands out what a part use prints: its copy as its variant lists it (`Part::with_variant`: the
//! variant's part number, order number, type designation, GTIN, description and technical values, else the part's).
//! Every list, the slot texts and the SQL view read a part use's number, order number, type, description and
//! technical values through it; the device's own technical values win over them ([`tech_data_text`]). A reader of a
//! part copy itself (the libraries, the part dialog, a finding about a copy) reads the copy.
//!
//! # The manufacturer
//!
//! A part names its manufacturer by a `LibRef`, which resolves to the embedded manufacturer copy of `(library,
//! item)` ([`manufacturer_name`]). Older files carry no
//! manufacturer copies; their references keep the name in the `key` member, which is the fallback.
//!
//! # Technical data
//!
//! [`tech_data_text`] merges the values of the main part with the device's own, which win by key (doc 07
//! §9.1 step 4), and prints them in key order joined by ", ": a quantity as `<value> <unit>` ("40 A", "15 °C"),
//! an identifier as it is. The one composite is the MCB notation of U-32: a `characteristic` identifier
//! together with a `rated_current` in ampere print as `C10`, without a unit, in place of the two values
//! ("B16", "C4").

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_ids::{Id, v5};
use ew_mltext::MlText;
use ew_schema::{
    Confidence, Device, FnDef, FnRole, LibCopy, LibRef, Manufacturer, Part, PartRef, TechVal, Unit,
};

use crate::{DrawnRows, Q};

/// The copy ID of the embedded copy that a `LibRef` resolves to: `v5(NS_LIBCOPY, library ‖ item)`.
fn copy_of<T>(r: &LibRef) -> Id<T> {
    v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid())
}

/// The FnDef copy of a device's main function (its first function of role main, in ID order).
fn main_function_def(q: &Q, device: Id<Device>) -> Option<Id<FnDef>> {
    let functions = q.functions();
    q.idx()
        .functions_of_device(device)
        .filter_map(|f| functions.get(f))
        .find(|f| f.role == FnRole::Main)
        .map(|f| f.def)
}

/// What the part use `part` prints (see the module documentation): its copy as its variant lists it; `None` when the
/// project holds no copy of it. `rows`: the snapshot, or a command's open transaction.
pub fn printed_part(rows: &impl DrawnRows, part: &PartRef) -> Option<Arc<LibCopy<Part>>> {
    let copy = rows.part(part.copy)?;
    match copy.item.with_variant(part.variant.as_ref().map(|v| v.as_str())) {
        std::borrow::Cow::Borrowed(_) => Some(copy),
        std::borrow::Cow::Owned(item) => Some(Arc::new(LibCopy {
            item,
            ..LibCopy::clone(&copy)
        })),
    }
}

/// The part number the part use `part` prints ([`printed_part`]); empty when the project holds no copy of it.
pub fn printed_number(rows: &impl DrawnRows, part: &PartRef) -> String {
    printed_part(rows, part).map_or_else(String::new, |c| c.item.part_number.as_str().to_owned())
}

/// The part a device's slots print: among its own part uses (an added part never prints on the device's main
/// symbol), the first whose copy's template has a `main` function with the FnDef of the device's main function, else
/// the first whose copy exists, as its variant is listed (`Part::with_variant`: the variant's numbers, description and
/// technical values). The functions are read only when the device has more than one own part use with a copy.
pub fn main_part(q: &Q, device: Id<Device>) -> Option<Arc<LibCopy<Part>>> {
    let dev = q.devices().get(device)?;
    let parts = q.parts();
    let held: Vec<(Arc<LibCopy<Part>>, &PartRef)> = dev
        .parts
        .iter()
        .filter(|u| u.added.is_none())
        .filter_map(|u| Some((parts.get(u.part.copy).cloned()?, &u.part)))
        .collect();
    let chosen = if held.len() > 1
        && let Some(def) = main_function_def(q, device)
        && let Some(main) = held.iter().find(|(p, _)| {
            p.item
                .function_template
                .iter()
                .any(|t| t.main && copy_of::<FnDef>(&t.fndef) == def)
        }) {
        main.clone()
    } else {
        held.into_iter().next()?
    };
    printed_part(q, chosen.1)
}

/// The contacts of a part, by kind, one per contact (doc 07 §2.5, FR-CHK-036): its pieces', the contact kind of the
/// function definition of each entry of its function template, in their order, as the device's functions are made from
/// them. A piece that is no contact (a coil, a pole, a box) is left out.
pub fn part_contacts(q: &Q, part: &Part) -> Vec<ew_schema::ContactKind> {
    use ew_schema::ContactKind;
    let fndefs = q.fndefs();
    (part.function_template.iter())
        .filter_map(|t| fndefs.get(copy_of(&t.fndef)).map(|d| d.item.contact_kind.clone()))
        .filter(|k| matches!(k, ContactKind::No | ContactKind::Nc | ContactKind::Co))
        .collect()
}

/// The embedded manufacturer copy a manufacturer reference resolves to, if the project holds it.
pub fn manufacturer_copy(q: &Q, m: &LibRef) -> Option<Arc<LibCopy<Manufacturer>>> {
    q.manufacturers().get(copy_of::<Manufacturer>(m)).cloned()
}

/// The printed name of a manufacturer reference: the name of the embedded manufacturer copy it
/// resolves to, as the project's pages print it; without a copy, the `key` member a file written before
/// manufacturer copies keeps on the reference; else empty.
pub fn manufacturer_name(q: &Q, m: &LibRef) -> String {
    if let Some(copy) = manufacturer_copy(q, m) {
        return crate::printed_text(q, &copy.item.name).to_owned();
    }
    m.extra
        .get("key")
        .and_then(|k| k.as_str())
        .unwrap_or_default()
        .to_owned()
}

/// The confidence of a part copy's data section `section` (FR-PRT-031): the entry of
/// `meta.confidence` under `section`; for a dotted section (`sections.plc`) without an entry of its own, the entry of
/// its first segment (`sections`); else `verified`, the confidence of data nobody marked.
pub fn part_confidence(copy: &LibCopy<Part>, section: &str) -> Confidence {
    let marks = &copy.item.meta.confidence;
    marks
        .get(section)
        .or_else(|| section.split_once('.').and_then(|(head, _)| marks.get(head)))
        .cloned()
        .unwrap_or(Confidence::Verified)
}

/// Whether EW-CORE-041 reports `device`: a device without a part use that is no strip and is a cable (its cable type,
/// which the window offers to choose on the finding), a valve terminal's blanking plate, or has functions, and is no
/// earth connection (an earth or ground symbol stands for a connection to earth, nothing to buy:
/// [`crate::layout::is_earth_connection`]) and
/// no lead that comes with its device ([`crate::comes_with`], doc 08 §7.3); never one that is not fitted.
/// The parts list leaves it out, the window says how many there are when it shows the list, and the rework list says of a
/// new one that no part is chosen for it.
pub fn lacks_part(q: &Q, device: Id<Device>) -> bool {
    q.devices().get(device).is_some_and(|d| {
        d.parts.is_empty()
            && d.aspects.strip.is_none()
            && (d.aspects.cable.is_some()
                || crate::is_blanking_plate(q, device)
                || q.idx().functions_of_device(device).next().is_some())
            && !crate::layout::is_earth_connection(q, d)
            && crate::comes_with(q, device).is_none()
            && crate::is_fitted(q, device)
    })
}

/// The text of the technical-data slot of `device` (see the module documentation); empty without data.
pub fn tech_data_text(q: &Q, device: Id<Device>) -> String {
    values_text(tech_values(q, device))
}

/// The technical data of `device` as the page and the device list print them (doc 11 §8.4 rules 3 and 5): a fluid
/// device's value ([`crate::fluid_value`]) before its technical values ([`tech_data_text`]); empty without either.
pub fn tech_data_with_value(q: &Q, device: Id<Device>) -> MlText {
    let (value, data) = (crate::fluid_value(q, device), tech_data_text(q, device));
    let data = crate::printed_measure(q, data);
    if value.is_empty() {
        return MlText::neutral(&data);
    }
    if data.is_empty() {
        return value;
    }
    MlText::from_langs((value.languages()).map(|l| {
        let text = format!("{}, {data}", crate::text_in(&value, Some(l)));
        (l.clone(), text)
    }))
}

/// What tells a part apart from the others of its kind, as the part dialog's Data column and its now and then read it
/// (doc 07 §5.11): its technical data as a device's symbol prints them ([`tech_data_text`]: "C16", "24 V, 9 A"); a
/// cable part without them its type ([`cable_type_text`]: "5G1.5"); a terminal its clamps' largest cross-section
/// ("2.5 mm²"); empty when it gives none.
pub fn part_data_text(part: &Part) -> String {
    let tech = values_text(part_values(part));
    if !tech.is_empty() {
        return tech;
    }
    let cores: Vec<_> = part.sections.cable_cores.iter().filter(|c| !c.shield).collect();
    if !cores.is_empty() {
        return cable_type_text(
            cores.iter().map(|c| (c.colour.as_ref(), c.csa.as_ref())),
            part_name(part),
        );
    }
    if part.kind == ew_schema::PartKind::Terminal
        && let Some(max) = part.cp_pattern.iter().filter_map(|c| c.csa_max).max()
    {
        return format!("{max} mm\u{b2}");
    }
    String::new()
}

/// What a part is called where its number or its cores would say less: its type designation, else its number; `None` for
/// a placeholder without a designation.
pub fn part_name(part: &Part) -> Option<&str> {
    (part.type_designation.as_ref().map(|t| t.as_str()))
        .or_else(|| (!part.is_placeholder()).then(|| part.part_number.as_str()))
}

/// What a wire needs: the core it was given or has, and the place it needs where the part has no core of that name
/// (doc 08 §7.2.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CoreNeed<'a> {
    /// The core name the wire already has or was given, if any.
    pub core: Option<&'a str>,
    /// The kind of place the wire needs when the part does not name `core`.
    pub place: CorePlace,
}

/// Which kind of conductor a wire needs when the part has no core of the name it already has (doc 08 §7.2.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CorePlace {
    /// Any non-shield, non-green-yellow core.
    Core,
    /// A green-yellow protective conductor core.
    GreenYellow,
    /// A cable shield conductor.
    Shield,
}

/// Why a cable part has no place for every wire ([`cable_room`], doc 08 §7.2.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CableShort {
    /// One or more wires are left without a place, and the part has at least as many shields free.
    ShieldFree,
    /// A protective conductor (PE or PEN) has no green-yellow core left.
    GreenYellow,
    /// More non-PE, non-shield wires need a core than the part has non-PE cores.
    Cores {
        /// Non-PE, non-shield cores on the part.
        have: usize,
        /// Wires needing such a core.
        need: usize,
    },
    /// A shield's wire has no shield left.
    Shields,
}

impl CableShort {
    /// The one wording of this shortage, shared by the Cable form, the part dialog and `part.assign`
    /// (doc 08 §7.2.1).
    pub fn text(&self) -> ew_l10n::Text {
        match *self {
            Self::ShieldFree => text!("cable-short-shield-free"),
            Self::GreenYellow => text!("cable-short-green-yellow"),
            Self::Cores { have, need } => {
                text!("cable-short-cores", have.to_string(), need.to_string())
            }
            Self::Shields => text!("cable-short-shields"),
        }
    }
}

/// The core of the part each wire takes, and what is short, if anything ([`cable_room`], doc 08 §7.2.1).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CableRoom {
    /// The part's core each wire takes, by its index; `None` where none is left for it.
    pub given: Vec<Option<usize>>,
    /// What is short, if any wire was left without a place.
    pub short: Option<CableShort>,
}

/// Whether a pin or terminal name identifies a shield's wire (doc 08 §7.2.1 rule 8): `SH` (with or without a number)
/// or `SHIELD`. No other place reads that name.
fn is_shield_name(name: &str) -> bool {
    let s = name.trim();
    if s.eq_ignore_ascii_case("SHIELD") {
        return true;
    }
    s.len() >= 2
        && s.as_bytes()[..2].eq_ignore_ascii_case(b"SH")
        && s[2..].bytes().all(|b| b.is_ascii_digit())
}

/// Whether `end` is at a pin or a terminal named `SH` (with or without a number) or `SHIELD` (doc 08 §7.2.1 rule 8).
fn end_is_shield_named(q: &Q, end: &ew_schema::Endpoint) -> bool {
    let ew_schema::Endpoint::Cp(f, idx) = end else {
        return false;
    };
    if q.get::<crate::FunctionCps>(*f)
        .iter()
        .any(|cp| cp.idx == *idx && is_shield_name(&cp.designation))
    {
        return true;
    }
    q.functions()
        .get(*f)
        .and_then(|func| func.device)
        .and_then(|dev| q.devices().get(dev))
        .and_then(|dev| dev.aspects.terminal.as_ref())
        .is_some_and(|t| is_shield_name(t.designation.as_str()))
}

/// What `conn`'s potential says of its type, from [`crate::PotentialFlow`] (propagated through pass-through pairs) and
/// [`crate::said_type`] (own type or conductor-named potential).
fn wire_potential_type(
    q: &Q,
    partition: &crate::Partition,
    conn: &ew_schema::Connection,
) -> Option<ew_schema::PotentialType> {
    let pot = ew_model::EndpointKey::of(&conn.a)
        .or_else(|| ew_model::EndpointKey::of(&conn.b))
        .and_then(|ep| partition.potential_at(ep))?;
    q.get::<crate::PotentialFlow>(pot.id)
        .as_ref()
        .as_ref()
        .and_then(|e| e.ptype.as_ref().map(|a| a.value.clone()))
        .or_else(|| crate::said_type(q, pot.id))
}

/// The one answer to whether `conn` is the shield's wire (doc 08 §7.2.1 rule 8): its core says so when it has one;
/// without a core, an end named `SH` (with or without a number) or `SHIELD` counts only where the wire's potential
/// is said to be protective earth (`PE`) or functional earth (`FE`).
fn is_shield_wire(q: &Q, partition: &crate::Partition, conn: &ew_schema::Connection) -> bool {
    if let ew_schema::ConnectionKind::Core(k) = conn.kind {
        return q.conductors().get(k).is_some_and(|c| c.shield);
    }
    if !matches!(
        wire_potential_type(q, partition, conn),
        Some(ew_schema::PotentialType::Pe | ew_schema::PotentialType::Fe)
    ) {
        return false;
    }
    end_is_shield_named(q, &conn.a) || end_is_shield_named(q, &conn.b)
}

/// The pin or terminal named `SH` or `SHIELD` that the wire `conn` ends at, by its tag (`-X1:SH9`, `-M1:SH`), where
/// that name does not make it the shield's wire: it is no core yet and nothing says its potential is PE or FE (doc 08
/// §7.2.1 rule 8). It is given a core like any other wire, so the Cable form names it.
pub fn shield_end_off_earth(q: &Q, conn: Id<ew_schema::Connection>) -> Option<String> {
    let partition = q.get::<crate::PotentialPartition>(());
    let connections = q.connections();
    let conn = connections.get(conn)?;
    if matches!(conn.kind, ew_schema::ConnectionKind::Core(_)) || is_shield_wire(q, &partition, conn) {
        return None;
    }
    let end = [&conn.a, &conn.b]
        .into_iter()
        .find(|e| end_is_shield_named(q, e))?;
    let ew_schema::Endpoint::Cp(f, idx) = end else {
        return None;
    };
    let cp = crate::CpRef::new(*f, *idx);
    // A terminal by its strip and number, without the clamp's letter.
    let terminal = crate::cp_device(q, cp)
        .filter(|(d, _)| q.devices().get(*d).is_some_and(|d| d.aspects.terminal.is_some()));
    Some(terminal.map_or_else(
        || crate::cp_label(q, cp),
        |(d, level)| crate::short_names(q)(d, level),
    ))
}

/// Whether a conductor of type `t` is a protective conductor, the one a green-yellow core and colour are for: PE or
/// PEN, never a functional earth.
pub fn is_protective(t: &ew_schema::PotentialType) -> bool {
    matches!(t, ew_schema::PotentialType::Pe | ew_schema::PotentialType::Pen)
}

/// Whether `colour` is green-yellow, a protective conductor's: the one answer for a core of a part, of a written type
/// and of the cable group in Parts.
pub fn is_green_yellow(colour: Option<&ew_schema::ColourSpec>) -> bool {
    colour
        == Some(&ew_schema::ColourSpec::two(
            ew_schema::ColourCode::Iec(ew_schema::IecColour::Gn),
            ew_schema::ColourCode::Iec(ew_schema::IecColour::Ye),
        ))
}

/// Whether `c` is a green-yellow protective conductor core (not a shield).
fn is_green_yellow_core(c: &ew_schema::CableCore) -> bool {
    !c.shield && is_green_yellow(c.colour.as_ref())
}

/// One need per core: its wires, several where a cable's core runs on over pages, and the name of the core they were
/// given or have. The one answer to which wire is a protective conductor's and which the shield's (doc 08 §7.2.1
/// rule 8).
pub fn core_needs<'a>(q: &Q, cores: &[(&[Id<ew_schema::Connection>], Option<&'a str>)]) -> Vec<CoreNeed<'a>> {
    let partition = q.get::<crate::PotentialPartition>(());
    let connections = q.connections();
    cores
        .iter()
        .map(|(wires, core)| {
            let core = core.map(str::trim).filter(|s| !s.is_empty());
            let mut shield = false;
            let mut protective = false;
            for w in *wires {
                let Some(conn) = connections.get(*w) else {
                    continue;
                };
                if is_shield_wire(q, &partition, conn) {
                    shield = true;
                }
                protective |= wire_potential_type(q, &partition, conn).is_some_and(|t| is_protective(&t));
            }
            let place = if shield {
                CorePlace::Shield
            } else if protective {
                CorePlace::GreenYellow
            } else {
                CorePlace::Core
            };
            CoreNeed { core, place }
        })
        .collect()
}

/// The core of `cores` each wire in `wires` takes, and what is short, if anything (doc 08 §7.2.1): a core that was
/// given or that the wire has, and that the part names, goes first, whatever its colour; of the rest each wire takes
/// a place of its own kind (no wire but a protective conductor's takes a green-yellow core, and none but the shield's
/// a shield).
/// `CableShort::ShieldFree` when wires are left without a place and the part has at least as many shields free.
pub fn cable_room(cores: &[ew_schema::CableCore], wires: &[CoreNeed<'_>]) -> CableRoom {
    let mut taken = vec![false; cores.len()];
    let mut given: Vec<Option<usize>> = vec![None; wires.len()];
    for (idx, need) in wires.iter().enumerate() {
        let Some(name) = need.core else {
            continue;
        };
        if let Some(i) = (0..cores.len()).find(|&i| !taken[i] && cores[i].core.as_str() == name) {
            taken[i] = true;
            given[idx] = Some(i);
        }
    }
    for (idx, need) in wires.iter().enumerate() {
        if given[idx].is_some() {
            continue;
        }
        let at = (0..cores.len()).find(|&i| {
            !taken[i]
                && match need.place {
                    CorePlace::Shield => cores[i].shield,
                    CorePlace::GreenYellow => is_green_yellow_core(&cores[i]),
                    CorePlace::Core => !cores[i].shield && !is_green_yellow_core(&cores[i]),
                }
        });
        if let Some(i) = at {
            taken[i] = true;
            given[idx] = Some(i);
        }
    }
    let unmatched: Vec<usize> = given
        .iter()
        .enumerate()
        .filter_map(|(i, g)| g.is_none().then_some(i))
        .collect();
    let short = if unmatched.is_empty() {
        None
    } else {
        let free_shields = (0..cores.len()).filter(|&i| !taken[i] && cores[i].shield).count();
        if free_shields >= unmatched.len() {
            Some(CableShort::ShieldFree)
        } else if unmatched.iter().any(|&i| wires[i].place == CorePlace::Shield) {
            Some(CableShort::Shields)
        } else if unmatched
            .iter()
            .any(|&i| wires[i].place == CorePlace::GreenYellow)
        {
            Some(CableShort::GreenYellow)
        } else {
            let have = cores
                .iter()
                .filter(|c| !c.shield && !is_green_yellow_core(c))
                .count();
            let unmatched_core = unmatched
                .iter()
                .filter(|&&i| wires[i].place == CorePlace::Core)
                .count();
            Some(CableShort::Cores {
                have,
                need: have + unmatched_core,
            })
        }
    };
    CableRoom { given, short }
}

/// A cable's type in writing, the one wording of every place that shows it (the Cable form's type and its list of parts,
/// a cable's mark, the part dialog's Data column and its now and then, the part editor's preview): the count of its
/// `cores` (shields left out), `G` with a green-yellow core else `X`, and the cross-section they share, in mm² as a bare
/// number and in another unit after a space (`3G1.5`, `4X0.75`, `2X AWG20`, `3G 250 kcmil`). Cores that share no
/// cross-section (a bus cable's part gives none) make a count, not a type: the cable is called by its part `named`
/// ([`part_name`]) instead, and by the count (`3X`, `5G`) only without one. Empty without cores and without a part. The
/// Cable form reads back each with a cross-section.
pub fn cable_type_text<'a>(
    cores: impl IntoIterator<Item = (Option<&'a ew_schema::ColourSpec>, Option<&'a ew_schema::Csa>)>,
    named: Option<&str>,
) -> String {
    let (colours, csas): (Vec<_>, Vec<_>) = cores.into_iter().unzip();
    let shared = (csas.first().copied().flatten()).filter(|one| csas.iter().all(|c| *c == Some(*one)));
    // csa-form: the cores' size printed as given, a gauge after a space.
    let csa = match (shared, named) {
        (Some(one @ ew_schema::Csa::Mm2(_)), _) => crate::text::csa_text(one).unwrap_or_default(),
        (Some(one), _) => crate::text::csa_text(one)
            .map(|t| format!(" {t}"))
            .unwrap_or_default(),
        (None, Some(name)) => return name.to_owned(),
        (None, None) if colours.is_empty() => return String::new(),
        (None, None) => String::new(),
    };
    let pe = (colours.iter().copied().flatten()).any(|c| crate::text::colour_text(c) == "GNYE");
    format!("{}{}{csa}", colours.len(), if pe { "G" } else { "X" })
}

/// Technical values in writing, in key order joined by ", " (see the module documentation).
fn values_text(mut values: BTreeMap<String, TechVal>) -> String {
    let mut out = Vec::new();
    if let (Some(TechVal::Ident(curve)), Some(TechVal::Quantity(rated))) =
        (values.get("characteristic"), values.get("rated_current"))
        && rated.unit == Unit::A
    {
        out.push(format!("{}{}", curve.as_str(), rated.value));
        values.remove("characteristic");
        values.remove("rated_current");
    }
    out.extend(values.values().filter_map(tech_val_text));
    out.join(", ")
}

/// A technical value in writing: a quantity with its unit ("24 V"), a word as it is; `None` for a value of a newer format.
pub(crate) fn tech_val_text(value: &TechVal) -> Option<String> {
    match value {
        TechVal::Quantity(q) => Some(match q.unit.symbol() {
            "" => q.value.to_string(),
            symbol => format!("{} {symbol}", q.value),
        }),
        TechVal::Ident(i) => Some(i.as_str().to_owned()),
        TechVal::Unknown(_) => None,
    }
}

/// A part's technical values by key: its technical data, and a solenoid valve's coil voltage, which its pneumatic
/// section holds (`fluid.coil`, doc 07-pneumatic-parts), as `coil_voltage` over an older copy's technical value of
/// that key.
pub fn part_values(part: &Part) -> BTreeMap<String, TechVal> {
    let mut values: BTreeMap<String, TechVal> = part
        .tech_data
        .iter()
        .map(|v| (v.key.as_str().to_owned(), v.value.clone()))
        .collect();
    if let Some(volts) = part
        .sections
        .fluid
        .as_ref()
        .and_then(|f| f.coil.as_ref()?.voltage)
    {
        values.insert(
            "coil_voltage".to_owned(),
            TechVal::Quantity(ew_schema::Quantity::new(volts, Unit::V)),
        );
    }
    values
}

/// A solenoid valve's coil voltage as [`part_values`] gives it: its pneumatic section's, else an older copy's technical
/// `coil_voltage`. The one reader of a valve's voltage, for EW-FL-009 and EW-PLC-014 alike.
pub fn coil_voltage(part: &Part) -> Option<ew_units::Dec3> {
    match part_values(part).remove("coil_voltage")? {
        TechVal::Quantity(q) if q.unit == Unit::V => Some(q.value),
        _ => None,
    }
}

/// The technical data of `device` by key: its main part's values ([`part_values`]), the device's own winning by key
/// (doc 07 §9.1 step 4); empty for a device the project does not hold.
fn tech_values(q: &Q, device: Id<Device>) -> BTreeMap<String, TechVal> {
    let mut values: BTreeMap<String, TechVal> = BTreeMap::new();
    let Some(dev) = q.devices().get(device) else {
        return values;
    };
    if let Some(part) = main_part(q, device) {
        values = part_values(&part.item);
    }
    for v in dev.tech_data.iter() {
        values.insert(v.key.as_str().to_owned(), v.value.clone());
    }
    values
}

/// The technical value `key` of `device`: the device's own, else its main part's as its variant lists it ([`main_part`]);
/// `None` without one.
pub fn tech_value(q: &Q, device: Id<Device>, key: &str) -> Option<TechVal> {
    tech_values(q, device).remove(key)
}

/// The rated current of `device` in A: its technical data's `rated_current` (the device's own, else its main part's),
/// when it is a quantity in A or mA.
pub(crate) fn rated_current(q: &Q, device: Id<Device>) -> Option<ew_units::Dec3> {
    amperes(q, device, "rated_current")
}

/// The output current of `device` in A, the protection it states of what it supplies (doc 08 §4.2.1): its technical data's
/// `output_current`, read as [`rated_current`] is.
pub(crate) fn output_current(q: &Q, device: Id<Device>) -> Option<ew_units::Dec3> {
    amperes(q, device, "output_current")
}

fn amperes(q: &Q, device: Id<Device>, key: &str) -> Option<ew_units::Dec3> {
    match tech_value(q, device, key)? {
        TechVal::Quantity(rated) if rated.unit == Unit::A => Some(rated.value),
        TechVal::Quantity(rated) if rated.unit == Unit::Ma => {
            let scaled = if rated.value.0 > 0 {
                (rated.value.0 - 1) / 1_000 + 1
            } else {
                rated.value.0 / 1_000
            };
            Some(ew_units::Dec3(scaled))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_model::Model;
    use ew_schema::{LibDocument, Project, Record};
    use serde_json::json;

    fn uid(n: u128) -> String {
        ew_ids::Uuid::from_u128(n).hyphenated().to_string()
    }

    fn model_with(
        term_desig: &str,
        other_pin: Option<&str>,
        ptype: Option<&str>,
        voltage: Option<&str>,
        shield_core: bool,
    ) -> (Model, Id<ew_schema::Connection>) {
        let project: Project =
            serde_json::from_value(json!({"id": uid(1), "derivation_profile": "2027.1"})).unwrap();
        let fndef = |fid: u128, pin: &str| -> LibDocument {
            serde_json::from_value(json!({
                "$k": "fndef",
                "id": uid(fid),
                "library_id": uid(100),
                "item_id": uid(fid + 100),
                "version": "1.0.0",
                "sha256": format!("sha256:{}", "00".repeat(32)),
                "meta": {},
                "category": ["test", "test", "test"],
                "contact_kind": "pole",
                "cps": [{"idx": 0, "designation": pin}]
            }))
            .unwrap()
        };
        let mut raw = vec![
            json!({"$k": "device", "id": uid(10), "tag": {"letter": "X", "counter": 1}, "kind": "terminal_strip", "strip": {}}),
            json!({"$k": "device", "id": uid(11), "tag": {"letter": "X", "counter": 2}, "kind": "terminal", "terminal": {"strip": uid(10), "seq": 1, "designation": term_desig}}),
            json!({"$k": "function", "id": uid(12), "device": uid(11), "def": uid(30)}),
        ];
        let other_cp_name = match other_pin {
            Some(pin) => {
                raw.push(json!({"$k": "device", "id": uid(20), "tag": {"letter": "M", "counter": 1}}));
                pin
            }
            None => {
                raw.push(json!({"$k": "device", "id": uid(19), "tag": {"letter": "X", "counter": 2}, "kind": "terminal_strip", "strip": {}}));
                raw.push(json!({"$k": "device", "id": uid(20), "tag": {"letter": "X", "counter": 3}, "kind": "terminal", "terminal": {"strip": uid(19), "seq": 1, "designation": "7"}}));
                "a"
            }
        };
        raw.push(json!({"$k": "function", "id": uid(21), "device": uid(20), "def": uid(31)}));
        let kind = if shield_core {
            raw.push(json!({"$k": "device", "id": uid(50), "tag": {"letter": "W", "counter": 1}, "kind": "cable", "cable": {}}));
            raw.push(
                json!({"$k": "conductor", "id": uid(51), "cable": uid(50), "core": "SHIELD", "shield": true}),
            );
            json!({"core": uid(51)})
        } else {
            json!("wire")
        };
        raw.push(json!({
            "$k": "connection",
            "id": uid(40),
            "a": {"cp": [uid(12), 0]},
            "b": {"cp": [uid(21), 0]},
            "kind": kind
        }));
        if ptype.is_some() || voltage.is_some() {
            let mut def =
                json!({"$k": "potential_def", "id": uid(60), "at": {"cp": [uid(12), 0]}, "name": "P"});
            if let Some(t) = ptype {
                def["ptype"] = json!(t);
            }
            if let Some(v) = voltage {
                def["voltage"] = json!(v);
            }
            raw.push(def);
        }
        let records: Vec<Record> = raw
            .into_iter()
            .map(|v| serde_json::from_value(v).unwrap())
            .collect();
        let model = Model::from_records(project, records, vec![fndef(30, "a"), fndef(31, other_cp_name)])
            .expect("valid test model");
        (model, Id::from_uuid(ew_ids::Uuid::from_u128(40)))
    }

    /// Doc 08 §7.2.1 rule 8: `is_shield_wire` / `core_needs` takes a shield core, or a wire named `SH`/`SH<n>`/`SHIELD`
    /// (any case) ONLY where its potential says PE or FE; every other wire is not the shield's.
    #[test]
    fn rule_8_shield_wire_table() {
        use CorePlace::{Core, GreenYellow, Shield};
        let cases = [
            (
                "shield core always Shield",
                "U",
                Some("U1"),
                Some("l1"),
                Some("400"),
                true,
                Shield,
            ),
            (
                "SH terminal to PE pin on PE",
                "SH",
                Some("PE"),
                Some("pe"),
                None,
                false,
                Shield,
            ),
            (
                "sh lowercase terminal to PE pin on PE",
                "sh",
                Some("PE"),
                Some("pe"),
                None,
                false,
                Shield,
            ),
            (
                "SH terminal to terminal 7 on FE",
                "SH",
                None,
                Some("fe"),
                None,
                false,
                Shield,
            ),
            (
                "PLC signal from SH4 to terminal 7",
                "SH4",
                None,
                None,
                None,
                false,
                Core,
            ),
            (
                "M without voltage from SH to terminal 7",
                "SH",
                None,
                Some("m"),
                None,
                false,
                Core,
            ),
            (
                "Signal from SH to terminal 7",
                "SH",
                None,
                Some("signal"),
                None,
                false,
                Core,
            ),
            (
                "PEN from SH to terminal 7",
                "SH",
                None,
                Some("pen"),
                None,
                false,
                GreenYellow,
            ),
            (
                "untyped wire from SH to terminal 7",
                "SH",
                None,
                None,
                None,
                false,
                Core,
            ),
            (
                "SH terminal to U1 on L1 400V",
                "SH",
                Some("U1"),
                Some("l1"),
                Some("400"),
                false,
                Core,
            ),
            (
                "U terminal to SH pin on L1 400V",
                "U",
                Some("SH"),
                Some("l1"),
                Some("400"),
                false,
                Core,
            ),
            (
                "S1 clamp to PE pin on PE",
                "S1",
                Some("PE"),
                Some("pe"),
                None,
                false,
                GreenYellow,
            ),
        ];
        let mut failures = Vec::new();
        for (name, term, other_pin, ptype, voltage, shield_core, want) in cases {
            let (model, wire) = model_with(term, other_pin, ptype, voltage, shield_core);
            let q = Q::new(&model);
            let got = core_needs(&q, &[(&[wire], None)])[0].place;
            if got != want {
                failures.push(format!("{name}: got {got:?}, want {want:?}"));
            }
        }
        assert!(
            failures.is_empty(),
            "rule 8 unit table failures:\n{}",
            failures.join("\n")
        );
    }
}
