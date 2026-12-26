// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A section's function and location at the window (doc 03 §5, doc 16 §2): the owner's case on a project of his own,
//! made with the actions a person uses: two functions and three locations laid out in the Project structure panel and
//! ordered with Move up and Move down; a section attached to =PUMP1 and +CAB1; its pages copied with a swap of the
//! function it gives. Every picker lists the nodes in the panel's order; the Copy pages form offers the nodes the marked
//! pages stand in; its card says where the copies keep a node their new section does not give; New section here…
//! opens with the node filled in.

use crate::common;

use common::{Tmp, done, grid_point};
use ew_api::output::{NavRole, Uuid};
use ew_viewmodel::ew_api::Session;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::{Value, json};

const COIL: &str = "ew.iec.coil@qet10";

/// The owner's project: functions =PUMP1 and =PUMP2, locations +CAB1, +FIELD and +CAB2 made in that order with the
/// panel's toolbar actions, section 7 (folios 700–799) and its pages 701 and 702, each with a relay's coil.
fn owners_project(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.new_project_in(Mode::Gui, &[]);
    done(&mut s, "structure.show", json!({}));
    for (kind, designation) in [
        ("function", "=PUMP1"),
        ("function", "=PUMP2"),
        ("location", "+CAB1"),
        ("location", "+FIELD"),
        ("location", "+CAB2"),
    ] {
        done(
            &mut s,
            "structure.new",
            json!({"kind": kind, "designation": designation}),
        );
    }
    done(
        &mut s,
        "section.new",
        json!({"number": 7, "title": "Pump 1", "first": 700, "last": 799}),
    );
    for folio in ["701", "702"] {
        done(
            &mut s,
            "page.new",
            json!({"folio": folio, "type": "multi_line", "title": "Pump"}),
        );
        done(&mut s, "place.pick", json!({"symbol": COIL, "letter": "K"}));
        let p = grid_point(&s, (40, 30));
        common::cursor(&mut s, p);
        done(&mut s, "canvas.activate", json!({"alt": true}));
        done(&mut s, "tool.select", json!({}));
    }
    s
}

/// The node rows of the Project structure panel of one aspect (`=` or `+`), in the order on show.
fn panel_nodes(s: &ShellModel, sign: &str) -> Vec<String> {
    s.shown_rows(NavKind::Structure)
        .into_iter()
        .filter(|r| r.key.contains("structure_node:") && r.label.starts_with(sign))
        .map(|r| r.label.split_whitespace().next().unwrap_or_default().to_owned())
        .collect()
}

/// The row menu of the Project structure panel's node row labelled `designation`: action IDs and parameters.
fn node_menu(s: &ShellModel, designation: &str) -> Vec<(String, Value)> {
    let t = s
        .nav(NavKind::Structure)
        .and_then(|n| n.table())
        .expect("the panel");
    let node = t
        .nodes
        .iter()
        .find(|n| n.role == NavRole::StructureNode && n.label.split_whitespace().next() == Some(designation))
        .cloned()
        .unwrap_or_else(|| panic!("the row of {designation}"));
    ew_viewmodel::command_bar::navigator_row_menu(s, NavKind::Structure, &node)
        .into_iter()
        .map(|i| (i.id.to_owned(), i.params))
        .collect()
}

/// Runs the entry of `designation`'s row menu whose action is `action` and whose parameters hold `has`.
fn run_menu(s: &mut ShellModel, designation: &str, action: &str, has: &str) {
    let (_, params) = node_menu(s, designation)
        .into_iter()
        .find(|(id, p)| id == action && p.get(has).is_some())
        .unwrap_or_else(|| panic!("{action} in the menu of {designation}"));
    done(s, action, params);
}

/// The ID of the node `designation`.
fn node_id(s: &ShellModel, designation: &str) -> String {
    let t = s
        .nav(NavKind::Structure)
        .and_then(|n| n.table())
        .expect("the panel");
    t.nodes
        .iter()
        .find(|n| n.role == NavRole::StructureNode && n.label.split_whitespace().next() == Some(designation))
        .and_then(|n| n.records.first())
        .map(Uuid::to_string)
        .unwrap_or_else(|| panic!("the node {designation}"))
}

