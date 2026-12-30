// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the supply comes in (doc 08 §14.1): what stands at a place, and whether a conductor can come in there
//! ([`Session::infeed_place`], [`InfeedPlace::takes`]); where a set of points comes from and a mark's group (§14.2); the
//! levels of a terminal (§14.3); and the devices no supply reaches with the terminals it would come in at (§14.5).
//!
//! Not here: the place catalogue (`catalogue.rs`); the page tables' interruption points (`tables.rs`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ew_derive::{
    CpRef, DrawnPageOrder, FunctionCps, NameSource, PageRef, PotentialAttrsOf, PotentialFlow, PotentialId,
    PotentialNameOf, PotentialPartition, Q, UnfedDevices, VoltageSide, conductor_of_name, cp_label,
    first_drawn_at, is_return, is_supply_mark, role_compatible, supply_marks, supply_origin, voltages_meet,
};
use ew_ids::{Id, Uuid};
use ew_model::EndpointKey;
use ew_schema::{AcDc, Device, Function, PotentialType};
use ew_units::Dec3;
use serde_json::{Value, json};

use super::is_wire;
use crate::commands::MarkSupplyIn;
use crate::geometry::Dir;
use crate::output::potential_edit::{
    given_at, id_of_potential, lone_point, node_of, passed_to, point_name, potential_at, potential_of_id,
    potential_title, said_at,
};
use crate::output::properties::device_tag_text;
use crate::output::{PageTables, TableCp, TableRep};
use crate::{AnyCommand, Session, Text};

/// A conductor that comes in: what a row of the form Incoming supply, or a mark on the pointer, says (doc 08 §14.1).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Conductor {
    /// Its name.
    pub name: String,
    /// Its type; `None` where none is said.
    pub ptype: Option<PotentialType>,
    /// Its voltage in V; `None` where none is said.
    pub voltage: Option<Dec3>,
    /// AC or DC; `None` where neither is said.
    pub ac_dc: Option<AcDc>,
}

impl Conductor {
    /// The conductor `name` with the `values` a person typed ([`Session::potential_values`]).
    pub fn of_values(name: &str, values: &[(String, Value)]) -> Conductor {
        fn read<T: serde::de::DeserializeOwned>(values: &[(String, Value)], path: &str) -> Option<T> {
            let (_, value) = values.iter().find(|(p, v)| p == path && !v.is_null())?;
            serde_json::from_value(value.clone()).ok()
        }
        Conductor {
            name: name.to_owned(),
            ptype: read(values, "ptype"),
            voltage: read(values, "voltage"),
            ac_dc: read(values, "env.ac_dc"),
        }
    }

    /// Its type's stored word (`l1`, `l_plus`); empty where none is said.
    pub fn kind(&self) -> String {
        type_word(self.ptype.as_ref())
    }

    /// Its voltage as a person types it (`24 V DC`), or `AC` or `DC` alone; empty where nothing of it is said.
    pub fn volts(&self) -> String {
        volts_of(self.voltage, self.ac_dc.as_ref())
    }
}

/// The stored word of a type; empty for none.
fn type_word(ptype: Option<&PotentialType>) -> String {
    let word = ptype.and_then(|t| serde_json::to_value(t).ok());
    word.and_then(|w| w.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A voltage with its current as a person types it, or the current alone; empty for neither.
fn volts_of(voltage: Option<Dec3>, ac_dc: Option<&AcDc>) -> String {
    match (voltage, ac_dc) {
        (Some(v), current) => ew_derive::volts_text(v, current),
        (None, Some(AcDc::Ac)) => "AC".to_owned(),
        (None, Some(AcDc::Dc)) => "DC".to_owned(),
        (None, _) => String::new(),
    }
}

/// An infeed: one place where one conductor of a supply comes in, drawn by its supply mark (doc 08 §14.1).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Infeed {
    /// The function of its mark.
    pub mark: Uuid,
    /// The mark's name.
    pub name: String,
    /// The point its mark is joined to, as the page prints it (`-X1:L1`); `None` where it joins nothing.
    pub place: Option<String>,
    /// The page the mark is drawn on, by its number.
    pub page: Option<String>,
    /// Where it comes from (`+Supply / -X0`); empty where that is not known.
    pub origin: String,
}

/// What stands at a place where a supply can come in: see [`Session::infeed_place`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InfeedPlace {
    /// The potential there, by the ID it is picked by.
    pub potential: Uuid,
    /// What the place is on, the same for every place that is one with it ([`TableCp::node`]): two places with one node
    /// hold one conductor.
    pub node: Uuid,
    /// The place as the page prints it (`-X1:L1`); `None` for an interruption point that joins nothing.
    pub place: Option<String>,
    /// The infeed that stands at this very place.
    pub here: Option<Infeed>,
    /// The other infeeds of the potential, in the order of the drawing.
    pub elsewhere: Vec<Infeed>,
    /// The name a person gave the potential, by a definition or an interruption point; `None` where nobody named it.
    pub given: Option<String>,
    /// The other names it goes by: its interruption points'.
    pub aliases: Vec<String>,
    /// The name it prints.
    pub printed: String,
    /// Whether it has a definition.
    pub defined: bool,
    /// Its type, by whatever source: a definition, a pin or the flow.
    pub ptype: Option<PotentialType>,
    /// Its voltage in V, by whatever source.
    pub voltage: Option<Dec3>,
    /// AC or DC, by whatever source.
    pub ac_dc: Option<AcDc>,
    /// The plain interruption point asked for, which would become the mark: a mark pairs with no point, so the potential
    /// is the one there without that pair.
    point: Option<Id<Function>>,
    /// At a pin that no wire reaches, the name of the potential on the other side of its breaker or contact.
    beyond: Option<String>,
    /// What is stated of the voltage there: see [`stated_at`].
    stated: Vec<Stated>,
}

