// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `wire_list`: the wire and connection list (FR-REP-014, FR-CON-034; folio 907 of the standard layout).

use ew_derive::{CpRef, EndTreatment, Q, WireLength, WireRecord, short_tag};
use ew_ids::Id;
use ew_l10n::{List, Text, TextArg};
use ew_schema::{Device, ReportBlock, ReportKind};
use ew_units::Dec3;

use super::conn::{
    Bridge, Wires, bridge_span, bridges, colour_cell, csa_cell, device_of, end_cells, ip_name, join_texts,
    multi_level_deck_note, pages_cell, put, source_text, words_cell,
};
use crate::kind::ReportKindDef;
use crate::rowset::{Cell, CellType, ColumnDef, QtyUnit, Row, RowId, RowKey, RowKind, RowSet};
use crate::words::selecting;

/// The wire list.
///
/// One row per **physical wire**, then a heading and a separate block of **bridge** rows (bridges are never
/// wire rows, doc 08 §6.5). The wires come in the **numbering order** of FR-NUM-028 (doc 08 §5.2): the page
/// of the From end, the From end's frame cell (column, then row), the To end's cell, then the wire ID. The
/// order and the numbers are the `wire_numbers` query of `ew-derive`; cable cores sort in the same order but
/// carry no number (FR-NUM-019).
///
/// The From end is the first of the wire's two ends after orientation (`ew_derive::orient_wire`, doc 08
/// §3.8): the end on the earlier page, else the one with the smaller anchor cell, then the smaller CP ID. It is
/// not always `PhysicalWire::ends[0]`, the end the constituents start from.
///
/// A wire's potential is its name, or `A ⇄ B` for a bond wire. `source` names where the effective
/// cross-section and colour come from (`cdp`, `rule`, `bond`, `core`, `potential`, `project`, `built-in`;
/// size first, then colour, joined when they differ). `via` names, joined by "; ", the junction the wire passes by
/// its place and wiring (`101-C11 star at F55:2`; `102-C6 chain on -102F1:1`), its daisy chains (`chain on
/// -101F1:1`, two conductors on one clamp) and the interruption points it passes (`IP 0VDC-AIR2`; doc 08 §3.2,
/// D-20). `no` is the wire number `{page}.{counter}` of the connection-oriented scheme (counter scope page); a cable
/// core, which has none, prints its cable and core (`-106W1 BK`, doc 13 §3.1); a tie between wires of equal cells is
/// decided by the wire ID and not printed. `part` is the wire part the wire is cut from: the one its chain names, else
/// the workshop stock's (`ew_derive::wire_part_of`, FR-CON-033).
///
/// An end (doc 13 §3.2) prints its device or terminal without the structure the two ends share, so an end in
/// another location prints it (`+FLD-104B1`), and its pin in the CP column: a repeated pin with `#n` (`+#1`), a
/// terminal's clamp letter (`a`). A bridge prints its kind and span in its From end cell.
///
/// `length` is the wire's length (doc 13 §3.3): typed, in millimetres; `cable` for a core, cut with its cable; `—`
/// without one; `length_source` says which (typed, cable, missing).
#[derive(Clone, Copy, Debug)]
pub struct WireList;

impl ReportKindDef for WireList {
    fn kind(&self) -> ReportKind {
        ReportKind::WireList
    }

