// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draw on a page's default puts each card of a station on a page of its own, the station's head on the first
//! (doc 10 §2.3): the pages are made after the page the view stands on, in its section, titled from their cards,
//! and one Undo takes the pages and the drawings back.

use crate::common::{Tmp, done};
use ew_viewmodel::area::StationTab;
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

#[test]
fn each_card_goes_on_a_page_of_its_own_the_head_on_the_first_in_one_undo_step() {
    let tmp = Tmp::new("station-draw-own-pages");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(&mut s, "plc.rack_create", json!({}));
    done(&mut s, "plc.rack_add", json!({"part": "EW-GEN-DI-1"}));
    done(&mut s, "plc.rack_add", json!({"part": "EW-GEN-DO-1"}));
    let station = s.station_tab().and_then(|t| t.station).expect("the station");
    // The pages before the drawing (the new devices may have made a generated list one page longer already).
    let pages_before: Vec<String> = s.page_rows().iter().map(|r| r.folio.clone()).collect();
    done(&mut s, "plc.rack_next", json!({"step": "draw"}));
    let new: Vec<_> = s
        .page_rows()
        .iter()
        .filter(|r| !pages_before.contains(&r.folio))
        .map(|r| (r.folio.clone(), r.title.clone(), r.section.clone()))
        .collect();
    let section_104 = s
        .page_rows()
        .iter()
        .find(|r| r.folio == "104")
        .and_then(|r| r.section.clone());
    assert_eq!(new.len(), 2, "a page for each card: {new:?}");
    assert!(
        new.iter().all(|(_, _, section)| *section == section_104),
        "made in the section of the page the view stands on: {new:?}"
    );
    assert_eq!(
        new.iter().map(|(_, t, _)| t.as_str()).collect::<Vec<_>>(),
        ["PLC 8 DI", "PLC 8 DO"],
        "titled from their cards"
    );
    // The head and the first card on the first page, the second card on the second.
    let view = s.rack_view(station).expect("the station's rack");
    let on: Vec<Option<String>> = std::iter::once(&view.head)
        .chain(&view.rows)
        .filter(|r| r.module.is_some())
        .map(|r| r.page.clone())
        .collect();
    assert_eq!(
        on,
        [
            Some(new[0].0.clone()),
            Some(new[0].0.clone()),
            Some(new[1].0.clone())
        ],
        "the head and its first card on the first page, the second card on the second"
    );
    // One Undo takes it all back: the pages and the drawings.
    done(&mut s, "edit.undo", json!({}));
    let pages_after: Vec<String> = s.page_rows().iter().map(|r| r.folio.clone()).collect();
    assert_eq!(pages_after, pages_before, "the pages go with the drawings");
    let view = s.rack_view(station).expect("the station's rack");
    assert!(
        std::iter::once(&view.head)
            .chain(&view.rows)
            .all(|r| r.page.is_none()),
        "nothing of the station stays drawn"
    );
}

/// The cards' pages are numbered by the rule a valve terminal's parts share (doc 10 §3.6, `ew_api::free_folios`), as
/// the card split numbered them before: a sub-page 106.1 after 105 leaves 106 free, and the station's two cards drawn
/// from 104 go on 106 and 107.
#[test]
fn a_sub_page_leaves_its_number_free_for_a_cards_page() {
    let tmp = Tmp::new("station-draw-sub-page");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(
        &mut s,
        "page.new",
        json!({"folio": "106.1", "type": "multi_line"}),
    );
    done(&mut s, "page.goto", json!({"folio": "104"}));
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(&mut s, "plc.rack_create", json!({}));
    done(&mut s, "plc.rack_add", json!({"part": "EW-GEN-DI-1"}));
    done(&mut s, "plc.rack_add", json!({"part": "EW-GEN-DO-1"}));
    let station = s.station_tab().and_then(|t| t.station).expect("the station");
    done(&mut s, "plc.rack_next", json!({"step": "draw"}));
    let view = s.rack_view(station).expect("the station's rack");
    let on: Vec<String> = (view.rows.iter())
        .filter(|r| r.module.is_some())
        .filter_map(|r| r.page.clone())
        .collect();
    assert_eq!(on, ["106", "107"], "a card a page, 106.1 leaving 106 free");
}

