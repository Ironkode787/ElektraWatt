// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The navigators on the sample: the
//! Pages lines byte-equal to the as-built text, the filter as a superset of the as-built Pages filter, the Devices
//! navigator with selection synchronisation both ways and the chip line, multi-selection and reorder of pages with the
//! card, the New page pre-fill, the describe window and the transcript's `focus` values.

use crate::common::{self, Tmp, done, failed, lines_with, nav_rows, row_key, state};

use std::path::Path;

use ew_viewmodel::navigator::{NavMode, PageNavigator, RowKind};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

const EXPECTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/expected");

/// A headless shell with a copy of the sample open (read-only unless `writable`).
fn open(tmp: &Tmp, writable: bool) -> ShellModel {
    let dir = tmp.sample_copy();
    if !dir.exists() {
        common::copy_dir(Path::new(common::SAMPLE), &dir);
    }
    let mut shell = tmp.empty_shell(Mode::Headless);
    done(
        &mut shell,
        "file.open",
        json!({"dir": dir.to_string_lossy(), "read_only": !writable}),
    );
    shell
}

/// The Pages navigator's lines of the describe text: its header and its row lines.
fn pages_lines(shell: &ShellModel) -> String {
    let d = shell.describe();
    let mut out = Vec::new();
    let mut inside = false;
    for l in d.lines() {
        if l.starts_with("navigator \"Pages\"") {
            inside = true;
        } else if inside && !l.starts_with("  row ") {
            break;
        }
        if inside {
            out.push(l);
        }
    }
    out.join("\n")
}

/// The lines of `state` that `base` does not hold (`+ `), then the lines of `base` that `state` does not hold
/// (`- `), each in its own order: what an operation changed in a view whose order it keeps.
fn changed(base: &str, state: &str) -> String {
    let mut out: Vec<String> = state
        .lines()
        .filter(|l| !base.lines().any(|b| b == *l))
        .map(|l| format!("+ {l}"))
        .collect();
    out.extend(
        base.lines()
            .filter(|l| !state.lines().any(|s| s == *l))
            .map(|l| format!("- {l}")),
    );
    out.join("\n")
}

/// The folios of the page rows of a flat view's lines, in their order.
fn folios(lines: &str) -> String {
    let folios: Vec<&str> = lines
        .lines()
        .filter_map(|l| l.split_once(" page \"")?.1.split_once('"').map(|(f, _)| f))
        .collect();
    format!("folios {}", folios.join(" "))
}

