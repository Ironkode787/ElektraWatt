// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The unit tests of the wizard's draft.

use super::*;

/// The commands as (name, parameters) pairs, the form the tests below read them in.
fn pairs(commands: Vec<Box<dyn DynCommand>>) -> Vec<(String, Value)> {
    commands
        .into_iter()
        .map(|c| {
            (
                c.name().to_owned(),
                c.to_json().expect("a command has a JSON form"),
            )
        })
        .collect()
}

#[test]
fn every_field_has_texts_and_a_valid_default() {
    for f in FIELDS {
        assert!(
            strings::lookup(f.label_key.as_str()).is_some(),
            "label of {}",
            f.key
        );
        assert_eq!(validate(f, f.default), Ok(()), "default of {}", f.key);
        if let FieldKind::Choice(choices) = f.kind {
            for c in choices {
                assert!(
                    strings::lookup(&format!("choice-{}-{c}", f.key)).is_some(),
                    "choice {c} of {}",
                    f.key
                );
            }
        }
    }
    for s in Step::ALL {
        assert!(strings::lookup(s.title_key().as_str()).is_some());
        assert!(strings::lookup(s.hint_key().as_str()).is_some());
        assert!(strings::lookup(s.later_key().as_str()).is_some());
    }
    for (kind, _, _) in STANDARD_REPORT_LAYOUT.iter().chain([&STANDARD_WIRE_TABLE]) {
        let kind = kind.name().unwrap_or_default();
        assert!(
            strings::lookup(&format!("wizard-report-{kind}")).is_some(),
            "{kind}"
        );
    }
    if let Some(FieldKind::Choice(levels)) = field_meta(CHECK_SCHEME_FIELD).map(|f| f.kind) {
        for level in levels {
            assert!(level_sentence(level).is_some(), "{level}");
        }
    }
    let mut keys: Vec<&str> = FIELDS.iter().map(|f| f.key).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), FIELDS.len(), "field names are unique");
    // The steps are numbered without a gap.
    let numbers: Vec<usize> = Step::ALL.iter().map(|s| s.number()).collect();
    assert_eq!(numbers, (1..=Step::ALL.len()).collect::<Vec<_>>());
}

#[test]
fn every_step_shows_what_its_settings_make() {
    let mut d = Draft::default();
    let lines = |d: &Draft, step| d.example(step).join("\n");
    d.set("company_name", "Example Panels").unwrap();
    assert!(lines(&d, Step::Company).contains("Company: Example Panels"));
    // The colour profile's rows are read from its data, and change with the profile.
    let sample = lines(&d, Step::Colour);
    assert!(
        sample.contains("24 VDC: Positive dark blue, Signal dark blue, 0V white"),
        "{sample}"
    );
    d.set("colour", "en60204-machine").unwrap();
    let machine = lines(&d, Step::Colour);
    assert!(machine.contains("AC control: Control red"), "{machine}");
    assert!(machine.contains("not yet been checked"), "{machine}");
    d.set("colour", "default").unwrap();
    assert!(lines(&d, Step::Colour).contains("the table shows no colours"));
    d.set("csa_mains", "2.5").unwrap();
    assert!(lines(&d, Step::Size).contains("0.75 mm² and a mains wire 2.5 mm²"));
    let numbering = lines(&d, Step::Numbering);
    assert!(
        numbering.contains("The third contactor on page 102 is named -102K3."),
        "{numbering}"
    );
    assert!(
        numbering.contains("The first terminal strip on page 102 is named -X1021."),
        "{numbering}"
    );
    assert!(
        numbering
            .contains("QET style: a contact drawn on page 102 in row A, column 1 is referred to as 102-A1.")
    );
    assert!(
        numbering.contains(
            "EPLAN style: a contact drawn on page 102 in row A, column 1 is referred to as /102.A1."
        )
    );
    let structure = lines(&d, Step::Structure);
    assert!(structure.contains("=P01: the function node"), "{structure}");
    assert!(
        structure
            .contains("Section 9, Nomenclature: pages 900 to 999\n    900 divider page, printed once the section contains a page\n    901 Parts Summary"),
        "{structure}"
    );
    assert!(
        structure.contains("Outside the sections\n    2 Table of Contents"),
        "{structure}"
    );
    assert!(lines(&d, Step::Revisions).contains("shows V1.0"));
    d.set("date_format", "iso8601").unwrap();
    d.set("decimal", "comma").unwrap();
    let formats = lines(&d, Step::Languages);
    assert!(
        formats.contains("2026-03-14") && formats.contains("1,5 mm²"),
        "{formats}"
    );
    let reports = lines(&d, Step::Reports);
    assert!(
        reports.contains("Page 901, parts list: every part with its quantity"),
        "{reports}"
    );
    assert!(reports.contains("Pre-delivery: "), "{reports}");
    // Every step but the review has a result.
    for step in Step::ALL {
        assert_eq!(d.example(step).is_empty(), step == Step::Review, "{step:?}");
    }
}

#[test]
fn the_example_follows_a_value_being_typed_and_says_why_one_is_refused() {
    let mut w = Wizard::new(Draft::default(), Step::Numbering);
    let typed = w
        .example(Some(("device_format", "{page}-{letter}{counter}")))
        .join("\n");
    assert!(typed.contains("is named -102-K3."), "{typed}");
    let half = w.example(Some(("device_format", "{page}{let"))).join("\n");
    assert!(
        half.starts_with(strings::text(key!("wizard-error-format"))),
        "{half}"
    );
    assert!(half.contains("-102K3"), "the committed value stays: {half}");
    // Going forward marks the steps passed as done, and the colour step turns the example to the wire table.
    assert!(w.is_done(Step::Company) && !w.is_done(Step::Numbering));
    w.go_to(Step::Colour);
    assert_eq!(w.example_page(), ExamplePage::WireTable);
    w.go_to(Step::Reports);
    w.go_to(Step::Company);
    assert!(w.is_done(Step::Structure) && !w.is_done(Step::Reports));
}

