// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `page.new`, `structure.new` and `external_ref.new` at the view-model level, on a new project (the
//! builtin template) in both modes: the pages 101 to 103 and the node and reference of folio 101's external points, the
//! refusals, the creation dialog of the window, the menu entries and the dialog's describe lines.

use crate::common;
use ew_viewmodel::key;

use common::{Tmp, at, done, refused};
use ew_api::Session;
use ew_viewmodel::actions::{MenuEntry, menu_model};
use ew_viewmodel::describe::describe;
use ew_viewmodel::navigator::RowKind;
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use ew_viewmodel::tools::PreviewStatus;
use serde_json::{Value, json};

fn shell_in(tmp: &Tmp, mode: Mode) -> ShellModel {
    tmp.empty_shell(mode)
}

/// A shell in `mode` with a new project (`new.ew` of `tmp`, the builtin template) open.
fn new_project(tmp: &Tmp, mode: Mode) -> ShellModel {
    let mut shell = shell_in(tmp, mode);
    common::make_project(&mut shell, &tmp.0.join("new.ew"), &[]);
    shell
}

fn failed(shell: &mut ShellModel, action: &str, params: Value) -> String {
    match shell.dispatch(action, &params) {
        Outcome::Failed { message } => message,
        other => panic!("{action} {params}: {other:?}"),
    }
}

#[test]
fn page_new_creates_folios_101_to_103_in_a_new_project() {
    let tmp = Tmp::new("pagenew");
    let mut shell = new_project(&tmp, Mode::Headless);
    let before = shell.page_labels().len();
    done(
        &mut shell,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Power Supply 1 - Main Current"}),
    );
    // A number is a folio too, as a script written by hand may give it.
    done(&mut shell, "page.new", json!({"folio": 102}));
    done(
        &mut shell,
        "page.new",
        json!({"folio": "103", "type": "single_line", "title": null}),
    );
    let labels = shell.page_labels().to_vec();
    assert_eq!(labels.len(), before + 3, "{labels:?}");
    for folio in ["101", "102", "103"] {
        assert!(labels.iter().any(|l| l == folio), "{folio} in {labels:?}");
    }
    let rows = shell.page_rows().to_vec();
    let kind = |folio: &str| {
        ew_viewmodel::ew_api::output::page_kind_name(&rows.iter().find(|r| r.folio == folio).unwrap().kind)
    };
    assert_eq!(kind("101"), "multi_line");
    assert_eq!(kind("102"), "multi_line", "the default type");
    assert_eq!(kind("103"), "single_line");
    assert_eq!(
        rows.iter().find(|r| r.folio == "101").unwrap().title,
        "Power Supply 1 - Main Current"
    );
    // The new page is shown; three creations are three undo steps.
    assert_eq!(shell.current_folio(), Some("103"));
    assert_eq!(shell.recorded_commands().len(), 3);
    assert!(shell.recorded_commands().iter().all(|c| c.cmd == "page.create"));
    for _ in 0..3 {
        done(&mut shell, "edit.undo", json!({}));
    }
    assert_eq!(shell.page_labels().len(), before);
    shell.shutdown();
}

/// A page's Number row shows the number the page prints ("101a", not 101) and offers Renumber pages… on the page's
/// section: the row was read-only with no way on, and said 105 for page 105.1.
#[test]
fn a_page_s_number_row_shows_what_it_prints_and_offers_renumber_pages() {
    let tmp = Tmp::new("page-number-row");
    let mut shell = new_project(&tmp, Mode::Gui);
    done(
        &mut shell,
        "section.new",
        json!({"number": 1, "title": "Power", "first": 100, "last": 199}),
    );
    done(&mut shell, "page.new", json!({"folio": "101", "section": "1"}));
    done(&mut shell, "page.new", json!({"folio": "101a", "section": "1"}));
    done(&mut shell, "select.set", json!({"ids": []}));
    let sheet = shell.property_grid().sheet().unwrap().clone();
    let (_, row) = ew_viewmodel::properties::find_row(&sheet, "page/folio.number").expect("the Number row");
    assert_eq!(ew_viewmodel::properties::value_text(row), "101a");
    assert!(ew_viewmodel::properties::find_row(&sheet, "page/folio.label").is_none());
    let row = "page/folio.number";
    let index = (shell.row_menu(row).iter())
        .position(|i| *i == ew_viewmodel::properties::RowMenuItem::RenumberPages)
        .expect("the row offers it");
    done(&mut shell, "props.row", json!({"to": row}));
    done(&mut shell, "props.row_menu", json!({}));
    done(&mut shell, "props.choose", json!({"index": index}));
    let form = common::form(&shell);
    assert_eq!(form.action, "pages.renumber");
    let section = form.fields.iter().find(|f| f.name == "section").unwrap();
    assert_eq!(section.value, "1", "the page's own section");
}

/// The message of a new node names it with its parents ("+MA+FB"): "+FB" alone is another node's name.
#[test]
fn a_new_node_is_named_with_its_parents() {
    let tmp = Tmp::new("structure-named");
    let mut shell = new_project(&tmp, Mode::Gui);
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "MA"}),
    );
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "FB", "parent": "+MA"}),
    );
    let said = shell.toast().expect("its message").text.clone();
    assert!(said.contains("+MA+FB"), "{said}");
}

#[test]
fn a_label_a_section_and_the_refusals_of_page_new() {
    let tmp = Tmp::new("pagenew-refused");
    let mut shell = new_project(&tmp, Mode::Headless);
    done(&mut shell, "page.new", json!({"folio": "101"}));
    // `101a` is the number 101 with the label 101a.
    done(&mut shell, "page.new", json!({"folio": "101a"}));
    assert!(shell.page_labels().iter().any(|l| l == "101a"));
    // A folio of the section's own range is not needed here: an unknown section is refused by its number.
    let m = failed(&mut shell, "page.new", json!({"folio": "104", "section": "9"}));
    assert!(m.contains("no section 9"), "{m}");
    let m = failed(&mut shell, "page.new", json!({"folio": "101"}));
    assert!(m.contains("has folio 101. Choose"), "{m}");
    let m = failed(&mut shell, "page.new", json!({"folio": "A1"}));
    assert_eq!(
        m,
        "“A1” is not a valid page number. A page number must start with a digit."
    );
    let m = failed(&mut shell, "page.new", json!({"folio": "105", "type": "report"}));
    assert!(
        m.starts_with("“report” is not a page type. Use one of: title_page"),
        "{m}"
    );
    assert_eq!(
        failed(&mut shell, "page.new", json!({})),
        "Missing parameter “folio”."
    );
    assert_eq!(
        failed(&mut shell, "page.new", json!({"folio": 105, "title": true})),
        "Parameter “title” is not valid."
    );
    // Nothing of the refusals was committed.
    assert_eq!(shell.recorded_commands().len(), 2);
    shell.shutdown();
}

