// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A medium that is made is changed in the window (doc 11 §7), on a copy of the sample whose air supply -201X1 gives
//! "Compressed air" at 6 bar: its pressure in the supply's Properties, its name, pressure and kind in the Medium table,
//! each kept with the medium's other values; and None in the supply's Medium row takes it off.

use crate::common::{Tmp, done, failed};

use ew_viewmodel::ew_api::output::TableEnd;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::properties::RowValue;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

fn sample(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut s, "select.set", json!({"refs": ["tag:-201X1"]}));
    s
}

/// The text of the Properties row `key`; `None` where the sheet has no such row, empty where it has no value.
fn row(s: &ShellModel, key: &str) -> Option<String> {
    let sheet = s.property_grid().sheet().expect("a sheet");
    let mut rows = sheet.sections.iter().flat_map(|x| &x.rows);
    rows.find(|r| r.key == key).map(|r| match &r.value {
        RowValue::One { text, .. } => text.clone(),
        RowValue::Varies { .. } => "varies".to_owned(),
        RowValue::Absent => String::new(),
    })
}

/// The cells of column `column` of a table's rows.
fn cells(s: &mut ShellModel, kind: NavKind, column: &str) -> Vec<String> {
    done(s, "navigator.show", json!({"kind": kind.word(), "on": true}));
    let table = s.nav(kind).and_then(|n| n.table()).expect("the table");
    let at = table.columns.iter().position(|c| c.key == column).expect(column);
    let rows = table.nodes.iter().filter(|n| n.table_row);
    rows.map(|n| n.cells[at].clone()).collect()
}

/// Types `text` in the cell `column` of the first row of the Medium table.
fn type_in_table(s: &mut ShellModel, column: &str, text: &str) {
    done(s, "navigator.show", json!({"kind": "media", "on": true}));
    let table = s.nav(NavKind::Media).and_then(|n| n.table());
    let row = table.expect("the table").nodes[0].key.clone();
    done(
        s,
        "table.set",
        json!({"kind": "media", "rows": [row], "column": column, "value": text}),
    );
}

#[test]
fn the_pressure_of_a_supplys_medium_is_typed_in_its_properties() {
    let tmp = Tmp::new("medium-pressure");
    let mut s = sample(&tmp);
    assert_eq!(
        row(&s, "device/derived.medium").as_deref(),
        Some("Compressed air, 6 bar")
    );
    assert_eq!(row(&s, "medium/p_nom").as_deref(), Some("6"));
    assert!(
        crate::common::topic_keys(&s, None).contains(&"medium/p_nom".to_owned()),
        "beside its Medium row"
    );
    assert_eq!(
        row(&s, "medium/discipline").as_deref(),
        Some("Pneumatic"),
        "no dash"
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "medium/p_nom", "value": "5,5 bar"}),
    );
    assert_eq!(
        row(&s, "device/derived.medium").as_deref(),
        Some("Compressed air, 5.5 bar")
    );
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["5.5", "5.5"]);
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["6", "6"]);
}

#[test]
fn the_medium_table_changes_a_mediums_name_pressure_and_kind() {
    let tmp = Tmp::new("medium-table");
    let mut s = sample(&tmp);
    type_in_table(&mut s, "p_nom", "7");
    type_in_table(&mut s, "medium", "Machine air");
    assert_eq!(cells(&mut s, NavKind::Media, "medium"), ["Machine air"]);
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["7", "7"]);
    assert!(cells(&mut s, NavKind::Air, "consumer").contains(&"Machine air".to_owned()));
    // The kind is offered under Columns; a medium that is a liquid is no air supply.
    done(
        &mut s,
        "table.columns",
        json!({"kind": "media", "show": ["kind"]}),
    );
    type_in_table(&mut s, "kind", "Hydraulic");
    assert_eq!(cells(&mut s, NavKind::Media, "kind"), ["Hydraulic"]);
    assert_eq!(
        cells(&mut s, NavKind::Media, "p_nom"),
        ["7 bar"],
        "its other values stay"
    );
    // The cell takes what it prints, and refuses what is no pressure in words.
    type_in_table(&mut s, "p_nom", "6,5 bar");
    assert_eq!(cells(&mut s, NavKind::Media, "p_nom"), ["6.5 bar"]);
    done(&mut s, "select.set", json!({"refs": ["tag:-201X1"]}));
    let refused = failed(
        &mut s,
        "props.set",
        json!({"row": "medium/p_nom", "value": "high"}),
    );
    assert!(refused.contains("“high” is not a pressure"), "{refused}");
    assert!(!cells(&mut s, NavKind::Air, "consumer").contains(&"Machine air".to_owned()));
}

