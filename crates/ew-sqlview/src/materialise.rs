// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rows of every internal table, read from the model through tracked queries (`Q`) and from the check
//! report the caller ran.
//!
//! Row order is deterministic (NFR-REL-07): every table is filled in a total order (page order, reading
//! order, natural tag order, ID), so two builds over equal models write equal databases. SQL must still say
//! `ORDER BY`: a view has no order of its own.

use std::collections::{BTreeMap, BTreeSet};

use ew_checks::{CheckReport, FindingState};
use ew_derive::{
    BomMode, BomRows, BridgeGroup, CpRef, DevicePartLines, DeviceTag, EndKind, MainRep, PageOrder, PageRef,
    PageRefStructure, PageTitle, Potential, PotentialAttrsOf, PotentialFlow, PotentialId, PropSource, Q,
    RepAnchorCell, ResolvedStructure, SizeRule, WireRecord, XrefTextOf, main_part, manufacturer_name,
    tech_data_text,
};
use ew_ids::Id;
use ew_mltext::{NaturalKey, natural_key};
use ew_rds::{Aspect, RdsSyntax};
use ew_schema::{AcDc, BridgeKind, Device, DeviceState, FnRole, FunctionKind, LengthSource};
use rusqlite::types::Value as SqlValue;

use crate::conn::{self, Wires, cp_of, device_of, ip_name, tag_short};
use crate::rows::{Row, colour_iec, csa_parts, enum_text, json_array, ml_json, non_empty};
use crate::schema::{
    self, BOM_ASSEMBLY, BOM_COMPONENT, BOND, CABLE, CONDUCTOR, DEVICE, FLUID_LINE, FUNCTION, MEDIUM, MESSAGE,
    META, PAGE, PLC_CHANNEL, POTENTIAL, TERMINAL, VALVE_POSITION, View, WIRE,
};

/// What the caller adds to the model: the facts the model does not hold.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuildInput<'a> {
    /// The model revision (`api_v1_meta.rev`).
    pub rev: Option<i64>,
    /// The store generation the project was opened at (`api_v1_meta.generation`).
    pub generation: Option<i64>,
    /// The version of the program (`api_v1_meta.ew_version`).
    pub ew_version: &'a str,
    /// The date of the release context (`api_v1_meta.as_of`); never the wall clock.
    pub as_of: Option<&'a str>,
    /// The check run whose findings fill `api_v1_message`; `None` leaves it empty.
    pub checks: Option<&'a CheckReport>,
}

/// One terminal bridge: its label `BR<n>`, its strip and its group.
type Bridge = (String, Id<Device>, BridgeGroup);

/// What a view's rows are read from: the model, the caller's facts and the wires and bridges every wire view shares.
pub(crate) struct Source<'a> {
    q: &'a Q,
    input: &'a BuildInput<'a>,
    wires: &'a Wires,
    bridges: &'a [Bridge],
}

