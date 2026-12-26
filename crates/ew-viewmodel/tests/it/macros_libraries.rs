// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Macros and Libraries navigators in the shell on copies of the sample with a fixture user
//! library. The detail of the PSU macro, the model half of inserting it (the PSU macro on folio 106 from the
//! navigator: the card lists the conflicts, Apply is one undo step; the whole block with its interruption points lists
//! the pairings and is refused by EW-CORE-052), Save as macro… (writes into a user library, refuses a system
//! library and refuses headless), Update… (the bulk card of `library.update`), Make variable, and `navigator.show`
//! (shows the pane asked for).

use crate::common;
use ew_viewmodel::key;
use ew_viewmodel::shell::parts::dialogs::PartsCardOrigin;

use std::path::Path;

use common::{Tmp, done, refused, row_key, user_library};
use ew_api::library::{LibraryTiers, Registry};
use ew_viewmodel::layout::PaneKind;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::CardOrigin;
use ew_viewmodel::shell::cabinet::dialogs::CabinetOrigin;
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellConfig, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

/// A shell in `mode` with the tiers `t` and a writable copy of the sample (`copy` names the copy's directory) on
/// `folio`.
fn shell_with(tmp: &Tmp, copy: &str, mode: Mode, t: &LibraryTiers, folio: &str) -> ShellModel {
    let dir = tmp.0.join(copy);
    if !dir.exists() {
        common::copy_dir(Path::new(common::SAMPLE), &dir);
    }
    let config = ShellConfig::in_dir(&tmp.0.join(format!("config-{copy}")), "0.0.0-test")
        .with_libraries(Some(t.clone()));
    let mut shell = ShellModel::new(mode, config);
    done(
        &mut shell,
        "file.open",
        json!({"dir": dir.to_string_lossy(), "read_only": false}),
    );
    done(&mut shell, "page.goto", json!({ "folio": folio }));
    shell
}

/// The IDs of folio 101's supply and power supply block: with `ips`, every representation, connection and junction;
/// without, the interruption points left out.
fn psu_ids(shell: &ShellModel, ips: bool) -> Vec<String> {
    let tables = &shell.canvas().expect("a page").page().tables;
    tables
        .reps
        .iter()
        .filter(|r| ips || r.device.is_some())
        .map(|r| r.id)
        .chain(tables.connections.iter().map(|c| c.id))
        .chain(tables.junctions.iter().map(|j| j.id))
        .map(|id| id.to_string())
        .collect()
}

/// Saves folio 101's supply and power supply block (`ips`: with its interruption points) as the macro `name` into
/// "Mine" through Save
/// as macro… in the window.
fn save_psu(shell: &mut ShellModel, name: &str, ips: bool) {
    done(shell, "page.goto", json!({"folio": "101"}));
    let ids = psu_ids(shell, ips);
    done(shell, "select.set", json!({ "ids": ids }));
    done(
        shell,
        "macros.save",
        json!({"name": name, "library": "Mine", "description": "The supply and the 24 V power supply", "confirm": true}),
    );
}

/// A new folio 106 after 105, shown.
fn add_folio_106(shell: &mut ShellModel) {
    done(shell, "page.goto", json!({"folio": "101"}));
    done(
        shell,
        "page.new",
        json!({"folio": "106", "type": "multi_line", "title": "Power Supply 6"}),
    );
    done(shell, "page.goto", json!({"folio": "106"}));
}

/// The number of representations of the page on show.
fn reps_on_show(shell: &ShellModel) -> usize {
    shell.canvas().map_or(0, |c| c.page().tables.reps.len())
}

/// A macro a person saved, clicked in the Macros navigator, shows its own sheet in Properties (FT-2530): its name as the
/// title, its description and its devices, each read-only, and never "Object no longer exists".
#[test]
fn a_clicked_macro_shows_its_sheet_in_properties() {
    use ew_viewmodel::properties::{RowValue, find_row};
    let tmp = Tmp::new("macros-props");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    save_psu(&mut shell, "PSU 24 V DC", false);
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    let key = row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU 24 V DC");
    done(
        &mut shell,
        "navigator.select",
        json!({"kind": "macros", "keys": [key]}),
    );
    let sheet = shell.property_grid().sheet().expect("the macro's sheet");
    assert_eq!(sheet.missing, 0, "nothing reads as gone");
    assert_eq!(sheet.header.title, "PSU 24 V DC");
    let text = |row: &str| match &find_row(sheet, row).unwrap_or_else(|| panic!("{row}")).1.value {
        RowValue::One { text, .. } => text.clone(),
        other => panic!("{row}: {other:?}"),
    };
    assert_eq!(
        text("macro/derived.item_description"),
        "The supply and the 24 V power supply"
    );
    assert_eq!(text("macro/derived.item_library"), "Mine");
    assert!(text("macro/derived.item_devices").contains("-G1"));
    let (_, row) = find_row(sheet, "macro/derived.item_name").expect("the name row");
    assert!(!row.route.is_editable(), "no command sets a macro's name");
    // Edit there says whose the value is: its library's, not computed from the drawing.
    assert_eq!(
        refused(
            &mut shell,
            "props.action",
            json!({"row": "macro/derived.item_name", "action": "edit"})
        ),
        "reason-row-library"
    );
}

