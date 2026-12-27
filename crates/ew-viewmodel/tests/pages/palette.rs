// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The palette (FR-UI-012, NFR-UX-03), on the sample: ranking with the shortcut and the classes of a match,
//! determinism and the disabled tail of a class, the glossary aliases (one row per NFR-DOC-05 term), the recents,
//! the prefixes, the parameter forms, and the describe lines of an open form.

use crate::common;
use ew_viewmodel::key;

use common::{Tmp, done};
use ew_viewmodel::actions::{ACTIONS, PaletteEntry, PaletteRun};
use ew_viewmodel::palette::{FormPlan, form_plan};
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;
use std::path::Path;

fn query(shell: &mut ShellModel, q: &str) -> Vec<PaletteEntry> {
    if shell.palette().is_none() {
        done(shell, "tools.palette", json!({}));
    }
    shell.set_palette_query(q);
    shell.palette_entries()
}

fn ids(entries: &[PaletteEntry]) -> Vec<&str> {
    entries.iter().map(|e| e.id.as_str()).collect()
}

#[test]
fn renum_ranks_both_renumber_actions_first_and_a_subsequence_still_finds() {
    let tmp = Tmp::new("pal-pl1");
    let mut shell = tmp.sample_in(Mode::Gui, true, "103");
    let entries = query(&mut shell, "renum");
    assert_eq!(ids(&entries)[..2], ["devices.renumber", "pages.renumber"]);
    assert_eq!(entries[0].label, "Renumber devices…");
    assert_eq!(entries[1].label, "Renumber pages…");
    // The shortcut text each entry carries (empty for devices.renumber until it has one).
    let shortcut = |id: &str| {
        ACTIONS
            .iter()
            .find(|a| a.id == id)
            .and_then(|a| a.shortcut.first().copied())
            .unwrap_or("")
    };
    assert_eq!(entries[0].shortcut, shortcut("devices.renumber"));
    assert_eq!(entries[1].shortcut, shortcut("pages.renumber"));
    let entries = query(&mut shell, "rnmdv");
    assert_eq!(entries[0].id, "devices.renumber", "{:?}", ids(&entries));
    shell.shutdown();
}

#[test]
fn the_order_is_deterministic_ties_by_label_then_id_and_disabled_last() {
    let tmp = Tmp::new("pal-pl2");
    let mut shell = tmp.sample_in(Mode::Gui, false, "103");
    for q in ["", "page", "re", "zoom", "save"] {
        let a = query(&mut shell, q);
        let b = query(&mut shell, q);
        assert_eq!(a, b, "{q}");
        // Disabled after enabled within a class (doc 16 §15.1): among the entries whose name starts with the query,
        // which are of the first class whatever their aliases (every entry, for the empty query).
        let named: Vec<_> = a
            .iter()
            .filter(|e| ew_viewmodel::palette::class(q, [e.label.as_str()]) == 0)
            .collect();
        let first_disabled = named.iter().position(|e| !e.enabled).unwrap_or(named.len());
        assert!(named[first_disabled..].iter().all(|e| !e.enabled), "{q}");
        assert!(
            a.iter().filter(|e| !e.enabled).all(|e| e.reason.is_some()),
            "{q}: a disabled entry carries its reason"
        );
    }
    // An empty query gives every entry the same score: the enabled ones are in label order (code points of the
    // lower-cased label, then the ID).
    let all = query(&mut shell, "");
    let enabled: Vec<&PaletteEntry> = all.iter().filter(|e| e.enabled).collect();
    for w in enabled.windows(2) {
        let (a, b) = (w[0].label.to_lowercase(), w[1].label.to_lowercase());
        assert!(
            a < b || (a == b && w[0].id < w[1].id),
            "{} before {}",
            w[0].label,
            w[1].label
        );
    }
    // Read-only: Save is listed after the enabled entries, with its reason.
    let save = query(&mut shell, "save");
    let file_save = save.iter().find(|e| e.id == "file.save").unwrap();
    assert!(!file_save.enabled);
    shell.shutdown();
}

