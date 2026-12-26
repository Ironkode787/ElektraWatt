// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminals of two levels from the window (doc 08 §6.3): Terminal…'s Levels 2 lays each block as two symbols that are
//! one terminal of one part, a number on each level, proposing the starter's two-level part; one Undo takes the row
//! back. And the Join chooser of a terminal lists the free terminals of its strip only, the nearest first.

use std::collections::BTreeSet;

use crate::common;

use common::{Tmp, done, tables};
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

fn new_project(tmp: &Tmp) -> ShellModel {
    tmp.new_project_in(Mode::Headless, &[])
}

/// Terminal… with `params`, then a click on an empty spot of the page.
fn place_row(s: &mut ShellModel, params: serde_json::Value) {
    done(s, "tool.place_terminal", params);
    let p = {
        let sn = &s.canvas().unwrap().page().snapper;
        sn.page_to_sheet((sn.page_of_index(10), sn.page_of_index(20)))
    };
    common::click(s, p, json!({"alt": true}));
}

/// The page's terminal symbols as (device, symbol), left to right.
fn terminal_symbols(s: &ShellModel) -> Vec<(String, String)> {
    let mut reps: Vec<_> = tables(s)
        .reps
        .iter()
        .filter(|r| r.terminal)
        .map(|r| {
            (
                r.pos,
                r.device.map(|d| d.to_string()).unwrap_or_default(),
                r.id.to_string(),
            )
        })
        .collect();
    reps.sort();
    reps.into_iter().map(|(_, d, r)| (d, r)).collect()
}

/// The labels of the page's connection points, sorted.
fn cp_labels(s: &ShellModel) -> Vec<String> {
    let mut v: Vec<String> = tables(s).cps.iter().map(|c| c.label.clone()).collect();
    v.sort();
    v
}

#[test]
fn levels_two_lays_each_block_as_one_terminal_with_a_number_on_each_level() {
    let tmp = Tmp::new("terminal-levels");
    let mut s = new_project(&tmp);
    place_row(&mut s, json!({"strip": "new", "levels": "2", "count": "3"}));
    let symbols = terminal_symbols(&s);
    assert_eq!(symbols.len(), 6, "two symbols a block: {symbols:?}");
    let devices: BTreeSet<&str> = symbols.iter().map(|(d, _)| d.as_str()).collect();
    assert_eq!(devices.len(), 3, "one terminal a block");
    // Each pair of symbols is one terminal, its levels numbered 1 and 2, 3 and 4, 5 and 6.
    for pair in symbols.chunks(2) {
        assert_eq!(pair[0].0, pair[1].0, "{symbols:?}");
    }
    let labels = cp_labels(&s);
    for n in 1..=6 {
        assert!(
            labels.iter().any(|l| l.ends_with(&format!(":{n}/a"))),
            "level number {n}: {labels:?}"
        );
    }
    // The block carries the starter's two-level part, once.
    done(&mut s, "select.set", json!({"ids": [symbols[0].1]}));
    let sheet = s.property_grid().sheet().expect("a sheet");
    let parts = match &find_row(sheet, "device/parts").expect("the Parts row").1.value {
        RowValue::One { text, .. } => text.clone(),
        other => format!("{other:?}"),
    };
    assert_eq!(parts, "EW-GEN-TRM-3 × 1");
    done(&mut s, "edit.undo", json!({}));
    assert!(terminal_symbols(&s).is_empty(), "one Undo takes the row back");
}