/// The Macros navigator lists the saved PSU macro under "User" and its detail shows its name, version,
/// library, its thumbnail drawn from the scene and the devices of the block.
#[test]
fn the_macros_navigator_shows_the_psu_macro_and_its_detail() {
    let tmp = Tmp::new("macros-ui1");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    save_psu(&mut shell, "PSU 24 V DC", false);
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    let key = row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU 24 V DC");
    row_key(&shell, NavKind::Macros, NavRole::Tier, "User");
    done(&mut shell, "navigator.row", json!({"kind": "macros", "key": key}));
    let d = shell.macro_detail().expect("the detail of the cursor row");
    assert_eq!(d.name, "PSU 24 V DC");
    assert_eq!(d.version, "1.0.0");
    assert_eq!(d.library.english(), "Mine");
    assert!(d.thumbnail.is_none(), "no stored thumbnail asset");
    // The main switch, the breaker and the power supply of folio 101, besides the strip's terminals.
    for tag in ["-Q1", "-F1", "-G1"] {
        assert!(d.devices.iter().any(|x| x == tag), "{tag}: {:?}", d.devices);
    }

    // The detail's thumbnail is drawn from the scene.
    let th = shell.macro_thumbnail().expect("a drawn thumbnail");
    assert!(th.region[0] < th.region[2] && th.region[1] < th.region[3]);
    assert!(d.devices.iter().any(|x| x.starts_with("-G")), "{:?}", d.devices);
    // The describe text names the navigator and its rows' roles in words.
    let text = ew_viewmodel::describe::describe(&shell);
    for word in ["macros", "tier", "macro"] {
        assert!(
            text.split_whitespace()
                .any(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '_') == word),
            "{word}"
        );
    }
    done(&mut shell, "navigator.show", json!({"kind": "libraries"}));
    let first = ew_viewmodel::describe::describe(&shell);
    // Then the cursor on an installed library's row, so its row shows among the 50 shown whatever the number of copies
    // the project holds above it.
    let library = shell
        .nav(NavKind::Libraries)
        .and_then(|n| n.table())
        .and_then(|t| t.nodes.iter().find(|n| n.role == NavRole::Library))
        .expect("an installed library")
        .key
        .clone();
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "libraries", "key": library}),
    );
    let text = first + &ew_viewmodel::describe::describe(&shell);
    for word in ["libraries", "library", "project_copies", "library_copy"] {
        assert!(
            text.split_whitespace()
                .any(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '_') == word),
            "{word}"
        );
    }
}

/// The Macros navigator's own words read in the reader's language: the tier a macro stands under, its Kind cell and
/// the kind its detail names.
#[test]
fn the_macros_navigators_words_read_in_the_readers_language() {
    let tmp = Tmp::new("macros-words");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    save_psu(&mut shell, "PSU 24 V DC", false);
    let mut seen = Vec::new();
    for language in ["en", "nl"] {
        done(&mut shell, "view.language", json!({ "value": language }));
        done(&mut shell, "navigator.show", json!({"kind": "macros"}));
        let table = shell
            .nav(NavKind::Macros)
            .and_then(|n| n.table())
            .cloned()
            .expect("the Macros navigator's table");
        let kind = table
            .columns
            .iter()
            .position(|c| c.key == "kind")
            .expect("the Kind column");
        let node = |role: NavRole, key: &str| {
            table
                .nodes
                .iter()
                .find(|n| n.role == role && n.key.ends_with(key))
                .unwrap_or_else(|| panic!("the row {key}"))
        };
        let row = table
            .nodes
            .iter()
            .find(|n| n.role == NavRole::Macro && n.label == "PSU 24 V DC")
            .expect("the macro's row");
        seen.push((
            node(NavRole::Tier, "tier:user").label.clone(),
            row.cells[kind].clone(),
            strings::render(&detail_of(&mut shell, "PSU 24 V DC").kind),
        ));
    }
    done(&mut shell, "view.language", json!({ "value": "en" }));
    assert_eq!(
        seen,
        [
            ("User".to_owned(), "Window".to_owned(), "Window".to_owned()),
            ("Gebruiker".to_owned(), "Venster".to_owned(), "Venster".to_owned()),
        ]
    );
}

/// A navigator row's key and the number of its records.
type CopyRow = (String, usize);

/// The keys and records of the Libraries navigator's copy rows: those nothing in the project uses (their records the
/// copy alone) and those devices use (the copy and its devices).
fn copy_rows(shell: &ShellModel) -> (Vec<CopyRow>, Vec<CopyRow>) {
    let table = shell
        .nav(NavKind::Libraries)
        .and_then(|n| n.table())
        .expect("the Libraries table");
    let rows: Vec<CopyRow> = (table.nodes.iter())
        .filter(|n| n.role == NavRole::LibCopy)
        .map(|n| (n.key.clone(), n.records.len()))
        .collect();
    rows.into_iter().partition(|(_, records)| *records == 1)
}

/// Selects the navigator rows `keys` of `kind`: the property sheet it shows.
fn selected(
    shell: &mut ShellModel,
    kind: &str,
    keys: &[&str],
) -> ew_viewmodel::ew_api::output::PropertySheet {
    done(shell, "navigator.select", json!({"kind": kind, "keys": keys}));
    shell.property_grid().sheet().cloned().expect("a sheet")
}

/// Library items picked together read as records picked together (FT-2530): two copies nothing uses, two macros, a copy
/// that devices use (the copy and its devices), and a mixed selection of those, each with its count and nothing read as
/// gone; two macros share the rows they share, a row they differ in reads how many values it varies over.
#[test]
fn library_items_picked_together_read_as_records_picked_together() {
    use ew_viewmodel::properties::{RowValue, find_row};
    let tmp = Tmp::new("library-items-together");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    save_psu(&mut shell, "PSU 24 V DC", false);
    save_psu(&mut shell, "PSU block", true);
    done(&mut shell, "props.show", json!({"on": true}));

    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    let a = row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU 24 V DC");
    let b = row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU block");
    let sheet = selected(&mut shell, "macros", &[&a, &b]);
    assert_eq!((sheet.missing, sheet.header.items), (0, 2), "{:?}", sheet.header);
    let value = |row: &str| {
        find_row(&sheet, row)
            .unwrap_or_else(|| panic!("{row}"))
            .1
            .value
            .clone()
    };
    assert!(matches!(value("macro/derived.item_library"), RowValue::One { text, .. } if text == "Mine"));
    assert!(matches!(
        value("macro/derived.item_name"),
        RowValue::Varies { count: 2, .. }
    ));

    done(&mut shell, "navigator.show", json!({"kind": "libraries"}));
    let (unused, used) = copy_rows(&shell);
    let [(c1, _), (c2, _), ..] = unused.as_slice() else {
        panic!("two copies nothing uses: {unused:?}")
    };
    let sheet = selected(&mut shell, "libraries", &[c1, c2]);
    assert_eq!((sheet.missing, sheet.header.items), (0, 2), "{:?}", sheet.header);

    let (u, records) = used.first().expect("a copy devices use");
    let sheet = selected(&mut shell, "libraries", &[u]);
    assert_eq!(
        (sheet.missing, sheet.header.items),
        (0, *records),
        "{:?}",
        sheet.header
    );

    let sheet = selected(&mut shell, "libraries", &[c1, u]);
    assert_eq!(
        (sheet.missing, sheet.header.items),
        (0, records + 1),
        "{:?}",
        sheet.header
    );
}