    fn workshop(&self) -> bool {
        true
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("no", CellType::Ident, text!("column-no")).weighted(7),
            ColumnDef::new("from", CellType::Tag, text!("column-from"))
                .weighted(13)
                .other_end("to", text!("column-device")),
            ColumnDef::new("from_cp", CellType::Ident, text!("column-cp"))
                .weighted(6)
                .other_end("to_cp", text!("column-cp")),
            ColumnDef::new("to", CellType::Tag, text!("column-to")).weighted(13),
            ColumnDef::new("to_cp", CellType::Ident, text!("column-cp")).weighted(6),
            ColumnDef::new("potential", CellType::Ident, text!("column-potential")).weighted(11),
            ColumnDef::new("colour", CellType::Colour, text!("column-colour")).weighted(6),
            ColumnDef::new("cross_section", CellType::Qty, text!("column-mm2")).weighted(6),
            ColumnDef::new("source", CellType::Text, text!("column-source")).weighted(10),
            ColumnDef::new("via", CellType::Text, text!("column-via")).weighted(22),
            ColumnDef::new("part", CellType::Ident, text!("column-wire-part")).weighted(8),
            ColumnDef::new("pages", CellType::Folios, text!("column-pages")).weighted(8),
            ColumnDef::new("length", CellType::Qty, text!("column-length-mm")).weighted(9),
            ColumnDef::new("length_source", CellType::Text, text!("column-length-from")).weighted(7),
            ColumnDef::new("from_end", CellType::Text, text!("column-from-end"))
                .weighted(12)
                .other_end("to_end", text!("column-treatment")),
            ColumnDef::new("to_end", CellType::Text, text!("column-to-end")).weighted(12),
            ColumnDef::new("from_part", CellType::Ident, text!("column-from-part"))
                .weighted(9)
                .other_end("to_part", text!("column-part")),
            ColumnDef::new("to_part", CellType::Ident, text!("column-to-part")).weighted(9),
            ColumnDef::new("from_strip", CellType::Qty, text!("column-from-strip"))
                .weighted(6)
                .other_end("to_strip", text!("column-strip-mm")),
            ColumnDef::new("to_strip", CellType::Qty, text!("column-to-strip")).weighted(6),
            ColumnDef::new("from_marker", CellType::Ident, text!("column-from-marker"))
                .weighted(11)
                .other_end("to_marker", text!("column-marker")),
            ColumnDef::new("to_marker", CellType::Ident, text!("column-to-marker")).weighted(11),
        ]
    }

    /// What the wire list prints when its block chooses no columns (doc 13 §3.1): the fitter's columns, No., From, CP,
    /// To, CP, Colour, mm², Length, From end, To end, From marker, To marker and Pages; the engineering columns (Potential, Source, Via, Wire
    /// part) and the ends' parts and strip lengths stay in the list's exports and are ticked in List columns….
    fn printed(&self) -> Option<&'static [&'static str]> {
        Some(&[
            "no",
            "from",
            "from_cp",
            "to",
            "to_cp",
            "colour",
            "cross_section",
            "length",
            "from_end",
            "from_part",
            "from_strip",
            "from_marker",
            "to_end",
            "to_part",
            "to_strip",
            "to_marker",
            "pages",
        ])
    }

    /// How to read it, where the fitter starts (doc 13 §3.1): [`reading_notes`] above the first wire.
    fn head(&self, q: &Q) -> Vec<Text> {
        reading_notes(q, true)
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let columns = self.columns();
        let wires = Wires::of(q);
        let mut set = RowSet::new(columns);
        set.rows = wires.wires.iter().map(|rec| wire_row(q, &wires, rec)).collect();

        let bridges = bridges(q);
        if !bridges.is_empty() {
            let mut heading = vec![Cell::Empty; set.columns.len()];
            put(
                &set.columns,
                &mut heading,
                "no",
                words_cell(&text!("cell-bridges")),
            );
            set.rows.push(Row {
                id: RowId(vec![RowKey::Name("bridges".to_owned())]),
                kind: RowKind::Heading,
                cells: heading,
                links: Vec::new(),
                sources: Vec::new(),
            });
            set.rows.extend(bridges.iter().map(|b| bridge_row(q, b)));
        }
        set
    }
}

