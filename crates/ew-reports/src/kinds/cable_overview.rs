// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cable_overview_diagrams`: the cable overview and the per-cable core lists (FR-REP-012, FR-REP-013;
//! folio 906 of the standard layout).

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{CpRef, DevicePartLines, Q, WireRecord, short_tag};
use ew_ids::Id;
use ew_mltext::{MlText, NaturalKey, natural_key};
use ew_schema::{
    Channel, Conductor, Connection, ConnectionKind, Csa, Device, Endpoint, Function, LengthSource,
    ReportBlock, ReportKind,
};

use super::conn::{Wires, around, colour_cell, csa_cell, end_mltext, joined, tag_key, words_cell};
use super::parts::{part_number_cell, part_number_words};
use crate::kind::ReportKindDef;
use crate::names::Names;
use crate::rowset::{Cell, CellType, ColumnDef, MissingReason, Row, RowId, RowKey, RowKind, RowSet};

/// The cable overview and the core lists.
///
/// A heading "Cable overview", one row per cable in natural order of its tag (type, a lead without a part the device it
/// comes with, the count of its cores without the shield ("4 ×") and the cross-section they all have, ends A and B,
/// length), one row per plugged sensor in natural order of its tag (doc 11 §8.4 rule 17: no cable tag, the connecting
/// cable its part names, from the sensor to its socket; it has no core rows), then for each cable a heading with its
/// tag and part and one row per core.
///
/// The ends of a cable are the devices at the From and To ends of its cores (doc 08 §7.7, a terminal
/// standing for its strip) and the external points there by where they come from ("+Supply / -X0"), and of a bus
/// cable the devices of its bus line's ports ([`CableEnds`]); the wires of its cores all run one way
/// (`ew_derive::WireRecordSet`), whichever way their signals run; a core row
/// prints the end of its physical wire (`-X1031:12/b`, `-201U1:1`); a core of a bus cable, over which no wire runs,
/// the pins the signal maps of its bus line's ports give it (`ew_derive::bus_core_pins`, FR-BUS-023), else the port
/// itself (`-101A1:DP`): the line uses every core of its cable; a core of no wire and no line prints nothing.
/// The length is the manual length in metres, `from part` for a length taken from the part
/// (the part carries no value yet), and "length missing" for a cable without one (EW-CORE-033). Cores come
/// by their pairs in the order of the terminals they land on, then the cores on no terminal in natural order of their
/// names, the shield last. A core's
/// colour and cross-section are the wire's effective values, else the conductor's.
#[derive(Clone, Copy, Debug)]
pub struct CableOverview;

impl ReportKindDef for CableOverview {
    fn kind(&self) -> ReportKind {
        ReportKind::CableOverviewDiagrams
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Connections
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("cable", CellType::Tag, text!("column-cable")).weighted(10),
            ColumnDef::new("part", CellType::Ident, text!("column-cable-type")).weighted(16),
            ColumnDef::new("core", CellType::Ident, text!("column-core")).weighted(7),
            ColumnDef::new("colour", CellType::Colour, text!("column-colour")).weighted(7),
            ColumnDef::new("cross_section", CellType::Qty, text!("column-mm2")).weighted(7),
            ColumnDef::new("from", CellType::Text, text!("column-from")).weighted(18),
            ColumnDef::new("to", CellType::Text, text!("column-to")).weighted(18),
            ColumnDef::new("length", CellType::Qty, text!("column-length-m")).weighted(12),
        ]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let columns = self.columns();
        let wires = Wires::of(q);
        let by_core = wires_by_core(&wires.wires);
        let drawn = drawn_cores(q);

        let mut cables: Vec<(NaturalKey, Id<Device>)> = q
            .devices()
            .iter()
            .filter(|(_, d)| d.aspects.cable.is_some())
            .map(|(id, _)| (natural_key(&short_tag(q, id)), id))
            .collect();
        cables.sort();

