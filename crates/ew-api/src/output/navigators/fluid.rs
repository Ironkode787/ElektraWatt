// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid navigators (doc 11 §7): Fluid (valve terminals, fluid devices, media), the tube table and the medium
//! table, and the session's media and line ends they read.
//!
//! Not here: a medium's highlight (`highlight.rs`); the fluid rows of Properties (`output/properties`).

use std::collections::BTreeMap;

use ew_derive::{Q, printed_text, short_tag};
use ew_ids::{Id, Uuid};
use ew_mltext::{NaturalKey, natural_key};
use ew_schema::Device;

use super::{
    Builder, NavKind, NavRole, base_facets, cell_text, cell_words, connection_drawable, device_drawables,
    folios, group, plain, row_entity, row_segment, sorted,
};
use crate::{Session, Text};

/// The fluid lines of the nets that carry `medium` (its zones, doc 11 §5.3), sorted.
pub(super) fn medium_lines(q: &Q, medium: Id<ew_schema::Medium>) -> Vec<Uuid> {
    let zones = q.get::<ew_derive::MediumZones>(());
    let mut out: Vec<Uuid> = q
        .get::<ew_derive::FluidNets>(())
        .nets
        .iter()
        .filter(|n| {
            zones
                .media
                .get(&n.id)
                .is_some_and(|keys| keys.iter().any(|(k, _)| k.root() == medium))
        })
        .flat_map(|n| n.connections.iter().map(|c| c.as_uuid()))
        .collect();
    out.sort();
    out
}

impl Session {
    /// The project's media by name (natural order): their IDs and names.
    pub fn media(&self) -> Vec<(Uuid, String)> {
        let q = self.query();
        let mut out: Vec<(NaturalKey, Uuid, String)> = q
            .table::<ew_schema::Medium>()
            .iter()
            .map(|(id, m)| {
                let name = ew_derive::printed_text(&q, &m.name).to_owned();
                (natural_key(&name), id.as_uuid(), name)
            })
            .collect();
        out.sort();
        out.into_iter().map(|(_, id, name)| (id, name)).collect()
    }

    /// The project medium fluid line `line` carries as it is defined (doc 11 §5.3); `None` for no medium, a mixed net
    /// and what a valve, a regulator or an ejector makes of one.
    pub fn line_medium(&self, line: Uuid) -> Option<Uuid> {
        let q = self.query();
        let id: Id<ew_schema::Connection> = Id::from_uuid(line);
        let at = ew_model::EndpointKey::of(&q.connections().get(id)?.a)?;
        ew_derive::effective_at(&q, at).defined().map(|m| m.as_uuid())
    }

    /// The connection point at an end of fluid line `line` (its end a, else its end b): the function and the CP index
    /// `fluid.medium.define` takes; `None` for a line between junctions only.
    pub fn line_end_cp(&self, line: Uuid) -> Option<(Uuid, u16)> {
        use ew_schema::Endpoint;
        let q = self.query();
        let c = q.connections().get(Id::from_uuid(line))?;
        [&c.a, &c.b].into_iter().find_map(|e| match e {
            Endpoint::Cp(f, idx) => Some((f.as_uuid(), *idx)),
            _ => None,
        })
    }
}