/// A macro clicked by the macro tool past the right edge of the drawing area, and one dropped there by `macros.place`,
/// stand inside the area with every symbol's body: the macro tool takes the one rule of what a tool puts down over the
/// macro's whole extent (doc 06 window edges, item 2).
#[test]
fn a_macro_put_down_past_the_right_edge_stands_inside_the_drawing_area() {
    let tmp = Tmp::new("macros-edge");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    save_psu(&mut shell, "PSU 24 V DC", false);
    add_folio_106(&mut shell);
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    let core = row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU 24 V DC");
    let area = ew_viewmodel::tools::area::drawing_area(shell.canvas().unwrap().page()).expect("a frame grid");
    let inside = |b: [i64; 4]| area[0] <= b[0] && area[1] <= b[1] && b[2] <= area[2] && b[3] <= area[3];
    for by_tool in [true, false] {
        let rev = shell.revision();
        if by_tool {
            done(
                &mut shell,
                "navigator.open",
                json!({"kind": "macros", "key": core}),
            );
            assert_eq!(shell.tool().name(), "macro");
            done(&mut shell, "canvas.press", json!({"x_mm": 285.0, "y_mm": 100.0}));
            done(
                &mut shell,
                "canvas.release",
                json!({"x_mm": 285.0, "y_mm": 100.0}),
            );
        } else {
            done(
                &mut shell,
                "macros.place",
                json!({"key": core, "x_mm": 285.0, "y_mm": 100.0}),
            );
        }
        done(&mut shell, "preview.apply", json!({}));
        assert_ne!(shell.revision(), rev, "placed");
        let t = &shell.canvas().unwrap().page().tables;
        assert!(!t.reps.is_empty());
        for r in &t.reps {
            assert!(
                inside(r.body),
                "{} body {:?} inside {area:?}",
                r.symbol_key,
                r.body
            );
        }
        done(&mut shell, "edit.undo", json!({}));
    }
}

/// Enter on the macro row arms the macro tool; its click on folio 106 opens the `macro` card
/// with no conflicts; Apply is one undo step. The whole block with its interruption points lists the pairings of
/// L-1 and N-1 and is refused by EW-CORE-052 (Apply fails with the rule's text and the card stays).
#[test]
fn insert_the_psu_macro_on_folio_106_from_the_navigator() {
    let tmp = Tmp::new("macros-ui2");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    save_psu(&mut shell, "PSU 24 V DC", false);
    save_psu(&mut shell, "PSU block", true);
    add_folio_106(&mut shell);
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));

    // The whole block: the pairings, the refusal.
    let block = row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU block");
    done(
        &mut shell,
        "navigator.open",
        json!({"kind": "macros", "key": block}),
    );
    assert_eq!(shell.tool().name(), "macro");
    done(
        &mut shell,
        "macros.place",
        json!({"key": block, "x_mm": 100.0, "y_mm": 100.0}),
    );
    let card = shell.property_grid().card().expect("the macro card");
    let CardOrigin::Parts(PartsCardOrigin::Macro(m)) = &card.origin else {
        panic!("a macro card: {:?}", card.origin)
    };
    assert!(card.preview.result.is_err(), "EW-CORE-052 refuses the block");
    // The card leads with what blocks the apply in words, not with the rule code, which
    // follows as secondary text; no conflict row repeats the lead.
    let lead = card.failed_lead().expect("the failed card's lead");
    assert!(
        !lead.text.starts_with("EW-") && !lead.text.starts_with("failed:"),
        "{lead:?}"
    );
    assert!(!lead.text.contains("EW-CORE-052"), "{lead:?}");
    assert!(lead.text.contains(&m.conflicts.len().to_string()), "{lead:?}");
    assert_eq!(lead.rule.as_deref(), Some("EW-CORE-052"));
    assert!(
        m.conflict_lines().iter().all(|c| *c != lead.text),
        "{:?}",
        m.conflicts
    );
    let summary = ew_viewmodel::script::card_summary(&shell).expect("the card's line");
    assert!(summary.starts_with(&lead.text), "{summary}");
    // The transcript's `pending` line names the rule and ends with the conflicts.
    assert!(summary.contains("EW-CORE-052"), "{summary}");
    for name in ["24V", "0V"] {
        assert!(
            summary.contains(&format!("Interruption point {name}: there are 2 source points")),
            "{summary}"
        );
    }
    // Folio 101's points are sources: each copy is a second source of its name.
    for name in ["1L1", "0V"] {
        assert!(
            m.conflict_lines()
                .iter()
                .any(|c| c.contains(name) && c.contains("2 source points")),
            "{name}: {:?}",
            m.conflicts
        );
    }
    assert!(matches!(
        shell.dispatch("preview.apply", &json!({})),
        Outcome::Failed { .. }
    ));
    assert!(shell.property_grid().card().is_some(), "the refused card stays");
    done(&mut shell, "preview.cancel", json!({}));

    // The core macro: Enter, a click, the card, Apply as one undo step.
    let core = row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU 24 V DC");
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "macros", "key": core}),
    );
    done(&mut shell, "navigator.open", json!({"kind": "macros"}));
    assert_eq!(shell.tool().name(), "macro");
    let before = reps_on_show(&shell);
    done(&mut shell, "canvas.press", json!({"x_mm": 100.0, "y_mm": 100.0}));
    done(
        &mut shell,
        "canvas.release",
        json!({"x_mm": 100.0, "y_mm": 100.0}),
    );
    assert_eq!(shell.tool().name(), "select", "the tool returns to Select");
    let card = shell.property_grid().card().expect("the macro card");
    let CardOrigin::Parts(PartsCardOrigin::Macro(m)) = &card.origin else {
        panic!("a macro card")
    };
    assert!(
        card.preview.result.is_ok(),
        "{:?}",
        card.preview.result.as_ref().err()
    );
    assert!(m.conflicts.is_empty(), "{:?}", m.conflicts);
    let summary = ew_viewmodel::script::card_summary(&shell).expect("the card's line");
    assert!(
        summary.contains("Insert macro") && summary.contains("No conflicts"),
        "{summary}"
    );
    assert!(shell.layout().panes().contains(&PaneKind::Preview));
    let rev = shell.revision().unwrap();
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(shell.revision(), Some(rev + 1), "one transaction");
    assert!(reps_on_show(&shell) > before);
    // What the macro put on the page is selected, as after a paste.
    let selected = shell.selection().items.clone();
    let reps = &shell.canvas().unwrap().page().tables.reps;
    let inserted = reps
        .iter()
        .filter(|r| selected.iter().any(|e| e.0 == r.id))
        .count();
    assert_eq!(inserted, reps_on_show(&shell) - before, "{selected:?}");
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(reps_on_show(&shell), before, "one undo step removes the macro");
}