#[test]
fn validation_refuses_bad_values_with_a_reason() {
    let mut d = Draft::default();
    assert_eq!(d.set("csa_control", "0"), Err(key!("wizard-error-csa").into()));
    assert_eq!(d.set("csa_control", "0.5"), Ok(()));
    // A cross-section is read as Properties reads one.
    for (typed, kept) in [
        ("0.75 mm2", "0.75"),
        ("0,75mm\u{b2}", "0.75"),
        (".75", "0.75"),
        ("1500", "1500"),
    ] {
        assert_eq!(d.set("csa_mains", typed), Ok(()), "{typed}");
        assert_eq!(d.get("csa_mains"), kept, "{typed}");
    }
    // `1,500` in a window with a point reads two ways: it is not taken as 1.5 mm².
    assert!(d.set("csa_mains", "1,500").is_err());
    assert_eq!(d.set("csa_mains", "abc"), Err(key!("wizard-error-csa").into()));
    assert_eq!(
        d.set("device_format", "{page}{letter}"),
        Err(key!("wizard-error-format").into())
    );
    // Without {page} two pages would give the same names: said so, as is a format whose names the check refuses.
    assert_eq!(
        d.set("device_format", "{letter}{counter}"),
        Err(key!("wizard-error-format-page").into())
    );
    assert_eq!(
        d.set("strip_format", "{letter}{page}.{counter}"),
        Err(key!("wizard-error-format-designation").into())
    );
    assert_eq!(d.set("device_format", "{page}-{letter}{counter}"), Ok(()));
    assert_eq!(
        d.set("device_format", "{page}{letter}{counter"),
        Err(key!("wizard-error-format").into())
    );
    assert_eq!(
        d.set("function_node", "P 01"),
        Err(key!("wizard-error-node").into())
    );
    assert_eq!(d.set("function_node", ""), Ok(()));
    assert_eq!(d.set("xref", "kicad"), Err(key!("wizard-error-choice").into()));
    assert_eq!(
        d.set("first_revision", ""),
        Err(key!("wizard-error-revision").into())
    );
    assert_eq!(
        d.set("first_revision", " Draft"),
        Err(key!("wizard-error-revision").into())
    );
    assert_eq!(
        d.set("first_revision", "123456789012345678901"),
        Err(key!("wizard-error-revision").into())
    );
    assert_eq!(d.set("first_revision", "Draft"), Ok(()));
    assert_eq!(d.set("first_revision", "01"), Ok(()));
    assert_eq!(d.set("first_revision", "V0.1"), Ok(()));
    assert_eq!(
        d.set("sections", "1 100-99 X"),
        Err(key!("wizard-error-sections").into())
    );
    assert_eq!(
        d.set("sections", "1 100-199 A\n2 150-250 B"),
        Err(key!("wizard-error-sections").into())
    );
    assert_eq!(
        d.set("sections", "1 100-199 A\n1 200-299 B"),
        Err(key!("wizard-error-sections").into())
    );
    assert_eq!(d.set("sections", "1 100-199 A\n2 200-299 B"), Ok(()));
    assert_eq!(d.set("nope", "x"), Err(key!("wizard-error-field").into()));
    assert_eq!(d.get("csa_control"), "0.5");
}

/// The words of the refusal of `value` in `field`, which the draft keeps out.
fn refused_words(d: &mut Draft, field: &str, value: &str) -> String {
    let before = d.get(field).to_owned();
    let words = d.set(field, value).unwrap_err().words();
    assert_eq!(d.get(field), before);
    words
}

#[test]
fn a_section_stays_clear_of_the_front_matter_that_the_report_blocks_make() {
    let mut d = Draft::default();
    assert!(d.has_wire_profile());
    let front = format!(
        "{} {}; {} {}",
        STANDARD_REPORT_LAYOUT[0].1,
        strings::text(STANDARD_REPORT_LAYOUT[0].2).replace(" {n}", ""),
        STANDARD_WIRE_TABLE.1,
        strings::text(STANDARD_WIRE_TABLE.2)
    );
    let after = format!("folio {} or later", STANDARD_WIRE_TABLE.1 + 1);
    // On the table of contents, on the wire table, and from before them: refused while typed, in words.
    for sections in ["1 2-99 Power", "1 3-99 Power", "1 1-99 Power"] {
        let words = refused_words(&mut d, "sections", sections);
        assert!(words.contains(&front) && words.contains(&after), "{words}");
    }
    // Clear of them, the project builds its divider page on a folio of its own.
    d.set("sections", "1 4-99 Power").unwrap();
    // Without a profile there is no wire table: folio 3 is free, and the wire table cannot come back over it.
    d.set("colour", "default").unwrap();
    d.set("size", "default").unwrap();
    assert!(!d.has_wire_profile());
    d.set("sections", "1 3-99 Power").unwrap();
    // A choice on another step that is refused for the sections names the step the sections are on.
    let sections_step = field_meta("sections").unwrap().step;
    let words = refused_words(&mut d, "colour", "sample");
    let go_to = format!(
        "in step {}, {}.",
        sections_step.number(),
        strings::text(sections_step.title_key())
    );
    assert!(
        words.contains("folio 4 or later") && words.ends_with(&go_to),
        "{words}"
    );
    let words = refused_words(&mut d, "sections", "1 2-99 Power");
    assert!(
        words.contains("folio 3 or later") && !words.contains(&go_to),
        "{words}"
    );
    // Without the report blocks there is no front matter, and the blocks cannot come back over a section; folio 1
    // is still the basic project's own page.
    d.set("report_blocks", "none").unwrap();
    let words = refused_words(&mut d, "sections", "1 1-99 Power");
    assert!(
        words.contains("folio 1, where every new project already has a page"),
        "{words}"
    );
    d.set("sections", "1 2-99 Power").unwrap();
    refused_words(&mut d, "report_blocks", "standard");
}