/// NV10: the Pages lines are byte-equal to the as-built text in the views and states a recording reaches: the
/// section view whole; of a collapsed section, the filter's rows, the flat view, the type order and a moved cursor,
/// what each changes (the lines a collapse or a cursor changes, the filter's and the flat view's lines, the type
/// order's folios).
#[test]
fn the_pages_lines_are_the_as_built_lines() {
    let tmp = Tmp::new("navigators");
    let mut shell = open(&tmp, false);
    let mut text = String::new();
    let mut take = |what: &str, lines: String| {
        text.push_str(&format!("## {what}\n{lines}\n"));
    };
    let section = pages_lines(&shell);
    take("section view", section.clone());
    done(&mut shell, "pages.toggle", json!({"key": "s:1"}));
    take("section 1 collapsed", changed(&section, &pages_lines(&shell)));
    done(&mut shell, "pages.toggle", json!({"key": "s:1"}));
    done(&mut shell, "pages.filter", json!({"text": "supply"}));
    take("filter supply", pages_lines(&shell));
    done(&mut shell, "pages.filter", json!({"text": ""}));
    done(&mut shell, "pages.mode", json!({"mode": "flat"}));
    let flat = pages_lines(&shell);
    take("flat view", flat.clone());
    done(&mut shell, "pages.sort", json!({"by": "type"}));
    let by_type = pages_lines(&shell);
    assert_eq!(
        changed(&flat, &by_type).lines().count(),
        2,
        "the type order changes the header only"
    );
    take("flat view by type", folios(&by_type));
    done(&mut shell, "pages.sort", json!({"by": "folio"}));
    done(&mut shell, "pages.mode", json!({"mode": "section"}));
    done(&mut shell, "page.goto", json!({"folio": "103"}));
    done(&mut shell, "pages.row", json!({"step": 1}));
    take(
        "103 shown, cursor moved down",
        changed(&section, &pages_lines(&shell)),
    );
    let path = Path::new(EXPECTED).join("navigator_pages.txt");
    if ew_testdir::bless() {
        std::fs::write(&path, &text).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
    assert_eq!(text, expected);
}

/// The key of the Pages row of folio `folio` in the current view.
fn page_key(shell: &ShellModel, folio: &str) -> String {
    let rows = shell.page_rows();
    shell
        .navigator_rows()
        .into_iter()
        .find(|r| matches!(r.kind, RowKind::Page(i) if rows[i].folio == folio))
        .map(|r| r.key)
        .unwrap_or_else(|| panic!("no Pages row {folio}"))
}

/// The folios of the pages of section 1 in page order.
fn section1(shell: &ShellModel) -> Vec<String> {
    shell
        .page_rows()
        .iter()
        .filter(|r| r.section.as_ref().is_some_and(|(n, _)| *n == 1) && !r.generated)
        .map(|r| format!("{} {}", r.folio, r.title))
        .collect()
}

/// NV3: the Pages filter keeps every as-built match (a folio or title substring, case-folded) for every folio and
/// title substring of the sample, and the ancestors of a match stay shown and expanded.
#[test]
fn the_pages_filter_is_a_superset_of_the_as_built_filter() {
    let tmp = Tmp::new("navigators");
    let shell = open(&tmp, false);
    let rows = shell.page_rows().to_vec();
    let mut queries = std::collections::BTreeSet::new();
    for r in &rows {
        for text in [&r.folio, &r.title] {
            let chars: Vec<char> = text.chars().collect();
            for a in 0..chars.len() {
                for b in a + 1..=chars.len() {
                    queries.insert(chars[a..b].iter().collect::<String>());
                }
            }
        }
    }
    let mut nav = PageNavigator::new();
    nav.mode = NavMode::Flat;
    for q in &queries {
        if q.trim().is_empty() {
            continue;
        }
        nav.filter = q.clone();
        let shown: Vec<usize> = nav
            .visible(&rows)
            .iter()
            .filter_map(|r| match r.kind {
                RowKind::Page(i) => Some(i),
                RowKind::Node { .. } => None,
            })
            .collect();
        let f = q.to_lowercase();
        for (i, r) in rows.iter().enumerate() {
            if r.folio.to_lowercase().contains(&f) || r.title.to_lowercase().contains(&f) {
                assert!(shown.contains(&i), "filter {q:?} lost page {}", r.folio);
            }
        }
    }
    // In the section view a match keeps its section, expanded even when it was collapsed.
    nav.mode = NavMode::Section;
    nav.filter = "control".into();
    nav.toggle("s:1");
    let v = nav.visible(&rows);
    assert_eq!(v[0].key, "s:1");
    assert!(v[0].expanded);
    assert!(
        v.iter()
            .any(|r| matches!(r.kind, RowKind::Page(i) if rows[i].folio == "102"))
    );
}

/// NV10 and NV11's model half: the Devices navigator prints a header with its kind, view, sort,
/// filter, row count and window, and at most 50 rows around the cursor; the `focus` member is `navigator.devices`;
/// opening it and a new revision make one table call, filtering, sorting, the view, moving and marking none, and a
/// closed navigator none.
#[test]
fn the_devices_navigator_describes_a_window_and_counts_its_table_calls() {
    let tmp = Tmp::new("navigators");
    let mut shell = open(&tmp, true);
    let calls = shell.session_calls().navigator_table;
    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    assert_eq!(
        shell.session_calls().navigator_table,
        calls + 1,
        "one table on opening"
    );
    assert_eq!(state(&shell)["focus"], "navigator.devices");
    assert!(shell.describe().contains("\nfocus navigator kind devices\n"));
    let n = shell.shown_rows(NavKind::Devices).len();
    assert!(n > 50, "the sample has {n} rows in the Devices tree");
    assert_eq!(
        lines_with(&shell, "navigator \"Devices\""),
        [format!(
            "navigator \"Devices\" kind devices view tree sort \"Tag\" ascending filter \"\" rows {n} showing 1 to 50"
        )]
    );
    // A function row names the function's kind in words, never its FnDef key.
    let functions: Vec<String> = shell
        .nav(NavKind::Devices)
        .and_then(|n| n.table())
        .expect("the table")
        .nodes
        .iter()
        .filter(|n| n.role == NavRole::Function && n.key.contains("function:") && !n.label.starts_with('='))
        .map(|n| n.label.clone())
        .collect();
    assert!(!functions.is_empty());
    assert!(
        functions.iter().all(|l| !l.starts_with("ew.fn.")),
        "{functions:?}"
    );
    let lines = nav_rows(&shell, "Devices");
    assert_eq!(lines.len(), 50);
    assert!(
        lines[0].starts_with("  row level 1 function \"(none)\" expanded"),
        "{}",
        lines[0]
    );
    assert!(lines[0].ends_with(" cursor"));
    // The window follows the cursor: at the last row it shows the last 50.
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "devices", "to": "last"}),
    );
    let header = lines_with(&shell, "navigator \"Devices\"");
    assert!(
        header[0].ends_with(&format!("rows {n} showing {} to {n}", n - 49)),
        "{}",
        header[0]
    );
    assert!(nav_rows(&shell, "Devices").last().unwrap().ends_with(" cursor"));
    // A row line: level, role, label, badges, expansion, mark, cursor.
    let k = row_key(&shell, NavKind::Devices, NavRole::Device, "-201K1-Q1");
    done(&mut shell, "navigator.row", json!({"kind": "devices", "key": k}));
    let line = nav_rows(&shell, "Devices")
        .into_iter()
        .find(|l| l.contains("device \"-201K1-Q1\""))
        .unwrap();
    // -201K1-Q1 is a child device of -201K1 (level 3), so its row is at level 4.
    assert_eq!(line, "  row level 4 device \"-201K1-Q1\" expanded cursor");
    // Filter, sort, view, expansion, cursor, marks and type-ahead: no table call.
    let calls = shell.session_calls().navigator_table;
    done(
        &mut shell,
        "navigator.toggle",
        json!({"kind": "devices", "key": k}),
    );
    done(&mut shell, "navigator.mark", json!({"kind": "devices", "key": k}));
    done(
        &mut shell,
        "navigator.jump",
        json!({"kind": "devices", "prefix": "-1"}),
    );
    done(
        &mut shell,
        "navigator.filter",
        json!({"kind": "devices", "text": "201k"}),
    );
    done(
        &mut shell,
        "navigator.sort",
        json!({"kind": "devices", "by": "label", "descending": true}),
    );
    done(
        &mut shell,
        "navigator.view",
        json!({"kind": "devices", "view": "flat"}),
    );
    assert_eq!(shell.session_calls().navigator_table, calls);
    let header = lines_with(&shell, "navigator \"Devices\"");
    assert!(
        header[0].starts_with(
            "navigator \"Devices\" kind devices view flat sort \"Tag\" descending filter \"201k\""
        ),
        "{}",
        header[0]
    );
    // A new revision: one call; a closed navigator: none.
    done(
        &mut shell,
        "pages.reorder",
        json!({"pages": ["104"], "before": "103"}),
    );
    done(&mut shell, "navigator.apply", json!({}));
    assert_eq!(shell.session_calls().navigator_table, calls + 1);
    done(
        &mut shell,
        "navigator.show",
        json!({"kind": "devices", "on": false}),
    );
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(shell.session_calls().navigator_table, calls + 1);
    assert!(lines_with(&shell, "navigator \"Devices\"").is_empty());
    // Unknown kinds, keys and views refuse with the valid values.
    let m = failed(
        &mut shell,
        "navigator.view",
        json!({"kind": "wires", "view": "tree"}),
    );
    assert!(m.contains("pages, devices, connections"), "{m}");
    let m = failed(
        &mut shell,
        "navigator.view",
        json!({"kind": "devices", "view": "tree"}),
    );
    assert!(m.contains("not open"), "{m}");
    shell.shutdown();
}