/// How a view's table is filled: its rows from the [`Source`], in their order.
pub(crate) type Fill = fn(&Source<'_>) -> Vec<Row>;

/// The rows of every table, by view.
pub(crate) type Tables = Vec<(&'static View, Vec<Vec<SqlValue>>)>;

/// Reads every table.
pub(crate) fn tables(q: &Q, input: &BuildInput<'_>) -> Tables {
    let wires = Wires::of(q);
    let bridges = ew_derive::bridge_groups(q);
    let source = Source {
        q,
        input,
        wires: &wires,
        bridges: &bridges,
    };
    schema::VIEWS
        .iter()
        .map(|view| (view, (view.fill)(&source).into_iter().map(Row::finish).collect()))
        .collect()
}

/// `api_v1_plc_channel`: the channels of every station (`ew_derive::stations` order), each module's in slot and
/// channel order, from `plc_rows(station)`.
pub(crate) fn plc_channels(s: &Source<'_>) -> Vec<Row> {
    let q = s.q;
    use ew_derive::PlcRows;
    use ew_schema::{AddrSpec, Channel, PlcConfigProject};
    let channels = q.table::<Channel>();
    let mut rows = Vec::new();
    for station in ew_derive::stations(q) {
        let cfg_row = q
            .devices()
            .get(station)
            .and_then(|d| d.aspects.plc_station.as_ref().map(|s| s.config_project))
            .and_then(|c| q.table::<PlcConfigProject>().get(c).cloned());
        let cfg = cfg_row.as_ref().map(|c| c.name.to_string());
        let cpu = cfg_row.as_ref().and_then(|c| c.cpu).and_then(|d| tag_short(q, d));
        let bus_address = ew_derive::station_bus_address(q, station).and_then(|a| ew_derive::bus_address(&a));
        for r in q.get::<PlcRows>(station).iter() {
            let ch = channels.get(r.channel);
            let source = ch.map(|c| match &c.address {
                AddrSpec::Auto => "auto",
                AddrSpec::Manual(_) => "manual",
                AddrSpec::Excluded => "excluded",
                AddrSpec::Tbd => "tbd",
                AddrSpec::Unknown(_) => "other",
            });
            let slot = ew_derive::slot_text(r.slot);
            let address = ew_derive::channel_address(&r.address).map(str::to_owned);
            let pin = r.target_pin.and_then(|cp| {
                q.get::<ew_derive::FunctionCps>(cp.function)
                    .iter()
                    .find(|c| c.idx == cp.idx)
                    .map(|c| c.designation.clone())
            });
            let passed: Vec<String> = r
                .passed
                .iter()
                .filter_map(|cp| q.functions().get(cp.function).and_then(|f| f.device))
                .filter_map(|d| tag_short(q, d))
                .collect();
            let f_address = q
                .devices()
                .get(r.module)
                .and_then(|d| d.aspects.plc_module.as_ref()?.safety.as_ref()?.f_dest);
            let mut row = Row::new(&PLC_CHANNEL);
            row.set("id", uuid(r.channel))
                .set("station_id", uuid(station))
                .set("module_id", uuid(r.module))
                .set("target_id", r.target.map(uuid))
                .set("address_source", source)
                .set("config_project", cfg.clone())
                .set("station", tag_short(q, station))
                .set("slot", slot)
                .set("module", tag_short(q, r.module))
                .set(
                    "part_number",
                    ew_derive::module_part(q, r.module).map(|(c, _)| c.item.part_number.to_string()),
                )
                .set("channel", i64::from(r.number))
                .set("designation", r.text.designation.clone())
                .set("kind", ew_derive::channel_kind_word(&r.kind))
                .set("address", address)
                .set("symbol", r.text.symbol.clone())
                .set("data_type", r.data_type.clone())
                .set(
                    "comment",
                    ch.and_then(|c| non_empty(c.comment.neutral_or_first().unwrap_or_default().to_owned())),
                )
                .set(
                    "function_text",
                    r.text
                        .function_text
                        .as_ref()
                        .and_then(|t| non_empty(t.neutral_or_first().unwrap_or_default().to_owned())),
                )
                .set("process_tag", r.text.process_tag.clone())
                .set("target", r.target_device.map(|d| tag_short(q, d)))
                .set("target_pin", pin)
                .set("signal_range", r.signal_range.clone())
                .set("state", r.state.name())
                .set("cpu", cpu.clone())
                .set("bus_address", bus_address.clone())
                .set("passed_terminals", json_array(&passed))
                .set("f_address", f_address.map(i64::from));
            rows.push(row);
        }
    }
    rows
}

fn uuid<T>(id: Id<T>) -> String {
    id.as_uuid().to_string()
}

fn render_aspect(s: &ResolvedStructure, aspect: Aspect) -> Option<String> {
    non_empty(s.render_aspect(aspect, &RdsSyntax::default()))
}

fn page_folio(q: &Q, page: PageRef) -> Option<String> {
    q.get::<PageOrder>(()).entry(page).map(|e| e.folio.clone())
}

fn folios_json(q: &Q, pages: impl IntoIterator<Item = PageRef>) -> String {
    let order = q.get::<PageOrder>(());
    let folios: Vec<String> = pages
        .into_iter()
        .filter_map(|p| order.entry(p).map(|e| e.folio.clone()))
        .collect();
    json_array(&folios)
}

// ---------------------------------------------------------------------------------------------------------
// meta, page

pub(crate) fn meta(s: &Source<'_>) -> Vec<Row> {
    let (q, input) = (s.q, s.input);
    let mut r = Row::new(&META);
    let project = q.project();
    let languages: Vec<String> = project
        .languages
        .as_ref()
        .map(|l| {
            std::iter::once(l.source.as_str().to_owned())
                .chain(l.translations.iter().map(|t| t.as_str().to_owned()))
                .collect()
        })
        .unwrap_or_default();
    r.set("rev", input.rev)
        .set("generation", input.generation)
        .set("format", "1")
        .set("derivation_profile", q.profile().version.as_str())
        .set("ew_version", input.ew_version)
        .set("languages", json_array(&languages))
        .set("as_of", input.as_of)
        .set("api_status", schema::API_STATUS)
        .set("preview_additions", json_array(&schema::preview_additions()));
    vec![r]
}

pub(crate) fn pages(s: &Source<'_>) -> Vec<Row> {
    let q = s.q;
    let order = q.get::<PageOrder>(());
    order
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let mut r = Row::new(&PAGE);
            let (id, label, description, generated, block) = match e.page {
                PageRef::Drawn(p) => {
                    let page = q.pages().get(p);
                    (
                        uuid(p),
                        page.and_then(|pg| pg.folio.label.as_ref().map(|l| l.as_str().to_owned())),
                        page.and_then(|pg| {
                            pg.description_override
                                .as_ref()
                                .map(|t| t.neutral_or_first().unwrap_or_default().to_owned())
                        }),
                        false,
                        None,
                    )
                }
                PageRef::Divider(s) => (uuid(s), None, None, false, None),
                PageRef::Generated { block, index } => (
                    uuid(ew_ids::v5::report_page_id::<_, ew_derive::GeneratedPage>(
                        block, index,
                    )),
                    None,
                    None,
                    true,
                    Some(uuid(block)),
                ),
            };
            let title = q.get::<PageTitle>(e.page);
            let structure = q.get::<PageRefStructure>(e.page);
            r.set("id", id)
                .set("physical_index", i)
                .set("folio", &e.folio)
                .set("number", e.number)
                .set("label", label)
                .set("section_id", e.section.map(uuid))
                .set("kind", enum_text(&e.kind))
                .set("title", title.neutral_or_first().unwrap_or_default().to_owned())
                .set("title_ml", ml_json(&title))
                .set("description_overridden", description.is_some())
                .set("description", description)
                .set("structure_function", render_aspect(&structure, Aspect::Function))
                .set("structure_location", render_aspect(&structure, Aspect::Location))
                .set("prev_folio", order.prev(e.page).map(|p| p.folio.clone()))
                .set("next_folio", order.next(e.page).map(|p| p.folio.clone()))
                .set("generated", generated)
                .set("report_block_id", block);
            r
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// device, function

/// The page, folio and cell of a representation.
fn rep_place(q: &Q, rep: Id<ew_schema::Representation>) -> (Option<String>, Option<String>, Option<String>) {
    let Some(page) = q.reps().get(rep).map(|r| r.page) else {
        return (None, None, None);
    };
    let cell = q.get::<RepAnchorCell>(rep);
    (
        Some(uuid(page)),
        page_folio(q, PageRef::Drawn(page)),
        cell.as_ref().as_ref().map(ToString::to_string),
    )
}

pub(crate) fn devices(s: &Source<'_>) -> Vec<Row> {
    let q = s.q;
    let mut ids: Vec<(NaturalKey, Id<Device>)> =
        q.devices().ids().map(|d| (conn::tag_key(q, d), d)).collect();
    ids.sort();
    ids.into_iter()
        .filter_map(|(_, id)| {
            let d = q.devices().get(id)?;
            let tag = q.get::<DeviceTag>(id);
            let tag = tag.as_ref().as_ref();
            let (page, folio, cell) = match *q.get::<MainRep>(id) {
                Some(rep) => rep_place(q, rep),
                None => (None, None, None),
            };
            let part = main_part(q, id);
            let mut aspects = Vec::new();
            if d.aspects.strip.is_some() {
                aspects.push("strip");
            }
            if d.aspects.terminal.is_some() {
                aspects.push("terminal");
            }
            if d.aspects.cable.is_some() {
                aspects.push("cable");
            }
            let mut r = Row::new(&DEVICE);
            r.set("id", uuid(id))
                .set("tag", tag.map(|t| t.short()))
                .set("tag_full", tag.map(|t| t.full.clone()))
                .set("letter", d.tag.letter.as_str())
                .set("counter", d.tag.counter)
                .set("frozen", d.frozen_tag().is_some())
                .set("kind", d.kind.as_ref().map(enum_text))
                .set("parent_id", d.parent.map(uuid))
                .set(
                    "structure_function",
                    tag.and_then(|t| render_aspect(&t.structure, Aspect::Function)),
                )
                .set(
                    "structure_location",
                    tag.and_then(|t| render_aspect(&t.structure, Aspect::Location)),
                )
                .set(
                    "function_text",
                    non_empty(d.function_text.neutral_or_first().unwrap_or_default().to_owned()),
                )
                .set(
                    "function_text_ml",
                    (!d.function_text.is_empty()).then(|| ml_json(&d.function_text)),
                )
                .set(
                    "process_tag",
                    d.process_tag.as_ref().map(|p| p.as_str().to_owned()),
                )
                .set("state", enum_text(&d.state))
                .set("main_page_id", page)
                .set("main_folio", folio)
                .set("main_cell", cell)
                .set("has_part", !d.parts.is_empty())
                .set(
                    "manufacturer",
                    part.as_ref().map(|p| manufacturer_name(q, &p.item.manufacturer)),
                )
                .set(
                    "part_number",
                    part.as_ref().map(|p| p.item.part_number.as_str().to_owned()),
                )
                .set("tech_data", non_empty(tech_data_text(q, id)))
                .set("aspects", json_array(&aspects));
            Some(r)
        })
        .collect()
}

pub(crate) fn functions(s: &Source<'_>) -> Vec<Row> {
    let q = s.q;
    let order = q.get::<PageOrder>(());
    q.functions()
        .iter()
        .map(|(id, f)| {
            // The first representation in page order, then by ID.
            let rep = q
                .idx()
                .reps_of_function(id)
                .filter_map(|r| {
                    let page = q.reps().get(r)?.page;
                    Some((order.position(PageRef::Drawn(page)).unwrap_or(usize::MAX), r))
                })
                .min();
            let (page, folio, cell) = rep.map_or((None, None, None), |(_, r)| rep_place(q, r));
            let xref = rep.and_then(|(_, r)| non_empty(q.get::<XrefTextOf>(r).text.clone()));
            let fndef = q.fndefs().get(f.def);
            let (kind, ip) = match &f.kind {
                FunctionKind::Ip(ip) => ("ip".to_owned(), Some(ip.name.as_str().to_owned())),
                other => (enum_text(other), None),
            };
            let mut r = Row::new(&FUNCTION);
            r.set("id", uuid(id))
                .set("device_id", f.device.map(uuid))
                .set("device_tag", f.device.and_then(|d| tag_short(q, d)))
                .set(
                    "role",
                    match &f.role {
                        FnRole::Main => "main".to_owned(),
                        FnRole::Aux => "aux".to_owned(),
                        other => enum_text(other),
                    },
                )
                .set("kind", kind)
                .set("ip_name", ip)
                .set(
                    "fndef",
                    fndef.and_then(|d| d.item.meta.key.as_ref().map(|k| k.as_str().to_owned())),
                )
                .set("category", fndef.map(|d| enum_text(&d.item.category)))
                .set("page_id", page)
                .set("folio", folio)
                .set("cell", cell)
                .set("xref_text", xref);
            r
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// wire

fn source_name(s: &PropSource) -> &'static str {
    match s {
        PropSource::Override(_) => "cdp",
        PropSource::Conductor(_) => "core",
        PropSource::SizeRow {
            rule: SizeRule::Bond, ..
        } => "bond",
        PropSource::ColourRow { .. } | PropSource::SizeRow { .. } => "rule",
        PropSource::PotentialDef(_) => "potential",
        PropSource::BuiltIn { .. } => "built-in",
    }
}

/// Where a wire's property comes from, in the words of the derivation's `prop-source-*` texts (the Properties grid's
/// form of the same fact is `prop-via-*`, beside them), in English.
fn source_words(q: &Q, s: &PropSource) -> String {
    let tag = |d| tag_short(q, d).unwrap_or_default();
    match s {
        PropSource::Override(_) => ew_derive::text!("prop-source-override"),
        PropSource::Conductor(c) => match q.conductors().get(*c) {
            Some(c) => ew_derive::text!("prop-source-core", c.core.as_str(), tag(c.cable)),
            None => ew_derive::text!("prop-source-cable-core"),
        },
        PropSource::PotentialDef(_) => ew_derive::text!("prop-source-potential"),
        PropSource::ColourRow { profile, .. } => {
            ew_derive::text!("prop-source-colour-profile", profile.as_str())
        }
        // A size from the rating of what protects the wire: that and its rating, and the table (as Properties).
        PropSource::SizeRow {
            rule: SizeRule::Rating(rating),
            ..
        } => {
            use ew_derive::Reach;
            let (by, amps) = (rating.by.words(q), rating.current.to_string());
            let basis = ew_derive::current_table_basis();
            match rating.reach {
                Reach::Behind => ew_derive::text!("prop-source-rating", by, amps, basis),
                Reach::Through => ew_derive::text!("prop-source-rating-through", by, amps, basis),
                Reach::Return => ew_derive::text!("prop-source-rating-return", by, amps, basis),
                Reach::Returns => ew_derive::text!("prop-source-rating-returns", by, amps, basis),
            }
        }
        PropSource::SizeRow { profile, .. } => ew_derive::text!("prop-source-size-profile", profile.as_str()),
        PropSource::BuiltIn { profile } => ew_derive::text!("prop-source-built-in", profile.as_str()),
    }
    .english()
}

/// The columns of one wire end.
fn set_end(q: &Q, r: &mut Row, prefix: &str, end: &ew_derive::WireEnd) {
    let col = |name: &str| format!("{prefix}_{name}");
    let kind = match end.kind {
        EndKind::Device => "device",
        EndKind::External => "external",
        EndKind::Open => "open",
    };
    r.set(&col("end"), kind);
    match end.kind {
        EndKind::Device => {
            let cp = cp_of(q, end.cp);
            let device = device_of(q, end.cp.function);
            r.set(&col("device_id"), device.map(uuid))
                .set(&col("tag"), device.and_then(|d| tag_short(q, d)))
                .set(&col("cp"), cp.as_ref().map(|c| c.designation.clone()))
                .set(&col("level"), cp.as_ref().and_then(|c| c.level))
                .set(
                    &col("clamp"),
                    cp.as_ref().and_then(|c| match &c.clamp {
                        Some(ew_schema::ClampKey::Clamp(ch)) => Some(ch.to_string()),
                        _ => None,
                    }),
                )
                .set(
                    &col("side"),
                    cp.as_ref().and_then(|c| match c.side {
                        Some(ew_schema::Side::Side1) => Some(1u8),
                        Some(ew_schema::Side::Side2) => Some(2u8),
                        _ => None,
                    }),
                );
        }
        EndKind::External | EndKind::Open => {
            r.set(&col("ip"), non_empty(ip_name(q, end.cp.function)));
        }
    }
}

pub(crate) fn wire_rows(s: &Source<'_>) -> Vec<Row> {
    let (q, wires, bridges) = (s.q, s.wires, s.bridges);
    let mut rows = Vec::new();
    for (seq, rec) in wires.wires.iter().enumerate() {
        rows.push(wire_row(q, wires, rec, seq));
    }
    for (i, b) in bridges.iter().enumerate() {
        rows.push(bridge_row(q, wires, b, wires.wires.len() + i));
    }
    rows
}

fn wire_row(q: &Q, wires: &Wires, rec: &WireRecord, seq: usize) -> Row {
    let w = &rec.wire;
    let mut r = Row::new(&WIRE);
    r.set("id", uuid(w.id))
        .set("seq", seq)
        .set("number", rec.number.clone())
        .set("kind", "wire");
    set_end(q, &mut r, "from", &w.ends[0]);
    set_end(q, &mut r, "to", &w.ends[1]);
    let potential = if w.bond.is_some() {
        None
    } else {
        w.potentials.first().copied()
    };
    r.set("potential_id", potential.map(potential_uuid))
        .set("potential_name", non_empty(wires.potential_text(w)));
    if let Some((value, unit)) = rec.csa.as_ref().and_then(|c| csa_parts(&c.value)) {
        r.set("csa", value).set("csa_unit", unit);
    }
    if let Some(c) = &rec.colour {
        r.set("colour", ew_derive::colour_text(&c.value))
            .set("colour_iec", colour_iec(&c.value));
    }
    r.set(
        "wire_part",
        rec.wire_part
            .as_ref()
            .and_then(|wp| ew_derive::printed_part(q, wp))
            .map(|c| c.item.part_number.as_str().to_owned()),
    );
    if let Some(core) = w.core.and_then(|c| q.conductors().get(c)) {
        r.set("cable_id", uuid(core.cable))
            .set("cable_tag", tag_short(q, core.cable))
            .set("core", core.core.as_str())
            .set("conductor_id", uuid(core.id));
    }
    r.set("bond_id", w.bond.map(uuid));
    // The length and where it comes from, as the wire list prints them (doc 13 §3.1), from the wire record.
    r.set("length_nm", rec.length.value().map(|n| n.0))
        .set("length_source", ew_derive::text::LengthFrom::of(q, rec).word());
    // The interruption points the wire passes, by name (the two points of a pair share one), not the
    // external point it ends at.
    let mut ips: Vec<String> = Vec::new();
    for f in w
        .ips
        .iter()
        .filter(|f| w.ends.iter().all(|e| e.cp.function != **f))
    {
        let name = ip_name(q, *f);
        if !name.is_empty() && !ips.contains(&name) {
            ips.push(name);
        }
    }
    r.set("ips", json_array(&ips));
    // How the wire is joined (doc 08 §3.2, D-20): the junction it passes and its daisy chains.
    let join = ew_derive::wire_join(q, w);
    if let Some(j) = &join.junction {
        let folio = q
            .get::<PageOrder>(())
            .entry(PageRef::Drawn(j.page))
            .map(|e| e.folio.clone())
            .unwrap_or_default();
        let place = match &j.cell {
            Some(c) => format!("{folio}-{c}"),
            None => folio,
        };
        let cps: Vec<String> = j.cps.iter().map(|cp| ew_derive::cp_label(q, *cp)).collect();
        r.set("junction_id", uuid(j.junction))
            .set("junction_style", j.style.name())
            .set("junction_wiring", j.wiring.name())
            .set("junction_cell", place)
            .set("junction_cps", json_array(&cps));
    }
    let chain: Vec<String> = join.daisy.iter().map(|cp| ew_derive::cp_label(q, *cp)).collect();
    r.set("chain_cps", json_array(&chain))
        .set(
            "pages",
            folios_json(q, w.pages.iter().map(|pg| PageRef::Drawn(*pg))),
        )
        .set("csa_source", rec.csa.as_ref().map(|c| source_name(&c.source)))
        .set(
            "colour_source",
            rec.colour.as_ref().map(|c| source_name(&c.source)),
        )
        .set("prov_csa", rec.csa.as_ref().map(|c| source_words(q, &c.source)))
        .set(
            "prov_colour",
            rec.colour.as_ref().map(|c| source_words(q, &c.source)),
        );
    r
}

fn potential_uuid(p: PotentialId) -> String {
    match p {
        PotentialId::Def(d) => uuid(d),
        PotentialId::Cp(c) => uuid(c),
    }
}

/// The potential of a terminal, by its first connected CP.
fn terminal_potential(q: &Q, wires: &Wires, t: Id<Device>) -> Option<PotentialId> {
    for f in q.idx().functions_of_device(t) {
        for cp in q.get::<ew_derive::FunctionCps>(f).iter() {
            if let Some(p) = wires.partition.potential_at(CpRef::new(f, cp.idx).key()) {
                return Some(p.id);
            }
        }
    }
    None
}

fn bridge_row(q: &Q, wires: &Wires, (label, strip, b): &Bridge, seq: usize) -> Row {
    let mut r = Row::new(&WIRE);
    let potential = b.potential(q);
    let kind = match &b.kind {
        BridgeKind::PlugIn => "plug-in",
        BridgeKind::Saddle => "saddle",
        BridgeKind::Wire => "wire",
        BridgeKind::InterLevel => "inter-level",
        BridgeKind::Unknown(_) => "bridge",
    };
    // The page of its first drawn connection, in ID order.
    let mut drawn = b.connections.clone();
    drawn.sort_unstable();
    let page = drawn.iter().find_map(|c| q.connections().get(*c)?.page);
    r.set("id", format!("{}/bridge/{}", uuid(*strip), b.group))
        .set("seq", seq)
        .set("number", label.as_str())
        .set("kind", "bridge")
        .set("bridge_kind", kind)
        .set("potential_id", potential.map(potential_uuid))
        .set(
            "potential_name",
            potential.map(|p| wires.potential_name(p).to_owned()),
        )
        .set("ips", "[]")
        .set("pages", folios_json(q, page.map(PageRef::Drawn)));
    for (prefix, t) in [("from", b.terminals.first()), ("to", b.terminals.last())] {
        if let Some(t) = t {
            r.set(&format!("{prefix}_end"), "device")
                .set(&format!("{prefix}_device_id"), uuid(*t))
                .set(
                    &format!("{prefix}_tag"),
                    non_empty(ew_derive::level_short_tag(q, *t, b.levels.get(t).copied())),
                );
        }
    }
    r
}

// ---------------------------------------------------------------------------------------------------------
// terminal

pub(crate) fn terminals(s: &Source<'_>) -> Vec<Row> {
    let (q, wires, bridges) = (s.q, s.wires, s.bridges);
    let mut wired: BTreeSet<Id<Device>> = BTreeSet::new();
    for rec in wires.wires.iter() {
        for e in &rec.wire.ends {
            if let Some(d) = device_of(q, e.cp.function) {
                wired.insert(d);
            }
        }
    }
    let mut strips: Vec<(NaturalKey, Id<Device>)> = q
        .devices()
        .iter()
        .filter(|(_, d)| d.aspects.strip.is_some())
        .map(|(id, _)| (natural_key(&tag_short(q, id).unwrap_or_default()), id))
        .collect();
    strips.sort();
    let mut rows = Vec::new();
    for (_, strip) in strips {
        let Some(strip_dev) = q.devices().get(strip) else {
            continue;
        };
        let aspect = strip_dev.aspects.strip.as_ref();
        let mut terms: Vec<(u32, Id<Device>)> = q
            .idx()
            .terminals_of_strip(strip)
            .filter_map(|t| Some((q.devices().get(t)?.aspects.terminal.as_ref()?.seq, t)))
            .collect();
        terms.sort_unstable();
        for (seq, t) in terms {
            let Some(dev) = q.devices().get(t) else { continue };
            let Some(term) = dev.aspects.terminal.as_ref() else {
                continue;
            };
            let group = aspect
                .and_then(|a| a.groups.iter().find(|g| g.from_seq <= seq && seq <= g.to_seq))
                .map(|g| g.label.neutral_or_first().unwrap_or_default().to_owned());
            let part = q
                .get::<DevicePartLines>(t)
                .iter()
                .find(|l| l.is_own())
                .and_then(|l| l.part_number(q));
            // A block has a bridge on each level it is bridged at.
            let bridged: Vec<&str> = (bridges.iter())
                .filter(|(_, _, b)| b.terminals.contains(&t))
                .map(|(label, _, _)| label.as_str())
                .collect();
            let potential = terminal_potential(q, wires, t);
            let ptype = potential.and_then(|p| {
                q.get::<PotentialAttrsOf>(p)
                    .ptype
                    .as_ref()
                    .map(|a| ew_derive::text::potential_type(&a.value).english())
            });
            let state = match ew_derive::counted_state(q, t) {
                DeviceState::Spare => "spare",
                DeviceState::Reserved => "reserved",
                DeviceState::NotFitted => "not fitted",
                DeviceState::Used | DeviceState::Unknown(_) => {
                    if wired.contains(&t) || !bridged.is_empty() {
                        "used"
                    } else {
                        "unused"
                    }
                }
            };
            let (page, _, cell) = match *q.get::<MainRep>(t) {
                Some(rep) => rep_place(q, rep),
                None => (None, None, None),
            };
            let mut r = Row::new(&TERMINAL);
            r.set("id", uuid(t))
                .set("tag", tag_short(q, t))
                .set("strip_id", uuid(strip))
                .set("strip_tag", tag_short(q, strip))
                .set("designation", term.designation.as_str())
                .set("printed", term.designation.as_str())
                .set("seq", seq)
                .set(
                    "function_text",
                    non_empty(
                        dev.function_text
                            .neutral_or_first()
                            .unwrap_or_default()
                            .to_owned(),
                    ),
                )
                .set("strip_group", group)
                .set("part_number", part)
                .set("levels", term.levels.len().max(1))
                .set("potential_id", potential.map(potential_uuid))
                .set(
                    "potential_name",
                    potential.map(|p| wires.potential_name(p).to_owned()),
                )
                .set("potential_type", ptype)
                .set("state", state)
                .set("bridge", non_empty(bridged.join(", ")))
                .set("rail_bonded", term.rail_bonded)
                .set("page_id", page)
                .set("cell", cell);
            rows.push(r);
        }
    }
    rows
}

// ---------------------------------------------------------------------------------------------------------
// cable, conductor

/// The wire running over each conductor.
fn wires_by_core(wires: &Wires) -> BTreeMap<Id<ew_schema::Conductor>, &WireRecord> {
    wires
        .wires
        .iter()
        .filter_map(|w| Some((w.wire.core?, w)))
        .collect()
}

pub(crate) fn cables(s: &Source<'_>) -> Vec<Row> {
    let (q, wires) = (s.q, s.wires);
    let by_core = wires_by_core(wires);
    let mut cables: Vec<(NaturalKey, Id<Device>)> = q
        .devices()
        .iter()
        .filter(|(_, d)| d.aspects.cable.is_some())
        .map(|(id, _)| (natural_key(&tag_short(q, id).unwrap_or_default()), id))
        .collect();
    cables.sort();
    cables
        .into_iter()
        .filter_map(|(_, id)| {
            let d = q.devices().get(id)?;
            let cable = d.aspects.cable.as_ref()?;
            let cores: Vec<_> = q.idx().conductors_of_cable(id).collect();
            let (mut a, mut b) = (Vec::new(), Vec::new());
            // A bus cable's ends are the devices of its line's ports, as the cable overview has them.
            let (mut point_a, mut point_b) = (None, None);
            if let Some(line) = ew_derive::cable_bus_line(q, id) {
                a.extend(line.a.function().and_then(|f| device_of(q, f)));
                b.extend(line.b.function().and_then(|f| device_of(q, f)));
                // An end of no device (an external point) by its name, after the devices, as the cable overview has it.
                let point = |f: Option<Id<ew_schema::Function>>| {
                    f.filter(|f| device_of(q, *f).is_none())
                        .map(|f| ew_derive::bus_end_label(q, f, &ew_derive::short_names(q)))
                        .filter(|t| !t.is_empty())
                };
                (point_a, point_b) = (point(line.a.function()), point(line.b.function()));
            }
            let mut external = false;
            for c in &cores {
                if let Some(w) = by_core.get(c) {
                    let end = |i: usize| {
                        device_of(q, w.wire.ends[i].cp.function).map(|d| {
                            q.devices()
                                .get(d)
                                .and_then(|x| x.aspects.terminal.as_ref().map(|t| t.strip))
                                .unwrap_or(d)
                        })
                    };
                    a.extend(end(0));
                    b.extend(end(1));
                    external |= w.wire.ends.iter().any(|e| e.kind == EndKind::External);
                }
            }
            let shield = cores
                .iter()
                .any(|c| q.conductors().get(*c).is_some_and(|c| c.shield));
            let order = q.get::<PageOrder>(());
            let mut pages: Vec<(usize, PageRef)> = q
                .idx()
                .functions_of_device(id)
                .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
                .filter_map(|r| q.reps().get(r).map(|r| PageRef::Drawn(r.page)))
                .map(|p| (order.position(p).unwrap_or(usize::MAX), p))
                .collect();
            pages.sort();
            pages.dedup();
            let tag = q.get::<DeviceTag>(id);
            let (length_nm, source) = match &cable.length {
                LengthSource::Manual(nm) => (Some(nm.0), "manual"),
                LengthSource::FromPart => (None, "part"),
                LengthSource::Missing => (None, "missing"),
                LengthSource::Unknown(_) => (None, "unknown"),
            };
            let mut r = Row::new(&CABLE);
            r.set("id", uuid(id))
                .set("tag", tag.as_ref().as_ref().map(|t| t.short()))
                .set("tag_full", tag.as_ref().as_ref().map(|t| t.full.clone()))
                .set(
                    "part_number",
                    q.get::<DevicePartLines>(id)
                        .iter()
                        .find(|l| l.is_own())
                        .and_then(|l| l.part_number(q)),
                )
                .set("cores", cores.len())
                .set("length_nm", length_nm)
                .set("length_source", source)
                .set("end_a", device_set(q, a, point_a))
                .set("end_b", device_set(q, b, point_b))
                .set("external_end", external)
                .set("shield", shield)
                .set("pages", folios_json(q, pages.into_iter().map(|(_, p)| p)));
            Some(r)
        })
        .collect()
}

/// The short tags of a set of devices in natural order without repeats, then `point` (an external end), as a JSON array.
fn device_set(q: &Q, devices: Vec<Id<Device>>, point: Option<String>) -> String {
    let mut tags: Vec<(NaturalKey, String)> = devices
        .into_iter()
        .filter_map(|d| tag_short(q, d))
        .filter(|t| !t.is_empty())
        .map(|t| (natural_key(&t), t))
        .collect();
    tags.sort();
    tags.dedup();
    let mut out: Vec<String> = tags.into_iter().map(|(_, t)| t).collect();
    out.extend(point);
    json_array(&out)
}

/// The order of the conductor rows: cable tag, then the core-list order (shield last, pair,
/// natural core name).
type CoreKey = (NaturalKey, bool, Option<u8>, NaturalKey);

pub(crate) fn conductors(s: &Source<'_>) -> Vec<Row> {
    let (q, wires) = (s.q, s.wires);
    let by_core = wires_by_core(wires);
    let mut keyed: Vec<(CoreKey, Row)> = q
        .conductors()
        .iter()
        .map(|(id, c)| {
            let cable_tag = tag_short(q, c.cable);
            let mut r = Row::new(&CONDUCTOR);
            r.set("id", uuid(id))
                .set("cable_id", uuid(c.cable))
                .set("cable_tag", cable_tag.clone())
                .set("core", c.core.as_str())
                .set("pair", c.pair)
                .set("colour", c.colour.as_ref().map(ew_derive::colour_text))
                .set("colour_iec", c.colour.as_ref().and_then(colour_iec))
                .set("shield", c.shield)
                .set("wire_id", by_core.get(&id).map(|w| uuid(w.wire.id)));
            // A bus cable's core over which no wire runs is used by the cable's bus line.
            if !by_core.contains_key(&id) {
                let [a, b] = ew_derive::bus_core_ends(
                    q,
                    c.cable,
                    c.core.as_str(),
                    c.shield,
                    &ew_derive::short_names(q),
                );
                r.set("bus_end_a", a).set("bus_end_b", b);
            }
            if let Some((value, unit)) = c.csa.as_ref().and_then(csa_parts) {
                r.set("csa", value).set("csa_unit", unit);
            }
            (
                (
                    natural_key(&cable_tag.unwrap_or_default()),
                    c.shield,
                    c.pair,
                    natural_key(c.core.as_str()),
                ),
                r,
            )
        })
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    keyed.into_iter().map(|(_, r)| r).collect()
}

// ---------------------------------------------------------------------------------------------------------
// potential, bond

/// The members of a potential as folio 909 counts them (a potential a bus segment carries counts the
/// segment's members): [`ew_derive::potential_member_count`], one reader for the report and the view.
fn member_count(q: &Q, p: &Potential) -> usize {
    ew_derive::potential_member_count(q, p)
}

pub(crate) fn potentials(s: &Source<'_>) -> Vec<Row> {
    let (q, wires) = (s.q, s.wires);
    let order = q.get::<ew_derive::DrawnPageOrder>(());
    let mut keyed: Vec<((NaturalKey, PotentialId), Row)> = wires
        .partition
        .potentials()
        .map(|p| {
            let names = &wires.names[&p.id];
            let attrs = q.get::<PotentialAttrsOf>(p.id);
            let flow = q.get::<PotentialFlow>(p.id);
            // The profile default: the first wire by ID whose value comes from a profile row or a definition.
            let profile = |s: &PropSource| {
                matches!(
                    s,
                    PropSource::ColourRow { .. } | PropSource::SizeRow { .. } | PropSource::PotentialDef(_)
                )
            };
            let mut by_id: Vec<&WireRecord> = wires
                .wires
                .iter()
                .filter(|w| w.wire.potentials.contains(&p.id) && w.wire.bond.is_none())
                .collect();
            by_id.sort_by_key(|w| w.wire.id);
            let colour = by_id
                .iter()
                .find_map(|w| w.colour.as_ref().filter(|c| profile(&c.source)));
            let csa = by_id
                .iter()
                .find_map(|w| w.csa.as_ref().filter(|c| profile(&c.source)));
            let mut pages: BTreeSet<(usize, Id<ew_schema::Page>)> = BTreeSet::new();
            for w in wires.wires.iter() {
                if w.wire.potentials.contains(&p.id) {
                    for page in &w.wire.pages {
                        pages.insert((order.position(PageRef::Drawn(*page)).unwrap_or(usize::MAX), *page));
                    }
                }
            }
            // The pages of its drawn bus lines too, as the potential overview counts them.
            for page in ew_derive::bus_line_pages(q, &wires.partition, p.id) {
                pages.insert((order.position(PageRef::Drawn(page)).unwrap_or(usize::MAX), page));
            }
            // The protective device, with its pin where it stands directly before the potential; empty for a supply.
            let protected_device = match ew_derive::protected(q, p.id).by {
                Some(ew_derive::Protector::Device(d)) => Some(d),
                _ => None,
            };
            let protected_cp = protected_device.and_then(|d| {
                let up = flow.as_ref().as_ref()?.upstream?;
                let before = q.get::<ew_derive::FunctionLinksOf>(up.function).protection
                    && q.functions().get(up.function)?.device == Some(d);
                before.then(|| conn::cp_designation(q, CpRef::new(up.function, up.to_idx)))
            });
            let bond_ids: Vec<String> = wires
                .partition
                .bonds()
                .iter()
                .filter(|b| b.a == Some(p.id) || b.b == Some(p.id))
                .map(|b| uuid(b.bond))
                .collect();
            let mut r = Row::new(&POTENTIAL);
            r.set("id", potential_uuid(p.id))
                .set("name", names.name.text.as_str())
                .set("aliases", json_array(&names.aliases))
                .set(
                    "ptype",
                    attrs
                        .ptype
                        .as_ref()
                        .map(|t| ew_derive::text::potential_type(&t.value).english()),
                )
                .set("voltage", attrs.voltage.as_ref().map(|v| v.value.to_string()))
                .set(
                    "ac_dc",
                    attrs.env.as_ref().and_then(|e| match e.value.ac_dc.as_ref() {
                        Some(AcDc::Ac) => Some("ac".to_owned()),
                        Some(AcDc::Dc) => Some("dc".to_owned()),
                        Some(other) => Some(enum_text(other)),
                        None => None,
                    }),
                )
                .set(
                    "circuit_class",
                    attrs
                        .circuit_class
                        .as_ref()
                        .map(|c| ew_derive::text::circuit_class(&c.value).english()),
                )
                .set("colour", colour.map(|c| ew_derive::colour_text(&c.value)))
                .set("colour_iec", colour.and_then(|c| colour_iec(&c.value)))
                .set("switched", flow.as_ref().as_ref().is_some_and(|f| f.switched))
                .set("protected_by_device_id", protected_device.map(uuid))
                .set("protected_by_tag", protected_device.and_then(|d| tag_short(q, d)))
                .set("protected_by_cp", protected_cp.and_then(non_empty))
                .set("bond_ids", json_array(&bond_ids))
                .set(
                    "bus_cable_ids",
                    json_array(
                        &ew_derive::bus_line_cables(q, &wires.partition, p.id)
                            .into_iter()
                            .map(uuid)
                            .collect::<Vec<_>>(),
                    ),
                )
                .set("member_count", member_count(q, p))
                .set(
                    "pages",
                    folios_json(q, pages.into_iter().map(|(_, pg)| PageRef::Drawn(pg))),
                );
            if let Some((value, unit)) = csa.and_then(|c| csa_parts(&c.value)) {
                r.set("default_csa", value).set("default_csa_unit", unit);
            }
            ((natural_key(&names.name.text), p.id), r)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    keyed.into_iter().map(|(_, r)| r).collect()
}

pub(crate) fn bonds(s: &Source<'_>) -> Vec<Row> {
    let (q, wires) = (s.q, s.wires);
    wires
        .partition
        .numbered_bonds()
        .into_iter()
        .enumerate()
        .map(|(i, b)| {
            let name = |p: Option<PotentialId>| p.map(|p| wires.potential_name(p).to_owned());
            let wire = wires.wires.iter().find(|w| w.wire.bond == Some(b.bond));
            let mut r = Row::new(&BOND);
            r.set("id", uuid(b.bond))
                .set("label", format!("B{}", i + 1))
                .set("kind", enum_text(&b.kind))
                .set("a_potential_id", b.a.map(potential_uuid))
                .set("a_potential_name", name(b.a))
                .set("b_potential_id", b.b.map(potential_uuid))
                .set("b_potential_name", name(b.b))
                .set("wire_id", wire.map(|w| uuid(w.wire.id)))
                .set("names", json_array(&b.names));
            r.set(
                "pages",
                folios_json(
                    q,
                    wire.into_iter()
                        .flat_map(|w| w.wire.pages.iter().map(|p| PageRef::Drawn(*p))),
                ),
            );
            r
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// bom, message

/// `api_v1_bom_component`.
pub(crate) fn bom_component(s: &Source<'_>) -> Vec<Row> {
    bom(s.q, BomMode::Component, &BOM_COMPONENT)
}

/// `api_v1_bom_assembly`.
pub(crate) fn bom_assembly(s: &Source<'_>) -> Vec<Row> {
    bom(s.q, BomMode::Assembly, &BOM_ASSEMBLY)
}

fn bom(q: &Q, mode: BomMode, view: &'static View) -> Vec<Row> {
    q.get::<BomRows>(mode)
        .iter()
        .map(|b| {
            let mut tags: Vec<String> = b.devices.iter().filter_map(|d| tag_short(q, *d)).collect();
            tags.dedup();
            let mut r = Row::new(view);
            r.set("position", b.pos)
                .set("configured", b.configured)
                .set("part_id", uuid(b.key.part))
                .set("variant", b.key.variant.as_ref().map(|v| v.as_str().to_owned()))
                .set("manufacturer", manufacturer_name(q, &b.manufacturer))
                .set("part_number", b.part_number.as_str())
                .set("type", b.type_designation.clone())
                .set(
                    "description",
                    b.description.neutral_or_first().unwrap_or_default().to_owned(),
                )
                .set("description_ml", ml_json(&b.description))
                .set("quantity", b.qty.to_string())
                .set("unit", enum_text(&b.unit))
                .set("tags", json_array(&tags))
                .set("folios", folios_json(q, b.pages.iter().copied()));
            if mode == BomMode::Assembly {
                // The head of a configured product when the row has exactly one; the assembly level is not
                // derived yet (NULL).
                let head = match (b.configured, b.devices.as_slice()) {
                    (true, [one]) => tag_short(q, *one),
                    _ => None,
                };
                r.set("assembly_tag", head);
            }
            r
        })
        .collect()
}

pub(crate) fn messages(s: &Source<'_>) -> Vec<Row> {
    let report = s.input.checks;
    let Some(report) = report else {
        return Vec::new();
    };
    let mode = report.mode.name();
    report
        .findings
        .iter()
        .map(|f| {
            let meta = ew_checks::rule(f.rule);
            let ids: Vec<String> = f.targets.iter().map(|t| t.id.as_uuid().to_string()).collect();
            let (state, waiver) = match &f.state {
                FindingState::Open => ("open", None),
                FindingState::Waived { waiver } => ("waived", Some(waiver.clone())),
            };
            let mut r = Row::new(&MESSAGE);
            r.set("fingerprint", format!("{:032x}", f.fingerprint.0))
                .set("rule", f.rule)
                .set("pack", meta.map(|m| m.meta().pack()))
                .set("severity", f.severity.name())
                .set("mode", mode)
                .set("state", state)
                .set("target_ids", json_array(&ids))
                .set("target_tags", non_empty(f.subject_english()))
                .set("page_id", f.page.map(uuid))
                .set("message", f.message().as_str())
                .set("args", non_empty(f.discriminator.clone()))
                .set("waiver_id", waiver);
            r
        })
        .collect()
}

/// A tube end's device and tag.
fn end_device(q: &Q, d: Option<Id<Device>>) -> (Option<String>, Option<String>) {
    (
        d.map(uuid),
        d.map(|d| ew_derive::short_tag(q, d)).and_then(non_empty),
    )
}

/// The source of a tube value, as `prov_tube` writes it.
fn tube_source(s: &ew_derive::TubeSource) -> &'static str {
    match s {
        ew_derive::TubeSource::Project => "project",
        ew_derive::TubeSource::Medium(_) => "medium",
        ew_derive::TubeSource::Part(_) => "part",
        ew_derive::TubeSource::Override => "override",
    }
}

/// `api_v1_fluid_line`: one row per physical tube, in `tube_rows` order.
pub(crate) fn fluid_lines(s: &Source<'_>) -> Vec<Row> {
    let q = s.q;
    let parts = q.parts();
    let number = |p: Option<Id<ew_schema::Part>>| {
        p.and_then(|p| parts.get(p))
            .map(|c| c.item.part_number.as_str().to_owned())
    };
    q.get::<ew_derive::TubeRows>(())
        .iter()
        .map(|t| {
            let p = &t.props;
            let mut prov = serde_json::Map::new();
            let mut note = |name: &str, s: Option<&ew_derive::TubeSource>| {
                if let Some(s) = s {
                    prov.insert(
                        name.to_owned(),
                        serde_json::Value::String(tube_source(s).to_owned()),
                    );
                }
            };
            note("od", p.od.as_ref().map(|v| &v.source));
            note("id", p.id.as_ref().map(|v| &v.source));
            note("material", p.material.as_ref().map(|v| &v.source));
            note("colour", p.colour.as_ref().map(|v| &v.source));
            note("part", p.part.as_ref().map(|v| &v.source));
            note("p_rating", p.p_rating.as_ref().map(|v| &v.source));
            let (from_id, from_tag) = end_device(q, t.from.device);
            let (to_id, to_tag) = end_device(q, t.to.device);
            let role = |r: &Option<ew_schema::FluidPortRole>| r.as_ref().map(enum_text);
            let mut r = Row::new(&FLUID_LINE);
            r.set("id", uuid(t.id))
                .set("tag", non_empty(t.tag.clone()))
                .set("line_kind", enum_text(&t.line_kind))
                .set("from_device_id", from_id)
                .set("from_tag", from_tag)
                .set("from_port", non_empty(t.from.port.clone()))
                .set("from_role", role(&t.from.role))
                .set("to_device_id", to_id)
                .set("to_tag", to_tag)
                .set("to_port", non_empty(t.to.port.clone()))
                .set("to_role", role(&t.to.role))
                .set("fluid_net_id", t.net.map(|n| n.0.as_uuid().to_string()))
                .set(
                    "medium",
                    non_empty(
                        ew_derive::medium_text(q, t.net)
                            .neutral_or_first()
                            .unwrap_or_default()
                            .to_owned(),
                    ),
                )
                .set("od_nm", p.od.as_ref().map(|v| v.value.0))
                .set("id_nm", p.id.as_ref().map(|v| v.value.0))
                .set("material", p.material.as_ref().map(|v| v.value.code().to_owned()))
                .set(
                    "colour",
                    p.colour.as_ref().map(|v| ew_derive::colour_text(&v.value)),
                )
                .set("tube_part", number(p.part.as_ref().map(|v| v.value)))
                .set("p_rating", p.p_rating.as_ref().map(|v| v.value.to_string()))
                .set("length_nm", t.length.value().map(|n| n.0))
                .set(
                    "length_source",
                    match t.length {
                        ew_derive::TubeLength::Typed(_) => "manual",
                        ew_derive::TubeLength::Estimate { .. } => "estimate",
                        ew_derive::TubeLength::Missing => "missing",
                    },
                )
                .set("fitting_a", number(t.from.fitting))
                .set("fitting_b", number(t.to.fitting))
                .set("from_location", non_empty(t.from.location.clone()))
                .set("to_location", non_empty(t.to.location.clone()))
                .set("page_id", t.page.map(uuid))
                .set("prov_tube", serde_json::Value::Object(prov).to_string());
            r
        })
        .collect()
}

/// `api_v1_valve_position`: one row per position of a valve module, in `valve_terminal_rows` order.
pub(crate) fn valve_positions(s: &Source<'_>) -> Vec<Row> {
    let q = s.q;
    q.get::<ew_derive::ValveTerminalRows>(())
        .iter()
        .filter_map(|v| {
            let position = v.position?;
            let occupancy = match v.slot {
                ew_derive::VtSlot::Valve => "valve",
                ew_derive::VtSlot::Blank => "blank",
                _ => "empty",
            };
            let channels: Vec<String> = v.channels.iter().map(|c| uuid(*c)).collect();
            let mut r = Row::new(&VALVE_POSITION);
            r.set("module_id", uuid(v.module))
                .set("module_tag", non_empty(ew_derive::short_tag(q, v.module)))
                .set("position", position)
                .set("occupancy", occupancy)
                .set("valve_id", v.device.map(uuid))
                .set(
                    "valve_tag",
                    v.device.map(|d| ew_derive::short_tag(q, d)).and_then(non_empty),
                )
                .set(
                    "valve_part",
                    (v.device.filter(|d| ew_derive::is_fitted(q, *d)))
                        .and_then(|d| non_empty(ew_derive::part_number(q, d))),
                )
                .set("solenoids", json_array(&v.solenoids))
                .set("channel_ids", json_array(&channels))
                .set("addresses", v.addresses.clone())
                .set(
                    "function_text",
                    non_empty(v.function_text.neutral_or_first().unwrap_or_default().to_owned()),
                )
                .set("process_tag", v.process_tag.clone())
                .set("target_id", v.target.map(uuid))
                .set(
                    "target_tag",
                    v.target.map(|d| ew_derive::short_tag(q, d)).and_then(non_empty),
                )
                .set("state", v.state.as_ref().map(enum_text));
            Some(r)
        })
        .collect()
}

/// `api_v1_medium`: one row per project medium, in `medium_rows` order.
pub(crate) fn media(s: &Source<'_>) -> Vec<Row> {
    let q = s.q;
    let media = q.table::<ew_schema::Medium>();
    q.get::<ew_derive::MediumRows>(())
        .iter()
        .filter_map(|m| {
            let rec = media.get(m.medium)?;
            let sources: Vec<String> = m.sources.iter().map(|cp| ew_derive::cp_label(q, *cp)).collect();
            let mut r = Row::new(&MEDIUM);
            r.set("id", uuid(m.medium))
                .set("name", rec.name.neutral_or_first().unwrap_or_default().to_owned())
                .set("code", rec.code.as_ref().map(|c| c.as_str().to_owned()))
                .set("discipline", enum_text(&rec.discipline))
                .set("p_nom", rec.p_nom.to_string())
                .set("quality", rec.quality.as_ref().map(|c| c.as_str().to_owned()))
                .set("source_cps", json_array(&sources))
                .set("consumer_count", m.consumers.len())
                .set(
                    "default_tube",
                    non_empty(ew_derive::tube_spec_text(q, &rec.default_tube)),
                );
            Some(r)
        })
        .collect()
}