/// Fluid (FR-UI-006, doc 11 §7): **Valve terminals** → each valve terminal → its modules in position order → their
/// valves, **Fluid devices** (every other device at a fluid line's end), each device with its lines (the tube list's
/// rows that end at it: `<tag> → <other end>`), then **Media**, each medium with its zones' line count. A line row's
/// records are its connections, so selecting it selects the line on the page; a medium row highlights its zones. In
/// table mode the navigator lists its tubes: a tube's first row carries the tube list's cells.
pub(super) fn fluid_table(q: &Q, b: &mut Builder) {
    use ew_derive::TubeRows;
    use ew_schema::Medium;
    let folios = folios(q);
    let tubes = q.get::<TubeRows>(());
    // The tube list's cells by the row's record (the tube), each given to one row only.
    let mut cells: BTreeMap<Uuid, Vec<Text>> = BTreeMap::new();
    if let Some(set) = ew_reports::project_rows(q, &ew_schema::ReportKind::TubeList, None) {
        for (i, r) in set.rows.iter().enumerate() {
            if let (ew_reports::RowKind::Data, Some(record)) = (&r.kind, row_entity(&r.id, 0)) {
                cells.insert(record, tube_texts(q, &set, i, record, b.export));
            }
        }
    }
    let cells = std::cell::RefCell::new(cells);
    // The lines at each device.
    let mut lines: BTreeMap<Id<Device>, Vec<usize>> = BTreeMap::new();
    for (i, t) in tubes.iter().enumerate() {
        for d in [t.from.device, t.to.device].into_iter().flatten() {
            let v = lines.entry(d).or_default();
            if !v.contains(&i) {
                v.push(i);
            }
        }
    }
    let line_rows = |b: &mut Builder, parent: u32, device: Id<Device>| {
        for i in lines.get(&device).into_iter().flatten() {
            let t = &tubes[*i];
            let other = if t.from.device == Some(device) {
                &t.to
            } else {
                &t.from
            };
            let records: Vec<Uuid> = t.constituents.iter().map(|c| c.as_uuid()).collect();
            let drawables = sorted(
                t.constituents
                    .iter()
                    .filter_map(|c| connection_drawable(q, &folios, *c))
                    .collect(),
            );
            let facets = base_facets(NavRole::Connection, &drawables);
            let row_cells = {
                let mut cells = cells.borrow_mut();
                cells
                    .remove(&t.id.as_uuid())
                    .or_else(|| records.iter().find_map(|r| cells.remove(r)))
            };
            let n = b.push(
                Some(parent),
                NavRole::Connection,
                &format!("line:{}", t.id.as_uuid()),
                plain(format!("{} → {}", t.tag, other.text).trim()),
                Vec::new(),
                records,
                drawables,
                row_cells,
                facets,
            );
            b.nodes[n as usize].kinds = vec!["connection".to_owned()];
        }
    };
    let device_row = |b: &mut Builder, parent: Option<u32>, d: Id<Device>| -> u32 {
        let drawables = device_drawables(q, &folios, d);
        let facets = base_facets(NavRole::Device, &drawables);
        b.push(
            parent,
            NavRole::Device,
            &format!("device:{}", d.as_uuid()),
            plain(short_tag(q, d)),
            Vec::new(),
            vec![d.as_uuid()],
            drawables,
            None,
            facets,
        )
    };
    let ranked = |mut v: Vec<Id<Device>>| {
        v.sort_by_cached_key(|d| (natural_key(&short_tag(q, *d)), *d));
        v
    };
    let terminals = ranked(
        q.devices()
            .iter()
            .map(|(id, _)| id)
            .filter(|id| ew_derive::is_fluid_terminal(q, *id))
            .collect(),
    );
    let mut listed: std::collections::BTreeSet<Id<Device>> = std::collections::BTreeSet::new();
    if !terminals.is_empty() {
        let g = group(
            b,
            None,
            NavRole::Section,
            "fluid:terminals",
            text!("nav-fluid-terminals"),
        );
        for vt in terminals {
            listed.insert(vt);
            let vnode = device_row(b, Some(g), vt);
            line_rows(b, vnode, vt);
            let mut modules: Vec<(Option<u32>, Id<Device>)> = q
                .idx()
                .device_children(vt)
                .map(|c| (q.devices().get(c).and_then(|d| d.position), c))
                .collect();
            modules.sort();
            for (_, m) in modules {
                listed.insert(m);
                let mnode = device_row(b, Some(vnode), m);
                line_rows(b, mnode, m);
                let mut valves: Vec<(Option<u32>, Id<Device>)> = q
                    .idx()
                    .device_children(m)
                    .map(|c| (q.devices().get(c).and_then(|d| d.position), c))
                    .collect();
                valves.sort();
                for (_, v) in valves {
                    listed.insert(v);
                    let n = device_row(b, Some(mnode), v);
                    line_rows(b, n, v);
                }
            }
        }
    }
    let others = ranked(lines.keys().copied().filter(|d| !listed.contains(d)).collect());
    if !others.is_empty() {
        let g = group(
            b,
            None,
            NavRole::Section,
            "fluid:devices",
            text!("nav-fluid-devices"),
        );
        for d in others {
            let n = device_row(b, Some(g), d);
            line_rows(b, n, d);
        }
    }
    let media = q.table::<Medium>();
    let mut ranked_m: Vec<(NaturalKey, Id<Medium>, String)> = media
        .iter()
        .map(|(id, m)| {
            let name = ew_derive::printed_text(q, &m.name).to_owned();
            (natural_key(&name), id, name)
        })
        .collect();
    ranked_m.sort();
    if !ranked_m.is_empty() {
        let g = group(b, None, NavRole::Section, "fluid:media", text!("nav-fluid-media"));
        // A medium's badge counts its consumers, as the medium table's Count does (the badge counted its
        // lines, "1 lines", beside a Count of 2).
        let rows = q.get::<ew_derive::MediumRows>(());
        for (_, id, name) in ranked_m {
            let count = rows
                .iter()
                .find(|r| r.medium == id)
                .map_or(0, |r| r.consumers.len());
            let n = b.push(
                Some(g),
                NavRole::Medium,
                &format!("medium:{}", id.as_uuid()),
                plain(name),
                vec![format!("{count} consumers")],
                vec![id.as_uuid()],
                Vec::new(),
                None,
                vec![("kind".to_owned(), NavRole::Medium.word().to_owned())],
            );
            b.nodes[n as usize].kinds = vec!["medium".to_owned()];
        }
    }
}