#[test]
fn none_in_the_medium_row_takes_the_medium_off_the_supply() {
    let tmp = Tmp::new("medium-off");
    let mut s = sample(&tmp);
    done(&mut s, "props.edit", json!({"row": "device/derived.medium"}));
    let choices = s.property_grid().choices().expect("the media").items.clone();
    let none = choices.iter().position(|(w, _)| w == "None").expect("None");
    done(&mut s, "props.choose", json!({ "index": none }));
    assert_eq!(row(&s, "device/derived.medium").as_deref(), Some(""));
    assert_eq!(row(&s, "medium/p_nom"), None);
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["—", "—"]);
    // The medium itself stays in the project, for the supply it belongs to.
    assert_eq!(cells(&mut s, NavKind::Media, "medium"), ["Compressed air"]);
    done(&mut s, "props.edit", json!({"row": "device/derived.medium"}));
    let choices = &s.property_grid().choices().expect("the media").items;
    assert!(!choices.iter().any(|(w, _)| w == "None"), "{choices:?}");

    // A tube whose medium comes through the valves has none of its own to take off.
    done(&mut s, "edit.undo", json!({}));
    let tube = {
        let tables = crate::common::tables(&s);
        let cylinder = (tables.reps.iter())
            .find(|r| r.symbol_key.contains("cylinder") && !r.symbol_key.contains("sensor"));
        let functions = cylinder.expect("a cylinder").functions.clone();
        let at = |e: &TableEnd| matches!(e, TableEnd::Cp { function, .. } if functions.contains(function));
        let line = tables.connections.iter().find(|c| at(&c.a) || at(&c.b));
        line.expect("its tube").id.to_string()
    };
    done(&mut s, "select.set", json!({ "ids": [tube] }));
    assert_eq!(
        row(&s, "connection/derived.medium").as_deref(),
        Some("Compressed air, 6 bar")
    );
    let off = json!({"row": "connection/derived.medium", "value": ""});
    let refused = failed(&mut s, "props.set", off);
    assert!(refused.starts_with("No medium is defined here"), "{refused}");
}

/// The sample with a copy of its air supply, -201X8, on the page: one medium at two supplies, the copy's shown.
fn two_supplies(tmp: &Tmp) -> ShellModel {
    let mut s = sample(tmp);
    done(&mut s, "edit.copy", json!({}));
    done(&mut s, "cursor.set", json!({"x_mm": 60, "y_mm": 60}));
    done(&mut s, "edit.paste_clip", json!({}));
    done(&mut s, "canvas.activate", json!({}));
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "select.set", json!({"refs": ["tag:-201X8"]}));
    s
}

/// The line under the Pressure row and the words of its link.
fn said(s: &ShellModel) -> (Option<String>, Option<String>) {
    let sheet = s.property_grid().sheet().expect("a sheet");
    let mut rows = sheet.sections.iter().flat_map(|x| &x.rows);
    let row = rows.find(|r| r.key == "medium/p_nom").expect("the pressure");
    let link = row.link.as_ref().map(|l| l.label.english());
    (row.note.as_ref().map(ew_viewmodel::ew_api::Text::english), link)
}