/// FR-UI-007: with folio 102 shown, marking -104A1 in Devices selects nothing on 102 but
/// the device's record (the property grid shows -104A1) and shows the chips 104-B13 and 105-C2; Enter opens
/// 104 with its representation selected (one back-history entry); a selection made elsewhere marks and reveals its
/// row, the focus stays where it is, and no change is applied twice.
#[test]
fn devices_and_the_canvas_keep_the_selection_in_step() {
    let tmp = Tmp::new("navigators");
    let mut shell = open(&tmp, false);
    done(&mut shell, "page.goto", json!({"folio": "102"}));
    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    let k = row_key(&shell, NavKind::Devices, NavRole::Device, "-104A1");
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "devices", "keys": [k]}),
    );
    assert_eq!(shell.current_folio(), Some("102"), "the page is never switched");
    let device = shell
        .nav(NavKind::Devices)
        .unwrap()
        .node_of(&k)
        .unwrap()
        .1
        .records[0];
    assert_eq!(
        shell.selection().items.iter().map(|e| e.0).collect::<Vec<_>>(),
        [device],
        "nothing of -104A1 is drawn on 102: the selection is its record"
    );
    let chips: Vec<String> = shell.chips().iter().map(|c| c.text()).collect();
    assert_eq!(chips, ["104-B13", "105-C2"]);
    assert!(
        shell
            .describe()
            .contains("\n  elsewhere \"104-B13\" \"105-C2\"\n"),
        "the canvas section's chip line"
    );
    assert_eq!(state(&shell)["properties"]["title"], "-104A1");
    let generation = shell.selection().generation;
    // Enter opens 103 with the representation selected, as a jump.
    let back = state(&shell)["tabs"]["groups"][0][0]["back"].as_u64().unwrap();
    done(&mut shell, "navigator.open", json!({"kind": "devices", "key": k}));
    assert_eq!(shell.current_folio(), Some("104"));
    assert_eq!(
        state(&shell)["tabs"]["groups"][0][0]["back"].as_u64().unwrap(),
        back + 1
    );
    let on201 = shell.selection().items.clone();
    assert_eq!(on201.len(), 1);
    assert!(shell.chips().is_empty(), "a page switch clears the chips");
    assert!(shell.selection().generation > generation);
    // A selection made elsewhere (a canvas click, here `select.set`) marks and reveals the representation's row.
    done(
        &mut shell,
        "navigator.toggle",
        json!({"kind": "devices", "key": k}),
    );
    let port_row = row_key(&shell, NavKind::Devices, NavRole::Representation, "105-C2");
    // The row's representation record (the PROFIBUS port's on folio 105), among the row's records.
    let (session, _) = ew_api::Session::open_read_only(Path::new(common::SAMPLE), "test").unwrap();
    let reps: Vec<_> = session
        .page_tables("105")
        .unwrap()
        .reps
        .iter()
        .map(|r| r.id)
        .collect();
    let rep_id = *shell
        .nav(NavKind::Devices)
        .unwrap()
        .node_of(&port_row)
        .unwrap()
        .1
        .records
        .iter()
        .find(|r| reps.contains(r))
        .expect("the representation's record");
    done(&mut shell, "ui.focus", json!({"area": "canvas"}));
    done(&mut shell, "select.set", json!({"ids": [rep_id.to_string()]}));
    let nav = shell.nav(NavKind::Devices).unwrap();
    // The bus symbol draws both of the controller's ports: its row under each port function is marked.
    let marked: Vec<String> = nav.marked().iter().cloned().collect();
    assert!(
        marked.contains(&port_row)
            && marked
                .iter()
                .all(|k| k.ends_with(&format!("representation:{rep_id}"))),
        "{marked:?}"
    );
    assert_eq!(
        shell.nav_cursor(NavKind::Devices).as_deref(),
        Some(port_row.as_str())
    );
    assert!(
        shell
            .shown_rows(NavKind::Devices)
            .iter()
            .any(|r| r.key == port_row),
        "the collapsed device was expanded to reveal the row"
    );
    assert_eq!(state(&shell)["focus"], "canvas", "the focus stays on the canvas");
    // The generation guard: the next dispatch applies nothing again (the selection stays as it is).
    let g = shell.selection().generation;
    done(&mut shell, "ui.describe", json!({}));
    assert_eq!(shell.selection().generation, g);
    assert_eq!(shell.nav(NavKind::Devices).unwrap().marked().len(), marked.len());
    shell.shutdown();
}