/// A command has one name wherever a person meets it, and the search finds it by the words on its buttons: "check
/// project" finds the Check tab's Check project, whose entry reads so (it was "Run checks" in the search, which
/// "check project" did not find), in both languages; "workspaces" finds Load workspace by its button's words.
#[test]
fn the_search_finds_a_command_by_the_words_on_its_button() {
    let tmp = Tmp::new("pal-button-words");
    let mut shell = tmp.sample_in(Mode::Gui, true, "103");
    for (words, label) in [
        ("check project", "Check project"),
        ("project controleren", "Project controleren"),
    ] {
        if words.contains("controleren") {
            assert!(strings::set_locale("nl"));
        }
        let entries = query(&mut shell, words);
        assert!(strings::set_locale("en"));
        assert_eq!(
            entries.first().map(|e| e.id.as_str()),
            Some("messages.check"),
            "{words}"
        );
        assert_eq!(entries[0].label, label);
    }
    let entries = query(&mut shell, "workspaces");
    assert!(
        entries.iter().any(|e| e.id == "view.workspace_load"),
        "Load workspace by its button, Workspaces: {:?}",
        &ids(&entries)[..entries.len().min(6)]
    );
}

/// Searching "supply" finds the electrical supply too, not only the air supply. The
/// supply point (Mark incoming supply..., and Interruption, which draws the points) is found by the words a panel
/// builder types, in both languages; with no point selected the search says what it needs.
#[test]
fn the_supply_point_is_found_by_supply_incoming_feed_and_mains_in_both_languages() {
    let tmp = Tmp::new("pal-supply");
    let mut shell = tmp.sample_in(Mode::Gui, true, "103");
    for word in [
        "supply",
        "incoming",
        "feed",
        "mains",
        "voeding",
        "inkomend",
        "invoeding",
        "net",
    ] {
        let entries = query(&mut shell, word);
        for id in ["supply.place", "ip.supply_in", "tool.ip"] {
            assert!(
                entries.iter().any(|e| e.id == id),
                "{word} -> {id}: {:?}",
                &ids(&entries)[..entries.len().min(6)]
            );
        }
    }
    let entries = query(&mut shell, "mains");
    let supply = entries
        .iter()
        .find(|e| e.id == "ip.supply_in")
        .expect("Mark incoming supply");
    assert!(!supply.enabled, "nothing selected");
    assert!(
        supply
            .reason
            .as_deref()
            .is_some_and(|r| r.contains("interruption points")),
        "{:?}",
        supply.reason
    );
    shell.shutdown();
}

/// Each NFR-DOC-05 term finds its EW action through a glossary alias, one row per term. A term the
/// glossary maps to no listable action is listed here with `None` and fails nothing.
#[test]
fn each_glossary_term_finds_its_action() {
    let tmp = Tmp::new("pal-pl3");
    let mut shell = tmp.sample_in(Mode::Gui, true, "103");
    let rows: &[(&str, Option<&str>)] = &[
        ("folio report", Some("tool.ip")),
        ("interruption point", Some("tool.ip")),
        ("master/slave", Some("tool.place")),
        ("message management", Some("messages.show")),
        ("CDP", Some("tool.marker")),
        ("conductor", Some("tool.wire")),
        ("plot frame", Some("tools.company_standard")),
        ("form", Some("tools.company_standard")),
        ("basic project", Some("file.new")),
        ("element", Some("tool.place")),
        ("function", Some("tool.place")),
        ("device", Some("tool.place_part")),
        ("part", Some("parts.open")),
        // Terms with no action (the glossary keeps their rows; the palette has nothing to run).
        ("update reports", None),
        ("potential definition point", None),
        ("contact image", None),
    ];
    for (term, action) in rows {
        let entries = query(&mut shell, term);
        // A term with no action fails nothing; its query still runs.
        if let Some(id) = action {
            assert!(
                ids(&entries).iter().take(3).any(|e| e == id),
                "{term} → {id}: {:?}",
                &ids(&entries)[..entries.len().min(5)]
            );
        }
    }
    // The headline terms rank their action first.
    for (term, id) in [
        ("folio report", "tool.ip"),
        ("message management", "messages.show"),
        ("CDP", "tool.marker"),
        ("conductor", "tool.wire"),
    ] {
        assert_eq!(query(&mut shell, term)[0].id, id, "{term}");
    }
    shell.shutdown();
}

