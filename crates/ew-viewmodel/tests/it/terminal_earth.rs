// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal…: a terminal named PE is proposed as a protective-earth terminal with a part of that kind, alone and in a
//! row of other names, and the person can choose otherwise; the line of a new strip says the tag typed for it.

use crate::common;

use std::collections::BTreeMap;

use common::{Tmp, click, done, grid_point};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::{Value, json};

/// The symbol and the part number of each terminal on the page, by its designation.
fn terminals(s: &ShellModel) -> Vec<(String, String, String)> {
    let world = s.world_for_tests().expect("a project");
    let lines = ew_commands::rows::model_lines(&world.model).expect("every record has a JSON form");
    let records: BTreeMap<String, Value> = (lines.iter())
        .filter_map(|(_, line)| serde_json::from_str::<Value>(line).ok())
        .filter_map(|v| Some((v["id"].as_str()?.to_owned(), v)))
        .collect();
    let mut all: Vec<_> = (common::tables(s).reps.iter())
        .filter_map(|r| {
            let d = records.get(&r.device?.to_string())?;
            let name = d["terminal"]["designation"].as_str()?.to_owned();
            let symbol = records.get(&r.symbol.to_string())?["meta"]["key"]
                .as_str()?
                .to_owned();
            let part = records.get(d["parts"][0]["part"]["copy"].as_str()?)?;
            Some((name, symbol, part["part_number"].as_str()?.to_owned()))
        })
        .collect();
    all.sort();
    all
}

#[test]
fn the_pe_of_a_row_is_a_protective_earth_terminal() {
    let feed = ("ew.iec.terminal@qet10", "EW-GEN-TRM-1");
    let earth = ("ew.iec.terminal-pe@qet10", "EW-GEN-TRM-2");
    // (names, the choice for the PE, what N and PE are)
    for (from, choice, n, pe) in [
        ("L1, N, PE", None, feed, earth),
        ("PE, L1, N", None, feed, earth),
        ("L1, N, PE", Some("same"), feed, feed),
        ("PE", None, feed, earth),
    ] {
        let tmp = Tmp::new("terminal-earth");
        let mut s = tmp.new_project_in(Mode::Headless, &[("101", "multi_line", "Power")]);
        done(&mut s, "view.zoom_actual", json!({}));
        let mut p = json!({"strip": "new", "from": from});
        if let Some(c) = choice {
            p["earth"] = json!(c);
        }
        done(&mut s, "tool.place_terminal", p);
        let at = common::sheet(&s, grid_point(&s, (30, 30)));
        click(&mut s, at, json!({"alt": true}));
        let laid = terminals(&s);
        assert_eq!(laid.len(), from.split(',').count(), "{laid:?}");
        for (name, symbol, part) in &laid {
            let kind = if name == "PE" { pe } else { n };
            assert_eq!((symbol.as_str(), part.as_str()), kind, "{from}: {name}");
        }
        done(&mut s, "edit.undo", json!({}));
        assert_eq!(terminals(&s), [], "one undo step");
    }
}

#[test]
fn the_form_proposes_the_pe_kind_and_says_the_tag_typed() {
    let tmp = Tmp::new("terminal-earth-form");
    let mut s = tmp.new_project_in(Mode::Gui, &[("101", "multi_line", "Power")]);
    done(&mut s, "tool.place_terminal", json!({}));
    let first_text = common::form(&s)
        .fields
        .iter()
        .find(|f| f.options.is_empty() && f.choices.is_empty())
        .map(|f| f.name.as_ref().to_owned());
    assert_eq!(first_text.as_deref(), Some("from"));
    let field = |s: &ShellModel, name: &str| {
        let form = common::form(s);
        let f = form.fields.iter().find(|f| f.name == name).expect("the field");
        let chosen = f.options.iter().find(|(v, _)| *v == f.value);
        chosen.map_or_else(|| f.value.clone(), |(_, words)| words.clone())
    };
    let kind = field(&s, "kind");
    // The PE alone takes the kind and part of a PE; the names typed on take them back.
    for (typed, earth_kind, asks) in [
        ("P", false, false),
        ("PE", true, false),
        ("PE, N", false, true),
        ("L1, L2", false, false),
    ] {
        s.set_form_field("from", typed);
        assert_eq!(field(&s, "kind") != kind, earth_kind, "{typed}");
        assert_eq!(field(&s, "part").contains("EW-GEN-TRM-2"), earth_kind, "{typed}");
        assert_eq!(common::form(&s).shows("earth"), asks, "{typed}");
    }
    // A kind the person chose stays.
    s.set_form_field("from", "PE");
    let first = common::form(&s)
        .fields
        .iter()
        .find(|f| f.name == "kind")
        .expect("Kind")
        .options[0]
        .0
        .clone();
    s.set_form_field("kind", &first);
    assert_eq!(field(&s, "kind"), kind);
    // New strip says the tag typed under it.
    let proposed = field(&s, "strip");
    s.set_form_field("tag", "-X2");
    assert_eq!(field(&s, "strip"), "New strip (-X2)");
    s.set_form_field("tag", "");
    assert_eq!(field(&s, "strip"), proposed);
}