/// What a potential states of its voltage, by its definition or its output, and the name it prints.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Stated {
    side: VoltageSide,
    potential: String,
}

/// How a conductor comes in at a place that takes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ComesIn {
    /// Nobody named the potential there: it becomes the conductor.
    New,
    /// The potential there is that conductor: one infeed more, and the potential stays as it is.
    Again,
}

/// In what a conductor differs from the potential at a place, which therefore does not take it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Differs {
    /// Another name.
    Name,
    /// A type that may not stand with the potential's.
    Type,
    /// A voltage that may not meet the one stated there.
    Voltage {
        /// The potential that states it: the one there, or the one on the other side of a device at the place.
        there: String,
        /// The voltage it states, as a person types it.
        volts: String,
    },
}

/// Whether `a` and `b` are one name, capitals aside.
fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

impl InfeedPlace {
    /// Whether `conductor` can come in here, and how (doc 08 §14.1, R4): **again** where a person named the potential and
    /// it is that conductor, by its name or an alias; **new** where nobody did. In both its type must be one that may
    /// stand with the potential's, and its voltage one that may meet what is stated there (`voltages_meet`, §14.13). An
    /// infeed that stands here already is the caller's to ask ([`Self::here`]).
    ///
    /// # Errors
    ///
    /// In what the two differ: they are two conductors.
    pub fn takes(&self, conductor: &Conductor) -> Result<ComesIn, Differs> {
        let how = match &self.given {
            None => ComesIn::New,
            Some(_) if self.spelled(&conductor.name).is_some() => ComesIn::Again,
            Some(_) => return Err(Differs::Name),
        };
        let types = self.ptype.as_ref().zip(conductor.ptype.as_ref());
        if types.is_some_and(|(there, new)| !role_compatible(there, new)) {
            return Err(Differs::Type);
        }
        let new = VoltageSide {
            ptype: conductor.ptype.clone().or_else(|| self.ptype.clone()),
            voltage: conductor.voltage,
            ac_dc: conductor.ac_dc.clone(),
            returns: false,
        };
        match self.stated.iter().find(|s| !voltages_meet(&s.side, &new)) {
            Some(s) => Err(Differs::Voltage {
                there: s.potential.clone(),
                volts: volts_of(s.side.voltage, s.side.ac_dc.as_ref()),
            }),
            None => Ok(how),
        }
    }

    /// The potential here as a sentence names it: as a person named it, at a pin that no wire reaches the one on the other
    /// side of its device, else as it prints.
    pub fn there(&self) -> &str {
        let named = self.given.as_ref().or(self.beyond.as_ref());
        named.unwrap_or(&self.printed)
    }

    /// The potential's own spelling of `name`: the name a person gave it, or its alias; `None` for another name.
    pub fn spelled(&self, name: &str) -> Option<&str> {
        let own = self.given.iter().chain(&self.aliases);
        own.map(String::as_str).find(|own| same_name(own, name))
    }

    /// Its type's stored word (`l1`, `l_plus`); empty where it has none.
    pub fn kind(&self) -> String {
        type_word(self.ptype.as_ref())
    }

    /// Its voltage as a person types it (`24 V DC`), or `AC` or `DC` alone; empty where it has none.
    pub fn volts(&self) -> String {
        volts_of(self.voltage, self.ac_dc.as_ref())
    }
}

/// Whether the function `f` is a terminal's.
fn is_terminal(q: &Q, f: Id<Function>) -> bool {
    let device = q.functions().get(f).and_then(|f| f.device);
    (device.and_then(|d| q.devices().get(d))).is_some_and(|d| d.aspects.terminal.is_some())
}