/// The wire list's row of one wire.
pub(super) fn wire_row(q: &Q, wires: &Wires, rec: &WireRecord) -> Row {
    let w = &rec.wire;
    let (from, from_cp) = end_cells(q, &w.ends[0], &w.ends[1]);
    let (to, to_cp) = end_cells(q, &w.ends[1], &w.ends[0]);
    // A door end prints "(door)" after its tag (doc 13 §3.2), so that the fitter takes the wire through the hinge loop.
    let door_end = |cell: Cell, end: &ew_derive::WireEnd| match cell {
        Cell::Ident(tag)
            if end.kind == ew_derive::EndKind::Device && ew_derive::layout::in_door(q, end.cp.function) =>
        {
            words_cell(&text!("cell-end-in-door", tag))
        }
        other => other,
    };
    let (from, to) = (door_end(from, &w.ends[0]), door_end(to, &w.ends[1]));
    // The parts of the Via column: only the junction's and the chains' words are in a language.
    let (junction, daisy) = join_texts(q, w);
    let mut via: Vec<TextArg> = junction.into_iter().chain(daisy).map(TextArg::from).collect();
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
    if !ips.is_empty() {
        via.push(format!("IP {}", ips.join(", ")).into());
    }
    let via = if via.is_empty() {
        Cell::Empty
    } else {
        let between = || text!("cell-via-between");
        words_cell(&ew_l10n::Text::bare(List::new(via, between(), between())))
    };
    let part = rec
        .wire_part
        .as_ref()
        .and_then(|p| ew_derive::printed_part(q, p))
        .map_or(Cell::Empty, |c| {
            super::parts::part_number_cell(c.item.part_number.as_str())
        });
    let no = wire_no(q, rec).map_or(Cell::Empty, Cell::Ident);
    let columns = WireList.columns();
    let mut cells = vec![Cell::Empty; columns.len()];
    let mut set = |key: &str, cell: Cell| put(&columns, &mut cells, key, cell);
    set("no", no);
    set("from", from);
    set("from_cp", from_cp);
    set("to", to);
    set("to_cp", to_cp);
    set("potential", Cell::ident(&wires.potential_text(w)));
    set("colour", colour_cell(rec.colour.as_ref().map(|p| &p.value)));
    set("cross_section", csa_cell(rec.csa.as_ref().map(|p| &p.value)));
    set("source", source_text(rec));
    set("via", via);
    set("part", part);
    set("pages", pages_cell(&w.pages));
    set("length", length_cell(rec.length));
    set(
        "length_source",
        Cell::Text(ew_derive::text::in_languages(&ew_derive::text::wire_length_from(
            q, rec,
        ))),
    );
    for (end, key) in rec.ends.iter().zip(["from_marker", "to_marker"]) {
        // The lines a marker label carries, joined by ` / ` (doc 13 §5.2); none where the end carries none.
        if let ew_derive::MarkerText::Lines(lines) = &end.marker {
            set(key, Cell::Ident(lines.join(" / ")));
        }
    }
    for (end, (treatment, part, strip)) in rec.ends.iter().zip([
        ("from_end", "from_part", "from_strip"),
        ("to_end", "to_part", "to_strip"),
    ]) {
        let copy = end.part.and_then(|p| q.parts().get(p));
        let ferrule = copy.and_then(|c| c.item.sections.ferrule.as_ref());
        let partner = match end.treatment {
            EndTreatment::TwinFerrule {
                partner: Some(partner),
                ..
            } => wires.get(partner).and_then(|r| wire_no(q, r)),
            _ => None,
        };
        // The size in the end's words as the list prints a quantity in each language ("huls 1,5, kraag zwart"); the partner's
        // number keeps its point.
        // A wire made on site that joins the clamp is named after the end's own ferrule (doc 13 §4.3).
        let joined = end
            .joined_on_site
            .and_then(|w| wires.get(w))
            .and_then(|r| wire_no(q, r));
        let words = |size: &dyn Fn(Dec3) -> String| {
            ew_derive::text::end_treatment(
                &end.treatment,
                ferrule.and_then(|f| f.colour.as_ref()),
                ferrule.and_then(|f| f.stud.as_ref()).map(|s| s.as_str()),
                partner.as_deref(),
                size,
            )
            .map(|t| match &joined {
                Some(n) => text!("cell-joined-on-site", t, n.clone()),
                None => t,
            })
        };
        set(
            treatment,
            match words(&|d| d.to_string()) {
                None => Cell::ident("—"),
                Some(_) => Cell::Text(crate::words::in_languages_sized(q, |size| {
                    words(size).unwrap_or_else(|| ew_l10n::Text::bare(""))
                })),
            },
        );
        set(
            part,
            copy.map_or(Cell::Empty, |c| {
                super::parts::part_number_cell(c.item.part_number.as_str())
            }),
        );
        set(
            strip,
            ferrule
                .and_then(|f| f.sleeve)
                .map_or(Cell::Empty, |n| Cell::Qty(Dec3(n.0 / 1_000), QtyUnit::None)),
        );
    }
    let mut r = Row::data(RowId::entity(w.id), cells);
    r.sources = w
        .ends
        .iter()
        .filter_map(|e| device_of(q, e.cp.function))
        .map(|d: Id<Device>| d.cast())
        .collect();
    r
}