/// New page proposed folio 3 and kept it when section 2 (pages 200 to 299) was
/// chosen; 200, typed, was its divider page. Choosing a section in the form proposes its first free folio past the
/// divider page.
#[test]
fn page_new_proposes_the_first_free_folio_of_the_section_chosen() {
    let tmp = Tmp::new("pagenew-section");
    let mut shell = new_project(&tmp, Mode::Gui);
    let create = json!({"cmd": "section.create", "params": {
        "number": 7, "folio_range": [700, 799], "title": "Pneumatics", "divider": true}});
    done(&mut shell, "command.run", create);
    done(&mut shell, "page.new", json!({}));
    let folio = |shell: &ShellModel| {
        let form = common::form(shell);
        form.fields
            .iter()
            .find(|f| f.name == "folio")
            .unwrap()
            .value
            .clone()
    };
    assert!(!folio(&shell).starts_with('7'), "{}", folio(&shell));
    shell.set_form_field("section", "7");
    assert_eq!(folio(&shell), "701", "past the divider page 700");
    assert_eq!(shell.submit_form(), Outcome::Done);
    done(&mut shell, "page.new", json!({}));
    shell.set_form_field("section", "7");
    assert_eq!(folio(&shell), "702", "the next free one");
    shell.shutdown();
}

/// New page from a page
/// row's right-click proposes the next free number after that page inside its section, whichever page is open; from
/// a section's row, the next free number after the section's last page. The dialog says where the page will stand,
/// and names the page that has a folio typed that is in use, as the refusal does.
#[test]
fn page_new_from_a_rows_right_click_proposes_the_folio_after_it() {
    let tmp = Tmp::new("pagenew-at");
    let mut shell = new_project(&tmp, Mode::Gui);
    let create = json!({"cmd": "section.create", "params": {
        "number": 1, "folio_range": [100, 199], "title": "Wiring", "divider": true}});
    done(&mut shell, "command.run", create);
    for (folio, title) in [("101", "Supply"), ("102", "Motors"), ("105", "Controls")] {
        done(
            &mut shell,
            "page.new",
            json!({"folio": folio, "title": title, "section": "1"}),
        );
    }
    let row = |shell: &ShellModel, end: &str| {
        shell
            .shown_rows(ew_viewmodel::navigators::NavKind::Pages)
            .into_iter()
            .find(|r| r.key.ends_with(end))
            .unwrap_or_else(|| panic!("a row ending {end}"))
    };
    let id = |shell: &ShellModel, folio: &str| {
        shell
            .page_rows()
            .iter()
            .find(|r| r.folio == folio)
            .map(|r| r.id.to_string())
            .unwrap()
    };
    let folio = |shell: &ShellModel| {
        common::form(shell)
            .fields
            .iter()
            .find(|f| f.name == "folio")
            .unwrap()
            .value
            .clone()
    };
    let new_page = |shell: &ShellModel, end: &str| {
        ew_viewmodel::command_bar::pages_tree_menu(shell, &row(shell, end))
            .into_iter()
            .find(|i| i.id == "page.new")
            .expect("New page")
    };
    // On the page 101, while 105 is open: after 101, 102 being taken.
    let item = new_page(&shell, &format!("p:{}", id(&shell, "101")));
    done(&mut shell, "page.new", item.params);
    assert_eq!(folio(&shell), "103");
    let note = shell.form_note(&common::form(&shell), "folio").unwrap();
    assert_eq!(note, "Placed after 102 Motors, before 105 Controls");
    // A folio in use: the line and the refusal name its page.
    shell.set_form_field("folio", "102");
    let note = shell.form_note(&common::form(&shell), "folio").unwrap();
    assert_eq!(
        note,
        "Page 102 Motors already has this number. Choose a free one."
    );
    assert_ne!(shell.submit_form(), Outcome::Done);
    let error = common::form(&shell)
        .error
        .as_ref()
        .and_then(ew_viewmodel::strings::Kept::words)
        .unwrap_or_default();
    assert!(
        error.contains("page 102 Motors already has folio 102. Choose"),
        "{error}"
    );
    done(&mut shell, "ui.dismiss", json!({}));
    // On the section: after its last page.
    let item = new_page(&shell, "s:1");
    done(&mut shell, "page.new", item.params);
    assert_eq!(folio(&shell), "106");
    shell.shutdown();
}