/// The points that are one place with `cp`: the clamps of a terminal's level, else the points its function makes one with
/// it.
fn place_points(q: &Q, cp: CpRef) -> Vec<CpRef> {
    if !is_terminal(q, cp.function) {
        return ew_derive::joined_points(q, cp);
    }
    let cps = q.get::<FunctionCps>(cp.function);
    let level = |idx| cps.iter().find(|c| c.idx == idx).map(|c| c.level);
    let own = level(cp.idx);
    (cps.iter().filter(|c| own == Some(c.level)))
        .map(|c| CpRef::new(cp.function, c.idx))
        .collect()
}

/// The connection points the wires on `cp` lead to, through the Ts between them.
fn wired_to(q: &Q, cp: CpRef) -> Vec<CpRef> {
    let mut seen = BTreeSet::from([cp.key()]);
    let mut next = VecDeque::from([cp.key()]);
    let mut out = Vec::new();
    while let Some(at) = next.pop_front() {
        let mut wires: Vec<_> = q.idx().connections_at(at).filter(|c| is_wire(q, *c)).collect();
        wires.sort_unstable();
        let ends = wires.into_iter().filter_map(|w| q.connections().get(w));
        for end in ends
            .flat_map(|c| [EndpointKey::of(&c.a), EndpointKey::of(&c.b)])
            .flatten()
        {
            match end {
                _ if !seen.insert(end) => {}
                EndpointKey::Cp(function, idx) => out.push(CpRef::new(function, idx)),
                EndpointKey::Junction(_) => next.push_back(end),
            }
        }
    }
    out
}

/// The point the wire of the interruption point `f` stands at: the terminal it leads to, else the pin, by Ts to several
/// the first in the order of the drawing; `None` where it joins none.
fn joined_at(q: &Q, f: Id<Function>) -> Option<CpRef> {
    let ends = wired_to(q, CpRef::new(f, 0)).into_iter();
    ends.min_by_key(|end| {
        let drawn = first_drawn_at(q, end.function);
        (!is_terminal(q, end.function), drawn, end.function, end.idx)
    })
}

/// The mark of the infeed that stands at the place of `cp`, whichever of its points the mark joins; of several the first
/// in the order of the drawing.
fn infeed_at(q: &Q, cp: CpRef) -> Option<Id<Function>> {
    if is_supply_mark(q, cp.function) {
        return Some(cp.function);
    }
    let place = place_points(q, cp);
    let stands =
        |f: &Id<Function>| is_supply_mark(q, *f) && joined_at(q, *f).is_some_and(|at| place.contains(&at));
    let ends = place.iter().flat_map(|p| wired_to(q, *p)).map(|end| end.function);
    ends.filter(stands).min_by_key(|f| (first_drawn_at(q, *f), *f))
}

/// A connection point as a sentence names a place: a terminal by its number, on a block by its level's own, without the
/// clamp.
fn place_label(q: &Q, cp: CpRef) -> String {
    let label = cp_label(q, cp);
    match label.split_once('/') {
        // A device's pin keeps its whole name, a slash of its own too (`-101A1:X1/P1:1`).
        Some((terminal, _clamp)) if is_terminal(q, cp.function) => terminal.to_owned(),
        _ => label,
    }
}

/// The page `f` is drawn on first, by its number.
fn page_of(q: &Q, f: Id<Function>) -> Option<String> {
    let reps = q.idx().reps_of_function(f).filter_map(|r| q.reps().get(r));
    let order = q.get::<DrawnPageOrder>(());
    let page = reps
        .map(|r| r.page)
        .min_by_key(|p| order.position(PageRef::Drawn(*p)).unwrap_or(usize::MAX))?;
    q.pages().get(page).map(|p| ew_derive::folio_label(p).to_string())
}

/// The infeed of the mark `f`.
fn infeed(q: &Q, f: Id<Function>) -> Infeed {
    Infeed {
        mark: f.as_uuid(),
        name: point_name(q, CpRef::new(f, 0)).unwrap_or_default(),
        place: joined_at(q, f).map(|cp| place_label(q, cp)),
        page: page_of(q, f),
        origin: supply_origin(q, f),
    }
}

/// What is stated of the voltage where a conductor comes in at `cp` on the potential `id` (doc 08 §14.13): on that
/// potential; where it states no voltage, also on the other side of each device that passes it on, in the order of their
/// names. A return is held against nothing, so the devices on it are not asked.
fn stated_at(q: &Q, id: PotentialId, cp: CpRef, printed: &str) -> Vec<Stated> {
    let ptype = |p| {
        let flow = q.get::<PotentialFlow>(p);
        (flow.as_ref().as_ref()).and_then(|e| e.ptype.as_ref().map(|t| t.value.clone()))
    };
    let on = |p| VoltageSide {
        ptype: ptype(p),
        ..q.get::<PotentialAttrsOf>(p).stated.clone()
    };
    let part = q.get::<PotentialPartition>(());
    let (side, points) = match part.get(id) {
        Some(p) => (on(id), p.cps.clone()),
        None => {
            let points = ew_derive::joined_points(q, cp);
            let given = given_at(q, &points).as_ref().map(VoltageSide::of_output);
            let side = VoltageSide {
                ptype: said_at(q, id, cp).ptype,
                ..given.unwrap_or_default()
            };
            (side, points)
        }
    };
    let alone = side.voltage.is_some() || side.ptype.as_ref().is_some_and(is_return);
    let mut beyond: Vec<Stated> = Vec::new();
    if !alone {
        beyond.extend(passed_to(q, &points).into_iter().map(|p| Stated {
            side: on(p),
            potential: q.get::<PotentialNameOf>(p).name.text.clone(),
        }));
        beyond.sort_by(|a, b| ew_mltext::natural_cmp(&a.potential, &b.potential));
    }
    let own = Stated {
        side,
        potential: printed.to_owned(),
    };
    std::iter::once(own).chain(beyond).collect()
}