/// The macro card of the whole block keeps the session's conflicts, among them the refusal of EW-CORE-052 with the
/// finding's text by key: after a language switch its lead and its rows read in Dutch, the rule's finding among them,
/// and back in English they read as they did.
#[test]
fn a_macro_card_with_conflicts_follows_the_language() {
    let tmp = Tmp::new("macros-nl");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    save_psu(&mut shell, "PSU block", true);
    add_folio_106(&mut shell);
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    let block = row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU block");
    done(
        &mut shell,
        "navigator.open",
        json!({"kind": "macros", "key": block}),
    );
    done(
        &mut shell,
        "macros.place",
        json!({"key": block, "x_mm": 100.0, "y_mm": 100.0}),
    );
    let said = |shell: &ShellModel| {
        let card = shell.property_grid().card().expect("the macro card");
        let CardOrigin::Parts(PartsCardOrigin::Macro(m)) = &card.origin else {
            panic!("a macro card: {:?}", card.origin)
        };
        let lead = card.failed_lead().expect("the refused card's lead").text;
        let mut lines = vec![lead];
        lines.extend(m.conflict_lines());
        lines
    };
    let english = said(&shell);
    assert!(
        english.len() > 2,
        "a lead, the refusal and the pairings: {english:?}"
    );
    done(&mut shell, "view.language", json!({"value": "nl"}));
    let dutch = said(&shell);
    done(&mut shell, "view.language", json!({"value": "en"}));
    assert_eq!(said(&shell), english);
    assert_eq!(dutch.len(), english.len());
    for (en, nl) in english.iter().zip(&dutch) {
        assert_ne!(en, nl, "a conflict row left in English: {english:?} {dutch:?}");
    }
}

/// Save as macro… writes into a user library (the Macros navigator shows the macro at once); a system library
/// refuses; headless the action refuses (a library write is a front-end operation); without a name the window opens
/// the dialog, whose OK is the confirmation.
#[test]
fn save_as_macro_writes_a_user_library_and_refuses_a_system_one() {
    let tmp = Tmp::new("macros-ui3");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    let ids = psu_ids(&shell, false);
    done(&mut shell, "select.set", json!({ "ids": ids }));
    // The system library refuses before anything is written.
    let system = refused(
        &mut shell,
        "macros.save",
        json!({"name": "PSU", "library": "ElektraWatt starter library", "confirm": true}),
    );
    assert_eq!(system, "reason-library-read-only");
    // The refusal leaves its reason in the window's banner.
    assert_eq!(
        shell.banner(),
        Some(strings::text(key!("reason-library-read-only")))
    );
    // The dialog: prefilled with the first writable library; OK saves. The insertion point is a typed length.
    done(&mut shell, "macros.save", json!({"x_mm": "10 cm", "y_mm": 60.0}));
    let Some(Dialog::Form(f)) = shell.dialog() else {
        panic!("the Save as macro dialog")
    };
    assert_eq!(f.action, "macros.save");
    let library = f.fields.iter().find(|x| x.name == "library").unwrap();
    assert_eq!(library.value, "Mine");
    let x = f.fields.iter().find(|x| x.name == "x_mm").unwrap();
    assert_eq!(x.value, "100");
    done(
        &mut shell,
        "macros.save",
        json!({"name": "PSU 24 V DC", "library": "Mine"}),
    );
    assert!(shell.dialog().is_none());
    row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU 24 V DC");
    // Headless: refused.
    let mut headless = shell_with(&tmp, "b", Mode::Headless, &t, "101");
    let ids = psu_ids(&headless, false);
    done(&mut headless, "select.set", json!({ "ids": ids }));
    let reason = refused(
        &mut headless,
        "macros.save",
        json!({"name": "PSU", "library": "Mine", "confirm": true}),
    );
    assert_eq!(reason, "reason-library-write-window");
}

/// A name with no letter or digit gives no key and is refused in words before any write (the library
/// directory is as it was); a typed key still saves it. A Greek name is a key now, so the refused name is `--`.
#[test]
fn a_name_that_gives_no_key_is_refused_before_any_write() {
    let tmp = Tmp::new("macros-nokey");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    let ids = psu_ids(&shell, false);
    done(&mut shell, "select.set", json!({ "ids": ids }));
    let listing = |root: &Path| -> Vec<String> {
        let mut out: Vec<String> = walk(root)
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        out.sort();
        out
    };
    let before = listing(&t.user);
    let reason = refused(
        &mut shell,
        "macros.save",
        json!({"name": "--", "library": "Mine", "confirm": true}),
    );
    assert_eq!(reason, "reason-macro-no-key");
    assert_eq!(listing(&t.user), before, "nothing written");
    done(
        &mut shell,
        "macros.save",
        json!({"name": "Ωμέγα", "key": "omega", "library": "Mine", "confirm": true}),
    );
    assert_ne!(listing(&t.user), before, "a typed key saves the macro");
}

