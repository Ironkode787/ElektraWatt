// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Import… of Parts, the doors (doc 07 §3.6, §5.9), as the headless action `parts.import`: a maker's table of his own
//! parts mapped to the declared fields as the set's first step, the set in the list as This import (new, the same,
//! refused with why), the map changed and the set following, Save writing My parts and the map for its source, with or
//! without a project; File ▸ Import… of a table going on to Parts; a refused table; the window's file dialog. The
//! picker lists a project's parts by maker and number.

use crate::common;

use std::path::{Path, PathBuf};

use common::{Tmp, done, refused};
use ew_api::Session;
use ew_api::import::read_parts_tables;
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::{Mode, Outcome, Prompt, ShellConfig, ShellModel};
use ew_viewmodel::tools::PickerRow;
use serde_json::json;

const VERSION: &str = "0.0.0-test";

fn table_parts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tables/parts.csv")
}

/// A shell whose person has a user folder under `tmp` (My parts is made there on the first Save).
fn with_my_parts(tmp: &Tmp, mode: Mode) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    ShellModel::new(mode, tmp.config().with_libraries(Some(mine)))
}

/// A maker's table of his own parts: a cabinet, a terminal, a row without a part number.
const TABLE: &str = "Maker;Article;Kind;Description;W;H;D;Price
Example;ENC-8-10-3;enclosure;Wall enclosure 800 x 1000 x 300 mm;800;1000;300;412.00
Example;FT-4;terminal;Feed-through terminal 4 mm2, screw;6.2;60;45;1.10
Example;;rail;Rail 35 x 15 mm, 2 m;;;;9.00
";

fn table(tmp: &Tmp) -> PathBuf {
    let file = tmp.0.join("example-parts.csv");
    std::fs::write(&file, TABLE).unwrap();
    file
}

/// The lines of the describe text that start with `prefix` (after their indent).
fn lines_with(shell: &ShellModel, prefix: &str) -> Vec<String> {
    shell
        .describe()
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}

/// A table goes into Parts as a set: its columns pre-filled where a header names a field, the price not imported;
/// the sizes mapped, the set follows; Save writes the new parts into My parts and saves the map for the source.
#[test]
fn a_maker_s_table_comes_into_parts_as_a_set_and_save_writes_my_parts() {
    let tmp = Tmp::new("parts-set-flow");
    let file = table(&tmp);
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    assert_eq!(shell.screen(), ew_viewmodel::shell::Screen::Parts);
    let place = shell.parts_place().expect("Parts");
    assert_eq!(place.scope, ew_viewmodel::ew_api::parts::PartScope::Import);
    // Maker, Kind and Description name their fields; Article, W, H and D are his to map.
    let columns = lines_with(&shell, "column ");
    assert!(
        columns.contains(&"column \"Maker\" \"Example\" manufacturer".to_owned()),
        "{columns:?}"
    );
    assert!(
        columns.contains(&"column \"Price\" \"412.00\" -".to_owned()),
        "{columns:?}"
    );
    assert_eq!(
        lines_with(&shell, "refused \""),
        ["refused \"Map a column to Identity \u{25b8} Part number\""]
    );
    for (column, member) in [
        ("Article", "part_number"),
        ("W", "width"),
        ("H", "height"),
        ("D", "depth"),
    ] {
        done(
            &mut shell,
            "parts.map",
            json!({"column": column, "member": member}),
        );
    }
    assert!(lines_with(&shell, "refused \"").is_empty());
    assert_eq!(
        lines_with(&shell, "set \""),
        ["set \"example-parts.csv\" new 2 changed 0 same 0 refused 1"]
    );
    // The refused row stands first. The cabinet and the terminal come in without what a list or a check needs of them,
    // said once for both.
    assert_eq!(
        [lines_with(&shell, "\"Row "), lines_with(&shell, "\"2 parts")].concat(),
        [
            "\"Row 4 cannot be imported: it has no part number. Enter one in the file and read it again, or leave the row out.\"",
            "\"2 parts come in without data that a list or a check needs: ENC-8-10-3, FT-4. Each is marked Incomplete in the list, and Ready for says what it lacks.\"",
        ]
    );
    // The cabinet's row shows its outer size as it will be.
    done(&mut shell, "parts.open", json!({"row": 0}));
    assert!(
        lines_with(&shell, "as-it-will-be sections.enclosure.width")
            .contains(&"as-it-will-be sections.enclosure.width \"800 mm\"".to_owned()),
        "{}",
        shell.describe()
    );
    // A field that is no choice of the column is refused.
    let out = shell.dispatch("parts.map", &json!({"column": "Price", "member": "price"}));
    assert!(matches!(out, Outcome::Failed { .. }), "{out:?}");
    done(&mut shell, "parts.save", json!({}));
    assert!(shell.import_set().is_none(), "the set went into My parts");
    assert_eq!(
        common::state(&shell)["toast"]["text"],
        "example-parts.csv saved to My parts: 2 new, 0 changed."
    );
    done(
        &mut shell,
        "parts.find",
        json!({"text": "ENC-8-10-3", "scope": "mine"}),
    );
    assert!(
        shell
            .parts_place()
            .unwrap()
            .found
            .iter()
            .any(|f| f.offer.part_number == "ENC-8-10-3")
    );
    // Nothing went into the project: a project takes a part when a device uses it.
    assert!(!shell.can_undo());
    // The map is saved for the source and fills the next table of it: the same parts, now the same.
    let (map, _) =
        ew_api::catalog::load_column_map(&tmp.0.join("config"), "example-parts").expect("the map is saved");
    assert_eq!(map.header(&ew_api::catalog::Member::field("width")), Some("W"));
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    assert_eq!(
        lines_with(&shell, "set \""),
        ["set \"example-parts.csv\" new 0 changed 0 same 2 refused 1"]
    );
    assert_eq!(
        refused(&mut shell, "parts.save", json!({})),
        "reason-set-nothing-new"
    );
    done(&mut shell, "parts.discard", json!({}));
    assert!(shell.import_set().is_none());
    shell.shutdown();
}