/// What stands at the point `cp`: see [`Session::infeed_place`]. `point`: it is a plain point that `q` holds as a mark
/// already.
pub(super) fn infeed_place(q: &Q, cp: CpRef, point: bool) -> Option<InfeedPlace> {
    let potential = potential_at(q, cp.key())?;
    let id = potential_of_id(q, potential)?;
    let is_point =
        (q.functions().get(cp.function)).is_some_and(|f| matches!(f.kind, ew_schema::FunctionKind::Ip(_)));
    // An interruption point stands at what its wire joins.
    let at = if is_point {
        joined_at(q, cp.function)
    } else {
        Some(cp)
    };
    let here = infeed_at(q, cp).or_else(|| infeed_at(q, at?));
    let said = said_at(q, id, cp);
    let part = q.get::<PotentialPartition>(());
    let names = part.get(id).map(|_| q.get::<PotentialNameOf>(id));
    // The name of a point that is to become the mark is no name of the potential it comes in on.
    let own = point && (part.get(id)).is_none_or(|p| p.ips.iter().all(|f| *f == cp.function));
    let marks = names.as_ref().map(|_| supply_marks(q, id)).unwrap_or_default();
    let (given, printed) = match &names {
        Some(n) => (
            match n.name.source {
                NameSource::Def(_) => true,
                NameSource::SourceIp(_) => !own,
                _ => false,
            }
            .then(|| n.name.text.clone()),
            n.name.text.clone(),
        ),
        None => (
            point_name(q, cp).filter(|_| !own),
            potential_title(q, potential).unwrap_or_default(),
        ),
    };
    let beyond = names.is_none().then(|| {
        let other = passed_to(q, &ew_derive::joined_points(q, cp))
            .into_iter()
            .next()?;
        Some(q.get::<PotentialNameOf>(other).name.text.clone())
    });
    Some(InfeedPlace {
        stated: stated_at(q, id, cp, given.as_ref().unwrap_or(&printed)),
        beyond: beyond.flatten(),
        potential,
        node: node_of(q, cp),
        place: at.map(|cp| place_label(q, cp)),
        here: here.map(|f| infeed(q, f)),
        elsewhere: (marks.into_iter().filter(|f| Some(*f) != here))
            .map(|f| infeed(q, f))
            .collect(),
        given,
        aliases: names.map(|n| n.aliases.clone()).unwrap_or_default(),
        printed,
        defined: matches!(id, PotentialId::Def(_)),
        ptype: said.ptype,
        voltage: said.voltage,
        ac_dc: said.ac_dc,
        point: point.then_some(cp.function),
    })
}

/// The location, as it prints, and the device the external reference `x` names, each empty for none.
fn source_words(q: &Q, x: Id<ew_schema::ExternalRef>) -> Option<(String, String)> {
    let x = q.external_refs().get(x).cloned()?;
    let location = match x.location {
        Some(l) => {
            q.structure_nodes().get(l)?;
            q.get::<ew_derive::StructurePath>(l).designation()
        }
        None => String::new(),
    };
    let device = x.device.as_ref().map(ToString::to_string);
    Some((location, device.unwrap_or_default()))
}

/// The number a terminal's clamp is printed with: `L1` of `-X1:L1/a`.
fn terminal_number(label: &str) -> &str {
    let clamp = label.rsplit(':').next().unwrap_or_default();
    clamp.split('/').next().unwrap_or_default()
}

/// One level of a terminal as one symbol draws it: the one place that says which of its clamps a supply joins and at
/// which its potential is read (doc 08 §14.3 rule 4). A block of two levels has two, each drawn by a symbol of its own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TerminalLevel<'a> {
    /// Its clamps on the page, in index order; at least one.
    clamps: Vec<&'a TableCp>,
}