/// The No. of a wire: its number; a core, which has none, its cable and core (`-103W1 BN`).
pub(super) fn wire_no(q: &Q, rec: &WireRecord) -> Option<String> {
    match (&rec.number, rec.wire.core.and_then(|c| q.conductors().get(c))) {
        (Some(n), _) => Some(n.clone()),
        (None, Some(core)) => Some(format!("{} {}", short_tag(q, core.cable), core.core.as_str())),
        (None, None) => None,
    }
}

/// A wire's length as the Length mm cell prints it (doc 13 §3.3, doc 12 §9): the millimetres as a number, as typed or
/// routed, after "≈" along a way that no longer holds, `cable` for a core, `—` without one.
fn length_cell(length: WireLength) -> Cell {
    match length {
        WireLength::Typed(n) | WireLength::Routed { length: n, .. } | WireLength::Stale { length: n, .. } => {
            Cell::stale_if(Cell::Qty(Dec3(n.0 / 1_000), QtyUnit::None), !length.exact())
        }
        WireLength::WithCable(_) => Cell::Text(ew_derive::text::in_languages(
            &ew_derive::text::wire_length_source(&length),
        )),
        WireLength::Missing => Cell::ident("—"),
    }
}

fn bridge_row(q: &Q, b: &Bridge) -> Row {
    let first = b.terminals.first().map_or(Cell::Empty, |t| Cell::Tag(*t));
    let last = b.terminals.last().map_or(Cell::Empty, |t| Cell::Tag(*t));
    // A bridge over neighbours by its span, one that passes a terminal by what it joins and passes.
    let kind = if b.passed.is_empty() {
        words_cell(&text!("cell-bridge-span", b.kind.clone(), bridge_span(q, b)))
    } else {
        words_cell(&text!(
            "cell-bridge-span",
            b.kind.clone(),
            super::conn::bridge_span_from_to(q, b)
        ))
    };
    let id = RowId::entity(b.strip)
        .with(RowKey::Name("bridge".to_owned()))
        .with(RowKey::Index(u32::from(b.group)));
    let columns = WireList.columns();
    let mut cells = vec![Cell::Empty; columns.len()];
    let mut set = |key: &str, cell: Cell| put(&columns, &mut cells, key, cell);
    set("no", Cell::Ident(b.label.clone()));
    set("from", first);
    set("to", last);
    set("potential", bridge_potential(q, b));
    set("from_end", kind);
    // A bridge without a part prints TBD (doc 13 §6.1), as the assembly list's bridge block does.
    set(
        "part",
        b.part
            .as_ref()
            .and_then(|p| ew_derive::printed_part(q, p))
            .map_or(Cell::Tbd, |c| {
                super::parts::part_number_cell(c.item.part_number.as_str())
            }),
    );
    set("pages", b.page.map_or(Cell::Empty, |p| pages_cell(&[p])));
    let mut r = Row::data(id, cells);
    r.sources = b.terminals.iter().map(|t| t.cast()).collect();
    r
}