        let plugged = plugged_rows(q);
        let mut set = RowSet::new(columns);
        if cables.is_empty() && plugged.is_empty() {
            return set;
        }
        set.rows.push(heading(
            set.columns.len(),
            "overview",
            words_cell(&text!("cell-cable-overview")),
        ));
        let ends: Vec<CableEnds> = (cables.iter())
            .map(|(_, cable)| CableEnds::of(q, *cable, &by_core))
            .collect();
        for ((_, cable), ends) in cables.iter().zip(&ends) {
            set.rows.push(cable_row(q, *cable, ends, &by_core));
        }
        set.rows.extend(plugged);
        for ((_, cable), ends) in cables.iter().zip(&ends) {
            let names = Names::new(q);
            let tag = names.device(*cable);
            let part = part_number(q, *cable);
            let words = part_words(q, *cable, &|d, level| names.name(d, level))
                .or_else(|| (!part.is_empty()).then(|| part_number_words(&part)));
            let title = match words {
                Some(words) => around(&words, |w| format!("{tag} {w}")),
                None => MlText::neutral(&tag),
            };
            set.rows.push(heading(
                set.columns.len(),
                &format!("cable/{}", cable.as_uuid()),
                names.cell(title),
            ));
            type Order = (bool, Option<u8>, bool, Option<(NaturalKey, u32)>, NaturalKey);
            let mut cores: Vec<(Order, Id<Conductor>)> = q
                .idx()
                .conductors_of_cable(*cable)
                .filter_map(|id| {
                    let c = q.conductors().get(id)?;
                    let lands = (by_core.get(&id).into_iter().flatten()).find_map(|w| lands_on(q, w));
                    let name = natural_key(c.core.as_str());
                    Some(((c.shield, c.pair, lands.is_none(), lands, name), id))
                })
                .collect();
            cores.sort();
            for (_, id) in cores {
                set.rows.extend(core_rows(
                    q,
                    *cable,
                    id,
                    &by_core,
                    drawn.get(&id).map(|c| ends.drawn(q, c)),
                ));
            }
        }
        set
    }
}

/// The wires over each cable's core.
fn wires_by_core(wires: &[WireRecord]) -> BTreeMap<Id<Conductor>, Vec<&WireRecord>> {
    let mut by_core: BTreeMap<Id<Conductor>, Vec<&WireRecord>> = BTreeMap::new();
    for w in wires {
        if let Some(c) = w.wire.core {
            by_core.entry(c).or_default().push(w);
        }
    }
    by_core
}

/// The connection drawn on each core, the first by ID. A core that forms no wire, because it closes a ring
/// (EW-POT-012), still has the two ends it is drawn between.
fn drawn_cores(q: &Q) -> BTreeMap<Id<Conductor>, &Connection> {
    let mut drawn: BTreeMap<Id<Conductor>, &Connection> = BTreeMap::new();
    for (_, c) in q.connections().iter() {
        if let ConnectionKind::Core(core) = c.kind {
            drawn.entry(core).or_insert(c);
        }
    }
    drawn
}

/// The device a cable's end at the function `f` is on: a terminal end is its strip.
fn end_device(q: &Q, f: Id<Function>) -> Option<Id<Device>> {
    super::conn::device_of(q, f).map(|d| {
        (q.devices().get(d))
            .and_then(|x| x.aspects.terminal.as_ref().map(|t| t.strip))
            .unwrap_or(d)
    })
}

/// The From and To cells of every cable, as its overview row prints them, for a list that names a cable.
pub(super) fn cable_end_cells(q: &Q, wires: &[WireRecord]) -> Vec<(Id<Device>, [Cell; 2])> {
    let by_core = wires_by_core(wires);
    (q.devices().iter())
        .filter(|(_, d)| d.aspects.cable.is_some())
        .map(|(id, _)| (id, CableEnds::of(q, id, &by_core).cells(q)))
        .collect()
}