/// NV7 (FR-PAG-024's rest): Shift+Down marks 103 and 106; `pages.reorder` of 106 before 103 opens the
/// card "106 → 103, 103 → 106" with its tag and cross-reference counts; Apply commits one `page.reorder`, one undo
/// step; a generated page refuses; Alt+Up on 106 opens the same card.
#[test]
fn pages_are_marked_and_reordered_through_one_previewed_command() {
    let tmp = Tmp::new("navigators");
    let mut shell = open(&tmp, true);
    let before = section1(&shell);
    let k103 = page_key(&shell, "103");
    done(&mut shell, "pages.row", json!({ "key": k103 }));
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "pages", "step": 1, "extend": true}),
    );
    let marked: Vec<String> = shell.navigator().marked().iter().cloned().collect();
    let mut want = vec![page_key(&shell, "103"), page_key(&shell, "104")];
    want.sort();
    assert_eq!(marked, want, "Shift+Down marks both");
    assert_eq!(shell.selection().items.len(), 2, "the selection is the two pages");
    let lines = lines_with(&shell, "  row level 2 page \"10");
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("  row level 2 page \"103\"") && l.contains(" selected"))
    );
    // A generated page refuses.
    let m = failed(
        &mut shell,
        "pages.reorder",
        json!({"pages": ["2"], "before": "1"}),
    );
    assert_eq!(
        m,
        "The number of a report page comes from its report block. Change First page in the properties of the block."
    );
    // The drag of 106 before 103: the card.
    done(
        &mut shell,
        "pages.reorder",
        json!({"pages": ["104"], "before": "103"}),
    );
    let card = state(&shell)["card"].clone();
    assert_eq!(card["command"], "page.reorder");
    assert_eq!(card["origin"], "reorder");
    assert_eq!(card["changes"], 2);
    let line = lines_with(&shell, "card ready \"page.reorder\"");
    assert_eq!(line.len(), 1);
    assert!(
        line[0].ends_with(" reorder \"104 → 103\" \"103 → 104\""),
        "{}",
        line[0]
    );
    assert_eq!(section1(&shell), before, "nothing changes before Apply");
    let undo_before = shell.can_undo();
    assert!(!undo_before);
    done(&mut shell, "navigator.apply", json!({}));
    assert!(state(&shell)["card"].is_null());
    let after = section1(&shell);
    let titles = |v: &[String]| {
        v.iter()
            .map(|s| s.split_once(' ').unwrap().1.to_owned())
            .collect::<Vec<_>>()
    };
    let folios = |v: &[String]| {
        v.iter()
            .map(|s| s.split_once(' ').unwrap().0.to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(folios(&after), folios(&before), "the folio keys stay in place");
    let (b, a) = (titles(&before), titles(&after));
    let i = folios(&before).iter().position(|f| f == "103").unwrap();
    assert_eq!(
        (a[i].clone(), a[i + 1].clone()),
        (b[i + 1].clone(), b[i].clone()),
        "103 and 104 swapped"
    );
    // One undo step restores every folio.
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(section1(&shell), before);
    assert!(!shell.can_undo());
    // Alt+Up on 106 gives the same card.
    let k104 = page_key(&shell, "104");
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "pages", "keys": [k104]}),
    );
    done(&mut shell, "pages.move_up", json!({}));
    let line = lines_with(&shell, "card ready \"page.reorder\"");
    assert!(
        line[0].ends_with(" reorder \"104 → 103\" \"103 → 104\""),
        "{}",
        line[0]
    );
    done(&mut shell, "preview.cancel", json!({}));
    shell.shutdown();
}