/// New page follows the kind chosen (a first wiring page was proposed into the front matter, a fluid
/// page into the wiring section) and offers the end of the section as a place in words; the line under the folio says
/// where the number in the field puts the page; a number the person typed stays when the kind changes.
#[test]
fn page_new_follows_the_kind_and_offers_the_end_of_the_section() {
    let tmp = Tmp::new("pagenew-kind");
    let mut shell = new_project(&tmp, Mode::Gui);
    for (number, first, title) in [(1, 100, "Wiring Definition"), (2, 200, "Pneumatics")] {
        let create = json!({"cmd": "section.create", "params": {
            "number": number, "folio_range": [first, first + 99], "title": title, "divider": true}});
        done(&mut shell, "command.run", create);
    }
    done(&mut shell, "page.goto", json!({"folio": "1"}));
    let field = |shell: &ShellModel, name: &str| {
        common::form(shell)
            .fields
            .iter()
            .find(|f| f.name == name)
            .unwrap()
            .value
            .clone()
    };
    // A wiring page, the front matter open: into the wiring section, not the front matter.
    done(&mut shell, "page.new", json!({}));
    assert_eq!(
        (field(&shell, "folio"), field(&shell, "section")),
        ("101".to_owned(), "1".to_owned())
    );
    // A fluid page: the pneumatics section.
    shell.set_form_field("type", "fluid");
    assert_eq!(
        (field(&shell, "folio"), field(&shell, "section")),
        ("201".to_owned(), "2".to_owned())
    );
    shell.set_form_field("type", "multi_line");
    assert_eq!(field(&shell, "folio"), "101");
    assert_eq!(shell.submit_form(), Outcome::Done);
    for folio in ["102", "105"] {
        done(&mut shell, "page.new", json!({"folio": folio, "section": "1"}));
    }
    // From the page 101: after it (103), or at the end of its section (106), in words.
    done(&mut shell, "page.goto", json!({"folio": "101"}));
    done(&mut shell, "page.new", json!({}));
    assert_eq!(field(&shell, "folio"), "103");
    let form = common::form(&shell);
    let place = form.fields.iter().find(|f| f.name == "place").unwrap();
    let words: Vec<&str> = place.options.iter().map(|o| o.1.as_str()).collect();
    assert_eq!(words, ["After 102", "At the end of section 1 Wiring Definition"]);
    assert_eq!(
        shell.form_note(&form, "folio").unwrap(),
        "Placed after 102, before 105"
    );
    shell.set_form_field("place", "end");
    assert_eq!(field(&shell, "folio"), "106");
    let form = common::form(&shell);
    assert_eq!(
        shell.form_note(&form, "folio").unwrap(),
        "Placed after 105, as the last page of the section"
    );
    // A number typed stays when the kind changes; the Place choice names the page it stands after, as the line does.
    shell.set_form_field("place", "after");
    shell.set_form_field("folio", "150");
    let form = common::form(&shell);
    let place = form.fields.iter().find(|f| f.name == "place").unwrap();
    assert_eq!(place.options[0].1, "After 105");
    assert_eq!(
        shell.form_note(&form, "folio").unwrap(),
        "Placed after 105, as the last page of the section"
    );
    shell.set_form_field("type", "fluid");
    assert_eq!(field(&shell, "folio"), "150");
    shell.shutdown();
}

/// A fluid page was numbered into the wiring section, which holds a bus page, while the empty
/// section "Pneumatics" the wizard makes for fluid pages existed. A section the wizard made for the kind takes the
/// first page of that kind; a section with a title of the person's own is left alone.
#[test]
fn a_fluid_page_goes_into_the_empty_pneumatics_section() {
    let tmp = Tmp::new("pagenew-fluid-section");
    let mut shell = new_project(&tmp, Mode::Gui);
    for (number, first, title) in [
        (1, 100, "Wiring Definition"),
        (2, 200, "Air and oil"),
        (3, 300, "Pneumatics"),
    ] {
        let create = json!({"cmd": "section.create", "params": {
            "number": number, "folio_range": [first, first + 99], "title": title, "divider": true}});
        done(&mut shell, "command.run", create);
    }
    for (folio, kind) in [("101", "multi_line"), ("103", "bus_topology")] {
        done(
            &mut shell,
            "page.new",
            json!({"folio": folio, "section": "1", "type": kind}),
        );
    }
    done(&mut shell, "page.goto", json!({"folio": "101"}));
    done(&mut shell, "page.new", json!({}));
    shell.set_form_field("type", "fluid");
    let form = common::form(&shell);
    let value = |n: &str| form.fields.iter().find(|f| f.name == n).unwrap().value.clone();
    assert_eq!(
        (value("folio"), value("section")),
        ("301".to_owned(), "3".to_owned())
    );
    done(&mut shell, "ui.dismiss", json!({}));
    // The fluid page the program makes by itself (Fluid ▸ Symbol on a project without one) goes there too.
    done(&mut shell, "fluid.symbol", json!({}));
    done(&mut shell, "ui.dismiss", json!({}));
    let made = shell
        .page_rows()
        .iter()
        .find(|r| ew_viewmodel::ew_api::output::page_kind_name(&r.kind) == "fluid")
        .cloned()
        .expect("the fluid page made");
    assert_eq!(
        (made.folio.as_str(), made.section.map(|(n, _)| n)),
        ("301", Some(3))
    );
    shell.shutdown();
}