/// The printed cells of row `i` of `set`, each in every language of the list texts (a port role, a line kind, a
/// length source); as its pages print them a tube's size, a number whose decimal mark is the project's, and in an
/// `export` a function text and a medium, the project's own texts.
fn texts_in(q: &Q, set: &ew_reports::RowSet, i: usize, export: bool) -> Vec<Text> {
    let own = [
        ("function", export),
        ("medium", export),
        ("size", true),
        ("default_tube", true),
    ]
    .map(|(key, as_printed)| set.column(key).filter(|_| as_printed));
    (set.rows[i].cells.iter().enumerate())
        .map(|(c, cell)| match cell {
            ew_reports::Cell::Text(text) if own.contains(&Some(c)) => plain(printed_text(q, text)),
            _ => cell_words(q, cell),
        })
        .collect()
}

/// [`texts_in`] for row `i` of the tube list `set`, the tube `tube`: the window says the medium for a reader, its
/// pressure with the project's decimal mark. The list holds it in each language as the pages of that language print it.
fn tube_texts(q: &Q, set: &ew_reports::RowSet, i: usize, tube: Uuid, export: bool) -> Vec<Text> {
    let mut texts = texts_in(q, set, i, export);
    let tubes = q.get::<ew_derive::TubeRows>(());
    let net = (tubes.iter().find(|t| t.id.as_uuid() == tube)).and_then(|t| t.net);
    if let (Some(c), Some(net), false) = (set.column("medium"), net, export) {
        let medium = q.get::<ew_derive::MediumZones>(()).effective(net);
        texts[c] = medium.standing(q).unwrap_or_else(|| Text::bare(""));
    }
    texts
}

/// The tube table (doc 11 §7, FR-FLU-011): the tube list's rows (`tube_list`), one per tube, its effective tube spec
/// and length with their sources; the tube part and the length are edited in their cells (`fields.set` `tube_part`,
/// `tube_length` on the line), the fitting of each end in its Fitting cell. A tube whose length is an estimate carries
/// the badge `estimate`: its Length cell reads in the derived cells' colour.
pub(super) fn tubes_table(q: &Q, b: &mut Builder) {
    let Some(set) = ew_reports::project_rows(q, &ew_schema::ReportKind::TubeList, None) else {
        return;
    };
    let folios = folios(q);
    for (i, r) in set.rows.iter().enumerate() {
        if r.kind != ew_reports::RowKind::Data {
            continue;
        }
        let Some(record) = row_entity(&r.id, 0) else {
            continue;
        };
        let texts = tube_texts(q, &set, i, record, b.export);
        let label = cell_text(&set, &texts, "tag");
        let drawables = sorted(
            connection_drawable(q, &folios, Id::from_uuid(record))
                .into_iter()
                .collect(),
        );
        let facets = base_facets(NavRole::Connection, &drawables);
        let estimate = set
            .columns
            .iter()
            .position(|c| c.key == "length")
            .and_then(|c| r.cells.get(c))
            .is_some_and(|c| matches!(c, ew_reports::Cell::Stale(..)));
        let n = b.push(
            None,
            NavRole::Connection,
            &format!("tube:{}", row_segment(&r.id)),
            label,
            if estimate {
                vec!["estimate".to_owned()]
            } else {
                Vec::new()
            },
            vec![record],
            drawables,
            Some(texts),
            facets,
        );
        b.nodes[n as usize].kinds = vec!["connection".to_owned()];
    }
}