/// The rows of the sensors plugged into an input, in natural order of their tags: each stands for the cable it is plugged
/// in with, which has no device of its own.
fn plugged_rows(q: &Q) -> Vec<Row> {
    let mut sensors: Vec<(NaturalKey, Id<Device>, Id<Channel>)> = (q.devices().ids())
        .filter(|d| ew_derive::mark_function(q, *d).is_some())
        .filter_map(|d| {
            let input = ew_derive::sensor_input(q, d)?;
            (input.way == ew_derive::SensorWay::Plugged)
                .then(|| (natural_key(&short_tag(q, d)), d, input.channel))
        })
        .collect();
    sensors.sort();
    sensors
        .into_iter()
        .map(|(_, sensor, channel)| {
            let names = Names::new(q);
            let tag = names.device(sensor);
            let from = names.neutral(&tag);
            let names = Names::new(q);
            let socket = ew_derive::socket_text(q, channel, &|d, level| names.name(d, level));
            let cables = ew_derive::connecting_cables(q, sensor);
            let mut r = Row::data(
                RowId::entity(sensor),
                vec![
                    Cell::Empty,
                    if !ew_derive::is_fitted(q, sensor) {
                        words_cell(&text!("cell-not-fitted"))
                    } else if cables.is_empty() {
                        words_cell(&text!("cell-plugged-no-cable"))
                    } else {
                        Cell::ident(&cables.join(", "))
                    },
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                    from,
                    names.neutral(&socket),
                    Cell::Empty,
                ],
            );
            r.sources = vec![sensor.cast()];
            r
        })
        .collect()
}

/// A heading row of `width` cells, `text` in the first.
fn heading(width: usize, key: &str, text: Cell) -> Row {
    let mut cells = vec![Cell::Empty; width];
    cells[0] = text;
    Row {
        id: RowId(vec![
            RowKey::Name("heading".to_owned()),
            RowKey::Name(key.to_owned()),
        ]),
        kind: RowKind::Heading,
        cells,
        links: Vec::new(),
        sources: Vec::new(),
    }
}

/// The part number of a device where a list prints it; "not fitted" for one that is not ([`ew_derive::is_fitted`]).
pub(super) fn part_cell(q: &Q, device: Id<Device>) -> Cell {
    if !ew_derive::is_fitted(q, device) {
        return words_cell(&text!("cell-not-fitted"));
    }
    let number = ew_derive::part_number(q, device);
    if number.is_empty() {
        Cell::Empty
    } else {
        super::parts::part_number_cell(&number)
    }
}

/// What a list prints in words where the part number of a device goes: that it is not fitted ([`ew_derive::is_fitted`]),
/// or the device a cable comes with ([`ew_derive::comes_with`]: "comes with -201B1"), written by `name`; `None` for every
/// other device.
pub(super) fn part_words(q: &Q, device: Id<Device>, name: &ew_derive::Naming) -> Option<MlText> {
    if !ew_derive::is_fitted(q, device) {
        return Some(crate::words::in_languages(&text!("cell-not-fitted")));
    }
    ew_derive::comes_with(q, device).map(|d| ew_derive::text::comes_with(&name(d, None)))
}

fn part_number(q: &Q, cable: Id<Device>) -> String {
    q.get::<DevicePartLines>(cable)
        .iter()
        .find(|l| l.is_own())
        .and_then(|l| l.part_number(q))
        .unwrap_or_default()
}

/// A cable's length as every list prints it: metres to the millimetre, "from part" for a length the part gives, "length
/// missing" for a cable without one (EW-CORE-033), else empty. A cable set Not fitted has no length.
pub(super) fn length_cell(q: &Q, cable: Id<Device>) -> Cell {
    if !ew_derive::is_fitted(q, cable) {
        return Cell::Empty;
    }
    q.devices()
        .get(cable)
        .and_then(|d| d.aspects.cable.as_ref())
        .map_or(Cell::Empty, |c| length_source_cell(&c.length))
}

/// A cable's length source as every list prints it ([`length_cell`]), and Properties with it: metres to the
/// millimetre, "from part", "length missing"; empty for a source of a newer format.
pub fn length_source_cell(source: &LengthSource) -> Cell {
    match source {
        LengthSource::Manual(nm) => Cell::metres(*nm),
        LengthSource::FromPart => Cell::Text(ew_derive::text::in_languages(&ew_derive::text::length_source(
            &LengthSource::FromPart,
        ))),
        LengthSource::Missing => Cell::Missing(MissingReason::Length),
        LengthSource::Unknown(_) => Cell::Empty,
    }
}