/// New page's Connection grid, the current page's by default, the grid given otherwise, a wrong word
/// refused in words; in Properties an empty page's Connection grid row is a choice outside Advanced, set in its words,
/// and a page that holds items keeps its grid, refused in words.
#[test]
fn page_new_takes_a_connection_grid_and_properties_changes_an_empty_pages() {
    let tmp = Tmp::new("pagenew-grid");
    let mut shell = new_project(&tmp, Mode::Gui);
    let grid = |shell: &ShellModel| shell.canvas().unwrap().page().snapper.grid();
    let qet = grid(&shell);
    assert_eq!(qet, (7_937_500, 3));
    done(&mut shell, "page.new", json!({}));
    let form = common::form(&shell);
    let field = form.fields.iter().find(|f| f.name == "grid").unwrap();
    assert_eq!(
        (field.label_key.as_str(), field.value.as_str()),
        ("form-grid", "qet_10px")
    );
    assert_eq!(
        field
            .choices
            .iter()
            .map(|c| ew_viewmodel::strings::choice_text(c))
            .collect::<Vec<_>>(),
        ["4 mm", "2.65 mm"]
    );
    shell.set_form_field("folio", "201");
    shell.set_form_field("grid", "mm4");
    assert_eq!(shell.submit_form(), Outcome::Done);
    assert_eq!(grid(&shell), (4_000_000, 1));
    // Without a grid New page takes the current page's.
    let mut headless = new_project(&Tmp::new("pagenew-grid-headless"), Mode::Headless);
    done(&mut headless, "page.new", json!({"folio": "201", "grid": "mm4"}));
    done(&mut headless, "page.new", json!({"folio": "202"}));
    assert_eq!(grid(&headless), (4_000_000, 1));
    done(
        &mut headless,
        "page.new",
        json!({"folio": "203", "grid": "qet_10px"}),
    );
    assert_eq!(grid(&headless), qet);
    assert_eq!(
        failed(&mut headless, "page.new", json!({"folio": "204", "grid": "5mm"})),
        "“5mm” is not a connection grid. Use one of: mm4, qet_10px."
    );
    // Properties: the empty page 203's Connection grid row is on show without Advanced and takes "4 mm".
    done(&mut headless, "select.set", json!({"ids": []}));
    let page = headless.current_page().unwrap().uuid_text();
    let sheet = headless.property_grid().sheet().unwrap().clone();
    let section = sheet.sections.iter().find(|s| s.kind == "page").unwrap();
    let row = section.rows.iter().find(|r| r.key == "page/grid").unwrap();
    assert!(!ew_viewmodel::properties::is_advanced(row));
    assert_eq!(ew_viewmodel::properties::value_text(row), "2.65 mm");
    done(&mut headless, "props.edit", json!({"row": "page/grid"}));
    let choices: Vec<String> = headless
        .property_grid()
        .choices()
        .unwrap()
        .items
        .iter()
        .map(|(t, _)| t.clone())
        .collect();
    assert_eq!(choices, ["4 mm", "2.65 mm"]);
    done(&mut headless, "props.choose", json!({"index": 0}));
    assert_eq!(grid(&headless), (4_000_000, 1));
    done(
        &mut headless,
        "props.set",
        json!({"row": "page/grid", "value": "2.65 mm"}),
    );
    assert_eq!(grid(&headless), qet);
    // A page that holds an item keeps its grid.
    done(
        &mut headless,
        "command.run",
        json!({"cmd": "item.place", "params": {"page": page, "kind": {"free_text": {"text": "Note",
            "at": [50_800_000, 30_480_000], "angle": 0, "style": "text.normal", "align": "centre"}}}}),
    );
    assert_eq!(
        failed(
            &mut headless,
            "props.set",
            json!({"row": "page/grid", "value": "4 mm"})
        ),
        "page 203 is not empty. Change the Connection grid in the page's Properties. The items are then moved to the new grid."
    );
    assert_eq!(grid(&headless), qet);
    headless.shutdown();
    shell.shutdown();
}

/// On a page whose grid is neither choice (an imported 5 mm one) New page still takes the current page's
/// grid, in both front ends; the dialog's Connection grid field is then empty.
#[test]
fn page_new_on_a_page_of_another_grid_takes_that_grid() {
    for mode in [Mode::Headless, Mode::Gui] {
        let tmp = Tmp::new("pagenew-odd-grid");
        let mut shell = new_project(&tmp, mode);
        let grid = |shell: &ShellModel| shell.canvas().unwrap().page().snapper.grid();
        done(
            &mut shell,
            "command.run",
            json!({"cmd": "page.create", "params": {"number": 150, "grid": {"num": 5_000_000, "den": 1}}}),
        );
        done(&mut shell, "page.goto", json!({"folio": "150"}));
        assert_eq!(grid(&shell), (5_000_000, 1));
        if mode == Mode::Gui {
            done(&mut shell, "page.new", json!({}));
            let form = common::form(&shell);
            let field = form.fields.iter().find(|f| f.name == "grid").unwrap();
            assert_eq!(field.value, "");
            shell.set_form_field("folio", "151");
            assert_eq!(shell.submit_form(), Outcome::Done);
        } else {
            done(&mut shell, "page.new", json!({"folio": "151"}));
        }
        assert!(shell.page_labels().iter().any(|l| l == "151"));
        assert_eq!(grid(&shell), (5_000_000, 1), "{mode:?}");
        shell.shutdown();
    }
}

#[test]
fn the_new_actions_are_refused_without_a_project_and_read_only() {
    let tmp = Tmp::new("create-refused");
    let mut shell = shell_in(&tmp, Mode::Headless);
    for (action, params) in [
        ("page.new", json!({"folio": "101"})),
        (
            "structure.new",
            json!({"kind": "location", "designation": "J-E-206"}),
        ),
        (
            "external_ref.new",
            json!({"location": "J-E-206", "device": "JE-N1000-03"}),
        ),
    ] {
        assert_eq!(
            refused(&mut shell, action, params.clone()),
            "reason-no-project",
            "{action}"
        );
    }
    let tmp = Tmp::new("create-ro");
    let mut shell = tmp.sample_shell("101");
    for (action, params) in [
        ("page.new", json!({"folio": "901"})),
        (
            "structure.new",
            json!({"kind": "location", "designation": "J-E-206"}),
        ),
        ("external_ref.new", json!({"location": "J-E-206", "device": "x"})),
    ] {
        assert_eq!(
            refused(&mut shell, action, params),
            "reason-read-only",
            "{action}"
        );
    }
}

/// The nodes and external references of the project `new.ew` of `tmp` as saved: (aspect, code, parent code) and
/// (location code, device, connection, project).
#[allow(clippy::type_complexity)]
fn saved_structure(
    tmp: &Tmp,
) -> (
    Vec<(String, String, Option<String>)>,
    Vec<(String, String, Option<String>, Option<String>)>,
) {
    let (session, _) = Session::open_read_only(&tmp.0.join("new.ew"), "0.0.0-test").unwrap();
    let q = session.query();
    let nodes = q.structure_nodes();
    let code_of = |id| nodes.get(id).map(|n| n.code.as_str().to_owned());
    let mut a: Vec<_> = nodes
        .iter()
        .map(|(_, n)| {
            (
                serde_json::to_value(&n.aspect)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned(),
                n.code.as_str().to_owned(),
                n.parent.and_then(code_of),
            )
        })
        .collect();
    a.sort();
    let mut b: Vec<_> = q
        .external_refs()
        .iter()
        .map(|(_, e)| {
            (
                e.location.and_then(code_of).unwrap(),
                e.device.as_ref().map(|d| d.as_str().to_owned()).unwrap(),
                e.connection.as_ref().map(|c| c.as_str().to_owned()),
                e.project.as_ref().map(|c| c.as_str().to_owned()),
            )
        })
        .collect();
    b.sort();
    (a, b)
}

