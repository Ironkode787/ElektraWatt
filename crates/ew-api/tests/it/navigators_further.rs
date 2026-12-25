// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The nine further navigators and the highlight members on the sample project (acceptance checks NP1 and NP2,
//! and the member half of NP3): each provider's table rows equal its oracle (the stored block's data rows, or what the
//! sample's script draws), the records and open targets of one row per provider, FR-UI-005's counts, and the members
//! of a potential's and of a connection's highlight.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};

use ew_api::Session;
use ew_api::output::{HighlightTarget, NavKind, NavNode, NavRole, NavTable, Uuid};
use ew_reports::{BlockRows, RowKind};
use ew_schema::{ConnectionKind, Endpoint, Record, ReportBlock};

/// The sample's report block whose pages start at folio `first`.
fn block(s: &Session, first: u32) -> ReportBlock {
    s.query()
        .report_blocks()
        .iter()
        .find(|(_, b)| b.first_folio == Some(first))
        .map(|(_, b)| (**b).clone())
        .unwrap_or_else(|| panic!("no report block at {first}"))
}

/// The texts of a stored block's data rows as a table of the window prints them.
fn block_rows(s: &Session, first: u32) -> Vec<Vec<String>> {
    let q = s.query();
    let set = q.get::<BlockRows>(block(s, first).id);
    (0..set.rows.len())
        .filter(|&i| set.rows[i].kind == RowKind::Data)
        .map(|i| ew_reports::csv::window_texts(&q, &set, i))
        .collect()
}

/// The index of the Level column of the block whose first page is `first`.
fn level_column(s: &Session, first: u32) -> usize {
    let q = s.query();
    q.get::<BlockRows>(block(s, first).id)
        .column("level")
        .expect("a Level column")
}

fn table_rows(t: &NavTable) -> Vec<&NavNode> {
    t.nodes.iter().filter(|n| n.table_row).collect()
}

fn cells(t: &NavTable) -> Vec<Vec<String>> {
    table_rows(t).iter().map(|n| n.cells.clone()).collect()
}

fn children<'t>(t: &'t NavTable, parent: &NavNode) -> Vec<&'t NavNode> {
    let at = t.nodes.iter().position(|n| n.key == parent.key).unwrap();
    t.nodes
        .iter()
        .filter(|n| n.parent == Some(u32::try_from(at).unwrap()))
        .collect()
}

fn find<'t>(t: &'t NavTable, role: NavRole, label: &str) -> &'t NavNode {
    t.nodes
        .iter()
        .find(|n| n.role == role && n.label == label)
        .unwrap_or_else(|| panic!("no {role:?} row {label}"))
}

fn assert_tree_contract(t: &NavTable) {
    let keys: BTreeSet<&str> = t.nodes.iter().map(|n| n.key.as_str()).collect();
    assert_eq!(keys.len(), t.nodes.len(), "{:?}: keys are unique", t.kind);
    for (i, n) in t.nodes.iter().enumerate() {
        if let Some(p) = n.parent {
            assert!((p as usize) < i, "{:?}: a parent before its children", t.kind);
            assert!(n.key.starts_with(&format!("{}/", t.nodes[p as usize].key)));
        }
        if n.table_row {
            assert_eq!(n.cells.len(), t.columns.len(), "{:?} {}", t.kind, n.label);
        } else {
            assert!(n.cells.is_empty());
        }
        assert_eq!(n.natural.len(), 1 + n.cells.len());
        for id in n.records.iter().chain(n.drawables.iter().map(|d| &d.record)) {
            assert!(t.index[id].contains(&u32::try_from(i).unwrap()));
        }
    }
    assert_eq!(t.columns.iter().filter(|c| c.key_column).count(), 1);
}

/// The page ID of folio `folio`.
fn page_id(s: &Session, folio: &str) -> Uuid {
    s.page_rows().into_iter().find(|r| r.folio == folio).unwrap().id
}

/// The potentials the script names (`potential.define`): every other potential is derived from its connection points.
const NAMED: [&str; 10] = ["L1", "L2", "L3", "N", "PE", "24V", "0V", "1L1", "1L2", "1L3"];

/// The navigators' own group words read in the reader's language: the connections' Bridges heading and a devices
/// group without a function aspect, "(none)"; the table in English prints them in English, as their CSV does.
#[test]
fn the_navigators_group_words_read_in_the_readers_language() {
    let s = common::sample();
    let label = |kind: NavKind, key: &str, lang: &str| {
        s.navigator_texts(kind)
            .render(|t| ew_api::catalogue().text_or_english(t, lang))
            .nodes
            .iter()
            .find(|n| n.key.ends_with(key))
            .map(|n| n.label.clone())
            .unwrap_or_else(|| panic!("a node {key}"))
    };
    let both = |kind: NavKind, key: &str| [label(kind, key, "en-GB"), label(kind, key, "nl-NL")];
    assert_eq!(
        both(NavKind::Connections, "section:Bridges"),
        ["Bridges", "Bruggen"]
    );
    assert_eq!(both(NavKind::Devices, "function:-"), ["(none)", "(geen)"]);
}