/// The length source whose words in a shipped language `text` is (any case, the spaces at its ends aside): a length
/// taken from the part, or none ([`length_cell`]'s words); `None` for any other text.
pub fn cable_length_words(text: &str) -> Option<LengthSource> {
    let typed = text.trim().to_lowercase();
    let said = |words: MlText| {
        words
            .languages()
            .filter_map(|l| words.get(l))
            .any(|w| w.to_lowercase() == typed)
    };
    if said(ew_derive::text::in_languages(&ew_derive::text::length_source(
        &LengthSource::FromPart,
    ))) {
        Some(LengthSource::FromPart)
    } else if said(crate::words::in_languages(&text!("cell-length-missing"))) {
        Some(LengthSource::Missing)
    } else {
        None
    }
}

/// The functions at the two ends of the bus line a cable carries (`ew_derive::cable_bus_line`), end a first.
fn bus_line_ports(q: &Q, cable: Id<Device>) -> [Option<Id<Function>>; 2] {
    ew_derive::cable_bus_line(q, cable).map_or([None, None], |l| [l.a.function(), l.b.function()])
}

/// The two ends of a cable, From (`a`) and To (`b`), as its cores' wires run (all one way, `ew_derive::WireRecordSet`):
/// what its overview row prints.
struct CableEnds {
    /// The devices at each end, a terminal standing for its strip.
    devices: [BTreeSet<Id<Device>>; 2],
    /// What lies at each end that is no device, each once: where an external point comes from, else the end as its core
    /// row names it.
    points: [Vec<MlText>; 2],
}

impl CableEnds {
    fn of(q: &Q, cable: Id<Device>, by_core: &BTreeMap<Id<Conductor>, Vec<&WireRecord>>) -> CableEnds {
        // A bus cable's ends are the devices of its line's ports.
        let ports = bus_line_ports(q, cable);
        let [pa, pb] = ports.map(|f| f.and_then(|f| super::conn::device_of(q, f)));
        let mut out = CableEnds {
            devices: [pa, pb].map(|d| d.into_iter().collect()),
            // An end of no device (an external point) is named as the core rows name it.
            points: ports.map(|f| {
                f.filter(|f| super::conn::device_of(q, *f).is_none())
                    .map(|f| ew_derive::bus_end_label(q, f, &ew_derive::short_names(q)))
                    .filter(|t| !t.is_empty())
                    .map(|t| MlText::neutral(&t))
                    .into_iter()
                    .collect()
            }),
        };
        for w in (q.idx().conductors_of_cable(cable)).flat_map(|c| by_core.get(&c).into_iter().flatten()) {
            for (i, end) in w.wire.ends.iter().enumerate() {
                // A terminal end is its strip: end A of -106W1 is `-X1031, -X1032`, not the single terminals.
                out.devices[i].extend(end_device(q, end.cp.function));
                if super::conn::device_of(q, end.cp.function).is_none() {
                    let point = super::conn::external_of(q, end.cp.function).map_or_else(
                        || end_mltext(q, end, &Names::new(q)),
                        |from| MlText::neutral(&from),
                    );
                    if !out.points[i].contains(&point) {
                        out.points[i].push(point);
                    }
                }
            }
        }
        out
    }