#[test]
fn the_join_chooser_lists_free_terminals_the_nearest_first() {
    let tmp = Tmp::new("terminal-join-free");
    let mut s = new_project(&tmp);
    place_row(&mut s, json!({"strip": "new", "count": "5"}));
    let symbols = terminal_symbols(&s);
    let tag = |s: &ShellModel, rep: &str| {
        tables(s)
            .cps
            .iter()
            .find(|c| c.rep.to_string() == rep)
            .map(|c| c.label.split('/').next().unwrap_or_default().to_owned())
            .expect("a label")
    };
    let (one, two, three) = (
        tag(&s, &symbols[0].1),
        tag(&s, &symbols[1].1),
        tag(&s, &symbols[2].1),
    );
    let four = tag(&s, &symbols[3].1);
    // 1 joins 2: 2 is a block of two levels now.
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "select.set", json!({"ids": [symbols[0].1]}));
    done(&mut s, "place.join", json!({}));
    let row = s
        .chooser()
        .expect("the chooser")
        .rows
        .iter()
        .position(|r| r.name == two)
        .expect("2 is offered to 1");
    done(&mut s, "chooser.choose", json!({"row": row}));
    // 3's chooser: 2 is no longer free; 4 is as near as 2 was and comes first.
    done(&mut s, "select.set", json!({"ids": [symbols[2].1]}));
    done(&mut s, "place.join", json!({}));
    let names: Vec<String> = s
        .chooser()
        .expect("the chooser")
        .rows
        .iter()
        .map(|r| r.name.clone())
        .collect();
    assert!(!names.contains(&two), "a block is not offered: {names:?}");
    assert!(!names.contains(&one), "1 is a level of 2 now: {names:?}");
    assert_eq!(names.first(), Some(&four), "the nearest first: {names:?}");
    assert!(!names.contains(&three), "not itself: {names:?}");
}

/// A row of terminals turned a quarter (R before the click) stands one under the other, each turned, as an upright row
/// stands side by side: never end to end along the sheet.
#[test]
fn a_turned_row_stands_one_under_the_other() {
    let tmp = Tmp::new("terminal-turned-row");
    let mut s = new_project(&tmp);
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "count": "3"}),
    );
    done(&mut s, "tool.rotate_cw", json!({}));
    let p = {
        let sn = &s.canvas().unwrap().page().snapper;
        sn.page_to_sheet((sn.page_of_index(10), sn.page_of_index(20)))
    };
    common::click(&mut s, p, json!({"alt": true}));
    let mut at: Vec<(i64, i64)> = tables(&s)
        .reps
        .iter()
        .filter(|r| r.terminal)
        .map(|r| r.pos)
        .collect();
    at.sort_by_key(|p| p.1);
    assert_eq!(at.len(), 3, "{at:?}");
    assert!(at.iter().all(|p| p.0 == at[0].0), "one under the other: {at:?}");
    assert!(at[0].1 < at[1].1 && at[1].1 < at[2].1, "{at:?}");
}

/// Terminal…'s Strip changes no other field: his own part chosen stays when another strip is chosen. A Levels the part
/// cannot be replaces it with the proposal and says so under Part.
#[test]
fn another_strip_keeps_the_part_and_a_levels_that_misfits_says_why_it_changes() {
    let tmp = Tmp::new("terminal-form-keeps");
    let mut s = tmp.new_project_in(Mode::Gui, &[]);
    place_row(&mut s, json!({"strip": "new", "count": "1"}));
    done(&mut s, "tool.select", json!({}));
    common::own_of(&mut s, "EW-GEN-TRM-1", "MY-TRM");
    done(&mut s, "tool.place_terminal", json!({}));
    let field = |s: &ShellModel, name: &str| {
        let form = common::form(s);
        let f = form.fields.iter().find(|f| f.name == name).expect(name).clone();
        let words = f
            .options
            .iter()
            .find(|(v, _)| *v == f.value)
            .map(|(_, w)| w.clone());
        (f.value, words.unwrap_or_default(), f.options)
    };
    let (strip, _, _) = field(&s, "strip");
    assert_ne!(strip, "new", "the page's strip is chosen");
    let (_, _, parts) = field(&s, "part");
    let mine = parts
        .iter()
        .find(|(_, w)| w.starts_with("MY-TRM"))
        .map(|(v, _)| v.clone())
        .expect("his own part is offered");
    s.set_form_field("part", &mine);
    s.set_form_field("strip", "new");
    assert_eq!(field(&s, "part").0, mine, "another strip keeps his part");
    assert!(s.form_note(&common::form(&s), "part").is_none());
    s.set_form_field("levels", "2");
    let (_, words, _) = field(&s, "part");
    assert!(words.starts_with("EW-GEN-TRM-3"), "a part of two levels: {words}");
    assert_eq!(
        s.form_note(&common::form(&s), "part").as_deref(),
        Some("MY-TRM does not have this kind and number of levels. EW-GEN-TRM-3 is now proposed under Part.")
    );
}