/// With no project the place over the libraries alone takes the table; a read-only project shows the set and refuses
/// its Save in words.
#[test]
fn a_set_is_saved_without_a_project_and_refused_on_a_read_only_one() {
    let tmp = Tmp::new("parts-set-alone");
    let file = table(&tmp);
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    assert!(shell.parts_without_project());
    done(
        &mut shell,
        "parts.map",
        json!({"column": "Article", "member": "part_number"}),
    );
    done(&mut shell, "parts.save", json!({}));
    assert!(!shell.has_project(), "no project is made");
    shell.shutdown();

    let tmp = Tmp::new("parts-set-read-only");
    let file = table(&tmp);
    let mut shell = tmp.sample_shell("101");
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    done(
        &mut shell,
        "parts.map",
        json!({"column": "Article", "member": "part_number"}),
    );
    assert_eq!(refused(&mut shell, "parts.save", json!({})), "reason-read-only");
    shell.shutdown();
}

/// File ▸ Import… of a table that names its maker and number goes on to Parts.
#[test]
fn file_import_of_a_parts_table_goes_on_to_parts() {
    let tmp = Tmp::new("parts-set-file-import");
    let file = tmp.0.join("list.csv");
    std::fs::write(&file, "Maker;Part number\nExample;FT-4\n").unwrap();
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
    done(&mut shell, "file.import", json!({"file": file.to_string_lossy()}));
    assert_eq!(shell.screen(), ew_viewmodel::shell::Screen::Parts);
    assert_eq!(
        lines_with(&shell, "set \""),
        ["set \"list.csv\" new 1 changed 0 same 0 refused 0"]
    );
    shell.shutdown();
}

/// A table that cannot be read says why, with its pointer, and opens no set.
#[test]
fn a_bad_table_is_refused_with_its_pointer_and_opens_no_set() {
    let tmp = Tmp::new("parts-bad");
    let file = tmp.0.join("parts.csv");
    // A table without a header row cannot be mapped.
    std::fs::write(&file, "\n\n").unwrap();
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
    let out = shell.dispatch("parts.import", &json!({"path": file.to_string_lossy()}));
    let Outcome::Failed { message } = out else {
        panic!("{out:?}");
    };
    assert!(message.starts_with("The table cannot be read:"), "{message}");
    assert!(message.contains("header row"), "{message}");
    assert!(shell.import_set().is_none(), "no set");
    shell.shutdown();
}

/// The window asks for the file in its dialog; a script names it.
#[test]
fn the_window_asks_for_the_file_and_headless_needs_the_parameter() {
    let tmp = Tmp::new("parts-prompt");
    let mut headless_shell = with_my_parts(&tmp, Mode::Headless);
    let out = headless_shell.dispatch("parts.import", &json!({}));
    assert!(matches!(out, Outcome::Failed { .. }), "{out:?}");
    headless_shell.shutdown();

    let tmp = Tmp::new("parts-prompt-gui");
    let mut gui = ShellModel::new(Mode::Gui, ShellConfig::in_dir(&tmp.0.join("config"), VERSION));
    done(&mut gui, "parts.open", json!({}));
    done(&mut gui, "parts.import", json!({}));
    let prompt = gui.take_prompt().expect("a prompt for the window");
    assert_eq!(prompt.action, "parts.import");
    assert_eq!(prompt.prompt, Prompt::OpenPartsFile);
    assert_eq!(prompt.param, "path");
    // On the Symbols shelf Import… asks for a symbol file.
    done(&mut gui, "parts.find", json!({"shelf": "symbols"}));
    done(&mut gui, "parts.import", json!({}));
    let prompt = gui.take_prompt().expect("a prompt for the window");
    assert_eq!(prompt.prompt, Prompt::OpenSymbol);
    gui.shutdown();
}