impl<'a> TerminalLevel<'a> {
    /// The clamp a supply joins: one without a wire or a core on any page; of several the one that faces up, then left.
    pub fn free(&self) -> Option<&'a TableCp> {
        let rank = |c: &TableCp| match c.dir {
            Some(Dir::Up) => 0,
            Some(Dir::Left) => 1,
            Some(Dir::Down) => 2,
            Some(Dir::Right) | None => 3,
        };
        (self.clamps.iter())
            .filter(|c| !c.taken && c.dir.is_some() && !c.fluid)
            .min_by_key(|c| (rank(c), c.idx))
            .copied()
    }

    /// The clamp its potential is read at: the first with a wire, else the first on a potential (a bridge, a definition),
    /// else the free one.
    pub fn reached(&self) -> &'a TableCp {
        let first = |of: fn(&TableCp) -> bool| self.clamps.iter().find(|c| of(c)).copied();
        first(|c| c.taken)
            .or_else(|| first(|c| c.potential.is_some()))
            .or_else(|| self.free())
            .unwrap_or(self.clamps[0])
    }
}

impl PageTables {
    /// The connection points the symbol `rep` draws; those of its functions where another symbol of the page draws them
    /// already ([`TableCp::rep`] names one).
    pub fn drawn_by(&self, rep: &TableRep) -> Vec<&TableCp> {
        let own: Vec<&TableCp> = self.cps.iter().filter(|c| c.rep == rep.id).collect();
        if !own.is_empty() {
            return own;
        }
        let of_functions = self.cps.iter().filter(|c| rep.functions.contains(&c.function));
        of_functions.collect()
    }

    /// The levels of a terminal the symbol `rep` draws, in order; none for the symbol of anything else.
    pub fn levels(&self, rep: &TableRep) -> Vec<TerminalLevel<'_>> {
        let mut levels: BTreeMap<_, Vec<&TableCp>> = BTreeMap::new();
        for c in self.drawn_by(rep).into_iter().filter(|c| c.side.is_some()) {
            let at = rep.functions.iter().position(|f| *f == c.function);
            levels.entry((at, c.level)).or_default().push(c);
        }
        (levels.into_values())
            .map(|mut clamps| {
                clamps.sort_by_key(|c| c.idx);
                TerminalLevel { clamps }
            })
            .collect()
    }
}

impl Session {
    /// What stands at the connection point `idx` of `function`, where a supply can come in (doc 08 §14.1): the potential,
    /// the infeed of this very place and the others of the potential. A level of a terminal is one place, whichever of its
    /// clamps is asked; an interruption point's place is what its wire joins, and the potential of a plain one is what is
    /// there once it is a mark, which pairs with no point of another page. `None` where there is no potential (no such
    /// point, a fluid port).
    pub fn infeed_place(&self, function: Uuid, idx: u16) -> Option<InfeedPlace> {
        let cp = CpRef::new(Id::from_uuid(function), idx);
        let q = self.query();
        let Some(marked) = self.with_mark(cp.function) else {
            return infeed_place(&q, cp, false);
        };
        let stands = joined_at(&q, cp.function).and_then(|at| infeed_at(&q, at));
        Some(InfeedPlace {
            here: stands.map(|f| infeed(&q, f)),
            node: node_of(&q, cp),
            ..infeed_place(&marked, cp, true)?
        })
    }

    /// The project with the plain interruption point `f` a supply mark; `None` for any other function.
    fn with_mark(&self, f: Id<Function>) -> Option<Q> {
        let q = self.query();
        let plain =
            |f: &Function| matches!(&f.kind, ew_schema::FunctionKind::Ip(ip) if ip.external.is_none());
        q.functions().get(f).filter(|f| plain(f))?;
        let part = q.get::<PotentialPartition>(());
        let on = potential_at(&q, CpRef::new(f, 0).key()).and_then(|p| potential_of_id(&q, p));
        // One that pairs with none is on the same potential either way.
        if on
            .and_then(|p| part.get(p))
            .is_none_or(|p| p.ips.iter().all(|i| *i == f))
        {
            return Some(q);
        }
        let command = MarkSupplyIn {
            points: vec![f],
            location: None,
            location_node: None,
            device: None,
            remove: false,
            group: None,
        };
        let model = self.world().model.clone();
        let mut engine = ew_commands::Engine::new(model, ew_commands::EngineOptions::default());
        let preview = engine.preview(&command).ok()?;
        Some(self.query_over(preview.candidate()))
    }

    /// The page and the symbol the supply mark `mark` (its function) is drawn by, the first of several; `None` for another
    /// function.
    pub fn mark_drawn_at(&self, mark: Uuid) -> Option<(Uuid, Uuid)> {
        let q = self.query();
        let f = Some(Id::<Function>::from_uuid(mark)).filter(|f| is_supply_mark(&q, *f))?;
        let reps = q.idx().reps_of_function(f);
        let rep = reps.min()?;
        Some((q.reps().get(rep)?.page.as_uuid(), rep.as_uuid()))
    }