/// A card of one's own of 32 inputs, wider than a page's row, drawn from the station view by To do's next step (each
/// card on a page of its own) and by Draw on a page… on a new page (doc 10 §3.6): it continues on pages of its own, one
/// share of eight channels a page, four pages in a row in the section, each titled by its share's channels; every
/// channel is drawn, nothing waits. The one toast names the card's pages and offers Undo, which takes the pages and the
/// boxes back in one step. The station and its card, numbered by the drawing, are said by no tag of a "?".
#[test]
fn a_card_wider_than_its_page_continues_on_pages_of_its_own() {
    for (way, step) in [
        ("own pages", json!({"step": "draw"})),
        ("a new page", json!({"step": "draw", "folio": "new"})),
    ] {
        let tmp = Tmp::new("station-draw-wide-card");
        let mut s = tmp.sample_in(Mode::Headless, true, "104");
        // The schematic pages: the new devices make the generated lists longer as well.
        let schematic = |s: &ShellModel| -> Vec<(String, String)> {
            (s.page_rows().iter())
                .filter(|r| r.kind.is_schematic())
                .map(|r| (r.folio.clone(), r.title.clone()))
                .collect()
        };
        let before = schematic(&s);
        let (station, shown, offers) = wide_card_drawn(&mut s, step);
        let new: Vec<(String, String)> = (schematic(&s).into_iter())
            .filter(|r| !before.contains(r))
            .collect();
        assert_eq!(new.len(), 4, "{way}: one page a share of eight: {new:?}");
        // The page Draw on a page… makes for the station keeps its title; the card's pages are titled by the card.
        let skip = usize::from(way == "a new page");
        let titles: Vec<&str> = new.iter().skip(skip).map(|(_, t)| t.as_str()).collect();
        assert!(
            titles
                .iter()
                .all(|t| t.starts_with("PLC 32 DI ") && t.contains('\u{2013}'))
                && (1..titles.len()).all(|i| !titles[..i].contains(&titles[i])),
            "{way}: each page titled by its share's channels: {titles:?}"
        );
        let (first, last) = (&new[0].0, &new[3].0);
        assert!(
            shown.contains(&format!("is drawn on {first}\u{2013}{last}."))
                && offers.contains(&"undo")
                && !shown.contains('?')
                && !shown.contains("wait"),
            "{way}: {shown:?} {offers:?}"
        );
        let tab = StationTab {
            station: Some(station),
            ..StationTab::default()
        };
        let todo = format!("{:?}", s.station_shown_of(&tab).expect("its view").todo);
        assert!(
            !todo.contains("not on a page yet"),
            "{way}: nothing waits: {todo}"
        );
        done(&mut s, "edit.undo", json!({}));
        assert_eq!(schematic(&s), before, "{way}: one Undo takes the pages back");
        let view = s.rack_view(station).expect("the station's rack");
        assert!(
            view.rows.iter().all(|r| r.page.is_none()),
            "{way}: nothing stays drawn"
        );
    }
}

/// A card of one's own of 32 inputs, made in Parts, in a new station of the starter CPU of `s`, drawn from the station
/// view by `plc.rack_next` with `step`: the station, what the toast on screen shows and the words it offers.
fn wide_card_drawn(s: &mut ShellModel, step: serde_json::Value) -> (Uuid, String, Vec<&'static str>) {
    done(s, "parts.open", json!({}));
    done(s, "parts.new", json!({"start": "module"}));
    for (f, v) in [
        ("manufacturer", "Walk"),
        ("part_number", "WIDE-32"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
        ("plc.kind", "di"),
        ("plc.count", "32"),
    ] {
        done(s, "parts.field", json!({"field": f, "value": v}));
    }
    done(s, "parts.save", json!({}));
    done(s, "parts.back", json!({}));
    done(s, "plc.new_station", json!({}));
    done(s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(s, "plc.rack_create", json!({}));
    done(s, "plc.rack_add", json!({"part": "WIDE-32"}));
    let station = s.station_tab().and_then(|t| t.station).expect("the station");
    done(s, "plc.rack_next", step);
    let toast = s.notifications().newest_visible().expect("a toast");
    (station, toast.shown().to_owned(), toast.actions())
}