#[test]
fn a_structure_node_and_an_external_reference_are_created_by_their_designations() {
    let tmp = Tmp::new("structure");
    let mut shell = new_project(&tmp, Mode::Headless);
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "J-E-2416"}),
    );
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "+J-E-206", "parent": "+J-E-2416"}),
    );
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "function", "designation": "=P01"}),
    );
    done(
        &mut shell,
        "external_ref.new",
        json!({"location": "+J-E-206", "device": "JE-N1000-03", "connection": "L"}),
    );
    done(&mut shell, "file.save", json!({}));
    let (nodes, refs) = saved_structure(&tmp);
    let found = |aspect: &str, code: &str| nodes.iter().any(|n| n.0 == aspect && n.1 == code);
    assert!(
        found("location", "J-E-206") && found("function", "P01"),
        "{nodes:?}"
    );
    assert!(
        nodes.contains(&("location".into(), "J-E-206".into(), Some("J-E-2416".into()))),
        "{nodes:?}"
    );
    assert_eq!(
        refs,
        [("J-E-206".into(), "JE-N1000-03".into(), Some("L".into()), None)]
    );
    // One undo step each; the node list is not touched by a refusal.
    assert_eq!(shell.recorded_commands().len(), 4);
    shell.shutdown();
}

#[test]
fn structure_designations_are_refused_when_unknown_wrong_or_ambiguous() {
    let tmp = Tmp::new("structure-refused");
    let mut shell = new_project(&tmp, Mode::Headless);
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "A"}),
    );
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "B"}),
    );
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "X", "parent": "A"}),
    );
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "X", "parent": "B"}),
    );
    let m = failed(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "Y", "parent": "X"}),
    );
    assert_eq!(
        m,
        "Location “X” occurs more than once in the project. Type one of these in full: +A+X, +B+X."
    );
    // The designations the refusal printed are the nodes: the next step names one as the parent.
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "Y", "parent": "+B+X"}),
    );
    // Another aspect's sign is refused naming both, in the designation, the parent and the location.
    let wrong = "“=P01” starts with =, the sign of Function. Location starts with +.";
    for (action, params) in [
        (
            "structure.new",
            json!({"kind": "location", "designation": "=P01"}),
        ),
        (
            "structure.new",
            json!({"kind": "location", "designation": "Z", "parent": "=P01"}),
        ),
        ("external_ref.new", json!({"location": "=P01", "device": "d"})),
    ] {
        assert_eq!(failed(&mut shell, action, params), wrong, "{action}");
    }
    let m = failed(
        &mut shell,
        "structure.new",
        json!({"kind": "function", "designation": "==P01"}),
    );
    assert_eq!(
        m,
        "“==P01” starts with ==, the sign of Functional assignment. Function starts with =."
    );
    assert_eq!(
        failed(
            &mut shell,
            "structure.new",
            json!({"kind": "location", "designation": "+"})
        ),
        "Missing parameter “designation”."
    );
    let m = failed(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "Y", "parent": "Q"}),
    );
    assert_eq!(
        m,
        "Location “Q” is not in the project. Create it in Project structure first. Type a lower level after the level above it, such as +A1+B2."
    );
    // A node of another aspect is no parent, and a location is the only place of an external reference.
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "function", "designation": "P01"}),
    );
    let m = failed(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "Y", "parent": "P01"}),
    );
    assert_eq!(
        m,
        "Location “P01” is not in the project. Create it in Project structure first. Type a lower level after the level above it, such as +A1+B2."
    );
    let m = failed(
        &mut shell,
        "external_ref.new",
        json!({"location": "P01", "device": "d"}),
    );
    assert_eq!(
        m,
        "Location “P01” is not in the project. Create it in Project structure first. Type a lower level after the level above it, such as +A1+B2."
    );
    let m = failed(
        &mut shell,
        "structure.new",
        json!({"kind": "product", "designation": "Y"}),
    );
    assert!(
        m.starts_with("“product” is not a structure kind. Use one of: functional_assignment"),
        "{m}"
    );
    // The command's own refusals reach the step: a repeated sibling code.
    let m = failed(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "A"}),
    );
    assert!(m.contains("already exists"), "{m}");
    let m = failed(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "Z", "parent": "@7"}),
    );
    assert!(
        m.contains("@7"),
        "an alias the run never printed is refused naming it: {m}"
    );
    assert_eq!(
        failed(&mut shell, "external_ref.new", json!({"location": "A"})),
        "Missing parameter “device”."
    );
    shell.shutdown();
}

#[test]
fn a_new_page_outside_every_section_stays_front_matter() {
    let tmp = Tmp::new("page-front");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    for folio in ["50", "1000"] {
        done(&mut shell, "page.new", json!({"folio": folio}));
        let row = shell
            .page_rows()
            .iter()
            .find(|r| r.folio == folio)
            .unwrap_or_else(|| panic!("no page {folio}"));
        assert!(row.section.is_none(), "{folio} is front matter");
    }
    done(&mut shell, "page.new", json!({"folio": "102.9"}));
    let rows = shell.navigator_rows();
    let at = |folio: &str| {
        rows.iter()
            .position(|r| matches!(r.kind, RowKind::Page(i) if shell.page_rows()[i].folio == folio))
            .unwrap_or_else(|| panic!("no {folio} row in {rows:?}"))
    };
    for folio in ["50", "1000"] {
        assert_eq!(
            rows[at(folio)].parent.as_deref(),
            Some("s:front"),
            "{folio} under the section-less group"
        );
    }
    // 102.9 is still in section 1, directly after 102 (its number is inside the range).
    let (plain, sub) = (at("102"), at("102.9"));
    assert_eq!(sub, plain + 1, "102.9 follows 102");
    assert_eq!(rows[sub].parent, rows[plain].parent);
    let parent = rows[sub].parent.as_deref().expect("a section");
    let section = rows.iter().find(|r| r.key == parent).expect("the section row");
    assert!(
        matches!(&section.kind, RowKind::Node { label, .. } if label == "Section 1 - Wiring Definition"),
        "{:?}",
        section.kind
    );
    shell.shutdown();
}