/// The first filter of Import… in Parts lists every extension `parts.import` takes, and every extension it offers is
/// accepted by the action as a known kind (not refused with the wrong-kind message).
#[test]
fn parts_import_dialog_filters_match_the_action() {
    let tmp = Tmp::new("parts-prompt-filters");
    let mut gui = ShellModel::new(Mode::Gui, ShellConfig::in_dir(&tmp.0.join("config"), VERSION));
    done(&mut gui, "parts.open", json!({}));
    done(&mut gui, "parts.import", json!({}));
    let prompt = gui.take_prompt().expect("a prompt for the window");
    let spec = prompt.prompt.spec();
    let (all_name, all_exts) = spec.filters.first().expect("at least one filter");
    assert!(
        !all_name.is_empty(),
        "the first filter has a name in the window's language"
    );
    let mut expected: Vec<&str> = vec!["csv", "xlsx", "dxf"];
    for (ext, _) in ew_viewmodel::shell::EplanKind::EXTENSIONS {
        if !expected.contains(&ext) {
            expected.push(ext);
        }
    }
    for ext in ew_viewmodel::shell::symbol_document::FILE_EXTENSIONS {
        if !expected.contains(&ext) {
            expected.push(ext);
        }
    }
    for ext in &expected {
        assert!(
            all_exts.contains(ext),
            "expected extension `{ext}` in first filter {all_exts:?}"
        );
    }
    // Subsequent filters cover every kind separately.
    let later_exts: Vec<&str> = spec.filters[1..]
        .iter()
        .flat_map(|(_, exts)| exts.iter().copied())
        .collect();
    assert!(!later_exts.is_empty(), "one filter per kind after the first");
    for ext in &expected {
        assert!(
            later_exts.contains(ext),
            "expected extension `{ext}` in a per-kind filter: {:?}",
            &spec.filters[1..]
        );
    }
    // A file stands under the kind the action reads it as: a DXF is an outline here, no symbol.
    let mut once = later_exts.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), later_exts.len(), "{:?}", &spec.filters[1..]);
    // Every extension the first filter offers is taken by the action (never refused as an unknown file kind).
    let wrong_kind = match gui.dispatch(
        "parts.import",
        &json!({"path": tmp.0.join("unknown.zzz").to_string_lossy()}),
    ) {
        Outcome::Refused { reason } => reason,
        other => panic!("expected refusal for unknown extension, got {other:?}"),
    };
    let said = ew_viewmodel::strings::render(&wrong_kind);
    assert!(
        said.starts_with("Choose a table of parts") && !said.contains(".qet"),
        "it names the files Parts reads: {said}"
    );
    for ext in all_exts {
        let file = tmp.0.join(format!("sample.{ext}"));
        let out = gui.dispatch(
            "parts.import",
            &json!({"path": file.to_string_lossy(), "terms": true}),
        );
        if let Outcome::Refused { reason } = out {
            assert_ne!(
                reason, wrong_kind,
                "extension `{ext}` from the first filter was refused as an unknown file kind"
            );
        }
    }
    gui.shutdown();
}

/// The picker lists the project's own parts among the libraries', by maker, in part-number order within one; what the
/// page does not take stands after the rest, in the same order.
#[test]
fn the_picker_lists_the_project_s_parts_by_manufacturer_in_part_number_order() {
    let tmp = Tmp::new("parts-picker");
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    let dir = tmp.0.join("proj.ew");
    common::make_project(&mut shell, &dir, &[]);
    done(&mut shell, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&dir, VERSION).unwrap();
    let read = read_parts_tables(&table_parts(), &session).unwrap();
    drop(session);
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "parts.import", "params": read.params()}),
    );
    done(&mut shell, "tool.place_part", json!({}));
    let picker = shell.picker().expect("the picker is open");
    let rows: Vec<(bool, &str, &str, bool)> = picker
        .rows
        .iter()
        .filter_map(|r| match r {
            PickerRow::Part(p) => {
                let part = &picker.catalogue.parts[*p];
                Some((
                    picker.disabled(*r).is_some(),
                    part.manufacturer.as_str(),
                    part.part_number.as_str(),
                    part.library.is_some(),
                ))
            }
            _ => None,
        })
        .collect();
    let keys: Vec<(bool, &str, &str)> = rows.iter().map(|(d, m, n, _)| (*d, *m, *n)).collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(keys, sorted, "manufacturer, then part-number order");
    assert!(
        rows.iter().any(|r| !r.3) && rows.iter().any(|r| r.3),
        "both groups listed"
    );
    shell.shutdown();
}