/// The option labels (or values) of field `name` of the open form.
fn form_options(s: &ShellModel, name: &str) -> Vec<(String, String)> {
    let Some(Dialog::Form(f)) = s.dialog() else {
        panic!("a form: {:?}", s.dialog());
    };
    f.fields
        .iter()
        .find(|x| x.name == name)
        .map(|x| x.options.clone())
        .unwrap_or_else(|| panic!("the field {name}"))
}

/// Marks the pages `folios` in the Pages panel.
fn mark_pages(s: &mut ShellModel, folios: &[&str]) {
    let rows = s.page_rows().to_vec();
    let keys: Vec<String> = s
        .navigator_rows()
        .into_iter()
        .filter(|r| {
            matches!(r.kind, ew_viewmodel::navigator::RowKind::Page(i) if folios.contains(&rows[i].folio.as_str()))
        })
        .map(|r| r.key)
        .collect();
    done(s, "navigator.select", json!({"kind": "pages", "keys": keys}));
}

/// The project as `s` saves it, opened read-only.
fn saved(s: &mut ShellModel, tmp: &Tmp) -> Session {
    done(s, "file.save", json!({}));
    Session::open_read_only(&tmp.0.join("new.ew"), "test")
        .expect("the saved project")
        .0
}

/// Whether one device prints the full tag `tag` (`=PUMP1+CAB1-701K1`).
fn prints(session: &Session, tag: &str) -> bool {
    session.resolve_reference(&format!("tag:{tag}")).is_ok()
}

/// What the page `folio` stores as its own structure, and what its section gives, as the file writes them.
fn stored(session: &Session, folio: &str) -> (Value, Value) {
    let page = session
        .resolve_reference(&format!("folio:{folio}"))
        .unwrap_or_else(|_| panic!("page {folio}"));
    let q = session.query();
    let (_, p) = q
        .pages()
        .iter()
        .find(|(id, _)| id.as_uuid() == page)
        .expect("the page");
    let section = p.folio.section.and_then(|id| {
        q.sections()
            .iter()
            .find(|(s, _)| *s == id)
            .map(|(_, s)| s.structure.clone())
    });
    (
        serde_json::to_value(&p.structure).expect("JSON"),
        serde_json::to_value(&section).expect("JSON"),
    )
}