/// A refused save keeps the typed name in the dialog's Name field, with the reason under
/// the fields (the window check's empty field came from a script step that passed the name as a parameter, not
/// through the field).
#[test]
fn a_refused_save_keeps_the_typed_name() {
    let tmp = Tmp::new("macros-keepname");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    let ids = psu_ids(&shell, false);
    done(&mut shell, "select.set", json!({ "ids": ids }));
    done(&mut shell, "macros.save", json!({}));
    shell.set_form_field("name", "--");
    shell.set_form_field("library", "Mine");
    assert!(matches!(shell.submit_form(), Outcome::Refused { .. }));
    let Some(Dialog::Form(form)) = shell.dialog() else {
        panic!("the dialog stays open");
    };
    let name = form.fields.iter().find(|f| f.name == "name").unwrap();
    assert_eq!(name.value, "--", "the name stays");
    assert!(form.error.is_some(), "the reason under the fields");
}

/// Save with an empty library field and no writable library installed says so, not "no library called \"\"".
#[test]
fn save_without_a_writable_library_names_the_reason() {
    let tmp = Tmp::new("macros-nowritable");
    let t = common::library_tiers(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    let ids = psu_ids(&shell, false);
    done(&mut shell, "select.set", json!({ "ids": ids }));
    let reason = refused(&mut shell, "macros.save", json!({"name": "PSU", "confirm": true}));
    assert_eq!(reason, "reason-no-writable-library");
}

/// Every file under `root`, recursively (none when it does not exist).
fn walk(root: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return out;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// Make variable: the process tag row of -101G1 becomes the variable `process_tag` of the next save, which the
/// detail then lists.
#[test]
fn make_variable_binds_a_property_row() {
    let tmp = Tmp::new("macros-var");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    done(&mut shell, "select.set", json!({"refs": ["tag:-101G1"]}));
    done(&mut shell, "props.show", json!({"on": true}));
    done(
        &mut shell,
        "props.make_variable",
        json!({"row": "device/process_tag", "name": "pt"}),
    );
    assert_eq!(shell.macro_variables().len(), 1);
    assert_eq!(shell.macro_variables()[0].field, "device.process_tag");
    assert_eq!(shell.macro_variables()[0].ty, "process_tag");
    save_psu(&mut shell, "PSU with tag", false);
    assert!(shell.macro_variables().is_empty(), "a save takes the variables");
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    let key = row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU with tag");
    done(&mut shell, "navigator.row", json!({"kind": "macros", "key": key}));
    let d = shell.macro_detail().unwrap();
    assert!(d.variables.iter().any(|v| v.name == "pt"), "{:?}", d.variables);
}

/// With the frames' and title block's copies without a source, Update… of every copy refuses (no
/// update); the libraries stand in words, the badge of a copy without a source is "Only in this project".
#[test]
fn update_refuses_without_an_update_and_badges_are_words() {
    let tmp = Tmp::new("macros-ui4");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    done(&mut shell, "navigator.show", json!({"kind": "libraries"}));
    let rows = shell.shown_rows(NavKind::Libraries);
    assert!(rows.iter().any(|r| r.label == "Mine"), "the user library");
    assert_eq!(
        refused(&mut shell, "libraries.update", json!({})),
        "reason-no-updates"
    );
    let key = row_key(&shell, NavKind::Libraries, NavRole::LibCopy, "Title block QET A4");
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "libraries", "key": key}),
    );
    // The cursor row's detail, in words, the key secondary.
    let detail = shell.library_copy_detail().expect("the copy's detail");
    assert_eq!(detail.name, "Title block QET A4");
    assert_eq!(detail.key, "ew.titleblock.qet-a4");
    assert_eq!(detail.state.english(), "Only in this project");
    let row = shell
        .shown_rows(NavKind::Libraries)
        .into_iter()
        .find(|r| r.key == key)
        .expect("the title block's row on show");
    assert_eq!(row.badges, ["Only in this project"]);
    assert_eq!(
        shell.dispatch("libraries.update", &json!({"keys": [key]})),
        Outcome::refused(key!("reason-no-updates"))
    );
}

/// A copy no installed library holds is
/// "Only in this project" in the State column, in the UI language (Dutch here), with a hover text that says it is no
/// fault and cannot be updated; with the cursor on it Update… has nothing to update.
#[test]
fn a_copy_only_in_the_project_says_so_in_both_languages() {
    let tmp = Tmp::new("macros-only-here");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    assert!(strings::set_locale("nl"));
    done(&mut shell, "navigator.show", json!({"kind": "libraries"}));
    let key = row_key(&shell, NavKind::Libraries, NavRole::LibCopy, "Title block QET A4");
    let state = {
        let table = shell.nav(NavKind::Libraries).and_then(|n| n.table()).unwrap();
        let col = table.columns.iter().position(|c| c.key == "state").unwrap();
        let node = table.nodes.iter().find(|n| n.key == key).unwrap();
        (
            node.cells[col].clone(),
            node.facets
                .iter()
                .rev()
                .find(|(f, _)| f == "state")
                .unwrap()
                .1
                .clone(),
        )
    };
    assert_eq!(state.0, "Alleen in dit project");
    let tip = ew_viewmodel::navigators::library_state_tip(&state.1).expect("a hover text");
    assert!(tip.contains("geen fout"), "{tip}");
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "libraries", "key": key}),
    );
    assert_eq!(shell.libraries_update_count(), 0);
    assert!(strings::set_locale("en"));
}

/// `navigator.show` of a navigator already docked behind another tab shows it.
#[test]
fn navigator_show_shows_the_pane_asked_for() {
    let tmp = Tmp::new("macros-ft720b");
    let mut shell = tmp.sample_in(Mode::Gui, false, "101");
    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    done(&mut shell, "navigator.show", json!({"kind": "connections"}));
    assert_eq!(
        shell.layout().shown_in_place_of(PaneKind::Pages),
        Some(PaneKind::Navigator(NavKind::Connections))
    );
    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    assert_eq!(
        shell.layout().shown_in_place_of(PaneKind::Pages),
        Some(PaneKind::Navigator(NavKind::Devices))
    );
}

