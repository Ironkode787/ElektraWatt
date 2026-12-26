// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draw on a page from the station view keeps a station's CPU on the sheet: a new station drawn on the
//! sample's PLC page 104, whose cards stand down to the drawing area's foot, gets its CPU's box inside the drawing
//! area, not below the frame.

use crate::common::{Tmp, done, page_id};
use ew_viewmodel::shell::Mode;
use serde_json::json;

#[test]
fn a_cpu_drawn_on_a_full_page_stands_inside_its_drawing_area() {
    let tmp = Tmp::new("station-draw-inside");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    // Without the cylinder sensors -201B1 and -201B2 and their terminals, which leave 104 no room for a new box.
    let sensors: Vec<String> = ["-201B1", "-201B2"]
        .into_iter()
        .map(str::to_owned)
        .chain((3..=8).map(|n| format!("-X1041:{n}")))
        .map(|t| format!("tag:{t}"))
        .collect();
    done(&mut s, "select.set", json!({ "refs": sensors }));
    done(&mut s, "edit.delete_selection", json!({}));
    let before: Vec<_> = s
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .map(|r| r.id)
        .collect();
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(&mut s, "plc.rack_create", json!({}));
    done(&mut s, "plc.rack_next", json!({"step": "draw", "folio": "104"}));
    let page = s.canvas().unwrap().page();
    let area = ew_viewmodel::tools::area::drawing_area(page).expect("the frame's drawing area");
    let new: Vec<_> = page
        .tables
        .reps
        .iter()
        .filter(|r| !before.contains(&r.id))
        .collect();
    assert!(!new.is_empty(), "the CPU is drawn on 104");
    for rep in new {
        let outline = &rep.black_box.as_ref().expect("the CPU's box").outline;
        let bottom = outline.iter().map(|p| p.1).max().unwrap_or(rep.body[3]);
        assert!(
            bottom <= area[3] && rep.body[1] >= area[1],
            "the box {:?} stands inside the drawing area {area:?}",
            outline
        );
        // Nor across a wire the page drew before it (the 0 V and 24 V lines run under the cards).
        let (x0, x1) = (
            outline.iter().map(|p| p.0).min().unwrap(),
            outline.iter().map(|p| p.0).max().unwrap(),
        );
        let (y0, y1) = (outline.iter().map(|p| p.1).min().unwrap(), bottom);
        for wire in &page.tables.connections {
            for s in wire.polyline.windows(2) {
                let across = s[0].0.min(s[1].0) <= x1
                    && x0 <= s[0].0.max(s[1].0)
                    && s[0].1.min(s[1].1) <= y1
                    && y0 <= s[0].1.max(s[1].1);
                assert!(
                    !across,
                    "the box {outline:?} stands across the wire {:?}",
                    wire.polyline
                );
            }
        }
    }
}

/// A project file that gives a page a grid of a nanometre opens with 1 mm there, and Draw on that page draws; the other
/// pages keep the grid of their file.
#[test]
fn a_station_draws_on_a_page_whose_file_gives_a_grid_of_a_nanometre() {
    let tmp = Tmp::new("station-draw-fine-grid");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    let own = s.canvas().unwrap().page().snapper.grid();
    let page = page_id(&s, "103");
    s.shutdown();
    let file = std::fs::read_dir(tmp.sample_copy().join("pages"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .find(|f| {
            std::fs::read_to_string(f)
                .unwrap()
                .contains(&format!(r#""$k":"page","id":"{page}""#))
        })
        .expect("the page's file");
    let text = std::fs::read_to_string(&file).unwrap();
    let fine = text.replacen(
        r#""grid":{"num":7937500,"den":3}"#,
        r#""grid":{"num":1,"den":1}"#,
        1,
    );
    assert_ne!(fine, text);
    std::fs::write(&file, fine).unwrap();

    let mut s = tmp.open_sample(true);
    done(&mut s, "page.goto", json!({"folio": "101"}));
    assert_eq!(s.canvas().unwrap().page().snapper.grid(), own);
    done(&mut s, "page.goto", json!({"folio": "103"}));
    assert_eq!(s.canvas().unwrap().page().snapper.grid(), (1_000_000, 1));
    let before = s.canvas().unwrap().page().tables.reps.len();
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(&mut s, "plc.rack_create", json!({}));
    done(&mut s, "plc.rack_next", json!({"step": "draw", "folio": "103"}));
    assert!(s.canvas().unwrap().page().tables.reps.len() > before);
}

/// Draw on a page naming a page that is no schematic page is refused in words, not as a bad parameter: the sample's
/// pneumatic page 201 takes no station's boxes.
#[test]
fn a_station_drawn_on_a_page_that_is_no_schematic_page_is_refused_in_words() {
    let tmp = Tmp::new("station-draw-not-schematic");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(&mut s, "plc.rack_create", json!({}));
    assert_eq!(
        crate::common::failed(&mut s, "plc.rack_next", json!({"step": "draw", "folio": "201"})),
        "Page 201 is not a schematic page, so the station cannot be drawn on it. Use Draw on a page… to see the schematic pages."
    );
}