/// The cells the navigators fill with their own words read in the reader's language: an external interruption point's
/// partner and a library's kind.
#[test]
fn the_navigators_own_cell_words_read_in_the_readers_language() {
    let s = common::sample();
    let cells = |kind: NavKind, role: NavRole, column: &str, lang: &str| -> BTreeSet<String> {
        let t = s
            .navigator_texts(kind)
            .render(|t| ew_api::catalogue().text_or_english(t, lang));
        let at = t
            .columns
            .iter()
            .position(|c| c.key == column)
            .unwrap_or_else(|| panic!("the column {column}"));
        t.nodes
            .iter()
            .filter(|n| n.role == role && (role != NavRole::Ip || n.badges == ["external"]))
            .map(|n| n.cells[at].clone())
            .collect()
    };
    let both = |kind, role, column| {
        [
            cells(kind, role, column, "en-GB"),
            cells(kind, role, column, "nl-NL"),
        ]
    };
    let one = |w: &str| BTreeSet::from([w.to_owned()]);
    assert_eq!(
        both(NavKind::Ips, NavRole::Ip, "partner"),
        [one("external"), one("extern")]
    );
    assert_eq!(
        both(NavKind::Libraries, NavRole::Library, "kind"),
        [one("Library"), one("Bibliotheek")]
    );
}

/// A PLC programmer's run: the bus tree showed master, end and terminated but no node address. Every port with an
/// address carries it beside its name, first among its badges, as the drawing prints it (`Node 3`).
#[test]
fn the_bus_tree_shows_each_members_node_address() {
    let s = common::sample();
    let t = s
        .navigator_texts(NavKind::Bus)
        .render(|t| ew_api::catalogue().text_or_english(t, "en-GB"));
    let column = t
        .columns
        .iter()
        .position(|c| c.key == "address")
        .expect("the Address column");
    let addressed: Vec<&NavNode> = t
        .nodes
        .iter()
        .filter(|n| n.role == NavRole::BusPort && !n.cells[column].is_empty())
        .collect();
    assert!(!addressed.is_empty(), "the sample's addressed bus ports");
    for n in addressed {
        let want = format!("Node {}", n.cells[column]);
        assert_eq!(n.badges.first(), Some(&want), "{}", n.label);
    }
}

/// The bus table's Listed in cell, which says under which net a port's row stands, reads in the reader's language; the
/// table in English prints it in English.
#[test]
fn the_bus_tables_listed_in_reads_in_the_readers_language() {
    let s = common::sample();
    let listed = |lang: &str| -> Vec<String> {
        let t = s
            .navigator_texts(NavKind::Bus)
            .render(|t| ew_api::catalogue().text_or_english(t, lang));
        let column = t
            .columns
            .iter()
            .position(|c| c.key == "listed_in")
            .expect("the Listed in column");
        t.nodes
            .iter()
            .filter(|n| n.role == NavRole::BusPort)
            .map(|n| n.cells[column].clone())
            .collect()
    };
    let (en, nl) = (listed("en-GB"), listed("nl-NL"));
    assert!(!en.is_empty(), "the sample's bus ports");
    let words = [
        ("logical net", "logisch net"),
        ("physical net", "fysiek net"),
        ("no net", "geen net"),
    ];
    for (en, nl) in en.iter().zip(&nl) {
        assert!(words.contains(&(en.as_str(), nl.as_str())), "{en} / {nl}");
    }
}

#[test]
fn connections_are_the_wire_list() {
    let s = common::sample();
    let t = s.navigator_table(NavKind::Connections);
    assert_tree_contract(&t);
    assert_eq!(cells(&t), block_rows(&s, 907), "block 907's data rows");
    // The tree: potential groups → physical-wire rows, the Bridges group → the bridge rows of -X1021's two groups.
    let bridges = find(&t, NavRole::Section, "Bridges");
    let br: Vec<&str> = children(&t, bridges).iter().map(|n| n.label.as_str()).collect();
    assert_eq!(br, ["BR1", "BR2"]);
    let p = find(&t, NavRole::Potential, "24V");
    let wires = children(&t, p);
    assert!(
        wires
            .iter()
            .all(|n| n.facets.contains(&("potential".to_owned(), "24v".to_owned())))
    );
    // The power supply's + to the breaker -102F1, over the marks 24V: its three constituent connections, to the
    // junction and on to the outgoing mark on 101, from the incoming mark on 102; Enter opens the first page.
    let w = wires
        .iter()
        .find(|n| n.cells[3] == "-102F1")
        .expect("the wire to -102F1");
    assert_eq!(w.records.len(), 3, "{:?}", w.records);
    let mut folios: Vec<&str> = w.drawables.iter().map(|d| d.folio.as_str()).collect();
    folios.dedup();
    assert_eq!(folios, ["101", "102"]);
    let open = w.open.as_ref().expect("an open target");
    assert_eq!(open.page, w.drawables[0].page);
    let on_first: Vec<Uuid> = w
        .drawables
        .iter()
        .filter(|d| d.page == w.drawables[0].page)
        .map(|d| d.record)
        .collect();
    assert_eq!(open.select, on_first, "its connections on the first page");
    assert_eq!(t.columns[0].key, "no");
}