#[test]
fn a_second_aspect_sign_is_refused_and_one_sign_still_creates() {
    let tmp = Tmp::new("structure-second-sign");
    let mut shell = new_project(&tmp, Mode::Headless);
    for (text, sign) in [("+K1+K2", "+"), ("K1+K2", "+")] {
        assert_eq!(
            failed(
                &mut shell,
                "structure.new",
                json!({"kind": "location", "designation": text}),
            ),
            format!("“{text}” contains a second aspect sign {sign}. Enter one designation.")
        );
    }
    // A parent and a location name a node there is: `+K1+K2` is K2 below K1, which this project does not have.
    for (action, params) in [
        (
            "structure.new",
            json!({"kind": "location", "designation": "K1", "parent": "+K1+K2"}),
        ),
        ("external_ref.new", json!({"location": "+K1+K2", "device": "d"})),
    ] {
        assert_eq!(
            failed(&mut shell, action, params),
            "Location “+K1+K2” is not in the project. Create it in Project structure first. Type a lower level after the level above it, such as +A1+B2.",
            "{action}"
        );
    }
    done(
        &mut shell,
        "structure.new",
        json!({"kind": "location", "designation": "+K1"}),
    );
    done(&mut shell, "file.save", json!({}));
    let (nodes, _) = saved_structure(&tmp);
    assert!(
        nodes.contains(&("location".into(), "K1".into(), None)),
        "{nodes:?}"
    );
    shell.shutdown();
}

#[test]
fn a_page_change_ends_a_modal_tool() {
    let tmp = Tmp::new("tool-ends");
    let mut shell = new_project(&tmp, Mode::Headless);
    done(&mut shell, "page.new", json!({"folio": "101"}));
    done(&mut shell, "tool.wire", json!({}));
    assert_eq!(shell.tool().name(), "wire");
    done(&mut shell, "page.new", json!({"folio": "102"}));
    assert_eq!(shell.current_folio(), Some("102"));
    assert_eq!(shell.tool().name(), "select");
    shell.shutdown();
}

#[test]
fn the_window_asks_for_the_fields_and_keeps_a_refusal_in_the_dialog() {
    let tmp = Tmp::new("form");
    let mut shell = new_project(&tmp, Mode::Gui);
    let before = shell.page_labels().len();
    done(&mut shell, "page.new", json!({"title": "Typed first"}));
    let form = common::form(&shell);
    assert_eq!(form.action, "page.new");
    let values: Vec<(&str, &str)> = form
        .fields
        .iter()
        .map(|f| (f.name.as_ref(), f.value.as_str()))
        .collect();
    // The folio field holds the proposal after the current page 1.
    assert_eq!(
        values,
        [
            ("folio", "2"),
            ("type", "multi_line"),
            ("title", "Typed first"),
            ("section", ""),
            ("place", "after"),
            ("grid", "qet_10px"),
            ("function", ""),
            ("location", ""),
        ]
    );
    assert!(form.fields[1].choices.contains(&"single_line") && !form.fields[1].choices.contains(&"report"));
    // Enter with no folio says what is missing and stays open.
    shell.set_form_field("folio", "");
    assert!(matches!(shell.submit_form(), Outcome::Failed { .. }));
    let form = common::form(&shell);
    assert_eq!(
        form.error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .as_deref(),
        Some("Page number is empty. Fill it in.")
    );
    shell.set_form_field("folio", "101");
    shell.set_form_field("type", "single_line");
    assert!(matches!(shell.dialog(), Some(Dialog::Form(f)) if f.error.is_none()));
    assert_eq!(shell.submit_form(), Outcome::Done);
    assert!(shell.dialog().is_none());
    assert_eq!(shell.page_labels().len(), before + 1);
    assert_eq!(shell.current_folio(), Some("101"));
    // The same folio again: the command's refusal stays under the fields, nothing is committed.
    done(&mut shell, "page.new", json!({}));
    shell.set_form_field("folio", "101");
    let Outcome::Failed { message } = shell.submit_form() else {
        panic!()
    };
    assert!(message.contains("has folio 101. Choose"), "{message}");
    let form = common::form(&shell);
    assert_eq!(
        form.error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .as_deref(),
        Some(message.as_str())
    );
    assert_eq!(shell.page_labels().len(), before + 1);
    // Escape cancels.
    done(&mut shell, "ui.dismiss", json!({}));
    assert!(shell.dialog().is_none());
    assert_eq!(shell.page_labels().len(), before + 1);
    // The other two dialogs.
    done(&mut shell, "structure.new", json!({}));
    let form = common::form(&shell);
    assert_eq!(form.fields[0].value, "location");
    shell.set_form_field("designation", "J-E-206");
    assert_eq!(shell.submit_form(), Outcome::Done);
    done(&mut shell, "external_ref.new", json!({"device": "JE-N1000-03"}));
    shell.set_form_field("location", "J-E-206");
    assert_eq!(shell.submit_form(), Outcome::Done);
    assert!(shell.dialog().is_none());
    done(&mut shell, "file.save", json!({}));
    let (nodes, refs) = saved_structure(&tmp);
    assert!(nodes.iter().any(|n| n.1 == "J-E-206"));
    assert_eq!(refs.len(), 1);
    // A form left open with nothing typed in it goes with the project.
    done(&mut shell, "page.new", json!({}));
    done(&mut shell, "file.close", json!({}));
    assert!(shell.dialog().is_none());
    shell.shutdown();
}

