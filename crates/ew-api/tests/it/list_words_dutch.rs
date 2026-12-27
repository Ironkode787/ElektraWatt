// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The program's own words in a list's cells and its boxes' titles print in the project's language, as its
//! headings do (doc 09 §4.7); a value of the project's data (a tag, a part number, a colour code) stays as
//! it is. Over copies of the sample, whose language is English, once as they are and once made Dutch.

use std::collections::BTreeSet;

use crate::common;

use ew_api::Session;
use ew_api::output::page_layer;
use ew_derive::{PageOrder, PageRef};
use ew_dl::{ItemKind, Layer};
use ew_ids::{Id, Uuid};
use ew_reports::render::{RenderOptions, render};
use ew_schema::{LengthSource, Record, ReportKind, ReportSource};
use serde_json::json;

/// The sample's records with its first cable's length taken from its part and its second's missing, a PART DATA box
/// beside the sample's legend on 902, and the valve terminal's assembly of one unlabelled configuration; and the valve
/// terminal's ID.
fn records() -> (ew_schema::Project, Vec<Record>, Vec<ew_schema::LibDocument>, Uuid) {
    let (project, mut records, lib) = common::sample_records_with_legend_box();
    let mut cables: Vec<&mut ew_schema::Device> = records
        .iter_mut()
        .filter_map(|r| match r {
            Record::Device(d) if d.aspects.cable.is_some() => Some(d),
            _ => None,
        })
        .collect();
    cables.sort_by_key(|d| d.id);
    let lengths = [LengthSource::FromPart, LengthSource::Missing];
    for (cable, length) in cables.into_iter().zip(lengths) {
        cable.aspects.cable.as_mut().expect("a cable").length = length;
    }
    let mut part_data = records
        .iter()
        .find_map(|r| match r {
            Record::ReportBlock(b) if b.embedded.is_some() => Some(b.clone()),
            _ => None,
        })
        .expect("the sample's legend on 902");
    part_data.id = Id::from_uuid(Uuid::from_u128(0x1955));
    part_data.source = ReportSource::Kind(ReportKind::PartData);
    part_data.columns = Vec::new();
    part_data.title = Default::default();
    records.push(Record::ReportBlock(part_data));
    let mut values: Vec<serde_json::Value> = records
        .iter()
        .map(|r| serde_json::to_value(r).expect("a record"))
        .collect();
    let terminal = values
        .iter_mut()
        .find(|v| v["$k"] == "device" && v["plc_station"]["role"] == "valve_terminal")
        .expect("the sample's valve terminal");
    terminal["assembly"] = json!({"configs": [{"order_code": "VT-1"}]});
    let terminal: Uuid = terminal["id"]
        .as_str()
        .and_then(|t| t.parse().ok())
        .expect("its ID");
    let records = values
        .into_iter()
        .map(|v| Record::from_value(v).expect("a record"))
        .collect();
    (project, records, lib, terminal)
}

/// The edited sample, in English as the sample is, or made Dutch, and its valve terminal.
fn sample(dutch: bool) -> (Session, Uuid) {
    let (project, records, lib, terminal) = records();
    let mut s = common::session_of(project, records, lib);
    // A frozen tag that deviates, for the numbering report's words (the sample freezes none).
    let uc1 = s.resolve_reference("-UC1").expect("-UC1");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [uc1.to_string()], "path": "tag.frozen", "value": {"text": "UC9"}}),
    );
    if dutch {
        common::run_cmd(
            &mut s,
            "project.settings.set",
            json!({ "member": "languages", "value": {"source": "nl-NL", "date": "dd_mm_yyyy", "decimal_separator": "comma"} }),
        );
    }
    (s, terminal)
}

/// Every cell of the whole-project rows of `kind` (of the device `include`), printed in the project's language as a
/// list page prints them.
fn cells_of(s: &Session, kind: &str, include: Option<Uuid>) -> Vec<String> {
    let q = s.query();
    let opts = RenderOptions {
        lang: ew_derive::print_language(&q),
        ..RenderOptions::default()
    };
    let def = ew_reports::Registry::builtin()
        .by_name(kind)
        .unwrap_or_else(|| panic!("the kind {kind}"));
    let rows =
        ew_reports::project_rows(&q, &def.kind(), include).unwrap_or_else(|| panic!("the kind {kind}"));
    rows.rows
        .iter()
        .flat_map(|r| r.cells.iter().map(|c| render(&q, c, &opts)))
        .collect()
}

