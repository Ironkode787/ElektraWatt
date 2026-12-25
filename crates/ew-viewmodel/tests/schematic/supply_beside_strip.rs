// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The arrows of a supply that stands free have the spacing of a strip's terminals (doc 08 §14.3), so a column of
//! terminals drawn beside them meets every arrow; the arrows stood two grid steps apart and the terminals three.

use crate::common;
use crate::infeeds::{float, project};
use crate::supply_form::{marks, terminals};

use common::{Tmp, cursor, done, grid_point, tables};
use ew_viewmodel::shell::Outcome;
use serde_json::json;

#[test]
fn a_strip_beside_the_arrows_of_a_supply_meets_each_of_them() {
    for spacing in [None, Some("5")] {
        let tmp = Tmp::new("supply-spacing");
        let mut s = project(&tmp);
        if let Some(steps) = spacing {
            // A row of another spacing, which the next arrows and the next row take.
            done(
                &mut s,
                "tool.place_terminal",
                json!({"strip": "new", "count": "2", "spacing": steps}),
            );
            done(&mut s, "tool.select", json!({}));
        }
        let at = grid_point(&s, (20, 20));
        assert_eq!(float(&mut s, json!({"system": "supply_dc"}), at), Outcome::Done);
        done(
            &mut s,
            "tool.place_terminal",
            json!({"strip": "new", "count": "2"}),
        );
        done(&mut s, "tool.rotate_cw", json!({}));
        let pin = |s: &_, i: usize| {
            let rep = marks(s)[i].0.id;
            let pins = tables(s);
            pins.cps.iter().find(|c| c.rep == rep).expect("its pin").at
        };
        let beside = (grid_point(&s, (30, 20)).0, pin(&s, 0).1.min(pin(&s, 1).1));
        cursor(&mut s, beside);
        done(&mut s, "canvas.activate", json!({}));
        done(&mut s, "tool.select", json!({}));
        assert_eq!(terminals(&s).len(), 2);
        let joined = marks(&s);
        assert_eq!(joined.len(), 2);
        for (mark, wire) in joined {
            let line = wire
                .unwrap_or_else(|| panic!("{spacing:?}: no wire at {:?}", mark.ip))
                .polyline;
            assert!(
                line.iter().all(|p| p.1 == line[0].1),
                "{spacing:?}: straight: {line:?}"
            );
        }
        s.shutdown();
    }
}