/// A form names a missing field by its label; a common refusal says what to do next (doc 16a §8
/// item 5); in both languages.
#[test]
fn a_form_names_the_missing_field_and_the_next_step() {
    let tmp = Tmp::new("form-steps");
    let mut shell = new_project(&tmp, Mode::Gui);
    for (language, missing, refusal) in [
        (
            "en",
            "Start is empty. Fill it in.",
            "No device is selected. Select the devices first, or choose another scope.",
        ),
        (
            "nl",
            "Begin is leeg. Vul het veld in.",
            "Er is geen apparaat geselecteerd. Selecteer eerst de apparaten, of kies een ander bereik.",
        ),
    ] {
        done(&mut shell, "view.language", json!({ "value": language }));
        done(&mut shell, "pages.renumber", json!({}));
        shell.set_form_field("start", "");
        assert!(matches!(shell.submit_form(), Outcome::Failed { .. }));
        let form = common::form(&shell);
        assert_eq!(
            form.error
                .as_ref()
                .and_then(ew_viewmodel::strings::Kept::words)
                .as_deref(),
            Some(missing),
            "{language}"
        );
        done(&mut shell, "ui.dismiss", json!({}));
        done(&mut shell, "devices.renumber", json!({}));
        shell.set_form_field("scope", "selection");
        assert!(matches!(shell.submit_form(), Outcome::Refused { .. }));
        let form = common::form(&shell);
        assert_eq!(
            form.error
                .as_ref()
                .and_then(ew_viewmodel::strings::Kept::words)
                .as_deref(),
            Some(refusal),
            "{language}"
        );
        done(&mut shell, "ui.dismiss", json!({}));
    }
    shell.shutdown();
}

#[test]
fn the_dialog_describes_itself() {
    let tmp = Tmp::new("form-describe");
    let mut shell = new_project(&tmp, Mode::Gui);
    done(&mut shell, "page.new", json!({}));
    shell.set_form_field("folio", "A1");
    let _ = shell.submit_form();
    let text = describe(&shell);
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == "dialog \"New page\"")
        .expect("the dialog line");
    assert_eq!(
        &lines[at + 1..],
        [
            "  field \"Page number\": \"A1\"",
            "  field \"Type\": \"Multi-line\"",
            "  field \"Title\": \"\"",
            "  field \"Section number\": \"\"",
            "  field \"Place\": \"After 1\"",
            "  field \"Connection grid\": \"qet_10px\"",
            "  field \"Function (=)\": \"(None)\"",
            "  field \"Location (+)\": \"(None)\"",
            "  error: “A1” is not a valid page number. A page number must start with a digit.",
            "  button \"Create\"",
            "  button \"Cancel\"",
        ]
    );
    shell.shutdown();
}

#[test]
fn the_menu_entries_are_disabled_with_their_reason() {
    let tmp = Tmp::new("form-menu");
    let mut shell = shell_in(&tmp, Mode::Gui);
    let items = |shell: &ShellModel| {
        let mut out = Vec::new();
        for m in menu_model(shell) {
            // Enclosure… makes Project's group four entries, a submenu (doc 16a §9.2).
            let flat = m.entries.into_iter().flat_map(|e| match e {
                MenuEntry::Group { entries, .. } => entries,
                other => vec![other],
            });
            for e in flat {
                if let MenuEntry::Item(i) = e
                    && ["page.new", "structure.new", "external_ref.new"].contains(&i.id)
                {
                    out.push((m.label.clone(), i.label, i.enabled, i.reason, i.shortcut));
                }
            }
        }
        out
    };
    let no_project = items(&shell);
    assert_eq!(
        no_project,
        [
            (
                "Project".to_owned(),
                "Structure node…".to_owned(),
                false,
                Some("No project is open".to_owned()),
                String::new()
            ),
            (
                "Project".to_owned(),
                "External reference…".to_owned(),
                false,
                Some("No project is open".to_owned()),
                String::new()
            ),
            (
                "Page".to_owned(),
                "New page…".to_owned(),
                false,
                Some("No project is open".to_owned()),
                String::new()
            ),
        ]
    );
    crate::common::make_project(&mut shell, &tmp.0.join("m.ew"), &[]);
    assert!(items(&shell).iter().all(|i| i.2 && i.3.is_none()));
    shell.shutdown();
}

#[test]
fn a_structure_node_leaves_an_armed_place_tool_and_its_preview_alone() {
    let tmp = Tmp::new("tool-keeps");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "letter": "K"}),
    );
    let p = {
        let snapper = &s.canvas().unwrap().page().snapper;
        (snapper.page_of_index(60), snapper.page_of_index(30))
    };
    let sheet = s.canvas().unwrap().page().snapper.page_to_sheet(p);
    done(&mut s, "canvas.pointer", at(sheet, json!({})));
    done(&mut s, "canvas.dwell", json!({"ms": 80}));
    assert_eq!(s.tool().name(), "place");
    assert_eq!(
        s.preview_status(),
        Some(PreviewStatus::Ready),
        "the ghost's preview"
    );
    // Escape closes the dialog and nothing else: the tool stays armed.
    done(&mut s, "structure.new", json!({}));
    assert!(matches!(s.dialog(), Some(Dialog::Form(_))));
    done(&mut s, "ui.dismiss", json!({}));
    assert!(s.dialog().is_none());
    assert_eq!(s.tool().name(), "place");
    // A node is created with the tool armed: one commit of the action's own preview, the tool's preview put back and
    // stale.
    let rev = s.revision();
    let calls = s.session_calls();
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "J-E-999"}),
    );
    assert_ne!(s.revision(), rev);
    assert_eq!(s.tool().name(), "place");
    assert_eq!(s.preview_status(), Some(PreviewStatus::Stale));
    let after = s.session_calls();
    assert_eq!(after.preview_with, calls.preview_with + 1);
    assert_eq!(after.commit, calls.commit + 1);
    assert_eq!(after.execute_with, calls.execute_with);
    // The tool's next commit is not the stale preview's: it goes through `execute_with` and adds one representation.
    let before = s.canvas().unwrap().page().tables.reps.len();
    done(&mut s, "canvas.press", at(sheet, json!({})));
    done(&mut s, "canvas.release", at(sheet, json!({})));
    assert_eq!(s.session_calls().execute_with, after.execute_with + 1);
    assert_eq!(s.canvas().unwrap().page().tables.reps.len(), before + 1);
    s.shutdown();
}