pub(crate) fn cells(s: &Session, kind: &str) -> Vec<String> {
    cells_of(s, kind, None)
}

/// The texts the boxes on folio `folio` print.
fn box_texts(s: &Session, folio: &str) -> Vec<String> {
    page_texts(s, folio, &[Layer::Tables])
}

/// The texts folio `folio` prints on `layers`.
pub(crate) fn page_texts(s: &Session, folio: &str, layers: &[Layer]) -> Vec<String> {
    let q = s.query();
    let page = q
        .get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.folio == folio && matches!(e.page, PageRef::Drawn(_)))
        .map(|e| e.page)
        .unwrap_or_else(|| panic!("folio {folio}"));
    layers
        .iter()
        .flat_map(|l| {
            page_layer(&q, page, *l)
                .list
                .items
                .iter()
                .filter_map(|i| match &i.kind {
                    ItemKind::Glyphs(run) => Some(run.text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The program's words the edited sample's lists print, by kind: `(kind, English, Dutch)`, each a whole cell.
const WORDS: &[(&str, &str, &str)] = &[
    ("cable_overview_diagrams", "Cable overview", "Kabeloverzicht"),
    ("cable_overview_diagrams", "from part", "uit artikel"),
    ("cable_overview_diagrams", "length missing", "lengte ontbreekt"),
    ("wire_list", "Bridges", "Bruggen"),
    (
        "wire_list",
        "plug-in bridge, terminals 1\u{2013}4",
        "insteekbrug, klemmen 1\u{2013}4",
    ),
    ("wire_list", "core", "ader"),
    ("potential_overview", "Bond", "Potentiaalverbinding"),
    ("potential_overview", "(cable)", "(kabel)"),
    ("plc_overview", "spare", "reserve"),
    ("plc_overview", "used", "gebruikt"),
    ("io_list", "used", "gebruikt"),
    ("structure_overview", "Structure", "Structuur"),
    ("structure_overview", "Device", "Apparaat"),
    ("numbering_report", "tag", "kenmerk"),
    ("numbering_report", "deviates", "wijkt af"),
    ("network_address_list", "yes", "ja"),
    ("network_address_list", "no", "nee"),
    ("parts_list", "pc", "st."),
    // The derivation's words, printed through the lists' catalogue, which does not hold them (their home renders them).
    ("assembly_list", "End plate", "Eindplaat"),
    ("assembly_list", "End bracket", "Eindsteun"),
    ("consumables", "Device labels", "Apparaatlabels"),
    ("consumables", "Cable markers", "Kabelmerkers"),
];

/// A Dutch project's lists hold the Dutch word in each cell where the English one stood, and none of the English; the
/// English sample's are unchanged.
#[test]
fn a_dutch_projects_lists_print_the_programs_own_words_in_dutch() {
    let ((english, terminal), (dutch, _)) = (sample(false), sample(true));
    for (kind, en, nl) in WORDS {
        let (in_english, in_dutch) = (cells(&english, kind), cells(&dutch, kind));
        assert!(
            in_english.iter().any(|c| c == en),
            "{kind}: {en} in {in_english:?}"
        );
        assert!(
            !in_english.iter().any(|c| c == nl),
            "{kind}: {nl} in {in_english:?}"
        );
        assert!(in_dutch.iter().any(|c| c == nl), "{kind}: {nl} in {in_dutch:?}");
        assert!(!in_dutch.iter().any(|c| c == en), "{kind}: {en} in {in_dutch:?}");
    }
    // The junction a wire passes, by its place, its wiring and its point; the point's name and the colour codes are the
    // project's.
    let joined = |s: &Session, words: &str| {
        cells(s, "wire_list")
            .iter()
            .any(|c| c.split("; ").any(|via| via.contains(&format!(" {words} "))))
    };
    assert!(joined(&english, "star at") && !joined(&dutch, "star at"));
    assert!(joined(&dutch, "ster bij"));
    assert!(cells(&dutch, "wire_list").iter().any(|c| c == "GNYE"));
    // A valve terminal's configuration without a label is named by its number.
    let configs = |s: &Session| cells_of(s, "part_data", Some(terminal));
    assert!(configs(&english).iter().any(|c| c == "Order Code 1"));
    assert!(configs(&dutch).iter().any(|c| c == "Bestelcode 1"));
    // A number the program formats on a Dutch page has the Dutch decimal sign: a wire end's size ("adereindhuls 2,5, kraag blauw"), a
    // hole's diameter and its X and Y; a twin ferrule's partner is a wire number and keeps its point.
    let dutch_wires = cells(&dutch, "wire_list");
    assert!(
        dutch_wires.iter().any(|c| c == "adereindhuls 2,5, kraag blauw"),
        "{dutch_wires:?}"
    );
    assert!(
        !dutch_wires.iter().any(|c| c.starts_with("adereindhuls 2.5")),
        "{dutch_wires:?}"
    );
    assert!(
        dutch_wires.iter().any(|c| c
            .strip_prefix("twin-adereindhuls 2,5, kraag blauw · ")
            .is_some_and(|partner| partner.contains('.') && !partner.contains(','))),
        "{dutch_wires:?}"
    );
    let holes = cells(&dutch, "hole_table");
    assert!(
        holes.iter().any(|c| c.starts_with("Ø ") && c.contains(',')),
        "{holes:?}"
    );
    assert!(
        !holes.iter().any(|c| c.starts_with("Ø ") && c.contains('.')),
        "{holes:?}"
    );
    assert!(
        cells(&english, "hole_table")
            .iter()
            .any(|c| c.starts_with("Ø ") && c.contains('.'))
    );
    // A tube marker's For: the tube's name (its tag) inside the lists' words "… at …".
    let tube = format!("{} ", common::tube_at(&english, "-201X2:1"));
    let tube_for = |s: &Session| -> Vec<String> {
        cells(s, "labels")
            .into_iter()
            .filter(|c| c.starts_with(&tube))
            .collect()
    };
    let (en_for, nl_for) = (tube_for(&english), tube_for(&dutch));
    assert!(en_for.iter().any(|c| c.contains(" at ")), "{en_for:?}");
    assert!(
        !nl_for.is_empty() && nl_for.iter().all(|c| !c.contains(" at ")),
        "{nl_for:?}"
    );
    assert!(nl_for.iter().any(|c| c.contains(" op ")), "{nl_for:?}");
}

/// The cells of every row of the list `kind`, a row apiece, as a Dutch project's page prints them.
fn rows_of(s: &Session, kind: &str) -> Vec<Vec<String>> {
    let q = s.query();
    let opts = RenderOptions {
        lang: ew_derive::print_language(&q),
        ..RenderOptions::default()
    };
    let def = ew_reports::Registry::builtin()
        .by_name(kind)
        .unwrap_or_else(|| panic!("the kind {kind}"));
    // A terminal diagram is of one strip: every strip's.
    let strips: Vec<_> = if kind == "terminal_diagram" {
        (q.devices().iter())
            .filter(|(_, d)| d.aspects.strip.is_some())
            .map(|(id, _)| Some(id.as_uuid()))
            .collect()
    } else {
        vec![None]
    };
    (strips.into_iter())
        .flat_map(|strip| {
            ew_reports::project_rows(&q, &def.kind(), strip)
                .unwrap_or_else(|| panic!("the kind {kind}"))
                .rows
        })
        .map(|r| r.cells.iter().map(|c| render(&q, c, &opts)).collect())
        .collect()
}

/// No list and no box of the Dutch project `s` writes a part number that is not known yet as `TBD`. The open items are
/// left out: their messages name the number as it is stored.
fn no_list_says_tbd(s: &Session) {
    for kind in ew_reports::Registry::builtin().names() {
        if kind == "open_items" {
            continue;
        }
        let said: Vec<Vec<String>> = (rows_of(s, kind).into_iter())
            .filter(|r| r.iter().any(|c| c.contains("TBD")))
            .collect();
        assert!(said.is_empty(), "{kind}: {said:?}");
    }
    let boxes = box_texts(s, "902");
    assert!(!boxes.iter().any(|t| t.contains("TBD")), "{boxes:?}");
}

/// A part whose number is not known yet (doc 07 §3.3) prints "n.t.b." wherever a Dutch project's list names it, also
/// within a longer text (a cable's heading, the device list's parts, a strip's parts); a device without a part stays
/// blank.
#[test]
fn a_dutch_projects_lists_say_ntb_of_a_part_not_known_yet() {
    let (mut s, _) = sample(true);
    let stand_in = |s: &mut Session, tags: &[&str], words: &str, mode: &str| {
        let devices: Vec<String> = (tags.iter())
            .map(|t| s.resolve_reference(t).expect("the device").to_string())
            .collect();
        common::run_cmd(
            s,
            "part.placeholder",
            json!({"devices": devices, "description": words, "mode": mode}),
        );
    };
    stand_in(&mut s, &["-103W1"], "Motor cable", "replace_all");
    stand_in(
        &mut s,
        &["tag:-X1021:1", "tag:-X1021:2"],
        "Grey terminal",
        "replace_all",
    );
    stand_in(&mut s, &["-102Q1"], "Relay", "replace_all");
    stand_in(&mut s, &["-101Q1"], "Cover", "append");
    stand_in(&mut s, &["-201M1"], "Cylinder", "replace_all");
    stand_in(&mut s, &["-201K1"], "Valve terminal", "replace_all");
    no_list_says_tbd(&s);
    for (kind, cell) in [
        ("cable_overview_diagrams", "n.t.b."),
        ("cable_overview_diagrams", "-103W1 n.t.b."),
        ("device_list", "EW-GEN-SW-3, EW-GEN-HDL-1, n.t.b."),
        ("structure_overview", "n.t.b."),
        ("actuator_list", "n.t.b."),
        ("air_consumption", "n.t.b."),
        ("network_address_list", "n.t.b."),
    ] {
        let all = cells(&s, kind);
        assert!(all.iter().any(|c| c == cell), "{kind}: {cell} in {all:?}");
    }
    for (kind, part) in [
        ("terminal_overview", "2 × n.t.b."),
        ("air_consumption", "in n.t.b."),
    ] {
        let all = cells(&s, kind);
        assert!(all.iter().any(|c| c.contains(part)), "{kind}: {part} in {all:?}");
    }

    // Every part a device of the sample has made one whose number is not known yet, so that every list that names one
    // meets one; and a lamp left without a part. A part with a PLC section keeps its number: a stand-in has none.
    let lamp = s.resolve_reference("-102E1").expect("-102E1");
    let (project, mut records, mut lib, _) = records();
    let of_devices: BTreeSet<_> = (records.iter())
        .filter_map(|r| match r {
            Record::Device(d) => Some(d.parts.iter().map(|u| u.part.copy)),
            _ => None,
        })
        .flatten()
        .collect();
    for doc in &mut lib {
        if let ew_schema::LibDocument::Part(p) = doc
            && of_devices.contains(&p.id)
            && p.item.sections.plc.is_none()
        {
            p.item.part_number = ew_schema::PLACEHOLDER_PART_NUMBER.parse().expect("a number");
        }
    }
    for r in &mut records {
        if let Record::Device(d) = r
            && d.id.as_uuid() == lamp
        {
            d.parts = Default::default();
        }
    }
    let mut s = common::session_of(project, records, lib);
    common::run_cmd(
        &mut s,
        "project.settings.set",
        json!({ "member": "languages", "value": {"source": "nl-NL", "date": "dd_mm_yyyy", "decimal_separator": "comma"} }),
    );
    no_list_says_tbd(&s);
    for kind in ["valve_terminal_config", "bus_cable_list", "parts_list"] {
        let all = cells(&s, kind);
        assert!(all.iter().any(|c| c == "n.t.b."), "{kind}: {all:?}");
    }
    for (kind, column) in [("device_list", 2), ("structure_overview", 3)] {
        let rows = rows_of(&s, kind);
        let lamp = (rows.iter())
            .find(|r| r[0].ends_with("102E1"))
            .unwrap_or_else(|| panic!("{kind}: {rows:?}"));
        assert_eq!(lamp[column], "", "{kind}: {lamp:?}");
    }
}

/// A panel page prints the derivation's words of its surface in the project's language: the caption under a door and
/// the word for the door's edge.
#[test]
fn a_dutch_projects_panel_pages_print_the_surfaces_words_in_dutch() {
    let ((english, _), (dutch, _)) = (sample(false), sample(true));
    let texts = |s: &Session| -> Vec<String> {
        ["904", "905"]
            .into_iter()
            .flat_map(|folio| page_texts(s, folio, &Layer::ALL))
            .collect()
    };
    let (en, nl) = (texts(&english), texts(&dutch));
    for (word, dutch_word) in [
        ("Door, seen from outside", "Deur, van buiten gezien"),
        ("Door's edge", "Deurkant"),
    ] {
        assert!(en.iter().any(|t| t.contains(word)), "{word} in {en:?}");
        assert!(
            nl.iter().any(|t| t.contains(dutch_word)),
            "{dutch_word} in {nl:?}"
        );
        assert!(!nl.iter().any(|t| t.contains(word)), "{word} in {nl:?}");
    }
}

/// The boxes on a drawn page print their titles and their headers in the project's language: the legend and the PART
/// DATA box on 902.
#[test]
fn a_dutch_projects_boxes_print_their_titles_in_dutch() {
    let ((english, _), (dutch, _)) = (sample(false), sample(true));
    let (en, nl) = (box_texts(&english, "902"), box_texts(&dutch, "902"));
    for (word, dutch_word) in [("LEGEND", "LEGENDA"), ("PART DATA", "ARTIKELGEGEVENS")] {
        assert!(en.iter().any(|t| t == word), "{word} in {en:?}");
        assert!(!en.iter().any(|t| t == dutch_word), "{dutch_word} in {en:?}");
        assert!(nl.iter().any(|t| t == dutch_word), "{dutch_word} in {nl:?}");
        assert!(!nl.iter().any(|t| t == word), "{word} in {nl:?}");
    }
    // The legend's header row: its columns' headings, in Dutch on a drawn page too, which the names of the ducts leave
    // less room for ("Kabelgoot 1").
    let heading = |texts: &[String], word: &str| texts.iter().any(|t| t.starts_with(word));
    assert!(heading(&en, "Descript") && !heading(&en, "Omschrij"), "{en:?}");
    assert!(heading(&nl, "Omschrij") && !heading(&nl, "Descript"), "{nl:?}");
}

/// A Dutch project's title page prints its form's labels in Dutch, and its dividers the program's words ("Sectie …
/// Pagina …") with the section's own title as the project has it (the sample's are English: its data); the PDF's
/// outline names a section in the same words.
#[test]
fn a_dutch_projects_title_page_and_dividers_print_the_programs_words_in_dutch() {
    let ((english, _), (dutch, _)) = (sample(false), sample(true));
    let (en, nl) = (
        page_texts(&english, "1", &[Layer::Frame]),
        page_texts(&dutch, "1", &[Layer::Frame]),
    );
    for (word, dutch_word) in [
        ("Company / Customer", "Bedrijf / Klant"),
        ("Created On", "Aangemaakt op"),
    ] {
        assert!(
            en.iter().any(|t| t == word) && !en.iter().any(|t| t == dutch_word),
            "{en:?}"
        );
        assert!(
            nl.iter().any(|t| t == dutch_word) && !nl.iter().any(|t| t == word),
            "{nl:?}"
        );
    }
    let divider = |s: &Session| {
        let q = s.query();
        let order = q.get::<PageOrder>(());
        let entry = order
            .entries
            .iter()
            .find(|e| e.folio == "100" && matches!(e.page, PageRef::Divider(_)))
            .expect("section 1's divider");
        (
            ew_api::output::outline_title(&q, entry),
            ew_api::output::section_title(&q, entry).expect("its section"),
        )
    };
    let ((en_title, en_section), (nl_title, nl_section)) = (divider(&english), divider(&dutch));
    assert!(
        en_title.ends_with("Section 1 - Page 100 - 199 - Wiring Definition"),
        "{en_title}"
    );
    assert!(
        nl_title.ends_with("Sectie 1 - Pagina 100 - 199 - Wiring Definition"),
        "{nl_title}"
    );
    assert_eq!(
        (en_section.as_str(), nl_section.as_str()),
        ("Section 1 - Wiring Definition", "Sectie 1 - Wiring Definition")
    );
}

/// A Dutch project's hole table writes a round hole's size in its What cell with the decimal comma, as its Hole cell
/// does: the bulkheads' holes "Gat Ø 12,5".
#[test]
fn a_dutch_projects_hole_table_writes_its_sizes_with_a_comma() {
    let ((english, _), (dutch, _)) = (sample(false), sample(true));
    let (en, nl) = (cells(&english, "hole_table"), cells(&dutch, "hole_table"));
    assert!(en.iter().any(|c| c == "Hole Ø 12.5"), "{en:?}");
    assert!(nl.iter().any(|c| c == "Gat Ø 12,5"), "{nl:?}");
    assert!(
        !nl.iter().any(|c| c.starts_with("Gat Ø") && c.contains('.')),
        "{nl:?}"
    );
}