/// The owner's case: Move up puts +FIELD last, Move down and Undo restore and redo it; the section dragged onto =PUMP1
/// and +CAB1; its two pages copied at an offset of 100 with =PUMP1 swapped for PUMP2: the form offers only the nodes
/// the pages stand in, the made section gives =PUMP2 +CAB1, its pages hold no slot, and every copied tag reads as its
/// original's under =PUMP2.
#[test]
fn the_owners_case_lays_out_orders_attaches_and_copies_with_a_swap() {
    let tmp = Tmp::new("section-structure-owner");
    let mut s = owners_project(&tmp);
    assert_eq!(panel_nodes(&s, "+"), ["+CAB1", "+FIELD", "+CAB2"]);
    let moves = |s: &ShellModel, d: &str| {
        node_menu(s, d)
            .iter()
            .filter(|(id, p)| id == "structure.move_node" && p.get("order").is_some())
            .count()
    };
    assert_eq!(moves(&s, "+CAB1"), 1, "the first has Move down only");
    assert_eq!(moves(&s, "+FIELD"), 2);
    run_menu(&mut s, "+CAB2", "structure.move_node", "order");
    assert_eq!(
        panel_nodes(&s, "+"),
        ["+CAB1", "+CAB2", "+FIELD"],
        "Move up puts +FIELD last"
    );
    let down = node_menu(&s, "+CAB2")
        .into_iter()
        .rfind(|(id, p)| id == "structure.move_node" && p.get("order").is_some())
        .expect("Move down");
    done(&mut s, &down.0, down.1);
    assert_eq!(
        panel_nodes(&s, "+"),
        ["+CAB1", "+FIELD", "+CAB2"],
        "Move down restores"
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(panel_nodes(&s, "+"), ["+CAB1", "+CAB2", "+FIELD"], "undo");

    for (aspect, node) in [("function", "=PUMP1"), ("location", "+CAB1")] {
        done(
            &mut s,
            "structure.assign",
            json!({"target_kind": "section", "target_id": "7", "aspect": aspect, "node": node}),
        );
    }
    let before = saved(&mut s, &tmp);
    for tag in ["=PUMP1+CAB1-701K1", "=PUMP1+CAB1-702K1"] {
        assert!(prints(&before, tag), "{tag} before the copy");
    }

    done(&mut s, "page.goto", json!({"folio": "701"}));
    mark_pages(&mut s, &["701", "702"]);
    done(&mut s, "pages.copy", json!({}));
    let offered: Vec<String> = form_options(&s, "node")
        .into_iter()
        .map(|(_, l)| l)
        .skip(1)
        .collect();
    assert_eq!(offered, ["=PUMP1", "+CAB1"], "only the nodes the pages stand in");
    s.set_form_field("offset", "100");
    let node = node_id(&s, "=PUMP1");
    s.set_form_field("node", &node);
    s.set_form_field("code", "PUMP2");
    assert_eq!(s.submit_form(), Outcome::Done);
    done(&mut s, "preview.apply", json!({}));
    let made = json!({"function": node_id(&s, "=PUMP2"), "location": node_id(&s, "+CAB1")});
    let after = saved(&mut s, &tmp);
    for folio in ["801", "802"] {
        assert_eq!(
            stored(&after, folio),
            (json!({}), made.clone()),
            "{folio} holds no slot"
        );
    }
    for tag in ["=PUMP2+CAB1-801K1", "=PUMP2+CAB1-802K1", "=PUMP1+CAB1-701K1"] {
        assert!(prints(&after, tag), "{tag} after the copy");
    }
    s.shutdown();
}

/// The locations of the choice editor of the Properties row `row` of what `refs` selects (nothing: the page shown).
fn row_choices(s: &mut ShellModel, refs: &[&str], row: &str) -> Vec<String> {
    done(s, "select.set", json!({"refs": refs}));
    done(s, "props.edit", json!({"row": row}));
    let picked = s
        .property_grid()
        .choices()
        .unwrap_or_else(|| panic!("the choices of {row}"))
        .items
        .iter()
        .map(|(text, _)| text.clone())
        .filter(|text| text.starts_with('+'))
        .collect();
    done(s, "props.cancel", json!({}));
    picked
}

/// After a Move that puts +FIELD first (an order no sort by code gives), every picker of a location lists the nodes in
/// the panel's order: the section form's, and the Properties slot rows of a page, a section, a device and a terminal
/// strip.
#[test]
fn every_picker_lists_the_locations_in_the_panels_order() {
    let tmp = Tmp::new("section-structure-pickers");
    let mut s = owners_project(&tmp);
    done(&mut s, "strip.new", json!({"tag": "-X1"}));
    done(&mut s, "structure.show", json!({}));
    let up = node_menu(&s, "+FIELD")
        .into_iter()
        .find(|(id, p)| id == "structure.move_node" && p.get("order") == Some(&json!(0)))
        .expect("Move up");
    done(&mut s, &up.0, up.1);
    let panel = panel_nodes(&s, "+");
    assert_eq!(panel, ["+FIELD", "+CAB1", "+CAB2"]);

    done(&mut s, "section.new", json!({}));
    let form: Vec<String> = form_options(&s, "location")
        .into_iter()
        .filter(|(v, _)| !v.is_empty())
        .map(|(_, l)| l)
        .collect();
    assert_eq!(form, panel, "the section form");
    done(&mut s, "ui.dismiss", json!({}));

    done(&mut s, "page.goto", json!({"folio": "701"}));
    for (refs, row) in [
        (&[][..], "page/structure.location"),
        (&["section:7"][..], "section/structure.location"),
        (&["tag:-701K1"][..], "device/derived.structure.location"),
        (&["tag:-X1"][..], "device/derived.structure.location"),
    ] {
        assert_eq!(row_choices(&mut s, refs, row), panel, "{refs:?} {row}");
    }
    s.shutdown();
}

/// Copied into a section that gives another location and no function, the copies keep their own, and the card says so
/// in words that name the node and the section.
#[test]
fn the_copy_card_says_where_the_copies_keep_their_nodes() {
    let tmp = Tmp::new("section-structure-kept");
    let mut s = owners_project(&tmp);
    for (aspect, node) in [("function", "=PUMP1"), ("location", "+CAB1")] {
        done(
            &mut s,
            "structure.assign",
            json!({"target_kind": "section", "target_id": "7", "aspect": aspect, "node": node}),
        );
    }
    done(
        &mut s,
        "section.new",
        json!({"number": 9, "title": "Field", "first": 900, "last": 999, "location": "+CAB2"}),
    );
    done(
        &mut s,
        "pages.copy",
        json!({"pages": ["701", "702"], "offset": 200}),
    );
    let words = s.preview_pane().notice_words().join("\n");
    assert!(
        words.contains(
            "The copies keep =PUMP1, but section 9 has none. To put them in another node, choose =PUMP1 as the \
             function to replace."
        ) && words.contains(
            "The copies keep +CAB1, but section 9 has +CAB2. To put them in another node, choose +CAB1 as the \
             location to replace."
        ),
        "{words}"
    );
    done(&mut s, "preview.cancel", json!({}));
    // One page: the copy.
    done(&mut s, "pages.copy", json!({"pages": ["701"], "offset": 200}));
    let words = s.preview_pane().notice_words().join("\n");
    assert!(
        words.contains(
            "The copy keeps +CAB1, but section 9 has +CAB2. To put it in another node, choose +CAB1 as the location \
             to replace."
        ),
        "{words}"
    );
    s.shutdown();
}

/// A node's row menu offers New section here…, which opens the section form with the node filled in.
#[test]
fn new_section_here_opens_with_the_node_filled_in() {
    let tmp = Tmp::new("section-structure-here");
    let mut s = owners_project(&tmp);
    run_menu(&mut s, "=PUMP2", "section.new", "function");
    let Some(Dialog::Form(f)) = s.dialog() else {
        panic!("the section form: {:?}", s.dialog());
    };
    let function = f
        .fields
        .iter()
        .find(|x| x.name == "function")
        .map(|x| x.value.clone());
    assert_eq!(function, Some(node_id(&s, "=PUMP2")));
    s.shutdown();
}

/// Edit section… shows the number of the section it edits as a fact, not a field to type in; a range that leaves one
/// of the section's pages outside it, or overlaps another section, is refused under the fields in words, and the
/// section keeps its range.
#[test]
fn edit_section_shows_its_number_and_refuses_a_range_that_loses_a_page() {
    let tmp = Tmp::new("section-edit");
    let mut s = owners_project(&tmp);
    done(
        &mut s,
        "section.new",
        json!({"number": 8, "title": "Pump 2", "first": 800, "last": 899}),
    );
    done(&mut s, "section.edit", json!({"number": "7"}));
    let Some(Dialog::Form(f)) = s.dialog() else {
        panic!("the Edit section form: {:?}", s.dialog());
    };
    let number = f.fields.iter().find(|x| x.name == "number").expect("the number");
    assert_eq!(number.fixed(), Some("7"), "a fact");
    for (last, said) in [
        ("701", "page 702 of section 7 would be outside folio"),
        ("850", "overlaps section 8 (800-899)"),
    ] {
        let params = json!({"number": "7", "title": "Pump 1", "first": "700", "last": last, "function": "", "location": ""});
        let message = common::failed(&mut s, "section.edit", params);
        assert!(message.contains(said), "{last}: {message}");
    }
    let session = saved(&mut s, &tmp);
    let q = session.query();
    let (_, seven) = q
        .sections()
        .iter()
        .find(|(_, x)| x.number == 7)
        .expect("section 7");
    assert_eq!(seven.folio_range, (700, 799));
    s.shutdown();
}

/// A section titled in several languages keeps them through Edit section: its title opens on the project's source
/// language, Apply with another last folio alone leaves the title as it is, and a title typed anew replaces that
/// language alone.
#[test]
fn edit_section_writes_the_language_its_title_opened_on_and_keeps_the_others() {
    let tmp = Tmp::new("section-edit-languages");
    let mut s = owners_project(&tmp);
    let section = {
        let session = saved(&mut s, &tmp);
        let q = session.query();
        let (id, _) = q
            .sections()
            .iter()
            .find(|(_, x)| x.number == 7)
            .expect("section 7");
        id.as_uuid().to_string()
    };
    for (cmd, params) in [
        (
            "project.settings.set",
            json!({"member": "languages", "value": {"source": "nl-NL"}}),
        ),
        (
            "fields.set",
            json!({"kind": "section", "targets": [section], "path": "title",
                "value": {"en-GB": "Pump 1", "nl-NL": "Pomp 1"}}),
        ),
    ] {
        done(&mut s, "command.run", json!({"cmd": cmd, "params": params}));
    }
    for (opened, typed, last) in [
        ("Pomp 1", "Pomp 1", 750),
        ("Pomp 1", "Pomp A", 750),
        ("Pomp A", "Pomp A", 760),
    ] {
        done(&mut s, "section.edit", json!({"number": "7"}));
        let Some(Dialog::Form(f)) = s.dialog() else {
            panic!("the Edit section form: {:?}", s.dialog());
        };
        let value = |name: &str| f.fields.iter().find(|x| x.name == name).map(|x| x.value.clone());
        assert_eq!(value("title").as_deref(), Some(opened));
        let function = value("function").expect("the function");
        done(
            &mut s,
            "section.edit",
            json!({"number": "7", "title": typed, "first": "700", "last": last.to_string(),
                "function": function, "location": ""}),
        );
        let session = saved(&mut s, &tmp);
        let q = session.query();
        let (_, seven) = q
            .sections()
            .iter()
            .find(|(_, x)| x.number == 7)
            .expect("section 7");
        assert_eq!(
            serde_json::to_value(&seven.title).expect("its JSON"),
            json!({"en-GB": "Pump 1", "nl-NL": typed})
        );
        assert_eq!(seven.folio_range, (700, last));
        let shown = s
            .project_sections()
            .iter()
            .find(|(n, _)| *n == 7)
            .map(|(_, t)| t.as_str());
        assert_eq!(
            shown,
            Some(typed),
            "the lists show the title as the pages print it"
        );
    }
    s.shutdown();
}

/// A list's pages are its section's too: on the sample, a range of section 9 that ends before its lists from 911 on is
/// refused, naming the first list page it would leave out.
#[test]
fn edit_section_refuses_a_range_that_leaves_a_list_out() {
    let tmp = Tmp::new("section-edit-lists");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    let params = json!({"number": "9", "title": "Nomenclature", "first": "900", "last": "910", "function": "", "location": ""});
    let message = common::failed(&mut s, "section.edit", params);
    assert!(
        message.contains("page 911 of section 9 would be outside folio"),
        "{message}"
    );
    s.shutdown();
}

/// Moving, merging and deleting a node read what is typed as every form does, without its sign as well: the whole
/// designation of a nested one, a code in lower case; a code two nodes have is said to be more than one.
#[test]
fn a_node_typed_without_its_sign_is_found_in_every_aspect() {
    let tmp = Tmp::new("structure-typed-node");
    let mut s = common::new_project(&tmp);
    for (kind, code, parent) in [
        ("location", "MA", ""),
        ("location", "JB1", "MA"),
        ("location", "FLD", ""),
        ("location", "LID", "MA"),
        ("location", "LID", "FLD"),
        ("function", "FLD", ""),
    ] {
        done(
            &mut s,
            "structure.new",
            json!({"kind": kind, "designation": code, "parent": parent}),
        );
    }
    for typed in ["MA+JB1", "jb1", "+ma+jb1"] {
        done(
            &mut s,
            "structure.move_node",
            json!({"node": typed, "parent": "+FLD"}),
        );
        done(&mut s, "edit.undo", json!({}));
    }
    let mut words =
        |typed: &str| match s.dispatch("structure.move_node", &json!({"node": typed, "parent": ""})) {
            Outcome::Failed { message } => message,
            other => panic!("{typed}: {other:?}"),
        };
    let twice = words("LID");
    assert!(twice.contains("+MA+LID") && twice.contains("+FLD+LID"), "{twice}");
    assert!(words("fld").contains("Enter it with its sign"));
    assert!(words("NONE").contains("NONE"));
    s.shutdown();
}
