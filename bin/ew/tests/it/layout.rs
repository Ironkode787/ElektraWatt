// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `ew layout` on a copy of the sample: the text of folio 101 names no fault and no wire across a text, its line of
//! figures agrees with the `--json` result, and a folio that names no page is refused in words. Named items only,
//! never totals.

use std::path::Path;

use ew_api::cli_results as results;

use crate::support::{Tmp, page_file, stderr, stdout};

#[test]
fn folio_101_routed_names_no_touch_overlap_or_symbol_crossed() {
    let t = Tmp::new("ew-layout");
    let p = t.sample("sample.ew").to_string_lossy().into_owned();
    let o = t.ew(&["layout", &p, "--page", "101"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let text = stdout(&o);
    let lines: Vec<&str> = text.lines().collect();
    // The sample's wires on 101 are drawn as a draughtsman draws them: no line names a fault or a wire across a text.
    for word in [
        "  touch: ",
        "  overlap: ",
        "  through a symbol: ",
        "  false joint: ",
        "  part on a part: ",
        "  through a text: ",
    ] {
        assert!(!lines.iter().any(|l| l.starts_with(word)), "{word}\n{text}");
    }
    // The line of counts, from the `--json` result of the same page.
    let o = t.ew(&["layout", &p, "--page", "101", "--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let json: results::LayoutResult = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(json.schema, results::LayoutResult::SCHEMA);
    let [page] = json.pages.as_slice() else {
        panic!("{json:?}");
    };
    assert!(
        lines[0].starts_with(&format!(
            "101: faults {} (through points {}, ",
            page.faults,
            page.touches.len()
        )),
        "{}",
        lines[0]
    );
    assert!(
        lines[0].contains(&format!(
            "; unrouted {}; cost {}; crossings {}, bends {}, straight {} of {}, ",
            page.unrouted,
            page.cost,
            page.crossings.len(),
            page.bend_total(),
            page.straight,
            page.wires
        )),
        "{}",
        lines[0]
    );
}

#[test]
fn every_drawn_page_gets_a_line_of_counts_and_an_unknown_folio_is_refused() {
    let t = Tmp::new("ew-layout");
    let p = t.sample("sample.ew").to_string_lossy().into_owned();
    let o = t.ew(&["layout", &p]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let heads: Vec<String> = stdout(&o)
        .lines()
        .filter(|l| !l.starts_with(' '))
        .map(|l| l.split(':').next().unwrap_or_default().to_owned())
        .collect();
    // The sample's drawn pages: the title page, 101 to 105 and the pneumatics.
    for folio in ["1", "101", "102", "103", "104", "105", "201"] {
        assert!(heads.iter().any(|h| h == folio), "{folio}: {heads:?}");
    }
    let o = t.ew(&["layout", &p, "--page", "999"]);
    assert_eq!(
        (o.status.code(), stdout(&o), stderr(&o)),
        (
            Some(2),
            String::new(),
            "error: the page order has no folio `999`\n".to_owned()
        )
    );
}

/// `ew route`: folio 105's one wire, its route cleared first, is routed and saved, so a second run has nothing to do;
/// `--dry-run` writes nothing; an unknown folio is refused in words.
#[test]
fn route_routes_a_page_saves_it_and_then_has_nothing_to_do() {
    let t = Tmp::new("ew-layout");
    let p = t.sample("sample.ew").to_string_lossy().into_owned();
    // The PROFIBUS line from -104A1 to -201K1, the one wire of the bus page 105, without a route.
    let page = std::fs::read_to_string(Path::new(&p).join(page_file(Path::new(&p), 105))).unwrap();
    let line = page
        .lines()
        .find(|l| l.contains("\"$k\":\"connection\""))
        .unwrap();
    let wire: serde_json::Value = serde_json::from_str(line).unwrap();
    let log = Path::new(&p).with_file_name("unroute.ewcmd");
    std::fs::write(
        &log,
        format!(
            "{{\"$schema\":\"ew.cmdlog/1\",\"label\":\"folio 105's wire unrouted\"}}\n\
             {{\"cmd\":\"connection.route\",\"params\":{{\"connection\":{},\"route\":[]}}}}\n",
            wire["id"]
        ),
    )
    .unwrap();
    let o = t.ew(&["apply", &p, log.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let before = std::fs::read_dir(Path::new(&p).join("pages")).unwrap().count();
    let o = t.ew(&["route", &p, "--page", "105", "--dry-run"]);
    assert_eq!(
        (o.status.code(), stdout(&o)),
        (Some(0), "Would route 1 wire on folio 105.\n".to_owned()),
        "{}",
        stderr(&o)
    );
    let o = t.ew(&["route", &p, "--page", "105"]);
    assert_eq!(
        (o.status.code(), stdout(&o)),
        (Some(0), "Routed 1 wire on folio 105.\n".to_owned()),
        "{}",
        stderr(&o)
    );
    assert_eq!(
        std::fs::read_dir(Path::new(&p).join("pages")).unwrap().count(),
        before
    );
    let o = t.ew(&["route", &p, "--page", "105", "--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let json: results::RouteResult = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(json.schema, results::RouteResult::SCHEMA);
    assert_eq!(
        (json.pages.len(), json.pages[0].routed.len(), json.saved),
        (1, 0, false)
    );
    let o = t.ew(&["route", &p, "--page", "999"]);
    assert_eq!(
        (o.status.code(), stderr(&o)),
        (
            Some(2),
            "error: the page order has no drawn page with the folio `999`\n".to_owned()
        )
    );
}

/// `ew route --page 902` after -103F1 moved to +FLD: its wires are made on site, so Route lays nothing, yet it removes
/// their stored ways and saves (`--dry-run` says it would and stores nothing); after it only every wire has its way.
#[test]
fn route_that_lays_nothing_removes_the_ways_of_wires_the_cabinet_no_longer_lays() {
    let t = Tmp::new("ew-layout-gone");
    let p = t.sample("sample.ew").to_string_lossy().into_owned();
    let layout = || {
        std::fs::read_dir(Path::new(&p).join("layout"))
            .unwrap()
            .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
            .collect::<String>()
    };
    let fld = std::fs::read_to_string(Path::new(&p).join("structure.jsonl"))
        .unwrap()
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|v| v["code"] == "FLD")
        .and_then(|v| v["id"].as_str().map(str::to_owned))
        .expect("+FLD");
    let log = t.0.join("fld.ewcmd");
    std::fs::write(
        &log,
        format!(
            "{{\"$schema\":\"ew.cmdlog/1\",\"label\":\"-103F1 to the field\"}}\n{}\n",
            serde_json::json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-103F1"}],
                "path": "structure.location", "value": fld}})
        ),
    )
    .unwrap();
    // The wire from -101Q1:2 to -103F1:1, by its number in the wire list.
    let wires = stdout(&t.ew(&["export", "wires", &p]));
    let number = wires
        .lines()
        .find_map(|l| l.split_once(",+CAB-101Q1,2,+CAB-103F1,1,"))
        .and_then(|(before, _)| before.rsplit(',').next())
        .expect("the wire -101Q1:2 to -103F1:1")
        .to_owned();
    let o = t.ew(&["apply", &p, &log.to_string_lossy()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let stored = layout();
    let o = t.ew(&["route", &p, "--page", "902", "--dry-run"]);
    let text = stdout(&o);
    assert!(
        text.starts_with("Every wire of +CAB has its way.\n")
            && text.contains(&format!(
                " ways are removed because the wires are no longer laid in +CAB: {number}, "
            ))
            && text.ends_with(".\n"),
        "{text}{}",
        stderr(&o)
    );
    assert_eq!(layout(), stored, "a dry run stores nothing");
    let o = t.ew(&["route", &p, "--page", "902", "--json"]);
    let json: results::RouteResult = serde_json::from_str(&stdout(&o)).unwrap();
    assert!(json.saved, "{json:?}{}", stderr(&o));
    assert_ne!(layout(), stored, "the leftovers are removed");
    let o = t.ew(&["route", &p, "--page", "902"]);
    assert_eq!(stdout(&o), "Every wire of +CAB has its way.\n", "{}", stderr(&o));
}

/// `ew route --page 902`, the sample's panel page: the sample is routed, so Route has nothing to do and the wire list
/// prints a routed wire's length. Duct 1 made 80 mm high stales the ways through it: Route lays them again and stores
/// them (`--dry-run` stores nothing), after which it has nothing to do again.
#[test]
fn route_on_the_panel_page_stores_the_cabinets_ways() {
    let t = Tmp::new("ew-layout");
    let p = t.sample("sample.ew").to_string_lossy().into_owned();
    let layout = || {
        std::fs::read_dir(Path::new(&p).join("layout"))
            .unwrap()
            .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
            .collect::<String>()
    };
    let o = t.ew(&["route", &p, "--page", "902"]);
    assert_eq!(stdout(&o), "Every wire of +CAB has its way.\n", "{}", stderr(&o));
    let o = t.ew(&["export", "wires", &p]);
    let csv = stdout(&o);
    let row = csv.lines().find(|l| l.contains("101.8")).expect("101.8's row");
    assert!(row.contains("routed"), "{row}");

    let duct = layout()
        .lines()
        .find(|l| l.contains("\"kind\":\"duct\""))
        .and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .and_then(|v| v["id"].as_str().map(str::to_owned))
        .expect("duct 1");
    let log = t.0.join("duct.ewcmd");
    std::fs::write(
        &log,
        format!(
            "{{\"$schema\":\"ew.cmdlog/1\",\"label\":\"duct 1 made higher\"}}\n{}\n",
            serde_json::json!({"cmd": "layout.carrier.edit", "params": {"carrier": duct,
                "params": {"duct": {"width": 40_000_000, "height": 80_000_000}}}})
        ),
    )
    .unwrap();
    let o = t.ew(&["apply", &p, &log.to_string_lossy()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let stored = layout();
    let o = t.ew(&["route", &p, "--page", "902", "--dry-run"]);
    let text = stdout(&o);
    assert!(text.starts_with("Would route "), "{text}{}", stderr(&o));
    assert!(text.contains(" of +CAB on folio 902."), "{text}");
    assert_eq!(layout(), stored, "a dry run stores nothing");
    let o = t.ew(&["route", &p, "--page", "902", "--json"]);
    assert!(o.status.code().is_some_and(|c| c < 2), "{}", stderr(&o));
    let json: results::RouteResult = serde_json::from_str(&stdout(&o)).unwrap();
    assert!(
        json.saved && json.pages[0].routed.contains(&"101.8".to_owned()),
        "{json:?}"
    );
    assert_ne!(layout(), stored, "the ways laid again are stored");
    let o = t.ew(&["route", &p, "--page", "902"]);
    assert_eq!(stdout(&o), "Every wire of +CAB has its way.\n", "{}", stderr(&o));

    // -X1011 taken off its rail: its wires' ways no longer hold and Route finds none; it says so, never that every wire
    // has its way.
    let strip = layout()
        .lines()
        .find(|l| l.contains("\"$k\":\"placement\"") && l.contains("\"carrier\":{\"carrier\""))
        .and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .and_then(|v| v["id"].as_str().map(str::to_owned))
        .expect("a placement on a rail");
    std::fs::write(
        &log,
        format!(
            "{{\"$schema\":\"ew.cmdlog/1\",\"label\":\"a strip off its rail\"}}\n{}\n",
            serde_json::json!({"cmd": "layout.remove", "params": {"placement": strip}})
        ),
    )
    .unwrap();
    let o = t.ew(&["apply", &p, &log.to_string_lossy()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let o = t.ew(&["route", &p, "--page", "902"]);
    let text = stdout(&o);
    assert_eq!(o.status.code(), Some(1), "{text}{}", stderr(&o));
    assert!(
        text.starts_with("No wire of +CAB gets a way on folio 902; "),
        "{text}"
    );
    assert!(
        !text.contains("are routed") && text.contains("  No way for ") && !text.contains(".."),
        "{text}"
    );

    // A length typed for each of them: Route removes their old ways, says how many wires keep a length without a way,
    // never that every wire has its way, and ends with 0. The JSON keeps each wire's reason.
    let o = t.ew(&["route", &p, "--page", "902", "--dry-run", "--json"]);
    let before: results::RouteResult = serde_json::from_str(&stdout(&o)).unwrap();
    let routed: Vec<String> = layout()
        .lines()
        .filter(|l| l.contains("\"$k\":\"committed_route\""))
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|v| v["wire"].as_str().map(str::to_owned))
        .collect();
    std::fs::write(
        &log,
        format!(
            "{{\"$schema\":\"ew.cmdlog/1\",\"label\":\"lengths typed\"}}\n{}\n",
            serde_json::json!({"cmd": "fields.set", "params": {"kind": "connection", "targets": routed,
                "path": "overrides.length", "value": 900_000_000}})
        ),
    )
    .unwrap();
    let o = t.ew(&["apply", &p, &log.to_string_lossy()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let stored = layout();
    let o = t.ew(&["route", &p, "--page", "902", "--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let json: results::RouteResult = serde_json::from_str(&stdout(&o)).unwrap();
    let page = &json.pages[0];
    assert!(json.saved && page.unrouted.is_empty(), "{json:?}");
    assert_eq!(page.typed, before.pages[0].unrouted, "{json:?}");
    assert_ne!(layout(), stored, "their old ways are removed");
    let o = t.ew(&["route", &p, "--page", "902"]);
    let text = stdout(&o);
    assert_eq!(o.status.code(), Some(0), "{text}{}", stderr(&o));
    assert!(
        text.ends_with(" of +CAB keep their entered lengths and have no route.\n")
            && text.lines().count() == 1,
        "{text}"
    );
}