#[test]
fn strips_are_the_terminal_diagrams() {
    let s = common::sample();
    let t = s.navigator_table(NavKind::Strips);
    assert_tree_contract(&t);
    assert_eq!(t.columns[0].key, "strip");
    assert!(t.columns[0].key_column && !t.columns[1].key_column);
    let strips: Vec<&NavNode> = t.nodes.iter().filter(|n| n.role == NavRole::Strip).collect();
    assert_eq!(strips.len(), 4, "FR-UI-005: four strips");
    // `pos` after `strip`, `bridge_part` after `bridge`; the other columns are the diagram's.
    let keys: Vec<&str> = t.columns.iter().map(|c| c.key.as_str()).collect();
    let pos = keys.iter().position(|k| *k == "pos").expect("a pos column");
    let bridge_part = keys
        .iter()
        .position(|k| *k == "bridge_part")
        .expect("a bridge part column");
    assert_eq!((pos, keys[bridge_part - 1]), (1, "bridge"));
    // The sample's one terminal diagram block lists the strips one after another; the rows of what the terminals'
    // parts bring (end brackets, end plates) are the navigator's own.
    let mut rows = Vec::new();
    for strip in &strips {
        let terminals: Vec<&NavNode> = children(&t, strip)
            .into_iter()
            .filter(|n| n.role == NavRole::Terminal)
            .collect();
        for (i, n) in terminals.iter().enumerate() {
            assert_eq!(n.cells[0], strip.label);
            // The sample's terminals: `pos` is the seq (1-based, gapless); -X1021's bridges are EW-GEN-BRG-4.
            assert_eq!(n.cells[pos], (i + 1).to_string(), "{}: pos", strip.label);
            let bridge = if strip.label == "-X1021" {
                "EW-GEN-BRG-4"
            } else {
                ""
            };
            assert_eq!(n.cells[bridge_part], bridge, "{}: bridge part", strip.label);
            // The printed list names the strip first too.
            rows.push(
                n.cells
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != pos && *i != bridge_part)
                    .map(|(_, c)| c.clone())
                    .collect::<Vec<_>>(),
            );
        }
    }
    // The navigator shows the Level column only where a strip has a terminal of several levels: the sample has none.
    // What the list only offers is no column of the navigator.
    let level = level_column(&s, 903);
    let columns = ew_reports::Registry::builtin()
        .get(&ew_schema::ReportKind::TerminalDiagram)
        .expect("the kind")
        .columns();
    let printed: Vec<Vec<String>> = block_rows(&s, 903)
        .into_iter()
        .map(|r| {
            r.into_iter()
                .enumerate()
                .filter(|(i, _)| *i != level && !columns[*i].offered)
                .map(|(_, c)| c)
                .collect()
        })
        .collect();
    assert_eq!(rows, printed, "the terminal diagram");
    let count = |label: &str| {
        children(&t, find(&t, NavRole::Strip, label))
            .iter()
            .filter(|n| n.role == NavRole::Terminal)
            .count()
    };
    assert_eq!(
        (count("-X1011"), count("-X1021"), count("-X1031")),
        (5, 8, 5),
        "the supply's L1 to PE, the control strip's 1 to 8, the motor's U to SH"
    );
    // A terminal row stands for its terminal device.
    let x1021 = find(&t, NavRole::Strip, "-X1021");
    let t6 = children(&t, x1021).into_iter().find(|n| n.label == "6").unwrap();
    assert_eq!(t6.records.len(), 1);
    assert!(t6.facets.contains(&("state".to_owned(), "used".to_owned())));
    assert!(t6.facets.contains(&("potential".to_owned(), "0v".to_owned())));
}