/// The actuator table (doc 11 §3.4, FR-FLU-036): the actuator list's rows (`actuator_list`) with the Sensor part in
/// the place of their tubes, one per actuator, a device row that shows the actuator on its pages; the function text,
/// the sensor part and the duty are edited in their cells. Its air and force cells are `air_rows()`'s (doc 11 §5.7,
/// [`air_marks`]).
pub(super) fn actuators_table(q: &Q, b: &mut Builder) {
    let Some(set) = ew_reports::project_rows(q, &ew_schema::ReportKind::ActuatorList, None) else {
        return;
    };
    let folios = folios(q);
    let rows = q.get::<ew_derive::ActuatorRows>(());
    let air = q.get::<ew_derive::AirRows>(());
    for (i, r) in set.rows.iter().enumerate() {
        if r.kind != ew_reports::RowKind::Data {
            continue;
        }
        let Some(record) = row_entity(&r.id, 0) else {
            continue;
        };
        let mut texts = texts_in(q, &set, i, b.export);
        // The sensor part, where the printed list has the tubes: the part of the row's sensors, the first by position.
        let device = Id::from_uuid(record);
        let part = rows
            .iter()
            .find(|a| a.device == device)
            .and_then(|a| a.sensors.first())
            .map(|s| ew_derive::part_number(q, s.sensor))
            .unwrap_or_default();
        if let Some(tubes) = set.column("tubes") {
            texts[tubes] = plain(part);
        }
        let label = cell_text(&set, &texts, "tag");
        let drawables = device_drawables(q, &folios, device);
        let mut facets = base_facets(NavRole::Device, &drawables);
        let (badges, links) = match air.actuators.get(&device) {
            Some(a) => air_marks(&set, &mut texts, &mut facets, "force_adv", a, air.load_warning),
            None => (Vec::new(), Vec::new()),
        };
        let n = b.push(
            None,
            NavRole::Device,
            &format!("actuator:{}", row_segment(&r.id)),
            label,
            badges,
            vec![record],
            drawables,
            Some(texts),
            facets,
        );
        b.nodes[n as usize].kinds = vec!["device".to_owned()];
        b.nodes[n as usize].links = links;
    }
}

/// The facet of a row whose actuator's part lacks a size (doc 11 §5.7 rule 13): its value is the part's field that
/// Edit part… opens Parts at.
pub const AIR_LACK: &str = "air_lack";

/// The badges of an actuator's row of the Actuator table and the Air consumption tab (doc 11 §5.7 "The window"):
/// `load_above` (its load share above the project's warning share, the Load share cell in the warning colour),
/// `flow_short` (a valve flow below its need, the Valve flow cell with the information icon), `edit_part` and
/// `choose_part` (a part that lacks a size, or none: the cell of column `at` reads "— Edit part…" or "— Choose part…"
/// and is a link, to the part or to the actuator, its lacking field in the facet [`AIR_LACK`]), `no_medium` and
/// `no_cycles` (why its air reads "—", [`AIR_WHY`]).
fn air_marks(
    set: &ew_reports::RowSet,
    texts: &mut [Text],
    facets: &mut Vec<(String, String)>,
    at: &str,
    a: &ew_derive::ActuatorAir,
    warn: ew_units::Dec3,
) -> (Vec<String>, Vec<(String, Uuid)>) {
    let mut badges = Vec::new();
    let mut links = Vec::new();
    if a.above(warn) {
        badges.push("load_above".to_owned());
    }
    if a.short_valves().next().is_some() {
        badges.push("flow_short".to_owned());
    }
    let cell = set.column(at);
    match (&a.not_counted, a.part) {
        (Some(ew_derive::NotCounted::NoPart), _) => {
            badges.push("choose_part".to_owned());
            links.push((at.to_owned(), a.device.as_uuid()));
            if let Some(c) = cell {
                texts[c] = text!("air-choose-part");
            }
        }
        (Some(ew_derive::NotCounted::NotSized(fields)), Some(part)) => {
            badges.push("edit_part".to_owned());
            links.push((at.to_owned(), part.as_uuid()));
            facets.push((
                AIR_LACK.to_owned(),
                fields.first().copied().unwrap_or_default().to_owned(),
            ));
            if let Some(c) = cell {
                texts[c] = match at {
                    "note" => text!("air-edit-part-note", texts[c].clone()),
                    _ => text!("air-edit-part"),
                };
            }
        }
        (Some(ew_derive::NotCounted::NoMedium), _) => badges.push("no_medium".to_owned()),
        (Some(ew_derive::NotCounted::NoPressure), _) => badges.push("no_pressure".to_owned()),
        (Some(ew_derive::NotCounted::NoCycles), _) => badges.push("no_cycles".to_owned()),
        _ => {}
    }
    (badges, links)
}