/// The pressure of a medium two supplies give is never changed at one of them in silence: its row names the other, the
/// toast says whose circuits changed, and New medium gives this supply the pressure typed for itself alone, the other
/// keeping what it had.
#[test]
fn a_pressure_typed_at_one_of_two_supplies_says_so_and_offers_a_medium_of_its_own() {
    let tmp = Tmp::new("medium-shared");
    let mut s = two_supplies(&tmp);
    let note = "Also applies to -201X1. The pressure changes there too.";
    let shared = (Some(note.to_owned()), Some("New medium".to_owned()));
    assert_eq!(said(&s), shared);
    done(&mut s, "props.set", json!({"row": "medium/p_nom", "value": "4"}));
    let toast = s.notifications().newest_visible().expect("a toast").clone();
    assert_eq!(
        toast.shown(),
        "The circuits of -201X1 and -201X8 now have Compressed air, 4 bar."
    );
    assert_eq!(toast.label("new_medium"), "New medium for -201X8");
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["4", "4"]);

    done(
        &mut s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "new_medium"}),
    );
    assert_eq!(
        row(&s, "device/derived.medium").as_deref(),
        Some("Compressed air 2, 4 bar")
    );
    assert_eq!(said(&s), (None, None), "its own alone");
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["6", "6"]);
    assert_eq!(cells(&mut s, NavKind::Media, "p_nom"), ["6 bar", "4 bar"]);
    // No two media read alike, and the new one's name is typed as any.
    let names = cells(&mut s, NavKind::Media, "medium");
    assert_eq!(names, ["Compressed air", "Compressed air 2"]);
    done(
        &mut s,
        "props.set",
        json!({"row": "medium/name", "value": "Clamping air"}),
    );
    let names = cells(&mut s, NavKind::Media, "medium");
    assert!(names.contains(&"Clamping air".to_owned()), "{names:?}");
    done(&mut s, "edit.undo", json!({}));
    // One step: taken back, the two supplies share the medium as before anything was typed.
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "select.set", json!({"refs": ["tag:-201X8"]}));
    assert_eq!(row(&s, "medium/p_nom").as_deref(), Some("6"));
    assert_eq!(said(&s), shared);

    // The row's own New medium with nothing typed: the medium first, then its pressure, which is this supply's alone.
    done(&mut s, "props.follow", json!({"row": "medium/p_nom"}));
    assert_eq!(
        s.property_grid().edit().expect("the pressure opens").row,
        "medium/p_nom"
    );
    done(&mut s, "props.set", json!({"row": "medium/p_nom", "value": "3"}));
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["6", "6"]);

    // The Medium table says it too, of the medium two supplies give alone.
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "edit.undo", json!({}));
    type_in_table(&mut s, "p_nom", "5");
    let toast = s
        .notifications()
        .newest_visible()
        .expect("a toast")
        .shown()
        .to_owned();
    assert!(
        toast.ends_with("The circuits of -201X1 and -201X8 now have Compressed air, 5 bar."),
        "{toast}"
    );
}

/// In a Dutch window of a comma project a medium's choices and its row write its pressure as the Pressure row does,
/// with a comma; so do the usual media of a project without one.
#[test]
fn a_mediums_pressure_reads_with_a_comma_in_dutch() {
    let tmp = Tmp::new("medium-dutch");
    let mut s = sample(&tmp);
    let languages = json!({"source": "en-GB", "decimal_separator": "comma"});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "project.settings.set", "params": {"member": "languages", "value": languages}}),
    );
    done(&mut s, "view.language", json!({ "value": "nl" }));
    let choices = |s: &mut ShellModel| -> Vec<String> {
        done(s, "props.edit", json!({"row": "device/derived.medium"}));
        let items = s.property_grid().choices().expect("the media").items.clone();
        done(s, "props.cancel", json!({}));
        items.into_iter().map(|(w, _)| w).collect()
    };
    done(
        &mut s,
        "props.set",
        json!({"row": "medium/p_nom", "value": "5,5"}),
    );
    assert_eq!(choices(&mut s)[0], "Perslucht, 5,5 bar");
    let id = {
        let sheet = s.property_grid().sheet().expect("a sheet");
        let mut rows = sheet.sections.iter().flat_map(|x| &x.rows);
        let medium = rows.find(|r| r.key == "device/derived.medium").expect("the row");
        let words: Vec<String> = medium.words.iter().map(ew_viewmodel::strings::render).collect();
        assert_eq!(words, ["Perslucht, 5,5 bar"]);
        let of = sheet.sections.iter().find(|x| x.kind == "medium");
        of.expect("its topic").targets[0].to_string()
    };
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fluid.medium.edit", "params": {"medium": id}}),
    );
    let usual = choices(&mut s);
    assert!(usual.contains(&"Vacuüm, -0,9 bar".to_owned()), "{usual:?}");
}