#[test]
fn cables_plc_potentials_parts() {
    let s = common::sample();
    // Cables: block 906's data rows, 3 cables and 13 cores (5 of the supply cable, 4 and a shield of the motor cable,
    // A, B and a shield of the bus cable), then a core's derived potential, its shield flag and pair, empty on a
    // cable row.
    let t = s.navigator_table(NavKind::Cables);
    assert_tree_contract(&t);
    // The report's rows but those of the plugged sensors, which have no cable of their own (doc 11 §8.4 rule 17).
    let mut report = block_rows(&s, 906);
    report.retain(|r| !r[0].is_empty());
    let width = report[0].len();
    let all = cells(&t);
    assert_eq!(
        all.iter().map(|r| r[..width].to_vec()).collect::<Vec<_>>(),
        report
    );
    let extra = |core: &str, cable: &str| {
        all.iter()
            .find(|r| r[0] == cable && r[2] == core)
            .map(|r| r[width..].to_vec())
            .unwrap()
    };
    assert_eq!(extra("BN", "-101W1"), ["L1", "no", ""]);
    assert_eq!(extra("GNYE", "-103W1"), ["PE", "no", ""]);
    assert_eq!(extra("SHIELD", "-105W1"), ["", "yes", ""]);
    assert_eq!(all[0][width..], ["", "", ""]);
    let cables: Vec<&NavNode> = t.nodes.iter().filter(|n| n.role == NavRole::Cable).collect();
    assert_eq!(cables.len(), 6);
    assert_eq!(
        t.nodes.iter().filter(|n| n.role == NavRole::Conductor).count(),
        23
    );
    let w1 = find(&t, NavRole::Cable, "-101W1");
    let cores = children(&t, w1);
    assert_eq!(cores.len(), 5);
    assert_eq!(
        cores[0].records[0], w1.records[0],
        "a core row: the cable, then the conductor"
    );
    assert_eq!(cores[0].records.len(), 2);
    assert!(
        !cores[0].drawables.is_empty(),
        "a conductor draws as its core connections"
    );

    // PLC (PG1): the configuration project, the stations -104A1 (its input and output cards) and -201K1 (the valve
    // terminal's outputs and its input module), 32 channels; the grid's columns that the PLC overview prints hold
    // block 908's texts, row for row.
    let t = s.navigator_table(NavKind::Plc);
    assert_tree_contract(&t);
    let keys: Vec<&str> = t.columns.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(
        keys,
        // The address is the key column, what the channel drives follows it.
        [
            "address",
            "target",
            "symbol",
            "function_text",
            "designation",
            "module",
            "channel",
            "kind",
            "data_type",
            "signal_range",
            "safety",
            "process_tag",
            "state",
            "placed_on",
            "station",
            "rack",
            "slot",
            "comment"
        ]
    );
    let col = |k: &str| keys.iter().position(|x| *x == k).unwrap();
    let shared = [
        ("module", 0),
        ("address", 2),
        ("channel", 3),
        ("designation", 5),
        ("kind", 6),
        ("symbol", 7),
        ("function_text", 8),
        ("process_tag", 9),
        ("target", 11),
        ("state", 12),
    ];
    let pick = |rows: Vec<Vec<String>>, grid: bool| -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = rows
            .into_iter()
            .map(|r| {
                shared
                    .iter()
                    .map(|(k, i)| r[if grid { col(k) } else { *i }].clone())
                    .collect()
            })
            .collect();
        out.sort();
        out
    };
    // The overview as its page prints it: a target of another location than the list's with it (`+FLD-104B1`), as
    // the grid prints it against its card.
    let oracle = {
        let q = s.query();
        let id = block(&s, 908).id;
        let set = q.get::<BlockRows>(id);
        let opts = ew_reports::render::RenderOptions {
            page: Some(ew_derive::PageRef::Generated { block: id, index: 0 }),
            ..ew_reports::render::RenderOptions::default()
        };
        (0..set.rows.len())
            .filter(|&i| set.rows[i].kind == RowKind::Data)
            .map(|i| {
                set.rows[i]
                    .cells
                    .iter()
                    .map(|c| ew_reports::render::render(&q, c, &opts))
                    .collect()
            })
            .collect()
    };
    assert_eq!(pick(cells(&t), true), pick(oracle, false));
    let configs: Vec<&NavNode> = t
        .nodes
        .iter()
        .filter(|n| n.role == NavRole::ConfigProject)
        .collect();
    assert_eq!(configs.len(), 1, "one configuration project");
    assert_eq!(configs[0].parent, None);
    let stations: Vec<&str> = children(&t, configs[0])
        .iter()
        .filter(|n| n.role == NavRole::Station)
        .map(|n| n.label.as_str())
        .collect();
    assert_eq!(stations, ["-104A1", "-201K1"]);
    // The CPU's cards; the station's bus ports follow them.
    let cpu = find(&t, NavRole::Station, "-104A1");
    let modules: Vec<&NavNode> = children(&t, cpu)
        .into_iter()
        .filter(|n| n.role == NavRole::Module)
        .collect();
    assert_eq!(
        modules.iter().map(|m| m.label.as_str()).collect::<Vec<_>>(),
        ["-104A1-A1", "-104A1-A2"]
    );
    let channels: usize = modules.iter().map(|m| children(&t, m).len()).sum();
    assert_eq!(
        channels, 16,
        "FR-UI-005: two cards of eight channels under -104A1"
    );
    let i01 = find(&t, NavRole::Channel, "I1.1");
    assert_eq!(i01.records.len(), 2, "the channel and its module device");
    assert_eq!(i01.records[1], find(&t, NavRole::Module, "-104A1-A1").records[0]);
    assert_eq!(
        i01.open.as_ref().map(|o| o.page),
        Some(page_id(&s, "104")),
        "the page of its page cell"
    );
    let spare = find(&t, NavRole::Channel, "I1.0");
    assert_eq!(spare.badges, ["spare"]);

    // Potentials: block 909's rows; the wires under a potential.
    let t = s.navigator_table(NavKind::Potentials);
    assert_tree_contract(&t);
    assert_eq!(cells(&t), block_rows(&s, 909));
    let p = find(&t, NavRole::Potential, "24V");
    assert_eq!(p.records.len(), 1);
    assert_eq!(
        p.open.as_ref().map(|o| o.page),
        Some(page_id(&s, "101")),
        "the first folio of its pages cell"
    );
    let wires: Vec<&str> = children(&t, p).iter().map(|n| n.label.as_str()).collect();
    let conns = s.navigator_table(NavKind::Connections);
    let want: Vec<&str> = children(&conns, find(&conns, NavRole::Potential, "24V"))
        .iter()
        .map(|n| n.label.as_str())
        .collect();
    assert_eq!(wires, want, "the Connections navigator's physical-wire rows");
    let bond = find(&t, NavRole::Potential, "B1 (0V \u{21C4} PE)");
    assert!(children(&t, bond).is_empty());
    // The record kinds for edit routing: a named potential's is its definition, the bond row's the bond, a derived
    // potential's its connection point.
    for n in table_rows(&t) {
        let want = if n.label.starts_with("B1 ") {
            "bond"
        } else if NAMED.contains(&n.label.as_str()) {
            "potential_def"
        } else {
            "cp"
        };
        assert_eq!(n.kinds, [want], "{}", n.label);
    }

    // Parts: block 901's rows in component mode; EW-GEN-PSU-1 → -101G1.
    let t = s.navigator_table(NavKind::Parts);
    assert_tree_contract(&t);
    assert_eq!(cells(&t), block_rows(&s, 901));
    let psu = find(&t, NavRole::Part, "EW-GEN-PSU-1");
    let devs: Vec<&str> = children(&t, psu).iter().map(|n| n.label.as_str()).collect();
    assert_eq!(devs, ["-101G1"]);
    assert_eq!(psu.records, children(&t, psu)[0].records);
    let maker = &t.nodes[psu.parent.unwrap() as usize];
    assert_eq!(
        (maker.role, maker.label.as_str()),
        (NavRole::Manufacturer, "Generic")
    );
}