/// Why a derived cell of an actuator's row reads "—", by its row's badge ([`air_marks`]): the tooltip of the cell.
pub const AIR_WHY: [(&str, &str); 5] = [
    ("no_medium", key!("table-reason-air-no-medium")),
    ("no_pressure", key!("table-reason-air-no-pressure")),
    ("choose_part", key!("table-reason-air-no-part")),
    ("edit_part", key!("table-reason-air-not-sized")),
    ("no_cycles", key!("table-reason-air-no-cycles")),
];

/// The Air consumption tab (doc 11 §5.7 "The window"): the air consumption's rows (`air_consumption`) in its order, its
/// notes left out (the tab shows them under its grid, [`Session::table_notes`]). A supply's row is its medium's (badge
/// `supply`; a click highlights its zone), an actuator's its device's (as in the Actuator table, a not-counted one's
/// Note a link to Edit part…), a leakage row has the badge `leakage` (a click opens Fluid settings…), a unit's row its
/// device's (badge `unit`, and `over` above its nominal flow), the row of their air that another supply counts has the
/// badge `unit` alone, and All supplies and No medium the badge `heading`. The window's filter reads `supply`,
/// `heading`, `leakage` and `unit` to keep a group's frame with its matching rows.
pub(super) fn air_table(q: &Q, b: &mut Builder) {
    use ew_reports::air::{ALL, ELSEWHERE, LEAKAGE, NO_MEDIUM, SUPPLY, UNIT};
    let Some(set) = ew_reports::project_rows(q, &ew_schema::ReportKind::AirConsumption, None) else {
        return;
    };
    let folios = folios(q);
    let air = q.get::<ew_derive::AirRows>(());
    for (i, r) in set.rows.iter().enumerate() {
        // The notes stand under the grid; a supply's and No medium's headers are rows of the tab.
        if r.kind == ew_reports::RowKind::GroupFooter {
            continue;
        }
        let mut texts = texts_in(q, &set, i, b.export);
        let segment = row_segment(&r.id);
        let name = match r.id.0.first() {
            Some(ew_reports::RowKey::Name(n)) => n.as_str(),
            _ => "",
        };
        // The `k`-th record the row's ID names (a supply's medium, a unit's medium then its device).
        let entity = |k: usize| row_entity(&r.id, k);
        let mut facets = Vec::new();
        let (role, badges, records, drawables, links) = match name {
            SUPPLY => {
                // The key column names the medium; its pressure, total and ports stand in their own cells, where the
                // printed header joins them.
                let medium = entity(0).and_then(|u| {
                    q.table::<ew_schema::Medium>()
                        .get(Id::from_uuid(u))
                        .map(|m| m.name.clone())
                });
                if let (Some(c), Some(name)) = (set.column("consumer"), medium) {
                    texts[c] = if b.export {
                        plain(printed_text(q, &name))
                    } else {
                        cell_words(q, &ew_reports::Cell::Text(name))
                    };
                }
                (
                    NavRole::Medium,
                    vec!["supply".to_owned()],
                    entity(0).into_iter().collect(),
                    Vec::new(),
                    Vec::new(),
                )
            }
            LEAKAGE => (
                NavRole::Medium,
                vec!["leakage".to_owned()],
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ),
            ELSEWHERE => (
                NavRole::Medium,
                vec!["unit".to_owned()],
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ),
            UNIT => {
                let device = entity(1).map(Id::<Device>::from_uuid);
                let over = device.and_then(|d| air.unit(d)).is_some_and(|(_, u)| u.over());
                let drawables = device.map_or_else(Vec::new, |d| device_drawables(q, &folios, d));
                facets = base_facets(NavRole::Device, &drawables);
                let mut badges = vec!["unit".to_owned()];
                if over {
                    badges.push("over".to_owned());
                }
                (
                    NavRole::Device,
                    badges,
                    device.map(|d| d.as_uuid()).into_iter().collect(),
                    drawables,
                    Vec::new(),
                )
            }
            ALL | NO_MEDIUM => (
                NavRole::Medium,
                vec!["heading".to_owned()],
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ),
            _ => {
                let Some(record) = entity(0) else {
                    continue;
                };
                let device = Id::<Device>::from_uuid(record);
                let drawables = device_drawables(q, &folios, device);
                facets = base_facets(NavRole::Device, &drawables);
                let (badges, links) = match air.actuators.get(&device) {
                    Some(a) => air_marks(&set, &mut texts, &mut facets, "note", a, air.load_warning),
                    None => (Vec::new(), Vec::new()),
                };
                (NavRole::Device, badges, vec![record], drawables, links)
            }
        };
        let label = cell_text(&set, &texts, "consumer");
        let n = b.push(
            None,
            role,
            &format!("air:{segment}"),
            label,
            badges,
            records,
            drawables,
            Some(texts),
            facets,
        );
        if role == NavRole::Device {
            b.nodes[n as usize].kinds = vec!["device".to_owned()];
        } else if !b.nodes[n as usize].records.is_empty() {
            b.nodes[n as usize].kinds = vec!["medium".to_owned()];
        }
        b.nodes[n as usize].links = links;
    }
}