    /// The two ends of the connection `c` drawn on a core of the cable, the end on a device of the cable's From first.
    fn drawn<'c>(&self, q: &Q, c: &'c Connection) -> [&'c Endpoint; 2] {
        let from = |e: &Endpoint| match e {
            Endpoint::Cp(f, _) => end_device(q, *f).is_some_and(|d| self.devices[0].contains(&d)),
            _ => false,
        };
        if from(&c.b) && !from(&c.a) {
            [&c.b, &c.a]
        } else {
            [&c.a, &c.b]
        }
    }

    /// The From and To cells: the devices of an end, then what is no device.
    fn cells(&self, q: &Q) -> [Cell; 2] {
        [0, 1].map(|i| {
            let names = Names::new(q);
            let mut devices: Vec<Id<Device>> = self.devices[i].iter().copied().collect();
            devices.sort_by_cached_key(|d| tag_key(q, *d));
            let texts: Vec<MlText> = (devices.into_iter().map(|d| names.device(d)))
                .filter(|t| !t.is_empty())
                .map(|t| MlText::neutral(&t))
                .chain(self.points[i].iter().cloned())
                .collect();
            names.cell(joined(&texts))
        })
    }
}

/// The terminal the wire `w` of a core lands on, for the order of the cores: at the cable's From end, else at its To
/// end; the strip in natural order of its tag, then the terminal's place in it.
fn lands_on(q: &Q, w: &WireRecord) -> Option<(NaturalKey, u32)> {
    w.wire.ends.iter().find_map(|end| {
        let device = super::conn::device_of(q, end.cp.function)?;
        let terminal = q.devices().get(device)?.aspects.terminal.clone()?;
        Some((natural_key(&short_tag(q, terminal.strip)), terminal.seq))
    })
}

/// The cores of a cable as its overview row counts them, without the shield, the cross-section they all have, and
/// whether any non-shield core lacks a cross-section.
fn cores_of(
    q: &Q,
    cable: Id<Device>,
    by_core: &BTreeMap<Id<Conductor>, Vec<&WireRecord>>,
) -> (Cell, Cell, bool) {
    let sizes: Vec<Cell> = (q.idx().conductors_of_cable(cable))
        .filter_map(|id| q.conductors().get(id).filter(|c| !c.shield))
        .map(|c| csa_cell(core_csa(c, by_core.get(&c.id).and_then(|w| w.first().copied())).as_ref()))
        .collect();
    let missing_csa = sizes.contains(&Cell::Empty);
    match sizes.first() {
        None => (Cell::Empty, Cell::Empty, false),
        Some(size) => (
            Cell::Ident(format!("{} ×", sizes.len())),
            if sizes.iter().all(|s| s == size) {
                size.clone()
            } else {
                Cell::Empty
            },
            missing_csa,
        ),
    }
}

/// A core's cross-section: its wire's effective value, else the conductor's.
fn core_csa(c: &Conductor, wire: Option<&WireRecord>) -> Option<Csa> {
    wire.and_then(|w| w.csa.as_ref().map(|p| p.value.clone()))
        .or_else(|| c.csa.clone())
}

fn cable_row(
    q: &Q,
    cable: Id<Device>,
    ends: &CableEnds,
    by_core: &BTreeMap<Id<Conductor>, Vec<&WireRecord>>,
) -> Row {
    let [from, to] = ends.cells(q);
    let (cores, csa, missing_csa) = cores_of(q, cable, by_core);
    let missing_csa = ew_derive::is_fitted(q, cable) && missing_csa;
    let part = part_number(q, cable);
    let names = Names::new(q);
    let words = part_words(q, cable, &|d, level| names.name(d, level));
    let cable_type = match (words, missing_csa) {
        (Some(words), false) => names.cell(words),
        (Some(words), true) => {
            let no_csa = crate::words::in_languages(&text!("cell-cable-no-csa"));
            names.cell(MlText::from_langs(words.languages().map(|l| {
                (
                    l.clone(),
                    format!("{} \u{b7} {}", words.text_in(Some(l)), no_csa.text_in(Some(l))),
                )
            })))
        }
        (None, false) if part.is_empty() => Cell::Empty,
        (None, false) => part_number_cell(&part),
        (None, true) if part.is_empty() => words_cell(&text!("cell-cable-no-csa")),
        (None, true) => words_cell(&text!(
            "cell-cable-type-no-csa",
            ew_l10n::TextArg::Ml(part_number_words(&part))
        )),
    };
    let mut r = Row::data(
        RowId::entity(cable),
        vec![
            Cell::Tag(cable),
            cable_type,
            cores,
            Cell::Empty,
            csa,
            from,
            to,
            // Under the heading Length m: the metres as a number.
            match length_cell(q, cable) {
                Cell::Qty(m, _) => Cell::Qty(m, crate::rowset::QtyUnit::None),
                other => other,
            },
        ],
    );
    r.sources = vec![cable.cast()];
    r
}