/// NV8: Page ▸ New page proposes the next free folio after the open page inside its section (a generated page's too)
/// and the section of the marked section node, else of the current page. With a section node marked that the
/// current page is not in, the folio is that section's next free one (a page for a section just made; the folio after the current page lies
/// outside the marked section's range).
#[test]
fn new_page_proposes_the_next_free_folio_and_the_section() {
    let tmp = Tmp::new("navigators");
    let mut shell = open(&tmp, false);
    done(&mut shell, "page.goto", json!({"folio": "103"}));
    assert_eq!(
        shell.new_page_proposal(None, None),
        ("106".to_owned(), "1".to_owned())
    );
    done(&mut shell, "page.goto", json!({"folio": "1"}));
    // 2 (and 2.1) is the generated table of contents, 3 the wire colour and size table.
    assert_eq!(shell.new_page_proposal(None, None).0, "4");
    done(&mut shell, "page.goto", json!({"folio": "3"}));
    assert_eq!(
        shell.new_page_proposal(None, None).0,
        "4",
        "after a generated page too"
    );
    done(&mut shell, "page.goto", json!({"folio": "103"}));
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "pages", "keys": ["s:2"]}),
    );
    let (folio, section) = shell.new_page_proposal(None, None);
    assert_eq!(section, "2");
    let folio: u32 = folio.parse().unwrap();
    assert!((200..300).contains(&folio), "a folio of section 2: {folio}");
    assert!(
        !shell.page_labels().iter().any(|l| *l == folio.to_string()),
        "a free one"
    );
    shell.shutdown();
}

