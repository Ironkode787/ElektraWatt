// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The product findings of the first blind-drafter dry run (BD16), one regression test per fixed item. The
//! drafter drew folio 101 through the text interface only; each test repeats the step that went wrong there, on a
//! writable copy of the sample or on a new project, and asserts what the text now says or does.

use crate::common;

use common::{Tmp, at, click, done, failed, new_project, refused, state, tables, toast};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A headless shell with a writable copy of the sample on `folio`, at actual size.
fn sample(tmp: &Tmp, folio: &str) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Headless, true, folio);
    done(&mut s, "view.zoom_actual", json!({}));
    s
}

fn page_text(s: &mut ShellModel, folio: &str) -> String {
    done(s, "page.describe", json!({ "folio": folio }));
    s.take_page_text().expect("page.describe leaves its text")
}

/// `at X Y mm` of a line as a sheet point in nm.
fn at_of(line: &str) -> Option<(i64, i64)> {
    let words: Vec<&str> = line.split(' ').collect();
    let i = words.iter().rposition(|w| *w == "at")?;
    let mm = |w: &str| w.parse::<f64>().ok().map(|v| (v * 1e6).round() as i64);
    Some((mm(words.get(i + 1)?)?, mm(words.get(i + 2)?)?))
}

// ---------------------------------------------------------------------------------------------------------------
// Item 5: the page text's positions are the positions a click or the grid cursor reaches.