/// A family of cables from a table: the column Cores (mapped by its name) gives each cable that many numbered cores,
/// and once saved the Cable tool offers it.
#[test]
fn a_cores_column_gives_a_cable_its_cores_and_the_cable_tool_offers_it() {
    let tmp = Tmp::new("parts-set-cores-vm");
    let file = tmp.0.join("cables.csv");
    std::fs::write(
        &file,
        "Maker;Article;Kind;Description;Cores
Example;CY-7x1.5;cable;Control cable, 7 cores 1.5 mm2;7
",
    )
    .unwrap();
    let mut shell = with_my_parts(&tmp, Mode::Gui);
    common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    let columns = lines_with(&shell, "column ");
    assert!(
        columns.contains(&"column \"Cores\" \"7\" cable.cores".to_owned()),
        "{columns:?}"
    );
    done(
        &mut shell,
        "parts.map",
        json!({"column": "Article", "member": "part_number"}),
    );
    assert_eq!(
        lines_with(&shell, "set \""),
        ["set \"cables.csv\" new 1 changed 0 same 0 refused 0"]
    );
    done(&mut shell, "parts.save", json!({}));
    done(&mut shell, "parts.back", json!({}));
    done(&mut shell, "cable.new", json!({}));
    let offered = common::form(&shell).fields.iter().any(|f| {
        f.options
            .iter()
            .any(|(v, w)| v.contains("CY-7x1.5") || w.contains("CY-7x1.5"))
    });
    assert!(offered, "{:?}", common::form(&shell).fields);
    shell.shutdown();
}

/// A description's column names its language in the window's language.
#[test]
fn a_description_s_language_is_named_in_the_window_s_language() {
    use ew_viewmodel::shell::parts_map::PartsMap;
    assert_eq!(
        PartsMap::member_text("description.nl", "Text NL"),
        "Identity \u{25b8} Description, Dutch"
    );
    assert!(ew_viewmodel::strings::set_locale("nl"));
    let dutch = PartsMap::member_text("description.en", "Text EN");
    assert!(ew_viewmodel::strings::set_locale("en"));
    assert!(dutch.ends_with(", Engels"), "{dutch}");
}

/// A row the part sheet refuses reads in the window's language, its column named once (review pass 3): a technical
/// value without a unit the format knows, a number beyond the format's, a part number with a tab, a supplier's “24 VDC”.
#[test]
fn a_refused_row_reads_in_dutch_with_its_column_named_once() {
    let tmp = Tmp::new("parts-set-dutch");
    let file = tmp.0.join("probe.csv");
    std::fs::write(
        &file,
        "Maker;Article;Kind;In\nExample;Q-2;device;10 Qx\nExample;Q-3;device;99999999999999999999 A\n\
         Example;\"Q\t4\";device;10 A\nExample;Q-5;device;24 VDC\n",
    )
    .unwrap();
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
    assert!(ew_viewmodel::strings::set_locale("nl"));
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    for (column, member) in [
        ("Maker", "manufacturer"),
        ("Article", "part_number"),
        ("In", "tech_data.in"),
    ] {
        done(
            &mut shell,
            "parts.map",
            json!({"column": column, "member": member}),
        );
    }
    let refused = lines_with(&shell, "\"Rij ");
    let described = shell.describe();
    assert!(ew_viewmodel::strings::set_locale("en"));
    let (first, rest) = refused
        .split_first()
        .unwrap_or_else(|| panic!("the refused rows in {described}"));
    assert!(
        first.starts_with(
            "\"Rij 2 kan niet worden geïmporteerd: in kolom In: “10 Qx” heeft geen eenheid. Eenheden: "
        ),
        "{first}"
    );
    assert_eq!(
        rest,
        [
            "\"Rij 3 kan niet worden geïmporteerd: in kolom In: “99999999999999999999 A” ligt buiten het bereik\"",
            "\"Rij 4 kan niet worden geïmporteerd: in kolom Article: de identificatie bevat een stuurteken\"",
            "\"Rij 5 kan niet worden geïmporteerd: in kolom In: “24 VDC”: typ alleen het getal en de eenheid, zoals 24 V. DC of AC wordt ingesteld in de definitie van de potentiaal.\"",
        ]
    );
}