#[test]
fn ips_structure_blocks() {
    let s = common::sample();
    // Interruption points: the outgoing marks of 101, the incoming ones of 102, 103 and 104, and the supply's
    // external marks: each function under its name, 3 pairs (1L1, 1L2, 1L3) and 5 external points.
    let t = s.navigator_table(NavKind::Ips);
    assert_tree_contract(&t);
    let names: Vec<&NavNode> = t.nodes.iter().filter(|n| n.role == NavRole::Name).collect();
    let mut labels: Vec<&str> = names.iter().map(|n| n.label.as_str()).collect();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), names.len(), "one node per name");
    assert_eq!(
        table_rows(&t).len(),
        names.iter().map(|n| children(&t, n).len()).sum::<usize>(),
        "every function under its name"
    );
    let pairs = names.iter().filter(|n| children(&t, n).len() == 2).count();
    let external: Vec<&NavNode> = table_rows(&t)
        .into_iter()
        .filter(|n| n.badges == ["external"])
        .collect();
    assert_eq!((pairs, external.len()), (3, 5), "3 pairs and 5 external points");
    assert!(
        external
            .iter()
            .all(|n| n.cells[3] == "external" && n.cells[4] == "yes")
    );
    let pair = children(&t, find(&t, NavRole::Name, "1L1"));
    let page_cells: BTreeSet<&str> = pair.iter().map(|n| n.cells[1].as_str()).collect();
    for n in &pair {
        assert_eq!(
            n.drawables.len(),
            1,
            "an interruption point draws as its representation"
        );
        assert_ne!(n.cells[3], n.cells[1]);
        assert!(
            page_cells.contains(n.cells[3].as_str()),
            "the partner's page cell"
        );
        assert_eq!(
            n.open.as_ref().map(|o| o.select.clone()),
            Some(vec![n.drawables[0].record])
        );
    }

    // Structure identifiers: the 4 nodes (the function P01 and the locations the script makes).
    let t = s.navigator_table(NavKind::Structure);
    assert_tree_contract(&t);
    let nodes: Vec<&str> = table_rows(&t).iter().map(|n| n.label.as_str()).collect();
    assert_eq!(nodes, ["=P01", "+UP", "+FLD", "+CAB"]);
    let cab = find(&t, NavRole::StructureNode, "+CAB");
    let structure: Vec<Vec<String>> = block_rows(&s, 910)
        .into_iter()
        .filter(|r| r[1] == "Structure")
        .collect();
    let without_usage: Vec<Vec<String>> = cells(&t)
        .into_iter()
        .map(|mut c| {
            c.pop();
            c
        })
        .collect();
    let mut a = structure.clone();
    a.sort();
    let mut b = without_usage;
    b.sort();
    assert_eq!(a, b, "block 910's structure-node rows");
    assert_eq!(t.columns.last().unwrap().label, "Usage");
    assert_ne!(cab.cells.last().unwrap(), "0", "devices and pages name +CAB");
    let aspect = &t.nodes[cab.parent.unwrap() as usize];
    assert_eq!(
        (aspect.role, aspect.label.as_str()),
        (NavRole::Location, "Locations (+)")
    );
    // Report blocks: the wizard's standard layout, nine page blocks, the legends Enclosure… and Surface… made as 902's,
    // 904's and 905's pages, the workshop lists 912 to 914, the order list 915, the hole table 925 and the fluid
    // lists 930 to 933.
    let t = s.navigator_table(NavKind::Blocks);
    assert_tree_contract(&t);
    let rows = table_rows(&t);
    let paged: Vec<&str> = rows
        .iter()
        .filter(|n| n.cells[4] != "0")
        .map(|n| n.cells[2].as_str())
        .collect();
    assert_eq!(
        paged,
        [
            "2", "3", "901", "902.1", "903", "904.1", "905.1", "906", "907", "908", "909", "910", "911",
            "912", "913", "914", "915", "925", "930", "931", "932", "933"
        ]
    );
    assert!(rows.iter().all(|n| n.cells[4] != "0"), "no embedded block");
    let wl = rows.iter().find(|n| n.cells[2] == "907").unwrap();
    assert_eq!(
        wl.cells[1], "Wire list",
        "the kind by its name, as the window shows it"
    );
    assert_eq!(
        wl.open.as_ref().map(|o| o.page),
        Some(page_id(&s, "907")),
        "its first generated page"
    );
    assert!(
        rows.iter()
            .filter(|n| n.cells[4] == "0")
            .all(|n| n.open.is_none())
    );
}