#[test]
fn page_text_positions_are_the_click_positions_of_the_connection_points() {
    let tmp = Tmp::new("ft485-5");
    let mut s = sample(&tmp, "101");
    let text = page_text(&mut s, "101");
    let page = std::sync::Arc::clone(s.canvas().unwrap().page());
    let mut checked = 0;
    for line in text.lines().filter(|l| l.starts_with("    cp ")) {
        let label = line.split('"').nth(1).unwrap();
        let p = at_of(line).unwrap();
        // The canvas's connection points are sheet points (what `canvas.press` and `cursor.set` take).
        assert!(
            page.cps.iter().any(|c| c.label == label
                && (c.at_nm.0 - p.0).abs() <= 500
                && (c.at_nm.1 - p.1).abs() <= 500),
            "{line}"
        );
        checked += 1;
    }
    assert!(checked > 30, "{checked}");
    // The grid cursor set to a printed position names that connection point.
    let line = text
        .lines()
        .find(|l| l.starts_with("    cp \"-101F1:2\""))
        .expect("-101F1:2");
    done(&mut s, "cursor.set", at(at_of(line).unwrap(), json!({})));
    assert_eq!(
        s.canvas().unwrap().cursor_cp().map(|c| c.label.as_str()),
        Some("-101F1:2")
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Item 4: a wire is picked from the text.

#[test]
fn a_wire_is_selected_by_its_printed_point_or_by_its_ends() {
    let tmp = Tmp::new("ft485-4");
    let mut s = sample(&tmp, "101");
    let text = page_text(&mut s, "101");
    let wires: Vec<String> = text
        .lines()
        .filter(|l| l.starts_with("  wire "))
        .map(str::to_owned)
        .collect();
    assert!(!wires.is_empty());
    // Folio 101's wires are routed (the sample's script routes them): none runs along another, so every line prints
    // a point that picks its wire alone, but for the short stub from a junction to the PE source, which lies under
    // the source's link (a press there follows the link).
    let pointless: Vec<&String> = wires.iter().filter(|l| at_of(l).is_none()).collect();
    assert!(
        pointless
            .iter()
            .all(|l| l.starts_with("  wire junction ") && l.contains("\"PE\"")),
        "{pointless:#?}"
    );
    let t = tables(&s);
    let ends_of = |id| {
        let c = t.connections.iter().find(|c| c.id == id).expect("a wire");
        let label = |e: &ew_api::output::TableEnd| match e {
            ew_api::output::TableEnd::Cp { function, idx } => t
                .cps
                .iter()
                .find(|x| x.function == *function && x.idx == *idx)
                .map(|x| format!("\"{}\"", x.label))
                .unwrap(),
            ew_api::output::TableEnd::Junction { .. } => "junction".to_owned(),
        };
        (label(&c.a), label(&c.b))
    };
    for line in &wires {
        // The ends as the line names them: two quoted labels or `junction <n>`.
        let head = line
            .split(" route ")
            .next()
            .unwrap()
            .trim_start_matches("  wire ");
        let (a, b) = head.split_once(" -> ").unwrap();
        // By the ends, either way round, quotes optional.
        for refs in [
            format!("wire:{a} -> {b}"),
            format!("wire:{} -> {}", b.trim_matches('"'), a.trim_matches('"')),
        ] {
            done(&mut s, "select.set", json!({ "refs": [refs] }));
            let picked = s.selection().items.clone();
            assert_eq!(picked.len(), 1, "{line}");
            let (x, y) = ends_of(picked[0].0);
            assert!(
                (a.starts_with("junction") || x == a || y == a)
                    && (b.starts_with("junction") || x == b || y == b),
                "{line}: {x} -> {y}"
            );
        }
        // By the printed point: a click with Select.
        if let Some(p) = at_of(line) {
            done(&mut s, "ui.dismiss", json!({}));
            done(&mut s, "tool.select", json!({}));
            click(&mut s, p, json!({}));
            let picked = s.selection().items.clone();
            assert_eq!(picked.len(), 1, "{line}");
            let (x, y) = ends_of(picked[0].0);
            assert!(
                (a.starts_with("junction") || x == a || y == a)
                    && (b.starts_with("junction") || x == b || y == b),
                "{line}: clicked {x} -> {y}"
            );
        }
    }
    // A wire is deleted from the text: select it by its ends, Delete.
    let n = tables(&s).connections.len();
    done(
        &mut s,
        "select.set",
        json!({"refs": ["wire:-X1011:L1/a -> -101Q1:1"]}),
    );
    done(&mut s, "edit.delete_selection", json!({}));
    assert_eq!(tables(&s).connections.len(), n - 1);
    // No such wire, and the wrong form, fail with the form in the message.
    let m = failed(
        &mut s,
        "select.set",
        json!({"refs": ["wire:-X1011:L1/a -> -101Q1:1"]}),
    );
    assert!(m.contains("wire:<end> -> <end>"), "{m}");
    failed(&mut s, "select.set", json!({"refs": ["wire:-101Q1:1"]}));
}

// ---------------------------------------------------------------------------------------------------------------
// Item 7: a wire end on a wire names the wire.

#[test]
fn a_route_that_ends_on_a_wire_names_that_wire_by_its_ends() {
    let tmp = Tmp::new("ft485-7");
    let mut s = sample(&tmp, "101");
    let text = page_text(&mut s, "101");
    // The two wires of the drafter's mistake run side by side through one cell (`-X1011:L1/a`, `-X1011:L2/a` to
    // -101Q1).
    let line = text
        .lines()
        .find(|l| l.starts_with("  wire ") && l.contains("\"-X1011:L1/a\"") && l.contains("\"-101Q1:1\""))
        .expect("the wire");
    let p = at_of(line).unwrap();
    let ends: Vec<&str> = line.split('"').skip(1).step_by(2).take(2).collect();
    done(&mut s, "tool.wire", json!({}));
    done(&mut s, "cursor.set", at(p, json!({})));
    done(&mut s, "canvas.activate", json!({}));
    let route = describe_line(&s, "canvas route ").expect("routing from the wire");
    assert!(
        route.contains(&format!(" {} -> {}\"", ends[0], ends[1])),
        "{route} names {ends:?}"
    );
}

fn describe_line(s: &ShellModel, prefix: &str) -> Option<String> {
    s.describe()
        .lines()
        .find(|l| l.starts_with(prefix))
        .map(str::to_owned)
}

// ---------------------------------------------------------------------------------------------------------------
// Items 9 and 10: Delete on a selection by reference.

#[test]
fn delete_on_a_device_selected_by_tag_deletes_its_representations_on_the_page() {
    let tmp = Tmp::new("ft485-10");
    let mut s = sample(&tmp, "101");
    let before = tables(&s);
    let s51: Vec<_> = before
        .reps
        .iter()
        .filter(|r| {
            before
                .cps
                .iter()
                .any(|c| c.rep == r.id && c.label.starts_with("-101Q1:"))
        })
        .map(|r| r.id)
        .collect();
    assert_eq!(s51.len(), 1);
    done(&mut s, "select.set", json!({"refs": ["tag:-101Q1"]}));
    done(&mut s, "edit.delete_selection", json!({}));
    let after = tables(&s);
    assert_eq!(after.reps.len(), before.reps.len() - 1);
    assert!(!after.reps.iter().any(|r| r.id == s51[0]));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(tables(&s).reps.len(), before.reps.len());
    // A device drawn on another page only is refused here, never deleted there.
    done(&mut s, "select.set", json!({"refs": ["tag:-102F1"]}));
    assert_eq!(
        refused(&mut s, "edit.delete_selection", json!({})),
        "reason-not-on-page"
    );
}

/// Off a schematic page the strip scheme's example is left out of the toast.
#[test]
fn the_new_strip_toast_off_a_schematic_page_has_no_example() {
    let tmp = Tmp::new("ft893");
    let mut s = new_project(&tmp);
    done(
        &mut s,
        "page.new",
        json!({"folio": "201", "type": "overview", "title": "Overview"}),
    );
    assert_eq!(
        ew_viewmodel::ew_api::output::page_kind_name(&s.page_rows()[s.page_index()].kind),
        "overview"
    );
    done(&mut s, "strip.new", json!({"letter": "X"}));
    assert_eq!(
        toast(&s),
        "New terminal strip. It gets its tag when you place the first terminal. Use Draw ▸ Terminal… to place terminals."
    );
}

#[test]
fn an_unused_strip_is_listed_with_its_alias_and_deleted_by_delete() {
    let tmp = Tmp::new("ft485-9");
    let mut s = new_project(&tmp);
    done(&mut s, "strip.new", json!({"letter": "X"}));
    // Item 1: the toast says where the strip shows. Not its `-X??` tag; the tag it takes with its first
    // terminal on page 101, a fresh multi-line page, by the project's scheme `{page}{letter}{counter}`.
    assert_eq!(
        toast(&s),
        "New terminal strip. It gets its tag when you place the first terminal, for example -101X1. Use Draw ▸ Terminal… to place terminals."
    );
    // The terminal symbol opens the strip picker, whose row ends with the strip's alias.
    done(&mut s, "place.pick", json!({"symbol": "ew.iec.terminal@qet10"}));
    let text = s.describe();
    let row = text
        .lines()
        .find(|l| l.starts_with("  row strip "))
        .unwrap_or_else(|| panic!("{text}"));
    let alias = row
        .split(' ')
        .find(|w| w.starts_with('@'))
        .unwrap_or_else(|| panic!("{row}"))
        .to_owned();
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "select.set", json!({ "ids": [alias] }));
    let rev = s.revision();
    done(&mut s, "edit.delete_selection", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one delete");
    // No strip is left for a terminal.
    assert_eq!(
        refused(&mut s, "place.pick", json!({"symbol": "ew.iec.terminal@qet10"})),
        "reason-no-strip"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Item 8: the external reference by the text the page prints.

#[test]
fn ip_external_takes_the_printed_location_and_lists_the_labels_when_nothing_matches() {
    let tmp = Tmp::new("ft485-8");
    let mut s = new_project(&tmp);
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "+J-E-206"}),
    );
    assert_eq!(toast(&s), "Created location +J-E-206.");
    for c in ["L", "N", "PE"] {
        done(
            &mut s,
            "external_ref.new",
            json!({"location": "+J-E-206", "device": "JE-N1000-03", "connection": c}),
        );
    }
    assert!(
        toast(&s).starts_with("Created the external reference JE-N1000-03:PE."),
        "{}",
        toast(&s)
    );
    done(&mut s, "tool.ip", json!({}));
    // The drafter's spellings: the device alone matches no reference, and the message lists the labels.
    let m = failed(&mut s, "ip.external", json!({"external": "JE-N1000-03"}));
    assert!(m.contains("JE-N1000-03:L, JE-N1000-03:N, JE-N1000-03:PE"), "{m}");
    let m = failed(
        &mut s,
        "ip.external",
        json!({"external": "+J-E-206 / JE-N1000-03"}),
    );
    assert!(m.contains("External references in this project: "), "{m}");
    // The label, and the label after the printed location.
    done(&mut s, "ip.external", json!({"external": "JE-N1000-03:L"}));
    assert_eq!(state(&s)["canvas"]["ghost"]["external"], "JE-N1000-03:L");
    done(
        &mut s,
        "ip.external",
        json!({"external": "+J-E-206 / JE-N1000-03:PE"}),
    );
    assert_eq!(state(&s)["canvas"]["ghost"]["external"], "JE-N1000-03:PE");
    // A location that is not the reference's matches nothing.
    failed(
        &mut s,
        "ip.external",
        json!({"external": "+J-E-999 / JE-N1000-03:PE"}),
    );
}

/// With no external reference the message names the command by its menu path, never its
/// action ID, and its key only once the user binds one.
#[test]
fn no_external_reference_names_the_menu_path_and_a_bound_key() {
    let tmp = Tmp::new("ft1131");
    let mut s = new_project(&tmp);
    done(&mut s, "tool.ip", json!({}));
    assert_eq!(
        failed(&mut s, "ip.external", json!({"external": "X:L"})),
        "There is no external reference “X:L”. Enter one as device:connection, optionally after its location and \" / \" (+J-E-206 / JE-N1000-03:L). External references in this project: none (create one with Project ▸ Setup ▸ External reference…)."
    );
    done(&mut s, "help.shortcuts", json!({}));
    done(
        &mut s,
        "keymap.record",
        json!({"action": "external_ref.new", "keys": "Ctrl+Shift+F7"}),
    );
    done(&mut s, "ui.dismiss", json!({}));
    let key = ew_viewmodel::keymap::short_display("Ctrl+Shift+F7");
    assert_eq!(
        failed(&mut s, "ip.external", json!({"external": "X:L"})),
        format!(
            "There is no external reference “X:L”. Enter one as device:connection, optionally after its location and \
             \" / \" (+J-E-206 / JE-N1000-03:L). External references in this project: none (create one with Project ▸ Setup ▸ External \
             reference…, {key})."
        )
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Item 2: a frozen tag typed as it prints.

#[test]
fn the_frozen_tag_takes_the_tag_as_the_page_prints_it() {
    let tmp = Tmp::new("ft485-2");
    let mut s = sample(&tmp, "101");
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "device/tag.frozen", "value": "Q51"}),
    );
    assert!(
        page_text(&mut s, "101").contains("  rep \"Q51\" "),
        "no dash: the sign is hidden"
    );
    done(&mut s, "select.set", json!({"refs": ["tag:Q51"]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "device/tag.frozen", "value": "-Q52"}),
    );
    assert!(page_text(&mut s, "101").contains("  rep \"-Q52\" "));
    // The JSON string the drafter tried is the same text.
    done(&mut s, "select.set", json!({"refs": ["tag:-Q52"]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "device/tag.frozen", "value": "\"Q53\""}),
    );
    assert!(page_text(&mut s, "101").contains("  rep \"Q53\" "));
}