/// A row the reader refuses before the part sheet sees it says the reader's reason in the window's language, the row
/// named once: a maker whose key is no identifier (review pass 4).
#[test]
fn a_row_the_reader_refuses_says_why_in_dutch() {
    let tmp = Tmp::new("parts-set-reader");
    let file = tmp.0.join("probe.csv");
    std::fs::write(&file, "Maker;Article;Kind\n\u{2}Example;Q-2;device\n").unwrap();
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
    assert!(ew_viewmodel::strings::set_locale("nl"));
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    for (column, member) in [("Maker", "manufacturer"), ("Article", "part_number")] {
        done(
            &mut shell,
            "parts.map",
            json!({"column": column, "member": member}),
        );
    }
    let refused = lines_with(&shell, "\"Rij ");
    assert!(ew_viewmodel::strings::set_locale("en"));
    assert_eq!(
        refused,
        [
            "\"Rij 2 kan niet worden geïmporteerd: de fabrikant “Example” kan niet worden vastgelegd: de identificatie bevat een stuurteken\""
        ]
    );
}

/// A member is named by one text, which the mapping form and an import's sentence both read (the sentence's words are
/// pinned in `ew-api`'s `import_words`): the form shows what the part-fields declaration says, in the window's language.
#[test]
fn the_mapping_names_a_member_by_the_one_text_an_import_sentence_reads() {
    use ew_viewmodel::shell::parts_map::PartsMap;
    for member in [
        "gtin",
        "description.nl",
        "tech_data.nennstrom",
        "cable.cores",
        "like",
    ] {
        assert_eq!(
            PartsMap::member_text(member, ""),
            ew_api::checks::messages::text(&ew_api::part_fields::member_text(member, ""), "en-GB"),
            "{member}"
        );
    }
    assert!(ew_viewmodel::strings::set_locale("nl"));
    let dutch = PartsMap::member_text("gtin", "");
    assert!(ew_viewmodel::strings::set_locale("en"));
    assert_eq!(
        dutch,
        ew_api::checks::messages::text(&ew_api::part_fields::member_text("gtin", ""), "nl-NL")
    );
}

/// A column headed "Works like" goes to Like by itself, in either language, and Like is the first thing a column can go
/// to; the list is narrowed by the words typed.
#[test]
fn a_column_of_the_part_a_row_is_like_goes_to_like() {
    let tmp = Tmp::new("parts-map-like");
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
    for (name, header) in [("en.csv", "Works like"), ("nl.csv", "Werkt als")] {
        let file = tmp.0.join(name);
        std::fs::write(
            &file,
            format!("Part number;Maker;{header}\nCAB-5;Example;EW-GEN-CBL-17\n"),
        )
        .unwrap();
        done(
            &mut shell,
            "parts.import",
            json!({"path": file.to_string_lossy()}),
        );
        let map = shell
            .parts_map()
            .or(shell.import_set().and_then(|s| s.map.as_ref()));
        let map = map.expect("the column map");
        let like = map
            .columns
            .iter()
            .find(|c| c.header == header)
            .expect("the column");
        assert_eq!(like.member.as_deref(), Some("like"), "{header}");
        assert_eq!(map.choices_found(header, "")[0].0, "like");
        let sizes = map.choices_found(header, "cable cross");
        assert!(sizes.iter().any(|(m, _)| m == "cable.csa"), "{sizes:?}");
        assert!(sizes.iter().all(|(m, _)| m != "like" && m != "gtin"), "{sizes:?}");
        // Enter takes the first: the field he names, not Like, whose words hold a part's number.
        assert_eq!(map.choices_found(header, "part number")[0].0, "part_number");
        done(&mut shell, "parts.discard", json!({}));
    }
    shell.shutdown();
}

/// The column map is saved with the set it read: a Save whose write fails leaves no map for the source (review finding
/// 14 of lane 3), and the set stays to be saved again.
#[test]
fn a_set_whose_write_fails_saves_no_map() {
    let tmp = Tmp::new("parts-set-write-fails");
    let file = table(&tmp);
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
    // My parts is made by a part saved on its sheet; then its folder's manifest is spoilt, so its next write fails.
    done(&mut shell, "parts.new", json!({"start": "terminal"}));
    for (f, v) in [("manufacturer", "Example"), ("part_number", "DL-2.5")] {
        done(&mut shell, "parts.field", json!({"field": f, "value": v}));
    }
    done(&mut shell, "parts.save", json!({}));
    let my_parts = tmp.0.join("data").join("libraries").join("user-parts.ewlib");
    std::fs::write(my_parts.join("library.json"), "not a manifest").unwrap();
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    done(
        &mut shell,
        "parts.map",
        json!({"column": "Article", "member": "part_number"}),
    );
    common::failed(&mut shell, "parts.save", json!({}));
    assert!(
        ew_api::catalog::load_column_map(&tmp.0.join("config"), "example-parts").is_err(),
        "no map is saved for a set that was not written"
    );
    assert!(shell.import_set().is_some(), "the set stays");
    shell.shutdown();
}