/// NV10: every navigator opens from View ▸ Navigators.
#[test]
fn every_navigator_opens() {
    let tmp = Tmp::new("navigators");
    let mut shell = open(&tmp, true);
    for k in NavKind::ALL {
        done(&mut shell, "navigator.show", json!({"kind": k.word()}));
        assert!(shell.navigator_open(k), "{}", k.word());
    }
    let menu: Vec<String> = shell
        .describe()
        .lines()
        .filter(|l| l.contains("navigator.show"))
        .map(str::to_owned)
        .collect();
    // One item per navigator kind; the message panel has its own item, View ▸ Messages.
    let kinds = NavKind::ALL.iter().filter(|k| **k != NavKind::Messages).count();
    assert_eq!(menu.len(), kinds, "{menu:?}");
    assert!(menu.iter().all(|l| l.contains("(checked)")), "{menu:?}");
    shell.shutdown();
}

/// NV4 (NFR-PERF-15, structural; §11): a synthetic table of 10,000 nodes built in the test (no `Session`): the tree and
/// the flat list, a filter keystroke and a descending sort give the right rows. Timings are not measured (owner's
/// rule), so the 100,000 nodes of NFR-PERF-15 are not needed here: the rows do not depend on the size.
#[test]
fn ten_thousand_nodes_flatten_filter_and_sort() {
    use ew_api::output::{NavColumn, NavNode, NavTable, nav_natural_key, nav_tokens};
    use ew_viewmodel::navigators::{NavView, Query, SortBy, VisRow, visible_rows};
    let node = |key: String, parent: Option<u32>, role: NavRole, label: String| {
        let mut tokens = nav_tokens(&label);
        tokens.sort();
        tokens.dedup();
        NavNode {
            natural: vec![nav_natural_key(&label)],
            key,
            parent,
            role,
            label,
            badges: Vec::new(),
            records: Vec::new(),
            kinds: Vec::new(),
            define_at: None,
            links: Vec::new(),
            meta: None,
            drawables: Vec::new(),
            open: None,
            cells: Vec::new(),
            table_row: role == NavRole::Device,
            tokens,
            facets: Vec::new(),
        }
    };
    // 100 groups of 99 devices: 10,000 nodes; the devices in reverse natural order within a group.
    let mut nodes = Vec::with_capacity(10_000);
    for g in 0..100u32 {
        let gi = u32::try_from(nodes.len()).unwrap();
        nodes.push(node(
            format!("function:=G{g}"),
            None,
            NavRole::Function,
            format!("=G{g}"),
        ));
        for d in (0..99u32).rev() {
            nodes.push(node(
                format!("function:=G{g}/device:{g}-{d}"),
                Some(gi),
                NavRole::Device,
                format!("-{g}K{d}"),
            ));
        }
    }
    assert_eq!(nodes.len(), 10_000);
    let table = NavTable {
        kind: NavKind::Devices,
        rev: 1,
        columns: Vec::<NavColumn>::new(),
        nodes,
        index: std::collections::BTreeMap::new(),
    };
    let none = std::collections::BTreeSet::new();
    let label = |r: &VisRow| table.nodes[r.node as usize].label.clone();
    let tree = visible_rows(
        &table,
        NavView::Tree,
        &SortBy::Label,
        false,
        &Query::default(),
        &none,
    );
    assert_eq!(tree.len(), 10_000);
    // Natural order: =G2 before =G10, -0K2 before -0K10.
    assert_eq!(label(&tree[0]), "=G0");
    assert_eq!(label(&tree[1]), "-0K0");
    assert_eq!(label(&tree[3]), "-0K2");
    assert_eq!(label(&tree[100]), "=G1");
    assert_eq!(label(&tree[200]), "=G2");
    // A filter keystroke: `-99k45` (tokens `99`, `k`, `45`, each a prefix of a node token) keeps -99K45 under =G99; tokens
    // match in any order, and no -45K99 exists (devices count to 98).
    let hit = visible_rows(
        &table,
        NavView::Tree,
        &SortBy::Label,
        false,
        &Query::parse("-99k45"),
        &none,
    );
    let labels: Vec<String> = hit.iter().map(label).collect();
    assert_eq!(labels, ["=G99", "-99K45"]);
    // One keystroke more on a shorter query: `-12k4` keeps -12K4 and -12K40 to -12K49 under =G12, and the groups whose
    // number starts with 4 that have a device starting with 12 (=G4: -4K12; =G40 to =G49: -4nK12): the tokens are
    // matched in any order.
    let hit = visible_rows(
        &table,
        NavView::Tree,
        &SortBy::Label,
        false,
        &Query::parse("-12k4"),
        &none,
    );
    let labels: Vec<String> = hit.iter().map(label).collect();
    assert_eq!(labels[0], "=G4");
    assert!(labels.contains(&"-12K49".to_owned()));
    assert!(labels.contains(&"-49K12".to_owned()));
    // The flat list, sorted descending: 9,900 devices, the last group's last device first.
    let flat = visible_rows(
        &table,
        NavView::Flat,
        &SortBy::Label,
        true,
        &Query::default(),
        &none,
    );
    assert_eq!(flat.len(), 9_900);
    assert_eq!(label(&flat[0]), "-99K98");
    assert_eq!(label(&flat[9_899]), "-0K0");
}