/// What EW-FL-007 advises ends it: with a default tube chosen for the medium, every tube that its air or its exhaust
/// goes through is specified.
#[test]
fn a_mediums_default_tube_ends_the_finding_that_advised_it() {
    let tmp = Tmp::new("medium-tube-check");
    let mut s = sample(&tmp);
    let unspecified = |s: &mut ShellModel| -> Vec<String> {
        done(s, "messages.show", json!({"on": true}));
        done(s, "messages.check", json!({}));
        let table = s.nav(NavKind::Messages).and_then(|n| n.table());
        let rows = table.expect("the messages").nodes.iter();
        rows.filter(|n| n.cells.get(1).is_some_and(|c| c == "EW-FL-007"))
            .map(|n| n.label.clone())
            .collect()
    };
    assert_eq!(unspecified(&mut s), Vec::<String>::new());
    // The sample's tubes without the tube part each was given.
    done(&mut s, "navigator.show", json!({"kind": "tubes", "on": true}));
    let tubes: Vec<String> = {
        let table = s.nav(NavKind::Tubes).and_then(|n| n.table());
        let rows = table.expect("the tubes").nodes.iter();
        rows.flat_map(|n| n.records.iter().map(ToString::to_string))
            .collect()
    };
    let off = json!({"kind": "connection", "targets": tubes, "path": "tube_part", "value": null});
    done(&mut s, "command.run", json!({"cmd": "fields.set", "params": off}));
    let found = unspecified(&mut s);
    assert!(!found.is_empty(), "each asks for a tube");

    done(&mut s, "select.set", json!({"refs": ["tag:-201X1"]}));
    let tube = json!({"row": "medium/tube_part", "value": "EW-GEN-TUB-6"});
    done(&mut s, "props.set", tube);
    assert_eq!(unspecified(&mut s), Vec::<String>::new(), "of {found:?}");
}

/// EW-FL-007 tells a person to give the medium a default tube: the medium's topic of its supply and the Medium table
/// take one, a tube part of the project or of a library, and every other row of the topic but the ID can be set too.
#[test]
fn a_mediums_default_tube_is_chosen_in_its_topic_and_in_the_table() {
    let tmp = Tmp::new("medium-tube");
    let mut s = sample(&tmp);
    let read_only: Vec<String> = {
        let sheet = s.property_grid().sheet().expect("a sheet");
        let medium = sheet.sections.iter().find(|x| x.kind == "medium");
        let rows = &medium.expect("the medium").rows;
        rows.iter()
            .filter(|r| !r.route.is_editable() && r.key != "medium/id")
            .map(|r| r.key.clone())
            .collect()
    };
    assert_eq!(read_only, Vec::<String>::new());
    assert_eq!(row(&s, "medium/tube_part").as_deref(), Some(""));
    done(&mut s, "props.edit", json!({"row": "medium/tube_part"}));
    let choices = s.property_grid().choices().expect("the tubes").items.clone();
    assert!(
        !choices.is_empty() && choices.iter().all(|(w, _)| w.contains("TUB")),
        "{choices:?}"
    );
    done(&mut s, "props.cancel", json!({}));

    let tube = json!({"row": "medium/tube_part", "value": "EW-GEN-TUB-6"});
    done(&mut s, "props.set", tube);
    assert!(
        row(&s, "medium/tube_part")
            .expect("the row")
            .contains("EW-GEN-TUB-6")
    );
    assert_eq!(cells(&mut s, NavKind::Media, "default_tube"), ["EW-GEN-TUB-6"]);
    type_in_table(&mut s, "default_tube", "");
    assert_eq!(row(&s, "medium/tube_part").as_deref(), Some(""));
    type_in_table(&mut s, "default_tube", "EW-GEN-TUB-6");
    assert_eq!(cells(&mut s, NavKind::Media, "default_tube"), ["EW-GEN-TUB-6"]);
}