/// The parts are written, then the map of the columns cannot be kept (its folder is a file): the toast says both, the
/// set leaves the list for My parts as on any Save, and the parts are found there.
#[test]
fn a_map_that_cannot_be_kept_after_the_parts_were_saved_is_said_beside_them() {
    let tmp = Tmp::new("parts-set-map-fails");
    let file = table(&tmp);
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
    let config = tmp.0.join("config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join(ew_api::catalog::MAPS_DIR), "not a folder").unwrap();
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    done(
        &mut shell,
        "parts.map",
        json!({"column": "Article", "member": "part_number"}),
    );
    done(&mut shell, "parts.save", json!({}));
    assert!(shell.import_set().is_none(), "the set went into My parts");
    let toast = common::state(&shell)["toast"]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        toast.starts_with(
            "example-parts.csv saved to My parts: 2 new, 0 changed. The column mapping was not saved"
        ),
        "{toast}"
    );
    assert_eq!(
        shell.parts_place().map(|p| p.scope),
        Some(ew_viewmodel::ew_api::parts::PartScope::Mine)
    );
    shell.shutdown();
}

/// A column is pre-filled by its header in either shipped language, whatever the window's language (FT-2545): "Maker"
/// and "Artikelnummer" in a Dutch window, "Fabrikant" and "Part number" in an English one, and by a data sheet's word
/// for the field ("Part no.", and "Max. output current" beside its longer form).
#[test]
fn a_header_names_its_field_in_either_language() {
    for (locale, maker, number, current) in [
        ("nl", "Maker", "Artikelnummer", "Max. output current"),
        ("en", "Fabrikant", "Part number", "Max. uitgangsstroom"),
        ("nl", "Maker", "Part no.", "Max. output current of a sensor"),
    ] {
        let tmp = Tmp::new(&format!("parts-set-headers-{locale}"));
        let file = tmp.0.join("headers.csv");
        std::fs::write(&file, format!("{maker};{number};{current}\nExample;Q-2;0.2\n")).unwrap();
        let mut shell = with_my_parts(&tmp, Mode::Headless);
        common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
        assert!(ew_viewmodel::strings::set_locale(locale));
        done(
            &mut shell,
            "parts.import",
            json!({"path": file.to_string_lossy()}),
        );
        let columns = lines_with(&shell, "column ");
        assert!(ew_viewmodel::strings::set_locale("en"));
        assert!(
            columns.contains(&format!("column \"{maker}\" \"Example\" manufacturer")),
            "{locale}: {columns:?}"
        );
        assert!(
            columns.contains(&format!("column \"{number}\" \"Q-2\" part_number")),
            "{locale}: {columns:?}"
        );
        assert!(
            columns.contains(&format!("column \"{current}\" \"0.2\" tech_data.rated_current")),
            "{locale}: {columns:?}"
        );
    }
}