#[test]
fn an_empty_query_lists_the_recent_actions_first_and_a_shortcut_counts() {
    let tmp = Tmp::new("pal-pl4");
    let mut shell = tmp.sample_in(Mode::Gui, false, "103");
    let run = |shell: &mut ShellModel, q: &str, id: &str| {
        let entries = query(shell, q);
        let at = entries
            .iter()
            .position(|e| e.id == id)
            .unwrap_or_else(|| panic!("{id}"));
        shell.select_palette_entry(at);
        assert_eq!(shell.run_palette_selection(), Outcome::Done, "{id}");
        assert!(shell.palette().is_none() || id == "tools.palette");
    };
    run(&mut shell, "zoom in", "view.zoom_in");
    run(&mut shell, "grid", "view.grid");
    run(&mut shell, "zoom in", "view.zoom_in");
    shell.note_shortcut_use("view.fit_page");
    done(&mut shell, "view.fit_page", json!({}));
    let entries = query(&mut shell, "");
    assert_eq!(ids(&entries)[..3], ["view.fit_page", "view.zoom_in", "view.grid"]);
    // Ten distinct uses: only the eight most recent lead.
    for id in [
        "view.zoom_out",
        "view.zoom_actual",
        "page.next",
        "page.previous",
        "page.first",
        "page.last",
        "view.pan_left",
    ] {
        shell.note_shortcut_use(id);
    }
    let entries = query(&mut shell, "");
    assert_eq!(
        ids(&entries)[..8],
        [
            "view.pan_left",
            "page.last",
            "page.first",
            "page.previous",
            "page.next",
            "view.zoom_actual",
            "view.zoom_out",
            "view.fit_page"
        ]
    );
    // The rest follow in rank order (enabled, then label).
    assert!(entries[8].enabled);
    // A use raises the rank of a non-empty query too: "zoom" now has Zoom in ahead of its label-order place.
    let zoom = query(&mut shell, "zoom");
    assert_eq!(zoom[0].id, "view.zoom_in", "{:?}", ids(&zoom));
    shell.shutdown();
}