/// Swap sides on a terminal of his own of two levels (doc 08 §6.3): one of its symbols chosen, every level swaps in one
/// undo step, each wire staying where it is drawn and on its level; a selection of a terminal of one level and a
/// block swaps both. Before, a block was refused in words, its symbols each drawing one level.
#[test]
fn swap_sides_swaps_every_level_of_a_block() {
    let tmp = Tmp::new("terminal-levels-swap");
    let mut s = tmp.new_project_in(Mode::Gui, &[]);
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "MY-TRM-2L"),
        ("levels", "2"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "part": "MY-TRM-2L", "count": "2"}),
    );
    let at = |s: &ShellModel, k: (i64, i64)| {
        let sn = &s.canvas().unwrap().page().snapper;
        sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)))
    };
    let p = at(&s, (10, 20));
    common::click(&mut s, p, json!({"alt": true}));
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "levels": "1", "count": "1"}),
    );
    let p = at(&s, (10, 50));
    common::click(&mut s, p, json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    // The two blocks (two symbols each) and the terminal of one level, each by its first symbol.
    let symbols = terminal_symbols(&s);
    let of = |d: &str| symbols.iter().filter(|(x, _)| x == d).count();
    let blocks: Vec<&(String, String)> = symbols.iter().filter(|(d, _)| of(d) == 2).step_by(2).collect();
    let single = symbols
        .iter()
        .find(|(d, _)| of(d) == 1)
        .expect("the terminal of one level");
    assert_eq!(blocks.len(), 2, "two blocks: {symbols:?}");
    // Wires across the levels: the first block's level 1 to the second's level 2, its level 2 to the single terminal.
    let t = tables(&s);
    let clamp = |device: &str, level: u8| {
        t.cps
            .iter()
            .find(|c| {
                c.side.is_some()
                    && t.reps
                        .iter()
                        .any(|r| r.id == c.rep && r.device.is_some_and(|d| d.to_string() == device))
                    && (c.level == Some(level) || level == 0)
            })
            .unwrap_or_else(|| panic!("a clamp of level {level}"))
            .clone()
    };
    let (b1, b2) = (&blocks[0].0, &blocks[1].0);
    let page = t.page.to_string();
    for (a, b) in [(clamp(b1, 1), clamp(b2, 2)), (clamp(b1, 2), clamp(&single.0, 0))] {
        let cp = |p: &ew_viewmodel::ew_api::output::TableCp| json!({"cp": {"function": p.function.to_string(), "idx": p.idx}});
        done(
            &mut s,
            "command.run",
            json!({"cmd": "connection.draw", "params": {"page": page, "a": cp(&a), "b": cp(&b)}}),
        );
    }
    // A terminal's clamps as (point, level, side, wires), and the same with each side swapped.
    type Clamp = (
        (i64, i64),
        Option<u8>,
        Option<&'static str>,
        Vec<ew_viewmodel::ew_api::output::Uuid>,
    );
    let clamps = |s: &ShellModel, device: &str| -> Vec<Clamp> {
        let t = tables(s);
        let mut v: Vec<Clamp> = t
            .cps
            .iter()
            .filter(|c| {
                c.side.is_some()
                    && t.reps
                        .iter()
                        .any(|r| r.id == c.rep && r.device.is_some_and(|d| d.to_string() == device))
            })
            .map(|c| (c.at, c.level, c.side, c.connections.clone()))
            .collect();
        v.sort();
        v
    };
    let swapped = |v: &[Clamp]| -> Vec<Clamp> {
        v.iter()
            .map(|(at, level, side, wires)| {
                let other = side.map(|x| if x == "field" { "internal" } else { "field" });
                (*at, *level, other, wires.clone())
            })
            .collect()
    };
    let (before1, before2, before_single) = (clamps(&s, b1), clamps(&s, b2), clamps(&s, &single.0));
    assert!(
        before1.iter().filter(|c| !c.3.is_empty()).count() == 2,
        "a wire on each level: {before1:?}"
    );
    // One symbol of the first block chosen: both its levels swap, in one step.
    done(&mut s, "select.set", json!({"ids": [blocks[0].1]}));
    let rev = s.revision();
    done(&mut s, "terminal.swap_sides", json!({}));
    assert_eq!(s.revision(), rev.map(|r| r + 1), "one undo step");
    assert_eq!(
        clamps(&s, b1),
        swapped(&before1),
        "every level swapped, the wires where they were"
    );
    assert_eq!(clamps(&s, b2), before2, "the other block keeps its sides");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(clamps(&s, b1), before1);
    // The terminal of one level and the second block together.
    done(&mut s, "select.set", json!({"ids": [single.1, blocks[1].1]}));
    done(&mut s, "terminal.swap_sides", json!({}));
    assert_eq!(clamps(&s, b2), swapped(&before2));
    assert_eq!(clamps(&s, &single.0), swapped(&before_single));
    assert_eq!(clamps(&s, b1), before1);
}