/// The potential a bridge joins, by the first terminal's first CP.
fn bridge_potential(q: &Q, b: &Bridge) -> Cell {
    use ew_derive::{PotentialNameOf, PotentialPartition};
    let Some(t) = b.terminals.first() else {
        return Cell::Empty;
    };
    let partition = q.get::<PotentialPartition>(());
    for f in q.idx().functions_of_device(*t) {
        for cp in q.get::<ew_derive::FunctionCps>(f).iter() {
            if let Some(p) = partition.potential_at(CpRef::new(f, cp.idx).key()) {
                return Cell::Ident(q.get::<PotentialNameOf>(p.id).name.text.clone());
            }
        }
    }
    Cell::Empty
}

/// How to read the fitter's papers (doc 13 §3.1): one short block in the project's language, printed once where the
/// fitter starts, before the wire list's first wire and in the package's Contents. Each line stands only where it is
/// true of the project: what its lengths hold (a routed one's reserve, and the door loop where a way crosses a hinge; a
/// typed one; ≈ and —, where a length prints them), what a marker says (`markers`: on a paper that prints markers, how
/// one of two lines is written there) and which wires carry none, the colour codes its wires print with their words,
/// which side of a terminal is which where it has strips ([`side_notes`]), what is made on site where a wire is, and
/// the order of the work. None names a thing of one project but the strips a side's sentence names.
pub fn reading_notes(q: &Q, markers: bool) -> Vec<Text> {
    use ew_schema::Marking;
    let ws = &q.project().settings.workshop;
    let records = q.get::<ew_derive::WireRecordSet>(());
    let mm = |n: ew_units::Nm| ew_derive::mm_exact(i128::from(n.0));
    let any = |f: &dyn Fn(&WireRecord) -> bool| records.iter().any(f);
    let sentences = |parts: Vec<Text>, between: &str| {
        let between = || Text::bare(TextArg::Plain(between.to_owned()));
        Text::bare(List::new(
            parts.into_iter().map(TextArg::from).collect(),
            between(),
            between(),
        ))
    };
    let mut out = vec![text!("read-head")];
    // What a length holds, by the lengths the list prints.
    let routed = |r: &WireRecord| matches!(r.length, WireLength::Routed { .. } | WireLength::Stale { .. });
    let door = |r: &WireRecord| {
        matches!(
            r.length,
            WireLength::Routed { door: true, .. } | WireLength::Stale { door: true, .. }
        )
    };
    let mut lengths = Vec::new();
    if any(&door) {
        lengths.push(text!(
            "read-length-routed-door",
            mm(ew_derive::layout::reserve(q)),
            mm(ew_derive::layout::door_loop(q))
        ));
    } else if any(&routed) {
        lengths.push(text!("read-length-routed", mm(ew_derive::layout::reserve(q))));
    }
    if any(&|r| matches!(r.length, WireLength::Typed(_))) {
        lengths.push(text!("read-length-typed"));
    }
    if !lengths.is_empty() {
        out.push(text!("read-length", sentences(lengths, "; ")));
    }
    let mut marks = Vec::new();
    if any(&|r| !r.length.exact()) {
        marks.push(text!("read-length-stale"));
    }
    if any(&|r| r.length == WireLength::Missing) {
        marks.push(text!("read-length-missing"));
    }
    if !marks.is_empty() {
        out.push(sentences(marks, " "));
    }
    // What a marker says, and which wires carry none.
    let mut marking = vec![match (&ws.marking, markers) {
        (Marking::WireNumber, _) => text!("read-marker-number"),
        (Marking::BothEnds, true) => text!("read-marker-both"),
        (Marking::BothEnds, false) => text!("read-marker-both-plain"),
        (Marking::Potential, _) => text!("read-marker-potential"),
        (Marking::Destination | Marking::Unknown(_), true) => text!("read-marker-destination"),
        (Marking::Destination | Marking::Unknown(_), false) => text!("read-marker-destination-plain"),
    }];
    let cores = !ws.mark_cores && any(&|r| r.wire.core.is_some());
    let jumpers = !ws.mark_jumpers
        && any(&|r| {
            let [a, b] = r
                .wire
                .ends
                .map(|e| q.functions().get(e.cp.function).and_then(|f| f.device));
            a.is_some() && a == b
        });
    marking.extend(match (cores, jumpers) {
        (true, true) => Some(text!("read-unmarked-cores-jumpers")),
        (true, false) => Some(text!("read-unmarked-cores")),
        (false, true) => Some(text!("read-unmarked-jumpers")),
        (false, false) => None,
    });
    out.push(sentences(marking, " "));
    // The colour codes the wires print, each with its words (a code without words once), in the order the codes sort.
    let mut colours: Vec<(String, Option<Text>)> = Vec::new();
    for c in records.iter().filter_map(|r| r.colour.as_ref()) {
        let code = ew_derive::colour_text(&c.value);
        if !colours.iter().any(|(k, _)| *k == code) {
            colours.push((code, ew_derive::text::colour_words(q, &c.value)));
        }
    }
    colours.sort_by(|a, b| a.0.cmp(&b.0));
    if !colours.is_empty() {
        let keyed = colours
            .into_iter()
            .map(|(code, words)| match words {
                Some(words) => TextArg::Text(text!("read-colour", code, words)),
                None => TextArg::Plain(code),
            })
            .collect();
        out.push(text!(
            "read-colours",
            Text::bare(List::new(
                keyed,
                text!("cell-list-comma"),
                text!("cell-list-comma")
            ))
        ));
    }
    // Which side is which, and once how the wire list names a terminal's two clamps (a fitter read the wire list's
    // a and b without the terminal diagram's Side 1 and Side 2).
    let sides = side_notes(q, &records);
    if !sides.is_empty() {
        out.extend(sides);
        out.push(text!("read-clamps"));
    }
    if let Some(note) = multi_level_deck_note(q) {
        out.push(note);
    }
    let site_wire = any(&|r| r.wire.core.is_none() && r.flags.field);
    let site_tube = q.get::<ew_derive::TubeRows>(()).iter().any(|t| t.site);
    match (site_wire, site_tube) {
        (true, true) => out.push(selecting(key!("read-site")).with("what", "both")),
        (true, false) => out.push(selecting(key!("read-site")).with("what", "wires")),
        (false, true) => out.push(selecting(key!("read-site")).with("what", "tubes")),
        (false, false) => {}
    }
    out.push(text!("read-order"));
    out
}

