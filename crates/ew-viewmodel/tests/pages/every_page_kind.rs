// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every kind of page is a page to navigate (doc 16 §5.6): on the sample, a page of each kind the project holds is
//! reached by the command search typing what its tab reads, and Back and Forward come and go between it and another
//! page; a surface's page made by Surface… is a step Back returns from.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::actions::PaletteRun;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// The folios the command search finds as pages for `query`, in its order.
fn pages_found(shell: &mut ShellModel, query: &str) -> Vec<String> {
    if shell.palette().is_none() {
        done(shell, "tools.palette", json!({}));
    }
    shell.set_palette_query(query);
    let found = shell
        .palette_entries()
        .into_iter()
        .filter_map(|e| match e.run {
            PaletteRun::Page(folio) => Some(folio),
            _ => None,
        })
        .collect();
    done(shell, "ui.dismiss", json!({}));
    found
}

#[test]
fn a_page_of_every_kind_is_found_by_its_tab_and_reached_back_and_forth() {
    let tmp = Tmp::new("every-page-kind");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    // The first page of each kind, by the kind's word (no list of kinds: the project's own rows).
    let mut kinds: Vec<(String, String, String)> = Vec::new();
    for row in s.page_rows() {
        let kind = serde_json::to_value(&row.kind).unwrap().to_string();
        if !kinds.iter().any(|(k, _, _)| *k == kind) {
            kinds.push((kind, row.folio.clone(), row.title.clone()));
        }
    }
    assert!(kinds.len() > 3, "{kinds:?}");
    for (kind, folio, title) in &kinds {
        // What its tab reads: its folio and its title.
        let tab = format!("{folio} {title}");
        let found = pages_found(&mut s, tab.trim());
        assert_eq!(
            found.first(),
            Some(folio),
            "{kind} page {tab:?} found first: {found:?}"
        );
        done(&mut s, "page.goto", json!({"folio": "101"}));
        done(&mut s, "page.goto", json!({"folio": folio}));
        if folio == "101" {
            continue;
        }
        done(&mut s, "nav.back", json!({}));
        assert_eq!(
            s.current_folio(),
            Some("101"),
            "Back from the {kind} page {folio}"
        );
        done(&mut s, "nav.forward", json!({}));
        assert_eq!(
            s.current_folio(),
            Some(folio.as_str()),
            "Forward to the {kind} page {folio}"
        );
    }
    // A side's page made by Surface… from the plate's page: Back returns to the plate's.
    done(&mut s, "page.goto", json!({"folio": "902"}));
    done(&mut s, "layout.surface_page", json!({"surface": "left"}));
    let made = s.current_folio().map(str::to_owned);
    assert_ne!(made.as_deref(), Some("902"), "the side's page shows");
    done(&mut s, "nav.back", json!({}));
    assert_eq!(s.current_folio(), Some("902"));
    done(&mut s, "nav.forward", json!({}));
    assert_eq!(s.current_folio().map(str::to_owned), made);
    s.shutdown();
}