/// The Wire tool's chip at a clamp of a wired terminal (doc 08 §6.3) counts the terminal's wires on every page: a block
/// of his own whose level 1 is wired on 101 and whose level 2 is moved to a page of its own shows the chip at level 2's
/// clamp there, as the block turns to no further wire. Before, the chip read the page's own wires and said nothing.
#[test]
fn the_wire_tool_s_chip_counts_a_block_s_wires_on_another_page() {
    let tmp = Tmp::new("terminal-levels-chip");
    let mut s = tmp.new_project_in(Mode::Gui, &[]);
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "MY-TRM-2C"),
        ("levels", "2"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "part": "MY-TRM-2C", "count": "1"}),
    );
    let at = |s: &ShellModel, k: (i64, i64)| {
        let sn = &s.canvas().unwrap().page().snapper;
        sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)))
    };
    let p = at(&s, (10, 20));
    common::click(&mut s, p, json!({"alt": true}));
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "levels": "1", "count": "1"}),
    );
    let p = at(&s, (10, 50));
    common::click(&mut s, p, json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    let symbols = terminal_symbols(&s);
    let of = |d: &str| symbols.iter().filter(|(x, _)| x == d).count();
    let block = symbols
        .iter()
        .find(|(d, _)| of(d) == 2)
        .expect("the block")
        .0
        .clone();
    let single = symbols
        .iter()
        .find(|(d, _)| of(d) == 1)
        .expect("the single")
        .0
        .clone();
    let t = tables(&s);
    let clamp = |t: &ew_viewmodel::ew_api::output::PageTables, device: &str, level: Option<u8>| {
        t.cps
            .iter()
            .find(|c| {
                c.side.is_some()
                    && (level.is_none() || c.level == level)
                    && t.reps
                        .iter()
                        .any(|r| r.id == c.rep && r.device.is_some_and(|d| d.to_string() == device))
            })
            .cloned()
            .unwrap_or_else(|| panic!("a clamp of {device} on level {level:?}"))
    };
    // Level 2's symbol to a page of its own, then level 1 wired to the single terminal on 101.
    let level2 = clamp(&t, &block, Some(2)).rep;
    done(&mut s, "select.set", json!({"ids": [level2.to_string()]}));
    done(&mut s, "edit.move_to_page", json!({"page": "new"}));
    if s.preview_summary().is_some() {
        done(&mut s, "preview.apply", json!({}));
    }
    // To the page that shows the level `level` of the block, by the page keys.
    let show = |s: &mut ShellModel, level: u8| {
        let on = |s: &ShellModel| {
            let t = tables(s);
            t.cps.iter().any(|c| {
                c.level == Some(level)
                    && t.reps
                        .iter()
                        .any(|r| r.id == c.rep && r.device.is_some_and(|d| d.to_string() == block))
            })
        };
        for step in [
            "page.previous",
            "page.previous",
            "page.next",
            "page.next",
            "page.next",
            "page.next",
        ] {
            if on(s) {
                return;
            }
            let _ = s.dispatch(step, &json!({}));
        }
        assert!(on(s), "a page with level {level}");
    };
    show(&mut s, 1);
    let t = tables(&s);
    let cp = |p: &ew_viewmodel::ew_api::output::TableCp| json!({"cp": {"function": p.function.to_string(), "idx": p.idx}});
    let (a, b) = (clamp(&t, &block, Some(1)), clamp(&t, &single, None));
    done(
        &mut s,
        "command.run",
        json!({"cmd": "connection.draw", "params": {"page": t.page.to_string(), "a": cp(&a), "b": cp(&b)}}),
    );
    show(&mut s, 2);
    let there = tables(&s);
    assert_ne!(there.page, t.page, "level 2 on a page of its own");
    let c2 = clamp(&there, &block, Some(2));
    assert!(
        there
            .cps
            .iter()
            .filter(|c| c.function == c2.function)
            .all(|c| c.connections.is_empty()),
        "no wire of the block on this page"
    );
    done(&mut s, "tool.wire", json!({}));
    common::cursor(&mut s, c2.at);
    let chips: Vec<String> = s
        .tool_overlay()
        .labels()
        .filter(|l| l.ends_with(" side"))
        .map(str::to_owned)
        .collect();
    assert_eq!(chips.len(), 1, "the chip at level 2's clamp: {chips:?}");
}