/// A script's `step` near `i64::MAX` with the cursor past row 0 stops at the last row (no
/// overflow).
#[test]
fn a_huge_navigator_step_stops_at_the_last_row() {
    let tmp = Tmp::new("navigators");
    let mut shell = open(&tmp, false);
    let row = |s: &ShellModel| s.nav(NavKind::Devices).and_then(|n| n.cursor_key());
    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "devices", "to": "last"}),
    );
    let last = row(&shell);
    assert!(last.is_some());
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "devices", "to": "first"}),
    );
    done(&mut shell, "navigator.row", json!({"kind": "devices", "step": 1}));
    assert_ne!(row(&shell), last, "the cursor is on row 1");
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "devices", "step": i64::MAX}),
    );
    assert_eq!(row(&shell), last);
}

/// A contact no page draws yet: its Devices row has Place on canvas… with Insert, which floats it as the drag of the row
/// does, and a double click says so. One that is drawn has neither.
#[test]
fn an_undrawn_contact_is_placed_from_its_row() {
    let tmp = Tmp::new("place-on-canvas");
    let mut s = open(&tmp, true);
    done(&mut s, "page.goto", json!({"folio": "102"}));
    let def = {
        let sample = ew_api::Session::open_read_only(Path::new(common::SAMPLE), "test")
            .expect("the sample")
            .0;
        let q = sample.query();
        let contact = q
            .functions()
            .iter()
            .find(|(id, _)| q.idx().reps_of_function(*id).next().is_some());
        contact.expect("a drawn function").1.def.to_string()
    };
    done(
        &mut s,
        "command.run",
        json!({"cmd": "device.create", "params": {"letter": "Q", "counter": 990, "main_fndef": def}}),
    );
    done(&mut s, "navigator.show", json!({"kind": "devices"}));
    done(
        &mut s,
        "navigator.filter",
        json!({"kind": "devices", "text": "Q990"}),
    );
    let row = |s: &ShellModel, ours: bool| {
        let t = s
            .nav(NavKind::Devices)
            .and_then(|n| n.table())
            .expect("Devices")
            .clone();
        let of = |n: &ew_api::output::NavNode| {
            n.parent
                .is_some_and(|p| t.nodes[p as usize].label.contains("Q990"))
        };
        (t.nodes.iter())
            .find(|n| n.role == NavRole::Function && of(n) == ours && n.drawables.is_empty() == ours)
            .expect("a function's row")
            .clone()
    };
    let entry = |s: &ShellModel, node: &ew_api::output::NavNode| {
        let menu = ew_viewmodel::command_bar::navigator_row_menu(s, NavKind::Devices, node);
        menu.into_iter().find(|i| i.id == "place.pick")
    };
    let drawn = row(&s, false);
    assert!(entry(&s, &drawn).is_none(), "a drawn one is not placed again");
    let node = row(&s, true);
    let place = entry(&s, &node).expect("Place on canvas");
    assert_eq!(
        (place.label.as_str(), place.shortcut.as_str()),
        ("Place on canvas\u{2026}", "Insert")
    );
    assert!(place.enabled, "{:?}", place.reason);

    done(
        &mut s,
        "navigator.select",
        json!({"kind": "devices", "keys": [node.key]}),
    );
    done(
        &mut s,
        "ui.focus",
        json!({"area": "navigator", "kind": "devices"}),
    );
    assert_eq!(
        common::refused(
            &mut s,
            "navigator.open",
            json!({"kind": "devices", "key": node.key})
        ),
        "reason-nav-place-it"
    );
    let (action, params) = s.shortcut_action("strip.insert");
    assert_eq!((action, &params), ("place.pick", &place.params));
    done(&mut s, action, params);
    assert_eq!(s.tool().name(), "place");
    let at = common::grid_point(&s, (60, 40));
    common::click_at(&mut s, at);
    done(&mut s, "tool.select", json!({}));
    let t = s
        .nav(NavKind::Devices)
        .and_then(|n| n.table())
        .expect("Devices")
        .clone();
    let placed = t
        .nodes
        .iter()
        .find(|n| n.role == NavRole::Function && n.records == node.records);
    assert!(
        !placed.expect("its row").drawables.is_empty(),
        "the contact is drawn"
    );
}