/// A table version 0.5.0 exported maps every column as it did: each name it wrote for a field that has since taken
/// plainer words still finds that field, in English and in Dutch. The old names stand here as plain text, so that a later
/// rename cannot empty the test.
#[test]
fn every_column_name_of_a_table_0_5_0_exported_still_finds_its_field() {
    // The field, then its column's name in an English and in a Dutch window of 0.5.0.
    let written = [
        ("manufacturer", "Maker", "Fabrikant"),
        ("part_number", "Part number", "Artikelnummer"),
        (
            "description.nl",
            "Identity ▸ Description, Dutch",
            "Identiteit ▸ Beschrijving, Nederlands",
        ),
        (
            "description.en",
            "Identity ▸ Description, English",
            "Identiteit ▸ Beschrijving, Engels",
        ),
        (
            "like",
            "Like (the number of a part it starts as)",
            "Zoals (het nummer van een artikel waar het mee begint)",
        ),
        ("category", "Listed under", "Staat onder"),
        ("unit", "Sold by", "Verkocht per"),
        (
            "sections.ferrule.csa_min",
            "Ferrule or lug ▸ Takes from",
            "Adereindhuls of kabelschoen ▸ Neemt vanaf",
        ),
        (
            "sections.ferrule.csa_max",
            "Ferrule or lug ▸ Takes up to",
            "Adereindhuls of kabelschoen ▸ Neemt tot",
        ),
        (
            "sections.ferrule.twin",
            "Ferrule or lug ▸ Twin ferrule, for two wires",
            "Adereindhuls of kabelschoen ▸ Twin-adereindhuls, voor twee draden",
        ),
        (
            "sections.ferrule.sleeve",
            "Ferrule or lug ▸ Sleeve length",
            "Adereindhuls of kabelschoen ▸ Hulslengte",
        ),
        (
            "sections.ferrule.colour",
            "Ferrule or lug ▸ Colour",
            "Adereindhuls of kabelschoen ▸ Kleur",
        ),
        (
            "sections.ferrule.stud",
            "Ferrule or lug ▸ Stud of a ring lug",
            "Adereindhuls of kabelschoen ▸ Boutmaat",
        ),
        ("sections.marker.marks", "Marker ▸ Marks", "Merker ▸ Merkt"),
        (
            "sections.gland.clamp_min",
            "Cable gland ▸ Seals from",
            "Kabelwartel ▸ Klembereik vanaf",
        ),
        (
            "sections.gland.clamp_max",
            "Cable gland ▸ Seals up to",
            "Kabelwartel ▸ Klembereik tot",
        ),
        (
            "sections.gland.nut",
            "Cable gland ▸ Nut across",
            "Kabelwartel ▸ Sleutelwijdte van de moer",
        ),
        (
            "sections.fluid.position_range.min",
            "Pneumatics ▸ Fewest positions",
            "Pneumatiek ▸ Minste posities",
        ),
        (
            "sections.fluid.position_range.max",
            "Pneumatics ▸ Most positions",
            "Pneumatiek ▸ Meeste posities",
        ),
        (
            "sections.fluid.fitting.connection",
            "Pneumatics ▸ Thread is",
            "Pneumatiek ▸ De schroefdraad is",
        ),
        (
            "sections.fluid.fitting.stem_od",
            "Pneumatics ▸ Stem of",
            "Pneumatiek ▸ Steeknippel van",
        ),
        (
            "sections.fluid.fitting.further_tubes",
            "Pneumatics ▸ And for tubes of",
            "Pneumatiek ▸ En voor slangen van",
        ),
        (
            "sections.plc.limits.max_input_bytes",
            "PLC ▸ Most input bytes",
            "PLC ▸ Maximaal aantal ingangsbytes",
        ),
        (
            "sections.plc.limits.max_output_bytes",
            "PLC ▸ Most output bytes",
            "PLC ▸ Maximaal aantal uitgangsbytes",
        ),
        (
            "sections.lead.moulded",
            "Goes with it ▸ Cable moulded on",
            "Hoort erbij ▸ Kabel aangespoten",
        ),
        (
            "configured.order_code",
            "Goes with it ▸ Order code",
            "Hoort erbij ▸ Bestelcode",
        ),
    ];
    let mut lost = Vec::new();
    for (locale, names) in [
        ("nl", written.map(|(member, en, _)| (member, en))),
        ("en", written.map(|(member, _, nl)| (member, nl))),
    ] {
        let tmp = Tmp::new(&format!("parts-set-0-5-0-{locale}"));
        let file = tmp.0.join("parts.csv");
        let header = names.map(|(_, name)| name).join(";");
        let cells = names.map(|_| "1").join(";");
        std::fs::write(&file, format!("{header}\n{cells}\n")).unwrap();
        let mut shell = with_my_parts(&tmp, Mode::Headless);
        common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
        assert!(ew_viewmodel::strings::set_locale(locale));
        done(
            &mut shell,
            "parts.import",
            json!({"path": file.to_string_lossy()}),
        );
        let columns = lines_with(&shell, "column ");
        assert!(ew_viewmodel::strings::set_locale("en"));
        lost.extend(
            names
                .into_iter()
                .filter(|(member, name)| !columns.contains(&format!("column \"{name}\" \"1\" {member}"))),
        );
        shell.shutdown();
    }
    assert!(lost.is_empty(), "{} names find no field: {lost:#?}", lost.len());
}

/// A map saved for the source before a field no column fills was refused (the clip point on the rail) is read without
/// that field: the table comes in through the rest of it, the column is not imported, and a toast says what was left
/// out, in words (FT-2546).
#[test]
fn an_older_saved_map_naming_a_field_no_column_fills_is_read_without_it() {
    let tmp = Tmp::new("parts-set-older-map");
    let file = table(&tmp);
    let imports = tmp.0.join("config").join("imports");
    std::fs::create_dir_all(&imports).unwrap();
    std::fs::write(
        imports.join("example-parts.toml"),
        "[columns]\nmanufacturer = \"Maker\"\npart_number = \"Article\"\n\"mech.rail_offset\" = \"Price\"\n",
    )
    .unwrap();
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    let columns = lines_with(&shell, "column ");
    assert!(
        columns.contains(&"column \"Article\" \"ENC-8-10-3\" part_number".to_owned())
            && columns.contains(&"column \"Price\" \"412.00\" -".to_owned()),
        "{columns:?}"
    );
    assert!(lines_with(&shell, "refused \"").is_empty(), "the map reads");
    let toast = common::state(&shell)["toast"]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        toast.starts_with("The column mapping saved for example-parts leaves out a column: ")
            && toast.ends_with(" and cannot be mapped to a column.")
            && !toast.contains("mech.rail_offset"),
        "{toast}"
    );
    shell.shutdown();
}