/// A block of his own of two levels and a terminal of one level on the first page, by device ID text: (block, single).
fn block_and_single(tmp: &Tmp) -> (ShellModel, String, String) {
    let mut s = tmp.new_project_in(Mode::Gui, &[]);
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "MY-TRM-2M"),
        ("levels", "2"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    for (params, k) in [
        (
            json!({"strip": "new", "part": "MY-TRM-2M", "count": "1"}),
            (10, 20),
        ),
        (json!({"strip": "new", "levels": "1", "count": "1"}), (10, 50)),
    ] {
        done(&mut s, "tool.place_terminal", params);
        let p = {
            let sn = &s.canvas().unwrap().page().snapper;
            sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)))
        };
        common::click(&mut s, p, json!({"alt": true}));
    }
    done(&mut s, "tool.select", json!({}));
    let symbols = terminal_symbols(&s);
    let of = |d: &str| symbols.iter().filter(|(x, _)| x == d).count();
    let device = |n: usize| {
        symbols
            .iter()
            .find(|(d, _)| of(d) == n)
            .expect("a terminal")
            .0
            .clone()
    };
    let (block, single) = (device(2), device(1));
    (s, block, single)
}

/// A clamp of `device` on the page shown, on `level` (any level for `None`).
fn clamp_of(
    t: &ew_viewmodel::ew_api::output::PageTables,
    device: &str,
    level: Option<u8>,
) -> Option<ew_viewmodel::ew_api::output::TableCp> {
    t.cps
        .iter()
        .find(|c| {
            c.side.is_some()
                && (level.is_none() || c.level == level)
                && t.reps
                    .iter()
                    .any(|r| r.id == c.rep && r.device.is_some_and(|d| d.to_string() == device))
        })
        .cloned()
}