/// An invalid parameter reads "{title}: {field in words}: {message}" on every shell path
/// that shows a command error, never with its JSON Pointer: `command.run` (the headless tool commit's path too) and a
/// creation dialog, whose refusal stays under its fields.
#[test]
fn an_invalid_parameter_names_its_field_in_words_on_every_path() {
    let tmp = Tmp::new("invalid-param-words");
    let mut shell = new_project(&tmp, Mode::Headless);
    let message = failed(
        &mut shell,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": "x"}}),
    );
    assert_eq!(
        message,
        "Create page: Number: this must be a whole number from 0 to 4294967295, not the text “x”"
    );
    shell.shutdown();

    let tmp = Tmp::new("invalid-param-dialog");
    let mut shell = new_project(&tmp, Mode::Gui);
    done(&mut shell, "page.new", json!({}));
    shell.set_form_field("folio", "101");
    shell.set_form_field("title", &"x".repeat(1024 * 1024 + 1));
    let Outcome::Failed { message } = shell.submit_form() else {
        panic!()
    };
    assert_eq!(
        message,
        "Create page: Title: the string is longer than the limit of 1\u{a0}MiB"
    );
    let form = common::form(&shell);
    assert_eq!(
        form.error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .as_deref(),
        Some(message.as_str())
    );
    shell.shutdown();
}

/// New page…'s Type offers the lists as well as the pages, each group under its heading; a list chosen hides the
/// page's own fields, proposes the folio after the last page, says what the list is, and Create makes it as Report
/// block… does.
#[test]
fn new_page_makes_a_list_chosen_as_its_type() {
    let tmp = Tmp::new("pagenew-list");
    let mut shell = new_project(&tmp, Mode::Gui);
    done(&mut shell, "page.new", json!({}));
    let form = common::form(&shell);
    let types = &form.fields.iter().find(|f| f.name == "type").unwrap().options;
    let heading = |value: &str| shell.form_option_heading(&form, "type", value);
    assert_eq!(heading(&types[0].0).as_deref(), Some("Pages"));
    assert_eq!(heading(&types[1].0), None, "one heading per group");
    assert!(types.iter().any(|(v, w)| v == "parts_list" && w == "Parts list"));
    // The table of contents is offered once, as the list that fills itself.
    assert!(types.iter().any(|(v, _)| v == "toc") && !types.iter().any(|(v, _)| v == "table_of_contents"));
    // The parts list leads the lists; every group stands together, so each heading is shown once.
    assert_eq!(heading("parts_list").as_deref(), Some("Lists"));
    let shown: Vec<String> = types.iter().filter_map(|(v, _)| heading(v)).collect();
    assert!(shown.iter().any(|h| h == "Workshop"), "{shown:?}");
    let once: std::collections::BTreeSet<&String> = shown.iter().collect();
    assert_eq!(once.len(), shown.len(), "a heading twice: {shown:?}");

    shell.set_form_field("type", "parts_list");
    let form = common::form(&shell);
    assert!(!form.shows("section") && !form.shows("place") && form.shows("folio"));
    assert_eq!(
        shell.form_note(&form, "type").unwrap(),
        "Lists every device that has a part, with its tag, manufacturer, and order number."
    );
    let folio = form
        .fields
        .iter()
        .find(|f| f.name == "folio")
        .unwrap()
        .value
        .clone();
    let after: u32 = shell
        .page_labels()
        .iter()
        .filter_map(|l| l.parse::<u32>().ok())
        .max()
        .unwrap()
        + 1;
    assert_eq!(folio, after.to_string(), "after the last page");
    assert_eq!(shell.submit_form(), Outcome::Done);
    assert!(shell.dialog().is_none(), "the form closed");
    let made = shell.recorded_commands().last().expect("a command").clone();
    assert_eq!(made.cmd, "report_block.create");
    assert_eq!(made.params["source"]["kind"], "parts_list");
    assert_eq!(made.params["first_folio"], json!(after));
    shell.shutdown();
}

/// What New page… is given for a list is applied or refused in words, never dropped: the section stands, a grid is
/// refused (a list's frame has none), and the section and grid a page's proposal put in the hidden fields are not
/// made the list's. Choosing a list the set has already says so under Type before Create, as Report block… says it.
#[test]
fn new_page_applies_or_refuses_what_a_list_is_given() {
    let tmp = Tmp::new("pagenew-list-given");
    let mut shell = new_project(&tmp, Mode::Gui);
    let create = json!({"cmd": "section.create", "params": {
        "number": 9, "folio_range": [900, 999], "title": "Lists", "divider": true}});
    done(&mut shell, "command.run", create);
    let section_of_last = |shell: &ShellModel| {
        let made = shell.recorded_commands().last().expect("a command").clone();
        assert_eq!(made.cmd, "report_block.create");
        made.params.get("section").cloned()
    };
    // Folio 500 is in no section; the section given puts the list in section 9.
    done(
        &mut shell,
        "page.new",
        json!({"type": "order_list", "folio": "500", "section": "9"}),
    );
    assert!(section_of_last(&shell).is_some(), "the section given");
    let message = failed(
        &mut shell,
        "page.new",
        json!({"type": "cut_list", "folio": "501", "grid": "mm4"}),
    );
    assert_eq!(message, ew_viewmodel::strings::text(key!("error-list-grid")));
    // In the window: a folio typed, then a list chosen; the page's proposed section and grid go with the page.
    done(&mut shell, "page.new", json!({}));
    let grid = common::form(&shell)
        .fields
        .iter()
        .find(|f| f.name == "grid")
        .map(|f| f.value.clone());
    assert!(
        grid.is_some_and(|g| !g.is_empty()),
        "the open page's grid proposed"
    );
    shell.set_form_field("folio", "502");
    shell.set_form_field("type", "cut_list");
    assert_eq!(shell.submit_form(), Outcome::Done);
    assert_eq!(section_of_last(&shell), None, "folio 502 is in no section");
    // The order list is a page of the set: New page… says so as Report block… does.
    done(&mut shell, "page.new", json!({}));
    shell.set_form_field("type", "order_list");
    let note = shell.form_note(&common::form(&shell), "type");
    done(&mut shell, "ui.dismiss", json!({}));
    done(&mut shell, "report_block.new", json!({}));
    shell.set_form_field("kind", "order_list");
    let report = shell.form_note(&common::form(&shell), "kind");
    assert!(note.as_deref().is_some_and(|n| n.contains("500")), "{note:?}");
    assert_eq!(note, report);
    shell.shutdown();
}