/// The Pages list's filter finds a page by what its row shows (folio, title, badges) and by its type in words. A short
/// word narrows the list: a cell the list does not show, a date or a revision, finds nothing.
#[test]
fn the_pages_filter_finds_a_page_by_what_its_row_shows_and_by_its_type() {
    let tmp = Tmp::new("navigators-filter");
    let shell = open(&tmp, false);
    let rows = shell.page_rows().to_vec();
    let mut nav = PageNavigator::new();
    nav.mode = NavMode::Flat;
    let mut found = |typed: &str| -> Vec<usize> {
        nav.filter = typed.to_owned();
        nav.visible(&rows)
            .iter()
            .filter_map(|r| match r.kind {
                RowKind::Page(i) => Some(i),
                RowKind::Node { .. } => None,
            })
            .collect()
    };
    let multi = found("multi-line");
    assert!(!multi.is_empty());
    assert!(
        multi
            .iter()
            .all(|&i| rows[i].kind == ew_api::PageType::MultiLine)
    );
    // A badge of the row.
    let grid = found("2.65 mm");
    assert!(!grid.is_empty() && grid.len() < rows.len(), "{}", grid.len());
    for typed in ["4", "v", "no"] {
        let shown = found(typed);
        assert!(shown.len() < rows.len(), "filter {typed:?} finds every page");
    }
}

/// A Dutch window names QElectroTech's grid in the page list with the project's decimal mark, as the status bar does.
#[test]
fn the_grid_s_name_takes_the_project_s_decimal_mark_in_the_page_list_and_the_status_bar() {
    let tmp = Tmp::new("navigators-grid");
    let mut shell = open(&tmp, true);
    done(&mut shell, "view.language", json!({"value": "nl"}));
    for (separator, grid, other) in [("point", "2.65 mm", "2,65"), ("comma", "2,65 mm", "2.65")] {
        let languages = json!({"source": "en-GB", "decimal_separator": separator});
        done(
            &mut shell,
            "command.run",
            json!({"cmd": "project.settings.set", "params": {"member": "languages", "value": languages}}),
        );
        let text = shell.describe();
        assert!(text.contains(&format!("badge \"{grid}\"")), "{separator}");
        let status = (text.lines())
            .find(|l| l.starts_with("status bar:"))
            .expect("a status bar");
        assert!(status.contains(grid), "{separator}: {status}");
        let badge = format!("badge \"{other}");
        assert!(!text.contains(&badge), "{separator}");
    }
}