/// The company libraries of the settings key `libraries.company` are the company tier: a library in a
/// directory the settings name stands under "Company", writable, in the Libraries navigator, and Save as macro…
/// writes into it. A relative path is read against the settings' directory.
#[test]
fn company_libraries_of_the_settings_are_the_company_tier() {
    let tmp = Tmp::new("macros-company");
    let (t, _) = user_library(&tmp.0);
    let company = tmp.0.join("config-a").join("shared");
    let mut reg = Registry::open(&t).unwrap();
    reg.create(&company.join("plant.ewlib"), "plant", "Plant standard", "CC0-1.0")
        .unwrap();
    drop(reg);
    std::fs::write(
        tmp.0.join("config-a").join("settings.toml"),
        "version = 1\n\n[libraries]\ncompany = [\"shared\"]\n",
    )
    .unwrap();
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    done(&mut shell, "navigator.show", json!({"kind": "libraries"}));
    let tier = row_key(&shell, NavKind::Libraries, NavRole::Tier, "Company");
    let lib = row_key(&shell, NavKind::Libraries, NavRole::Library, "Plant standard");
    assert!(lib.starts_with(&format!("{tier}/")), "{lib} under {tier}");
    let ids = psu_ids(&shell, false);
    done(&mut shell, "select.set", json!({ "ids": ids }));
    done(
        &mut shell,
        "macros.save",
        json!({"name": "PSU plant", "library": "Plant standard", "confirm": true}),
    );
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    let m = row_key(&shell, NavKind::Macros, NavRole::Macro, "PSU plant");
    assert!(m.starts_with("tier:company/"), "{m}");
}

/// Make variable is an entry of the property row's actions menu: the process tag row of -101G1 lists it
/// after the row's own actions, and choosing it remembers the row as a variable of the next save; a row of several
/// records does not list it.
#[test]
fn make_variable_is_in_the_row_menu() {
    use ew_viewmodel::properties::RowMenuItem;
    let tmp = Tmp::new("macros-rowmenu");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    done(&mut shell, "select.set", json!({"refs": ["tag:-101G1"]}));
    done(&mut shell, "props.show", json!({"on": true}));
    done(
        &mut shell,
        "props.category",
        json!({"category": "more", "expanded": true}),
    );
    done(&mut shell, "props.row", json!({"to": "device/process_tag"}));
    let menu = shell.row_menu("device/process_tag");
    let at = menu
        .iter()
        .position(|i| *i == RowMenuItem::MakeVariable)
        .unwrap_or_else(|| panic!("Make variable in {menu:?}"));
    assert_eq!(at, menu.len() - 1, "after the row's own actions: {menu:?}");
    assert_eq!(
        ew_viewmodel::properties::menu_label(RowMenuItem::MakeVariable),
        "Make variable"
    );
    done(&mut shell, "props.row_menu", json!({}));
    done(&mut shell, "props.choose", json!({ "index": at }));
    assert!(shell.property_grid().popup().is_none(), "the menu closes");
    assert_eq!(shell.macro_variables().len(), 1);
    assert_eq!(shell.macro_variables()[0].field, "device.process_tag");
    // Two devices: the row stands for two records, so no Make variable.
    done(
        &mut shell,
        "select.set",
        json!({"refs": ["tag:-101G1", "tag:-101F1"]}),
    );
    let menu = shell.row_menu("device/process_tag");
    assert!(!menu.contains(&RowMenuItem::MakeVariable), "{menu:?}");
}

/// Saves the selection `ids` of folio 101 as the macro `name` into "Mine" with `description`.
fn save_ids(shell: &mut ShellModel, name: &str, ids: Vec<String>, description: &str) {
    done(shell, "page.goto", json!({"folio": "101"}));
    done(shell, "select.set", json!({ "ids": ids }));
    done(
        shell,
        "macros.save",
        json!({"name": name, "library": "Mine", "description": description, "confirm": true}),
    );
}

/// The copy IDs of the `library.update` card on show.
fn card_copies(shell: &ShellModel) -> Vec<String> {
    let card = shell.property_grid().card().expect("the Update… card");
    assert_eq!(card.preview.name, "library.update");
    assert!(
        card.preview.result.is_ok(),
        "{:?}",
        card.preview.result.as_ref().err()
    );
    let mut ids: Vec<String> = card.preview.command["copies"]
        .as_array()
        .expect("the copies")
        .iter()
        .map(|c| c["id"].as_str().expect("a copy ID").to_owned())
        .collect();
    ids.sort();
    ids
}