/// The Sections step and Create are one judgement: for a spread of drafts (a section from each folio 0 to 5, from
/// each report block's folio and the folios beside it, with Report blocks standard and None, with and without a
/// profile, set before the sections and after them; sections that touch or overlap; no sections), whatever the
/// fields take, Create builds.
#[test]
fn whatever_the_sections_step_takes_create_builds() {
    let blocks = STANDARD_REPORT_LAYOUT.iter().chain([&STANDARD_WIRE_TABLE]);
    let mut starts: std::collections::BTreeSet<u32> = (0..=5).collect();
    starts.extend(blocks.flat_map(|(_, f, _)| [f - 1, *f, f + 1]));
    let mut specs: Vec<String> = starts
        .iter()
        .map(|f| {
            if *f < 100 {
                format!("1 {f}-99 A")
            } else {
                format!("9 {f}-999 B")
            }
        })
        .collect();
    specs.extend(
        [
            "",
            "1 1-1 A",
            "1 0-0 A",
            "1 100-199 A\n2 200-299 B",
            "1 100-199 A\n2 199-299 B",
            "1 4-99 A\n9 900-999 B",
            "8 850-999 A",
        ]
        .map(str::to_owned),
    );
    let choices = |blocks: &str, profile: bool| {
        let mut out = vec![("report_blocks", blocks.to_owned())];
        if !profile {
            out.extend([("colour", "default".to_owned()), ("size", "default".to_owned())]);
        }
        out
    };
    let mut built = std::collections::BTreeSet::new();
    let (mut taken, mut refused, mut failed) = (0, 0, Vec::new());
    for spec in &specs {
        for blocks in ["standard", "none"] {
            for profile in [true, false] {
                for sections_first in [false, true] {
                    let mut steps = choices(blocks, profile);
                    let sections = ("sections", spec.clone());
                    if sections_first {
                        steps.insert(0, sections);
                    } else {
                        steps.push(sections);
                    }
                    let mut d = Draft::default();
                    // A refusal is the wizard's own words, never a command's.
                    if let Some(why) = steps.iter().find_map(|(f, v)| d.set(f, v).err()) {
                        match why {
                            Refusal::Reason(key) => {
                                assert!(key.as_str().starts_with("wizard-error-"), "{key:?}")
                            }
                            Refusal::Said(_) => {}
                            Refusal::Logo(_) => panic!("{spec:?}: a logo refusal"),
                        }
                        refused += 1;
                        continue;
                    }
                    taken += 1;
                    let commands = d.commands().unwrap();
                    if !built.insert(Draft::cmdlog("spread", &commands).unwrap()) {
                        continue;
                    }
                    let mut session = Session::new_project(
                        ew_api::ProjectTemplate::Builtin,
                        ew_api::NewProjectKind::Basic,
                        ew_api::SessionOptions::default(),
                    )
                    .unwrap();
                    if let Err(why) = run_commands(&mut session, "spread", &commands) {
                        failed.push(format!("{spec:?}, blocks {blocks}, profile {profile}: {why}"));
                    }
                }
            }
        }
    }
    assert!(
        failed.is_empty(),
        "the step took what Create refuses:\n{}",
        failed.join("\n")
    );
    // The spread holds both kinds of draft.
    assert!(taken > 0 && refused > 0);
}

#[test]
fn a_section_divider_never_takes_the_first_folio_of_a_report_block() {
    let mut d = Draft::default();
    for (_, folio, title) in &STANDARD_REPORT_LAYOUT[1..] {
        let words = refused_words(&mut d, "sections", &format!("9 {folio}-999 Lists"));
        let name = strings::text(*title).replace(" {n}", "");
        assert!(
            words.contains(&format!("folio {folio}, the first page of the report {name}")),
            "{words}"
        );
    }
    // A section that holds the blocks after its divider takes them in, as the standard's own section 9 does.
    d.set("sections", "1 100-199 Power\n9 900-999 Lists").unwrap();
    d.set("report_blocks", "none").unwrap();
    d.set("sections", "9 901-999 Lists").unwrap();
}