fn core_rows(
    q: &Q,
    cable: Id<Device>,
    core: Id<Conductor>,
    by_core: &BTreeMap<Id<Conductor>, Vec<&WireRecord>>,
    drawn: Option<[&Endpoint; 2]>,
) -> Vec<Row> {
    let Some(c) = q.conductors().get(core) else {
        return Vec::new();
    };
    let wires = by_core.get(&core).map(Vec::as_slice).unwrap_or(&[]);
    if wires.is_empty() {
        return vec![one_core_row(q, cable, c, None, drawn, 0)];
    }
    wires
        .iter()
        .enumerate()
        .map(|(idx, wire)| one_core_row(q, cable, c, Some(*wire), None, idx))
        .collect()
}

fn one_core_row(
    q: &Q,
    cable: Id<Device>,
    c: &Conductor,
    wire: Option<&WireRecord>,
    drawn: Option<[&Endpoint; 2]>,
    branch_index: usize,
) -> Row {
    let colour = wire
        .and_then(|w| w.colour.as_ref().map(|p| p.value.clone()))
        .or_else(|| c.colour.clone());
    let csa = core_csa(c, wire);
    // a core no wire runs over and nothing is drawn on: the pins a bus line's signal maps give it (FR-BUS-023), else
    // the line's port: the bus line uses every core of its cable
    let names = [Names::new(q), Names::new(q)];
    let bus = if wire.is_none() && drawn.is_none() {
        ew_derive::bus_core_ends(q, cable, c.core.as_str(), c.shield, &|d, level| {
            // Both ends' cells know both ends' devices.
            names[1].name(d, level);
            names[0].name(d, level)
        })
    } else {
        [None, None]
    };
    // A core that no wire and no bus line uses and nothing is drawn on is a spare core of the cable: its From cell
    // says so.
    let spare = wire.is_none() && drawn.is_none() && bus.iter().all(Option::is_none);
    let [from, to] = names;
    let end = |i: usize, names: Names| {
        let text = match (wire, drawn) {
            (Some(w), _) => end_mltext(q, &w.wire.ends[i], &names),
            (None, Some(ends)) => match ends[i] {
                Endpoint::Cp(f, idx) => MlText::neutral(&names.cp(CpRef::new(*f, *idx))),
                _ => crate::words::in_languages(&ew_derive::text::record_name(ew_schema::Kind::Junction)),
            },
            (None, None) => MlText::neutral(bus[i].as_deref().unwrap_or_default()),
        };
        names.cell(text)
    };
    let mut row_id = RowId::entity(cable).with(RowKey::Entity(c.id.as_uuid()));
    if branch_index > 0
        && let Some(w) = wire
    {
        row_id = row_id.with(RowKey::Entity(w.wire.id.as_uuid()));
    }
    // Under the cable's length: that the core is not laid, as the wire list says it.
    let not_laid = wire
        .and_then(|w| ew_derive::text::not_laid_word(q, w))
        .map_or(Cell::Empty, |t| Cell::Text(ew_derive::text::in_languages(&t)));
    let mut r = Row::data(
        row_id,
        vec![
            Cell::Tag(cable),
            Cell::Empty,
            Cell::Ident(c.core.as_str().to_owned()),
            if c.shield {
                Cell::Empty
            } else {
                colour_cell(colour.as_ref())
            },
            if c.shield {
                Cell::Empty
            } else {
                csa_cell(csa.as_ref())
            },
            if spare {
                words_cell(&text!("cell-spare"))
            } else {
                end(0, from)
            },
            end(1, to),
            not_laid,
        ],
    );
    r.sources = vec![cable.cast()];
    r
}