#[test]
fn connections_cover_every_wire_and_core_connection() {
    let s = common::sample();
    let q = s.query();
    let t = s.navigator_table(NavKind::Connections);
    let mut seen: BTreeMap<Uuid, usize> = BTreeMap::new();
    for n in table_rows(&t) {
        for r in &n.records {
            *seen.entry(*r).or_default() += 1;
        }
    }
    // Every connection of kind wire or core is covered.
    let wire_or_core: BTreeSet<Uuid> = q
        .connections()
        .iter()
        .filter(|(_, c)| matches!(c.kind, ConnectionKind::Wire | ConnectionKind::Core(_)))
        .map(|(_, c)| c.id.as_uuid())
        .collect();
    assert!(!wire_or_core.is_empty());
    for c in &wire_or_core {
        assert!(seen.contains_key(c), "connection {c} is covered");
    }
    // Exactly once, except an arm two physical wires share: a junction's arm, or the connection beyond an
    // interruption point that a junction's wires reach (101's junction of the 1L1 wires feeds the mark 1L1, whose
    // one wire on 103 is in both). Such a connection is a constituent of each wire it carries, so of each of their
    // rows.
    let shared: BTreeSet<Uuid> = seen
        .iter()
        .filter(|(c, n)| **n > 1 && wire_or_core.contains(*c))
        .map(|(c, _)| *c)
        .collect();
    assert!(
        !shared.is_empty(),
        "the sample's star and chain junctions share arms"
    );
    let at_ip = |e: &Endpoint| match e {
        Endpoint::Cp(f, _) => q
            .functions()
            .get(*f)
            .is_some_and(|f| matches!(f.kind, ew_schema::FunctionKind::Ip(_))),
        _ => false,
    };
    for (_, con) in q.connections().iter() {
        if !shared.contains(&con.id.as_uuid()) {
            continue;
        }
        assert!(
            matches!(con.a, Endpoint::Junction(_))
                || matches!(con.b, Endpoint::Junction(_))
                || at_ip(&con.a)
                || at_ip(&con.b),
            "{:?}: only a junction's or a mark's arm is shared",
            con.id
        );
    }
}

#[test]
fn members_of_24v_are_its_wire_list_connections() {
    let s = common::sample();
    let pots = s.navigator_table(NavKind::Potentials);
    let p = find(&pots, NavRole::Potential, "24V");
    let members = s.highlight_members(&HighlightTarget::Potential(p.records[0]));
    let conns = s.navigator_table(NavKind::Connections);
    let mut want: Vec<Uuid> = table_rows(&conns)
        .iter()
        .filter(|n| n.cells[5] == "24V")
        .flat_map(|n| n.records.clone())
        .collect();
    want.sort();
    want.dedup();
    assert_eq!(
        members, want,
        "the connections of the wire-list rows whose potential is 24V"
    );
    // Drawn on folios 101 and 104 (the supply and the PLC's feed).
    for folio in ["101", "104"] {
        let drawn: BTreeSet<Uuid> = s
            .page_tables(folio)
            .unwrap()
            .connections
            .iter()
            .map(|c| c.id)
            .collect();
        assert!(members.iter().any(|m| drawn.contains(m)), "24V on {folio}");
    }
    // A connection's net holds the connection, is sorted, and lies inside its potential.
    let first = members[0];
    let net = s.highlight_members(&HighlightTarget::Net(first));
    assert!(net.contains(&first));
    assert!(net.windows(2).all(|w| w[0] < w[1]));
    assert!(net.iter().all(|c| members.contains(c)));
    // Unknown IDs give nothing.
    let unknown = Uuid::nil();
    assert!(
        s.highlight_members(&HighlightTarget::Potential(unknown))
            .is_empty()
    );
    assert!(s.highlight_members(&HighlightTarget::Net(unknown)).is_empty());
}

/// The third row kind of the Potentials overview. On the sample without the definition of 0V that potential is known
/// only by its name at connection points, so its row's record is a CP and its kind `cp`; every other named potential
/// keeps its definition, the bond its bond, and the overview keeps its rows.
#[test]
fn a_potential_without_a_definition_routes_to_its_connection_point() {
    let rows_of = |s: &Session| table_rows(&s.navigator_table(NavKind::Potentials)).len();
    let plain = common::sample();
    let (project, mut records, lib) = common::sample_records();
    let before = records.len();
    records.retain(|r| !matches!(r, Record::PotentialDef(d) if d.name.to_string() == "0V"));
    assert_eq!(records.len(), before - 1, "the sample defines 0V once");
    let s = common::session_of(project, records, lib);
    let t = s.navigator_table(NavKind::Potentials);
    assert_tree_contract(&t);
    assert_eq!(table_rows(&t).len(), rows_of(&plain));
    let zero = find(&t, NavRole::Potential, "0V");
    assert_eq!(zero.kinds, ["cp"], "a potential without a definition");
    assert_eq!(zero.records.len(), 1, "its record is one CP");
    for n in table_rows(&t) {
        if NAMED.contains(&n.label.as_str()) && n.label != "0V" {
            assert_eq!(n.kinds, ["potential_def"], "{}", n.label);
        }
        if n.label.starts_with("B1 ") {
            assert_eq!(n.kinds, ["bond"]);
        }
    }
}