#[test]
fn the_prefixes_find_pages_cells_objects_and_rules() {
    let tmp = Tmp::new("pal-pl5");
    let mut shell = tmp.sample_in(Mode::Gui, false, "101");
    // `#103` lists folio 103 first; Enter opens it.
    let pages = query(&mut shell, "#103");
    assert_eq!(pages[0].run, PaletteRun::Page("103".into()));
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    assert_eq!(shell.current_folio(), Some("103"));
    // `#pneu` lists the pneumatics page 201 first, and its section's divider 200.
    let pneu = query(&mut shell, "#pneu");
    let folios: Vec<&str> = pneu
        .iter()
        .filter_map(|e| match &e.run {
            PaletteRun::Page(f) => Some(f.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(folios[0], "201", "{folios:?}");
    assert!(folios.contains(&"200"), "{folios:?}");
    done(&mut shell, "ui.dismiss", json!({}));
    // `:103-A1` opens folio 103 with A1 at the centre.
    done(&mut shell, "page.goto", json!({"folio": "101"}));
    let cell = query(&mut shell, ":103-A1");
    assert_eq!(cell.len(), 1);
    assert_eq!(cell[0].run, PaletteRun::Cell("103-A1".into()));
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    assert_eq!(shell.current_folio(), Some("103"));
    // `@-102` lists -102F1 and -102S1; Enter selects.
    let objects = query(&mut shell, "@-102");
    let labels: Vec<&str> = objects.iter().map(|e| e.label.as_str()).collect();
    assert!(
        labels.contains(&"-102F1") && labels.contains(&"-102S1"),
        "{labels:?}"
    );
    let at = objects.iter().position(|e| e.label == "-102F1").unwrap();
    shell.select_palette_entry(at);
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    assert_eq!(shell.selection().items.len(), 1);
    assert_eq!(shell.current_folio(), Some("102"));
    // `?EW-POT-013` lists the rule with its title; Enter shows Messages filtered to it.
    let rules = query(&mut shell, "?EW-POT-013");
    assert_eq!(rules[0].run, PaletteRun::Rule("EW-POT-013".into()));
    assert!(rules[0].label.starts_with("EW-POT-013 "), "{}", rules[0].label);
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    let describe = shell.describe();
    assert!(describe.contains("EW-POT-013"), "{describe}");
    // `?` also lists the Help menu's actions.
    let help = query(&mut shell, "?about");
    assert!(help.iter().any(|e| e.id == "help.about"));
    // Unknown cell, no object: nothing listed.
    assert!(query(&mut shell, ":999-Z9").is_empty());
    assert!(query(&mut shell, "@zzzz-no-such").is_empty());
    shell.shutdown();
}

/// The search without a prefix ("Search commands and devices") finds a terminal strip, a cable and a
/// device by their tags, after the actions; Enter on one selects it. `>` keeps to the actions.
#[test]
fn the_search_without_a_prefix_finds_strips_cables_and_devices_by_tag() {
    let tmp = Tmp::new("pal-strips");
    let mut shell = tmp.sample_in(Mode::Gui, false, "101");
    for (q, tag) in [("X1031", "-X1031"), ("-101W1", "-101W1"), ("-102F1", "-102F1")] {
        let entries = query(&mut shell, q);
        let labels: Vec<&str> = entries.iter().map(|e| e.label.as_str()).collect();
        assert!(labels.contains(&tag), "{q}: {labels:?}");
        let first_object = entries
            .iter()
            .position(|e| matches!(e.run, PaletteRun::Object { .. }))
            .unwrap();
        assert!(
            entries[first_object..]
                .iter()
                .all(|e| matches!(e.run, PaletteRun::Object { .. })),
            "{q}: the objects follow the actions"
        );
    }
    assert!(
        query(&mut shell, ">X1031")
            .iter()
            .all(|e| matches!(e.run, PaletteRun::Action(_)))
    );
    let entries = query(&mut shell, "-102F1");
    let at = entries.iter().position(|e| e.label == "-102F1").unwrap();
    shell.select_palette_entry(at);
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    assert_eq!(shell.selection().items.len(), 1);
    shell.shutdown();
}

/// A device found by the search on another page: its page shows with it selected, and Properties shows it, as a click
/// on it would (a purchaser found -104E1 from page 102, saw it selected, and Properties kept page 104).
#[test]
fn a_device_found_on_another_page_is_what_properties_shows() {
    let tmp = Tmp::new("pal-props");
    let mut shell = tmp.sample_in(Mode::Gui, false, "102");
    let entries = query(&mut shell, "-104E1");
    let at = entries.iter().position(|e| e.label == "-104E1").expect("-104E1");
    shell.select_palette_entry(at);
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    assert_eq!(shell.current_folio(), Some("104"));
    assert_eq!(shell.selection().items.len(), 1);
    let title = shell
        .property_grid()
        .sheet()
        .expect("a sheet")
        .header
        .title
        .clone();
    assert_eq!(title, "-104E1");
    shell.shutdown();
}

#[test]
fn forms_open_prefilled_run_with_enter_and_a_path_parameter_is_disabled() {
    let tmp = Tmp::new("pal-pl6");
    let mut shell = tmp.sample_in(Mode::Gui, true, "103");
    // devices.renumber: Enter opens its form pre-filled from the defaults; Enter (submit) runs it.
    let entries = query(&mut shell, "renumber devices");
    assert_eq!(entries[0].id, "devices.renumber");
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    assert!(shell.palette().is_none());
    let Some(Dialog::Form(form)) = shell.dialog() else {
        panic!("the renumber form: {:?}", shell.dialog());
    };
    let values: Vec<(&str, &str)> = form
        .fields
        .iter()
        .map(|f| (f.name.as_ref(), f.value.as_str()))
        .collect();
    assert_eq!(values[0], ("scope", "project"));
    assert_eq!(values[2], ("include_frozen", "false"));
    assert_eq!(values[3], ("only_nonconforming", "true"));
    assert_eq!(shell.submit_form(), Outcome::Done);
    // A signature-typed action that needs parameters: an inline form in the palette (pages.sort, by:enum).
    let sort = query(&mut shell, "pages.sort");
    let at = sort
        .iter()
        .position(|e| e.id == "pages.sort")
        .expect("pages.sort is listed");
    assert!(sort[at].enabled, "{:?}", sort[at].reason);
    shell.select_palette_entry(at);
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    let form = shell
        .palette()
        .and_then(|p| p.form.clone())
        .expect("the inline form");
    assert_eq!(form.action, "pages.sort");
    assert_eq!(form.fields[0].value, "folio");
    // The describe text shows the form.
    let describe = shell.describe();
    assert!(describe.contains("  action pages.sort"), "{describe}");
    assert!(describe.contains("  field \"By\": \"folio\""), "{describe}");
    // Escape returns to the list; Enter on the entry opens the form again; a bad value keeps the form with its error.
    done(&mut shell, "ui.dismiss", json!({}));
    assert!(shell.palette().is_some_and(|p| p.form.is_none()));
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    shell.set_palette_field(0, "nope");
    assert!(matches!(shell.run_palette_selection(), Outcome::Failed { .. }));
    assert!(
        shell
            .palette()
            .and_then(|p| p.form.as_ref())
            .is_some_and(|f| f.error.is_some())
    );
    shell.set_palette_field(0, "type");
    assert!(
        shell
            .palette()
            .and_then(|p| p.form.as_ref())
            .is_some_and(|f| f.error.is_none()),
        "editing the row clears the error line"
    );
    assert_eq!(shell.run_palette_selection(), Outcome::Done);
    assert!(shell.palette().is_none());
    // Every action with a path or reference parameter that needs parameters is disabled with the reason; the others
    // that need parameters have a form or the later-version reason.
    let all = query(&mut shell, "");
    for meta in ACTIONS
        .iter()
        .filter(|m| m.needs_parameters() && !m.hidden && !m.headless_only)
    {
        let entry = all
            .iter()
            .find(|e| e.id == meta.id)
            .unwrap_or_else(|| panic!("{} listed", meta.id));
        match form_plan(meta) {
            FormPlan::Disabled(key) => {
                assert!(!entry.enabled, "{}", meta.id);
                assert_eq!(entry.reason.as_deref(), Some(strings::text(key)), "{}", meta.id);
            }
            FormPlan::Form(_) => {}
            FormPlan::Direct => panic!("{} needs parameters", meta.id),
        }
    }
    assert_eq!(
        strings::text(key!("reason-palette-needs-file")),
        "This needs a file or a selection. Use the menu."
    );
    shell.shutdown();
}

/// Doc 16a §6.14, §9.3: a palette row's breadcrumb never repeats its label, and the Language and Page
/// navigator order rows take an icon from the icon set.
#[test]
fn the_breadcrumb_never_repeats_the_row_and_both_rows_have_icons() {
    let find = |id: &str| ACTIONS.iter().find(|a| a.id == id).expect(id);
    let language = find("view.language");
    assert_eq!(ew_viewmodel::actions::breadcrumb(language), "View · Language");
    assert_eq!(ew_viewmodel::actions::breadcrumb_of(language, "Language"), "View");
    assert_eq!(
        (language.icon, find("pages.sort").icon),
        (Some("language"), Some("arrows-sort"))
    );
}

/// Show tips is a switch of the View tab's Show group, lit while tips are on, and the palette's
/// entry says whether it is on, after where it lives, in the UI language.
#[test]
fn show_tips_is_a_view_tab_switch_and_the_palette_says_its_state() {
    use ew_viewmodel::command_bar::{Group, Tab, command_bar_of};
    let tmp = Tmp::new("pal-ft1367");
    let mut shell = tmp.sample_in(Mode::Gui, true, "103");
    let button = |shell: &ShellModel| {
        command_bar_of(shell, Tab::View)
            .groups
            .into_iter()
            .find(|g| g.group == Group::Show)
            .expect("the Show group")
            .buttons
            .into_iter()
            .find(|b| b.id == "view.tips")
            .expect("Show tips in the Show group")
    };
    let tips = |shell: &mut ShellModel| {
        query(shell, "tips")
            .into_iter()
            .find(|e| e.id == "view.tips")
            .expect("the Show tips entry")
            .breadcrumb
    };
    done(&mut shell, "view.tips", json!({"on": false}));
    assert!(!button(&shell).checked);
    assert_eq!(
        tips(&mut shell),
        "View \u{b7} Show \u{b7} Off, Enter switches it on"
    );
    done(&mut shell, "view.tips", json!({"on": true}));
    assert!(button(&shell).checked);
    assert_eq!(
        tips(&mut shell),
        "View \u{b7} Show \u{b7} On, Enter switches it off"
    );
    assert!(strings::set_locale("nl"));
    let nl = tips(&mut shell);
    assert!(strings::set_locale("en"));
    assert_eq!(nl, "Beeld \u{b7} Tonen \u{b7} Aan, Enter zet het uit");
    shell.shutdown();
}

/// Re-import QElectroTech project… is the button of the Project tab's Import group; the sources of an import are in File ▸
/// Import… alone.
#[test]
fn reimport_is_the_one_button_of_the_import_group() {
    use ew_viewmodel::command_bar::{Group, Tab, command_bar_of};
    let tmp = Tmp::new("pal-ft1388");
    let shell = tmp.sample_in(Mode::Gui, true, "103");
    let ids: Vec<&str> = command_bar_of(&shell, Tab::Project)
        .groups
        .into_iter()
        .find(|g| g.group == Group::Import)
        .expect("the Import group")
        .buttons
        .iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(
        ids,
        ["file.reimport_qet"],
        "no button per source: File ▸ Import… takes every file"
    );
}

/// No action a person can start from the command search answers "Missing parameter": each action listed there with
/// parameters, started bare on the sample with page 103's whole drawing selected, runs, asks for what it needs in its
/// form or refuses in words (Move to page answered "Missing parameter `folio`." and asked for nothing). Each in a fresh
/// shell with its own settings, so that one action's dialog or close leaves the next its own start. A bare start
/// writes nothing into the project, so the actions of a shard open one writable copy of the sample in turn, and the
/// shard ends by finding that copy byte for byte the sample still. The actions are dealt over [`BARE_SHARDS`]
/// tests, since every action opens the sample anew and their number grows: `shard` takes every action whose place
/// in the table leaves that remainder.
fn bare_actions_that_answer_missing_parameter(shard: usize) -> Vec<String> {
    let probe = strings::format(key!("error-missing-param"), &["\u{1}"]);
    let missing = probe.split('\u{1}').next().unwrap_or_default().to_owned();
    let mut answered = Vec::new();
    let copy = Tmp::new(&format!("pal-bare-{shard}"));
    let dir = copy.sample_copy();
    common::copy_dir(Path::new(common::SAMPLE), &dir);
    for (_, meta) in ACTIONS
        .iter()
        .filter(|m| !m.hidden && !m.headless_only && !m.params.is_empty())
        .enumerate()
        .filter(|(i, _)| i % BARE_SHARDS == shard)
    {
        let tmp = Tmp::new(&format!("pal-bare-{}", meta.id));
        let mut shell = tmp.empty_shell(Mode::Gui);
        done(
            &mut shell,
            "file.open",
            json!({"dir": dir.to_string_lossy(), "read_only": false}),
        );
        done(&mut shell, "page.goto", json!({"folio": "103"}));
        done(&mut shell, "edit.select_all", json!({}));
        let entries = query(&mut shell, meta.id);
        let Some(at) = entries.iter().position(|e| e.id == meta.id) else {
            continue;
        };
        shell.select_palette_entry(at);
        if let Outcome::Failed { message } = shell.run_palette_selection()
            && message.starts_with(&missing)
        {
            answered.push(format!("{}: {message}", meta.id));
        }
        shell.shutdown();
    }
    assert!(
        common::files(&dir) == common::files(Path::new(common::SAMPLE)),
        "a bare start wrote into the project: its actions need a copy each again"
    );
    answered
}

/// Over how many tests the bare starts are dealt.
const BARE_SHARDS: usize = 4;

#[test]
fn no_action_started_bare_from_the_command_search_answers_missing_parameter_shard_1_of_4() {
    assert_eq!(
        bare_actions_that_answer_missing_parameter(0),
        Vec::<String>::new()
    );
}

#[test]
fn no_action_started_bare_from_the_command_search_answers_missing_parameter_shard_2_of_4() {
    assert_eq!(
        bare_actions_that_answer_missing_parameter(1),
        Vec::<String>::new()
    );
}

#[test]
fn no_action_started_bare_from_the_command_search_answers_missing_parameter_shard_3_of_4() {
    assert_eq!(
        bare_actions_that_answer_missing_parameter(2),
        Vec::<String>::new()
    );
}

#[test]
fn no_action_started_bare_from_the_command_search_answers_missing_parameter_shard_4_of_4() {
    assert_eq!(
        bare_actions_that_answer_missing_parameter(3),
        Vec::<String>::new()
    );
}

/// "station view" lists Station view… first: its name starts with the query (doc 16
/// §15.1). With a station selected Station view… runs on it, where it was greyed "use its menu"; without one it stays greyed
/// with that reason.
#[test]
fn rack_leads_its_query_and_runs_on_the_selected_station() {
    use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
    let tmp = Tmp::new("pal-rack");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    let entries = query(&mut s, "station view");
    assert_eq!(entries[0].id, "plc.rack_editor", "{:?}", ids(&entries));
    assert!(!entries[0].enabled, "no station selected");
    assert_eq!(
        entries[0].reason.as_deref(),
        Some(strings::text(key!("reason-palette-needs-file")))
    );
    done(&mut s, "ui.dismiss", json!({}));
    let reps: Vec<String> = s
        .canvas()
        .expect("page 104")
        .page()
        .tables
        .reps
        .iter()
        .filter(|r| r.device.is_some())
        .map(|r| r.id.to_string())
        .collect();
    let station = reps.into_iter().find(|rep| {
        done(&mut s, "select.set", json!({"ids": [rep]}));
        canvas_menu(&s, MenuSpot::Object, None)
            .iter()
            .any(|i| i.id == "plc.rack_editor")
    });
    assert!(station.is_some(), "the CPU's symbol on 104");
    let entries = query(&mut s, "station view");
    assert_eq!(entries[0].id, "plc.rack_editor", "{:?}", ids(&entries));
    assert!(entries[0].enabled, "{:?}", entries[0].reason);
    assert_eq!(s.run_palette_selection(), Outcome::Done);
    assert!(s.palette().is_none());
    assert_eq!(
        s.station_page_folio(),
        Some("104"),
        "the station's view, over its page"
    );
    s.shutdown();
}

/// Rack… runs from the palette on the station the selection gives, whichever way the station was selected: its
/// symbol on the page shown, its record (`select.set`, the palette's `@` entry), its row of the PLC panel opened, its
/// row of Devices while another page shows. What fits a thing is built in one place, so the palette offers what the
/// thing's own menu offers wherever the selection met it.
#[test]
fn rack_runs_on_the_station_however_it_is_selected() {
    use ew_viewmodel::ew_api::output::NavRole;
    use ew_viewmodel::navigators::NavKind;
    fn rack_runs(s: &mut ShellModel, how: &str) {
        let entries = query(s, "station view");
        assert_eq!(entries[0].id, "plc.rack_editor", "{how}: {:?}", ids(&entries));
        assert!(entries[0].enabled, "{how}: {:?}", entries[0].reason);
        assert_eq!(s.run_palette_selection(), Outcome::Done, "{how}");
        assert!(s.station_page_folio().is_some(), "{how}: the station's view");
        done(s, "ui.dismiss", json!({}));
    }
    let tmp = Tmp::new("pal-rack-ways");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    // Its record, by its tag.
    done(&mut s, "select.set", json!({"refs": ["tag:-104A1"]}));
    let station = s.selection().items[0].0.to_string();
    rack_runs(&mut s, "the record");
    // The palette's object entry.
    done(&mut s, "page.goto", json!({"folio": "104"}));
    done(&mut s, "select.set", json!({"ids": []}));
    let entries = query(&mut s, "@-104A1");
    let at = entries
        .iter()
        .position(|e| matches!(&e.run, PaletteRun::Object { record, .. } if *record == station))
        .expect("the station's object entry");
    s.select_palette_entry(at);
    assert_eq!(s.run_palette_selection(), Outcome::Done);
    rack_runs(&mut s, "the palette's object entry");
    let row_of = |s: &ShellModel, kind: NavKind, role: NavRole| {
        let t = s.nav(kind).and_then(|n| n.table()).expect("the rows");
        t.nodes
            .iter()
            .find(|n| {
                n.role == role
                    && n.records.first().map(ToString::to_string).as_deref() == Some(station.as_str())
            })
            .map(|n| n.key.clone())
            .expect("the station's row")
    };
    // Its row of the PLC panel, opened.
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "navigator.show", json!({"kind": "plc"}));
    let row = row_of(&s, NavKind::Plc, NavRole::Station);
    done(&mut s, "navigator.open", json!({"kind": "plc", "key": row}));
    rack_runs(&mut s, "the PLC row");
    // Its row of Devices while page 101 shows.
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "navigator.show", json!({"kind": "devices"}));
    let row = row_of(&s, NavKind::Devices, NavRole::Device);
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "devices", "keys": [row]}),
    );
    assert_eq!(s.current_folio(), Some("101"), "another page shows");
    rack_runs(&mut s, "the Devices row");
    s.shutdown();
}

/// Attach modules without a station, with the station selected, is aimed at it and says the station's own reason (no card waits), where it
/// said to use its menu; Safety data… (`plc.module_safety`) with a card selected runs on the card.
#[test]
fn attach_cards_and_module_safety_take_the_selected_station_and_card() {
    let tmp = Tmp::new("pal-plc-aimed");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    done(&mut s, "select.set", json!({"refs": ["tag:-104A1"]}));
    let entries = query(&mut s, "attach modules");
    let attach = entries
        .iter()
        .find(|e| e.id == "plc.attach_cards")
        .expect("Attach modules without a station");
    let needs = strings::text(key!("reason-palette-needs-file"));
    assert!(!attach.enabled);
    assert!(
        attach.reason.as_deref().is_some_and(|r| r != needs),
        "{:?}",
        attach.reason
    );
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "select.set", json!({"refs": ["tag:-104A1-A1"]}));
    let entries = query(&mut s, "safety data");
    assert_eq!(entries[0].id, "plc.module_safety", "{:?}", ids(&entries));
    assert!(entries[0].enabled, "{:?}", entries[0].reason);
    assert_eq!(s.run_palette_selection(), Outcome::Done);
    assert!(s.palette().is_none());
    s.shutdown();
}