    /// Where another potential than the one at `place` stands that a person named `name`, capitals aside: the place its
    /// first infeed comes in at, else its first connection point, and that page (doc 08 §14.1, R22); of every potential
    /// for a mark that joins nothing. `None` where no other bears it.
    pub fn name_borne_at(&self, name: &str, place: Option<&InfeedPlace>) -> Option<(String, Option<String>)> {
        let point = place.and_then(|p| p.point);
        let q = point
            .and_then(|f| self.with_mark(f))
            .unwrap_or_else(|| self.query());
        let part = q.get::<PotentialPartition>(());
        let own = place.and_then(|p| potential_of_id(&q, p.potential));
        let bears = |id| {
            let n = q.get::<PotentialNameOf>(id);
            matches!(n.name.source, NameSource::Def(_) | NameSource::SourceIp(_))
                && same_name(&n.name.text, name)
        };
        let places = (part.potentials())
            .filter(|p| Some(p.id) != own && bears(p.id))
            .filter_map(|p| {
                let mut marks = supply_marks(&q, p.id).into_iter();
                let infeed = marks.find_map(|f| Some((f, joined_at(&q, f)?)));
                let first = || {
                    let pins = p
                        .cps
                        .iter()
                        .filter(|cp| p.ips.binary_search(&cp.function).is_err());
                    let cp = pins.min_by_key(|cp| (first_drawn_at(&q, cp.function), **cp));
                    cp.or(p.cps.first()).map(|cp| (cp.function, *cp))
                };
                infeed.or_else(first)
            });
        let (drawn, cp) = places.min_by_key(|(f, cp)| (first_drawn_at(&q, *f), *cp))?;
        Some((place_label(&q, cp), page_of(&q, drawn)))
    }

    /// The first device no supply reaches, by its tag, and how many more there are, while the project has no supply mark
    /// yet and one of them protects its wires (doc 08 §14.5 rule 2: what the window says unasked); `None` otherwise.
    pub fn supply_missing(&self) -> Option<(String, usize)> {
        let q = self.query();
        if q.functions().iter().any(|(f, _)| is_supply_mark(&q, f)) {
            return None;
        }
        let unfed = q.get::<UnfedDevices>(());
        let first = unfed.first().filter(|_| unfed.iter().any(|u| u.protects))?;
        Some((device_tag_text(&q, first.device), unfed.len() - 1))
    }

    /// The terminals the missing supply would come in at (doc 08 §14.5 rule 3): the page and the terminals' symbols on it,
    /// each of the level that is meant. They are those on the potential `potential`, or on one of every device no supply
    /// reaches, on the first strip in drawing order, with those of that strip and page whose designation is a conductor's
    /// word; each has a side without a wire. `None` where there is no such terminal.
    pub fn unfed_terminals(&self, potential: Option<Uuid>) -> Option<(Uuid, Vec<Uuid>)> {
        let q = self.query();
        let part = q.get::<PotentialPartition>(());
        let wanted: Vec<PotentialId> = match potential {
            Some(id) => potential_of_id(&q, id).into_iter().collect(),
            None => {
                let unfed = q.get::<UnfedDevices>(());
                unfed.iter().flat_map(|u| u.inputs.iter().copied()).collect()
            }
        };
        // The points of each; a terminal no wire reaches yet is a potential to be, of one point.
        let points: Vec<CpRef> = (wanted.iter())
            .flat_map(|p| match part.get(*p) {
                Some(p) => p.cps.clone(),
                None => lone_point(&q, id_of_potential(*p)).into_iter().collect(),
            })
            .collect();
        let nodes: BTreeSet<Uuid> = points.iter().map(|cp| node_of(&q, *cp)).collect();
        let strip_of = |device: Id<Device>| Some(q.devices().get(device)?.aspects.terminal.as_ref()?.strip);
        // The pages with a terminal on one of them, in drawing order.
        let order = q.get::<DrawnPageOrder>(());
        let pages: BTreeSet<_> = (points.iter())
            .map(|cp| cp.function)
            .filter(|f| {
                let device = q.functions().get(*f).and_then(|f| f.device);
                device.and_then(strip_of).is_some()
            })
            .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
            .filter_map(|r| {
                let page = q.reps().get(r)?.page;
                Some((order.position(PageRef::Drawn(page))?, page))
            })
            .collect();
        pages.into_iter().find_map(|(_, page)| {
            let tables = self.page_tables(&ew_derive::folio_label(q.pages().get(page)?))?;
            // The terminals' symbols with a level a supply can come in at: whether that is on a wanted potential, and
            // whether its number is a conductor's word.
            let free: Vec<(Uuid, Id<Device>, bool, bool)> = (tables.reps.iter())
                .filter_map(|rep| {
                    let strip = strip_of(Id::from_uuid(rep.device?))?;
                    let levels = tables.levels(rep);
                    let clamps: Vec<&TableCp> = levels.iter().filter_map(TerminalLevel::free).collect();
                    let on = clamps.iter().any(|c| nodes.contains(&c.node));
                    let named =
                        (clamps.iter()).any(|c| conductor_of_name(terminal_number(&c.label)).is_some());
                    (!clamps.is_empty()).then_some((rep.id, strip, on, named))
                })
                .collect();
            // By place, down the page and then across it, as the tables list them.
            let (_, first, ..) = *free.iter().find(|(_, _, on, _)| *on)?;
            let symbols = (free.iter())
                .filter(|(_, strip, on, named)| *strip == first && (*on || *named))
                .map(|(rep, ..)| *rep);
            Some((tables.page, symbols.collect()))
        })
    }