impl Session {
    /// The notes under the table `kind`, in the reader's words, which its report prints under its rows: the Air
    /// consumption's (doc 11 §8.2) and the Tube table's ([`ew_reports`]' `tube_notes`, doc 11 §8.4 rule 22); none for any
    /// other.
    pub fn table_notes(&self, kind: NavKind) -> Vec<Text> {
        match kind {
            NavKind::Air => {
                let q = self.query();
                let has_rows = ew_reports::project_rows(&q, &ew_schema::ReportKind::AirConsumption, None)
                    .is_some_and(|set| {
                        set.rows
                            .iter()
                            .any(|r| r.kind != ew_reports::RowKind::GroupFooter)
                    });
                if has_rows {
                    ew_reports::air::notes().to_vec()
                } else {
                    Vec::new()
                }
            }
            NavKind::Tubes => {
                let q = self.query();
                (ew_reports::kinds::tube_notes(&q).iter())
                    .map(|n| cell_words(&q, n))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// How many actuators have a load above the project's warning share (doc 11 §5.7 rule 5): Fluid settings…' toast
    /// after the share changes.
    pub fn loads_above_share(&self) -> usize {
        let q = self.query();
        let air = q.get::<ew_derive::AirRows>(());
        air.actuators
            .values()
            .filter(|a| a.above(air.load_warning))
            .count()
    }
}

/// The medium table (doc 11 §7): the medium overview's rows (`medium_overview`), one per medium; a row highlights the
/// medium's zones on the page (pattern and colour, doc 11 §7's highlight).
pub(super) fn media_table(q: &Q, b: &mut Builder) {
    let Some(set) = ew_reports::project_rows(q, &ew_schema::ReportKind::MediumOverview, None) else {
        return;
    };
    for (i, r) in set.rows.iter().enumerate() {
        if r.kind != ew_reports::RowKind::Data {
            continue;
        }
        let Some(record) = row_entity(&r.id, 0) else {
            continue;
        };
        let texts = texts_in(q, &set, i, b.export);
        let label = cell_text(&set, &texts, "medium");
        let n = b.push(
            None,
            NavRole::Medium,
            &format!("medium:{}", row_segment(&r.id)),
            label,
            Vec::new(),
            vec![record],
            Vec::new(),
            Some(texts),
            vec![("kind".to_owned(), NavRole::Medium.word().to_owned())],
        );
        b.nodes[n as usize].kinds = vec!["medium".to_owned()];
    }
}