/// What a strip's two sides are, as the legend says it (doc 13 §3.1), in the order of its sentences.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Sides {
    /// The cabinet's wiring on one side and the field on the other: the field on side 2 (`true`) or on side 1.
    Field(bool),
    /// The cabinet's wires on both sides.
    Cabinet,
    /// The field on side 1 of one terminal and on side 2 of another.
    Mixed,
    /// The field on both sides of the same terminals.
    BothField,
    /// One side wired, the cabinet's (`false`) or the field's (`true`), on side 2 (`true`) or side 1; the other side
    /// holds no wire and the strip's setting gives it the same as the wired side.
    Open { field: bool, on_2: bool },
}

/// Which side of a strip's terminals is which (doc 13 §3.1), for each strip with terminals of the cabinet the package
/// builds (a strip of a location fitted elsewhere, `fitted_elsewhere`, is not named). Per side: the field where a wire
/// on it has its other end made on site, the cabinet's wiring where it has wires and none so, and for a side without a
/// wire what the strip's field side setting says (the field cable not drawn yet). One sentence per kind, naming its
/// strips unless every strip is of one kind.
fn side_notes(q: &Q, records: &[WireRecord]) -> Vec<Text> {
    use std::collections::{BTreeMap, BTreeSet};
    let devices = q.devices();
    // Per strip, per terminal: (internal !site wire on side 1, on side 2, field site wire on side 1, on side 2).
    let mut terminals: BTreeMap<Id<Device>, BTreeMap<Id<Device>, [bool; 4]>> = BTreeMap::new();
    for (id, d) in devices.iter() {
        if let Some(t) = &d.aspects.terminal {
            terminals.entry(t.strip).or_default().entry(id).or_default();
        }
    }
    for r in records {
        for (i, end) in r.wire.ends.iter().enumerate() {
            let Some((terminal, strip)) = q
                .functions()
                .get(end.cp.function)
                .and_then(|f| f.device)
                .and_then(|d| Some((d, devices.get(d)?.aspects.terminal.as_ref()?.strip)))
            else {
                continue;
            };
            let side2 = q
                .get::<ew_derive::FunctionCps>(end.cp.function)
                .iter()
                .any(|c| c.idx == end.cp.idx && c.side == Some(ew_schema::Side::Side2));
            let k = usize::from(side2);
            let seen = terminals.entry(strip).or_default().entry(terminal).or_default();
            if r.ends[1 - i].site {
                seen[2 + k] = true;
            } else {
                seen[k] = true;
            }
        }
    }
    // The strips of each kind, in natural order of their tags.
    let mut kinds: BTreeMap<Sides, Vec<(ew_mltext::NaturalKey, String)>> = BTreeMap::new();
    for (strip, of) in terminals {
        let Some(setting) = devices.get(strip).and_then(|d| d.aspects.strip.as_ref()) else {
            continue;
        };
        if ew_derive::layout::fitted_elsewhere(q, strip).is_some() {
            continue;
        }
        let any = |k: usize| of.values().any(|t| t[k]);
        let (int_1, int_2, fld_1, fld_2) = (any(0), any(1), any(2), any(3));
        let (wired_1, wired_2) = (int_1 || fld_1, int_2 || fld_2);
        let field_on_1 = matches!(setting.field_side, ew_schema::Side::Side1);
        let kind = match (wired_1, wired_2) {
            (false, false) => Sides::Field(!field_on_1),
            (true, false) | (false, true) => {
                let on_2 = !wired_1;
                let (has_int, has_fld) = if on_2 { (int_2, fld_2) } else { (int_1, fld_1) };
                if has_int && has_fld {
                    Sides::Mixed
                } else {
                    Sides::Open { field: has_fld, on_2 }
                }
            }
            (true, true) => match (int_1, int_2, fld_1, fld_2) {
                (true, false, false, true) => Sides::Field(true),
                (false, true, true, false) => Sides::Field(false),
                (true, true, false, false) => Sides::Cabinet,
                (false, false, true, true) => {
                    let on = |k: usize| -> BTreeSet<Id<Device>> {
                        of.iter().filter(|(_, t)| t[k]).map(|(id, _)| *id).collect()
                    };
                    if on(2) == on(3) {
                        Sides::BothField
                    } else {
                        Sides::Mixed
                    }
                }
                _ => Sides::Mixed,
            },
        };
        let tag = short_tag(q, strip);
        kinds
            .entry(kind)
            .or_default()
            .push((ew_mltext::natural_key(&tag), tag));
    }
    let every = kinds.len() == 1;
    let side = |on_2: bool| {
        if on_2 {
            text!("column-side-2-clamp-b")
        } else {
            text!("column-side-1-clamp-a")
        }
    };
    kinds
        .into_iter()
        .map(|(kind, mut strips)| {
            strips.sort();
            let tags = Text::bare(List::new(
                strips.into_iter().map(|(_, t)| TextArg::Plain(t)).collect(),
                text!("cell-list-comma"),
                text!("cell-list-and"),
            ));
            let (form, first, second) = match kind {
                Sides::Field(on_2) => ("sides", side(!on_2), side(on_2)),
                Sides::Cabinet => ("cabinet", side(false), side(true)),
                Sides::Mixed => ("mixed", side(false), side(true)),
                Sides::BothField => ("field", side(false), side(true)),
                Sides::Open { field: false, on_2 } => ("open-cabinet", side(on_2), side(!on_2)),
                Sides::Open { field: true, on_2 } => ("open-field", side(on_2), side(!on_2)),
            };
            selecting(key!("read-sides"))
                .with("strips", if every { "every" } else { "named" })
                .with("tags", tags)
                .with("form", form)
                .with("first", first)
                .with("second", second)
        })
        .collect()
}