// ---------------------------------------------------------------------------------------------------------------
// Item 3: autoconnect says what it does.

#[test]
fn the_hint_offers_alt_and_the_toast_names_the_wires_a_placement_drew() {
    let tmp = Tmp::new("ft485-3");
    let mut s = sample(&tmp, "102");
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"}),
    );
    // Two contacts one above the other in the empty right half of 102, then a third between them: its CPs face both.
    let sn = s.canvas().unwrap().page().snapper.clone();
    let base = sn.sheet_to_page((200_000_000, 60_000_000));
    let (bx, by) = (sn.grid_index_of(base.0), sn.grid_index_of(base.1));
    let k = |x: i64, y: i64| sn.page_to_sheet((sn.page_of_index(bx + x), sn.page_of_index(by + y)));
    done(&mut s, "cursor.set", at(k(0, 0), json!({})));
    assert_eq!(
        state(&s)["status"][0],
        "Click or Enter to place. R, X, Y and V turn it. Esc ends."
    );
    done(&mut s, "canvas.activate", json!({}));
    let span = 4;
    done(&mut s, "cursor.set", at(k(0, 3 * span + 2), json!({})));
    done(&mut s, "canvas.activate_alt", json!({}));
    done(&mut s, "cursor.set", at(k(0, span + 1), json!({})));
    let hints = state(&s)["canvas"]["ghost"]["hints"].as_u64().unwrap();
    assert!(hints > 0, "{}", s.describe());
    assert!(
        state(&s)["status"][0]
            .as_str()
            .unwrap()
            .contains("Alt+Click or Ctrl+Enter places without them"),
        "{}",
        state(&s)["status"]
    );
    done(&mut s, "canvas.activate", json!({}));
    let t = toast(&s);
    assert!(t.starts_with("Placed -102K"), "{t}");
    assert!(t.contains(" and connected "), "{t}");
    assert!(t.contains(" to -102K"), "{t}");

    assert!(
        t.ends_with("Alt+Click or Ctrl+Enter places without connecting."),
        "{t}"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Item 11: the export says what it wrote.

#[test]
fn the_pdf_export_names_the_file_and_its_page_count() {
    let tmp = Tmp::new("ft485-11");
    let mut s = new_project(&tmp);
    let path = tmp.0.join("set.pdf");
    done(&mut s, "file.export_pdf", json!({"path": path.to_string_lossy()}));
    assert!(path.exists());
    let t = toast(&s);
    assert!(t.starts_with("Exported set.pdf: "), "{t}");
    assert!(t.contains(" pages, "), "{t}");
    // And the folder it is in.
    assert!(
        t.ends_with(&format!(", in {}.", tmp.0.display())),
        "the folder: {t}"
    );
}