/// Move to page of a block's symbols (doc 08-terminals, a level's symbol moves alone): each kind moves, cuts only the
/// wires of the CPs the moved symbols draw into pairs of interruption points, and one undo takes it back. Before, a
/// level symbol moved while another level of its block was wired failed with an internal error: the wire of the level
/// that stays counted as the moved symbol's.
#[test]
fn moving_a_block_s_level_symbols_to_another_page() {
    // (case, the levels wired to the single terminal, what moves: the block's levels, or the single terminal (0)).
    let cases: [(&str, &[u8], &[u8]); 4] = [
        ("level 2 alone, level 1 wired", &[1], &[2]),
        ("the whole block, level 1 wired", &[1], &[1, 2]),
        ("level 2 alone, level 2 wired", &[2], &[2]),
        ("the one-level terminal, wired to level 1", &[1], &[0]),
    ];
    for (case, wired, moved) in cases {
        let tmp = Tmp::new(&format!("terminal-levels-move-{}", case.len()));
        let (mut s, block, single) = block_and_single(&tmp);
        let t = tables(&s);
        let cp = |p: &ew_viewmodel::ew_api::output::TableCp| json!({"cp": {"function": p.function.to_string(), "idx": p.idx}});
        let far = clamp_of(&t, &single, None).expect("the single's clamp");
        for level in wired {
            let near = clamp_of(&t, &block, Some(*level)).expect("a level's clamp");
            done(
                &mut s,
                "command.run",
                json!({"cmd": "connection.draw", "params": {"page": t.page.to_string(), "a": cp(&near), "b": cp(&far)}}),
            );
        }
        let before = tables(&s);
        let reps: Vec<String> = moved
            .iter()
            .map(|l| match l {
                0 => far.rep.to_string(),
                l => clamp_of(&before, &block, Some(*l))
                    .expect("a level's clamp")
                    .rep
                    .to_string(),
            })
            .collect();
        let wires_left = |t: &ew_viewmodel::ew_api::output::PageTables| -> Vec<_> {
            let mut v: Vec<_> = t
                .cps
                .iter()
                .map(|c| (c.function, c.idx, c.connections.clone()))
                .collect();
            v.sort();
            v
        };
        done(&mut s, "select.set", json!({"ids": reps}));
        let rev = s.revision();
        let out = s.dispatch("edit.move_to_page", &json!({"page": "new"}));
        assert_eq!(out, ew_viewmodel::shell::Outcome::Done, "{case}");
        if s.preview_summary().is_some() {
            done(&mut s, "preview.apply", json!({}));
        }
        assert_eq!(s.revision(), rev.map(|r| r + 1), "{case}: one step");
        // The page left: the moved symbols are gone, a level that stays keeps its wire as it was.
        let back = |s: &mut ShellModel| {
            for step in [
                "page.previous",
                "page.previous",
                "page.next",
                "page.next",
                "page.next",
            ] {
                if tables(s).page == before.page {
                    return;
                }
                let _ = s.dispatch(step, &json!({}));
            }
            assert_eq!(tables(s).page, before.page, "{case}: the page left on show");
        };
        back(&mut s);
        let left = tables(&s);
        assert!(
            !left.reps.iter().any(|r| reps.contains(&r.id.to_string())),
            "{case}: the moved symbols left the page"
        );
        let stays_wired = wired.iter().all(|l| moved.contains(l) || moved.contains(&0));
        if !stays_wired {
            let near = clamp_of(&before, &block, Some(wired[0])).expect("the wired level");
            let now = clamp_of(&left, &block, Some(wired[0])).expect("the level that stays");
            assert_eq!(
                now.connections, near.connections,
                "{case}: the wire of the level that stays is untouched"
            );
        } else {
            // The wire is cut: its end that stays is on a source point of a pair, the moved end on the new page.
            let stay = if moved.contains(&0) {
                clamp_of(&left, &block, Some(wired[0])).expect("the level that stays")
            } else {
                clamp_of(&left, &single, None).expect("the single that stays")
            };
            assert_eq!(
                stay.connections.len(),
                1,
                "{case}: the end that stays keeps its wire"
            );
            assert!(
                left.reps.iter().any(|r| r.ip.is_some()),
                "{case}: a source point on the page left"
            );
        }
        done(&mut s, "edit.undo", json!({}));
        back(&mut s);
        assert_eq!(
            wires_left(&tables(&s)),
            wires_left(&before),
            "{case}: one undo takes it back"
        );
    }
}

/// A terminal of one level given the starter's part of two levels in the window (doc 08 §6.3): its second level takes
/// the strip's next number (1 and 3 beside terminal 2), and Properties' Levels row reads its levels by those numbers.
#[test]
fn a_terminal_given_a_part_of_two_levels_shows_them_in_properties() {
    let tmp = Tmp::new("terminal-levels-props");
    let mut s = new_project(&tmp);
    place_row(&mut s, json!({"strip": "new", "count": "2"}));
    let symbols = terminal_symbols(&s);
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "select.set", json!({"ids": [symbols[0].1]}));
    let levels = |s: &ShellModel| {
        let sheet = s.property_grid().sheet().expect("a sheet");
        match &find_row(sheet, "device/terminal.levels")
            .expect("the Levels row")
            .1
            .value
        {
            RowValue::One { text, .. } => text.clone(),
            other => format!("{other:?}"),
        }
    };
    common::give_part(&mut s, "EW-GEN-TRM-3");
    assert_eq!(levels(&s), "1 · 3", "its own number, then the strip's next");
}