    /// What the project's supply brings as the form's choice words it (`supply_3p`, `supply_3p_no_n`, `supply_1p`,
    /// `supply_dc`) and its voltage as typed (`400 V AC`, `24 V DC`); `None` without supply settings.
    pub fn project_supply(&self) -> Option<(&'static str, String)> {
        let q = self.query();
        let s = q.project().supply.clone()?;
        let dc = s.frequency == ew_units::Dec3::ZERO;
        let system = match (dc, s.phases, s.neutral) {
            (true, ..) => "supply_dc",
            (_, 1, _) => "supply_1p",
            (_, _, true) => "supply_3p",
            (_, _, false) => "supply_3p_no_n",
        };
        Some((system, format!("{} V {}", s.u_nom, if dc { "DC" } else { "AC" })))
    }

    /// The cable device UUID of a connection `conn` (whether `Core` or `Bus` carrying a cable), if any.
    pub fn connection_cable(&self, conn: Uuid) -> Option<Uuid> {
        let q = self.query();
        let c = q.connections().get(Id::from_uuid(conn))?;
        match &c.kind {
            ew_schema::ConnectionKind::Core(cond) => q.conductors().get(*cond).map(|k| k.cable.as_uuid()),
            ew_schema::ConnectionKind::Bus(b) => b.cable.map(|id| id.as_uuid()),
            _ => None,
        }
    }

    /// Whether the project's cable `cable` connects nothing (`ew_derive::cable_connects`, doc 08 §7.8); `false` for a
    /// device that is no cable or is gone.
    pub fn cable_connects_nothing(&self, cable: Uuid) -> bool {
        let q = self.query();
        let cable = Id::from_uuid(cable);
        q.devices().get(cable).is_some_and(|d| d.aspects.cable.is_some())
            && !ew_derive::cable_connects(&q, cable)
    }

    /// Where the interruption point `point` (its function) comes from: its external reference's location as it prints
    /// and the device there (`+MA+UP`, `-X0`), each empty where the reference holds none; `None` for a point without
    /// one.
    pub fn supply_source(&self, point: Uuid) -> Option<(String, String)> {
        let q = self.query();
        let ew_schema::FunctionKind::Ip(ip) = &q.functions().get(Id::from_uuid(point))?.kind else {
            return None;
        };
        source_words(&q, ip.external?)
    }

    /// Where a new supply starts as coming from: the origin of the project's supply, else that of the first infeed in the
    /// order of the drawing that names one, as [`Self::supply_source`] says it; `None` where neither does.
    pub fn proposed_source(&self) -> Option<(String, String)> {
        let q = self.query();
        source_words(&q, q.get::<ew_derive::ProjectSupply>(()).home?)
    }

    /// The location that the text `typed` names as where a supply comes from ([`Self::typed_node`]); `None` for a code
    /// that no location has, a new one at the top.
    ///
    /// # Errors
    ///
    /// The refusal in words of a text that names more than one location, or a path that no location has.
    pub fn supply_location(&self, typed: &str) -> Result<Option<Uuid>, Text> {
        let sign = ew_rds::Aspect::Location.default_sign();
        let path = typed.trim().trim_start_matches(sign).contains(sign);
        match self.typed_node(ew_rds::Aspect::Location, typed) {
            Ok(node) => Ok(Some(node)),
            Err(why) if path || why.key() != "typed-node-missing" => Err(why),
            Err(_) => {
                ew_derive::node_code(ew_rds::Aspect::Location, typed)?;
                Ok(None)
            }
        }
    }

    /// The `ip.supply_in` that says `points` come from `location` and from `device` there, each not known where its
    /// text is empty ([`Self::supply_location`]).
    ///
    /// # Errors
    ///
    /// The refusal in words of the location.
    pub fn supply_in_command(
        &self,
        points: &[Uuid],
        location: &str,
        device: &str,
    ) -> Result<AnyCommand, Text> {
        let known = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        let mut params = json!({
            "points": points.iter().map(Uuid::to_string).collect::<Vec<_>>(),
            "device": known(device),
        });
        if let Some(typed) = known(location) {
            match self.supply_location(&typed)? {
                Some(node) => params["location_node"] = json!(node.to_string()),
                None => params["location"] = json!(typed),
            }
        }
        // The device, and the code of a new location, are the text typed: the engine reads and refuses them.
        Ok(AnyCommand::named::<MarkSupplyIn>(params))
    }

