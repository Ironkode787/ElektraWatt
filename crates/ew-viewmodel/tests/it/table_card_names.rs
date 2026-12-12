// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A table card's Preview tab is named by its gesture ("Preview: Paste"), not by the one command every gesture runs, and
//! a gesture that cannot run leads with its reason as a sentence, never "failed: …" (doc 16-cards, the `Table` row).
//! Every gesture of table mode is tried over the Terminal strips table's Side 1 column, whose cells are read only, so
//! each is refused with its card open.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{CardOrigin, Mode, ShellModel};
use serde_json::json;

/// The key of the Terminal strips row whose Terminal is `n` (the table filtered to -X1021's terminals).
fn terminal(shell: &ShellModel, n: &str) -> String {
    let nav = shell.nav(NavKind::Strips).expect("the navigator");
    let t = nav.table().expect("a table");
    let column = t
        .columns
        .iter()
        .position(|c| c.label == "Terminal")
        .expect("Terminal");
    nav.visible()
        .iter()
        .map(|r| &t.nodes[r.node as usize])
        .find(|node| node.cells[column] == n)
        .unwrap_or_else(|| panic!("no terminal {n}"))
        .key
        .clone()
}

/// The open card's Preview tab title word and its lead line.
fn card_words(shell: &ShellModel) -> (String, String) {
    let card = shell.property_grid().card().expect("a card");
    assert!(
        matches!(card.origin, CardOrigin::Table { .. }),
        "a table card: {:?}",
        card.origin
    );
    (
        card.command().into_owned(),
        card.failed_lead().expect("a refused gesture leads").text,
    )
}

#[test]
fn a_table_card_is_named_by_its_gesture_and_a_refusal_reads_as_a_sentence() {
    let tmp = Tmp::new("table-card-names");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "strips"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "strips", "on": true}),
    );
    done(
        &mut shell,
        "navigator.filter",
        json!({"kind": "strips", "text": "x1021 kind:terminal"}),
    );
    // The Side 1 column is derived, so no cell of it can be set, filled or cleared (the Strip column would be a key
    // column, whose Delete deletes the rows).
    let state = {
        let t = shell
            .nav(NavKind::Strips)
            .and_then(|n| n.table())
            .expect("a table");
        t.columns
            .iter()
            .find(|c| c.label == "Side 1 (clamp a)")
            .expect("Side 1")
            .key
            .clone()
    };
    let (first, second) = (terminal(&shell, "2"), terminal(&shell, "3"));
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "strips", "keys": [first, second]}),
    );
    let gestures = [
        ("table.fill_down", json!({}), "Fill down", "Omlaag vullen"),
        (
            "table.pattern_fill",
            json!({"pattern": "x"}),
            "Pattern fill",
            "Patroon vullen",
        ),
        ("table.clear", json!({}), "Clear", "Wissen"),
        ("table.paste", json!({"text": "x"}), "Paste", "Plakken"),
    ];
    for (action, params, english, dutch) in gestures {
        done(&mut shell, "table.cell", json!({"row": first, "column": state}));
        done(&mut shell, action, params);
        assert!(
            shell.property_grid().card().is_some(),
            "{action}: no card; {:?}",
            common::lines_with(&shell, "toast ")
        );
        let (name, lead) = card_words(&shell);
        assert_eq!(name, english, "{action}");
        assert!(
            !lead.is_empty() && !lead.to_lowercase().contains("failed") && lead.ends_with('.'),
            "{action}: the reason as a sentence: {lead}"
        );
        // In Dutch the same card reads in Dutch, the same sentence not led by "mislukt".
        done(&mut shell, "view.language", json!({"value": "nl"}));
        let (name, lead) = card_words(&shell);
        assert_eq!(name, dutch, "{action}");
        assert!(!lead.to_lowercase().contains("mislukt"), "{action}: {lead}");
        done(&mut shell, "view.language", json!({"value": "en"}));
        done(&mut shell, "preview.cancel", json!({}));
    }
    shell.shutdown();
}