#[test]
fn two_disconnected_potentials_with_the_same_name_keep_their_own_wires() {
    use serde_json::{Value, json};

    let (project, records, lib) = common::sample_records();
    let mut values: Vec<Value> = records
        .iter()
        .map(|r| serde_json::to_value(r).expect("a record"))
        .collect();
    // Pick an existing wired device function in the sample to clone 4 disconnected instances.
    let (sample_fn_id, sample_cp, page) = values
        .iter()
        .find_map(|v| {
            if v["$k"] != "connection" {
                return None;
            }
            let cp = v.get("a")?.get("cp")?;
            let fid = cp.get(0)?.as_str()?.to_owned();
            let idx = cp.get(1)?.as_u64()?;
            let page = v.get("page")?.as_str()?.to_owned();
            values
                .iter()
                .any(|f| f["$k"] == "function" && f["id"] == fid.as_str() && f["device"].is_string())
                .then_some((fid, idx, page))
        })
        .expect("a wired device function");
    let template_fn = values
        .iter()
        .find(|v| v["$k"] == "function" && v["id"] == sample_fn_id.as_str())
        .expect("template function")
        .clone();
    let template_dev_id = template_fn["device"].as_str().unwrap().to_owned();
    let template_dev = values
        .iter()
        .find(|v| v["$k"] == "device" && v["id"] == template_dev_id.as_str())
        .expect("its device")
        .clone();

    let mk_id = |n: u128| Uuid::from_u128(0x9999_0000 + n).to_string();
    let mut fns = Vec::new();
    for i in 1u128..=4 {
        let dev_id = mk_id(10 + i);
        let fn_id = mk_id(20 + i);
        let mut dev = template_dev.clone();
        dev["id"] = json!(dev_id);
        dev["tag"]["counter"] = json!(900 + i);
        values.push(dev);
        let mut func = template_fn.clone();
        func["id"] = json!(fn_id);
        func["device"] = json!(dev_id);
        values.push(func);
        fns.push(fn_id);
    }
    let w1 = mk_id(31);
    let w2 = mk_id(32);
    values.push(json!({
        "$k": "connection",
        "id": w1,
        "a": {"cp": [fns[0], sample_cp]},
        "b": {"cp": [fns[1], sample_cp]},
        "page": page,
    }));
    values.push(json!({
        "$k": "connection",
        "id": w2,
        "a": {"cp": [fns[2], sample_cp]},
        "b": {"cp": [fns[3], sample_cp]},
        "page": page,
    }));
    let def1 = mk_id(41);
    let def2 = mk_id(42);
    values.push(json!({
        "$k": "potential_def",
        "id": def1,
        "at": {"cp": [fns[0], sample_cp]},
        "name": "L3",
    }));
    values.push(json!({
        "$k": "potential_def",
        "id": def2,
        "at": {"cp": [fns[2], sample_cp]},
        "name": "L3",
    }));

    let records: Vec<Record> = values
        .into_iter()
        .map(|v| Record::from_value(v).expect("valid record"))
        .collect();
    let s = common::session_of(project, records, lib);
    let t = s.navigator_table(NavKind::Potentials);
    assert_tree_contract(&t);
    let l3_nodes: Vec<(usize, &NavNode)> = t
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.role == NavRole::Potential && n.label == "L3")
        .collect();
    assert_eq!(
        l3_nodes.len(),
        3,
        "sample's L3 plus two new disconnected L3 potentials in navigator"
    );
    let children_of = |def_id: &str| -> Vec<Vec<Uuid>> {
        let uuid: Uuid = def_id.parse().unwrap();
        let parent_idx = l3_nodes
            .iter()
            .find(|(_, n)| n.records == [uuid])
            .expect("L3 potential node by definition ID")
            .0;
        t.nodes
            .iter()
            .filter(|n| n.parent == Some(parent_idx as u32) && n.role == NavRole::Connection)
            .map(|n| n.records.clone())
            .collect()
    };
    let c1 = children_of(&def1);
    let c2 = children_of(&def2);
    assert_eq!(c1, vec![vec![w1.parse::<Uuid>().unwrap()]]);
    assert_eq!(c2, vec![vec![w2.parse::<Uuid>().unwrap()]]);
}