    /// The other points of the group of the marked supply point `point` (`IpSpec::group`): the points of its
    /// place with its group, in ID order; empty for a point in no group.
    pub fn supply_group(&self, point: Uuid) -> Vec<Uuid> {
        let q = self.query();
        let spec = |f: &ew_schema::Function| match &f.kind {
            ew_schema::FunctionKind::Ip(ip) => ip.external.zip(ip.group),
            _ => None,
        };
        let Some(mine) = q.functions().get(Id::from_uuid(point)).and_then(|f| spec(f)) else {
            return Vec::new();
        };
        q.functions()
            .iter()
            .filter(|(id, f)| id.as_uuid() != point && spec(f) == Some(mine))
            .map(|(id, _)| id.as_uuid())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PotentialType::{L1, L2, LPlus, M, N, Pe};

    fn conductor(name: &str, ptype: Option<PotentialType>, volts: Option<(i64, AcDc)>) -> Conductor {
        Conductor {
            name: name.to_owned(),
            ptype,
            voltage: volts.as_ref().map(|(v, _)| Dec3(v * 1000)),
            ac_dc: volts.map(|(_, current)| current),
        }
    }

    /// A place on the potential `there`, named by a person where `given`.
    fn place(there: Conductor, given: bool) -> InfeedPlace {
        let side = VoltageSide {
            ptype: there.ptype.clone(),
            voltage: there.voltage,
            ac_dc: there.ac_dc.clone(),
            returns: false,
        };
        InfeedPlace {
            potential: Uuid::nil(),
            node: Uuid::nil(),
            place: Some("-X1:1".to_owned()),
            here: None,
            elsewhere: Vec::new(),
            given: given.then(|| there.name.clone()),
            aliases: vec!["Alias".to_owned()],
            printed: there.name,
            defined: false,
            ptype: there.ptype,
            voltage: there.voltage,
            ac_dc: there.ac_dc,
            point: None,
            beyond: None,
            stated: vec![Stated {
                side,
                potential: "Feed".to_owned(),
            }],
        }
    }

    /// Doc 08 §14.1, R4: which conductor a potential takes, and in what another differs.
    #[test]
    fn r4_a_potential_takes_the_conductor_it_is() {
        use AcDc::{Ac, Dc};
        use ComesIn::{Again, New};
        use Differs::{Name, Type};
        let apart = |volts: &str| {
            Err(Differs::Voltage {
                there: "Feed".to_owned(),
                volts: volts.to_owned(),
            })
        };
        let dc = |v| Some((v, Dc));
        let ac = |v| Some((v, Ac));
        let c = conductor;
        for (there, given, comes, want) in [
            (c("PE", Some(Pe), None), true, c("PE", Some(Pe), None), Ok(Again)),
            (c("PE", Some(Pe), None), true, c("pe", None, None), Ok(Again)),
            (
                c("PE", Some(Pe), None),
                true,
                c("ALIAS", Some(Pe), None),
                Ok(Again),
            ),
            // The voltage of a return is never held against another.
            (
                c("0V", Some(M), dc(24)),
                true,
                c("0V", Some(M), dc(12)),
                Ok(Again),
            ),
            (c("N", Some(N), ac(230)), true, c("N", Some(N), dc(24)), Ok(Again)),
            // What either side leaves open is not compared.
            (
                c("24V", None, None),
                true,
                c("24V", Some(LPlus), dc(24)),
                Ok(Again),
            ),
            (
                c("24V", Some(LPlus), dc(24)),
                true,
                c("24V", None, None),
                Ok(Again),
            ),
            (c("", None, None), false, c("24V", Some(LPlus), dc(24)), Ok(New)),
            // Nobody named it, and what it is by a pin or by the flow still judges.
            (
                c("24V", Some(LPlus), dc(24)),
                false,
                c("Feed", Some(LPlus), dc(24)),
                Ok(New),
            ),
            (c("", Some(L1), None), false, c("L2", Some(L2), None), Err(Type)),
            (
                c("+12V", Some(LPlus), dc(12)),
                false,
                c("24V", Some(LPlus), dc(24)),
                apart("12 V DC"),
            ),
            (
                c("PE", Some(Pe), None),
                true,
                c("24V", Some(LPlus), dc(24)),
                Err(Name),
            ),
            (
                c("L1", Some(L1), ac(230)),
                true,
                c("L1", Some(L2), ac(230)),
                Err(Type),
            ),
            // One system is stated between the phases or to N, and AC is not DC.
            (
                c("L1", Some(L1), ac(400)),
                true,
                c("L1", Some(L1), ac(230)),
                Ok(Again),
            ),
            (c("X", None, ac(24)), true, c("X", None, dc(24)), apart("24 V AC")),
        ] {
            let words = format!("{comes:?} on {there:?}");
            assert_eq!(place(there, given).takes(&comes), want, "{words}");
        }
    }
}