/// Update…: with two macro copies that have an update (both macros re-saved after their
/// insertion), Update… previews the copies named by `keys`, else the marked copies, else the copy under the cursor,
/// else every copy with an update; Apply makes both copies current.
#[test]
fn update_previews_keys_then_marked_then_cursor_then_all() {
    let tmp = Tmp::new("macros-update");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    let all = psu_ids(&shell, false);
    let devices_only: Vec<String> = {
        let tables = &shell.canvas().expect("a page").page().tables;
        tables
            .reps
            .iter()
            .filter(|r| r.device.is_some())
            .map(|r| r.id.to_string())
            .collect()
    };
    save_ids(&mut shell, "Macro A", all.clone(), "first");
    save_ids(&mut shell, "Macro B", devices_only.clone(), "first");
    add_folio_106(&mut shell);
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    for (name, x) in [("Macro A", 60.0), ("Macro B", 220.0)] {
        let key = row_key(&shell, NavKind::Macros, NavRole::Macro, name);
        done(
            &mut shell,
            "macros.place",
            json!({"key": key, "x_mm": x, "y_mm": 60.0}),
        );
        done(&mut shell, "preview.apply", json!({}));
    }
    save_ids(&mut shell, "Macro A", all, "second");
    save_ids(&mut shell, "Macro B", devices_only, "second");
    done(&mut shell, "navigator.show", json!({"kind": "libraries"}));
    let a = row_key(&shell, NavKind::Libraries, NavRole::LibCopy, "Macro A");
    let b = row_key(&shell, NavKind::Libraries, NavRole::LibCopy, "Macro B");
    let copy_of = |key: &str| key.rsplit("copy:").next().unwrap().to_owned();
    let (ca, cb) = (copy_of(&a), copy_of(&b));
    let mut both = vec![ca.clone(), cb.clone()];
    both.sort();

    // All: no keys, nothing marked, no cursor row; Update… says it updates both.
    assert_eq!(shell.libraries_update_count(), 2);
    done(&mut shell, "libraries.update", json!({}));
    assert_eq!(card_copies(&shell), both, "every copy with an update");
    done(&mut shell, "preview.cancel", json!({}));
    // The cursor.
    done(
        &mut shell,
        "navigator.row",
        json!({"kind": "libraries", "key": b}),
    );
    done(&mut shell, "libraries.update", json!({}));
    assert_eq!(
        card_copies(&shell),
        std::slice::from_ref(&cb),
        "the cursor's copy"
    );
    done(&mut shell, "preview.cancel", json!({}));
    // Marked over the cursor.
    done(
        &mut shell,
        "navigator.mark",
        json!({"kind": "libraries", "key": a}),
    );
    done(&mut shell, "libraries.update", json!({}));
    assert_eq!(card_copies(&shell), std::slice::from_ref(&ca), "the marked copy");
    done(&mut shell, "preview.cancel", json!({}));
    // Keys over the marks.
    done(&mut shell, "libraries.update", json!({"keys": [b]}));
    assert_eq!(card_copies(&shell), [cb], "the copies named");
    done(&mut shell, "preview.cancel", json!({}));
    // Apply on both: one transaction, then nothing left to update.
    done(&mut shell, "libraries.update", json!({"keys": [a, b]}));
    // The card counts the two copies wherever it counts: its summary, its Changes list, the status bar, the button.
    assert_eq!(shell.preview_summary().as_deref(), Some("2 library items"));
    assert_eq!(shell.preview_pane().entities().len(), 2);
    assert_eq!(
        ew_viewmodel::status::waiting_text(&shell).as_deref(),
        Some("2 changes not applied yet")
    );
    let rev = shell.revision().unwrap();
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(shell.revision(), Some(rev + 1), "one transaction");
    assert_eq!(
        shell.toast().map(|t| t.text.as_str()),
        Some("2 library items updated."),
        "the two items it changed"
    );
    assert_eq!(
        refused(&mut shell, "libraries.update", json!({"keys": [a, b]})),
        "reason-no-updates"
    );
}

/// What the open card says, read as the window draws it: its summary line, the notices of the Preview tab (an update's
/// copies and their changes, a move's lines), and the part card's statements.
fn card_said(shell: &ShellModel) -> Vec<String> {
    let mut out = vec![ew_viewmodel::script::card_summary(shell).expect("the card's line")];
    out.extend(shell.preview_pane().notices().iter().map(|n| n.text()));
    if let Some(CardOrigin::Cabinet(CabinetOrigin::Part(p))) = shell.property_grid().card().map(|c| &c.origin)
    {
        out.push(strings::render(&p.title));
        out.extend(p.fields.iter().map(|(member, ..)| strings::render(member)));
        out.extend(p.boxes.iter().chain(&p.drawn).map(strings::render));
    }
    out
}

/// The card on show reads in Dutch after `view.language`, each line (but a name in `names`) otherwise than in English, and in English again
/// after the switch back as it did.
fn reads_in_dutch(shell: &mut ShellModel, at_least: usize, names: &[&str]) {
    let english = card_said(shell);
    assert!(english.len() > at_least, "the card says something: {english:?}");
    done(shell, "view.language", json!({"value": "nl"}));
    let dutch = card_said(shell);
    done(shell, "view.language", json!({"value": "en"}));
    assert_eq!(card_said(shell), english);
    assert_eq!(dutch.len(), english.len());
    for (en, nl) in english.iter().zip(&dutch) {
        if !names.contains(&en.as_str()) {
            assert_ne!(en, nl, "a line left in English: {english:?} {dutch:?}");
        }
    }
}

/// Update…'s card keeps what each copy changes under its name as keyed texts and the devices it draws otherwise: after
/// a language switch they read in Dutch.
#[test]
fn an_update_library_card_follows_the_language() {
    let tmp = Tmp::new("macros-update-nl");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    let all = psu_ids(&shell, false);
    save_ids(&mut shell, "Macro A", all.clone(), "first");
    add_folio_106(&mut shell);
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    let key = row_key(&shell, NavKind::Macros, NavRole::Macro, "Macro A");
    done(
        &mut shell,
        "macros.place",
        json!({"key": key, "x_mm": 60.0, "y_mm": 60.0}),
    );
    done(&mut shell, "preview.apply", json!({}));
    save_ids(&mut shell, "Macro A", all, "second");
    done(&mut shell, "navigator.show", json!({"kind": "libraries"}));
    done(&mut shell, "libraries.update", json!({}));
    assert!(
        matches!(
            shell.property_grid().card().map(|c| &c.origin),
            Some(CardOrigin::Bulk { .. })
        ),
        "the Update… card"
    );
    reads_in_dutch(&mut shell, 1, &["Macro A"]);
}