#[test]
fn the_default_draft_is_the_sample_conventions() {
    let d = Draft::default();
    let cmds = pairs(d.commands().unwrap());
    let names: Vec<&str> = cmds.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "library.embed",
            "project.settings.set",
            "project.settings.set",
            "project.settings.set",
            "project.settings.set",
            "project.settings.set",
            "project.settings.set",
            "structure.create_node",
            "section.create",
            "section.create",
            "section.create",
            "report_block.create",
            "report_block.create",
            "report_block.create",
            "report_block.create",
            "report_block.create",
            "report_block.create",
            "report_block.create",
            "report_block.create",
            "report_block.create",
            "report_block.create",
            "revision.create",
            "fields.set"
        ]
    );
    // The first page is made the title page.
    assert_eq!(
        cmds.last().unwrap().1,
        json!({"kind": "page", "targets": [{"ref": "folio:1"}], "path": "kind", "value": "title_page"})
    );
    // The standard layout, each block with its form and the title block it names from the library.
    let blocks: Vec<&Value> = cmds
        .iter()
        .filter(|(n, _)| *n == "report_block.create")
        .map(|(_, p)| p)
        .collect();
    let layout: Vec<(u64, &str)> = blocks
        .iter()
        .map(|p| {
            (
                p["first_folio"].as_u64().unwrap(),
                p["source"]["kind"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        layout,
        [
            (2, "toc"),
            (3, "profile_tables"),
            (901, "parts_summary"),
            (903, "terminal_diagram"),
            (906, "cable_overview_diagrams"),
            (907, "wire_list"),
            (908, "plc_overview"),
            (909, "potential_overview"),
            (910, "structure_overview"),
            (911, "revision_overview")
        ]
    );
    assert_eq!(blocks[0].get("section"), None, "no section holds folio 2");
    assert_eq!(blocks[1].get("section"), None, "no section holds folio 3");
    assert_eq!(blocks[2]["section"], json!({"ref": "section:9"}));
    assert_eq!(blocks[2]["form"], json!(shipped_form_id(NOGRID_FRAME).unwrap()));
    let copies: Vec<&str> = blocks[2]["form_copies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["meta"]["key"].as_str().unwrap())
        .collect();
    assert_eq!(copies, [NOGRID_FRAME, TITLE_BLOCK]);
    assert_eq!(
        cmds[0].1["copies"].as_array().map(Vec::len),
        Some(SHIPPED_FORMS.len()),
        "every shipped form parses and is embedded"
    );
    let frames = &cmds[1].1["value"];
    assert_eq!(frames["default"], json!(shipped_form_id(GRID_FRAME).unwrap()));
    assert_eq!(
        frames["per_page_type"][0]["form"],
        json!(shipped_form_id(ew_api::output::COVER_FRAME).unwrap())
    );
    assert_eq!(
        cmds[6].1["value"],
        json!({"source": "en", "date": "dd_mm_yyyy", "decimal_separator": "point"})
    );
    let numbering = &cmds[4].1["value"];
    assert_eq!(numbering["schemes"][0]["format"], "{page}{letter}{counter}");
    assert_eq!(
        numbering["schemes"][0]["rules"][0]["format"],
        "{letter}{page}{counter}"
    );
    let size = &cmds[3].1["value"];
    assert_eq!(size["key"], "company.0.75-1.5");
    assert_eq!(size["name"]["en"], "0.75/1.5");
    // The size profile with the sample's own sections is the shipped text.
    let shipped: Value = serde_json::from_str(SIZE_PROFILE_SAMPLE).unwrap();
    assert_eq!(*size, shipped);
}

/// The two company profile files are, byte for byte, the values of the sample project's
/// `project.jsonl` (compact, sorted keys), and the wizard's `sample` choices write them unchanged.
#[test]
fn the_company_profile_files_are_the_sample_projects_values() {
    let project = include_str!("../../../../fixtures/sample/sample.ew/project.jsonl");
    let project: Value = serde_json::from_str(project.lines().next().unwrap()).unwrap();
    let settings = &project["settings"];
    for (member, text) in [
        ("colour_profile", COLOUR_PROFILE_SAMPLE),
        ("size_profile", SIZE_PROFILE_SAMPLE),
    ] {
        assert_eq!(
            serde_json::to_string(&settings[member]).unwrap(),
            text,
            "{member}"
        );
    }
    let d = Draft::default();
    assert_eq!((d.get("colour"), d.get("size")), ("sample", "sample"));
    let cmds = pairs(d.commands().unwrap());
    let written: Vec<&Value> = cmds
        .iter()
        .filter(|(n, p)| {
            *n == "project.settings.set"
                && !["numbering", "text_styles", "frames", "languages"]
                    .contains(&p["member"].as_str().unwrap_or_default())
        })
        .map(|(_, p)| &p["value"])
        .collect();
    assert_eq!(written, [&settings["colour_profile"], &settings["size_profile"]]);
}

#[test]
fn the_choices_change_the_commands() {
    let mut d = Draft::default();
    d.set("colour", "default").unwrap();
    d.set("size", "default").unwrap();
    d.set("xref", "eplan").unwrap();
    d.set("location_node", "J-1").unwrap();
    let cmds = pairs(d.commands().unwrap());
    let members: Vec<&str> = cmds
        .iter()
        .filter(|(n, _)| *n == "project.settings.set")
        .filter_map(|(_, p)| p["member"].as_str())
        .collect();
    assert_eq!(
        members,
        ["frames", "numbering", "xref_format", "text_styles", "languages"]
    );
    assert_eq!(
        cmds.iter().filter(|(n, _)| *n == "structure.create_node").count(),
        2
    );
    assert_ne!(d.preview_key(), Draft::default().preview_key());
    // The company, the frame and the formats are written and reach the preview.
    let mut c = Draft::default();
    c.set("company_name", "Example Panels").unwrap();
    c.set("company_notice", "Property of Example Panels.").unwrap();
    c.set("frame", "qet-nogrid").unwrap();
    c.set("date_format", "iso8601").unwrap();
    let cmds = pairs(c.commands().unwrap());
    let company = cmds.iter().find(|(n, _)| *n == "project.company.set").unwrap();
    assert_eq!(
        company.1,
        json!({"name": "Example Panels", "notice": "Property of Example Panels."})
    );
    let member = |m: &str| {
        cmds.iter()
            .find(|(n, p)| *n == "project.settings.set" && p["member"] == m)
            .unwrap()
    };
    assert_eq!(
        member("frames").1["value"]["default"],
        json!(shipped_form_id(NOGRID_FRAME).unwrap())
    );
    assert_eq!(member("languages").1["value"]["date"], "iso8601");
    assert_ne!(c.preview_key(), Draft::default().preview_key());
    // On A3 the report blocks take the A3 frame their lists print on, the frame the set gives its dividers.
    let mut a3 = Draft::default();
    a3.set("frame", "qet-a3-grid").unwrap();
    let cmds = pairs(a3.commands().unwrap());
    let a3_frame = json!(shipped_form_id(A3_GRID_FRAME).unwrap());
    let frames = &cmds
        .iter()
        .find(|(n, p)| *n == "project.settings.set" && p["member"] == "frames")
        .unwrap()
        .1["value"];
    assert_eq!(frames["per_page_type"][2]["form"], a3_frame);
    let blocks: Vec<&Value> = cmds
        .iter()
        .filter(|(n, _)| *n == "report_block.create")
        .map(|(_, p)| p)
        .collect();
    assert!(!blocks.is_empty());
    for block in blocks {
        assert_eq!(block["form"], a3_frame, "{block}");
        assert_eq!(block["form_copies"][0]["meta"]["key"], A3_GRID_FRAME);
    }
    // A field that is only kept in the draft (the check scheme) does not change the preview or the commands.
    let mut e = Draft::default();
    e.set("check_scheme", "full").unwrap();
    assert_eq!(e.preview_key(), Draft::default().preview_key());
    assert_eq!(
        pairs(e.commands().unwrap()),
        pairs(Draft::default().commands().unwrap())
    );
}

#[test]
fn the_shipped_profiles_and_no_report_blocks_change_the_commands() {
    let colour = |d: &Draft| {
        pairs(d.settings_commands())
            .into_iter()
            .find(|(_, p)| p["member"] == "colour_profile")
            .map(|(_, p)| p["value"]["key"].clone())
    };
    let mut d = Draft::default();
    assert_eq!(colour(&d), Some(json!("company.dbu-wh-24v")));
    d.set("colour", "en60204-machine").unwrap();
    assert_eq!(colour(&d), Some(json!("ew.en60204-1-machine")));
    d.set("colour", "iec60445-installation").unwrap();
    assert_eq!(colour(&d), Some(json!("ew.iec60445-installation")));
    assert_ne!(d.preview_key(), Draft::default().preview_key());
    d.set("report_blocks", "none").unwrap();
    assert!(
        pairs(d.commands().unwrap())
            .iter()
            .all(|(n, _)| *n != "report_block.create")
    );
    // Every shipped profile is a valid, unverified value of the member, with the project's own basis note.
    for (choice, text) in SHIPPED_COLOUR_PROFILES {
        let v: Value = serde_json::from_str(text).unwrap();
        assert_eq!(v["verified"], json!(false), "{choice}");
        assert_eq!(v["basis"], json!("standard"), "{choice}");
        assert!(v["rows"].as_array().is_some_and(|r| r.len() >= 8), "{choice}");
    }
}

/// A standard with a colour or a size profile gives its projects the wire colour and size table on a page of its
/// own, and its reports step and page tree say so; a standard with neither gives none, and the example's wire table
/// says why.
#[test]
fn the_wire_table_is_a_block_of_the_standard_where_it_has_a_profile() {
    let table = |d: &Draft| {
        pairs(d.commands().unwrap())
            .into_iter()
            .filter(|(n, p)| *n == "report_block.create" && p["source"]["kind"] == "profile_tables")
            .map(|(_, p)| p["first_folio"].clone())
            .collect::<Vec<_>>()
    };
    let mut d = Draft::default();
    assert_eq!(table(&d), [json!(STANDARD_WIRE_TABLE.1)]);
    let reports = d.example(Step::Reports).join("\n");
    assert!(
        reports.contains(&format!("Page {}, wire colours and sizes", STANDARD_WIRE_TABLE.1)),
        "{reports}"
    );
    d.set("colour", "default").unwrap();
    assert_eq!(table(&d).len(), 1, "the size profile alone has a table");
    d.set("size", "default").unwrap();
    assert!(table(&d).is_empty());
    assert!(
        !d.example(Step::Reports)
            .join("\n")
            .contains("wire colours and sizes")
    );
    let mut w = Wizard::new(d, Step::Colour);
    assert_eq!(w.example_page(), ExamplePage::WireTable);
    w.ensure_preview(None, "0", None);
    assert_eq!(
        w.preview_content().err().as_deref(),
        Some(strings::text(key!("wizard-preview-no-wire-table")))
    );
}

/// Report blocks None makes no wire colour and size table, profile or not, and the example's wire table says so
/// rather than showing the sample's.
#[test]
fn without_report_blocks_the_example_holds_no_wire_table() {
    let mut d = Draft::default();
    d.set("report_blocks", "none").unwrap();
    assert!(d.has_wire_profile());
    let mut w = Wizard::new(d, Step::Colour);
    w.ensure_preview(None, "0", None);
    assert_eq!(
        w.preview_content().err().as_deref(),
        Some(strings::text(key!("wizard-preview-no-report-blocks")))
    );
}

#[test]
fn the_logo_field_reads_its_file_and_reaches_the_company_command() {
    let dir = ew_testdir::Tmp::new("ew-wizard-logo");
    let svg = dir.join("logo.svg");
    std::fs::write(
        &svg,
        br#"<svg viewBox="0 0 40 10"><rect width="40" height="10"/></svg>"#,
    )
    .unwrap();
    let text = dir.join("notes.txt");
    std::fs::write(&text, b"not an image").unwrap();
    let mut d = Draft::default();
    assert_eq!(
        d.set(LOGO_FIELD, &text.to_string_lossy()),
        Err(key!("wizard-error-logo").into())
    );
    assert_eq!(
        d.set(LOGO_FIELD, &dir.join("missing.svg").to_string_lossy()),
        Err(key!("wizard-error-logo").into())
    );
    assert_eq!(d.get(LOGO_FIELD), "", "a refused file leaves the field as it was");
    // A file above the 512 KiB limit is refused by its size, before it is read.
    let big = dir.join("big.svg");
    let mut bytes = b"<svg viewBox='0 0 1 1'>".to_vec();
    bytes.resize(ew_api::MAX_LOGO_BYTES + 1, b' ');
    std::fs::write(&big, &bytes).unwrap();
    assert_eq!(
        d.set(LOGO_FIELD, &big.to_string_lossy()),
        Err(key!("wizard-error-logo-size").into())
    );
    bytes.truncate(ew_api::MAX_LOGO_BYTES);
    std::fs::write(&big, &bytes).unwrap();
    assert_eq!(
        d.set(LOGO_FIELD, &big.to_string_lossy()),
        Ok(()),
        "the limit itself passes"
    );
    d.set(LOGO_FIELD, "").unwrap();
    // A saved draft whose logo file is gone drops the logo and says so.
    let gone = Draft::from_json(&format!(
        "{{\"$schema\":\"{DRAFT_SCHEMA}\",\"step\":0,\"values\":{{\"company_logo\":{}}}}}",
        json!(dir.join("moved.svg").to_string_lossy())
    ))
    .unwrap()
    .0;
    assert!(gone.logo_lost() && gone.get(LOGO_FIELD).is_empty());
    assert!(!Draft::default().logo_lost());
    d.set(LOGO_FIELD, &svg.to_string_lossy()).unwrap();
    assert!(!d.logo_is_raster());
    let company = pairs(d.preview_commands())
        .into_iter()
        .find(|(n, _)| *n == "project.company.set")
        .unwrap()
        .1;
    let bytes = std::fs::read(&svg).unwrap();
    assert_eq!(company, json!({"logo": ew_api::base64_encode(&bytes)}));
    assert!(
        !d.preview_key().contains(&ew_api::base64_encode(&bytes)),
        "the preview key carries a digest, not the file"
    );
    assert_ne!(d.preview_key(), Draft::default().preview_key());
    let review = d.review();
    let line = review.iter().find(|l| l.key == LOGO_FIELD).unwrap();
    assert_eq!((line.value.as_str(), line.written), ("logo.svg", true));
    // The draft file keeps the path; reading it back reads the file again.
    let (back, _) = Draft::from_json(&d.to_json(Step::Company)).unwrap();
    assert_eq!(back, d);
    d.set(LOGO_FIELD, "").unwrap();
    assert_eq!(
        pairs(d.preview_commands()),
        pairs(Draft::default().preview_commands())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A refused SVG logo says what the rejecter found and how to export it again, as the asset gate words it.
#[test]
fn a_refused_svg_logo_says_how_to_export_again() {
    use ew_api::SvgHazard as H;
    let dir = ew_testdir::Tmp::new("ew-wizard-logo-svg");
    let cases = [
        (
            r#"<?xml version="1.0"?><!DOCTYPE svg [ <!ENTITY ns_svg "http://www.w3.org/2000/svg"> ]><svg xmlns="&ns_svg;" viewBox="0 0 4 4"/>"#,
            H::Entity,
        ),
        (
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><foreignObject width="4" height="4"/></svg>"#,
            H::ForeignObject,
        ),
        (
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4" onload="x()"/>"#,
            H::EventAttribute,
        ),
        (
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><image href="https://example.invalid/a.png" width="4" height="4"/></svg>"#,
            H::ExternalReference,
        ),
        (
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><path d="M0 0 A1e30 1 0 0 1 2 2"/></svg>"#,
            H::HugeNumber,
        ),
    ];
    for (i, (svg, hazard)) in cases.iter().enumerate() {
        let path = dir.join(format!("logo-{i}.svg"));
        std::fs::write(&path, svg.as_bytes()).unwrap();
        let refused = Draft::default().set(LOGO_FIELD, &path.to_string_lossy());
        let want = ew_api::asset_error_text(&ew_api::AssetError::UnsafeSvg(*hazard));
        assert_eq!(refused, Err(Refusal::Logo(want)), "{hazard:?}");
        let words = refused.unwrap_err().words();
        assert!(
            words.starts_with("The logo is not accepted: the SVG file cannot be used: ")
                && words.contains("SVG"),
            "{hazard:?}: {words}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_company_command_sends_only_the_members_the_draft_names() {
    // A notice alone must not send an empty name, which would erase the project's panel-builder name.
    let company = |d: &Draft| {
        pairs(d.preview_commands())
            .into_iter()
            .find(|(n, _)| *n == "project.company.set")
            .map(|(_, p)| p)
    };
    let mut d = Draft::default();
    assert_eq!(company(&d), None);
    d.set("company_notice", "Property of Example Panels.").unwrap();
    assert_eq!(
        company(&d),
        Some(json!({"notice": "Property of Example Panels."}))
    );
    let mut d = Draft::default();
    d.set("company_name", "Example Panels").unwrap();
    assert_eq!(company(&d), Some(json!({"name": "Example Panels"})));
}

#[test]
fn the_draft_round_trips_and_drops_what_is_not_valid() {
    let mut d = Draft::default();
    d.set("company_name", "Example Panels").unwrap();
    d.set("csa_mains", "2.5").unwrap();
    let text = d.to_json(Step::Numbering);
    assert!(text.ends_with('\n'));
    let (back, step) = Draft::from_json(&text).unwrap();
    assert_eq!(back, d);
    assert_eq!(step, Step::Numbering);
    assert_eq!(back.to_json(step), text);
    let damaged = r#"{"$schema":"ew.wizard-draft/1","step":99,"values":{"csa_mains":"x","colour":"default","nope":"1"}}"#;
    let (back, step) = Draft::from_json(damaged).unwrap();
    assert_eq!(step, Step::Company);
    assert_eq!(back.get("csa_mains"), "1.5", "an invalid value keeps the default");
    assert_eq!(back.get("colour"), "default");
    assert!(Draft::from_json("{}").is_none());
    assert!(Draft::from_json("not json").is_none());
}

#[test]
fn the_review_marks_what_is_written() {
    let review = Draft::default().review();
    assert_eq!(review.len(), FIELDS.len());
    let by = |label: &str| review.iter().find(|l| l.label == label).unwrap().clone();
    assert!(by(strings::text(key!("wizard-field-xref"))).written);
    // Every field is written but the check scheme, whose command is `HumanOnly` (ADR-0008 am. 3).
    for f in FIELDS {
        assert_eq!(f.written, f.key != "check_scheme", "{}", f.key);
    }
    assert!(by(strings::text(key!("wizard-field-company-name"))).written);
    assert!(!by(strings::text(key!("wizard-field-check-scheme"))).written);
    assert_eq!(by(strings::text(key!("wizard-field-company-name"))).value, "none");
}

/// Every line of the review says what was chosen in words: a choice by its label, an empty field as "none", a
/// numbering format with the tag it gives, the sections by number, title and pages; none is a bare sample.
#[test]
fn the_review_lines_read_as_sentences() {
    let review = Draft::default().review();
    let line = |key: &str| review.iter().find(|l| l.key == key).unwrap().sentence();
    assert_eq!(line("decimal"), "Decimal separator: Point, as in 0.75");
    assert_eq!(line("size"), "Wire cross-sections: Company sizes");
    assert!(!strings::text(key!("wizard-use-for-new-note")).contains("…."));
    assert!(!strings::text(key!("wizard-later-review")).contains("…."));
    assert_eq!(
        line("date_format"),
        "Date format: Day-month-year, as in 14-03-2026"
    );
    assert_eq!(line("location_node"), "Location node (+): none");
    assert_eq!(
        line("device_format"),
        "Device numbering format: {page}{letter}{counter}, as in -102K3"
    );
    assert_eq!(
        line("sections"),
        "Sections: Section 1, Wiring Definition: pages 100 to 199 \u{b7} Section 2, Pneumatics: pages 200 to 299 \u{b7} \
         Section 9, Nomenclature: pages 900 to 999"
    );
    for l in &review {
        assert_ne!(l.value, "-", "{}", l.key);
        assert!(l.sentence().starts_with(&format!("{}: ", l.label)), "{}", l.key);
    }
}

#[test]
fn custom_colour_profile_seeds_edits_and_round_trips() {
    let mut d = Draft::default();
    d.set("colour", "iec60445-installation").unwrap();
    d.set("colour", "custom").unwrap();
    let unedited = d.colour_value().expect("custom profile");
    assert_eq!(unedited["verified"], json!(false));
    assert!(unedited.get("basis_note").is_some(), "unedited keeps basis_note");
    assert_eq!(unedited["standards"], json!({ "en": "IEC 60445 / IEC 60757" }));
    let unedited_example = d.example(Step::Colour).join("\n");
    assert!(unedited_example.contains("IEC 60445"), "{unedited_example}");
    assert!(
        unedited_example.contains("not yet been checked"),
        "{unedited_example}"
    );

    let before = d.custom_colour_rows();
    assert!(!before.is_empty());
    assert!(d.set_colour_row(0, "NOTACOLOUR").is_err());
    // Invalid edit keeps preset metadata intact.
    assert_eq!(
        d.colour_value().unwrap()["standards"],
        json!({ "en": "IEC 60445 / IEC 60757" })
    );

    d.set_colour_row(0, "groen-geel").unwrap();
    assert_eq!(d.custom_colour_rows()[0].code, "GN/YE");
    assert_eq!(d.custom_colour_rows()[0].swatches.len(), 2);
    let edited = d.colour_value().expect("edited custom profile");
    assert_eq!(edited["basis"], json!("company_convention"));
    assert_eq!(edited["verified"], json!(false));
    assert!(edited.get("standards").is_none(), "edited clears standards");
    assert!(edited.get("basis_note").is_none(), "edited clears basis_note");
    assert_eq!(
        edited["rows"][0]["colour_name"],
        json!({ "en": "Green / Yellow", "nl": "Groen / Geel" })
    );
    let edited_example = d.example(Step::Colour).join("\n");
    assert!(
        edited_example.contains("company's own colour convention"),
        "{edited_example}"
    );
    assert!(
        !edited_example.contains("IEC 60445") && !edited_example.contains("EN 60204"),
        "{edited_example}"
    );

    let saved = d.to_json(Step::Colour);
    let (loaded, step) = Draft::from_json(&saved).unwrap();
    assert_eq!(step, Step::Colour);
    assert_eq!(loaded.get("colour"), "custom");
    assert_eq!(loaded.custom_colour_rows()[0].code, "GN/YE");
    assert!(loaded.colour_value().unwrap().get("standards").is_none());
}

#[test]
fn dutch_colour_example_uses_dutch_colour_names() {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            strings::set_locale("en");
        }
    }
    let _restore = Restore;
    assert!(strings::set_locale("nl"));
    let mut d = Draft::default();
    d.set("colour", "sample").unwrap();
    let sample_nl = d.example(Step::Colour).join("\n");
    assert!(sample_nl.contains("donkerblauw"), "{sample_nl}");
    assert!(sample_nl.contains("wit"), "{sample_nl}");
    assert!(!sample_nl.contains("dark blue"), "{sample_nl}");

    d.set("colour", "custom").unwrap();
    d.set_colour_row(0, "RD").unwrap();
    let custom_nl = d.example(Step::Colour).join("\n");
    assert!(custom_nl.contains("rood"), "{custom_nl}");
    assert!(custom_nl.contains("eigen kleurconventie"), "{custom_nl}");
}

#[test]
fn first_revision_updates_preview_key() {
    let mut d = Draft::default();
    let k1 = d.preview_key();
    d.set("first_revision", "V2.0").unwrap();
    assert_ne!(d.preview_key(), k1);
    let session = build_preview(Path::new(ew_testdir::SAMPLE), "0.0.0-test", &d)
        .expect("live revision preview builds cleanly");
    assert_eq!(
        session.open_revision_info().map(|(_, label)| label),
        Some("V2.0".to_owned())
    );
}

#[test]
fn iec60445_pen_keeps_free_text_and_dutch_examples_have_no_english_words() {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            strings::set_locale("en");
        }
    }
    let _restore = Restore;

    // English IEC 60445: PEN retains its free text and differs from PE.
    assert!(strings::set_locale("en"));
    let mut d = Draft::default();
    d.set("colour", "iec60445-installation").unwrap();
    let en_iec = d.example(Step::Colour).join("\n");
    assert!(
        en_iec.contains("PEN green / yellow, blue marking"),
        "PEN must print free text: {en_iec}"
    );
    assert!(
        en_iec.contains("Protective earth green / yellow,"),
        "PE stays plain: {en_iec}"
    );

    // Dutch across all 3 shipped profiles and custom: zero English group/function/colour names.
    assert!(strings::set_locale("nl"));
    let en_iec_nl = {
        d.set("colour", "iec60445-installation").unwrap();
        d.example(Step::Colour).join("\n")
    };
    assert!(
        en_iec_nl.contains("PEN groen / geel, blauwe markering"),
        "Dutch PEN must print free text: {en_iec_nl}"
    );
    assert!(
        en_iec_nl.contains("Beschermingsaarde groen / geel,"),
        "Dutch PE stays plain: {en_iec_nl}"
    );

    let forbidden = [
        "Analogue Signals",
        "Positive",
        "Negative",
        "Neutral",
        "Protective earth",
        "Functional earth",
        "AC power",
        "AC control",
        "DC control",
        "Phase 1",
        "Phase 2",
        "Phase 3",
        "Dark Blue",
        "dark blue",
        "Light Blue",
        "light blue",
        "Yellow / Green",
        "Green / Yellow",
        "blue marking",
        "Black",
        "Brown",
        "Grey",
        "Pink",
        "White",
        "Red",
    ];

    for choice in ["sample", "en60204-machine", "iec60445-installation"] {
        d.set("colour", choice).unwrap();
        let text = d.example(Step::Colour).join("\n");
        for word in forbidden {
            assert!(
                !text.contains(word),
                "Dutch colour example for `{choice}` leaked English `{word}`:\n{text}"
            );
        }
    }
    d.set("colour", "sample").unwrap();
    let rows_nl = d.custom_colour_rows();
    assert!(
        rows_nl
            .iter()
            .any(|r| r.group == "Analoge signalen" && r.function == "Positief"),
        "sample custom rows in Dutch: {rows_nl:?}"
    );
    d.set("colour", "custom").unwrap();
    d.set_colour_row(0, "GN/YE").unwrap();
    let custom_nl = d.example(Step::Colour).join("\n");
    for word in forbidden {
        assert!(
            !custom_nl.contains(word),
            "Dutch colour example for `custom` leaked English `{word}`:\n{custom_nl}"
        );
    }
}

#[test]
fn a_dutch_window_writes_the_cross_sections_with_a_comma() {
    assert!(strings::set_locale("nl"));
    let mut d = Draft::default();
    d.set("csa_mains", "2.5").unwrap();
    assert_eq!(d.shown("csa_mains"), "2,5", "the field");
    assert_eq!(d.get("csa_mains"), "2.5", "what the project stores");
    let example = d.example(Step::Size).join("\n");
    assert!(
        example.contains("0,75 mm²") && example.contains("2,5 mm²"),
        "{example}"
    );
    let review: Vec<String> = d
        .review()
        .into_iter()
        .filter(|l| l.step == Step::Size)
        .map(|l| l.value)
        .collect();
    assert!(review.contains(&"2,5".to_owned()), "{review:?}");
    assert!(strings::set_locale("en"));
}

/// FT-3094: a 190-character two-sentence notice fits the shipped title blocks at the starting text height without
/// warning; raising Text height so the cell shrinks the notice without cutting shows a quiet note (live while typing
/// and once committed, in English and Dutch); a notice too long for the floor gives the editor's exact warning alone
/// (without refusing the field); lowering `company_notice_height` clears both and writes the `titleblock.notice` style.
#[test]
fn notice_height_and_overflow_warning_in_wizard() {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            strings::set_locale("en");
        }
    }
    let _restore = Restore;
    assert!(strings::set_locale("en"));

    let mut w = Wizard::new(Draft::default(), Step::Company);
    // Short notice fits at the starting height with neither note nor warning.
    w.draft
        .set("company_notice", "Copyright Northwind Controls BV.")
        .unwrap();
    assert_eq!(w.notice_warning(None), None);
    assert_eq!(w.notice_shrunk(None), None);

    let notice_190 = "All rights reserved by Northwind Controls Ltd. This technical drawing remains our sole property and must not be copied, modified, or disclosed to third parties without prior written consent.";
    assert_eq!(notice_190.chars().count(), 190);
    w.draft.set("company_notice", notice_190).unwrap();
    assert_eq!(
        w.notice_warning(None),
        None,
        "190-character notice should fit at the starting height without warning"
    );

    // Raising the text height on a notice that fills its cell shrinks it without cutting: quiet note appears
    // live while typing and once committed, in English and Dutch.
    assert_eq!(
        w.notice_shrunk(Some((NOTICE_HEIGHT_FIELD, "2.4"))).as_deref(),
        Some("The title block makes this notice smaller to fit its cell."),
        "live typing raised height shows English shrunk note"
    );
    w.draft.set(NOTICE_HEIGHT_FIELD, "2.4").unwrap();
    assert_eq!(w.notice_warning(None), None);
    assert_eq!(
        w.notice_shrunk(None).as_deref(),
        Some("The title block makes this notice smaller to fit its cell."),
        "committed raised height shows English shrunk note"
    );
    assert!(strings::set_locale("nl"));
    assert_eq!(
        w.notice_shrunk(None).as_deref(),
        Some("Het titelblok maakt deze mededeling kleiner zodat ze in het vak past."),
        "Dutch shrunk note"
    );
    assert!(strings::set_locale("en"));

    // Resetting height to 1.32 mm and setting a too-long notice shows only the overflow warning (never the shrunk note).
    w.draft.set(NOTICE_HEIGHT_FIELD, DEFAULT_NOTICE_HEIGHT).unwrap();
    let too_long = format!(
        "{notice_190} Any unauthorized reproduction, distribution, or commercial exploitation in whole or in part is strictly prohibited and subject to legal action."
    );
    w.draft.set("company_notice", &too_long).unwrap();
    assert_eq!(
        w.notice_warning(None).as_deref(),
        Some(
            "The notice does not fit its place in the title block. Shorten it or set a smaller text height."
        ),
        "English overflow warning"
    );
    assert_eq!(
        w.notice_shrunk(None),
        None,
        "overflow warning takes precedence over shrunk note"
    );
    assert!(strings::set_locale("nl"));
    assert_eq!(
        w.notice_warning(None).as_deref(),
        Some(
            "De mededeling past niet op haar plaats in het titelblok. Kort haar in of kies een kleinere teksthoogte."
        ),
        "Dutch overflow warning"
    );
    assert!(strings::set_locale("en"));

    // Lowering text height to 0.9 mm clears the warning and shrunk note and writes `titleblock.notice` into `text_styles`.
    w.draft.set(NOTICE_HEIGHT_FIELD, "0.9").unwrap();
    assert_eq!(
        w.notice_warning(None),
        None,
        "lowering text height clears the overflow warning"
    );
    assert_eq!(
        w.notice_shrunk(None),
        None,
        "lowering text height clears the shrunk note"
    );
    let styles_cmd = w
        .draft
        .preview_commands()
        .into_iter()
        .find_map(|c| {
            let j = c.to_json().ok()?;
            (c.name() == "project.settings.set" && j["member"] == "text_styles").then_some(j)
        })
        .expect("text_styles command");
    assert!(
        styles_cmd["value"][ew_api::NOTICE_STYLE]["size"]
            .as_i64()
            .is_some(),
        "titleblock.notice style written: {styles_cmd}"
    );
}
