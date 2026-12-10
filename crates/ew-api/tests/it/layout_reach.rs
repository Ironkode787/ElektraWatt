// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A page the format allows draws, however far its points lie in the layout's ticks (docs/design/06a-measure-model.md
//! §2.1, the layout's reach): a page given the finest grid, and a symbol placed far out inside the drawable range. Both
//! once overflowed the text placer (the command fuzzer's long run, seed 11).

use ew_api::output::ExportOptions;
use ew_api::{AnyCommand, NewProjectKind, ProjectTemplate, Session, SessionOptions};
use ew_testids::seeded_ids;
use serde_json::{Value, json};

/// The point of the QET grid at column `c` and row `r` of grid steps (7 937 500 / 3 nm, rounded to the nm).
fn qet(c: i64, r: i64) -> Value {
    json!([(c * 7_937_500 + 1) / 3, (r * 7_937_500 + 1) / 3])
}

fn run(s: &mut Session, name: &str, params: Value) {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .unwrap_or_else(|e| panic!("{name}: {e}"));
}

/// A new project's page `1` (the QET grid) with a coil whose A1 stands at column `c`, row `r`.
fn coil_at(c: i64, r: i64) -> Session {
    let mut s = Session::new_project(
        ProjectTemplate::Builtin,
        NewProjectKind::Schematic,
        SessionOptions {
            ids: Some(seeded_ids(1817)),
            ..SessionOptions::default()
        },
    )
    .expect("a new project");
    let page = s.page_tables("1").expect("page 1").page.to_string();
    if let Some(embed) = s.starter_embed("ew.iec.coil@qet10") {
        run(&mut s, "library.embed", json!(embed));
    }
    let coil = s
        .starter_symbol_copy("ew.iec.coil@qet10")
        .expect("the starter coil")
        .to_string();
    run(
        &mut s,
        "device.place",
        json!({"page": page, "symbol": coil, "pos": qet(c, r), "target": {"new_device": {"letter": "K"}}}),
    );
    s
}

/// A page given a grid of one nanometre, the format's finest, draws with its coil: a tick is a sixteenth of a
/// nanometre there, and the coil stands far beyond the layout's reach.
#[test]
fn a_page_of_the_finest_grid_draws() {
    let mut s = coil_at(60, 30);
    let page = s.page_tables("1").expect("page 1").page.to_string();
    run(
        &mut s,
        "page.set_grid",
        json!({"page": page, "grid": {"num": 1, "den": 1}}),
    );
    let svg = s.export_svg(&ExportOptions::default()).expect("the pages");
    assert!(!svg.files.is_empty());
}

/// A coil placed about 4 500 km out, inside the drawable range (±(2⁵³ − 1) nm), draws on its page of the QET grid.
#[test]
fn a_symbol_far_inside_the_drawable_range_draws() {
    let s = coil_at((1_i64 << 52) * 3 / 7_937_500, 30);
    let svg = s.export_svg(&ExportOptions::default()).expect("the pages");
    assert!(!svg.files.is_empty());
}