/// R2-8: a medium that nothing uses does not appear on the Air consumption and force page or tab, and can be deleted
/// from the Medium table (its menu or Delete on its key column) and from the Fluid navigator (its menu or Delete),
/// previewed and undoable.
#[test]
fn an_unused_medium_is_left_off_air_and_can_be_deleted_from_media_and_fluid() {
    let tmp = Tmp::new("medium-unused-delete");
    let mut s = sample(&tmp);
    done(
        &mut s,
        "fluid.medium_new",
        json!({"name": "Compressed air 4 bar", "p_nom": "4"}),
    );
    // The Medium table lists both media, while Air consumption leaves out the unused one.
    assert_eq!(
        cells(&mut s, NavKind::Media, "medium"),
        ["Compressed air", "Compressed air 4 bar"]
    );
    let air_consumers = cells(&mut s, NavKind::Air, "consumer");
    assert!(
        !air_consumers.iter().any(|c| c == "Compressed air 4 bar"),
        "unused medium on Air tab: {air_consumers:?}"
    );
    assert!(
        air_consumers.iter().any(|c| c == "Compressed air"),
        "used medium stays: {air_consumers:?}"
    );

    // Medium table: context menu offers Delete medium, and Delete on its key column previews deleting it.
    done(&mut s, "navigator.show", json!({"kind": "media", "on": true}));
    let unused_media_node = {
        let table = s
            .nav(NavKind::Media)
            .and_then(|n| n.table())
            .expect("media table");
        table
            .nodes
            .iter()
            .find(|n| n.table_row && n.label == "Compressed air 4 bar")
            .expect("unused row")
            .clone()
    };
    let menu = ew_viewmodel::command_bar::navigator_row_menu(&s, NavKind::Media, &unused_media_node);
    assert!(
        menu.iter().any(|i| i.id == "navigator.delete" && i.enabled),
        "Medium table menu lacks Delete: {menu:?}"
    );
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "media", "keys": [unused_media_node.key]}),
    );
    done(&mut s, "table.clear", json!({"kind": "media"}));
    assert!(s.property_grid().card().is_some(), "delete preview card opened");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(cells(&mut s, NavKind::Media, "medium"), ["Compressed air"]);

    // Undo brings it back; Fluid navigator tree offers Delete in its menu and via Delete key.
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        cells(&mut s, NavKind::Media, "medium"),
        ["Compressed air", "Compressed air 4 bar"]
    );
    done(&mut s, "navigator.show", json!({"kind": "fluid", "on": true}));
    let unused_fluid_node = {
        let table = s.nav(NavKind::Fluid).and_then(|n| n.table()).expect("fluid tree");
        table
            .nodes
            .iter()
            .find(|n| n.label == "Compressed air 4 bar")
            .expect("unused node")
            .clone()
    };
    let fluid_menu = ew_viewmodel::command_bar::navigator_row_menu(&s, NavKind::Fluid, &unused_fluid_node);
    assert!(
        fluid_menu.iter().any(|i| i.id == "navigator.delete" && i.enabled),
        "Fluid navigator menu lacks Delete: {fluid_menu:?}"
    );
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "fluid", "keys": [unused_fluid_node.key]}),
    );
    done(&mut s, "navigator.delete", json!({"kind": "fluid"}));
    assert!(s.property_grid().card().is_some(), "delete preview card opened");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(cells(&mut s, NavKind::Media, "medium"), ["Compressed air"]);
}

/// A Dutch window writes a medium's words, the typed pressure and the worked-out air in the project's decimal mark,
/// whatever the window's language writes.
#[test]
fn a_dutch_window_writes_the_numbers_of_a_medium_and_its_air_in_the_project_s_mark() {
    let tmp = Tmp::new("medium-mark");
    let mut s = sample(&tmp);
    done(
        &mut s,
        "props.set",
        json!({"row": "medium/p_nom", "value": "5.5 bar"}),
    );
    done(&mut s, "view.language", json!({"value": "nl"}));
    for (separator, pressure, words, other) in [
        ("point", "5.5", "Perslucht, 5.5 bar", ','),
        ("comma", "5,5", "Perslucht, 5,5 bar", '.'),
    ] {
        let languages = json!({"source": "en-GB", "decimal_separator": separator});
        done(
            &mut s,
            "command.run",
            json!({"cmd": "project.settings.set", "params": {"member": "languages", "value": languages}}),
        );
        done(&mut s, "select.set", json!({"refs": ["tag:-201X1"]}));
        assert_eq!(row(&s, "device/derived.medium").as_deref(), Some(words));
        assert_eq!(row(&s, "medium/p_nom").as_deref(), Some(pressure));
        done(&mut s, "select.set", json!({"refs": ["tag:-201M1"]}));
        for key in ["device/derived.air.cycle", "device/derived.air.minute"] {
            let said = row(&s, key).expect(key);
            assert!(!said.contains(other), "{separator} {key}: {said}");
        }
        let media = cells(&mut s, NavKind::Tubes, "medium");
        let mut filled = media.iter().filter(|m| m.contains("bar")).peekable();
        assert!(filled.peek().is_some(), "{separator}: {media:?}");
        assert!(filled.all(|m| m == words), "{separator}: {media:?}");
    }
}
