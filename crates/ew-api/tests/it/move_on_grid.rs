// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a move to another page draws stands on the grid of the page it is drawn on, at every grid a page may have, and
//! goes on by grid steps from there (docs/design/06-commands-connecting.md §3.4).

use crate::common::{self, run_cmd};
use crate::landing_fences::onto;
use ew_api::Session;
use ew_api::commands::MoveReps;
use ew_ids::Id;
use ew_schema::{Page, Representation};
use ew_units::{Grid, Pt2};
use serde_json::json;
use std::collections::BTreeSet;

fn symbols(s: &Session) -> BTreeSet<Id<Representation>> {
    s.query().reps().iter().map(|(id, _)| id).collect()
}

/// The page of an interruption point, the page's grid and the point's pin.
fn at(s: &Session, rep: Id<Representation>) -> (Id<Page>, Grid, Pt2) {
    let q = s.query();
    let r = q.reps().get(rep).expect("the symbol");
    let pin = ew_derive::cp_point(&q, r.functions[0], 0, r.page).expect("its pin");
    (r.page, q.pages().get(r.page).expect("its page").grid, pin)
}

#[test]
fn every_symbol_a_move_makes_stands_on_the_grid_and_moves_on_by_steps() {
    for grid in [Grid::QET_10PX, Grid::MM4, Grid::mm(5).expect("5 mm")] {
        let mut s = common::sample();
        for folio in ["102", "104"] {
            let page = s.page_tables(folio).expect("the page").page;
            run_cmd(
                &mut s,
                "page.set_grid",
                json!({"page": page.to_string(), "grid": {"num": grid.num(), "den": grid.den()}}),
            );
        }
        let lamp = Id::from_uuid(s.resolve_reference("tag:-102E1").expect("the lamp"));
        let lamp: Id<Representation> =
            (*s.query().get::<ew_derive::MainRep>(lamp)).expect("the lamp's symbol");
        let before = symbols(&s);
        let (cmd, _) = onto(&mut s, lamp, "104").expect("a place on page 104");
        s.execute(&cmd).expect("the move");
        let made: Vec<_> = symbols(&s).difference(&before).copied().collect();
        assert!(made.len() >= 4, "a pair for each of the lamp's two wires");
        for rep in made {
            let (page, on, pos) = at(&s, rep);
            assert_eq!(on, grid);
            assert_eq!(
                (grid.snap_point(pos.x), grid.snap_point(pos.y)),
                (Some(pos.x), Some(pos.y)),
                "a grid point of {grid:?}"
            );
            let step = MoveReps {
                reps: vec![rep],
                delta: Pt2::ORIGIN,
                page: None,
                steps: Some([0, 1]),
                items: Vec::new(),
                routes: Vec::new(),
                connect: Vec::new(),
                into: None,
                keep: None,
            };
            s.execute(&step).expect("moved by one step");
            let (still, _, now) = at(&s, rep);
            assert_eq!((still, now.x), (page, pos.x));
            assert!(
                now.y.0 - pos.y.0 >= (grid.num() / grid.den()) as i64,
                "one step down"
            );
        }
    }
}