/// Another cabinet for the enclosure -UC1: the card of the part dialog's choice, opened as the window opens it (an own
/// enclosure part saved, the device selected, Choose part…, the part picked), keeps its title, the sizes that change and
/// what lies outside as keyed texts: after a language switch they read in Dutch.
#[test]
fn a_part_card_follows_the_language() {
    let tmp = Tmp::new("part-card-nl");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    done(&mut shell, "parts.new", json!({"start": "enclosure"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "EX-CAB \"S\""),
        ("sections.enclosure.width", "400"),
        ("sections.enclosure.height", "500"),
        ("sections.enclosure.depth", "200"),
    ] {
        done(&mut shell, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut shell, "parts.save", json!({}));
    done(&mut shell, "parts.back", json!({}));
    done(&mut shell, "page.goto", json!({"folio": "902"}));
    done(&mut shell, "select.set", json!({"refs": ["tag:-UC1"]}));
    done(&mut shell, "part.choose", json!({}));
    done(&mut shell, "part.pick", json!({"part": "EX-CAB \"S\""}));
    assert!(
        matches!(
            shell.property_grid().card().map(|c| &c.origin),
            Some(CardOrigin::Cabinet(CabinetOrigin::Part(_)))
        ),
        "the cabinet's card: {:?}",
        shell.property_grid().card().map(|c| &c.origin)
    );
    reads_in_dutch(&mut shell, 3, &[]);
}

/// The sentence after an update counts the items it changed (a copy is an item), and says so when it changed none, never "1".
#[test]
fn the_update_sentence_says_when_nothing_needed_updating() {
    let said = |n| strings::format_count(ew_viewmodel::count_key!("toast-libraries-updated"), n);
    assert_eq!(said(0), "No library item needed updating.");
    assert_eq!(said(1), "1 library item updated.");
    assert_eq!(said(3), "3 library items updated.");
}

/// The detail of the Macros navigator's row `name`.
fn detail_of(shell: &mut ShellModel, name: &str) -> ew_api::output::MacroDetail {
    done(shell, "navigator.show", json!({"kind": "macros"}));
    let key = row_key(shell, NavKind::Macros, NavRole::Macro, name);
    done(shell, "navigator.row", json!({"kind": "macros", "key": key}));
    shell.macro_detail().expect("the detail").clone()
}

/// Save as macro… takes a kind and an insertion point. The dialog offers the kind (window with a
/// selection, with the insertion point's fields) and page when only pages are marked (no insertion point); a window
/// macro saved with an insertion point at the sheet's corner has its records right of and below the anchor, where the
/// selection's own anchor puts it at the records' corner; a page macro saves the marked pages and lists as "Page".
#[test]
fn save_as_macro_takes_kind_insertion_point_and_marked_pages() {
    let tmp = Tmp::new("macros-kind");
    let (t, _) = user_library(&tmp.0);
    let mut shell = shell_with(&tmp, "a", Mode::Gui, &t, "101");
    let ids = psu_ids(&shell, false);
    done(&mut shell, "select.set", json!({ "ids": ids }));
    // The dialog: kind window, the insertion point's fields.
    done(&mut shell, "macros.save", json!({}));
    let Some(Dialog::Form(f)) = shell.dialog() else {
        panic!("the Save as macro dialog")
    };
    let field = |n: &str| f.fields.iter().find(|x| x.name == n).map(|x| x.value.clone());
    assert_eq!(field("kind").as_deref(), Some("window"));
    assert!(field("x_mm").is_some() && field("y_mm").is_some());
    done(&mut shell, "ui.dismiss", json!({}));
    // Default anchor, then an insertion point near the sheet's corner (the dialog's texts), the records staying on the
    // thumbnail's page: off it a text takes another place, and the two extents are not of the same texts.
    save_ids(&mut shell, "PSU anchored", ids.clone(), "default anchor");
    done(&mut shell, "select.set", json!({ "ids": ids }));
    done(
        &mut shell,
        "macros.save",
        json!({"name": "PSU corner", "library": "Mine", "x_mm": "25.4", "y_mm": "25.4", "confirm": true}),
    );
    let mut extent = |name: &str| {
        detail_of(&mut shell, name);
        shell.macro_thumbnail().and_then(|t| t.extent).expect("an extent")
    };
    let anchored = extent("PSU anchored");
    let corner = extent("PSU corner");
    assert!(
        anchored[0] <= 0,
        "the selection's anchor is at its records: {anchored:?}"
    );
    assert!(
        corner[0] > 0 && corner[1] > 0,
        "the records lie right of and below the corner: {corner:?}"
    );
    // To a nanometre: the sheet's frame map rounds.
    let width = |e: [i64; 4]| e[2] - e[0];
    assert!(
        (width(corner) - width(anchored)).abs() <= 1,
        "the same records: {corner:?} {anchored:?}"
    );
    // A bad coordinate is refused in words.
    done(&mut shell, "page.goto", json!({"folio": "101"}));
    done(&mut shell, "select.set", json!({ "ids": ids }));
    assert!(matches!(
        shell.dispatch(
            "macros.save",
            &json!({"name": "PSU bad", "library": "Mine", "x_mm": "left", "y_mm": "1", "confirm": true})
        ),
        Outcome::Failed { .. }
    ));
    // Page macro: mark folio 101 in the Pages navigator.
    done(&mut shell, "select.set", json!({ "ids": [] }));
    done(&mut shell, "navigator.show", json!({"kind": "pages"}));
    let k101 = {
        let rows = shell.page_rows();
        shell
            .navigator_rows()
            .into_iter()
            .find(|r| matches!(r.kind, ew_viewmodel::navigator::RowKind::Page(i) if rows[i].folio == "101"))
            .map(|r| r.key)
            .expect("the row of 101")
    };
    done(&mut shell, "pages.row", json!({ "key": k101 }));
    done(&mut shell, "navigator.mark", json!({"kind": "pages"}));
    assert!(!shell.navigator().marked().is_empty(), "101 is marked");
    done(&mut shell, "macros.save", json!({}));
    let Some(Dialog::Form(f)) = shell.dialog() else {
        panic!("the Save as macro dialog")
    };
    assert_eq!(
        f.fields
            .iter()
            .find(|x| x.name == "kind")
            .map(|x| x.value.as_str()),
        Some("page")
    );
    assert!(
        f.fields.iter().all(|x| x.name != "x_mm"),
        "a page macro has no insertion point"
    );
    done(&mut shell, "ui.dismiss", json!({}));
    done(
        &mut shell,
        "macros.save",
        json!({"name": "Power supply page", "library": "Mine", "kind": "page", "confirm": true}),
    );
    let d = detail_of(&mut shell, "Power supply page");
    assert_eq!(d.kind.english(), "Page");
    // The detail carries the macro's key, which the window shows after the kind.
    assert_eq!(d.key, "power-supply-page");
    assert!(d.devices.iter().any(|x| x.starts_with("-G")), "{:?}", d.devices);
    // Folios by name.
    done(
        &mut shell,
        "macros.save",
        json!({"name": "Two pages", "library": "Mine", "kind": "page", "pages": ["101", "103"], "confirm": true}),
    );
    assert_eq!(detail_of(&mut shell, "Two pages").kind.english(), "Page");
}