#[test]
fn structure_navigator_shows_attachments_empty_nodes_and_aspect_toggle() {
    let mut s = Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Basic,
        Default::default(),
    )
    .unwrap();
    let fn_p01 = s
        .execute(&ew_commands::commands::CreateStructureNode {
            aspect: ew_rds::Aspect::Function,
            code: "P01".parse().unwrap(),
            parent: None,
            aliases: vec![],
            description: ew_mltext::MlText::neutral("Power"),
        })
        .unwrap()
        .outcome
        .primary
        .unwrap()
        .1;
    let loc_cab = s
        .execute(&ew_commands::commands::CreateStructureNode {
            aspect: ew_rds::Aspect::Location,
            code: "CAB1".parse().unwrap(),
            parent: None,
            aliases: vec![],
            description: ew_mltext::MlText::default(),
        })
        .unwrap()
        .outcome
        .primary
        .unwrap()
        .1;
    let sec_id = s
        .execute(&ew_commands::commands::CreateSection {
            number: 2,
            folio_range: (200, 299),
            title: ew_mltext::MlText::neutral("Power Supply"),
            divider: false,
            structure: ew_schema::StructureAssignment {
                function: Some(ew_schema::Slot::Node(fn_p01.cast())),
                ..Default::default()
            },
        })
        .unwrap()
        .outcome
        .primary
        .unwrap()
        .1;
    let page_id = s
        .execute(&ew_commands::commands::CreatePage::at(Some(sec_id.cast()), 201))
        .unwrap()
        .outcome
        .primary
        .unwrap()
        .1;
    s.execute(&ew_commands::commands::CreateLayoutSpace {
        location: loc_cab.cast(),
        name: Some("Main".parse().unwrap()),
    })
    .unwrap();

    let t = s.navigator_table(NavKind::Structure);
    assert_tree_contract(&t);
    // Only StructureNode rows are table rows.
    let tbl: Vec<&str> = table_rows(&t).iter().map(|n| n.label.as_str()).collect();
    assert!(tbl.contains(&"=P01  Power") && tbl.contains(&"+CAB1"), "{tbl:?}");
    // Nested layout space under +CAB1, nested section + inheriting page under =P01, and unassigned location page.
    assert!(
        t.nodes
            .iter()
            .any(|n| n.role == NavRole::LayoutSpace && n.label.contains("Main"))
    );
    assert!(
        t.nodes
            .iter()
            .any(|n| n.role == NavRole::Section && n.records == [sec_id.as_uuid()])
    );
    assert!(t.nodes.iter().any(|n| n.role == NavRole::Page
        && n.records == [page_id.as_uuid()]
        && n.badges.contains(&"inherited".to_owned())));
    assert!(t.nodes.iter().any(|n| n.key.contains("unassigned:location")));
    // Secondary aspects hidden by default, shown when show_all_aspects=true.
    assert!(!t.nodes.iter().any(|n| n.key == "aspect:document_kind"));
    let full = s.structure_navigator_texts(true).render(ew_api::Text::english);
    assert!(full.nodes.iter().any(|n| n.key == "aspect:document_kind"));

    // Page property sheet shows inherited section structure with SourceLink to section.
    let sheet = s.property_sheet(&[page_id.as_uuid()]);
    let fn_row = sheet
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .find(|r| r.key == "page/structure.function")
        .expect("page/structure.function row");
    assert!(matches!(
        fn_row.provenance,
        ew_api::output::Provenance::Inherited { .. }
    ));
    assert!(
        matches!(fn_row.source, Some(ew_api::output::SourceLink::Record { id, .. }) if id == sec_id.as_uuid())
    );
}

/// The Project structure panel is the one tree of the structure: its node rows stand in the one order (functions before
/// locations, each by `order`, so +FIELD moved first leads its aspect); a section's pages without a node nest under it
/// in Unassigned; an aspect without nodes has no Unassigned group.
#[test]
fn the_structure_panel_lists_the_nodes_in_the_one_order_and_nests_unassigned_pages() {
    let mut p = common::structure_project(4531, None);
    common::run_cmd(
        &mut p.s,
        "structure.move_node",
        serde_json::json!({"node": p.nodes["+FIELD"].to_string(), "parent": null, "order": 0}),
    );
    let page = common::made(&common::run_cmd(
        &mut p.s,
        "page.create",
        serde_json::json!({"section": p.sections[1].to_string(), "number": 4201}),
    ));
    let t = p.s.navigator_table(NavKind::Structure);
    assert_tree_contract(&t);
    let rows: Vec<Uuid> = t
        .nodes
        .iter()
        .filter(|n| n.role == NavRole::StructureNode && n.table_row)
        .filter_map(|n| n.records.first().copied())
        .collect();
    let order: Vec<Uuid> = ew_derive::structure_order(&p.s.query())
        .into_iter()
        .map(|(n, _)| n.as_uuid())
        .collect();
    assert_eq!(rows, order);
    let designations: Vec<&str> = ["=PUMP1", "=PUMP2", "+FIELD", "+CAB1", "+CAB2"].to_vec();
    assert_eq!(
        rows,
        designations.iter().map(|d| p.nodes[d]).collect::<Vec<_>>(),
        "{designations:?}"
    );
    // Page 4201 of section 42 (which gives no function) under its section in Unassigned (=).
    let at = |i: Option<u32>| i.and_then(|i| t.nodes.get(i as usize));
    let row = t
        .nodes
        .iter()
        .find(|n| n.role == NavRole::Page && n.records == [page] && n.key.contains("unassigned:function"))
        .expect("4201 under Unassigned (=)");
    let section = at(row.parent).expect("its parent");
    assert_eq!(section.records, [p.sections[1]], "under its section");
    assert!(at(section.parent).is_some_and(|b| b.key.ends_with("unassigned:function")));

    let s = common::new_project(4532);
    let t = s.navigator_table(NavKind::Structure);
    assert!(
        !t.nodes.iter().any(|n| n.key.contains("unassigned:")),
        "no Unassigned group without nodes"
    );
}