/// A Like cell names a part by its number, whoever makes it: a maker's list starts from a starter part. A number that
/// two makers have is refused, and the refusal says who and how to name the one meant; so named, the row comes in.
#[test]
fn a_like_cell_names_a_part_of_any_maker_by_its_number() {
    let tmp = Tmp::new("parts-set-like-any-maker");
    let mut shell = with_my_parts(&tmp, Mode::Headless);
    common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
    for maker in ["Walk", "Other"] {
        done(&mut shell, "parts.new", json!({"start": "terminal"}));
        for (f, v) in [
            ("manufacturer", maker),
            ("part_number", "FT-9"),
            ("description", maker),
        ] {
            done(&mut shell, "parts.field", json!({"field": f, "value": v}));
        }
        done(&mut shell, "parts.save", json!({}));
    }
    let file = tmp.0.join("list.csv");
    std::fs::write(
        &file,
        "Maker;Part number;Like\nExample;V-1;EW-GEN-VLV-1\nExample;T-1;FT-9\nExample;T-2;walk FT-9\nExample;T-3;NONE-1\n",
    )
    .unwrap();
    done(
        &mut shell,
        "parts.import",
        json!({"path": file.to_string_lossy()}),
    );
    done(
        &mut shell,
        "parts.map",
        json!({"column": "Like", "member": "like"}),
    );
    let refused = |shell: &ShellModel| -> Vec<String> {
        let mut rows = lines_with(shell, "\"Row ");
        rows.extend(lines_with(shell, "\"Rij "));
        rows.retain(|r| r.contains("cannot be imported") || r.contains("kan niet worden geïmporteerd"));
        rows
    };
    assert_eq!(
        refused(&shell),
        [
            "\"Row 3 cannot be imported: the Based on column contains FT-9, a number that several manufacturers use: Other, Walk. Enter the manufacturer before the number: Other FT-9.\"",
            "\"Row 5 cannot be imported: the Based on column contains NONE-1, which is not a part in My parts, in this project or in a library.\"",
        ]
    );
    let rows = &shell
        .import_set()
        .and_then(|s| s.set.as_ref())
        .expect("the set")
        .rows;
    let part = |line: u32| rows.iter().find(|r| r.line == line).and_then(|r| r.part.clone());
    let valve = part(2).expect("like the starter's valve");
    assert!(
        !valve.function_template.is_empty() && !valve.cp_pattern.is_empty(),
        "its pieces and pins"
    );
    assert_eq!(valve.part_number.as_str(), "V-1");
    let like_walk = part(4).expect("like Walk's");
    assert_eq!(like_walk.description.as_neutral(), Some("Walk"));
    assert!(ew_viewmodel::strings::set_locale("nl"));
    let dutch = refused(&shell);
    assert!(ew_viewmodel::strings::set_locale("en"));
    assert_eq!(
        dutch[0],
        "\"Rij 3 kan niet worden geïmporteerd: de kolom Gebaseerd op bevat FT-9, een nummer dat meerdere fabrikanten gebruiken: Other, Walk. Zet de fabrikant voor het nummer: Other FT-9.\""
    );
    done(&mut shell, "parts.save", json!({}));
    shell.shutdown();
}

/// The plain column headers "Datasheet (web address)" (English) and "Datasheet (webadres)" (Dutch) auto-map to the
/// datasheet web address column, and an address carrying a user name or password is refused with the user/password
/// reason.
#[test]
fn plain_datasheet_headers_map_in_english_and_dutch_and_refuse_userinfo() {
    for header in ["Datasheet (web address)", "Datasheet (webadres)"] {
        let tmp = Tmp::new("parts-set-datasheet-header");
        let file = tmp.0.join("list.csv");
        let csv = format!(
            "Maker;Part number;{header}\n\
             Example;DS-1;https://example.invalid/ds1.pdf\n\
             Example;DS-2;https://user:pass@example.invalid/ds2.pdf\n"
        );
        std::fs::write(&file, csv).unwrap();
        let mut shell = with_my_parts(&tmp, Mode::Headless);
        common::make_project(&mut shell, &tmp.0.join("proj.ew"), &[]);
        done(
            &mut shell,
            "parts.import",
            json!({"path": file.to_string_lossy()}),
        );
        let columns = lines_with(&shell, "column ");
        assert!(
            columns.contains(&format!(
                "column \"{header}\" \"https://example.invalid/ds1.pdf\" datasheet"
            )),
            "{header}: {columns:?}"
        );
        let refused = lines_with(&shell, "\"Row 3");
        assert!(
            refused
                .iter()
                .any(|l| l.contains("user name or password")),
            "{header}: {refused:?}"
        );
        shell.shutdown();
    }
}
